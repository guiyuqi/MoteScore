//! A lock owns a sparse schedule in the expanded layer's local address space.
//! The fingerprint is checked after contact, focus, temporal and appearance
//! passes, so a different global output ordinal cannot move a protected dot.
use super::{Effect, EmitterIR, Plan, screen};
use crate::effect::Vec3;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::Arc};

const MAX_BYTES: usize = 512 * 1024;
type Phase = (u32, usize, Vec3, Option<Vec3>, Option<f64>);

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Lock {
    signature: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rows: Vec<(u32, Vec<usize>)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    repairs: Vec<(u32, usize, f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    phases: Vec<Phase>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub peak: usize,
    pub base: f64,
    pub reserve: f64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    locks: BTreeMap<String, Lock>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            peak: 0,
            base: 0.6,
            reserve: 0.1,
            locks: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub(super) fn limit(&self, inherited: usize) -> usize {
        if self.peak == 0 { inherited } else { self.peak }
    }
    pub(super) fn floor(&self, count: usize) -> usize {
        ((self.base * count as f64 - 1e-10).max(0.)).ceil() as usize
    }
    pub(super) fn headroom(&self, peak: usize) -> usize {
        (self.reserve * peak as f64 + 1e-10).floor() as usize
    }
    fn validate(&self) -> Result<()> {
        ensure!(self.peak <= 16384, "采样峰值上限为 16384，0 表示沿用原峰值");
        ensure!(
            self.base >= 0. && self.reserve >= 0. && self.base + self.reserve <= 1.,
            "基础份额与机动余量均须非负且总和不超过 1"
        );
        ensure!(
            self.locks.len() <= 128 && serde_json::to_vec(&self.locks)?.len() <= MAX_BYTES,
            "采样锁最多 128 层、512 KiB，请减少锁定图层或缩短作品"
        );
        Ok(())
    }
}

#[derive(Default, Serialize)]
pub struct Report {
    pub peak: usize,
    pub used: usize,
    pub total: usize,
    pub base: f64,
    pub reserve: f64,
    pub reserved: usize,
    pub layers: Vec<Member>,
    pub ticks: Vec<Tick>,
    pub warning: String,
}

#[derive(Default, Serialize)]
pub struct Tick {
    pub locked: usize,
    pub base: usize,
    pub shared: usize,
    pub surge: usize,
}

#[derive(Serialize)]
pub struct Member {
    pub id: String,
    pub locked: bool,
    pub peak: usize,
    pub total: usize,
    pub signature: String,
}

impl Lock {
    fn capture(fx: &Effect, e: &EmitterIR, signature: String) -> Self {
        Self {
            signature,
            rows: e
                .pulses
                .iter()
                .flat_map(|p| p.iter())
                .map(|(&t, row)| (t, row.clone()))
                .collect(),
            repairs: e
                .repairs
                .iter()
                .flat_map(|p| p.iter())
                .map(|(&(t, i), &arc)| (t, i, arc))
                .collect(),
            phases: fx
                .sampling_phases
                .as_ref()
                .and_then(|p| p.get(&e.id))
                .into_iter()
                .flatten()
                .map(|(&(t, i), &(delta, color, arc))| (t, i, delta, color, arc))
                .collect(),
        }
    }

    fn install(&self, fx: &Effect, e: &EmitterIR, plan: &mut Plan) -> Result<()> {
        let id = &e.id;
        ensure!(
            self.signature.len() == 64 && self.signature.bytes().all(|b| b.is_ascii_hexdigit()),
            "采样锁签名无效"
        );
        let n = e.geometry.samples.len();
        if !(self.rows.is_empty() && self.repairs.is_empty() && self.phases.is_empty()) {
            ensure!(
                e.adaptive() && e.incompatible().is_none(),
                "原排程不再适用于当前图层"
            );
        }
        if !self.rows.is_empty() {
            let mut rows = BTreeMap::new();
            let first = e.schedule.ticks().next().context("图层没有发射")?;
            let last = match e.schedule {
                super::Schedule::Repeating { end_tick, .. } => end_tick,
                _ => unreachable!(),
            };
            let mut sites = 0;
            for (t, slots) in &self.rows {
                ensure!(
                    *t >= first
                        && *t < last
                        && *t < fx.duration
                        && slots.windows(2).all(|w| w[0] < w[1])
                        && slots.iter().all(|&i| i < n)
                        && !rows.contains_key(t),
                    "第 {t} 刻的采样点已失效"
                );
                let count = slots.len().saturating_mul(e.placement.copies() as usize);
                sites += count;
                ensure!(count <= 16384 && sites <= 1_000_000, "采样锁超出导出上限");
                rows.insert(*t, slots.clone());
            }
            plan.rows.insert(id.clone(), Arc::new(rows));
        }
        if !(self.phases.is_empty() && self.repairs.is_empty()) {
            ensure!(
                e.geometry.stroke.is_some() && e.placement.copies() == 1,
                "局部插值锁只适用于独立笔触"
            );
        }
        if !self.repairs.is_empty() {
            let mut repairs = BTreeMap::new();
            for &(t, i, arc) in &self.repairs {
                ensure!(
                    t < fx.duration
                        && i < n
                        && (0.0..=1.).contains(&arc)
                        && repairs.insert((t, i), arc).is_none(),
                    "无效的补笔锁"
                );
            }
            plan.repairs.insert(id.clone(), Arc::new(repairs));
        }
        if !self.phases.is_empty() {
            let mut phases = BTreeMap::new();
            for &(t, i, delta, color, arc) in &self.phases {
                ensure!(
                    t < fx.duration
                        && i < n
                        && delta.into_iter().all(|v| v.abs() <= 60_000_000.)
                        && color.is_none_or(|c| c.into_iter().all(|v| (0.0..=1.).contains(&v)))
                        && arc.is_none_or(|s| (0.0..=1.).contains(&s))
                        && phases.insert((t, i), (delta, color, arc)).is_none(),
                    "无效的时域相位锁"
                );
            }
            Arc::make_mut(&mut plan.frozen).insert(id.clone(), phases);
        }
        Ok(())
    }
}

impl Effect {
    pub fn sampling_report(&self) -> Option<&Report> {
        self.sampling_report.as_deref()
    }
    pub(super) fn sample_locked(&self, id: &str) -> bool {
        self.sampling
            .as_ref()
            .is_some_and(|p| p.locks.contains_key(id))
    }
    pub(in crate::effect) fn sampling_plan(
        &self,
        candidate: Option<&Plan>,
    ) -> Result<Option<Plan>> {
        let Some(p) = &self.sampling else {
            return Ok(None);
        };
        p.validate()?;
        ensure!(
            self.counts.within_limits()
                && self.duration as usize * self.emitters.len() <= 1_000_000,
            "采样隔离需可导出的作品，最多一百万图层刻"
        );
        if p.locks.is_empty() {
            return Ok(None);
        }
        let mut plan = candidate.cloned().unwrap_or_default();
        for (id, lock) in &p.locks {
            let e = self
                .emitters
                .iter()
                .find(|q| q.id == *id)
                .with_context(|| format!("采样锁图层 {id} 已停用或不存在，请先解锁"))?;
            lock.install(self, e, &mut plan)
                .with_context(|| format!("图层 {id} 采样锁与当前设置冲突，请先解锁"))?;
        }
        Ok(Some(plan))
    }

    pub(in crate::effect) fn check_sampling(&mut self) -> Result<()> {
        let Some(p) = &self.sampling else {
            return Ok(());
        };
        let mut report = measure(self, p)?;
        let cap = report.peak;
        for row in &report.layers {
            if let Some(lock) = p.locks.get(&row.id) {
                ensure!(
                    row.signature == lock.signature,
                    "图层 {} 的采样锁与当前发射时刻、点位或数量冲突，请撤回修改或先解锁",
                    row.id
                );
            }
        }
        if report.used > cap {
            let t = report
                .ticks
                .iter()
                .position(|r| r.base + r.locked + r.shared + r.surge > cap)
                .unwrap();
            let tick = &report.ticks[t];
            anyhow::bail!(
                "采样预算冲突，第 {t} 刻需 {} 点，已锁定 {} 点，上限 {cap}。请调整起演、解锁或提高上限",
                tick.base + tick.locked + tick.shared + tick.surge,
                tick.locked
            );
        }
        let busy = report.ticks.iter().filter(|r| r.surge > 0).count();
        if busy > 0 {
            report.warning = format!("{busy} 刻占用机动余量，已保留原发射和锁定采样");
        }
        self.sampling_report = Some(Box::new(report));
        Ok(())
    }
}

// Count final births rather than source rows. Secondary contacts and fixed
// clocks consume budget even though they cannot lend to contour repairs.
fn measure(fx: &Effect, p: &Settings) -> Result<Report> {
    ensure!(
        fx.counts.within_limits() && fx.duration as usize * fx.emitters.len() <= 1_000_000,
        "采样测量超出上限"
    );
    let peak = p.limit(
        fx.cadence_report()
            .map_or(fx.counts.peak, |r| r.before.peak),
    );
    let mut result = Report {
        peak,
        base: p.base,
        reserve: p.reserve,
        reserved: p.headroom(peak),
        ..Default::default()
    };
    let ids: BTreeMap<_, _> = fx
        .emitters
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();
    let mut tally = vec![0usize; ids.len()];
    let mut sums = vec![Sha256::new(); ids.len()];
    for e in &fx.emitters {
        result.layers.push(Member {
            id: e.id.clone(),
            locked: p.locks.contains_key(&e.id),
            peak: 0,
            total: 0,
            signature: String::new(),
        });
    }
    for t in 0..fx.duration {
        tally.fill(0);
        let sites = fx.frame(t)?;
        let cost = sites.len();
        result.total += cost;
        result.used = result.used.max(cost);
        for s in sites {
            let Some(&k) = ids.get(s.emitter) else {
                continue;
            };
            tally[k] += 1;
            // Position is checked at the six-place precision of vanilla commands.
            // Color and size remain available for appearance-only editing.
            let hash = &mut sums[k];
            hash.update(t.to_le_bytes());
            hash.update(s.index.to_le_bytes());
            hash.update(s.dust.count.to_le_bytes());
            for x in s.position {
                let q = format!("{x:.6}");
                hash.update(if q == "-0.000000" { "0.000000" } else { &q });
                hash.update([0]);
            }
        }
        let mut tick = Tick::default();
        for (m, &n) in result.layers.iter_mut().zip(&tally) {
            if m.locked {
                tick.locked += n;
            } else {
                tick.base += p.floor(n);
            }
            m.total += n;
            m.peak = m.peak.max(n);
        }
        let spare = cost - tick.locked - tick.base;
        tick.surge = spare.min(cost.saturating_sub(peak - result.reserved));
        tick.shared = spare - tick.surge;
        result.ticks.push(tick);
    }
    for (m, h) in result.layers.iter_mut().zip(sums) {
        m.signature = format!("{:x}", h.finalize());
    }
    Ok(result)
}

/// Lock one or more expanded layer names from this exact draft. Lock all
/// requested members in one transaction, before recalculating any neighbors.
pub fn lock(d: &Value, ids: &[String]) -> Result<Value> {
    ensure!(!ids.is_empty() && ids.len() <= 128, "请选择 1–128 个图层");
    let fx = Effect::parse_document(&serde_json::to_vec(d)?, true)?;
    let mut p = fx.sampling.as_deref().cloned().unwrap_or_else(|| Settings {
        peak: fx.counts.peak,
        base: 0.,
        reserve: 0.,
        ..Settings::default()
    });
    let measured;
    let fingerprints = if let Some(known) = fx.sampling_report() {
        known
    } else {
        measured = measure(&fx, &p)?;
        &measured
    };
    for id in ids {
        let index = fx
            .emitters
            .iter()
            .position(|e| e.id == *id)
            .with_context(|| format!("没有启用的图层 {id}"))?;
        let m = &fingerprints.layers[index];
        ensure!(m.total > 0, "图层 {id} 没有可锁定的点");
        p.locks.insert(
            id.clone(),
            Lock::capture(&fx, &fx.emitters[index], m.signature.clone()),
        );
    }
    p.validate()?;
    drop(fx);
    let mut draft = d.clone();
    draft["sampling"] = serde_json::to_value(p)?;
    Effect::parse(&serde_json::to_vec(&draft)?)?;
    Ok(draft)
}

/// Allow unlocking even if the current document contains a stale binding.
pub fn unlock(d: &Value, ids: &[String]) -> Result<Value> {
    ensure!(!ids.is_empty() && ids.len() <= 128, "请选择要解除的采样锁");
    let mut draft = d.clone();
    let sampling = draft.get_mut("sampling").context("没有启用采样隔离")?;
    let mut p: Settings = serde_json::from_value(sampling.clone())?;
    for id in ids {
        ensure!(p.locks.remove(id).is_some(), "图层 {id} 未锁定");
    }
    *sampling = serde_json::to_value(p)?;
    Effect::parse(&serde_json::to_vec(&draft)?)?;
    Ok(draft)
}

#[derive(Serialize)]
pub struct Comparison {
    pub accepted: bool,
    pub blocked: Vec<String>,
    pub members: Vec<Review>,
}
#[derive(Serialize)]
pub struct Review {
    pub id: String,
    pub before: Vec<screen::Fidelity>,
    pub after: Vec<screen::Fidelity>,
}

/// A broad improvement must not hide a worse local stroke on another member
/// or camera. This is a conservative offline veto, not a live visual grade.
pub fn compare(before: &Effect, after: &Effect, ids: &[String]) -> Result<Comparison> {
    let mut targets = ids.to_vec();
    if targets.is_empty() {
        targets = before
            .emitters
            .iter()
            .filter(|e| e.geometry.stroke.is_some() && e.show_source())
            .map(|e| e.id.clone())
            .collect();
    }
    targets.sort_unstable();
    targets.dedup();
    ensure!(
        targets.len() <= 32
            && targets
                .len()
                .saturating_mul(before.counts.total.max(after.counts.total))
                <= 1_000_000,
        "一次最多复核 32 个成员、100 万次点投影输入，请分批检查"
    );
    let cameras = screen::standard_cameras();
    let mut blocked = vec![];
    let mut members = vec![];
    let old = before.lifetime_range().context("无法测量原稿存活上界")?;
    let new = after.lifetime_range().context("无法测量候选存活上界")?;
    if after.counts.peak > before.counts.peak
        || after.counts.total > before.counts.total
        || new.upper > old.upper
        || new.stress > old.stress
    {
        blocked.push("峰值、总量、寿命预测上界或压力上升".into());
    }
    if let Some(s) = before.sampling_report() {
        for member in s.layers.iter().filter(|m| m.locked) {
            if !after.sampling_report().is_some_and(|r| {
                r.layers
                    .iter()
                    .any(|n| n.locked && n.id == member.id && n.signature == member.signature)
            }) {
                blocked.push(format!("{} 失去采样保护", member.id));
            }
        }
    }
    for id in targets {
        let focus = std::slice::from_ref(&id);
        // A locked shape can still be obscured by its neighbors. Verify
        // its projected coverage even when its sample digest is unchanged.
        let a = before.refine_views(focus, &cameras)?;
        if !after
            .emitters
            .iter()
            .any(|e| e.id == id && e.geometry.stroke.is_some() && e.show_source())
        {
            blocked.push(format!("{id} 缺少候选笔触"));
            continue;
        }
        let b = after.refine_views(focus, &cameras)?;
        for (prev, next) in a.iter().zip(&b) {
            if prev.exposures == 0
                || next.exposures == 0
                || prev.visible_births == 0
                || next.visible_births == 0
            {
                blocked.push(format!("{id} · {} 缺少可见画面", prev.camera));
            } else if next.mean_gap > prev.mean_gap + 1e-9
                || next.longest_px > prev.longest_px + 1e-6
                || next.missing_ticks > prev.missing_ticks
            {
                blocked.push(format!(
                    "{id} · {} 缺口率、最长断口或连续缺失上升",
                    prev.camera
                ));
            } else if before.sample_locked(&id)
                && next.readability.occlusion > prev.readability.occlusion + 1e-9
            {
                blocked.push(format!("{id} · {} 锁定笔触的预测遮挡上升", prev.camera));
            }
        }
        members.push(Review {
            id,
            before: a,
            after: b,
        });
    }
    if members.is_empty() {
        blocked.push("没有可比较的受保护笔触".into());
    }
    Ok(Comparison {
        accepted: blocked.is_empty(),
        blocked,
        members,
    })
}
