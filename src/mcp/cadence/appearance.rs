//! Compare the actually exported near band. Do not allow an appearance
//! proposal to edit geometry, timing or the original emitter output.
use super::{Candidate, Input, LAYERS, Project, Trials, V, VARIANTS, definition, metrics};
use anyhow::{Context, Result, ensure};
use mcfx::effect::{
    Effect,
    cadence::screen::{Fidelity, refine_cameras},
    stroke::refine::{RefineEdit, edit_refine},
};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeSet;

pub(super) fn definitions(common: &V, write: bool) -> Vec<V> {
    let mut input = json!({});
    for k in [
        "id", "document", "draft", "proposal", "revision", "emitters",
    ] {
        input[k] = common[k].clone();
    }
    let token = &common["proposal"];
    let rev = &common["revision"];
    let mut out = vec![definition(
        "appearance_read",
        "Inspect stroke finishes, projected grain diameter, visible gaps and lifetime bounds on a saved id, Studio draft, inline document or parent proposal. Omit emitters to use the Studio selection or all visible strokes (up to 16). No edits.",
        input.clone(),
        &[],
        false,
    )];
    input["limits"] = common["limits"].clone();
    input["variants"] = json!({"type":"array","minItems":1,"maxItems":VARIANTS,
        "items":{"type":"object","additionalProperties":false,"required":["name","edits"],
            "properties":{"name":{"type":"string","minLength":1,"maxLength":64},
            "edits":{"type":"array","minItems":1,"maxItems":128,
              "items":{"type":"object","required":["op"],
              "properties":{"op":{"enum":["base","lock","scale","key","delete_key","paint","sweep","erase","clear_marks","reset"]}},
              "description":"Use {op:lock,locked:true}, {op:scale,factor:0.95}, {op:base,look}, {op:key,tick,look,smooth}, {op:delete_key,tick}, {op:paint,dab:{arc,radius,hardness,look}}, {op:sweep,sweep:{start,end,from,to,radius,look}} or null to clear, {op:erase,arc,radius}, {op:clear_marks} or {op:reset}. Look contains optional size (0.1-4), gain (0-4), tint (RGB 0-1), mix and fade (0-1)."}}}}});
    out.push(definition("appearance_compare",
        "Compare up to 6 independent alternatives on the same strokes. Omit variants for automatic locked grain trials. Reports exact sampling deltas and five projected views. limits.upper caps the whole-cycle 90% upper lifetime prediction. A recommendation is an offline estimate and never writes.",
        input,&[],false));
    out.push(definition("appearance_preview",
        "Review one appearance proposal, exact edited fields and optional emitted tick. Return studio_patch for a copied draft. No writes.",
        json!({"proposal":token,"tick":{"type":"integer","minimum":0},"include_document":{"type":"boolean"}}),&["proposal"],false));
    if write {
        out.push(definition("appearance_apply","Save an eligible saved-source proposal after preview and explicit user approval. No build.",
            json!({"proposal":token,"revision":rev,"approve":{"type":"boolean","const":true}}),&["proposal","revision","approve"],true));
        out.push(definition(
            "appearance_undo",
            "Restore exact pre-edit source bytes if the project has not changed.",
            json!({"undo":token,"revision":rev}),
            &["undo", "revision"],
            true,
        ));
    }
    out
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Variant {
    name: String,
    edits: Vec<RefineEdit>,
}
fn score(rows: &[Fidelity]) -> (f64, f64) {
    let mut peak = 0.0f64;
    let mut sum = 0.;
    let mut n = 0;
    for r in rows.iter().filter(|r| r.exposures > 0) {
        sum += r.mean_gap;
        n += 1;
        peak = peak.max(r.longest_px);
    }
    (sum / n.max(1) as f64, peak)
}
// Keep the source as a real option. A small edit can be the best candidate
// yet still create more holes than a source that already fits the envelope.
fn cost(gap: f64, longest: f64, upper: Option<u64>) -> f64 {
    gap + longest * 0.01 + upper.unwrap_or(0) as f64 * 1e-10
}

impl Trials {
    pub(in crate::mcp) fn appearance(&mut self, p: &Project, name: &str, args: &V) -> Result<V> {
        if name == "appearance_preview" {
            ensure!(
                args["proposal"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("appearance-")),
                "expected appearance proposal"
            );
            return self.preview(p, args);
        }
        let Input {
            base,
            origin,
            limits,
            root,
            ..
        } = self.input(p, args)?;
        let doc: V = serde_json::from_slice(&base.bytes)?;
        let layers = doc["emitters"].as_array().context("missing emitters")?;
        let selected = base.studio.as_ref().and_then(|s| s.selection.as_ref());
        let ids: Vec<String> = if let Some(v) = args.get("emitters") {
            serde_json::from_value(v.clone())?
        } else if let Some(sel) = selected {
            vec![sel.emitter.clone()]
        } else {
            layers
                .iter()
                .filter(|e| e["source"]["kind"] == "ink_stroke" && e["enabled"] != false)
                .filter_map(|e| e["id"].as_str().map(str::to_owned))
                .collect()
        };
        ensure!(
            (1..=LAYERS).contains(&ids.len())
                && ids.iter().collect::<BTreeSet<_>>().len() == ids.len(),
            "choose 1 to {LAYERS} distinct stroke layers"
        );
        let mut original = Effect::parse(&base.resolve(p)?)?;
        let (baseline, _) = metrics::report(&mut original, &base, &ids, None, None)?;
        let cameras = refine_cameras();
        let views = original.refine_views(&ids, &cameras)?;
        let visible = views.iter().any(|v| v.exposures > 0);
        let (gap, longest) = score(&views);
        let cap = original
            .cadence_report()
            .map(|r| r.alive_limit)
            .filter(|v| *v > 0 && *v != u64::MAX);
        let mut limits = limits.tighten(metrics::Limits::motion(&baseline));
        limits.upper = limits
            .upper
            .into_iter()
            .chain(cap)
            .min()
            .or(baseline["lifetime"]["upper"].as_u64());
        let revision = origin.as_ref().map(|s| &s.resolved);
        let source_ok = limits.check(&baseline).is_empty();
        let source_cost = cost(gap, longest, baseline["lifetime"]["upper"].as_u64());
        let rows=layers.iter().filter(|e|ids.iter().any(|id|e["id"]==*id))
            .map(|e|json!({"id":e["id"],"refine":e["refine"],"source_scale":e["output"]["config"]["scale"]})).collect::<Vec<_>>();
        let mut out = json!({"id":base.id,"revision":revision,"layers":rows,"baseline":baseline,
            "views":views,"limits":limits,"gap":gap,"longest_px":longest,"visible":visible,
            "baseline_within_budget":source_ok,"evidence":"offline_estimate",
            "projection":"1280x720; near export tier, per-layer contours, before client culling or shaders"});
        if name == "appearance_read" {
            return Ok(out);
        }
        let automatic = args.get("variants").is_none();
        let variants: Vec<Variant> = if let Some(v) = args.get("variants") {
            serde_json::from_value(v.clone())?
        } else {
            [0.85, 0.9, 0.95, 1.05, 1.12]
                .into_iter()
                .map(|factor| Variant {
                    name: format!("size-{factor}"),
                    edits: vec![
                        RefineEdit::Lock { locked: true },
                        RefineEdit::Scale { factor },
                    ],
                })
                .collect()
        };
        let mut names = BTreeSet::new();
        ensure!(
            (1..=VARIANTS).contains(&variants.len())
                && variants.iter().all(|v| !v.name.trim().is_empty()
                    && v.name.chars().count() <= 64
                    && names.insert(&v.name)),
            "supply 1-6 unique named variants"
        );
        let mut trials = Vec::new();
        let mut best = None::<(f64, String)>;
        let mut affected = ids.clone();
        if let Some(parent) = args.get("proposal") {
            for layer in &self.get(parent)?.touched {
                if !affected.contains(layer) {
                    affected.push(layer.clone());
                }
            }
        }
        ensure!(affected.len() <= LAYERS, "too many layers in this chain");
        let conditions =
            super::revision(&serde_json::to_vec(&(&ids, &cameras, &base.stamp.policy))?);
        for v in variants {
            let trial = (|| -> Result<_> {
                let edited = edit_refine(&doc, &ids, &v.edits)?;
                ensure!(edited != doc, "unchanged");
                let src = base.changed(p, &edited)?;
                let mut candidate = Effect::parse(&src.resolve(p)?)?;
                let (measure, _) = metrics::report(&mut candidate, &src, &ids, None, None)?;
                let sampling = original.sampling_delta(&candidate)?;
                let views = candidate.refine_views(&ids, &cameras)?;
                let (loss, px) = score(&views);
                let mut blocked = limits.check(&measure);
                let locked = edited["emitters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|e| ids.iter().any(|id| e["id"] == *id))
                    .all(|e| e["refine"]["locked"] != false);
                // Reset and enabling a different sampling basis can change
                // scheduling. Never recommend one as a preserved lock.
                let preserved = locked && sampling.identical;
                let budget = blocked.is_empty();
                let suitable =
                    budget && preserved && visible && views.iter().any(|r| r.exposures > 0);
                if origin.is_none() {
                    blocked.push("inline_document");
                }
                let eligible = blocked.is_empty();
                let summary = json!({"name":v.name,"blocked":blocked,"conditions":conditions,
                    "input_sha256":src.stamp.resolved,"evidence":"offline_estimate","affected":affected,
                    "peak":measure["source"]["peak_sites"],"commands":measure["source"]["particle_commands"],
                    "lifetime":measure["lifetime"],"near":measure["near"],"warning":measure["warning"],
                    "views":views,"gap":loss,"longest_px":px,"gap_change":loss-gap,
                    "longest_change_px":px-longest,"sampling":sampling,"lock_preserved":preserved,
                    "within_budget":budget,"eligible":eligible});
                let token = self.token("appearance", &src);
                let mut response = summary.clone();
                response["proposal"] = json!(token);
                if suitable {
                    // A one-pixel local break is worth one percentage point
                    // of mean coverage. Use the smaller upper bound on ties.
                    let cost = cost(loss, px, measure["lifetime"]["upper"].as_u64());
                    if best.as_ref().is_none_or(|(b, _)| cost < *b) {
                        best = Some((cost, token.clone()))
                    }
                }
                self.proposals.push_back((
                    token,
                    Candidate {
                        source: src,
                        origin: origin.clone(),
                        limits,
                        emitters: ids.clone(),
                        touched: affected.clone(),
                        eligible,
                        summary,
                        parent: args["proposal"].as_str().map(str::to_owned),
                        feedback: None,
                        root: root.clone(),
                        requires_preview: true,
                        previewed: false,
                    },
                ));
                while self.proposals.len() > 12 {
                    self.proposals.pop_front();
                }
                Ok(response)
            })();
            trials.push(trial.unwrap_or_else(
                |e| json!({"name":v.name,"eligible":false,"error":format!("{e:#}")}),
            ));
        }
        out["automatic"] = json!(automatic);
        out["trials"] = json!(trials);
        out["guidance"] = json!(match best.as_ref() {
            None => "no_visible_locked_candidate_within_budget",
            Some(_) if !source_ok => "review_budget_recovery",
            Some((cost, _)) if *cost < source_cost => "review_visual_gain",
            Some(_) => "keep_original",
        });
        out["recommended"] = json!(best.map(|(_, t)| t));
        out["criterion"] = json!(
            "recommended ranks visible, locked, within-budget alternatives by mean_gap + longest_px/100. Ties prefer a lower upper bound. Check guidance before replacing the original."
        );
        Ok(out)
    }
}
