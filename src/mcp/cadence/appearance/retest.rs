//! Describe a full-history A/B/A exact-frame measurement. An MCP call only
//! creates a plan. Launching is an explicit operation of the local bridge.
use super::*;
use crate::mcp::cadence::{Source, check_current, revision};
use mcfx::quality::Band;

mod holdouts;
mod spread;
const VIEWS: [&str; 4] = ["front", "side", "detail", "top"];
pub(super) fn definition_for(token: &V) -> V {
    definition(
        "appearance_retest",
        "Plan a targeted A / grade / A exact replay of a previewed, single-step colour proposal. Use a saved source or a Studio draft, up to 4 views and 12 ticks. Long works default to four cameras, protection pins, known losses, exposure, weak edges and a holdout. compact uses one lens. Reports a content-bound plan only. The optional Observer bridge requires separate approval per renderer.",
        json!({"proposal":token,
            "renderer":{"type":"string","enum":["vanilla","complementary"]},
            "views":{"type":"array","items":{"type":"string","enum":VIEWS},"minItems":1,"maxItems":4,"uniqueItems":true},
            "ticks":{"type":"array","items":{"type":"integer","minimum":1,"maximum":599},"minItems":1,"maxItems":12,"uniqueItems":true},
            "strategy":{"type":"string","enum":["spread","compact"],"description":"Omit ticks to use the planner. spread is default from 40 ticks or for protected works."},
            "holdout_ticks":{"type":"array","items":{"type":"integer","minimum":1,"maximum":599},"minItems":1,"maxItems":6,"uniqueItems":true,"description":"Reserve whole ticks across all cameras before fitting. With explicit ticks use a subset of those ticks."},
            "holdout_views":{"type":"array","items":{"type":"string","enum":VIEWS},"minItems":1,"maxItems":3,"uniqueItems":true,"description":"Reserve entire cameras at every tick. At least one training camera must remain."},
            "max_ticks":{"type":"integer","minimum":3,"maximum":12,"description":"Budget of spread time points per camera. Default 10."},
            "include_inputs":{"type":"boolean","description":"Include the exact resolved inputs for the local capture bridge."}}),
        &["proposal"],
        false,
    )
}
// Match the mask history in autumn80_tones.MEMORY. Tiny improvements in
// a quiet tail must not win by looking like the largest risk increase.
const MEMORY: usize = 40;
fn target(review: &V, changes: &[f64], args: &V) -> Result<(Vec<String>, Vec<u32>, &'static str)> {
    let duration = changes.len() as u32;
    let support = |t: u32| {
        let end = t as usize + 1;
        changes[end.saturating_sub(MEMORY)..end]
            .iter()
            .any(|&v| v > 0.)
    };
    let mut reason = "explicit";
    let suggestions = review["time_review"]["retest"].as_array();
    let first = suggestions.and_then(|r| r.first());
    let views: Vec<String> = if let Some(v) = args.get("views") {
        serde_json::from_value(v.clone())?
    } else {
        vec![
            first
                .and_then(|x| x["view"].as_str())
                .unwrap_or("detail")
                .into(),
        ]
    };
    ensure!(
        !views.is_empty()
            && views.len() <= 4
            && views.iter().all(|v| VIEWS.contains(&v.as_str()))
            && views.iter().collect::<BTreeSet<_>>().len() == views.len(),
        "choose 1–4 distinct Observer cameras"
    );
    let mut ticks: Vec<u32> = if let Some(v) = args.get("ticks") {
        serde_json::from_value(v.clone())?
    } else {
        let mut work = BTreeSet::new();
        for row in suggestions
            .into_iter()
            .flatten()
            .filter(|x| views.iter().any(|v| x["view"] == *v))
        {
            if let Some(t) = row["tick"].as_u64().filter(|&t| t < u64::from(duration))
                && support(t as u32)
                && (row["veto"] == true
                    || [
                        "peak_change",
                        "risk_change",
                        "weak_change",
                        "glare_change",
                        "jump_change",
                    ]
                    .iter()
                    .any(|k| row[*k].as_f64().is_some_and(|v| v > 0.0001))
                    || row["contrast_change"].as_f64().is_some_and(|v| v < -0.0001))
            {
                work.insert(t as u32);
            }
        }
        reason = if work.is_empty() {
            // Prefer the largest actual edit over a mostly empty end frame.
            // This is a targeting heuristic, not an estimate of real luminance.
            let mut peak = (0., 0);
            for t in 0..changes.len() {
                let weight = changes[..=t]
                    .iter()
                    .rev()
                    .take(10)
                    .enumerate()
                    .map(|(age, x)| *x * (10 - age) as f64)
                    .sum::<f64>();
                if weight > peak.0 {
                    peak = (weight, t as u32);
                }
            }
            ensure!(peak.0 > 0., "no changed dust");
            work.insert(peak.1);
            "strongest_change"
        } else {
            "local_risk"
        };
        work.into_iter()
            .flat_map(|t| [t.saturating_sub(2), t, t + 2])
            .map(|t| t.clamp(1, duration - 1))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    };
    ticks.sort_unstable();
    ensure!(
        (1..=12).contains(&ticks.len())
            && ticks.iter().all(|&t| t > 0 && t < duration)
            && ticks.windows(2).all(|x| x[0] < x[1]),
        "choose 1–12 distinct ticks after 0 within the work"
    );
    ensure!(
        ticks.iter().copied().any(support),
        "selected ticks do not overlap a changed emission or its recent history"
    );
    Ok((views, ticks, reason))
}
impl Trials {
    pub(super) fn grade_plan(&self, p: &Project, args: &V) -> Result<V> {
        let trial = self.get(&args["proposal"])?;
        let summary = &trial.summary;
        ensure!(
            args["proposal"]
                .as_str()
                .is_some_and(|s| s.starts_with("appearance-"))
                && trial.previewed
                && trial.parent.is_none()
                && summary["mode"] == "color"
                && summary["within_budget"] == true
                && summary["lock_preserved"] == true,
            "preview a single locked colour trial within budget first"
        );
        let after = &trial.source;
        let before = if let Some(stamp) = &trial.origin {
            check_current(p, &after.id, stamp)?
        } else if let Some(draft) = &after.studio {
            Source::studio(serde_json::from_value(serde_json::to_value(&**draft)?)?)?
        } else {
            anyhow::bail!("retest requires a saved work or Studio draft")
        };
        let renderer = args
            .get("renderer")
            .and_then(V::as_str)
            .unwrap_or("vanilla");
        ensure!(
            matches!(renderer, "vanilla" | "complementary"),
            "unsupported renderer"
        );
        let texts = [
            String::from_utf8(before.resolve(p)?)?,
            String::from_utf8(after.resolve(p)?)?,
        ];
        let doc: V = serde_json::from_str(&texts[0])?;
        let duration = u32::try_from(
            doc["timeline"]["duration_ticks"]
                .as_u64()
                .context("missing duration")?,
        )?;
        ensure!(
            doc["minecraft_version"] == "1.21.8"
                && doc["timeline"]["loop"] != true
                && (2..=600).contains(&duration)
                && before.policy == after.policy
                && !before.policy.active(),
            "use a non-looping 1.21.8 reference bake of 2–600 ticks in report-only mode"
        );
        let mut a = Effect::parse(texts[0].as_bytes())?;
        let mut b = Effect::parse(texts[1].as_bytes())?;
        a.set_output(&before.policy, Band::Near)?;
        b.set_output(&after.policy, Band::Near)?;
        let delta = a.sampling_delta(&b)?;
        ensure!(
            delta.identical
                && delta.resized == 0
                && delta.output_recolored > 0
                && delta.compared <= 100_000,
            "exact retests require at most 100000 unchanged dust positions and sizes, with a visible colour change"
        );
        let mut packets = Vec::new();
        let mut changed = vec![];
        for t in 0..duration {
            let (x, y) = (a.frame(t)?, b.frame(t)?);
            ensure!(
                x.len() == y.len()
                    && x.len() <= 512
                    && x.iter().all(|p| p.dust.kind == mcfx::particle::Kind::Dust),
                "exact retest accepts up to 512 dust sites per tick"
            );
            packets.push(x.len());
            changed.push(
                x.iter()
                    .zip(&y)
                    .filter(|(v, w)| mcfx::pack::appearance_change(v, w).1)
                    .flat_map(|(v, w)| v.dust.color.into_iter().zip(w.dust.color))
                    .map(|(u, v)| (u - v).abs())
                    .sum::<f64>(),
            );
        }
        let default_spread = duration >= 40 || !a.light_watches().is_empty();
        let strategy = args
            .get("strategy")
            .map(|v| v.as_str().context("invalid strategy"))
            .transpose()?
            .unwrap_or(if default_spread { "spread" } else { "compact" });
        ensure!(
            matches!(strategy, "compact" | "spread"),
            "unsupported retest strategy"
        );
        let spread = strategy == "spread" && args.get("ticks").is_none();
        ensure!(
            spread || args.get("max_ticks").is_none(),
            "max_ticks needs automatic spread"
        );
        let mut sampled = args.clone();
        if spread && args.get("views").is_none() {
            sampled["views"] = json!(VIEWS);
        }
        let (views, mut ticks, mut reason) = target(summary, &changed, &sampled)?;
        let sampling;
        if spread {
            sampling = spread::select(
                summary,
                &changed,
                args,
                &revision(texts[0].as_bytes()),
                &views,
            )?;
            ticks = sampling["points"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["tick"].as_u64().unwrap() as u32)
                .collect();
            reason = "spread";
        } else {
            sampling = holdouts::manual(summary, args, &views, &ticks, &changed)?;
        }
        let hashes = texts
            .iter()
            .map(|s| revision(s.as_bytes()))
            .collect::<Vec<_>>();
        let mut plan = json!({"evidence":"grade_retest_plan","format":"mcfx-grade-plan-v1","id":after.id,
            "revision":trial.origin.as_ref().map(|s|&s.resolved),"root":trial.root,"compiler":env!("CARGO_PKG_VERSION"),
            "selection":reason,"renderer":renderer,"views":views,"ticks":ticks,"passes":3*views.len(),"tail":80,"duration":duration,
            "order":["A","B","A"],"aim":3.15,"lighting":"studio","deployment":"reload",
            "policy":before.policy,"input_sha256":hashes,"emitters":trial.emitters,"near":summary["near"],
            "packets":packets,"sampling":delta,"scope":"local","recommended":V::Null,
            "note":"Full history, fixed changed pixels only. Original repeat spread is descriptive. A local still cannot approve or replace the source."});
        if summary["scope"] == "light"
            && summary["guard"].is_string()
            && summary["delta"].is_object()
        {
            plan["adjustment"] = json!({"style":summary["style"],"delta":summary["delta"],"background":summary["background"],
            "guard":summary["guard"],"span":summary["guard_settings"]["span"],"tolerance":summary["guard_settings"]["tolerance"],
            "round":summary["repair"]["round"].as_u64().unwrap_or(1),"protected":summary["repair"]["ticks"]});
        }
        if let Some(strategy) = summary.get("strategy") {
            plan["grading_strategy"] = strategy.clone();
        }
        if !sampling.is_null() {
            plan["inspection"] = sampling;
        }
        plan["plan_sha256"] = json!(revision(&serde_json::to_vec(&plan)?));
        if args["include_inputs"] == true {
            plan["texts"] = json!(texts);
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_tail_and_unrelated_frames_do_not_win_target_selection() -> Result<()> {
        let mut changes = vec![0.; 150];
        changes[1] = 0.004;
        changes[67] = 1.4;
        let mut info =
            json!({"time_review":{"retest":[{"tick":86,"view":"side","peak_change":0.0000001}]}});
        let empty = json!({});
        assert_eq!(
            target(&info, &changes, &empty)?,
            (vec!["side".into()], vec![65, 67, 69], "strongest_change")
        );
        info["time_review"]["retest"][0]["veto"] = true.into();
        assert_eq!(target(&info, &changes, &empty)?.1, [84, 86, 88]);
        assert!(target(&info, &changes, &json!({"ticks":[106]})).is_ok());
        assert!(target(&info, &changes, &json!({"ticks":[107]})).is_err());
        info["time_review"]["retest"][0]["tick"] = 135.into();
        assert_eq!(target(&info, &changes, &empty)?.2, "strongest_change");
        Ok(())
    }
}
