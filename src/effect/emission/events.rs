//! Per-trajectory events are resolved after formation and relay placement.
//! Reserve the complete lifetime of a group before emitting its first sample.
//! Child-end rules can only name an earlier rule, never a live game entity.
pub(in crate::effect) mod clip;
use super::*;
use crate::effect::{geometry::lerp, valid_vec};
use anyhow::Context;
pub use clip::motion::{Instance, Pose};
use formation::RelayStatus;
use std::collections::{BTreeMap, BTreeSet};
const MAX_ORIGINS: usize = 100_000;
const MAX_SAMPLES: usize = 500_000;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    #[default]
    Birth,
    Progress,
    Arrival,
    StayEnd,
    Exit,
    Death,
    Enter,
    ChildEnd,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
enum Style {
    #[default]
    Cone,
    Ring,
    Rain,
    Flash,
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Book {
    enabled: bool,
    donor: String,
    reserve: usize,
    extra: usize,
    limit: usize,
    max_events: usize,
    max_depth: usize,
    rules: Vec<Rule>,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            enabled: true,
            donor: String::new(),
            reserve: 0,
            extra: 0,
            limit: 128,
            max_events: 1024,
            max_depth: 2,
            rules: vec![],
        }
    }
}
// Parse a selector once. Even a zero-delay chain can visit many batches.
fn selection<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeSet<usize>, D::Error> {
    let values = Vec::<usize>::deserialize(d)?;
    let n = values.len();
    let slots = BTreeSet::from_iter(values);
    if slots.len() != n {
        return Err(serde::de::Error::custom("事件位置编号重复"));
    }
    Ok(slots)
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rule {
    enabled: bool,
    on: Trigger,
    parent: Option<usize>,
    key: usize,
    protected: bool,
    #[serde(deserialize_with = "selection")]
    slots: BTreeSet<usize>,
    progress: f64,
    center: Vec3,
    radius: f64,
    delay: u32,
    cooldown: u32,
    chance: f64,
    count: usize,
    ticks: u32,
    pattern: Option<clip::Clip>,
    style: Style,
    flash: bool,
    axis: Vec3,
    speed: f64,
    spread: f64,
    gravity: f64,
    drag: f64,
    inherit: f64,
    align: bool,
    color: Option<Vec3>,
    end_color: Option<Vec3>,
    size: Option<f64>,
    end_size: Option<f64>,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            enabled: true,
            on: Trigger::Birth,
            parent: None,
            key: 0,
            protected: false,
            slots: BTreeSet::new(),
            progress: 0.5,
            center: [0.; 3],
            radius: 1.,
            delay: 1,
            cooldown: 0,
            chance: 1.,
            count: 3,
            ticks: 5,
            pattern: None,
            style: Style::Cone,
            flash: false,
            axis: [0., 1., 0.],
            speed: 0.24,
            spread: 46.,
            gravity: 0.04,
            drag: 0.05,
            inherit: 0.,
            align: false,
            color: None,
            end_color: None,
            size: None,
            end_size: None,
        }
    }
}
impl Book {
    pub(super) fn active(&self) -> bool {
        self.enabled && self.rules.iter().any(|r| r.enabled)
    }
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.rules.len() <= 16
                && (1..=4).contains(&self.max_depth)
                && self.max_events <= 16384
                && self.limit <= 16384
                && self.reserve <= 16384
                && self.extra <= 16384
                && (self.donor.is_empty() || crate::effect::valid_id(&self.donor)),
            "事件规则或接力额度超限"
        );
        for (i, r) in self.rules.iter().enumerate() {
            ensure!(
                if r.on == Trigger::ChildEnd {
                    r.parent.is_some_and(|p| p < i)
                } else {
                    r.parent.is_none()
                },
                "子发射只可接在本层先前的事件之后，禁止循环引用"
            );
            ensure!(
                r.key < 24
                    && (1..=80).contains(&r.ticks)
                    && (1..=64).contains(&r.count)
                    && r.delay <= 72000
                    && r.cooldown <= 72000
                    && (0.0..=1.).contains(&r.progress)
                    && (0.0..=1.).contains(&r.chance)
                    && r.slots.len() <= 16384
                    && r.slots.iter().all(|k| *k < 16384),
                "事件时刻、数量或位置选择无效"
            );
            ensure!(
                valid_vec(r.center)
                    && (0.01..=10000.).contains(&r.radius)
                    && valid_vec(r.axis)
                    && dot(r.axis, r.axis) > 1e-12
                    && (0.0..=100.).contains(&r.speed)
                    && (0.0..=180.).contains(&r.spread)
                    && r.gravity.abs() <= 10.
                    && r.inherit.abs() <= 4.
                    && (0.0..=1.).contains(&r.drag),
                "二次发射方向、区域或运动参数无效"
            );
            ensure!(
                [r.color, r.end_color]
                    .into_iter()
                    .flatten()
                    .flatten()
                    .all(|x| (0.0..=1.).contains(&x))
                    && [r.size, r.end_size]
                        .into_iter()
                        .flatten()
                        .all(|x| (0.01..=4.).contains(&x)),
                "二次发射的颜色或尺寸越界"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Origin {
    pub birth: u32,
    pub ordinal: usize,
    pub slot: usize,
    pub position: Vec3,
    pub velocity: Vec3,
    pub color: Vec3,
    pub size: f64,
    seed: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Full,
    Reduced,
    Outline,
    Threshold,
    Flash,
    Budget,
    End,
    Cooldown,
    Depth,
    Limit,
    Chance,
}
#[derive(Debug)]
pub struct Batch {
    pub rule: usize,
    pub depth: usize,
    pub tick: u32,
    pub due: u32,
    pub start: u32,
    pub ticks: u32,
    pub anchors: Vec<Origin>,
    pub count: usize,
    /// Actual samples per instance in each tick, including silent frames.
    pub rates: Vec<usize>,
    pub inputs: usize,
    /// For staggered groups use total_at(), not anchor count times one rate.
    pub instances: Vec<Instance>,
    pub requested: usize,
    pub outcome: Outcome,
    pub borrowed: usize,
    pub extra: usize,
    pub saved: usize,
    reserved: Vec<usize>,
    pub first_short: Option<u32>,
}
impl Batch {
    pub fn total_at(&self, t: u32) -> usize {
        let Some(&rate) = t
            .checked_sub(self.start)
            .and_then(|age| self.rates.get(age as usize))
        else {
            return 0;
        };
        if self.instances.is_empty() {
            rate * self.anchors.len()
        } else {
            rate
        }
    }
}
#[derive(Clone, Copy)]
pub struct Sample {
    pub batch: usize,
    pub origin: usize,
    pub ray: usize,
    pub protected: bool,
    pub mark: Option<crate::effect::finish::Mark>,
    pub position: Vec3,
    pub dust: ParticleIR,
}
#[derive(Default)]
pub(in crate::effect) struct Plan {
    batches: Vec<Batch>,
    frames: BTreeMap<u32, Vec<Sample>>,
}
impl Plan {
    pub(in crate::effect) fn samples(&self, t: u32) -> &[Sample] {
        self.frames.get(&t).map_or(&[], Vec::as_slice)
    }
    pub(in crate::effect) fn append<'a>(
        &self,
        id: &'a str,
        t: u32,
        offset: Vec3,
        sites: &mut Vec<Site<'a>>,
        limit: usize,
    ) -> Result<()> {
        let row = self.samples(t);
        ensure!(sites.len() + row.len() <= limit, "二次发射超过单刻点数上限");
        sites.extend(row.iter().enumerate().map(|(i, p)| Site {
            emitter: id,
            index: crate::effect::CHILD_INDEX
                | i as u32
                | if p.protected {
                    crate::effect::PROTECTED_INDEX
                } else {
                    0
                },
            position: minus(p.position, offset),
            dust: p.dust,
        }));
        Ok(())
    }
}
impl Effect {
    pub fn particle_events(&self, id: &str) -> &[Batch] {
        self.emitters
            .iter()
            .find(|e| e.id == id)
            .map_or(&[], |e| &e.secondary.batches)
    }
    pub fn child_samples(&self, id: &str, t: u32) -> &[Sample] {
        self.emitters
            .iter()
            .find(|e| e.id == id)
            .map_or(&[], |e| e.secondary.samples(t))
    }
}

// Inclusive first contact with the sphere, including a pass that starts
// and ends outside within the same tick.
fn contact(a: Vec3, b: Vec3, r: &Rule) -> Option<Vec3> {
    let d = minus(b, a);
    let p = minus(a, r.center);
    let c = dot(p, p) - r.radius * r.radius;
    if c <= 0. {
        return Some(a);
    }
    let m = dot(d, d);
    let k = dot(p, d);
    if m < 1e-15 || k >= 0. || k * k < m * c {
        return None;
    }
    let u = (-k - (k * k - m * c).sqrt()) / m;
    (u <= 1.).then(|| lerp(a, b, u))
}
type Stamp = (u32, usize, usize, u32);
#[derive(Default)]
struct Queue {
    groups: BTreeMap<Stamp, Vec<Origin>>,
    seen: usize,
}
impl Queue {
    fn push(&mut self, stamp: Stamp, p: Origin) -> Result<()> {
        self.seen += 1;
        ensure!(
            self.seen <= MAX_ORIGINS,
            "事件候选超过十万个，请减少触发源或后续分支"
        );
        self.groups.entry(stamp).or_default().push(p);
        Ok(())
    }
}

fn look(
    e: &EmitterIR,
    s: &Stream,
    tr: &dynamics::Trace,
    birth: u32,
    ordinal: usize,
    t: u32,
) -> (Vec3, f64) {
    let age = t - birth;
    let a = tr.shot.traits;
    let base = e.output_at(t, false);
    let l = s.settings.life();
    let col = l.map_or_else(
        || tr.shot.color.unwrap_or(base.color),
        |l| l.color.sample(a.percent(age)),
    );
    let size = l.map_or(base.scale, |l| {
        (l.size.sample(a.percent(age)) * a.variation).clamp(0.01, 4.)
    });
    let c = behavior::color(&s.settings.behaviors, age, a, col);
    let v = behavior::size(&s.settings.behaviors, age, a, size);
    e.relay.live(t, birth, ordinal).map_or((c, v), |p| {
        (
            p.color.unwrap_or(c),
            (p.look_size.unwrap_or(v) * p.factor).clamp(0.01, 4.),
        )
    })
}
fn trace_event(tr: &dynamics::Trace, s: &Stream, birth: u32, r: &Rule) -> Option<(usize, Vec3)> {
    let path = &tr.path;
    let ticks = tr.shot.traits.ticks;
    let age = match r.on {
        Trigger::Birth => 0,
        Trigger::Progress => ((ticks - 1) as f64 * r.progress).round() as usize,
        Trigger::Death => (ticks - 1) as usize,
        Trigger::Arrival => {
            if let Some(slot) = &tr.slot {
                slot.due.checked_sub(birth)? as usize
            } else {
                let b = s
                    .settings
                    .behaviors
                    .iter()
                    .find(|b| b.enabled && b.is_guide())?;
                let (start, end) = b.window_at(ticks, birth);
                let c = tempo::Clock::new(b, *path.get(start as usize)?, birth, ticks);
                if c.steps == 0 || c.due > birth + end + 1 {
                    return None;
                }
                let j = (c.due - birth) as usize;
                if tempo::distance(*path.get(j)?, b.guide(path[start as usize], 1.)) > 0.001 {
                    return None;
                }
                j
            }
        }
        Trigger::Enter => {
            if let Some(p) = contact(path[0], path[0], r) {
                return Some((0, p));
            }
            return path
                .windows(2)
                .enumerate()
                .find_map(|(j, v)| contact(v[0], v[1], r).map(|p| (j + 1, p)));
        }
        _ => return None,
    };
    Some((age, *path.get(age)?))
}
fn paid(p: &formation::RelayPoint) -> bool {
    matches!(
        p.status,
        RelayStatus::Live | RelayStatus::Borrowed | RelayStatus::Extra
    )
}
impl Effect {
    fn collect_events(&self, i: usize, s: &Stream, b: &Book, q: &mut Queue) -> Result<()> {
        let e = &self.emitters[i];
        for (j, r) in b.rules.iter().enumerate() {
            if !r.enabled || r.on == Trigger::ChildEnd {
                continue;
            }
            let slots = &r.slots;
            let matches = |k| slots.is_empty() || slots.contains(&k);
            if matches!(r.on, Trigger::Exit | Trigger::StayEnd) {
                let Some(k) =
                    formation::active(s).and_then(|(_, _, f)| f.track.as_ref()?.keys.get(r.key))
                else {
                    continue;
                };
                let Some(h) = &k.stay else { continue };
                let Some(info) = self.formation_report(&e.id) else {
                    continue;
                };
                for &due in info.beats.keys() {
                    let at = if r.on == Trigger::StayEnd {
                        due as i32 + k.end()
                    } else {
                        if h.exit.is_none() {
                            continue;
                        }
                        let Some(rep) = self.departure_report(&e.id, due, r.key) else {
                            continue;
                        };
                        if rep.end < rep.start {
                            continue;
                        }
                        rep.start - 1
                            + ((rep.end - rep.start + 1) as f64 * r.progress).round() as i32
                    };
                    if !(0..self.duration as i32).contains(&at) {
                        continue;
                    }
                    let tick = at as u32;
                    let prev = self
                        .stay_points(&e.id, tick.saturating_sub(1))
                        .iter()
                        .filter(|p| paid(p) && p.due == due)
                        .map(|p| ((p.birth, p.ordinal), p))
                        .collect::<BTreeMap<_, _>>();
                    for p in self
                        .stay_points(&e.id, tick)
                        .iter()
                        .filter(|p| p.due == due && paid(p))
                    {
                        let prior = prev.get(&(p.birth, p.ordinal));
                        // When the next stay owns the boundary use its actual
                        // appearance, but select by the outgoing slot.
                        let owner = if p.key == r.key {
                            p
                        } else if let Some(a) = prior.filter(|a| a.key == r.key) {
                            a
                        } else {
                            continue;
                        };
                        if !matches(owner.index) || r.protected && !owner.protected {
                            continue;
                        }
                        let tr = &self.cached_traces(e, s, p.birth).unwrap()[p.ordinal];
                        let (color, size) = if p.status == RelayStatus::Live {
                            look(e, s, tr, p.birth, p.ordinal, tick)
                        } else {
                            let d = e.output_at(tick, false);
                            (
                                p.color.unwrap_or(d.color),
                                (p.look_size.unwrap_or(d.scale) * p.factor).clamp(0.01, 4.),
                            )
                        };
                        let velocity = prior.map_or([0.; 3], |a| {
                            crate::effect::kinematics::delta(p.position, a.position)
                        });
                        q.push(
                            (tick, i, j, due),
                            Origin {
                                birth: p.birth,
                                ordinal: p.ordinal,
                                slot: owner.index,
                                position: p.position,
                                velocity,
                                color,
                                size,
                                seed: tr.shot.traits.seed,
                            },
                        )?;
                    }
                }
            } else {
                for birth in 0..self.duration {
                    if s.amount(birth) == 0 {
                        continue;
                    }
                    let traces = self
                        .cached_traces(e, s, birth)
                        .context("粒子事件需要轨迹采样")?;
                    for (ordinal, tr) in traces.iter().enumerate() {
                        let slot = if r.on == Trigger::Arrival {
                            tr.slot.as_ref().map_or(ordinal, |v| v.index)
                        } else {
                            ordinal
                        };
                        if !matches(slot) {
                            continue;
                        }
                        let Some((age, position)) = trace_event(tr, s, birth, r) else {
                            continue;
                        };
                        let tick = birth + age as u32;
                        let velocity = if age > 0 {
                            minus(tr.path[age], tr.path[age - 1])
                        } else {
                            tr.shot.velocity
                        };
                        let (color, size) = look(e, s, tr, birth, ordinal, tick);
                        q.push(
                            (tick, i, j, tick),
                            Origin {
                                birth,
                                ordinal,
                                slot,
                                position,
                                velocity,
                                color,
                                size,
                                seed: tr.shot.traits.seed,
                            },
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Spending {
    plan: Plan,
    extra: BTreeMap<u32, usize>,
    used: usize,
    last: BTreeMap<usize, u32>,
}
fn seed(p: &Origin, j: usize, ray: usize) -> u64 {
    p.seed
        ^ ((j + 1) as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ ((ray + 1) as u64).wrapping_mul(0x94d049bb133111eb)
}
fn launch(r: &Rule, o: &Origin, ray: usize, n: usize) -> Vec3 {
    let mut axis = unit(r.axis, [0., 1., 0.]);
    if r.align {
        axis = unit(o.velocity, axis);
    }
    let mut rand = pattern::random(o.seed);
    let turn = (rand() + ray as f64 / n as f64) * TAU;
    let (angle, speed) = match r.style {
        Style::Rain => (
            r.spread * (0.65 + 0.35 * rand()),
            r.speed * (0.8 + 0.3 * pattern::random(seed(o, n, ray))()),
        ),
        Style::Cone => (r.spread, r.speed),
        Style::Ring => (90., r.speed),
        Style::Flash => return [0.; 3],
    };
    let (s, c) = libm::sincos(angle.to_radians());
    plus(
        scale(plus(scale(axis, c), scale(azimuth(axis, turn), s)), speed),
        scale(o.velocity, r.inherit),
    )
}

impl Spending {
    fn emit(
        &mut self,
        e: &EmitterIR,
        b: &Book,
        i: usize,
        q: &mut Queue,
        batch: Batch,
    ) -> Result<()> {
        let j = batch.rule;
        let r = &b.rules[j];
        let flash = batch.outcome == Outcome::Flash || r.style == Style::Flash;
        let children = b
            .rules
            .iter()
            .enumerate()
            .skip(j + 1)
            .filter(|(_, v)| v.enabled && v.parent == Some(j))
            .map(|(k, v)| (k, &v.slots))
            .collect::<Vec<_>>();
        for (origin, &o) in batch.anchors.iter().enumerate() {
            if batch.count > 0
                && batch.outcome != Outcome::Flash
                && let Some(clip) = &r.pattern
            {
                let (end, end_tick) = if let Some(inst) = batch.instances.get(origin) {
                    inst.emit(clip, r, &mut self.plan, &batch, origin)?
                } else {
                    (
                        clip.place(r, &mut self.plan, &batch, origin)?,
                        batch.start + batch.ticks - 1,
                    )
                };
                for (k, slots) in &children {
                    if slots.is_empty() || slots.contains(&end.slot) {
                        q.push((end_tick, i, *k, batch.due), end)?;
                    }
                }
                continue;
            }
            for ray in 0..batch.count {
                let mut v = if flash {
                    [0.; 3]
                } else {
                    launch(r, &o, ray, batch.count)
                };
                let mut p = Origin {
                    seed: seed(&o, j, ray),
                    ..o
                };
                let color = r.color.unwrap_or(o.color);
                let size = r.size.unwrap_or(o.size);
                for age in 0..batch.ticks {
                    let t = batch.start + age;
                    let u = age as f64 / (batch.ticks - 1).max(1) as f64;
                    p.color = lerp(color, r.end_color.unwrap_or(color), u);
                    p.size = (size + (r.end_size.unwrap_or(size) - size) * u).clamp(0.01, 4.);
                    p.velocity = v;
                    if !flash {
                        p.velocity[1] -= r.gravity * 0.5;
                        p.position = plus(p.position, p.velocity);
                        v[1] -= r.gravity;
                        v = scale(v, 1. - r.drag);
                    }
                    ensure!(valid_vec(p.position), "二次发射轨迹超出可用空间");
                    let dust = ParticleIR {
                        kind: crate::particle::Kind::Dust,
                        params: Default::default(),
                        count: 1,
                        delta: [0.; 3],
                        speed: 0.,
                        color: p.color,
                        scale: p.size,
                        ..e.output_at(t, false)
                    };
                    self.plan.frames.entry(t).or_default().push(Sample {
                        batch: self.plan.batches.len(),
                        origin,
                        ray,
                        protected: false,
                        mark: None,
                        position: p.position,
                        dust,
                    });
                }
                for (k, slots) in &children {
                    if slots.is_empty() || slots.contains(&p.slot) {
                        q.push((batch.start + batch.ticks - 1, i, *k, batch.due), p)?;
                    }
                }
            }
        }
        self.plan.batches.push(batch);
        Ok(())
    }
}

impl Effect {
    pub(in crate::effect) fn prepare_events(&mut self, loads: &mut [usize]) -> Result<()> {
        let mut queue = Queue::default();
        let mut books = BTreeMap::new();
        let mut floors = BTreeMap::<usize, usize>::new();
        let mut lent = BTreeMap::<(usize, u32), usize>::new();
        let mut plans = BTreeMap::<usize, Spending>::new();
        for (i, e) in self.emitters.iter().enumerate() {
            let Some(s) = e.stream.as_ref() else { continue };
            let Some(b) = s.settings.events.as_ref().filter(|b| b.active()) else {
                continue;
            };
            let donor = if b.donor.is_empty() {
                None
            } else {
                ensure!(
                    self.can_lend(&b.donor),
                    "二次发射的预算来源 {} 必须为可用且未设置组件局部时间的单点装饰层",
                    b.donor
                );
                let d = self.emitters.iter().position(|e| e.id == b.donor).unwrap();
                let f = floors.entry(d).or_default();
                *f = (*f).max(b.reserve);
                Some(d)
            };
            self.collect_events(i, s, b, &mut queue)?;
            books.insert(i, (b, donor));
        }
        let mut total = 0;
        let mut motion_work = 0;
        while let Some(((tick, i, j, due), mut anchors)) = queue.groups.pop_first() {
            let (b, donor) = books[&i];
            let r = &b.rules[j];
            let mut depth = 1;
            let mut parent = r.parent;
            while let Some(k) = parent {
                depth += 1;
                parent = b.rules[k].parent;
            }
            let cost = plans.entry(i).or_default();
            let start = tick + r.delay;
            let (count, ticks) = if r.pattern.is_none() && r.style == Style::Flash {
                (1, 1)
            } else {
                (r.count, r.ticks)
            };
            let mut outcome = Outcome::Full;
            let mut short = None;
            let mut originals = None;
            let animation = r.pattern.as_ref().and_then(|c| c.motion.as_ref());
            let mut instances = Vec::new();
            let mut requested = 0;
            let inputs = anchors.len();
            if depth > b.max_depth {
                outcome = Outcome::Depth;
            } else if cost.last.get(&j).is_some_and(|&t| tick < t + r.cooldown) {
                outcome = Outcome::Cooldown;
            } else if start >= self.duration {
                outcome = Outcome::End;
            } else {
                if r.chance < 1. {
                    let selected = anchors
                        .iter()
                        .filter(|o| pattern::random(seed(o, j, 0))() < r.chance)
                        .copied()
                        .collect::<Vec<_>>();
                    if selected.is_empty() {
                        outcome = Outcome::Chance;
                    } else {
                        anchors = selected;
                    }
                }
                if outcome == Outcome::Full
                    && animation.is_none()
                    && let Some(c) = &r.pattern
                {
                    let groups = c.gather(&anchors);
                    if groups.is_empty() {
                        outcome = Outcome::Threshold;
                    } else {
                        originals = Some(std::mem::replace(&mut anchors, groups));
                    }
                }
                if animation.is_none() && anchors.len() + cost.used > b.max_events {
                    outcome = Outcome::Limit;
                }
            }
            if outcome != Outcome::Full {
                cost.plan.batches.push(Batch {
                    rule: j,
                    depth,
                    tick,
                    due,
                    start,
                    anchors,
                    count: 0,
                    inputs,
                    instances,
                    requested,
                    rates: Vec::new(),
                    ticks: 0,
                    outcome,
                    borrowed: 0,
                    saved: 0,
                    reserved: Vec::new(),
                    extra: 0,
                    first_short: None,
                });
                continue;
            }
            let available = |t: u32| {
                donor.map_or(0, |d| {
                    let layer = &self.emitters[d];
                    if !layer.schedule.hits(t) {
                        return 0;
                    }
                    let reserve = floors[&d].max(layer.relay.floors.get(&t).copied().unwrap_or(0));
                    layer.selection(t).total.saturating_sub(
                        layer.relay.given(t) + reserve + lent.get(&(d, t)).copied().unwrap_or(0),
                    )
                })
            };
            let ticks = if animation.is_some() { 320 } else { ticks };
            let mut room = Vec::with_capacity(ticks as usize);
            for t in start..start + ticks {
                if t >= self.duration {
                    break;
                }
                let free = available(t);
                let add = b.extra - cost.extra.get(&t).copied().unwrap_or(0);
                let allowed = (b.limit - cost.plan.samples(t).len()).min(free + add);
                room.push((free, allowed));
            }
            let first = room[0].1;
            let mut rates = Vec::new();
            if let (Some(c), Some(m)) = (&r.pattern, animation) {
                let e = &self.emitters[i];
                let mut a = m.arrange(
                    c,
                    clip::motion::Context {
                        effect: self,
                        e,
                        rule: r,
                        rule_index: j,
                        tick,
                        start,
                        origins: &anchors,
                        room: &room,
                        slots: b.max_events.saturating_sub(cost.used),
                        work: &mut motion_work,
                    },
                )?;
                if !a.instances.is_empty() {
                    anchors = std::mem::take(&mut a.anchors);
                }
                instances = a.instances;
                requested = a.requested;
                rates = a.rates;
                short = a.short;
                outcome = a.outcome;
            } else if let Some(c) = &r.pattern {
                for quality in [Outcome::Full, Outcome::Reduced, Outcome::Outline] {
                    let need = c.rates(quality);
                    if let Some(k) =
                        crate::effect::instances::first_short(need.iter().copied(), |k| {
                            room.get(k).map(|&(_, cap)| cap / anchors.len())
                        })
                    {
                        short.get_or_insert(start + k as u32);
                        outcome = if k >= room.len() {
                            Outcome::End
                        } else {
                            Outcome::Budget
                        };
                    } else {
                        rates = need;
                        outcome = quality;
                        break;
                    }
                }
            } else {
                let mut n = count;
                for t in 0..ticks {
                    let Some(&(_, cap)) = room.get(t as usize) else {
                        short.get_or_insert(start + t);
                        outcome = Outcome::End;
                        n = 0;
                        break;
                    };
                    let allowed = cap / anchors.len();
                    if allowed < n {
                        short.get_or_insert(start + t);
                        n = allowed;
                    }
                    if n == 0 {
                        outcome = Outcome::Budget;
                        break;
                    }
                }
                if n != 0 {
                    rates = vec![n; ticks as usize];
                    if n < count {
                        outcome = Outcome::Reduced;
                    }
                }
            }
            if rates.is_empty()
                && r.flash
                && first >= anchors.len()
                && !matches!(outcome, Outcome::Threshold | Outcome::Limit)
                && anchors.len() + cost.used <= b.max_events
            {
                // A failed joint motif may still light its individual tips once.
                if let Some(src) = originals
                    && src.len() <= first
                    && src.len() + cost.used <= b.max_events
                {
                    anchors = src;
                }
                rates.push(1);
                outcome = Outcome::Flash;
            }
            let n = rates.iter().copied().max().unwrap_or(0);
            let span = rates.len() as u32;
            let multiplier = if instances.is_empty() {
                anchors.len()
            } else {
                1
            };
            total += rates.iter().sum::<usize>() * multiplier;
            ensure!(
                total <= MAX_SAMPLES,
                "二次发射采样超过五十万，请降低密度或缩短寿命"
            );
            let mut borrowed = 0;
            let mut reserved = Vec::new();
            let mut extra = 0;
            for ((t, &per), (free, _)) in (start..).zip(&rates).zip(room) {
                let per_tick = per * multiplier;
                let take = per_tick.min(free);
                if let Some(d) = donor {
                    *lent.entry((d, t)).or_default() += take;
                }
                reserved.push(take);
                borrowed += take;
                *cost.extra.entry(t).or_default() += per_tick - take;
                loads[t as usize] += per_tick - take;
                extra += per_tick - take;
            }
            if n != 0 {
                cost.used += anchors.len();
                cost.last.insert(j, tick);
            }
            cost.emit(
                &self.emitters[i],
                b,
                i,
                &mut queue,
                Batch {
                    rule: j,
                    depth,
                    tick,
                    due,
                    start,
                    anchors,
                    count: n,
                    rates,
                    inputs,
                    instances,
                    requested,
                    ticks: span,
                    outcome,
                    borrowed,
                    saved: 0,
                    reserved,
                    extra,
                    first_short: short,
                },
            )?;
        }
        for ((d, t), n) in lent {
            *self.emitters[d].relay.lent.entry(t).or_default() += n;
        }
        for (i, v) in plans {
            self.emitters[i].secondary = v.plan;
        }
        for e in &mut self.emitters {
            if let Some(book) = e.stream.as_ref().and_then(|s| s.settings.events.as_ref()) {
                e.secondary.sample_motion(book, loads);
            }
        }
        self.counts.total = loads.iter().sum();
        self.counts.peak = *loads.iter().max().unwrap();
        self.counts.events = loads.iter().filter(|&&n| n > 0).count();
        Ok(())
    }
}

impl Plan {
    // Allocate first. Suppression cannot re-open a slot or change the order
    // of callbacks. Track the last *emitted* dot in world space per instance.
    fn sample_motion(&mut self, book: &Book, loads: &mut [usize]) {
        if !book.rules.iter().any(|r| {
            r.pattern
                .as_ref()
                .and_then(|c| c.look.as_ref())
                .is_some_and(|l| l.smart)
        }) {
            return;
        }
        let mut last: BTreeMap<_, (u32, Vec3, Vec3, f64, Vec3)> = BTreeMap::new();
        for (&t, frame) in &mut self.frames {
            frame.retain(|p| {
                let b = &mut self.batches[p.batch];
                let Some(look) = book.rules[b.rule]
                    .pattern
                    .as_ref()
                    .and_then(|c| c.look.as_ref())
                    .filter(|l| l.smart)
                else {
                    return true;
                };
                let (Some(mark), Some(u)) = (p.mark, b.instances.get(p.origin)) else {
                    return true;
                };
                let key = (p.batch, p.origin, mark.layer, mark.index);
                let dir = u.pose(t).direction;
                let keep = p.protected
                    || !u.active(t + 1)
                    || last
                        .get(&key)
                        .is_none_or(|&(tick, position, heading, size, color)| {
                            let delta = minus(p.position, position);
                            let tint = minus(p.dust.color, color);
                            // Dust lifetimes are stochastic. Limit reuse to a short,
                            // conservative fraction and refresh sharp turns immediately.
                            let gap = look.max_gap.min((size * 10.) as u32).max(1);
                            let step = look.travel
                                * (1.5 - mark.weight)
                                * ((p.dust.scale / 0.5).sqrt().clamp(0.5, 1.5));
                            t == tick
                                || t - tick >= gap
                                || dot(delta, delta) >= step * step
                                || dot(heading, dir) < 0.94
                                || dot(tint, tint) > 0.04
                                || (p.dust.scale - size).abs() > 0.1
                        });
                if keep {
                    last.insert(key, (t, p.position, dir, p.dust.scale, p.dust.color));
                } else {
                    let age = (t - b.start) as usize;
                    if b.rates[age] > b.reserved[age] {
                        b.extra -= 1;
                    } else {
                        b.borrowed -= 1;
                    }
                    b.rates[age] -= 1;
                    b.saved += 1;
                    loads[t as usize] -= 1;
                }
                keep
            });
        }
        for b in &mut self.batches {
            if b.saved > 0 {
                b.count = b.rates.iter().copied().max().unwrap_or_default();
            }
        }
    }
}
