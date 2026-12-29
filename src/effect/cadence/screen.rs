//! Reference cameras describe an offline bake, independent of the editor orbit.
//! All distances in the projected pass are measured on a 1280×720 reference frame.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
mod camera;
pub use camera::{Camera, standard_cameras};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    #[default]
    Screen,
    Repair,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[default]
    Auto,
    Protect,
    Density,
    Thin,
    Retime,
    Essential,
    Blank,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Continuity {
    #[default]
    Off,
    Balanced,
    Contour,
    Expressive,
}
fn is_off(v: &Continuity) -> bool {
    *v == Continuity::Off
}
fn default_break(v: &f64) -> bool {
    *v == 120.
}
fn default_missing(v: &u32) -> bool {
    *v == 2
}

impl Action {
    pub(super) fn locked(self) -> bool {
        matches!(self, Self::Protect | Self::Blank)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub start: u32,
    pub end: u32,
    pub arc: [f64; 2],
    pub action: Action,
    pub strength: f64,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            start: 0,
            end: 0,
            arc: [0., 1.],
            action: Action::Auto,
            strength: 1.,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub profile: Profile,
    #[serde(skip_serializing_if = "is_off")]
    pub continuity: Continuity,
    #[serde(skip_serializing_if = "default_break")]
    pub max_break_px: f64,
    #[serde(skip_serializing_if = "default_missing")]
    pub max_missing_ticks: u32,
    pub spacing_px: f64,
    pub gap_px: f64,
    pub radius_px: f64,
    pub min_px: f64,
    pub priority: u32,
    pub group: String,
    pub lend: f64,
    pub cameras: Vec<Camera>,
    pub rules: Vec<Rule>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: Profile::Screen,
            continuity: Continuity::Off,
            max_break_px: 120.,
            max_missing_ticks: 2,
            spacing_px: 10.,
            gap_px: 18.,
            radius_px: 6.,
            min_px: 0.5,
            priority: 50,
            group: String::new(),
            lend: 0.3,
            cameras: standard_cameras(),
            rules: Vec::new(),
        }
    }
}
impl Settings {
    pub(super) fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            (4.0..=2048.).contains(&self.max_break_px)
                && (1..=32).contains(&self.max_missing_ticks),
            "连续性目标支持 4–2048 像素与 1–32 刻"
        );
        ensure!(
            (1.0..=128.).contains(&self.spacing_px)
                && (1.0..=160.).contains(&self.gap_px)
                && (0.0..=32.).contains(&self.radius_px)
                && (0.0..=8.).contains(&self.min_px),
            "屏幕间距、最大缺口或覆盖半径超出范围"
        );
        ensure!(
            (1..=100).contains(&self.priority)
                && (0.0..=1.).contains(&self.lend)
                && (self.group.is_empty() || crate::effect::valid_id(&self.group)),
            "共享组使用小写 ID，优先级 1–100，出借比例 0–1"
        );
        ensure!(
            (1..=6).contains(&self.cameras.len()) && self.cameras.iter().any(|c| c.weight > 0.),
            "需要 1–6 个机位，至少一个权重大于零"
        );
        let mut names = BTreeSet::new();
        for camera in &self.cameras {
            camera.validate()?;
            ensure!(names.insert(camera.name.trim()), "参考机位重名");
        }
        ensure!(
            self.rules.len() <= 32
                && self.rules.iter().all(|r| r.start < duration
                    && (r.end == 0 || r.start < r.end && r.end <= duration)
                    && 0. <= r.arc[0]
                    && r.arc[0] < r.arc[1]
                    && r.arc[1] <= 1.
                    && (0.0..=1.).contains(&r.strength)),
            "局部规则最多 32 条，需有效时间、弧长范围和 0–1 强度"
        );
        Ok(())
    }
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct Stats {
    pub frames: Vec<Metrics>,
    pub moves: Vec<Move>,
    pub interpolated: u32,
    pub received: u32,
    pub donated: u32,
    pub warning: String,
}
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Metrics {
    pub active: bool,
    pub before: f64,
    pub after: f64,
    pub longest_px: f64,
    pub original_px: f64,
    pub missing_ticks: u32,
    pub vanished: bool,
    pub camera: usize,
    pub arc: [f64; 2],
    pub added: u32,
    pub removed: u32,
}
#[derive(Debug, Clone, Serialize)]
pub struct Move {
    pub from: String,
    pub to: String,
    pub source: u32,
    pub target: u32,
    pub count: u32,
}

/// Probability that a dust grain survives until the reference frame.
pub fn survival(fx: &crate::effect::Effect, scale: f64, age: u32) -> f64 {
    if age > 160 {
        return 0.;
    }
    fx.focus
        .as_ref()
        .and_then(|f| f.vision.as_ref())
        .map_or_else(
            || crate::effect::focus::survival(crate::particle::Kind::Dust, scale, age),
            |v| v.dust_survival(scale, age),
        )
}

mod measure;
mod optimize;
pub(super) use optimize::refine;
