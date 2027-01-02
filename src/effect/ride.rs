//! Particle-layer parents and author-time, swept event cues. Everything is resolved before
//! the cadence and physics passes, so reducing visual density cannot move a contact.
use super::{
    Document, Emitter, LayerMap, Schedule, Vec3,
    animation::Interpolate,
    array::{cross, dot},
    valid_id, valid_vec,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};
pub mod clip;
pub mod edit;
mod instances;
pub mod modulation;
pub mod param;
mod replay;
mod socket;
pub mod visibility;
pub use super::animation::Easing;
pub use instances::{Instance, Repeat, Socket, Touchup};
pub use replay::EventBudget;
pub(super) use replay::Rows;
pub use visibility::rhythm;
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: Vec3, k: f64) -> Vec3 {
    a.map(|v| v * k)
}
fn length(v: Vec3) -> f64 {
    libm::sqrt(dot(v, v))
}
fn unit(v: Vec3) -> Option<Vec3> {
    let d = length(v);
    (d > 1e-10).then(|| mul(v, 1. / d))
}
fn yes() -> bool {
    true
}
fn one() -> f64 {
    1.
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<u32>,
    pub tick: u32,
    pub value: Vec3,
    #[serde(default)]
    pub easing: Easing,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub layer: String,
    #[serde(default)]
    pub delay: u32,
    #[serde(default)]
    pub offset: Vec3,
    #[serde(default = "yes")]
    pub rotate: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub keys: Vec<Key>,
    pub members: Vec<Member>,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub orient: bool,
    #[serde(default)]
    pub bank: f64,
    #[serde(default)]
    pub uniform: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    #[default]
    Touch,
    Leave,
    Enter,
    Exit,
    Arrive,
    Speed,
    End,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<Socket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    pub id: String,
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub kind: Trigger,
    #[serde(default)]
    pub level: f64,
    #[serde(default)]
    pub other: Option<String>,
    #[serde(default)]
    pub center: Vec3,
    #[serde(default = "one")]
    pub radius: f64,
    #[serde(default)]
    pub from: u32,
    #[serde(default)]
    pub until: Option<u32>,
    #[serde(default)]
    pub delay: u32,
    #[serde(default)]
    pub cooldown: u32,
    #[serde(default)]
    pub margin: f64,
    #[serde(default)]
    pub occurrence: u32,
    pub at: u32,
    pub anchor: Vec3,
    #[serde(default)]
    pub velocity: f64,
    #[serde(default = "yes")]
    pub enabled: bool,
}
#[derive(Clone, Copy, Debug)]
struct Pose {
    position: Vec3,
    axes: LayerMap,
}
#[derive(Clone, Debug)]
pub(super) struct Binding {
    path: Arc<[Pose]>,
    member: Member,
}
impl Binding {
    pub(super) fn at(&self, t: u32) -> (Vec3, LayerMap) {
        let p = self.path[(t.saturating_sub(self.member.delay) as usize).min(self.path.len() - 1)];
        let axes = if self.member.rotate {
            p.axes
        } else {
            LayerMap::identity()
        };
        (add(p.position, axes.vector(self.member.offset)), axes)
    }
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Hit {
    pub tick: u32,
    pub fraction: f64,
    pub position: Vec3,
    pub velocity: Vec3,
}
#[derive(Clone, Debug, Serialize)]
pub struct Cue {
    pub id: String,
    pub target: String,
    pub detected: u32,
    pub contact: Option<Hit>,
    pub start: Option<u32>,
    pub clipped: bool,
    pub active: bool,
}
#[derive(Default)]
pub struct Plan {
    clocks: super::component::Clocks,
    pub(super) report_maps: super::component::Placements,
    pub modulators: Vec<modulation::Modulator>,
    paths: BTreeMap<String, Arc<[Pose]>>,
    bindings: BTreeMap<String, Binding>,
    pub cues: Vec<Cue>,
    pub instances: Vec<Instance>,
    owners: BTreeMap<String, BTreeMap<u32, Vec<u32>>>,
    pub missing: Vec<(String, String)>,
    sockets: BTreeMap<String, Arc<[LayerMap]>>,
    pub clips: Vec<clip::Clip>,
    groups: BTreeMap<String, usize>,
}
impl Plan {
    /// Authored coordinates to the displayed component. The map is attached
    /// only after simulation. Editor gestures must invert it on commit.
    pub fn report_map(&self, id: &str) -> LayerMap {
        self.report_map_at(id, 0)
    }
    pub fn report_map_at(&self, id: &str, t: u32) -> LayerMap {
        self.report_maps
            .get(id)
            .map(|p| p.map(t))
            .unwrap_or_else(LayerMap::identity)
    }
    pub fn socket(&self, event: &str, t: u32) -> Option<LayerMap> {
        let local = *self.sockets.get(event)?.get(t as usize)?;
        Some(
            self.report_maps
                .get(event)
                .map_or(local, |m| m.map(t).compose(local)),
        )
    }
    pub fn position(&self, id: &str, t: u32) -> Option<Vec3> {
        let local = self.paths.get(id)?.get(t as usize)?.position;
        Some(
            self.report_maps
                .get(id)
                .map_or(local, |m| m.at(t).point(local)),
        )
    }
    pub fn parent(&self, track: &Track, t: u32) -> LayerMap {
        let parent = track
            .parent
            .as_ref()
            .and_then(|k| self.paths.get(k))
            .and_then(|p| p.get(t as usize))
            .map(|v| v.axes.shift(v.position))
            .unwrap_or_else(LayerMap::identity);
        self.report_maps
            .get(&track.id)
            .map_or(parent, |m| m.map(t).compose(parent))
    }
    pub(super) fn binding(&self, id: &str) -> Option<Binding> {
        self.bindings.get(id).cloned()
    }
}
impl Track {
    fn samples(&self, n: u32) -> Vec<Vec3> {
        let k = &self.keys;
        let mut p = vec![k[0].value; n as usize];
        let mut distance = vec![0.];
        for w in k.windows(2) {
            distance.push(distance.last().unwrap() + length(sub(w[1].value, w[0].value)));
        }
        let total = *distance.last().unwrap();
        let end = k.last().unwrap();
        for t in k[0].tick..end.tick {
            let (i, f) = if self.uniform && total > 1e-10 {
                let d = total * (t - k[0].tick) as f64 / (end.tick - k[0].tick) as f64;
                let i = distance
                    .partition_point(|&s| s <= d)
                    .saturating_sub(1)
                    .min(k.len() - 2);
                (
                    i,
                    (d - distance[i]) / (distance[i + 1] - distance[i]).max(1e-12),
                )
            } else {
                let i = k.partition_point(|a| a.tick <= t) - 1;
                (
                    i,
                    k[i].easing
                        .factor((t - k[i].tick) as f64 / (k[i + 1].tick - k[i].tick) as f64),
                )
            };
            p[t as usize] = k[i].value.between(k[i + 1].value, f);
        }
        p[end.tick as usize..].fill(end.value);
        p
    }
    fn poses(
        &self,
        n: u32,
        parent: Option<&[Pose]>,
        mods: &[modulation::Modulator],
        timing: Option<super::component::Timing>,
    ) -> Arc<[Pose]> {
        let mut p = self.samples(n);
        if let Some(time) = timing {
            p = (0..n).map(|t| p[time.local(t, n) as usize]).collect();
        }
        let links = modulation::links(mods, None, None, Some(&self.id));
        if !links.is_empty() {
            let first = p[0];
            for (i, q) in p.iter_mut().enumerate() {
                *q = add(
                    *q,
                    modulation::Frame::at(&links, i as u32, 0, first, None).offset,
                );
            }
        }
        let mut previous = p
            .windows(2)
            .find_map(|w| unit(sub(w[1], w[0])))
            .unwrap_or([1., 0., 0.]);
        let mut side = unit(cross(previous, [0., 1., 0.])).unwrap_or([0., 0., 1.]);
        let mut tilt = 0.;
        p.iter()
            .enumerate()
            .map(|(i, &pos)| {
                let mut axes = LayerMap::identity();
                if self.orient {
                    // Transport the lateral axis across vertical tangents, including holds and reversals.
                    let forward = unit(sub(p[(i + 1).min(n as usize - 1)], p[i.saturating_sub(1)]))
                        .unwrap_or(previous);
                    side = unit(sub(side, mul(forward, dot(forward, side))))
                        .or_else(|| unit(cross(forward, [0., 1., 0.])))
                        .unwrap_or([0., 0., 1.]);
                    let turn = cross(previous, forward)[1];
                    tilt = tilt * 0.72 + (turn * 3.).clamp(-1., 1.) * 0.28 * self.bank;
                    axes = LayerMap::basis([forward, cross(side, forward), side])
                        .compose(LayerMap::rotation([tilt, 0., 0.]));
                    previous = forward;
                }
                if let Some(frame) = parent.map(|f| f[i]) {
                    Pose {
                        position: add(frame.position, frame.axes.vector(pos)),
                        axes: frame.axes.compose(axes),
                    }
                } else {
                    Pose {
                        position: pos,
                        axes,
                    }
                }
            })
            .collect()
    }
}
fn sphere(a: Vec3, b: Vec3, r: f64, exit: bool) -> Option<f64> {
    let d = sub(b, a);
    let aa = dot(d, d);
    let h = dot(a, d);
    let c = dot(a, a) - r * r;
    if aa < 1e-18 || (!exit && c <= 0.) {
        return None;
    }
    let delta = h * h - aa * c;
    if delta < 0. {
        return None;
    }
    let f =
        (-h + if exit {
            libm::sqrt(delta)
        } else {
            -libm::sqrt(delta)
        }) / aa;
    (f > 0. && f <= 1.).then_some(f)
}
impl Response {
    fn validate(&self, n: u32) -> Result<u32> {
        use Trigger::*;
        let end = self.until.unwrap_or(n);
        ensure!(
            self.from < end
                && end <= n
                && self.at < n
                && self.delay < n
                && self.occurrence < 128
                && self.cooldown <= n
                && valid_vec(self.anchor)
                && valid_vec(self.center)
                && self.level.abs() <= 1e6
                && (self.kind != Speed || self.level > 0.)
                && (0.00001..=1e6).contains(&self.radius)
                && (0.0..=1e5).contains(&self.margin)
                && (0.0..=4.).contains(&self.velocity),
            "事件 {} 时间或空间参数超限",
            self.id
        );

        Ok(end)
    }
    fn resolve(&self, plan: &Plan, track: &Track, n: u32, path: &[Pose]) -> Result<Vec<Hit>> {
        use Trigger::*;
        let end = self.validate(n)?;
        let clock = plan.clocks.get(&track.id);
        let relative = if let Some(k) = &self.other {
            ensure!(
                matches!(self.kind, Enter | Exit) && *k != self.source,
                "两条不同轨道可以按距离触发"
            );
            Some(plan.paths.get(k).context("找不到第二条轨迹")?)
        } else {
            None
        };
        let last = track.keys.last().unwrap().tick;
        let key = match self.kind {
            End => Some(last),
            Arrive => {
                // A component's path is already on the output timeline. Find
                // the beginning of the terminal hold on the source timeline
                // before projecting that key into each playback cycle.
                let source = clock.map(|_| track.samples(n));
                let point = |i: u32| {
                    source
                        .as_ref()
                        .map_or_else(|| path[i as usize].position, |p| p[i as usize])
                };
                let finish = point(last);
                Some(
                    (track.keys[0].tick..=last)
                        .rev()
                        .take_while(|&i| length(sub(point(i), finish)) < 1e-9)
                        .last()
                        .unwrap_or(last),
                )
            }
            _ => None,
        };
        let mut hits = vec![];
        let mut next = 0;
        let mut armed = true;
        for tick in 0..n {
            // A fast clock can project an odd key onto an even sample. Test
            // a keyed event's source window against the key itself.
            let local = key.unwrap_or_else(|| clock.map_or(tick, |c| c.local(tick, n)));
            if !(self.from..end).contains(&local) || clock.is_some_and(|c| !c.active(tick, n)) {
                continue;
            }
            let reset = clock.is_some_and(|c| tick == c.start || c.crossing(tick, n));
            if reset {
                armed = true;
            }
            let i = tick as usize;
            let j = if reset { i } else { i.saturating_sub(1) };
            let a = path[j].position;
            let b = path[i].position;
            let v = sub(b, a);
            let rel = |idx: usize| {
                sub(
                    path[idx].position,
                    relative.map_or(self.center, |q| q[idx].position),
                )
            };
            let f = match self.kind {
                Touch | Leave => {
                    let sign = if self.kind == Touch { 1. } else { -1. };
                    let x = sign * (a[1] - self.level);
                    let y = sign * (b[1] - self.level);
                    if x > self.margin {
                        armed = true
                    }
                    (x > 0. && y <= 0.).then(|| x / (x - y))
                }
                Enter | Exit => {
                    let x = rel(j);
                    let exit = self.kind == Exit;
                    if (!exit && length(x) > self.radius + self.margin)
                        || (exit && {
                            let d = sub(rel(i), x);
                            let nearest = (-dot(x, d) / dot(d, d).max(1e-18)).clamp(0., 1.);
                            length(add(x, mul(d, nearest))) < self.radius - self.margin
                        })
                    {
                        armed = true
                    }
                    sphere(x, rel(i), self.radius, exit)
                }
                Speed => {
                    let last = length(sub(a, path[j.saturating_sub(1)].position));
                    if last + self.margin < self.level {
                        armed = true
                    }
                    (last < self.level && length(v) >= self.level).then_some(1.)
                }
                Arrive | End => clock
                    .map_or(tick == local, |c| c.at_key(tick, local, n))
                    .then_some(1.),
            };
            if let Some(fraction) = f
                && armed
                && tick >= next
            {
                hits.push(Hit {
                    tick,
                    fraction,
                    position: a.between(b, fraction),
                    velocity: v,
                });
                next = tick + self.cooldown;
                armed = self.margin == 0.;
            }
        }
        Ok(hits)
    }
}
fn move_layer(e: &mut Emitter, dt: i32, n: u32) -> Result<(bool, bool)> {
    let (start, end, step) = match e.schedule {
        Schedule::Once { at_tick } => {
            ensure!(at_tick < n, "响应起点越界");
            (at_tick, at_tick + 1, 1)
        }
        Schedule::Repeating {
            start_tick,
            end_tick,
            interval_ticks,
        } => {
            ensure!(
                start_tick < end_tick && end_tick <= n && interval_ticks > 0,
                "响应区间无效"
            );
            (start_tick, end_tick, interval_ticks)
        }
    };
    let first = start as i64 + dt as i64;
    let last = end as i64 + dt as i64;
    let step = step as i64;
    let next = first + ((-first).max(0) + step - 1) / step * step;
    if next >= last.min(n as i64) {
        e.enabled = false;
        return Ok((false, true));
    }
    if dt != 0 {
        e.schedule = Schedule::Repeating {
            start_tick: next as u32,
            end_tick: last.min(n as i64) as u32,
            interval_ticks: step as u32,
        };
        let valid = |x: f64| (0.0..=1.).contains(&x);
        e.transform.validate(n)?;
        e.transform.translation.shift_to(dt, n);
        e.transform.rotation_deg.shift_to(dt, n);
        e.transform.scale.shift_to(dt, n);
        for curve in [&mut e.density, &mut e.reveal] {
            curve.validate(n, "响应可见度", valid)?;
            curve.shift_to(dt, n)
        }
        if let Some(c) = &mut e.output.config {
            if let Some(v) = &mut c.color {
                v.validate(n, "响应颜色", |v| v.into_iter().all(valid))?;
                v.shift_to(dt, n);
            }
            if let Some(v) = &mut c.scale {
                v.validate(n, "响应粒径", |v| (0.01..=4.).contains(&v))?;
                v.shift_to(dt, n);
            }
        }
    }
    Ok((e.enabled, first < 0 || last > n as i64))
}
impl Plan {
    fn build(
        tracks: &[Track],
        responses: &[Response],
        n: u32,
        layers: &[Emitter],
        clips: &[clip::Clip],
        mods: &[modulation::Modulator],
        clocks: &super::component::Clocks,
    ) -> Result<Self> {
        ensure!(
            (1..=72000).contains(&n) && tracks.len() <= 64 && responses.len() <= 128,
            "轨迹、响应或时间超限"
        );
        // Bound the complete evaluation, including all dormant targets and local clocks.
        ensure!(
            (tracks.len() + responses.len() * 2) * n as usize <= 1_000_000,
            "轨道计算量过大，请减少时长或响应数量"
        );
        let mut ids = HashSet::new();
        let mut out = Self {
            clocks: clocks.clone(),
            ..Default::default()
        };
        let exists = |id: &str| layers.iter().any(|x| x.id == id);
        for r in tracks {
            ensure!(
                valid_id(&r.id) && ids.insert(&r.id) && r.label.chars().count() <= 128,
                "轨迹名重复或无效 {}",
                r.id
            );
            ensure!(
                (2..=4096).contains(&r.keys.len())
                    && r.keys.iter().all(|k| k.tick < n && valid_vec(k.value))
                    && r.keys
                        .iter()
                        .map(|k| k.uid.unwrap_or(k.tick))
                        .collect::<HashSet<_>>()
                        .len()
                        == r.keys.len()
                    && r.keys.windows(2).all(|w| w[0].tick < w[1].tick),
                "轨迹 {} 需两个以上递增的有效关键帧",
                r.id
            );
            ensure!(
                (0.0..=60.).contains(&r.bank) && r.members.len() <= 128,
                "转弯角度或成员数量超限"
            );
            ensure!(
                r.parent
                    .as_ref()
                    .is_none_or(|k| tracks.iter().any(|p| p.id == *k)),
                "父轨迹不存在"
            );
        }
        modulation::check(mods, tracks, responses, layers, clips, n)?;
        out.modulators = mods.to_vec();
        while out.paths.len() < tracks.len() {
            let before = out.paths.len();
            for r in tracks {
                if out.paths.contains_key(&r.id) {
                    continue;
                }
                let parent = match &r.parent {
                    Some(k) => {
                        let Some(path) = out.paths.get(k) else {
                            continue;
                        };
                        Some(path.as_ref())
                    }
                    None => None,
                };
                let path = r.poses(n, parent, mods, clocks.get(&r.id).copied());
                ensure!(
                    mods.is_empty() || path.iter().all(|p| valid_vec(p.position)),
                    "调制后轨迹越界"
                );
                for m in &r.members {
                    ensure!(
                        exists(&m.layer) && m.delay < n && valid_vec(m.offset),
                        "轨迹 {} 成员无效 {}",
                        r.id,
                        m.layer
                    );
                    ensure!(
                        out.bindings
                            .insert(
                                m.layer.clone(),
                                Binding {
                                    path: path.clone(),
                                    member: m.clone()
                                }
                            )
                            .is_none(),
                        "{} 已经绑定其他轨迹",
                        m.layer
                    )
                }
                out.paths.insert(r.id.clone(), path);
            }
            ensure!(before != out.paths.len(), "轨迹之间存在循环依赖");
        }
        let mut targets = HashSet::new();
        let mut work = 40_000_000usize;
        out.groups = clip::index(clips, responses)?;
        out.clips = clips.to_vec();
        // A formerly ambiguous hit can have a stamped identity in only one
        // lane. All siblings must still use it after the other hit is removed.
        let mut stamps = vec![HashSet::new(); clips.len()];
        for r in responses {
            if let (Some(&g), Some(cfg)) = (out.groups.get(&r.id), r.repeat.as_ref()) {
                stamps[g].extend(
                    cfg.edits
                        .iter()
                        .map(|e| e.key.as_str())
                        .chain(cfg.looks.keys().map(String::as_str))
                        .chain(cfg.shares.keys().map(String::as_str))
                        .chain(cfg.frozen.keys().map(String::as_str)),
                );
            }
        }
        let mut shared = BTreeMap::<usize, (String, Arc<[Hit]>)>::new();
        for e in responses {
            ensure!(valid_id(&e.id) && ids.insert(&e.id), "响应名重复或无效");
            ensure!(
                exists(&e.target)
                    && targets.insert(&e.target)
                    && !out.bindings.contains_key(&e.target),
                "响应图层 {} 缺失或已由其他轨道驱动",
                e.target
            );
            let track = tracks
                .iter()
                .find(|r| r.id == e.source)
                .context("事件来源轨迹不存在")?;
            let group = out.groups.get(&e.id).copied();
            let hits = if let Some((other, common)) = group.and_then(|g| shared.get(&g)) {
                // Only the trigger is shared. Each layer still has independent
                // delay, anchor and inherited velocity limits.
                e.validate(n)?;
                out.sockets.insert(e.id.clone(), out.sockets[other].clone());
                common.clone()
            } else {
                let points = out.register(e, track, layers, n, &mut work)?;
                let hits: Arc<[Hit]> = e
                    .resolve(
                        &out,
                        track,
                        n,
                        points.as_deref().unwrap_or(&out.paths[&e.source]),
                    )?
                    .into();
                if let Some(g) = group {
                    shared.insert(g, (e.id.clone(), hits.clone()));
                }
                hits
            };
            let detected = hits.len() as u32;
            let enabled = layers.iter().any(|l| l.id == e.target && l.enabled);
            let first = out.instances.len();
            out.admit(e, track, &hits, enabled, n, group.map(|g| &stamps[g]))?;
            let chosen = out.instances[first..]
                .iter()
                .find(|x| x.active)
                .or_else(|| out.instances.get(first));
            let contact = chosen.map(|i| i.contact);
            let start = chosen.map(|i| i.start);
            out.cues.push(Cue {
                id: e.id.clone(),
                target: e.target.clone(),
                detected,
                contact,
                start,
                active: false,
                clipped: false,
            });
        }
        Ok(out)
    }
}
pub(super) fn prepare(doc: &mut Document, clocks: &super::component::Clocks) -> Result<Plan> {
    if doc.rides.is_empty()
        && doc.responses.is_empty()
        && doc.response_clips.is_empty()
        && doc.modulators.is_empty()
    {
        return Ok(Plan::default());
    }
    let n = doc.timeline.duration_ticks;
    let mut plan = Plan::build(
        &doc.rides,
        &doc.responses,
        n,
        &doc.emitters,
        &doc.response_clips,
        &doc.modulators,
        clocks,
    )?;
    for (r, cue) in doc.responses.iter().zip(&mut plan.cues) {
        if !r.enabled {
            continue;
        }
        let e = doc
            .emitters
            .iter_mut()
            .find(|x| x.id == r.target)
            .context("响应层丢失")?;
        if r.repeat.is_some() {
            cue.active = plan.instances.iter().any(|x| x.event == r.id && x.active);
            cue.clipped = plan.instances.iter().any(|x| x.event == r.id && x.clipped);
            continue;
        }
        let Some(hit) = cue.contact else {
            e.enabled = false;
            continue;
        };
        let start = hit.tick + r.delay;
        if start >= n {
            e.enabled = false;
            cue.clipped = true;
            continue;
        }
        (cue.active, cue.clipped) = move_layer(e, start as i32 - r.at as i32, n)?;
        let shift = sub(hit.position, r.anchor);
        let path = (0..n)
            .map(|tick| Pose {
                position: add(
                    shift,
                    mul(hit.velocity, r.velocity * tick.saturating_sub(start) as f64),
                ),
                axes: LayerMap::identity(),
            })
            .collect::<Arc<[_]>>();
        plan.bindings.insert(
            e.id.clone(),
            Binding {
                path,
                member: Member {
                    delay: 0,
                    offset: [0.; 3],
                    layer: e.id.clone(),
                    rotate: false,
                },
            },
        );
    }
    for c in &plan.cues {
        if let Some(x) = plan
            .instances
            .iter_mut()
            .find(|x| x.event == c.id && Some(x.contact) == c.contact)
        {
            x.active = c.active;
            if !x.active {
                x.clipped = c.clipped;
            }
        }
    }
    Ok(plan)
}
pub fn inspect(document: &serde_json::Value) -> Result<Plan> {
    if document.get("components").is_some()
        || document["responses"]
            .as_array()
            .is_some_and(|a| a.iter().any(|r| r["repeat"].is_object()))
    {
        return Ok(super::Effect::parse(&serde_json::to_vec(document)?)?.ride_plan);
    }
    prepare(
        &mut serde_json::from_value(document.clone())?,
        &Default::default(),
    )
}
