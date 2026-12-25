//! A final spatial pass over baked guides. Slot identity is fixed at compile time,
//! never recomputed from the survivors of a frame.
mod sequence;
use super::behavior::Behavior;
use super::dynamics::Trace;
use super::*;
use crate::effect::geometry::lerp;
use anyhow::Context;
pub use sequence::{
    Departure, DepartureMode, DepartureOrder, DepartureReport, Ease, HoldReport, Key, Link,
    Mapping, Motion, RelayMode, RelayPlan, RelayPoint, RelayStatus, Stage, Stay, TimingMark, Track,
};
use std::collections::BTreeMap;

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Point,
    #[default]
    Ring,
    Arc,
    Helix,
    Sphere,
    Petal,
    Path,
    Layer,
}
#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Order {
    Birth,
    #[default]
    Spread,
    Nearest,
    Color,
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Formation {
    pub track: Option<Track>,
    pub shape: Shape,
    order: Order,
    slots: usize,
    pub reverse: bool,
    pub radius: f64,
    pub tilt: f64,
    pub yaw: f64,
    pub roll: f64,
    pub phase: f64,
    pub span: f64,
    petals: u32,
    height: f64,
    turns: f64,
    pub points: Vec<Vec3>,
    pub layer: String,
    pub direct: bool,
    pub approach: u32,
    pub delay: u32,
    pub expand: u32,
    pub spin: f64,
    pub spin_start: u32,
    hold: u32,
    collapse: u32,
    scatter: f64,
    lift: f64,
    bob: f64,
}
impl Default for Formation {
    fn default() -> Self {
        Self {
            track: None,
            shape: Shape::Ring,
            order: Order::Spread,
            slots: 0,
            reverse: false,
            radius: 1.,
            tilt: 0.,
            yaw: 0.,
            roll: 0.,
            phase: 0.,
            span: 180.,
            petals: 6,
            height: 2.,
            turns: 2.,
            points: vec![],
            layer: String::new(),
            direct: false,
            approach: 12,
            delay: 0,
            expand: 4,
            spin: 0.,
            spin_start: 0,
            hold: 8,
            collapse: 0,
            scatter: 0.,
            lift: 0.,
            bob: 0.,
        }
    }
}
fn smooth(v: f64) -> f64 {
    let u = v.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
impl Formation {
    pub(super) fn validate(&self) -> Result<()> {
        if let Some(t) = &self.track {
            t.validate()?;
        }
        ensure!(
            self.slots <= 16384
                && (0.0..=1000.).contains(&self.radius)
                && [self.tilt, self.yaw, self.roll, self.phase, self.spin]
                    .iter()
                    .all(|v| v.abs() <= 360.)
                && (1.0..=360.).contains(&self.span)
                && (2..=32).contains(&self.petals)
                && self.height.abs() <= 1000.
                && (0.1..=32.).contains(&self.turns)
                && self.points.len() <= 128
                && self.points.iter().flatten().all(|x| x.abs() <= 1000.)
                && (1..=80).contains(&self.approach)
                && (1..=80).contains(&self.expand)
                && [self.hold, self.delay, self.collapse, self.spin_start]
                    .iter()
                    .all(|v| *v <= 80)
                && [self.scatter, self.lift, self.bob]
                    .iter()
                    .all(|v| v.abs() <= 100.),
            "编队几何或到达动作越界"
        );
        ensure!(
            self.shape != Shape::Layer || crate::effect::valid_id(&self.layer),
            "请选择有效目标图层"
        );
        ensure!(
            self.shape != Shape::Path
                || (self.points.len() >= 2
                    && self
                        .points
                        .windows(2)
                        .all(|v| tempo::distance(v[0], v[1]) > 1e-8)),
            "编队折线需至少两个相邻不重复的点"
        );
        Ok(())
    }
    pub fn orient(&self, p: Vec3) -> Vec3 {
        LayerMap::rotation([self.tilt, self.yaw, self.roll]).vector(p)
    }
    /// Unit samples also drive the viewport outline and edit handles.
    pub fn local(&self, u: f64) -> Vec3 {
        let u = if self.reverse { 1. - u } else { u };
        let angle = match self.shape {
            Shape::Arc => self.span.to_radians() * (u - 0.5),
            Shape::Helix => TAU * self.turns * u,
            _ => TAU * u,
        };
        let (s, c) = libm::sincos(angle);
        match self.shape {
            Shape::Point | Shape::Layer => [0.; 3],
            Shape::Helix => [c, s, self.height * (u - 0.5)],
            Shape::Petal => scale(
                [c, s, 0.],
                0.69 + 0.31 * libm::cos(angle * self.petals as f64),
            ),
            Shape::Path => {
                let mut d = u * self
                    .points
                    .windows(2)
                    .map(|v| tempo::distance(v[0], v[1]))
                    .sum::<f64>();
                for v in self.points.windows(2) {
                    let l = tempo::distance(v[0], v[1]);
                    if d <= l && l > 0. {
                        return lerp(v[0], v[1], d / l);
                    }
                    d -= l
                }
                self.points.last().copied().unwrap_or_default()
            }
            _ => [c, s, 0.],
        }
    }
    pub fn outline(&self, u: f64) -> Vec3 {
        self.orient(scale(
            rotate(self.local(u), [0., 0., 1.], self.phase.to_radians()),
            self.radius,
        ))
    }
    fn sample(&self, i: usize, n: usize) -> Vec3 {
        if self.shape == Shape::Sphere {
            let k = if self.reverse { n - 1 - i } else { i };
            let y = 1. - (2 * k + 1) as f64 / n as f64;
            let r = libm::sqrt(1. - y * y);
            let (s, c) = libm::sincos(2.399963229728653 * k as f64);
            return [c * r, y, s * r];
        }
        let open = matches!(self.shape, Shape::Path | Shape::Helix | Shape::Arc)
            && !(self.shape == Shape::Arc && self.span == 360.);
        self.local(if open && n == 1 {
            0.5
        } else {
            i as f64 / (n - usize::from(open)) as f64
        })
    }
    fn ready(&self) -> u32 {
        if self.direct {
            0
        } else {
            self.delay + self.expand
        }
    }
    fn pose(&self, p: Vec3, age: u32) -> Vec3 {
        let since = age.saturating_sub(self.ready() + self.hold);
        let k = if self.collapse == 0 {
            0.
        } else {
            smooth(since as f64 / self.collapse as f64)
        };
        let angle = self.phase + self.spin * age.saturating_sub(self.spin_start) as f64;
        let v = self.orient(rotate(p, [0., 0., 1.], angle.to_radians()));
        let radius = self.radius * (1. - k) + self.scatter * k;
        plus(
            scale(v, radius),
            [
                0.,
                self.lift * age as f64 + self.bob * libm::sin(age as f64 * TAU / 24.),
                0.,
            ],
        )
    }
}
pub(super) struct Slot {
    pub(super) op: usize,
    pub(super) due: u32,
    pub(super) index: usize,
    count: usize,
    center: Vec3,
    first: u32,
    delta: Vec<Vec3>,
    stages: Vec<sequence::Mark>,
    guide_start: u32,
}
impl Slot {
    pub(super) fn shift(&self, i: usize) -> Vec3 {
        self.delta.get(i).copied().unwrap_or_default()
    }
}
struct Member {
    birth: u32,
    ordinal: usize,
    start: u32,
    due: u32,
    center: Vec3,
    from: Vec3,
    color: Vec3,
}
fn step(n: usize) -> usize {
    let mut j = (n as f64 * 0.382).round().max(1.) as usize;
    loop {
        let (mut x, mut y) = (j, n);
        while y != 0 {
            (x, y) = (y, x % y)
        }
        if x == 1 {
            return j;
        }
        j += 1;
    }
}
struct Target<'a> {
    effect: &'a Effect,
    layer: Option<&'a EmitterIR>,
    f: &'a Formation,
}
impl Target<'_> {
    fn vector(&self, i: usize, n: usize, t: u32, center: Vec3) -> Vec3 {
        let Some(e) = self.layer else {
            return self.f.sample(i, n);
        };
        // Sample the material, never the dependent particle stream. This also
        // allows a surface to receive particles released from itself.
        let len = e.geometry.samples.len();
        let size = len * e.placement.copies() as usize;
        let slot = (if self.f.reverse { n - 1 - i } else { i }) * size / n;
        let idx = slot % len;
        let map = e
            .placement
            .at(t, self.effect.parents.at(e.group, t))
            .map((slot / len) as u32)
            .0;
        let p = e.local_point(t, e.geometry.order.get(idx).copied().unwrap_or(idx));
        minus(plus(map.point(p), self.effect.offset(t)), center)
    }
    fn assign(&self, row: &Member, tr: &mut Trace, op: usize, index: usize, n: usize) {
        let f = self.f;
        let approach = f.approach.min(row.due - row.birth - row.start);
        let mut delta = vec![[0.; 3]; tr.path.len()];
        let start = if f.direct {
            row.due - approach
        } else {
            row.due
        };
        let end = tr.path.len() as u32 + row.birth;
        let base = self.vector(index, n, row.due, row.center);
        for tick in start..end {
            let k = (tick - row.birth) as usize;
            let age = tick.saturating_sub(row.due);
            let v = if self.layer.is_some() && age > 0 {
                self.vector(index, n, tick, row.center)
            } else {
                base
            };
            let target = f.pose(v, age);
            let shift = if f.direct {
                // Blend the incoming guide into its slot; preserve steering
                // error at the scheduled arrival rather than hiding a miss.
                if tick < row.due {
                    let u = (row.due - tick) as f64 / approach as f64;
                    scale(
                        minus(plus(row.center, target), tr.path[k]),
                        1. - u * u * u * u,
                    )
                } else {
                    target
                }
            } else {
                scale(
                    target,
                    smooth(age.saturating_sub(f.delay) as f64 / f.expand as f64),
                )
            };
            delta[k] = shift;
            tr.path[k] = plus(tr.path[k], shift);
        }
        tr.slot = Some(Box::new(Slot {
            op,
            due: row.due,
            index,
            count: n,
            center: row.center,
            first: start,
            delta,
            stages: Vec::new(),
            guide_start: row.birth + row.start,
        }));
    }
    fn distribute(
        &self,
        mut rows: Vec<Member>,
        batches: &mut BTreeMap<u32, Vec<Trace>>,
        op: usize,
    ) -> Result<()> {
        let f = self.f;
        let n = if f.slots == 0 { rows.len() } else { f.slots };
        let stride = step(n);
        if f.order == Order::Color {
            rows.sort_by(|a, b| {
                a.color
                    .partial_cmp(&b.color)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        let mut free = vec![];
        if f.order == Order::Nearest {
            ensure!(
                n <= 512,
                "就近分配每组上限 512 点，可改用均匀或设置循环位置数"
            );
            free = (0..n).map(|i| (i, [0.; 3])).collect();
        }
        let mut cached_frame = None;
        for (i, r) in rows.iter().enumerate() {
            let index = match f.order {
                Order::Spread => (i * stride) % n,
                Order::Nearest => {
                    // Rolling slots can span multiple beats and relative origins.
                    let frame = self.layer.map(|_| (r.due, r.center));
                    if cached_frame != Some(frame) {
                        for (index, point) in &mut free {
                            *point = f.pose(self.vector(*index, n, r.due, r.center), 0);
                        }
                        cached_frame = Some(frame);
                    }
                    let at = free
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let dist = |p| {
                                let v = minus(plus(r.center, p), r.from);
                                dot(v, v)
                            };
                            dist(a.1).total_cmp(&dist(b.1)).then(a.0.cmp(&b.0))
                        })
                        .unwrap()
                        .0;
                    free.swap_remove(at).0
                }
                _ => i,
            };
            let tr = &mut batches.get_mut(&r.birth).unwrap()[r.ordinal];
            self.assign(r, tr, op, index, n)
        }
        if let Some(track) = &f.track {
            track.plan(self.effect, &rows, batches, n)?;
        }
        Ok(())
    }
}
impl Effect {
    pub(in crate::effect) fn prepare_formations(&self) -> Result<()> {
        let mut work = sequence::Budget::default();
        for e in &self.emitters {
            let Some(s) = &e.stream else { continue };
            let Some((op, b, f)) = active(s) else {
                continue;
            };
            if s.settings.mode == Mode::Native {
                continue;
            }
            let Some(cache) = &s.dynamic else { continue };
            let layer = if f.shape == Shape::Layer {
                Some(
                    self.emitters
                        .iter()
                        .find(|a| {
                            a.id == f.layer
                                && a.parent_surface.is_none()
                                && a.path.is_none()
                                && !a.geometry.samples.is_empty()
                        })
                        .with_context(|| format!("编队目标 {} 缺失、停用或不支持取样", f.layer))?,
                )
            } else {
                None
            };
            let target = Target {
                effect: self,
                layer,
                f,
            };
            if let Some(track) = &f.track {
                track.check_targets(self)?;
            }
            let mut batches = BTreeMap::new();
            let mut waves: BTreeMap<u32, Vec<Member>> = BTreeMap::new();
            let mut serial = 0u32;
            for t in 0..self.duration {
                if s.amount(t) == 0 {
                    continue;
                }
                let mut batch = Vec::with_capacity(s.amount(t));
                self.shots(e, s, t, usize::MAX, |shot| {
                    let path = self.trace(s, &shot, t);
                    let life = shot.traits.ticks;
                    let (start, end) = b.window_at(life, t);
                    if let Some(&anchor) = path.get(start as usize) {
                        let due = if b.tempo.is_some() {
                            tempo::Clock::new(b, anchor, t, life).due
                        } else if b.percent {
                            t + (end + 1).min(life.saturating_sub(1))
                        } else {
                            t + end + 1
                        };
                        if due > t + start && due <= t + end + 1 && due < t + path.len() as u32 {
                            let wave = if f.slots == 0 {
                                due
                            } else {
                                serial / f.slots as u32
                            };
                            let color = s.settings.life().map_or_else(
                                || shot.color.unwrap_or_else(|| e.appearance.color.at(t)),
                                |l| l.color.at(0),
                            );
                            waves.entry(wave).or_default().push(Member {
                                birth: t,
                                ordinal: batch.len(),
                                start,
                                due,
                                center: b.guide(anchor, 1.),
                                from: anchor,
                                color,
                            });
                            serial += 1;
                        }
                    }
                    batch.push(Trace {
                        path,
                        shot,
                        slot: None,
                    })
                });
                batches.insert(t, batch);
            }
            for rows in waves.into_values() {
                if let Some(track) = &f.track {
                    work.reserve(track, rows.len(), f.slots)?;
                }
                target.distribute(rows, &mut batches, op)?
            }
            for (t, batch) in batches {
                ensure!(
                    cache.batches[t as usize].set(batch).is_ok(),
                    "编队初始化顺序错误"
                )
            }
        }
        Ok(())
    }
}
pub(super) fn active(s: &Stream) -> Option<(usize, &Behavior, &Formation)> {
    s.settings.behaviors.iter().enumerate().find_map(|(i, b)| {
        if b.enabled {
            Some((i, b, b.formation.as_ref()?))
        } else {
            None
        }
    })
}

#[derive(Debug, Default)]
pub struct Report {
    pub total: usize,
    pub assigned: usize,
    pub short: usize,
    pub cut: usize,
    pub no_tail: usize,
    pub first_short: Option<(u32, usize, u32)>,
    pub peak_step: f64,
    pub peak: Option<(u32, usize, u32)>,
    pub beats: BTreeMap<u32, usize>,
}
#[derive(Debug, Clone)]
pub struct MemberView {
    pub birth: u32,
    pub ordinal: usize,
    pub index: usize,
    pub count: usize,
    pub due: u32,
    pub remaining: u32,
    pub center: Vec3,
    pub at: Vec3,
    pub destination: Vec3,
    pub step: f64,
    pub nearest: f64,
}
#[derive(Debug, Default)]
pub struct Density {
    pub points: Vec<MemberView>,
    pub total: usize,
    pub close: usize,
    pub coincident: usize,
    pub min: f64,
    pub max: f64,
}
impl Density {
    pub fn limited(&self) -> bool {
        self.points.len() < self.total
    }
    // Count affected members (not the quadratic number of pairs). Ignoring
    // self makes the nearest-neighbour range meaningful in sparse frames.
    fn distances(&mut self, spacing: f64) {
        if self.points.len() < 2 {
            return;
        }
        for i in 0..self.points.len() {
            let (before, after) = self.points.split_at_mut(i);
            let a = &mut after[0];
            for b in before {
                let d = tempo::distance(a.at, b.at);
                a.nearest = a.nearest.min(d);
                b.nearest = b.nearest.min(d)
            }
        }
        self.min = f64::INFINITY;
        for m in &self.points {
            self.min = self.min.min(m.nearest);
            self.max = self.max.max(m.nearest);
            self.coincident += usize::from(m.nearest <= 0.001);
            self.close += usize::from(m.nearest < spacing);
        }
    }
}
impl Effect {
    /// Summaries are shared by scrubbing, heat maps and the inspector.
    pub fn formation_report(&self, id: &str) -> Option<&Report> {
        let e = self.emitters.iter().find(|e| e.id == id)?;
        let s = e.stream.as_ref()?;
        let (_, _, f) = active(s)?;
        let cache = s.dynamic.as_ref()?;
        Some(cache.report.get_or_init(|| {
            let mut report = Report::default();
            for (birth, batch) in cache.batches.iter().enumerate() {
                let Some(batch) = batch.get() else { continue };
                let t = birth as u32;
                for (k, tr) in batch.iter().enumerate() {
                    report.total += 1;
                    let Some(slot) = &tr.slot else {
                        report.cut += 1;
                        continue;
                    };
                    report.assigned += 1;
                    *report.beats.entry(slot.due).or_default() += 1;
                    let end = t + tr.path.len() as u32 - 1;
                    if end == slot.due {
                        report.no_tail += 1
                    }
                    if end - slot.due < f.ready() {
                        report.short += 1;
                        report.first_short.get_or_insert((t, k, slot.due));
                    }
                    for (age, pair) in tr.path.windows(2).enumerate() {
                        let now = t + age as u32 + 1;
                        let step = tempo::distance(pair[0], pair[1]);
                        if step > report.peak_step {
                            report.peak_step = step;
                            report.peak = Some((t, k, now));
                        }
                    }
                }
            }
            report
        }))
    }
    /// id=None compares coincident streams in the same instance space.
    pub fn formation_density(&self, id: Option<&str>, t: u32, spacing: f64) -> Density {
        let mut d = Density::default();
        if t >= self.duration {
            return d;
        }
        for e in &self.emitters {
            if id.is_some_and(|key| key != e.id) {
                continue;
            }
            let Some(s) = &e.stream else { continue };
            let Some((_, _, f)) = active(s) else { continue };
            let Some(c) = &s.dynamic else { continue };
            for b in s.first(t)..=t {
                let Some(batch) = c.batches[b as usize].get() else {
                    continue;
                };
                let age = (t - b) as usize;
                for (ordinal, tr) in batch.iter().enumerate() {
                    let Some(x) = &tr.slot else { continue };
                    if t < x.first || age >= tr.path.len() {
                        continue;
                    }
                    d.total += 1;
                    if d.points.len() >= 512 {
                        continue;
                    }
                    let at = tr.path[age];
                    let dest = x
                        .stages
                        .iter()
                        .find(|m| m.tick >= t as i32)
                        .or_else(|| x.stages.last())
                        .map_or((x.due + f.ready() - b) as usize, |m| {
                            (m.tick - b as i32).max(0) as usize
                        });
                    d.points.push(MemberView {
                        birth: b,
                        ordinal,
                        index: x.index,
                        count: x.count,
                        due: x.due,
                        remaining: (tr.path.len() - 1 - age) as u32,
                        center: x.center,
                        at,
                        destination: tr
                            .path
                            .get(dest)
                            .copied()
                            .unwrap_or_else(|| *tr.path.last().unwrap()),
                        step: tempo::distance(tr.path[age.saturating_sub(1)], at),
                        nearest: f64::INFINITY,
                    });
                }
            }
            // Relays keep the provenance of their original trace for picking.
            for p in self
                .stay_points(&e.id, t)
                .iter()
                .filter(|p| matches!(p.status, RelayStatus::Borrowed | RelayStatus::Extra))
            {
                d.total += 1;
                if d.points.len() >= 512 {
                    continue;
                }
                let slot = c.batches[p.birth as usize].get().unwrap()[p.ordinal]
                    .slot
                    .as_ref()
                    .unwrap();
                d.points.push(MemberView {
                    birth: p.birth,
                    ordinal: p.ordinal,
                    index: p.index,
                    count: slot.count,
                    due: p.due,
                    remaining: 0,
                    center: slot.center,
                    at: p.position,
                    destination: p.position,
                    step: 0.,
                    nearest: f64::INFINITY,
                });
            }
        }
        d.distances(spacing);
        d
    }
    pub fn formation_outline(&self, id: &str, t: u32, center: Vec3) -> Vec<Vec3> {
        let Some(e) = self.emitters.iter().find(|e| e.id == id) else {
            return vec![];
        };
        let Some((_, _, f)) = e.stream.as_ref().and_then(active) else {
            return vec![];
        };
        self.pose_outline(f, t, center)
    }
    pub fn pose_outline(&self, f: &Formation, t: u32, center: Vec3) -> Vec<Vec3> {
        let layer = self
            .emitters
            .iter()
            .find(|a| f.shape == Shape::Layer && a.id == f.layer && !a.geometry.samples.is_empty());
        if t >= self.duration || (f.shape == Shape::Layer && layer.is_none()) {
            return vec![];
        }
        let target = Target {
            effect: self,
            layer,
            f,
        };
        (0..128)
            .map(|i| plus(center, f.pose(target.vector(i, 128, t, center), 0)))
            .collect()
    }
}
