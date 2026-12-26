//! A contact surface in its authored rest coordinates. The display samples
//! and solver both consume this pose. The display never feeds the solver.
use super::{Effect, Shape, Surface, Vec3, add, cross, delta, dot, geometry::unit, idx, mul, norm};
use crate::effect::kinematics;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
mod outline;
mod probe;
mod sweep;
pub use outline::Mark;
pub(super) use sweep::Motion;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Hidden,
    Rails,
    #[default]
    Outline,
    Grid,
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    pub angle: f64,
    pub scale: f64,
    pub offset: Vec3,
    pub smooth: bool,
}
impl Default for Key {
    fn default() -> Self {
        Self {
            tick: 0,
            angle: 0.,
            scale: 1.,
            offset: [0.; 3],
            smooth: true,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Design {
    pub source: String,
    pub mode: Mode,
    pub divisions: u32,
    pub interval: u32,
    pub color: Vec3,
    pub back: Vec3,
    pub accent: Vec3,
    pub size: f64,
    pub glow: u32,
    pub adaptive: bool,
    pub replace: bool,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub angle: f64,
    pub keys: Vec<Key>,
    pub inherit: f64,
    pub orient: bool,
}
impl Default for Design {
    fn default() -> Self {
        Self {
            source: String::new(),
            mode: Mode::Outline,
            divisions: 9,
            interval: 3,
            color: [0.28, 0.97, 0.85],
            back: [0.25, 0.53, 0.76],
            accent: [1., 0.72, 0.31],
            size: 0.52,
            glow: 0,
            adaptive: true,
            replace: false,
            pivot: [0.; 3],
            axis: [0., 0., 1.],
            angle: 0.,
            keys: vec![],
            inherit: 1.,
            orient: false,
        }
    }
}
#[derive(Debug, Default, Clone, Serialize)]
pub struct Stats {
    pub emitted: usize,
    pub dropped: usize,
    pub protected: usize,
    pub missed: usize,
    pub refresh: usize,
    pub peak: usize,
    pub peak_tick: usize,
}
fn lerp(a: Vec3, b: Vec3, u: f64) -> Vec3 {
    add(a, mul(delta(b, a), u))
}
fn rotate(v: Vec3, n: Vec3, angle: f64) -> Vec3 {
    if angle == 0. {
        return v;
    }
    let (s, c) = libm::sincos(angle);
    add(
        add(mul(v, c), mul(cross(n, v), s)),
        mul(n, dot(n, v) * (1. - c)),
    )
}
const XYZ: [Vec3; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
impl Design {
    pub fn at(&self, t: f64) -> Key {
        let i = self.keys.partition_point(|k| f64::from(k.tick) <= t);
        let a = if i == 0 {
            Key::default()
        } else {
            self.keys[i - 1]
        };
        let mut key = Key {
            tick: t as u32,
            ..a
        };
        if let Some(&b) = self.keys.get(i)
            && b.tick > a.tick
        {
            let mut u = ((t - a.tick as f64) / (b.tick - a.tick) as f64).clamp(0., 1.);
            if a.smooth {
                u = u * u * (3. - 2. * u);
            }
            key.angle = a.angle + (b.angle - a.angle) * u;
            key.scale = a.scale + (b.scale - a.scale) * u;
            key.offset = lerp(a.offset, b.offset, u);
        }
        key
    }
    pub(super) fn validate(&self, e: &Effect, s: &Surface) -> Result<()> {
        idx(e, &self.source)?;
        ensure!(
            s.shape != Shape::Terrain,
            "场地快照不支持造型，请另加规则交互面"
        );
        let vector = |v: Vec3| v.iter().all(|x| x.abs() <= 1e4);
        ensure!(
            self.keys.len() <= 256
                && self.angle.abs() <= 36000.
                && norm(self.axis) > 1e-8
                && vector(self.axis)
                && vector(self.pivot)
                && (0.0..=1.).contains(&self.inherit),
            "交互面轴心、转轴、角度、继承或关键帧数量无效"
        );
        ensure!(
            (1..=128).contains(&self.divisions)
                && (1..=60).contains(&self.interval)
                && self.glow <= 240
                && (0.01..=4.).contains(&self.size)
                && self
                    .color
                    .iter()
                    .chain(&self.back)
                    .chain(&self.accent)
                    .all(|x| (0.0..=1.).contains(x)),
            "交互面轮廓采样或颜色无效"
        );
        let mut prev = Key::default();
        for (i, &k) in self.keys.iter().enumerate() {
            ensure!(
                k.tick < e.duration
                    && (i == 0 || k.tick > prev.tick)
                    && k.angle.abs() <= 36000.
                    && vector(k.offset)
                    && (0.05..=20.).contains(&k.scale),
                "交互面关键帧越界或时间重复"
            );
            if k.tick > prev.tick {
                let mid = prev.tick + (k.tick - prev.tick - 1) / 2;
                ensure!(
                    (self.at((mid + 1) as f64).angle - self.at(mid as f64).angle).abs()
                        <= 180. + 1e-8,
                    "交互面每刻旋转过快，请拉开关键帧或减小角度"
                );
            }
            prev = k;
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub center: Vec3,
    pub pivot: Vec3,
    pub scale: f64,
    axes: [Vec3; 3],
}
impl Pose {
    pub fn direction(&self, [x, y, z]: Vec3) -> Vec3 {
        add(
            add(mul(self.axes[0], x), mul(self.axes[1], y)),
            mul(self.axes[2], z),
        )
    }
    pub fn vector(&self, v: Vec3) -> Vec3 {
        mul(self.direction(v), self.scale)
    }
    pub fn point(&self, p: Vec3) -> Vec3 {
        add(self.center, self.vector(p))
    }
    pub fn inverse_direction(&self, d: Vec3) -> Vec3 {
        self.axes.map(|v| dot(d, v))
    }
    pub fn local(&self, p: Vec3) -> Vec3 {
        mul(
            self.inverse_direction(delta(p, self.center)),
            1. / self.scale,
        )
    }
    pub fn motion(&self, other: &Self, reach: f64) -> f64 {
        norm(delta(self.center, other.center))
            + reach
                * ((self.scale - other.scale).abs()
                    + self
                        .axes
                        .iter()
                        .zip(other.axes)
                        .map(|(&a, b)| norm(delta(a, b)))
                        .fold(0., f64::max)
                        * self.scale.max(other.scale))
    }
}
impl Surface {
    pub(super) fn pose(&self, e: &Effect, t: u32) -> Pose {
        let origin = self.origin(e, t);
        let Some(d) = &self.design else {
            return Pose {
                center: origin,
                pivot: origin,
                scale: 1.,
                axes: XYZ,
            };
        };
        let key = d.at(t as f64);
        let orient = if d.orient {
            self.bind
                .as_deref()
                .and_then(|id| idx(e, id).ok())
                .map(|i| kinematics::world(&e.emitters[i], &e.parents, &e.offsets, 0, t).1)
        } else {
            None
        };
        let frame = |p| orient.map_or(p, |m| m.vector(p));
        let pivot = add(
            add(delta(origin, self.center), key.offset),
            frame(add(self.center, d.pivot)),
        );
        let n = unit(d.axis);
        let axes = XYZ.map(|v| frame(rotate(v, n, (d.angle + key.angle).to_radians())));
        let mut pose = Pose {
            center: origin,
            pivot,
            axes,
            scale: key.scale,
        };
        pose.center = delta(pivot, pose.vector(d.pivot));
        pose
    }
}
impl Effect {
    pub fn surface_pose(&self, i: usize, t: u32) -> Option<Pose> {
        let s = self.contacts.as_ref()?.program.surfaces.get(i)?;
        (t < self.duration).then(|| s.pose(self, t))
    }
    pub fn surface_pose_for(&self, s: &Surface, t: u32) -> Option<Pose> {
        if t >= self.duration {
            return None;
        }
        if let Some(id) = &s.bind {
            let layer = idx(self, id).ok()?;
            if s.anchor
                .is_some_and(|i| i >= self.emitters[layer].geometry.samples.len())
            {
                return None;
            }
        }
        Some(s.pose(self, t))
    }
    pub fn surface_stats(&self, i: usize) -> Option<&Stats> {
        self.contacts.as_ref()?.simulation.as_ref()?.surfaces.get(i)
    }
}
