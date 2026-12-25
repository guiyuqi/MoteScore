//! The lower ruler is local to one detachment. The top transport remains
//! absolute, so an artist can move the playhead without retiming the effect.
use super::*;
use crate::studio::{EDGE, INK, animation::EASING};
use egui::{Align2, FontId, Pos2, Rect, Sense, pos2, vec2};
mod rhythm;
use super::tempo::Graph;
enum Part {
    EventDelay(i32, i32),
    EventLength(i32, i32),
    Knot(Graph, usize),
    Rate(usize, Value, f64),
    Marker(u64, Vec<Pos2>),
    Bar(i32, i32, i32, i32),
    Key(usize),
}
pub(super) struct Gesture {
    before: Vec<u8>,
    origin: Pos2,
    rect: Rect,
    index: usize,
    part: Part,
}
fn x(r: Rect, u: f32) -> f32 {
    r.left() + u * r.width()
}
fn time(r: Rect, p: Pos2) -> u64 {
    ((p.x - r.left()) / r.width() * 100.)
        .round()
        .clamp(0., 100.) as u64
}
fn value(r: Rect, p: Pos2) -> f64 {
    ((r.bottom() - p.y) / r.height() * 100.)
        .round()
        .clamp(0., 100.) as f64
        / 100.
}
fn point(r: Rect, k: &Value) -> Pos2 {
    pos2(
        x(r, k["tick"].as_f64().unwrap() as f32 / 100.),
        r.bottom() - k["value"].as_f64().unwrap() as f32 * r.height(),
    )
}
fn keys(b: &Value) -> &[Value] {
    b["curve"]["keyframes"]
        .as_array()
        .map_or(&[], |a| a.as_slice())
}
fn default_curve(op: &Value) -> Value {
    let a = if matches!(op["kind"].as_str(), Some("color" | "fade" | "size")) {
        0.
    } else {
        1.
    };
    let a = op["curve"]["const"].as_f64().unwrap_or(a);
    json!({"keyframes":[{"tick":0,"value":a},{"tick":100,"value":op["curve"]["const"].as_f64().unwrap_or(1.)}]})
}
fn write_key(b: &mut Value, i: usize, r: Rect, p: Pos2) {
    let Some(keys) = b["curve"]["keyframes"].as_array_mut() else {
        return;
    };
    if i >= keys.len() {
        return;
    }
    let lo = if i == 0 {
        0
    } else {
        keys[i - 1]["tick"].as_u64().unwrap() + 1
    };
    let hi = keys
        .get(i + 1)
        .map_or(100, |k| k["tick"].as_u64().unwrap() - 1);
    keys[i]["tick"] = json!(time(r, p).clamp(lo, hi));
    keys[i]["value"] = json!(value(r, p));
}
impl Studio {
    fn lane_gesture(&mut self, ui: &Ui) {
        let Some(g) = self.channels.drag.take() else {
            return;
        };
        let (pos, down, cancel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape) || !i.focused,
            )
        });
        if cancel {
            self.doc = serde_json::from_slice(&g.before).unwrap();
            let _ = self.validate_edit();
            self.message = "已取消行为编辑".into();
            return;
        }
        let stream = &mut self.doc["emitters"][self.selected]["emission"];
        let ops = if matches!(g.part, Part::EventDelay(..) | Part::EventLength(..)) {
            &mut stream["events"]["rules"]
        } else {
            &mut stream["behaviors"]
        };
        let Some(b) = ops.get_mut(g.index) else {
            return;
        };
        if let Some(p) = pos {
            match g.part {
                Part::EventLength(initial, last) => {
                    let delta = ((p.x - g.origin.x) * last as f32 / g.rect.width()).round() as i32;
                    if delta != 0 || self.snapshot != g.before {
                        b["ticks"] = json!((initial + delta).clamp(1, 80));
                    }
                }
                Part::EventDelay(initial, last) => {
                    let delta = ((p.x - g.origin.x) * last as f32 / g.rect.width()).round() as i32;
                    if delta != 0 || self.snapshot != g.before {
                        b["delay"] = json!((initial + delta).clamp(0, 72000));
                    }
                }
                Part::Bar(a, z, edge, n) => {
                    let d = ((p.x - g.origin.x) * n as f32 / g.rect.width()).round() as i32;
                    let (start, end) = match edge {
                        -1 => ((a + d).clamp(0, z), z),
                        1 => (a, (z + d).clamp(a, n.max(z))),
                        _ => {
                            let d = d.clamp(-a, (n - z).max(0));
                            (a + d, z + d)
                        }
                    };
                    b["start"] = json!(start);
                    b["end"] = json!(end);
                }
                Part::Key(i) if g.origin.distance(p) > 1. || self.snapshot != g.before => {
                    if keys(b).is_empty() {
                        b["curve"] = default_curve(b);
                    }
                    write_key(b, i, g.rect, p);
                }
                Part::Key(_) => (),
                Part::Knot(graph, i) => {
                    if g.origin.distance(p) > 1. || self.snapshot != g.before {
                        rhythm::write(b, graph, i, time(g.rect, p), value(g.rect, p));
                    }
                }
                Part::Rate(i, ref base, max) => {
                    if g.origin.distance(p) > 1. || self.snapshot != g.before {
                        rhythm::rate(b, base, i, value(g.rect, p) * max);
                    }
                }
                Part::Marker(t, ref pts) => {
                    if g.origin.distance(p) > 1. || self.snapshot != g.before {
                        let d = rhythm::nearest(pts, p);
                        self.channels.rhythm.key = rhythm::mark(b, t, d);
                    }
                }
            }
            let _ = self.validate_edit();
        }
        if down {
            self.channels.drag = Some(g)
        } else if g.before != self.snapshot {
            self.remember(g.before);
        }
    }
    pub(in crate::studio) fn behavior_lane(&mut self, ui: &mut Ui, height: f32) {
        self.lane_gesture(ui);
        if self.events_open() {
            self.event_lane(ui, height);
            return;
        }
        let tr = self.motion_trace();
        let p = &self.doc["emitters"][self.selected]["emission"];
        let last = tr
            .as_ref()
            .map_or(p["trail_ticks"].as_u64().unwrap() as u32, |t| t.life)
            .saturating_sub(1)
            .max(1);
        let now = tr
            .as_ref()
            .map(|t| self.tick.saturating_sub(t.released).min(last));
        let Some(rows) = p["behaviors"].as_array().filter(|a| !a.is_empty()) else {
            ui.label("在左侧添加行为，将起点、终点或整条拖到所需年龄。");
            return;
        };
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height - 1.), Sense::hover());
        let split = rect.left() + 0.58 * rect.width();
        let left = Rect::from_min_max(rect.min, pos2(split - 8., rect.bottom()));
        let right = Rect::from_min_max(pos2(split + 5., rect.top()), rect.max);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4, INK);
        let start = left.left() + 94.;
        let width = (left.right() - start - 16.).max(10.);
        let ruler = Rect::from_min_size(pos2(start, left.top()), vec2(width, 23.));
        let r = ui.interact(ruler, ui.id().with("ages"), Sense::click_and_drag());
        painter.text(
            left.min + vec2(6., 4.),
            Align2::LEFT_TOP,
            "粒子年龄",
            FontId::proportional(14.),
            MINT,
        );
        for i in 0..=4 {
            let x = x(ruler, i as f32 / 4.);
            painter.vline(x, left.y_range(), (1., EDGE));
            painter.text(
                pos2(x, left.top() + 3.),
                Align2::CENTER_TOP,
                format!("{}%", i * 25),
                FontId::proportional(12.),
                DIM,
            );
        }
        let mut jump = None;
        if (r.clicked() || r.dragged())
            && let (Some(t), Some(pos)) = (&tr, r.interact_pointer_pos())
        {
            jump = Some((
                t.released,
                t.ordinal,
                t.released
                    + ((time(ruler, pos) as u32 * last + 50) / 100).min(t.path.len() as u32 - 1),
            ));
        }
        self.channels.behavior = self.channels.behavior.min(rows.len() - 1);
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_max(left.min + vec2(0., 23.), left.max)),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("bars")
                    .max_height(height - 24.)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.;
                        for (i, b) in rows.iter().enumerate() {
                            let (line, r) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 23.),
                                Sense::click_and_drag(),
                            );
                            let a = b["start"].as_i64().unwrap() as i32;
                            let z = b["end"].as_i64().unwrap() as i32;
                            let pct = b["percent"] == true;
                            let n = if pct { 100 } else { last as i32 };
                            let bx = |k: i32| x(ruler, (k as f32 / n as f32).min(1.));
                            let bar = Rect::from_min_max(
                                pos2(bx(a), line.top() + 2.),
                                pos2(bx(z).max(bx(a) + 6.), line.bottom() - 1.),
                            );
                            let hot = self.channels.behavior == i;
                            let c = if b["enabled"] == false {
                                DIM
                            } else if z > n {
                                Color32::GOLD
                            } else if hot {
                                MINT
                            } else {
                                Color32::from_rgb(113, 163, 212)
                            };
                            let ink = ui.painter();
                            ink.text(
                                line.left_center() + vec2(6., 0.),
                                Align2::LEFT_CENTER,
                                debug::op_title(b),
                                FontId::proportional(13.),
                                c,
                            );
                            ink.rect_filled(
                                bar,
                                3,
                                c.gamma_multiply(if hot { 0.92 } else { 0.54 }),
                            );
                            for q in [bar.left() + 2., bar.right() - 2.] {
                                ink.vline(q, bar.y_range(), (1.7, c));
                            }
                            if bar.width() > 78. {
                                ink.text(
                                    bar.center(),
                                    Align2::CENTER_CENTER,
                                    format!("{a} – {z}{}", if pct { "%" } else { " t" }),
                                    FontId::proportional(12.),
                                    if hot { INK } else { Color32::WHITE },
                                );
                            }
                            #[cfg(test)]
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(egui::Id::new(("age_bar", i)), bar));
                            if r.clicked() {
                                self.channels.behavior = i;
                                self.channels.key = 0;
                                self.channels.grip = 0;
                            }
                            if r.contains_pointer()
                                && ui.input(|i| i.pointer.primary_pressed())
                                && let Some(pos) = r
                                    .interact_pointer_pos()
                                    .or_else(|| ui.input(|i| i.pointer.interact_pos()))
                                && bar.expand(3.).contains(pos)
                            {
                                let edge = if pos.x < bar.left() + 5. {
                                    -1
                                } else if pos.x > bar.right() - 5. {
                                    1
                                } else {
                                    0
                                };
                                self.channels.behavior = i;
                                self.running = false;
                                self.channels.drag = Some(Gesture {
                                    before: self.snapshot.clone(),
                                    origin: pos,
                                    rect: ruler,
                                    index: i,
                                    part: Part::Bar(a, z, edge, n),
                                });
                            }
                        }
                    });
            },
        );
        if let Some(age) = now {
            painter.vline(
                x(ruler, age as f32 / last as f32),
                left.y_range(),
                (1.6, Color32::GOLD),
            );
        }
        if let Some((b, k, t)) = jump {
            self.channels.pinned = Some((
                self.doc["emitters"][self.selected]["id"]
                    .as_str()
                    .unwrap()
                    .into(),
                b,
                k,
            ));
            self.jump(t);
        }
        if self.formation_open()
            && self.doc["emitters"][self.selected]["emission"]["behaviors"][self.channels.behavior]
                ["formation"]
                .is_object()
        {
            self.formation_chart(ui, right);
        } else if self.tempo_open()
            && self.channels.rhythm.graph != Graph::Weight
            && self.doc["emitters"][self.selected]["emission"]["behaviors"][self.channels.behavior]
                ["tempo"]
                .is_object()
        {
            self.rhythm_graph(ui, right);
        } else {
            self.motion_graph(ui, right);
        }
    }
    fn motion_graph(&mut self, ui: &mut Ui, rect: Rect) {
        if rect.width() < 150. {
            return;
        }
        let index = self.channels.behavior;
        let b = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"][index];
        let mut curve = if keys(b).is_empty() {
            default_curve(b)
        } else {
            b["curve"].clone()
        };
        let g = Rect::from_min_max(rect.min + vec2(17., 39.), rect.max - vec2(16., 20.));
        let ink = ui.painter_at(rect);
        ink.rect_filled(g, 4, Color32::from_rgb(23, 36, 51));
        for i in 0..=4 {
            let x = x(g, i as f32 / 4.);
            ink.vline(x, g.y_range(), (1., EDGE));
            ink.text(
                pos2(x, g.bottom() + 4.),
                Align2::CENTER_TOP,
                format!("{}%", i * 25),
                FontId::proportional(11.),
                DIM,
            );
        }
        let mut store = false;
        let mut clear = false;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(rect.min, vec2(rect.width(), 32.))),
            |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(MINT, format!("{} · 强度", debug::op_title(b)));
                    let a = curve["keyframes"].as_array_mut().unwrap();
                    self.channels.key = self.channels.key.min(a.len() - 1);
                    let k = self.channels.key;
                    let ease = a[k]["easing"].as_str().unwrap_or("linear");
                    let mut next = ease;
                    egui::ComboBox::from_id_salt("shape")
                        .width(68.)
                        .selected_text(EASING.iter().find(|v| v.0 == ease).unwrap().1)
                        .show_ui(ui, |ui| {
                            for (v, title) in EASING {
                                ui.selectable_value(&mut next, v, title);
                            }
                        });
                    if ease != next {
                        a[k]["easing"] = json!(next);
                        store = true;
                    }
                    if a.len() > 1 && ui.small_button("删键").clicked() {
                        a.remove(k);
                        store = true;
                    }
                    if ui.small_button("重置").clicked() {
                        clear = true;
                    }
                    if ui.available_width() > 120. {
                        ui.colored_label(DIM, "双击加键 · 拖动调整");
                    }
                });
            },
        );
        let r = ui.interact(
            g.expand(8.),
            ui.id().with("weights"),
            Sense::click_and_drag(),
        );
        let ks = curve["keyframes"].as_array().unwrap();
        let samples = mcfx::effect::track_samples(&curve, 0..=100).unwrap();
        let pts = samples
            .iter()
            .enumerate()
            .map(|(i, v)| {
                pos2(
                    x(g, i as f32 / 100.),
                    g.bottom() - v.as_f64().unwrap() as f32 * g.height(),
                )
            })
            .collect();
        ink.add(egui::Shape::line(pts, (2., MINT)));
        for (i, k) in ks.iter().enumerate() {
            let pt = point(g, k);
            ink.circle_filled(
                pt,
                5.,
                if i == self.channels.key {
                    Color32::GOLD
                } else {
                    MINT
                },
            );
            if i == self.channels.key {
                ink.text(
                    pt + vec2(
                        if pt.x > g.center().x { -7. } else { 7. },
                        if pt.y > g.center().y { -10. } else { 10. },
                    ),
                    if pt.x > g.center().x {
                        Align2::RIGHT_CENTER
                    } else {
                        Align2::LEFT_CENTER
                    },
                    format!("{:.0}%", k["value"].as_f64().unwrap() * 100.),
                    FontId::proportional(12.),
                    Color32::WHITE,
                );
            }
        }
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("weight_graph"), g));
        if let Some(p) = ui.input(|i| i.pointer.interact_pos())
            && r.contains_pointer()
        {
            let selected = ks.iter().position(|k| point(g, k).distance(p) < 9.);
            if let Some(i) = selected
                && ui.input(|i| i.pointer.primary_pressed())
            {
                self.running = false;
                self.channels.key = i;
                self.channels.drag = Some(Gesture {
                    before: self.snapshot.clone(),
                    origin: p,
                    rect: g,
                    index,
                    part: Part::Key(i),
                });
            } else if r.double_clicked() && selected.is_none() {
                let t = time(g, p);
                let a = curve["keyframes"].as_array_mut().unwrap();
                let i = a.partition_point(|k| k["tick"].as_u64().unwrap() < t);
                if a.get(i).is_none_or(|k| k["tick"] != t) {
                    a.insert(i, json!({"tick":t,"value":value(g,p),"easing":"smooth"}));
                    self.channels.key = i;
                    store = true;
                }
            }
        }
        if clear {
            b.as_object_mut().unwrap().remove("curve");
            self.finish_edit();
        } else if store {
            b["curve"] = curve;
            self.finish_edit();
        }
    }
}

impl Studio {
    fn event_lane(&mut self, ui: &mut Ui, height: f32) {
        use mcfx::effect::events::Outcome;
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), height - 1.),
            Sense::click_and_drag(),
        );
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 4, INK);
        let layer = &self.doc["emitters"][self.selected];
        let id = layer["id"].as_str().unwrap();
        let rule = self.channels.events.rule;
        let row = &layer["emission"]["events"]["rules"][rule];
        let clip = row["pattern"].is_object();
        let length = row["ticks"].as_i64().unwrap_or(5) as i32;
        let delay = row["delay"].as_i64().unwrap_or(1) as i32;
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let ruler = Rect::from_min_max(
            rect.left_top() + vec2(90., 0.),
            rect.right_bottom() - vec2(18., 0.),
        );
        if ruler.width() < 40. {
            return;
        }
        let px = |t: u32| x(ruler, t.min(last) as f32 / last.max(1) as f32);
        let (y1, y2, y3) = (rect.top() + 44., rect.top() + 76., rect.top() + 114.);
        for (y, label) in [(y1, "触发位置"), (y2, "二次发射"), (y3, "每刻调配")] {
            paint.text(
                pos2(rect.left() + 9., y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.),
                DIM,
            );
            paint.hline(ruler.x_range(), y, (1., EDGE));
        }
        for j in 0..=6 {
            let t = last * j / 6;
            paint.vline(px(t), ruler.y_range(), (1., EDGE));
            paint.text(
                pos2(px(t), rect.top() + 4.),
                Align2::CENTER_TOP,
                t.to_string(),
                FontId::monospace(11.),
                DIM,
            );
        }
        let selected = self.active_batch().map(|(j, _)| j);
        let press = ui.input(|i| i.pointer.primary_pressed());
        let pointer = response.interact_pointer_pos();
        let mut jump = None;
        let mut total = 0;
        let mut extra = 0;
        let mut degraded = 0;
        let mut max = 0;
        let mut loads = std::collections::BTreeMap::new();
        for (j, b) in self
            .effect
            .particle_events(id)
            .iter()
            .enumerate()
            .filter(|(_, b)| b.rule == rule)
        {
            let at = pos2(px(b.tick), y1);
            let from = pos2(px(b.start), y2);
            let w = (px(b.start + b.ticks) - from.x).max(6.);
            let end = pos2(from.x + w, y2);
            let color = match b.outcome {
                Outcome::Full => MINT,
                Outcome::Flash | Outcome::Reduced | Outcome::Outline => Color32::GOLD,
                _ => Color32::LIGHT_RED,
            };
            paint.line_segment([at, from], (1.2, color.gamma_multiply(0.6)));
            paint.circle_filled(at, if selected == Some(j) { 5. } else { 3. }, Color32::GOLD);
            let bar = Rect::from_min_max(from - vec2(2., 6.), end + vec2(1., 6.));
            paint.rect_filled(bar, 3, color);
            let grip = if clip && selected == Some(j) {
                let p = end + vec2(0., -8.);
                paint.line_segment([end, p], (1., Color32::WHITE));
                paint.circle_filled(p, 3.5, Color32::WHITE);
                #[cfg(test)]
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("pattern48-edge"), p));
                Some(p)
            } else {
                None
            };
            total += b.borrowed;
            extra += b.extra;
            degraded += usize::from(b.outcome != Outcome::Full);
            for t in b.start..b.start + b.ticks {
                let v = loads.entry(t).or_insert(0);
                *v += b.total_at(t);
                max = max.max(*v);
            }
            if selected == Some(j) {
                paint.rect_stroke(
                    bar.expand(3.),
                    4,
                    (1., Color32::WHITE),
                    egui::StrokeKind::Outside,
                );
                #[cfg(test)]
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("event47-bar"), bar.center()));
            }
            if let Some(p) = response.hover_pos().filter(|p| {
                bar.expand(3.).contains(*p)
                    || at.distance(*p) < 8.
                    || grip.is_some_and(|x| x.distance(*p) < 6.)
            }) {
                let stretch = grip.is_some_and(|x| x.distance(p) < 6.);
                if stretch {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    response
                        .clone()
                        .on_hover_text_at_pointer(format!("拖动改变规则播放长度  ·  {length} 刻"));
                } else {
                    response.clone().on_hover_text_at_pointer(format!(
                        "{} t 至 {} t   {}   {} 个起点",
                        b.tick,
                        b.start,
                        super::events::result(b.outcome),
                        b.anchors.len()
                    ));
                }
                if press {
                    if stretch || bar.expand(3.).contains(p) {
                        self.channels.drag = Some(Gesture {
                            before: self.snapshot.clone(),
                            origin: p,
                            rect: ruler,
                            index: rule,
                            part: if stretch {
                                Part::EventLength(length, last as i32)
                            } else {
                                Part::EventDelay(delay, last as i32)
                            },
                        });
                        jump = Some(b.start.min(last));
                    } else {
                        jump = Some(b.tick.min(last));
                    }
                }
            }
        }
        for (t, v) in loads {
            paint.rect_filled(
                Rect::from_min_max(
                    pos2(px(t), y3 + 5. - v as f32 * 20. / max.max(1) as f32),
                    pos2(px(t + 1).max(px(t) + 1.), y3 + 5.),
                ),
                0,
                MINT.gamma_multiply(0.75),
            );
        }
        paint.text(pos2(rect.left()+9.,rect.bottom()-6.),Align2::LEFT_BOTTOM,
            format!("本规则   调配 {total}    新增 {extra}    峰值 {max} / 刻    调整或跳过 {degraded} 批"),
            FontId::proportional(12.),if degraded==0{MINT}else{Color32::GOLD});
        paint.vline(px(self.tick), rect.y_range(), (1.6, Color32::WHITE));
        if jump.is_none()
            && (response.clicked() || response.dragged())
            && self.channels.drag.is_none()
            && let Some(p) = pointer
        {
            jump = Some(
                (((p.x - ruler.left()) / ruler.width()).clamp(0., 1.) * last as f32).round() as u32,
            );
        }
        if let Some(t) = jump {
            self.jump(t);
        }
    }
}
