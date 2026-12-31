//! Aligned five-view, local colour costs. Matte projection and measured
//! renderer losses intentionally have separate units and separate decisions.
use super::LightAudit;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    Vanilla,
    Balanced,
    Contour,
    Atmosphere,
    Conservative,
}
impl Strategy {
    pub const ALL: [Self; 5] = [
        Self::Vanilla,
        Self::Balanced,
        Self::Contour,
        Self::Atmosphere,
        Self::Conservative,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Vanilla => "原版优先",
            Self::Balanced => "双环境均衡",
            Self::Contour => "轮廓优先",
            Self::Atmosphere => "氛围优先",
            Self::Conservative => "保守",
        }
    }
    pub fn guard(self) -> &'static str {
        match self {
            Self::Vanilla | Self::Conservative => "vanilla",
            Self::Balanced => "balanced",
            Self::Contour => "subject",
            Self::Atmosphere => "soft",
        }
    }
    pub fn weights(self) -> Objectives {
        let [contrast, contour, glare, flicker, worst, restraint] = match self {
            Self::Vanilla => [0.37, 0.30, 0.09, 0.05, 0.18, 0.01],
            Self::Balanced => [0.24, 0.24, 0.12, 0.09, 0.30, 0.01],
            Self::Contour => [0.18, 0.52, 0.06, 0.05, 0.18, 0.01],
            Self::Atmosphere => [0.12, 0.13, 0.30, 0.26, 0.18, 0.01],
            Self::Conservative => [0.12, 0.16, 0.10, 0.10, 0.40, 0.12],
        };
        Objectives {
            contrast,
            contour,
            glare,
            flicker,
            worst,
            restraint,
        }
    }
    pub fn cost(self, objectives: Objectives) -> f64 {
        self.weights()
            .axes()
            .into_iter()
            .zip(objectives.axes())
            .map(|(w, v)| w * v)
            .sum()
    }
}

/// Each component is a cost to minimize. All edits in a colour trial are
/// required to preserve geometry and grain size. Contour therefore evaluates
/// weak and obscured edges rather than rewarding a change in point spacing.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
pub struct Objectives {
    pub contrast: f64,
    pub contour: f64,
    pub glare: f64,
    pub flicker: f64,
    pub worst: f64,
    pub restraint: f64,
}
impl Objectives {
    fn axes(self) -> [f64; 6] {
        [
            self.contrast,
            self.contour,
            self.glare,
            self.flicker,
            self.worst,
            self.restraint,
        ]
    }
    pub fn dominates(self, other: Self) -> bool {
        let mut strict = false;
        for (x, y) in self.axes().into_iter().zip(other.axes()) {
            let (x, y) = ((x * 1e8).round(), (y * 1e8).round());
            if x > y {
                return false;
            }
            strict |= x < y;
        }
        strict
    }
    pub fn projected(reports: &[LightAudit]) -> Option<Self> {
        let mut sum = Self::default();
        let mut count = 0.;
        for camera in reports.iter().flat_map(|r| &r.views) {
            // Exclude negligible support from selection. A missing lens is
            // unknown, never a perfect zero-risk measurement.
            let mut windows = 0.;
            let mut view = Self::default();
            if !camera.frames.iter().any(|f| f.measured()) {
                return None;
            }
            for w in &camera.windows {
                view.contrast += (1. - w.contrast).clamp(0., 1.);
                view.contour += 0.75 * w.weak + 0.25 * w.hidden;
                view.glare += w.glare;
                view.flicker += w.flicker;
                sum.worst = sum.worst.max(w.worst.risk);
                windows += 1.;
            }
            if windows == 0. {
                return None;
            }
            sum.contrast += view.contrast / windows;
            sum.contour += view.contour / windows;
            sum.glare += view.glare / windows;
            sum.flicker += view.flicker / windows;
            count += 1.;
        }
        if count == 0. {
            return None;
        }
        sum.contrast /= count;
        sum.contour /= count;
        sum.glare /= count;
        sum.flicker /= count;
        Some(sum)
    }
}

impl crate::effect::Effect {
    /// Mean OKLab movement per emitted slot, including both endpoints of a
    /// transition. Only compare outputs that passed the sampling identity gate.
    pub fn grade_distance(&self, other: &Self) -> anyhow::Result<f64> {
        use crate::color::{difference, oklab};
        use crate::particle::Params;
        anyhow::ensure!(self.duration == other.duration, "调色前后时长不同");
        let mut sum = 0.;
        let mut count = 0_u64;
        let shift = |a, b| {
            if a == b {
                0.
            } else {
                difference(oklab(a), oklab(b))
            }
        };
        for tick in 0..self.duration {
            let a = self.frame(tick)?;
            let b = other.frame(tick)?;
            anyhow::ensure!(a.len() == b.len(), "调色前后点位数量不同");
            count += a.len() as u64;
            for (s, t) in a.iter().zip(&b) {
                anyhow::ensure!(
                    (s.emitter, s.index, s.position) == (t.emitter, t.index, t.position),
                    "调色前后点位不同"
                );
                let mut d = shift(s.dust.color, t.dust.color);
                if let (Params::Transition(x), Params::Transition(y)) =
                    (s.dust.params, t.dust.params)
                {
                    d = d.max(shift(x, y));
                }
                sum += d;
            }
        }
        Ok(sum / count.max(1) as f64)
    }
}
