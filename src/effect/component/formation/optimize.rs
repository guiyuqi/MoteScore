//! A finite search over correspondences, keeping the authored guides,
//! per-member clocks, pins, encounters and emissions fixed.
use super::*;
use crate::effect::Effect;

fn cost(report: &Value) -> Result<f64> {
    report["score"].as_f64().context("缺少分合评分")
}

pub fn optimize(
    d: &Value,
    id: &str,
    clip: Option<&str>,
    s: &encounter::Settings,
) -> Result<(Value, Option<Value>)> {
    let idx = index(d, id)?;
    let c = &definitions(d)?[idx];
    let score = c.formation.as_ref().context("尚未设置分合片段")?;
    let base = Effect::parse(&serde_json::to_vec(d)?)?;
    let reference = encounter::Comparison::from_source(d, id, s, &base)?;
    let before = reference.report(s)?;
    let mut eligible = vec![];
    let mut frozen = vec![];
    let fixed = |member: &str| {
        s.locked.iter().any(|v| v == member)
            || c.instances
                .iter()
                .any(|q| q.id == member && (q.locked || !q.enabled))
            || (member != id
                && before["protected"]
                    .as_array()
                    .is_some_and(|p| p.iter().any(|x| x == member)))
    };
    for (i, g) in score.clips.iter().enumerate() {
        if clip.is_some_and(|name| name != g.id) {
            continue;
        }
        if g.members.iter().any(|v| fixed(v)) {
            frozen.push(&g.id);
        } else {
            eligible.push(i);
        }
    }
    ensure!(
        !eligible.is_empty(),
        "未找到可编辑的分合片段，请检查成员锁定和可见性"
    );
    let mut selected = None;
    let mut best = cost(&before)?;
    let mut after = before.clone();
    let mut choices = vec![];
    let mut winner = "original";
    for mode in ["auto", "short", "order", "turn", "cross", "fixed"] {
        let mut next = d.clone();
        for &j in &eligible {
            next["components"][idx]["formation"]["clips"][j]["matching"] = json!(mode)
        }
        if next == *d {
            continue;
        }
        let fx = Effect::parse(&serde_json::to_vec(&next)?)?;
        if encounter::protect(&base, &fx).is_err() {
            choices.push(json!({"matching":mode,"blocked":"emissions"}));
            continue;
        }
        let report = reference.compare(&next, id, s, &fx)?;
        let rank = cost(&report)?;
        let safe = before["views"]
            .as_array()
            .into_iter()
            .flatten()
            .zip(report["views"].as_array().into_iter().flatten())
            .all(|(u, v)| v["cut_births"].as_u64() <= u["cut_births"].as_u64())
            && report["space_mean"].as_f64().unwrap_or(1.)
                <= before["space_mean"].as_f64().unwrap_or(0.) + 1e-8;
        choices.push(json!({"matching":mode,"score":rank,"safe":safe,"space_mean":report["space_mean"],"speed":report["speed"]}));
        if safe && rank + 1e-8 < best {
            selected = Some(next);
            best = rank;
            winner = mode;
            after = report;
        }
    }
    Ok((
        json!({"before":before,"after":after,"changed":selected.is_some(),"matching":winner,
        "method":"formation_assignment","choices":choices,"preserved":frozen,"component":id,
        "clips":eligible.iter().map(|i|&score.clips[*i].id).collect::<Vec<_>>(),"settings":s}),
        selected,
    ))
}
