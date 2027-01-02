//! Route and event editing. Reuse the same project revision, baseline limits,
//! preview requirement, exact-byte undo and proposal cache as motion trials.
use super::*;
use mcfx::effect::{
    Effect,
    ride::{self, edit, rhythm, visibility},
};
mod component;
mod encounters;
mod focus;
mod formations;
mod modulation;
mod motion_events;
mod parameter;

pub(super) fn definitions(common: &V, write: bool) -> Vec<V> {
    let mut input = json!({});
    for name in ["id", "revision", "proposal", "document", "draft", "limits"] {
        input[name] = common[name].clone()
    }
    input["ticks"] = json!({"type":"array","minItems":1,"maxItems":64,"items":{"type":"integer","minimum":0,"maximum":71999}});
    let risk = json!({"type":"object","additionalProperties":false,
        "description":"Estimate tick-by-tick lifetime risk with optional measured {tick,alive} samples. For ride_optimize use alone to request a local safety margin.",
        "properties":{"rounds":{"type":"integer"},"limit":{"type":"integer"},"reserve":{"type":"integer"},
        "seed":{"type":"integer"},"observations":{"type":"array","items":{"type":"object","required":["tick","alive"],
        "properties":{"tick":{"type":"integer"},"alive":{"type":"integer"}},"additionalProperties":false}}}});
    let mut read = input.clone();
    read["risk"] = risk.clone();
    read["fidelity"] = json!({"type":"object","additionalProperties":false,"description":"Plan original and shader rechecks on actual event phases. Optional ledger is a matching dual-fidelity v1 report, never a path.",
    "properties":{"priority":{"enum":["vanilla","balanced","shader"]},"ledger":{"type":"object"}}});
    read["phase"] = json!({"type":"object","additionalProperties":false,"required":["reference","event"],
        "description":"Pair the reference contact tick with this event, combining same-clock and relative samples. Plans only.",
        "properties":{"reference":{"type":"integer","minimum":2},"event":{"type":"string"},"occurrence":{"type":"integer","minimum":1},
            "offsets":{"type":"array","items":{"type":"integer"},"minItems":1,"maxItems":12}}});
    read["phase_ledger"] = json!({"type":"object","description":"Review a supplied mcfx-phase-v1 or mcfx-isolation-review-v1 ledger against this exact source revision."});
    read["ensemble"] = json!({"type":"string","description":"Portable group asset of this component ID including instances, sequence and route."});
    read["formation"] = json!({"type":"string","description":"Component ID for clip membership, slot assignments and project-clock positions."});
    read["encounter"] = encounters::schema();
    read["trail"] = motion_events::schema();
    read["wake"] = json!({"type":"string","description":"Group ID for solved motion contacts, instance times, donors and emission allocation."});
    read["flight"] = json!({"type":"string","description":"Sample a group ID at ticks and measure swept pivot separation and speed."});
    read["component"] = json!({"type":"string","description":"Export a portable source snapshot of this linked component."});
    read["library"] =
        json!({"type":"string","description":"Read a named project component asset (id only)."});
    read["clip"] = json!({"type":"string","description":"Return a portable snapshot for this clip ID, omitting occurrence overrides."});
    let mut edit = input.clone();
    edit["encounter"] = encounters::schema();
    edit["trail"] = read["trail"].clone();
    edit["wake"] = read["wake"].clone();
    edit["formation"] = read["formation"].clone();
    edit["flight"] = read["flight"].clone();
    edit["edits"] = json!({"type":"array","minItems":1,"maxItems":64,"items":{"type":"object","required":["op"],"properties":{"op":{"type":"string","enum":["wake_rule","remove_wake","nudge","remove_nudge","extract","set_track","key","remove_key","bind","detach","remove_track","link","unlink","socket","repeat","instance","reset_instance","event_budget","retime","clip","clip_instance","reset_clip_instance","unclip","detach_clip","clip_socket","install_clip","parameter","set_parameter","remove_parameter","time_map","modulator","remove_modulator","sampling_budget","lock_samples","unlock_samples","link_sequence","formation","clear_formation","group_clip","remove_group_clip","formation_key","remove_formation_key","clear_encounter","correction_key","component_motion","component_key","remove_component_key","capture_component","set_copy","remove_copy","arrange_component","component_timing","sequence_component","install_component","unlink_component"]}}}});
    edit["component_budget"] = json!({"type":"object","required":["peak","total"],"additionalProperties":false,
    "description":"Explicit particle AND command allocation for a new component array. For fresh component-only edits. Omitting keeps the original caps.",
    "properties":{"peak":{"type":"integer","minimum":1,"maximum":16384},"total":{"type":"integer","minimum":1,"maximum":1000000}}});
    let token = &input["proposal"];
    let rev = &input["revision"];
    let mut defs = vec![
        definition(
            "ride_read",
            "Use wake:component_id for group events. Use trail:{id,member,other,start,end,tick,view?} to separate 3-tick and older overlap. Read encounter {id,settings?} for per-member contour, trail and projection warnings. Read shared paths and event cues from one id, proposal, inline document or Studio draft. Includes identical position curves, crossing positions, clipped events, response_clips and optional ticks in effect space. Include clip to export clip_asset.",
            read,
            &[],
            false,
        ),
        definition(
            "ride_edit",
            "Stage a batch without writes. Group events: wake_rule {id,rule:{id,kind,members?,socket?,center?,pattern?,...}}, remove_wake {id,rule:name}; nudge {id,slot?,edit:{member,start,end,offset,pace?}}, remove_nudge {id,slot}, zero-based. For subgroups: formation {id,score:{clips}}, clear_formation {id}, group_clip {id,clip:{id,members,start,end,blend?,matching?,pins?,keys:[{tick,form,offset?,points?,spacing?,density?,yaw?,phase?}]}}, remove_group_clip {id,clip}, formation_key {id,clip,key}, remove_formation_key {id,clip,tick}. Clip endpoints are inclusive, keys relative. clear_encounter {id} restores hand animation. correction_key {id,copy,tick,key:{tick,offset,bank}|null} edits a baked key. extract {track,layers} shares identical translations. set_track {track:{id,keys:[{tick,value:[x,y,z],easing}],members:[{layer}],orient,bank}}. key {track,key}, remove_key {track,tick}, bind {track,member}, detach {layer,bake}, remove_track {track}. link {response:{id,source,target,kind,level,at,anchor:[x,y,z],delay}} replaces or adds a cue. unlink {id}. retime {track,tick,to} keeps uid. socket {id,socket:{layer,offset,arc|uv|joint}}. repeat {id,repeat:{every,max,peak,total,curve,input,channel}}. instance {id,edit:{key,transform:{delay,scale,offset,tint,angle},muted,locked}} replaces one override. reset_instance {id,key}. event_budget {budget:{peak,total}}. clip {clip:{id,events,transform,edits}} groups repeated response IDs with the same contact. clip_instance {id,edit} changes a keyed occurrence across all members. reset_clip_instance {id,key}, detach_clip {id,key}, unclip {id} and clip_socket {id,socket} edit the shared clip. install_clip {id,event,asset} uses clip_asset from ride_read under a new ID on an existing trigger. parameter {id,parameter:{id,source,min,max,value,bindings:[{event,channel,curve}]}} replaces a full clip parameter. Retain existing overrides. set_parameter {id,param,value,key?} targets a manual default or a single contact. Use null with key to reset it. remove_parameter {id,param}. time_map {id,duration,warp} uses a 0.25..4 duration multiplier and a monotone [0,0] to [1,1] progress mapping. modulator {modulator:{id,clock:global|local|trigger,shape:curve|envelope|sine|triangle|pulse|saw|noise,curve:[[tick,value],...],bindings:[{layer|clip|ride,channel,curve:[[input,output],...]}]}} upserts a full shared track. Ride bindings require global and x, y or z. remove_modulator {id}. component_motion {id,copy?,motion:{curve:smooth|linear,orient:fixed|path|target,target?,seed?,nearest?,size_variation?,turn_variation?,keys:[{tick,offset:[x,y,z],rotation:[pitch,yaw,roll],scale,form:rest|line|column|vee|fan|ring|spiral|scatter|path|custom,angle,spacing,points?}]}} in project ticks. null clears motion. component_key {id,copy?,key}, remove_component_key {id,copy?,tick}. link_sequence {id,plan}, null freezes starts. sampling_budget {peak,base,reserve}, lock_samples {layers:[expanded_layer_id]}, unlock_samples {layers:[expanded_layer_id]}. capture_component {id,layers,pivot}, set_copy {id,copy,values:{offset,scale,yaw,delay,tint,strength,parameters:{clip_id.param_id:value},pins:{source_stroke_id:[sorted normalized arc positions added on this copy only]},enabled,locked}}, remove_copy {id,copy}, arrange_component {id,layout:{kind:line|ring|path|scatter,count,step|radius|points|extent+seed}}, component_timing {id,copy?,timing:{start,from,to,speed,phase,repeat,hold_in,hold_out}} replaces the local clock of the source or copy. sequence_component {id,plan:{kind:sync|order|wave|radial|path|scatter|converge,step,start?,direction?,origin?,reverse?,snap?,seed?,extend?}} writes unlocked starts. install_component {id,asset}, unlink_component {id}. Inspect and approve separately.",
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
    query["modulation"] = modulation::schema();
    query["modulation"]["properties"]["lifetime"] = risk.clone();
    query["modulation"]["properties"]["receipt_revision"] = json!({"type":"string"});
    query["risk"] = risk;
    query["component"] = component::schema();
    query["trail"] = motion_events::schema();
    query["formation"] = formations::schema(true);
    query["encounter"] = encounters::schema();
    query["stagger"] = json!({"type":"object","additionalProperties":false,"required":["id","window"],
        "description":"Minimize simultaneous births without changing totals, order, locks, event times or raising lifetime estimates.",
        "properties":{"id":{"type":"string"},"window":{"type":"integer","minimum":1,"maximum":32}}});
    query["focus"] = focus::schema();
    query["sequence"] = focus::sequence_schema();
    query["parameter"] = parameter::schema();
    query["variant"] = json!({"type":"string"});
    defs.push(definition("ride_optimize","Use trail {id,member,other,view,tick,start,end,limit?,retime?} for local adjustments preserving adjacent peaks, other cameras and original emissions. Use formation {id,clip?,settings?} to compare assignment policies with pinned slots and unchanged emissions. Use encounter {id,settings?} alone to plan group avoidance and constraints with exact per-tick budgets. Use modulation {id,goals:[{tick,value}],max_shift?} alone to fit a shared track or risk alone for lifetime protection. Compare event-relative visual alternatives across front, side, detail and top views within the original budget. Stage a proposal only for an eligible change. Choose focus for one contact (optional variant), or sequence for rhythm optimization over several contacts. Use parameter {clip,param} with sequence to jointly adjust several unprotected contact values of one named parameter. This search preserves allocations. Only the ordinary sequence optimizer with joint=true allows point redistribution.",query,&[],false));
    let mut schedule = input.clone();
    schedule["trail"] = motion_events::schema();
    schedule["wake"] = json!({"type":"string","description":"Event component ID for paired contacts and accents."});
    schedule["shot_budget"] = json!({"type":"integer","minimum":1,"maximum":48,"description":"Maximum distinct event or trail ticks across all requested views."});
    schedule["formation"] = formations::schema(false);
    schedule["measurements"] = json!({"type":"object","description":"For wake/trail pass mcfx-motion-observations-v1 with plan_sha256, input_sha256, renderer, rows [{view,tick,shots:[{source,image,visible,ambiguous}]}] in original/candidate/original order. Otherwise the optional framing ledger is for the saved baseline. Verify exact source digest, renderer, camera set, component and calibration before prioritizing measured overlap and margins."});
    schedule["encounter"] = encounters::schema();
    schedule["focus"] = focus::schema();
    schedule["sequence"] = focus::sequence_schema();
    schedule["include_inputs"] = json!({"type":"boolean"});
    schedule["renderer"] = json!({"type":"string","enum":["vanilla","complementary"]});
    schedule["views"] = json!({"type":"array","minItems":1,"maxItems":4,"items":{"type":"string","enum":["front","side","detail","top"]}});
    defs.push(definition("ride_retest","Use wake:component_id and/or trail:{id,member,other,view,tick,start,end}, shot_budget? for ranked motion event and trail checks with source-bound A/B/A measurements. For group transitions request formation {id,settings?,budget?} for ranked camera risks and cut boundaries (budget = maximum distinct ticks). For group encounters request encounter {id,settings?} to receive ranked four-camera retest windows on a saved work or reviewed proposal. Plan an A/B/A Observer capture around a 1-based focus occurrence or a sequence of contacts (12 distinct sample ticks total) using a saved id or previewed ride proposal. Independent source and candidate ticks, deduplicated across the two schedules. Never starts a client or writes a file.",schedule,&[],false));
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

fn query_ticks(d: &V, args: &V) -> Result<(u64, Vec<u32>)> {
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
    Ok((n, ticks))
}
fn report(d: &V, source: &Source, args: &V, fx: &Effect) -> Result<V> {
    let plan = &fx.ride_plan;
    let (n, ticks) = query_ticks(d, args)?;
    // Return exact totals and only the queried rows. An unrestricted dump
    // of 72,000 rows overwhelms the MCP transport even for a tiny edit.
    let sampling = fx.sampling_report().map(|r| {
        json!({
            "peak":r.peak,"used":r.used,"total":r.total,"base":r.base,"reserve":r.reserve,
            "reserved":r.reserved,"layers":r.layers,"warning":r.warning,"tick_indices":ticks,
            "ticks": ticks.iter().map(|&t|r.ticks.get(t as usize)).collect::<Vec<_>>()
        })
    });
    let mut clocks = vec![];
    for c in mcfx::effect::component::definitions(d)? {
        let mut row = |copy: Option<&str>,
                       clock: Option<mcfx::effect::component::Timing>,
                       locked: bool,
                       enabled: bool|
         -> Result<()> {
            let time = clock.unwrap_or_default();
            time.check(n as u32)?;
            clocks.push(json!({"id":c.id,"copy":copy,"locked":locked,"enabled":enabled,"timing":time,"end":time.end(n as u32).min(n as u32),
            "samples":ticks.iter().map(|&t|if enabled && t>=time.start && t<time.end(n as u32){Some(time.local(t,n as u32))}else{None}).collect::<Vec<_>>()}));
            Ok(())
        };
        row(None, c.timing, false, true)?;
        for q in &c.instances {
            row(Some(&q.id), q.timing, q.locked, q.enabled)?;
        }
    }
    let formation = if let Some(name) = args.get("formation").filter(|v| v.is_string()) {
        let c = mcfx::effect::component::definitions(d)?
            .into_iter()
            .find(|q| name == &q.id)
            .context("未知分组组件")?;
        mcfx::effect::component::formation::report(&c, n as u32, &ticks)?
    } else {
        V::Null
    };
    let flight = if let Some(name) = args.get("flight") {
        let c = mcfx::effect::component::definitions(d)?
            .into_iter()
            .find(|q| name == &q.id)
            .context("未知飞行组件")?;
        mcfx::effect::component::motion::report(&c, n as u32, &ticks)?
    } else {
        V::Null
    };
    let encounter = if args.get("encounter").is_some() && args.get("edits").is_some() {
        encounters::read(d, args, &ticks)?
    } else {
        V::Null
    };
    let wake = if let Some(name) = args.get("wake") {
        motion_events::events(d, fx, name.as_str().context("需要组件名")?, &ticks)?
    } else {
        V::Null
    };
    let trail = if let Some(arg) = args.get("trail") {
        motion_events::read(d, arg)?
    } else {
        V::Null
    };
    let (tracks, events) = mcfx::effect::component::controls(d)?;
    let mut paths = vec![];
    for r in &tracks {
        let id = r["id"].as_str().context("track id")?;
        paths.push(json!({"id":id,"samples":ticks.iter().map(|t|json!({"tick":t,"position":plan.position(id,*t)})).collect::<Vec<_>>()}))
    }
    let responses = events.iter();
    let sockets = responses
        .filter_map(|r| {
            let id = r["id"].as_str()?;
            let socket: ride::Socket =
                serde_json::from_value(r["socket"].clone()).unwrap_or_default();
            let points: Vec<_> = ticks
                .iter()
                .map(|t| plan.socket(id, *t).map(|p| p.point(socket.offset)))
                .collect();
            Some(json!({"id":id, "points":points}))
        })
        .collect::<Vec<_>>();
    let layers = d["emitters"]
        .as_array()
        .context("emitters")?
        .iter()
        .map(|e| json!({"id":e["id"],"schedule":e["schedule"]}))
        .collect::<Vec<_>>();
    Ok(json!({
        "id":source.id,"revision":source.stamp.resolved,"duration_ticks":n,
        "wake":wake,"trail":trail,"sampling":sampling,"formation":formation,"flight":flight,"encounter":encounter,"components":mcfx::effect::component::inventory(d)?,"component_timeline":{"ticks":ticks,"rows":clocks},
        "modulators":d.get("modulators").cloned().unwrap_or(json!([])),
        "resolved_modulators":plan.modulators,
        "signals":plan.modulators.iter().map(|m|json!({"id":m.id,"reference":"hit=0, position=origin","enabled":m.enabled,
            "samples":ticks.iter().map(|t|json!({"tick":t,"value":m.sample(*t,0,m.origin,0),
            "outputs":m.bindings.iter().map(|b|m.value(b,*t,0,m.origin)).collect::<Vec<_>>() })).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "event_budget":d["event_budget"],"instances":plan.instances,"unmatched":plan.missing,
        "sockets":sockets,"rides":d.get("rides").cloned().unwrap_or(json!([])),
        "response_clips":d.get("response_clips").cloned().unwrap_or(json!([])),
        "responses":d.get("responses").cloned().unwrap_or(json!([])),
        "duplicates":edit::repeats(d),"trajectories":paths,"cues":plan.cues,"layers":layers
    }))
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
            let bytes = base.resolve(p)?;
            let doc: V = serde_json::from_slice(&bytes)?;
            let fx = Effect::parse(&bytes)?;
            let mut out = report(&doc, &base, args, &fx)?;
            if args.get("encounter").is_some() {
                let ticks = serde_json::from_value::<Vec<u32>>(
                    args.get("ticks").cloned().unwrap_or(json!([0])),
                )?;
                out["encounter"] = encounters::read(&doc, args, &ticks)?;
            }
            if args.get("phase").is_some() || args.get("phase_ledger").is_some() {
                if let Some(options) = args.get("phase") {
                    out["phase"] = visibility::phase::plan(&fx, options)?;
                }
                if let Some(ledger) = args.get("phase_ledger") {
                    out["phase_review"] =
                        visibility::phase::review(&fx, &base.stamp.resolved, ledger)?;
                }
            }
            if let Some(opts) = args.get("risk") {
                out["risk"] = serde_json::to_value(visibility::risk::forecast(
                    &fx,
                    &serde_json::from_value(opts.clone())?,
                )?)?;
            }
            if let Some(opts) = args.get("fidelity") {
                out["fidelity"] = visibility::fidelity::review(&fx, &base.stamp.resolved, opts)?;
            }
            if let Some(lib) = args.get("library") {
                out["library_asset"] =
                    mcfx::effect::component::load(&p.root, lib.as_str().context("asset id")?)?;
            }
            if let Some(id) = args.get("ensemble") {
                out["group_asset"] = mcfx::effect::component::group_snapshot(
                    &doc,
                    id.as_str().context("需要组件标识")?,
                )?;
            }
            if let Some(id) = args.get("component") {
                out["component_asset"] = mcfx::effect::component::snapshot(
                    &doc,
                    id.as_str().context("component ID required")?,
                )?;
            }
            if let Some(id) = args.get("clip") {
                out["clip_asset"] =
                    ride::clip::snapshot(&doc, id.as_str().context("clip ID required")?)?;
            }
            return Ok(out);
        }
        if name == "ride_retest" {
            if ["encounter", "formation", "trail", "wake"]
                .iter()
                .any(|k| args.get(k).is_some())
            {
                return self.encounter_retest(p, args, &base, origin.as_ref());
            }
            ensure!(
                args.get("measurements").is_none(),
                "实拍数据请搭配 formation 复测"
            );
            return self.event_plan(p, args, &base, origin.as_ref());
        }
        let before: V = serde_json::from_slice(&base.bytes)?;
        let mut comparison = V::Null;
        let after = if name == "ride_optimize" {
            if let Some(q) = args.get("modulation")
                && q.pointer("/lifetime/observations").is_some()
            {
                ensure!(
                    q["receipt_revision"].as_str() == Some(base.stamp.resolved.as_str()),
                    "寿命实测数据需要当前修订的哈希"
                );
            }
            let (report, doc) = if let Some(q) = args.get("trail") {
                encounters::exclusive(args)?;
                query_ticks(&before, args)?;
                let resolved = serde_json::from_slice(&base.resolve(p)?)?;
                motion_events::optimize(&before, &resolved, q)?
            } else if let Some(group) = args.get("formation") {
                formations::optimize(&before, group, args)?
            } else if let Some(encounter) = args.get("encounter") {
                encounters::optimize(&before, encounter, args)?
            } else if let Some(stagger) = args.get("stagger") {
                ensure!(
                    [
                        "focus",
                        "sequence",
                        "modulation",
                        "parameter",
                        "component",
                        "risk",
                        "variant"
                    ]
                    .iter()
                    .all(|k| args.get(k).is_none()),
                    "错峰搜索需单独使用"
                );
                mcfx::effect::component::fit_stagger(
                    &before,
                    stagger["id"].as_str().context("缺少组件名")?,
                    serde_json::from_value(stagger["window"].clone())?,
                )?
            } else if args.get("component").is_some() {
                component::optimize(&before, args)?
            } else {
                focus::optimize(&before, args)?
            };
            comparison = report;
            let Some(doc) = doc else {
                return Ok(
                    json!({"id":base.id,"visual":comparison,"proposal":null,"eligible":false,"blocked":["keep_original"]}),
                );
            };
            doc
        } else {
            let edits = serde_json::from_value(args["edits"].clone())?;
            edit::apply(&before, edits)?
        };
        ensure!(after != before, "unchanged motion proposal");
        let source = base.changed(p, &after)?;
        let mut ids = BTreeSet::new();
        let maps = [
            mcfx::effect::component::inventory(&before)?,
            mcfx::effect::component::inventory(&after)?,
        ];
        let mut changing = BTreeSet::new();
        for (n, d) in [&before, &after].into_iter().enumerate() {
            for c in maps[n].as_array().into_iter().flatten() {
                let other = maps[1 - n]
                    .as_array()
                    .and_then(|a| a.iter().find(|x| x["id"] == c["id"]));
                if other.is_some_and(|x| {
                    ["formation", "nudges", "wakes"]
                        .iter()
                        .any(|k| x[k] != c[k])
                }) {
                    changing.extend(
                        c["layers"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(V::as_str),
                    );
                }
                for inst in c["instances"].as_array().into_iter().flatten() {
                    let track = |doc: &V| {
                        doc["components"]
                            .as_array()?
                            .iter()
                            .find(|row| row["id"] == c["id"])?
                            .pointer("/encounter/tracks")?
                            .get(inst["instance"]["id"].as_str()?)
                            .cloned()
                    };
                    let modified = other.is_some_and(|x| {
                        ["formation", "nudges", "wakes"]
                            .iter()
                            .any(|k| x[k] != c[k])
                    }) || track(&before) != track(&after)
                        || other.is_none_or(|x| {
                            !x["instances"].as_array().is_some_and(|a| a.contains(inst))
                        });
                    for layer in inst["layers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(V::as_str)
                    {
                        ids.insert(layer);
                        if modified {
                            changing.insert(layer);
                        }
                    }
                }
            }
            for c in d["components"].as_array().into_iter().flatten() {
                for s in c["layers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(V::as_str)
                {
                    ids.insert(s);
                }
            }
            for m in d["modulators"].as_array().into_iter().flatten() {
                for b in m["bindings"].as_array().into_iter().flatten() {
                    if let Some(id) = b["layer"].as_str() {
                        ids.insert(id);
                    }
                }
            }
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
        let emitters: Vec<_> = changing
            .iter()
            .chain(ids.difference(&changing))
            .take(LAYERS)
            .map(|s| (*s).to_string())
            .collect();
        // Reuse the solved clocks for the proposal review and cost report.
        // Drop the full baseline before allocating the next animation.
        let (baseline, previous) = {
            let mut effect = Effect::parse(&base.resolve(p)?)?;
            let previous = json!(effect.ride_plan.cues);
            (
                metrics::report(&mut effect, &base, &emitters, None, None)?.0,
                previous,
            )
        };
        let limits = if let Some(b) = args.get("component_budget") {
            ensure!(
                name == "ride_edit"
                    && args.get("proposal").is_none()
                    && args["edits"]
                        .as_array()
                        .is_some_and(|a| a.iter().all(|e| matches!(
                            e["op"].as_str(),
                            Some(
                                "capture_component"
                                    | "arrange_component"
                                    | "component_motion"
                                    | "component_key"
                                    | "remove_component_key"
                                    | "link_sequence"
                                    | "sampling_budget"
                                    | "lock_samples"
                                    | "unlock_samples"
                                    | "component_timing"
                                    | "sequence_component"
                                    | "install_component"
                                    | "set_copy"
                            )
                        ))),
                "新分配仅用于首次组件编排"
            );
            limits.tighten(metrics::Limits::components(b)?)
        } else {
            limits.tighten(metrics::Limits::motion(&baseline))
        };
        let (measured, review) = {
            let bytes = source.resolve(p)?;
            let mut effect = Effect::parse(&bytes)?;
            let review = report(&serde_json::from_slice(&bytes)?, &source, args, &effect)?;
            (
                metrics::report(&mut effect, &source, &emitters, None, None)?.0,
                review,
            )
        };
        let mut blocked = limits.check(&measured);
        if origin.is_none() {
            blocked.push("inline_document")
        }
        let token = self.token("ride", &source);
        let eligible = blocked.is_empty();
        let summary = json!({"name":name,"visual":comparison,"affected":ids,"metrics_truncated":ids.len()>LAYERS,"blocked":blocked,
    "review":review,"edits":args["edits"],"before_cues":previous,"evidence":"baked_motion"});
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
