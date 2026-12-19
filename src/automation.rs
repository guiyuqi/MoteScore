//! Pattern controls are resolved at bake time. Key clocks are in source ticks,
//! so a trim, split or repeat does not resample a non-linear segment.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! controls {
    ($($id:ident => ($label:literal, $lo:expr, $value:expr, $hi:expr)),+) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
        #[serde(rename_all="snake_case")]
        pub enum Control { $($id),+ }
        impl Control {
            pub const ALL: &'static [Control] = &[$(Self::$id),+];
            pub fn info(self) -> (&'static str, f64, f64, f64) {
                match self { $(Self::$id => ($label, $lo, $value, $hi)),+ }
            }
        }
    };
}
controls! {
    Radius => ("半径倍率", 0., 1., 32.),
    Height => ("高度倍率", 0., 1., 32.),
    Angle => ("水平旋转 °", -3600., 0., 3600.),
    Spin => ("转速 °/秒", -720., 0., 720.),
    X => ("X 偏移", -256., 0., 256.),
    Y => ("Y 偏移", -256., 0., 256.),
    Z => ("Z 偏移", -256., 0., 256.),
    Density => ("发射密度", 0., 1., 1.),
    Reveal => ("绘制进度", 0., 1., 1.),
    Size => ("粉尘大小倍率", 0.01, 1., 8.),
    Red => ("红色倍率", 0., 1., 4.),
    Green => ("绿色倍率", 0., 1., 4.),
    Blue => ("蓝色倍率", 0., 1., 4.),
    Velocity => ("初速度倍率", 0., 1., 8.)
}
impl Control {
    pub fn id(self) -> String {
        serde_json::to_value(self)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    }
    pub fn settings(self, defs: &Definitions) -> (&str, f64, f64, f64) {
        let (label, lo, v, hi) = self.info();
        let Some(s) = defs.get(&self) else {
            return (label, lo, v, hi);
        };
        (
            if s.description.is_empty() {
                label
            } else {
                &s.description
            },
            s.minimum.unwrap_or(lo),
            s.default,
            s.maximum.unwrap_or(hi),
        )
    }
}
pub type Definitions = BTreeMap<Control, Definition>;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub r#type: String,
    pub default: f64,
    #[serde(default)]
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum: Option<f64>,
}
pub fn validate(defs: &Definitions) -> Result<()> {
    for (&k, s) in defs {
        let (_, a, _, b) = k.info();
        let (_, lo, v, hi) = k.settings(defs);
        ensure!(
            s.r#type == "number"
                && s.description.chars().count() <= 32
                && a <= lo
                && hi <= b
                && lo < hi
                && (lo..=hi).contains(&v),
            "{} 的场景参数名称、类型、默认值或范围无效",
            k.info().0
        );
    }
    Ok(())
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    Step,
    #[default]
    Linear,
    Smooth,
    EaseIn,
    EaseOut,
}
impl Ease {
    pub fn factor(self, x: f64) -> f64 {
        match self {
            Self::Step => 0.,
            Self::Linear => x,
            Self::Smooth => x * x * (3. - 2. * x),
            Self::EaseIn => x * x,
            Self::EaseOut => x * (2. - x),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    pub value: f64,
    #[serde(default)]
    pub easing: Ease,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Key>,
}
impl Lane {
    pub fn put(&mut self, k: Key) {
        match self.keys.binary_search_by_key(&k.tick, |p| p.tick) {
            Ok(i) => self.keys[i] = k,
            Err(i) => self.keys.insert(i, k),
        }
    }
    pub fn at(&self, t: u32, fallback: f64) -> f64 {
        let n = self.keys.partition_point(|k| k.tick <= t);
        let Some(a) = self.keys[..n].last() else {
            return self
                .keys
                .first()
                .map(|k| k.value)
                .or(self.value)
                .unwrap_or(fallback);
        };
        let Some(b) = self.keys.get(n) else {
            return a.value;
        };
        let x = (t - a.tick) as f64 / (b.tick - a.tick) as f64;
        a.value + (b.value - a.value) * a.easing.factor(x)
    }
    // Integrate a speed track in units/second. This stays continuous across
    // key boundaries and is independent of the preview seek direction.
    fn integral(&self, t: u32, fallback: f64) -> f64 {
        let Some(first) = self.keys.first() else {
            return self.value.unwrap_or(fallback) * t as f64;
        };
        let mut area = first.value * first.tick.min(t) as f64;
        for pair in self.keys.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if t <= a.tick {
                return area;
            }
            let span = (b.tick - a.tick) as f64;
            let x = (t.min(b.tick) - a.tick) as f64 / span;
            let weight = match a.easing {
                Ease::Step => 0.,
                Ease::Linear => x * x / 2.,
                Ease::Smooth => x * x * x * (1. - x / 2.),
                Ease::EaseIn => x * x * x / 3.,
                Ease::EaseOut => x * x * (1. - x / 3.),
            };
            area += span * (a.value * x + (b.value - a.value) * weight);
        }
        let last = self.keys.last().unwrap();
        area + last.value * t.saturating_sub(last.tick) as f64
    }
    pub(crate) fn check(&self, k: Control, defs: &Definitions, duration: u32) -> Result<()> {
        let (name, lo, _, hi) = k.settings(defs);
        ensure!(
            (self.value.is_some() || !self.keys.is_empty())
                && self.keys.len() <= 128
                && self.keys.windows(2).all(|w| w[0].tick < w[1].tick)
                && self
                    .keys
                    .iter()
                    .all(|p| p.tick < duration && (lo..=hi).contains(&p.value))
                && self.value.is_none_or(|v| (lo..=hi).contains(&v)),
            "{name} 超出 {lo} 到 {hi} 或关键帧未按源时间递增、越界或超过 128 个"
        );
        Ok(())
    }
}
pub type Automation = BTreeMap<Control, Lane>;
impl crate::scene::Clip {
    pub fn parameter(&self, defs: &Definitions, k: Control, t: u32) -> f64 {
        let base = k.settings(defs).2;
        self.automation.get(&k).map_or(base, |l| l.at(t, base))
    }
    pub(crate) fn angle(&self, defs: &Definitions, t: u32) -> f64 {
        let speed = Control::Spin.settings(defs).2;
        let deg = self
            .automation
            .get(&Control::Spin)
            .map_or(speed * t as f64, |lane| lane.integral(t, speed));
        self.parameter(defs, Control::Angle, t) + deg / 20.
    }
}
