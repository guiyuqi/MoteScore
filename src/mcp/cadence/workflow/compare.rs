//! Never turn a lower score from a shorter interval, a different camera or a
//! disabled layer into a recommendation. Budget and receipt status stay visible.
use super::super::{Candidate, check_current, revision};
use super::{BTreeSet, Project, Selection, Trials, V, VARIANTS};
use anyhow::{Context, Result, ensure};
use mcfx::effect::cadence::screen::Action;
use serde_json::json;

pub(in crate::mcp::cadence) fn summary(
    doc: &V,
    ids: &[String],
    report: &V,
    name: &str,
    blocked: &[&str],
) -> Result<V> {
    let mut layers = Vec::new();
    let mut conditions = Vec::new();
    let mut gap = 0.;
    let mut ticks = 0;
    let mut worst = 0.0_f64;
    let mut measured = true;
    for (id, row) in ids.iter().zip(
        report["layers"]
            .as_array()
            .context("expected layer metrics")?,
    ) {
        let layer = doc["emitters"]
            .as_array()
            .context("expected emitters")?
            .iter()
            .find(|r| r["id"] == *id)
            .context("missing layer")?;
        let r = &row["screen"];
        let cadence = &layer["cadence"];
        let settings = Selection::settings(layer)?;
        let n = r["active_ticks"].as_u64().unwrap_or_default();
        conditions.push(json!([
            id,
            cadence["start"],
            cadence["end"],
            cadence["forecast"],
            settings.cameras,
            settings.radius_px,
            settings.spacing_px,
            settings.gap_px,
            settings.min_px,
            settings
                .rules
                .iter()
                .filter(|r| matches!(r.action, Action::Blank | Action::Essential))
                .collect::<Vec<_>>(),
            r["activity_sha256"]
        ]));
        layers.push(json!({"id":id,"mode":row["mode"],"note":row["note"],"screen":r,"empty":row["empty_after"]}));
        if n > 0
            && let (Some(g), Some(px)) = (r["gap"].as_f64(), r["longest_px"].as_f64())
        {
            ticks += n;
            gap += g * n as f64;
            worst = worst.max(px);
        } else {
            measured = false;
        }
    }
    let src = &report["source"];
    Ok(
        json!({"name":name,"input_sha256":report["input_sha256"],"evidence":"offline_estimate",
        "conditions":revision(&serde_json::to_vec(&conditions)?),
        "blocked":blocked,"warning":report["warning"],
        "peak":src["peak_sites"],"commands":src["particle_commands"],
        "expected_alive":src["peak_expected_demand"],"stress":report["lifetime"]["stress"],
        "near_commands":report["near"]["particle_commands"],"layers":layers,
        "gap":measured.then(||gap/ticks as f64),"longest_px":measured.then_some(worst)}),
    )
}

fn row(token: &str, t: &Candidate) -> V {
    json!({"proposal":token,"id":t.source.id,"parent":t.parent,"summary":t.summary,"limits":t.limits,
        "eligible_at_trial":t.eligible,"requires_preview":t.requires_preview,"previewed":t.previewed,
        "observer":t.feedback})
}

impl Trials {
    pub(super) fn recent(&self, args: &V) -> Result<V> {
        let root = args
            .get("proposal")
            .map(|key| self.get(key))
            .transpose()?
            .map(|t| &t.root);
        let records: Vec<_> = self
            .proposals
            .iter()
            .rev()
            .filter(|(_, t)| root.is_none_or(|k| k == &t.root))
            .map(|(token, t)| row(token, t))
            .collect();
        Ok(json!({"trials":records,"scope":"session","capacity":12,"revalidate":true}))
    }

    pub(super) fn compare_proposals(&self, p: &Project, args: &V) -> Result<V> {
        let tokens: Vec<String> = serde_json::from_value(args["proposals"].clone())?;
        ensure!(
            (2..=VARIANTS).contains(&tokens.len())
                && tokens.iter().collect::<BTreeSet<_>>().len() == tokens.len(),
            "compare 2–6 different proposals"
        );
        let first = self.get(&json!(tokens[0]))?;
        if let Some(stamp) = &first.origin {
            check_current(p, &first.source.id, stamp)?;
        }
        let mut rows = Vec::new();
        let mut comparable = true;
        for token in tokens {
            let t = self.get(&json!(token))?;
            ensure!(
                first.root == t.root,
                "trials must share the same original source, policy and draft ticket"
            );
            t.source.resolve(p)?;
            comparable &= first.summary["conditions"] == t.summary["conditions"]
                && t.summary["gap"].is_number();
            rows.push(row(&token, t));
        }
        for r in &mut rows {
            let mut diff = json!({});
            for key in [
                "peak",
                "commands",
                "expected_alive",
                "stress",
                "near_commands",
                "gap",
                "longest_px",
            ] {
                if (comparable || !matches!(key, "gap" | "longest_px"))
                    && let (Some(x), Some(y)) =
                        (r["summary"][key].as_f64(), first.summary[key].as_f64())
                {
                    diff[key] = json!(x - y);
                }
            }
            r["delta_vs_first"] = diff;
        }
        // Matching row keys alone cannot prove identical scene, machine or renderer.
        let coverage = if rows.iter().all(|r| r["observer"].is_null()) {
            "none"
        } else if rows.iter().any(|r| r["observer"].is_null()) {
            "incomplete"
        } else if rows
            .iter()
            .all(|r| r["observer"]["run_keys"] == rows[0]["observer"]["run_keys"])
        {
            "same_row_keys"
        } else {
            "different_row_keys"
        };
        Ok(
            json!({"id":first.source.id,"screen_comparable":comparable,"observer_coverage":coverage,
            "note":if comparable{""}else{"Check layers, active intervals, camera rig, coverage parameters, critical and blank regions, and screen availability. No gap deltas."},
            "trials":rows}),
        )
    }
}
