use super::*;
use eframe::egui::{Pos2, Rect, Response, vec2};
use mcfx::effect::morph::{Net, patch};
use std::array::from_fn;

fn local_path(layer: &Layer) -> Vec<Uv> {
    layer
        .path
        .iter()
        .map(|&q| layer.domain.map_or(q, |d| d.local(q)))
        .collect()
}
fn on_patch(q: Uv) -> bool {
    q.into_iter().all(|x| (0.0..=1.0).contains(&x))
}
pub(in crate::studio) struct Stroke {
    id: String,
    path: Vec<Uv>,
    last: Pos2,
    mesh: Mesh,
    adjust: Option<(Vec<Uv>, usize, Uv)>,
}
#[derive(Clone, Copy)]
struct Vertex {
    p: Pos2,
    depth: f32,
    uv: Uv,
    scale: f32,
}
const N: usize = 24;
pub(in crate::studio) struct Mesh {
    v: Vec<Vertex>,
}
impl Mesh {
    pub(in crate::studio) fn pick(&self, at: Pos2) -> Option<(Uv, f32)> {
        let mut best = None;
        let mut depth = f32::NEG_INFINITY;
        for j in 0..N {
            for i in 0..N {
                let k = j * (N + 1) + i;
                let [a, b, c, d] = [k, k + 1, k + N + 1, k + N + 2].map(|ix| self.v[ix]);
                for [a, b, c] in [[a, b, c], [c, b, d]] {
                    let (u, v, r) = (b.p - a.p, c.p - a.p, at - a.p);
                    let det = u.x * v.y - u.y * v.x;
                    if det.abs() < 1e-6 {
                        continue;
                    }
                    let x = (r.x * v.y - r.y * v.x) / det;
                    let y = (u.x * r.y - u.y * r.x) / det;
                    if x < -0.0001 || y < -0.0001 || x + y > 1.0001 {
                        continue;
                    }
                    let w = [(1. - x - y) * a.scale, x * b.scale, y * c.scale];
                    let norm = w.iter().sum::<f32>();
                    let z = (a.depth * w[0] + b.depth * w[1] + c.depth * w[2]) / norm;
                    if z > depth {
                        let uv = from_fn(|axis| {
                            ((a.uv[axis] * w[0] as f64
                                + b.uv[axis] * w[1] as f64
                                + c.uv[axis] * w[2] as f64)
                                / norm as f64)
                                .clamp(0., 1.)
                        });
                        best = Some((uv, z));
                        depth = z;
                    }
                }
            }
        }
        best
    }
}
pub(in crate::studio) fn material(uv: Uv) -> Uv {
    uv.map(|x| (x * 10000.).round() / 10000.)
}
pub(in crate::studio) fn net(app: &Studio, id: &str) -> Option<Net> {
    let s = app.effect.surface(id)?;
    let mut net = s.controls(app.tick);
    let wind = s.settings.pose(app.tick).wind;
    for (i, p) in net.iter_mut().enumerate() {
        let weight = s.settings.weights.map_or(1., |w| w[i]);
        for j in 0..3 {
            p[j] += wind[j] * weight;
        }
    }
    Some(net)
}
pub(in crate::studio) fn mesh(app: &Studio, id: &str, rect: Rect) -> Option<Mesh> {
    let net = net(app, id)?;
    let map = app.effect.layer_map(id, app.tick)?;
    let mut v = Vec::with_capacity((N + 1) * (N + 1));
    for y in 0..=N {
        for x in 0..=N {
            let uv = [x as f64 / N as f64, y as f64 / N as f64];
            let q = map.point(patch(&net, uv)).map(|x| x as f32);
            let (p, scale) = app.camera.project(rect, q);
            v.push(Vertex {
                p,
                uv,
                scale,
                depth: app.camera.depth(q),
            });
        }
    }
    Some(Mesh { v })
}
impl Studio {
    fn ink_begin(&mut self, rect: Rect, pos: Pos2) {
        self.running = false;
        if self.ink.pen == Pen::Pick {
            if let Ok(frame) = self.effect.frame(self.tick)
                && let Some((_, c)) = frame
                    .iter()
                    .map(|s| {
                        (
                            self.camera
                                .project(rect, s.position.map(|x| x as f32))
                                .0
                                .distance(pos),
                            s.dust.color,
                        )
                    })
                    .filter(|(d, _)| *d < 18.)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
            {
                self.ink.palette[0] = c;
                self.ink.pen = Pen::Brush;
                self.message = "已吸取起色".into();
            } else {
                self.message = "在粒子附近点取颜色".into();
            }
            return;
        }
        let l = &self.doc["emitters"][self.selected];
        let ids = std::iter::once(l["id"].as_str().unwrap()).chain(
            l["copies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| c["id"].as_str()),
        );
        let pick = ids
            .filter_map(|id| {
                let m = mesh(self, id, rect)?;
                let (q, z) = m.pick(pos)?;
                let adjust = if self.ink.pen == Pen::Adjust {
                    let surface = self.effect.surface(id)?;
                    let path = local_path(surface.settings.paint.get(self.ink.slot)?);
                    let net = net(self, id)?;
                    let map = self.effect.layer_map(id, self.tick)?;
                    let ix = path
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| on_patch(**q))
                        .map(|(i, &q)| {
                            let world = map.point(patch(&net, q));
                            (
                                i,
                                self.camera
                                    .project(rect, world.map(|x| x as f32))
                                    .0
                                    .distance(pos),
                            )
                        })
                        .filter(|(_, d)| *d < 18.)
                        .min_by(|x, y| x.1.total_cmp(&y.1))?
                        .0;
                    Some((path, ix, q))
                } else {
                    None
                };
                Some((
                    z,
                    Stroke {
                        id: id.into(),
                        path: adjust
                            .as_ref()
                            .map_or_else(|| vec![material(q)], |a| a.0.clone()),
                        adjust,
                        last: pos,
                        mesh: m,
                    },
                ))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, s)) = pick {
            self.ink.stroke = Some(s);
        } else {
            self.message = if self.ink.pen == Pen::Adjust {
                "选择带路径的色层，再拖动标记点"
            } else {
                "笔尖在所选曲面之外，Alt 点粒子切换源面"
            }
            .into();
        }
    }
    pub(in crate::studio) fn ink_input(&mut self, ui: &Ui, r: &Response) {
        let (pos, down, pressed, cancel, alt) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.modifiers.alt,
            )
        });
        if cancel {
            self.ink.gesture = None;
            if self.ink.stroke.take().is_some() {
                self.message = "笔触已取消".into();
            }
            return;
        }
        if pressed
            && r.hovered()
            && let Some(p) = pos
            && alt
        {
            self.pick_surface(p, r.rect);
            self.ink.slot = 0;
            return;
        }
        if self.ink.cross && self.ink.pen != Pen::Orbit && self.ink.pen != Pen::Pick {
            self.route_input(r, pos, down, pressed);
            return;
        }
        if !self.ink_ready() || self.ink.pen == Pen::Orbit {
            self.camera.navigate(r, self.invert_x);
            return;
        }
        if pressed
            && r.hovered()
            && let Some(p) = pos
        {
            self.ink_begin(r.rect, p);
        }
        let Some(mut s) = self.ink.stroke.take() else {
            // When the gesture starts on empty space, orbit even with a brush active.
            self.camera.navigate(r, self.invert_x);
            return;
        };
        if let Some(p) = pos {
            let steps = ((p.distance(s.last) / 4.).ceil() as usize).min(80);
            for i in 1..=steps {
                let point = s.last.lerp(p, i as f32 / steps as f32);
                if !r.rect.contains(point) {
                    continue;
                }
                if let Some((q, _)) = s.mesh.pick(point) {
                    if let Some((path, ix, anchor)) = &s.adjust {
                        let [u, v] = path[*ix];
                        for (p, original) in s.path.iter_mut().zip(path) {
                            if !on_patch(*original) {
                                continue;
                            }
                            let d = (original[0] - u).hypot(original[1] - v) / self.ink.radius;
                            let weight = (1. - d * d).max(0.).powi(2);
                            *p = from_fn(|j| {
                                (original[j] + (q[j] - anchor[j]) * weight).clamp(0., 1.)
                            });
                        }
                        continue;
                    }
                    let q = material(q);
                    if self.ink.pen == Pen::Gradient {
                        s.path.truncate(1);
                    }
                    if s.path.last() != Some(&q) {
                        if s.path.len() >= mcfx::effect::ink::MAX_PATH {
                            s.path = s.path.into_iter().step_by(2).collect();
                        }
                        s.path.push(q);
                    }
                }
            }
            s.last = p;
        }
        if down {
            self.ink.stroke = Some(s);
            return;
        }
        if s.adjust.is_some() {
            let mut settings = sculpt::settings(&self.doc["emitters"][self.selected]);
            if let Some(l) = settings.paint.get_mut(self.ink.slot)
                && local_path(l) != s.path
            {
                l.path = s
                    .path
                    .into_iter()
                    .map(|q| {
                        if !on_patch(q) {
                            l.domain.unwrap_or_default().map(q)
                        } else {
                            l.domain.unwrap_or_default().map(material(q))
                        }
                    })
                    .collect();
                self.ink_store(&settings);
                self.finish_edit();
            }
            return;
        }
        let kind = match self.ink.pen {
            Pen::Gradient => Kind::Gradient,
            Pen::Line => Kind::Line,
            Pen::Erase => Kind::Erase,
            _ => Kind::Brush,
        };
        if matches!(kind, Kind::Gradient | Kind::Line) && s.path.len() < 2 {
            self.message = "按住左键并拖动来绘制".into();
            return;
        }
        if kind == Kind::Line && s.path.len() > 5 {
            let first = s.path[0];
            let end = *s.path.last().unwrap();
            if (first[0] - end[0]).hypot(first[1] - end[1]) < 0.045 {
                *s.path.last_mut().unwrap() = first;
            }
        }
        self.ink_commit(kind, s.path);
    }
    pub(in crate::studio) fn ink_overlay(&self, ui: &Ui, r: &Response) {
        if self.ink.cross {
            self.route_overlay(ui, r);
            return;
        }
        if self.running || !self.ink_ready() || self.ink.pen == Pen::Orbit {
            return;
        }
        let painter = ui.painter_at(r.rect);
        let id = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
        let id = self.ink.stroke.as_ref().map_or(id, |s| &s.id);
        let Some(s) = self.effect.surface(id) else {
            return;
        };
        let Some(map) = self.effect.layer_map(id, self.tick) else {
            return;
        };
        let net = net(self, id).unwrap();
        let project = |q: Uv| {
            self.camera
                .project(r.rect, map.point(patch(&net, q)).map(|x| x as f32))
                .0
        };
        let preview = self.ink.stroke.as_ref();
        let highlight = swatch(self.ink.palette[0]);
        if self.ink.guides {
            for axis in 0..2 {
                for v in 0..=4 {
                    let points = (0..=24)
                        .map(|k| {
                            let (a, b) = (k as f64 / 24., v as f64 / 4.);
                            project(if axis == 0 { [a, b] } else { [b, a] })
                        })
                        .collect();
                    painter.add(egui::Shape::line(
                        points,
                        (
                            1.,
                            MINT.gamma_multiply(if v % 4 == 0 { 0.52 } else { 0.15 }),
                        ),
                    ));
                }
            }
            if matches!(self.ink.pen, Pen::Thin | Pen::Recover) {
                let masks = serde_json::from_value(
                    self.doc["emitters"][self.selected]["emission"]["surface"]["density"].clone(),
                )
                .unwrap_or_default();
                let density = Layer {
                    masks,
                    ..Default::default()
                };
                for i in 0..s.settings.count {
                    let q = s.uv_at(self.tick, i);
                    let a = density.mask_at(q);
                    if a < 0.98 {
                        painter.circle_stroke(
                            project(q),
                            3.,
                            (1., Color32::LIGHT_RED.gamma_multiply(1. - a as f32)),
                        );
                    }
                }
            }
            if let Some(l) = s.settings.paint.get(self.ink.slot) {
                if matches!(self.ink.pen, Pen::Hide | Pen::Restore) {
                    for i in 0..s.settings.count {
                        let q = s.uv_at(self.tick, i);
                        if l.mask_at(q) < 0.97 {
                            painter.circle_stroke(project(q), 4., (1., Color32::LIGHT_RED));
                        }
                    }
                }
                if !l.path.is_empty() && preview.is_none() {
                    for segment in local_path(l).windows(2) {
                        if on_patch(segment[0]) && on_patch(segment[1]) {
                            painter.line_segment(
                                [project(segment[0]), project(segment[1])],
                                (1., Color32::GOLD.gamma_multiply(0.55)),
                            );
                        }
                    }
                }
            }
        }
        if self.ink.pen == Pen::Adjust
            && let Some(l) = s.settings.paint.get(self.ink.slot)
        {
            let local = local_path(l);
            let line = preview.map_or(&local, |gesture| &gesture.path);
            for (i, &q) in line.iter().enumerate() {
                if !on_patch(q) {
                    continue;
                }
                painter.circle_filled(
                    project(q),
                    if i == 0 || i + 1 == line.len() {
                        4.0
                    } else {
                        2.0
                    },
                    Color32::GOLD,
                );
            }
        }
        if let Some(stroke) = preview {
            painter.add(egui::Shape::line(
                stroke
                    .path
                    .iter()
                    .copied()
                    .filter(|&q| on_patch(q))
                    .map(project)
                    .collect(),
                (2., highlight),
            ));
        }
        if let Some(p) = r.hover_pos() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if matches!(
                self.ink.pen,
                Pen::Brush | Pen::Erase | Pen::Hide | Pen::Restore | Pen::Thin | Pen::Recover
            ) {
                let selected = preview
                    .and_then(|s| s.mesh.pick(p))
                    .or_else(|| mesh(self, id, r.rect)?.pick(p));
                if let Some(([u, v], _)) = selected {
                    let r = self.ink.radius;
                    let points = (0..=48)
                        .map(|i| {
                            let (a, b) = (i as f64 * std::f64::consts::TAU / 48.).sin_cos();
                            project([(u + a * r).clamp(0., 1.), (v + b * r).clamp(0., 1.)])
                        })
                        .collect();
                    painter.add(egui::Shape::line(points, (1.5, highlight)));
                    let n = (0..s.settings.count)
                        .filter(|&i| {
                            let q = s.uv(i);
                            (u - q[0]).hypot(v - q[1]) < r
                        })
                        .count();
                    painter.text(
                        p + vec2(12., 12.),
                        egui::Align2::LEFT_TOP,
                        format!("{n} 点"),
                        egui::FontId::proportional(14.),
                        if n == 0 { Color32::GOLD } else { MINT },
                    );
                }
            }
        }
    }
}
