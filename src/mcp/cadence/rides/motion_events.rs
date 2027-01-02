//! Local, reproducible pair comparisons. No game access is implied by a plan.
use super::*;
use mcfx::effect::component::{self as groups, trail, wake};
use std::collections::BTreeMap;

pub(super) fn schema() -> V {
    json!({"type":"object","additionalProperties":false,"required":["id","member","other","start","end","tick"],
        "description":"Compare one member against another, 12-tick history including 3 recent ticks. Include up to 11 ticks after the motion.",
        "properties":{
        "id":{"type":"string"},"member":{"type":"string"},"other":{"type":"string"},
        "start":{"type":"integer","minimum":0},"end":{"type":"integer","minimum":2},
        "tick":{"type":"integer","minimum":0},"view":{"enum":["front","side","detail","top"]},
        "limit":{"type":"number","minimum":0,"maximum":2},"retime":{"type":"boolean"}}})
}
fn query(v: &V) -> Result<(String, trail::Request)> {
    let mut arg = v.clone();
    let obj = arg.as_object_mut().context("局部检查需要一对成员")?;
    ensure!(
        ["start", "end", "tick", "member", "other"]
            .iter()
            .all(|k| obj.contains_key(*k)),
        "缺少局部检查成员、刻或时段"
    );
    let id = serde_json::from_value(obj.remove("id").context("缺少组件标识")?)?;
    Ok((id, serde_json::from_value(arg)?))
}
fn compact(r: &mut V) {
    // The viewport uses world coordinates, MCP only needs the attribution
    // histogram and sparse times, not the full projection cloud.
    if let Some(f) = r["focus"].as_object_mut() {
        f.remove("points");
    }
}
pub(super) fn read(d: &V, arg: &V) -> Result<V> {
    let (id, q) = query(arg)?;
    let mut r = trail::inspect(d, &id, &q)?;
    compact(&mut r);
    Ok(r)
}
pub(super) fn optimize(source: &V, resolved: &V, arg: &V) -> Result<(V, Option<V>)> {
    let (id, q) = query(arg)?;
    let (mut r, mut doc) = trail::optimize(resolved, &id, &q)?;
    // Evaluate the linked assets, but keep references and unrelated source
    // fields byte-for-byte equivalent to an ordinary manual nudge.
    if let Some(candidate) = &mut doc {
        let i = groups::index(source, &id)?;
        let j = groups::index(candidate, &id)?;
        let nudges = candidate["components"][j]["nudges"].take();
        *candidate = source.clone();
        candidate["components"][i]["nudges"] = nudges;
        trail::validate_change(source, candidate, &id)?;
    }
    for label in ["before", "after"] {
        compact(&mut r[label]);
    }
    Ok((r, doc))
}
pub(super) fn events(d: &V, fx: &Effect, id: &str, ticks: &[u32]) -> Result<V> {
    let i = groups::index(d, id)?;
    let mut out = wake::cached_report(fx, id).cloned().unwrap_or_else(
        || json!({"hits":[],"frames":[],"merged":0,"suppressed":0,"requested":0,"emitted":0}),
    );
    if let Some(frames) = out["frames"].as_array_mut() {
        frames.retain(|row| {
            row["tick"]
                .as_u64()
                .is_some_and(|t| ticks.contains(&(t as u32)))
        });
    }
    out["rules"] = d["components"][i]
        .get("wakes")
        .cloned()
        .unwrap_or(json!([]));
    out["component"] = json!(id);
    Ok(out)
}

struct Targets {
    duration: u32,
    // One photograph per tick per camera, even if several contacts coincide.
    rows: BTreeMap<u32, (f64, V)>,
}
impl Targets {
    fn add(&mut self, tick: u32, score: f64, reason: &str, view: &str, source: &str) {
        if tick >= self.duration {
            return;
        }
        if self.rows.get(&tick).is_some_and(|(s, _)| *s >= score) {
            return;
        }
        self.rows.insert(
            tick,
            (
                score,
                json!({"tick":tick,"view":view,"reason":reason,"source":source,
            "priority":score,"from":tick.saturating_sub(3),"to":(tick+3).min(self.duration-1)}),
            ),
        );
    }
    fn contacts(&mut self, event: &V, label: &str, view: &str) {
        for hit in event["hits"].as_array().into_iter().flatten() {
            let t = hit["tick"].as_u64().unwrap() as u32;
            let a = hit["start"].as_u64().unwrap() as u32;
            let b = hit["end"].as_u64().unwrap() as u32;
            if t > 0 {
                self.add(t - 1, 0.7, "approach", view, label);
            }
            self.add(t, 1.8, "contact", view, label);
            if a > t {
                self.add(a, 1.6, "start", view, label);
            }
            self.add((a + b) / 2, 1.3, "middle", view, label);
            self.add(b, 0.8, "end", view, label);
            self.add(b + 11, 0.6, "decay", view, label);
            if hit["points"] == 0 {
                self.add(a, 2.9, "unfunded", view, label);
            }
        }
    }
    fn budgets(&mut self, report: &V, label: &str, view: &str) {
        if let Some((count, tick)) = report["frames"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| {
                (
                    row["indices"].as_array().map_or(0, Vec::len),
                    row["tick"].as_u64().unwrap_or(0) as u32,
                )
            })
            .max()
            && count > 0
        {
            self.add(tick, 1.7, "peak_requests", view, label);
        }
    }
    fn projection(&mut self, r: &V, old: Option<&V>, label: &str, views: &[String]) {
        let v = r["focus"]["view"].as_str().unwrap();
        let t = r["focus"]["tick"].as_u64().unwrap() as u32;
        self.add(t, 2.7, "focus", v, label);
        for row in r["views"].as_array().into_iter().flatten() {
            let name = row["view"].as_str().unwrap();
            if !views.iter().any(|q| q == name) {
                continue;
            }
            let peak = row["peak"].as_f64().unwrap();
            if peak > 0. {
                self.add(
                    row["peak_tick"].as_u64().unwrap() as u32,
                    1.8 + peak,
                    "peak",
                    name,
                    label,
                );
            }
        }
        for x in r["focus"]["origins"]
            .as_array()
            .into_iter()
            .flatten()
            .take(8)
        {
            let t0 = x["tick"].as_u64().unwrap() as u32;
            if t0 + 2 < t {
                let share =
                    x["pixels"].as_f64().unwrap() / r["focus"]["area"].as_f64().unwrap().max(1.);
                self.add(t0, 1.5 + share, "historical_birth", v, label);
            }
        }
        if let Some(old) = old {
            for (a, b) in old["series"]
                .as_array()
                .into_iter()
                .flatten()
                .zip(r["series"].as_array().into_iter().flatten())
            {
                let loss = b["total"].as_f64().unwrap() - a["total"].as_f64().unwrap();
                if loss > 0.000001 {
                    self.add(
                        b["tick"].as_u64().unwrap() as u32,
                        2.1 + loss,
                        "local_regression",
                        v,
                        label,
                    );
                }
            }
        }
    }
    fn rank(self, limit: usize) -> (Vec<V>, BTreeSet<u32>) {
        let mut rows = self.rows.into_iter().collect::<Vec<_>>();
        rows.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        let mut chosen = BTreeSet::<u32>::new();
        let mut out = vec![];
        for gap in [3, 1] {
            for (t, (_, row)) in &rows {
                if chosen.len() == limit {
                    break;
                }
                if chosen.iter().any(|k| k.abs_diff(*t) < gap) {
                    continue;
                }
                chosen.insert(*t);
                out.push(row.clone());
            }
        }
        (out, chosen)
    }
}
pub(super) fn retest(
    before: &Source,
    texts: &[String; 2],
    views: &[String],
    renderer: &str,
    args: &V,
) -> Result<V> {
    let limit = match args.get("shot_budget") {
        Some(x) => x.as_u64().context("复测刻数须为整数")?,
        None => 16,
    };
    ensure!((1..=48).contains(&limit), "复测最多选 48 刻");
    let local = args.get("trail").map(query).transpose()?;
    let group = args
        .get("wake")
        .map(|s| s.as_str().context("运动事件需要组件标识"))
        .transpose()?;
    let id = group
        .or_else(|| local.as_ref().map(|(s, _)| s.as_str()))
        .context("请选择运动事件或局部修正")?;
    if let Some((target, q)) = &local {
        ensure!(
            id == target && views.contains(&q.view),
            "余辉焦点和复测机位、组件需一致"
        );
    }
    let mut evidence: Vec<V> = vec![];
    let mut targets = Targets {
        duration: 0,
        rows: BTreeMap::new(),
    };
    for (text, label) in texts.iter().zip(["original", "candidate"]) {
        let d: V = serde_json::from_str(text)?;
        let n = d["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少时长")?;
        ensure!(
            (2..=600).contains(&n)
                && (targets.duration == 0 || targets.duration == n as u32)
                && d["minecraft_version"] == "1.21.8"
                && d["timeline"]["loop"] != true,
            "复测要求相同时长的非循环 1.21.8 作品（2–600刻）"
        );
        targets.duration = n as u32;
        let mut r = json!({});
        if group.is_some() {
            let fx = Effect::parse(text.as_bytes())?;
            let report = events(&d, &fx, id, &[])?;
            targets.contacts(&report, label, &views[0]);
            if let Some(full) = wake::cached_report(&fx, id) {
                targets.budgets(full, label, &views[0]);
            }
            r["wake"] = report;
        }
        if let Some((_, q)) = &local {
            let mut report = trail::inspect(&d, id, q)?;
            compact(&mut report);
            targets.projection(&report, evidence.first().map(|v| &v["trail"]), label, views);
            r["trail"] = report;
        }
        evidence.push(r);
    }
    let n = targets.duration;
    let (ranked, ticks) = targets.rank(limit as usize);
    ensure!(
        !ticks.is_empty(),
        "两个版本均未触发，请核对成员、时间和交互面"
    );
    let mut plan = json!({"format":"mcfx-motion-plan-v1","compiler":env!("CARGO_PKG_VERSION"),"estimated":true,
        "revision":before.stamp.resolved,"id":before.id,"component":id,"duration":n,"views":views,"renderer":renderer,
        "input_sha256":texts.iter().map(|s|revision(s.as_bytes())).collect::<Vec<_>>(),
        "passes":views.len()*3,"schedule":["original","candidate","original"],"diagnostics":evidence,
        "ticks":ticks,"ranked":ranked,"budget":limit});
    plan["plan_sha256"] = json!(revision(&serde_json::to_vec(&plan)?));
    if let Some(receipt) = args.get("measurements") {
        plan["measured"] = review(&plan, receipt, views, &ticks)?;
    }
    if args["include_inputs"] == true {
        plan["texts"] = json!(texts);
    }
    Ok(plan)
}
fn review(plan: &V, receipt: &V, views: &[String], ticks: &BTreeSet<u32>) -> Result<V> {
    ensure!(
        receipt["format"] == "mcfx-motion-observations-v1"
            && receipt["plan_sha256"] == plan["plan_sha256"]
            && receipt["renderer"] == plan["renderer"]
            && receipt["input_sha256"] == plan["input_sha256"],
        "实拍回执与计划、渲染器或版本不符"
    );
    let rows = receipt["rows"].as_array().context("缺少实测行")?;
    ensure!(
        rows.len() == views.len() * ticks.len(),
        "缺少实拍时刻或机位"
    );
    let mut seen = BTreeSet::new();
    let mut evaluated = vec![];
    let mut worse = 0;
    let mut review_count = 0;
    for row in rows {
        let t: u32 = serde_json::from_value(row["tick"].clone())?;
        let view = row["view"].as_str().context("缺少实拍机位")?;
        ensure!(
            ticks.contains(&t) && views.iter().any(|v| v == view) && seen.insert((view, t)),
            "复测时刻或机位无效、重复"
        );
        let shots = row["shots"].as_array().context("缺少实拍对照")?;
        ensure!(shots.len() == 3, "需要原稿、候选、原稿三轮实拍");
        let mut rates = [None; 3];
        let mut areas = [0; 3];
        let mut overlaps = [0; 3];
        for (j, s) in shots.iter().enumerate() {
            let count = s["visible"].as_u64().context("缺少可见面积")?;
            let overlap = s["ambiguous"].as_u64().context("缺少混叠面积")?;
            ensure!(
                s["source"] == plan["schedule"][j]
                    && count <= 1280 * 720
                    && overlap <= count
                    && s["image"]
                        .as_str()
                        .is_some_and(|h| h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit())),
                "三轮实拍顺序、图像摘要或像素数不符"
            );
            areas[j] = count;
            overlaps[j] = overlap;
            if count > 0 {
                rates[j] = Some(overlap as f64 / count as f64);
            }
        }
        // An empty approach or decay still is a valid observation. Missing
        // pixels aren't evidence of zero overlap or of an improvement.
        let (status, increased, delta) = match rates {
            [Some(a), Some(b), Some(c)] => {
                let worse_rate = b > a.max(c);
                let more_pixels = overlaps[1] > overlaps[0].max(overlaps[2]);
                // A brighter halo can grow the visible denominator faster
                // than the overlap. Keep such a shot for visual review.
                let status = if !worse_rate && more_pixels {
                    "more_overlap_pixels"
                } else {
                    "comparable"
                };
                (status, worse_rate, Some(b - (a + c) * 0.5))
            }
            [Some(_), None, Some(_)] => ("candidate_missing", true, None),
            _ => ("no_comparison", false, None),
        };
        worse += usize::from(increased);
        let needs_review = increased || status != "comparable";
        review_count += usize::from(needs_review);
        evaluated.push(
            json!({"view":view,"tick":t,"rates":rates,"regression":increased,
            "visible":areas,"ambiguous":overlaps,"needs_review":needs_review,"status":status,"delta":delta}),
        );
    }
    Ok(
        json!({"method":"supplied_counts","rows":evaluated,"regressions":worse,"review_count":review_count}),
    )
}
