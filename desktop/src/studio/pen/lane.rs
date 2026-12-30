//! Three phase bars retain absolute tick positions. Drag previews are local;
//! only the final released interval goes into the effect and undo history.
use super::*;
use egui::{Align2, FontId, pos2, vec2};
use mcfx::effect::stroke::Write;

pub(super) struct Drag {
    index: usize,
    old: Write,
    draft: Write,
    origin: u32,
    trim: bool,
    marker: Option<(u32, bool)>,
}

#[derive(Default)]
pub(super) struct Scroll {
    selected: Option<usize>,
    top: usize,
}

pub(super) fn read(layer: &Value) -> Write {
    serde_json::from_value(layer["source"]["settings"]["write"].clone()).unwrap_or_default()
}

// A tightly cropped repeating window follows its writing interval. Keep
// independently keyed schedules, custom tails, and cadence as authored.
pub(super) fn retime(layer: &mut Value, next: &Write, duration: u32) {
    let old = read(layer);
    let schedule = &mut layer["schedule"];
    let end = |w: &Write| (w.start + w.duration + w.hold + w.fade).min(duration);
    if schedule["type"] == "repeating"
        && schedule["start_tick"] == old.start
        && schedule["end_tick"] == end(&old)
        && old.fade + old.hold > 0
        && next.start < duration
    {
        schedule["start_tick"] = json!(next.start);
        schedule["end_tick"] = json!(if next.hold + next.fade > 0 {
            end(next)
        } else {
            duration
        });
    }
    layer["source"]["settings"]["write"] = json!(next);
}

impl Studio {
    pub(in crate::studio) fn pen_lane(&mut self, ui: &mut Ui, height: f32, duration: u32) {
        self.time_tools(ui, duration - 1, false);
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        hit(response.clone(), "书写时间轴");
        let paint = ui.painter_at(r);
        if r.width() < 160. {
            return;
        }
        paint.rect_filled(r, 5., INK);
        let bar = Rect::from_min_max(
            r.left_top() + vec2(116., 0.),
            r.right_bottom() - vec2(10., 0.),
        );
        self.tools.wheel(ui, r);
        if self.pen.appearance_tracks() {
            let mut desk = std::mem::take(&mut self.pen.appearance);
            desk.tracks(self, ui, &response, bar, duration);
            self.pen.appearance = desk;
            return;
        }
        if self.pen.mode == Mode::Edit && self.pen.page == Page::Motion {
            let mut desk = std::mem::take(&mut self.pen.motion);
            desk.tracks(self, ui, &response, bar, duration);
            self.pen.motion = desk;
            return;
        }
        let view = self.tools.view;
        let x = |t| view.x(t, bar.left(), bar.width());
        let t = |p: Pos2| view.time(p.x, bar.left(), bar.width());
        let risks = self.pen.risk_tracks();
        let links = self.pen.mode == Mode::Edit && self.pen.page == Page::Link;
        let marks = |item: &Value| {
            let settings = &item["source"]["settings"];
            settings["flex"]["keys"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|k| Some((k["tick"].as_u64()? as u32, false)))
                .chain(
                    settings["bind"]["release"]
                        .as_u64()
                        .map(|n| (n as u32, true)),
                )
                .collect::<Vec<_>>()
        };
        let labels: Vec<_> = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter_map(|(i, layer)| (layer["source"]["kind"] == KIND).then_some(i))
            .collect();
        let count = ((r.height() - 20.) / 20.).floor() as usize;
        let scroll = &mut self.pen.scroll;
        if scroll.selected != Some(self.selected) {
            scroll.selected = Some(self.selected);
            if let Some(i) = labels.iter().position(|&n| n == self.selected) {
                scroll.top = scroll.top.min(i).max((i + 1).saturating_sub(count));
            }
        }
        if response.hovered() && ui.input(|i| i.modifiers.is_none()) {
            let dy = ui.input(|i| i.raw_scroll_delta.y);
            if dy.abs() > 0.01 {
                scroll.top = scroll
                    .top
                    .saturating_add_signed(if dy > 0. { -1 } else { 1 });
            }
        }
        scroll.top = scroll.top.min(labels.len().saturating_sub(count));
        let first = scroll.top;
        let items = labels.iter().skip(first).take(count).copied();
        let font = FontId::proportional(12.);
        paint.text(
            r.left_top() + vec2(6., 10.),
            Align2::LEFT_CENTER,
            format!(
                "{}   {}/{}",
                if risks { "风险" } else { "笔触" },
                (first + count).min(labels.len()),
                labels.len()
            ),
            font.clone(),
            DIM,
        );
        let step = view.len().div_ceil(((bar.width() / 65.) as u32).max(1));
        for n in (view.first..=view.end).step_by(step as usize) {
            paint.vline(x(n), r.y_range(), (1., Color32::from_white_alpha(25)));
            paint.text(
                pos2(x(n), r.top() + 10.),
                Align2::CENTER_CENTER,
                n,
                font.clone(),
                DIM,
            );
        }
        if labels.is_empty() {
            paint.text(
                bar.center(),
                Align2::CENTER_CENTER,
                "拖动落笔后，在这里编排书写时间",
                font.clone(),
                MINT,
            );
        }
        if risks {
            self.pen.timing = None;
            let mut desk = std::mem::take(&mut self.pen.screen);
            desk.tracks(self, ui, &response, bar, items);
            self.pen.screen = desk;
            return;
        }
        let camera = ui.input(|i| i.focused && !i.key_pressed(egui::Key::Escape));
        let press = ui.input(|i| i.pointer.primary_pressed()) && response.contains_pointer();
        let mouse = response.interact_pointer_pos();
        let mut scrub = false;
        if camera
            && press
            && let Some(p) = mouse
        {
            let row = if p.y >= r.top() + 20. {
                items.clone().nth(((p.y - r.top() - 20.) / 20.) as usize)
            } else {
                None
            };
            if let Some(index) = row {
                let old = read(&self.doc["emitters"][index]);
                self.edit_pen_layer(index);
                if p.x < bar.left() {
                    self.jump(old.start);
                } else {
                    let end = x(old.start + old.duration);
                    if links {
                        let marker = marks(&self.doc["emitters"][index])
                            .into_iter()
                            .filter(|&(t, _)| (x(t) - p.x).abs() < 8.)
                            .min_by_key(|&(t, r)| (((x(t) - p.x).abs() * 100.) as u32, !r));
                        if let Some((tick, _)) = marker {
                            self.jump(tick);
                            self.pen.timing = Some(Drag {
                                index,
                                old: old.clone(),
                                draft: old,
                                origin: t(p),
                                trim: false,
                                marker,
                            });
                        } else {
                            scrub = true
                        }
                    } else if p.x >= x(old.start) - 3. && p.x <= end + 6. {
                        let trim = (p.x - end).abs() < 6.;
                        self.pen.timing = Some(Drag {
                            index,
                            origin: t(p),
                            trim,
                            marker: None,
                            draft: old.clone(),
                            old,
                        });
                    } else {
                        scrub = true;
                    }
                }
            } else if p.x >= bar.left() {
                scrub = true;
            }
        }
        let release = ui.input(|i| i.pointer.primary_released());
        if !camera || (!release && !ui.input(|i| i.pointer.primary_down())) {
            self.pen.timing = None;
        } else if let Some(d) = &mut self.pen.timing {
            if let Some(p) = mouse {
                let delta = t(p) as i32 - d.origin as i32;
                if let Some((a, _)) = d.marker {
                    d.draft.start = (a as i32 + delta).clamp(0, duration as i32 - 1) as u32;
                } else if d.trim {
                    d.draft.duration = (d.old.duration as i32 + delta).clamp(0, 72000) as u32;
                } else {
                    d.draft.start =
                        (d.old.start as i32 + delta).clamp(0, duration as i32 - 1) as u32;
                }
            }
            if release && let Some(d) = self.pen.timing.take() {
                if let Some((old, release)) = d.marker {
                    let tick = if mouse.is_none() || !response.dragged() && !response.drag_stopped()
                    {
                        old
                    } else {
                        d.draft.start
                    };
                    let settings = &mut self.doc["emitters"][d.index]["source"]["settings"];
                    if release {
                        settings["bind"]["release"] = json!(tick)
                    } else if let Some(keys) = settings["flex"]["keys"].as_array_mut()
                        && let Some(key) = keys.iter_mut().find(|k| k["tick"] == old)
                    {
                        key["tick"] = json!(tick);
                        keys.sort_by_key(|k| k["tick"].as_u64());
                    }
                    self.finish_edit();
                    self.jump(tick);
                } else if d.old != d.draft {
                    retime(&mut self.doc["emitters"][d.index], &d.draft, duration);
                    self.finish_edit();
                    self.jump((d.draft.start + d.draft.duration).min(duration - 1));
                }
            }
        } else if (scrub || response.dragged_by(egui::PointerButton::Primary))
            && let Some(p) = mouse
        {
            self.jump(t(p));
        }
        let strips = paint.with_clip_rect(bar);
        for (row, i) in items.enumerate() {
            let item = &self.doc["emitters"][i];
            let w = if let Some(d) = self
                .pen
                .timing
                .as_ref()
                .filter(|d| d.index == i && d.marker.is_none())
            {
                &d.draft
            } else {
                &read(item)
            };
            let y = r.top() + 30. + 20. * row as f32;
            let color = if i == self.selected {
                MINT
            } else {
                Color32::from_rgb(91, 149, 183)
            };
            if i == self.selected {
                paint.rect_filled(
                    Rect::from_min_max(pos2(r.left(), y - 10.), pos2(r.right(), y + 10.)),
                    0.,
                    MINT.gamma_multiply(0.09),
                );
            }
            paint.text(
                pos2(r.left() + 6., y),
                Align2::LEFT_CENTER,
                layer_name(item).chars().take(8).collect::<String>(),
                font.clone(),
                color,
            );
            let left = x(w.start);
            let end = x(w.start + w.duration);
            let hold = if w.hold + w.fade == 0 {
                bar.right()
            } else {
                x(w.start + w.duration + w.hold)
            };
            let fade = x(w.start + w.duration + w.hold + w.fade);
            for (a, b, fill) in [
                (left, end, color),
                (end, hold, color.gamma_multiply(0.35)),
                (hold, fade, GOLD.gamma_multiply(0.35)),
            ] {
                let (a, b) = (a.max(bar.left()), b.min(bar.right()));
                if b > a {
                    strips.rect_filled(
                        Rect::from_min_max(pos2(a, y - 5.), pos2(b, y + 5.)),
                        2.,
                        fill,
                    );
                }
            }
            if links {
                for (mut time, release) in marks(item) {
                    let moving = self
                        .pen
                        .timing
                        .as_ref()
                        .filter(|d| d.index == i && d.marker == Some((time, release)));
                    if let Some(d) = moving {
                        time = d.draft.start;
                    }
                    if !view.contains(time) {
                        continue;
                    }
                    let p = pos2(x(time), y);
                    if release {
                        strips.circle_filled(p, 6., GOLD);
                        strips.circle_stroke(p, 6., (1., INK));
                    } else {
                        strips.add(egui::Shape::convex_polygon(
                            vec![
                                p + vec2(0., -6.),
                                p + vec2(5., 0.),
                                p + vec2(0., 6.),
                                p - vec2(5., 0.),
                            ],
                            Color32::WHITE,
                            (1., INK),
                        ));
                    }
                    if moving.is_some() {
                        strips.text(
                            p + vec2(7., 0.),
                            Align2::LEFT_CENTER,
                            format!("{time} t"),
                            font.clone(),
                            GOLD,
                        );
                    }
                }
                continue;
            }
            if view.contains(w.start + w.duration) {
                strips.circle_filled(pos2(end, y), 4., GOLD);
            }
            if self.pen.timing.as_ref().is_some_and(|d| d.index == i) {
                strips.text(
                    pos2(end.clamp(bar.left() + 4., bar.right() - 4.), y),
                    Align2::CENTER_CENTER,
                    format!("{} – {} t", w.start, w.start + w.duration),
                    font.clone(),
                    Color32::WHITE,
                );
            }
        }
        if view.contains(self.tick) {
            paint.vline(x(self.tick), r.y_range(), (1.5, GOLD));
        }
    }
}
