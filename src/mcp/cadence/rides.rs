//! Route and event editing. Reuse the same project revision, baseline limits,
//! preview requirement, exact-byte undo and proposal cache as motion trials.
use super::*;
use mcfx::effect::ride::{self, edit};

pub(super) fn definitions(common: &V, write: bool) -> Vec<V> {
    let mut input = json!({});
    for name in ["id", "revision", "proposal", "document", "draft", "limits"] {
        input[name] = common[name].clone()
    }
    input["ticks"] = json!({"type":"array","minItems":1,"maxItems":64,"items":{"type":"integer","minimum":0,"maximum":71999}});
    let mut edit = input.clone();
    edit["edits"] = json!({"type":"array","minItems":1,"maxItems":64,"items":{"type":"object","required":["op"],"properties":{"op":{"type":"string","enum":["extract","set_track","key","remove_key","bind","detach","remove_track","link","unlink"]}}}});
    let token = &input["proposal"];
    let rev = &input["revision"];
    let mut defs = vec![
        definition(
            "ride_read",
            "Read shared paths and event cues from one id, proposal, inline document or Studio draft. Includes identical position curves, crossing positions, clipped events and optional ticks in effect space.",
            input.clone(),
            &[],
            false,
        ),
        definition(
            "ride_edit",
            "Stage a batch without writes. extract {track,layers} shares identical translations. set_track {track:{id,keys:[{tick,value:[x,y,z],easing}],members:[{layer}],orient,bank}}. key {track,key}, remove_key {track,tick}, bind {track,member}, detach {layer,bake}, remove_track {track}. link {response:{id,source,target,kind,level,at,anchor:[x,y,z],delay}} replaces or adds a cue. unlink {id}. Inspect and approve separately.",
            edit,
            &["edits"],
            false,
        ),
        definition(
            "ride_preview",
            "Review the actual proposal, binding changes, triggered events, counts, optional tick and document. Required before apply.",
            json!({"proposal":token,"tick":{"type":"integer","minimum":0},"include_document":{"type":"boolean"}}),
            &["proposal"],
            false,
        ),
    ];
    if write {
        defs.push(definition("ride_apply","Apply an eligible previewed ride proposal on explicit approval. Rechecks dependencies and source revision.",json!({"proposal":token,"revision":rev,"approve":{"type":"boolean"}}),&["proposal","revision","approve"],true));
        defs.push(definition(
            "ride_undo",
            "Restore the exact previous source if revision and linked assets still match.",
            json!({"undo":token,"revision":rev}),
            &["undo", "revision"],
            true,
        ))
    }
    defs
}

fn report(p: &Project, source: &Source, args: &V) -> Result<V> {
    let d: V = serde_json::from_slice(&source.resolve(p)?)?;
    let plan = ride::inspect(&d)?;
    let n = d["timeline"]["duration_ticks"]
        .as_u64()
        .context("duration")?;
    let ticks: Vec<u32> = args
        .get("ticks")
        .cloned()
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_else(|| vec![0]);
    ensure!(
        !ticks.is_empty() && ticks.len() <= 64 && ticks.iter().all(|v| (*v as u64) < n),
        "expected up to 64 ticks inside the timeline"
    );
    let mut paths = vec![];
    for r in d["rides"].as_array().into_iter().flatten() {
        let id = r["id"].as_str().context("track id")?;
        paths.push(json!({"id":id,"samples":ticks.iter().map(|t|json!({"tick":t,"position":plan.position(id,*t)})).collect::<Vec<_>>()}))
    }
    Ok(
        json!({"id":source.id,"revision":source.stamp.resolved,"duration_ticks":n,"rides":d.get("rides").cloned().unwrap_or(json!([])),
 "responses":d.get("responses").cloned().unwrap_or(json!([])),"duplicates":edit::repeats(&d),"trajectories":paths,"cues":plan.cues,
 "layers":d["emitters"].as_array().context("emitters")?.iter().map(|e|json!({"id":e["id"],"schedule":e["schedule"]})).collect::<Vec<_>>() }),
    )
}
impl Trials {
    pub(in crate::mcp) fn rides(&mut self, p: &Project, name: &str, args: &V) -> Result<V> {
        if name == "ride_preview" {
            ensure!(
                args["proposal"]
                    .as_str()
                    .is_some_and(|x| x.starts_with("ride-")),
                "ride proposal expected"
            );
            return self.preview(p, args);
        }
        let Input {
            base,
            origin,
            root,
            limits,
            ..
        } = self.input(p, args)?;
        if name == "ride_read" {
            return report(p, &base, args);
        }
        let before: V = serde_json::from_slice(&base.bytes)?;
        let edits = serde_json::from_value(args["edits"].clone())?;
        let after = edit::apply(&before, edits)?;
        ensure!(after != before, "unchanged motion proposal");
        let source = base.changed(p, &after)?;
        let mut ids = BTreeSet::new();
        for d in [&before, &after] {
            for r in d["rides"].as_array().into_iter().flatten() {
                for m in r["members"].as_array().into_iter().flatten() {
                    if let Some(k) = m["layer"].as_str() {
                        ids.insert(k);
                    }
                }
            }
            for r in d["responses"].as_array().into_iter().flatten() {
                if let Some(k) = r["target"].as_str() {
                    ids.insert(k);
                }
            }
        }
        let emitters: Vec<_> = ids.iter().take(LAYERS).map(|s| (*s).to_string()).collect();
        let baseline = metrics::measure(p, &base, &emitters, None)?;
        let limits = limits.tighten(metrics::Limits::motion(&baseline));
        let measured = metrics::measure(p, &source, &emitters, None)?;
        let mut blocked = limits.check(&measured);
        if origin.is_none() {
            blocked.push("inline_document")
        }
        let token = self.token("ride", &source);
        let eligible = blocked.is_empty();
        let review = report(p, &source, args)?;
        let summary = json!({"name":"ride_edit","affected":ids,"metrics_truncated":ids.len()>LAYERS,"blocked":blocked,
    "review":review,"edits":args["edits"],"before_cues":report(p,&base,args)?["cues"],"evidence":"baked_motion"});
        let out = json!({"proposal":token,"id":source.id,"revision":origin.as_ref().map(|s|&s.resolved),
    "baseline":baseline,"metrics":measured,"affected":ids,"review":review,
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
}
