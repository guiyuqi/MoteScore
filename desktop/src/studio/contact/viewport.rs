use super::*;
use crate::view::Camera;
use egui::{Painter, Pos2, Stroke};
use mcfx::effect::{PROTECTED_INDEX, RELEASE_INDEX};
use std::f64::consts::TAU;

use mcfx::effect::contact::surface::Pose;
pub(super) mod artwork;
mod gizmos;
pub(super) mod physics;

const BLUE: Color32 = Color32::from_rgb(94, 180, 255);
const GOLD: Color32 = Color32::from_rgb(255, 198, 84);
#[derive(Clone)]
pub(super) struct Drag {
    start: Pos2,
    last: Pos2,
    angle: f64,
    pose: Pose,
    base: Pose,
    tick: u32,
    motion: bool,
    original: Surface,
    next: Surface,
    handle: Grip,
    slot: usize,
}
#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Center,
    Tip,
    PanelCorner,
    Rotate,
    Scale,
    Pivot,
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn mul(a: V, k: f64) -> V {
    a.map(|x| x * k)
}
fn sub(a: V, b: V) -> V {
    add(a, mul(b, -1.))
}
fn norm(a: V) -> f64 {
    a.into_iter().map(|q| q * q).sum::<f64>().sqrt()
}
fn unit(a: V) -> V {
    mul(a, norm(a).max(1e-8).recip())
}
fn cross(a: V, b: V) -> V {
    std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}
pub(super) fn axes(s: &Surface) -> (V, V) {
    let n = unit(s.normal);
    let x = unit(cross(
        n,
        if n[2].abs() > 0.95 {
            [1., 0., 0.]
        } else {
            [0., 0., 1.]
        },
    ));
    (x, cross(x, n))
}
fn panel_corner(s: &Surface, c: V) -> V {
    let (x, z) = axes(s);
    add(c, add(mul(x, s.half[0]), mul(z, s.half[2])))
}
fn tip(s: &Surface, c: V) -> V {
    match s.shape {
        Shape::Plane | Shape::Panel => add(c, mul(unit(s.normal), 1.5)),
        Shape::Box => add(c, s.half),
        Shape::Terrain => c,
        _ => add(c, [s.radius, 0., 0.]),
    }
}
fn project(camera: Camera, r: Rect, p: V) -> Pos2 {
    camera.project(r, p.map(|x| x as f32)).0
}
fn render(p: &Painter, camera: Camera, r: Rect, s: &Surface, pose: Pose, active: bool) {
    let map = |v| project(camera, r, pose.point(v));
    let stroke = Stroke::new(
        if active { 1.4 } else { 0.7_f32 },
        if active {
            BLUE.gamma_multiply(0.83)
        } else {
            DIM.gamma_multiply(0.62)
        },
    );
    let line = |a, b| {
        p.line_segment([map(a), map(b)], stroke);
    };
    let rect = |lo: V, hi: V| {
        for axis in 0..3 {
            for i in 0..4 {
                let j = (axis + 1) % 3;
                let k = (axis + 2) % 3;
                let mut a = lo;
                if i & 1 != 0 {
                    a[j] = hi[j]
                }
                if i & 2 != 0 {
                    a[k] = hi[k]
                }
                let mut b = a;
                b[axis] = hi[axis];
                line(a, b);
            }
        }
    };
    match s.shape {
        Shape::Plane | Shape::Panel | Shape::Curve => {
            let (x, z) = axes(s);
            let curve = s.shape == Shape::Curve;
            let size = if curve { s.radius.sqrt().min(3.) } else { 3. };
            let f = |a: f64, b: f64| {
                if curve {
                    let (u, v) = if s.design.is_some() {
                        (a * s.half[0] / size, b * s.half[2] / size)
                    } else {
                        (a, b)
                    };
                    [u, -(u * u + v * v) / s.radius, v]
                } else if s.shape == Shape::Panel || s.design.is_some() {
                    add(mul(x, a * s.half[0] / size), mul(z, b * s.half[2] / size))
                } else {
                    add(mul(x, a), mul(z, b))
                }
            };
            if !curve && active {
                let vertices = [[-size, -size], [size, -size], [size, size], [-size, size]]
                    .map(|[a, b]| map(f(a, b)));
                p.add(egui::Shape::convex_polygon(
                    vertices.to_vec(),
                    Color32::from_rgba_unmultiplied(55, 156, 216, 26),
                    Stroke::NONE,
                ));
            }
            for i in -3..=3 {
                let a = f64::from(i) * size / 3.;
                let segments = if curve { 20 } else { 1 };
                for j in 0..segments {
                    let v = |n| size * (2. * f64::from(n) / f64::from(segments) - 1.);
                    line(f(a, v(j)), f(a, v(j + 1)));
                    line(f(v(j), a), f(v(j + 1), a));
                }
            }
        }
        Shape::Terrain => {
            for b in &s.boxes {
                for (lo, hi) in b.parts() {
                    rect(lo, hi)
                }
            }
        }
        Shape::Box => rect(mul(s.half, -1.), s.half),
        Shape::Sphere | Shape::Cylinder => {
            let h = s.half[1];
            for i in 0..48 {
                let ring = |j: i32| {
                    let a = TAU * j as f64 / 48.;
                    (a.cos() * s.radius, a.sin() * s.radius)
                };
                let (x, z) = ring(i);
                let (u, v) = ring(i + 1);
                if s.shape == Shape::Sphere {
                    line([x, 0., z], [u, 0., v]);
                    line([x, z, 0.], [u, v, 0.]);
                    line([0., x, z], [0., u, v]);
                } else {
                    for y in [-h, h] {
                        line([x, y, z], [u, y, v]);
                    }
                    if i % 12 == 0 {
                        line([x, h, z], [x, -h, z]);
                    }
                }
            }
        }
    }
    if active {
        let origin = map([0.; 3]);
        let t = map(tip(s, [0.; 3]));
        if s.shape != Shape::Terrain {
            p.arrow(origin, t - origin, (2., BLUE));
            p.circle_filled(t, 5., BLUE);
        }
        if let Some(at) = gizmos::corner(s) {
            p.circle_filled(map(at), 5.5, MINT);
        }
        p.circle_filled(origin, 6., GOLD);
        p.circle_stroke(origin, 8., (1., Color32::WHITE));
    }
}
impl Studio {
    pub(in crate::studio) fn contact_input(&mut self, ui: &Ui, r: &egui::Response) {
        let rect = r.rect;
        let (pos, start, pressed, down, cancel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        if cancel || self.contact.cancelled {
            self.contact.drag = None;
            self.contact.physics.drag = None;
            self.contact.physics.art.drag = None;
            self.contact.physics.art.ensemble.marquee = None;
            self.contact.physics.art.ensemble.spatial.cancel();
            self.contact.physics.art.ensemble.guide.drag = None;
            self.contact.cancelled = down;
            return;
        }
        if self.surface_editing() && self.contact.hide_surfaces {
            self.camera.navigate(r, self.invert_x);
            return;
        }
        if pressed
            && self.surface_editing()
            && let Some(pos) = start.filter(|p| rect.contains(*p))
        {
            let active = self.contact.surface;
            let motion = self.design_motion_open();
            let picked = self
                .effect
                .contact_surface(active, self.tick)
                .and_then(|(s, _)| {
                    let pose = self.effect.surface_pose(active, self.tick)?;
                    gizmos::pick(self.camera, rect, pos, pose, s, motion)
                        .map(|grip| (s, pose, grip))
                });
            if let Some((s, pose, handle)) = picked {
                let mut rest = s.clone();
                if let Some(d) = &mut rest.design {
                    d.keys.clear();
                    d.angle = 0.;
                }
                let base = self
                    .effect
                    .surface_pose_for(&rest, self.tick)
                    .unwrap_or(pose);
                self.running = false;
                self.contact.drag = Some(Drag {
                    start: pos,
                    last: pos,
                    angle: 0.,
                    pose,
                    base,
                    tick: self.tick,
                    motion,
                    original: s.clone(),
                    next: s.clone(),
                    handle,
                    slot: active,
                });
            } else if let Some(i) = (0..32).find(|&i| {
                self.effect
                    .surface_pose(i, self.tick)
                    .is_some_and(|pose| project(self.camera, rect, pose.center).distance(pos) < 10.)
            }) {
                self.running = false;
                self.contact.surface = i;
            }
        }
        if let Some(d) = &mut self.contact.drag {
            if let Some(pos) = pos {
                d.update(self.camera, rect, pos, ui.input(|i| i.modifiers.shift))
            }
            if !down {
                let d = self.contact.drag.take().unwrap();
                if r.double_clicked()
                    && d.handle == Grip::Center
                    && d.original.shape != Shape::Terrain
                {
                    self.contact.design.page = design::Page::Look;
                }
                if d.next != d.original
                    && self
                        .effect
                        .contact_surface(d.slot, self.tick)
                        .is_some_and(|(s, _)| s == &d.original)
                {
                    self.doc["contacts"]["surfaces"][d.slot] = json!(d.next);
                    self.finish_edit();
                }
            }
            return;
        }
        let attach = self.surface_editing()
            && ui.input(|i| i.modifiers.shift)
            && r.clicked()
            && self
                .effect
                .contact_surface(self.contact.surface, self.tick)
                .is_some_and(|(s, _)| s.design.is_some());
        if self.independent_open() && !attach {
            if self.glyph_open() {
                self.glyph_input(ui, r);
            } else {
                self.physics_input(ui, r);
            }
            return;
        }
        self.camera.navigate(r, self.invert_x);
        if !r.clicked() {
            return;
        }
        let Some(mouse) = pos else { return };
        let Ok(sites) = self.effect.frame(self.tick) else {
            return;
        };
        let picked = sites
            .iter()
            .filter(|s| s.index & RELEASE_INDEX == 0)
            .filter_map(|s| {
                let i = (s.index & !PROTECTED_INDEX) as usize;
                let v = self.effect.probe_position(s.emitter, i, self.tick)?;
                let d =
                    project(self.camera, rect, if attach { v } else { s.position }).distance(mouse);
                (d < 11.).then_some((d, s.emitter.to_owned(), i, v))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id, i, _)) = picked {
            if attach {
                let slot = self.contact.surface;
                let Some((surface, _)) = self.effect.contact_surface(slot, self.tick) else {
                    return;
                };
                let mut next = surface.clone();
                if let Some(d) = &mut next.design {
                    d.orient = false;
                }
                next.bind = Some(id.clone());
                next.anchor = Some(i);
                if let Some(after) = self.effect.surface_pose_for(&next, self.tick)
                    && let Some(before) = self.effect.surface_pose(slot, self.tick)
                {
                    next.center = add(surface.center, sub(before.center, after.center));
                    self.doc["contacts"]["surfaces"][slot] = json!(next);
                    self.message =
                        format!("已跟随 {id} 的点 {i}，在面板中可开启朝向跟随或解除绑定");
                    self.running = false;
                    self.finish_edit();
                }
                return;
            }
            self.message = format!("已拾取 {id} · 点 {i}，可添加规则或替换当前来源");
            self.contact.pick = Some((id, i));
            self.contact.page = 1;
            self.running = false;
        }
    }
    pub(in crate::studio) fn contact_overlay(&self, ui: &Ui, rect: Rect, camera: Camera) {
        if self.surface_editing() && self.contact.hide_surfaces {
            return;
        }
        let painter = ui.painter_at(rect);
        if self.glyph_open() && (self.contact.physics.art.hidden || self.glyph_solo()) {
            self.glyph_overlay(&painter, rect, camera);
            return;
        }
        let project = |p| project(camera, rect, p);
        for i in 0..32 {
            let Some((saved, _)) = self.effect.contact_surface(i, self.tick) else {
                break;
            };
            let active = i == self.contact.surface && self.surface_editing();
            let draft = self
                .contact
                .drag
                .as_ref()
                .filter(|d| d.slot == i)
                .map(|d| &d.next)
                .or_else(|| self.contact.draft.as_ref()?.surfaces.get(i));
            let s = draft.unwrap_or(saved);
            let Some(pose) = self.effect.surface_pose_for(s, self.tick) else {
                continue;
            };
            render(&painter, camera, rect, s, pose, active);
            if !active {
                if self.surface_editing() {
                    painter.circle_stroke(project(pose.center), 4., (1.4, DIM));
                }
                continue;
            }
            if let Some(d) = &s.design {
                if self.contact.design.page == design::Page::Motion {
                    let angle = d.angle + d.at(self.tick.into()).angle;
                    let axis = project(add(pose.pivot, pose.direction(unit(d.axis))));
                    gizmos::Dial::new(camera, rect, pose).paint(&painter, axis, angle, pose.scale);
                }
                if draft.is_some() || self.contact.design.page == design::Page::Check {
                    let preview = s.outline(pose, self.tick);
                    let step = preview.len().div_ceil(1024).max(1);
                    for (i, m) in preview.iter().enumerate() {
                        if m.corner {
                            painter.circle_stroke(project(m.position), 5., (1.6, GOLD));
                        } else if draft.is_some() && i % step == 0 {
                            let [r, g, b] = m.color.map(|x| (x * 255.) as u8);
                            painter.circle_filled(
                                project(m.position),
                                2.,
                                Color32::from_rgb(r, g, b),
                            );
                        }
                    }
                }
            }
        }
        if self.independent_open() {
            if self.glyph_open() {
                self.glyph_overlay(&painter, rect, camera)
            } else {
                self.physics_overlay(&painter, rect, camera);
            }
            return;
        }
        if let Some((ref id, i)) = self.contact.pick
            && let Some(at) = self.effect.probe_position(id, i, self.tick)
        {
            painter.circle_stroke(project(at), 8., (1.7, Color32::WHITE));
        }
        if let Some(report) = self.effect.contact_report() {
            for h in report
                .hits
                .iter()
                .filter(|h| h.tick.abs_diff(self.tick) <= 8)
                .take(512)
            {
                let live = h.tick == self.tick;
                let c = if live {
                    GOLD
                } else if h.accepted {
                    MINT
                } else {
                    DIM
                };
                let a = project(h.position);
                painter.circle_filled(a, if live { 5. } else { 2.6 }, c);
                if live {
                    for (d, color) in [(h.normal, BLUE), (unit(h.velocity), GOLD)] {
                        let end = project(add(h.position, mul(d, 0.8)));
                        if a.distance(end) > 1. {
                            painter.arrow(a, end - a, (2., color));
                        }
                    }
                }
            }
        }
    }
}
