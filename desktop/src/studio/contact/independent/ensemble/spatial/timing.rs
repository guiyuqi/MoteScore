//! One additional row above the member bars. Never move the physical event.
//! Dragging a key previews its new time until release.
use super::*;
use egui::{Pos2, pos2, vec2};

pub(super) struct Slide {
    group: usize,
    start: u32,
    from: Option<u32>,
    to: u32,
}

impl Studio {
    pub(in crate::studio::contact::independent::ensemble) fn spatial_lane(
        &mut self,
        ui: &Ui,
        rect: Rect,
        response: &egui::Response,
    ) -> (Rect, bool) {
        let ed = &mut self.contact.physics;
        let Some(r) = self.effect.simulation_report() else {
            return (rect, false);
        };
        let Some(g) = ed
            .selected_glyph(r)
            .and_then(|(_, x)| x.group)
            .filter(|_| ed.art.ensemble.space())
        else {
            ed.art.ensemble.spatial.slide = None;
            return (rect, false);
        };
        let Some(b) = self.effect.event_binding(ed.emitter, ed.art.binding) else {
            return (rect, false);
        };
        let Some(group) = b.score.groups.get(g) else {
            return (rect, false);
        };
        let Some(start) = self
            .effect
            .spatial_handles(ed.emitter, ed.art.binding, g, self.tick)
            .map(|s| s.start)
        else {
            return (rect, false);
        };
        let Some(last) = (self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1)
            .checked_sub(start)
        else {
            return (rect, false);
        };
        let last = last.min(LAST);
        let paint = ui.painter_at(rect);
        let view = self.tools.view;
        let center = rect.top() + 29.;
        let band = Rect::from_min_size(pos2(rect.left(), center - 9.), vec2(rect.width(), 18.));
        let bars = Rect::from_min_max(rect.min + vec2(0., 18.), rect.max);
        let px = |n: u32| view.x(start + n, rect.left(), rect.width());
        let time = |p: Pos2| {
            view.time(p.x, rect.left(), rect.width())
                .saturating_sub(start)
                .min(last)
        };
        paint.rect_filled(band, 3., Color32::from_rgb(30, 47, 62));
        let (pos, begin, down, cancel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let current = pos.filter(|p| band.contains(*p));
        let over = current.and_then(|p| {
            group
                .keys
                .iter()
                .map(|k| (k.tick, (px(k.tick) - p.x).abs()))
                .filter(|&(t, d)| d <= 7. && t <= last && view.contains(start + t))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(t, _)| t)
        });
        let desk = &mut ed.art.ensemble.spatial;
        if cancel || self.contact.cancelled {
            desk.slide = None;
        } else if let Some(p) = current
            && begin
            && response.is_pointer_button_down_on()
        {
            desk.slide = Some(Slide {
                group: g,
                start,
                from: over,
                to: over.unwrap_or_else(|| time(p)),
            });
            self.running = false;
        }
        let mut drag = desk
            .slide
            .take()
            .filter(|d| d.group == g && d.start == start);
        let captured = drag.is_some() || (current.is_some() && response.clicked());
        let mut jump = None;
        let mut commit = None;
        if let Some(d) = &mut drag
            && let Some(p) = pos
        {
            d.to = match d.from {
                Some(from)
                    if response.clicked()
                        || ui.input(|i| {
                            i.pointer.press_origin().is_some_and(|s| s.distance(p) < 2.)
                        }) =>
                {
                    from
                }
                _ => time(p),
            };
            if !down
                && let Some(from) = d.from
                && d.to != from
                && response.drag_stopped()
            {
                let mut next = b.clone();
                if relocate(&mut next.score.groups[g], from, d.to, &mut self.message) {
                    commit = Some(next);
                    jump = Some(start + d.to);
                }
            } else if d.from.is_none() || !down {
                jump = Some(start + d.to);
            }
        }
        let mark = |t: u32, tint, size: f32| {
            let p = pos2(px(t), center);
            paint.add(egui::Shape::convex_polygon(
                vec![
                    p - vec2(0., size),
                    p + vec2(size, 0.),
                    p + vec2(0., size),
                    p - vec2(size, 0.),
                ],
                tint,
                egui::Stroke::new(1_f32, Color32::BLACK),
            ));
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(("space_key", t)), p));
        };
        for k in &group.keys {
            if k.tick > last || !view.contains(start + k.tick) {
                continue;
            }
            let color = if self.tick == start + k.tick || over == Some(k.tick) {
                WARN
            } else {
                MINT
            };
            mark(k.tick, color, 6.);
        }
        if let Some(d) = &drag
            && d.from.is_some()
            && d.from != Some(d.to)
        {
            let occupied = group.keys.iter().any(|k| k.tick == d.to);
            mark(
                d.to,
                if occupied {
                    Color32::LIGHT_RED
                } else {
                    Color32::WHITE
                },
                7.,
            );
            paint.text(
                pos2(px(d.to), band.bottom()),
                egui::Align2::CENTER_TOP,
                if occupied {
                    "已占用".into()
                } else {
                    format!("+{}t", d.to)
                },
                egui::FontId::monospace(12.),
                Color32::WHITE,
            );
        }
        if group.keys.is_empty() {
            paint.text(
                band.left_center() + vec2(6., 0.),
                egui::Align2::LEFT_CENTER,
                "空间造型 · 按 K 记录首键",
                egui::FontId::proportional(12.),
                MINT,
            );
        }
        if current.is_some() && !down {
            response.clone().on_hover_text(if let Some(t) = over {
                format!("造型键 +{t}t · 单击定位，拖动改时刻")
            } else {
                "空间轨 · 单击定位，按 K 写键".into()
            });
        }
        if down {
            desk.slide = drag;
        }
        if let Some(value) = commit {
            self.store_spatial_binding(value);
        }
        if let Some(t) = jump {
            self.jump(t);
        }
        (bars, captured)
    }
}
