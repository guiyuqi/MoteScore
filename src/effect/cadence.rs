//! Redistribute visual births inside a bounded time span. The reference pass
//! measures the complete authored effect. Candidates are re-admitted through
//! contact, focus, lifetime grading and temporal placement before acceptance.
use super::{Effect, EmitterIR, Schedule, SiteCounts};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};
mod contour;
pub mod isolation;
mod motion;
pub(super) mod projection;
mod schedule;
pub mod screen;
pub use contour::{Contour, ContourFrame, Coverage, Transfer};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Fixed,
    Uniform,
    Motion,
    Smart,
    Contour,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Balanced,
    Front,
    Side,
    Top,
    Worst,
}

fn balanced(view: &View) -> bool {
    *view == View::Balanced
}
fn midpoint(value: &f64) -> bool {
    *value == 0.5
}
fn four(ticks: &u32) -> bool {
    *ticks == 4
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub mode: Mode,
    /// Half-open time interval. A zero end follows the duration.
    pub start: u32,
    pub end: u32,
    pub window: u32,
    pub minimum: usize,
    pub sensitivity: f64,
    pub contour: f64,
    pub afterglow: f64,
    pub lock_total: bool,
    pub lock_peak: bool,
    /// Opt in to planning in the placed component's frame. Legacy plans
    /// preserve their exact exports and only correct the diagnostic replay.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub component_projection: bool,
    /// Zero inherits the visual budget, or the reference peak if unset.
    pub alive_limit: u32,
    /// Each boundary starts a new, independently funded section.
    pub boundaries: Vec<u32>,
    /// Protected closed intervals in bind-space arc length.
    pub pins: Vec<[f64; 2]>,
    #[serde(skip_serializing_if = "midpoint")]
    pub balance: f64,
    #[serde(skip_serializing_if = "balanced")]
    pub view: View,
    #[serde(skip_serializing_if = "four")]
    pub forecast: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<Box<screen::Settings>>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Fixed,
            start: 0,
            end: 0,
            window: 32,
            minimum: 2,
            sensitivity: 0.6,
            contour: 0.38,
            afterglow: 0.65,
            lock_total: true,
            lock_peak: true,
            component_projection: false,
            alive_limit: 0,
            boundaries: vec![],
            pins: vec![],
            balance: 0.5,
            view: View::Balanced,
            forecast: 4,
            screen: None,
        }
    }
}
impl Settings {
    pub fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            self.start < self.until(duration) && self.end <= duration,
            "发射节奏区间须在作品时间轴内，结束需晚于起点"
        );
        ensure!(
            (2..=256).contains(&self.window)
                && (1..=2048).contains(&self.minimum)
                && self.alive_limit <= 16384
                && [self.contour, self.sensitivity, self.afterglow]
                    .into_iter()
                    .all(|x| (0.0..=1.).contains(&x)),
            "节奏窗口 2–256 刻，轮廓保底 1–2048 点，在场上限 0–16384，权重 0–1"
        );
        ensure!(
            self.boundaries.len() <= 128
                && self.boundaries.iter().all(|&t| t < duration)
                && self.boundaries.windows(2).all(|w| w[0] < w[1]),
            "隔断刻需升序、不重复且在时间轴内，最多 128 处"
        );
        ensure!(
            self.pins.len() <= 64 && self.pins.iter().all(|&[a, b]| 0. <= a && a < b && b <= 1.),
            "轮廓保护最多 64 段，需满足 0 ≤ 起点 < 终点 ≤ 1"
        );
        ensure!(
            (0.0..=1.).contains(&self.balance) && (1..=12).contains(&self.forecast),
            "轮廓平衡范围为 0–1，前瞻长度为 1–12 刻"
        );
        if let Some(p) = &self.screen {
            ensure!(self.mode == Mode::Contour, "屏幕补笔需要轮廓模式");
            p.validate(duration)?;
        }
        Ok(())
    }
    fn until(&self, duration: u32) -> u32 {
        if self.end == 0 { duration } else { self.end }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Frame {
    pub active: bool,
    pub speed: f64,
    pub turn: f64,
    pub before: u32,
    pub after: u32,
    /// Material travel since this layer's most recent emission, in blocks.
    pub lag_before: f64,
    pub lag_after: f64,
    /// Predicted share of recent, stale births outside the current line.
    pub ghost_before: f64,
    pub ghost_after: f64,
}
#[derive(Debug, Default, Serialize)]
pub struct Layer {
    pub id: String,
    pub mode: Mode,
    pub frames: Vec<Frame>,
    pub peaks: Vec<u32>,
    pub worst: u32,
    pub empty_before: u32,
    pub empty_after: u32,
    pub borrowed: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contour: Option<Contour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<screen::Stats>,
    pub note: String,
}
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Budget {
    pub total: usize,
    pub peak: usize,
    pub alive: u64,
    pub events: usize,
}
impl Budget {
    pub(super) fn measure(fx: &Effect) -> Result<Self> {
        let c = fx.counts;
        let alive = fx
            .source_profile()
            .context("发射分析超过逐刻预算上限")?
            .iter()
            .map(|p| p.alive())
            .max()
            .unwrap_or_default();
        Ok(Self {
            total: c.total,
            peak: c.peak,
            alive,
            events: c.events,
        })
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub before: Budget,
    pub after: Budget,
    pub alive_limit: u64,
    pub layers: Vec<Layer>,
    pub warning: String,
}
impl Report {
    pub fn layer(&self, id: &str) -> Option<&Layer> {
        self.layers.iter().find(|e| e.id == id)
    }
}

pub(super) type Pulses = Arc<BTreeMap<u32, Vec<usize>>>;
pub(super) type Repairs = Arc<BTreeMap<(u32, usize), f64>>;
pub(super) type Frozen =
    BTreeMap<String, BTreeMap<(u32, usize), (super::Vec3, Option<super::Vec3>, Option<f64>)>>;
#[derive(Default, Clone)]
pub(super) struct Plan {
    pub(super) frozen: Arc<Frozen>,
    rows: BTreeMap<String, Pulses>,
    repairs: BTreeMap<String, Repairs>,
}
struct Block {
    id: String,
    start: u32,
    end: u32,
    borrowed: usize,
    transfers: Vec<Transfer>,
    rows: BTreeMap<u32, Vec<usize>>,
}
impl EmitterIR {
    pub(super) fn adaptive(&self) -> bool {
        self.cadence.as_ref().is_some_and(|p| p.mode != Mode::Fixed)
    }
    fn incompatible(&self) -> Option<&'static str> {
        if self.clock.is_some() {
            return Some("组件时间轴已固定出场与节奏，保留笔触时域采样");
        }
        match self.schedule {
            Schedule::Once { .. } => Some("单次发射保留原刻"),
            Schedule::Repeating {
                interval_ticks: 1, ..
            } => Some("已经逐刻发射，无需补刻"),
            _ if self.path.is_some() || self.accents.is_some() || !self.show_source() => {
                Some("轨迹、挂点和隐藏来源保留原排程")
            }
            _ if self
                .cadence
                .as_ref()
                .is_some_and(|c| c.mode == Mode::Contour)
                && self.geometry.stroke.is_none() =>
            {
                Some("轮廓模式适用于笔触，其他造型保留原排程")
            }
            _ if !self.relay.lent.is_empty() || !self.relay.floors.is_empty() => {
                Some("接力中的图层保留原排程")
            }
            _ if !self.dust.kind.dust()
                || self.dust.count != 1
                || self.dust.delta != [0.; 3]
                || self.dust.speed != 0. =>
            {
                Some("仅调整单点静止彩尘，保留原生散射")
            }
            _ => None,
        }
    }
}

impl Effect {
    pub fn has_component_layout(&self) -> bool {
        !self.placements.is_empty()
    }
    /// The baked source plan, before any optional export-quality filtering.
    pub fn cadence_report(&self) -> Option<&Report> {
        self.rhythm.as_deref()
    }

    pub(super) fn install_cadence(&mut self, plan: &Plan, loads: &mut [usize]) {
        for e in &mut self.emitters {
            e.repairs = plan.repairs.get(&e.id).cloned();
            if let Some(rows) = plan.rows.get(&e.id) {
                for (&t, v) in rows.iter() {
                    if e.schedule.hits(t) {
                        loads[t as usize] -= e.selection(t).total;
                    }
                    loads[t as usize] += v.len() * e.placement.copies() as usize;
                }
                e.pulses = Some(rows.clone());
            }
        }
        self.counts = SiteCounts {
            total: loads.iter().sum(),
            peak: *loads.iter().max().unwrap(),
            events: loads.iter().filter(|&&n| n > 0).count(),
        };
    }
}

/// A layer's total cost includes trails and secondary births. Those still
/// count against the global cap, but can neither fund a split nor fill a
/// missing stroke. Compute the material-only histories in a single pass.
fn admissions(fx: &Effect) -> Result<BTreeMap<&str, Vec<u32>>> {
    let mut result = BTreeMap::new();
    let mut mixed = BTreeMap::new();
    for e in fx
        .emitters
        .iter()
        .filter(|e| e.adaptive() && e.incompatible().is_none())
    {
        if fx.contacts.is_some() || e.stream.is_some() {
            mixed.insert(e.id.as_str(), vec![0; fx.duration as usize]);
        } else {
            let profile = fx.layer_profile(&e.id).context("图层负载超出分析上限")?;
            result.insert(
                e.id.as_str(),
                profile.iter().map(|l| l.commands as u32).collect(),
            );
        }
    }
    if !mixed.is_empty() {
        for t in 0..fx.duration {
            let (sites, direct) = fx.material_frame(t)?;
            for (out, site) in sites.into_iter().enumerate() {
                if let Some(row) = mixed.get_mut(site.emitter)
                    && direct
                        .binary_search_by_key(&fx.focus_origin(t, out), |s| s.ordinal)
                        .is_ok()
                {
                    row[t as usize] += 1;
                }
            }
        }
        result.append(&mut mixed);
    }
    Ok(result)
}

// Score the reference and every candidate in the same coordinate space.
// Moving an assembled group alone must not rewrite the source rhythm. A layer
// can explicitly request world-space optimization with component_projection.
pub(super) fn rest_layout(fx: &mut Effect) -> super::component::Placements {
    let mut flight = super::component::Placements::new();
    // Explicit focus and collision passes keep their world-space inputs.
    if fx.placements.is_empty()
        || fx.focus.is_some()
        || fx.contacts.is_some()
        || !fx.emitters.iter().any(|e| e.adaptive())
    {
        return flight;
    }
    for e in &fx.emitters {
        if e.cadence.as_ref().is_none_or(|c| !c.component_projection)
            && fx.placements.get(&e.id).is_some_and(|p| p.dynamic())
            && let Some(p) = fx.placements.remove(&e.id)
        {
            if let Some(base) = p.rest() {
                fx.placements.insert(e.id.clone(), base);
            }
            flight.insert(e.id.clone(), p);
        }
    }
    flight
}

fn restore(fx: &mut Effect, flight: super::component::Placements) -> Result<()> {
    if !flight.is_empty() {
        let mut temporal = std::mem::take(&mut fx.temporal);
        let members: BTreeMap<_, _> = fx
            .emitters
            .iter()
            .filter_map(|e| flight.get(&e.id).map(|p| (e.id.as_str(), (p, e))))
            .collect();
        fx.placements.extend(flight.clone());
        for (t, row) in temporal
            .rows
            .iter_mut()
            .enumerate()
            .filter(|(_, r)| !r.is_empty())
        {
            let (sites, _) = fx.material_frame(t as u32)?;
            for change in row {
                let site = &sites[change.output];
                if let Some(&(p, e)) = members.get(site.emitter) {
                    // A clocked layer's guide already included the static
                    // instance basis. Other legacy guides are source-local.
                    change.delta = if e.clock.is_some() {
                        p.carry(t as u32, change.delta)
                    } else {
                        let v = e
                            .modulation
                            .get(t)
                            .map_or(change.delta, |m| m.vector(change.delta));
                        p.at(t as u32).vector(v)
                    };
                    let pos: [f64; 3] = std::array::from_fn(|i| site.position[i] + change.delta[i]);
                    ensure!(
                        pos.into_iter()
                            .zip(fx.offset(t as u32))
                            .all(|(v, d)| v.abs() <= 30_000_000. && (v + d).abs() <= 30_000_000.),
                        "组件运动后时域采样位置超出世界坐标范围"
                    );
                }
            }
        }
        fx.temporal = temporal;
    }
    Ok(())
}

fn candidate_layout(bytes: &[u8], plan: &Plan) -> Result<Effect> {
    Ok(Effect::evaluate(bytes, Some(plan))?.0)
}

pub(super) fn compile(
    bytes: &[u8],
    original: Effect,
    flight: super::component::Placements,
) -> Result<Effect> {
    ensure!(
        original.duration as usize * original.emitters.len() <= 1_000_000
            && original.counts.within_limits(),
        "自适应发射需要可导出的原排程，请缩短作品或减少图层与点数"
    );
    let before = Budget::measure(&original)?;
    let vision = original.focus.as_ref().and_then(|f| f.vision.as_ref());
    let inherited = vision.map_or(0, |v| v.p.budget as u64);
    let limit = if inherited == 0 {
        before.alive
    } else {
        inherited
    };
    let mut report = Report {
        before,
        after: before,
        alive_limit: u64::MAX,
        ..Default::default()
    };
    let mut peak = false;
    let mut total = false;
    let mut blocks = vec![];
    let mut loads: Vec<_> = original
        .source_profile()
        .unwrap()
        .iter()
        .map(|p| p.commands as usize)
        .collect();
    let mut remaining = schedule::Work {
        scan: 4_000_000,
        contour: 480_000,
    };
    let mut models = BTreeMap::new();
    let mut analysis = Vec::new();
    let admitted = admissions(&original)?;
    for e in original.emitters.iter().filter(|e| e.adaptive()) {
        let c = e.cadence.as_ref().unwrap();
        peak |= c.lock_peak;
        total |= c.lock_total;
        report.alive_limit = report.alive_limit.min(if c.alive_limit == 0 {
            limit
        } else {
            u64::from(c.alive_limit)
        });
    }
    let mut cap = if peak { before.peak } else { 16384 };
    let mut ordinary_cap = cap;
    if let Some(policy) = &original.sampling {
        cap = cap.min(policy.limit(before.peak));
        ordinary_cap = cap - policy.headroom(cap);
    }
    for (index, e) in original
        .emitters
        .iter()
        .enumerate()
        .filter(|(_, e)| e.adaptive())
    {
        let cfg = e.cadence.as_ref().unwrap();
        let mut layer = Layer {
            id: e.id.clone(),
            mode: cfg.mode,
            ..Default::default()
        };
        if original.sample_locked(&e.id) {
            layer.note = "采样已锁定，保留发射时刻、点位与局部补笔".into();
            report.layers.push(layer);
            analysis.push(vec![]);
            continue;
        }
        if let Some(note) = e.incompatible() {
            layer.note = note.into();
            report.layers.push(layer);
            analysis.push(vec![]);
            continue;
        }
        let schedule::Built {
            metrics,
            planned,
            model,
        } = schedule::build(
            &original,
            index,
            cfg,
            &admitted[e.id.as_str()],
            &mut loads,
            ordinary_cap,
            &mut remaining,
        )?;
        if let Some(model) = model {
            models.insert(e.id.clone(), model);
        } else if cfg.mode == Mode::Contour {
            layer.note = "轮廓分析量过大，保留原拍。请减少点数、副本、前瞻长度或时长".into();
        }
        if planned.is_empty() && layer.note.is_empty() {
            layer.note = "保留原节奏。请检查速度、隔断、轮廓保底和峰值余量".into();
        }
        layer.frames = metrics.iter().map(|m| m.frame).collect();
        blocks.extend(planned);
        analysis.push(metrics);
        report.layers.push(layer);
    }

    // Try the full arrangement, then remove only windows that contributed
    // to a violation. No rejected candidate is ever exposed to a caller.
    let mut accepted = None;
    for _ in 0..4 {
        if blocks.is_empty() {
            break;
        }
        let mut plan = Plan::default();
        for b in &blocks {
            Arc::make_mut(plan.rows.entry(b.id.clone()).or_default()).extend(b.rows.clone());
        }
        // A candidate can cross a subsystem limit (e.g. temporal sampling)
        // before we can inspect its final costs. Keep the validated source.
        let candidate = candidate_layout(bytes, &plan).and_then(|trial| {
            let cost = Budget::measure(&trial)?;
            Ok((trial, cost))
        });
        let (trial, cost) = match candidate {
            Ok(pair) => pair,
            Err(error) => {
                report.warning = format!("调配方案不可用，{error:#}");
                break;
            }
        };
        let mut bad = vec![];
        let excess = total && cost.total > before.total;
        if cost.peak > cap || cost.alive > report.alive_limit {
            for (t, row) in trial.source_profile().unwrap().iter().enumerate() {
                if row.commands as usize > cap || row.alive() > report.alive_limit {
                    bad.push(t as u32);
                }
            }
        }
        if bad.is_empty() && !excess && trial.counts.within_limits() {
            for model in models.values_mut() {
                model.replay(&trial)?;
            }
            let len = blocks.len();
            blocks.retain(|b| models.get_mut(&b.id).is_none_or(|model| model.safe(b)));
            if blocks.len() != len {
                continue;
            }
            report.after = cost;
            accepted = Some(trial);
            break;
        }
        report.warning = if excess {
            "焦点筛选后超出全程命令上限"
        } else if cost.peak > cap {
            "超出单刻峰值"
        } else if cost.alive > report.alive_limit {
            "超出预计在场上限"
        } else {
            "超出原版导出上限"
        }
        .into();
        if bad.is_empty() {
            break;
        }
        let n = blocks.len();
        blocks.retain(|b| {
            !bad.iter().any(|&t| {
                let age = if original.looping {
                    (t + original.duration - b.start) % original.duration
                } else {
                    t.wrapping_sub(b.start)
                };
                age < b.end - b.start + 160
            })
        });
        if blocks.len() == n {
            break;
        }
    }
    if accepted.is_none() {
        blocks.clear();
    }
    if before.alive > report.alive_limit && accepted.is_none() {
        report.warning = format!(
            "原排程预计在场 {} 已超过上限 {}，保留原排程",
            before.alive, report.alive_limit
        );
    } else if !report.warning.is_empty() {
        report.warning.push_str(if accepted.is_some() {
            "，已撤回受影响窗口"
        } else {
            "，已退回原排程"
        });
    }
    drop(admitted);
    let mut changed = accepted.is_some();
    let mut result = accepted.unwrap_or(original);
    if let Some(trial) = screen::refine(bytes, &result, &analysis, &mut report, cap)? {
        changed = true;
        result = trial;
        for model in models.values_mut() {
            model.replay(&result)?;
        }
    }
    let admitted = admissions(&result)?;
    for (l, samples) in report.layers.iter_mut().zip(analysis) {
        if samples.is_empty() {
            continue;
        }
        if let Some(model) = models.remove(&l.id) {
            l.contour = Some(model.report(&blocks, changed));
        }
        let after = &admitted[l.id.as_str()];
        for (f, load) in l.frames.iter_mut().zip(after) {
            f.after = *load;
        }
        l.borrowed = blocks
            .iter()
            .filter(|b| b.id == l.id)
            .map(|b| b.borrowed)
            .sum();
        motion::summarize(
            l,
            &samples,
            result.focus.as_ref().and_then(|f| f.vision.as_ref()),
        );
    }
    restore(&mut result, flight)?;
    screen::review_components(&result, &mut report)?;
    result.rhythm = Some(Box::new(report));
    Ok(result)
}
