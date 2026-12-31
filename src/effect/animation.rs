//! Keyframe curves shared by the editor, the preview and the baked compiler.
use super::{Fixed, Vec3};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Curve<T = f64> {
    Constant(Fixed<T>),
    Animated { keyframes: Vec<Key<T>> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Key<T> {
    tick: u32,
    value: T,
    #[serde(default)]
    easing: Easing,
}

#[derive(Deserialize, Serialize, Default, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    #[default]
    Linear,
    Step,
    Smooth,
    EaseIn,
    EaseOut,
}
impl Easing {
    pub(super) fn factor(&self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::Step => 0.,
            Self::Smooth => t * t * (3. - 2. * t),
            Self::EaseIn => t * t,
            Self::EaseOut => t * (2. - t),
        }
    }
}
pub(super) trait Interpolate: Copy {
    fn between(self, b: Self, f: f64) -> Self;
}
impl Interpolate for f64 {
    fn between(self, b: Self, f: f64) -> Self {
        self + (b - self) * f
    }
}
impl Interpolate for Vec3 {
    fn between(self, b: Self, f: f64) -> Self {
        std::array::from_fn(|i| self[i].between(b[i], f))
    }
}
impl Curve {
    pub(super) fn validate_progress(&self) -> Result<()> {
        self.validate(101, "运动进度", |x| (0.0..=1.).contains(&x))?;
        ensure!(
            matches!(self,Self::Animated{keyframes:k} if
            k[0].tick==0 && k[0].value==0. && k.last().is_some_and(|v|v.tick==100 && v.value==1.)
            && k.windows(2).all(|w|w[0].value<=w[1].value && w[0].easing!=Easing::Step)),
            "运动进度须从 0 到 100%，不能倒退或跳变，可用等高关键点停驻"
        );
        Ok(())
    }
}
impl<T: Interpolate> Curve<T> {
    pub(super) fn shift_to(&mut self, dt: i32, duration: u32) {
        if dt == 0 || matches!(self, Self::Constant(_)) {
            return;
        }
        // A key outside the cropped interval still shapes the visible easing.
        let keyframes = (0..duration)
            .map(|tick| Key {
                tick,
                value: self.at((tick as i32 - dt).clamp(0, duration as i32 - 1) as u32),
                easing: Easing::Linear,
            })
            .collect();
        *self = Self::Animated { keyframes };
    }
    pub(super) fn constant(value: T) -> Self {
        Self::Constant(Fixed { r#const: value })
    }
    pub(super) fn validate(
        &self,
        duration: u32,
        name: &str,
        valid: impl Fn(T) -> bool,
    ) -> Result<()> {
        match self {
            Self::Constant(v) => ensure!(valid(v.r#const), "{name}.const out of range"),
            Self::Animated { keyframes } => {
                ensure!(!keyframes.is_empty(), "{name}.keyframes empty");
                for (i, k) in keyframes.iter().enumerate() {
                    ensure!(
                        valid(k.value)
                            && k.tick < duration
                            && (i == 0 || k.tick > keyframes[i - 1].tick),
                        "{name}.keyframes[{i}]: bad value, tick or order"
                    );
                }
            }
        }
        Ok(())
    }
    pub(super) fn at(&self, tick: u32) -> T {
        self.sample(tick as f64)
    }
    pub(super) fn sample(&self, tick: f64) -> T {
        match self {
            Self::Constant(v) => v.r#const,
            Self::Animated { keyframes: keys } => {
                let next = keys.partition_point(|k| f64::from(k.tick) <= tick);
                if next == 0 {
                    return keys[0].value;
                }
                let a = &keys[next - 1];
                let Some(b) = keys.get(next) else {
                    return a.value;
                };
                let f = (tick - f64::from(a.tick)) / f64::from(b.tick - a.tick);
                a.value.between(b.value, a.easing.factor(f))
            }
        }
    }
}

/// Sample a validated scalar or vec3 binding, including disabled layers in the inspector.
/// The graph samples the same curve once at many positions without parsing it per pixel.
pub fn track_samples(binding: &Value, ticks: impl IntoIterator<Item = u32>) -> Option<Vec<Value>> {
    let first = binding
        .get("const")
        .or_else(|| binding.pointer("/keyframes/0/value"))?;
    if first.is_array() {
        let curve = Curve::<Vec3>::deserialize(binding).ok()?;
        curve.validate(72000, "track", |_| true).ok()?;
        Some(ticks.into_iter().map(|t| json!(curve.at(t))).collect())
    } else {
        let curve = Curve::<f64>::deserialize(binding).ok()?;
        curve.validate(72000, "track", |_| true).ok()?;
        Some(ticks.into_iter().map(|t| json!(curve.at(t))).collect())
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub(super) enum RevealMode {
    #[default]
    Together,
    Sequential,
}

pub(super) fn full() -> Curve {
    Curve::constant(1.)
}

/// Density thins the whole motif. Reveal then takes a prefix of that fixed selection.
pub(super) struct Sampling {
    pub density: Curve,
    pub reveal: Curve,
    pub mode: RevealMode,
}
pub(super) struct Selection {
    pub total: usize,
    pub available: usize,
    pub material: Vec<usize>,
    original: usize,
    per_copy: usize,
}
impl Sampling {
    pub fn select(&self, tick: u32, len: usize, copies: usize) -> Selection {
        let available = (self.density.at(tick) * len as f64).round() as usize;
        let reveal = self.reveal.at(tick);
        let (per_copy, total) = match self.mode {
            RevealMode::Together => {
                let n = (reveal * available as f64).round() as usize;
                (n, n * copies)
            }
            RevealMode::Sequential => (
                available,
                (reveal * (available * copies) as f64).round() as usize,
            ),
        };
        Selection {
            total,
            available,
            original: len,
            material: Vec::new(),
            per_copy,
        }
    }
}
impl Selection {
    pub(super) fn scheduled(slots: &[usize], copies: usize) -> Self {
        Self {
            total: copies * slots.len(),
            original: slots.len(),
            available: slots.len(),
            per_copy: slots.len(),
            material: slots.to_vec(),
        }
    }

    fn index(&self, i: usize) -> usize {
        if !self.material.is_empty() {
            return self.material[i];
        }
        let span = self.available.saturating_sub(1).max(1);
        (i * (self.original - 1) + span / 2) / span
    }
    /// Map a rank in the revealed subset back to its copy and original sample.
    pub fn slot(&self, rank: usize) -> (u32, usize) {
        (
            (rank / self.per_copy) as u32,
            self.index(rank % self.per_copy),
        )
    }
    pub fn indices(&self, copy: usize) -> impl Iterator<Item = usize> + '_ {
        let n = self
            .total
            .saturating_sub(copy * self.per_copy)
            .min(self.per_copy);
        (0..n).map(|i| self.index(i))
    }
}
