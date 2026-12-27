//! Extra F6 diagnostics are available only when local attribute layers exist.
//! Both curves share a scale. A pixel bin preserves the worst sample, even
//! when the entire film contains many more ticks than on-screen pixels.
use super::{GOLD, MINT, RED, Report, Review, Stats, Ui, egui, hit};

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Metric {
    #[default]
    Overview,
    Local,
    Continuity,
    Intensity,
}

impl Metric {
    fn label(self) -> &'static str {
        match self {
            Self::Overview => "总览",
            Self::Local => "同层遮挡",
            Self::Continuity => "轮廓连续",
            Self::Intensity => "亮度",
        }
    }
    fn explanation(self) -> &'static str {
        match self {
            Self::Overview => "统计当前机位的在场、余辉和遮挡风险",
            Self::Local => "同一来源不同笔触的互相遮挡。红圈标记有遮挡风险的点",
            Self::Continuity => "原轮廓可见采样点中仍有覆盖的占比。青圈标记这一刻的新发射点",
            Self::Intensity => "按亮度、透明度与存活率加权的投影面积占比。画面以灰度显示",
        }
    }
    fn value(self, s: &Stats, i: usize) -> f64 {
        let v = match self {
            Self::Local => &s.local_risk,
            Self::Continuity => &s.continuity,
            Self::Intensity => &s.intensity,
            Self::Overview => &s.risk,
        };
        v.get(i).copied().unwrap_or_default()
    }
    pub(super) fn caption(self, s: &Stats, i: usize) -> String {
        let v = self.value(s, i) * 100.;
        match self {
            Self::Intensity => format!("亮度 {v:.4}%"),
            _ => format!("{} {v:.1}%", self.label()),
        }
    }
    fn worst(self, a: f64, b: f64) -> f64 {
        if self == Self::Continuity {
            a.min(b)
        } else {
            a.max(b)
        }
    }
    fn jump(self, r: &Report, i: usize) -> Option<u32> {
        r.frames
            .iter()
            .filter(|f| f.before.live > 0. || f.after.live > 0.)
            .min_by(|a, b| {
                let cmp = self.value(&a.after, i).total_cmp(&self.value(&b.after, i));
                if self == Self::Continuity {
                    cmp
                } else {
                    cmp.reverse()
                }
            })
            .map(|f| f.tick)
    }

    pub(super) fn chart(self, ui: &mut Ui, r: &Report, i: usize, tick: u32) -> Option<u32> {
        let frame = r.frames.get(tick as usize)?;
        let scale = if self == Self::Continuity {
            1.
        } else {
            self.value(&r.before, i)
                .max(self.value(&r.after, i))
                .max(f64::EPSILON)
        };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(GOLD, format!("优化前   {}", self.caption(&frame.before, i)));
            ui.colored_label(MINT, format!("优化后   {}", self.caption(&frame.after, i)));
            ui.label(self.explanation());
        });
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(1.), 50.),
            egui::Sense::click_and_drag(),
        );
        hit(resp.clone(), "轮廓曲线");
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 3., egui::Color32::from_rgb(7, 15, 25));
        let n = r.frames.len();
        let stride = n.div_ceil(rect.width().ceil() as usize);
        let x = |t: usize| rect.left() + rect.width() * t as f32 / (n - 1).max(1) as f32;
        for (before, color) in [(true, GOLD), (false, MINT)] {
            let curve = r
                .frames
                .chunks(stride)
                .enumerate()
                .map(|(j, chunk)| {
                    let v = chunk
                        .iter()
                        .map(|f| self.value(if before { &f.before } else { &f.after }, i))
                        .reduce(|a, b| self.worst(a, b))
                        .unwrap_or_default();
                    egui::pos2(
                        x(j * stride),
                        rect.bottom()
                            - 3.
                            - (v / scale).clamp(0., 1.) as f32 * (rect.height() - 6.),
                    )
                })
                .collect();
            paint.add(egui::Shape::line(
                curve,
                (if before { 3. } else { 1.5 }, color),
            ));
        }
        paint.vline(
            x(tick as usize),
            rect.y_range(),
            (1.25, egui::Color32::WHITE),
        );
        let pos = resp.interact_pointer_pos().or_else(|| resp.hover_pos())?;
        let t = (((pos.x - rect.left()) / rect.width()).clamp(0., 1.) * (n - 1) as f32).round()
            as usize;
        let f = &r.frames[t];
        let seek = resp.clicked() || resp.dragged();
        resp.on_hover_text(format!(
            "{t}t   ·   优化前 {}   ·   优化后 {}",
            self.caption(&f.before, i),
            self.caption(&f.after, i)
        ));
        seek.then_some(t as u32)
    }
}

impl Review {
    pub(in crate::studio) fn local_overlay(&mut self) {
        self.metric = Metric::Local;
    }
    pub(super) fn diagnostics(&mut self, ui: &mut Ui, r: &Report, tick: u32) -> Option<u32> {
        let mut seek = None;
        let i = self.camera;
        let f = r.frames.get(tick as usize)?;
        ui.horizontal_wrapped(|ui| {
            for m in [
                Metric::Overview,
                Metric::Local,
                Metric::Continuity,
                Metric::Intensity,
            ] {
                if hit(
                    ui.selectable_label(self.metric == m, m.label())
                        .on_hover_text(m.explanation()),
                    m.label(),
                ) {
                    if m == Metric::Local {
                        self.local_overlay()
                    } else {
                        self.metric = m;
                    }
                }
            }
            let label = match self.metric {
                Metric::Overview => None,
                Metric::Local => Some("同层峰值"),
                Metric::Continuity => Some("最弱轮廓"),
                Metric::Intensity => Some("亮度峰值"),
            };
            if let Some(name) = label
                && hit(ui.button(name), name)
            {
                seek = self.metric.jump(r, i);
            }
            ui.separator();
            for metric in [Metric::Local, Metric::Continuity, Metric::Intensity] {
                let alert = match metric {
                    Metric::Continuity => {
                        metric.value(&f.after, i) + 0.05 < metric.value(&f.before, i)
                    }
                    Metric::Local => metric.value(&f.after, i) > 0.25,
                    _ => false,
                };
                let text = metric.caption(&f.after, i);
                if alert {
                    ui.colored_label(RED, text);
                } else {
                    ui.label(text);
                };
            }
            if f.after.over > 0. && self.metric != Metric::Overview {
                ui.colored_label(GOLD, format!("超预算 +{:.1}", f.after.over));
            }
            let bad = r
                .brushes
                .iter()
                .enumerate()
                .filter_map(|(index, b)| {
                    let issue = if b.stale {
                        "来源改变"
                    } else if b.missing > 0 {
                        "点缺失"
                    } else if b.unsupported > 0 {
                        "部分属性不支持"
                    } else {
                        return None;
                    };
                    Some(format!("层 {} · {issue}", index + 1))
                })
                .collect::<Vec<_>>();
            if !bad.is_empty() {
                ui.colored_label(GOLD, format!("请检查 {} 层", bad.len()))
                    .on_hover_text(bad.join("\n"));
            }
        });
        seek
    }
}
