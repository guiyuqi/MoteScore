//! The continuity inspector replaces drag-to-retime with a read-only risk
//! overview. Compressing long shots keeps the most severe tick in each bin.
use super::guard::{Risk, Summary};
use super::*;
use egui::{Align2, FontId, pos2};

impl Desk {
    pub(in crate::studio::pen) fn tracks(
        &mut self,
        app: &mut Studio,
        ui: &Ui,
        response: &Response,
        bar: Rect,
        rows: impl Iterator<Item = usize>,
    ) {
        self.bind(app);
        let area = response.rect;
        let paint = ui.painter_at(area);
        let strips = paint.with_clip_rect(bar);
        let view = app.tools.view;
        let x = |tick: u32| view.x(tick, bar.left(), bar.width());
        let step = view.len().div_ceil(bar.width().max(1.) as u32) as usize;
        let width = bar.width() / (view.len() - 1).max(1) as f32;
        let pointer = response
            .hover_pos()
            .or_else(|| response.interact_pointer_pos());
        let click = response.clicked_by(egui::PointerButton::Primary);
        let scrub = response.dragged_by(egui::PointerButton::Primary);
        let fx = self.trial.as_ref().map_or(&app.effect, |t| &t.effect);
        let source = cadence::read(&app.doc["emitters"][self.layer]);
        let pending = self.pending(source.screen.as_deref());
        let mut jump = None;
        let mut switch = None;
        let mut tooltip = None;
        if let Some(pos) = pointer
            && pos.x >= bar.left()
            && (scrub || (click && pos.y < area.top() + 20.))
        {
            jump = Some((view.time(pos.x, bar.left(), bar.width()), None));
        }
        for (row, index) in rows.enumerate() {
            let layer = &app.doc["emitters"][index];
            let selected = index == self.layer;
            let y = area.top() + 30. + 20. * row as f32;
            let line = Rect::from_min_max(pos2(area.left(), y - 10.), pos2(area.right(), y + 10.));
            let hover = pointer.filter(|p| line.contains(*p));
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    egui::Id::new(("assembly", format!("风险轨道{index}"))),
                    line,
                )
            });
            if selected || hover.is_some() {
                paint.rect_filled(
                    line,
                    0.,
                    MINT.gamma_multiply(if selected { 0.11 } else { 0.06 }),
                );
            }
            let caption = paint.with_clip_rect(Rect::from_min_max(
                line.left_top(),
                pos2(bar.left() - 4., line.bottom()),
            ));
            caption.text(
                pos2(area.left() + 6., y),
                Align2::LEFT_CENTER,
                layer_name(layer).chars().take(8).collect::<String>(),
                FontId::proportional(12.),
                if selected { MINT } else { DIM },
            );
            let original = cadence::read(layer);
            let target = if selected {
                Some(&self.draft)
            } else {
                original.screen.as_deref()
            };
            let output = stats(fx, layer["id"].as_str().unwrap()).filter(|s| {
                !s.frames.is_empty() && (!selected || !pending || self.trial.is_some())
            });
            if let Some(pos) = hover
                && click
            {
                if !selected {
                    switch = Some(index);
                }
                if pos.x >= bar.left() {
                    jump = Some((view.time(pos.x, bar.left(), bar.width()), None));
                }
            }
            if self.tab == Tab::Segments
                && let Some(report) = output
            {
                for p in &report.phases {
                    if p.end <= view.first || p.start > view.end {
                        continue;
                    }
                    let start = x(p.start.max(view.first)) - width * 0.5;
                    let end = x((p.end - 1).min(view.end)) + width * 0.5;
                    let r =
                        Rect::from_min_max(pos2(start, y - 9.), pos2(end.max(start + 1.), y - 6.));
                    strips.rect_filled(r, 0., segment::color(p.policy));
                }
            }
            let (Some(report), Some(target)) = (output, target) else {
                strips.text(
                    pos2(bar.left() + 6., y),
                    Align2::LEFT_CENTER,
                    if selected && pending {
                        "待试算"
                    } else {
                        "未分析"
                    },
                    FontId::proportional(12.),
                    DIM,
                );
                continue;
            };
            if let Some(pos) = hover
                && pos.x < bar.left()
            {
                tooltip = Some(format!("{} · 点击定位最严重的风险", layer_name(layer)));
                if click {
                    let summary = Summary::scan(report, target, app.tick as usize);
                    if let Some(i) = summary.worst[0] {
                        jump = Some((i as u32, Some(report.frames[i].camera)));
                    }
                }
            }
            let start = view.first as usize;
            let end = ((view.end + 1) as usize).min(report.frames.len());
            let Some(part) = report.frames.get(start..end) else {
                continue;
            };
            for (bin, subset) in part.chunks(step).enumerate() {
                let Some((offset, f)) = subset
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.active)
                    .max_by(|(_, a), (_, b)| Risk::compare(a, b, target))
                else {
                    continue;
                };
                let i = start + bin * step;
                let left = x(i as u32) - width * 0.5;
                let right = left + width * subset.len() as f32;
                let risk = Risk::of(f, target);
                let height = match risk {
                    Risk::Clear => 1.5 + 2. * (f.longest_px / target.max_break_px).min(1.) as f32,
                    Risk::Persistent => 4.5,
                    Risk::Long => 6.,
                    Risk::Vanished => 8.,
                };
                let color =
                    risk.color()
                        .gamma_multiply(if risk == Risk::Clear { 0.52 } else { 1. });
                strips.rect_filled(
                    Rect::from_min_max(pos2(left, y - height), pos2(right, y + height)),
                    0.,
                    color,
                );
                if let Some(pos) = hover.filter(|p| p.x >= bar.left() && p.x <= bar.right()) {
                    let t = view.time(pos.x, bar.left(), bar.width()) as usize;
                    if (i..i + subset.len()).contains(&t) {
                        let tick = i + offset;
                        tooltip = Some(format!(
                            "{} · 第 {tick} 刻 · {}\n{} {:.1} px · 持续 {} 刻",
                            layer_name(layer),
                            risk.label(),
                            target.cameras[f.camera].name,
                            f.longest_px,
                            f.missing_ticks
                        ));
                        if click {
                            jump = Some((tick as u32, (f.longest_px > 0.).then_some(f.camera)));
                        }
                    }
                }
            }
        }
        if view.contains(app.tick) {
            paint.vline(x(app.tick), area.y_range(), (1.5, GOLD));
        }
        if let Some(text) = tooltip {
            response.clone().on_hover_text_at_pointer(text);
        }
        if let Some(index) = switch {
            if self.block_switch(app) {
                return;
            }
            app.edit_pen_layer(index);
            self.reset(app);
        }
        if let Some((tick, camera)) = jump {
            self.locate(app, tick, camera);
        }
    }
}
