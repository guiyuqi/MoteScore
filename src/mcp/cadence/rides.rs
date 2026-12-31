//! Route and event editing. Reuse the same project revision, baseline limits,
//! preview requirement, exact-byte undo and proposal cache as motion trials.
use super::*;
use mcfx::effect::ride::{self, edit, visibility};
mod focus;

pub(super) fn definitions(common: &V, write: bool) -> Vec<V> {
    let mut input = json!({});
    for name in ["id", "revision", "proposal", "document", "draft", "limits"] {
        input[name] = common[name].clone()
    }
    input["ticks"] = json!({"type":"array","minItems":1,"maxItems":64,"items":{"type":"integer","minimum":0,"maximum":71999}});
    let mut edit = input.clone();
    edit["edits"] = json!({"type":"array","minItems":1,"maxItems":64,"items":{"type":"object","required":["op"],"properties":{"op":{"type":"string","enum":["extract","set_track","key","remove_key","bind","detach","remove_track","link","unlink","socket","repeat","instance","reset_instance","event_budget","retime"]}}}});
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
            "Stage a batch without writes. extract {track,layers} shares identical translations. set_track {track:{id,keys:[{tick,value:[x,y,z],easing}],members:[{layer}],orient,bank}}. key {track,key}, remove_key {track,tick}, bind {track,member}, detach {layer,bake}, remove_track {track}. link {response:{id,source,target,kind,level,at,anchor:[x,y,z],delay}} replaces or adds a cue. unlink {id}. retime {track,tick,to} keeps uid. socket {id,socket:{layer,offset,arc|uv|joint}}. repeat {id,repeat:{every,max,peak,total,curve,input,channel}}. instance {id,edit:{key,transform:{delay,scale,offset,tint,angle},muted,locked}} replaces one override. reset_instance {id,key}. event_budget {budget:{peak,total}}. Inspect and approve separately.",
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
    let mut query = input.clone();
    query["focus"] = focus::schema();
    query["variant"] = json!({"type":"string"});
    defs.push(definition("ride_optimize","Compare event-relative visual alternatives across front, side, detail and top views within the original budget. Stage a proposal only for an eligible change. Optional variant selects an eligible candidate by name.",query,&[],false));
    let mut schedule = input.clone();
    schedule["focus"] = focus::schema();
    schedule["include_inputs"] = json!({"type":"boolean"});
    schedule["renderer"] = json!({"type":"string","enum":["vanilla","complementary"]});
    schedule["views"] = json!({"type":"array","minItems":1,"maxItems":4,"items":{"type":"string","enum":["front","side","detail","top"]}});
    defs.push(definition("ride_retest","Plan an A/B/A Observer capture around a 1-based contact occurrence using a saved id or previewed ride proposal. Independent source and candidate ticks, deduplicated across the two schedules. Never starts a client or writes a file.",schedule,&[],false));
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
    let sockets=d["responses"].as_array().into_iter().flatten().filter_map(|r|{
        let id=r["id"].as_str()?;
        let socket:ride::Socket=serde_json::from_value(r["socket"].clone()).unwrap_or_default();
        Some(json!({"id":id,"points":ticks.iter().map(|t|plan.socket(id,*t).map(|p|p.point(socket.offset))).collect::<Vec<_>>()}))
    }).collect::<Vec<_>>();
    Ok(
        json!({"event_budget":d["event_budget"],"instances":plan.instances,"unmatched":plan.missing,"sockets":sockets,"id":source.id,"revision":source.stamp.resolved,"duration_ticks":n,"rides":d.get("rides").cloned().unwrap_or(json!([])),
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
        if name == "ride_retest" {
            return self.event_plan(p, args, &base, origin.as_ref());
        }
        let before: V = serde_json::from_slice(&base.bytes)?;
        let mut comparison = V::Null;
        let after = if name == "ride_optimize" {
            let query = focus::request(args)?;
            let report = visibility::optimize(&before, &query)?;
            let chosen = args["variant"].as_str().unwrap_or(&report.selected);
            comparison = serde_json::to_value(&report)?;
            comparison["chosen"] = json!(chosen);
            if chosen == "original" {
                return Ok(
                    json!({"id":base.id,"visual":comparison,"proposal":null,"eligible":false,"blocked":["keep_original"]}),
                );
            }
            if chosen == report.selected {
                report.document
            } else {
                visibility::variant(&before, &query, chosen)?
            }
        } else {
            let edits = serde_json::from_value(args["edits"].clone())?;
            edit::apply(&before, edits)?
        };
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
        let summary = json!({"name":name,"visual":comparison,"affected":ids,"metrics_truncated":ids.len()>LAYERS,"blocked":blocked,
    "review":review,"edits":args["edits"],"before_cues":report(p,&base,args)?["cues"],"evidence":"baked_motion"});
        let out = json!({"proposal":token,"id":source.id,"revision":origin.as_ref().map(|s|&s.resolved),
    "baseline":baseline,"visual":comparison,"metrics":measured,"affected":ids,"review":review,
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
