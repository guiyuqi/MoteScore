//! Yaw-only Minecraft frames. Rehearsal paths are relative to a cast's spawn.
//! In live play they are replaced by two bound entities, without changing the zone.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Caster,
    Target,
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Heading {
    Caster,
    Target,
    World,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub origin: Origin,
    pub heading: Heading,
    /// Local tick, inclusive. 0 snapshots immediately, None tracks throughout.
    pub lock: Option<u32>,
    pub reach: u32,
    pub caster: [[f64; 2]; 2],
    pub target: [[f64; 2]; 2],
    pub yaw: [i32; 2],
    pub travel: u32,
}
impl Default for Binding {
    fn default() -> Self {
        Self {
            origin: Origin::Caster,
            heading: Heading::Caster,
            lock: Some(20),
            reach: 32,
            caster: [[-1., -2.], [1., -2.]],
            target: [[-3., 1.], [3., 1.]],
            yaw: [45, -45],
            travel: 30,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Region {
    Circle { radius: f64 },
    Sector { radius: f64, angle: u32 },
    Lane { length: f64, width: f64 },
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Impact {
    pub tick: u32,
    pub region: Region,
    pub height: f64,
    #[serde(default)]
    pub on_hit: String,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub bind: Binding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impact: Option<Impact>,
    #[serde(default)]
    pub link: bool,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Pose {
    pub pos: [f64; 3],
    pub yaw: f64,
}
impl Pose {
    pub fn world(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (s, c) = libm::sincos(self.yaw.to_radians());
        [
            self.pos[0] + x * c - z * s,
            self.pos[1] + y,
            self.pos[2] + x * s + z * c,
        ]
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Sample {
    pub caster: Pose,
    pub target: [f64; 3],
    pub frame: Pose,
    pub locked: bool,
}
impl Binding {
    pub fn needs_target(&self) -> bool {
        self.origin == Origin::Target || self.heading == Heading::Target
    }
    pub fn sample(&self, t: u32) -> Sample {
        let interp = |[a, b]: [[f64; 2]; 2], time: u32| {
            let f = time.min(self.travel) as f64 / self.travel as f64;
            [a[0] + (b[0] - a[0]) * f, 0., a[1] + (b[1] - a[1]) * f]
        };
        let yaw = |time: u32| {
            self.yaw[0] as f64
                + (self.yaw[1] - self.yaw[0]) as f64 * time.min(self.travel) as f64
                    / self.travel as f64
        };
        let at = t.min(self.lock.unwrap_or(t));
        let src = interp(self.caster, at);
        let dst = interp(self.target, at);
        let pos = if self.origin == Origin::Caster {
            src
        } else {
            dst
        };
        let heading = match self.heading {
            Heading::Caster => yaw(at),
            Heading::World => 0.,
            Heading::Target => {
                let (x, z) = (dst[0] - src[0], dst[2] - src[2]);
                if x.hypot(z) < 1e-5 {
                    yaw(at)
                } else {
                    -libm::atan2(x, z).to_degrees()
                }
            }
        };
        Sample {
            caster: Pose {
                pos: interp(self.caster, t),
                yaw: yaw(t),
            },
            target: interp(self.target, t),
            frame: Pose { pos, yaw: heading },
            locked: self.lock.is_some_and(|l| t >= l),
        }
    }
}
impl Anchor {
    pub fn check(&self, len: u32, scale: f64) -> Result<()> {
        let b = &self.bind;
        ensure!(
            (1..=4095).contains(&b.travel)
                && b.lock.is_none_or(|l| l < len)
                && (1..=96).contains(&b.reach)
                && b.yaw.iter().all(|v| (-180..=180).contains(v))
                && b.caster
                    .iter()
                    .chain(&b.target)
                    .flatten()
                    .all(|v| v.abs() <= 24.),
            "锚点路径、射程或锁定时间无效"
        );
        ensure!(
            b.origin != Origin::Target || b.heading != Heading::Target,
            "目标自身不能面向自己"
        );
        if b.needs_target() {
            for t in [0, b.lock.unwrap_or(len - 1)] {
                let s = b.sample(t);
                ensure!(
                    (s.target[0] - s.caster.pos[0]).hypot(s.target[2] - s.caster.pos[2])
                        <= b.reach as f64,
                    "预演目标超过追踪距离，请缩短路线或增加射程"
                );
            }
        }
        if self.link {
            ensure!(
                self.impact.is_none()
                    && b.heading == Heading::Target
                    && b.lock.is_none()
                    && scale == 1.,
                "连线需要持续瞄准、无判定、倍率 1"
            );
        }
        if let Some(i) = &self.impact {
            ensure!(
                i.tick < len
                    && b.lock.is_none_or(|t| t <= i.tick)
                    && (0.1..=8.).contains(&i.height)
                    && (i.on_hit.is_empty() || crate::scene::runtime::valid_function(&i.on_hit)),
                "命中时间、垂直容差或回调函数无效"
            );
            let dim = |v: f64| (0.05..=32.).contains(&(v * scale));
            ensure!(
                match i.region {
                    Region::Circle { radius } => dim(radius),
                    Region::Sector { radius, angle } => dim(radius) && (15..=300).contains(&angle),
                    Region::Lane { length, width } => dim(length) && dim(width),
                },
                "判定范围无效，缩放后各尺寸须在 0.05 至 32 格之间"
            );
        }
        Ok(())
    }
    pub fn point(&self, t: u32, p: [f64; 3]) -> [f64; 3] {
        let s = self.bind.sample(t);
        if self.link {
            let [_, y, u] = p;
            let a = s.caster.pos;
            [
                a[0] + (s.target[0] - a[0]) * u,
                y,
                a[2] + (s.target[2] - a[2]) * u,
            ]
        } else {
            s.frame.world(p)
        }
    }
}
impl Region {
    /// Local +Z is forward. The same perimeter drives the two particle layers
    /// and the editor overlay. The origin is the midpoint of a lane's near edge.
    pub fn edge(self, u: f64) -> [f64; 3] {
        match self {
            Self::Circle { radius: r } => {
                let (s, c) = libm::sincos(u * std::f64::consts::TAU);
                [r * s, 0., r * c]
            }
            Self::Sector { radius: r, angle } => {
                let a = (angle as f64).to_radians();
                let t = u * (2. + a);
                let theta = (t - 1.).clamp(0., a) - a / 2.;
                let len = r * t.min(1.).min(2. + a - t);
                [len * libm::sin(theta), 0., len * libm::cos(theta)]
            }
            Self::Lane {
                length: r,
                width: w,
            } => {
                let t = u * 2. * (r + w);
                let x = t.min(w) - (t - w - r).clamp(0., w);
                let z = (t - w).clamp(0., r) - (t - w * 2. - r).max(0.);
                [x - w / 2., 0., z]
            }
        }
    }
}
// Server math uses fixed point so that even world-border coordinates fit i32.
pub(crate) const GRID: i32 = 64;
pub(crate) const BASIS: i32 = 16 * GRID;
pub(crate) const ANGLE: i32 = 256;
impl Impact {
    pub fn contains(&self, pivot: Pose, feet: [f64; 3], scale: f64) -> bool {
        let q = |v: f64| libm::floor(v * GRID as f64) as i64;
        let delta = |pt: [f64; 3], j: usize| q(pt[j]) - q(pivot.pos[j]);
        let (x, z) = (delta(feet, 0), delta(feet, 2));
        if delta(feet, 1).abs() > q(self.height) || x.abs() > 4096 || z.abs() > 4096 {
            return false;
        }
        let probe = pivot.world([0., 0., 16.]);
        let (a, b) = (delta(probe, 0), delta(probe, 2));
        let f = x * a + z * b;
        let side = (x * b - z * a).abs();
        let circle = |r: f64| x * x + z * z <= q(r * scale).pow(2);
        match self.region {
            Region::Circle { radius } => circle(radius),
            Region::Sector { radius, angle } => {
                let (sin, cos) = half_angle(angle);
                circle(radius) && f * sin >= side * cos
            }
            Region::Lane { length, width } => {
                f >= 0
                    && f <= q(length * scale) * BASIS as i64
                    && side <= q(width * scale / 2.) * BASIS as i64
            }
        }
    }
}
pub(crate) fn half_angle(angle: u32) -> (i64, i64) {
    let (s, c) = libm::sincos((angle as f64 / 2.).to_radians());
    (
        (s * ANGLE as f64).round() as i64,
        (c * ANGLE as f64).round() as i64,
    )
}
