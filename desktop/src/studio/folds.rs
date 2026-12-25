//! Editable radial patch strips. Positions are ordinary bicubic nets and all
//! animation commands write regular keys so the sculpt tools remain available.
use super::{
    DIM, MINT, Studio,
    assembly::{button, hit},
    forms, layers, sculpt,
};
use eframe::egui::{self, Color32, DragValue, Pos2, Rect, Response, Ui};
use mcfx::effect::{
    LayerMap,
    ink::{Kind, Layer},
    morph::{Key, Layout, Net},
    rig::{Edge, Seam},
};
use serde_json::json;
use std::array::from_fn;

pub(super) struct FoldTools {
    number: usize,
    radius: f64,
    angle: f64,
    first: Option<(usize, Edge)>,
    pub snapping: bool,
    smooth: bool,
}
impl Default for FoldTools {
    fn default() -> Self {
        Self {
            number: 8,
            radius: 4.65,
            angle: 136.,
            first: None,
            snapping: false,
            smooth: false,
        }
    }
}
fn strip(i: usize, n: usize, radius: f64, degrees: f64, openness: f64) -> Net {
    from_fn(|j| {
        let u = (j % 4) as f64 / 3.;
        let v = (j / 4) as f64 / 3.;
        let t = i as f64 + u;
        let r = radius * (0.044 + 0.956 * v);
        let a = (t / n as f64 - 0.5) * degrees.to_radians() * openness;
        let fold = if i.is_multiple_of(2) { u } else { 1. - u };
        let root = 1.07;
        [
            r * a.sin(),
            root + r * a.cos(),
            (fold - 0.5) * (0.4 + 0.65 * (1. - openness)) * v + (a * 2.).cos() * v * 0.18,
        ]
    })
}
impl Studio {
    fn new_folds(&mut self, duration: u32) {
        let tools = &self.assembly.folds;
        let n = tools.number;
        let list = self.doc["emitters"].as_array_mut().unwrap();
        if list.len() == 1 && list[0]["id"] == "empty_canvas" {
            list.clear();
        }
        if list.len() + n > 128 {
            self.message = "最多 128 个图层".into();
            return;
        }
        let first = list.len();
        for i in 0..n {
            let mut l = forms::piece("方片", duration, list.len());
            let mut s = sculpt::settings(&l);
            let shape = strip(i, n, tools.radius, tools.angle, 1.);
            l["label"] = json!(format!("折面 {}", i + 1));
            s.reference = shape;
            s.keys = vec![Key::new(0, shape)];
            s.layout = Layout::Area;
            s.count = 56;
            s.tip = Some([0.012, 0.42, 0.39]);
            l["source"]["settings"] = json!(s);
            l["output"]["config"] =
                json!({"color":{"const":[0.005,0.055,0.145]},"scale":{"const":0.5}});
            if i > 0 {
                l["seam"] = json!(Seam {
                    master: list[first + i - 1]["id"].as_str().unwrap().into(),
                    from: Edge::Right,
                    to: Edge::Left,
                    flip: false,
                    smooth: false
                });
            }
            layers::append(list, l);
        }
        self.focus_node(super::Node::Layer(first));
        self.editor.select_shape();
        self.jump(72.min(duration - 1));
    }
    fn fold_group(&self) -> Vec<usize> {
        let a = self.doc["emitters"].as_array().unwrap();
        let mut ids = vec![self.selected];
        for _ in 0..a.len() {
            let n = ids.len();
            for (i, l) in a.iter().enumerate() {
                if !ids.contains(&i)
                    && ids.iter().any(|&j| {
                        l["seam"]["master"] == a[j]["id"] || a[j]["seam"]["master"] == l["id"]
                    })
                {
                    ids.push(i);
                }
            }
            if ids.len() == n {
                break;
            }
        }
        ids.sort();
        ids
    }
    fn fold_action(&mut self, op: &str, duration: u32) {
        let t = |k: u32| ((duration - 1) * k + 91) / 183;
        let group = self.fold_group();
        let n = group.len();
        let pivot = self.doc["emitters"][group[0]]["source"]["settings"]["reference"][0][1]
            .as_f64()
            .unwrap_or(1.);
        for (i, &ix) in group.iter().enumerate() {
            let l = &mut self.doc["emitters"][ix];
            let mut s = sculpt::settings(l);
            let fold = |amount: f64| {
                s.reference.map(|[x, y, z]| {
                    let angle = x.atan2(y - pivot);
                    let r = (y - pivot).hypot(x);
                    let a = angle * amount;
                    [a.sin() * r, pivot + a.cos() * r, z * (2.2 - 1.2 * amount)]
                })
            };
            match op {
                "展扇" => {
                    let closed = fold(0.055);
                    let mut start = Key::new(0, closed);
                    start.spread = [3.6, 2.3, 2.];
                    let overshoot = fold(1.045);
                    s.set(start);
                    s.set(Key::new(t(24), closed));
                    s.set(Key::new(t(51), overshoot));
                    s.set(Key::new(t(61), s.reference));
                }
                "挥扇" => {
                    for (tick, angle, depth) in [
                        (78, 0., 0.),
                        (96, -0.13, -0.16),
                        (114, 0.22, 0.31),
                        (132, 0., 0.),
                    ] {
                        let r = LayerMap::rotation([depth * 57.29578, 0., angle * 57.29578]);
                        let net = s.reference.map(|[x, y, z]| {
                            let [x, y, z] = r.vector([x, y - pivot, z]);
                            [x, y + pivot, z]
                        });
                        s.set(Key::new(t(tick), net));
                    }
                }
                "收扇" => {
                    let closed = fold(0.07);
                    s.set(Key::new(t(133), s.reference));
                    s.set(Key::new(t(157), closed));
                }
                "化散" => {
                    let mut k = s.pose(t(181));
                    k.spread = [3.5, 2., 2.5];
                    k.wind = [1.3, 1.35, -0.4];
                    s.set(k);
                    l["reveal"] = json!({"keyframes":[{"tick":0,"value":0.17},{"tick":t(24),"value":0.35},{"tick":t(60),"value":1.},{"tick":t(138),"value":1.},{"tick":t(157),"value":0.38},{"tick":t(182),"value":0.}]});
                }
                "描扇骨" => {
                    s.paint
                        .retain(|l| !matches!(l.name.as_str(), "左缘" | "右缘"));
                    for u in 0..=usize::from(i + 1 == n) {
                        s.paint.push(Layer {
                            kind: Kind::Line,
                            name: if u == 0 { "左缘" } else { "右缘" }.into(),
                            samples: 14,
                            path: vec![[u as f64, 0.], [u as f64, 1.]],
                            color: [1., 0.32, 0.032],
                            end: [1., 0.88, 0.33],
                            ..Default::default()
                        })
                    }
                }
                _ => {}
            }
            l["source"]["settings"] = json!(s);
        }
        self.jump(t(72));
    }
    pub(super) fn folds_panel(&mut self, ui: &mut Ui, duration: u32) {
        ui.colored_label(MINT, "径向折面阵列");
        let f = &mut self.assembly.folds;
        ui.horizontal_wrapped(|ui| {
            ui.add(DragValue::new(&mut f.number).range(2..=24).prefix("面数 "));
            ui.add(
                DragValue::new(&mut f.radius)
                    .range(0.5..=20.)
                    .speed(0.05)
                    .prefix("半径 "),
            );
            ui.add(DragValue::new(&mut f.angle).range(10.0..=240.).suffix("°"));
        });
        if button(ui, "添加扇面") {
            self.new_folds(duration);
        }
        if !self.sculpting() {
            return;
        }
        let n = self.fold_group().len();
        ui.label(format!("相连 {n} 面   ·   作用于整个连接组"));
        ui.horizontal_wrapped(|ui| {
            for op in ["描扇骨", "展扇", "收扇", "化散", "挥扇"] {
                if button(ui, op) && duration >= 12 {
                    self.fold_action(op, duration);
                }
            }
        });
        ui.separator();
        let f = &mut self.assembly.folds;
        ui.horizontal(|ui| {
            hit(ui.checkbox(&mut f.snapping, "边缘吸附"), "边缘吸附");
            ui.checkbox(&mut f.smooth, "平滑切线");
        });
        ui.colored_label(DIM, "从要移动的边中点拖到目标边。方向自动匹配，Esc 取消。");
        if button(ui, "编辑驱动面") {
            let a = self.doc["emitters"].as_array().unwrap();
            if let Some(i) = a
                .iter()
                .position(|x| x["id"] == a[self.selected]["seam"]["master"])
            {
                self.focus_node(super::Node::Layer(i));
                self.assembly.folds.snapping = false;
            }
        }
        if button(ui, "跨面绘制") {
            self.choose_tab(super::Tab::Ink);
            self.ink.open_routes();
        }
    }
    pub(super) fn snapping(&self) -> bool {
        self.tab == super::Tab::Draw
            && self.assembly.open
            && self.assembly.page == 3
            && self.assembly.folds.snapping
    }
    fn edge_points(&self, rect: Rect, i: usize, edge: Edge) -> Option<[Pos2; 4]> {
        let id = self.doc["emitters"][i]["id"].as_str()?;
        let net = self.effect.surface(id)?.controls(self.tick);
        let map = self.effect.layer_map(id, self.tick)?;
        Some(from_fn(|k| {
            self.camera
                .project(rect, map.point(net[edge.index(k, 0)]).map(|v| v as f32))
                .0
        }))
    }
    pub(super) fn seam_gesture(&mut self, ui: &Ui, r: &Response, paint: bool) {
        let (p, down, press, cancel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        if cancel {
            self.assembly.folds.first = None;
            return;
        }
        let start = self.assembly.folds.first;
        let mut best = None;
        let mut dist = 22.;
        for i in 0..self.doc["emitters"].as_array().unwrap().len() {
            for edge in Edge::ALL {
                if let Some(a) = self.edge_points(r.rect, i, edge) {
                    let c = a[0].lerp(a[1], 0.75).lerp(a[3].lerp(a[2], 0.75), 0.5);
                    if let Some(p) = p
                        && c.distance(p) < dist
                        && start.is_none_or(|(j, _)| j != i)
                    {
                        dist = c.distance(p);
                        best = Some((i, edge));
                    }
                    if paint {
                        let color = if Some((i, edge)) == start || Some((i, edge)) == best {
                            Color32::GOLD
                        } else if self.selected == i {
                            MINT
                        } else {
                            DIM
                        };
                        let painter = ui.painter_at(r.rect);
                        painter.circle_filled(c, 5., color);
                        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                            a,
                            false,
                            Color32::TRANSPARENT,
                            (1.4, color),
                        ));
                        if Some((i, edge)) == start
                            && let Some(p) = p
                        {
                            painter.line_segment([c, p], (2., Color32::GOLD));
                        }
                    }
                }
            }
        }
        if paint {
            return;
        }
        if down && press && r.hovered() {
            self.assembly.folds.first = best;
        }
        if !down
            && let Some((i, to)) = self.assembly.folds.first.take()
            && let Some((j, from)) = best
        {
            let a = self.edge_points(r.rect, i, to).unwrap();
            let b = self.edge_points(r.rect, j, from).unwrap();
            let flip = a[0].distance(b[3]) + a[3].distance(b[0])
                < a[0].distance(b[0]) + a[3].distance(b[3]);
            let master = self.doc["emitters"][j]["id"].as_str().unwrap().to_string();
            self.doc["emitters"][i]["seam"] = json!(Seam {
                master,
                from,
                to,
                flip,
                smooth: self.assembly.folds.smooth
            });
            self.finish_edit();
        }
        if self.assembly.folds.first.is_none() {
            self.camera.navigate(r, self.invert_x)
        }
    }
}
