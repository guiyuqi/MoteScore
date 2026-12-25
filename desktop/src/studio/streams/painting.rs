use super::*;
use crate::studio::ink_ui::projection;
use egui::{Pos2, Response};

type Uv = [f64; 2];
struct Drag {
    id: String,
    at: Pos2,
    meshes: Vec<(String, String, projection::Mesh)>,
    parts: Vec<(String, Vec<Uv>)>,
    gap: bool,
}
pub(super) struct Brush {
    mode: usize,
    radius: f64,
    strength: f64,
    drag: Option<Drag>,
}
impl Default for Brush {
    fn default() -> Self {
        Self {
            mode: 0,
            radius: 0.12,
            strength: 1.,
            drag: None,
        }
    }
}
const MODES: [(&str, &str); 6] = [
    ("region", "区域"),
    ("thin", "减量"),
    ("recover", "恢复"),
    ("direction", "方向"),
    ("speed", "速度"),
    ("gradient", "渐变"),
];
impl Studio {
    pub(in crate::studio::streams) fn mark_controls(&mut self, ui: &mut Ui) {
        let brush = &mut self.channels.brush;
        ui.horizontal_wrapped(|ui| {
            for (i, (_, name)) in MODES.iter().enumerate() {
                if super::super::assembly::hit(ui.selectable_value(&mut brush.mode, i, *name), name)
                {
                    brush.strength = if i == 4 { 1.6 } else { 1. };
                }
            }
        });
        ui.add(egui::Slider::new(&mut brush.radius, 0.005..=0.5).text("半径"));
        ui.add(
            egui::Slider::new(
                &mut brush.strength,
                0.0..=if brush.mode == 4 { 3. } else { 1. },
            )
            .text(if brush.mode == 4 { "倍率" } else { "强度" }),
        );
        ui.label(
            [
                "只在涂过的区域发射",
                "降低出生密度",
                "恢复密度",
                "沿笔迹方向发射",
                "调节局部初速",
                "由稀到密",
            ][brush.mode],
        );
        ui.colored_label(DIM, "左键划过曲面 · Esc 取消\n跨面纹路按实际面片记录");
        let s = &mut self.doc["emitters"][self.selected]["emission"]["surface"];
        if let Some(a) = s.get_mut("marks").and_then(Value::as_array_mut) {
            ui.label(format!("{} 段笔迹", a.len()));
            if ui.button("清除本组笔迹").clicked() {
                a.clear();
            }
        }
    }
    fn marking(&self) -> bool {
        self.tab == Tab::Emit
            && self.channels.page == 2
            && self.doc["emitters"][self.selected]["emission"]["surface"].is_object()
    }
    pub(in crate::studio) fn mark_dragging(&self) -> bool {
        self.marking() && self.channels.brush.drag.is_some()
    }
    fn paint_meshes(
        &self,
        root: usize,
        rect: egui::Rect,
    ) -> Vec<(String, String, projection::Mesh)> {
        let src = &self.doc["emitters"][self.selected]["emission"]["surface"];
        let mut ids = if src["source"] == "route" {
            self.routes()
                .iter()
                .filter(|r| src["route"] == r.id)
                .flat_map(|r| r.parts.iter().map(|p| p.surface.clone()))
                .collect::<Vec<_>>()
        } else {
            vec![
                self.doc["emitters"][root]["id"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
            ]
        };
        ids.sort();
        ids.dedup();
        let mut meshes = vec![];
        for patch in ids {
            if let Some(l) = self.doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|l| l["id"] == patch)
            {
                for key in std::iter::once(&l["id"]).chain(
                    l["copies"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|v| &v["id"]),
                ) {
                    if let Some(m) = projection::mesh(self, key.as_str().unwrap(), rect) {
                        meshes.push((patch.clone(), key.as_str().unwrap().to_owned(), m));
                    }
                }
            }
        }
        meshes
    }
    pub(in crate::studio) fn stream_input(&mut self, ui: &Ui, r: &Response) -> bool {
        let p = ui.input(|i| i.pointer.latest_pos());
        let press = r.contains_pointer() && ui.input(|i| i.pointer.primary_pressed());
        if press
            && ui.input(|i| i.modifiers.alt)
            && let Some(p) = p
        {
            if self.motion_pick(p, r.rect) {
                return true;
            }
            if let Ok(frame) = self.effect.frame(self.tick)
                && let Some((_, id)) = frame
                    .iter()
                    .filter(|s| s.index & mcfx::effect::RELEASE_INDEX != 0)
                    .map(|s| {
                        (
                            self.camera
                                .project(r.rect, s.position.map(|x| x as f32))
                                .0
                                .distance(p),
                            s.emitter,
                        )
                    })
                    .filter(|(d, _)| *d <= 14.)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                && let Some(i) = self.doc["emitters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .position(|l| {
                        l["id"] == id
                            || l["copies"]
                                .as_array()
                                .is_some_and(|a| a.iter().any(|c| c["id"] == id))
                    })
            {
                self.focus_node(Node::Layer(i));
                self.channels = Default::default();
            }
            return true;
        }
        if self.tempo_open() && !self.editor.observe && self.tempo_input(ui, r) {
            return true;
        }
        if !self.marking() {
            self.channels.brush.drag = None;
            return false;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.channels.brush.drag = None;
            return true;
        }
        let id = self.doc["emitters"][self.selected]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        if press
            && let Some(at) = p
            && let Some(root) = self.material_index(self.selected)
        {
            self.running = false;
            let meshes = self.paint_meshes(root, r.rect);
            if !meshes.iter().any(|(_, _, mesh)| mesh.pick(at).is_some()) {
                self.camera.navigate(r, self.invert_x);
                return true;
            }
            self.channels.brush.drag = Some(Drag {
                id: id.clone(),
                at,
                meshes,
                parts: vec![],
                gap: false,
            });
        }
        let brush = &mut self.channels.brush;
        let Some(drag) = &mut brush.drag else {
            self.camera.navigate(r, self.invert_x);
            return true;
        };
        if drag.id != id {
            brush.drag = None;
            return true;
        }
        if let Some(p) = p {
            let steps = (p.distance(drag.at) / 4.).ceil().clamp(1., 256.) as usize;
            for i in 1..=steps {
                let q = drag.at.lerp(p, i as f32 / steps as f32);
                let Some((name, (uv, _))) = drag
                    .meshes
                    .iter()
                    .filter_map(|(name, _, m)| m.pick(q).map(|hit| (name, hit)))
                    .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
                else {
                    drag.gap = true;
                    continue;
                };
                if drag.gap
                    || drag
                        .parts
                        .last()
                        .is_none_or(|(k, path)| k != name || path.len() == 256)
                {
                    drag.parts.push((name.clone(), vec![]));
                    drag.gap = false;
                }
                let path = &mut drag.parts.last_mut().unwrap().1;
                let uv = projection::material(uv);
                if path.last() != Some(&uv) {
                    path.push(uv);
                }
            }
            drag.at = p;
        }
        if ui.input(|i| i.pointer.primary_released()) {
            let data = brush.drag.take().unwrap();
            if data.parts.is_empty() {
                self.message = "笔迹没有落到发射曲面上".into();
                return true;
            }
            let src = &mut self.doc["emitters"][self.selected]["emission"]["surface"];
            if !src["marks"].is_array() {
                src["marks"] = json!([]);
            }
            for (patch, path) in data.parts {
                src["marks"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"patch":patch,"path":path,"radius":brush.radius,
                    "mode":MODES[brush.mode].0,"strength":brush.strength}));
            }
            self.finish_edit();
        }
        true
    }
    pub(in crate::studio) fn mark_overlay(&self, ui: &Ui, r: &Response) -> bool {
        if !self.marking() {
            return false;
        }
        let paint = ui.painter_at(r.rect);
        let draw = |id: &str, uv: &[Uv], color, arrow: bool| {
            if let Some(net) = projection::net(self, id)
                && let Some(map) = self.effect.layer_map(id, self.tick)
            {
                let mut last = None;
                for q in uv {
                    let w = map
                        .point(mcfx::effect::morph::patch(&net, *q))
                        .map(|x| x as f32);
                    let p = self.camera.project(r.rect, w).0;
                    if let Some(a) = last {
                        if arrow && Some(q) == uv.last() && p.distance(a) > 0.01 {
                            paint.arrow(a, (p - a).normalized() * 12., (2., color));
                        } else {
                            paint.line_segment([a, p], (2., color));
                        }
                    } else {
                        paint.circle_filled(p, 3., color);
                    }
                    last = Some(p);
                }
            }
        };
        if let Some(items) =
            self.doc["emitters"][self.selected]["emission"]["surface"]["marks"].as_array()
        {
            for m in items {
                let path: Vec<Uv> = serde_json::from_value(m["path"].clone()).unwrap();
                let id = m["patch"].as_str().unwrap();
                let tint = match m["mode"].as_str() {
                    Some("thin") => Color32::LIGHT_RED,
                    Some("speed") => Color32::GOLD,
                    Some("direction") => Color32::LIGHT_BLUE,
                    _ => MINT,
                };
                draw(id, &path, tint, m["mode"] == "direction");
                if let Some(l) = self.doc["emitters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|l| l["id"] == id)
                {
                    for copy in l["copies"].as_array().into_iter().flatten() {
                        draw(
                            copy["id"].as_str().unwrap(),
                            &path,
                            tint.gamma_multiply(0.7),
                            m["mode"] == "direction",
                        );
                    }
                }
            }
        }
        if let Some(d) = &self.channels.brush.drag {
            for (id, path) in &d.parts {
                draw(id, path, Color32::GOLD, self.channels.brush.mode == 3);
            }
        }
        if let Some(p) = r.hover_pos()
            && let Some(root) = self.material_index(self.selected)
        {
            let on_hover;
            let meshes = if let Some(d) = &self.channels.brush.drag {
                &d.meshes
            } else {
                on_hover = self.paint_meshes(root, r.rect);
                &on_hover
            };
            if let Some((id, (uv, _))) = meshes
                .iter()
                .filter_map(|(_, id, m)| m.pick(p).map(|hit| (id, hit)))
                .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
            {
                let radius = self.channels.brush.radius;
                let outline: Vec<_> = (0..=36)
                    .map(|i| {
                        let (y, x) = (f64::from(i) * std::f64::consts::TAU / 36.).sin_cos();
                        [
                            (uv[0] + x * radius).clamp(0., 1.),
                            (uv[1] + y * radius).clamp(0., 1.),
                        ]
                    })
                    .collect();
                draw(id, &outline, Color32::WHITE, false);
                paint.circle_filled(p, 2., Color32::WHITE);
            } else {
                paint.circle_stroke(p, 5., (1., DIM));
            }
        }
        true
    }
}
