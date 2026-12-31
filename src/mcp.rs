//! Project-scoped editor tools over MCP stdio. No shell, port, arbitrary paths
//! or GUI automation. Requests operate on the same sources and compiler as Studio.
mod cadence;
use anyhow::{Context, Result, bail, ensure};
use mcfx::{
    planning::{Plan, View},
    project::Project,
    quality::Policy,
    scene::Scene,
};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, Read, Write},
    path::Path,
};

const REV: &str = "2025-11-25";
const MAX: u64 = 8 * 1024 * 1024;
fn revision(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn definition(name: &str, description: &str, props: V, required: &[&str], write: bool) -> V {
    json!({"name":name,"description":description,
        "inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false},
        "annotations":{"readOnlyHint":!write,"destructiveHint":write,"openWorldHint":false}})
}
fn tools(write: bool) -> Vec<V> {
    let id = json!({"type":"string","pattern":"^[a-z0-9_]{1,48}$"});
    let read = json!({"id":id});
    let mut defs = vec![
        definition(
            "runtime_analyze",
            "Compare vanilla dispatch, shared and per-viewer distance LOD at 1/4/8/16 concurrent pattern instances. Distances in blocks from the moving anchor. Counts are bounds. Does not run a server or edit the project.",
            json!({"id":id,"distances":{"type":"array","items":{"type":"number","minimum":0,"maximum":4096},"minItems":1,"maxItems":32}}),
            &["id"],
            false,
        ),
        definition(
            "project_list",
            "List available pattern IDs, scene IDs, shared_looks, version and edit permission.",
            json!({}),
            &[],
            false,
        ),
        definition(
            "particle_catalog",
            "List 1.21.8 particle IDs with writable status, editor defaults, queue and allowed resources. Optional query filters ID or Chinese name.",
            json!({"query":{"type":"string"},"writable_only":{"type":"boolean"}}),
            &[],
            false,
        ),
        definition(
            "asset_catalog",
            "Inspect project skills, materials, references and unresolved links.",
            json!({}),
            &[],
            false,
        ),
        definition(
            "trial_plan",
            "Inspect a loadout, events, verdicts, swept collisions and physics budget. Optionally check visual invariance on copies.",
            json!({"document":{"type":"object"},"id":{"type":"string"},"visual_check":{"type":"boolean"}}),
            &[],
            false,
        ),
        definition(
            "melee_plan",
            "Verify and simulate a free battle or replay. Returns a digest and optionally the actors, marks, casts, allocation and events at a tick.",
            json!({"document":{"type":"object"},"tick":{"type":"integer","minimum":0}}),
            &["document"],
            false,
        ),
        definition(
            "accord_plan",
            "Simulate a multi-skill score. Pass an accord document, optional tick and stagger window. Returns cue starts, budget, deficits and per-lane allocation.",
            json!({"document":{"type":"object"},"tick":{"type":"integer","minimum":0},"stagger":{"type":"integer","minimum":0,"maximum":64}}),
            &["document"],
            false,
        ),
        definition(
            "skill_plan",
            "Resolve project skill assets and report deterministic rehearsal times and contact context. A tick includes events, area_decisions by caster and target, power_skips, costs and optional per-tier quality counts.",
            json!({"id":id,"tick":{"type":"integer","minimum":0}}),
            &["id"],
            false,
        ),
        definition(
            "flight_plan",
            "Read a projectile rehearsal, child-effect graph and runtime estimates. An optional tick includes contacts, admissions, budget rejections and costs.",
            json!({"id":id,"tick":{"type":"integer","minimum":0}}),
            &["id"],
            false,
        ),
        definition(
            "battle_plan",
            "Read a saved battle. Simulate all casts at near range, optionally overriding mode. A tick includes per-cast tiers and hooks.",
            json!({"id":id,"mode":{"type":"string","enum":["full","static","dynamic"]},"tick":{"type":"integer","minimum":0}}),
            &["id"],
            false,
        ),
        definition(
            "schema_get",
            "Get JSON Schema before creating a document.",
            json!({"kind":{"type":"string","enum":["pattern","gesture","look","scene","budget","battle","flight","skill","style","behavior","accord","melee","trial"]}}),
            &["kind"],
            false,
        ),
        definition(
            "behavior_get",
            "Read a reusable particle behavior, its saved references and its revision.",
            read.clone(),
            &["id"],
            false,
        ),
        definition(
            "style_get",
            "Read a shared skill style and its revision.",
            read.clone(),
            &["id"],
            false,
        ),
        definition(
            "pattern_get",
            "Read a saved particle pattern, its policy and revision.",
            read.clone(),
            &["id"],
            false,
        ),
        definition(
            "scene_get",
            "Read a saved master timeline, including its budget and revision.",
            read,
            &["id"],
            false,
        ),
        definition(
            "scene_plan",
            "Validate and allocate a draft scene or saved id. Pass exactly one. Returns original, staggered and optimized metrics, suggested timelines and observer forecasts. Set segments to restore detail in quiet intervals. No writes.",
            json!({"id":id,"document":{"type":"object"},"segments":{"type":"boolean"}}),
            &[],
            false,
        ),
        definition(
            "scene_frame",
            "Inspect a draft or saved scene at a tick. One of document/id. Optional demo uses elapsed ticks along the named run. Otherwise use master ticks. Optional zero-based observer, otherwise near. Returns counts and up to 256 sample sites.",
            json!({"id":id,"document":{"type":"object"},"tick":{"type":"integer","minimum":0},"demo":{"type":"string"},"observer":{"type":"integer","minimum":0}}),
            &["tick"],
            false,
        ),
        definition(
            "project_check",
            "Check generated files, dependencies and load/tick hooks without writing.",
            json!({}),
            &[],
            false,
        ),
    ];
    let mut publish = json!({"scenes":{"type":"array","items":id,"uniqueItems":true,"minItems":1,"maxItems":mcfx::publish::MAX_SCENES},
       "heap_mib":{"type":"integer","minimum":256,"maximum":131072},"compare":{"type":"boolean"}});
    defs.push(definition("publish_plan","Dry-run selected scene IDs as a game pack. Returns dependencies, commands, estimated retained heap and a revision. Optional compare also compiles all project effects and scenes for comparison.",publish.clone(),&["scenes"],false));
    if write {
        publish["revision"] = json!({"type":"string","description":"Exact publish_plan revision"});
        defs.push(definition("publish_zip","Write a verified standalone ZIP under project dist/mcfx, preserving project sources. Requires a current publish_plan revision.",publish,&["scenes","revision"],true));
        let props = json!({"document":{"type":"object"},"revision":{"type":"string","description":"Use new to create, or supply the exact previous revision to replace."}});
        defs.push(definition(
            "pattern_put",
            "Save an effect pattern under document.id. Keeps any existing policy.",
            props.clone(),
            &["document", "revision"],
            true,
        ));
        defs.push(definition("scene_put","Save a complete validated master timeline under document.id. Use a fresh id to preserve alternatives.",props,&["document","revision"],true));
        defs.push(definition("project_build","Regenerate managed project functions and hook tags, then check them. Does not install or run a server.",json!({}),&[],true));
    }
    defs.extend(cadence::definitions(write));
    defs
}
fn input_scene(p: &Project, args: &V) -> Result<Scene> {
    ensure!(
        args.get("id").is_some() ^ args.get("document").is_some(),
        "provide exactly one of id or document"
    );
    if let Some(doc) = args.get("document") {
        Scene::parse(&serde_json::to_vec(doc)?)
    } else {
        Scene::parse(&p.read_scene(args["id"].as_str().context("missing id")?)?)
    }
}
fn call(
    project: &Project,
    write: bool,
    trials: &mut cadence::Trials,
    tool: &V,
    args: &V,
) -> Result<V> {
    let name = tool["name"].as_str().unwrap();
    let schema = &tool["inputSchema"];
    for key in schema["required"].as_array().unwrap() {
        ensure!(
            args.get(key.as_str().unwrap()).is_some(),
            "required argument {key}"
        );
    }
    for (k, v) in args.as_object().context("object expected")? {
        match schema["properties"][k]["type"].as_str() {
            Some("object") if v.is_object() => (),
            Some("string") if v.is_string() => (),
            Some("integer") if v.is_u64() => (),
            Some("number") if v.is_number() => (),
            Some("array") if v.is_array() => (),
            Some("boolean") if v.is_boolean() => (),
            _ => bail!("unexpected argument or type: {k}"),
        }
    }
    let mut p = project.fresh()?;
    let id = || args["id"].as_str().context("id must be a string");
    Ok(match name {
        "ride_read" | "ride_edit" | "ride_preview" | "ride_optimize" | "ride_retest" => {
            trials.rides(&p, name, args)?
        }
        "motion_read" | "motion_library" | "motion_edit" | "motion_preview" => {
            trials.gestures(&mut p, name, args)?
        }
        "motion_store" if write => trials.gestures(&mut p, name, args)?,
        "appearance_read" | "appearance_compare" | "appearance_preview" | "appearance_retest" => {
            trials.appearance(&p, name, args)?
        }
        "cadence_compare" => trials.compare(&p, args)?,
        "cadence_preview" => trials.preview(&p, args)?,
        "selection_read" | "viewport_capture" | "contour_analyze" | "contour_optimize"
        | "stroke_repair" | "candidate_compare" | "candidate_render" | "experiment_history"
        | "observer_review" | "observer_plan" => trials.workflow(&p, name, args)?,
        "cadence_apply" | "cadence_undo" | "motion_apply" | "motion_undo" | "appearance_apply"
        | "ride_apply" | "ride_undo" | "appearance_undo"
            if write =>
        {
            trials.commit(&mut p, name, args)?
        }
        "project_list" => {
            json!({"label":p.label,"namespace":p.namespace,"minecraft_version":"1.21.8","patterns":p.effects,"scenes":p.scenes,"battles":p.battles,"flights":p.flights,"skills":p.skills,"trials":p.trials,"styles":p.styles,"behaviors":p.behaviors,"stroke_motions":p.gestures,"shared_looks":p.looks,"writable":write})
        }
        "particle_catalog" => {
            use mcfx::particle::{Kind, QUEUES, catalog};
            let q = args["query"].as_str().unwrap_or("").trim().to_lowercase();
            let writable = args["writable_only"].as_bool().unwrap_or(false);
            let items: Vec<_> = catalog()
                .iter()
                .filter_map(|e| {
                    let id = e["id"].as_str()?;
                    let kind = Kind::find(id);
                    if (writable && kind.is_none())
                        || (!id.contains(&q)
                            && !kind
                                .is_some_and(|k| k.name().contains(&q) || k.group().contains(&q)))
                    {
                        return None;
                    }
                    let mut row =
                        json!({"id":id,"writable":kind.is_some(),"config_type":e["config"]});
                    if let Some(k) = kind {
                        let mut out = json!({"particle":id});
                        if !k.config().is_null() {
                            out["config"] = k.config();
                        }
                        row["name"] = json!(k.name());
                        row["queue"] = json!(QUEUES[k.queue()]);
                        row["resources"] = json!(k.resources());
                        row["output"] = out;
                    }
                    Some(row)
                })
                .collect();
            json!({"minecraft_version":"1.21.8","count":items.len(),"particles":items})
        }
        "behavior_get" => {
            let (asset, bytes) = p.read_behavior(id()?)?;
            json!({"document":asset,"users":p.behavior_users(id()?)?,"revision":revision(&bytes)})
        }
        "style_get" => {
            let bytes = p.style_bytes(id()?)?;
            json!({"document":mcfx::style::Style::parse(&bytes)?,"revision":revision(&bytes)})
        }
        "schema_get" => {
            let s = match args["kind"].as_str() {
                Some("look") => include_str!("../schema/look-v1.schema.json"),
                Some("gesture") => include_str!("../schema/gesture-v1.schema.json"),
                Some("behavior") => include_str!("../schema/behavior-v1.schema.json"),
                Some("scene") => include_str!("../schema/scene-v1.schema.json"),
                Some("pattern") => include_str!("../schema/effect-v1.schema.json"),
                Some("style") => include_str!("../schema/style-v1.schema.json"),
                Some("trial") => include_str!("../schema/trial-v1.schema.json"),
                Some("melee") => include_str!("../schema/melee-v1.schema.json"),
                Some("accord") => include_str!("../schema/accord-v1.schema.json"),
                Some("skill") => include_str!("../schema/skill-v1.schema.json"),
                Some("flight") => include_str!("../schema/flight-v1.schema.json"),
                Some("battle") => include_str!("../schema/battle-v1.schema.json"),
                Some("budget") => include_str!("../schema/budget-v1.schema.json"),
                _ => bail!("unknown kind"),
            };
            serde_json::from_str(s)?
        }
        "runtime_analyze" => {
            let bytes = p.read(id()?)?;
            let policy = p
                .read_policy(id()?)?
                .as_deref()
                .map(Policy::parse)
                .transpose()?
                .unwrap_or_default();
            let distances = if let Some(input) = args.get("distances") {
                serde_json::from_value::<Vec<f64>>(input.clone())?
            } else {
                mcfx::audience::DISTANCES.to_vec()
            };
            mcfx::audience::analyze(&bytes, &policy, &distances)?
        }
        "pattern_get" => {
            let bytes = p.read(id()?)?;
            let policy = p
                .read_policy(id()?)?
                .as_deref()
                .map(Policy::parse)
                .transpose()?;
            json!({"document":serde_json::from_slice::<V>(&bytes)?,"revision":revision(&bytes),"policy":policy})
        }
        "asset_catalog" => json!(mcfx::trial::catalog::scan(&p)),
        "trial_plan" => {
            let bytes = if args["document"].is_object() {
                serde_json::to_vec(&args["document"])?
            } else {
                p.read_trial(id()?)?
            };
            let plan = mcfx::trial::Trial::parse(&bytes)?.resolve(Some(&p))?;
            let mut timeline = plan.timeline();
            if args["visual_check"] == true {
                timeline["visual_check"] = plan.visual_check()?;
            }
            timeline
        }
        "melee_plan" => {
            let d = mcfx::melee::Melee::read(&serde_json::to_vec(&args["document"])?)?;
            let r = d.resolve()?.simulate()?;
            let mut out =
                json!({"summary":r.playback.stats,"digest":r.digest,"events":mcfx::melee::EVENTS});
            if let Some(t) = args.get("tick") {
                let i = usize::try_from(t.as_u64().context("invalid tick")?)?;
                out["tick"] = json!(r.ticks.get(i).context("melee tick out of range")?);
            }
            out
        }
        "accord_plan" => {
            let mut d = mcfx::accord::Accord::parse(&serde_json::to_vec(&args["document"])?)?;
            if let Some(v) = args.get("stagger") {
                d.stagger(
                    u32::try_from(v.as_u64().context("invalid stagger")?)?,
                    Some(&p),
                )?;
            }
            let plan = d.resolve(Some(&p))?;
            let run = plan.simulate();
            let mut out = json!({"summary":run.playback.stats,"cues":d.cues});
            if let Some(t) = args.get("tick") {
                let t = u32::try_from(t.as_u64().context("invalid tick")?)?;
                ensure!(t < plan.duration, "accord tick out of range");
                out["tick"] = json!(run.playback.rows[t as usize]);
                out["allocation"] = json!(run.ticks[t as usize]);
                out["order"] = json!(
                    plan.order(t)
                        .iter()
                        .map(|&i| &plan.lanes[i].cue.id)
                        .collect::<Vec<_>>()
                );
            }
            out
        }
        "skill_plan" => {
            let doc = mcfx::skill::Skill::parse(&p.read_skill(id()?)?)?;
            let plan = doc.resolve(Some(&p))?;
            let run = plan.simulate()?;
            let mut out = json!({"summary":run.playback.stats,"document":doc});
            if let Some(t) = args.get("tick") {
                let t = u32::try_from(t.as_u64().context("invalid tick")?)?;
                ensure!(
                    t < plan.period * doc.training.rounds,
                    "skill tick out of range"
                );
                let age = t % plan.period;
                out["tick"] = json!(run.playback.rows[age as usize]);
                if let Some(load) = run.quality.get(age as usize) {
                    out["quality"] = json!(load);
                }
                out["area_decisions"] = json!(
                    run.decisions
                        .iter()
                        .filter(|d| d.tick == age)
                        .collect::<Vec<_>>()
                );
                out["power_skips"] = json!(
                    run.gated
                        .iter()
                        .filter(|s| s.tick == age)
                        .collect::<Vec<_>>()
                );
                out["events"] = json!(
                    run.events
                        .iter()
                        .filter(|e| e.tick == age)
                        .collect::<Vec<_>>()
                );
            }
            out
        }
        "flight_plan" => {
            let doc = p.read_flight(id()?)?;
            let run = doc.simulate()?;
            let mut out = json!({"summary":run.stats,"document":doc});
            if let Some(t) = args.get("tick") {
                let t = u32::try_from(t.as_u64().context("invalid tick")?)?;
                ensure!(t < doc.period() * doc.rounds, "flight tick out of range");
                out["tick"] = json!(run.rows[(t % doc.period()) as usize]);
            }
            out
        }
        "battle_plan" => {
            let mut b = p.read_battle(id()?)?;
            if let Some(m) = args.get("mode") {
                b.mode = serde_json::from_value(m.clone())?;
            }
            let roster = b.load(&p.root.join("content/mcfx-battles"))?;
            let run = b.simulate(&roster, None)?;
            let mut out = json!({"document":b,"summary":run.summary});
            if let Some(t) = args.get("tick") {
                let t = usize::try_from(t.as_u64().context("invalid tick")?)?;
                out["tick"] = json!(run.rows.get(t).context("battle tick out of range")?);
            }
            out
        }
        "scene_get" => {
            let bytes = p.read_scene(id()?)?;
            json!({"document":serde_json::from_slice::<V>(&bytes)?,"revision":revision(&bytes)})
        }
        "scene_plan" | "scene_frame" => {
            let doc = input_scene(&p, args)?;
            let lib = p.scene_library(&doc)?;
            if name == "scene_plan" {
                let plan = match args.get("segments").map(V::as_bool) {
                    Some(Some(true)) => Plan::segmented(&doc, &lib)?,
                    Some(None) => anyhow::bail!("segments must be boolean"),
                    _ => Plan::compute(&doc, &lib)?,
                };
                let mut report = plan.report(&doc, &lib)?;
                report["dependencies"] = doc.dependencies(&lib);
                if !doc.runtime.empty() {
                    report["runtime"] = doc
                        .runtime
                        .report(&doc, &mcfx::scene::Mix::new(&doc, &lib, Some(0.))?)?;
                }
                report
            } else {
                let t = u32::try_from(args["tick"].as_u64().context("invalid tick")?)?;
                let view = if let Some(a) = args.get("observer") {
                    View::Observer(
                        *doc.budget
                            .observers
                            .get(usize::try_from(a.as_u64().context("invalid observer")?)?)
                            .context("observer out of range")?,
                    )
                } else {
                    View::Uniform(Some(0.))
                };
                let mut cursor = doc.runtime.cursor();
                cursor.pos = t;
                if let Some(id) = args.get("demo") {
                    let demo = doc
                        .runtime
                        .demos
                        .iter()
                        .find(|d| id == &d.id)
                        .context("unknown demo")?;
                    cursor = doc
                        .runtime
                        .trace(&doc, Some(demo))?
                        .get(t as usize)
                        .cloned()
                        .context("demo tick out of range")?;
                }
                let events = doc
                    .runtime
                    .hooks
                    .iter()
                    .filter(|h| h.at(&doc) == Some(cursor.pos))
                    .map(|h| &h.id)
                    .collect::<Vec<_>>();
                let frame = doc.instance_frame(&lib, &cursor, view, None)?;
                let requested = frame
                    .iter()
                    .map(|s| u64::from(s.dust.count.max(1)))
                    .sum::<u64>();
                json!({"tick":t,"position":cursor.pos,"callbacks":events,"commands":frame.len(),"requested":requested,"sites":&frame[..frame.len().min(256)],"truncated":frame.len()>256})
            }
        }
        "scene_put" | "pattern_put" if write => {
            let data = &args["document"];
            let key = data["id"].as_str().context("document.id required")?;
            let rev = args["revision"].as_str().context("revision required")?;
            let old = if rev == "new" {
                None
            } else {
                let (bytes, current) = if name == "pattern_put" {
                    let original = p.raw_effect(key)?;
                    let current = revision(&p.resolve_behaviors(original.clone())?);
                    (original, current)
                } else {
                    let scene = p.read_scene(key)?;
                    let current = revision(&scene);
                    (scene, current)
                };
                ensure!(
                    current == rev,
                    "revision conflict, reload the saved document"
                );
                Some(bytes)
            };
            let bytes = if name == "pattern_put" {
                let bytes = serde_json::to_vec(data)?;
                p.save(key, &bytes, old.as_deref())?;
                p.read(key)?
            } else {
                let scene = Scene::parse(&serde_json::to_vec(data)?)?;
                p.save_scene(&scene, old.as_deref())?
            };
            json!({"id":key,"revision":revision(&bytes),"built":false})
        }
        "publish_plan" | "publish_zip" => {
            let selected = args["scenes"].as_array().context("expected scene list")?;
            ensure!(
                selected.len() <= mcfx::publish::MAX_SCENES,
                "too many scenes"
            );
            let scenes = selected
                .iter()
                .map(|v| v.as_str().map(str::to_owned).context("expected scene ID"))
                .collect::<Result<Vec<_>>>()?;
            let heap = args["heap_mib"]
                .as_u64()
                .map(u32::try_from)
                .transpose()?
                .unwrap_or(mcfx::publish::DEFAULT_HEAP);
            let mut plan =
                p.publication(&scenes, heap, args["compare"].as_bool().unwrap_or(false))?;
            if name == "publish_zip" {
                ensure!(write, "read only");
                plan.ensure_revision(args["revision"].as_str().context("missing revision")?)?;
                let out = p.publication_path(&plan)?;
                plan.write(&out, false)?;
                plan.report["output"] = json!(out.strip_prefix(&p.root)?);
                plan.report["checked"] = json!(true);
            }
            plan.report
        }
        "project_build" | "project_check" => {
            if name == "project_build" {
                ensure!(write, "read only");
                p.build(false)?;
            }
            p.build(true)?;
            json!({"checked":true,"patterns":p.effects.len(),"scenes":p.scenes.len(),"namespace":p.namespace})
        }
        _ => bail!("unknown tool"),
    })
}

struct Session {
    project: Project,
    trials: cadence::Trials,
    write: bool,
    initialized: bool,
    ready: bool,
}
fn error(id: &V, code: i32, msg: &str) -> V {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}})
}
impl Session {
    fn dispatch(&mut self, req: V) -> Option<V> {
        let id = &req["id"];
        if req["jsonrpc"] != "2.0"
            || !req["method"].is_string()
            || req.get("id").is_some() && !(id.is_string() || id.is_i64() || id.is_u64())
        {
            return Some(error(&V::Null, -32600, "Invalid request"));
        }
        let method = req["method"].as_str()?;
        let params = &req["params"];
        if req.get("id").is_none() {
            if self.initialized && method == "notifications/initialized" {
                self.ready = true;
            }
            return None;
        }
        let out = match method {
            "ping" => json!({}),
            "initialize" if !self.initialized => {
                let Some(v) = params["protocolVersion"].as_str() else {
                    return Some(error(id, -32602, "Missing protocol version"));
                };
                self.initialized = true;
                let protocol = match v {
                    "2024-11-05" | "2025-03-26" | "2025-06-18" => v,
                    _ => REV,
                };
                json!({"protocolVersion":protocol,"capabilities":{"tools":{"listChanged":false}},
                       "serverInfo":{"name":"mcfx-studio","version":env!("CARGO_PKG_VERSION")},
                       "instructions":"Read project_list first. Use selection_read on a copied Studio draft, contour_optimize for bounded offline continuity trials or stroke_repair for a local rule, candidate_compare and candidate_render to inspect results, then cadence_preview before requesting approval. For precise colour work use appearance_read, appearance_compare with mode=color, then appearance_preview. Treat review_tie and keep_original as no automatic choice. Observer evidence must be supplied separately. Proposal and undo tokens expire when this process closes. Reopen changed documents in Studio."})
            }
            _ if !self.ready => return Some(error(id, -32002, "Initialize the session first")),
            "tools/list" => json!({"tools":tools(self.write)}),
            "tools/call" => {
                let Some(t) = tools(self.write)
                    .into_iter()
                    .find(|t| t["name"] == params["name"])
                else {
                    return Some(error(id, -32602, "Unknown tool or write disabled"));
                };
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match call(&self.project, self.write, &mut self.trials, &t, &args) {
                    Ok(mut value) => {
                        let image = match t["name"].as_str() {
                            Some("viewport_capture" | "candidate_render") => {
                                value.as_object_mut().and_then(|v| v.remove("image_png"))
                            }
                            _ => None,
                        };
                        let mut content = vec![json!({"type":"text","text":value.to_string()})];
                        if let Some(data) = image {
                            content
                                .push(json!({"type":"image","mimeType":"image/png","data":data}));
                        }
                        json!({"isError":false,"content":content,"structuredContent":value})
                    }
                    Err(e) => {
                        json!({"isError":true,"content":[{"type":"text","text":format!("{e:#}")}]})
                    }
                }
            }
            _ => return Some(error(id, -32601, "Method not found")),
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":out}))
    }
}
pub fn run(path: &Path, write: bool) -> Result<()> {
    let mut session = Session {
        project: Project::open(path)?,
        trials: cadence::Trials::default(),
        write,
        initialized: false,
        ready: false,
    };
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut buf = vec![];
    loop {
        buf.clear();
        if input.by_ref().take(MAX + 1).read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        let msg = if buf.len() as u64 > MAX {
            if !buf.ends_with(b"\n") {
                input.skip_until(b'\n')?;
            }
            Some(error(&V::Null, -32600, "Request exceeds 8 MiB"))
        } else {
            match serde_json::from_slice::<V>(&buf) {
                Ok(req) => session.dispatch(req),
                Err(_) => Some(error(&V::Null, -32700, "Parse error")),
            }
        };
        if let Some(msg) = msg {
            serde_json::to_writer(&mut output, &msg)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
    Ok(())
}
