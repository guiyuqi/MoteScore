//! Compact evidence for AI-assisted editing. The camera plan never starts a client.
use super::*;
use mcfx::effect::component::encounter;
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    id: String,
    settings: Option<encounter::Settings>,
}
pub(super) fn schema() -> V {
    json!({"type":"object","required":["id"],"additionalProperties":false,
 "description":"Component ID and optional settings. gap and limit in blocks; source and locked copies are fixed. Auto searches directions against a primary view, three secondary views and remaining dust. Rules: {kind,member,target,start,end,offset?,radius?,turns?}. Target is the source component ID or an enabled copy.",
 "properties":{"id":{"type":"string"},"settings":{"type":"object","additionalProperties":false,
 "properties":{"preference":{"enum":["legacy","balanced","outline","frame","motion","original"]},"margin":{"type":"number","minimum":0,"maximum":180},
 "mode":{"enum":["auto","space","lift","side","pace","bank","rules"]},"view":{"enum":["front","side","top","detail"]},
 "gap":{"type":"number","minimum":0,"maximum":8},"limit":{"type":"number","minimum":0,"maximum":32},
 "locked":{"type":"array","maxItems":31,"uniqueItems":true,"items":{"type":"string"}},
 "rules":{"type":"array","maxItems":32,"items":{"type":"object","additionalProperties":false,"required":["kind","member","target","start","end"],
 "properties":{"kind":{"enum":["allow","meet","distance","follow","separate","orbit"]},"member":{"type":"string"},"target":{"type":"string"},
 "start":{"type":"integer","minimum":0},"end":{"type":"integer","minimum":0},"offset":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}},
 "turns":{"type":"number","minimum":-8,"maximum":8},"radius":{"type":"number","minimum":0,"maximum":64}}}}}}}})
}
fn options(d: &V, arg: &V) -> Result<(String, encounter::Settings)> {
    let q: Query = serde_json::from_value(arg.clone())?;
    let settings = match q.settings {
        Some(s) => s,
        None => encounter::settings(d, &q.id)?,
    };
    Ok((q.id, settings))
}
pub(super) fn compact(r: &mut V, ticks: &[u32]) {
    let rows = r["frames"].take();
    r["frames"] = json!(
        ticks
            .iter()
            .filter_map(|x| rows.get(*x as usize))
            .collect::<Vec<_>>()
    );
}
pub(super) fn read(d: &V, args: &V, ticks: &[u32]) -> Result<V> {
    let (id, s) = options(d, &args["encounter"])?;
    let mut report = encounter::diagnose(d, &id, &s)?;
    compact(&mut report, ticks);
    let i = mcfx::effect::component::index(d, &id)?;
    let mut keys = json!({});
    if let Some(tracks) = d["components"][i]["encounter"]["tracks"].as_object() {
        for (copy, curve) in tracks {
            if let Some(arr) = curve.as_array() {
                keys[copy] = json!({"count":arr.len(),"keys":arr.iter().filter(|k|k["tick"].as_u64().is_some_and(|v|ticks.contains(&(v as u32)))).collect::<Vec<_>>()});
            }
        }
    }
    report["tracks"] = keys;
    report["settings"] = json!(s);
    report["id"] = json!(id);
    Ok(report)
}
pub(super) fn exclusive(args: &V) -> Result<()> {
    ensure!(
        usize::from(args.get("formation").is_some())
            + usize::from(args.get("encounter").is_some())
            + usize::from(args.get("trail").is_some() || args.get("wake").is_some())
            <= 1,
        "请分别执行分组与交会优化"
    );
    ensure!(
        [
            "modulation",
            "focus",
            "sequence",
            "variant",
            "risk",
            "stagger",
            "component",
            "parameter"
        ]
        .iter()
        .all(|key| args.get(key).is_none()),
        "交会诊断与其它优化需分别试算"
    );
    Ok(())
}
pub(super) fn optimize(d: &V, q: &V, args: &V) -> Result<(V, Option<V>)> {
    exclusive(args)?;
    let (id, s) = options(d, q)?;
    let ticks: Vec<u32> = serde_json::from_value(args.get("ticks").cloned().unwrap_or(json!([0])))?;
    ensure!(
        !ticks.is_empty()
            && ticks.len() <= 64
            && ticks
                .iter()
                .all(|t| u64::from(*t) < d["timeline"]["duration_ticks"].as_u64().unwrap_or(0)),
        "采样刻越界"
    );
    let (mut report, candidate) = encounter::plan(d, &id, &s)?;
    compact(&mut report["before"], &ticks);
    compact(&mut report["after"], &ticks);
    let changed = report["changed"] == true;
    report["component"] = json!(id);
    report["settings"] = json!(s);
    Ok((report, changed.then_some(candidate)))
}
impl Trials {
    pub(super) fn encounter_retest(
        &self,
        p: &Project,
        args: &V,
        after: &Source,
        origin: Option<&Stamp>,
    ) -> Result<V> {
        exclusive(args)?;
        let before = check_current(p, &after.id, origin.context("请保存作品后复测")?)?;
        if let Some(token) = args.get("proposal") {
            let trial = self.get(token)?;
            ensure!(
                token.as_str().is_some_and(|s| s.starts_with("ride-"))
                    && trial.previewed
                    && trial.eligible,
                "请先预览符合预算的方案"
            );
        }
        let all = ["front", "side", "detail", "top"];
        let views: Vec<String> =
            serde_json::from_value(args.get("views").cloned().unwrap_or(json!(all)))?;
        ensure!(
            !views.is_empty()
                && views.len() <= 4
                && views.iter().all(|s| all.contains(&s.as_str()))
                && views.iter().collect::<BTreeSet<_>>().len() == views.len(),
            "复测机位无效"
        );
        let renderer = args["renderer"].as_str().unwrap_or("vanilla");
        ensure!(
            matches!(renderer, "vanilla" | "complementary"),
            "未知渲染环境"
        );
        let texts = [
            String::from_utf8(before.resolve(p)?)?,
            String::from_utf8(after.resolve(p)?)?,
        ];
        let doc: V = serde_json::from_str(&texts[1])?;
        if args.get("trail").is_some() || args.get("wake").is_some() {
            return motion_events::retest(&before, &texts, &views, renderer, args);
        }
        let grouping = args.get("formation");
        let (id, s, limit) = if let Some(options) = grouping {
            formations::retest_options(&doc, options)?
        } else {
            let (id, s) = options(&doc, &args["encounter"])?;
            (id, s, 16)
        };
        let n = doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("duration")?;
        let mut evidence = vec![];
        for text in &texts {
            let d: V = serde_json::from_str(text)?;
            ensure!(
                (2..=600).contains(&n)
                    && d["timeline"]["duration_ticks"] == n
                    && d["minecraft_version"] == "1.21.8"
                    && d["timeline"]["loop"] != true,
                "复测要求同长度的非循环 1.21.8 作品，时长 2–600 刻"
            );
            evidence.push(encounter::diagnose(&d, &id, &s)?);
        }
        let regressions = formations::local_risks(&evidence[0], &evidence[1], &views)?;
        for r in &mut evidence {
            compact(r, &[]);
        }
        let mut out = json!({"format":"mcfx-encounter-plan-v1","evidence":"contour_retest_plan","id":after.id,"component":id,"revision":before.stamp.resolved,
  "compiler":env!("CARGO_PKG_VERSION"),"views":views,"renderer":renderer,"input_sha256":texts.iter().map(|s|revision(s.as_bytes())).collect::<Vec<_>>(),"passes":views.len()*3,"schedule":["original","candidate","original"],"duration":n,"diagnostics":evidence,"local_risks":regressions,"estimated":true});
        if let Some(ledger) = args.get("measurements") {
            ensure!(grouping.is_some(), "实拍数据请搭配 formation 复测");
            out["measured"] = formations::measurements(ledger, &before, &out, &views)?;
        }
        formations::rank(&mut out, &doc, &id, &views, limit, grouping.is_some())?;
        out["plan_sha256"] = json!(revision(&serde_json::to_vec(&out)?));
        if args["include_inputs"] == true {
            out["texts"] = json!(texts);
        }
        Ok(out)
    }
}
