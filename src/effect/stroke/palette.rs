//! Colour is evaluated on the admitted material, never on provisional samples.
//! A score is a portable snapshot. A linked project library can be refreshed
//! deliberately, but opening a work or exporting a pack never changes it.
use super::{Refine, Vec3, between, lerp};
use crate::{
    color::{oklab, srgb},
    project::safe_id,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
mod timing;
pub(super) use timing::Clock;
pub use timing::{Flow, Mode, Passage};
mod adjust;
pub use adjust::{GradePatch, GradeTarget};
mod editing;
pub mod light;
pub use editing::{bind, extract, isolate};

pub(crate) fn label(s: &str) -> bool {
    (1..=64).contains(&s.trim().chars().count()) && !s.chars().any(char::is_control)
}
fn unit(v: f64) -> bool {
    (0.0..=1.).contains(&v)
}
fn valid(rgb: Vec3) -> bool {
    rgb.into_iter().all(unit)
}
fn distinct<'a>(ids: impl Iterator<Item = &'a str>) -> bool {
    let mut known = BTreeSet::new();
    ids.into_iter().all(|s| safe_id(s) && known.insert(s))
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Swatch {
    pub id: String,
    pub rgb: Vec3,
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scheme {
    pub id: String,
    pub label: String,
    /// Sparse, non-recursive overrides of colours in the base palette.
    pub swatches: Vec<Swatch>,
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Pigment {
    Literal(Vec3),
    Swatch(String),
}
impl Pigment {
    pub fn resolve(&self, score: &Score) -> Option<Vec3> {
        match self {
            Self::Literal(v) => Some(*v),
            Self::Swatch(id) => score.color(id),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub at: f64,
    pub color: Pigment,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Space {
    Rgb,
    #[default]
    Oklab,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tone {
    /// Hue angle in degrees and chroma multiplier in OKLCh.
    pub hue: f64,
    pub saturation: f64,
    pub lightness: f64,
    pub warmth: f64,
    pub mix: f64,
}
impl Default for Tone {
    fn default() -> Self {
        Self {
            hue: 0.,
            saturation: 1.,
            lightness: 0.,
            warmth: 0.,
            mix: 1.,
        }
    }
}
impl Tone {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (-360.0..=360.).contains(&self.hue)
                && (0.0..=3.).contains(&self.saturation)
                && (-1.0..=1.).contains(&self.lightness)
                && (-1.0..=1.).contains(&self.warmth)
                && unit(self.mix),
            "色相需在 ±360 度内，饱和度 0–3，明度和冷暖 ±1，混合量 0–1"
        );
        Ok(())
    }
    pub fn neutral(&self) -> bool {
        self.hue == 0. && self.saturation == 1. && self.lightness == 0. && self.warmth == 0.
    }
    pub fn paint(self, color: Vec3) -> Vec3 {
        if self.neutral() {
            return color;
        }
        let [l, a, b] = oklab(color);
        let (sin, cos) = libm::sincos(self.hue.to_radians());
        srgb([
            (l + self.lightness).clamp(0., 1.),
            (a * cos - b * sin) * self.saturation + 0.041 * self.warmth,
            (a * sin + b * cos) * self.saturation + 0.122 * self.warmth,
        ])
    }
    fn blend(self, b: Self, x: f64) -> Self {
        let f = |a: f64, b: f64| a + (b - a) * x;
        // Unwrapped, so a key at 360 can deliberately describe one full turn.
        Self {
            hue: f(self.hue, b.hue),
            saturation: f(self.saturation, b.saturation),
            lightness: f(self.lightness, b.lightness),
            warmth: f(self.warmth, b.warmth),
            mix: f(self.mix, b.mix),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ToneKey {
    pub tick: u32,
    pub tone: Tone,
    #[serde(default)]
    pub smooth: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Grade {
    pub space: Space,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<Stop>,
    pub tone: Tone,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<ToneKey>,
}
fn ease(u: f64) -> f64 {
    u * u * (3. - 2. * u)
}
impl Grade {
    fn validate(&self, score: &Score, duration: u32) -> Result<()> {
        self.tone.validate()?;
        ensure!(
            self.stops.len() <= 32 && self.stops.windows(2).all(|w| w[0].at < w[1].at),
            "渐变色标须沿弧长递增，最多 32 个"
        );
        for stop in &self.stops {
            ensure!(unit(stop.at), "色标弧长需在 0–1");
            ensure!(
                stop.color.resolve(score).is_some_and(valid),
                "色标引用了缺失的色板颜色或 RGB 越界"
            );
        }
        ensure!(
            self.keys.len() <= 128
                && self.keys.windows(2).all(|w| w[0].tick < w[1].tick)
                && self.keys.last().is_none_or(|k| k.tick < duration),
            "调色关键帧需递增且在作品内，最多 128 帧"
        );
        for k in &self.keys {
            k.tone.validate()?;
        }
        Ok(())
    }
    pub fn idle(&self) -> bool {
        self.stops.is_empty() && self.keys.is_empty() && self.tone.neutral()
    }
    pub fn put_key(&mut self, key: ToneKey) {
        match self.keys.binary_search_by_key(&key.tick, |k| k.tick) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }
    pub fn at(&self, t: u32) -> Tone {
        let i = self.keys.partition_point(|k| k.tick <= t);
        if i == 0 {
            return self.tone;
        }
        let a = self.keys[i - 1];
        let Some(b) = self.keys.get(i) else {
            return a.tone;
        };
        let v = (t - a.tick) as f64 / (b.tick - a.tick) as f64;
        a.tone.blend(b.tone, if a.smooth { ease(v) } else { v })
    }
    fn blend(&self, a: Vec3, b: Vec3, w: f64) -> Vec3 {
        if w <= 0. || a == b {
            return a;
        }
        if w >= 1. {
            return b;
        }
        match self.space {
            Space::Rgb => lerp(a, b, w),
            Space::Oklab => srgb(lerp(oklab(a), oklab(b), w)),
        }
    }
    pub fn gradient(&self, score: &Score, s: f64) -> Option<Vec3> {
        let i = self.stops.partition_point(|k| k.at <= s);
        if i == 0 {
            return self.stops.first()?.color.resolve(score);
        }
        let a = &self.stops[i - 1];
        let x = a.color.resolve(score)?;
        let Some(b) = self.stops.get(i) else {
            return Some(x);
        };
        Some(self.blend(x, b.color.resolve(score)?, (s - a.at) / (b.at - a.at)))
    }
    /// Uses ordered material coordinates. Position is irrelevant here, so
    /// bending a stroke never slides its gradient relative to the paper.
    pub fn paint(&self, score: &Score, t: u32, s: f64, rgb: Vec3, opacity: f64) -> Vec3 {
        if opacity <= 0. || self.idle() {
            return rgb;
        }
        let tone = self.at(t);
        let target = self.gradient(score, s).unwrap_or(rgb);
        self.blend(rgb, tone.paint(target), tone.mix * opacity)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub id: String,
    pub revision: String,
}
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Asset {
    pub id: String,
    pub label: String,
    pub ink: Refine,
    pub grade: Grade,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow: Option<Flow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}
impl Asset {
    fn validate(&self, score: &Score, duration: u32) -> Result<()> {
        ensure!(label(&self.label), "共享外观名为 1–64 个字符");
        ensure!(
            self.ink.locked && self.ink.color.is_none() && self.ink.reference.is_none(),
            "共享外观只允许锁点笔印，禁止嵌套引用或重采样"
        );
        if let Some(o) = &self.origin {
            ensure!(
                safe_id(&o.id)
                    && o.revision.len() == 64
                    && o.revision.bytes().all(|b| b.is_ascii_hexdigit()),
                "无效的工程外观来源"
            );
        }
        self.ink.validate(duration)?;
        self.grade.validate(score, duration)?;
        if let Some(f) = self.flow {
            f.validate(duration)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Score {
    pub swatches: Vec<Swatch>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub schemes: Vec<Scheme>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub active: String,
    pub assets: Vec<Asset>,
    pub master: Grade,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lighting: Option<Box<light::Lighting>>,
}
impl Score {
    pub fn color(&self, id: &str) -> Option<Vec3> {
        let active = self.schemes.iter().find(|x| x.id == self.active);
        active
            .into_iter()
            .flat_map(|x| x.swatches.iter())
            .chain(&self.swatches)
            .find(|s| s.id == id)
            .map(|s| s.rgb)
    }
    pub fn asset(&self, id: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.id == id)
    }
    pub fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            self.swatches.len() <= 128
                && distinct(self.swatches.iter().map(|s| s.id.as_str()))
                && self.swatches.iter().all(|s| valid(s.rgb)),
            "色板最多 128 色，ID 应唯一且合法，RGB 为 0–1"
        );
        ensure!(
            self.schemes.len() <= 16
                && distinct(self.schemes.iter().map(|s| s.id.as_str()))
                && (self.active.is_empty() || self.schemes.iter().any(|x| x.id == self.active)),
            "配色方案最多 16 套，请检查名称冲突及当前方案"
        );
        for s in &self.schemes {
            ensure!(
                label(&s.label)
                    && distinct(s.swatches.iter().map(|v| v.id.as_str()))
                    && s.swatches
                        .iter()
                        .all(|v| valid(v.rgb) && self.swatches.iter().any(|base| base.id == v.id)),
                "配色方案含重复、越界或不存在的色板颜色"
            );
        }
        ensure!(
            self.assets.len() <= 128 && distinct(self.assets.iter().map(|a| a.id.as_str())),
            "共享外观最多 128 个，ID 须为不重复的小写英文、数字或下划线"
        );
        for asset in &self.assets {
            asset
                .validate(self, duration)
                .with_context(|| format!("共享外观 {}", asset.id))?;
        }
        if let Some(light) = &self.lighting {
            light.validate(self, duration)?;
        }
        self.master.validate(self, duration)
    }
}
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Track {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style: String,
    pub rank: u32,
    pub delay: i32,
    pub sweep_delay: i32,
    pub reverse: bool,
    pub amount: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mask: Vec<(f64, f64)>,
    pub grade: Grade,
}
impl Default for Track {
    fn default() -> Self {
        Self {
            style: String::new(),
            rank: 0,
            delay: 0,
            sweep_delay: 0,
            reverse: false,
            amount: 1.,
            mask: vec![],
            grade: Grade::default(),
        }
    }
}
impl Track {
    pub fn validate(&self, score: &Score, duration: u32) -> Result<()> {
        ensure!(
            self.style.is_empty() || score.asset(&self.style).is_some(),
            "共享外观 {} 不存在，请重新关联或解除",
            self.style
        );
        ensure!(
            self.rank <= 4095
                && self.delay.unsigned_abs() <= 72000
                && self.sweep_delay.unsigned_abs() <= 72000
                && unit(self.amount),
            "请检查图层顺序、调色和高光延迟与混合强度"
        );
        ensure!(
            self.mask.len() <= 64
                && self.mask.iter().all(|&(s, w)| unit(s) && unit(w))
                && self.mask.windows(2).all(|w| w[0].0 < w[1].0),
            "染色遮罩最多 64 个递增弧长节点，弧长和权重均为 0–1"
        );
        self.grade.validate(score, duration)
    }
    pub fn weight(&self, s: f64) -> f64 {
        self.amount * between(&self.mask, s, |a, b, w| a + (b - a) * w).unwrap_or(1.)
    }
}
