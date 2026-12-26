//! Edits are sampled from the evaluated pose. The stored keys stay strictly
//! ordered, even if the playhead jumps over an adjacent key during a drag.
use super::*;
use egui::{pos2, vec2};

pub(in crate::studio::contact) fn put(d: &mut Design, k: Key) {
    match d.keys.binary_search_by_key(&k.tick, |v| v.tick) {
        Ok(i) => d.keys[i] = k,
        Err(i) => d.keys.insert(i, k),
    }
}

fn angle(ui: &mut Ui, title: &str, v: &mut f64) {
    hit(
        ui.add(
            DragValue::new(v)
                .speed(0.5)
                .range(-36000.0..=36000.0)
                .prefix(format!("{title} "))
                .suffix("°")
                .max_decimals(2),
        ),
        title,
    );
}
pub(super) fn motion(
    ui: &mut Ui,
    doc: &Value,
    s: &mut Surface,
    rules: &[Rule],
    effect: &mcfx::effect::Effect,
    tick: u32,
) -> Option<u32> {
    let d = s.design.as_mut()?;
    let mut k = d.at(tick.into());
    let exists = d.keys.iter().any(|v| v.tick == tick);
    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(MINT, format!("{tick} t   ·   {} 帧", d.keys.len()));
        for (name, target) in [
            ("上一帧", d.keys.iter().rfind(|v| v.tick < tick)),
            ("下一帧", d.keys.iter().find(|v| v.tick > tick)),
        ] {
            if hit(
                ui.add_enabled(target.is_some(), egui::Button::new(name)),
                &format!("面{name}"),
            ) {
                jump = target.map(|v| v.tick);
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if exists {
            if button(ui, "删除此帧") {
                d.keys.retain(|v| v.tick != tick);
            }
        } else if hit(
            ui.add_enabled(d.keys.len() < 256, egui::Button::new("记录此帧")),
            "记录此帧",
        ) {
            put(d, k);
        }
        ui.small("K 记录  ·  Delete 删除");
    });
    let old = k;
    ui.horizontal_wrapped(|ui| {
        angle(ui, "转角", &mut k.angle);
        hit(
            ui.add(
                DragValue::new(&mut k.scale)
                    .range(0.05..=20.)
                    .speed(0.01)
                    .prefix("缩放 "),
            ),
            "面缩放",
        );
    });
    vector(ui, "位移", &mut k.offset, -10000.);
    hit(
        ui.checkbox(&mut k.smooth, "缓入缓出到下一帧"),
        "缓入缓出到下一帧",
    );
    if k != old {
        put(d, k);
    }
    ui.small("金点移动，橙环旋转，白点缩放。拖动自动记帧，Shift 吸附。");
    ui.separator();
    ui.colored_label(MINT, "基础姿态   ·   影响全部帧");
    vector(ui, "轴心", &mut d.pivot, -10000.);
    ui.horizontal_wrapped(|ui| {
        let x = match s.shape {
            Shape::Panel | Shape::Plane => viewport::axes(s).0,
            _ => [1., 0., 0.],
        };
        let w = if matches!(s.shape, Shape::Sphere | Shape::Cylinder) {
            s.radius
        } else {
            s.half[0]
        };
        for (label, sign) in [("左端", -1.), ("居中", 0.), ("右端", 1.)] {
            if button(ui, label) {
                s.design.as_mut().unwrap().pivot = x.map(|v| v * sign * w);
            }
        }
    });
    let d = s.design.as_mut()?;
    vector(ui, "转轴", &mut d.axis, -10000.);
    ui.horizontal_wrapped(|ui| {
        for (i, label) in ["X", "Y", "Z"].into_iter().enumerate() {
            if hit(ui.small_button(label), &format!("绕{label}")) {
                d.axis = [0.; 3];
                d.axis[i] = 1.;
            }
        }
        angle(ui, "底角", &mut d.angle);
    });
    ui.small("紫点调整轴心。蓝点与绿点修改原始面形。");
    field(ui, "运动继承", &mut d.inherit, 0., 1.);
    binding(ui, doc, s, rules, effect, tick);
    jump
}
impl Studio {
    pub(super) fn set_design_key(&mut self, t: u32, remove: bool) {
        let i = self.contact.surface;
        let Some((s, _)) = self.effect.contact_surface(i, t) else {
            return;
        };
        let Some(mut d) = s.design.clone() else {
            return;
        };
        if remove {
            if !d.keys.iter().any(|v| v.tick == t) {
                return;
            }
            d.keys.retain(|v| v.tick != t);
        } else {
            if d.keys.iter().any(|v| v.tick == t) {
                return;
            }
            let k = d.at(t.into());
            put(&mut d, k);
        }
        self.doc["contacts"]["surfaces"][i]["design"] = json!(d);
        self.jump(t);
        self.finish_edit();
    }
    pub(in crate::studio::contact) fn design_timeline(
        &mut self,
        ui: &Ui,
        r: Rect,
        response: &egui::Response,
    ) {
        let view = self.tools.view;
        let x = |t| view.x(t, r.left(), r.width());
        let time = |px| view.time(px, r.left(), r.width());
        let slot = self.contact.surface;
        let Some((s, _)) = self.effect.contact_surface(slot, self.tick) else {
            return;
        };
        let Some(d) = &s.design else {
            return;
        };
        let p = ui.painter_at(r.expand2(vec2(7., 0.)));
        let row = r.bottom() - 12.;
        let top = r.top() + 26.;
        let range = (row - top - 14.).max(1.);
        let (lo, hi) = d.keys.iter().fold((-1_f64, 1_f64), |(a, b), k| {
            (a.min(k.angle), b.max(k.angle))
        });
        let y = |angle: f64| top + ((hi - angle) / (hi - lo)) as f32 * range;
        p.hline(r.x_range(), y(0.), (1., DIM.gamma_multiply(0.4)));
        let n = r.width().ceil().clamp(2., 1024.) as u32;
        let curve = (0..=n)
            .map(|i| {
                let t = view.first as f64 + (view.end - view.first) as f64 * i as f64 / n as f64;
                pos2(
                    x(view.first) + (x(view.end) - x(view.first)) * i as f32 / n as f32,
                    y(d.at(t).angle),
                )
            })
            .collect();
        p.add(egui::Shape::line(curve, (1.6, MINT)));
        if let Some(report) = self.effect.simulation_report() {
            for ev in report
                .tracks
                .iter()
                .flat_map(|tr| &tr.events)
                .filter(|v| {
                    v.surface == Some(slot)
                        && v.event == mcfx::effect::contact::independent::Event::Contact
                        && view.contains(v.tick)
                })
                .take(2048)
            {
                p.vline(
                    x(ev.tick),
                    row - 4.0..=row + 4.0,
                    (1.5, Color32::LIGHT_BLUE),
                );
            }
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let (down, pressed, cancel) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let mut closest = None;
        for k in &d.keys {
            if !view.contains(k.tick) {
                continue;
            }
            let c = pos2(x(k.tick), row);
            let color = if k.tick == self.tick {
                Color32::WHITE
            } else {
                Color32::GOLD
            };
            p.circle_filled(pos2(c.x, y(k.angle)), 3., color);
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + vec2(-6., 0.),
                    c + vec2(0., -6.),
                    c + vec2(6., 0.),
                    c + vec2(0., 6.),
                ],
                color,
                egui::Stroke::NONE,
            ));
            if let Some(pos) = pointer {
                let distance = pos.distance(c).min(pos.distance(pos2(c.x, y(k.angle))));
                if distance < 9. && closest.is_none_or(|(_, best)| distance < best) {
                    closest = Some((k.tick, distance));
                }
            }
        }
        if view.contains(self.tick) {
            p.vline(x(self.tick), r.y_range(), (1.25, MINT));
        }
        if cancel {
            self.contact.design.retime = None;
            return;
        }
        if pressed
            && response.is_pointer_button_down_on()
            && let Some((tick, _)) = closest
        {
            self.running = false;
            self.contact.design.retime = Some(tick);
        }
        if let Some(from) = self.contact.design.retime {
            let target = pointer.map_or(from, |pt| time(pt.x));
            let valid = target == from || !d.keys.iter().any(|v| v.tick == target);
            if down {
                p.vline(
                    x(target),
                    r.y_range(),
                    (
                        2.,
                        if valid {
                            Color32::GOLD
                        } else {
                            Color32::LIGHT_RED
                        },
                    ),
                );
                p.text(
                    pos2(x(target), top),
                    egui::Align2::CENTER_TOP,
                    format!("{target}t"),
                    egui::FontId::monospace(12.),
                    Color32::WHITE,
                );
            } else {
                self.contact.design.retime = None;
                if valid && from != target && response.drag_stopped() {
                    let mut next = d.clone();
                    if let Some(k) = next.keys.iter_mut().find(|v| v.tick == from) {
                        k.tick = target;
                        next.keys.sort_by_key(|v| v.tick);
                        self.doc["contacts"]["surfaces"][slot]["design"] = json!(next);
                        self.finish_edit();
                    }
                    self.jump(target);
                } else {
                    self.jump(from);
                }
            }
        } else if let Some(pos) = response.interact_pointer_pos() {
            if response.double_clicked() {
                self.set_design_key(time(pos.x), false);
            } else if response.clicked() || response.dragged() {
                self.jump(time(pos.x));
            }
        }
    }
}
