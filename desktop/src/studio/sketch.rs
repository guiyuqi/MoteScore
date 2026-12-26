use super::{DIM, MINT, Studio, accent, layers};
use crate::view::{Camera, V, add, scale};
use eframe::egui::{self, Color32, Pos2, Rect, Ui, Vec2};
use mcfx::effect::LayerMap;
use serde_json::{Value, json};

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Sketch {
    axis: usize,
    height: f32,
    grid: f32,
    closed: bool,
    vertices: Vec<V>,
}

impl Sketch {
    pub(super) fn restorable(&self) -> bool {
        self.axis < 3
            && self.vertices.len() <= 65536
            && self.height.is_finite()
            && self.grid.is_finite()
            && self
                .vertices
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() <= 1e6)
    }

    pub(super) fn on_plane(
        axis: usize,
        height: f32,
        camera: Camera,
        rect: Rect,
        mouse: Pos2,
        map: LayerMap,
    ) -> Option<V> {
        Self {
            axis,
            height,
            ..Default::default()
        }
        .intersect(camera, rect, mouse, map)
    }
    // Invert the same perspective projection as the viewport, intersecting the
    // pointer ray with the chosen plane in the moving effect's coordinate system.
    fn intersect(&self, camera: Camera, rect: Rect, mouse: Pos2, map: LayerMap) -> Option<V> {
        let plane = camera.plane((mouse - rect.center()) / camera.base(rect));
        let (s, c) = camera.yaw.sin_cos();
        let (u, v) = camera.pitch.sin_cos();
        // Transform both rays into the new ungrouped layer's coordinate system.
        let local = |v: V| {
            map.local_vector(v.map(f64::from))
                .map(|p| p.map(|x| x as f32))
        };
        let forward = local([s * v, u, c * v])?;
        let plane = local(plane)?;
        let center = map.local(camera.target.map(f64::from))?.map(|x| x as f32);
        let axis = self.axis;
        let h = self.height - center[axis];
        let denom = forward[axis] - plane[axis] / 25.;
        let axis_vector = std::array::from_fn(|i| if i == axis { 1. } else { 0. });
        let relative_epsilon = 0.025 / distance(map.vector(axis_vector).map(|v| v as f32), [0.; 3]);
        if denom.abs() < relative_epsilon {
            return None;
        }
        let mut depth = (h - plane[axis]) / denom;
        let w = 1. - depth / 25.;
        if !(0.4..=2.).contains(&w) {
            if forward[axis].abs() < relative_epsilon {
                return None;
            }
            depth = (h - plane[axis] * w.clamp(0.4, 2.)) / forward[axis];
        }
        let mut p = add(
            center,
            add(
                scale(forward, depth),
                scale(plane, (1. - depth / 25.).clamp(0.4, 2.)),
            ),
        );
        if self.grid > 0. {
            p = p.map(|x| (x / self.grid).round() * self.grid);
        }
        p[axis] = self.height;
        p.iter()
            .all(|v| v.is_finite() && v.abs() <= 1e6)
            .then_some(p)
    }

    pub(super) fn active(&self) -> bool {
        !self.vertices.is_empty()
    }
    pub(super) fn ready(&self) -> bool {
        self.vertices.len() >= if self.closed { 3 } else { 2 }
    }
    pub(super) fn layer(&self, duration: u32) -> Value {
        let mut layer = layers::layer("stroke", duration);
        let mut len: f32 = self
            .vertices
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .sum();
        if self.closed {
            len += distance(self.vertices[0], *self.vertices.last().unwrap());
        }
        let n = ((len * 12.).ceil() as usize).clamp(self.vertices.len(), 16384);
        layer["source"]["settings"] = json!({"vertices":{"const":self.vertices},"count":{"const":n},"closed":{"const":self.closed}});
        layer
    }
}
fn distance(a: V, b: V) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

impl Studio {
    pub(super) fn add_art(&mut self, layer: Value) -> bool {
        let layers = self.doc["emitters"].as_array_mut().unwrap();
        if layers.len() >= 128 {
            self.message = "图层已达到 128 层".into();
            return false;
        }
        let i = layers::append(layers, layer);
        let Ok(Some(prev)) = self.validate_edit() else {
            return false;
        };
        self.remember(prev);
        self.motion_tab = false;
        self.focus_node(super::Node::Layer(i));
        self.point = 0;
        self.running = false;
        self.editor.select_shape();
        self.message = "已添加图层，修改右侧参数可调整采样与阵列".into();
        true
    }
    pub(super) fn sketch_tools(&mut self, ui: &mut Ui) {
        if self.pending.is_some()
            || self.anim.preset.is_some()
            || self.anim.timing.is_some()
            || self.arrange.clips.is_some()
            || self.arrange.grouping.is_some()
        {
            ui.label("正在绘制折线");
            return;
        }
        let Some(draft) = &mut self.sketch else {
            return;
        };
        let mut finish = false;
        let mut cancel = false;
        ui.horizontal_wrapped(|ui| {
            ui.add_space(8.);
            ui.label("绘制面");
            ui.add_enabled_ui(draft.vertices.is_empty(), |ui| {
                for (axis, label) in [(1, "XZ"), (2, "XY"), (0, "YZ")] {
                    if ui.selectable_value(&mut draft.axis, axis, label).clicked() {
                        self.camera.pitch = if axis == 1 {
                            std::f32::consts::FRAC_PI_2
                        } else {
                            0.
                        };
                        self.camera.yaw = if axis == 0 {
                            std::f32::consts::FRAC_PI_2
                        } else {
                            0.
                        };
                    }
                }
                ui.add(
                    egui::DragValue::new(&mut draft.height)
                        .prefix(["X ", "Y ", "Z "][draft.axis])
                        .speed(0.05)
                        .range(-1e6..=1e6),
                );
            });
            egui::ComboBox::from_id_salt("sketch_step")
                .width(85.)
                .selected_text(if draft.grid == 0. {
                    "自由".to_string()
                } else {
                    format!("1/{} 格", (1. / draft.grid) as u32)
                })
                .show_ui(ui, |ui| {
                    for (v, label) in [
                        (0., "自由"),
                        (0.25, "1/4 格"),
                        (0.125, "1/8 格"),
                        (0.0625, "1/16 格"),
                    ] {
                        ui.selectable_value(&mut draft.grid, v, label);
                    }
                });
            ui.checkbox(&mut draft.closed, "闭合");
            if ui.button("退一点").clicked()
                || (!ui.ctx().wants_keyboard_input()
                    && ui.input(|i| i.key_pressed(egui::Key::Backspace)))
            {
                draft.vertices.pop();
            }
            finish = accent(ui, "完成")
                || (!ui.ctx().wants_keyboard_input()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            cancel = ui.button("取消").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        if cancel {
            self.sketch = None;
            self.message = "绘制已取消".into();
        } else if finish {
            if draft.vertices.len() < if draft.closed { 3 } else { 2 } {
                self.message = "折线至少需要 2 个点，闭合图案至少需要 3 个点".into();
            } else {
                let layer =
                    draft.layer(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32);
                if self.add_art(layer) {
                    self.sketch = None;
                }
            }
        }
    }

    pub(super) fn paint_sketch(&mut self, ui: &Ui, response: &egui::Response) {
        let Some(draft) = &mut self.sketch else {
            return;
        };
        let rect = response.rect;
        let Some(map) = self.effect.parent_map(self.tick, false, None) else {
            return;
        };
        let screen = |p: V| {
            self.camera
                .project(rect, map.point(p.map(f64::from)).map(|x| x as f32))
                .0
        };
        let cursor = response
            .hover_pos()
            .and_then(|m| draft.intersect(self.camera, rect, m, map));
        if let Some(p) = cursor {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if response.clicked()
                && draft.vertices.len() < 4096
                && draft.vertices.last() != Some(&p)
            {
                if draft.vertices.len() >= 3 && draft.vertices[0] == p {
                    draft.closed = true;
                } else {
                    draft.vertices.push(p);
                }
            }
        }
        let painter = ui.painter_at(rect);
        let mut path: Vec<_> = draft.vertices.iter().copied().map(screen).collect();
        for &p in &path {
            painter.circle_filled(p, 4., MINT);
        }
        if draft.closed && path.len() > 2 {
            path.push(path[0]);
        }
        if path.len() >= 2 {
            painter.add(egui::Shape::line(path, (1.6, MINT)));
        }
        let label = if let Some(p) = cursor {
            let mouse = screen(p);
            if let Some(last) = draft.vertices.last() {
                painter.line_segment([screen(*last), mouse], (1., DIM));
            }
            painter.circle_stroke(mouse, 6., (1.5, Color32::GOLD));
            format!(
                "{} 点   X {:.2}   Y {:.2}   Z {:.2}",
                draft.vertices.len(),
                p[0],
                p[1],
                p[2]
            )
        } else {
            "单击放点   ·   拖动空白换视角   ·   Enter 完成".to_string()
        };
        painter.text(
            rect.right_top() + Vec2::new(-16., 16.),
            egui::Align2::RIGHT_TOP,
            label,
            egui::FontId::proportional(14.),
            MINT,
        );
    }
    pub(super) fn start_sketch(&mut self) {
        if self.sketch.is_some() {
            return;
        }
        self.sketch = Some(Sketch {
            axis: 1,
            grid: 0.125,
            ..Default::default()
        });
        self.running = false;
        self.message = "单击放置顶点   ·   Backspace 退一点   ·   Enter 完成   ·   Esc 取消".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plane_intersections_respect_pan_perspective_and_motion() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(860., 520.));
        let camera = Camera {
            yaw: 0.77,
            pitch: 0.63,
            zoom: 2.,
            target: [-0.3, 0.8, 1.2],
        };
        let p = [2., 1.25, 0.75];
        let origin = [0.8, 0.2, -1.];
        let mouse = camera.project(rect, add(p, origin)).0;
        let origin = mcfx::effect::Effect::parse(super::super::RING)
            .unwrap()
            .parent_map(0, true, None)
            .unwrap()
            .shift(origin.map(f64::from));
        for axis in 0..3 {
            let draft = Sketch {
                axis,
                height: p[axis],
                grid: 0.,
                ..Default::default()
            };
            let q = draft.intersect(camera, rect, mouse, origin).unwrap();
            assert!(distance(p, q) < 1e-5);
        }
        let composed = mcfx::effect::Effect::parse(super::super::ORRERY)
            .unwrap()
            .parent_map(32, false, None)
            .unwrap();
        let mouse = camera
            .project(rect, composed.point(p.map(f64::from)).map(|v| v as f32))
            .0;
        let draft = Sketch {
            axis: 1,
            height: p[1],
            ..Default::default()
        };
        assert!(distance(p, draft.intersect(camera, rect, mouse, composed).unwrap()) < 1e-5);
        let sideways = Camera {
            pitch: 0.,
            yaw: 0.,
            ..camera
        };
        let sketch = Sketch {
            axis: 1,
            ..Default::default()
        };
        assert!(
            sketch
                .intersect(sideways, rect, rect.center(), origin)
                .is_none()
        );
    }
}
