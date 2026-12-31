//! A small, ordered joint tree. Skin in bind space once per tick, then apply the
//! existing layer, group, motion and instance transforms. No runtime entities.
use super::{LayerMap, Vec3, valid_vec};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
pub mod animation;
pub mod plume;
pub mod retarget;
mod skin;
pub use skin::Influence;
mod performance;
use animation::Animation;
pub use performance::{Aim, Analysis, Clip, Goal, Knot, Performance, Travel};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Joint {
    pub pivot: Vec3,
    pub parent: Option<usize>,
    pub gain: f64,
    #[serde(default)]
    pub bias: Vec3,
    #[serde(default)]
    pub poses: Vec<Pose>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub tick: u32,
    pub angle: Vec3,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// An empty list uses the original joint-parent interpolation, byte for byte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weights: Vec<Influence>,
    pub at: Vec3,
    pub joint: usize,
    /// Remaining influence belongs to the parent or, at the root, bind space.
    pub weight: f64,
    pub color: Vec3,
    pub grain: f64,
    #[serde(default)]
    pub pin: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub ends: [usize; 2],
    pub samples: usize,
    /// Midpoint offset of a quadratic control, in bind coordinates.
    #[serde(default)]
    pub bend: Vec3,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Wave,
    Flap,
    Breath,
    Open,
    Follow,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub mode: Mode,
    pub amplitude: Vec3,
    pub period: u32,
    pub delay: f64,
    pub phase: f64,
    #[serde(default)]
    pub start: u32,
    #[serde(default)]
    pub end: Option<u32>,
}
impl Action {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (2..=72000).contains(&self.period)
                && self.amplitude.iter().all(|v| v.abs() <= 360.)
                && self.delay.abs() <= 1.
                && self.phase.abs() <= 100.
                && self.start < 72000
                && self.end.is_none_or(|e| e > self.start && e <= 72000),
            "动作参数或区间无效"
        );
        Ok(())
    }
    fn value(&self, t: u32, depth: usize, side: f64) -> Vec3 {
        if t < self.start || self.end.is_some_and(|e| t >= e) {
            return [0.; 3];
        }
        let phase = (t - self.start) as f64 / self.period as f64 + self.phase;
        self.phase_value(phase, depth, side)
    }
    fn phase_value(&self, phase: f64, depth: usize, side: f64) -> Vec3 {
        let offset = depth as f64 * self.delay;
        let a = libm::sin(TAU * (phase - offset));
        let value = match self.mode {
            Mode::Wave => a,
            Mode::Flap => side * a,
            Mode::Breath => 0.5 - 0.5 * libm::cos(TAU * (phase - offset)),
            Mode::Open => smooth((phase - offset).clamp(0., 1.)),
            Mode::Follow => {
                (a + 0.5 * libm::sin(TAU * (phase - offset - self.delay)))
                    / 1.5
                    / (1. + depth as f64 * 0.12)
            }
        };
        self.amplitude.map(|v| v * value)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Skeleton {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plume: Option<Box<plume::Settings>>,
    pub joints: Vec<Joint>,
    pub points: Vec<Point>,
    pub edges: Vec<Edge>,
    pub actions: Vec<Action>,
    /// View planes XY, YZ, XZ. Empty mask disables automatic protection.
    pub views: [bool; 3],
    pub gap: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub performance: Option<Performance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<Box<Animation>>,
}

fn smooth(t: f64) -> f64 {
    t * t * (3. - 2. * t)
}
fn mix(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn length(v: Vec3) -> f64 {
    libm::sqrt(super::array::dot(v, v))
}
fn valid_angle(v: Vec3) -> bool {
    v.iter().all(|x| x.abs() <= 3600.)
}
impl Joint {
    pub fn angles(&self, t: u32) -> Vec3 {
        let n = self.poses.partition_point(|k| k.tick <= t);
        let v = match (self.poses.get(n.wrapping_sub(1)), self.poses.get(n)) {
            (Some(a), Some(b)) => mix(
                a.angle,
                b.angle,
                smooth((t - a.tick) as f64 / (b.tick - a.tick) as f64),
            ),
            (Some(k), _) | (_, Some(k)) => k.angle,
            _ => [0.; 3],
        };
        add(self.bias, v)
    }
}
pub struct Frame {
    // Bindings are evaluated before any projected overlap correction.
    pub sockets: Vec<LayerMap>,
    pub pivots: Vec<Vec3>,
    pub dots: Vec<Vec3>,
    pub keep: Vec<bool>,
    pub overlaps: [usize; 3],
}

impl Skeleton {
    pub fn count(&self) -> usize {
        self.edges
            .iter()
            .fold(self.points.len(), |n, e| n.saturating_add(e.samples))
    }
    pub fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            (1..=64).contains(&self.joints.len())
                && (1..=256).contains(&self.points.len())
                && self.edges.len() <= 256
                && self.count() <= 512
                && self.actions.len() <= 8
                && (0.001..=16.).contains(&self.gap),
            "骨架规模、动作层数或投影间距越界"
        );
        for (i, b) in self.joints.iter().enumerate() {
            ensure!(
                valid_vec(b.pivot)
                    && valid_angle(b.bias)
                    && b.gain.abs() <= 4.
                    && if i == 0 {
                        b.parent.is_none()
                    } else {
                        b.parent.is_some_and(|p| p < i)
                    }
                    && b.poses.len() <= 256
                    && b.poses
                        .iter()
                        .all(|k| k.tick < duration && valid_angle(k.angle))
                    && b.poses.windows(2).all(|w| w[0].tick < w[1].tick),
                "关节 {} 的父级、角度或姿态关键帧无效",
                i + 1
            );
        }
        for p in &self.points {
            ensure!(
                valid_vec(p.at)
                    && p.valid_weights(self.joints.len())
                    && p.joint < self.joints.len()
                    && (0.0..=1.).contains(&p.weight)
                    && p.color.iter().all(|v| (0.0..=1.).contains(v))
                    && (0.05..=8.).contains(&p.grain),
                "造型点坐标、颜色或绑定无效"
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        for e in &self.edges {
            let [a, b] = e.ends;
            ensure!(
                a != b
                    && a.max(b) < self.points.len()
                    && seen.insert((a.min(b), a.max(b)))
                    && e.samples <= 64
                    && valid_vec(e.bend),
                "连线端点重复、缺失或采样过多"
            );
        }
        if let Some(p) = &self.plume {
            p.validate(self, duration)?;
        }
        for a in &self.actions {
            a.validate()?;
        }
        if let Some(p) = &self.performance {
            p.validate(self, duration)?;
        }
        if let Some(a) = &self.animation {
            a.validate(self, duration)?;
        }
        Ok(())
    }
    pub fn bind_nearest(&mut self) {
        for p in &mut self.points {
            let (idx, j) = self
                .joints
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    length(sub(p.at, a.1.pivot)).total_cmp(&length(sub(p.at, b.1.pivot)))
                })
                .unwrap();
            p.weights.clear();
            p.joint = idx;
            p.weight = j.parent.map_or(1., |parent| {
                let ancestor = self.joints[parent].pivot;
                let d = length(sub(p.at, ancestor));
                d / (d + length(sub(p.at, j.pivot))).max(1e-9)
            });
        }
    }
    pub fn remove_point(&mut self, index: usize) {
        if self.points.len() <= 1 || index >= self.points.len() {
            return;
        }
        if let Some(p) = &mut self.plume {
            p.remove(index, true);
            if p.tracks.is_empty() {
                self.plume = None;
            }
        }
        self.points.remove(index);
        self.edges.retain(|e| !e.ends.contains(&index));
        for e in &mut self.edges {
            for i in &mut e.ends {
                if *i > index {
                    *i -= 1;
                }
            }
        }
    }
    pub fn remove_joint(&mut self, index: usize) {
        if index == 0 || index >= self.joints.len() {
            return;
        }
        if let Some(a) = &mut self.animation {
            if !a.clips.is_empty() {
                return;
            }
            a.remove(index);
        }
        if let Some(p) = &mut self.plume {
            p.remove(index, false);
            if p.tracks.is_empty() {
                self.plume = None;
            }
        }
        let parent = self.joints.remove(index).parent.unwrap();
        let remap = |i: usize| {
            if i == index {
                parent
            } else {
                i - usize::from(i > index)
            }
        };
        if let Some(p) = &mut self.performance {
            p.spine.retain(|&i| i != index);
            for j in &mut p.spine {
                *j = remap(*j)
            }
            if p.spine.len() < 2 {
                p.spine.clear();
                p.path.clear();
                p.closed = false
            }
            if let Some(a) = &mut p.aim {
                if a.joint == index {
                    p.aim = None
                } else {
                    a.joint = remap(a.joint)
                }
            }
            p.goals.retain(|g| g.base != index && g.tip != index);
            for g in &mut p.goals {
                g.base = remap(g.base);
                g.tip = remap(g.tip)
            }
            p.clips
                .retain(|c| c.mask.is_empty() || c.mask.iter().any(|&i| i != index));
            for c in &mut p.clips {
                c.mask.retain(|&i| i != index);
                for j in &mut c.mask {
                    *j = remap(*j)
                }
            }
        }
        for b in &mut self.joints {
            b.parent = b.parent.map(remap);
        }
        for p in &mut self.points {
            p.joint = remap(p.joint);
            if !p.weights.is_empty() {
                let mut w = std::mem::take(&mut p.weights);
                for e in &mut w {
                    e.joint = remap(e.joint)
                }
                p.assign(w);
            }
        }
    }
    pub fn style(&self) -> Vec<(Vec3, f64)> {
        let mut dots: Vec<_> = self.points.iter().map(|p| (p.color, p.grain)).collect();
        for e in &self.edges {
            let [a, b] = e.ends.map(|i| &self.points[i]);
            for i in 1..=e.samples {
                let f = i as f64 / (e.samples + 1) as f64;
                dots.push((mix(a.color, b.color, f), a.grain + (b.grain - a.grain) * f));
            }
        }
        dots
    }
    /// A validated tree always has parents before children.
    pub fn frame(&self, t: u32) -> Frame {
        let path = self.performance.as_ref().map(performance::Path::build);
        self.pose(t, path.as_ref())
    }
    /// Sample a joint even on skeletons without secondary plume tracks.
    /// Keep its solved axes and place the local origin at the pivot.
    pub(super) fn joint_poses(&self, duration: u32, index: usize) -> Vec<LayerMap> {
        let path = self.performance.as_ref().map(performance::Path::build);
        (0..duration)
            .map(|t| {
                let pose = self.solved(t, path.as_ref());
                let axes = pose.transforms[index].0;
                axes.shift(sub(pose.pivots[index], axes.point([0.; 3])))
            })
            .collect()
    }
    pub(super) fn bake(&self, duration: u32) -> Vec<Frame> {
        let path = self.performance.as_ref().map(performance::Path::build);
        (0..duration).map(|t| self.pose(t, path.as_ref())).collect()
    }
    fn solved(&self, t: u32, path: Option<&performance::Path>) -> animation::Solved {
        let (shift, growth, free) = self
            .animation
            .as_ref()
            .map_or(([0.; 3], 1., LayerMap::identity()), |a| a.root(t));
        let mut transforms: Vec<(LayerMap, usize)> = Vec::new();
        let mut pivots = Vec::new();
        for joint in &self.joints {
            let (parent, depth) = joint.parent.map_or((LayerMap::identity(), 0), |id| {
                (transforms[id].0, transforms[id].1 + 1)
            });
            let side = if joint.pivot[0] < self.joints[0].pivot[0] {
                -1.
            } else {
                1.
            };
            let mut angles = joint.angles(t);
            let index = pivots.len();
            if let Some(a) = &self.animation {
                angles = a.angles(index, t, angles)
            }
            let mut scale = if index == 0 { growth } else { 1. };
            for act in &self.actions {
                let delta = act.value(t, depth, side).map(|v| v * joint.gain);
                if act.mode == Mode::Breath {
                    if depth == 0 {
                        scale = (scale + delta[0] * 0.01).clamp(0.05, 4.);
                    }
                } else {
                    angles = add(angles, delta);
                }
            }
            if let Some(p) = &self.performance {
                for c in &p.clips {
                    c.apply(
                        t,
                        (pivots.len(), depth, side, joint.gain),
                        &mut angles,
                        &mut scale,
                    );
                }
            }
            if let Some([lo, hi]) = self.animation.as_ref().and_then(|a| a.parts[index].limits) {
                angles = std::array::from_fn(|i| angles[i].clamp(lo[i], hi[i]));
            }
            let local = LayerMap::rotation(angles).resized(scale);
            let pos = self
                .animation
                .as_ref()
                .map_or(joint.pivot, |a| add(joint.pivot, a.translation(index, t)));
            let offset = sub(pos, local.vector(joint.pivot));
            transforms.push((parent.compose(local.shift(offset)), depth));
            pivots.push(parent.point(pos));
        }
        if self.animation.is_some() {
            for ((m, _), v) in transforms.iter_mut().zip(&mut pivots) {
                *m = m.shift(shift);
                *v = add(*v, shift);
            }
        }
        let root = if let (Some(p), Some(path)) = (&self.performance, path) {
            p.solve(self, t, path, &mut transforms, &mut pivots)
        } else if self.animation.is_some() {
            let p = Performance {
                bend_deg: 180.,
                ..Default::default()
            };
            p.solve(
                self,
                t,
                &performance::Path::build(&p),
                &mut transforms,
                &mut pivots,
            )
        } else {
            LayerMap::identity()
        };
        let root = if self.animation.is_some() {
            let at = self.joints[0].pivot;
            root.compose(free.shift(sub(add(at, shift), free.vector(at))))
        } else {
            root
        };
        animation::Solved {
            transforms,
            pivots,
            root,
        }
    }
    fn pose(&self, t: u32, path: Option<&performance::Path>) -> Frame {
        let animation::Solved {
            transforms,
            pivots,
            root,
        } = self.solved(t, path);
        let skin = |p: &Point, v: Vec3| {
            if !p.weights.is_empty() {
                return p.weights.iter().fold([0.; 3], |pos, w| {
                    add(pos, transforms[w.joint].0.point(v).map(|x| x * w.weight))
                });
            }
            let parent = self.joints[p.joint].parent;
            mix(
                parent.map_or_else(
                    || {
                        if self.performance.is_some() || self.animation.is_some() {
                            root.point(v)
                        } else {
                            v
                        }
                    },
                    |i| transforms[i].0.point(v),
                ),
                transforms[p.joint].0.point(v),
                p.weight,
            )
        };
        let mut dots: Vec<_> = self.points.iter().map(|p| skin(p, p.at)).collect();
        let mut keep: Vec<_> = self.points.iter().map(|p| p.pin).collect();
        for e in &self.edges {
            let [a, b] = e.ends;
            let [p, q] = [&self.points[a], &self.points[b]];
            let mid = mix(dots[a], dots[b], 0.5);
            let bend = mix(
                sub(skin(p, add(p.at, e.bend)), dots[a]),
                sub(skin(q, add(q.at, e.bend)), dots[b]),
                0.5,
            );
            let control = add(mid, bend);
            for i in 1..=e.samples {
                let u = i as f64 / (e.samples + 1) as f64;
                dots.push(mix(mix(dots[a], control, u), mix(control, dots[b], u), u));
                keep.push(false);
            }
        }
        let sockets = self
            .plume
            .as_ref()
            .map(|p| {
                p.tracks
                    .iter()
                    .map(|a| a.socket(self, &transforms, &pivots, &dots))
                    .collect()
            })
            .unwrap_or_default();
        let mut f = Frame {
            sockets,
            pivots,
            dots,
            keep,
            overlaps: [0; 3],
        };
        f.protect(self.views, self.gap);
        f
    }
}

// Axis-aligned local views, independent of the editor camera and of player facing.
// Keep pins and the eight support directions per selected view. A crowded point
// can move by at most a fraction of the gap, without changing sample identity.
impl Frame {
    pub fn remaining(&self, gap: f64) -> [usize; 3] {
        let mut result = [0; 3];
        for (n, [x, y]) in [[0, 1], [2, 1], [0, 2]].into_iter().enumerate() {
            for (i, a) in self.dots.iter().enumerate() {
                for b in &self.dots[..i] {
                    let u = a[x] - b[x];
                    let v = a[y] - b[y];
                    result[n] += usize::from(u * u + v * v < gap * gap);
                }
            }
        }
        result
    }
    fn protect(&mut self, views: [bool; 3], gap: f64) {
        let mut moves = vec![[0.; 3]; self.dots.len()];
        for (n, [u, v]) in [[0, 1], [2, 1], [0, 2]].into_iter().enumerate() {
            if views[n] {
                for (a, b) in [
                    (1., 0.),
                    (-1., 0.),
                    (0., 1.),
                    (0., -1.),
                    (1., 1.),
                    (1., -1.),
                    (-1., 1.),
                    (-1., -1.),
                ] {
                    let score = |p: &Vec3| p[u] * a + p[v] * b;
                    let i = (0..self.dots.len())
                        .max_by(|i, j| score(&self.dots[*i]).total_cmp(&score(&self.dots[*j])))
                        .unwrap();
                    self.keep[i] = true;
                }
            }
            for (i, p) in self.dots.iter().enumerate() {
                for (j, q) in self.dots[..i].iter().enumerate() {
                    let mut diff = [0.; 3];
                    diff[u] = p[u] - q[u];
                    diff[v] = p[v] - q[v];
                    if diff[u].abs() >= gap || diff[v].abs() >= gap {
                        continue;
                    }
                    let d = length(diff);
                    if d >= gap {
                        continue;
                    }
                    self.overlaps[n] += 1;
                    if !views[n] {
                        continue;
                    }
                    if d < gap * 0.01 {
                        diff = [0.; 3];
                        diff[u] = gap * 0.01;
                    }
                    let push = diff.map(|c| c * (gap - d) * 0.5 / d.max(gap * 0.01));
                    moves[i] = add(moves[i], push);
                    moves[j] = sub(moves[j], push);
                }
            }
        }
        if views.iter().any(|v| *v) {
            for (p, delta) in self.dots.iter_mut().zip(moves) {
                let factor = (0.45 * gap / length(delta).max(1e-12)).min(1.);
                *p = add(*p, delta.map(|v| v * factor));
            }
        }
    }
}
pub(super) struct Baked {
    pub frames: Vec<Frame>,
    pub size: Vec<f64>,
}
