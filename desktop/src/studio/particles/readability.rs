//! Read only the isolated replay buffer. Filters never affect export.
use super::*;
use mcfx::effect::{CHILD_INDEX, PROTECTED_INDEX};
use std::collections::HashSet;
#[derive(Debug, Copy, Clone, PartialEq)]
pub(super) struct Tag {
    pub(super) layer: u64,
    child: bool,
    outline: bool,
}
impl Tag {
    pub(super) fn read(site: &Site<'_>) -> Self {
        Self {
            layer: super::layer_key(site.emitter),
            child: site.index & CHILD_INDEX == CHILD_INDEX,
            outline: site.index & PROTECTED_INDEX != 0 || site.dust.role == mcfx::style::Role::Edge,
        }
    }
}
#[derive(Default, Clone, Copy)]
pub(in crate::studio) struct Filter {
    pub mode: usize,
    pub child: bool,
    pub debug: bool,
    pub background: Option<mcfx::color::Backdrop>,
    pub grade: usize,
}
impl Filter {
    pub(in crate::studio) fn paper(self) -> Color32 {
        let Some(bg) = self.background else {
            return Color32::from_rgb(5, 10, 20);
        };
        let [r, g, b] = bg.rgb().map(|c| (c * 255.).round() as u8);
        Color32::from_rgb(r, g, b)
    }
    fn lab(c: Color32) -> [f64; 3] {
        let [r, g, b, _] = c.to_srgba_unmultiplied();
        mcfx::color::oklab([r, g, b].map(|v| f64::from(v) / 255.))
    }
    pub(super) fn contrast(self, c: Color32) -> f64 {
        mcfx::color::difference(Self::lab(c), Self::lab(self.paper()))
    }
    pub(in crate::studio) fn tint(self, src: Color32) -> Color32 {
        match self.grade {
            1 => {
                let [v, _, _] = mcfx::color::srgb([Self::lab(src)[0], 0., 0.]);
                let l = (v * 255.).round() as u8;
                Color32::from_rgba_unmultiplied(l, l, l, src.a())
            }
            2 => {
                let delta = self.contrast(src);
                let [r, g, b] = if delta < 0.18 {
                    [255, 70, 62]
                } else if delta < 0.32 {
                    [255, 185, 62]
                } else {
                    [31, 217, 213]
                };
                Color32::from_rgba_unmultiplied(r, g, b, src.a())
            }
            _ => src,
        }
    }
    pub(super) fn accepts(self, v: &Live) -> bool {
        (!self.child || v.tag.child)
            && match self.mode {
                1 => v.age == 0,
                2 => v.age > 0,
                3 => v.tag.outline && v.age == 0,
                _ => true,
            }
    }
}
#[derive(Default)]
struct Stats {
    now: usize,
    after: usize,
    outline: usize,
    tiny: usize,
    hits: Vec<egui::Pos2>,
    shown: usize,
    weak: usize,
}
impl Simulation {
    fn stats(&self, rect: Rect, camera: Camera, filter: Filter) -> Stats {
        let mut out = Stats::default();
        let mut history = HashSet::new();
        // Batches are reconstructed newest first. Project each particle once.
        for v in self
            .visible
            .iter()
            .rev()
            .filter(|v| !filter.child || v.tag.child)
        {
            let (p, k) = camera.project(rect, v.point);
            if !rect.contains(p) {
                continue;
            }
            let cell = ((p.x / 4.).floor() as i32, (p.y / 4.).floor() as i32);
            out.shown += usize::from(filter.accepts(v));
            if filter.grade == 2 && filter.accepts(v) && filter.contrast(v.tint) < 0.18 {
                out.weak += 1;
            }
            if v.age > 0 {
                history.insert(cell);
                out.after += 1;
            } else {
                out.now += 1;
                out.outline += usize::from(v.tag.outline);
                out.tiny += usize::from(k * v.size * 1.82 < 2.);
                if history.contains(&cell) {
                    out.hits.push(p);
                }
            }
        }
        out
    }
    pub(in crate::studio) fn diagnose(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        camera: Camera,
        filter: Filter,
    ) {
        let s = self.stats(rect, camera, filter);
        let paint = ui.painter_at(rect);
        let mut caption = format!(
            "屏内估计   显示 {}    当刻 {}    余辉 {}    当刻轮廓 {}",
            s.shown, s.now, s.after, s.outline
        );
        if filter.grade == 2 {
            caption += &format!(
                "\n弱对比 {} / {}   红 < 0.18　橙 < 0.32　青 ≥ 0.32　按模拟粒子色与背景估计",
                s.weak, s.shown
            );
        }
        if filter.debug {
            caption += &format!("    叠影 {}    细点 {}", s.hits.len(), s.tiny);
            let advice = if s.now == 0 {
                "当前无新点，拖动时间轴查看发射阶段"
            } else if s.hits.len() * 3 > s.now {
                "余辉偏密，可拉开造型间距或启用智能余辉"
            } else if s.tiny * 3 > s.now {
                "细点较多，可单独放大轮廓颗粒"
            } else {
                "红圈表示新旧点落在同一屏幕网格内"
            };
            caption += &format!("\n{advice}");
            for &p in s.hits.iter().take(512) {
                paint.circle_stroke(p, 4., (1., Color32::from_rgb(255, 98, 78)));
            }
        }
        let pos = rect.left_bottom() + egui::vec2(16., -14.);
        let text = paint.layout(
            caption,
            egui::FontId::proportional(14.),
            Color32::WHITE,
            (rect.width() - 40.).max(1.),
        );
        let at = pos - egui::vec2(0., text.size().y);
        paint.rect_filled(
            Rect::from_min_size(at, text.size()).expand(7.),
            5.,
            Color32::from_black_alpha(186),
        );
        paint.galley(at, text, Color32::WHITE);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_filters_partition_live_and_preserve_data() -> Result<()> {
        let fx = Effect::parse(include_bytes!("../../../../examples/jin.mcfx.json"))?;
        let mut sim = Simulation::default();
        sim.seek(&fx, 105, 184, false)?;
        let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(800.));
        let cam = Camera {
            zoom: 0.25,
            ..Camera::default()
        };
        let count = |mode, child| {
            sim.stats(
                rect,
                cam,
                Filter {
                    mode,
                    child,
                    debug: true,
                    ..Default::default()
                },
            )
        };
        let all = count(0, true);
        assert!(
            all.now > 0 && all.after > 0 && all.outline > 0 && all.shown < count(0, false).shown
        );
        assert_eq!(all.shown, count(1, true).shown + count(2, true).shown);
        assert_eq!(all.outline, count(3, true).shown);
        assert_eq!(all.now, fx.child_samples("disc_1", 105).len());
        assert_eq!(all.shown, count(0, true).shown);
        Ok(())
    }
}
