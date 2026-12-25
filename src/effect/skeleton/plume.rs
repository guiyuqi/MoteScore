//! Rig-mounted tracks. The authored route is independent of edge subdivisions.
//! Animation and birth decisions are evaluated in effect-world space before
//! deciding which samples to emit. Decorations never feed back into motion.
use super::*;
use crate::effect::{EmitterIR, MotionSample, PROTECTED_INDEX, Parents, ParticleIR, kinematics};
use anyhow::Context;
use retarget::{Bind, Mapping};
use std::collections::VecDeque;
mod bake;
mod instance;
pub(in crate::effect) use bake::plan;
pub use instance::{Input, Instance, InstancePose, Output, Pattern, Response};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Follow {
    #[default]
    Locked,
    Trail,
    Release,
    Paint,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Drive {
    #[default]
    Always,
    Speed,
    Spin,
    Turn,
    Contact,
    Marker,
}
/// A small, frozen, non-recursive Pattern. Store local coordinates, never commands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Motif {
    pub id: String,
    pub frames: Vec<Vec<(Vec3, Vec3, f64)>>,
}
impl Motif {
    pub fn capture(bytes: &[u8], count: usize) -> Result<Self> {
        use crate::effect::{Effect, Kind};
        let e = Effect::parse(bytes)?;
        ensure!(
            e.version == "1.21.8" && (1..=32).contains(&count),
            "请选择同版本的 1–32 点图案"
        );
        let mut frames = Vec::new();
        for t in 0..e.duration.min(256) {
            let row = e.frame(t)?;
            ensure!(
                row.iter().all(|d| d.dust.kind == Kind::Dust
                    && d.dust.count == 1
                    && d.dust.speed == 0.
                    && d.dust.delta == [0.; 3]),
                "挂点图案只支持单点静止彩尘"
            );
            let mut frame = Vec::new();
            for k in 0..row.len().min(count) {
                let d = &row[k * row.len() / row.len().min(count)];
                frame.push((d.position, d.dust.color, d.dust.scale));
            }
            frames.push(frame);
        }
        ensure!(frames.iter().any(|x| !x.is_empty()), "图案前 256 刻为空");
        Ok(Self { id: e.id, frames })
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Track {
    pub name: String,
    pub enabled: bool,
    /// false = joint chain, true = control point chain.
    pub points: bool,
    pub route: Vec<usize>,
    pub u: f64,
    pub offset: Vec3,
    pub vector: Vec3,
    pub mode: Follow,
    pub drive: Drive,
    pub threshold: f64,
    pub markers: Vec<u32>,
    pub start: u32,
    pub end: Option<u32>,
    pub interval: u32,
    pub quota: usize,
    pub life: u32,
    pub inherit: f64,
    pub gravity: f64,
    pub spread: f64,
    pub color: Vec3,
    pub fade: Vec3,
    pub grain: f64,
    pub period: u32,
    pub width: f64,
    pub priority: u8,
    pub motif: Option<Motif>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<Box<Instance>>,
}
impl Default for Track {
    fn default() -> Self {
        Self {
            name: "光迹".into(),
            enabled: true,
            points: false,
            route: vec![0],
            u: 1.,
            offset: [0.; 3],
            vector: [0., 0.04, 0.],
            mode: Follow::Trail,
            drive: Drive::Always,
            threshold: 0.04,
            markers: vec![],
            start: 0,
            end: None,
            interval: 1,
            quota: 4,
            life: 7,
            inherit: 0.6,
            gravity: 0.006,
            spread: 0.04,
            color: [1., 0.84, 0.31],
            fade: [1., 0.26, 0.06],
            grain: 0.67,
            period: 36,
            width: 0.22,
            priority: 2,
            motif: None,
            instance: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Per copy. Zero uses the original number of sites as a ceiling.
    pub budget: usize,
    pub smart: bool,
    pub memory: u32,
    pub tracks: Vec<Track>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            smart: true,
            memory: 7,
            budget: 0,
            tracks: vec![],
        }
    }
}
fn rgb(c: Vec3) -> bool {
    c.iter().all(|v| (0.0..=1.).contains(v))
}
impl Settings {
    pub fn validate(&self, s: &Skeleton, d: u32) -> Result<()> {
        ensure!(
            self.budget <= 512 && self.memory <= 24 && self.tracks.len() <= 24,
            "随动预算、余辉窗口或轨道数越界"
        );
        let mut frames = 0;
        for (i, a) in self.tracks.iter().enumerate() {
            ensure!(
                a.name.chars().count() <= 64
                    && (1..=64).contains(&a.route.len())
                    && a.route.iter().all(|&j| j < if a.points {
                        s.points.len()
                    } else {
                        s.joints.len()
                    })
                    && (0.0..=1.).contains(&a.u),
                "挂点 {} 的绑定位置无效",
                i + 1
            );
            ensure!(
                valid_vec(a.offset)
                    && a.vector.iter().all(|n| n.abs() <= 64.)
                    && a.threshold.abs() <= 1e6
                    && (1..=72000).contains(&a.interval)
                    && a.start < a.end.unwrap_or(d)
                    && a.end.unwrap_or(d) <= d
                    && a.markers.len() <= 512
                    && a.markers.iter().all(|&t| t < d)
                    && a.markers.windows(2).all(|w| w[0] < w[1]),
                "挂点 {} 的位置、方向或时间区间无效",
                i + 1
            );
            ensure!(
                (1..=32).contains(&a.quota)
                    && (1..=128).contains(&a.life)
                    && a.inherit.abs() <= 4.
                    && a.gravity.abs() <= 4.
                    && (0.0..=32.).contains(&a.spread)
                    && rgb(a.color)
                    && rgb(a.fade)
                    && (0.01..=4.).contains(&a.grain)
                    && (2..=72000).contains(&a.period)
                    && (0.01..=1.).contains(&a.width)
                    && a.priority <= 3,
                "挂点 {} 的发射、外观或优先级无效",
                i + 1
            );
            if let Some(x) = &a.instance {
                x.check(a, d)?;
            }
            if let Some(m) = &a.motif {
                frames += m.frames.iter().map(Vec::len).sum::<usize>();
                ensure!(
                    frames <= 32768
                        && crate::effect::valid_id(&m.id)
                        && (1..=256).contains(&m.frames.len())
                        && m.frames.iter().all(|r| r.len() <= 32
                            && r.iter().all(|&(p, c, k)| valid_vec(p)
                                && rgb(c)
                                && (0.01..=4.).contains(&k))),
                    "挂点快照无效或超过 32768 点"
                );
            }
        }
        Ok(())
    }
    /// Compile once for the whole layer. Rig validation also runs on pointer
    /// movement and must not rebuild child effects.
    pub(crate) fn capture_patterns(&self) -> Result<Vec<Option<Motif>>> {
        let mut cache = std::collections::HashMap::<_, Motif>::new();
        let mut remaining = 32768usize;
        self.tracks
            .iter()
            .map(|a| {
                let result = if let Some(x) = &a.instance {
                    let key = (a.quota, serde_json::to_vec(&x.pattern)?);
                    let m = match cache.entry(key) {
                        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                        std::collections::hash_map::Entry::Vacant(e) => {
                            e.insert(x.capture(a.quota)?)
                        }
                    };
                    Some(m.clone())
                } else {
                    None
                };
                if let Some(m) = result.as_ref().or(a.motif.as_ref()) {
                    remaining = remaining
                        .checked_sub(m.frames.iter().map(Vec::len).sum())
                        .context("随动素材采样总量超过 32768 点")?;
                }
                Ok(result)
            })
            .collect()
    }
    pub(in crate::effect) fn work(&self, n: usize, d: u32) -> usize {
        let q = self
            .tracks
            .iter()
            .map(|a| {
                a.quota
                    + a.route.len()
                    + if a.instance.is_some() { 64 } else { 0 }
                    + if a.mode == Follow::Release {
                        a.life as usize
                    } else {
                        0
                    }
            })
            .sum::<usize>();
        (d as usize).saturating_mul((n + q) * (self.memory as usize + 2) + n * self.tracks.len())
    }
    pub(super) fn remove(&mut self, i: usize, points: bool) {
        self.tracks.retain_mut(|a| {
            if a.points == points {
                a.route.retain(|&x| x != i);
                for x in &mut a.route {
                    if *x > i {
                        *x -= 1
                    }
                }
            }
            !a.route.is_empty()
        })
    }
    pub fn transfer(&self, src: &Skeleton, dst: &Skeleton, map: Option<&Mapping>) -> Result<Self> {
        let (from, to) = (Bind::capture(src), Bind::capture(dst));
        if let Some(m) = map {
            m.validate()?;
            ensure!(m.source == from && m.target == to, "映射与骨架不一致");
        }
        let mut next = self.clone();
        for a in &mut next.tracks {
            a.remap(
                src,
                dst,
                |i| {
                    map.map_or_else(
                        || to.iter().position(|b| b.id == from[i].id),
                        |m| m.destination(i),
                    )
                },
                false,
            )?;
        }
        Ok(next)
    }
}
impl Track {
    fn remap(
        &mut self,
        src: &Skeleton,
        dst: &Skeleton,
        joint: impl Fn(usize) -> Option<usize>,
        mirror: bool,
    ) -> Result<()> {
        for k in &mut self.route {
            let i = if self.points {
                src.points.get(*k).context("缺少造型点")?.joint
            } else {
                *k
            };
            ensure!(i < src.joints.len(), "缺少源关节");
            let j = joint(i)
                .filter(|&j| j < dst.joints.len())
                .with_context(|| format!("{} 缺少关节 {} 的对应部位", self.name, i + 1))?;
            *k = if self.points {
                let mut v = sub(src.points[*k].at, src.joints[i].pivot);
                if mirror {
                    v[2] = -v[2]
                }
                let target = add(dst.joints[j].pivot, v);
                dst.points
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.joint == j)
                    .min_by(|(_, p), (_, q)| {
                        length(sub(p.at, target)).total_cmp(&length(sub(q.at, target)))
                    })
                    .context("目标关节没有造型点")?
                    .0
            } else {
                j
            };
        }
        Ok(())
    }
    pub fn mirrored(&self, s: &Skeleton) -> Result<Self> {
        let mut a = self.clone();
        let parts = Bind::capture(s);
        a.remap(
            s,
            s,
            |i| {
                parts[i]
                    .mirror
                    .or_else(|| (s.joints[i].pivot[2].abs() < 1e-6).then_some(i))
            },
            true,
        )?;
        a.name = format!("{} · 镜像", self.name.chars().take(57).collect::<String>());
        a.offset[2] *= -1.;
        a.vector[2] *= -1.;
        if let Some(x) = &mut a.instance {
            x.flip = !x.flip;
            for k in 0..2 {
                x.angles[k] *= -1.;
                x.tumble[k] *= -1.;
            }
            x.wind[2] *= -1.;
        }
        if let Some(m) = &mut a.motif {
            for (p, _, _) in m.frames.iter_mut().flatten() {
                p[2] *= -1.;
            }
        }
        Ok(a)
    }
    fn rest(&self, s: &Skeleton, i: usize) -> Vec3 {
        if self.points {
            s.points[i].at
        } else {
            s.joints[i].pivot
        }
    }
    fn lengths(&self, s: &Skeleton) -> Vec<f64> {
        let mut d = vec![0.];
        for w in self.route.windows(2) {
            d.push(
                d.last().unwrap() + length(sub(self.rest(s, w[1]), self.rest(s, w[0]))).max(1e-9),
            );
        }
        let total = d.last().copied().unwrap();
        if total > 0. {
            for k in &mut d {
                *k /= total
            }
        }
        d
    }
    pub(super) fn socket(
        &self,
        s: &Skeleton,
        tf: &[(LayerMap, usize)],
        pivots: &[Vec3],
        dots: &[Vec3],
    ) -> LayerMap {
        let d = self.lengths(s);
        let r = d.partition_point(|&x| x < self.u).min(d.len() - 1);
        let l = r.saturating_sub(1);
        let (a, b) = (self.route[l], self.route[r]);
        let k = if l == r {
            0.
        } else {
            (self.u - d[l]) / (d[r] - d[l])
        };
        let loc = |i: usize| if self.points { dots[i] } else { pivots[i] };
        let basis = |i: usize| tf[if self.points { s.points[i].joint } else { i }].0;
        let p = mix(loc(a), loc(b), k);
        let axes = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
            .map(|v| mix(basis(a).vector(v), basis(b).vector(v), k));
        let map = LayerMap::basis(axes).shift(p);
        if map.local(p).is_some() {
            map
        } else {
            basis(a).shift(sub(p, basis(a).point([0.; 3])))
        }
    }
    pub fn fires(&self, t: u32, s: &MotionSample, prev: Option<&MotionSample>) -> bool {
        if !self.enabled || t < self.start || self.end.is_some_and(|e| t >= e) {
            return false;
        }
        if self.drive == Drive::Marker {
            return self.markers.binary_search(&t).is_ok();
        }
        if self.drive == Drive::Contact {
            return prev.is_some_and(|p| {
                p.position[1] > self.threshold && s.position[1] <= self.threshold
            });
        }
        if !(t - self.start).is_multiple_of(self.interval) {
            return false;
        }
        match self.drive {
            Drive::Always => true,
            Drive::Speed => s.speed() >= self.threshold,
            Drive::Spin => s.spin >= self.threshold,
            Drive::Turn => s.turn >= self.threshold,
            _ => false,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Signal {
    pub sample: MotionSample,
    pub pose: Option<InstancePose>,
    pub fired: bool,
    pub emitted: usize,
}
#[derive(Default)]
pub struct Report {
    pub signals: Vec<Signal>,
    pub body: usize,
    pub accents: usize,
    pub rejected: usize,
    pub overlaps: [usize; 3],
    pub hot: Vec<(Vec3, [u8; 3])>,
}
pub(in crate::effect) struct Dot {
    pub position: Vec3,
    pub dust: ParticleIR,
    pub index: u32,
}
pub(in crate::effect) struct Plan {
    pub rows: Vec<Vec<Dot>>,
    pub reports: Vec<Report>,
}
