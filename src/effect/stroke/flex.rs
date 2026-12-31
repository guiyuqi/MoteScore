//! Fixed rest-arc coordinates. Flexion, attachment and release are solved
//! before cadence selection. No particle index or display budget is an input.
use super::*;
use crate::effect::{Emitter, EmitterIR, LayerMap, Parents, Source};
use anyhow::Context;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bend {
    pub tick: u32,
    pub delta: Vec3,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Flex {
    pub keys: Vec<Bend>,
    pub pin: f64,
    pub weight: f64,
    pub delay: u32,
    pub rebound: f64,
    pub length: f64,
}
impl Default for Flex {
    fn default() -> Self {
        Self {
            keys: vec![],
            pin: 0.,
            weight: 1.,
            delay: 0,
            rebound: 0.,
            length: 0.,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bind {
    pub parent: String,
    pub arc: f64,
    pub offset: Vec3,
    pub angle: f64,
    pub scale: f64,
    pub tangent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<ReleaseCue>,
    pub inherit: f64,
    pub gravity: Vec3,
    pub spin: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub master: Option<String>,
}
impl Default for Bind {
    fn default() -> Self {
        Self {
            parent: String::new(),
            arc: 0.5,
            offset: [0.; 3],
            angle: 0.,
            scale: 1.,
            tangent: true,
            release: None,
            cue: None,
            inherit: 1.,
            gravity: [0., -0.001, 0.],
            spin: 0.,
            master: None,
        }
    }
}
impl Stroke {
    pub(super) fn validate_flex(&self, d: u32) -> Result<()> {
        if let Some(f) = &self.flex {
            ensure!(
                !self.closed
                    && f.keys.len() <= 512
                    && f.keys.windows(2).all(|k| k[0].tick < k[1].tick)
                    && f.keys
                        .iter()
                        .all(|k| k.tick < d && k.delta.iter().all(|x| x.abs() <= 128.))
                    && (0.0..=0.95).contains(&f.pin)
                    && f.delay <= 120
                    && [f.weight, f.rebound, f.length]
                        .iter()
                        .all(|v| (0.0..=1.).contains(v)),
                "柔性需要开放笔触、按刻递增的关键帧及有效的固定范围和权重"
            );
        }
        if let Some(b) = &self.bind {
            ensure!(
                !b.parent.is_empty()
                    && (0.0..=1.).contains(&b.arc)
                    && (0.01..=20.).contains(&b.scale)
                    && b.angle.abs() <= 3600.
                    && b.spin.abs() <= 360.
                    && (0.0..=2.).contains(&b.inherit)
                    && b.offset.iter().all(|v| v.abs() <= 1024.)
                    && b.gravity.iter().all(|v| v.abs() <= 1.)
                    && (b.release.is_none() || b.cue.is_none())
                    && b.release.is_none_or(|t| t < d),
                "挂接位置、缩放、角度、离枝时间或速度无效"
            );
        }
        Ok(())
    }
    pub fn copy_shape(&mut self, from: &Stroke) {
        let shift = sub(self.points[0], from.points[0]);
        self.points = from.points.iter().map(|p| add(*p, shift)).collect();
        self.closed = from.closed;
        self.fill = from.fill;
        self.smooth = from.smooth;
        self.normal = from.normal;
        self.style.width.clone_from(&from.style.width);
    }
}
const N: usize = 32;
pub(super) fn curve(keys: &[Bend], t: f64, rebound: f64, gain: f64) -> Vec3 {
    let i = keys.partition_point(|k| k.tick as f64 <= t);
    if i == 0 {
        return [0.; 3];
    }
    let a = &keys[i - 1];
    let Some(b) = keys.get(i) else {
        return mul(a.delta, gain);
    };
    let u = (t - a.tick as f64) / (b.tick - a.tick) as f64;
    let ease = u * u * (3. - 2. * u);
    let swing =
        rebound * 0.65 * libm::sin(std::f64::consts::PI * u).powi(2) * libm::sin(TAU * (u - 0.5));
    lerp(mul(a.delta, gain), mul(b.delta, gain), ease + swing)
}
impl Flex {
    /// The authored key time is the tip time. Sections nearer the pinned root lead it.
    pub fn value(&self, t: f64) -> Vec3 {
        curve(&self.keys, t, self.rebound, 1.)
    }
    pub fn set(&mut self, tick: u32, delta: Vec3) {
        motion::set_key(&mut self.keys, tick, delta);
    }
    fn frame(
        &self,
        rest: &[Vec3; N + 1],
        t: u32,
        sample: &mut impl FnMut(u32, f64, f64, Vec3) -> Result<Vec3>,
    ) -> Result<[Vec3; N + 1]> {
        let mut result = [[0.; 3]; N + 1];
        let mut prev = [0.; 3];
        for i in 1..=N {
            let u = i as f64 / N as f64;
            let time = t as f64 + (1. - u) * self.delay as f64;
            let arc = self.pin + u * (1. - self.pin);
            let target = mul(
                add(self.value(time), sample(t, arc, time, rest[i])?),
                self.weight * u * u,
            );
            ensure!(
                target.iter().all(|x| x.is_finite() && x.abs() <= 16384.),
                "动作位移超出可用范围，请降低权重或检查图层缩放"
            );
            let step = sub(rest[i], rest[i - 1]);
            let displaced = add(step, sub(target, prev));
            let corrected = if dot(displaced, displaced) < 1e-18 {
                step
            } else {
                mul(unit(displaced), distance(rest[i], rest[i - 1]))
            };
            result[i] = add(
                result[i - 1],
                lerp(sub(target, prev), sub(corrected, step), self.length),
            );
            prev = target;
        }
        Ok(result)
    }
}
pub(super) struct Field {
    pin: f64,
    frames: Vec<[Vec3; N + 1]>,
}
impl Field {
    pub(super) fn new(f: &Flex, path: &Path, range: std::ops::Range<u32>) -> Result<Self> {
        Self::solve(f, path, range, |_, _, _, _| Ok([0.; 3]))
    }
    pub(super) fn solve(
        f: &Flex,
        path: &Path,
        range: std::ops::Range<u32>,
        mut sample: impl FnMut(u32, f64, f64, Vec3) -> Result<Vec3>,
    ) -> Result<Self> {
        let rest = std::array::from_fn(|i| path.at(f.pin + (1. - f.pin) * i as f64 / N as f64));
        Ok(Self {
            pin: f.pin,
            frames: range
                .map(|t| f.frame(&rest, t, &mut sample))
                .collect::<Result<Vec<_>>>()?,
        })
    }
    pub(super) fn at(&self, t: usize, s: f64) -> Vec3 {
        let u = ((s - self.pin) / (1. - self.pin)).clamp(0., 1.) * N as f64;
        let i = (u as usize).min(N - 1);
        let row = &self.frames[t];
        lerp(row[i], row[i + 1], u - i as f64)
    }
}
impl Baked {
    pub(super) fn pose(&self, p: Vec3, s: f64, t: u32) -> Vec3 {
        let p = self.wind.apply(p, s, t, self.closed);
        if let Some(f) = &self.flex {
            add(p, f.at(t as usize, s))
        } else {
            p
        }
    }
    pub(super) fn anchor(&self, t: u32, s: f64) -> Vec3 {
        self.pose(self.path.at(s), s, t)
    }
    fn pin_nearest(&mut self, s: f64) {
        if let Some((i, _)) = self
            .samples
            .iter()
            .enumerate()
            .filter(|(i, m)| m.enabled && self.ids[*i] < 8192)
            .min_by(|(_, a), (_, b)| (a.s - s).abs().total_cmp(&(b.s - s).abs()))
        {
            self.samples[i].pin = true;
        }
    }
}
/// A pose at the first copy, before emission thinning. The tip displacement
/// excludes translation/rotation of the whole plant and motion of its parent.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StrokePose {
    pub tick: u32,
    pub root: Vec3,
    pub tip: Vec3,
    pub rest_tip: Vec3,
    pub bend: f64,
}

impl crate::effect::Effect {
    /// Read several frames from an already solved stroke. No per-particle work
    /// and no rescanning the entire layer list at each marker.
    pub fn stroke_trace(&self, id: &str, ticks: &[u32]) -> Option<Vec<StrokePose>> {
        if ticks.len() > 4096 || ticks.iter().any(|&t| t >= self.duration) {
            return None;
        }
        let layer = self.emitters.iter().find(|e| e.id == id)?;
        let pen = layer.geometry.stroke.as_ref()?;
        if !pen.frames.is_empty() {
            return None;
        }
        let rest = pen.path.at(1.);
        Some(
            ticks
                .iter()
                .map(|&t| {
                    let map =
                        crate::effect::kinematics::world(layer, &self.parents, &self.offsets, 0, t)
                            .0;
                    let root = map.point(pen.anchor(t, 0.));
                    let tip = map.point(pen.anchor(t, 1.));
                    let rest_tip = map.point(rest);
                    StrokePose {
                        tick: t,
                        root,
                        tip,
                        rest_tip,
                        bend: distance(tip, rest_tip),
                    }
                })
                .collect(),
        )
    }

    /// Equally spaced in rest arc, in the layer's local coordinates. This uses
    /// resolved master geometry and the compiled field, even between emissions.
    pub fn stroke_line(&self, id: &str, tick: u32, count: usize) -> Option<Vec<Vec3>> {
        if tick >= self.duration || !(2..=16384).contains(&count) {
            return None;
        }
        let pen = self
            .emitters
            .iter()
            .find(|e| e.id == id)?
            .geometry
            .stroke
            .as_ref()?;
        if !pen.frames.is_empty() {
            return None;
        }
        Some(
            (0..count)
                .map(|i| pen.anchor(tick, i as f64 / (count - 1) as f64))
                .collect(),
        )
    }

    /// Last attached tick after named markers, instance timing and wind have been solved.
    pub fn stroke_release(&self, id: &str) -> Option<u32> {
        self.attachments
            .iter()
            .find(|(key, _)| key == id)?
            .1
            .release
    }
    /// Undeformed world position used to evaluate a drive's spatial clock.
    pub fn stroke_rest(&self, id: &str, tick: u32, arc: f64) -> Option<Vec3> {
        if tick >= self.duration || !(0.0..=1.).contains(&arc) {
            return None;
        }
        let pen = self
            .emitters
            .iter()
            .find(|e| e.id == id)?
            .geometry
            .stroke
            .as_ref()?;
        if !pen.frames.is_empty() {
            return None;
        }
        Some(self.layer_map(id, tick)?.point(pen.path.at(arc)))
    }

    /// Geometric socket before any sampling, including the effect's motion.
    pub fn stroke_anchor(&self, id: &str, tick: u32, arc: f64) -> Option<Vec3> {
        if tick >= self.duration || !(0.0..=1.).contains(&arc) {
            return None;
        }
        let pen = self
            .emitters
            .iter()
            .find(|e| e.id == id)?
            .geometry
            .stroke
            .as_ref()?;
        if !pen.frames.is_empty() {
            return None;
        }
        Some(self.layer_map(id, tick)?.point(pen.anchor(tick, arc)))
    }
}
pub(in crate::effect) type Links = Vec<(String, Bind)>;
pub(in crate::effect) fn resolve(
    layers: &mut [Emitter],
    duration: u32,
    gestures: &mut motion::Bank<'_>,
) -> Result<Links> {
    let mut pens = BTreeMap::new();
    let mut pending = BTreeMap::new();
    let mut cost = 0usize;
    for (i, e) in layers.iter().enumerate() {
        if let Source::Generator { kind, settings } = &e.source
            && kind == "ink_stroke"
        {
            let pen: Stroke = serde_json::from_value(settings.clone())?;
            pen.validate(duration)?;
            gestures.register(&e.id, &pen, duration)?;
            cost += duration as usize
                * (usize::from(pen.flex.is_some() || !pen.drives.is_empty()) * 4
                    + usize::from(pen.bind.is_some()));
            ensure!(cost <= 600_000, "柔性与挂接缓存超限，请减少时长或关联数量");
            if let Some(b) = &pen.bind {
                pending.insert(e.id.clone(), (i, b.clone()));
            }
            ensure!(pens.insert(e.id.clone(), pen).is_none(), "重复笔触 ID");
        }
    }
    let mut links = vec![];
    while !pending.is_empty() {
        let id = pending
            .iter()
            .find(|(_, (_, b))| {
                !pending.contains_key(&b.parent)
                    && b.master.as_ref().is_none_or(|m| !pending.contains_key(m))
            })
            .map(|(id, _)| id.clone())
            .context("笔触挂接或母版存在循环引用")?;
        let (i, b) = pending.remove(&id).unwrap();
        let parent = pens
            .get(&b.parent)
            .with_context(|| format!("{id} 找不到父笔触 {}", b.parent))?;
        ensure!(
            parent.rig.is_none() && pens[&id].rig.is_none(),
            "骨架笔触请使用骨架挂点"
        );
        if let Some(m) = &b.master {
            let template = pens
                .get(m)
                .with_context(|| format!("找不到母版 {m}"))?
                .clone();
            let pen = pens.get_mut(&id).unwrap();
            pen.copy_shape(&template);
            pen.validate(duration)?;
            if let Source::Generator { settings, .. } = &mut layers[i].source {
                *settings = serde_json::to_value(&*pen)?;
            }
        }
        links.push((id, b));
    }
    Ok(links)
}
// Shortest-arc rotation between the resting and deformed local tangent.
// The exact reversal uses a stable orthogonal axis.
fn turn(a: Vec3, b: Vec3) -> LayerMap {
    let u = unit(a);
    let v = unit(b);
    if u == [0.; 3] || v == [0.; 3] {
        return LayerMap::identity();
    }
    let k = cross(u, v);
    let c = dot(u, v).clamp(-1., 1.);
    let axis = unit(cross(
        u,
        if u[0].abs() < 0.9 {
            [1., 0., 0.]
        } else {
            [0., 1., 0.]
        },
    ));
    let rotate = |p| {
        if c < -0.99999999 {
            sub(mul(axis, 2. * dot(axis, p)), p)
        } else {
            add(
                add(p, cross(k, p)),
                mul(cross(k, cross(k, p)), 1. / (1. + c)),
            )
        }
    };
    LayerMap::basis([[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(rotate))
}
pub(in crate::effect) fn install(
    layers: &mut Vec<EmitterIR>,
    parents: &Parents,
    links: &mut Links,
    d: u32,
    gestures: &motion::Bank<'_>,
    offsets: &[Vec3],
) -> Result<()> {
    let mut hidden = HashSet::new();
    // Solve a parent in world space before reading its animated sockets.
    for layer in layers.iter_mut() {
        if !links.iter().any(|(id, _)| id == &layer.id) {
            gestures.bake(layer, parents, offsets, d)?;
        }
    }
    for (id, b) in links {
        let id = &*id;
        let Some(i) = layers.iter().position(|e| e.id == *id) else {
            continue;
        };
        let Some(parent) = layers
            .iter_mut()
            .find(|e| e.id == b.parent && !hidden.contains(&e.id))
        else {
            hidden.insert(id.clone());
            continue;
        };
        ensure!(
            parent.placement.copies() == 1,
            "请先将父笔触阵列转换为独立笔触"
        );
        let p = parent
            .geometry
            .stroke
            .as_mut()
            .context("父图层需要是笔触")?;
        p.pin_nearest(b.arc);
        let lo = (b.arc - 0.001).max(0.);
        let hi = (b.arc + 0.001).min(1.);
        let rest = sub(p.path.at(hi), p.path.at(lo));
        let release = b.release.unwrap_or(d - 1);
        let mut frames = Vec::with_capacity(d as usize);
        for t in 0..=release {
            let (map, orientation) = parent.placement.at(t, parents.at(parent.group, t)).map(0);
            let rot = if b.tangent {
                turn(rest, sub(p.anchor(t, hi), p.anchor(t, lo)))
            } else {
                LayerMap::identity()
            };
            let local = rot.shift(p.anchor(t, b.arc));
            frames.push((
                map.compose(local)
                    .compose(LayerMap::identity().shift(b.offset)),
                orientation.compose(rot),
            ));
        }
        if let Some(cue) = &b.cue {
            b.release = gestures.release(id, cue, &frames, offsets);
        }
        let release = b.release.unwrap_or(d - 1);
        frames.truncate(release as usize + 1);
        let (last, orient) = frames[release as usize];
        let v = mul(
            sub(
                last.point([0.; 3]),
                frames[release.saturating_sub(1) as usize].0.point([0.; 3]),
            ),
            b.inherit,
        );
        let mut drift = [0.; 3];
        let mut velocity = [0.; 3];
        for t in release + 1..d {
            let age = (t - release) as f64;
            let base = add(mul(v, age), mul(b.gravity, 0.5 * age * age));
            if let Some(c) = &b.cue
                && c.drift > 0.
            {
                let prev = (t - 1) as usize;
                let p = add(
                    frames[prev].0.point([0.; 3]),
                    offsets.get(prev).copied().unwrap_or_default(),
                );
                let acc = gestures.acceleration(id, c, t - 1, p);
                drift = add(drift, add(velocity, mul(acc, 0.5)));
                velocity = add(velocity, acc);
            }
            let delta = add(base, drift);
            ensure!(delta.iter().all(|x| x.is_finite()), "离枝位移超出范围");
            frames.push((last.shift(delta), orient));
        }
        let layer = &mut layers[i];
        let pen = layer.geometry.stroke.as_mut().context("请挂接笔触图层")?;
        pen.pin_nearest(0.);
        for (t, (base, orient)) in frames.iter_mut().enumerate() {
            let angle = b.angle + b.spin * (t as u32).saturating_sub(release) as f64;
            let r = LayerMap::rotation([0., 0., angle]);
            *orient = orient.compose(r);
            let m = base.compose(r.resized(b.scale));
            *base = m.shift(mul(m.vector(pen.anchor(t as u32, 0.)), -1.));
        }
        ensure!(
            layer.placement.ride.is_none(),
            "子笔触已有父级，不能同时绑定飞行轨道"
        );
        layer.placement.bound = frames;
        gestures.bake(layer, parents, offsets, d)?;
    }
    layers.retain(|e| !hidden.contains(&e.id));
    Ok(())
}

impl crate::effect::Effect {
    /// Repair an orphaned selection from leaves up to the root. A swap costs
    /// one command and one request. Never add births on an unscheduled tick,
    /// move a physical emitter, change an event or reattach a falling leaf.
    pub(crate) fn protect_branches(
        &self,
        sites: &[crate::effect::Site<'_>],
        tick: u32,
        keep: &mut [u32],
    ) {
        if self.attachments.is_empty() || keep.is_empty() || keep.len() == sites.len() {
            return;
        }
        let mut active = BTreeMap::new();
        let material = |i: u32| {
            let p = &sites[i as usize];
            (p.index & crate::effect::RELEASE_INDEX == 0 && p.dust.count == 1).then_some(p.emitter)
        };
        for &i in keep.iter() {
            if let Some(id) = material(i) {
                *active.entry(id).or_insert(0usize) += 1;
            }
        }
        // Cache the nearest slot at each actual socket. If P was exchanged for
        // R in R → P → C, the next pass can promote C to P. Each swap strictly
        // reduces depth and the graph has already been checked for cycles.
        let mut replacements = BTreeMap::new();
        let mut changed = false;
        for _ in 0..self.attachments.len() {
            let mut pass = false;
            for (child, b) in self.attachments.iter().rev() {
                if b.release.is_some_and(|t| tick > t)
                    || active.contains_key(b.parent.as_str())
                    || !active.contains_key(child.as_str())
                {
                    continue;
                }
                let replacement = replacements.entry(child.as_str()).or_insert_with(|| {
                    let target = self.stroke_anchor(&b.parent, tick, b.arc)?;
                    sites
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| material(*i as u32) == Some(b.parent.as_str()))
                        .min_by(|(_, a), (_, b)| {
                            distance(a.position, target).total_cmp(&distance(b.position, target))
                        })
                        .map(|(i, _)| i as u32)
                });
                if let Some(index) = *replacement
                    && let Some(slot) = keep
                        .iter_mut()
                        .filter(|i| material(**i) == Some(child.as_str()))
                        .min_by_key(|i| sites[**i as usize].index & crate::effect::PROTECTED_INDEX)
                {
                    *slot = index;
                    let n = active.get_mut(child.as_str()).unwrap();
                    *n -= 1;
                    if *n == 0 {
                        active.remove(child.as_str());
                    }
                    active.insert(sites[index as usize].emitter, 1);
                    pass = true;
                }
            }
            if !pass {
                break;
            }
            changed = true;
        }
        if changed {
            keep.sort_unstable();
        }
    }
}
