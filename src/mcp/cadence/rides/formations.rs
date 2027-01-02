//! Group optimization and compact Observer schedules, always from the
//! resolved project revision or a previewed, eligible staging area.
use super::*;
use mcfx::effect::component::{encounter, formation};

pub(super) fn schema(edit: bool) -> V {
    let mut q = encounters::schema();
    q["description"] = json!(
        "Subgroup assignment and multi-camera composition. Balanced by default. Clip IDs are local to this component."
    );
    if edit {
        q["properties"]["clip"] = json!({"type":"string"});
    } else {
        q["properties"]["budget"] = json!({"type":"integer","minimum":1,"maximum":32,"description":"Maximum distinct Observer ticks, including formation boundaries."});
    }
    q
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: String,
    clip: Option<String>,
    budget: Option<usize>,
    settings: Option<encounter::Settings>,
}
impl Request {
    fn settings(&self, d: &V, q: &V) -> Result<encounter::Settings> {
        let mut s = match &self.settings {
            Some(s) => s.clone(),
            None => encounter::settings(d, &self.id)?,
        };
        if s.preference == "legacy" && q.pointer("/settings/preference").is_none() {
            s.preference = "balanced".into()
        }
        Ok(s)
    }
}
pub(super) fn retest_options(d: &V, q: &V) -> Result<(String, encounter::Settings, usize)> {
    let a: Request = serde_json::from_value(q.clone())?;
    let budget = a.budget.unwrap_or(12);
    ensure!(
        a.clip.is_none() && (1..=32).contains(&budget),
        "复测须覆盖整个群体，最多 32 个时刻"
    );
    Ok((a.id.clone(), a.settings(d, q)?, budget))
}
pub(super) fn optimize(d: &V, q: &V, args: &V) -> Result<(V, Option<V>)> {
    encounters::exclusive(args)?;
    let a: Request = serde_json::from_value(q.clone())?;
    ensure!(a.budget.is_none(), "budget 仅用于复测");
    let ticks: Vec<u32> = serde_json::from_value(args.get("ticks").cloned().unwrap_or(json!([0])))?;
    ensure!(
        (1..=64).contains(&ticks.len())
            && ticks
                .iter()
                .all(|t| u64::from(*t) < d["timeline"]["duration_ticks"].as_u64().unwrap_or(0)),
        "分合采样刻越界"
    );
    let (mut report, doc) = formation::optimize(d, &a.id, a.clip.as_deref(), &a.settings(d, q)?)?;
    for k in ["before", "after"] {
        encounters::compact(&mut report[k], &ticks)
    }
    Ok((report, doc))
}

struct Moment {
    view: String,
    tick: u64,
    reason: &'static str,
    priority: f64,
    source: &'static str,
    regression: bool,
}
fn peaks(rows: &[V], views: &[String], n: u64) -> Vec<Moment> {
    let mut all = vec![];
    for (i, r) in rows.iter().enumerate() {
        for v in r["views"].as_array().into_iter().flatten() {
            let view = v["view"].as_str().unwrap_or_default();
            if !views.iter().any(|k| k == view) {
                continue;
            }
            let base = rows[0]["views"]
                .as_array()
                .and_then(|q| q.iter().find(|p| p["view"] == view))
                .unwrap_or(v);
            let mut add = |tick: &V, reason, risk: f64, regression| {
                if risk > 0.
                    && let Some(t) = tick.as_u64()
                {
                    all.push(Moment {
                        view: view.into(),
                        tick: t.clamp(1, n - 1),
                        reason,
                        priority: risk + if regression { 1. } else { 0. },
                        source: if i == 0 { "original" } else { "candidate" },
                        regression,
                    });
                }
            };
            for (j, reason) in ["fresh", "redraw", "tail"].into_iter().enumerate() {
                let risk = v["peak_risks"][j].as_f64().unwrap_or_default();
                let prior = base["peak_risks"][j].as_f64().unwrap_or_default();
                add(&v["peak_ticks"][j], reason, risk, risk > prior + 1e-6);
            }
            if v["edge"]["watch"] == true {
                let clearance = v["edge"]["margin_px"].as_f64().unwrap_or_default();
                let before = base["edge"]["margin_px"].as_f64().unwrap_or(clearance);
                add(
                    &v["edge"]["tick"],
                    "margin",
                    if clearance < 0. { 1.1 } else { 0.7 },
                    clearance + 0.01 < before,
                );
            }
        }
        if let Some(t) = r["worst"]["tick"].as_u64()
            && let Some(space) = r["worst"]["space"].as_f64()
            && space > 0.
        {
            all.push(Moment {
                view: views[0].clone(),
                tick: t.clamp(1, n - 1),
                reason: "space",
                priority: space,
                source: if i == 0 { "original" } else { "candidate" },
                regression: false,
            });
        }
    }
    all
}
pub(super) fn rank(
    out: &mut V,
    d: &V,
    id: &str,
    views: &[String],
    limit: usize,
    group: bool,
) -> Result<()> {
    let n = out["duration"].as_u64().context("缺少复测时长")?;
    let mut all = peaks(
        out["diagnostics"].as_array().context("缺少复测诊断")?,
        views,
        n,
    );
    for row in out["local_risks"].as_array().into_iter().flatten() {
        let reason = match row["window"].as_str() {
            Some("tail") => "local_tail",
            Some("redraw") => "local_redraw",
            _ => "local_fresh",
        };
        all.push(Moment {
            view: row["view"].as_str().unwrap().into(),
            tick: row["tick"].as_u64().unwrap().clamp(1, n - 1),
            source: "candidate",
            reason,
            regression: true,
            priority: 1. + row["increase"].as_f64().unwrap(),
        });
    }
    if let Some(rows) = out["measured"]["rows"].as_array() {
        let margin = out["diagnostics"][0]["margin"].as_f64().unwrap_or(24.);
        for m in rows {
            let tail = m["trail_gain"].as_f64().unwrap_or(0.);
            let risk = m["overlap"].as_f64().unwrap_or(0.);
            let edge = m["clearance"].as_f64().unwrap_or(0.);
            let (reason, weight) = if edge < margin {
                ("observed_margin", 1. + (margin - edge) / margin)
            } else if tail > 0.02 {
                ("observed_tail", tail + risk)
            } else {
                ("observed_overlap", risk)
            };
            if weight > 0. {
                all.push(Moment {
                    view: m["view"].as_str().unwrap().into(),
                    tick: m["tick"].as_u64().unwrap(),
                    priority: 0.9 + weight,
                    reason,
                    source: "measured_baseline",
                    regression: false,
                });
            }
        }
    }
    if group {
        let score = formation::get(d, id)?;
        for g in &score.clips {
            for (t, reason) in [(g.start, "enter"), (g.end, "exit")]
                .into_iter()
                .chain(g.keys.iter().skip(1).map(|k| (g.start + k.tick, "key")))
            {
                all.push(Moment {
                    view: views[0].clone(),
                    tick: u64::from(t).clamp(1, n - 1),
                    reason,
                    priority: 0.24,
                    source: "candidate",
                    regression: false,
                });
            }
        }
        out["formation"] = json!(score);
    }
    if all.is_empty() {
        all.push(Moment {
            view: views[0].clone(),
            tick: n / 2,
            reason: "reference",
            priority: 0.,
            source: "original",
            regression: false,
        })
    }
    all.sort_by(|a, b| {
        b.priority
            .total_cmp(&a.priority)
            .then(a.tick.cmp(&b.tick))
            .then(a.view.cmp(&b.view))
    });
    let mut chosen = BTreeSet::new();
    let mut covered = BTreeSet::new();
    let mut report = vec![];
    // First let each requested camera with evidence compete once, then
    // spread measurements through time, filling adjacent gaps only last.
    for pass in 0..3 {
        for q in &all {
            if chosen.len() >= limit {
                break;
            }
            if pass == 0 && covered.contains(&q.view) {
                continue;
            }
            if pass == 1 && chosen.iter().any(|t| q.tick.abs_diff(*t) < 3) {
                continue;
            }
            if !chosen.insert(q.tick) {
                continue;
            }
            covered.insert(&q.view);
            report.push(json!({"view":q.view,"tick":q.tick,"reason":q.reason,"source":q.source,
            "regression":q.regression,"priority":q.priority,"from":q.tick.saturating_sub(3).max(1),"to":(q.tick+3).min(n-1)}));
        }
    }
    out["ranked"] = json!(report);
    out["ticks"] = json!(chosen);
    out["budget"] = json!(limit);
    Ok(())
}

// The ledger is supplied by the caller. Verify its relationship to the
// saved input and recompute all ratios from counts. Hash strings identify
// the images for review, the client does not send PNG bytes to the MCP tool.
pub(super) fn measurements(ledger: &V, before: &Source, plan: &V, views: &[String]) -> Result<V> {
    let id = before.id.as_str();
    let raw = ledger["sourceSha256"][id]
        .as_str()
        .context("缺少实拍真源摘要")?;
    ensure!(
        raw == before.stamp.raw
            && (raw == before.stamp.resolved
                || ledger["resolvedSha256"][id] == before.stamp.resolved),
        "实拍真源或依赖与保存版本不一致"
    );
    let method = &ledger["method"];
    ensure!(
        ledger["component"] == plan["component"]
            && ledger["minecraft"] == "1.21.8"
            && method["size"] == json!([1280, 720])
            && method["windows"] == json!([1, 3, 12])
            && method["fov"] == 77
            && method["radiusPx"] == 6
            && method["rgbThreshold"] == 32,
        "复测组件、画幅或测量口径不同"
    );
    let mode = if plan["renderer"] == "complementary" {
        "shader"
    } else {
        "vanilla"
    };
    let n = plan["duration"].as_u64().context("时长无效")?;
    let digest = |x: &V| {
        x.as_str()
            .is_some_and(|s| s.len() == 64 && s.as_bytes().iter().all(u8::is_ascii_hexdigit))
    };
    let mut data = vec![];
    let mut seen = BTreeSet::new();
    let mut covered = BTreeSet::new();
    let source = ledger["rows"].as_array().context("缺少多视角实拍数据")?;
    let extra = ledger
        .get("targeted")
        .map(|v| v.as_array().context("定向数据无效"))
        .transpose()?;
    for item in source.iter().chain(extra.into_iter().flatten()) {
        if item["id"] != id || item["mode"] != mode {
            continue;
        }
        let view = item["view"].as_str().context("实拍机位无效")?;
        if !views.iter().any(|v| v == view) {
            continue;
        }
        let t = item["tick"].as_u64().context("实拍时间无效")?;
        ensure!(
            (1..n).contains(&t)
                && seen.insert((view, t))
                && seen.len() <= 2400
                && digest(&item["image"])
                && digest(&item["blank"])
                && item["image"] != item["blank"],
            "重复或无效的实拍样本"
        );
        let ratio = |k: &str| -> Result<f64> {
            let row = &item["windows"][k];
            let lit = row["visible"].as_u64().context("缺少可见像素")?;
            let both = row["ambiguous"].as_u64().context("缺少混叠像素")?;
            ensure!(
                (1..=1280 * 720).contains(&lit) && both <= lit,
                "像素计数无效"
            );
            let value = both as f64 / lit as f64;
            ensure!(
                row["ratio"]
                    .as_f64()
                    .is_some_and(|v| (v - value).abs() <= 1e-6),
                "像素计数和实测比例不一致"
            );
            Ok(value)
        };
        let mut clearance = 720;
        for (k, bound) in [
            ("top", 720),
            ("bottom", 720),
            ("left", 1280),
            ("right", 1280),
        ] {
            let px = item["margin"][k].as_u64().context("缺少画框余量")?;
            ensure!(px < bound, "留白数值超过画幅");
            clearance = clearance.min(px)
        }
        let (a, b, c) = (ratio("1")?, ratio("3")?, ratio("12")?);
        data.push(json!({"view":view,"tick":t,"image":item["image"],"blank":item["blank"],"clearance":clearance,
            "fresh":a,"redraw":b,"history":c,"trail_gain":c-b,"overlap":a.max(b).max(c)}));
        covered.insert(view);
    }
    ensure!(
        covered.len() == views.len(),
        "原作实拍缺少所选机位或渲染环境"
    );
    Ok(
        json!({"rows":data,"mode":mode,"source_sha256":raw,"ledger_sha256":revision(&serde_json::to_vec(ledger)?),"evidence":"supplied_pixel_counts"}),
    )
}

// Comparing the two peak values misses a new collision when a different
// moment was already worse. Keep the largest same-tick loss per window.
pub(super) fn local_risks(before: &V, after: &V, views: &[String]) -> Result<Vec<V>> {
    let mut results = vec![];
    let a = before["frames"].as_array().context("缺少原作采样")?;
    let b = after["frames"].as_array().context("缺少候选采样")?;
    for (i, view) in before["view_order"]
        .as_array()
        .context("缺少机位")?
        .iter()
        .enumerate()
    {
        if !views.iter().any(|name| view == name) {
            continue;
        }
        for (j, window) in ["fresh", "redraw", "tail"].iter().enumerate() {
            let mut best = 0.01;
            let mut row = None;
            for (x, y) in a.iter().zip(b) {
                let from = x["windows"][i][j].as_f64().context("原作采样不全")?;
                let to = y["windows"][i][j].as_f64().context("候选采样不全")?;
                if to - from > best {
                    best = to - from;
                    row = Some(
                        json!({"view":view,"window":window,"tick":x["tick"],"before":from,"after":to,"increase":best}),
                    );
                }
            }
            if let Some(r) = row {
                results.push(r)
            }
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_lower_peak_can_hide_a_worse_transition() {
        let frames = |x: f64, y: f64| {
            json!({"view_order":["side"],"frames":[
            {"tick":12,"windows":[[0.,0.,x]]},{"tick":45,"windows":[[0.,0.,y]]}]})
        };
        let r = local_risks(&frames(0.8, 0.1), &frames(0.5, 0.4), &["side".into()]).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["tick"], 45);
        assert_eq!(r[0]["window"], "tail");
    }
}
