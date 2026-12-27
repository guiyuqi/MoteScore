//! Screen-space review. Only the open lens page projects dots. An alternative
//! is ephemeral and cannot enter the document before the user applies it.
use super::*;
use egui::{Align2, FontId, Sense, vec2};
use mcfx::effect::{contact::independent::SpatialSuggestion, focus::View};

pub(super) struct Comparison {
    source: EventGroup,
    slot: (usize, usize),
    tick: u32,
    views: Vec<View>,
    centers: Vec<(usize, V)>,
    radii: Vec<f64>,
    options: Vec<SpatialSuggestion>,
    selected: Option<usize>,
}
struct Tile<'a> {
    frame: &'a SpatialFrame,
    lens: &'a View,
    index: usize,
    proposal: Option<&'a SpatialSuggestion>,
    dots: &'a [(V, V)],
}
impl Tile<'_> {
    fn show(&self, ui: &mut Ui, w: f32, selected: bool) -> bool {
        let aspect = self.lens.aspect as f32;
        let h = (w / aspect).clamp(50., 108.);
        let (rect, click) = ui.allocate_exact_size(vec2(w, h + 18.), Sense::click());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4., Color32::from_rgb(11, 24, 37));
        let field = Rect::from_center_size(
            rect.center() + vec2(0., 9.),
            vec2(w.min(h * aspect), h.min(w / aspect)),
        );
        let cloud = p.with_clip_rect(field.intersect(rect).intersect(ui.clip_rect()));
        let project = |v| {
            self.lens.project(v).map(|([x, y], k)| {
                (
                    field.center() + vec2(x as f32, -y as f32) * field.size() * 0.5,
                    k as f32 * field.height() * 0.5,
                )
            })
        };
        for &(v, rgb) in self.dots {
            if let Some((a, _)) = project(v) {
                let [r, g, b] = rgb.map(|c| (255. * c) as u8);
                cloud.circle_filled(a, 1.3, Color32::from_rgb(r, g, b));
            }
        }
        let pair = self.frame.pair[self.index];
        for ((id, pos), rad) in self.frame.centers.iter().zip(&self.frame.radii) {
            if let Some((a, k)) = project(*pos) {
                let tint =
                    if pair.is_some_and(|p| p.contains(id)) && self.frame.risk[self.index] > 0.35 {
                        WARN
                    } else {
                        MINT
                    };
                cloud.circle_stroke(a, (*rad as f32 * k).clamp(2., 256.), (1., tint));
            }
        }
        if let Some(s) = self.proposal {
            for &(_, pos) in &s.centers {
                if let Some((a, _)) = project(pos) {
                    cloud.circle_filled(a, 2.4, Color32::from_rgb(113, 180, 255));
                }
            }
        }
        let score = self.frame.risk[self.index];
        let label = self.proposal.map_or_else(
            || format!("{:.0}", score * 100.),
            |s| format!("{:.0} → {:.0}", score * 100., s.risk[self.index] * 100.),
        );
        let tint = if score > 0.35 { WARN } else { MINT };
        p.text(
            rect.left_top() + vec2(5., 2.),
            Align2::LEFT_TOP,
            self.lens.name.chars().take(4).collect::<String>(),
            FontId::proportional(11.),
            Color32::WHITE,
        );
        p.text(
            rect.right_top() + vec2(-5., 2.),
            Align2::RIGHT_TOP,
            label,
            FontId::proportional(11.),
            tint,
        );
        if selected || click.hovered() {
            p.rect_stroke(rect, 4., (1., MINT), egui::StrokeKind::Inside);
        }
        hit(
            click.on_hover_text(format!(
                "{} · 同刻遮挡 {:.0} · 余辉 {:.0} · {} 个中心出画",
                self.lens.name,
                score * 100.,
                self.frame.glow[self.index] * 100.,
                self.frame.clipped[self.index]
            )),
            &format!("空间机位{}", self.index),
        )
    }
}

impl InspectorView<'_> {
    fn worst(&self, group: &EventGroup, frame: &SpatialFrame, lens: usize) -> Option<u32> {
        let r = self.effect.simulation_report()?;
        let end = r
            .instances
            .iter()
            .filter(|x| {
                x.group == Some(self.group)
                    && x.binding == self.slot.1
                    && r.tracks[x.track].emitter == self.slot.0
            })
            .map(|x| x.end)
            .max()?
            .min(self.effect.preview_duration().saturating_sub(1));
        let n = end.saturating_sub(frame.start);
        let stride = (n as usize).div_ceil(64).max(1);
        let mut times = (frame.start..=end).step_by(stride).collect::<Vec<_>>();
        times.extend(
            group
                .keys
                .iter()
                .map(|k| frame.start + k.tick)
                .filter(|&t| t <= end),
        );
        times.push(end);
        times.sort_unstable();
        times.dedup();
        times
            .into_iter()
            .filter_map(|t| {
                let f = self
                    .effect
                    .spatial_frame(self.slot.0, self.slot.1, self.group, t)?;
                (f.risk[lens] > 0.).then_some((t, f.risk[lens]))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(t, _)| t)
    }
    pub(super) fn views(
        &self,
        ui: &mut Ui,
        state: &mut Desk,
        group: &mut EventGroup,
        frame: &SpatialFrame,
    ) -> Option<u32> {
        let lenses = self.effect.spatial_views();
        if lenses.is_empty() {
            return None;
        }
        if state.comparison.as_ref().is_some_and(|c| {
            c.tick != self.tick
                || c.slot != self.slot
                || c.source != *group
                || c.centers != frame.centers
                || c.radii != frame.radii
                || c.views != lenses
        }) {
            state.comparison = None;
        }
        let mut jump = None;
        state.lens = state.lens.min(lenses.len() - 1);
        let i = state.lens;
        let mut dots = Vec::new();
        for &(id, _) in frame.centers.iter().take(128) {
            dots.extend(
                self.effect
                    .event_samples(id, self.tick)
                    .into_iter()
                    .take(1024 - dots.len())
                    .map(|(p, c, _)| (p, c)),
            );
            if dots.len() >= 1024 {
                break;
            }
        }
        let mut apply = None;
        ui.horizontal_wrapped(|ui| {
            if hit(
                ui.add_enabled(frame.centers.len() >= 2, egui::Button::new("尝试改善构图"))
                    .on_hover_text("在这一刻比较候选方案。选择后点应用才会写入整簇。"),
                "尝试改善构图",
            ) {
                state.comparison = Some(Comparison {
                    source: group.clone(),
                    slot: self.slot,
                    tick: self.tick,
                    views: lenses.clone(),
                    centers: frame.centers.clone(),
                    radii: frame.radii.clone(),
                    options: self.effect.spatial_suggestions(
                        self.slot.0,
                        self.slot.1,
                        self.group,
                        self.tick,
                    ),
                    selected: Some(0),
                });
            }
            hit(ui.checkbox(&mut state.magnify, "单机位"), "放大机位");
        });
        if frame.centers.len() < 2 {
            ui.small("至少两个成员同时在场才可比较，请拖动主轨。");
        }
        if let Some(c) = &mut state.comparison {
            if c.options.is_empty() {
                ui.small("当前没有可用方案，试试改变选取时刻或手动调整高度。");
            } else {
                ui.horizontal_wrapped(|ui| {
                    hit(
                        ui.selectable_value(&mut c.selected, None, "原构图"),
                        "原构图",
                    );
                    for (index, s) in c.options.iter().enumerate() {
                        hit(
                            ui.selectable_value(&mut c.selected, Some(index), &s.name),
                            &format!("备选构图{index}"),
                        );
                    }
                });
            }
        }
        let suggestion = state
            .comparison
            .as_ref()
            .and_then(|c| c.options.get(c.selected?));
        if let Some(s) = suggestion {
            ui.small("蓝点为建议位置。应用将替换整簇空间键，保留物理事件。");
            if group.keys.is_empty() {
                ui.colored_label(WARN, "当前动画将近似转换为空间键。");
            }
            if button(ui, "应用此构图") {
                apply = Some(s.keys.clone());
            }
        }
        let gap = ui.spacing().item_spacing.x;
        let width = ui.available_width();
        let columns = if state.magnify || width < 214. { 1 } else { 2 };
        let width = (width - gap * (columns - 1) as f32) / columns as f32;
        for (row, views) in lenses.chunks(columns).enumerate() {
            if state.magnify && row != i {
                continue;
            }
            ui.horizontal(|ui| {
                for (j, lens) in views.iter().enumerate() {
                    let index = row * columns + j;
                    let tile = Tile {
                        frame,
                        lens,
                        index,
                        proposal: suggestion,
                        dots: &dots,
                    };
                    if tile.show(ui, width, index == i) {
                        state.lens = index;
                    }
                }
            });
        }
        if state.comparison.is_some() && button(ui, "退出对照") {
            state.comparison = None;
        }
        if let Some(keys) = apply {
            group.keys = keys;
            state.comparison = None;
        }
        ui.horizontal_wrapped(|ui| {
            if state.magnify {
                for (idx, lens) in lenses.iter().enumerate() {
                    ui.selectable_value(&mut state.lens, idx, &lens.name);
                }
            }
            ui.label(format!(
                "{} · 余辉风险 {:.0} · 出画 {}",
                lenses[i].name,
                100. * frame.glow[i],
                frame.clipped[i]
            ));
        });
        if let Some(pair) = frame.pair[i]
            && frame.risk[i] > 0.35
            && let Some(r) = self.effect.simulation_report()
        {
            let [a, b] = pair.map(|id| r.instances[id].track);
            ui.colored_label(WARN, format!("重叠最多 · 粒子 #{a} 与 #{b}"));
        }
        if button(ui, "定位遮挡峰值") {
            jump = self.worst(group, frame, i);
            state.comparison = None;
            ui.data_mut(|d| {
                d.insert_temp(
                    ui.id().with(("spatial_peak", i, self.group)),
                    jump.is_none(),
                )
            });
        }
        if ui.data(|d| d.get_temp::<bool>(ui.id().with(("spatial_peak", i, self.group))))
            == Some(true)
            && frame.risk[i] == 0.
        {
            ui.small("抽查帧中未发现同刻遮挡。");
        }
        ui.small("风险分 0–100，越低越好。按本簇中心与半径估算，不代表像素比例。机位在「视觉焦点」中设置。");
        jump
    }
}
