//! Explicit motion edits share the revision, near-policy and undo guard with
//! cadence trials. A candidate is always a complete in-memory pattern.
use super::{Candidate, Input, LAYERS, Project, Source, Trials, V, definition, metrics, revision};
use anyhow::{Context, Result, ensure};
use mcfx::effect::{
    Effect,
    stroke::{Drive, MotionEdit, StrokeMotion, edit_motions, motion_layers, motions},
};
use serde_json::json;

pub(super) fn definitions(common: &V, write: bool) -> Vec<V> {
    let mut input = json!({"tick":{"type":"integer","minimum":0,"maximum":71999}});
    for k in ["id", "document", "draft", "proposal", "revision"] {
        input[k] = common[k].clone();
    }
    let tick = input["tick"].clone();
    let trace = json!({"type":"object","required":["layer","ticks"],"additionalProperties":false,
        "properties":{"layer":input["id"],"ticks":{"type":"array","minItems":1,"maxItems":32,
        "uniqueItems":true,"items":tick}},"description":"Sample world-space roots, tips and bend lengths at up to 32 ticks on one stroke."});
    input["trace"] = trace.clone();
    let token = &input["proposal"].clone();
    input["revision"]["description"] =
        json!("Exact saved revision returned by motion_read or motion_apply");
    let rev = &input["revision"].clone();
    let id = &input["id"].clone();
    let mut tools = vec![
        definition(
            "motion_read",
            "Read shared stroke motions, release events, world-space arc positions, and tip samples (source tick, lag, mask, coverage and displacement before flex constraints). Pass exactly one saved id, Studio draft, inline document or proposal. Optionally choose tick.",
            input.clone(),
            &[],
            false,
        ),
        definition(
            "motion_library",
            "List project motion assets or load one id with its revision. Apply a snapshot with motion_edit op put.",
            json!({"id":id}),
            &[],
            false,
        ),
        definition(
            "motion_preview",
            "Preview an in-memory motion proposal before applying. Includes resolved release ticks, positions, near budget, and Studio patch for drafts. Use viewport_capture for an image.",
            json!({"proposal":token,"tick":tick,"include_document":{"type":"boolean"},"trace":trace}),
            &["proposal"],
            false,
        ),
    ];
    input["limits"] = common["limits"].clone();
    let v = json!({"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}});
    let unit = json!({"type":"number","minimum":0,"maximum":1});
    input["edits"] = json!({"type":"array","minItems":1,"maxItems":128,"items":{
        "type":"object","additionalProperties":false,"required":["op"],
        "properties":{"op":{"type":"string","enum":["put","remove","extract","key","delete_key","marker","switch","field","origin","bind","unbind","mask","release","local"]},
        "motion":id,"layer":id,"clip":{"type":"object","description":"Complete strokeMotion, including id and keys."},
        "drive":{"type":"object","description":"Complete strokeDrive including motion, optional gain, delay, rate, reverse, repeat, mask."},
        "from":tick,"tick":tick,"point":v,"delta":v,"name":id,"matching":{"type":"boolean"},"link_releases":{"type":"boolean"},
        "enabled":{"type":"boolean"},"solo":{"type":"boolean"},"field":{"type":"object","description":"windZone with kind directional/front/radial/vortex/turbulence, center, axis, radius, speed, falloff, seed, and path of {tick,delta}. Omit to clear the field."},
        "arc":unit,"weight":unit,"radius":{"type":"number","minimum":0.02,"maximum":1},
        "cue":{"type":"object","description":"Existing binding: motion, marker OR threshold, optional offset and drift. For fixed release send tick instead. Omit both to clear."},
        "flex":{"type":"object","description":"Full penFlex including local correction keys, pin, length, weight, delay and rebound. Omit to remove local flex."}}}});
    tools.push(definition("motion_edit","Try a bounded edit batch on id, document, draft or proposal. No writes. Example extract(layer,motion,matching,link_releases), key(motion,from?,tick,delta), field(motion,field), origin(motion,tick,point), bind(layer,drive), mask(layer,motion,arc,radius,weight), release(layer,cue or tick), local(layer,flex). Omit field, cue/tick, flex or marker tick to clear. See schema_get(pattern).",input,&["edits"],false));
    if write {
        tools.push(definition("motion_apply","Apply one saved motion proposal after preview and explicit approval. Checks the original source, policy and dependencies. Returns undo token.",json!({"proposal":token,"revision":rev,"approve":{"type":"boolean"}}),&["proposal","revision","approve"],true));
        tools.push(definition(
            "motion_undo",
            "Restore exact saved bytes from a motion_apply undo token and the returned revision.",
            json!({"undo":token,"revision":rev}),
            &["undo", "revision"],
            true,
        ));
        tools.push(definition("motion_store","Store one motion snapshot in the project library. revision is new or the exact prior motion_library revision. Does not change embedded patterns.",json!({"clip":{"type":"object"},"revision":{"type":"string"}}),&["clip","revision"],true));
    }
    tools
}

fn describe(p: &Project, source: &Source, args: &V) -> Result<V> {
    let bytes = source.resolve(p)?;
    let fx = Effect::parse(&bytes)?;
    let doc: V = serde_json::from_slice(&source.bytes)?;
    let tick = args
        .get("tick")
        .map(|t| t.as_u64().context("invalid motion tick"))
        .transpose()?
        .unwrap_or_else(|| {
            source
                .studio
                .as_ref()
                .and_then(|s| s.selection.as_ref())
                .map_or(0, |s| u64::from(s.tick))
        });
    ensure!(
        tick < doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("duration required")?,
        "tick out of range"
    );
    let tick = tick as u32;
    let assets = motions(&doc)?;
    let solo = assets.iter().any(|m| m.solo && m.enabled);
    let mut layers = vec![];
    for e in doc["emitters"].as_array().context("missing emitters")? {
        if e["source"]["kind"] != "ink_stroke" {
            continue;
        }
        let id = e["id"].as_str().context("missing emitter id")?;
        let s = &e["source"]["settings"];
        let release = fx.stroke_release(id);
        let tip_rest = fx.stroke_rest(id, tick, 1.);
        let mut samples = vec![];
        if let Some(rest) = tip_rest {
            for value in s["drives"].as_array().into_iter().flatten() {
                let drive: Drive = serde_json::from_value(value.clone())?;
                let m = assets
                    .iter()
                    .find(|a| a.id == drive.motion)
                    .context("unknown motion")?;
                samples.push(drive.probe(
                    m,
                    tick,
                    rest,
                    solo,
                    s["flex"]["rebound"].as_f64().unwrap_or_default(),
                ));
            }
        }
        let curve: Vec<_> = (0..=8)
            .map(|i| fx.stroke_anchor(id, tick, i as f64 / 8.))
            .collect();
        layers.push(
            json!({"id":id,"drives":s["drives"],"bind":s["bind"],"local":s["flex"],
            "tip_rest":tip_rest,"tip_samples":samples,"release_tick":release,"detached":release.is_some_and(|t|tick>t),"world_arc":curve,
            "cue_unreached":s["bind"]["cue"].is_object() && release.is_none()}),
        );
    }
    let zones: Vec<_> = assets
        .iter()
        .filter_map(|m| {
            m.field
                .as_ref()
                .map(|z| json!({"id":m.id,"origin":z.origin(tick as f64),"active":!m.locked(solo)}))
        })
        .collect();
    let mut report = json!({"id":source.id,"tick":tick,"motions":assets,"zones":zones,"layers":layers,
        "evidence":"offline_geometry","input_sha256":source.stamp.resolved});
    if let Some(value) = args.get("trace") {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Trace {
            layer: String,
            ticks: Vec<u32>,
        }
        let trace: Trace = serde_json::from_value(value.clone())?;
        ensure!(
            (1..=32).contains(&trace.ticks.len())
                && trace
                    .ticks
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == trace.ticks.len(),
            "expected 1-32 distinct trace ticks"
        );
        let poses = fx
            .stroke_trace(&trace.layer, &trace.ticks)
            .context("stroke unavailable or tick outside timeline")?;
        report["trace"] = json!({"layer":trace.layer,"poses":poses});
    }
    Ok(report)
}

impl Trials {
    pub(in crate::mcp) fn gestures(&mut self, p: &mut Project, name: &str, args: &V) -> Result<V> {
        match name {
            "motion_library" => {
                if let Some(id) = args["id"].as_str() {
                    let (m, b) = p.read_gesture(id)?;
                    return Ok(json!({"clip":m,"revision":revision(&b)}));
                }
                return Ok(json!({"assets":p.gestures}));
            }
            "motion_store" => {
                let m: StrokeMotion = serde_json::from_value(args["clip"].clone())?;
                let old = if args["revision"] == "new" {
                    None
                } else {
                    let (_, old) = p.read_gesture(&m.id)?;
                    ensure!(
                        args["revision"] == revision(&old),
                        "motion asset revision conflict"
                    );
                    Some(old)
                };
                let b = p.save_gesture(&m, old.as_deref())?;
                return Ok(json!({"id":m.id,"revision":revision(&b),"patterns_changed":false}));
            }
            "motion_preview" => {
                ensure!(
                    args["proposal"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("motion-")),
                    "expected motion proposal"
                );
                return self.preview(p, args);
            }
            _ => {}
        }
        let Input {
            base,
            origin,
            limits,
            root,
            ..
        } = self.input(p, args)?;
        if name == "motion_read" {
            let mut report = describe(p, &base, args)?;
            report["revision"] = json!(origin.as_ref().map(|s| &s.resolved));
            return Ok(report);
        }
        let before: V = serde_json::from_slice(&base.bytes)?;
        let edits: Vec<MotionEdit> = serde_json::from_value(args["edits"].clone())?;
        let after = edit_motions(&before, &edits)?;
        ensure!(after != before, "unchanged motion proposal");
        let mut touched = motion_layers(&before, &after)?;
        if let Some(parent) = args.get("proposal") {
            let trial = self.get(parent)?;
            for id in trial.touched.iter().map(String::as_str).chain(
                trial.summary["affected"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(V::as_str),
            ) {
                if !touched.iter().any(|k| k == id) {
                    touched.push(id.to_owned());
                }
            }
        }
        // Bound verbose cadence reports; the complete dependency list is always returned.
        let emitters: Vec<_> = touched.iter().take(LAYERS).cloned().collect();
        let source = base.changed(p, &after)?;
        let baseline = metrics::measure(p, &base, &emitters, None)?;
        let limits = limits.tighten(metrics::Limits::motion(&baseline));
        let report = metrics::measure(p, &source, &emitters, None)?;
        let mut blocked = limits.check(&report);
        if origin.is_none() {
            blocked.push("inline_document");
        }
        let token = self.token("motion", &source);
        let eligible = blocked.is_empty();
        let summary = json!({"name":"motion_edit","blocked":blocked,"affected":touched,
            "evidence":"offline_estimate","conditions":source.stamp.resolved,
            "input_sha256":source.stamp.resolved,"peak":report["source"]["peak_sites"],
            "commands":report["source"]["particle_commands"],"warning":report["warning"]});
        let review = describe(p, &source, args)?;
        let out = json!({"proposal":token,"id":source.id,"revision":origin.as_ref().map(|s|&s.resolved),
            "baseline":baseline,"metrics":report,"affected":touched,"metrics_truncated":touched.len()>LAYERS,"review":review,
            "eligible":eligible,"blocked":blocked,"requires_preview":true,"limits":limits});
        self.proposals.push_back((
            token,
            Candidate {
                source,
                origin,
                limits,
                emitters: emitters.clone(),
                touched: emitters,
                eligible,
                summary,
                parent: args["proposal"].as_str().map(str::to_owned),
                feedback: None,
                root,
                requires_preview: true,
                previewed: false,
            },
        ));
        while self.proposals.len() > 12 {
            self.proposals.pop_front();
        }
        Ok(out)
    }
    pub(super) fn motion_review(&self, p: &Project, args: &V) -> Result<V> {
        describe(p, &self.get(&args["proposal"])?.source, args)
    }
}
