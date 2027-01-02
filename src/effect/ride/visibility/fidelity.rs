//! A capture plan is distinct from measured evidence. Never synthesize a
//! missing camera out of a projection or a neighbouring event.
use super::{CAMERAS, Effect, Result, Value, ensure, json, risk};
use anyhow::Context;
use std::collections::BTreeSet;

pub fn review(fx: &Effect, revision: &str, request: &Value) -> Result<Value> {
    let obj = request.as_object().context("复测参数应为对象")?;
    ensure!(
        obj.keys()
            .all(|k| matches!(k.as_str(), "priority" | "ledger")),
        "未知复测参数"
    );
    let priority = match obj.get("priority") {
        None => "vanilla",
        Some(v) => v.as_str().context("无效渲染偏好")?,
    };
    ensure!(
        matches!(priority, "vanilla" | "balanced" | "shader"),
        "无效渲染偏好"
    );
    let mut moments = BTreeSet::new();
    let mut flagged = Vec::new();
    let mut policy = Value::Null;
    let mut history = Vec::new();
    let mut top = BTreeSet::new();
    if let Some(r) = obj.get("ledger") {
        ensure!(
            r["format"] == "mcfx-dual-fidelity-v1"
                && r["minecraft"] == "1.21.8"
                && ["source", "candidate"]
                    .iter()
                    .any(|s| r[*s] == fx.id && r[format!("{s}Sha256")] == revision),
            "实机记录不属于当前作品修订"
        );
        let rows = r["audit"]["rows"]
            .as_array()
            .context("实机记录缺少双端样本")?;
        ensure!(!rows.is_empty() && rows.len() <= 2048, "实测窗口数量异常");
        for row in rows {
            let tick = row["tick"]
                .as_u64()
                .filter(|t| *t < fx.duration as u64)
                .context("实测刻越界")? as u32;
            let view = row["view"]
                .as_str()
                .filter(|v| CAMERAS.contains(v))
                .context("未知视角")?;
            let kind = match (row["vanilla"].as_f64(), row["shader"].as_f64()) {
                (Some(a), Some(b)) if row["pixels"].as_u64().unwrap_or(0) >= 32 => {
                    if a * b >= 0. {
                        continue;
                    }
                    "opposed"
                }
                _ => "insufficient",
            };
            flagged.push(json!({"tick":tick,"view":view,"reason":kind}));
            moments.extend([tick.saturating_sub(1), tick, tick + 1, tick + 3]);
        }
        policy = r["policy"][priority].clone();
        ensure!(policy["status"].is_string(), "缺少所选偏好的复测结论");
        if let Some(queue) = policy.get("queue") {
            let queue = queue.as_array().context("复核队列格式无效")?;
            ensure!(
                queue.len() <= 2048 && policy["attention"].as_u64() == Some(queue.len() as u64),
                "复核窗口数量不符"
            );
            history = std::mem::take(&mut flagged);
            moments.clear();
            let mut unique = BTreeSet::new();
            for x in queue {
                let tick = x["tick"]
                    .as_u64()
                    .filter(|&t| t < fx.duration as u64)
                    .context("复核时刻越界")? as u32;
                let view = x["view"]
                    .as_str()
                    .filter(|v| CAMERAS.contains(v))
                    .context("复核机位不存在")?;
                ensure!(unique.insert((tick, view)), "复核窗口重复");
                let issues = x["issues"].as_array().context("缺少复核原因")?;
                let reason = if issues.iter().any(|s| s == "opposed") {
                    "opposed"
                } else if issues.iter().any(|s| s == "missing") {
                    "insufficient"
                } else {
                    "loss"
                };
                let rank = x["priority"].as_u64().context("复核项缺少优先级")?;
                if rank == 0 {
                    top.insert(tick);
                }
                flagged.push(json!({"tick":tick,"view":view,"reason":reason,"issues":issues,"priority":rank}));
                moments.extend([tick.saturating_sub(1), tick, tick + 1]);
            }
        }
    }
    let priority_ticks = moments.clone();
    let mut phases = BTreeSet::new();
    for i in fx.ride_plan.instances.iter().filter(|i| i.active) {
        let w = risk::window(fx, i);
        phases.extend(w.ticks);
        phases.insert(w.contact);
        phases.insert(w.start + 1);
    }
    moments.extend(phases);
    // Motion-only pieces have no contacts. Still give artists a meaningful
    // preview of the onset, authored keys and end of the effect.
    if moments.is_empty() && (!fx.placements.is_empty() || !fx.ride_plan.modulators.is_empty()) {
        let mut births = fx.emitters.iter().flat_map(|e| e.schedule.ticks());
        if let Some(t) = births.next() {
            moments.insert(t);
        }
        if let Some(t) = births.max() {
            moments.insert(t);
        }
        let last = fx.duration - 1;
        moments.extend([0, last / 2, last]);
        for m in &fx.ride_plan.modulators {
            for k in &m.curve {
                let t = k[0] as u32;
                if t < fx.duration {
                    moments.insert(t);
                }
            }
        }
    }
    moments.retain(|&t| t < fx.duration);
    let mut ordered = moments.into_iter().collect::<Vec<_>>();
    ordered.sort_by_key(|t| (!top.contains(t), !priority_ticks.contains(t), *t));
    let batches = ordered
        .chunks(12)
        .map(|ticks| {
            let mut part = ticks.to_vec();
            part.sort_unstable();
            part
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"revision":revision,"priority":priority,"views":CAMERAS,"renderers":["vanilla","complementary"],
        "sequence":["A","B","A"],"evidence":if policy.is_null(){"unmeasured"}else{"supplied_ledger"},
        "policy":policy,"history":history,"attention":flagged,"batches":batches,"ticks":ordered.len()}),
    )
}
