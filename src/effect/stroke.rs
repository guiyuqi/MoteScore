//! Editable strokes. The input path, appearance profile and writing clock are
//! independent of the candidate budget. Distances live in bind-space arc units.
use super::{
    Vec3,
    array::{cross, dot},
    geometry::{distance, lerp},
    skeleton::Skeleton,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

mod bake;
mod edit;
pub use edit::{MotionEdit, edit_motions, motion_layers, motions};
pub(super) mod flex;
pub use flex::{Bend, Bind, Flex, StrokePose};
pub(super) mod motion;
pub use motion::{Drive, ReleaseCue, StrokeMotion, TipSample, WindKind, WindZone};
pub mod palette;
mod path;
pub mod refine;
pub(super) use refine::FinishPass;
pub use refine::{Dab, Look, LookKey, Refine};
mod temporal;
pub(super) use bake::{Baked, STRIDE};
use path::Path;
pub(super) use temporal::Plan as TemporalPlan;
pub use temporal::{Temporal, TemporalMode};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub name: String,
    /// Full width across the ribbon, in blocks.
    pub width: Vec<(f64, f64)>,
    pub grain: Vec<(f64, f64)>,
    pub density: Vec<(f64, f64)>,
    pub colors: Vec<(f64, Vec3)>,
    pub feather: f64,
    pub scatter: f64,
    pub twist: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Forward,
    Reverse,
    Center,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Write {
    pub start: u32,
    pub duration: u32,
    pub direction: Direction,
    pub ease: f64,
    pub hold: u32,
    pub fade: u32,
    pub tip: usize,
    pub glow: f64,
}
impl Default for Write {
    fn default() -> Self {
        Self {
            start: 0,
            duration: 0,
            direction: Direction::Forward,
            ease: 0.8,
            hold: 0,
            fade: 0,
            tip: 0,
            glow: 0.,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wind {
    pub vector: Vec3,
    pub period: u32,
    pub phase: f64,
}
impl Default for Wind {
    fn default() -> Self {
        Self {
            vector: [0.; 3],
            period: 80,
            phase: 0.,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stroke {
    pub points: Vec<Vec3>,
    pub count: usize,
    pub closed: bool,
    pub smooth: f64,
    pub normal: Vec3,
    pub style: Style,
    pub write: Write,
    pub wind: Wind,
    #[serde(skip_serializing_if = "Temporal::is_default")]
    pub temporal: Temporal,
    pub protect: Vec<f64>,
    pub fill: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rig: Option<Box<Skeleton>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flex: Option<Flex>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bind: Option<Bind>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drives: Vec<Drive>,
}
impl Default for Stroke {
    fn default() -> Self {
        Self {
            points: vec![],
            count: 32,
            closed: false,
            smooth: 0.72,
            normal: [0., 0., 1.],
            style: Style::default(),
            write: Write::default(),
            wind: Wind::default(),
            temporal: Temporal::default(),
            protect: vec![],
            fill: false,
            rig: None,
            flex: None,
            bind: None,
            drives: vec![],
        }
    }
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: Vec3, x: f64) -> Vec3 {
    a.map(|v| v * x)
}
fn unit(a: Vec3) -> Vec3 {
    let d = distance(a, [0.; 3]);
    if d < 1e-9 { [0.; 3] } else { mul(a, 1. / d) }
}
fn between<T: Copy>(keys: &[(f64, T)], s: f64, blend: impl Fn(T, T, f64) -> T) -> Option<T> {
    let n = keys.partition_point(|(u, _)| *u <= s);
    if n == 0 {
        return keys.first().map(|k| k.1);
    }
    let (a, v) = keys[n - 1];
    Some(if let Some(&(b, w)) = keys.get(n) {
        blend(v, w, (s - a) / (b - a))
    } else {
        v
    })
}
fn scalar(keys: &[(f64, f64)], s: f64, default: f64) -> f64 {
    between(keys, s, |a, b, t| a + (b - a) * t).unwrap_or(default)
}

impl Style {
    pub fn validate(&self) -> Result<()> {
        fn valid<T>(keys: &[(f64, T)], check: impl Fn(&T) -> bool) -> bool {
            keys.len() <= 64
                && keys.windows(2).all(|w| w[0].0 < w[1].0)
                && keys.iter().all(|(u, v)| (0.0..=1.).contains(u) && check(v))
        }
        ensure!(
            self.name.chars().count() <= 48 && !self.name.chars().any(char::is_control),
            "画笔名称过长或含控制字符"
        );
        ensure!(
            valid(&self.width, |x| (0.0..=32.).contains(x))
                && valid(&self.grain, |x| (0.05..=8.).contains(x))
                && valid(&self.density, |x| (0.0..=1.).contains(x))
                && valid(&self.colors, |c| c.iter().all(|x| (0.0..=1.).contains(x))),
            "笔触曲线最多 64 个节点，位置须在 0 到 1 之间严格递增，请核对宽度、粒径、密度和颜色"
        );
        ensure!(
            (0.0..=1.).contains(&self.feather)
                && (0.0..=8.).contains(&self.scatter)
                && self.twist.abs() <= 3600.,
            "笔触羽化、散乱或扭转超出范围"
        );
        Ok(())
    }
}
impl Direction {
    fn phase(self, s: f64) -> f64 {
        match self {
            Self::Forward => s,
            Self::Reverse => 1. - s,
            Self::Center => (2. * s - 1.).abs(),
        }
    }
    fn arc(self, f: f64, tip: usize) -> f64 {
        match self {
            Self::Forward => f,
            Self::Reverse => 1. - f,
            Self::Center => {
                0.5 + if tip.is_multiple_of(2) {
                    f * 0.5
                } else {
                    -f * 0.5
                }
            }
        }
    }
}
impl Write {
    /// Arc-length fraction. Duration zero means immediately visible.
    pub fn progress(&self, tick: u32) -> f64 {
        if tick < self.start {
            return 0.;
        }
        if self.duration == 0 {
            return 1.;
        }
        let f = ((tick - self.start) as f64 / self.duration as f64).min(1.);
        f + self.ease * (f * f * (3. - 2. * f) - f)
    }
    fn alpha(&self, tick: u32) -> f64 {
        if tick < self.start {
            return 0.;
        }
        if self.hold == 0 && self.fade == 0 {
            return 1.;
        }
        let t = tick - self.start;
        let end = self.duration + self.hold;
        if t < end {
            1.
        } else if self.fade == 0 {
            0.
        } else {
            (1. - (t - end) as f64 / self.fade as f64).max(0.)
        }
    }
}

impl Wind {
    fn apply(&self, p: Vec3, s: f64, tick: u32, closed: bool) -> Vec3 {
        if self.vector == [0.; 3] {
            return p;
        }
        let bend = if closed {
            libm::sin(std::f64::consts::PI * s)
        } else {
            s
        };
        add(
            p,
            mul(
                self.vector,
                bend * libm::sin(
                    TAU * (self.phase
                        + (tick % self.period.max(2)) as f64 / self.period.max(2) as f64
                        - 0.18 * s),
                ),
            ),
        )
    }
}

impl Stroke {
    pub fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            (if self.closed { 3 } else { 2 }..=512).contains(&self.points.len())
                && self.points.iter().all(|&p| super::valid_vec(p))
                && self.points.windows(2).any(|w| distance(w[0], w[1]) > 1e-8),
            "笔触需要 2 到 512 个有效控制点，闭合时至少 3 个"
        );
        ensure!(
            (2..=2048).contains(&self.count)
                && self.write.tip <= 16
                && self.write.tip + if self.closed { 3 } else { 2 } <= self.count,
            "笔触预算应为 2 到 2048，扣除笔尖后需保留 2 个点，闭合时至少 3 个"
        );
        ensure!(
            (!self.fill || self.closed)
                && (0.0..=1.).contains(&self.smooth)
                && super::valid_vec(self.normal)
                && unit(self.normal) != [0.; 3],
            "填充需要闭合笔触，请核对平滑值与非零法向"
        );
        ensure!(
            self.protect.len() <= 64 && self.protect.iter().all(|s| (0.0..=1.).contains(s)),
            "笔触最多保护 64 个弧长位置"
        );
        let w = &self.write;
        ensure!(
            w.start < duration
                && w.duration <= 72000
                && w.hold <= 72000
                && w.fade <= 72000
                && (0.0..=1.).contains(&w.ease)
                && (0.0..=1.).contains(&w.glow),
            "书写起点、时长、缓动或笔锋亮度无效"
        );
        ensure!(
            (2..=72000).contains(&self.wind.period)
                && self.wind.phase.abs() <= 100.
                && self.wind.vector.iter().all(|v| v.abs() <= 32.),
            "笔触风向、周期或相位无效"
        );
        self.validate_flex(duration)?;
        self.temporal.validate()?;
        self.style.validate()?;
        if let Some(rig) = &self.rig {
            ensure!(
                self.count <= 256 && rig.plume.is_none(),
                "骨架笔触最多 256 点，仅引用骨架姿态，请移除随动发射设置"
            );
            rig.validate(duration)?;
        }
        Ok(())
    }
    /// Uniform arc samples for editing the bind pose. Include the seam at both ends.
    pub fn centerline(&self, count: usize) -> Vec<Vec3> {
        if self.points.len() < 2 || self.points.len() > 512 || count == 0 {
            return vec![];
        }
        let path = Path::new(self);
        let n = count.min(16384);
        (0..n)
            .map(|i| path.at(i as f64 / (n - 1).max(1) as f64))
            .collect()
    }
    pub fn centerline_at(&self, tick: u32, count: usize) -> Vec<Vec3> {
        let mut pts = self.centerline(if self.rig.is_some() {
            count.min(256)
        } else {
            count
        });
        if let Some(rig) = &self.rig
            && rig.validate(72000).is_ok()
            && rig.plume.is_none()
            && !pts.is_empty()
        {
            pts = bound(rig, &pts).frame(tick).dots;
        }
        if let Some(f) = &self.flex
            && !pts.is_empty()
        {
            let tick = tick.min(71999);
            let n = pts.len().saturating_sub(1).max(1);
            let Ok(field) = flex::Field::new(f, &Path::new(self), tick..tick + 1) else {
                return pts;
            };
            for (i, p) in pts.iter_mut().enumerate() {
                *p = add(*p, field.at(0, i as f64 / n as f64));
            }
        }
        let n = pts.len().saturating_sub(1).max(1);
        pts.into_iter()
            .enumerate()
            .map(|(i, p)| self.wind.apply(p, i as f64 / n as f64, tick, self.closed))
            .collect()
    }
}

fn bound(rig: &Skeleton, points: &[Vec3]) -> Skeleton {
    let mut result = rig.clone();
    result.edges.clear();
    result.views = [false; 3];
    result.points = points
        .iter()
        .map(|&p| {
            let mut v = rig
                .points
                .iter()
                .min_by(|a, b| distance(a.at, p).total_cmp(&distance(b.at, p)))
                .unwrap()
                .clone();
            v.at = p;
            v
        })
        .collect();
    result
}

pub fn presets() -> Vec<(&'static str, Style)> {
    let brush = |name: &'static str,
                 width: f64,
                 body: f64,
                 feather,
                 scatter,
                 density,
                 colors: Vec<(f64, Vec3)>| {
        (
            name,
            Style {
                name: name.to_owned(),
                width: vec![
                    (0., width * 0.14),
                    (0.3, width),
                    (0.72, width * 0.68),
                    (1., width * 0.05),
                ],
                grain: vec![
                    (0., body * 0.65),
                    (0.35, body),
                    (0.82, body * 0.83),
                    (1., body * 0.38),
                ],
                density: vec![(0., 1.), (0.22, density), (0.72, density), (1., 1.)],
                colors,
                feather,
                scatter,
                twist: 0.,
            },
        )
    };
    vec![
        brush(
            "白描",
            0.,
            0.78,
            0.,
            0.,
            1.,
            vec![(0., [0.94, 0.96, 1.]), (1., [0.68, 0.85, 1.])],
        ),
        brush(
            "浓墨",
            0.24,
            1.48,
            0.24,
            0.015,
            1.,
            vec![(0., [0.04, 0.09, 0.16]), (1., [0.18, 0.36, 0.52])],
        ),
        brush(
            "枯笔",
            0.18,
            0.84,
            0.46,
            0.057,
            0.55,
            vec![(0., [0.52, 0.34, 0.24]), (1., [0.86, 0.69, 0.5])],
        ),
        brush(
            "飞白",
            0.31,
            1.02,
            0.27,
            0.027,
            0.77,
            vec![(0., [0.71, 0.93, 0.95]), (1., [0.94, 1., 1.])],
        ),
        brush(
            "金线",
            0.046,
            0.91,
            0.22,
            0.,
            1.,
            vec![
                (0., [1., 0.53, 0.1]),
                (0.5, [1., 0.98, 0.65]),
                (1., [1., 0.66, 0.08]),
            ],
        ),
        brush(
            "烟丝",
            0.16,
            0.69,
            0.82,
            0.082,
            0.84,
            vec![(0., [0.66, 0.66, 0.83]), (1., [0.23, 0.32, 0.44])],
        ),
        brush(
            "星屑",
            0.21,
            0.76,
            0.32,
            0.15,
            0.47,
            vec![(0., [1., 0.86, 0.36]), (1., [0.97, 0.98, 1.])],
        ),
        brush(
            "剑锋",
            0.27,
            1.32,
            0.14,
            0.,
            1.,
            vec![
                (0., [0.46, 0.77, 0.92]),
                (0.65, [0.94, 1., 1.]),
                (1., [0.54, 0.82, 1.]),
            ],
        ),
        brush(
            "水痕",
            0.12,
            0.84,
            0.42,
            0.035,
            0.86,
            vec![(0., [0.3, 0.78, 0.91]), (1., [0.65, 0.97, 0.93])],
        ),
    ]
}
