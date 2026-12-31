//! Compare the actually exported near band. Do not allow an appearance
//! proposal to edit geometry, timing or the original emitter output.
mod adaptive;
mod feedback;
mod guard;
mod retest;
use super::{Candidate, Input, LAYERS, Project, Trials, V, VARIANTS, definition, metrics};
use anyhow::{Context, Result, ensure};
use mcfx::color::{Backdrop, oklab};
use mcfx::effect::cadence::screen::adaptive::{Objectives, Strategy};
use mcfx::effect::stroke::palette::{GradePatch, Tone};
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
    input["background"] = json!({"type":"string","enum":["ink","paper","grove"],"default":"ink","description":"Reference surroundings. Keep the same for all trials."});
    input["library"] = json!({"type":"string","pattern":"^[a-z0-9_]{1,48}$","description":"Optionally inspect a published look, its revision and all linked work snapshots."});
    let token = &common["proposal"];
    let rev = &common["revision"];
    let mut out = vec![definition(
        "appearance_read",
        "Inspect stroke finishes, projected grain diameter, visible gaps and lifetime bounds on a saved id, Studio draft, inline document or parent proposal. Omit emitters to use the Studio selection or all visible strokes (up to 16). No edits.",
        input.clone(),
        &[],
        false,
    )];
    input.as_object_mut().unwrap().remove("library");
    input["strategy"] = json!({"type":"string","enum":Strategy::ALL,"description":"Colour only. Opt into Pareto screening of safe edits against the original. vanilla prioritizes the default renderer, balanced also considers matched Complementary losses, contour protects weak edges, atmosphere protects smooth lighting, conservative minimizes changes. Missing measurements stay unknown."});
    input["guard"] = json!({"type":"string","enum":["vanilla","balanced","subject","soft"],"description":"Colour only. Compare time windows in five views. balanced also checks a contrasting matte. No simulated shader measurements. Keep source on a tie or local regression."});
    input["span"] = json!({"type":"integer","minimum":5,"maximum":160,"description":"Ticks per guard window. Default 40."});
    input["tolerance"] = json!({"type":"number","minimum":0,"maximum":0.04,"description":"Maximum local cost/contrast loss. Default 0.01, 0 for strict mode."});
    input["mode"] = json!({"type":"string","enum":["grain","color"],"default":"grain","description":"color uses six adaptive OKLab grades or explicit colour-only variants and enforces identical sample slots, times, positions and sizes."});
    input["scope"] = json!({"type":"string","enum":["local","shared","master","light"],"default":"local","description":"Automatic mode=color only for shared/master/light. Omit emitters to rate every linked stroke (all must be visible and locked, up to 16). Shared requires a style ID, light requires a spatial layer ID in style and tests the full allowed target list, master adjusts the whole stroke work."});
    input["style"] = json!({"type":"string","pattern":"^[a-z0-9_]{1,48}$","description":"Required for scope=shared or light. Uses a local look or light ID, never changes the published library."});
    input["intent"] = json!({"type":"string","enum":["contrast","warm","cool","muted"],"description":"For automatic color trials only. Preserves each local gradient, mask, flow, swatch and tone key."});
    input["repair"] = json!({"type":"object","additionalProperties":false,
        "description":"A fresh protected light trial on the original: attenuate a previous delta near failed ticks. Offline input, not evidence. For verified receipts use observer_iterate.",
        "required":["ticks","delta","round"],"properties":{"ticks":{"type":"array","minItems":1,"maxItems":12,"uniqueItems":true,"items":{"type":"integer","minimum":1,"maximum":599}},
        "delta":{"type":"object"},"round":{"type":"integer","minimum":2,"maximum":4}}});
    input["limits"] = common["limits"].clone();
    input["variants"] = json!({"type":"array","minItems":1,"maxItems":VARIANTS,
        "items":{"type":"object","additionalProperties":false,"required":["name","edits"],
            "properties":{"name":{"type":"string","minLength":1,"maxLength":64},
            "edits":{"type":"array","minItems":1,"maxItems":128,
              "items":{"type":"object","required":["op"],
              "properties":{"op":{"enum":["base","lock","scale","key","delete_key","paint","sweep","erase","clear_marks","reset","grade","balance","track"]}},
              "description":"Use {op:lock,locked:true}, {op:scale,factor:0.95}, {op:base,look}, {op:key,tick,look,smooth}, {op:delete_key,tick}, {op:paint,dab:{arc,radius,hardness,look}}, {op:sweep,sweep:{start,end,from,to,radius,look}} or null to clear, {op:erase,arc,radius}, {op:clear_marks} or {op:reset}. Colour-only: {op:balance,delta:{hue,lightness,warmth,saturation,mix}} offsets all local keys (saturation and mix multiply), {op:grade,grade:{tone,keys,space,stops}} replaces a local grade, {op:track,track:{style,rank,delay,amount,mask,grade}} replaces a local colour track. Look contains optional size (0.1-4), gain (0-4), tint (RGB 0-1), mix and fade (0-1)."}}}}});
    out.push(definition("appearance_compare",
        "Compare up to 6 independent alternatives on the same strokes. Omit variants for locked grain trials, or choose mode=color for adaptive colour grading against the selected background. Reports exact sampling deltas and five projected views. limits.upper caps the whole-cycle 90% upper lifetime prediction. Per-view changes in view_review can reveal higher-cost cameras. observer_reference is present only for a matching measured trial. A recommendation is an offline estimate and never writes.",
        input,&[],false));
    out.push(definition("appearance_preview",
        "Review one appearance proposal, exact edited fields and optional emitted tick. Return studio_patch for a copied draft. No writes.",
        json!({"proposal":token,"tick":{"type":"integer","minimum":0},"include_document":{"type":"boolean"}}),&["proposal"],false));
    out.push(retest::definition_for(token));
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

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Repair {
    ticks: Vec<u32>,
    delta: Tone,
    round: u32,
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
fn cost(views: &[Fidelity], gap: f64, longest: f64) -> f64 {
    let mut extra = 0.;
    let mut n = 0;
    for row in views.iter().filter(|r| r.exposures > 0) {
        let v = &row.readability;
        extra +=
            0.30 * (1. - v.available) + 0.12 * v.weak_fraction + 0.10 * v.glare + 0.10 * v.flicker;
        n += 1;
    }
    gap + longest * 0.01 + extra / n.max(1) as f64
}

// Choose the direction against the measured scene lightness. Keep a small
// counter-direction probe since overlap can favour the opposite polarity.
fn grades(views: &[Fidelity], bg: Backdrop, intent: &str) -> Result<Vec<Variant>> {
    let mut sum = 0.;
    let mut weight = 0.;
    for v in views.iter().filter(|v| v.exposures > 0) {
        let n = f64::from(v.readability.frames);
        sum += v.readability.lightness * n;
        weight += n;
    }
    let l = sum / f64::max(1., weight);
    let background = oklab(bg.rgb())[0];
    let dir = if (l - background).abs() < 0.12 {
        if background < 0.5 { 1. } else { -1. }
    } else {
        (l - background).signum()
    };
    let d = (0.29 - (l - background).abs() * 0.40).clamp(0.09, 0.24) * dir;
    let (warm, sat) = match intent {
        "contrast" => (0., 1.),
        "warm" => (0.46, 1.07),
        "cool" => (-0.46, 1.03),
        "muted" => (0., 0.62),
        _ => anyhow::bail!("unknown colour intent"),
    };
    Ok([
        ("subtle", 0.32, 0., 1.),
        ("separate", 0.72, 0., 1.),
        ("bold", 1., 0., 1.),
        ("chroma", 0.45, 0.09, 1.2),
        ("soft", 0.53, -0.09, 0.8),
        ("counter", -0.53, 0., 1.),
    ]
    .into_iter()
    .map(|(name, k, w, s)| {
        let delta = Tone {
            lightness: d * k,
            warmth: warm + w,
            saturation: sat * s,
            ..Default::default()
        };
        Variant {
            name: format!("{intent}-{name}"),
            edits: vec![
                RefineEdit::Lock { locked: true },
                RefineEdit::Balance { delta },
            ],
        }
    })
    .collect())
}

impl Trials {
    pub(in crate::mcp) fn appearance(&mut self, p: &Project, name: &str, args: &V) -> Result<V> {
        if name == "appearance_retest" {
            return self.grade_plan(p, args);
        }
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
        let scope = args
            .get("scope")
            .map(|v| v.as_str().context("expected grading scope"))
            .transpose()?
            .unwrap_or("local");
        let style = args
            .get("style")
            .map(|v| v.as_str().context("expected look ID"))
            .transpose()?;
        ensure!(
            matches!(scope, "local" | "shared" | "master" | "light")
                && style.is_some() == matches!(scope, "shared" | "light"),
            "choose scope=local, shared/light (with style) or master"
        );
        let ids: Vec<String> = if scope != "local" {
            ensure!(
                name == "appearance_compare"
                    && args["mode"] == "color"
                    && args.get("variants").is_none()
                    && args.get("emitters").is_none(),
                "shared/master/light grading needs automatic mode=color and no emitters or variants"
            );
            if scope == "light" {
                GradePatch::light_layers(&doc, style.unwrap())?
            } else {
                GradePatch::layers(&doc, style)?
            }
        } else if let Some(v) = args.get("emitters") {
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
        let background: Backdrop = args
            .get("background")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default();
        let views = original.appearance_views(&ids, &cameras, background)?;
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
        let source_cost = cost(&views, gap, longest);
        let rows=layers.iter().filter(|e|ids.iter().any(|id|e["id"]==*id))
            .map(|e|json!({"id":e["id"],"refine":e["refine"],"source_scale":e["output"]["config"]["scale"]})).collect::<Vec<_>>();
        let mut out = json!({"id":base.id,"revision":revision,"layers":rows,"baseline":baseline,
            "views":views,"limits":limits,"gap":gap,"longest_px":longest,"visible":visible,
            "baseline_within_budget":source_ok,"evidence":"offline_estimate",
            "background":background,"cost":source_cost,
            "projection":"1280x720; near export tier, separate stroke geometry and estimated all-dust depth/contrast on a 4 px grid. No terrain, lighting or shaders."});
        if name == "appearance_read" {
            out["color_score"] = doc["color_score"].clone();
            out["library_ids"] = json!(p.looks);
            if let Some(id) = args.get("library") {
                let (item, _) = p.read_look(id.as_str().context("expected look id")?)?;
                out["library"] =
                    json!({"look":item,"revision":item.revision()?,"uses":p.look_users(&item)?});
            }
            return Ok(out);
        }
        let automatic = args.get("variants").is_none();
        let color = match args.get("mode") {
            None => false,
            Some(v) if v == "grain" => false,
            Some(v) if v == "color" => true,
            _ => anyhow::bail!("expected mode grain or color"),
        };
        ensure!(
            args.get("intent").is_none() || color && automatic,
            "intent is for automatic color trials"
        );
        let intent = args
            .get("intent")
            .map(|v| v.as_str().context("expected colour intent"))
            .transpose()?
            .unwrap_or("contrast");
        let mode = if color { "color" } else { "grain" };
        out["mode"] = json!(mode);
        out["scope"] = json!(scope);
        out["style"] = json!(style);
        if automatic && color {
            out["intent"] = json!(intent);
        }
        let mut request = args.clone();
        let strategy = adaptive::configure(&mut request, color)?;
        if let Some(s) = strategy {
            out["strategy"] = json!(s);
        }
        let repair: Option<Repair> = args
            .get("repair")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?;
        let variants: Vec<Variant> = if let Some(r) = &repair {
            ensure!(
                scope == "light"
                    && automatic
                    && color
                    && request.get("guard").is_some()
                    && (2..=4).contains(&r.round)
                    && (1..=12).contains(&r.ticks.len())
                    && r.ticks.windows(2).all(|w| w[0] < w[1])
                    && r.ticks.iter().all(|&t| t > 0
                        && t < 600
                        && u64::from(t) < doc["timeline"]["duration_ticks"].as_u64().unwrap_or(0)),
                "repair requires an automatic guarded light grade, ascending valid ticks and round 2–4"
            );
            r.delta.validate()?;
            ["shield", "partial", "gentle"]
                .into_iter()
                .map(|name| Variant {
                    name: name.into(),
                    edits: vec![RefineEdit::Balance { delta: r.delta }],
                })
                .collect()
        } else if let Some(v) = args.get("variants") {
            serde_json::from_value(v.clone())?
        } else {
            if color {
                grades(&views, background, intent)?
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
            }
        };
        // A marked work must not silently fall back to whole-picture averages.
        if color && !original.light_watches().is_empty() && request.get("guard").is_none() {
            request["guard"] = json!("balanced");
        }
        let args = &request;
        let guard = guard::Guard::new(args, &original, &ids, background)?;
        let original_objectives = guard.as_ref().and_then(guard::Guard::objectives);
        let rank_baseline = if let Some(s) = strategy {
            original_objectives.map_or(100., |v| s.cost(v))
        } else {
            guard.as_ref().map_or(source_cost, guard::Guard::baseline)
        };
        if let Some(g) = &guard {
            out["guard"] = args["guard"].clone();
            out["guard_settings"] = g.settings();
        }
        let mut names = BTreeSet::new();
        ensure!(
            (1..=VARIANTS).contains(&variants.len())
                && variants.iter().all(|v| !v.name.trim().is_empty()
                    && v.name.chars().count() <= 64
                    && names.insert(&v.name)),
            "supply 1-6 unique named variants"
        );
        let mut trials = Vec::new();
        let mut ranked = Vec::new();
        let mut options = Vec::new();
        let baseline_views = &views;
        let mut affected = ids.clone();
        if let Some(parent) = args.get("proposal") {
            for layer in &self.get(parent)?.touched {
                if !affected.contains(layer) {
                    affected.push(layer.clone());
                }
            }
        }
        ensure!(affected.len() <= LAYERS, "too many layers in this chain");
        let conditions = super::revision(&serde_json::to_vec(&(
            &ids,
            &cameras,
            &base.stamp.policy,
            background,
            mode,
            scope,
            style,
            intent,
            &out["guard"],
            &out["guard_settings"],
        ))?);
        for v in variants {
            let trial = (|| -> Result<_> {
                if color {
                    ensure!(
                        v.edits.iter().all(|e| matches!(
                            e,
                            RefineEdit::Grade { .. }
                                | RefineEdit::Balance { .. }
                                | RefineEdit::Track { .. }
                                | RefineEdit::Lock { locked: true }
                        )),
                        "colour trials accept only local grades, balances, tracks or locking"
                    );
                }
                let balance = v.edits.iter().find_map(|e| {
                    if let RefineEdit::Balance { delta } = e {
                        Some(delta)
                    } else {
                        None
                    }
                });
                let edited = if let Some(r) = &repair {
                    let floor = match v.name.as_str() {
                        "shield" => 0.,
                        "partial" => 0.18,
                        _ => 0.42,
                    };
                    GradePatch::guard_light(
                        &doc,
                        style.unwrap(),
                        r.delta,
                        &r.ticks,
                        floor,
                        10 + (r.round - 2) * 7,
                    )?
                } else if scope == "local" {
                    edit_refine(&doc, &ids, &v.edits)?
                } else if scope == "light" {
                    GradePatch::balance_light(
                        &doc,
                        style.unwrap(),
                        *balance.context("missing automatic grade")?,
                    )?
                } else {
                    GradePatch::balanced(&doc, style, *balance.context("missing automatic grade")?)?
                };
                ensure!(edited != doc, "unchanged");
                let src = base.changed(p, &edited)?;
                let mut candidate = Effect::parse(&src.resolve(p)?)?;
                let (measure, _) = metrics::report(&mut candidate, &src, &ids, None, None)?;
                let sampling = original.sampling_delta(&candidate)?;
                if color {
                    ensure!(
                        sampling.identical && sampling.resized == 0,
                        "colour trial changes physical samples or grain size"
                    );
                }
                let views = candidate.appearance_views(&ids, &cameras, background)?;
                let (loss, px) = score(&views);
                let score = cost(&views, loss, px);
                let review = guard
                    .as_ref()
                    .map(|g| g.review(&candidate, &ids))
                    .transpose()?;
                let mut objectives = review.as_ref().and_then(|r| r.objectives);
                let rank_cost = if let Some(s) = strategy {
                    if let Some(obj) = &mut objectives {
                        obj.restraint = original.grade_distance(&candidate)?;
                        s.cost(*obj)
                    } else {
                        100.
                    }
                } else {
                    review.as_ref().map_or(score, |x| x.cost)
                };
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
                let changed_color = !color || sampling.output_recolored > 0;
                if let Some(x) = &review {
                    if !x.safe {
                        blocked.push("local_regression_or_missing");
                    }
                    if !changed_color || !preserved {
                        blocked.push("unchanged_or_unlocked");
                    }
                }
                if strategy.is_some() && (objectives.is_none() || original_objectives.is_none()) {
                    blocked.push("projection_unsupported");
                }
                let mut suitable = budget
                    && blocked.is_empty()
                    && changed_color
                    && preserved
                    && visible
                    && views
                        .iter()
                        .any(|r| r.exposures > 0 && r.readability.frames > 0);
                if origin.is_none() {
                    blocked.push("inline_document");
                }
                let eligible = blocked.is_empty();
                let mut summary = json!({"name":v.name,"mode":mode,"scope":scope,"style":style,"delta":balance,"cost_change":score-source_cost,"blocked":blocked,"conditions":conditions,
                    "input_sha256":src.stamp.resolved,"evidence":"offline_estimate","affected":affected,
                    "peak":measure["source"]["peak_sites"],"commands":measure["source"]["particle_commands"],
                    "lifetime":measure["lifetime"],"near":measure["near"],"warning":measure["warning"],
                    "views":views,"background":background,"cost":score,"gap":loss,"longest_px":px,"gap_change":loss-gap,
                    "longest_change_px":px-longest,"sampling":sampling,"lock_preserved":preserved,
                    "within_budget":budget,"rankable":suitable,"eligible":eligible});
                if let Some(r) = &repair {
                    summary["repair"] = json!(r);
                }
                if let Some(review) = review {
                    summary["time_review"] = review.details;
                    summary["guard_settings"] = out["guard_settings"].clone();
                    summary["guard"] = args["guard"].clone();
                    summary["rank_cost"] = json!(rank_cost);
                    summary["rank_change"] = json!(rank_cost - rank_baseline);
                }
                if color {
                    summary["view_review"] = feedback::changes(baseline_views, &views);
                    if automatic
                        && matches!(scope, "shared" | "light")
                        && args.get("id").is_some()
                        && base.stamp.policy.is_none()
                        && base.stamp.raw == base.stamp.resolved
                        && let Some(proof) =
                            feedback::reference(&base.stamp.raw, &doc, &edited, &out, &summary)
                    {
                        summary["observer_reference"] = proof;
                    }
                }
                let token = self.token("appearance", &src);
                if let Some(s) = strategy {
                    summary["strategy"] = json!(s);
                    summary["objectives"] = json!(objectives);
                    if let Some(obj) = objectives {
                        options.push((token.clone(), obj));
                    }
                    if let Some(proof) = summary.get("observer_reference") {
                        if adaptive::measured_veto(s, proof) {
                            suitable = false;
                            summary["rankable"] = json!(false);
                            summary["screened"] = json!("observed_local_loss");
                        }
                    } else {
                        summary["observer_status"] = json!("unmeasured");
                    }
                }
                let mut response = summary.clone();
                response["proposal"] = json!(token);
                if suitable {
                    ranked.push((
                        (rank_cost * 1e8).round() as u64,
                        measure["lifetime"]["upper"].as_u64().unwrap_or(u64::MAX),
                        v.name.clone(),
                        token.clone(),
                    ));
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
        if let Some(s) = strategy {
            adaptive::screen(
                original_objectives.filter(|_| source_ok),
                s,
                &options,
                &mut ranked,
                &mut trials,
                &mut out,
            );
            for row in &trials {
                if let Some((_, trial)) = self
                    .proposals
                    .iter_mut()
                    .find(|(id, _)| row["proposal"] == *id)
                {
                    for field in ["pareto", "rankable", "screened"] {
                        if let Some(value) = row.get(field) {
                            trial.summary[field] = value.clone();
                        }
                    }
                }
            }
        }
        out["trials"] = json!(trials);
        ranked.sort();
        let best = ranked.first();
        let ties: Vec<_> = ranked
            .iter()
            .take_while(|x| best.is_some_and(|b| (b.0, b.1) == (x.0, x.1)))
            .map(|v| &v.2)
            .collect();
        let tie = ties.len() > 1;
        out["tied_names"] = if tie { json!(ties) } else { json!([]) };
        out["guidance"] = json!(match best {
            None => "no_visible_locked_candidate_within_budget",
            Some(_) if tie => "review_tie",
            Some(_) if !source_ok => "review_budget_recovery",
            Some(b) if b.0 < (rank_baseline * 1e8).round() as u64 => "review_visual_gain",
            Some(_) => "keep_original",
        });
        out["recommended"] = json!(
            best.filter(|_| !tie && (!color || out["guidance"] != "keep_original"))
                .map(|v| &v.3)
        );
        out["criterion"] = json!(
            "Minimize mean_gap + longest_px/100 + mean(0.30*(1-available) + 0.12*weak_fraction + 0.10*glare + 0.10*flicker) over exposed cameras. Costs tied at eight decimal places prefer the lower lifetime upper bound, then no automatic selection. Verify in game."
        );
        if guard.is_some() {
            out["criterion"] = json!(
                "Original competes against every safe variant. Minimize mean window cost plus 0.24 times maximum cost. Per-window vetoes precede ranking. Projection only."
            );
            if source_ok
                && (best.is_none_or(|v| v.0 >= (rank_baseline * 1e8).round() as u64) || tie)
            {
                out["guidance"] = json!("keep_original");
                out["recommended"] = V::Null;
            }
        }
        if strategy.is_some() {
            out["criterion"] = json!(
                "Safety gates and matched local regressions first. Minimize weighted projected objectives on the nondominated frontier, including the source when in budget. Keep the source on ties. No shader simulation."
            );
        }
        Ok(out)
    }
}
