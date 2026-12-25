//! The speed bars edit distances between adjacent progress keys. Their total
//! area is one, so the path endpoint and the chosen arrival time never drift.
use super::*;
use egui::Painter;
const GOLD: Color32 = Color32::from_rgb(255, 191, 97);

fn field(g: Graph) -> &'static str {
    if g == Graph::Spread {
        "spread"
    } else {
        "progress"
    }
}
fn curve(b: &Value, g: Graph) -> Value {
    let c = &b["tempo"][field(g)];
    if c["keyframes"].is_array() {
        return c.clone();
    }
    let start = if g == Graph::Spread {
        c["const"].as_f64().unwrap_or(1.)
    } else {
        0.
    };
    json!({"keyframes":[{"tick":0,"value":start},{"tick":100,"value":if g==Graph::Spread{start}else{1.}}]})
}
fn sample(c: &Value) -> Vec<f64> {
    mcfx::effect::track_samples(c, 0..=100)
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect()
}
fn keys_of(c: &Value) -> &[Value] {
    c["keyframes"].as_array().unwrap()
}
fn tick(k: &Value) -> u64 {
    k["tick"].as_u64().unwrap()
}
fn val(k: &Value) -> f64 {
    k["value"].as_f64().unwrap()
}

fn put(c: &mut Value, g: Graph, i: usize, t: u64, y: f64) {
    let a = c["keyframes"].as_array_mut().unwrap();
    if i >= a.len() || g == Graph::Progress && (i == 0 || i == a.len() - 1) {
        return;
    }
    let lo = if i == 0 { 0 } else { tick(&a[i - 1]) + 1 };
    let hi = a.get(i + 1).map_or(100, |k| tick(k) - 1);
    let v = if g == Graph::Spread {
        y.clamp(0., 1.) * 4.
    } else {
        y.clamp(val(&a[i - 1]), val(&a[i + 1]))
    };
    a[i]["tick"] = json!(t.clamp(lo, hi));
    a[i]["value"] = json!(v);
}
pub(super) fn write(b: &mut Value, g: Graph, i: usize, t: u64, y: f64) {
    let mut c = curve(b, g);
    put(&mut c, g, i, t, y);
    b["tempo"][field(g)] = c;
}
fn insert(c: &mut Value, t: u64) -> usize {
    let a = c["keyframes"].as_array_mut().unwrap();
    let i = a.partition_point(|k| tick(k) < t);
    if a.get(i).is_none_or(|k| tick(k) != t) {
        a.insert(i, json!({"tick":t,"value":0.}));
    }
    i
}
pub(super) fn mark(b: &mut Value, t: u64, v: f64) -> usize {
    let mut c = curve(b, Graph::Progress);
    let i = insert(&mut c, t);
    put(&mut c, Graph::Progress, i, t, v);
    b["tempo"]["progress"] = c;
    i
}
pub(super) fn rate(b: &mut Value, base: &Value, i: usize, speed: f64) {
    let mut c = base.clone();
    let a = c["keyframes"].as_array_mut().unwrap();
    if i + 1 >= a.len() || a.len() < 3 {
        return;
    }
    let dt = (tick(&a[i + 1]) - tick(&a[i])) as f64 / 100.;
    let new = (speed * dt).clamp(0., 1.);
    let old = val(&a[i + 1]) - val(&a[i]);
    let mut y = 0.;
    for j in 0..a.len() - 2 {
        let before = &keys_of(base)[j];
        let after = &keys_of(base)[j + 1];
        let d = if j == i {
            new
        } else if old >= 1. - 1e-10 {
            (1. - new) * (tick(after) - tick(before)) as f64 / (100. * (1. - dt))
        } else {
            (1. - new) * (val(after) - val(before)) / (1. - old)
        };
        y = (y + d).clamp(0., 1.);
        a[j + 1]["value"] = json!(y);
    }
    b["tempo"]["progress"] = c;
}
pub(super) fn nearest(pts: &[Pos2], p: Pos2) -> f64 {
    let mut nearest = f32::INFINITY;
    let mut fraction = 0.;
    for (i, s) in pts.windows(2).enumerate() {
        let edge = s[1] - s[0];
        let t = ((p - s[0]).dot(edge) / edge.length_sq().max(1e-8)).clamp(0., 1.);
        let dist = (s[0] + edge * t).distance_sq(p);
        if dist < nearest {
            nearest = dist;
            fraction = (i as f64 + t as f64) / 100.;
        }
    }
    (fraction * 1000.).round() / 1000.
}
fn along(points: &[Pos2], d: f64) -> Pos2 {
    let u = (d * 100.).clamp(0., 100.);
    let i = (u as usize).min(99);
    points[i].lerp(points[i + 1], (u - i as f64) as f32)
}
fn markers(c: &Value) -> Vec<(usize, bool, f64)> {
    let samples = sample(c);
    (1..100)
        .filter_map(|i| {
            let key = keys_of(c).iter().any(|k| tick(k) == i as u64);
            (key || i % 10 == 0).then_some((i, key, samples[i]))
        })
        .collect()
}
impl Studio {
    pub(in crate::studio::streams) fn tempo_input(&mut self, ui: &Ui, r: &egui::Response) -> bool {
        if self.channels.drag.is_some() {
            return true;
        }
        let press = ui.input(|i| i.pointer.primary_pressed());
        if !r.contains_pointer() || (!press && !r.double_clicked()) {
            return false;
        }
        let Some(p) = ui.input(|i| i.pointer.interact_pos()) else {
            return false;
        };
        let index = self.channels.behavior;
        let b = &self.doc["emitters"][self.selected]["emission"]["behaviors"][index];
        if !b["tempo"].is_object() || b["tempo"]["speed"].is_number() {
            return false;
        }
        let Some(m) = self.tempo_probe() else {
            return false;
        };
        let points = m
            .route
            .into_iter()
            .map(|q| self.camera.project(r.rect, q.map(|x| x as f32)).0)
            .collect::<Vec<_>>();
        let c = curve(b, Graph::Progress);
        if r.double_clicked() {
            let d = nearest(&points, p);
            if along(&points, d).distance(p) > 13. {
                return false;
            }
            let samples = sample(&c);
            let t = (1..100)
                .min_by(|&i, &j| (samples[i] - d).abs().total_cmp(&(samples[j] - d).abs()))
                .unwrap();
            let b = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"][index];
            self.channels.rhythm.key = mark(b, t as u64, d);
            self.channels.rhythm.graph = Graph::Progress;
            self.running = false;
            self.finish_edit();
            return true;
        }
        if let Some((t, _, _)) = markers(&c)
            .into_iter()
            .filter(|(_, _, d)| along(&points, *d).distance(p) <= 10.)
            .min_by(|a, b| {
                along(&points, a.2)
                    .distance(p)
                    .total_cmp(&along(&points, b.2).distance(p))
            })
        {
            self.running = false;
            self.channels.rhythm.graph = Graph::Progress;
            if let Some(i) = keys_of(&c).iter().position(|k| tick(k) == t as u64) {
                self.channels.rhythm.key = i;
            }
            self.channels.drag = Some(Gesture {
                before: self.snapshot.clone(),
                index,
                rect: r.rect,
                origin: p,
                part: Part::Marker(t as u64, points),
            });
            return true;
        }
        false
    }
    pub(in crate::studio) fn paint_tempo(&self, ink: &Painter, r: Rect) {
        let Some(m) = self.tempo_probe() else {
            return;
        };
        let b =
            &self.doc["emitters"][self.selected]["emission"]["behaviors"][self.channels.behavior];
        let project = |p: [f64; 3]| self.camera.project(r, p.map(|x| x as f32)).0;
        let points = m.route.iter().copied().map(project).collect::<Vec<_>>();
        ink.add(egui::Shape::line(
            points.clone(),
            (2., Color32::from_rgb(99, 145, 218)),
        ));
        for (i, q) in m.reference.iter().enumerate().skip(1) {
            let ratio = (m.speeds[i - 1] / m.mean_speed.max(0.00001) * 0.5).min(1.) as f32;
            let color = Color32::from_rgb(
                (70. + 185. * ratio) as u8,
                (206. - 95. * ratio) as u8,
                (246. - 160. * ratio) as u8,
            );
            ink.circle_filled(project(*q), 2.6, color);
        }
        let editable = b["tempo"].is_object() && !b["tempo"]["speed"].is_number();
        if editable {
            let c = curve(b, Graph::Progress);
            let mut labels = vec![];
            for (i, explicit, d) in markers(&c) {
                let at = along(&points, d);
                let color = if explicit {
                    GOLD
                } else {
                    Color32::from_rgb(240, 216, 148)
                };
                ink.circle_filled(at, if explicit { 6. } else { 4. }, INK);
                ink.circle_stroke(at, if explicit { 6. } else { 4. }, (1.8, color));
                if explicit {
                    ink.circle_filled(at, 2., color);
                }
                if (explicit || i % 20 == 0) && labels.iter().all(|&p| at.distance(p) > 39.) {
                    let label = at - vec2(0., 16.);
                    let text = format!("{i}%");
                    ink.text(
                        label + vec2(1., 1.),
                        Align2::CENTER_CENTER,
                        &text,
                        FontId::proportional(12.),
                        INK,
                    );
                    ink.text(
                        label,
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(12.),
                        color,
                    );
                    labels.push(at);
                }
            }
        }
        if let Some(end) = points.last() {
            ink.circle_stroke(*end, 9., (2., MINT));
            ink.text(
                *end + vec2(12., -10.),
                Align2::LEFT_BOTTOM,
                format!("{} t", m.due),
                FontId::proportional(14.),
                MINT,
            );
        }
    }
    pub(in crate::studio::streams) fn edit_motion_key(&mut self, ui: &mut Ui) {
        let graph = self.channels.rhythm.graph;
        if !matches!(graph, Graph::Progress | Graph::Spread) {
            return;
        }
        let b = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"]
            [self.channels.behavior];
        if !b["tempo"].is_object() || (graph == Graph::Progress && b["tempo"]["speed"].is_number())
        {
            return;
        }
        let mut c = curve(b, graph);
        let keys = keys_of(&c);
        let i = self.channels.rhythm.key.min(keys.len() - 1);
        let mut t = tick(&keys[i]);
        let mut v = val(&keys[i]);
        let spread = graph == Graph::Spread;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("键 {}/{}", i + 1, keys.len()));
            if ui
                .small_button("前")
                .on_hover_text("上一个关键点")
                .clicked()
            {
                self.channels.rhythm.key = i.saturating_sub(1);
            }
            if ui
                .small_button("后")
                .on_hover_text("下一个关键点")
                .clicked()
            {
                self.channels.rhythm.key = (i + 1).min(keys.len() - 1);
            }
            ui.add_enabled_ui(spread || i > 0 && i + 1 < keys.len(), |ui| {
                changed |= ui
                    .add(egui::DragValue::new(&mut t).range(0..=100).suffix("%"))
                    .changed();
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut v)
                            .range(0.0..=if spread { 4. } else { 1. })
                            .speed(0.005)
                            .max_decimals(3),
                    )
                    .changed();
            });
        });
        if graph == Graph::Progress {
            let mut option = 0;
            ui.horizontal_wrapped(|ui| {
                for (index, n) in ["匀速", "渐快", "渐慢", "停驻"].iter().enumerate() {
                    if super::super::super::assembly::hit(ui.small_button(*n), n) {
                        option = index + 1;
                    }
                }
            });
            if option != 0 {
                b["tempo"]["progress"] = if option == 4 {
                    json!({"keyframes":[{"tick":0,"value":0.,"easing":"ease_out"},{"tick":40,"value":0.5},{"tick":60,"value":0.5,"easing":"ease_in"},{"tick":100,"value":1.}]})
                } else {
                    json!({"keyframes":[{"tick":0,"value":0.,"easing":(["","linear","ease_in","ease_out"][option])},{"tick":100,"value":1.}]})
                };
                self.channels.rhythm.key = 0;
                self.finish_edit();
                return;
            }
        }
        if changed {
            put(&mut c, graph, i, t, if spread { v / 4. } else { v });
            b["tempo"][field(graph)] = c;
            self.finish_edit();
        }
    }
    pub(super) fn rhythm_graph(&mut self, ui: &mut Ui, r: Rect) {
        if r.width() < 165. || r.height() < 73. {
            return;
        }
        let index = self.channels.behavior;
        let b = &self.doc["emitters"][self.selected]["emission"]["behaviors"][index];
        let graph = self.channels.rhythm.graph;
        let mut c = curve(b, graph);
        let ink = ui.painter_at(r);
        let g = Rect::from_min_max(r.min + vec2(33., 36.), r.max - vec2(15., 21.));
        let speed = graph == Graph::Speed;
        let spread = graph == Graph::Spread;
        let fixed = b["tempo"]["speed"].is_number() && !spread;
        let mut values = sample(&c);
        let max = if speed {
            if keys_of(&c).len() == 2 {
                c = json!({"keyframes":(0..=4).map(|k|json!({"tick":k*25,"value":values[k*25]})).collect::<Vec<_>>()});
            }
            values = values.windows(2).map(|p| (p[1] - p[0]) * 100.).collect();
            values.iter().copied().fold(2., f64::max).ceil()
        } else if spread {
            4.
        } else {
            1.
        };
        let pt = |t: u64, v: f64| {
            pos2(
                x(g, t as f32 / 100.),
                g.bottom() - (v / max) as f32 * g.height(),
            )
        };
        let mut reset = false;
        let mut changed = false;
        if fixed {
            ink.text(
                r.left_top() + vec2(8., 6.),
                Align2::LEFT_TOP,
                "定速已锁定进度 · 切换等弧长后可变速",
                FontId::proportional(13.),
                GOLD,
            );
        } else if speed {
            ink.text(
                r.left_top() + vec2(8., 6.),
                Align2::LEFT_TOP,
                "速度倍率 · 曲线为瞬时速度，拖动柱形调整均速",
                FontId::proportional(13.),
                MINT,
            );
        } else {
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(Rect::from_min_size(r.min, vec2(r.width(), 30.))),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(MINT, if spread { "束宽 ×" } else { "路程 %" });
                        let a = c["keyframes"].as_array_mut().unwrap();
                        let i = self.channels.rhythm.key.min(a.len() - 1);
                        self.channels.rhythm.key = i;
                        let old = a[i]["easing"].as_str().unwrap_or("linear");
                        let mut ease = old;
                        egui::ComboBox::from_id_salt("rhythm_ease")
                            .width(62.)
                            .selected_text(EASING.iter().find(|k| k.0 == old).unwrap().1)
                            .show_ui(ui, |ui| {
                                for (e, n) in EASING {
                                    if spread || e != "step" {
                                        ui.selectable_value(&mut ease, e, n);
                                    }
                                }
                            });
                        if ease != old {
                            a[i]["easing"] = json!(ease);
                            changed = true;
                        }
                        if ui
                            .add_enabled(
                                if spread {
                                    a.len() > 1
                                } else {
                                    i > 0 && i + 1 < a.len()
                                },
                                egui::Button::new("删键").small(),
                            )
                            .clicked()
                        {
                            a.remove(i);
                            changed = true;
                        }
                        if ui.small_button("重置").clicked() {
                            reset = true;
                        }
                        if ui.available_width() > 106. {
                            ui.colored_label(DIM, "双击加键 · 拖动调整");
                        }
                    });
                },
            );
        }
        ink.rect_filled(g, 4, Color32::from_rgb(23, 36, 51));
        for i in 0..=4 {
            let p = pt(25 * i, max * i as f64 / 4.);
            ink.vline(p.x, g.y_range(), (1., EDGE));
            ink.hline(g.x_range(), p.y, (1., EDGE));
            ink.text(
                pos2(p.x, g.bottom() + 3.),
                Align2::CENTER_TOP,
                format!("{}%", i * 25),
                FontId::proportional(11.),
                DIM,
            );
            if i % 2 == 0 {
                let text = if spread || speed {
                    format!("{:.1}×", max * i as f64 / 4.)
                } else {
                    format!("{}%", i * 25)
                };
                ink.text(
                    pos2(g.left() - 4., p.y),
                    Align2::RIGHT_CENTER,
                    text,
                    FontId::proportional(11.),
                    DIM,
                );
            }
        }
        let a = keys_of(&c);
        if speed {
            for w in a.windows(2) {
                let (s, e) = (tick(&w[0]), tick(&w[1]));
                let mean = (val(&w[1]) - val(&w[0])) * 100. / (e - s) as f64;
                ink.rect_filled(
                    Rect::from_two_pos(pt(s, mean), pt(e, 0.)).shrink2(vec2(1., 0.)),
                    2,
                    Color32::from_rgb(55, 91, 133),
                );
            }
        }
        let line = values
            .iter()
            .enumerate()
            .map(|(i, v)| pt(i as u64, *v))
            .collect();
        ink.add(egui::Shape::line(line, (2., MINT)));
        if let Some(m) = self.tempo_probe()
            && m.due > m.start
            && (m.start..=m.due).contains(&self.tick)
        {
            let t = (self.tick - m.start) as f32 / (m.due - m.start) as f32;
            ink.vline(x(g, t), g.y_range(), (1.2, GOLD));
        }
        if !speed {
            for (i, k) in a.iter().enumerate() {
                let p = pt(tick(k), val(k));
                ink.circle_filled(
                    p,
                    5.,
                    if self.channels.rhythm.key == i {
                        GOLD
                    } else {
                        MINT
                    },
                );
                if i == self.channels.rhythm.key {
                    let caption = if spread {
                        format!("{}% · {:.2}×", tick(k), val(k))
                    } else {
                        format!("{}% · {:.1}%", tick(k), val(k) * 100.)
                    };
                    let align = match (p.x > g.center().x, p.y > g.center().y) {
                        (false, false) => Align2::LEFT_TOP,
                        (false, true) => Align2::LEFT_BOTTOM,
                        (true, false) => Align2::RIGHT_TOP,
                        _ => Align2::RIGHT_BOTTOM,
                    };
                    ink.text(
                        p + vec2(if p.x > g.center().x { -8. } else { 8. }, 0.),
                        align,
                        caption,
                        FontId::proportional(12.),
                        Color32::WHITE,
                    );
                }
            }
        }
        if fixed {
            return;
        }
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("tempo_graph"), g));
        let response = ui.interact(
            g.expand(7.),
            ui.id().with("tempo_graph"),
            Sense::click_and_drag(),
        );
        if let Some(p) = ui.input(|i| i.pointer.interact_pos())
            && response.contains_pointer()
        {
            let key = a.iter().position(|k| pt(tick(k), val(k)).distance(p) < 9.);
            let t = time(g, p);
            if ui.input(|i| i.pointer.primary_pressed()) && (speed || key.is_some()) {
                let part = if speed {
                    let i = a
                        .partition_point(|k| tick(k) <= t)
                        .saturating_sub(1)
                        .min(a.len() - 2);
                    Part::Rate(i, c.clone(), max)
                } else {
                    let i = key.unwrap();
                    self.channels.rhythm.key = i;
                    Part::Knot(graph, i)
                };
                self.running = false;
                self.channels.drag = Some(Gesture {
                    before: self.snapshot.clone(),
                    origin: p,
                    rect: g,
                    index,
                    part,
                });
            } else if !speed
                && response.double_clicked()
                && key.is_none()
                && (spread || t > 0 && t < 100)
            {
                let i = insert(&mut c, t);
                put(&mut c, graph, i, t, value(g, p));
                self.channels.rhythm.key = i;
                changed = true;
            }
        }
        if reset || changed {
            let clock =
                &mut self.doc["emitters"][self.selected]["emission"]["behaviors"][index]["tempo"];
            if reset {
                clock.as_object_mut().unwrap().remove(field(graph));
            } else {
                clock[field(graph)] = c;
            }
            self.finish_edit();
        }
    }
}
