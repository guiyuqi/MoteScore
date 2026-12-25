//! Projected brush. A stroke samples the stable control lattice, not emitted
//! particle indices. Input samples along a segment are spaced by screen distance.
use super::{
    DIM, MINT, Studio,
    assembly::{button, hit, pin},
    sculpt,
};
use eframe::egui::{self, Color32, Pos2, Response, Ui};
use mcfx::effect::morph::Net;
use serde_json::json;
use std::array::from_fn;
type V = [f64; 3];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Pull,
    Smooth,
    Inflate,
    Shrink,
    Weight,
    Pin,
    Erase,
}
pub(super) struct Stroke {
    before: Vec<u8>,
    last: Pos2,
}
pub(super) struct Paint {
    pub mode: Mode,
    pub radius: f32,
    pub strength: f64,
    pub weight: f64,
    pub stroke: Option<Stroke>,
}
impl Default for Paint {
    fn default() -> Self {
        Self {
            mode: Mode::Weight,
            radius: 68.,
            strength: 0.72,
            weight: 0.35,
            stroke: None,
        }
    }
}
fn normal(net: &Net, i: usize) -> V {
    let a = net[if i % 4 == 3 { i } else { i + 1 }];
    let b = net[if i.is_multiple_of(4) { i } else { i - 1 }];
    let c = net[(i + 4).min(12 + i % 4)];
    let d = net[i.saturating_sub(4).max(i % 4)];
    let u: V = from_fn(|k| a[k] - b[k]);
    let v: V = from_fn(|k| c[k] - d[k]);
    let n: V = from_fn(|k| u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]);
    let len = n.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-10);
    n.map(|x| x / len)
}
fn mean(net: &Net, i: usize) -> V {
    let mut avg = [0.; 3];
    let mut n = 0.;
    for (j, p) in net.iter().enumerate() {
        if (i / 4).abs_diff(j / 4) + (i % 4).abs_diff(j % 4) == 1 {
            for k in 0..3 {
                avg[k] += p[k];
            }
            n += 1.;
        }
    }
    avg.map(|x| x / n)
}
fn heat(w: f64) -> Color32 {
    Color32::from_rgb(
        (244. - 189. * w) as u8,
        (140. + 97. * w) as u8,
        (83. + 124. * w) as u8,
    )
}
pub(super) fn tool(p: &sculpt::Tool) -> bool {
    p.paint.as_ref().is_some_and(|s| s.stroke.is_some())
}
impl Studio {
    pub(super) fn brush_panel(&mut self, ui: &mut Ui) {
        if self.editor.sculpt.paint.is_none() && button(ui, "启用笔刷") {
            self.editor
                .sculpt
                .paint
                .get_or_insert_with(Default::default);
            self.editor.select_shape();
            self.running = false;
        }
        let t = &mut self.editor.sculpt;
        ui.horizontal(|ui| {
            ui.checkbox(&mut t.onion, "叠看相邻帧");
            if t.paint.is_some() && button(ui, "切回手柄") {
                t.paint = None;
            }
        });
        let l = &mut self.doc["emitters"][self.selected];
        let Some(p) = &mut t.paint else {
            ui.colored_label(DIM, "左键使用手柄，开启后在选中曲面的控制网上涂抹。");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (m, label) in [
                (Mode::Pull, "拉动"),
                (Mode::Smooth, "平滑"),
                (Mode::Inflate, "鼓起"),
                (Mode::Shrink, "压入"),
                (Mode::Pin, "固定"),
                (Mode::Weight, "权重"),
                (Mode::Erase, "解锁"),
            ] {
                if hit(ui.selectable_label(m == p.mode, label), label) {
                    p.mode = m;
                }
            }
        });
        ui.add(egui::Slider::new(&mut p.radius, 10.0..=260.).text("半径 px"));
        ui.add(egui::Slider::new(&mut p.strength, 0.01..=1.).text("强度"));
        if p.mode == Mode::Weight {
            ui.add(egui::Slider::new(&mut p.weight, 0.0..=1.).text("目标权重"));
        }
        ui.checkbox(&mut t.mirror, "同步左右两列");
        ui.horizontal(|ui| {
            if button(ui, "锁定根行") {
                pin(l);
            }
            if button(ui, "重置权重") {
                l["source"]["settings"]
                    .as_object_mut()
                    .unwrap()
                    .remove("weights");
            }
        });
        let s = sculpt::settings(l);
        let mut w = s.weights.unwrap_or([1.; 16]);
        ui.colored_label(MINT, "形变权重   ·   根部 → 尖端");
        egui::Grid::new("mask").spacing([3., 3.]).show(ui, |ui| {
            for (i, x) in w.iter_mut().enumerate() {
                let fill = heat(*x);
                ui.scope(|ui| {
                    ui.visuals_mut().widgets.inactive.fg_stroke.color = fill;
                    ui.add_sized(
                        [55., 20.],
                        egui::DragValue::new(x)
                            .range(0.0..=1.)
                            .fixed_decimals(3)
                            .speed(0.01),
                    );
                });
                if i % 4 == 3 {
                    ui.end_row();
                }
            }
        });
        if w != s.weights.unwrap_or([1.; 16]) {
            l["source"]["settings"]["weights"] = json!(w);
        }
        ui.colored_label(
            DIM,
            "橙色固定在参考面，青色完全跟随。左键涂抹，Esc 取消。权重影响所有形变帧。",
        );
    }
    fn dab(&mut self, rect: egui::Rect, pos: Pos2, step: egui::Vec2) {
        let Some(b) = self.editor.sculpt.paint.as_ref() else {
            return;
        };
        let l = &mut self.doc["emitters"][self.selected];
        let id = l["id"].as_str().unwrap();
        let Some(map) = self.effect.layer_map(id, self.tick) else {
            return;
        };
        let Some(surface) = self.effect.surface(id) else {
            return;
        };
        let mut s = sculpt::settings(l);
        let mut k = s.pose(self.tick);
        let mut w = s.weights.unwrap_or([1.; 16]);
        let mask = matches!(b.mode, Mode::Weight | Mode::Pin | Mode::Erase);
        let net = surface.controls(self.tick);
        let projections: [_; 16] = from_fn(|i| {
            let p = map.point(from_fn(|j| net[i][j] + k.wind[j] * w[i]));
            self.camera.project(rect, p.map(|x| x as f32))
        });
        let before = k.net;
        let fall = |i: usize| {
            let x = f64::from((1. - (pos.distance(projections[i].0) / b.radius).powi(2)).max(0.));
            x * x
        };
        let mut touched = false;
        for i in 0..16 {
            let f = if self.editor.sculpt.mirror {
                fall(i).max(fall(i ^ 3))
            } else {
                fall(i)
            };
            if f < 1e-5 {
                continue;
            }
            if mask {
                let weight = match b.mode {
                    Mode::Pin => 0.,
                    Mode::Erase => 1.,
                    _ => w[i] + (b.weight - w[i]) * b.strength * f,
                };
                w[i] = (weight * 1000.).round() / 1000.;
                touched = true;
            } else if w[i] > 0. {
                let delta: V = match b.mode {
                    Mode::Pull => map
                        .local_vector(self.camera.plane(step / projections[i].1).map(f64::from))
                        .unwrap_or_default(),
                    Mode::Smooth => {
                        let avg = mean(&before, i);
                        from_fn(|j| (avg[j] - before[i][j]) * 0.36)
                    }
                    _ => normal(&before, i).map(|x| {
                        x * if b.mode == Mode::Inflate {
                            0.085
                        } else {
                            -0.085
                        }
                    }),
                };
                for (q, d) in k.net[i].iter_mut().zip(delta) {
                    *q += d * f * b.strength;
                }
                touched |= delta != [0.; 3];
            }
        }
        if !touched {
            return;
        }
        if mask {
            s.weights = (w != [1.; 16]).then_some(w);
        } else {
            s.set(k);
        }
        l["source"]["settings"] = json!(s);
        let _ = self.validate_edit();
    }
    pub(super) fn paint_stroke(&mut self, ui: &Ui, r: &Response) -> bool {
        if !(self.sculpting()
            && self.assembly.open
            && self.assembly.page == 1
            && self.editor.is_shaping())
            || self.editor.sculpt.paint.is_none()
        {
            return false;
        }
        let (pos, down, press, esc) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let brush = self.editor.sculpt.paint.as_mut().unwrap();
        let radius = brush.radius;
        if press
            && r.hovered()
            && let Some(last) = pos
        {
            self.running = false;
            brush.stroke = Some(Stroke {
                before: self.snapshot.clone(),
                last,
            });
        }
        if let Some(mut stroke) = brush.stroke.take() {
            if esc {
                self.doc = serde_json::from_slice(&stroke.before).unwrap();
                let _ = self.validate_edit();
                self.message = "笔触已取消".into();
                return true;
            }
            if let Some(p) = pos {
                let n = ((p.distance(stroke.last) / (radius * 0.17)).ceil() as usize)
                    .clamp(usize::from(press), 24);
                for i in 1..=n {
                    let q = stroke.last.lerp(p, i as f32 / n as f32);
                    if r.rect.contains(q) {
                        self.dab(r.rect, q, (p - stroke.last) / n as f32);
                    }
                }
                stroke.last = p;
            }
            if down {
                self.editor.sculpt.paint.as_mut().unwrap().stroke = Some(stroke);
            } else if self.snapshot != stroke.before {
                self.remember(stroke.before);
                self.message = "笔触已应用   ·   Ctrl+Z 撤销整笔".into();
            }
            return true;
        }
        false
    }
    pub(super) fn brush_overlay(&self, ui: &Ui, r: &Response) {
        if !self.sculpting() || !self.editor.is_shaping() {
            return;
        }
        let Some(surface) = self
            .effect
            .surface(self.doc["emitters"][self.selected]["id"].as_str().unwrap())
        else {
            return;
        };
        let Some(map) = self.effect.layer_map(
            self.doc["emitters"][self.selected]["id"].as_str().unwrap(),
            self.tick,
        ) else {
            return;
        };
        let tool = &self.editor.sculpt;
        let painter = ui.painter_at(r.rect);
        let project = |point: V| {
            self.camera
                .project(r.rect, map.point(point).map(|x| x as f32))
                .0
        };
        let s = &surface.settings;
        if tool.onion {
            for (k, color) in [
                (
                    s.keys.iter().rev().find(|k| k.tick < self.tick),
                    Color32::LIGHT_BLUE,
                ),
                (
                    s.keys.iter().find(|k| k.tick > self.tick),
                    Color32::LIGHT_RED,
                ),
            ] {
                if let Some(k) = k {
                    for i in (0..s.count).step_by(s.count.div_ceil(192)) {
                        painter.circle_stroke(
                            project(surface.point(k.tick, i)),
                            2.,
                            (1., color.gamma_multiply(0.72)),
                        );
                    }
                }
            }
        }
        let painting = self.assembly.open && self.assembly.page == 1 && tool.paint.is_some();
        if painting || s.weights.is_some() {
            let wind = s.pose(self.tick).wind;
            let w = s.weights.unwrap_or([1.; 16]);
            for (i, p) in surface.controls(self.tick).into_iter().enumerate() {
                let q = project(from_fn(|j| p[j] + wind[j] * w[i]));
                painter.circle_filled(q, if painting { 5. } else { 3. }, heat(w[i]));
                if w[i] == 0. {
                    painter.circle_stroke(q, 8., (1.4, heat(0.)));
                }
            }
        }
        if painting && let Some(p) = r.hover_pos() {
            let radius = tool.paint.as_ref().unwrap().radius;
            painter.circle_stroke(p, radius, (1.4, MINT));
            painter.circle_filled(p, radius, MINT.gamma_multiply(0.06));
        }
    }
}
