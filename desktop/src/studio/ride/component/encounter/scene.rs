//! Handles address *draft* parameters only. The solver uses the uncorrected
//! leader/target at each tick, even when showing a previously baked trajectory.
use super::*;
use egui::{Painter, Stroke};
use fx::motion;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Gap,
    Aim,
    Orbit,
    Radius,
}
#[derive(Clone, Copy)]
struct Handle {
    kind: Tool,
    pivot: Point,
    world: Point,
    value: f64,
}
fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
fn mul(a: Point, x: f64) -> Point {
    a.map(|v| v * x)
}
fn minus(a: Point, b: Point) -> Point {
    add(a, mul(b, -1.))
}
fn horizontal(v: Point) -> Point {
    let n = v[0].hypot(v[2]);
    if n < 1e-8 {
        [1., 0., 0.]
    } else {
        [v[0] / n, 0., v[2] / n]
    }
}
fn id_of(c: &Definition, name: &str) -> Option<usize> {
    if name == c.id {
        Some(0)
    } else {
        c.instances.iter().position(|q| q.id == name).map(|i| i + 1)
    }
}
fn path(effect: &Effect, t: u32) -> Point {
    effect.path().get(t as usize).copied().unwrap_or_default()
}

impl Handle {
    fn drag(self, g: &Grab, snap: bool) -> Point {
        let screen = |cap: f64| {
            let v = (self.value + g.delta[0]).clamp(0., cap);
            [if snap { (16. * v).round() / 16. } else { v }, 0., 0.]
        };
        match self.kind {
            Tool::Gap => screen(8.),
            Tool::Radius => screen(64.),
            Tool::Aim | Tool::Orbit => minus(g.point(), self.pivot).map(|x| x.clamp(-64., 64.)),
        }
    }
    fn edit(self, s: &mut Session, g: &Grab, snap: bool) {
        let v = self.drag(g, snap);
        if self.kind == Tool::Gap {
            s.draft.gap = v[0];
        } else if let Some(r) = s.draft.rules.get_mut(s.active) {
            match self.kind {
                Tool::Aim => r.offset = v,
                Tool::Radius => r.radius = v[0],
                Tool::Orbit => {
                    r.offset = v;
                    r.radius = v[0].hypot(v[2]).min(64.);
                }
                Tool::Gap => unreachable!(),
            }
        }
        s.invalidate();
    }
}

impl Session {
    fn handles(
        &self,
        c: &Definition,
        t: u32,
        selected: usize,
        cam: Camera,
        r: Rect,
        effect: &Effect,
    ) -> Vec<Handle> {
        if self.edit_frames {
            return vec![];
        }
        let mut rest = c.clone();
        rest.encounter = None;
        let Ok(frame) = motion::positions(&rest, self.duration, &[t]) else {
            return vec![];
        };
        let origin = path(effect, t);
        let pivot = |i| add(frame[0][i], origin);
        let (sin, cos) = f64::from(cam.yaw).sin_cos();
        let right = [cos, 0., -sin];
        let leader = pivot(selected);
        let offset = (23. / project(cam, r, leader).1.max(0.1)) as f64;
        let gap = self.draft.gap;
        // A small screen offset keeps the handle selectable even for gap=0.
        let mut points = vec![Handle {
            kind: Tool::Gap,
            pivot: leader,
            world: add(leader, mul(right, -(gap + offset))),
            value: gap,
        }];
        if let Some(q) = self.draft.rules.get(self.active)
            && let Some(i) = id_of(c, &q.target)
        {
            // Meet always references the authored target at the middle tick,
            // even when the playhead is somewhere else.
            let target = if q.kind == "meet" {
                let mid = (q.start + q.end) / 2;
                let Ok(at) = motion::positions(&rest, self.duration, &[mid]) else {
                    return points;
                };
                add(at[0][i], path(effect, mid))
            } else {
                pivot(i)
            };
            let mut hit = Handle {
                kind: Tool::Aim,
                pivot: target,
                world: add(target, q.offset),
                value: q.radius,
            };
            match q.kind.as_str() {
                "meet" | "follow" => points.push(hit),
                "orbit" => {
                    hit.kind = Tool::Orbit;
                    hit.world = add(
                        target,
                        add(mul(horizontal(q.offset), q.radius), [0., q.offset[1], 0.]),
                    );
                    points.push(hit);
                }
                "distance" | "separate" => {
                    hit.kind = Tool::Radius;
                    hit.world = add(target, mul(right, q.radius));
                    points.push(hit);
                }
                _ => {}
            }
        }
        points
    }
}

impl Studio {
    pub(in crate::studio::ride::component) fn encounter_input(
        &mut self,
        ui: &Ui,
        r: &egui::Response,
    ) {
        let camera = self.physics_camera();
        let (press, down, release, pos, mods, cancel) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.modifiers,
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let e = &self.ride.component;
        if cancel
            || e.grab.as_ref().is_some_and(|g| {
                g.tick != self.tick
                    || g.rect != r.rect
                    || g.source != self.snapshot
                    || (!down && !release)
            })
        {
            self.ride.component.grab = None;
            return;
        }
        let Some(s) = e.encounter.current(self) else {
            return;
        };
        if e.grab.is_none() && (!press || !r.contains_pointer() || mods.alt) {
            self.camera.navigate(r, self.invert_x);
            return;
        }
        let Ok(defs) = fx::definitions(&self.doc) else {
            return;
        };
        let Some(c) = defs.get(e.row) else { return };
        let handles = s.handles(c, self.tick, e.copy, camera, r.rect, &self.effect);
        if press
            && let Some(start) = pos
            && let Some((i, h, _)) = handles
                .iter()
                .enumerate()
                .map(|(i, h)| (i, h, project(camera, r.rect, h.world).0.distance(start)))
                .filter(|(_, _, d)| *d < 14.)
                .min_by(|a, b| a.2.total_cmp(&b.2))
        {
            self.running = false;
            self.ride.component.grab = Some(Grab {
                tick: self.tick,
                source: self.snapshot.clone(),
                index: i,
                rect: r.rect,
                camera,
                start,
                origin: h.world,
                delta: [0.; 3],
                vertical: mods.ctrl,
            });
        }
        let e = &mut self.ride.component;
        let Some(g) = &mut e.grab else { return };
        let Some(h) = handles.get(g.index) else {
            e.grab = None;
            return;
        };
        if let Some(p) = pos {
            match h.kind {
                Tool::Aim | Tool::Orbit => g.update(p, mods.shift),
                Tool::Gap | Tool::Radius => {
                    let sign = if h.kind == Tool::Gap { -1. } else { 1. };
                    let scale = project(g.camera, g.rect, g.origin).1.max(0.01);
                    g.delta[0] = f64::from((p.x - g.start.x) / scale * sign);
                }
            }
        }
        if release
            && let Some(g) = e.grab.take()
            && let Some(s) = &mut e.encounter.state
            && pos.is_some_and(|p| p.distance(g.start) > 1.5)
        {
            h.edit(s, &g, mods.shift);
            self.message = "已修改交会草稿 · 试算后可切换前后效果".into();
        }
    }
}

// Convex outline of each member's last three emission ticks. This is a
// view-space aid, never an input to the solver or the MC export pipeline.
fn hull(mut pts: Vec<Pos2>) -> Vec<Pos2> {
    pts.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let mut path: Vec<Pos2> = vec![];
    for _ in 0..2 {
        let base = path.len();
        for p in &pts {
            while path.len() >= base + 2 {
                let b = path[path.len() - 1];
                let a = path[path.len() - 2];
                if (b.x - a.x) * (p.y - a.y) > (b.y - a.y) * (p.x - a.x) {
                    break;
                }
                path.pop();
            }
            path.push(*p);
        }
        path.pop();
        pts.reverse();
    }
    path
}
fn bounds(s: &Session, p: &Painter, cam: Camera, fx: &Effect, t: u32, selected: usize) {
    if fx.counts.total > 100_000 {
        return;
    }
    let mut clouds = std::collections::BTreeMap::<usize, Vec<Pos2>>::new();
    for age in t.saturating_sub(2)..=t {
        if let Ok(sites) = fx.frame(age) {
            for v in sites {
                if let Some(&i) = s.layers.get(v.emitter) {
                    clouds
                        .entry(i)
                        .or_default()
                        .push(project(cam, p.clip_rect(), v.position).0);
                }
            }
        }
    }
    for (i, pts) in clouds {
        let outline = hull(pts);
        let color = if i == 0 {
            MINT
        } else if i == selected {
            GOLD
        } else {
            BLUE
        };
        match outline.as_slice() {
            [] => {}
            [a] => {
                p.circle_stroke(*a, 4., (1., color));
            }
            [a, b] => {
                p.line_segment([*a, *b], (1., color));
            }
            _ => {
                p.add(egui::Shape::closed_line(
                    outline,
                    Stroke::new(1.2_f32, color.gamma_multiply(0.88)),
                ));
            }
        }
    }
}

fn paint_handles(p: &Painter, cam: Camera, ui: &Ui, handles: &[Handle], grab: Option<&Grab>) {
    let pos = |v| project(cam, p.clip_rect(), v).0;
    let snap = ui.input(|i| i.modifiers.shift);
    for (i, h) in handles.iter().enumerate() {
        let drag = grab.filter(|g| g.index == i);
        let center = pos(h.pivot);
        let mut tip = pos(h.world);
        let mut radius = h.value;
        if let Some(g) = drag {
            let v = h.drag(g, snap);
            if matches!(h.kind, Tool::Gap | Tool::Radius) {
                tip.x += (v[0] - radius) as f32
                    * project(cam, p.clip_rect(), h.world).1
                    * if h.kind == Tool::Gap { -1. } else { 1. };
                radius = v[0];
            } else {
                tip = pos(add(h.pivot, v));
                radius = v[0].hypot(v[2]);
            }
        }
        let tint = if h.kind == Tool::Gap { GOLD } else { PURPLE };
        let name = match h.kind {
            Tool::Gap => format!("间距 {radius:.2}"),
            Tool::Aim => "相对目标".into(),
            Tool::Orbit => format!("起点 {radius:.2}"),
            Tool::Radius => format!("距离 {radius:.2}"),
        };
        if h.kind == Tool::Gap {
            p.circle_stroke(
                center,
                project(cam, p.clip_rect(), h.pivot).1 * radius as f32,
                (1., tint.gamma_multiply(0.7)),
            );
        } else if h.kind != Tool::Aim {
            let mut focus = h.pivot;
            if h.kind == Tool::Orbit {
                focus[1] = drag.map_or(h.world[1], |g| g.point()[1]);
            }
            p.add(egui::Shape::line(
                (0..=48)
                    .map(|j| {
                        let (sn, cs) = (std::f64::consts::TAU * j as f64 / 48.).sin_cos();
                        pos(add(focus, [cs * radius, 0., sn * radius]))
                    })
                    .collect(),
                Stroke::new(1_f32, tint.gamma_multiply(0.8)),
            ));
        }
        p.line_segment([center, tip], (1.5, tint));
        p.circle_stroke(center, 4., (1., tint));
        p.circle_filled(tip, 5., tint);
        p.circle_stroke(tip, 9., (1.6, tint));
        p.text(
            tip + vec2(0., if i == 0 { 13. } else { -27. }),
            Align2::CENTER_TOP,
            name,
            FontId::proportional(12.),
            tint,
        );
    }
}

impl Studio {
    pub(in crate::studio::ride::component) fn encounter_overlay(
        &self,
        ui: &Ui,
        response: &egui::Response,
        camera: Camera,
        c: &Definition,
    ) {
        let e = &self.ride.component;
        let Some(s) = e.encounter.current(self) else {
            return;
        };
        let rect = response.rect;
        let p = ui.painter_at(rect);
        let fx = self.encounter_effect().unwrap_or(&self.effect);
        let group = s.visible().map_or(c, |v| &v.group);
        let t = self.tick.min(s.duration - 1);
        let pos = |v| project(camera, rect, v).0;
        if s.show_shapes {
            bounds(s, &p, camera, fx, t, e.copy);
        }
        if s.show_paths {
            let mut keys = (0..s.duration)
                .step_by(s.duration.div_ceil(64) as usize)
                .collect::<Vec<_>>();
            keys.extend([t, s.duration - 1]);
            keys.sort_unstable();
            keys.dedup();
            if let Ok(samples) = motion::positions(group, s.duration, &keys) {
                let here = keys.binary_search(&t).unwrap();
                let manual = group.encounter.as_ref().and_then(|_| {
                    let mut uncooked = group.clone();
                    uncooked.encounter = None;
                    motion::positions(&uncooked, s.duration, &keys).ok()
                });
                for i in 0..=group.instances.len() {
                    if i > 0 && !group.instances[i - 1].enabled {
                        continue;
                    }
                    let tint = if i == 0 {
                        MINT
                    } else if i == e.copy {
                        GOLD
                    } else {
                        BLUE
                    };
                    let at = |pts: &[Vec<Point>], j: usize| pos(add(pts[j][i], path(fx, keys[j])));
                    if i == 0 || i == e.copy || group.instances.len() < 5 {
                        if let Some(base) = &manual {
                            // Bound rendering work even when an authored path is far off-screen.
                            for j in (1..keys.len()).step_by(2) {
                                p.line_segment([at(base, j - 1), at(base, j)], (1.3, DIM));
                            }
                        }
                        p.add(egui::Shape::line(
                            (0..keys.len()).map(|j| at(&samples, j)).collect(),
                            Stroke::new(1.4_f32, tint.gamma_multiply(0.65)),
                        ));
                    }
                    let center = at(&samples, here);
                    p.circle_filled(center, 3.6, tint);
                    if i == 0 || i == e.copy {
                        p.text(
                            center + vec2(6., -7.),
                            Align2::LEFT_BOTTOM,
                            if i == 0 {
                                "源"
                            } else {
                                &group.instances[i - 1].id
                            },
                            FontId::proportional(12.),
                            tint,
                        );
                    }
                }
            }
        }
        let controls = s.handles(c, t, e.copy, camera, rect, &self.effect);
        paint_handles(&p, camera, ui, &controls, e.grab.as_ref());
        let visual = match s.comparison.as_ref() {
            Some(refs) if s.preview && refs.action == Action::Manual => "手动稿 · 尚未恢复",
            _ if s.preview => "试算稿 · 尚未采用",
            _ if s.edit_frames => "工程稿 · 修正轨道",
            _ => "工程稿",
        };
        let text = if rect.width() > 520. && s.show_paths && group.encounter.is_some() {
            format!("{visual}　灰线为手动轨迹")
        } else {
            visual.into()
        };
        p.text(
            rect.left_top() + vec2(16., 45.),
            Align2::LEFT_TOP,
            text,
            FontId::proportional(13.),
            MINT,
        );
        if !s.edit_frames {
            p.text(
                rect.left_bottom() + vec2(16., -42.),
                Align2::LEFT_BOTTOM,
                "横拖金点调间距 · 紫点改目标 · Ctrl 调高 · Esc 取消",
                FontId::proportional(12.),
                DIM,
            );
        }
    }
}

#[cfg(test)]
pub(super) fn test_handles(app: &Studio) -> Vec<Pos2> {
    let e = &app.ride.component;
    let c = &fx::definitions(&app.doc).unwrap()[e.row];
    let rect = app.editor.rect.unwrap();
    let cam = app.physics_camera();
    e.encounter
        .current(app)
        .unwrap()
        .handles(c, app.tick, e.copy, cam, rect, &app.effect)
        .iter()
        .map(|h| project(cam, rect, h.world).0)
        .collect()
}
