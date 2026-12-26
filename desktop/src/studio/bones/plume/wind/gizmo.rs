//! Gizmos use the same parent as the integrator. Local fields are frozen
//! once per release. A selected stream member determines the preview basis.
use super::*;
use crate::view::Camera;
use view::{BLUE, GOLD};
const PURPLE: Color32 = Color32::from_rgb(203, 149, 255);
fn add3(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub3(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, k: f64) -> V {
    a.map(|x| x * k)
}
fn directional(z: &Zone) -> bool {
    matches!(z.kind, Kind::Wind | Kind::Vortex | Kind::Lift)
}
fn plane(g: &Grip, camera: Camera, rect: egui::Rect, pos: Pos2) -> Option<V> {
    let height = g.basis.local(g.pivot)?[g.axis] as f32;
    let point =
        |p| Sketch::on_plane(g.axis, height, camera, rect, p, g.basis).map(|a| a.map(f64::from));
    Some(sub3(point(pos)?, point(g.pos)?))
}
impl Studio {
    fn wind_frame(&self, z: &Zone) -> Option<LayerMap> {
        if z.space == Space::World {
            return Some(LayerMap::rotation([0.; 3]));
        }
        let ed = &self.rig.glow;
        let j = ed.selected;
        let report = |t| self.effect.accents(self.plume_id(), t);
        let r = report(self.tick)?;
        let mut src = r.signals.get(j)?.sample;
        let mut at = src.position;
        if z.space == Space::Local {
            let member = ed.members.member(r, j);
            if let Some(t) = member
                .map(|m| m.key.tick)
                .or_else(|| r.signals[j].pose?.released)
                .filter(|&b| b <= self.tick)
            {
                let row = report(t)?;
                src = row.signals.get(j)?.sample;
                at = if let Some(m) = member {
                    row.members
                        .iter()
                        .find(|b| b.track == j && b.key == m.key)?
                        .pose
                        .center
                } else {
                    row.signals[j].pose?.center
                };
            }
        }
        Some(src.basis.shift(sub3(at, src.basis.point([0.; 3]))))
    }
    pub(in crate::studio) fn wind_handles(
        &self,
        s: &Skeleton,
        rect: egui::Rect,
    ) -> Option<(Vec<V>, LayerMap)> {
        let z = s.plume.as_ref()?.zones.get(self.rig.glow.air.zone)?;
        let map = self.wind_frame(z)?;
        let k = z.at(self.tick);
        let c = k.center;
        let a = if directional(z) {
            add3(c, mul(k.axis, 1.45 / norm(k.axis)))
        } else {
            c
        };
        // Choose a visible radial handle even when a large field extends past the viewport.
        let mut radial = [k.radius, 0., 0.];
        {
            let project = |p| self.camera.project(rect, map.point(p).map(|a| a as f32)).0;
            let anchor = project(c);
            let mut best = 0.;
            let z_scale = if z.shape == Shape::Box { z.aspect } else { 1. };
            for delta in [
                radial,
                mul(radial, -1.),
                [0., 0., k.radius * z_scale],
                [0., 0., -k.radius * z_scale],
            ] {
                let mut dir = delta;
                for _ in 0..12 {
                    let q = project(add3(c, dir));
                    if rect.shrink(14.).contains(q) {
                        let score = q.distance(anchor).min(q.distance(project(a)));
                        if score > best {
                            best = score;
                            radial = dir;
                        }
                        break;
                    }
                    dir = mul(dir, 0.7);
                }
            }
        }
        let mut pts = vec![
            c,
            a,
            add3(c, radial),
            add3(c, [-0.55, 0.9 + (k.strength * 55.).clamp(-0.65, 1.35), 0.]),
        ];
        if z.kind == Kind::Guide {
            pts.extend(z.guide.iter().map(|&v| add3(c, v)))
        }
        Some((pts.into_iter().map(|p| map.point(p)).collect(), map))
    }
    pub(in crate::studio::bones::plume) fn draw_guide(
        &mut self,
        s: &Skeleton,
        pos: Pos2,
        rect: egui::Rect,
    ) {
        let mut next = s.clone();
        let ed = &self.rig.glow;
        let Some(z) = next
            .plume
            .as_mut()
            .and_then(|p| p.zones.get_mut(ed.air.zone))
        else {
            return;
        };
        if z.kind != Kind::Guide || z.guide.len() >= 32 {
            return;
        }
        let Some(map) = self.wind_frame(z) else {
            return;
        };
        let c = z.at(self.tick).center;
        let axis = [2, 0, 1][self.rig.plane];
        let last = *z.guide.last().unwrap();
        if let Some(p) = Sketch::on_plane(
            axis,
            (c[axis] + last[axis]) as f32,
            self.camera,
            rect,
            pos,
            map,
        ) {
            let q = sub3(p.map(f64::from), c);
            if norm(sub3(q, last)) > 0.001 {
                z.guide.push(q);
                self.apply_track(next, true)
            }
        }
    }
    pub(in crate::studio::bones::plume) fn drag_wind(
        &mut self,
        g: &Grip,
        pos: Pos2,
        rect: egui::Rect,
        snap: bool,
    ) {
        let mut next = g.original.clone();
        let z = &mut next.plume.as_mut().unwrap().zones[g.index];
        let mut k = z.at(g.time);
        let delta = pos - g.pos;
        let grid = |v: f64| if snap { (v * 10.).round() * 0.1 } else { v };
        match g.handle {
            12 => {
                let axis = self.camera.project(rect, g.pivot.map(|x| x as f32)).0
                    - self
                        .camera
                        .project(rect, g.basis.point(k.center).map(|x| x as f32))
                        .0;
                let amount = if axis.length() > 3. {
                    f64::from(axis.dot(delta) / axis.length_sq()) * k.radius
                } else {
                    f64::from(delta.x) * 0.02
                };
                k.radius = grid(k.radius + amount).clamp(0.01, 1024.);
            }
            13 => {
                k.strength = (k.strength - f64::from(delta.y) * if snap { 0.00001 } else { 0.0001 })
                    .clamp(-1., 1.)
            }
            _ => {
                let Some(diff) = plane(g, self.camera, rect, pos) else {
                    return;
                };
                match g.handle {
                    10 => k.center = add3(k.center, diff).map(grid),
                    11 => {
                        let v = add3(mul(k.axis, 1.45 / norm(k.axis)), diff).map(grid);
                        if norm(v) < 0.001 {
                            return;
                        }
                        k.axis = mul(v, 1. / norm(v));
                    }
                    i => {
                        let pt = &mut z.guide[i - 14];
                        *pt = add3(*pt, diff).map(grid);
                    }
                }
            }
        }
        if g.handle < 14 {
            z.insert(k)
        }
        if z.validate().is_ok() {
            self.apply_track(next, false);
        }
    }
    pub(in crate::studio::bones::plume) fn wind_overlay(
        &self,
        ui: &Ui,
        res: &egui::Response,
        s: &Skeleton,
    ) {
        let paint = ui.painter_at(res.rect);
        let ed = &self.rig.glow;
        let screen = |p: V| self.camera.project(res.rect, p.map(|a| a as f32)).0;
        let track = ed.selected;
        let report = |t| self.effect.accents(self.plume_id(), t);
        if ed.members.paths || ed.air.page == 3 {
            let mut prior = std::collections::BTreeMap::new();
            for t in self.tick.saturating_sub(22)..=self.tick + 22 {
                let Some(r) = report(t) else { continue };
                let mut path = |key: Option<Key>, q: InstancePose| {
                    if !q.visible || q.released.is_none() {
                        return;
                    }
                    let p = screen(q.center);
                    if let Some((prev, at)) = prior.insert(key, (p, t))
                        && at + 1 == t
                    {
                        let color = if q.motion.capped || q.motion.turn > 80. {
                            Color32::LIGHT_RED
                        } else {
                            MINT
                        };
                        paint.line_segment(
                            [prev, p],
                            (
                                1.15,
                                color.gamma_multiply(if t <= self.tick { 0.8 } else { 0.35 }),
                            ),
                        );
                    }
                    if t == self.tick && ed.air.page == 3 {
                        for (v, scale, c) in
                            [(q.motion.velocity, 6., GOLD), (q.motion.force, 65., BLUE)]
                        {
                            let d = screen(add3(q.center, mul(v, scale))) - p;
                            if d.length() > 1. {
                                paint.arrow(p, d, (1.8, c))
                            }
                        }
                    }
                };
                for m in &r.members {
                    if m.track == track && m.grade.active() {
                        path(Some(m.key), m.pose);
                    }
                }
                if let Some(q) = r.signals.get(track).and_then(|a| a.pose) {
                    path(None, q)
                }
            }
        }
        if ed.air.page != 1 {
            return;
        }
        let Some((pts, map)) = self.wind_handles(s, res.rect) else {
            return;
        };
        let z = &s.plume.as_ref().unwrap().zones[ed.air.zone];
        let k = z.at(self.tick);
        let at = |p| screen(map.point(add3(k.center, p)));
        let color = if z.enabled { PURPLE } else { DIM };
        let line = (1., color.gamma_multiply(0.53));
        let rad = k.radius;
        let h = rad * z.aspect;
        let edge = |a, b| {
            paint.line_segment([at(a), at(b)], line);
        };
        let ring = |axis: usize, offset: f64, origin: V| {
            let mut p = None;
            for n in 0..=64 {
                let a = std::f64::consts::TAU * n as f64 / 64.;
                let mut q = [0.; 3];
                q[axis] = offset;
                q[(axis + 1) % 3] = rad * a.cos();
                q[(axis + 2) % 3] = rad * a.sin();
                let point = add3(origin, q);
                if let Some(last) = p {
                    edge(last, point)
                }
                p = Some(point);
            }
        };
        let centers = if z.kind == Kind::Guide {
            &z.guide[..]
        } else {
            &[[0.; 3]][..]
        };
        for &c in centers {
            match z.shape {
                Shape::Sphere => {
                    for i in 0..3 {
                        ring(i, 0., c)
                    }
                }
                Shape::Cylinder => {
                    for u in [-1., 1.] {
                        ring(1, h * u, c);
                        for b in [[rad * u, 0., 0.], [0., 0., rad * u]] {
                            let p = add3(c, b);
                            edge(add3(p, [0., h, 0.]), sub3(p, [0., h, 0.]));
                        }
                    }
                }
                Shape::Box => {
                    for u in [-1., 1.] {
                        for v in [-1., 1.] {
                            edge(add3(c, [-rad, u * h, v * h]), add3(c, [rad, u * h, v * h]));
                            edge(add3(c, [rad * u, -h, v * h]), add3(c, [rad * u, h, v * h]));
                            edge(add3(c, [rad * u, v * h, -h]), add3(c, [rad * u, v * h, h]));
                        }
                    }
                }
            }
        }
        if ed.air.arrows && z.enabled {
            let axis = if z.kind == Kind::Vortex {
                (0..3)
                    .max_by(|&i, &j| k.axis[i].abs().total_cmp(&k.axis[j].abs()))
                    .unwrap()
            } else {
                [2, 0, 1][self.rig.plane]
            };
            for &c in centers.iter().step_by(centers.len().div_ceil(4)) {
                for i in -3..=3 {
                    for j in -3..=3 {
                        let mut p = c;
                        p[(axis + 1) % 3] += rad * i as f64 * 0.25;
                        p[(axis + 2) % 3] += rad * j as f64 * 0.25;
                        let f = z.force(k, add3(p, k.center), [1., 0., 0.]);
                        if norm(f) > 1e-9 {
                            let d = at(add3(p, mul(f, (rad * 0.2 / norm(f)).min(120.)))) - at(p);
                            if d.length() > 2. {
                                paint.arrow(
                                    at(p),
                                    d.normalized() * d.length().min(19.),
                                    (1., BLUE.gamma_multiply(0.64)),
                                );
                            }
                        }
                    }
                }
            }
        }
        for pair in z.keys.windows(2) {
            paint.line_segment(
                [
                    screen(map.point(pair[0].center)),
                    screen(map.point(pair[1].center)),
                ],
                (1.3, GOLD.gamma_multiply(0.65)),
            );
        }
        for pair in pts[4..].windows(2) {
            paint.line_segment([screen(pair[0]), screen(pair[1])], (1.8, BLUE));
        }
        if self.running {
            return;
        }
        let center = screen(pts[0]);
        for (i, &point) in pts.iter().enumerate() {
            if i == 1 && !directional(z) {
                continue;
            }
            let p = screen(point);
            let c = match i {
                0 => GOLD,
                1 => BLUE,
                2 => color,
                3 => MINT,
                _ => Color32::WHITE,
            };
            if (1..=3).contains(&i) {
                paint.line_segment([center, p], (1.5, c));
            }
            if i == 2 {
                paint.rect_filled(egui::Rect::from_center_size(p, vec2(10., 10.)), 1., c);
            } else {
                paint.circle_filled(p, if i < 4 { 5. } else { 3.6 }, c);
            }
            if res.hover_pos().is_some_and(|q| q.distance(p) < 9.) {
                let name = match i {
                    0 => "移动中心",
                    1 => "改变方向",
                    2 => "范围半径",
                    3 => "上下调强度",
                    _ => "引导折点",
                };
                paint.text(
                    p + vec2(8., 5.),
                    Align2::LEFT_TOP,
                    name,
                    FontId::proportional(14.),
                    c,
                );
            }
        }
    }
}
