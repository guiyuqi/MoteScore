use super::*;
#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Socket(usize),
    Center,
    Level,
    Radius,
    Size,
}
#[derive(Clone, Copy)]
struct Handle {
    grip: Grip,
    at: Point,
    screen: Pos2,
}
pub(super) struct Drag {
    grab: Grab,
    kind: Grip,
    preview: Rule,
    here: Pos2,
}
fn bounded(value: Point) -> Point {
    value.map(|x| x.clamp(-64., 64.))
}
impl Drag {
    fn shift(&mut self, c: &Definition, n: u32, id: Option<&str>, r: &Rule) -> Result<()> {
        let d = self.grab.delta;
        let mut next = r.clone();
        match self.kind {
            Grip::Socket(_) => {
                let delta = wake::local_delta(c, n, self.grab.tick, id.context("挂点不存在")?, d)?;
                next.socket = bounded(plus(r.socket, delta));
            }
            Grip::Center => next.center = bounded(plus(r.center, d)),
            Grip::Level => next.center[1] = (r.center[1] + d[1]).clamp(-64., 64.),
            Grip::Radius => next.radius = (r.radius + d[0]).clamp(0.01, 64.),
            Grip::Size => next.size = (r.size - d[0]).clamp(0.01, 16.),
        }
        self.preview = next;
        Ok(())
    }
}
fn circle(
    p: &egui::Painter,
    screen: impl Fn(Point) -> Pos2,
    center: Point,
    radius: f64,
    i: usize,
    j: usize,
    tint: Color32,
) {
    let points = (0..=48)
        .map(|k| {
            let (s, c) = (k as f64 * std::f64::consts::TAU / 48.).sin_cos();
            let mut q = center;
            q[i] += radius * c;
            q[j] += radius * s;
            screen(q)
        })
        .collect();
    p.add(egui::Shape::line(points, egui::Stroke::new(1.2_f32, tint)));
}
impl Desk {
    fn controls(
        &self,
        r: &Rule,
        t: u32,
        origin: Point,
        cam: Camera,
        rect: Rect,
        points: &[(String, Point)],
    ) -> Vec<Handle> {
        let mut out = Vec::new();
        let mut place = |grip, at, offset| {
            out.push(Handle {
                grip,
                at,
                screen: project(cam, rect, at).0 + offset,
            })
        };
        for (i, (_, q)) in points.iter().enumerate() {
            place(Grip::Socket(i), plus(origin, *q), vec2(0., 0.));
        }
        let center = plus(origin, r.center);
        match &*r.kind {
            "plane" => place(Grip::Level, center, vec2(-23., 8.)),
            "arrive" | "enter" => {
                place(Grip::Center, center, vec2(0., -20.));
                place(
                    Grip::Radius,
                    plus(center, [r.radius, 0., 0.]),
                    vec2(15., 5.),
                );
            }
            "near" => {
                if let Some((_, q)) = points.first() {
                    place(
                        Grip::Radius,
                        plus(plus(origin, *q), [r.radius, 0., 0.]),
                        vec2(15., 5.),
                    );
                }
            }
            _ => {}
        }
        if let Some(h) = self.active_hit(r, t) {
            place(
                Grip::Size,
                plus(point(&h["position"]), [-r.size, 0., 0.]),
                vec2(-18., -6.),
            );
        }
        out
    }
}
impl Studio {
    pub(in crate::studio::ride::component) fn wake_input(&mut self, ui: &Ui, r: &egui::Response) {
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
        let cam = self.physics_camera();
        let origin = root(self, self.tick);
        let e = &mut self.ride.component;
        let d = &mut e.wake;
        if cancel
            || d.drag.as_ref().is_some_and(|g| {
                g.grab.source != self.snapshot
                    || g.grab.rect != r.rect
                    || g.grab.tick != self.tick
                    || g.grab.index != d.active
                    || (!down && !release)
            })
        {
            d.drag = None;
            return;
        }
        if d.drag.is_none() && (!press || !d.aids || mods.alt || !r.contains_pointer()) {
            self.camera.navigate(r, self.invert_x);
            return;
        }
        if d.revision != self.snapshot || d.here != Some((d.active, self.tick)) {
            return;
        }
        let Ok(defs) = fx::definitions(&self.doc) else {
            return;
        };
        let Some(c) = defs.get(e.row) else { return };
        let Some(a) = c.wakes.get(d.active) else {
            return;
        };
        if press && let Some(start) = pos {
            let h = d
                .controls(a, self.tick, origin, cam, r.rect, &d.sockets)
                .into_iter()
                .filter(|h| h.screen.distance(start) < 12.)
                .min_by(|a, b| {
                    a.screen
                        .distance(start)
                        .total_cmp(&b.screen.distance(start))
                });
            let Some(h) = h else { return };
            self.running = false;
            let vertical = h.grip == Grip::Level
                || mods.ctrl && matches!(h.grip, Grip::Socket(_) | Grip::Center);
            let grab = Grab {
                source: self.snapshot.clone(),
                tick: self.tick,
                index: d.active,
                rect: r.rect,
                camera: cam,
                start,
                origin: h.at,
                delta: [0.; 3],
                vertical,
            };
            d.drag = Some(Drag {
                grab,
                kind: h.grip,
                preview: a.clone(),
                here: start,
            });
        }
        if let Some(g) = &mut d.drag
            && let Some(p) = pos
        {
            g.here = p;
            g.grab.update(p, mods.shift);
            let id = if let Grip::Socket(j) = g.kind {
                d.sockets.get(j).map(|s| s.0.as_str())
            } else {
                None
            };
            if let Err(err) = g.shift(c, duration(&self.doc), id, a) {
                d.drag = None;
                self.message = format!("{err:#}");
                return;
            }
        }
        if release
            && let Some(g) = d.drag.take()
            && g.here.distance(g.grab.start) > 1.5
        {
            let index = d.active;
            self.commit_wake(c, index, g.preview);
        }
    }
    pub(in crate::studio::ride::component) fn wake_overlay(
        &self,
        ui: &Ui,
        rect: Rect,
        cam: Camera,
        c: &Definition,
    ) {
        let d = &self.ride.component.wake;
        if !d.aids || d.revision != self.snapshot || d.here != Some((d.active, self.tick)) {
            return;
        }
        let Some(original) = c.wakes.get(d.active) else {
            return;
        };
        let r = d.drag.as_ref().map_or(original, |g| &g.preview);
        let origin = root(self, self.tick);
        let p = ui.painter_at(rect);
        let screen = |q| project(cam, rect, q).0;
        let center = plus(origin, r.center);
        let small = FontId::proportional(12.);
        let mut moved = None;
        if d.drag
            .as_ref()
            .is_some_and(|g| matches!(g.kind, Grip::Socket(_)))
        {
            moved = wake::sockets(c, duration(&self.doc), self.tick, r).ok();
        }
        let sockets = moved.as_deref().unwrap_or(&d.sockets);
        match &*r.kind {
            "plane" => {
                for k in -4..=4 {
                    for (i, j) in [(0, 2), (2, 0)] {
                        let edge = |v| {
                            let mut q = center;
                            q[i] += v;
                            q[j] += k as f64;
                            screen(q)
                        };
                        p.line_segment(
                            [edge(-4.), edge(4.)],
                            (1., SKY.gamma_multiply(if k == 0 { 0.63 } else { 0.27 })),
                        );
                    }
                }
                for (_, q) in sockets {
                    let at = plus(*q, origin);
                    p.line_segment(
                        [screen(at), screen([at[0], center[1], at[2]])],
                        (1., MINT.gamma_multiply(0.5)),
                    );
                }
            }
            "enter" | "arrive" => {
                for (i, j) in [(0, 1), (0, 2), (1, 2)] {
                    circle(&p, screen, center, r.radius, i, j, SKY.gamma_multiply(0.78));
                }
            }
            "near" => {
                if let Some((_, q)) = sockets.first() {
                    let at = plus(origin, *q);
                    circle(&p, screen, at, r.radius, 0, 2, SKY);
                    circle(&p, screen, at, r.radius, 0, 1, SKY.gamma_multiply(0.5));
                }
            }
            _ => {}
        }
        for h in d.hits(r) {
            let t = tick(&h["tick"]);
            let pos = point(&h["position"]);
            let active = (t..=tick(&h["end"])).contains(&self.tick);
            if !active && t.abs_diff(self.tick) > 12 {
                continue;
            }
            let tint = if tick(&h["points"]) == 0 {
                RED
            } else if active {
                GOLD
            } else {
                DIM
            };
            p.circle_stroke(screen(pos), 6., (1.5, tint));
            p.text(
                screen(pos) + vec2(0., -11.),
                Align2::CENTER_BOTTOM,
                format!("{} · {t}", title(&r.kind)),
                small.clone(),
                tint,
            );
        }
        if let Some(h) = d.active_hit(r, self.tick) {
            circle(
                &p,
                screen,
                point(&h["position"]),
                r.size,
                0,
                2,
                GOLD.gamma_multiply(0.65),
            );
        }
        if self.running {
            return;
        }
        for h in d.controls(r, self.tick, origin, cam, rect, sockets) {
            let (tint, text) = match h.grip {
                Grip::Socket(i) => (MINT, sockets[i].0.clone()),
                Grip::Center => (SKY, "球心".into()),
                Grip::Level => (SKY, format!("水位 {:.2}", r.center[1])),
                Grip::Radius => (SKY, format!("半径 {:.2}", r.radius)),
                Grip::Size => (GOLD, format!("反馈 {:.2}", r.size)),
            };
            let pos = h.screen;
            p.line_segment([screen(h.at), pos], (1., tint));
            p.rect_filled(Rect::from_center_size(pos, vec2(10., 10.)), 3, tint);
            if sockets.len() <= 8
                || !matches!(h.grip, Grip::Socket(_))
                || ui.input(|input| {
                    input
                        .pointer
                        .hover_pos()
                        .is_some_and(|m| m.distance(pos) < 15.)
                })
            {
                // Put the radius label outside the response. On a narrow
                // viewport its handle can sit right beside the socket.
                let left = matches!(h.grip, Grip::Size | Grip::Radius) && pos.x > rect.left() + 90.;
                let (offset, anchor) = if left || pos.x > rect.right() - 85. {
                    (vec2(-8., 8.), Align2::RIGHT_TOP)
                } else {
                    (vec2(8., 8.), Align2::LEFT_TOP)
                };
                p.text(pos + offset, anchor, text, small.clone(), tint);
            }
        }
    }
}
