//! The inspector, master graph and baker sample the same source-relative lane.
use super::*;
use egui::{ComboBox, DragValue};
use mcfx::automation::{Control, Definition, Definitions, Ease, Key};
const EASES: [(Ease, &str); 5] = [
    (Ease::Linear, "线性"),
    (Ease::Smooth, "平滑"),
    (Ease::Step, "保持"),
    (Ease::EaseIn, "渐入"),
    (Ease::EaseOut, "渐出"),
];
fn menu(ui: &mut Ui, k: &mut Control, defs: &Definitions, clip: Option<&Clip>) {
    ComboBox::from_id_salt("parameter")
        .selected_text(k.settings(defs).0)
        .width(ui.available_width().clamp(125., 248.))
        .show_ui(ui, |ui| {
            for &p in Control::ALL {
                let prefix = if clip.is_some_and(|c| c.automation.contains_key(&p)) {
                    "●  "
                } else if defs.contains_key(&p) {
                    "◆  "
                } else {
                    "    "
                };
                ui.selectable_value(k, p, format!("{prefix}{}", p.settings(defs).0));
            }
        });
}
#[derive(Default)]
pub(super) struct Auto {
    pub control: Option<Control>,
    drag: Option<(usize, u32)>,
    bounds: Option<(f64, f64)>,
}
impl Studio {
    pub(in crate::studio) fn parameters_window(&mut self, ctx: &egui::Context) {
        if !self.macro_panel {
            return;
        }
        let mut opened = true;
        egui::Window::new("Pattern 参数   /   场景默认值")
            .open(&mut opened)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(338.);
                ui.label("选择控制项，设置在主轨中复用时的名称、默认值和范围。");
                ui.colored_label(DIM, "片段自己的设置优先。单效果视口显示原始几何。");
                ui.add_space(6.);
                menu(ui, &mut self.macro_control, &self.effect.parameters, None);
                let k = self.macro_control;
                let (label, a, v, b) = k.info();
                let preset = Definition {
                    r#type: "number".into(),
                    default: v,
                    description: label.into(),
                    minimum: Some(a),
                    maximum: Some(b),
                };
                let existing = self.effect.parameters.get(&k);
                let mut d = existing.cloned().unwrap_or(preset);
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label("名称");
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut d.description)
                                .char_limit(32)
                                .desired_width(218.),
                        )
                        .changed();
                });
                let mut lo = d.minimum.unwrap_or(a);
                let mut hi = d.maximum.unwrap_or(b);
                ui.horizontal(|ui| {
                    ui.label("范围");
                    changed |= ui
                        .add(DragValue::new(&mut lo).speed(0.01).range(a..=hi - 0.00001))
                        .changed();
                    ui.label("到");
                    changed |= ui
                        .add(DragValue::new(&mut hi).speed(0.01).range(lo + 0.00001..=b))
                        .changed();
                });
                d.minimum = Some(lo);
                d.maximum = Some(hi);
                d.default = d.default.clamp(lo, hi);
                changed |= ui
                    .add(egui::Slider::new(&mut d.default, lo..=hi).text("默认值"))
                    .changed();
                ui.horizontal(|ui| {
                    if ui.button("定义参数").clicked() || changed {
                        self.doc["parameters"][k.id()] = json!(d);
                        self.finish_edit();
                    } else if ui.button("恢复内置值").clicked()
                        && let Some(obj) = self.doc["parameters"].as_object_mut()
                    {
                        obj.remove(&k.id());
                        self.finish_edit();
                    }
                });
            });
        self.macro_panel = opened;
    }
}
impl Flow {
    pub(super) fn auto_open(&self) -> bool {
        self.step == Step::Time && self.lab.panel == 3 && self.selected < self.doc.clips.len()
    }
    fn auto_key(&self) -> Control {
        self.batch.auto.control.unwrap_or(Control::Radius)
    }
    pub(super) fn automation_ui(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let c = &self.doc.clips[i];
        let defs = &self.lib[&c.effect].effect.parameters;
        let mut k = self.auto_key();
        menu(ui, &mut k, defs, Some(c));
        self.batch.auto.control = Some(k);
        let (_, lo, default, hi) = k.settings(defs);
        let elapsed = self.tick.saturating_sub(c.start).min(c.span() - 1);
        let at = c.first + elapsed % c.length;
        let origin = c.start + elapsed / c.length * c.length;
        let current = c.parameter(defs, k, at);
        let mut v = current;
        let mut lane = c.automation.get(&k).cloned().unwrap_or_default();
        let mut remove = false;
        let mut change = false;
        let mut seek = None;
        let mut apply = false;
        let n = self.selection().len();
        let exact = lane.keys.iter().position(|p| p.tick == at);
        ui.horizontal(|ui| {
            ui.colored_label(MINT, format!("源 {at} t"));
            ui.label(if lane.keys.is_empty() {
                if lane.value.is_some() {
                    "片段常量".into()
                } else {
                    format!("源默认 {default:.2}")
                }
            } else {
                format!("{} 个关键帧", lane.keys.len())
            });
            if ui
                .small_button("还原")
                .on_hover_text("移除此参数的覆盖值与曲线")
                .clicked()
            {
                remove = true;
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = ui.available_width() - 98.;
            let slider = ui.add(egui::Slider::new(&mut v, lo..=hi).show_value(false));
            let number = ui.add(
                DragValue::new(&mut v)
                    .speed(0.01)
                    .range(lo..=hi)
                    .max_decimals(4),
            );
            if slider.changed() || number.changed() {
                if lane.keys.is_empty() {
                    lane.value = Some(v);
                } else {
                    let easing = exact.map_or(Ease::Smooth, |j| lane.keys[j].easing);
                    lane.put(Key {
                        tick: at,
                        value: v,
                        easing,
                    });
                }
                change = true;
            }
        });
        ui.horizontal(|ui| {
            if ui.button("上一帧").clicked() {
                seek = lane
                    .keys
                    .iter()
                    .rev()
                    .find(|p| p.tick < at && p.tick >= c.first)
                    .map(|p| p.tick);
            }
            if ui.button("下一帧").clicked() {
                seek = lane
                    .keys
                    .iter()
                    .find(|p| p.tick > at && p.tick < c.first + c.length)
                    .map(|p| p.tick);
            }
            if ui
                .button(if exact.is_some() {
                    "删键"
                } else {
                    "插键 K"
                })
                .clicked()
                || (exact.is_none()
                    && !ui.ctx().wants_keyboard_input()
                    && self.pending.is_none()
                    && ui.input(|i| i.key_pressed(egui::Key::K) && i.modifiers.is_none()))
            {
                if let Some(j) = exact {
                    lane.keys.remove(j);
                    if lane.keys.is_empty() {
                        lane.value = Some(v);
                    }
                } else {
                    lane.put(Key {
                        tick: at,
                        value: v,
                        easing: Ease::Smooth,
                    });
                }
                change = true;
            }
        });
        if let Some(p) = lane.keys.iter_mut().find(|p| p.tick == at) {
            ui.horizontal(|ui| {
                ui.label("到下一键");
                ComboBox::from_id_salt("clip-ease")
                    .selected_text(EASES.iter().find(|(e, _)| *e == p.easing).unwrap().1)
                    .show_ui(ui, |ui| {
                        for (e, name) in EASES {
                            change |= ui.selectable_value(&mut p.easing, e, name).changed();
                        }
                    });
            });
        }
        ui.label(
            RichText::new("双击下方曲线插键，拖动改时间和值。选中已有键后可调整到下一键的过渡。")
                .color(DIM),
        );
        if n > 1
            && ui
                .button(format!("复制本参数到所选 {n} 段"))
                .on_hover_text("按源时间复制。任一目标不兼容则整批取消。")
                .clicked()
        {
            apply = true;
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (&p, l) in &c.automation {
                if ui
                    .selectable_label(p == k, format!("{}  {}", p.settings(defs).0, l.keys.len()))
                    .clicked()
                {
                    self.batch.auto.control = Some(p);
                }
            }
        });
        let first = c.first;
        if let Some(t) = seek {
            self.stop(origin + t - first);
            self.reveal(self.tick);
        }
        if change || remove || apply {
            self.running = false;
            let ids = if apply {
                self.selection()
            } else {
                [i].into_iter().collect()
            };
            for index in ids {
                let tracks = &mut self.doc.clips[index].automation;
                if remove || lane.keys.is_empty() && lane.value.is_none() {
                    tracks.remove(&k);
                } else {
                    tracks.insert(k, lane.clone());
                }
            }
        }
    }
    pub(super) fn curve(&mut self, ui: &mut Ui, left: f32, right: f32, unit: f32, pan: f32) {
        let k = self.auto_key();
        let i = self.selected;
        let c = &self.doc.clips[i];
        let defs = &self.lib[&c.effect].effect.parameters;
        let (name, lo, base, hi) = k.settings(defs);
        let mut lane = c.automation.get(&k).cloned().unwrap_or_default();
        let (row, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 72.), Sense::click_and_drag());
        let rect = Rect::from_min_max(pos2(left, row.top()), pos2(right, row.bottom()));
        let frame = rect.shrink2(vec2(0., 7.));
        let x = |t: u32| left + (t as f32 - pan) * unit;
        let tick = |px: f32| ((px - left) / unit + pan).round().max(0.) as u32;
        // Use the source range for bounded ratios. Fit the working range of
        // wide controls to their keys, frozen while dragging.
        let pad = match k {
            Control::X | Control::Y | Control::Z => 8.,
            Control::Angle | Control::Spin => 180.,
            _ => 1.,
        };
        let mut low = (base - pad).max(lo);
        let mut high = (base + pad).min(hi);
        for value in lane.keys.iter().map(|p| p.value).chain(lane.value) {
            low = low.min((value - pad * 0.08).max(lo));
            high = high.max((value + pad * 0.08).min(hi));
        }
        let (low, high) = self.batch.auto.bounds.unwrap_or((low, high));
        let y = |v: f64| frame.bottom() - frame.height() * ((v - low) / (high - low)) as f32;
        let val = |py: f32| {
            low + (high - low) * f64::from(((frame.bottom() - py) / frame.height()).clamp(0., 1.))
        };
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 4, DEEP);
        let title = ui.painter_at(Rect::from_min_max(row.min, pos2(left - 4., row.bottom())));
        title.text(
            row.left_center() - vec2(0., 10.),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(14.),
            MINT,
        );
        title.text(
            row.left_center() + vec2(0., 11.),
            Align2::LEFT_CENTER,
            format!("自动化   ·   {:.2} – {:.2}", low, high),
            FontId::proportional(12.),
            DIM,
        );
        for f in [0., 0.5, 1.] {
            paint.hline(rect.x_range(), frame.top() + frame.height() * f, (1., EDGE));
        }
        let pointer = resp.interact_pointer_pos();
        let mouse = if resp.drag_started() {
            ui.input(|v| v.pointer.press_origin())
        } else {
            pointer
        };
        let mut hit = None;
        for r in 0..c.repeats {
            let start = c.start + r * c.length;
            let a = x(start).max(left);
            let b = x(start + c.length).min(right);
            if b <= a {
                continue;
            }
            paint.rect_filled(
                Rect::from_min_max(pos2(a, rect.top()), pos2(b, rect.bottom())),
                1,
                MINT.gamma_multiply(0.07),
            );
            let samples = ((b - a) / 2.).ceil() as u32;
            let mut points = vec![];
            for j in 0..=samples {
                let px = a + (b - a) * j as f32 / samples as f32;
                let t = c.first + tick(px).saturating_sub(start).min(c.length - 1);
                points.push(pos2(px, y(lane.at(t, base))));
            }
            paint.add(egui::Shape::line(points, (1.6, MINT)));
            for (j, p) in lane.keys.iter().enumerate() {
                if !(c.first..c.first + c.length).contains(&p.tick) {
                    continue;
                }
                let global = start + p.tick - c.first;
                let point = pos2(x(global), y(p.value));
                if mouse.is_some_and(|m| m.distance(point) < 8.) {
                    hit = Some((j, start));
                }
                paint.circle_filled(point, 4.6, if global == self.tick { PAPER } else { AMBER });
            }
        }
        paint.vline(x(self.tick), rect.y_range(), (1.4, PAPER));
        resp.clone()
            .on_hover_text("双击插入关键帧，左右拖动改时间，上下改值。右键移除。");
        if resp.drag_started() {
            self.batch.auto.drag = hit;
            self.batch.auto.bounds = Some((low, high));
        }
        let mut change = false;
        let mut seek = None;
        if let Some(p) = pointer {
            if resp.secondary_clicked()
                && let Some((j, _)) = hit
            {
                let old = lane.keys.remove(j);
                if lane.keys.is_empty() {
                    lane.value = Some(old.value);
                }
                change = true;
            } else if resp.dragged()
                && let Some((j, start)) = self.batch.auto.drag
                && j < lane.keys.len()
            {
                let first = if j == 0 {
                    c.first
                } else {
                    (lane.keys[j - 1].tick + 1).max(c.first)
                };
                let last = lane.keys.get(j + 1).map_or(c.first + c.length - 1, |n| {
                    (n.tick - 1).min(c.first + c.length - 1)
                });
                let t = (c.first + tick(p.x).saturating_sub(start)).clamp(first, last);
                lane.keys[j].tick = t;
                lane.keys[j].value = val(p.y);
                seek = Some(start + t - c.first);
                change = true;
            } else if resp.clicked() && rect.contains(p) {
                let t = tick(p.x).clamp(c.start, c.end() - 1);
                if let Some((j, start)) = hit {
                    seek = Some(start + lane.keys[j].tick - c.first);
                } else {
                    if resp.double_clicked() {
                        lane.put(Key {
                            tick: c.first + (t - c.start) % c.length,
                            value: val(p.y),
                            easing: Ease::Smooth,
                        });
                        change = true;
                    }
                    seek = Some(t);
                }
            }
        }
        if !ui.input(|v| v.pointer.primary_down()) {
            self.batch.auto.drag = None;
            self.batch.auto.bounds = None;
        }
        if change {
            self.doc.clips[i].automation.insert(k, lane);
        }
        if let Some(t) = seek {
            self.stop(t);
        }
    }
}
