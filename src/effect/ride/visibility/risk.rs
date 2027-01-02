//! Per-birth lifetime trials for the final schedule. Use one draw throughout
//! each lifetime, including loop history. Paired candidates share the draws.
use super::{Effect, Windows, projection};
use crate::{
    effect::{ParticleIR, ride::Instance},
    particle::Kind,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub tick: u32,
    pub alive: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub limit: u32,
    pub reserve: u32,
    pub rounds: u32,
    pub seed: u64,
    pub observations: Vec<Observation>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            limit: 0,
            reserve: 2,
            rounds: 128,
            seed: 861,
            observations: Vec::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Point {
    pub tick: u32,
    pub births: u32,
    pub median: u32,
    pub p95: u32,
    /// P95 of demand if this tick arrives before the client ages the prior batch.
    pub late: u32,
    pub over: u32,
    pub observed: Option<u32>,
    pub margin: u32,
    pub guarded: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Forecast {
    pub limit: u32,
    pub rounds: u32,
    pub seed: u64,
    pub reserve: u32,
    pub peak_p95: u32,
    pub peak_over: u32,
    pub worst: u32,
    pub risk_tick: u32,
    pub risk_ticks: u32,
    /// Preserve duplicate client snapshots in input order. Missing ticks
    /// carry no measurement, never an implicit zero.
    pub observations: Vec<Observation>,
    pub ticks: Vec<Point>,
}

const HISTORY: usize = 160;
const SIMULATION_LIMIT: usize = 24_000_000;

#[derive(Clone, Copy)]
struct Batch {
    kind: Kind,
    scale: f32,
    count: u32,
}
impl From<ParticleIR> for Batch {
    fn from(p: ParticleIR) -> Self {
        Self {
            kind: p.kind,
            scale: ((p.scale * 1e6).round() / 1e6) as f32,
            count: p.count.max(1),
        }
    }
}
impl Batch {
    fn age(self, u: f64) -> usize {
        if self.kind.dust() {
            let k = (8. / (0.2 + u * 0.8)).floor() as f32;
            return ((k * self.scale) as usize).max(1);
        }
        if self.kind == Kind::EndRod {
            return 60 + (u * 12.) as usize;
        }
        // One uniform variate gives nested survival events over the measured ages.
        self.kind
            .profile()
            .ages
            .partition_point(|p| f64::from(p[0]) > u)
            .saturating_sub(1)
            .min(self.kind.max_age() as usize)
    }
}

// SplitMix64 with the high 53 bits converted to a unit interval.
fn draw(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}
fn percentile(values: &mut [u32], p: usize) -> u32 {
    let k = (values.len() * p).div_ceil(100) - 1;
    *values.select_nth_unstable(k).1
}
pub fn forecast(fx: &Effect, options: &Options) -> Result<Forecast> {
    simulate(fx, options, None)
}
/// Carry calibration from one compatible timeline into a counterfactual.
pub fn paired_forecast(fx: &Effect, options: &Options, reference: &Forecast) -> Result<Forecast> {
    let width = fx.duration as usize + if fx.looping { 0 } else { HISTORY };
    ensure!(
        reference.ticks.len() == width
            && reference.seed == options.seed
            && reference.rounds == options.rounds
            && reference.reserve == options.reserve
            && reference.observations == options.observations,
        "对照寿命基准与候选时间轴或抽样选项不一致"
    );
    simulate(fx, options, Some(reference))
}
fn simulate(fx: &Effect, options: &Options, reference: Option<&Forecast>) -> Result<Forecast> {
    let limit = if options.limit > 0 {
        options.limit
    } else {
        fx.emitters
            .iter()
            .filter_map(|e| e.cadence.as_ref().map(|c| c.alive_limit))
            .filter(|n| *n > 0)
            .min()
            .unwrap_or(crate::budget::CAPACITY as u32)
    };
    ensure!(
        (16..=512).contains(&options.rounds) && limit <= 16384 && options.reserve <= 16384,
        "寿命模拟需要 16 至 512 轮，在场预算和余量最多为 16384"
    );
    let rounds = options.rounds as usize;
    let n = fx.duration as usize;
    let history = if fx.looping { HISTORY + 1 } else { 0 };
    let width = if fx.looping { n } else { n + HISTORY };
    ensure!(
        width * rounds <= 8_000_000 && fx.counts.total <= 1_000_000,
        "寿命分析过大，请减少模拟轮数或缩短作品"
    );
    let mut observed = vec![None::<u32>; width];
    ensure!(options.observations.len() <= 4096, "最多 4096 个实测样本");
    for x in &options.observations {
        let slot = observed
            .get_mut(x.tick as usize)
            .context("实测刻超出作品及尾段")?;
        *slot = Some(slot.unwrap_or(0).max(x.alive));
    }
    let mut rows = Vec::with_capacity(n);
    let mut counts = Vec::with_capacity(n);
    let mut work = 0usize;
    for t in 0..n {
        let mut batches = Vec::new();
        let mut count = 0usize;
        for site in fx.frame(t as u32)? {
            let b = Batch::from(site.dust);
            count += b.count as usize;
            batches.push(b);
        }
        work += count;
        ensure!(
            work <= SIMULATION_LIMIT / rounds,
            "寿命模拟超过 2400 万次抽样，请减少轮数或发射量"
        );
        rows.push(batches);
        counts.push(count as u32);
    }
    let index = |i: usize| (i + n - history % n) % n;
    for i in 0..history {
        work += counts[index(i)] as usize;
    }
    ensure!(
        work <= SIMULATION_LIMIT / rounds,
        "循环历史过大，请减少轮数或发射量"
    );
    let mut peaks = vec![0; rounds];
    let mut values = vec![0u32; width * rounds];
    let mut preceding = vec![0u32; rounds];
    let mut state = options.seed;
    let mut expired = vec![0u32; history + width + HISTORY + 1];
    for (r, peak) in peaks.iter_mut().enumerate() {
        expired.fill(0);
        let mut alive = 0;
        for i in 0..history + width {
            alive -= expired[i];
            if i < history + n {
                let t = index(i);
                alive += counts[t];
                for b in &rows[t] {
                    for _ in 0..b.count {
                        expired[i + b.age(draw(&mut state)) + 1] += 1;
                    }
                }
            }
            if i + 1 == history {
                preceding[r] = alive
            }
            if i >= history {
                values[(i - history) * rounds + r] = alive;
                *peak = (*peak).max(alive);
            }
        }
    }
    let peak_over = peaks.iter().filter(|&&v| v > limit).count() as u32;
    let peak_p95 = percentile(&mut peaks, 95);
    let mut previous = percentile(&mut preceding, 95);
    let mut ticks = Vec::with_capacity(width);
    let mut worst = 0;
    let mut risk_tick = 0;
    let mut risk_ticks = 0;
    for (t, samples) in values.chunks_exact_mut(rounds).enumerate() {
        let births = counts.get(t).copied().unwrap_or(0);
        let median = percentile(samples, 50);
        let p95 = percentile(samples, 95);
        let late = previous + births;
        previous = p95;
        let over = samples.iter().filter(|&&v| v > limit).count() as u32;
        // Hold the original local calibration fixed across the pair. Never
        // present the original measurement as an actual candidate receipt.
        let raw = p95.max(late);
        let margin = reference.map_or_else(
            || observed[t].unwrap_or(0).saturating_sub(raw),
            |f| f.ticks[t].margin,
        );
        let guarded = raw
            .saturating_add(margin)
            .saturating_add(if raw > 0 || margin > 0 {
                options.reserve
            } else {
                0
            });
        if guarded > worst {
            worst = guarded;
            risk_tick = t as u32;
        }
        if guarded > limit {
            risk_ticks += 1;
        }
        ticks.push(Point {
            tick: t as u32,
            births,
            median,
            p95,
            late,
            over,
            observed: if reference.is_none() {
                observed[t]
            } else {
                None
            },
            margin,
            guarded,
        });
    }
    Ok(Forecast {
        limit,
        rounds: options.rounds,
        seed: options.seed,
        reserve: options.reserve,
        peak_p95,
        peak_over,
        worst,
        risk_tick,
        risk_ticks,
        observations: if reference.is_none() {
            options.observations.clone()
        } else {
            vec![]
        },
        ticks,
    })
}

/// Phase checkpoints use the *actual admitted* first/last emission rather
/// than the duration of the source clip. Keep labels when a short pulse
/// shares two milestones, but never count the two as independent trials.
pub const PHASES: [&str; 5] = ["起势", "爆发", "展开", "驻留", "消散"];
#[derive(Clone, Debug, Serialize)]
pub struct Phase {
    pub event: String,
    pub target: String,
    pub key: String,
    pub occurrence: u32,
    pub camera: String,
    pub phase: &'static str,
    pub tick: u32,
    pub offset: i32,
    pub score: [f64; 2],
    pub visible: [f64; 2],
    pub overpaint: [f64; 2],
    pub measurable: bool,
    pub regression: bool,
}

pub(super) fn window(fx: &Effect, x: &Instance) -> Windows {
    let mut first = None;
    let mut last = x.start;
    if let Some(times) = fx.ride_plan.owners.get(&x.event) {
        for (&t, owners) in times {
            if owners.contains(&x.occurrence) {
                first.get_or_insert(t);
                last = t;
            }
        }
    }
    let first = first.unwrap_or(x.start);
    let span = last.saturating_sub(first);
    let ticks = vec![
        first,
        first + span / 5,
        first + span / 2,
        first + span * 4 / 5,
        last + 1,
    ];
    let offsets = ticks
        .iter()
        .map(|&t| t as i32 - x.contact.tick as i32)
        .collect();
    Windows {
        event: x.event.clone(),
        target: x.target.clone(),
        key: x.key.clone(),
        occurrence: x.occurrence,
        contact: x.contact.tick,
        start: x.start,
        ticks,
        offsets,
        omitted: vec![],
    }
}
pub fn compare(before: &Effect, after: &Effect) -> Result<Vec<Phase>> {
    ensure!(
        before.duration == after.duration && before.looping == after.looping,
        "两版时长或循环方式不同"
    );
    let hits = |fx: &Effect| fx.ride_plan.instances.iter().filter(|i| i.active).count();
    let count = hits(before);
    ensure!(count == hits(after), "两版的有效实例数不同");
    ensure!(
        count <= 48
            && count.saturating_mul(before.counts.total.max(after.counts.total)) <= 6_000_000,
        "分层投影量超限，最多比较 48 个有效事件实例和 600 万个候选点"
    );
    let mut out = vec![];
    for x in before.ride_plan.instances.iter().filter(|x| x.active) {
        let w = window(before, x);
        ensure!(
            after.ride_plan.instances.iter().any(|y| y.active
                && y.event == w.event
                && y.target == w.target
                && y.occurrence == x.occurrence
                && y.key == w.key
                && y.contact.tick == w.contact),
            "比较对象的触点或归属发生变化"
        );
        let a = projection::views(before, &w, &w.target)?;
        let b = if std::ptr::eq(before, after) {
            a.clone()
        } else {
            projection::views(after, &w, &w.target)?
        };
        for (base, next) in a.iter().zip(&b) {
            for ((p, q), phase) in base.frames.iter().zip(&next.frames).zip(PHASES) {
                let measurable = p.visible >= 0.5;
                let regression = measurable
                    && (q.visible < 0.5
                        || p.score > q.score + 0.03
                        || q.overpaint > p.overpaint + 0.03
                        || (p.visible - q.visible > 2. && q.visible < p.visible * 0.75));
                out.push(Phase {
                    event: w.event.clone(),
                    target: w.target.clone(),
                    key: w.key.clone(),
                    occurrence: x.occurrence,
                    camera: base.camera.clone(),
                    phase,
                    tick: p.tick,
                    offset: p.offset,
                    score: [p.score, q.score],
                    visible: [p.visible, q.visible],
                    overpaint: [p.overpaint, q.overpaint],
                    measurable,
                    regression,
                });
            }
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, Serialize)]
pub struct Adjustment {
    pub event: String,
    pub key: String,
    pub occurrence: u32,
    pub grain: [f64; 2],
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub evidence: &'static str,
    pub before: Forecast,
    pub after: Forecast,
    pub selected: Option<Adjustment>,
    pub phases: Vec<Phase>,
    pub eligible: bool,
    pub blocked: Vec<String>,
    #[serde(skip)]
    pub document: Value,
}

// Top-priority layer wins protection. For equal priority preserve the first
// layer (the clip's main silhouette); locked and independent pulses are never
// candidates. Only consider responses which can still contribute to a hot tick.
fn nearest<'a>(fx: &'a Effect, f: &Forecast) -> Vec<&'a Instance> {
    let mut choices = vec![];
    for x in &fx.ride_plan.instances {
        if !x.active || x.locked || x.assigned == 0 {
            continue;
        }
        let Some(c) = fx
            .ride_plan
            .clips
            .iter()
            .find(|c| c.events.contains(&x.event))
        else {
            continue;
        };
        let priority = |id: &str| c.priorities.get(id).copied().unwrap_or(50);
        let primary = c
            .events
            .iter()
            .min_by_key(|id| std::cmp::Reverse(priority(id)));
        if primary == Some(&x.event)
            || c.detached.contains(&x.key)
            || !fx.ride_plan.owners.contains_key(&x.event)
        {
            continue;
        }
        let w = window(fx, x);
        let first = w.ticks[0];
        let last = w.ticks[4] - 1;
        let mut local = None;
        for point in &f.ticks {
            if point.guarded <= f.limit {
                continue;
            }
            let distance = if point.tick >= first {
                point.tick.saturating_sub(last)
            } else if fx.looping {
                point.tick + fx.duration - last
            } else {
                continue;
            };
            if distance > HISTORY as u32 + 1 {
                continue;
            }
            let rank = (
                std::cmp::Reverse(point.observed.is_some()),
                distance,
                point.tick.abs_diff(first),
            );
            local = Some(local.map_or(rank, |v| rank.min(v)));
        }
        if let Some(rank) = local {
            choices.push((rank, priority(&x.event), x));
        }
    }
    choices.sort_by_key(|&(rank, priority, _)| (rank, priority));
    choices.into_iter().take(3).map(|(_, _, x)| x).collect()
}

fn shrink(doc: &Value, x: &Instance, factor: f64) -> Result<(Value, Adjustment)> {
    let mut d = doc.clone();
    let r = d["responses"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|r| r["id"] == x.event))
        .context("找不到重复响应")?;
    let slot = &mut r["repeat"]["looks"][&x.key]["grain"];
    let old = slot.as_f64().unwrap_or(1.);
    let new = (old * factor).max(0.01);
    *slot = json!(new);
    Ok((
        d,
        Adjustment {
            event: x.event.clone(),
            key: x.key.clone(),
            occurrence: x.occurrence,
            grain: [old, new],
        },
    ))
}

fn same_emissions(a: &Effect, b: &Effect, x: &Instance) -> Result<bool> {
    if a.ride_plan.owners != b.ride_plan.owners {
        return Ok(false);
    }
    for t in 0..a.duration {
        let orig = a.frame(t)?;
        let next = b.frame(t)?;
        if orig.len() != next.len() {
            return Ok(false);
        }
        for (p, q) in orig.iter().zip(&next) {
            let mut particle = p.dust;
            if p.emitter == x.target
                && a.ride_plan.owns(&x.event, x.occurrence, t, p.index)
                && p.index & crate::effect::PROTECTED_INDEX == 0
                && q.dust.scale <= particle.scale
            {
                particle.scale = q.dust.scale;
            }
            if p.emitter != q.emitter
                || p.index != q.index
                || p.position != q.position
                || particle != q.dust
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
fn cost(f: &Forecast) -> (u64, u32, u32, u32, u64) {
    let overflow = f
        .ticks
        .iter()
        .map(|p| u64::from(p.guarded.saturating_sub(f.limit)))
        .sum();
    let exposure = f
        .ticks
        .iter()
        .filter(|p| p.guarded > f.limit)
        .map(|p| u64::from(p.p95))
        .sum();
    (overflow, f.worst, f.peak_over, f.peak_p95, exposure)
}

/// Try the smallest local change first. All samples other than the selected
/// occurrence must remain identical. If risk persists it remains visible.
pub fn optimize(doc: &Value, options: &Options) -> Result<Report> {
    let fx = super::parse(doc)?;
    let before = forecast(&fx, options)?;
    let baseline = cost(&before);
    let mut best = baseline;
    let mut report = Report {
        evidence: "offline_paired_lifetime",
        after: before.clone(),
        before,
        selected: None,
        phases: Vec::new(),
        eligible: false,
        blocked: vec![],
        document: doc.clone(),
    };
    let mut rejected = None;
    for x in nearest(&fx, &report.before) {
        for k in [0.98, 0.96, 0.94, 0.90] {
            let (d, adjustment) = shrink(doc, x, k)?;
            let Ok(candidate) = super::parse(&d) else {
                continue;
            };
            if !same_emissions(&fx, &candidate, x)? {
                continue;
            }
            let after = simulate(&candidate, options, Some(&report.before))?;
            let score = cost(&after);
            if score >= best {
                continue;
            }
            let phases = compare(&fx, &candidate)?;
            if !phases
                .iter()
                .any(|p| p.event == x.event && p.key == x.key && p.measurable)
                || phases.iter().any(|p| p.regression)
            {
                rejected.get_or_insert((adjustment, after, phases));
                continue;
            }
            best = score;
            report.selected = Some(adjustment);
            report.after = after;
            report.phases = phases;
            report.document = d;
            report.eligible = true;
            if report.after.risk_ticks == 0 {
                return Ok(report);
            }
        }
    }
    if !report.eligible {
        if let Some((change, trial, phases)) = rejected {
            report.after = trial;
            report.phases = phases;
            report.selected = Some(change);
            report.blocked.push("局部机位退步或证据不足".into());
        } else {
            report.phases = compare(&fx, &fx)?;
            report.blocked.push(
                if report.before.risk_ticks == 0 {
                    "当前余量足够"
                } else {
                    "未找到保持主体和发射点不变的减负方案"
                }
                .into(),
            );
        }
    }
    Ok(report)
}
