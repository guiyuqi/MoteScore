//! Every handle uses the same sampled local basis as the exporter. Press
//! captures that basis, so rotation and scale never accumulate projection error.
use super::super::independent::{clip, ensemble::Target};
pub(in crate::studio::contact) mod guidance;
mod picking;
pub(in crate::studio::contact) mod space;
use super::*;
use egui::vec2;
use mcfx::effect::contact::independent::{Event, EventPose, Glyph};
const RING: f32 = 52.;

#[derive(Clone, Copy)]
enum Handle {
    Offset,
    Rotate,
    Scale,
    Point(usize),
}
// A drag holds two tiny poses, even if the rule contains hundreds of keys.
#[derive(Clone, PartialEq)]
struct Handles {
    shape: Glyph,
    offset: V,
    angle: f64,
    scale: f64,
    points: Vec<V>,
    layer: Option<(usize, u32)>,
    target: Option<Target>,
}
pub(in crate::studio::contact) struct Drag {
    slot: (usize, usize),
    start: Pos2,
    tick: u32,
    previous: Handles,
    next: Handles,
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
fn on_plane_raw(camera: Camera, r: Rect, pos: Pos2, p: &EventPose, h: f64) -> Option<V> {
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
    Some(v)
}
fn on_plane(camera: Camera, r: Rect, pos: Pos2, p: &EventPose, h: f64) -> Option<V> {
    on_plane_raw(camera, r, pos, p, h).map(|v| v.map(round))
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
                if p.offset_scale.abs() < 1e-8 {
                    return;
                }
                let k = camera.project(r, p.center.map(|x| x as f32)).1;
                let d = local(p, camera.plane((pos - self.start) / k).map(f64::from));
                b.offset = add(old.offset, mul(d, 1. / p.offset_scale)).map(|x| round(grid(x)));
            }
            Handle::Rotate => {
                let a = self.start - center;
                let v = pos - center;
                let delta = f64::from((a.y * v.x - a.x * v.y).atan2(a.dot(v)).to_degrees());
                let angle = old.angle + delta;
                let limit = if old.layer.is_some() || old.target.is_some() {
                    1080.
                } else {
                    360.
                };
                b.angle = if snap {
                    (angle / 5.).round() * 5.
                } else {
                    (angle * 100.).round() / 100.
                }
                .clamp(-limit, limit);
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
    b: &Handles,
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
    pub(super) fn glyph_solo(&self) -> bool {
        let art = &self.contact.physics.art;
        art.solo || art.clip.as_ref().is_some_and(|d| d.solo)
    }
    fn glyph_target(&self) -> Option<(EventPose, Handles)> {
        let ed = &self.contact.physics;
        let b = self.effect.event_binding(ed.emitter, ed.art.binding)?;
        if let Some(d) = &ed.art.clip {
            let layer = b.clip.as_ref()?.layers.get(d.layer)?;
            let p =
                self.effect
                    .clip_pose(ed.track?, ed.event?, ed.art.binding, d.layer, self.tick)?;
            let t = self.tick.saturating_sub(self.clip_bounds()?.0);
            let k = layer.pose(t);
            return Some((
                p,
                Handles {
                    shape: layer.shape,
                    offset: k.offset,
                    angle: k.angle,
                    scale: k.scale,
                    points: k.points,
                    layer: Some((d.layer, t)),
                    target: None,
                },
            ));
        }
        let p = self
            .effect
            .event_pose(ed.track?, ed.event?, ed.art.binding, self.tick)?;
        if self.instance_lane_open() {
            let (_, x) = ed.selected_glyph(self.effect.simulation_report()?)?;
            let target = ed.local_target(x)?;
            let transform = target.transform(&b.score).cloned().unwrap_or_default();
            return Some((
                p,
                Handles {
                    shape: Glyph::Ring,
                    offset: transform.offset,
                    angle: transform.angle,
                    scale: transform.scale,
                    points: vec![],
                    layer: None,
                    target: Some(target),
                },
            ));
        }
        Some((
            p,
            Handles {
                shape: b.shape,
                target: None,
                offset: b.offset,
                angle: b.angle,
                scale: b.scale,
                points: b.points.clone(),
                layer: None,
            },
        ))
    }
    fn commit_handles(&mut self, d: Drag) {
        let ed = &self.contact.physics;
        if d.tick != self.tick
            || d.next == d.previous
            || d.slot != (ed.emitter, ed.art.binding)
            || !self.glyph_target().is_some_and(|(_, v)| v == d.previous)
        {
            return;
        }
        let Some(mut b) = self.effect.event_binding(d.slot.0, d.slot.1).cloned() else {
            return;
        };
        let next = d.next;
        if let Some((i, t)) = next.layer {
            let Some(layer) = b.clip.as_mut().and_then(|c| c.layers.get_mut(i)) else {
                return;
            };
            if !clip::write_pose(layer, t, |k| {
                k.offset = next.offset;
                k.angle = next.angle;
                k.scale = next.scale;
                k.points = next.points;
            }) {
                self.message = "每层最多 32 个关键帧。".into();
                return;
            }
        } else if let Some(target) = next.target {
            let Some(a) = target.transform_mut(&mut b.score) else {
                self.message = "修改已失配或超过 1024 个局部修改上限。".into();
                return;
            };
            a.offset = next.offset;
            a.angle = next.angle;
            a.scale = next.scale;
        } else {
            b.offset = next.offset;
            b.angle = next.angle;
            b.scale = next.scale;
            b.points = next.points;
        }
        self.store_event_binding(b);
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
        if self.instance_lane_open() && self.marquee(ui, r) {
            return;
        }
        if self.guidance_input(ui, r) || self.space_input(ui, r) {
            return;
        }
        if self.instance_lane_open() && self.contact.physics.art.ensemble.space() {
            self.camera.navigate(r, self.invert_x);
            if !self.contact.physics.art.hidden
                && r.clicked()
                && let Some(p) = pos
            {
                self.pick_member(r, p, false);
            }
            return;
        }
        if pressed
            && !self.contact.physics.art.hidden
            && let Some(start) = start.filter(|p| rect.contains(*p))
            && let Some((pose, b)) = self.glyph_target()
        {
            let drawing = self.contact.physics.art.points && b.shape == Glyph::Draw;
            if !(drawing && shift)
                && let Some(handle) = pick(camera, rect, start, &pose, &b, drawing)
            {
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
                if d.next == d.previous
                    && self.instance_lane_open()
                    && r.clicked()
                    && let Some(pos) = pos
                {
                    self.pick_member(r, pos, false);
                } else {
                    self.commit_handles(d);
                }
            }
            return;
        }
        self.camera.navigate(r, self.invert_x);
        let Some(pos) = pos.filter(|_| r.clicked() && !self.contact.physics.art.hidden) else {
            return;
        };
        if self.instance_lane_open() {
            self.pick_member(r, pos, false);
            return;
        }
        if shift
            && self.contact.physics.art.points
            && let Some((p, b)) = self.glyph_target()
            && b.shape == Glyph::Draw
        {
            if b.points.len() >= 32 {
                self.message = "最多绘制 32 点，请先删除多余的点。".into();
            } else if let Some(v) = on_plane(camera, rect, pos, &p, 0.) {
                let ed = &mut self.contact.physics;
                let Some(mut rule) = self
                    .effect
                    .event_binding(ed.emitter, ed.art.binding)
                    .cloned()
                else {
                    return;
                };
                ed.art.point = b.points.len();
                if let Some((i, _)) = b.layer {
                    let Some(layer) = rule.clip.as_mut().and_then(|c| c.layers.get_mut(i)) else {
                        return;
                    };
                    if clip::add_point(layer, v).is_none() {
                        return;
                    }
                } else {
                    rule.points.push(v);
                }
                self.store_event_binding(rule);
            } else {
                self.message = "绘制面过窄，请旋转视角或回到展开时刻。".into();
            }
            return;
        }
        if self.event_clip_open() {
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
            ed.art.open_clip = clip::double_tap(r, h.tick);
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
            ed.art.open_clip = clip::double_tap(r, h.tick);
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
        if self.instance_lane_open() && !ed.art.hidden {
            if ed.art.ensemble.guided() && ed.art.ensemble.marquee.is_none() {
                self.guidance_overlay(p, r, camera);
            } else {
                self.members_overlay(p, r, camera);
            }
            if ed.art.ensemble.guided()
                || self.space_overlay(p, r, camera)
                || ed.art.ensemble.space()
            {
                if self.glyph_solo()
                    && let Some((id, _)) = center
                {
                    for (world, rgb, size) in self.effect.event_samples(id, self.tick) {
                        let [red, green, blue] = rgb.map(|v| (v * 255.) as u8);
                        p.circle_filled(
                            at(world),
                            (5. * size as f32).clamp(2., 12.),
                            Color32::from_rgb(red, green, blue),
                        );
                    }
                }
                return;
            }
        }
        if !ed.art.hidden && !self.instance_lane_open() {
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
            (&b, false)
        };
        let translation = mul(sub(new.offset, b.offset), pose.offset_scale);
        let pos = moved(&pose, translation);
        let c = at(pos);
        let solo = self.glyph_solo();
        if (solo || points || !ed.art.hidden)
            && let Some((index, _)) = center
        {
            let samples = if let Some((i, _)) = b.layer {
                self.effect.clip_samples(index, i, self.tick)
            } else {
                self.effect.event_samples(index, self.tick)
            };
            for (mut world, color, size) in samples {
                if points {
                    let d = mul(
                        rotate(local(&pose, sub(world, pose.center)), new.angle - b.angle),
                        new.scale / b.scale,
                    );
                    world = add(pos, sub(moved(&pose, d), pose.center));
                }
                let xy = at(world);
                if solo || points {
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
        if let Some((i, t)) = b.layer
            && let Some(l) = self
                .effect
                .event_binding(ed.emitter, ed.art.binding)
                .and_then(|b| b.clip.as_ref()?.layers.get(i))
        {
            // Guides also exist between actual drawing ticks. They intentionally
            // disappear in clean view, and do not feed back into particle counts.
            let outline = |pose: EventPose, t: u32, draw: Option<&[V]>, color: Color32| {
                let points = draw.map_or_else(|| l.points(t), |v| v.to_vec());
                let mut line = points
                    .into_iter()
                    .map(|v| at(pose.point(v)))
                    .collect::<Vec<_>>();
                if line.len() >= 2 {
                    if !matches!(l.shape, Glyph::Thread | Glyph::Draw) && l.pose(t).reveal >= 1. {
                        line.push(line[0]);
                    }
                    p.add(egui::Shape::line(line, (1.25, color)));
                }
            };
            if ed.art.clip.as_ref().is_some_and(|d| d.ghosts)
                && let Some((a, end)) = self.clip_bounds()
                && let Some((track, event)) = ed.track.zip(ed.event)
            {
                for (key, color) in [
                    (l.keys.iter().rev().find(|k| k.tick < t), BLUE),
                    (
                        l.keys.iter().find(|k| k.tick > t && a + k.tick <= end),
                        GOLD,
                    ),
                ] {
                    if let Some(k) = key
                        && let Some(pose) =
                            self.effect
                                .clip_pose(track, event, ed.art.binding, i, a + k.tick)
                    {
                        outline(pose, k.tick, None, color.gamma_multiply(0.65));
                    }
                }
            }
            let live = EventPose {
                center: pos,
                angle: pose.angle + new.angle - b.angle,
                scale: pose.scale * new.scale / b.scale,
                ..pose
            };
            outline(
                live,
                t,
                (b.shape == Glyph::Draw).then_some(new.points.as_slice()),
                MINT.gamma_multiply(0.8),
            );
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
            let label = if let Some(target) = &new.target {
                format!(
                    "#{}  {}   {:.1}° / {:.2}×",
                    t.id,
                    if target.one() { "本次" } else { "整簇" },
                    new.angle,
                    new.scale
                )
            } else {
                format!("{:.1}° · {:.2}×", new.angle, new.scale)
            };
            let galley = p.layout_no_wrap(label, egui::FontId::proportional(13.), Color32::WHITE);
            let mut anchor = c + vec2(0., RING + 9.);
            if anchor.y + galley.size().y > r.bottom() {
                anchor.y = c.y - RING - 9. - galley.size().y;
            }
            let bounds = egui::Align2::CENTER_TOP.anchor_size(anchor, galley.size());
            if new.target.is_some() {
                p.rect_filled(
                    bounds.expand2(vec2(5., 2.)),
                    3.,
                    Color32::from_black_alpha(182),
                );
            }
            p.galley(bounds.min, galley, Color32::WHITE);
        }
    }
}
