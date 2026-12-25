//! Dope sheet. A bar carries keyed properties and a bounded emission window.
//! Full-length schedules stay pinned so the keys on them can still be moved.
use super::{DIM, EDGE, INK, MINT, Node, Studio, Track, animation::TRACKS, groups::groups};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
const GOLD: Color32 = Color32::from_rgb(255, 196, 93);

#[derive(Clone, Copy)]
struct TimeAxis {
    left: f32,
    width: f32,
    last: u32,
    step: u32,
    view: super::key_selection::Span,
}
impl TimeAxis {
    fn x(self, t: u32) -> f32 {
        self.view.x(t, self.left, self.width)
    }
    fn time(self, px: f32) -> u32 {
        self.view.time(px, self.left, self.width)
    }
}
pub(super) struct Slide {
    before: Vec<u8>,
    node: Node,
    targets: Vec<Node>,
    start: u32,
    key: Option<(Track, usize)>,
    old_tick: u32,
    offset: i32,
}
fn schedule(l: &Value, last: u32) -> Option<(u32, u32)> {
    let s = &l["schedule"];
    if let Some(t) = s["at_tick"].as_u64() {
        return Some((t as u32, t as u32));
    }
    let a = s["start_tick"].as_u64()? as u32;
    let b = s["end_tick"].as_u64()? as u32 - 1;
    ((a, b) != (0, last)).then_some((a, b))
}
fn move_span(doc: &mut Value, targets: &[Node], delta: i32, last: u32) -> i32 {
    let node = targets[0];
    let mut nodes = targets.to_vec();
    if !node.is_layer() {
        if node == Node::Whole {
            nodes.extend((0..groups(doc).len()).map(Node::Group));
        }
        nodes.extend(node.members(doc).into_iter().map(Node::Layer));
    }
    let (mut first, mut end) = (last, 0);
    let mut touched = false;
    for n in &nodes {
        let l = n.get(doc);
        let spans = TRACKS.iter().filter_map(|tr| {
            let keys = tr.keys(l);
            Some((
                keys.first()?["tick"].as_u64()? as u32,
                keys.last()?["tick"].as_u64()? as u32,
            ))
        });
        for (a, b) in spans.chain(schedule(l, last)) {
            touched = true;
            first = first.min(a);
            end = end.max(b);
        }
    }
    if !touched {
        return 0;
    }
    let delta = delta.clamp(-(first as i32), (last - end) as i32);
    if delta == 0 {
        return 0;
    }
    let shift = |t: &mut Value| *t = json!(t.as_i64().unwrap() + i64::from(delta));
    for n in nodes {
        let l = n.edit(doc);
        if schedule(l, last).is_some() {
            for field in ["start_tick", "end_tick", "at_tick"] {
                if let Some(v) = l["schedule"].get_mut(field) {
                    shift(v);
                }
            }
        }
        for tr in TRACKS {
            if !tr.keys(l).is_empty() {
                let mut binding = tr.editable(l);
                for k in binding["keyframes"].as_array_mut().unwrap() {
                    shift(&mut k["tick"]);
                }
                tr.replace(l, binding);
            }
        }
    }
    delta
}

impl Studio {
    fn slide_to(&mut self, drag: &mut Slide, t: u32, last: u32) {
        // Always solve against the press-time document, even after hitting an edge.
        let mut doc: Value = serde_json::from_slice(&drag.before).unwrap();
        let delta = t as i32 - drag.start as i32;
        let offset = if let Some((tr, i)) = drag.key {
            let dest = (drag.old_tick as i32 + delta).max(0) as u32;
            tr.move_key(drag.node.edit(&mut doc), i, dest, last) as i32 - drag.old_tick as i32
        } else {
            move_span(&mut doc, &drag.targets, delta, last)
        };
        if offset == drag.offset && delta == offset {
            return;
        }
        self.doc = doc;
        if self.validate_edit().is_ok() {
            drag.offset = offset;
            self.jump((drag.old_tick as i32 + offset).clamp(0, last as i32) as u32);
            self.message = if offset == 0 && delta != 0 {
                "已到时间边界。可拖动单个菱形，或在时间设置中延长效果。".into()
            } else {
                format!(
                    "{}   ·   移动 {offset:+} tick   ·   Esc 取消",
                    drag.node.name(&self.doc)
                )
            };
        }
    }

    fn select_row(&mut self, rows: &[Node], n: Node, extend: bool, range: bool, bar: bool) {
        let current = self.node();
        if !n.is_layer() || !current.is_layer() {
            self.focus_node(n);
            return;
        }
        let mut selection = self.selected_nodes();
        if range {
            let a = rows.iter().position(|&r| r == current).unwrap_or(0);
            let b = rows.iter().position(|&r| r == n).unwrap();
            selection = rows[a.min(b)..=a.max(b)]
                .iter()
                .copied()
                .filter(|r| r.is_layer())
                .collect();
        } else if extend {
            if selection.contains(&n) && selection.len() > 1 {
                selection.retain(|&r| r != n);
            } else if !selection.contains(&n) {
                selection.push(n);
            }
        } else if !bar || !selection.contains(&n) {
            self.focus_node(n);
            return;
        }
        self.focus_node(if selection.contains(&n) {
            n
        } else {
            selection[0]
        });
        if selection.len() > 1 {
            self.arrange.multi = rows
                .iter()
                .copied()
                .filter(|r| selection.contains(r))
                .collect();
        }
    }
    pub(super) fn sheet(&mut self, ui: &mut Ui, height: f32, duration: u32) {
        let mut rows = vec![Node::Whole];
        for i in 0..groups(&self.doc).len() {
            let g = Node::Group(i);
            rows.push(g);
            if !self.arrange.folded.contains(&i) {
                rows.extend(g.members(&self.doc).into_iter().map(Node::Layer));
            }
        }
        rows.extend(
            self.doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .filter_map(|(i, l)| l["group"].is_null().then_some(Node::Layer(i))),
        );
        #[cfg(test)]
        self.arrange.rows.clear();
        ui.spacing_mut().item_spacing.y = 0.;
        let (header, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::click_and_drag());
        let last = duration - 1;
        let left = header.left() + (header.width() * 0.24).clamp(138., 210.);
        let width = (header.right() - left - 22.).max(1.);
        let mut area = Rect::from_min_max(
            pos2(left - 8., header.top()),
            pos2(header.right() - 10., header.top() + height),
        );
        self.tools.wheel(ui, area);
        area.min.y = header.bottom();
        let view = self.tools.view;
        let axis = TimeAxis {
            view,
            left,
            width,
            last,
            step: view.len().div_ceil((width / 68.).clamp(2., 12.) as u32),
        };
        let p = ui.painter_at(header);
        p.rect_filled(header, 3, INK);
        p.text(
            header.left_center() + vec2(9., 0.),
            Align2::LEFT_CENTER,
            format!("图层   /   {}", self.current_track().name()),
            FontId::proportional(13.),
            MINT,
        );

        for t in (view.first..=view.end).step_by(axis.step as usize) {
            p.text(
                pos2(axis.x(t), header.center().y),
                Align2::CENTER_CENTER,
                t.to_string(),
                FontId::monospace(11.),
                DIM,
            );
        }
        if (resp.clicked() || resp.dragged())
            && let Some(m) = resp.interact_pointer_pos()
            && m.x >= left - 6.
        {
            self.jump(axis.time(m.x));
        }
        let p = p.with_clip_rect(p.clip_rect().intersect(Rect::from_min_max(
            pos2(left - 7., header.top()),
            header.max,
        )));
        let marker = pos2(axis.x(self.tick), header.bottom());
        p.add(Shape::convex_polygon(
            vec![marker, marker + vec2(-5., -6.), marker + vec2(5., -6.)],
            MINT,
            Stroke::NONE,
        ));
        let (mouse, pressed, down, esc) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let before = self.node();
        let sticky = ui.id().with("sheet_selected");
        let reveal = ui.data(|d| d.get_temp::<Node>(sticky)) != Some(before);
        egui::ScrollArea::vertical()
            .animated(false)
            .id_salt("sheet")
            .auto_shrink([false, false])
            .max_height(height - header.height())
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: false,
                ..Default::default()
            })
            .show(ui, |ui| self.draw_rows(ui, &rows, axis, reveal));

        if self.tools.marquee(ui, area) {
            self.running = false;
        }
        ui.data_mut(|d| d.insert_temp(sticky, before));
        if let Some(mut drag) = self.arrange.slide.take() {
            if esc {
                self.snapshot = drag.before;
                self.doc = serde_json::from_slice(&self.snapshot).unwrap();
                self.effect = mcfx::effect::Effect::parse(&self.snapshot).unwrap();
                self.refresh_output();
                self.jump(drag.old_tick);
                self.message = "已取消时间轴拖动".into();
            } else {
                if let Some(m) = mouse
                    && !pressed
                {
                    self.slide_to(&mut drag, axis.time(m.x), last);
                }
                if down {
                    self.arrange.slide = Some(drag);
                } else if self.snapshot != drag.before {
                    self.remember(drag.before);
                }
            }
        }
    }
    fn draw_rows(&mut self, ui: &mut Ui, rows: &[Node], axis: TimeAxis, reveal: bool) {
        let TimeAxis {
            left, last, step, ..
        } = axis;
        let x = |t| axis.x(t);
        let (mouse, pressed) =
            ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_pressed()));
        for &n in rows {
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::click_and_drag());
            let selected = n == self.node();
            if selected && reveal {
                response.scroll_to_me(None);
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            #[cfg(test)]
            self.arrange.rows.push((n, rect));
            let l = n.get(&self.doc);
            let on = n.visible(&self.doc);
            let child = !l["group"].is_null();
            let group = matches!(n, Node::Group(_));
            let mut tr = self.current_track();
            if !tr.supports(l) {
                tr = if group || n == Node::Whole {
                    Track::Rotation
                } else {
                    Track::Reveal
                };
            }
            let color = if !on {
                DIM
            } else if n.is_layer() {
                let c = Track::Color.value(l, self.tick);
                let [r, g, b] =
                    std::array::from_fn(|i| (c[i].as_f64().unwrap() * 206. + 49.) as u8);
                Color32::from_rgb(r, g, b)
            } else if group {
                Color32::from_rgb(162, 176, 255)
            } else {
                MINT
            };
            let y = rect.center().y;
            let p = ui.painter_at(rect);
            let bg = if selected || self.arrange.multi.contains(&n) {
                Color32::from_rgb(32, 67, 77)
            } else if response.hovered() {
                EDGE
            } else if n.is_layer() {
                INK
            } else {
                Color32::from_rgb(30, 42, 59)
            };
            p.rect_filled(rect.shrink2(vec2(0., 0.5)), 2, bg);
            if selected {
                p.rect_filled(Rect::from_min_size(rect.min, vec2(3., 24.)), 0, MINT);
            }
            if n != Node::Whole {
                let check = Rect::from_center_size(pos2(rect.left() + 15., y), vec2(12., 12.));
                p.rect_stroke(check, 3, (1., DIM), egui::StrokeKind::Inside);
                if l["enabled"] != false {
                    p.rect_filled(check.shrink(2.5), 1, color);
                }
            }
            if let Node::Group(i) = n {
                let b = pos2(rect.left() + 35., y);
                let pts = if self.arrange.folded.contains(&i) {
                    [(-3., -5.), (4., 0.), (-3., 5.)]
                } else {
                    [(-5., -3.), (5., -3.), (0., 4.)]
                };
                p.add(Shape::convex_polygon(
                    pts.map(|(x, y)| b + vec2(x, y)).to_vec(),
                    color,
                    Stroke::NONE,
                ));
            }
            let text = if group {
                format!(
                    "{}  ·  {}",
                    n.caption(&self.doc),
                    n.members(&self.doc).len()
                )
            } else if n == Node::Whole {
                "整体变换".to_owned()
            } else {
                n.caption(&self.doc).into()
            };
            let label = rect.left()
                + if child {
                    55.
                } else if group {
                    47.
                } else {
                    28.
                };
            p.with_clip_rect(
                Rect::from_min_max(rect.min, pos2(left - 14., rect.bottom()))
                    .intersect(ui.clip_rect()),
            )
            .text(
                pos2(label, y),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(13.),
                color,
            );
            let p = p.with_clip_rect(p.clip_rect().intersect(Rect::from_min_max(
                pos2(left - 8., rect.top()),
                pos2(left + axis.width + 8., rect.bottom()),
            )));
            for t in (axis.view.first..=axis.view.end).step_by(step as usize) {
                p.vline(x(t), rect.y_range(), (1., EDGE));
            }
            let (a, b) = schedule(l, last).unwrap_or((0, last));
            let range = Rect::from_min_max(pos2(x(a) - 2., y - 6.), pos2(x(b) + 2., y + 6.));
            p.rect_filled(range, 3, color.gamma_multiply(if on { 0.23 } else { 0.08 }));
            p.hline(
                range.x_range(),
                y + 5.,
                (1., color.gamma_multiply(if on { 0.7 } else { 0.22 })),
            );
            let mut hit = None;
            let mut distance = 7.;
            // Prefer the active property if multiple keys coincide.
            for track in std::iter::once(tr).chain(TRACKS.into_iter().filter(|t| *t != tr)) {
                let mut prev = f32::NEG_INFINITY;
                for (idx, k) in track.keys(l).iter().enumerate() {
                    let t = k["tick"].as_u64().unwrap() as u32;
                    if !axis.view.contains(t) {
                        continue;
                    }
                    let px = x(t);
                    let center = pos2(px, y);
                    if p.clip_rect().contains(center) {
                        self.tools.row_point(n, track, tr, t, center);
                    }
                    if self.tools.selected.contains(&(n, track, t)) {
                        p.circle_stroke(center, 8., (1.6, MINT));
                    }
                    if let Some(m) = mouse
                        && (px - m.x).abs() < distance
                    {
                        distance = (px - m.x).abs();
                        hit = Some((track, idx, t));
                    }
                    if px - prev < 2. {
                        continue;
                    }
                    prev = px;
                    if track == tr {
                        let d = if selected { 5.8 } else { 4.6 };
                        let pts = [vec2(0., -d), vec2(d, 0.), vec2(0., d), vec2(-d, 0.)];
                        p.add(Shape::convex_polygon(
                            pts.map(|v| center + v).to_vec(),
                            if on { GOLD } else { DIM },
                            Stroke::new(1_f32, INK),
                        ));
                    } else if tr.key(l, t).is_err() {
                        p.circle_filled(center, 2.6, color);
                    }
                }
            }
            p.vline(x(self.tick), rect.y_range(), (1.3, MINT));
            if self.tools.boxing && mouse.is_some_and(|m| m.x >= left - 9.) {
                continue;
            }
            if response.hovered()
                && let Some(m) = mouse
            {
                let col = m.x - rect.left();
                if m.x >= left - 9. {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    response
                        .clone()
                        .on_hover_text(if let Some((track, _, t)) = hit {
                            format!(
                                "{}  ·  {}  ·  {t} t   拖动改时刻",
                                n.caption(&self.doc),
                                track.name()
                            )
                        } else {
                            "拖动横条平移全部轨道和局部发射区间，整段发射保持不动。分组会带动成员。"
                                .to_owned()
                        });
                } else {
                    response.clone().on_hover_text(n.name(&self.doc));
                }
                if pressed {
                    if col < 26. && n != Node::Whole {
                        let next = l["enabled"] == false;
                        n.edit(&mut self.doc)["enabled"] = json!(next);
                        self.finish_edit();
                    } else if let Node::Group(i) = n
                        && col < 46.
                    {
                        if !self.arrange.folded.remove(&i) {
                            self.arrange.folded.insert(i);
                        }
                        self.focus_node(n);
                    } else {
                        let (extend, range) = ui.input(|i| {
                            (i.modifiers.command || i.modifiers.ctrl, i.modifiers.shift)
                        });
                        let bar = m.x >= left - 9.;
                        self.select_row(rows, n, !bar && extend, !bar && range, bar);
                        if bar {
                            let start = axis.time(m.x);
                            let old_tick = hit.map_or(start, |(_, _, t)| t);
                            if let Some((track, _, _)) = hit {
                                self.anim.track = track;
                            }
                            self.jump(old_tick);
                            self.arrange.slide = Some(Slide {
                                before: self.snapshot.clone(),
                                node: n,
                                targets: self.selected_nodes(),
                                start,
                                old_tick,
                                key: hit.map(|(tr, i, _)| (tr, i)),
                                offset: 0,
                            });
                        }
                    }
                }
            }
            if response.double_clicked()
                && let Some(m) = mouse
            {
                if m.x < left - 9. && m.x > rect.left() + 46. {
                    self.arrange.sheet = false;
                } else if m.x >= left - 9. && hit.is_none() {
                    let target = n.edit(&mut self.doc);
                    tr.put(target, self.tick, tr.value(target, self.tick), true);
                    self.finish_edit();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{Effect, ORRERY};
    #[test]
    fn multiselect_moves_once_and_repeating_by_the_same_offset() -> anyhow::Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load(ORRERY)?;
        let rows = [
            Node::Group(0),
            Node::Layer(0),
            Node::Layer(1),
            Node::Layer(2),
        ];
        app.focus_node(rows[1]);
        app.select_row(&rows, rows[3], false, true, false);
        assert_eq!(app.selected_nodes(), rows[1..]);
        app.select_row(&rows, rows[2], true, false, false);
        assert_eq!(app.selected_nodes(), vec![rows[1], rows[3]]);
        app.doc["emitters"][0]["schedule"] = json!({"type":"once","at_tick":3});
        let n = app.selected_nodes();
        assert_eq!(move_span(&mut app.doc, &n, -12, 99), -3);
        assert_eq!(app.doc["emitters"][2]["schedule"]["start_tick"], 5);
        assert_eq!(app.doc["emitters"][0]["schedule"]["at_tick"], 0);
        assert_eq!(app.doc["emitters"][1]["schedule"]["start_tick"], 0);
        Effect::parse(&serde_json::to_vec(&app.doc)?)?;
        Ok(())
    }
}

#[test]
fn surface_and_numeric_tracks_move_together() {
    let mut doc: Value = serde_json::from_slice(super::WING).unwrap();
    let nodes = [Node::Layer(0), Node::Layer(1)];
    assert_eq!(move_span(&mut doc, &nodes, 20, 183), 3);
    for n in nodes {
        assert_eq!(Track::Morph.keys(n.get(&doc))[0]["tick"], 3);
        assert_eq!(Track::Reveal.keys(n.get(&doc))[0]["tick"], 3);
    }
    assert_eq!(Track::Morph.keys(&doc["emitters"][2])[0]["tick"], 0);
    assert_eq!(move_span(&mut doc, &nodes, -10, 183), -3);
    assert_eq!(doc, serde_json::from_slice::<Value>(super::WING).unwrap());
}
