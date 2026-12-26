//! Enumerate releases in source time, then admit entire independent lifetimes.
//! A slot is only for packing draw indices. User edits always address a release.
use super::*;
use crate::effect::{instances, pattern::random};
use std::{cmp::Reverse, collections::BTreeSet};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Timing {
    #[default]
    Continuous,
    Pulse,
    Burst,
    Distance,
    Motion,
    Marker,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    #[default]
    Point,
    Cone,
    Sphere,
    Disk,
    Line,
    Contour,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub copy: u32,
    pub tick: u32,
    pub ordinal: u32,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub key: Key,
    pub seed: Option<u64>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub protect: bool,
    #[serde(default)]
    pub offset: Vec3,
    #[serde(default)]
    pub velocity: Vec3,
    #[serde(default)]
    pub angle: Vec3,
    pub scale: Option<f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Stream {
    pub timing: Timing,
    pub region: Region,
    pub seed: u64,
    pub count: [u32; 2],
    /// Releases per second, evaluated at start, middle and last tick.
    pub rate: Vec3,
    pub spacing: f64,
    pub radius: f64,
    pub cone: f64,
    pub speed: [f64; 2],
    pub scale: [f64; 2],
    pub spin: f64,
    pub tint: f64,
    pub shorter: u32,
    pub max_live: usize,
    pub edits: Vec<Edit>,
}
impl Default for Stream {
    fn default() -> Self {
        Self {
            timing: Timing::Continuous,
            region: Region::Point,
            seed: 57,
            count: [1, 1],
            rate: [4.; 3],
            spacing: 0.3,
            radius: 0.35,
            cone: 22.,
            speed: [0., 0.],
            scale: [1., 1.],
            spin: 0.,
            tint: 0.,
            shorter: 0,
            max_live: 16,
            edits: vec![],
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Full,
    Reduced,
    Outline,
    Point,
    Hidden,
    Capacity,
    Budget,
}
impl Grade {
    pub fn active(self) -> bool {
        matches!(
            self,
            Self::Full | Self::Reduced | Self::Outline | Self::Point
        )
    }
}
#[derive(Clone, Debug)]
pub struct Member {
    pub track: usize,
    pub key: Key,
    pub slot: u32,
    pub seed: u64,
    pub start: u32,
    pub end: u32,
    pub life: u32,
    pub grade: Grade,
    pub pose: InstancePose,
    pub cost: usize,
    pub wanted: usize,
}
impl Member {
    pub fn includes(&self, index: u32) -> bool {
        let slot = (index >> 7 & 7) | (index >> 12 & 8) | (index >> 22 & 48);
        self.grade.active()
            && index & (1 << 25) != 0
            && (index >> 10 & 31) as usize == self.track
            && (index >> 16 & 255) == self.key.copy
            && slot == self.slot
    }
}
impl Stream {
    fn batch_seed(&self, copy: u32, tick: u32) -> u64 {
        instances::birth(
            self.seed ^ (copy as u64).wrapping_mul(0x632be59bd9b4e019),
            tick,
        )
    }
    pub fn seed_for(&self, key: Key) -> u64 {
        instances::member(self.batch_seed(key.copy, key.tick), key.ordinal as usize)
    }
    pub fn edit(&mut self, key: Key) -> &mut Edit {
        if let Some(i) = self.edits.iter().position(|e| e.key == key) {
            return &mut self.edits[i];
        }
        self.edits.push(Edit {
            key,
            ..Default::default()
        });
        self.edits.last_mut().unwrap()
    }
    pub(super) fn check(&self, x: &Instance, d: u32) -> Result<()> {
        ensure!(
            x.depart.is_none()
                && x.charge <= 128
                && (1..=64).contains(&self.max_live)
                && self.count[0] > 0
                && self.count[0] <= self.count[1]
                && self.count[1] <= 32
                && self.rate.iter().all(|v| (0.0..=640.).contains(v))
                && (0.001..=1024.).contains(&self.spacing)
                && (0.0..=128.).contains(&self.radius)
                && (0.0..=180.).contains(&self.cone)
                && self.speed[0] >= 0.
                && self.speed[0] <= self.speed[1]
                && self.speed[1] <= 32.
                && self.scale[0] >= 0.01
                && self.scale[0] <= self.scale[1]
                && self.scale[1] <= 16.
                && (0.0..=360.).contains(&self.spin)
                && (0.0..=1.).contains(&self.tint)
                && self.shorter <= 127
                && self.edits.len() <= 2048,
            "连续发射参数越界，或仍有单次脱离刻"
        );
        let mut seen = BTreeSet::new();
        for e in &self.edits {
            ensure!(
                e.key.tick < d
                    && e.key.copy < 256
                    && e.key.ordinal < 1024
                    && seen.insert(e.key)
                    && valid_vec(e.offset)
                    && e.velocity.iter().all(|v| v.abs() <= 64.)
                    && e.angle.iter().all(|v| v.abs() <= 3600.)
                    && e.scale.is_none_or(|v| (0.01..=16.).contains(&v)),
                "实例覆盖重复或无效"
            );
        }
        Ok(())
    }
    pub fn rate_at(&self, f: f64) -> f64 {
        let k = if f < 0.5 { 0 } else { 1 };
        self.rate[k] + (self.rate[k + 1] - self.rate[k]) * (2. * f.clamp(0., 1.) - k as f64)
    }
}
#[derive(Default)]
struct Clock {
    phase: f64,
    next: u32,
}
impl Clock {
    // Each distance crossing has a distinct sub-tick birth position. Limit
    // teleports explicitly, without letting excess debt leak into the next tick.
    fn crossings(
        &mut self,
        a: &Track,
        r: &Stream,
        t: u32,
        d: u32,
        trace: &[Signal],
    ) -> Result<Vec<f64>> {
        let end = a.end.unwrap_or(d);
        if !a.enabled || t < a.start || t >= end {
            return Ok(vec![]);
        }
        let age = t - a.start;
        let m = &trace[t as usize].sample;
        let delta = match r.timing {
            Timing::Continuous => r.rate_at(age as f64 / (end - a.start - 1).max(1) as f64) / 20.,
            Timing::Distance if age > 0 => m.speed() / r.spacing,
            Timing::Motion => {
                let ok = match a.drive {
                    Drive::Speed => m.speed() >= a.threshold,
                    Drive::Spin => m.spin >= a.threshold,
                    Drive::Turn => m.turn >= a.threshold,
                    Drive::Contact => {
                        t > 0
                            && trace[t as usize - 1].sample.position[1] > a.threshold
                            && m.position[1] <= a.threshold
                    }
                    _ => m.velocity[1] <= -a.threshold.abs(),
                };
                if !ok || t < self.next {
                    return Ok(vec![]);
                }
                self.next = t + a.interval;
                1.
            }
            Timing::Marker if a.markers.binary_search(&t).is_ok() => 1.,
            Timing::Burst if age == 0 => 1.,
            Timing::Pulse if age.is_multiple_of(a.interval) => 1.,
            _ => 0.,
        };
        let sum = self.phase + delta;
        let n = (sum + 1e-10).floor() as usize;
        ensure!(n <= 32, "单刻跨越超过 32 个发射间距，请增大间距或平滑位移");
        let v = (1..=n)
            .map(|j| {
                if r.timing == Timing::Distance {
                    ((j as f64 - self.phase) / delta).min(1.)
                } else {
                    1.
                }
            })
            .collect();
        self.phase = (sum - n as f64).max(0.);
        Ok(v)
    }
}
fn times(v: Vec3, k: f64) -> Vec3 {
    v.map(|x| x * k)
}
fn unit(v: Vec3) -> Vec3 {
    if length(v) < 1e-9 {
        [0., 1., 0.]
    } else {
        times(v, 1. / length(v))
    }
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        a[j] * b[k] - a[k] * b[j]
    })
}
/// Same transverse basis for the disk, cone, and their viewport handles.
pub fn transverse(v: Vec3) -> [Vec3; 2] {
    let n = unit(v);
    let a = unit(cross(
        n,
        if n[1].abs() > 0.92 {
            [0., 0., 1.]
        } else {
            [0., 1., 0.]
        },
    ));
    [a, cross(n, a)]
}
struct Request {
    track: usize,
    key: Key,
    seed: u64,
    fraction: f64,
    edit: Edit,
}
pub(super) struct Run {
    pub track: usize,
    pub key: Key,
    pub start: u32,
    pub life: u32,
    pub poses: Vec<InstancePose>,
    pub grade: Grade,
    pub slot: u32,
    pub tint: f64,
    pub seed: u64,
}
impl Run {
    pub fn counts(&self, m: &Motif, x: &Instance, i: usize, g: Grade) -> [usize; 3] {
        let p = self.poses[i];
        let age = (self.start + i as u32).saturating_sub(self.key.tick);
        let row = m.frames[p.source_tick as usize].len();
        let main = ((row as f64 * p.density).ceil() as usize).min(row);
        let tail = p.trail.min(age as usize);
        let burst = if age + self.life.min(x.fade_ticks.max(2)) > self.life {
            x.burst as usize
        } else {
            0
        };
        match g {
            Grade::Full => [main, tail, burst],
            Grade::Reduced => [(main * 2).div_ceil(3), tail / 2, burst / 2],
            Grade::Outline => [main.div_ceil(3), 0, 0],
            Grade::Point => [main.min(1), 0, 0],
            _ => [0; 3],
        }
    }
}
fn sample(r: [f64; 2], v: f64) -> f64 {
    r[0] + (r[1] - r[0]) * v
}
impl Request {
    fn evaluate(
        &self,
        a: &Track,
        trace: &[Signal],
        frames: usize,
        ctx: &ScheduleContext<'_>,
    ) -> Run {
        let x = a.instance.as_ref().unwrap();
        let r = x.stream.as_ref().unwrap();
        let key = self.key;
        let mut rnd = random(self.seed);
        let life = a.life - (rnd() * (r.shorter.min(a.life - 1) + 1) as f64) as u32;
        let start = key.tick.saturating_sub(x.charge).max(a.start);
        let end = (key.tick + life).min(ctx.frames.len() as u32);
        let [u, v] = transverse(a.vector);
        let (sn, cs) = libm::sincos(TAU * rnd());
        let radial = add(times(u, cs), times(v, sn));
        let z = 1.
            - rnd()
                * (1.
                    - if r.region == Region::Sphere {
                        -1.
                    } else {
                        libm::cos(r.cone.to_radians())
                    });
        let dir = if matches!(r.region, Region::Cone | Region::Sphere) {
            add(
                times(unit(a.vector), z),
                times(radial, libm::sqrt((1. - z * z).max(0.))),
            )
        } else {
            unit(a.vector)
        };
        let f = rnd();
        let offset = match r.region {
            Region::Sphere => times(dir, r.radius * libm::cbrt(f)),
            Region::Disk | Region::Cone => times(radial, r.radius * libm::sqrt(f)),
            Region::Line => times(u, r.radius * (2. * f - 1.)),
            _ => [0.; 3],
        };
        let vector = add(
            add(a.vector, times(dir, sample(r.speed, rnd()))),
            self.edit.velocity,
        );
        let local = Track {
            start,
            life,
            vector,
            period: a.period,
            inherit: a.inherit,
            gravity: a.gravity,
            ..Default::default()
        };
        // Copy only numerical controls. A large linked source stays shared.
        let inst = Instance {
            depart: Some(key.tick),
            charge: x.charge,
            fade_ticks: x.fade_ticks,
            trail: x.trail,
            angles: add(x.angles, self.edit.angle),
            size: x.size * self.edit.scale.unwrap_or(1.) * sample(r.scale, rnd()),
            flip: x.flip,
            rate: x.rate,
            phase: x.phase,
            wind: x.wind,
            sway: x.sway,
            tumble: x.tumble.map(|k| k + r.spin * (2. * rnd() - 1.)),
            bindings: x.bindings.clone(),
            ..Default::default()
        };
        let tint = r.tint * rnd();
        let mut birth = trace[start as usize].sample;
        let mut bend = 0.;
        let mut prev: Option<InstancePose> = None;
        let mut solver = Solver::default();
        let poses = (start..end)
            .map(|t| {
                if t <= key.tick {
                    let i = t as usize;
                    let frame = &ctx.frames[i];
                    bend = Instance::bend(a, ctx.rig, frame);
                    birth = trace[i].sample;
                    // Sample the same material point on both frames. A moving tip
                    // can be fast even though its carrier's pivot is stationary.
                    let position = |j: usize| {
                        let sample = &trace[j].sample;
                        if r.region == Region::Contour && a.route.len() > 1 {
                            let frame = &ctx.frames[j];
                            let get = |q: usize| {
                                let k = a.route[q];
                                ctx.maps[j].point(if a.points {
                                    frame.dots[k]
                                } else {
                                    frame.pivots[k]
                                })
                            };
                            let h = f * (a.route.len() - 1) as f64;
                            let k = (h as usize).min(a.route.len() - 2);
                            add(
                                mix(get(k), get(k + 1), h - k as f64),
                                sample.basis.vector(a.offset),
                            )
                        } else {
                            sample.position
                        }
                    };
                    birth.position = position(i);
                    if i > 0 {
                        let last = position(i - 1);
                        if r.region == Region::Contour {
                            birth.velocity = sub(birth.position, last);
                            if i > 1 {
                                birth.acceleration =
                                    sub(birth.velocity, sub(last, position(i - 2)));
                            }
                        }
                        if t == key.tick && self.fraction < 1. {
                            birth.position = mix(last, birth.position, self.fraction);
                        }
                    }
                    // Interpolate the path first. A random offset is a single
                    // launch-frame vector, never two rotated endpoint samples.
                    birth.position = add(
                        add(birth.position, birth.basis.vector(offset)),
                        self.edit.offset,
                    );
                }
                let mut p = inst.evaluate(
                    &local,
                    t,
                    &birth,
                    (t >= key.tick).then_some(key.tick),
                    prev.map(|p| p.progress),
                    bend,
                    frames,
                );
                p.measure(prev);
                if let Some(program) = &x.physics {
                    if program.spacing > 0. && t >= key.tick {
                        // Give sibling ordinals their own dimension. Adding them to a
                        // tick would make the second shot coincide with the next tick's first.
                        let ordinal = a
                            .markers
                            .binary_search(&key.tick)
                            .unwrap_or(key.tick as usize)
                            + key.ordinal as usize * 72_000;
                        let (sn, cs) = libm::sincos(
                            ordinal as f64 * 2.399963229728653 + program.heading.to_radians(),
                        );
                        let amp = program.spacing
                            * libm::sin(std::f64::consts::PI * (t - key.tick) as f64 / life as f64);
                        p.center = add(p.center, times([cs, 0.55 * sn, sn], amp));
                    }
                    p.integrate(
                        &mut solver,
                        program,
                        t,
                        life,
                        &trace[t as usize].sample,
                        &ctx.rig.plume.as_ref().unwrap().zones,
                    )
                }
                prev = Some(p);
                p
            })
            .collect();
        Run {
            track: self.track,
            key,
            start,
            life,
            poses,
            grade: Grade::Budget,
            slot: 0,
            tint,
            seed: self.seed,
        }
    }
}
pub(super) struct ScheduleContext<'a> {
    pub rig: &'a Skeleton,
    pub frames: &'a [Frame],
    pub maps: &'a [LayerMap],
    pub copy: u32,
    pub patterns: &'a [Option<Motif>],
}
pub(super) struct Schedule {
    pub runs: Vec<Run>,
    pub rows: Vec<Vec<usize>>,
    pub evaluations: Vec<usize>,
}
impl ScheduleContext<'_> {
    pub(super) fn schedule(
        &self,
        traces: &mut [Vec<Signal>],
        mut room: Vec<usize>,
        remaining: &mut usize,
        integration_budget: &mut usize,
    ) -> Result<Schedule> {
        let p = self.rig.plume.as_ref().unwrap();
        let d = self.frames.len();
        let mut result = Schedule {
            runs: vec![],
            rows: vec![vec![]; d],
            evaluations: vec![0; d],
        };
        let mut pending = vec![];
        let mut work = 0usize;
        for (i, (a, trace)) in p.tracks.iter().zip(&mut *traces).enumerate() {
            let Some(r) = a.stream() else { continue };
            let mut clock = Clock::default();
            let edits: std::collections::BTreeMap<_, _> =
                r.edits.iter().map(|e| (e.key, e)).collect();
            for t in 0..d as u32 {
                let crossings = clock.crossings(a, r, t, d as u32, trace)?;
                trace[t as usize].fired = !crossings.is_empty();
                let batch = r.batch_seed(self.copy, t);
                let mut rnd = random(batch);
                let mut ordinal = 0;
                for fraction in crossings {
                    let count = r.count[0] + (rnd() * (1 + r.count[1] - r.count[0]) as f64) as u32;
                    for _ in 0..count {
                        let key = Key {
                            copy: self.copy,
                            tick: t,
                            ordinal,
                        };
                        ordinal += 1;
                        let edit = edits.get(&key).copied().cloned().unwrap_or_default();
                        let seed = edit.seed.unwrap_or_else(|| r.seed_for(key));
                        let x = a.instance.as_ref().unwrap();
                        work += (a.life + x.charge) as usize;
                        if let Some(program) = &x.physics {
                            charge(
                                integration_budget,
                                program,
                                &p.zones,
                                a.life.min(d as u32 - key.tick),
                            )?;
                        }
                        ensure!(
                            pending.len() < 32768 && work <= 500_000,
                            "连续发射超过 32768 个实例或 50 万实例刻，请缩短时间或降低频率"
                        );
                        pending.push(Request {
                            track: i,
                            key,
                            fraction,
                            edit,
                            seed,
                        });
                    }
                }
            }
        }
        // Equal priorities rotate the first track. Explicitly protected instances
        // preempt only at plan creation, never halfway through playback.
        pending.sort_by_key(|r| {
            (
                Reverse((r.edit.protect, p.tracks[r.track].priority)),
                r.key.tick,
                r.key.ordinal,
                (r.track + r.key.tick as usize) % p.tracks.len(),
            )
        });
        let mut slots: Vec<_> = p
            .tracks
            .iter()
            .map(|a| {
                if a.stream().is_some() {
                    vec![0u64; d]
                } else {
                    vec![]
                }
            })
            .collect();
        // Equal siblings get a share of the available points before detail.
        // Protected members may consume their full allocation first.
        let mut siblings = std::collections::BTreeMap::new();
        for q in &pending {
            if !q.edit.hidden {
                *siblings.entry((q.track, q.key.tick)).or_insert(0usize) += 1;
            }
        }
        for req in pending {
            let i = req.track;
            let a = &p.tracks[i];
            let x = a.instance.as_ref().unwrap();
            let m = self.patterns[i].as_ref().unwrap();
            let r = x.stream.as_ref().unwrap();
            let mut run = req.evaluate(a, &traces[i], m.frames.len(), self);
            let start = run.start as usize;
            let end = start + run.poses.len();
            // Even a run rejected later was solved before allocation.
            if let Some(program) = &x.physics {
                let cost = program.cost(&p.zones);
                for n in &mut result.evaluations[req.key.tick as usize..end] {
                    *n += cost;
                }
            }
            let used = slots[i][start..end].iter().fold(0, |u, &v| u | v);
            run.slot = used.trailing_ones();
            let mut share = 1;
            if !req.edit.hidden {
                let left = siblings.get_mut(&(i, req.key.tick)).unwrap();
                if p.smart && !req.edit.protect {
                    share = (*left)
                        .min(r.max_live.saturating_sub(used.count_ones() as usize))
                        .max(1);
                }
                *left -= 1;
            }
            if req.edit.hidden {
                run.grade = Grade::Hidden
            } else if run.slot as usize >= r.max_live {
                run.grade = Grade::Capacity
            } else {
                for g in [Grade::Full, Grade::Reduced, Grade::Outline, Grade::Point] {
                    if !p.smart && g != Grade::Full {
                        break;
                    }
                    let costs =
                        (0..end - start).map(|j| run.counts(m, x, j, g).iter().sum::<usize>());
                    if instances::first_short(costs.clone(), |j| {
                        let free = room[start + j];
                        Some(if free == 0 { 0 } else { (free / share).max(1) })
                    })
                    .is_none()
                    {
                        for (t, n) in (start..end).zip(costs) {
                            room[t] -= n;
                            slots[i][t] |= 1 << run.slot;
                        }
                        run.grade = g;
                        break;
                    }
                }
            }
            let show = if run.grade.active() {
                start..end
            } else {
                // Keep one inspectable ghost at a rejected release, not a large dead trace.
                let j = req.key.tick as usize - start;
                run.poses = vec![run.poses[j]];
                req.key.tick as usize..req.key.tick as usize + 1
            };
            *remaining = remaining
                .checked_sub(show.len())
                .context("实例记录超过一百万")?;
            for t in show {
                result.rows[t].push(result.runs.len())
            }
            result.runs.push(run);
        }
        Ok(result)
    }
}
