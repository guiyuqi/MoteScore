//! A dot marks the physical event. Drag the bar, leaving the dot fixed.
//! All changes are previewed until release, then committed as one undo step.
use super::*;
use crate::studio::key_selection::Span;
use egui::{Align2, FontId, Pos2, pos2, vec2};

const GOLD: Color32 = Color32::from_rgb(255, 196, 93);
const ROW: f32 = 21.;
pub(super) struct Retime {
    target: Target,
    index: usize,
    press: u32,
    old: i32,
    delta: i32,
}

#[derive(Clone, Copy)]
struct Bar<'a> {
    x: &'a Instance,
    index: usize,
    rect: Rect,
    physical: u32,
}
fn layout<'a>(ed: &Inspector, r: &'a SimulationReport, view: Span, rect: Rect) -> Vec<Bar<'a>> {
    let px = |t| view.x(t, rect.left(), rect.width());
    let mut rows = vec![rect.left() - 3.; ((rect.height() - 21.) / ROW).floor().max(1.) as usize];
    let mut bars = Vec::new();
    let selected = ed.selected_glyph(r).map(|(i, _)| i);
    // Keep visible bars in their own lanes across clicks. Reveal an
    // otherwise occluded selection in the final lane if all slots are in use.
    for (index, x) in r.instances.iter().enumerate() {
        if !ed.same_rule(r, x) || (ed.art.solo && selected != Some(index)) {
            continue;
        }
        let physical = r.tracks[x.track].events[x.event].tick;
        if x.end < view.first || x.start > view.end {
            continue;
        }
        let start = px(x.start).clamp(rect.left(), rect.right() - 5.);
        let end = px(x.end.saturating_add(1)).clamp(start + 5., rect.right());
        let left = start.min(px(physical).max(rect.left()));
        let i = if let Some(i) = rows.iter().position(|&prev| prev + 2. <= left) {
            i
        } else if Some(index) == selected {
            let last = rows.len() - 1;
            let y = rect.top() + 22. + ROW * last as f32;
            bars.retain(|bar: &Bar<'_>| bar.rect.top() != y || bar.rect.right() + 2. <= left);
            last
        } else {
            continue;
        };
        rows[i] = end;
        let y = rect.top() + 22. + ROW * i as f32;
        bars.push(Bar {
            x,
            index,
            physical,
            rect: Rect::from_min_max(pos2(start, y), pos2(end, y + ROW - 3.)),
        });
    }
    bars
}
impl Studio {
    pub(in crate::studio::contact::independent) fn ensemble_lane(
        &mut self,
        ui: &Ui,
        rect: Rect,
        response: &egui::Response,
    ) {
        if rect.width() < 10. {
            return;
        }
        let (rect, spatial_input) = self.spatial_lane(ui, rect, response);
        let rect = self.guidance_band(ui, rect, response);
        let Some(r) = self.effect.simulation_report() else {
            return;
        };
        let ed = &mut self.contact.physics;
        let Some(b) = self.effect.event_binding(ed.emitter, ed.art.binding) else {
            return;
        };
        let view = self.tools.view;
        let px = |t| view.x(t, rect.left(), rect.width());
        let time = |p: Pos2| view.time(p.x, rect.left(), rect.width());
        let paint = ui.painter_at(rect);
        let (pos, pressed, down, cancel, toggle) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.modifiers.command,
            )
        });
        let bars = layout(ed, r, view, rect);
        let over = pos.and_then(|p| bars.iter().find(|bar| bar.rect.contains(p)));
        let mut jump = None;
        let mut commit = None;
        if cancel || self.contact.cancelled || spatial_input {
            ed.art.ensemble.retime = None;
        } else if pressed
            && response.is_pointer_button_down_on()
            && !toggle
            && let Some(bar) = over
            && let Some(target) = ed.local_target(bar.x)
        {
            let old = target.transform(&b.score).map_or(0, |a| a.delay);
            ed.art.ensemble.retime = Some(Retime {
                target,
                index: bar.index,
                press: time(pos.unwrap()),
                old,
                delta: 0,
            });
            self.running = false;
        }
        let mut drag = ed.art.ensemble.retime.take();
        if !cancel && !self.contact.cancelled && !spatial_input {
            if let Some(d) = &mut drag
                && let Some(x) = r.instances.get(d.index)
                && ed.local_target(x).as_ref() == Some(&d.target)
                && let Some(p) = pos
            {
                let physical = r.tracks[x.track].events[x.event].tick;
                let raw = x.signed_delay() + b.delay as i32;
                let delta = time(p) as i32 - d.press as i32;
                // A negative combined offset may already be clamped by the
                // hit. Moving right should respond on the first tick.
                d.delta = if delta > 0 {
                    delta - raw.min(0)
                } else {
                    delta.max(-raw.max(0))
                };
                d.delta = d.delta.clamp(-256 - d.old, 256 - d.old);
                if !down && response.drag_stopped() && d.delta != 0 {
                    let mut next = b.clone();
                    if let Some(a) = d.target.transform_mut(&mut next.score) {
                        a.delay = d.old + d.delta;
                        commit = Some(next);
                        artwork::choose_instance(ed, r, x);
                        jump = Some(physical + (raw + d.delta).max(0) as u32);
                    } else {
                        self.message = "本规则最多 1024 个局部修改。".into();
                    }
                }
            } else if response.dragged()
                && let Some(p) = pos
            {
                jump = Some(time(p));
            }
            if response.clicked()
                && let Some(p) = pos
            {
                if let Some(bar) = over {
                    ed.pick_local(r, bar.x, toggle);
                    if !toggle {
                        jump = Some(bar.x.start);
                        if b.clip.is_some() && clip::double_tap(response, bar.index as u32) {
                            ed.art.open_clip = true;
                        }
                    }
                } else {
                    jump = Some(time(p));
                }
            }
        }
        let active = ed.selected_glyph(r).map(|(i, _)| i);
        for bar in &bars {
            let x = bar.x;
            let selected = active == Some(bar.index);
            let marked = ed.art.ensemble.marked(&x.key);
            let grouped =
                active.is_some_and(|i| x.group.is_some() && x.group == r.instances[i].group);
            let shifted = drag.as_ref().filter(|d| {
                d.index == bar.index || (d.target.group.is_some() && x.group == d.target.group)
            });
            let mut band = bar.rect;
            let mut text = format!("#{} · {}t", x.track, x.start);
            let tint = if let Some(d) = shifted.filter(|d| d.delta != 0) {
                let at = bar.physical + (x.signed_delay() + b.delay as i32 + d.delta).max(0) as u32;
                band = band.translate(vec2(px(at) - px(x.start), 0.));
                text = format!("#{} · {}t", x.track, at);
                GOLD
            } else if marked {
                GOLD
            } else if selected {
                MINT
            } else if grouped {
                Color32::from_rgb(94, 180, 255)
            } else {
                DIM
            };
            let y = band.center().y;
            let trigger = pos2(px(bar.physical), y);
            paint.line_segment([trigger, band.left_center()], (1.3, GOLD));
            paint.rect_filled(
                band,
                3.,
                tint.gamma_multiply(if selected || marked { 0.85 } else { 0.52 }),
            );
            paint.circle_filled(trigger, 3., GOLD);
            if band.width() > 25. {
                let short = format!("#{}", x.track);
                paint.with_clip_rect(band.intersect(rect)).text(
                    band.left_center() + vec2(5., 0.),
                    Align2::LEFT_CENTER,
                    if band.width() > 84. { text } else { short },
                    FontId::monospace(12.),
                    if selected || marked {
                        Color32::BLACK
                    } else {
                        Color32::WHITE
                    },
                );
            }
            if x.clipped > 0 || x.contested > x.saved || x.emitted == 0 {
                paint.vline(band.right() - 1., band.y_range(), (2.5, GOLD));
            }
            #[cfg(test)]
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::new(("score_row", x.key.as_str())), bar.rect)
            });
        }
        if let Some(bar) = over
            && !down
        {
            response.clone().on_hover_text(format!(
                "粒子 #{} · 触发 {}t · 绘制 {}–{}t · {} 点\n拖动错拍，Ctrl 多选，双击编辑源片段",
                bar.x.track, bar.physical, bar.x.start, bar.x.end, bar.x.emitted
            ));
        }
        if view.contains(self.tick) {
            paint.vline(px(self.tick), rect.y_range(), (1.5, MINT));
        }
        if down {
            ed.art.ensemble.retime = drag;
        }
        if let Some(b) = commit {
            self.store_event_binding(b);
        }
        if let Some(t) = jump {
            self.jump(t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
        }
    }
}
