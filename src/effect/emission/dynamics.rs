//! Effect time drives shared force volumes. Particle age drives its own appearance
//! and motion. Samples live in instance space, including the path at birth.
use super::*;
use crate::effect::{valid_id, valid_vec};
use std::{collections::HashSet, sync::OnceLock};

use crate::effect::physics::{self, Kind, Solver, Step};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::effect) struct Field {
    pub(super) id: String,
    #[serde(rename = "label")]
    _label: Option<String>,
    pub(super) enabled: bool,
    kind: Kind,
    center: Curve<Vec3>,
    radius: Curve,
    strength: Curve,
    axis: Vec3,
    falloff: f64,
    #[serde(default)]
    points: Vec<Vec3>,
}
pub(in crate::effect) fn validate_fields(fields: &[Field], duration: u32) -> Result<()> {
    ensure!(fields.len() <= 32, "最多 32 个力场");
    let mut ids = HashSet::new();
    for f in fields {
        ensure!(valid_id(&f.id) && ids.insert(&f.id), "力场 ID 无效或重复");
        ensure!(
            !matches!(f.kind, Kind::Resistance | Kind::Lift),
            "请在动力学力场中使用阻力和上升气流"
        );
        f.center.validate(duration, "field.center", valid_vec)?;
        f.radius
            .validate(duration, "field.radius", |x| (0.01..=1e6).contains(&x))?;
        f.strength
            .validate(duration, "field.strength", |x| (-10.0..=10.).contains(&x))?;
        ensure!(
            valid_vec(f.axis) && dot(f.axis, f.axis) > 1e-12 && (0.0..=4.).contains(&f.falloff),
            "力场方向不能为零，衰减指数应在 0 至 4 之间"
        );
        if f.kind == Kind::Guide || !f.points.is_empty() {
            ensure!(
                (2..=32).contains(&f.points.len())
                    && f.points.iter().copied().all(valid_vec)
                    && f.points.windows(2).all(|w| {
                        let v = minus(w[0], w[1]);
                        dot(v, v) > 1e-12
                    }),
                "引导线需 2 至 32 个有效顶点，连续顶点不能重合"
            );
        }
    }
    Ok(())
}

impl Field {
    // Return displacement from the closest point on the guide and the local tangent.
    fn nearest(&self, p: Vec3) -> (Vec3, Vec3) {
        let mut best = f64::INFINITY;
        let mut result = (p, [0.; 3]);
        for pair in self.points.windows(2) {
            let segment = minus(pair[1], pair[0]);
            let d = minus(p, pair[0]);
            let u = (dot(d, segment) / dot(segment, segment)).clamp(0., 1.);
            let r = minus(d, scale(segment, u));
            let distance = dot(r, r);
            if distance < best {
                best = distance;
                result = (r, unit(segment, [0.; 3]));
            }
        }
        result
    }
    pub(super) fn acceleration(&self, p: Vec3, t: u32) -> Vec3 {
        let power = self.strength.at(t);
        if power == 0. {
            return [0.; 3];
        }
        let r = minus(p, self.center.at(t));
        let (r, axis) = if self.kind == Kind::Guide {
            self.nearest(r)
        } else {
            (r, unit(self.axis, [0., 1., 0.]))
        };
        let radius = self.radius.at(t);
        let d = dot(r, r).sqrt();
        if d >= radius {
            return [0.; 3];
        }
        let dir = self.kind.direction(r, axis, radius, t, [0.; 3]);
        let falloff = if self.falloff == 1. {
            1. - d / radius
        } else {
            libm::pow(1. - d / radius, self.falloff)
        };
        scale(dir, power * falloff)
    }
}
impl Effect {
    /// Used by viewport vector glyphs and numerical regression tests.
    pub fn field_force(&self, id: &str, t: u32, p: Vec3) -> Option<Vec3> {
        let f = self
            .fields
            .iter()
            .find(|f| f.id == id && t < self.duration)?;
        Some(if f.enabled {
            f.acceleration(p, t)
        } else {
            [0.; 3]
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Life {
    enabled: bool,
    shorten: f64,
    size_variation: f64,
    pub(super) color: Curve<Vec3>,
    pub(super) size: Curve,
    speed: Curve,
    gravity: Curve,
    drag: Curve,
    spin_deg: Curve,
}
impl Life {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            (0.0..=1.).contains(&self.shorten) && (0.0..=1.).contains(&self.size_variation),
            "随机寿命和大小浮动应在 0 至 1 之间"
        );
        self.color.validate(101, "life.color", |v| {
            v.iter().all(|x| (0.0..=1.).contains(x))
        })?;
        self.size
            .validate(101, "life.size", |v| (0.01..=4.).contains(&v))?;
        self.speed
            .validate(101, "life.speed", |v| (0.0..=10.).contains(&v))?;
        self.gravity
            .validate(101, "life.gravity", |v| (-10.0..=10.).contains(&v))?;
        self.drag
            .validate(101, "life.drag", |v| (0.0..=1.).contains(&v))?;
        self.spin_deg
            .validate(101, "life.spin_deg", |v| (-360.0..=360.).contains(&v))
    }
}
impl Emission {
    pub(in crate::effect) fn validate_fields(&self, fields: &[Field]) -> Result<()> {
        let mut seen = HashSet::new();
        for id in &self.fields {
            ensure!(
                fields.iter().any(|f| f.id == *id) && seen.insert(id),
                "未知或重复的力场 {id}"
            );
        }
        Ok(())
    }
    pub(super) fn life(&self) -> Option<&Life> {
        self.life.as_ref().filter(|l| l.enabled)
    }
}
pub(super) struct Dynamic {
    fields: Vec<usize>,
    // Sorted by birth then launch index, just like exported sites. Building
    // a load chart requires only these scales, never simulated positions.
    pub scales: Vec<Vec<f64>>,
    pub(super) batches: Vec<OnceLock<Vec<Trace>>>,
    pub(super) report: OnceLock<formation::Report>,
}
pub(super) struct Trace {
    pub(super) shot: Shot,
    pub(super) path: Vec<Vec3>,
    pub(super) slot: Option<Box<formation::Slot>>,
}
#[derive(Clone, Copy)]
pub(super) struct Traits {
    pub ticks: u32,
    pub(super) variation: f64,
    pub(super) seed: u64,
}
impl Traits {
    pub(super) fn percent(self, age: u32) -> f64 {
        100. * f64::from(age) / f64::from(self.ticks.saturating_sub(1).max(1))
    }
}
impl Stream {
    pub(super) fn traits(&self, t: u32, k: usize) -> Traits {
        let mut ticks = self.settings.trail_ticks;
        let mut variation = 1.;
        if let Some(l) = self.settings.life() {
            let mut random = pattern::random(self.shot_seed(t, k) ^ 0x5cec4a3509bdf883);
            ticks -= (random() * (1. + (l.shorten * f64::from(ticks - 1)).round())) as u32;
            variation += (2. * random() - 1.) * l.size_variation;
        }
        Traits {
            ticks,
            variation,
            seed: self.shot_seed(t, k),
        }
    }
}
impl EmitterIR {
    pub(in crate::effect) fn prepare_dynamics(
        &mut self,
        fields: &[Field],
        duration: u32,
        remaining: &mut usize,
    ) -> Result<()> {
        let Some(s) = self.stream.as_mut() else {
            return Ok(());
        };
        if s.settings.surface.is_some() && s.plan.is_none() {
            return Ok(());
        }
        let l = s.settings.life();
        let fields: Vec<_> = fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.enabled && s.settings.fields.contains(&f.id))
            .map(|(i, _)| i)
            .collect();
        if s.settings.mode == Mode::Native
            || (fields.is_empty()
                && s.settings.physics.is_none()
                && l.is_none()
                && s.plan.is_none()
                && s.settings.behaviors.is_empty()
                && !s.settings.events.as_ref().is_some_and(events::Book::active))
        {
            return Ok(());
        }
        let mut scales = vec![vec![]; duration as usize];
        for t in 0..duration {
            for k in 0..s.amount(t) {
                let a = s.traits(t, k);
                let len = a.ticks.min(duration - t);
                ensure!(
                    *remaining >= len as usize,
                    "动态轨迹超过一百万点，请降低发射量或缩短寿命"
                );
                *remaining -= len as usize;
                if let Some(p) = &s.settings.physics {
                    *remaining = remaining
                        .checked_sub((len as usize * p.cost(&[])).div_ceil(16))
                        .ok_or_else(|| anyhow::anyhow!("粒子动力学计算超限"))?;
                }
                for age in 0..len {
                    let at = t + age;
                    let size = l.map_or_else(
                        || self.appearance.scale.at(at),
                        |l| (l.size.sample(a.percent(age)) * a.variation).clamp(0.01, 4.),
                    );
                    let mut size = behavior::size(&s.settings.behaviors, age, a, size);
                    if let Some(p) = &s.settings.physics {
                        size =
                            (size * p.appearance(physics::Op::Size, age, a.ticks)).clamp(0.01, 4.);
                    }
                    scales[at as usize].push(size);
                }
            }
        }
        s.dynamic = Some(Dynamic {
            fields,
            scales,
            report: Default::default(),
            batches: (0..duration).map(|_| OnceLock::new()).collect(),
        });
        Ok(())
    }
}

impl Effect {
    /// Integrate each cohort once on demand. Seeking backwards reuses exactly the
    /// same samples. The cache is discarded with its immutable compiled effect.
    pub(super) fn trace(&self, s: &Stream, shot: &Shot, t: u32) -> Vec<Vec3> {
        let len = shot.traits.ticks.min(self.duration - t);
        let Some(cache) = &s.dynamic else {
            return (0..len).map(|age| shot.trail(&s.settings, age)).collect();
        };
        let mut path = Vec::with_capacity(len as usize);
        let mut pos = shot.origin;
        let mut baseline = pos;
        let mut motion = behavior::Motion::new(t);
        let mut velocity = shot.velocity;
        let mut force_velocity = [0.; 3];
        let mut force_offset = [0.; 3];
        let mut relative = minus(shot.origin, shot.center);
        let mut solver = Solver::default();
        for age in 0..len {
            if let Some(p) = &s.settings.physics {
                solver.step(
                    p,
                    pos,
                    Step {
                        source: physics::Frame::at(shot.origin),
                        t: t + age,
                        age,
                        life: shot.traits.ticks,
                        shared: &[],
                    },
                );
                path.push(solver.center)
            } else {
                path.push(pos);
            }
            if age + 1 == len {
                break;
            }
            let mut accel = [0.; 3];
            for &i in &cache.fields {
                accel = plus(accel, self.fields[i].acceleration(pos, t + age));
            }
            let previous = pos;
            if let Some(l) = s.settings.life() {
                let a = shot.traits.percent(age);
                let spin = l.spin_deg.sample(a).to_radians();
                let gravity = [0., -l.gravity.sample(a), 0.];
                // Size and velocity multiplier are age curves. Acceleration has its
                // own velocity so a zero launch speed still responds to fields.
                relative = plus(relative, scale(velocity, l.speed.sample(a)));
                if spin != 0. {
                    relative = rotate(relative, shot.axis, spin);
                    velocity = rotate(velocity, shot.axis, spin);
                }
                let keep = 1. - l.drag.sample(a);
                velocity = scale(velocity, keep);
                accel = plus(accel, gravity);
                force_offset = plus(force_offset, plus(force_velocity, scale(accel, 0.5)));
                force_velocity = scale(plus(force_velocity, accel), keep);
                pos = plus(shot.center, plus(relative, force_offset));
            } else {
                // Preserve the 0.9 analytic solution when the net force is zero.
                force_offset = plus(force_offset, plus(force_velocity, scale(accel, 0.5)));
                force_velocity = scale(plus(force_velocity, accel), 1. - s.settings.drag);
                pos = plus(shot.trail(&s.settings, age + 1), force_offset);
            }
            if !s.settings.behaviors.is_empty() {
                let next = pos;
                pos = motion.step(
                    &s.settings.behaviors,
                    shot,
                    age,
                    previous,
                    minus(next, baseline),
                );
                baseline = next;
            }
        }
        path
    }
    pub(super) fn cached_traces<'a>(
        &self,
        e: &EmitterIR,
        s: &'a Stream,
        birth: u32,
    ) -> Option<&'a [Trace]> {
        let batch = s.dynamic.as_ref()?.batches.get(birth as usize)?;
        Some(batch.get_or_init(|| {
            let mut out = Vec::with_capacity(s.amount(birth));
            self.shots(e, s, birth, usize::MAX, |shot| {
                out.push(Trace {
                    slot: None,
                    path: self.trace(s, &shot, birth),
                    shot,
                })
            });
            out
        }))
    }
    pub(super) fn simulated<'a>(
        &'a self,
        e: &'a EmitterIR,
        s: &Stream,
        t: u32,
        sites: &mut Vec<Site<'a>>,
    ) {
        let cache = s.dynamic.as_ref().unwrap();
        let (native, _) = s.counts(t);
        let offset = self.offset(t);
        let dust = e.output_at(t, false);
        let rod = e.output_at(t, true);
        let mut sizes = cache.scales[t as usize].iter();
        for birth in s.first(t)..=t {
            if s.amount(birth) == 0 {
                continue;
            }
            let traces = self.cached_traces(e, s, birth).unwrap();
            let age = t - birth;
            for (ordinal, tr) in traces.iter().enumerate() {
                let shot = &tr.shot;
                if native > 0 && age == 0 {
                    sites.push(Site {
                        emitter: &e.id,
                        index: shot.index,
                        position: minus(shot.origin, offset),
                        dust: ParticleIR {
                            delta: shot.velocity,
                            ..rod
                        },
                    });
                }
                let Some(&pos) = tr.path.get(age as usize) else {
                    continue;
                };
                let held = e.relay.live(t, birth, ordinal);
                let color = s.settings.life().map_or_else(
                    || shot.color.unwrap_or(dust.color),
                    |l| l.color.sample(shot.traits.percent(age)),
                );
                sites.push(Site {
                    emitter: &e.id,
                    index: shot.index
                        | if held.is_some_and(|p| p.protected) {
                            crate::effect::PROTECTED_INDEX
                        } else {
                            0
                        },
                    position: minus(pos, offset),
                    dust: ParticleIR {
                        color: held.and_then(|p| p.color).unwrap_or_else(|| {
                            let c = behavior::color(&s.settings.behaviors, age, shot.traits, color);
                            if let Some(p) = &s.settings.physics {
                                let k = p.appearance(physics::Op::Light, age, shot.traits.ticks);
                                c.map(|x| (x * k).clamp(0., 1.))
                            } else {
                                c
                            }
                        }),
                        scale: *sizes.next().unwrap(),
                        ..dust
                    },
                });
            }
        }
        debug_assert!(sizes.next().is_none());
    }
}
