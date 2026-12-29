//! Bind a visual trial to the candidate sources. The observer adapter obtains
//! exact resolved source bytes only on request. No builds or project writes.
use super::{BTreeSet, Input, Project, Selection, Trials, V, metrics, summary};
use crate::mcp::revision;
use anyhow::{Context, Result, ensure};
use mcfx::{
    effect::{Effect, cadence::screen::Balance, stroke::Stroke},
    quality::{Band, totals},
};
use serde_json::json;

fn ticks(args: &V, name: &str, limit: usize) -> Result<Vec<u32>> {
    let mut values: Vec<u32> = serde_json::from_value(args[name].clone())?;
    values.sort_unstable();
    ensure!(
        (1..=limit).contains(&values.len()) && values.windows(2).all(|x| x[0] != x[1]),
        "expected 1–{limit} distinct {name} ticks"
    );
    Ok(values)
}

fn reference(s: &Selection<'_>, fx: &Effect, times: &BTreeSet<u32>) -> Result<V> {
    let mut result = json!({});
    for row in &s.layers {
        let id = row["id"].as_str().context("missing stroke id")?;
        ensure!(
            row["source"]["kind"] == "ink_stroke" && row["cadence"]["screen"].is_object(),
            "{id} needs a stroke with active screen settings"
        );
        let stroke: Stroke = serde_json::from_value(row["source"]["settings"].clone())?;
        let w = &stroke.write;
        let schedule = &row["schedule"];
        let start = schedule["start_tick"].as_u64().unwrap_or_default();
        let end = schedule["end_tick"]
            .as_u64()
            .unwrap_or(u64::from(s.duration));
        for &t in times {
            ensure!(
                (start..end).contains(&u64::from(t))
                    && w.progress(t) >= 1.
                    && (w.hold + w.fade == 0 || t < w.start + w.duration + w.hold + w.fade),
                "select fully written active strokes ({id}, tick {t})"
            );
            // A linked instance's source points can differ from its master's
            // resolved geometry. Use material anchors before emission thinning.
            let mut points = if stroke.bind.is_some() {
                (0..256)
                    .map(|i| {
                        fx.stroke_anchor(id, t, f64::from(i) / 255.)
                            .context("linked stroke unavailable")
                    })
                    .collect::<Result<Vec<_>>>()?
            } else {
                let map = fx
                    .layer_map(id, t)
                    .context("stroke transform unavailable")?;
                stroke
                    .centerline_at(t, 256)
                    .into_iter()
                    .map(|p| map.point(p))
                    .collect()
            };
            for p in &mut points {
                *p = p.map(|x| (x * 10000.).round() / 10000.);
            }
            ensure!(points.len() == 256, "incomplete reference curve");
            result[t.to_string()][id] = json!(points);
        }
    }
    Ok(result)
}

impl Trials {
    pub(super) fn plan(
        &mut self,
        p: &Project,
        args: &V,
        input: &Input,
        s: &Selection<'_>,
    ) -> Result<V> {
        let cameras = ["front", "side", "detail", "top"];
        let mut views = cameras.to_vec();
        if let Some(selection) = args.get("views") {
            let selected = selection.as_array().context("expected an array of views")?;
            views.retain(|v| selected.iter().any(|name| name == v));
            ensure!(
                !views.is_empty() && views.len() == selected.len(),
                "expected distinct front, side, detail, top views"
            );
        }
        let slow = ticks(args, "slow", 30)?;
        let fast = ticks(args, "fast", 30)?;
        let critical = ticks(args, "critical", 8)?;
        let times: BTreeSet<_> = slow.iter().chain(&fast).copied().collect();
        ensure!(
            s.ids.len() <= 4
                && times.len() <= 31
                && times.len() == slow.len() + fast.len()
                && times.iter().all(|t| (2..s.duration).contains(t))
                && critical.iter().all(|t| times.contains(t)),
            "expect 1–4 layers, at most 31 disjoint slow/fast ticks after tick 1 and a critical subset"
        );
        let base = &input.base;
        let doc: V = serde_json::from_slice(&base.resolve(p)?)?;
        ensure!(
            s.duration <= 600 && doc["timeline"]["loop"] != true,
            "expected non-looping effect up to 600 ticks"
        );
        let initial = metrics::measure(p, base, &s.ids, None)?;
        let baseline = summary(&doc, &s.ids, &initial, "A", &[])?;
        ensure!(baseline["gap"].is_number(), "inactive screen analysis");
        let keys = if let Some(value) = args.get("proposals") {
            let [a, b]: [String; 2] = serde_json::from_value(value.clone())?;
            [a, b]
        } else {
            let mut request = args.clone();
            request["emitters"] = json!(s.ids);
            let modes = s
                .layers
                .iter()
                .map(|row| Ok(Selection::settings(row)?.balance))
                .collect::<Result<Vec<_>>>()?;
            request["variants"] = V::Array(
                [(Balance::Even, "匀锋"), (Balance::Joint, "行笔"), (Balance::Off, "关闭分段")]
                    .into_iter()
                    .filter(|(balance, _)| modes.iter().any(|m| m != balance))
                    .take(2)
                    .map(|(balance, name)| json!({"name":name,"settings":{"screen":{"balance":balance}}}))
                    .collect()
            );
            let result = self.compare(p, &request)?;
            let proposal = |i: usize| {
                let row = &result["variants"][i];
                row["proposal"]
                    .as_str()
                    .map(str::to_owned)
                    .with_context(|| format!("trial failed: {}", row["error"]))
            };
            [proposal(0)?, proposal(1)?]
        };
        let mut sources = vec![base];
        for key in &keys {
            let trial = self.get(&json!(key))?;
            let row = &trial.summary;
            ensure!(
                trial.root == input.root
                    && trial.parent.is_none()
                    && trial.emitters == s.ids
                    && (trial.eligible || row["blocked"] == json!(["inline_document"]))
                    && row["conditions"] == baseline["conditions"]
                    && row["gap"].is_number(),
                "use two comparable, distinct, within-budget proposals from this source"
            );
            sources.push(&trial.source);
        }
        let mut max_loss_px = 12_f64;
        for row in &s.layers {
            max_loss_px = max_loss_px.min(Selection::settings(row)?.max_loss_px);
        }
        let mut items = Vec::new();
        let mut packets = Vec::new();
        let mut texts = Vec::new();
        let mut hashes = BTreeSet::new();
        let mut lines = V::Null;
        for (key, src) in ["A", "B", "C"].iter().zip(sources) {
            ensure!(
                hashes.insert(src.stamp.resolved.as_str()),
                "duplicate input"
            );
            let raw = src.resolve(p)?;
            let mut fx = Effect::parse(&raw)?;
            if *key == "A" {
                lines = reference(s, &fx, &times)?;
            }
            fx.set_output(&src.policy, Band::Near)?;
            let profile = fx.load_profile().context("near profile unavailable")?;
            let stats = totals(profile);
            ensure!(
                profile.iter().take(2).all(|t| t.commands == 0),
                "leave ticks 0–1 empty for a matched background"
            );
            let mut near = json!({});
            for (field, cap) in [
                ("particle_commands", 100_000),
                ("peak_sites", 512),
                ("requested_particles", 150_000),
                ("peak_requested", 768),
            ] {
                let n = stats[field].as_u64().context("missing load metric")?;
                ensure!(
                    n > 0 && n <= cap && Some(n) <= initial["near"][field].as_u64(),
                    "Observer safety cap or source budget exceeded: {field}"
                );
                near[field] = json!(n);
            }
            let counts: Vec<u64> = profile.iter().map(|row| row.commands).collect();
            items.push(
                json!({"id":src.id,"key":key,"input_sha256":src.stamp.resolved,"near":near,
                "packet_sha256":revision(&serde_json::to_vec(&counts)?)}),
            );
            packets.push(counts);
            texts.push(String::from_utf8(raw)?);
        }
        let mut out = json!({"evidence":"offline_plan","compiler":env!("CARGO_PKG_VERSION"),
            "id":base.id,"revision":input.origin.as_ref().map(|s| &s.resolved),"duration":s.duration,
            "policy":base.policy,"emitters":s.ids,"proposals":keys,"items":items,
            "max_loss_px":max_loss_px, "slow":slow,"fast":fast,"critical":critical,"views":views,
            "rotations":["ABC","BCA","CAB"],"passes":18 * views.len(),"reference_sha256":revision(&serde_json::to_vec(&lines)?)});
        out["plan_sha256"] = json!(revision(&serde_json::to_vec(&out)?));
        if args["include_inputs"] == true {
            out["texts"] = json!(texts);
            out["packets"] = json!(packets);
            out["lines"] = lines;
        }
        Ok(out)
    }
}
