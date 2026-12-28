//! Age-aware grading of admitted, world-space births. A decision belongs to
//! the sending tick, not to the viewer that happened to notice an overlap.
use super::{Dot, Effect, ParticleIR, Vec3, View};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
mod assign;
mod brush;
mod screen;
pub(in crate::effect) use brush::signature;
pub use brush::{Brush, BrushPoint, BrushStats, Locks, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Natural,
    Crisp,
    Trail,
    Dissolve,
    Custom,
}

/// Fractions from a single isolated dust pulse, including birth and extinction.
/// This calibration affects the visual estimate only. The pack load chart
/// continues to use the engine's standard Java model for all projects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calibration {
    pub scale: f64,
    pub radius: f64,
    pub survival: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Program {
    pub mode: Mode,
    pub strength: f64,
    pub history: u32,
    pub budget: u32,
    pub avoid: bool,
    pub grain: f64,
    pub refresh: u32,
    pub rules: Vec<Rule>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub brushes: Vec<Brush>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calibration: Option<Calibration>,
}
impl Default for Program {
    fn default() -> Self {
        Self {
            mode: Mode::Natural,
            strength: 0.8,
            history: 32,
            budget: 0,
            avoid: false,
            grain: 0.8,
            refresh: 2,
            rules: vec![],
            brushes: vec![],
            calibration: None,
        }
    }
}

/// Last match wins. A missing instance never falls back to a different one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub emitter: String,
    pub instance: String,
    pub binding: Option<usize>,
    pub layer: Option<usize>,
    pub start: u32,
    /// Exclusive. Zero follows the end of the project.
    pub end: u32,
    pub mode: Mode,
    pub protect: bool,
    pub grain: f64,
    pub refresh: u32,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            emitter: String::new(),
            instance: String::new(),
            binding: None,
            layer: None,
            start: 0,
            end: 0,
            mode: Mode::Natural,
            protect: false,
            grain: 0.8,
            refresh: 2,
        }
    }
}

/// Provenance of the survival estimate. The projected path and footprint
/// are always estimates, including for particles with an analytic lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Analytic,
    Measured,
    Approximate,
}

/// One command, not one sample per requested particle. A stochastic cloud
/// uses its expected center. Weight is per-particle survival probability.
#[derive(Clone, Debug, Serialize)]
pub struct Mark {
    pub id: u32,
    pub signature: String,
    pub brushes: Vec<usize>,
    pub local_risk: Vec<f64>,
    pub emitter: String,
    pub instance: String,
    pub binding: Option<usize>,
    pub layer: Option<usize>,
    pub index: u32,
    pub kind: String,
    pub mode: Mode,
    pub birth: u32,
    pub age: u32,
    pub count: u32,
    pub origin: Vec3,
    pub position: Vec3,
    pub color: Vec3,
    pub scale: f64,
    pub radius: f64,
    pub weight: f64,
    pub opacity: f64,
    pub confidence: Confidence,
    pub protected: bool,
    pub risk: Vec<f64>,
}

#[derive(Default, Clone, Debug, Serialize)]
pub struct Stats {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub intensity: Vec<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub continuity: Vec<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub local_risk: Vec<f64>,
    pub commands: usize,
    pub protected: usize,
    pub live: f64,
    pub glow: f64,
    pub over: f64,
    pub coverage: Vec<f64>,
    pub risk: Vec<f64>,
}

#[derive(Default, Clone, Debug, Serialize)]
pub struct Frame {
    pub tick: u32,
    pub before: Stats,
    pub after: Stats,
}

#[derive(Default, Clone, Debug, Serialize)]
pub struct Report {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub brushes: Vec<BrushStats>,
    pub views: Vec<View>,
    pub frames: Vec<Frame>,
    /// Commands and protected are totals. Continuity is the minimum,
    /// all other fields are peaks.
    pub before: Stats,
    pub after: Stats,
    pub unmatched: Vec<usize>,
    /// Some particle types may survive beyond the chosen history.
    pub truncated: bool,
}

impl Stats {
    fn new(views: usize) -> Self {
        Self {
            risk: vec![0.; views],
            coverage: vec![0.; views],
            ..Self::default()
        }
    }
    fn observe(&mut self, s: &Self) {
        if !s.continuity.is_empty() {
            self.intensity.resize(s.intensity.len(), 0.);
            self.local_risk.resize(s.local_risk.len(), 0.);
            self.continuity.resize(s.continuity.len(), 1.);
            for (a, b) in self.continuity.iter_mut().zip(&s.continuity) {
                *a = a.min(*b);
            }
        }
        self.commands += s.commands;
        self.protected += s.protected;
        self.live = self.live.max(s.live);
        self.glow = self.glow.max(s.glow);
        self.over = self.over.max(s.over);
        for (a, b) in self
            .risk
            .iter_mut()
            .zip(&s.risk)
            .chain(self.coverage.iter_mut().zip(&s.coverage))
            .chain(self.intensity.iter_mut().zip(&s.intensity))
            .chain(self.local_risk.iter_mut().zip(&s.local_risk))
        {
            *a = a.max(*b);
        }
    }
}

#[derive(Default)]
struct Lane {
    arc_ids: Vec<u32>,
    signature: String,
    emitter: String,
    instance: String,
    binding: Option<usize>,
    layer: Option<usize>,
    priority: u32,
    locked: bool,
    keys: Vec<u32>,
}

/// Retain one compact snapshot per admitted command, not a copy per age or
/// camera. None for after means the pack will omit this birth altogether.
struct Birth {
    paint: Option<Box<brush::Paint>>,
    lane: usize,
    index: u32,
    origin: Vec3,
    dust: ParticleIR,
    after: Option<f64>,
    mode: Mode,
    protected: bool,
    rule: Option<usize>,
    pinned: bool,
    priority: u32,
}
pub(in crate::effect) struct Plan {
    pub(in crate::effect) p: Program,
    lanes: Vec<Lane>,
    rows: Vec<Vec<Birth>>,
    looping: bool,
    report: Report,
}

impl Program {
    pub(super) fn validate(&self, e: &Effect, views: usize) -> Result<()> {
        ensure!(self.brushes.len() <= 64, "局部绘制最多 64 层");
        let mut expanded = 0usize;
        for b in &self.brushes {
            expanded += b.validate(e.duration)?;
            ensure!(expanded <= 131072, "局部绘制的权重和范围展开超过 131072 点");
        }
        let custom = |grain, refresh| (0.1..=1.).contains(&grain) && (1..=24).contains(&refresh);
        ensure!(
            (0.0..=1.).contains(&self.strength)
                && (1..=64).contains(&self.history)
                && self.budget <= 16384
                && custom(self.grain, self.refresh)
                && self.rules.len() <= 128,
            "视觉寿命范围无效，请检查强度、预算、回看长度、颗粒倍率和刷新间隔"
        );
        for r in &self.rules {
            ensure!(
                r.start < e.duration
                    && (r.end == 0 || (r.start < r.end && r.end <= e.duration))
                    && (r.emitter.is_empty() || crate::effect::valid_id(&r.emitter))
                    && r.instance.len() <= 256
                    && !r.instance.chars().any(char::is_control)
                    && r.layer.is_none_or(|l| l < 8)
                    && r.binding.is_none_or(|b| b < 16)
                    && custom(r.grain, r.refresh),
                "视觉寿命规则的图层、时段或自定义参数超出范围"
            );
        }
        if let Some(c) = &self.calibration {
            ensure!(
                (0.01..=4.).contains(&c.scale)
                    && (0.0001..=2.).contains(&c.radius)
                    && (2..=161).contains(&c.survival.len())
                    && c.survival.first() == Some(&1.)
                    && c.survival.last() == Some(&0.)
                    && c.survival.windows(2).all(|x| x[0] >= x[1]),
                "单脉冲校准需记录有效半径和从 1 递减至 0 的逐刻存活比例"
            );
        }
        ensure!(
            e.counts.total <= 200_000
                && e.counts.total * (self.history as usize + 1) * views <= 20_000_000,
            "视觉寿命分析超过 20 万条命令或 2000 万个机位样本，请缩短回看长度或减少机位"
        );
        Ok(())
    }
}

impl Effect {
    pub fn vision_report(&self) -> Option<&Report> {
        Some(&self.focus.as_ref()?.vision.as_ref()?.report)
    }

    /// Seek directly, even in the post-roll of a non-looping effect.
    pub fn vision_frame(&self, tick: u32, before: bool) -> Vec<Mark> {
        let Some(plan) = self.focus.as_ref().and_then(|p| p.vision.as_ref()) else {
            return vec![];
        };
        if tick as usize >= plan.report.frames.len() {
            return vec![];
        }
        let mut marks = vec![];
        plan.inspect(tick, before, |birth, s, risk, local_risk| {
            let lane = &plan.lanes[birth.lane];
            marks.push(Mark {
                id: lane.id(birth.index),
                signature: lane.signature.clone(),
                brushes: birth.selected().collect(),
                local_risk: local_risk.to_vec(),
                emitter: lane.emitter.clone(),
                instance: lane.instance.clone(),
                layer: lane.layer,
                binding: lane.binding,
                index: birth.index,
                kind: birth.dust.kind.id().to_owned(),
                mode: birth.mode,
                birth: s.tick as u32,
                age: s.age,
                count: birth.dust.count.max(1),
                origin: birth.position(before),
                position: s.position,
                color: s.color,
                scale: s.scale,
                radius: s.radius,
                weight: s.weight,
                opacity: s.opacity,
                confidence: s.confidence,
                protected: birth.protected,
                risk: risk.to_vec(),
            });
        });
        marks
    }
}

impl Plan {
    pub(in crate::effect) fn dust_survival(&self, scale: f64, age: u32) -> f64 {
        self.p.weight(crate::particle::Kind::Dust, scale, age)
    }

    // Send the position lock and the final appearance along with each
    // admitted material site. Skipped births must not consume a phase.
    pub(in crate::effect) fn temporal_locks(
        &self,
        tick: u32,
    ) -> impl Iterator<Item = (bool, bool)> + '_ {
        self.rows[tick as usize]
            .iter()
            .filter(|b| b.after.is_some())
            .map(|b| {
                (
                    b.paint.as_ref().is_some_and(|p| p.locks.position),
                    b.paint.is_some(),
                )
            })
    }

    pub(in crate::effect) fn temporal_update(
        &mut self,
        plan: &crate::effect::stroke::TemporalPlan,
    ) {
        for (tick, row) in self.rows.iter_mut().enumerate() {
            let mut changes = plan.rows[tick].iter().peekable();
            for (i, b) in row.iter_mut().filter(|b| b.after.is_some()).enumerate() {
                if let Some(c) = changes.next_if(|c| c.output == i) {
                    b.origin = std::array::from_fn(|k| b.origin[k] + c.delta[k]);
                    if let Some(color) = c.tint(false) {
                        b.dust.color = color;
                    }
                }
            }
        }
        // Admission used the unshifted material. F6 and its metrics describe
        // the actual displayed positions on both sides of the vision pass.
        self.report.before = Stats::new(self.report.views.len());
        self.report.after = Stats::new(self.report.views.len());
        for t in 0..self.report.frames.len() {
            let before = self.inspect(t as u32, true, |_, _, _, _| {});
            let after = self.inspect(t as u32, false, |_, _, _, _| {});
            self.report.before.observe(&before);
            self.report.after.observe(&after);
            self.report.frames[t].before = before;
            self.report.frames[t].after = after;
        }
    }
}
