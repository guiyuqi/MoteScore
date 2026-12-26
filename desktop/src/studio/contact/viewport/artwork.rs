//! Every handle uses the same sampled local basis as the exporter. Press
//! captures that basis, so rotation and scale never accumulate projection error.
use super::*;
use egui::vec2;
use mcfx::effect::contact::independent::{Binding, Event, EventPose, Glyph};
const RING: f32 = 52.;

#[derive(Clone, Copy)]
enum Handle {
    Offset,
    Rotate,
    Scale,
    Point(usize),
}
pub(in crate::studio::contact) struct Drag {
    slot: (usize, usize),
    start: Pos2,
    tick: u32,
    previous: Binding,
    next: Binding,
    pose: EventPose,
    handle: Handle,
}
fn dot(a: V, b: V) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn local(p: &EventPose, d: V) -> V {
    [dot(p.u, d), dot(p.n, d), dot(p.v, d)]
}
fn moved(p: &EventPose, d: V) -> V {
    add(
        p.center,
        add(mul(p.u, d[0]), add(mul(p.n, d[1]), mul(p.v, d[2]))),
    )
}
fn rotate([x, y, z]: V, a: f64) -> V {
    let (s, c) = a.to_radians().sin_cos();
    [x * c - z * s, y, z * c + x * s]
}
fn round(x: f64) -> f64 {
    ((x * 10000.).round() / 10000.).clamp(-16., 16.)
}

// Inverse projection to the glyph plane. If the plane is edge-on, refuse
// the stroke instead of creating a point far beyond the visible artwork.
fn on_plane(camera: Camera, r: Rect, pos: Pos2, p: &EventPose, h: f64) -> Option<V> {
    if p.scale < 1e-6 {
        return None;
    }
    let front = cross(
        camera.plane(vec2(0., 1.)).map(f64::from),
        camera.plane(vec2(1., 0.)).map(f64::from),
    );
    let eye = add(camera.target.map(f64::from), mul(front, 25.));
    let dir = sub(
        camera
            .plane((pos - r.center()) / camera.base(r))
            .map(f64::from),
        mul(front, 25.),
    );
    let denom = dot(p.n, dir);
    if denom.abs() < 0.04 {
        return None;
    }
    let t = (dot(p.n, sub(p.center, eye)) + h * p.scale) / denom;
    if t <= 0. {
        return None;
    }
    let at = add(eye, mul(dir, t));
    let mut v = mul(rotate(local(p, sub(at, p.center)), -p.angle), 1. / p.scale);
    v[1] = h;
    Some(v.map(round))
}
impl Drag {
    fn update(&mut self, camera: Camera, r: Rect, pos: Pos2, snap: bool) {
        let old = &self.previous;
        let b = &mut self.next;
        let p = &self.pose;
        let center = project(camera, r, p.center);
        if pos.distance(self.start) < 1. {
            b.clone_from(old);
            return;
        }
        let grid = |v: f64| if snap { (v * 10.).round() / 10. } else { v };
        match self.handle {
            Handle::Offset => {
                let k = camera.project(r, p.center.map(|x| x as f32)).1;
                let d = local(p, camera.plane((pos - self.start) / k).map(f64::from));
                b.offset = add(old.offset, mul(d, 1. / p.offset_scale)).map(|x| round(grid(x)));
            }
            Handle::Rotate => {
                let a = self.start - center;
                let v = pos - center;
                let delta = f64::from((a.y * v.x - a.x * v.y).atan2(a.dot(v)).to_degrees());
                let angle = old.angle + delta;
                b.angle = if snap {
                    (angle / 5.).round() * 5.
                } else {
                    (angle * 100.).round() / 100.
                }
                .clamp(-360., 360.);
            }
            Handle::Scale => {
                let ratio = f64::from(center.distance(pos) / center.distance(self.start).max(1.));
                b.scale = round(grid(old.scale * ratio)).max(0.01);
            }
            Handle::Point(i) => {
                if let Some(v) = on_plane(camera, r, pos, p, old.points[i][1]) {
                    b.points[i] = v;
                }
            }
        }
    }
}
fn pick(
    camera: Camera,
    r: Rect,
    pos: Pos2,
    p: &EventPose,
    b: &Binding,
    drawing: bool,
) -> Option<Handle> {
    let c = project(camera, r, p.center);
    if drawing {
        return b
            .points
            .iter()
            .enumerate()
            .map(|(i, &v)| (i, project(camera, r, p.point(v)).distance(pos)))
            .filter(|(_, d)| *d < 10.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| Handle::Point(i));
    }
    if pos.distance(c) < 10. {
        Some(Handle::Offset)
    } else if pos.distance(c + vec2(RING, -RING)) < 11. {
        Some(Handle::Scale)
    } else if (pos.distance(c) - RING).abs() < 7. {
        Some(Handle::Rotate)
    } else {
        None
    }
}
impl Studio {
    fn glyph_target(&self) -> Option<(EventPose, &Binding)> {
        let ed = &self.contact.physics;
        let p = self
            .effect
            .event_pose(ed.track?, ed.event?, ed.art.binding, self.tick)?;
        let b = self.effect.event_binding(ed.emitter, ed.art.binding)?;
        Some((p, b))
    }
    pub(super) fn glyph_input(&mut self, ui: &Ui, r: &egui::Response) {
        let rect = r.rect;
        let (pos, start, pressed, down, shift) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.modifiers.shift,
            )
        });
        let camera = self.camera;
        if pressed
            && !self.contact.physics.art.hidden
            && let Some(start) = start.filter(|p| rect.contains(*p))
            && let Some((pose, b)) = self.glyph_target()
        {
            let drawing = self.contact.physics.art.points && b.shape == Glyph::Draw;
            if !(drawing && shift)
                && let Some(handle) = pick(camera, rect, start, &pose, b, drawing)
            {
                let b = b.clone();
                let ed = &mut self.contact.physics;
                if let Handle::Point(i) = handle {
                    ed.art.point = i;
                }
                ed.art.drag = Some(Drag {
                    slot: (ed.emitter, ed.art.binding),
                    start,
                    tick: self.tick,
                    previous: b.clone(),
                    next: b,
                    pose,
                    handle,
                });
                self.running = false;
            }
        }
        if let Some(d) = &mut self.contact.physics.art.drag {
            if let Some(pos) = pos {
                d.update(camera, rect, pos, shift);
            }
            if !down {
                let d = self.contact.physics.art.drag.take().unwrap();
                if d.tick == self.tick
                    && d.next != d.previous
                    && self.effect.event_binding(d.slot.0, d.slot.1) == Some(&d.previous)
                {
                    self.doc["contacts"]["simulation"]["emitters"][d.slot.0]["events"][d.slot.1] =
                        json!(d.next);
                    self.finish_edit();
                }
            }
            return;
        }
        self.camera.navigate(r, self.invert_x);
        let Some(pos) = pos.filter(|_| r.clicked() && !self.contact.physics.art.hidden) else {
            return;
        };
        if shift
            && self.contact.physics.art.points
            && let Some((p, b)) = self.glyph_target()
            && b.shape == Glyph::Draw
        {
            if b.points.len() >= 32 {
                self.message = "最多绘制 32 点，请先删除多余的点。".into();
            } else if let Some(v) = on_plane(camera, rect, pos, &p, 0.) {
                let mut b = b.clone();
                let ed = &mut self.contact.physics;
                ed.art.point = b.points.len();
                b.points.push(v);
                self.doc["contacts"]["simulation"]["emitters"][ed.emitter]["events"]
                    [ed.art.binding] = json!(b);
                self.finish_edit();
            } else {
                self.message = "绘制面过窄，请旋转视角或回到展开时刻。".into();
            }
            return;
        }
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        let ed = &mut self.contact.physics;
        if let Some(t) = ed.selected(report)
            && let Some((i, h)) = t
                .events
                .iter()
                .enumerate()
                .filter(|(_, v)| {
                    v.event != Event::Limit && project(camera, rect, v.position).distance(pos) < 9.
                })
                .min_by_key(|(i, v)| (Some(*i) == ed.event, v.tick.abs_diff(self.tick)))
        {
            ed.choose_event(report, t, i);
            self.jump(h.tick);
        } else if !ed.art.solo
            && let Some((t, _)) = report
                .tracks
                .iter()
                .filter_map(|t| {
                    let s = t.at(self.tick)?;
                    let d = project(camera, rect, s.position).distance(pos);
                    (s.visible && d < 11.).then_some((t, d))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
            && let Some((i, h)) = t
                .events
                .iter()
                .enumerate()
                .filter(|(_, v)| v.event != Event::Limit)
                .min_by_key(|(_, v)| v.tick.abs_diff(self.tick))
        {
            ed.choose_event(report, t, i);
            self.jump(h.tick);
        }
    }
    pub(super) fn glyph_overlay(&self, p: &Painter, r: Rect, camera: Camera) {
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        let ed = &self.contact.physics;
        let Some(t) = ed.selected(report) else {
            return;
        };
        let at = |v| project(camera, r, v);
        let center = ed.selected_glyph(report);
        if !ed.art.hidden {
            let mut path = Vec::new();
            for s in t
                .samples
                .iter()
                .step_by(t.samples.len().div_ceil(800).max(1))
            {
                path.push(at(s.position));
            }
            if self.guide && path.len() > 1 {
                p.add(egui::Shape::line(path, (1.4, MINT.gamma_multiply(0.7))));
            }
            for (i, h) in t
                .events
                .iter()
                .enumerate()
                .filter(|(_, x)| x.event != Event::Limit)
            {
                p.circle_stroke(
                    at(h.position),
                    if ed.event == Some(i) { 7. } else { 4. },
                    (1.6, GOLD),
                );
            }
        }
        let Some((pose, b)) = self.glyph_target() else {
            return;
        };
        let (new, points) = if let Some(d) = &ed.art.drag {
            (&d.next, true)
        } else {
            (b, false)
        };
        let translation = mul(sub(new.offset, b.offset), pose.offset_scale);
        let pos = moved(&pose, translation);
        let c = at(pos);
        if (ed.art.solo || points || !ed.art.hidden)
            && let Some((index, _)) = center
        {
            for (mut world, color, size) in self.effect.event_samples(index, self.tick) {
                if points {
                    let d = mul(
                        rotate(local(&pose, sub(world, pose.center)), new.angle - b.angle),
                        new.scale / b.scale,
                    );
                    world = add(pos, sub(moved(&pose, d), pose.center));
                }
                let xy = at(world);
                if ed.art.solo || points {
                    let [r, g, b] = color.map(|x| (255. * x) as u8);
                    p.circle_filled(
                        xy,
                        (size as f32 * 5.).clamp(2., 12.),
                        Color32::from_rgb(r, g, b),
                    );
                } else {
                    p.circle_stroke(xy, 4., (1., MINT));
                }
            }
        }
        if ed.art.hidden {
            return;
        }
        if ed.art.points && b.shape == Glyph::Draw {
            for (i, &v) in new.points.iter().enumerate() {
                let q = at(pose.point(v));
                p.circle_filled(
                    q,
                    4.5,
                    if ed.art.point == i {
                        GOLD
                    } else {
                        Color32::WHITE
                    },
                );
                p.circle_stroke(q, 6.5, (1.4, BLUE));
            }
        } else {
            let corner = c + vec2(RING, -RING);
            let angle = pose.angle + new.angle - b.angle;
            let dir = egui::Vec2::angled(-angle.to_radians() as f32);
            p.line_segment([at(pose.origin), c], (1.5, GOLD));
            p.circle_filled(c, 5.5, GOLD);
            p.circle_stroke(c, 7., (1., Color32::WHITE));
            p.circle_stroke(c, RING, (1.4, BLUE));
            p.circle_filled(c + dir * RING, 4.5, BLUE);
            p.line_segment([c + vec2(RING, -5.), corner], (1., MINT));
            p.rect_filled(Rect::from_center_size(corner, vec2(11., 11.)), 2., MINT);
            p.text(
                c + vec2(0., RING + 9.),
                egui::Align2::CENTER_TOP,
                format!("{:.1}° · {:.2}×", new.angle, new.scale),
                egui::FontId::proportional(13.),
                Color32::WHITE,
            );
        }
    }
}
