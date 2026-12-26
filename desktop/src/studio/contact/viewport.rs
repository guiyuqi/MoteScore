use super::*;
use crate::view::Camera;
use egui::{Painter, Pos2, Stroke};
use mcfx::effect::{PROTECTED_INDEX, RELEASE_INDEX};
use std::f64::consts::TAU;

pub(super) mod physics;

const BLUE: Color32 = Color32::from_rgb(94, 180, 255);
const GOLD: Color32 = Color32::from_rgb(255, 198, 84);
#[derive(Clone)]
pub(super) struct Drag {
    start: Pos2,
    center: V,
    tip: V,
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
fn axes(s: &Surface) -> (V, V) {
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
impl Drag {
    fn update(&mut self, camera: Camera, r: Rect, pos: Pos2) {
        if pos.distance(self.start) < 1. {
            self.next = self.original.clone();
            return;
        }
        let origin = if self.handle == Grip::Center {
            self.center
        } else {
            self.tip
        };
        let k = camera.project(r, origin.map(|x| x as f32)).1;
        let offset = camera.plane((pos - self.start) / k).map(f64::from);
        let s = &mut self.next;
        if self.handle == Grip::PanelCorner {
            let (x, z) = axes(s);
            let project = |axis: V| {
                axis.into_iter()
                    .zip(offset)
                    .map(|(a, b)| a * b)
                    .sum::<f64>()
            };
            for (i, axis) in [(0, x), (2, z)] {
                s.half[i] = (self.original.half[i] + project(axis)).clamp(0.001, 10000.);
            }
        } else if self.handle == Grip::Tip {
            let v = sub(add(self.tip, offset), self.center);
            match s.shape {
                Shape::Plane | Shape::Panel => {
                    if norm(v) > 1e-5 {
                        s.normal = unit(v)
                    }
                }
                Shape::Box => s.half = v.map(|x| x.abs().clamp(0.01, 10000.)),
                _ => s.radius = norm(v).clamp(0.01, 10000.),
            }
        } else {
            s.center = add(self.original.center, offset).map(|x| (x * 10000.).round() / 10000.);
        }
    }
}
fn render(p: &Painter, camera: Camera, r: Rect, s: &Surface, c: V, active: bool) {
    let map = |v| project(camera, r, add(c, v));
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
                    [a, -(a * a + b * b) / s.radius, b]
                } else if s.shape == Shape::Panel {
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
        let t = project(camera, r, tip(s, c));
        if s.shape != Shape::Terrain {
            p.arrow(origin, t - origin, (2., BLUE));
            p.circle_filled(t, 5., BLUE);
        }
        if s.shape == Shape::Panel {
            p.circle_filled(project(camera, r, panel_corner(s, c)), 5.5, MINT);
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
            self.contact.cancelled = down;
            return;
        }
        if pressed
            && let Some(pos) = start.filter(|p| rect.contains(*p))
            && matches!(self.contact.page, 0 | independent::SURFACE)
            && let Some((s, c)) = self.effect.contact_surface(self.contact.surface, self.tick)
        {
            let handle = [
                (Grip::Center, c),
                (Grip::Tip, tip(s, c)),
                (Grip::PanelCorner, panel_corner(s, c)),
            ]
            .into_iter()
            .filter(|(grip, _)| match grip {
                Grip::Center => true,
                Grip::Tip => s.shape != Shape::Terrain,
                Grip::PanelCorner => s.shape == Shape::Panel,
            })
            .find(|(_, v)| project(self.camera, rect, *v).distance(pos) < 10.);
            if let Some((handle, tip)) = handle {
                self.running = false;
                self.contact.drag = Some(Drag {
                    start: pos,
                    center: c,
                    tip,
                    original: s.clone(),
                    next: s.clone(),
                    handle,
                    slot: self.contact.surface,
                });
            }
        }
        if let Some(d) = &mut self.contact.drag {
            if let Some(pos) = pos {
                d.update(self.camera, rect, pos)
            }
            if !down {
                let d = self.contact.drag.take().unwrap();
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
        if self.independent_open() {
            self.physics_input(ui, r);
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
                let d = project(self.camera, rect, s.position).distance(mouse);
                (d < 11.).then_some((d, s.emitter.to_owned(), i, v))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id, i, _)) = picked {
            self.message = format!("已拾取 {id} · 点 {i}，可添加规则或替换当前来源");
            self.contact.pick = Some((id, i));
            self.contact.page = 1;
            self.running = false;
        }
    }
    pub(in crate::studio) fn contact_overlay(&self, ui: &Ui, rect: Rect, camera: Camera) {
        let painter = ui.painter_at(rect);
        let project = |p| project(camera, rect, p);
        for i in 0..32 {
            let Some((s, c)) = self.effect.contact_surface(i, self.tick) else {
                break;
            };
            if let Some(d) = self.contact.drag.as_ref().filter(|d| d.slot == i) {
                render(
                    &painter,
                    camera,
                    rect,
                    &d.next,
                    add(c, sub(d.next.center, s.center)),
                    true,
                );
            } else {
                render(
                    &painter,
                    camera,
                    rect,
                    s,
                    c,
                    i == self.contact.surface
                        && matches!(self.contact.page, 0 | independent::SURFACE),
                )
            }
        }
        if self.independent_open() {
            self.physics_overlay(&painter, rect, camera);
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
