//! Bounded search over a *single* authored clip parameter at several contacts.
//! Never rewrite its input curve, bindings or neighbouring layer overrides.
use super::*;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    clip: String,
    param: String,
    min: Option<f64>,
    max: Option<f64>,
    #[serde(default)]
    replace_overrides: bool,
}

pub(super) fn schema() -> V {
    json!({"type":"object","additionalProperties":false,"required":["clip","param"],
           "description":"With sequence, jointly search one exposed clip parameter. Never alters bindings or locked contacts. Existing overrides are protected unless replace_overrides=true.",
           "properties":{"clip":{"type":"string"},"param":{"type":"string"},
                         "min":{"type":"number"},"max":{"type":"number"},
                         "replace_overrides":{"type":"boolean","default":false}}})
}

type Settings = BTreeMap<String, f64>;

struct Point {
    key: String,
    input: f64,
    target: f64,
    deficit: f64,
}

/// Evaluate both polarities; an artist may have mapped a strong input to less
/// light or a thinner outline. Preserve the joint gesture across linked layers.
fn variations(points: &[Point], low: f64, high: f64) -> Vec<(&'static str, Settings)> {
    let mut rows: Vec<(&str, Settings)> = Vec::new();
    for (label, amount, lift) in [
        ("match", 0.35, 0.),
        ("inverse", -0.35, 0.),
        ("lift", 0., 0.08),
        ("soften", 0., -0.08),
        ("wide", 0.7, 0.),
        ("reverse", -0.7, 0.),
    ] {
        let mut settings = Settings::new();
        for p in points {
            let step = (p.deficit * amount + lift * p.target) * (high - low);
            let value = (p.input + step).clamp(low, high);
            if (value - p.input).abs() > 1e-9 {
                settings.insert(p.key.clone(), value);
            }
        }
        if !settings.is_empty() && !rows.iter().any(|(_, values)| values == &settings) {
            rows.push((label, settings));
        }
    }
    rows
}

fn evaluate(
    doc: &V,
    req: &rhythm::Request,
    search: &Search,
    values: &Settings,
) -> Result<rhythm::Report> {
    let ops = values
        .iter()
        .map(|(key, value)| edit::Edit::SetParameter {
            id: search.clip.clone(),
            param: search.param.clone(),
            key: Some(key.clone()),
            value: Some(*value),
        })
        .collect();
    let candidate = edit::apply(doc, ops)?;
    rhythm::compare(doc, &candidate, req)
}

pub(super) fn optimize(before: &V, args: &V, req: &rhythm::Request) -> Result<(V, Option<V>)> {
    let search: Search = serde_json::from_value(args["parameter"].clone())?;
    let plan = ride::inspect(before)?;
    let clip = plan
        .clips
        .iter()
        .find(|c| c.id == search.clip && c.events.contains(&req.event))
        .context("请选择包含观察响应的片段")?;
    let param = clip
        .params
        .iter()
        .find(|p| p.id == search.param)
        .context("片段中没有指定的参数")?;
    ensure!(
        param.exposed
            && param
                .bindings
                .iter()
                .any(|b| b.event.as_ref().is_none_or(|e| e == &req.event)),
        "请选择已公开且驱动观察响应的参数"
    );
    let low = search.min.unwrap_or(param.min);
    let high = search.max.unwrap_or(param.max);
    ensure!(
        param.min <= low && low < high && high <= param.max,
        "搜索范围须在参数上下限以内"
    );
    // The same report computes the target weights for built-in and custom
    // rhythms. The reference never competes against a previous trial.
    let mut chosen = rhythm::compare(before, before, req)?;
    let base = chosen
        .candidates
        .iter()
        .find(|t| t.name == "original")
        .context("缺少原稿评分")?;
    let base_error = base.error;
    let mut best_score = base.score;
    let maximum = chosen.weights.iter().copied().fold(0., f64::max);
    let mut protected = BTreeMap::new();
    let mut points = Vec::new();
    let mut inputs = Settings::new();
    for (i, w) in chosen.windows.iter().enumerate() {
        let instance = plan
            .instances
            .iter()
            .find(|x| x.key == w.key && x.event == req.event && x.active)
            .context("触点身份已变化")?;
        let current = *instance
            .motion
            .values
            .get(&param.id)
            .context("找不到触点的参数读数")?;
        inputs.insert(w.key.clone(), current);
        if plan
            .instances
            .iter()
            .any(|x| x.key == w.key && x.locked && clip.events.contains(&x.event))
        {
            protected.insert(w.key.clone(), "locked");
        } else if !search.replace_overrides && param.overrides.contains_key(&w.key) {
            protected.insert(w.key.clone(), "override");
        } else {
            let target = chosen.weights[i] / maximum;
            points.push(Point {
                key: w.key.clone(),
                input: current,
                target,
                deficit: target - base.strengths[i],
            });
        }
    }
    let mut rounds = Vec::new();
    let mut winner = "original";
    let mut best = Settings::new();
    chosen.candidates.retain(|t| t.name == "original");
    for (name, values) in variations(&points, low, high) {
        match evaluate(before, req, &search, &values) {
            Ok(report) => {
                let c = report
                    .candidates
                    .iter()
                    .find(|c| c.name == "parameter")
                    .context("缺少参数评分")?;
                let mut blocked = c.blocked.clone();
                if c.error > base_error + 1e-6 && !blocked.iter().any(|k| k == "rhythm") {
                    blocked.push("rhythm".to_owned());
                }
                let admissible = report.selected == "parameter" && c.eligible && blocked.is_empty();
                rounds.push(json!({
                    "name":name, "values":values, "score":c.score, "error":c.error,
                    "strengths":c.strengths, "overlap":c.overlap, "budget":c.budget,
                    "eligible":admissible, "blocked":blocked
                }));
                if admissible && c.score > best_score + 1e-6 {
                    best_score = c.score;
                    winner = name;
                    best = values;
                    chosen = report;
                }
            }
            Err(e) => rounds.push(json!({
                "name":name, "values":values, "eligible":false,
                "blocked":["incompatible"], "error_message":e.to_string()
            })),
        }
    }
    let mut visual = serde_json::to_value(&chosen)?;
    visual["chosen"] = json!(chosen.selected);
    visual["sequence"] = args["sequence"].clone();
    visual["parameter"] = json!({"clip":clip.id,"param":param.id,"min":low,"max":high,"inputs":inputs,
        "protected":protected,"trials":rounds,"winner":winner,"overrides":best,
        "replace_overrides":search.replace_overrides});
    Ok((visual, (winner != "original").then_some(chosen.document)))
}
