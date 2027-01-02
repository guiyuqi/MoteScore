//! Bounded spatial or temporal fitting. Evaluate actual instances, not their
//! source pivots. A preview is always required to accept an improvement.
use super::*;
use mcfx::effect::component as model;
use std::collections::BTreeMap;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Goal {
    id: String,
    copy: String,
    event: Option<String>,
    tick: Option<u32>,
    #[serde(default)]
    ticks: Vec<u32>,
    radius: Option<f64>,
    max_shift: Option<i32>,
}
pub(super) fn schema() -> V {
    json!({"type":"object","required":["id","copy"],"additionalProperties":false,
        "description":"Fit an unlocked copy. Use event (expanded ID) + tick for timing or ticks + radius (maximum movement in blocks) to reduce projected overlap.",
        "properties":{"id":{"type":"string"},"copy":{"type":"string"},"tick":{"type":"integer","minimum":0},"event":{"type":"string"},
        "ticks":{"type":"array","maxItems":12,"items":{"type":"integer","minimum":0}},
        "max_shift":{"type":"integer","minimum":1,"maximum":32},"radius":{"type":"number","minimum":0.01,"maximum":8}}})
}
fn score(fx: &Effect, targets: &BTreeSet<&str>, ticks: &[u32]) -> Result<[f64; 3]> {
    let mut hit = [0.; 3];
    let mut samples = 0.;
    for &tick in ticks {
        let rows = fx.frame(tick)?;
        let mut cells = BTreeMap::new();
        for p in rows {
            let own = targets.contains(p.emitter);
            let [x, y, z] = p.position;
            for (i, (u, v)) in [(x, y), (z, y), (x, z)].into_iter().enumerate() {
                let mask = cells
                    .entry((i, (u * 6.).round() as i64, (v * 6.).round() as i64))
                    .or_insert(0);
                *mask |= if own { 1 } else { 2 };
            }
            if own {
                samples += 1.
            }
        }
        for ((i, ..), mask) in cells {
            if mask == 3 {
                hit[i] += 1.
            }
        }
    }
    ensure!(samples > 0., "所选时刻副本不可见");
    Ok(hit.map(|v| v / samples))
}
fn signature(fx: &Effect, targets: &BTreeSet<&str>, timing: bool) -> V {
    let p = &fx.ride_plan;
    json!([
        p.missing,
        p.instances
            .iter()
            .map(|i| json!([
                i.event,
                i.target,
                i.active,
                i.clipped,
                i.occurrence,
                i.assigned,
                i.limit,
                if timing && targets.contains(i.target.as_str()) {
                    None
                } else {
                    Some((i.start, i.contact.tick))
                }
            ]))
            .collect::<Vec<_>>(),
        p.cues
            .iter()
            .map(|i| json!([
                i.id,
                i.target,
                i.active,
                i.clipped,
                if timing && targets.contains(i.target.as_str()) {
                    None
                } else {
                    i.start
                }
            ]))
            .collect::<Vec<_>>()
    ])
}
fn hit(fx: &Effect, event: &str, targets: &BTreeSet<&str>) -> Result<u32> {
    fx.ride_plan
        .instances
        .iter()
        .find(|i| i.active && i.event == event && targets.contains(i.target.as_str()))
        .map(|i| i.contact.tick)
        .context("未找到所选实例的活动事件")
}
pub(super) fn optimize(d: &V, args: &V) -> Result<(V, Option<V>)> {
    ensure!(
        [
            "focus",
            "sequence",
            "modulation",
            "parameter",
            "risk",
            "variant"
        ]
        .iter()
        .all(|k| args.get(k).is_none()),
        "组件搜索须独立使用"
    );
    let g: Goal = serde_json::from_value(args["component"].clone())?;
    let map = model::inventory(d)?;
    let c = &map[model::index(d, &g.id)?];
    let copy = c["instances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["instance"]["id"] == g.copy)
        .context("副本不存在")?;
    let params: &V = &copy["instance"];
    ensure!(
        params["enabled"] == true && params["locked"] != true,
        "副本已锁定或停用"
    );
    let ids: BTreeSet<&str> = copy["layers"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(V::as_str)
        .collect();
    let n = d["timeline"]["duration_ticks"]
        .as_u64()
        .context("缺少时长")?;
    let fx = Effect::parse(&serde_json::to_vec(d)?)?;
    ensure!(
        fx.counts.total <= 100000 && n <= 4096,
        "请缩短自动优化的片段"
    );
    let mut options = vec![];
    let target = g.event.as_deref().zip(g.tick);
    let start = if let Some((event, tick)) = target {
        let max = g.max_shift.unwrap_or(12);
        ensure!(
            (1..=32).contains(&max)
                && u64::from(tick) < n
                && g.radius.is_none()
                && g.ticks.is_empty(),
            "目标时刻或时间窗口无效"
        );
        let dt = (tick as i32) - (hit(&fx, event, &ids)? as i32);
        let delay = params["delay"].as_i64().context("无延时")? as i32;
        for k in [dt, dt - 1, dt + 1, dt / 2] {
            let pos = delay + k.clamp(-max, max);
            let v = json!({"delay":pos});
            if pos != delay && !options.contains(&v) {
                options.push(v)
            }
        }
        [dt.abs() as f64; 3]
    } else {
        let r = g.radius.unwrap_or(0.6);
        ensure!(
            g.event.is_none()
                && g.tick.is_none()
                && g.max_shift.is_none()
                && (0.01..=8.).contains(&r)
                && (1..=12).contains(&g.ticks.len())
                && g.ticks.iter().all(|&t| u64::from(t) < n),
            "请指定 1–12 个可见时刻或提供事件和目标刻"
        );
        let origin: [f64; 3] = serde_json::from_value(params["offset"].clone())?;
        for axis in [0, 2, 1] {
            for sign in [-1., 1.] {
                let mut pos = origin;
                pos[axis] += sign * r;
                options.push(json!({"offset":pos}))
            }
        }
        score(&fx, &ids, &g.ticks)?
    };
    let protected = signature(&fx, &ids, target.is_some());
    let life = fx.lifetime_range().context("缺少寿命预测")?;
    let mut best = start;
    let mut winner = None;
    let mut trials = vec![];
    if start.iter().sum::<f64>() > 0. {
        for edit in options {
            let mut next = d.clone();
            model::edit(&mut next, &g.id, &g.copy, Some(edit.clone()))?;
            let check = || -> Result<[f64; 3]> {
                let candidate = Effect::parse(&serde_json::to_vec(&next)?)?;
                let l = candidate.lifetime_range().context("缺少寿命预测")?;
                ensure!(
                    candidate.counts.total == fx.counts.total
                        && candidate.counts.peak <= fx.counts.peak
                        && l.upper <= life.upper
                        && l.stress <= life.stress,
                    "particle_budget"
                );
                ensure!(
                    protected == signature(&candidate, &ids, target.is_some()),
                    "event_or_allocation"
                );
                if let Some((name, tick)) = target {
                    Ok([hit(&candidate, name, &ids)?.abs_diff(tick) as f64; 3])
                } else {
                    score(&candidate, &ids, &g.ticks)
                }
            };
            match check() {
                Ok(s) => {
                    trials.push(json!({"values":edit,"score":s}));
                    if (0..3).all(|i| s[i] <= start[i])
                        && s.iter().sum::<f64>() + 1e-9 < best.iter().sum::<f64>()
                    {
                        best = s;
                        winner = Some(next);
                        if best == [0.; 3] {
                            break;
                        }
                    }
                }
                Err(err) => trials.push(json!({"values":edit,"blocked":err.to_string()})),
            }
        }
    }
    Ok((
        json!({"evidence":"offline_estimate","metric":if target.is_some(){"absolute_error_ticks"}else{"overlap_xy_zy_xz"},
    "before":start,"after":best,"trials":trials,"requires_visual_retest":true}),
        winner,
    ))
}
