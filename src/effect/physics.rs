//! A force volume samples the effect clock. A stage samples the released body's
//! own clock. Transport one center and one orientation, never the motif's sites.
use super::{
    LayerMap, Vec3,
    array::{cross, dot},
    kinematics::{angle, norm},
    valid_vec,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

fn plus(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn minus(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: Vec3, v: f64) -> Vec3 {
    a.map(|x| x * v)
}
fn mix(a: Vec3, b: Vec3, u: f64) -> Vec3 {
    plus(a, scale(minus(b, a), u))
}
fn unit(v: Vec3, fallback: Vec3) -> Vec3 {
    let l = dot(v, v).sqrt();
    if l < 1e-10 {
        fallback
    } else {
        scale(v, 1. / l)
    }
}
const UP: Vec3 = [0., 1., 0.];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Attract,
    Repel,
    Vortex,
    #[default]
    Wind,
    Turbulence,
    Guide,
    Resistance,
    Lift,
}
impl Kind {
    pub(super) fn direction(
        self,
        r: Vec3,
        axis: Vec3,
        radius: f64,
        t: u32,
        velocity: Vec3,
    ) -> Vec3 {
        match self {
            Self::Attract => unit(scale(r, -1.), [0.; 3]),
            Self::Repel => unit(r, [0.; 3]),
            Self::Vortex => unit(cross(axis, r), [0.; 3]),
            Self::Wind => axis,
            Self::Turbulence => {
                let time = f64::from(t) * 0.105;
                std::array::from_fn(|i| {
                    0.5 * (libm::sin(2.1 * r[(i + 1) % 3] + time + i as f64 * 2.)
                        + libm::cos(1.7 * r[(i + 2) % 3] - time))
                })
            }
            Self::Guide => unit(minus(axis, scale(r, 3. / radius)), axis),
            Self::Resistance => scale(velocity, -1.),
            Self::Lift => scale(axis, 1. - (norm(cross(r, axis)) / radius).min(1.).powi(2)),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Sphere,
    Box,
    Cylinder,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Space {
    #[default]
    World,
    Local,
    Socket,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub tick: u32,
    pub center: Vec3,
    pub axis: Vec3,
    pub radius: f64,
    pub strength: f64,
}
impl Default for Keyframe {
    fn default() -> Self {
        Self {
            tick: 0,
            center: [0.; 3],
            axis: [1., 0., 0.],
            radius: 3.,
            strength: 0.004,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Zone {
    pub enabled: bool,
    pub name: String,
    pub kind: Kind,
    pub shape: Shape,
    pub space: Space,
    pub falloff: f64,
    /// Half-height (and box half-depth), in radii.
    pub aspect: f64,
    pub keys: Vec<Keyframe>,
    pub guide: Vec<Vec3>,
}
impl Default for Zone {
    fn default() -> Self {
        Self {
            enabled: true,
            name: "微风".into(),
            kind: Kind::Wind,
            shape: Shape::Sphere,
            space: Space::World,
            falloff: 1.,
            aspect: 1.,
            keys: vec![Keyframe::default()],
            guide: vec![[0.; 3], [1., 1., 0.]],
        }
    }
}
impl Zone {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.name.chars().count() <= 48
                && (0.0..=8.).contains(&self.falloff)
                && (0.05..=16.).contains(&self.aspect)
                && (1..=128).contains(&self.keys.len())
                && self.keys.windows(2).all(|k| k[0].tick < k[1].tick)
                && self.keys.iter().all(|k| k.tick < 72000
                    && valid_vec(k.center)
                    && valid_vec(k.axis)
                    && norm(k.axis) > 1e-8
                    && (0.01..=1024.).contains(&k.radius)
                    && k.strength.abs() <= 1.)
                && (2..=32).contains(&self.guide.len())
                && self.guide.iter().copied().all(valid_vec)
                && self
                    .guide
                    .windows(2)
                    .all(|p| norm(minus(p[1], p[0])) > 1e-6),
            "力场关键帧、方向、半径或引导线无效"
        );
        Ok(())
    }
    pub fn at(&self, t: u32) -> Keyframe {
        let i = self.keys.partition_point(|k| k.tick <= t);
        let a = self.keys[i.saturating_sub(1)];
        if i == 0 || i == self.keys.len() || a.tick == t {
            return Keyframe { tick: t, ..a };
        }
        let b = self.keys[i];
        let u = (t - a.tick) as f64 / (b.tick - a.tick) as f64;
        let axis = mix(a.axis, b.axis, u);
        Keyframe {
            tick: t,
            center: mix(a.center, b.center, u),
            axis: if norm(axis) < 1e-8 { a.axis } else { axis },
            radius: a.radius + (b.radius - a.radius) * u,
            strength: a.strength + (b.strength - a.strength) * u,
        }
    }
    pub fn insert(&mut self, k: Keyframe) {
        match self.keys.binary_search_by_key(&k.tick, |q| q.tick) {
            Ok(i) => self.keys[i] = k,
            Err(i) if self.keys.len() < 128 => self.keys.insert(i, k),
            _ => {}
        }
    }
    pub fn force(&self, k: Keyframe, p: Vec3, velocity: Vec3) -> Vec3 {
        if !self.enabled || k.strength == 0. {
            return [0.; 3];
        }
        let mut r = minus(p, k.center);
        let mut axis = unit(k.axis, UP);
        if self.kind == Kind::Guide {
            let local = r;
            let mut best = f64::INFINITY;
            for pair in self.guide.windows(2) {
                let v = minus(pair[1], pair[0]);
                let a = minus(local, pair[0]);
                let q = minus(a, scale(v, (dot(a, v) / dot(v, v)).clamp(0., 1.)));
                if dot(q, q) < best {
                    best = dot(q, q);
                    r = q;
                    axis = unit(v, UP);
                }
            }
        }
        let [x, y, z] = r.map(f64::abs);
        let d = match self.shape {
            Shape::Sphere => norm(r),
            Shape::Box => x.max(y.max(z) / self.aspect),
            Shape::Cylinder => libm::sqrt(x * x + z * z).max(y / self.aspect),
        };
        if d >= k.radius {
            return [0.; 3];
        }
        let power = k.strength * libm::pow(1. - d / k.radius, self.falloff);
        scale(
            self.kind.direction(r, axis, k.radius, k.tick, velocity),
            if self.kind == Kind::Resistance {
                power.clamp(0., 1.)
            } else {
                power
            },
        )
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    #[default]
    Drag,
    Gravity,
    Accelerate,
    Float,
    Spin,
    Influence,
    Size,
    Light,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stage {
    pub enabled: bool,
    pub op: Op,
    pub start: u32,
    pub end: u32,
    pub axis: Vec3,
    pub curve: Vec3,
}
impl Default for Stage {
    fn default() -> Self {
        Self {
            enabled: true,
            op: Op::Drag,
            start: 0,
            end: 100,
            axis: UP,
            curve: [0.01, 0.06, 0.02],
        }
    }
}
impl Stage {
    pub fn value(&self, u: f64) -> Option<f64> {
        if !self.enabled || u < self.start as f64 || u > self.end as f64 {
            return None;
        }
        let x = 2. * (u - self.start as f64) / (self.end - self.start).max(1) as f64;
        let i = usize::from(x > 1.);
        Some(self.curve[i] + (self.curve[i + 1] - self.curve[i]) * (x - i as f64))
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Program {
    pub zones: Vec<Zone>,
    pub links: Vec<usize>,
    pub stages: Vec<Stage>,
    pub max_speed: f64,
    pub align: bool,
    pub adaptive: bool,
    pub spacing: f64,
    pub heading: f64,
}
impl Program {
    pub(super) fn appearance(&self, op: Op, age: u32, life: u32) -> f64 {
        self.stages
            .iter()
            .filter(|a| a.op == op)
            .filter_map(|a| a.value(100. * age as f64 / life.saturating_sub(1).max(1) as f64))
            .product::<f64>()
            .min(8.)
    }
    pub fn validate(&self, shared: usize) -> Result<()> {
        ensure!(
            self.links.len() + self.zones.len() <= 16
                && self.heading.abs() <= 360.
                && self.stages.len() <= 24
                && (0.0..=32.).contains(&self.max_speed)
                && (0.0..=8.).contains(&self.spacing)
                && self
                    .links
                    .iter()
                    .enumerate()
                    .all(|(i, j)| *j < shared && !self.links[..i].contains(j)),
            "力场引用重复、缺失或动力学参数越界"
        );
        for z in &self.zones {
            z.validate()?
        }
        for a in &self.stages {
            ensure!(
                a.start < a.end
                    && a.end <= 100
                    && valid_vec(a.axis)
                    && a.curve.iter().all(|v| match a.op {
                        Op::Drag => (0.0..=1.).contains(v),
                        Op::Size | Op::Light | Op::Influence => (0.0..=4.).contains(v),
                        Op::Spin => v.abs() <= 360.,
                        _ => v.abs() <= 4.,
                    }),
                "行为需要递增的寿命区间和有效的曲线"
            );
        }
        Ok(())
    }
    pub fn cost(&self, shared: &[Zone]) -> usize {
        1 + self.stages.len()
            + self
                .zones
                .iter()
                .chain(self.links.iter().filter_map(|&i| shared.get(i)))
                .map(|z| {
                    if z.kind == Kind::Guide {
                        z.guide.len()
                    } else {
                        1
                    }
                })
                .sum::<usize>()
    }
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Reading {
    pub velocity: Vec3,
    pub force: Vec3,
    pub contacts: u16,
    pub turn: f64,
    pub capped: bool,
}
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub center: Vec3,
    pub basis: LayerMap,
}
impl Frame {
    pub(super) fn at(center: Vec3) -> Self {
        Self {
            center,
            basis: LayerMap::identity(),
        }
    }
}
pub(super) struct Step<'a> {
    pub source: Frame,
    pub t: u32,
    pub age: u32,
    pub life: u32,
    pub shared: &'a [Zone],
}
/// Keep baseline and correction separate. Adding a zero-weight field cannot
/// change an authored path, even when it accelerates, rotates, or follows a spline.
#[derive(Default)]
pub(super) struct Solver {
    launch: Option<Frame>,
    last: Vec3,
    pub center: Vec3,
    pub reading: Reading,
    correction: Vec3,
    pub spin: Vec3,
    pub size: f64,
    pub light: f64,
    prior: Option<Frame>,
    side: Option<Vec3>,
}
impl Solver {
    /// Rebase on the collision-corrected state and use the same zone/stage
    /// integration as pattern motions. Keep the original launch and socket frames.
    pub(super) fn particle(
        &mut self,
        program: &Program,
        position: Vec3,
        velocity: Vec3,
        step: Step<'_>,
    ) -> Vec3 {
        self.center = position;
        self.last = position;
        self.correction = [0.; 3];
        self.step(program, plus(position, velocity), step);
        plus(velocity, self.correction)
    }

    pub(super) fn step(&mut self, program: &Program, base: Vec3, step: Step<'_>) {
        let Step {
            t,
            age,
            life,
            source,
            shared,
        } = step;
        let launch = *self.launch.get_or_insert(Frame {
            center: base,
            ..source
        });
        let prev = self.prior.replace(source).unwrap_or(source);
        let prev_base = self.last;
        let delta = minus(base, self.last);
        self.last = base;
        let pct = |i: u32| 100. * i as f64 / life.saturating_sub(1).max(1) as f64;
        let mut drag = 1.;
        let mut influence = 1.;
        let mut a = [0.; 3];
        self.size = 1.;
        self.light = 1.;
        for stage in &program.stages {
            let visible = matches!(stage.op, Op::Size | Op::Light);
            let Some(v) = stage.value(pct(if visible { age } else { age.saturating_sub(1) }))
            else {
                continue;
            };
            match stage.op {
                Op::Drag => drag *= 1. - v,
                Op::Gravity => a[1] -= v,
                Op::Accelerate => a = plus(a, scale(unit(stage.axis, UP), v)),
                Op::Float => {
                    a = plus(
                        a,
                        scale(unit(stage.axis, UP), v * libm::sin(age as f64 * 0.29)),
                    )
                }
                Op::Spin if age > 0 => self.spin = plus(self.spin, scale(unit(stage.axis, UP), v)),
                Op::Spin => (),
                Op::Size => self.size *= v,
                Op::Light => self.light *= v,
                Op::Influence => influence *= v,
            }
        }
        self.size = self.size.min(8.);
        self.light = self.light.min(8.);
        influence = influence.min(8.);
        if age == 0 {
            self.center = base;
            return;
        }
        let velocity = plus(delta, self.correction);
        let mut contacts = 0;
        for (i, z) in program
            .zones
            .iter()
            .chain(program.links.iter().map(|&i| &shared[i]))
            .enumerate()
        {
            if !z.enabled {
                continue;
            }
            let k = z.at(t - 1);
            let frame = match z.space {
                Space::World => Frame::at([0.; 3]),
                Space::Local => launch,
                Space::Socket => prev,
            };
            let Some(p) = frame.basis.local_vector(minus(self.center, frame.center)) else {
                continue;
            };
            let q = z.force(k, p, frame.basis.local_vector(velocity).unwrap_or_default());
            if q != [0.; 3] && influence != 0. {
                contacts |= 1 << i;
                a = plus(a, scale(frame.basis.vector(q), influence));
            }
        }
        let mut motion = scale(plus(velocity, scale(a, 0.5)), drag);
        let mut end_velocity = scale(plus(velocity, a), drag);
        let limit = program.max_speed;
        let capped = limit > 0. && norm(motion) > limit;
        if capped {
            motion = scale(unit(motion, UP), limit)
        }
        if limit > 0. && norm(end_velocity) > limit {
            end_velocity = scale(unit(end_velocity, UP), limit)
        }
        self.correction = minus(end_velocity, delta);
        self.center = if motion == delta && self.center == prev_base {
            base
        } else {
            plus(self.center, motion)
        };
        self.reading = Reading {
            velocity: motion,
            force: a,
            contacts,
            turn: angle(self.reading.velocity, motion),
            capped,
        };
    }
    pub(super) fn oriented(&mut self, axes: LayerMap, align: bool) -> LayerMap {
        let mut basis = axes;
        if align && norm(self.reading.velocity) > 1e-8 {
            let y = unit(self.reading.velocity, UP);
            let old = self.side.unwrap_or_else(|| axes.vector([1., 0., 0.]));
            let x = unit(
                minus(old, scale(y, dot(old, y))),
                unit(
                    cross(y, if y[2].abs() < 0.9 { [0., 0., 1.] } else { UP }),
                    [1., 0., 0.],
                ),
            );
            self.side = Some(x);
            let z = cross(x, y);
            let mut cols = [[1., 0., 0.], UP, [0., 0., 1.]].map(|v| axes.vector(v));
            let sign = dot(cross(cols[0], cols[1]), cols[2]).signum();
            for (c, v) in cols.iter_mut().zip([x, y, scale(z, sign)]) {
                *c = scale(v, norm(*c))
            }
            basis = LayerMap::basis(cols)
        }
        basis
            .compose(LayerMap::rotation(self.spin))
            .resized(self.size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn step(t: u32, age: u32, source: f64) -> Step<'static> {
        Step {
            t,
            age,
            life: 5,
            source: Frame::at([source, 0., 0.]),
            shared: &[],
        }
    }
    #[test]
    fn wind58_field_and_lifetime_have_distinct_clocks() {
        let mut z = Zone {
            falloff: 0.,
            ..Default::default()
        };
        z.insert(Keyframe {
            strength: 0.,
            ..Default::default()
        });
        z.insert(Keyframe {
            tick: 10,
            strength: 0.5,
            ..Default::default()
        });
        let p = Program {
            zones: vec![z],
            stages: vec![Stage {
                op: Op::Light,
                curve: [0., 1., 0.],
                ..Default::default()
            }],
            ..Default::default()
        };
        for start in [1, 5, 10] {
            let mut s = Solver::default();
            for age in 0..5 {
                s.step(&p, [0.; 3], step(start + age, age, 0.));
                if age == 1 {
                    assert!((s.center[0] - 0.025 * start as f64).abs() < 1e-9);
                }
                assert_eq!(s.light, [0., 0.5, 1., 0.5, 0.][age as usize]);
            }
        }
    }
    #[test]
    fn wind58_local_freezes_socket_moves_and_world_stays_put() {
        for (space, masks) in [
            (Space::World, [0, 0]),
            (Space::Socket, [1, 0]),
            (Space::Local, [1, 1]),
        ] {
            let p = Program {
                zones: vec![Zone {
                    space,
                    ..Default::default()
                }],
                ..Default::default()
            };
            let mut s = Solver::default();
            for age in 0..3 {
                s.step(&p, [20., 0., 0.], step(age, age, 20. + 10. * age as f64));
                if age > 0 {
                    assert_eq!(s.reading.contacts, masks[age as usize - 1]);
                }
            }
        }
    }
    #[test]
    fn wind58_all_forces_have_bounded_support_and_guide_uses_nearest_segment() {
        for kind in [
            Kind::Attract,
            Kind::Repel,
            Kind::Wind,
            Kind::Resistance,
            Kind::Vortex,
            Kind::Lift,
            Kind::Turbulence,
            Kind::Guide,
        ] {
            for shape in [Shape::Box, Shape::Sphere, Shape::Cylinder] {
                let z = Zone {
                    kind,
                    shape,
                    guide: vec![[0.; 3], [0., 15., 0.], [4., 15., 0.]],
                    ..Default::default()
                };
                let k = z.at(9);
                assert!(norm(z.force(k, [0., 0., 1.], UP)) > 0.);
                assert_eq!(z.force(k, [0., 3., 40.], UP), [0.; 3]);
                if kind == Kind::Guide {
                    assert_eq!(z.force(k, [1., 15., 0.], UP), [k.strength, 0., 0.]);
                }
            }
        }
    }
    #[test]
    fn wind58_zero_influence_preserves_authored_motion_and_cap_bounds_curves() {
        let mut p = Program {
            zones: vec![Zone::default()],
            stages: vec![Stage {
                op: Op::Influence,
                curve: [0.; 3],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut s = Solver::default();
        for age in 0..5 {
            let x = [f64::from(age).sin(), 0., 1.];
            s.step(&p, x, step(age, age, 0.));
            assert_eq!(s.center, x);
            assert_eq!(s.reading.contacts, 0);
        }
        p.max_speed = 0.125;
        s.step(&p, [5.; 3], step(5, 5, 0.));
        assert!(s.reading.capped);
        assert!((norm(s.reading.velocity) - 0.125).abs() < 1e-10);
    }
}
