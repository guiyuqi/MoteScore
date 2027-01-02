//! An optional second stream on a layer. It samples the same transformed motif
//! at launch, so the already emitted trail stays behind when the source moves.
mod behavior;
pub mod events;
pub mod formation;
mod inspection;
mod rhythm;
pub use rhythm::{Arrival, GuideMotion, GuideSummary};
mod tempo;
pub use inspection::ParticleTrace;
pub(crate) fn check_behavior(items: &serde_json::Value) -> Result<()> {
    behavior::check_asset(items)
}
mod brush;
mod dynamics;
mod release;
use super::{
    Curve, Effect, EmitterIR, LayerMap, ParticleIR, Schedule, Site, Vec3,
    array::{cross, dot},
    pattern,
};
use anyhow::{Result, ensure};
pub(super) use dynamics::{Field, validate_fields};
pub(super) use release::plan_surfaces;
use serde::Deserialize;
use std::f64::consts::TAU;

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Native,
    Trail,
    Hybrid,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Timing {
    Follow,
    Once,
    Stream,
    Pulse,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Axis,
    Outward,
    Inward,
    Tangent,
    Normal,
    Stroke,
    Edge,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Region {
    Point,
    Box,
    Ellipsoid,
    Cone,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Emission {
    physics: Option<super::physics::Program>,
    enabled: bool,
    draw_source: bool,
    mode: Mode,
    timing: Timing,
    delay: u32,
    interval: u32,
    period: u32,
    width: u32,
    direction: Direction,
    axis: Vec3,
    region: Region,
    extent: Vec3,
    rate: Curve,
    speed: Curve,
    cone_deg: Curve,
    variation: f64,
    seed: u32,
    reroll: bool,
    trail_ticks: u32,
    gravity: f64,
    drag: f64,
    spin_deg: f64,
    surface: Option<release::Source>,
    #[serde(default)]
    behaviors: Vec<behavior::Behavior>,
    behavior_link: Option<behavior::Link>,
    life: Option<dynamics::Life>,
    events: Option<events::Book>,
    #[serde(default)]
    fields: Vec<String>,
}
fn plus(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn minus(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: Vec3, k: f64) -> Vec3 {
    a.map(|v| v * k)
}
fn unit(a: Vec3, fallback: Vec3) -> Vec3 {
    let len = dot(a, a).sqrt();
    if len < 1e-10 {
        fallback
    } else {
        scale(a, 1. / len)
    }
}
fn basis(axis: Vec3) -> (Vec3, Vec3) {
    let reference = if axis[1].abs() < 0.95 {
        [0., 1., 0.]
    } else {
        [1., 0., 0.]
    };
    let x = unit(cross(reference, axis), [0., 0., 1.]);
    (x, cross(axis, x))
}
fn azimuth(axis: Vec3, angle: f64) -> Vec3 {
    let (x, y) = basis(axis);
    let (sin, cos) = libm::sincos(angle);
    plus(scale(x, cos), scale(y, sin))
}
fn rotate(v: Vec3, axis: Vec3, angle: f64) -> Vec3 {
    let (sin, cos) = libm::sincos(angle);
    plus(
        plus(scale(v, cos), scale(cross(axis, v), sin)),
        scale(axis, dot(axis, v) * (1. - cos)),
    )
}

impl Emission {
    fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            self.delay < 72000
                && (1..=72000).contains(&self.interval)
                && (1..=72000).contains(&self.period)
                && (1..=self.period).contains(&self.width),
            "发射间隔和周期需为正，脉冲宽度不能大于周期"
        );
        ensure!(
            super::valid_vec(self.axis) && dot(self.axis, self.axis) > 1e-12,
            "发射方向不能为零"
        );
        ensure!(
            self.extent.iter().all(|v| (0.0..=1e6).contains(v)),
            "发射区域的半尺寸需在 0 至 1000000 之间"
        );
        ensure!(
            (0.0..=1.).contains(&self.variation)
                && (1..=80).contains(&self.trail_ticks)
                && (-10.0..=10.).contains(&self.gravity)
                && (0.0..=1.).contains(&self.drag)
                && (-360.0..=360.).contains(&self.spin_deg),
            "发射器运动参数超出范围"
        );
        if let Some(p) = &self.physics {
            p.validate(0)?;
            ensure!(self.mode != Mode::Native, "动力学需要轨迹或混合发射");
        }
        if let Some(b) = &self.events {
            b.validate()?;
            ensure!(
                !b.active() || self.mode != Mode::Native,
                "粒子事件需要轨迹或混合发射"
            );
        }
        behavior::validate(&self.behaviors)?;
        if let Some(link) = &self.behavior_link {
            ensure!(
                crate::project::safe_id(&link.id) && !link.base.is_empty(),
                "行为引用无效"
            );
            behavior::validate(&link.base)?;
        }
        if let Some(l) = &self.life {
            l.validate()?;
        }
        self.rate
            .validate(duration, "emission.rate", |v| (0.0..=16384.).contains(&v))?;
        self.speed
            .validate(duration, "emission.speed", |v| (0.0..=100.).contains(&v))?;
        self.cone_deg
            .validate(duration, "emission.cone_deg", |v| (0.0..=180.).contains(&v))?;
        Ok(())
    }
    fn hits(&self, schedule: &Schedule, t: u32) -> bool {
        let (start, end) = match *schedule {
            Schedule::Once { at_tick } => (at_tick, at_tick + 1),
            Schedule::Repeating {
                start_tick,
                end_tick,
                ..
            } => (start_tick, end_tick),
        };
        let Some(age) = t.checked_sub(start + self.delay) else {
            return false;
        };
        t < end
            && match self.timing {
                Timing::Follow => schedule.hits(t),
                Timing::Once => age == 0,
                Timing::Stream => age.is_multiple_of(self.interval),
                Timing::Pulse => {
                    let phase = age % self.period;
                    phase < self.width && phase.is_multiple_of(self.interval)
                }
            }
    }
    fn jitter(&self, axis: Vec3, random: &mut impl FnMut() -> f64) -> Vec3 {
        let [a, b, c] = std::array::from_fn(|_| random());
        let u = match self.region {
            Region::Point => return [0.; 3],
            Region::Box => [2. * a - 1., 2. * b - 1., 2. * c - 1.],
            Region::Ellipsoid => {
                let y = a * 2. - 1.;
                let r = libm::cbrt(b);
                let (s, c) = libm::sincos(TAU * c);
                let h = r * (1. - y * y).sqrt();
                [h * c, y * r, h * s]
            }
            Region::Cone => {
                let h = libm::cbrt(a);
                let (s, c) = libm::sincos(TAU * c);
                let r = h * b.sqrt();
                let (x, z) = basis(axis);
                return plus(
                    scale(axis, h * self.extent[1]),
                    plus(
                        scale(x, r * c * self.extent[0]),
                        scale(z, r * s * self.extent[2]),
                    ),
                );
            }
        };
        std::array::from_fn(|i| self.extent[i] * u[i])
    }
}
pub(super) struct Stream {
    settings: Emission,
    seed: u64,
    // Prefix sums let the load chart count overlapping trails in constant time.
    prefix: Vec<u32>,
    dynamic: Option<dynamics::Dynamic>,
    plan: Option<release::Plan>,
}
impl EmitterIR {
    pub(super) fn setup(&mut self, settings: Emission, seed: u64, duration: u32) -> Result<()> {
        settings.validate(duration)?;
        ensure!(
            self.parent_surface.is_none() || (settings.surface.is_some() && !settings.draw_source),
            "关联发射器不能重复绘制来源曲面"
        );
        ensure!(
            settings.surface.is_some()
                || !matches!(
                    settings.direction,
                    Direction::Normal | Direction::Stroke | Direction::Edge
                ),
            "曲面方向需要局部发射源"
        );
        if let Some(source) = &settings.surface {
            source.validate(self)?;
        }
        if !settings.enabled {
            return Ok(());
        }
        let mut prefix = Vec::with_capacity(duration as usize + 1);
        let size = self.geometry.samples.len() * self.placement.copies() as usize;
        let mut sum = 0;
        prefix.push(0);
        for t in 0..duration {
            if settings.surface.is_none() && settings.hits(&self.schedule, t) {
                let fraction = self.select_material(t, false).total as f64 / size as f64;
                sum += (settings.rate.at(t) * fraction).round() as u32;
            }
            prefix.push(sum);
        }
        let seed = seed ^ u64::from(settings.seed).wrapping_mul(0x9e3779b97f4a7c15);
        self.stream = Some(Stream {
            settings,
            seed,
            prefix,
            dynamic: None,
            plan: None,
        });
        Ok(())
    }
    pub(super) fn show_source(&self) -> bool {
        self.parent_surface.is_none() && self.stream.as_ref().is_none_or(|s| s.settings.draw_source)
    }
    pub(super) fn runs(&self, t: u32, mut f: impl FnMut(usize, ParticleIR)) {
        let frame = self.modulation.get(t as usize);
        let t = if let Some(c) = &self.clock {
            let Some(at) = c.at(t) else { return };
            at
        } else {
            t
        };
        let mut f = |n, p| f(n, frame.map_or(p, |m| m.paint(p)));
        for p in self.secondary.samples(t) {
            f(1, p.dust);
        }
        let mut f = |n, p| f(n, self.finish.map_or(p, |l| l.paint(p)));
        for dust in self.relay.fills(t) {
            f(1, dust);
        }
        if let Some(plan) = &self.accents {
            for p in &plan.rows[t as usize] {
                f(1, p.dust);
            }
        } else if let Some(rows) = self.baked_rows() {
            if let Some(row) = rows.get(&t) {
                for group in row.chunk_by(|a, b| a.dust.scale == b.dust.scale) {
                    f(group.len(), group[0].dust);
                }
            }
        } else if let Some(stroke) = &self.geometry.stroke
            && self.show_source()
            && self.paints(t)
        {
            let selection = self.selection(t);
            let mut skip = self.relay.skip(t, selection.total);
            let appearance = ParticleIR {
                color: self.appearance.color.at(t),
                scale: self.appearance.scale.at(t),
                ..self.dust
            };
            for copy in 0..self.placement.copies() {
                for i in selection.indices(copy as usize) {
                    if !skip() {
                        let mut dust = appearance;
                        stroke.appearance(t, i, &mut dust);
                        f(1, dust);
                    }
                }
            }
        } else if self.show_source() && self.paints(t) {
            f(
                self.selection(t).total - self.relay.given(t),
                ParticleIR {
                    scale: self.appearance.scale.at(t),
                    ..self.dust
                },
            );
        }
        if let Some(s) = &self.stream {
            if let Some(plan) = &s.plan {
                let held = plan.held[t as usize].len();
                if held > 0 {
                    f(held, self.output_at(t, false));
                }
            }
            let (native, trail) = s.counts(t);
            if native > 0 {
                f(native, self.output_at(t, true));
            }
            if trail > 0 {
                let dust = self.output_at(t, false);
                if let Some(cache) = &s.dynamic {
                    for group in cache.scales[t as usize].chunk_by(|a, b| a == b) {
                        f(
                            group.len(),
                            ParticleIR {
                                scale: group[0],
                                ..dust
                            },
                        );
                    }
                } else {
                    f(trail, dust);
                }
            }
        }
    }
    pub(super) fn each_tick(&self, duration: u32, mut f: impl FnMut(u32)) {
        if let Some(c) = &self.clock {
            (0..duration).filter(|&t| c.at(t).is_some()).for_each(f);
        } else if self.stream.is_some() || self.accents.is_some() {
            (0..duration).for_each(f);
        } else if self.pulses.is_some() {
            (0..duration).filter(|&t| self.paints(t)).for_each(f);
        } else {
            if let Some(rows) = self.baked_rows() {
                rows.keys().copied().for_each(f);
            } else {
                self.schedule.ticks().for_each(&mut f);
            }
        }
    }
    fn output_at(&self, t: u32, native: bool) -> ParticleIR {
        if self.parent_surface.is_some() && !native {
            return ParticleIR {
                color: self.appearance.color.at(t),
                scale: self.appearance.scale.at(t),
                count: 1,
                speed: 0.,
                delta: [0.; 3],
                ..self.dust
            };
        }
        ParticleIR {
            role: self.dust.role,
            kind: if native == self.dust.kind.dust() {
                if native {
                    crate::particle::Kind::EndRod
                } else {
                    crate::particle::Kind::Dust
                }
            } else {
                self.dust.kind
            },
            params: if native == self.dust.kind.dust() {
                Default::default()
            } else {
                self.dust.params
            },
            color: if native && (self.dust.kind.dust() || !self.dust.kind.tint()) {
                [1.; 3]
            } else {
                self.appearance.color.at(t)
            },
            scale: if native {
                1.
            } else {
                self.appearance.scale.at(t)
            },
            count: if native { 0 } else { 1 },
            speed: if native { 1. } else { 0. },
            force: self.dust.force,
            delta: [0.; 3],
        }
    }
    pub(super) fn local_point(&self, tick: u32, index: usize) -> Vec3 {
        if let Some(pen) = &self.geometry.stroke {
            return pen.point(tick, index, &self.geometry.samples);
        }
        if let Some(sk) = &self.geometry.skeleton {
            return sk.frames[tick as usize].dots[index];
        }
        if let Some(surface) = &self.geometry.surface {
            return surface.point(tick, index);
        }
        let p = &self.geometry.samples[index];
        let mut radius = self.geometry.radius.as_ref().map_or(0., |c| c.at(tick));
        let mut drop = 0.;
        if let Some(g) = self.geometry.gravity
            && self.dust.kind.dust()
            && let Schedule::Repeating { start_tick, .. } = self.schedule
        {
            radius = f64::from(tick.saturating_sub(start_tick));
            drop = 0.5 * g * radius * radius;
        }
        let mut local = plus(p.base, scale(p.radial, radius));
        local[1] -= drop;
        local
    }
}
impl Stream {
    fn birth_seed(&self, t: u32) -> u64 {
        super::instances::birth(self.seed, if self.settings.reroll { t } else { 0 })
    }
    fn shot_seed(&self, t: u32, k: usize) -> u64 {
        super::instances::member(self.birth_seed(t), k)
    }
    pub(super) fn amount(&self, t: u32) -> usize {
        let t = t as usize;
        (self.prefix[t + 1] - self.prefix[t]) as usize
    }
    fn first(&self, t: u32) -> u32 {
        (t + 1).saturating_sub(self.settings.trail_ticks)
    }
    fn counts(&self, t: u32) -> (usize, usize) {
        let native = if self.settings.mode != Mode::Trail {
            self.amount(t)
        } else {
            0
        };
        let trail = if let Some(cache) = &self.dynamic {
            cache.scales[t as usize].len()
        } else if self.settings.mode != Mode::Native {
            (self.prefix[t as usize + 1] - self.prefix[self.first(t) as usize]) as usize
        } else {
            0
        };
        (native, trail)
    }
}

struct Shot {
    traits: dynamics::Traits,
    origin: Vec3,
    center: Vec3,
    velocity: Vec3,
    axis: Vec3,
    index: u32,
    color: Option<Vec3>,
}
impl Shot {
    fn trail(&self, s: &Emission, age: u32) -> Vec3 {
        let t = f64::from(age);
        let distance = if s.drag < 1e-8 {
            t
        } else {
            (1. - libm::pow(1. - s.drag, t)) / s.drag
        };
        let mut displacement = plus(
            minus(self.origin, self.center),
            scale(self.velocity, distance),
        );
        if s.spin_deg != 0. {
            displacement = rotate(displacement, self.axis, s.spin_deg.to_radians() * t);
        }
        displacement[1] -= 0.5 * s.gravity * t * t;
        plus(self.center, displacement)
    }
    fn rod(&self, age: u32) -> Vec3 {
        let t = f64::from(age);
        let d = (1. - libm::pow(0.91, t)) / 0.09;
        let mut p = plus(self.origin, scale(self.velocity, d));
        p[1] -= 0.0005 * (t - 0.91 * d) / 0.09;
        p
    }
}
impl Effect {
    /// Reuse launch samples, including authored surface release and inherited velocity.
    pub(super) fn launches(&self, e: &EmitterIR, t: u32, limit: usize) -> Vec<(Vec3, Vec3)> {
        let mut out = Vec::new();
        if let Some(s) = &e.stream {
            self.shots(e, s, t, limit, |p| out.push((p.origin, p.velocity)));
        }
        out
    }
    fn shots(&self, e: &EmitterIR, s: &Stream, t: u32, limit: usize, mut f: impl FnMut(Shot)) {
        let p = &s.settings;
        let n = s.amount(t);
        if n == 0 {
            return;
        }
        if let Some(plan) = &s.plan {
            for j in 0..n.min(limit) {
                let k = j * n / n.min(limit);
                f(self.detached(s, plan, t, k));
            }
            return;
        }
        let selected = e.select_material(t, false);
        let transform = super::kinematics::WorldFrame::new(e, &self.parents, &self.offsets, t);
        let angle_cos = libm::cos(p.cone_deg.at(t).to_radians());
        let speed = p.speed.at(t);
        let seed = s.birth_seed(t);
        let offset = if p.reroll {
            (pattern::random(seed)() * selected.total as f64) as usize
        } else {
            0
        };
        let local_axis = unit(p.axis, [0., 1., 0.]);
        for j in 0..n.min(limit) {
            let k = j * n / n.min(limit);
            let rank = (k * selected.total / n + offset) % selected.total;
            let (copy, slot) = selected.slot(rank);
            let index = e.geometry.order.get(slot).copied().unwrap_or(slot);
            let mut random = pattern::random(s.shot_seed(t, k));
            let (map, rotation) = transform.copy(copy);
            let center = map.point([0.; 3]);
            let local = plus(e.local_point(t, index), p.jitter(local_axis, &mut random));
            let radial = map.vector(local);
            let axis = rotation.vector(local_axis);
            let direction = match p.direction {
                Direction::Axis => axis,
                Direction::Outward => unit(radial, axis),
                Direction::Inward => unit(scale(radial, -1.), axis),
                Direction::Tangent => unit(cross(axis, radial), axis),
                _ => unreachable!("surface direction requires a plan"),
            };
            let y = 1. - random() * (1. - angle_cos);
            let side = azimuth(direction, TAU * random());
            let velocity = scale(
                plus(
                    scale(direction, y),
                    scale(side, (1. - y * y).max(0.).sqrt()),
                ),
                speed * (1. + (2. * random() - 1.) * p.variation),
            );
            f(Shot {
                traits: s.traits(t, k),
                origin: plus(center, radial),
                center,
                axis,
                velocity,
                index: copy * e.geometry.samples.len() as u32 + index as u32,
                color: e.geometry.samples[index].color.or_else(|| {
                    e.geometry
                        .surface
                        .as_ref()
                        .filter(|s| {
                            e.dust.kind.tint()
                                && (s.settings.tip.is_some() || !s.settings.paint.is_empty())
                        })
                        .map(|s| s.color_at(t, index, e.appearance.color.at(t)))
                }),
            });
        }
    }
    pub(super) fn stream_sites<'a>(
        &'a self,
        e: &'a EmitterIR,
        t: u32,
        sites: &mut Vec<Site<'a>>,
        limit: usize,
    ) -> Result<()> {
        let Some(s) = &e.stream else { return Ok(()) };
        let (native, trail) = s.counts(t);
        if let Some(plan) = &s.plan {
            self.attached(e, plan, t, sites, limit)?;
        }
        if native + trail == 0 {
            return Ok(());
        }
        ensure!(
            sites.len() + native + trail <= limit,
            "tick {t} 超过 {limit} 个发射点，请减少每次发射量或轨迹时长"
        );
        let offset = self.offset(t);
        let first = if trail == 0 { t } else { s.first(t) };
        let dust = e.output_at(t, false);
        let rod = e.output_at(t, true);
        let start = sites.len();
        if s.dynamic.is_some() {
            self.simulated(e, s, t, sites);
        } else {
            for birth in first..=t {
                self.shots(e, s, birth, usize::MAX, |shot| {
                    if native > 0 && birth == t {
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
                    if trail > 0 {
                        sites.push(Site {
                            emitter: &e.id,
                            index: shot.index,
                            position: minus(shot.trail(&s.settings, t - birth), offset),
                            dust: ParticleIR {
                                color: shot.color.unwrap_or(dust.color),
                                ..dust
                            },
                        });
                    }
                });
            }
        }
        for site in &sites[start..] {
            ensure!(
                site.position
                    .iter()
                    .zip(offset)
                    .all(|(v, d)| v.abs() <= 30_000_000. && (v + d).abs() <= 30_000_000.),
                "{}: position out of range",
                e.id
            );
        }
        Ok(())
    }
    /// Use the active material sample, falling back to the first copy. Velocity lives in the rotation-only frame.
    pub fn emission_maps(&self, id: &str, t: u32) -> Option<(LayerMap, LayerMap)> {
        let e = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration && e.stream.is_some())?;
        if let Some((_, _, map, orientation)) = self.surface_basis(id, t) {
            return Some((map, orientation));
        }
        if e.parent_surface.is_some() {
            return None;
        }
        Some(super::kinematics::world(
            e,
            &self.parents,
            &self.offsets,
            0,
            t,
        ))
    }
    /// First point of the first copy, before jitter. The three vectors are
    /// one local unit along each region handle, including non-uniform scale.
    pub fn emission_region(&self, id: &str, t: u32) -> Option<(Vec3, [Vec3; 3])> {
        let e = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?;
        let p = &e.stream.as_ref()?.settings;
        let (map, _) = self.emission_maps(id, t)?;
        let q = self.surface_handle(id, t).map(|s| s.0).unwrap_or_else(|| {
            map.point(e.local_point(t, e.geometry.order.first().copied().unwrap_or(0)))
        });
        let mut axes = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        if matches!(p.region, Region::Cone) {
            let y = unit(p.axis, [0., 1., 0.]);
            let (x, z) = basis(y);
            axes = [x, y, z];
        }
        Some((q, axes.map(|a| map.vector(a))))
    }
    /// Draw a bounded sample of the same initial velocities and analytic paths as export.
    pub fn emission_guides(&self, id: &str, t: u32) -> Vec<(bool, Vec<Vec3>)> {
        let mut guides = Vec::new();
        if let Some(e) = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)
            && let Some(s) = &e.stream
        {
            if let Some(batch) = self.cached_traces(e, s, t) {
                for tr in batch.iter().take(18) {
                    if s.settings.mode != Mode::Trail {
                        guides.push((true, (0..=12).map(|age| tr.shot.rod(age)).collect()));
                    }
                    guides.push((false, tr.path.clone()));
                }
                return guides;
            }
            self.shots(e, s, t, 18, |shot| {
                if s.settings.mode != Mode::Trail {
                    guides.push((true, (0..=12).map(|age| shot.rod(age)).collect()));
                }
                if s.settings.mode != Mode::Native {
                    guides.push((false, self.trace(s, &shot, t)));
                }
            });
        }
        guides
    }
    /// Birth lifetime before end-of-effect clipping and the exported dust path.
    /// Native rods have no editable age and never respond to these fields.
    pub fn trail_guides(&self, id: &str, t: u32) -> Vec<(u32, Vec<Vec3>)> {
        let mut out = vec![];
        if let Some(e) = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)
            && let Some(s) = &e.stream
            && s.settings.mode != Mode::Native
        {
            if let Some(batch) = self.cached_traces(e, s, t) {
                return batch
                    .iter()
                    .take(18)
                    .map(|tr| (tr.shot.traits.ticks, tr.path.clone()))
                    .collect();
            }
            self.shots(e, s, t, 18, |shot| {
                out.push((shot.traits.ticks, self.trace(s, &shot, t)))
            });
        }
        out
    }
    pub fn next_emission(&self, id: &str, t: u32) -> Option<u32> {
        let stream = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?
            .stream
            .as_ref()?;
        let prefix = &stream.prefix;
        let now = prefix[t as usize];
        let next = if now == *prefix.last()? { 0 } else { now };
        let index = prefix.partition_point(|&sum| sum <= next);
        (index < prefix.len()).then_some(index as u32 - 1)
    }
    pub fn emission_load(&self, id: &str, t: u32) -> Option<(usize, usize)> {
        let e = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?;
        let s = e.stream.as_ref()?;
        let (a, b) = s.counts(t);
        let b = b + e.secondary.samples(t).len() + e.relay.fills(t).count();
        Some((
            a,
            b + s.plan.as_ref().map_or(0, |p| p.held[t as usize].len()),
        ))
    }
}
