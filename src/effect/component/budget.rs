//! Bounded stagger fitting. Recompile the selected group in the full work,
//! including unrelated layers and the player's estimated lifetime tail.
use super::*;
use crate::effect::Effect;

pub(super) fn signature(f: &Effect) -> Value {
    let plan = &f.ride_plan;
    json!([
        plan.missing,
        f.wakes.as_deref().map(wake::Plan::timing),
        plan.cues
            .iter()
            .map(|q| (&q.id, &q.target, q.detected, q.active, q.clipped, q.start))
            .collect::<Vec<_>>(),
        plan.instances
            .iter()
            .map(|i| (
                &i.event,
                &i.target,
                i.contact.tick,
                i.start,
                i.active,
                i.assigned,
                i.clipped,
                i.limit
            ))
            .collect::<Vec<_>>()
    ])
}
#[derive(Clone, Copy, Serialize)]
struct Cost {
    peak: usize,
    requested: u64,
    total: usize,
    particles: u64,
    upper: u64,
    stress: u64,
    #[serde(serialize_with = "serialize_energy")]
    energy: u128,
}

// serde_json::Value has no integer representation above u64::MAX. Preserve
// the exact ranking cost in reports, including large native particle batches.
fn serialize_energy<S: serde::Serializer>(
    value: &u128,
    out: S,
) -> std::result::Result<S::Ok, S::Error> {
    match u64::try_from(*value) {
        Ok(n) => out.serialize_u64(n),
        Err(_) => out.collect_str(value),
    }
}

impl Cost {
    fn of(f: &Effect) -> Result<Self> {
        let life = f.lifetime_range().context("作品超出寿命分析限制")?;
        let rows = f.load_profile().context("缺少负载")?;
        Ok(Self {
            peak: f.counts.peak,
            requested: rows.iter().map(|r| r.requested).max().unwrap_or_default(),
            total: f.counts.total,
            particles: rows.iter().map(|r| r.requested).sum(),
            upper: life.upper,
            stress: life.stress,
            energy: rows.iter().map(|r| u128::from(r.requested).pow(2)).sum(),
        })
    }
    fn score(self) -> (u64, usize, u64, u128) {
        (self.requested, self.peak, self.upper, self.energy)
    }
    fn protects(self, old: Self) -> bool {
        self.total == old.total
            && self.particles == old.particles
            && self.peak <= old.peak
            && self.requested <= old.requested
            && self.upper <= old.upper
            && self.stress <= old.stress
    }
}
/// Preserve existing order, including pins, and stay inside the user's maximum
/// additional delay per copy. The source stays fixed.
pub fn fit_stagger(d: &Value, id: &str, window: u32) -> Result<(Value, Option<Value>)> {
    ensure!((1..=32).contains(&window), "错峰窗口为 1–32 刻");
    let c = &definitions(d)?[index(d, id)?];
    ensure!(c.sequence.is_none(), "请先固定联动起点，再试算错峰");
    let mut rows = c
        .instances
        .iter()
        .filter(|q| q.enabled)
        .map(|q| (q.id.as_str(), q.timing.unwrap_or_default(), q.locked))
        .collect::<Vec<_>>();
    rows.sort_by_key(|v| v.1.start);
    ensure!(rows.iter().any(|r| !r.2), "组件没有可调整的副本");
    let source = c.timing.unwrap_or_default().start;
    let base = Effect::parse(&serde_json::to_vec(d)?)?;
    ensure!(
        base.duration <= 4096 && base.counts.total <= 100000,
        "请缩短待优化作品"
    );
    let before = Cost::of(&base)?;
    let events = signature(&base);
    let protect = d.get("sampling").map(|_| base);
    let mut best = before;
    let mut winner = None;
    let mut trials = vec![];
    for delay in 1..=window.min(12) {
        let mut candidate = d.clone();
        let span = if window > 12 {
            (delay * window).div_ceil(12)
        } else {
            delay
        };
        let mut starts = Vec::new();
        let trial = (|| -> Result<Cost> {
            let mut prev = 0;
            for (j, &(copy, mut time, locked)) in rows.iter().enumerate() {
                let old = time.start;
                if !locked {
                    time.start += ((j + 1) as u32 * span).div_ceil(rows.len() as u32);
                    ensure!((old >= source) == (time.start >= source), "源时序保护");
                    set_timing(&mut candidate, id, Some(copy), time)?;
                }
                ensure!(prev <= time.start, "副本次序保护");
                prev = time.start;
                starts.push((copy, time.start));
            }
            let effect = Effect::parse(&serde_json::to_vec(&candidate)?)?;
            ensure!(signature(&effect) == events, "触点或分配变化");
            let cost = Cost::of(&effect)?;
            ensure!(cost.protects(before), "发射或寿命预算");
            if let Some(reference) = &protect {
                let visual = super::super::cadence::isolation::compare(reference, &effect, &[])?;
                ensure!(
                    visual.accepted,
                    "局部轮廓保护 · {}",
                    visual.blocked.join(" / ")
                );
            }
            Ok(cost)
        })();
        match trial {
            Ok(cost) => {
                trials.push(json!({"span":span,"starts":starts,"cost":cost}));
                if cost.score() < best.score() {
                    best = cost;
                    winner = Some(candidate);
                }
            }
            Err(e) => trials.push(json!({"span":span,"blocked":format!("{e:#}")})),
        }
    }
    Ok((
        json!({"metric":"component_stagger","evidence":"offline_estimate","before":before,"after":best,"trials":trials,"requires_visual_retest":true}),
        winner,
    ))
}
