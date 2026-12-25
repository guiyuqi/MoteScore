//! Keyed local rotations and sampled constraints. Layer clocks are independent
//! of the playback cursor so scrubbing, offline baking and export agree.
use super::super::array::{cross, dot};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    Step,
    Linear,
    In,
    Out,
    #[default]
    Smooth,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    pub value: Vec3,
    #[serde(default)]
    pub ease: Ease,
    /// Explicit extra revolutions after taking the shortest arc to the next key.
    #[serde(default)]
    pub turns: [i8; 3],
}
impl Key {
    pub fn new(tick: u32, value: Vec3) -> Self {
        Self {
            tick,
            value,
            ease: Ease::Smooth,
            turns: [0; 3],
        }
    }
    pub fn put(track: &mut Vec<Self>, k: Self) {
        match track.binary_search_by_key(&k.tick, |v| v.tick) {
            Ok(i) => track[i] = k,
            Err(i) => track.insert(i, k),
        }
    }
    pub fn set(track: &mut Vec<Self>, t: u32, value: Vec3) {
        if let Ok(i) = track.binary_search_by_key(&t, |v| v.tick) {
            track[i].value = value
        } else {
            Self::put(track, Self::new(t, value))
        }
    }
}
pub(super) fn arc(v: f64) -> f64 {
    let d = (v + 180.).rem_euclid(360.) - 180.;
    if d == -180. && v > 0. { 180. } else { d }
}
pub fn sample(keys: &[Key], time: f64, angles: bool) -> Vec3 {
    let i = keys.partition_point(|k| f64::from(k.tick) <= time);
    if i == 0 {
        return keys.first().map_or([0.; 3], |k| k.value);
    }
    let a = &keys[i - 1];
    let Some(b) = keys.get(i) else { return a.value };
    let u = (time - f64::from(a.tick)) / f64::from(b.tick - a.tick);
    let v = match a.ease {
        Ease::Step => 0.,
        Ease::Linear => u,
        Ease::In => u * u,
        Ease::Out => u * (2. - u),
        Ease::Smooth => smooth(u),
    };
    std::array::from_fn(|j| {
        let d = b.value[j] - a.value[j];
        a.value[j]
            + v * if angles {
                arc(d) + 360. * f64::from(a.turns[j])
            } else {
                d
            }
    })
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub mirror: Option<usize>,
    #[serde(default)]
    pub limits: Option<[Vec3; 2]>,
    #[serde(default)]
    pub bend: Option<f64>,
}
impl Part {
    pub fn numbered(i: usize) -> Self {
        Self {
            id: format!("j{i}"),
            name: format!("关节 {}", i + 1),
            mirror: None,
            limits: None,
            bend: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Pin,
    Look,
    Lock,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub kind: Kind,
    pub base: usize,
    pub tip: usize,
    pub start: u32,
    pub end: u32,
    pub fade: u32,
    #[serde(default)]
    pub release: u32,
    pub weight: f64,
    pub keys: Vec<Key>,
    #[serde(default)]
    pub pole: Option<Vec3>,
    pub axis: Vec3,
    pub max_deg: f64,
}
impl Target {
    pub fn new(kind: Kind, base: usize, tip: usize, start: u32, end: u32, at: Vec3) -> Self {
        Self {
            kind,
            base,
            tip,
            start,
            end,
            fade: 0,
            release: 0,
            weight: 1.,
            keys: vec![Key::new(start, at)],
            pole: None,
            axis: [1., 0., 0.],
            max_deg: 100.,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Take {
    pub tracks: Vec<Vec<Key>>,
    #[serde(default)]
    pub translation: Vec<Vec<Key>>,
    #[serde(default)]
    pub targets: Vec<Target>,
    /// Root offset, uniform scale, rotation of unbound space (used by FK baking).
    #[serde(default)]
    pub offset: Vec<Key>,
    #[serde(default)]
    pub scale: Vec<Key>,
    #[serde(default)]
    pub basis: Vec<Key>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<Vec<retarget::Bind>>,
    pub ids: Vec<String>,
    pub parents: Vec<Option<usize>>,
    pub duration: u32,
    pub take: Take,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub label: String,
    #[serde(default)]
    pub source: Option<String>,
    pub motion: Motion,
    pub start: u32,
    pub end: u32,
    pub speed: f64,
    pub reverse: bool,
    pub repeat: bool,
    pub fade_in: u32,
    pub fade_out: u32,
    pub weight: f64,
    pub mask: Vec<usize>,
}
impl Instance {
    pub fn new(label: &str, motion: Motion, start: u32, d: u32) -> Self {
        Self {
            label: label.into(),
            source: None,
            start,
            end: d.min(start.saturating_add(motion.duration)),
            motion,
            speed: 1.,
            reverse: false,
            repeat: false,
            fade_in: 0,
            fade_out: 0,
            weight: 1.,
            mask: vec![],
        }
    }
    pub fn clock(&self, t: u32) -> Option<(f64, f64)> {
        if !(self.start..self.end).contains(&t) {
            return None;
        }
        let u = f64::from(t - self.start) * self.speed;
        let last = f64::from(self.motion.duration - 1);
        let u = if self.repeat {
            u.rem_euclid(last + 1.).min(last)
        } else {
            u.min(last)
        };
        let ramp = |n: u32, len: u32| {
            if len == 0 {
                1.
            } else {
                smooth((f64::from(n) / f64::from(len)).min(1.))
            }
        };
        Some((
            if self.reverse { last - u } else { u },
            self.weight
                * ramp(t - self.start, self.fade_in)
                * ramp(self.end - 1 - t, self.fade_out),
        ))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Animation {
    pub parts: Vec<Part>,
    pub take: Take,
    #[serde(default)]
    pub clips: Vec<Instance>,
}
fn key_valid(keys: &[Key], d: u32, angles: bool) -> bool {
    keys.len() <= 2048
        && keys.windows(2).all(|w| w[0].tick < w[1].tick)
        && keys.iter().all(|k| {
            k.tick < d
                && if angles {
                    valid_angle(k.value) && k.turns.iter().all(|v| v.unsigned_abs() <= 10)
                } else {
                    valid_vec(k.value) && k.turns == [0; 3]
                }
        })
}
fn id_ok(v: &str) -> bool {
    (1..=48).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}
impl Take {
    fn validate(&self, d: u32, parents: &[Option<usize>]) -> Result<()> {
        let n = parents.len();
        ensure!(
            (self.translation.is_empty()
                || self.translation.len() == n
                    && self.translation.iter().all(|k| key_valid(k, d, false)))
                && self.tracks.len() == n
                && self.tracks.iter().all(|k| key_valid(k, d, true))
                && key_valid(&self.offset, d, false)
                && key_valid(&self.scale, d, false)
                && key_valid(&self.basis, d, true)
                && self.scale.iter().all(|k| (0.05..=4.).contains(&k.value[0]))
                && self.targets.len() <= 16,
            "姿态轨数、刻序、角度或根变换无效"
        );
        for g in &self.targets {
            ensure!(
                g.base < n
                    && g.tip < n
                    && g.start < g.end
                    && g.end <= d
                    && g.fade <= d
                    && g.release <= d
                    && (0.0..=1.).contains(&g.weight)
                    && valid_vec(g.axis)
                    && length(g.axis) > 1e-6
                    && (0.0..=180.).contains(&g.max_deg)
                    && g.pole.is_none_or(valid_vec)
                    && !g.keys.is_empty()
                    && key_valid(&g.keys, d, false),
                "动态目标、轨道或权重无效"
            );
            if g.kind != Kind::Look {
                let mut i = g.tip;
                while i > g.base {
                    i = parents[i].unwrap();
                }
                ensure!(
                    i == g.base && (g.base != g.tip || g.tip == 0),
                    "IK 目标必须沿祖先链"
                );
            }
        }
        Ok(())
    }
}
impl Motion {
    pub fn validate(&self) -> Result<()> {
        let n = self.ids.len();
        ensure!(
            (1..=64).contains(&n)
                && self.parents.len() == n
                && (1..=72000).contains(&self.duration)
                && self.ids.iter().enumerate().all(|(i, k)| id_ok(k)
                    && !self.ids[..i].contains(k)
                    && match self.parents[i] {
                        None => i == 0,
                        Some(p) => p < i,
                    }),
            "动作关节标识或层级错误"
        );
        if let Some(r) = &self.reference {
            retarget::Bind::validate(r, n)?;
            ensure!(
                r.iter()
                    .enumerate()
                    .all(|(i, b)| b.parent == self.parents[i] && b.id == self.ids[i]),
                "参考骨架和动作不匹配"
            );
        }
        self.take.validate(self.duration, &self.parents)
    }
}
impl Animation {
    pub fn empty(n: usize) -> Self {
        Self {
            parts: (0..n).map(Part::numbered).collect(),
            take: Take {
                tracks: vec![vec![]; n],
                ..Default::default()
            },
            clips: vec![],
        }
    }
    pub fn append(&mut self) {
        let i = (0..)
            .find(|i| !self.parts.iter().any(|b| b.id == format!("j{i}")))
            .unwrap();
        if !self.take.translation.is_empty() {
            self.take.translation.push(vec![])
        }
        self.parts.push(Part::numbered(i));
        self.take.tracks.push(vec![])
    }
    pub fn remove(&mut self, i: usize) {
        if !self.take.translation.is_empty() {
            self.take.translation.remove(i);
        }
        self.parts.remove(i);
        self.take.tracks.remove(i);
        for b in &mut self.parts {
            b.mirror = b.mirror.filter(|&a| a != i).map(|a| a - usize::from(a > i))
        }
        self.take.targets.retain(|g| g.tip != i && g.base != i);
        for g in &mut self.take.targets {
            g.tip -= usize::from(g.tip > i);
            g.base -= usize::from(g.base > i)
        }
    }
    pub fn validate(&self, r: &Skeleton, d: u32) -> Result<()> {
        let n = r.joints.len();
        let parents: Vec<_> = r.joints.iter().map(|j| j.parent).collect();
        ensure!(
            self.parts.len() == n && self.clips.len() <= 16,
            "姿态关节数量或动作片段超限"
        );
        for (i, b) in self.parts.iter().enumerate() {
            ensure!(
                id_ok(&b.id)
                    && !self.parts[..i].iter().any(|v| v.id == b.id)
                    && !b.name.trim().is_empty()
                    && b.name.chars().count() <= 48
                    && b.mirror
                        .is_none_or(|m| m < n && m != i && self.parts[m].mirror == Some(i))
                    && b.bend.is_none_or(|v| (0.1..=180.).contains(&v))
                    && b.limits.is_none_or(|[lo, hi]| valid_angle(lo)
                        && valid_angle(hi)
                        && (0..3).all(|j| lo[j] <= hi[j])),
                "关节 {} 名称、镜像配对或限位无效",
                i + 1
            );
        }
        self.take.validate(d, &parents)?;
        for c in &self.clips {
            c.motion.validate()?;
            ensure!(
                c.motion.parents == parents
                    && self.parts.iter().map(|b| &b.id).eq(c.motion.ids.iter()),
                "动作的关节 ID 或父子关系与当前骨架不同"
            );
            ensure!(
                !c.label.trim().is_empty()
                    && c.label.chars().count() <= 80
                    && c.source.as_deref().is_none_or(id_ok)
                    && c.start < c.end
                    && c.end <= d
                    && (0.01..=16.).contains(&c.speed)
                    && (0.0..=1.).contains(&c.weight)
                    && c.mask.len() <= n
                    && c.mask.iter().all(|&j| j < n)
                    && c.fade_in <= d
                    && c.fade_out <= d,
                "动作资产片段参数无效"
            );
        }
        let mut cost = 0;
        for take in std::iter::once(&self.take).chain(self.clips.iter().map(|c| &c.motion.take)) {
            cost += take.targets.len() * 24 + 1;
            for g in &take.targets {
                if g.kind != Kind::Look {
                    let mut i = g.tip;
                    while i != g.base {
                        let j = parents[i].unwrap();
                        ensure!(
                            length(sub(r.joints[i].pivot, r.joints[j].pivot)) > 1e-6,
                            "动态 IK 链存在零长度骨节"
                        );
                        i = j;
                    }
                }
            }
        }
        ensure!(
            cost * n * d as usize <= 36_000_000,
            "姿态动画求解超限，请减少目标或缩短时长"
        );
        Ok(())
    }
    fn layers(&self, t: u32) -> impl Iterator<Item = (&Take, f64, f64, &[usize])> {
        std::iter::once((&self.take, f64::from(t), 1., &[][..])).chain(
            self.clips.iter().filter_map(move |c| {
                c.clock(t)
                    .map(|(u, w)| (&c.motion.take, u, w, c.mask.as_slice()))
            }),
        )
    }
    pub(super) fn angles(&self, i: usize, t: u32, mut base: Vec3) -> Vec3 {
        for (take, u, w, mask) in self.layers(t) {
            if !take.tracks[i].is_empty() && (mask.is_empty() || mask.contains(&i)) {
                let key = sample(&take.tracks[i], u, true);
                base = if w == 1. {
                    key
                } else {
                    std::array::from_fn(|j| base[j] + arc(key[j] - base[j]) * w)
                }
            }
        }
        base
    }
    pub(super) fn translation(&self, i: usize, t: u32) -> Vec3 {
        let mut out = [0.; 3];
        for (take, u, w, mask) in self.layers(t) {
            if let Some(keys) = take.translation.get(i)
                && !keys.is_empty()
                && (mask.is_empty() || mask.contains(&i))
            {
                out = mix(out, sample(keys, u, false), w)
            }
        }
        out
    }
    pub(super) fn root(&self, t: u32) -> (Vec3, f64, LayerMap) {
        let mut offset = [0.; 3];
        let mut scale = 1.;
        let mut rot = [0.; 3];
        for (take, u, w, mask) in self.layers(t) {
            if !mask.is_empty() && !mask.contains(&0) {
                continue;
            }
            if !take.offset.is_empty() {
                offset = mix(offset, sample(&take.offset, u, false), w)
            }
            if !take.scale.is_empty() {
                scale += (sample(&take.scale, u, false)[0] - scale) * w
            }
            if !take.basis.is_empty() {
                rot = mix(rot, sample(&take.basis, u, true), w)
            }
        }
        (offset, scale, LayerMap::rotation(rot))
    }
    pub(super) fn controls(&self, t: u32) -> Controls {
        let mut result = Controls::default();
        for (take, u, w, mask) in self.layers(t) {
            for g in &take.targets {
                if u < f64::from(g.start)
                    || u >= f64::from(g.end)
                    || (!mask.is_empty() && !mask.contains(&g.tip))
                {
                    continue;
                }
                let release = if g.release == 0 {
                    1.
                } else {
                    smooth(((f64::from(g.end - 1) - u) / f64::from(g.release)).clamp(0., 1.))
                };
                let weight = w
                    * g.weight
                    * release
                    * if g.fade == 0 {
                        1.
                    } else {
                        smooth(
                            ((u - f64::from(g.start)).min(f64::from(g.end - 1) - u)
                                / f64::from(g.fade))
                            .clamp(0., 1.),
                        )
                    };
                if weight <= 0. {
                    continue;
                }
                let at = sample(&g.keys, u, false);
                if g.kind == Kind::Look {
                    result.looks.push(Aim {
                        joint: g.tip,
                        at,
                        weight,
                        axis: g.axis,
                        max_deg: g.max_deg,
                        start: 0,
                        end: u32::MAX,
                        fade: 0,
                    })
                } else {
                    result.pins.push((
                        Goal {
                            base: g.base,
                            tip: g.tip,
                            at,
                            weight,
                            start: 0,
                            end: u32::MAX,
                            fade: 0,
                        },
                        g.pole,
                        g.kind == Kind::Lock,
                    ))
                }
            }
        }
        result
    }
}
#[derive(Default)]
pub(super) struct Controls {
    pub pins: Vec<(Goal, Option<Vec3>, bool)>,
    pub looks: Vec<Aim>,
}
impl Skeleton {
    pub fn edit_animation(&mut self) -> &mut Animation {
        self.animation
            .get_or_insert_with(|| Box::new(Animation::empty(self.joints.len())))
    }
    pub fn motion(&self, d: u32) -> Result<Motion> {
        let a = self
            .animation
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("请先记录姿态"))?;
        let m = Motion {
            reference: Some(retarget::Bind::capture(self)),
            ids: a.parts.iter().map(|b| b.id.clone()).collect(),
            parents: self.joints.iter().map(|j| j.parent).collect(),
            duration: d,
            take: a.take.clone(),
        };
        m.validate()?;
        Ok(m)
    }
}

pub(super) struct Solved {
    pub transforms: Vec<(LayerMap, usize)>,
    pub pivots: Vec<Vec3>,
    pub root: LayerMap,
}
const AXES: [Vec3; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
fn unit(v: Vec3) -> Vec3 {
    let d = length(v).max(1e-12);
    v.map(|x| x / d)
}
pub(super) fn euler(m: LayerMap) -> Vec3 {
    let [x, y, z] = AXES.map(|v| unit(m.vector(v)));
    let cy = libm::sqrt(x[0] * x[0] + x[1] * x[1]);
    let (a, c) = if cy > 1e-8 {
        (libm::atan2(y[2], z[2]), libm::atan2(x[1], x[0]))
    } else {
        (libm::atan2(-z[1], y[1]), 0.)
    };
    [a, libm::atan2(-x[2], cy), c].map(f64::to_degrees)
}
fn distance(a: LayerMap, b: LayerMap) -> f64 {
    let trace = AXES
        .into_iter()
        .map(|v| dot(unit(a.vector(v)), unit(b.vector(v))))
        .sum::<f64>();
    libm::acos(((trace - 1.) * 0.5).clamp(-1., 1.)).to_degrees()
}
pub fn rotate(angle: Vec3, axis: Vec3, deg: f64, local: bool) -> Vec3 {
    let old = LayerMap::rotation(angle);
    let axis = unit(axis);
    let (s, c) = libm::sincos(deg.to_radians());
    let turn = LayerMap::basis(AXES.map(|v| {
        let k = cross(axis, v);
        let d = dot(axis, v);
        std::array::from_fn(|i| v[i] * c + k[i] * s + axis[i] * d * (1. - c))
    }));
    euler(if local {
        old.compose(turn)
    } else {
        turn.compose(old)
    })
}
#[derive(Default, Clone, Debug)]
pub struct Metrics {
    pub angular: (f64, u32, usize),
    pub drift: (f64, u32, usize),
    pub miss: (f64, u32, usize),
    pub jump: (f64, u32, usize),
    pub seam: (f64, usize),
    pub fold: (f64, u32, usize),
}
impl Skeleton {
    fn evaluation(&self, t: u32) -> Solved {
        let path = self.performance.as_ref().map(performance::Path::build);
        self.solved(t, path.as_ref())
    }
    pub fn axes(&self, i: usize, t: u32) -> [Vec3; 3] {
        let f = self.evaluation(t);
        AXES.map(|v| unit(f.transforms[i].0.vector(v)))
    }
    pub fn posed_angle(&self, i: usize, t: u32) -> Vec3 {
        let j = &self.joints[i];
        if let Some(a) = self.animation.as_deref()
            && !a.take.tracks[i].is_empty()
        {
            sample(&a.take.tracks[i], t.into(), true)
        } else {
            j.angles(t)
        }
    }
    pub fn bake_fk(&self, d: u32) -> Result<Self> {
        self.validate(d)?;
        ensure!(
            d > 0 && d <= 2048 && self.joints.len() * d as usize <= 16384,
            "烘焙最多 2048 刻、16384 个关节帧"
        );
        let mut rig = self.clone();
        let mut anim = Animation::empty(self.joints.len());
        if let Some(a) = self.animation.as_ref() {
            anim.parts.clone_from(&a.parts)
        }
        for b in &mut anim.parts {
            b.limits = None;
        }
        let take = &mut anim.take;
        take.translation = vec![vec![]; self.joints.len()];
        let path = self.performance.as_ref().map(performance::Path::build);
        for t in 0..d {
            let f = self.solved(t, path.as_ref());
            let scale = length(f.transforms[0].0.vector(AXES[0]));
            take.scale.push(Key::new(t, [scale; 3]));
            take.offset
                .push(Key::new(t, sub(f.pivots[0], self.joints[0].pivot)));
            take.basis.push(Key::new(t, euler(f.root)));
            for (i, j) in self.joints.iter().enumerate() {
                let m = f.transforms[i].0;
                let local = if let Some(p) = j.parent {
                    let parent = f.transforms[p].0;
                    let pos = parent.local(f.pivots[i]).unwrap();
                    take.translation[i].push(Key::new(t, sub(pos, j.pivot)));
                    LayerMap::basis(AXES.map(|v| parent.local_vector(m.vector(v)).unwrap()))
                } else {
                    m
                };
                take.tracks[i].push(Key::new(t, euler(local)));
            }
        }
        for tr in &mut take.translation {
            if tr.iter().all(|k| length(k.value) < 1e-10) {
                tr.clear()
            }
        }
        for j in &mut rig.joints {
            j.bias = [0.; 3];
            j.poses.clear();
        }
        rig.performance = None;
        rig.actions.clear();
        rig.animation = Some(Box::new(anim));
        rig.validate(d)?;
        ensure!(
            serde_json::to_vec(&rig)?.len() < 3_600_000,
            "烘焙后文件过大，请缩短时长"
        );
        Ok(rig)
    }
    pub fn analyze_poses(&self, d: u32) -> Result<Metrics> {
        self.validate(d)?;
        ensure!(
            d > 0 && d as usize * self.joints.len() <= 1_000_000,
            "分析帧数超限"
        );
        let mut stats = Metrics::default();
        let path = self.performance.as_ref().map(performance::Path::build);
        let first = self.solved(0, path.as_ref());
        let mut last = None::<Solved>;
        for t in 0..d {
            let f = self.solved(t, path.as_ref());
            for (i, (m, _)) in f.transforms.iter().enumerate() {
                if let Some(p) = &last {
                    let v = distance(p.transforms[i].0, *m);
                    if v > stats.angular.0 {
                        stats.angular = (v, t, i)
                    }
                    let v = length(sub(f.pivots[i], p.pivots[i]));
                    if v > stats.jump.0 {
                        stats.jump = (v, t, i)
                    }
                }
                if t == d - 1 {
                    let angle = distance(first.transforms[i].0, *m);
                    if angle > stats.seam.0 {
                        stats.seam = (angle, i)
                    }
                }
                if let Some(j) = self.joints[i].parent
                    && let Some(k) = self.joints[j].parent
                {
                    let a = unit(sub(f.pivots[i], f.pivots[j]));
                    let b = unit(sub(f.pivots[j], f.pivots[k]));
                    let angle = libm::acos(dot(a, b).clamp(-1., 1.)).to_degrees();
                    if angle > stats.fold.0 {
                        stats.fold = (angle, t, j)
                    }
                }
            }
            if let Some(a) = &self.animation {
                for (g, _, lock) in a.controls(t).pins {
                    if g.weight < 0.999 {
                        continue;
                    }
                    let v = length(sub(f.pivots[g.tip], g.at));
                    let stat = if lock {
                        &mut stats.drift
                    } else {
                        &mut stats.miss
                    };
                    if v > stat.0 {
                        *stat = (v, t, g.tip)
                    }
                }
            }
            last = Some(f)
        }
        Ok(stats)
    }
}

impl Skeleton {
    /// Compare the same time window for every blend. Sample solved joints so
    /// overlapping clips, masks, path motion and IK contribute to the result.
    /// Never fade away a one-frame pose or lose both ends of a short clip.
    pub fn suggest_transition(&self, index: usize, duration: u32) -> Result<(u32, u32)> {
        self.validate(duration)?;
        let clip = self
            .animation
            .as_ref()
            .and_then(|a| a.clips.get(index))
            .ok_or_else(|| anyhow::anyhow!("请选择有效动作片段"))?;
        let (start, end) = (clip.start, clip.end);
        let cap = ((end - start - 1) / 2).min(16);
        if cap == 0 {
            return Ok((0, 0));
        }
        let mut probe = self.clone();
        let path = self.performance.as_ref().map(performance::Path::build);
        let mut choose = |enter: bool| {
            if (enter && start == 0) || (!enter && end == duration) {
                return 0;
            }
            let (first, last) = if enter {
                (start - 1, start + cap)
            } else {
                (end - 1 - cap, end)
            };
            let mut winner = (f64::INFINITY, 0);
            for span in [0, 1, 2, 4, 6, 9, 12, 16].map(|v| v.min(cap)) {
                let c = &mut probe.edit_animation().clips[index];
                c.fade_in = if enter { span } else { 0 };
                c.fade_out = if enter { 0 } else { span };
                let mut previous = probe.solved(first, path.as_ref());
                let mut peak = 0.0_f64;
                let mut energy = 0.;
                for t in first + 1..=last {
                    let now = probe.solved(t, path.as_ref());
                    for (i, (m, _)) in now.transforms.iter().enumerate() {
                        // Normalize by a quarter block and a 12 degree step.
                        let travel = length(sub(now.pivots[i], previous.pivots[i])) / 0.25;
                        let turn = distance(previous.transforms[i].0, *m) / 12.;
                        peak = peak.max(travel).max(turn);
                        energy += travel * travel + turn * turn;
                    }
                    previous = now;
                }
                // Prefer a short correction when a longer fade barely helps.
                let score = (peak + 0.05 * libm::sqrt(energy / self.joints.len() as f64))
                    * (1. + 0.025 * f64::from(span));
                if score < winner.0 {
                    winner = (score, span);
                }
                if span == cap {
                    break;
                }
            }
            winner.1
        };
        Ok((choose(true), choose(false)))
    }
}
