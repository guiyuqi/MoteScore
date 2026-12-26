use super::super::{Dot, geometry::basis, surface::Motion};
use super::*;
use crate::effect::{
    array::dot,
    instances,
    kinematics::{delta, norm},
    pattern,
};
const EPS: f64 = 1e-7;
#[derive(Clone, Copy)]
struct Support {
    surface: usize,
    n: Vec3,
    action: Action,
    until: Option<u32>,
}
struct Body {
    id: usize,
    pos: Vec3,
    v: Vec3,
    radius: f64,
    base: physics::Solver,
    support: Option<Support>,
    released: Option<usize>,
    dead: bool,
}
struct Seed {
    position: Vec3,
    velocity: Vec3,
    emitter: usize,
    seed: u64,
    parent: Option<usize>,
}
pub(super) struct Scene<'a> {
    pub(super) effect: &'a Effect,
    pub(super) p: &'a Program,
    pub(super) sim: &'a Simulation,
    pub(super) layers: Vec<usize>,
    pub(super) responses: Vec<Vec<Override>>,
    test_cost: Vec<usize>,
}
struct Clock {
    t: u32,
    from: Vec<Vec3>,
    motion: Vec<Vec3>,
    moves: Vec<Option<Motion>>,
}
impl Clock {
    fn origin(&self, s: usize, part: f64) -> Vec3 {
        add(self.from[s], mul(self.motion[s], part))
    }
}
impl Body {
    fn note(&self, track: &mut Track, t: u32, part: f64, event: Event) {
        track.events.push(Record {
            tick: t,
            fraction: part,
            event,
            surface: self.support.map(|x| x.surface),
            normal: self.support.map_or([0.; 3], |x| x.n),
            position: self.pos,
            velocity: self.v,
            action: self.support.map(|x| x.action),
        });
    }
    fn asleep(&self) -> bool {
        self.support
            .is_some_and(|x| x.action == Action::Stick || x.until.is_some())
    }
}
fn support_distance(s: &Surface, at: Vec3, v: Vec3, n: Vec3) -> f64 {
    let mut distance = f64::INFINITY;
    let mut bound = |p: f64, d: f64, h: f64| {
        if d.abs() > 1e-12 {
            distance = distance.min((h * d.signum() - p) / d)
        }
    };
    match s.shape {
        Shape::Panel => {
            let (x, z) = basis(n);
            for (u, h) in [(x, s.half[0]), (z, s.half[2])] {
                bound(dot(at, u), dot(v, u), h)
            }
        }
        Shape::Box => {
            for i in 0..3 {
                if n[i].abs() < 0.5 {
                    bound(at[i], v[i], s.half[i])
                }
            }
        }
        Shape::Cylinder if n[1].abs() > 0.99 => {
            let a = v[0] * v[0] + v[2] * v[2];
            let b = at[0] * v[0] + at[2] * v[2];
            let c = at[0] * at[0] + at[2] * at[2] - s.radius * s.radius;
            if a > 1e-14 {
                distance = (-b + libm::sqrt((b * b - a * c).max(0.))) / a
            }
        }
        Shape::Cylinder => bound(at[1], v[1], s.half[1]),
        Shape::Terrain => {
            let p = delta(at, mul(n, EPS));
            if let Some(span) = s.span(p, v, 0., true) {
                distance = *span.end()
            }
        }
        _ => (),
    }
    distance.max(0.)
}
impl Clock {
    fn carrier(&self, i: usize, p: Vec3, u: f64) -> Vec3 {
        self.moves[i].map_or(self.motion[i], |m| m.velocity(p, u))
    }
    fn hold(&self, b: &mut Body, u: f64) {
        let k = b.support.as_mut().unwrap();
        if let Some(m) = self.moves[k.surface] {
            (b.pos, k.n) = m.carry(b.pos, k.n, b.radius, u);
            b.v = m.velocity(delta(b.pos, mul(k.n, b.radius)), 1.);
        } else {
            b.v = self.motion[k.surface];
            b.pos = add(b.pos, mul(b.v, 1. - u));
        }
    }
}
struct Ride {
    m: Motion,
    start: f64,
    at: Vec3,
    n: Vec3,
    slide: Vec3,
}
impl Ride {
    fn new(k: Support, b: &Body, c: &Clock, part: f64) -> Option<Self> {
        let m = c.moves[k.surface]?;
        let pose = m.at(part);
        let foot = delta(b.pos, mul(k.n, b.radius));
        let rel = delta(b.v, m.velocity(foot, part));
        Some(Self {
            m,
            start: part,
            at: pose.local(foot),
            n: pose.inverse_direction(k.n),
            slide: mul(pose.inverse_direction(rel), 1. / pose.scale),
        })
    }
    fn sample(&self, u: f64, r: f64) -> (Vec3, Vec3, Vec3) {
        let p = self.m.at(self.start + u);
        let n = p.direction(self.n);
        let foot = p.point(add(self.at, mul(self.slide, u)));
        let v = add(self.m.velocity(foot, self.start + u), p.vector(self.slide));
        (add(foot, mul(n, r)), v, n)
    }
}

struct Collision {
    surface: usize,
    dt: f64,
    n: Vec3,
}
impl Scene<'_> {
    fn first(
        &self,
        b: &Body,
        clock: &Clock,
        part: f64,
        remaining: f64,
        report: &mut Report,
    ) -> Result<Option<Collision>> {
        let mut best = None::<Collision>;
        for (i, s) in self.p.surfaces.iter().enumerate() {
            if b.support.is_some_and(|x| x.surface == i) {
                continue;
            }
            report.tests += self.test_cost[i] * clock.moves[i].map_or(1, |m| m.steps);
            ensure!(
                report.tests <= self.sim.max_tests as usize,
                "独立粒子物理检测超过 {} 次，请减少发射数或提高检测预算",
                self.sim.max_tests
            );
            if let Some(m) = clock.moves[i] {
                let pose = m.at(part);
                if b.released == Some(i)
                    && s.distance(pose.local(b.pos)).0 * pose.scale <= b.radius + EPS
                {
                    continue;
                }
                if let Some((dt, n)) = m.cast(s, b.pos, b.v, b.radius, part, remaining)
                    && best.as_ref().is_none_or(|k| dt < k.dt - 1e-10)
                {
                    best = Some(Collision { surface: i, dt, n });
                }
                continue;
            }
            let p = delta(b.pos, clock.origin(i, part));
            // A drop released exactly on a lip must be allowed to cross its
            // support, even when gravity points straight back into the plane.
            if b.released == Some(i) && s.distance(p).0 <= b.radius + EPS {
                continue;
            }
            let v = delta(b.v, clock.motion[i]);
            let Some(span) = s.span(p, mul(v, remaining), b.radius, false) else {
                continue;
            };
            let u = *span.start();
            if !(-1e-9..=1.0000000001).contains(&u) {
                continue;
            }
            let dt = remaining * u.clamp(0., 1.);
            let at = add(p, mul(v, dt));
            if s.shape == Shape::Panel && !s.in_panel(at) {
                continue;
            }
            let n = s.distance(at).1;
            if dot(v, n) >= -1e-10 {
                continue;
            }
            if best.as_ref().is_none_or(|k| dt < k.dt - 1e-10) {
                best = Some(Collision { surface: i, dt, n })
            }
        }
        Ok(best)
    }
    fn source(&self, i: usize, t: u32) -> physics::Frame {
        let cfg = &self.sim.emitters[i];
        if cfg.origin == Origin::World {
            return physics::Frame::at(cfg.center);
        }
        let e = self.effect;
        let (map, basis) =
            kinematics::world(&e.emitters[self.layers[i]], &e.parents, &e.offsets, 0, t);
        let center = if cfg.origin == Origin::Stream {
            map.point(cfg.center)
        } else {
            cfg.anchor(e, self.layers[i], t, 0)
        };
        physics::Frame { center, basis }
    }
    fn advance(
        &self,
        b: &mut Body,
        c: &Clock,
        r: &mut Report,
        children: &mut Vec<Seed>,
    ) -> Result<Vec3> {
        let track = &mut r.tracks[b.id];
        let i = track.emitter;
        let cfg = &self.sim.emitters[i];
        let tick = c.t;
        let age = tick - track.birth;
        if let Some(k) = b.support
            && b.asleep()
        {
            if k.until.is_some_and(|end| tick >= end) {
                let inherit = self.p.surfaces[k.surface]
                    .design
                    .as_ref()
                    .map_or(1., |d| d.inherit);
                b.v = mul(
                    c.carrier(k.surface, delta(b.pos, mul(k.n, b.radius)), 0.),
                    inherit,
                );
                b.note(track, tick, 0., Event::Detach);
                b.released = Some(k.surface);
                b.support = None;
            } else {
                c.hold(b, 0.);
                return Ok([0.; 3]);
            }
        }
        let old = b.v;
        let u = tick as f64 / (self.effect.duration - 1).max(1) as f64;
        let wind = cfg
            .wind_end
            .map_or(cfg.wind, |end| add(cfg.wind, mul(delta(end, cfg.wind), u)));
        let a = add(mul(wind, 1. / cfg.mass), [0., -cfg.gravity, 0.]);
        let v = mul(add(b.v, a), 1. - cfg.drag);
        b.v = b.base.particle(
            &cfg.physics,
            b.pos,
            v,
            physics::Step {
                t: tick,
                age,
                life: track.life,
                source: self.source(i, tick),
                shared: &[],
            },
        );
        let force = mul(delta(b.v, old), cfg.mass);
        if let Some(k) = b.support {
            let carrier = c.carrier(k.surface, delta(b.pos, mul(k.n, b.radius)), 0.);
            let rel = delta(b.v, carrier);
            if dot(rel, k.n) > 1e-6
                && k.action != Action::Float
                && (c.moves[k.surface].is_none() || dot(delta(b.v, old), k.n) > 1e-6)
            {
                if let Some(d) = &self.p.surfaces[k.surface].design {
                    b.v = add(b.v, mul(carrier, d.inherit - 1.));
                }
                b.note(track, tick, 0., Event::Detach);
                b.support = None;
            } else {
                let friction = self.responses[i][k.surface].friction;
                b.v = add(
                    carrier,
                    mul(delta(rel, mul(k.n, dot(rel, k.n))), 1. - friction),
                );
            }
        }
        let mut part = 0.;
        for _ in 0..self.sim.max_impacts {
            if part >= 1. - 1e-12 || b.dead {
                break;
            }
            let mut remaining = 1. - part;
            let mut edge = None;
            let ride = b.support.and_then(|k| Ride::new(k, b, c, part));
            if let Some(k) = b.support {
                let (at, rel, n) = if let Some(path) = &ride {
                    (path.at, path.slide, path.n)
                } else {
                    (
                        delta(delta(b.pos, c.origin(k.surface, part)), mul(k.n, b.radius)),
                        delta(b.v, c.motion[k.surface]),
                        k.n,
                    )
                };
                let t = support_distance(&self.p.surfaces[k.surface], at, rel, n);
                if t <= remaining {
                    remaining = t;
                    edge = Some(k);
                }
            }
            // Sweep the carried arc in short chords, then resolve the actual
            // end pose so attached points never accumulate integration drift.
            let pieces = ride.as_ref().map_or(1, |path| path.m.steps);
            let mut impact = None;
            let elapsed = part;
            let span = remaining / pieces as f64;
            for j in 0..pieces {
                let finish = ride
                    .as_ref()
                    .map(|path| path.sample((j + 1) as f64 * span, b.radius));
                if let Some((pos, _, _)) = finish
                    && span > 1e-12
                {
                    b.v = mul(delta(pos, b.pos), 1. / span);
                }
                if let Some(hit) = self.first(b, c, part, span, r)? {
                    impact = Some(hit);
                    break;
                }
                if let Some((pos, vel, n)) = finish {
                    b.pos = pos;
                    b.v = vel;
                    b.support.as_mut().unwrap().n = n;
                } else {
                    b.pos = add(b.pos, mul(b.v, span));
                }
                part = elapsed + (j + 1) as f64 * span;
            }
            let Some(hit) = impact else {
                let Some(k) = edge else { break };
                let track = &mut r.tracks[b.id];
                b.note(track, tick, part, Event::Edge);
                let hold = self.responses[i][k.surface].hold;
                if hold != 0 {
                    b.support = Some(Support {
                        until: Some(tick + hold),
                        ..b.support.unwrap()
                    });
                    c.hold(b, part);
                    part = 1.;
                    break;
                }
                if let Some(d) = &self.p.surfaces[k.surface].design {
                    let vel = c.carrier(
                        k.surface,
                        delta(b.pos, mul(b.support.unwrap().n, b.radius)),
                        part,
                    );
                    b.v = add(b.v, mul(vel, d.inherit - 1.));
                }
                b.note(track, tick, part, Event::Detach);
                b.released = Some(k.surface);
                b.support = None;
                continue;
            };
            part += hit.dt;
            b.released = None;
            let surface = hit.surface;
            let n = hit.n;
            let contact = delta(add(b.pos, mul(b.v, hit.dt)), mul(n, b.radius));
            let carrier = c.carrier(surface, contact, part);
            let inherited = mul(
                carrier,
                self.p.surfaces[surface]
                    .design
                    .as_ref()
                    .map_or(1., |d| d.inherit),
            );
            let rel = delta(b.v, carrier);
            let normal = mul(n, dot(rel, n));
            let resp = &self.responses[i][surface];
            let tangent = mul(delta(rel, normal), 1. - resp.friction);
            b.pos = add(b.pos, mul(b.v, hit.dt));
            let point = delta(b.pos, mul(n, b.radius));
            let track = &mut r.tracks[b.id];
            let event = Record {
                tick,
                fraction: part,
                event: Event::Contact,
                surface: Some(surface),
                position: point,
                velocity: rel,
                normal: n,
                action: Some(resp.action),
            };
            r.collisions += 1;
            ensure!(
                r.collisions <= 131072,
                "物理碰撞记录过多，请缩短时长或减少发射"
            );
            track.events.push(event);
            if resp.children > 0 {
                if track.depth < self.sim.max_depth {
                    let (x, z) = basis(n);
                    for j in 0..resp.children {
                        if children.len() >= self.sim.max_live as usize {
                            r.live_limited += (resp.children - j) as usize;
                            break;
                        }
                        let seed = instances::member(
                            instances::birth(track.seed, tick),
                            track.events.len() * 16 + j as usize,
                        );
                        let mut rand = pattern::random(seed);
                        let angle = (j as f64 + rand() * 0.33) * std::f64::consts::TAU
                            / resp.children as f64;
                        let out = add(mul(x, libm::cos(angle)), mul(z, libm::sin(angle)));
                        let scale = (norm(rel) * 0.42).clamp(0.045, 0.35);
                        children.push(Seed {
                            position: add(point, mul(n, b.radius * 0.5 + EPS)),
                            velocity: add(
                                inherited,
                                add(mul(out, scale * 0.7), mul(n, scale * (0.7 + rand() * 0.6))),
                            ),
                            parent: Some(track.id),
                            seed,
                            emitter: i,
                        });
                    }
                } else {
                    r.depth_limited += resp.children as usize
                }
            }
            let mut attach = |body: &mut Body, action: Action, vel: Vec3| {
                body.support = Some(Support {
                    surface,
                    n,
                    action,
                    until: None,
                });
                body.v = add(carrier, vel);
                if action == Action::Stick {
                    body.note(track, tick, part, Event::Sleep);
                    c.hold(body, part);
                    part = 1.;
                }
            };
            match resp.action {
                Action::Pass | Action::Tint => {
                    b.v = add(carrier, mul(rel, 1. - resp.friction));
                    b.pos = delta(b.pos, mul(n, EPS));
                }
                Action::Vanish => b.dead = true,
                Action::Stick => attach(b, Action::Stick, [0.; 3]),
                Action::Float | Action::Slide => attach(b, resp.action, tangent),
                Action::Bounce => {
                    let rebound = delta(tangent, mul(normal, resp.restitution));
                    if norm(rebound) <= self.sim.sleep {
                        attach(b, Action::Stick, [0.; 3])
                    } else if norm(normal) * resp.restitution <= self.sim.sleep {
                        attach(b, Action::Slide, tangent)
                    } else {
                        b.support = None;
                        b.v = add(inherited, rebound);
                        b.pos = add(b.pos, mul(n, EPS));
                    }
                }
            }
        }
        if !b.dead && part < 1. - 1e-10 {
            b.note(&mut r.tracks[b.id], tick, part, Event::Limit);
            r.step_limited += 1;
        }
        if !b.dead
            && let Some(k) = b.support
            && !b.asleep()
        {
            b.constrain(&self.p.surfaces[k.surface], c, k);
            // Only settle a spent bounce. A deliberate slide or floating
            // object may start moving again under the animated wind field.
            let n = b.support.unwrap().n;
            let carrier = c.carrier(k.surface, delta(b.pos, mul(n, b.radius)), 1.);
            if self.responses[i][k.surface].action == Action::Bounce
                && norm(delta(b.v, carrier)) <= self.sim.sleep
            {
                b.support = Some(Support {
                    action: Action::Stick,
                    n,
                    ..k
                });
                b.v = carrier;
                b.note(&mut r.tracks[b.id], tick, 1., Event::Sleep);
            }
        }
        Ok(force)
    }
}
impl Body {
    /// Sliding uses the local tangent during each straight sweep. Re-project
    /// onto the rounded support and update its tangent before the next tick.
    fn constrain(&mut self, s: &Surface, c: &Clock, mut k: Support) {
        if !matches!(s.shape, Shape::Curve | Shape::Sphere | Shape::Cylinder)
            || (s.shape == Shape::Cylinder && k.n[1].abs() > 0.99)
        {
            return;
        }
        if let Some(m) = c.moves[k.surface] {
            let local = m.b.local(self.pos);
            let (d, n) = s.distance(local);
            let h = self.radius / m.b.scale - d;
            let difference = if s.shape == Shape::Curve {
                [0., h, 0.]
            } else {
                mul(n, h)
            };
            self.pos = m.b.point(add(local, difference));
            k.n = m.b.direction(n);
            let rel = delta(
                self.v,
                m.velocity(delta(self.pos, mul(k.n, self.radius)), 1.),
            );
            self.v = delta(self.v, mul(k.n, dot(rel, k.n)));
            self.support = Some(k);
            return;
        }
        let center = c.origin(k.surface, 1.);
        let p = delta(self.pos, center);
        let (d, n) = s.distance(p);
        let correction = if s.shape == Shape::Curve {
            [0., self.radius - d, 0.]
        } else {
            mul(n, self.radius - d)
        };
        self.pos = add(self.pos, correction);
        let rel = delta(self.v, c.motion[k.surface]);
        self.v = delta(self.v, mul(n, dot(rel, n)));
        k.n = n;
        self.support = Some(k);
    }
}
impl Scene<'_> {
    fn spawn(&self, x: Seed, t: u32, active: &mut Vec<Body>, r: &mut Report) -> Result<()> {
        if active.len() >= self.sim.max_live as usize {
            r.live_limited += 1;
            return Ok(());
        }
        let cfg = &self.sim.emitters[x.emitter];
        let depth = x.parent.map_or(0, |p| r.tracks[p].depth + 1);
        let id = r.tracks.len();
        ensure!(id < 65536, "物理实例超过 65536 颗，请减少频率或连锁次数");
        let life = (cfg.life >> depth).max(1);
        let mut b = Body {
            id,
            pos: x.position,
            v: x.velocity,
            radius: cfg.radius / (1u32 << depth) as f64,
            base: Default::default(),
            support: None,
            released: None,
            dead: false,
        };
        let mut track = Track {
            id,
            emitter: x.emitter,
            parent: x.parent,
            depth,
            birth: t,
            life,
            seed: x.seed,
            samples: vec![],
            events: vec![],
        };
        b.base.step(
            &cfg.physics,
            b.pos,
            physics::Step {
                t,
                age: 0,
                life,
                source: self.source(x.emitter, t),
                shared: &[],
            },
        );
        b.note(&mut track, t, 0., Event::Born);
        r.tracks.push(track);
        active.push(b);
        Ok(())
    }
    fn births(&self, t: u32, active: &mut Vec<Body>, r: &mut Report) -> Result<()> {
        for (i, cfg) in self.sim.emitters.iter().enumerate() {
            if t < cfg.start || cfg.end.is_some_and(|n| t >= n) {
                continue;
            }
            let layer = self.layers[i];
            let e = self.effect;
            let src = &e.emitters[layer];
            let mut launch = |k: usize, pos: Vec3, vel: Vec3| -> Result<()> {
                let seed = instances::member(instances::birth(cfg.seed, t), k);
                let mut rand = pattern::random(seed);
                let mut jitter = |half: Vec3| half.map(|v| (rand() * 2. - 1.) * v);
                self.spawn(
                    Seed {
                        emitter: i,
                        position: add(pos, jitter(cfg.half)),
                        velocity: add(vel, add(cfg.velocity, jitter(cfg.spread))),
                        seed,
                        parent: None,
                    },
                    t,
                    active,
                    r,
                )
            };
            if cfg.origin == Origin::Stream {
                for (k, (p, v)) in e.launches(src, t, 65536).into_iter().enumerate() {
                    launch(k, add(p, cfg.center), v)?;
                }
            } else if (t - cfg.start).is_multiple_of(cfg.interval) {
                let n = match cfg.origin {
                    Origin::All => src.geometry.samples.len(),
                    Origin::Array => src.geometry.samples.len() * src.placement.copies() as usize,
                    _ => 1,
                };
                for j in 0..n {
                    let p = cfg.anchor(e, layer, t, j);
                    let v = mul(
                        delta(p, cfg.anchor(e, layer, t.saturating_sub(1), j)),
                        cfg.inherit,
                    );
                    for k in 0..cfg.count as usize {
                        launch(j * cfg.count as usize + k, p, v)?
                    }
                }
            }
        }
        Ok(())
    }
}
pub(in crate::effect::contact) fn bake(
    e: &Effect,
    p: &Program,
    sim: &Simulation,
    legacy: &super::super::Report,
    rows: &mut [Vec<Dot>],
) -> Result<Report> {
    sim.validate(e, p)?;
    let scene = Scene {
        effect: e,
        p,
        sim,
        layers: sim
            .emitters
            .iter()
            .map(|c| idx(e, &c.source))
            .collect::<Result<_>>()?,
        test_cost: p
            .surfaces
            .iter()
            .map(|s| {
                if s.shape == Shape::Terrain {
                    s.boxes.iter().map(|b| b.parts().count()).sum()
                } else {
                    1
                }
            })
            .collect(),
        responses: sim
            .emitters
            .iter()
            .map(|c| p.surfaces.iter().map(|s| c.response(s)).collect())
            .collect(),
    };
    let mut active = Vec::<Body>::new();
    let mut report = Report::default();
    let mut samples = 0;
    let mut from: Vec<_> = p.surfaces.iter().map(|s| s.origin(e, 0)).collect();
    for t in 0..e.duration {
        let to: Vec<_> = p.surfaces.iter().map(|s| s.origin(e, t)).collect();
        let motion = to.iter().zip(&from).map(|(&a, &b)| delta(a, b)).collect();
        let moves = p
            .surfaces
            .iter()
            .map(|s| s.moving_frame().then(|| Motion::new(s, e, t)))
            .collect();
        let clock = Clock {
            t,
            from,
            motion,
            moves,
        };
        from = to;
        let initial_tests = report.tests;
        let mut children = vec![];
        for b in &mut active {
            let force = scene.advance(b, &clock, &mut report, &mut children)?;
            let track = &mut report.tracks[b.id];
            track.samples.push(Sample {
                tick: t,
                position: b.pos,
                velocity: b.v,
                force,
                sleeping: b.asleep(),
                visible: !b.dead,
            });
            if b.dead {
                b.note(track, t, 1., Event::Expire)
            }
        }
        let tests = report.tests - initial_tests;
        if tests > report.peak_tests {
            report.peak_tests = tests;
            report.peak_test_tick = t as usize;
        }
        samples += active.len();
        active.retain(|b| !b.dead);
        let n = active.len();
        scene.births(t, &mut active, &mut report)?;
        for seed in children {
            scene.spawn(seed, t, &mut active, &mut report)?
        }
        samples += active.len() - n;
        ensure!(
            samples <= 500_000,
            "物理采样超过 50 万，请减少寿命或发射密度"
        );
        for b in &active[n..] {
            report.tracks[b.id].samples.push(Sample {
                tick: t,
                position: b.pos,
                velocity: b.v,
                force: [0.; 3],
                sleeping: false,
                visible: true,
            });
        }
        report.peak_live = report.peak_live.max(active.len());
        for b in &mut active {
            ensure!(
                bounded(b.pos, -3e7, 3e7) && bounded(b.v, -6e7, 6e7),
                "物理模拟越界"
            );
            let track = &mut report.tracks[b.id];
            if t - track.birth + 1 >= track.life {
                b.note(track, t, 1., Event::Expire);
                b.dead = true
            }
        }
        active.retain(|b| !b.dead);
    }
    report.sleeping = report
        .tracks
        .iter()
        .filter(|t| t.events.iter().any(|x| x.event == Event::Sleep))
        .count();
    super::paint::render(&scene, legacy, &mut report, rows)?;
    report.limited =
        report.live_limited + report.depth_limited + report.step_limited + report.event_limited;
    report.dropped = report.interval_dropped + report.budget_dropped;
    Ok(report)
}
