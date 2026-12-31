use anyhow::Result;
use mcfx::scene::{Clip, Scene};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

fn exercise(dir: &Path, write: bool) -> Result<()> {
    let motions = dir.join("content/mcfx-behaviors");
    fs::create_dir_all(&motions)?;
    fs::write(
        motions.join("glide.behavior.json"),
        serde_json::to_vec(&json!({
            "id":"glide","format":"mcfx-behavior-v1","label":"直飞",
            "behaviors":[{"kind":"glide","start":0,"end":100,"percent":true}]
        }))?,
    )?;
    let styles = dir.join("content/mcfx-styles");
    fs::create_dir_all(&styles)?;
    fs::write(
        styles.join("ivory.style.json"),
        include_bytes!("../examples/shade/ivory.style.json"),
    )?;
    let skills = dir.join("content/mcfx-skills");
    fs::create_dir_all(&skills)?;
    fs::write(
        skills.join("icecast.skill.json"),
        include_bytes!("../examples/seal/icecast.skill.json"),
    )?;
    fs::write(
        skills.join("brcross.skill.json"),
        include_bytes!("../examples/breach/brcross.skill.json"),
    )?;
    fs::write(
        skills.join("vcurved.skill.json"),
        include_bytes!("../examples/veil/vcurved.skill.json"),
    )?;
    let flights = dir.join("content/mcfx-flights");
    fs::create_dir_all(&flights)?;
    fs::write(
        flights.join("volley.flight.json"),
        include_bytes!("../examples/volley/volley.flight.json"),
    )?;
    fs::write(
        flights.join("chain.flight.json"),
        include_bytes!("../examples/chain/chain.flight.json"),
    )?;
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mcfx"));
    cmd.args(["mcp", "--project"]).arg(dir);
    if write {
        cmd.arg("--write");
    }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    {
        let mut id = 0;
        let mut send = |method: &str, params: Value| -> Result<Value> {
            id += 1;
            let mut message = json!({"jsonrpc":"2.0","method":method,"params":params});
            let notify = method.starts_with("notifications/");
            if !notify {
                message["id"] = json!(id);
            }
            writeln!(input, "{message}")?;
            if notify {
                return Ok(Value::Null);
            }
            let mut line = String::new();
            output.read_line(&mut line)?;
            let msg: Value = serde_json::from_str(&line)?;
            assert_eq!(msg["id"], id);
            Ok(msg)
        };
        assert_eq!(send("tools/list", json!({}))?["error"]["code"], -32002);
        let ver = if write { "2025-11-25" } else { "2025-03-26" };
        let init = send(
            "initialize",
            json!({"protocolVersion":ver,"capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}),
        )?;
        assert_eq!(init["result"]["protocolVersion"], ver);
        send("notifications/initialized", json!({}))?;
        assert_eq!(send("ping", json!({}))?["result"], json!({}));
        let tools = send("tools/list", json!({}))?;
        assert_eq!(
            tools["result"]["tools"].as_array().unwrap().len(),
            if write { 57 } else { 44 }
        );
        let published = tools["result"]["tools"].as_array().unwrap();
        for name in [
            "ride_read",
            "ride_optimize",
            "ride_retest",
            "ride_edit",
            "ride_preview",
            "ride_apply",
            "ride_undo",
        ] {
            let visible = published.iter().any(|tool| tool["name"] == name);
            assert_eq!(
                visible,
                write || !matches!(name, "ride_apply" | "ride_undo"),
                "{name}"
            );
        }
        let mut call = |name: &str, arguments: Value| {
            send("tools/call", json!({"name":name,"arguments":arguments}))
        };
        let result = |v: Value| {
            assert_eq!(v["result"]["isError"], false, "{v}");
            v["result"]["structuredContent"].clone()
        };
        gesture_workflow(dir, write, &mut call)?;
        screen_workflow(dir, write, &mut call)?;
        optimize_workflow(dir, write, &mut call)?;
        let project = result(call("project_list", json!({}))?);
        assert_eq!(project["writable"], write);
        assert_eq!(project["styles"], json!(["ivory"]));
        assert_eq!(project["behaviors"], json!(["glide"]));
        assert_eq!(
            result(call("behavior_get", json!({"id":"glide"}))?)["document"]["label"],
            "直飞"
        );
        assert_eq!(
            result(call("schema_get", json!({"kind":"behavior"}))?)["type"],
            "object"
        );
        assert_eq!(
            result(call("style_get", json!({"id":"ivory"}))?)["document"]["label"],
            "月白"
        );
        assert_eq!(
            result(call("schema_get", json!({"kind":"accord"}))?)["type"],
            "object"
        );
        assert_eq!(
            result(call("schema_get", json!({"kind":"melee"}))?)["type"],
            "object"
        );
        assert_eq!(
            result(call("schema_get", json!({"kind":"trial"}))?)["type"],
            "object"
        );
        assert!(result(call("asset_catalog", json!({}))?)["样式/ivory"].is_object());
        let doc = mcfx::trial::Trial::demo(1, mcfx::accord::Policy::Fair);
        let plan = result(call("trial_plan", json!({"document":doc}))?);
        assert_eq!(plan["lanes"][0]["signals"].as_array().unwrap().len(), 18);
        assert_eq!(plan["summary"]["area_hits"], 1);
        let doc = mcfx::trial::Trial::slip(1, mcfx::accord::Policy::Fair);
        let plan = result(call(
            "trial_plan",
            json!({"document":doc,"visual_check":true}),
        )?);
        assert_eq!(plan["visual_check"]["differences"], 0);
        assert_eq!(
            plan["visual_check"]["variants"].as_array().unwrap().len(),
            10
        );
        assert_eq!(plan["collisions"]["budget"]["peak"], 48);
        assert_eq!(
            plan["collisions"]["frames"][7]["shots"][0]["pairs"][0]["entry"],
            88
        );
        let fight = mcfx::melee::Melee::demo(2, mcfx::melee::Policy::Fair);
        let run = result(call("melee_plan", json!({"document":fight,"tick":13}))?);
        assert_eq!(run["summary"]["combos"], 2);
        assert_eq!(run["tick"]["events"][1]["kind"], 3);
        let doc = mcfx::accord::Accord::demo(1, mcfx::accord::Policy::Fair);
        let joint = result(call("accord_plan", json!({"document":doc,"tick":16}))?);
        assert_eq!(joint["allocation"]["lanes"].as_array().unwrap().len(), 2);
        assert_eq!(joint["summary"]["peak_sites"], 34);
        assert_eq!(
            result(call("schema_get", json!({"kind":"style"}))?)["type"],
            "object"
        );
        assert_eq!(result(call("particle_catalog", json!({}))?)["count"], 114);
        assert_eq!(
            result(call("particle_catalog", json!({"writable_only":true}))?)["count"],
            20
        );
        let gradient = result(call("particle_catalog", json!({"query":"渐变"}))?);
        assert_eq!(
            gradient["particles"][0]["output"]["particle"],
            "minecraft:dust_color_transition"
        );
        if !write {
            assert_eq!(project["skills"], json!(["brcross", "icecast", "vcurved"]));
            let sweep = result(call("skill_plan", json!({"id":"brcross","tick":64}))?);
            assert_eq!(sweep["summary"]["area_tests"], 288);
            let tests = sweep["area_decisions"].as_array().unwrap();
            assert_eq!(tests.len(), 16);
            assert!(tests.iter().any(|d| d["slot"] == 1
                && d["target"] == 0
                && d["tick"] == 20
                && d["verdict"] == "repeat"));
            assert_eq!(sweep["power_skips"], json!([]));
            let curved = result(call("skill_plan", json!({"id":"vcurved","tick":16}))?);
            assert_eq!(curved["summary"]["quality"]["missing"], 0);
            assert_eq!(curved["quality"]["levels"], json!([4, 1, 5, 9, 0]));
            assert_eq!(curved["tick"]["commands"], 23);
            let skill = result(call("skill_plan", json!({"id":"icecast","tick":20}))?);
            assert_eq!(skill["summary"]["zones"], 1);
            assert_eq!(skill["events"][0]["signal"], "hit");
            assert_eq!(
                call("skill_plan", json!({"id":"icecast","tick":60}))?["result"]["isError"],
                true
            );
            assert_eq!(project["flights"], json!(["chain", "volley"]));
            let linked = result(call("flight_plan", json!({"id":"chain","tick":8}))?);
            assert_eq!(linked["tick"]["chain"]["spawned"], 7);
            assert_eq!(linked["summary"]["chain"]["finished"], 17);
            let flight = result(call("flight_plan", json!({"id":"volley","tick":0}))?);
            assert_eq!(flight["tick"]["active"], 6);
            assert_eq!(flight["summary"]["events"]["hit"], 7);
            assert_eq!(
                call("flight_plan", json!({"id":"volley","tick":30}))?["result"]["isError"],
                true
            );
            assert_eq!(project["battles"], json!(["duo"]));
            assert_eq!(
                result(call("schema_get", json!({"kind":"battle"}))?)["type"],
                "object"
            );
            let plan = result(call(
                "battle_plan",
                json!({"id":"duo","tick":0,"mode":"dynamic"}),
            )?);
            assert_eq!(plan["tick"]["active"], 2);
            assert_eq!(plan["summary"]["peak_instances"], 2);
            assert!(plan["tick"]["commands"].as_u64().unwrap() <= 40);
            assert_eq!(
                result(call("battle_plan", json!({"id":"duo","mode":"full"}))?)["summary"]["peak_sites"],
                336
            );
            for bad in [
                json!({"id":"duo","tick":99999}),
                json!({"id":"../duo"}),
                json!({"id":"duo","mode":"invalid"}),
            ] {
                assert_eq!(call("battle_plan", bad)?["result"]["isError"], true);
            }
        }
        if !write {
            assert_eq!(
                call("publish_zip", json!({"scenes":["master"]}))?["error"]["code"],
                -32602
            );
        }
        assert_eq!(
            result(call("schema_get", json!({"kind":"scene"}))?)["type"],
            "object"
        );
        for x in [
            json!({"id":"../../file"}),
            json!({"id":"fall","path":"file"}),
            json!({"id":false}),
        ] {
            assert_eq!(call("pattern_get", x)?["result"]["isError"], true);
        }
        if !write {
            assert_eq!(call("project_build", json!({}))?["error"]["code"], -32602);
            assert_eq!(
                result(call("scene_get", json!({"id":"master"}))?)["document"]["label"],
                "updated"
            );
        } else {
            let source: Value = serde_json::from_str(include_str!("../examples/fall.mcfx.json"))?;
            let saved = result(call(
                "pattern_put",
                json!({"document":source,"revision":"new"}),
            )?);
            assert_eq!(
                result(call("pattern_get", json!({"id":"fall"}))?)["revision"],
                saved["revision"]
            );
            let mut d = Scene::empty("master");
            d.clips.push(Clip::new("fall", 5));
            assert_eq!(
                result(call("scene_plan", json!({"document":d}))?)["before"]["peak_sites"],
                168
            );
            assert_eq!(
                result(call("scene_plan", json!({"document":d,"segments":true}))?)["after"]["peak_sites"],
                168
            );
            assert_eq!(
                call("scene_get", json!({"id":"master"}))?["result"]["isError"],
                true
            );
            let args = json!({"document":d,"revision":"new"});
            let rev = result(call("scene_put", args.clone())?)["revision"].clone();
            let old_plan = result(call("publish_plan", json!({"scenes":["master"]}))?);
            assert!(!dir.join("dist").exists());
            assert_eq!(call("scene_put", args)?["result"]["isError"], true);
            d.label = "updated".into();
            let args = json!({"document":d,"revision":rev});
            result(call("scene_put", args.clone())?);
            assert_eq!(
                call(
                    "publish_zip",
                    json!({"scenes":["master"],"revision":old_plan["revision"]})
                )?["result"]["isError"],
                true
            );
            let plan = result(call(
                "publish_plan",
                json!({"scenes":["master"],"compare":true}),
            )?);
            assert!(plan["full_load"]["commands"].as_u64().is_some());
            let args_zip = json!({"scenes":["master"],"revision":plan["revision"]});
            let bundle = result(call("publish_zip", args_zip)?);
            let out = dir.join(bundle["output"].as_str().unwrap());
            assert!(out.is_file() && out.starts_with(dir.join("dist/mcfx")));
            assert_eq!(call("scene_put", args)?["result"]["isError"], true);
            assert_eq!(
                call("scene_frame", json!({"id":"master","tick":0,"observer":99}))?["result"]["isError"],
                true
            );
            assert_eq!(
                result(call(
                    "scene_frame",
                    json!({"id":"master","tick":0,"observer":0})
                )?)["commands"],
                168
            );
            assert_eq!(result(call("project_build", json!({}))?)["checked"], true);
        }
        assert_eq!(result(call("project_check", json!({}))?)["scenes"], 1);
        appearance_walkthrough(dir, write, &mut call)?;
        palette_walkthrough(dir, write, &mut call)?;
        if !write {
            motion_walkthrough(dir, &mut call)?;
        }
    }
    drop(input);
    assert!(child.wait()?.success());
    Ok(())
}

#[test]
fn stdio_roundtrip_across_agent_and_studio_project() -> Result<()> {
    let tmp = std::env::temp_dir().join(format!(
        "mcfx-mcp-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&tmp)?;
    fs::create_dir_all(tmp.join("src/game"))?;
    fs::write(
        tmp.join("src/game/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    fs::write(
        tmp.join("project.json"),
        r#"{"minecraft_version":"1.21.8","id":"game","namespace":"game","datapack":"src/game"}"#,
    )?;
    let result = exercise(&tmp, true).and_then(|_| {
        let mut doc = mcfx::battle::Battle {
            id: "duo".into(),
            commands: 40,
            ..Default::default()
        };
        let slot = mcfx::battle::Cast {
            scene: "master".into(),
            ..Default::default()
        };
        doc.casts = vec![slot.clone(), slot];
        let battles = tmp.join("content/mcfx-battles");
        fs::create_dir_all(&battles)?;
        fs::write(battles.join("duo.battle.json"), serde_json::to_vec(&doc)?)?;
        exercise(&tmp, false)
    });
    fs::remove_dir_all(tmp)?;
    result
}

// The projection, repair, feedback and confirmation paths use the same live
// stdio session as the legacy tools. The receipt below is synthetic test data.
fn screen_workflow(
    dir: &Path,
    write: bool,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    let ok = |answer: Value| {
        assert_eq!(answer["result"]["isError"], false, "{answer}");
        answer["result"]["structuredContent"].clone()
    };
    let original = include_bytes!("../examples/line74.mcfx.json");
    let path = dir.join("content/mcfx/line74.mcfx.json");
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, original)?;
    let doc: Value = serde_json::from_slice(original)?;
    let layer = &doc["emitters"][0];
    let emitter = &layer["id"];
    let mut draft = mcfx::exchange::Draft::copy(&doc, &Default::default())?;
    draft.selection = Some(mcfx::exchange::Selection {
        emitter: emitter.as_str().unwrap().to_owned(),
        tick: 96,
    });
    let read = ok(call("selection_read", json!({"draft":draft}))?);
    assert_eq!(read["emitters"], json!([emitter]));
    assert_eq!(read["tick"], 96);
    assert!(read["layers"][0]["cameras"].as_array().unwrap().len() >= 2);

    let selection = json!({"start":91,"end":102,"arc":[0.52,0.76]});
    let analysis = ok(call("contour_analyze", json!({"draft":draft}))?);
    assert_eq!(analysis["metrics"]["evidence"], "offline_estimate");
    assert_eq!(
        analysis["metrics"]["layers"][0]["screen"]["frame"]["active"], true,
        "{analysis}"
    );
    let preview = call("viewport_capture", json!({"draft":draft,"history_ticks":3}))?;
    let png = &preview["result"]["content"][1];
    assert_eq!(png["mimeType"], "image/png");
    assert!(png["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    let preview = ok(preview);
    assert!(preview.get("image_png").is_none());
    assert_eq!(preview["panels"][0]["tick"], 96);

    let trial = ok(call(
        "stroke_repair",
        json!({"draft":draft,"selection":selection,
            "variants":[{"name":"补弧","action":"density","strength":0.7},{"name":"保留","action":"protect"}]}),
    )?);
    let a = &trial["variants"][0]["proposal"];
    let b = &trial["variants"][1]["proposal"];
    assert!(a.is_string() && b.is_string(), "{trial}");
    let compare = ok(call("candidate_compare", json!({"proposals":[a,b]}))?);
    assert_eq!(compare["screen_comparable"], true);
    assert_eq!(compare["observer_coverage"], "none");
    assert_eq!(compare["trials"][1]["delta_vs_first"]["commands"], 0.0);
    let contact = ok(call(
        "candidate_render",
        json!({"proposal":a,"ticks":[95,96],"cameras":[0,1]}),
    )?);
    assert_eq!(contact["panels"].as_array().unwrap().len(), 4);
    assert_eq!(contact["panels"][2]["tick"], 96);
    assert_eq!(contact["panels"][2]["camera"], 0);

    let second = ok(call(
        "cadence_compare",
        json!({"proposal":a,"emitters":[emitter],
        "variants":[{"name":"镜头","settings":{"screen":{"cameras":[{"name":"正面","eye":[1,3,10]}]}}}]}),
    )?);
    let sibling = &second["variants"][0]["proposal"];
    assert!(sibling.is_string(), "{second}");
    let compare = ok(call("candidate_compare", json!({"proposals":[a,sibling]}))?);
    assert_eq!(compare["screen_comparable"], false);
    assert!(compare["trials"][1]["delta_vs_first"].get("gap").is_none());
    let view = ok(call(
        "cadence_preview",
        json!({"proposal":sibling,"tick":96}),
    )?);
    let patched = draft.preview(&view["studio_patch"].to_string())?;
    let screen = &patched.document["emitters"][0]["cadence"]["screen"];
    let original_screen = &layer["cadence"]["screen"];
    assert_eq!(screen["gap_px"], original_screen["gap_px"]);
    let rules = screen["rules"].as_array().unwrap();
    assert_eq!(
        rules.len(),
        1 + original_screen["rules"].as_array().map_or(0, Vec::len)
    );
    assert_eq!(rules.last().unwrap()["action"], "density");
    assert_eq!(rules.last().unwrap()["strength"], 0.7);
    assert_eq!(rules.last().unwrap()["arc"], selection["arc"]);
    draft.selection.as_mut().unwrap().tick = 97;
    assert!(draft.preview(&view["studio_patch"].to_string()).is_err());
    let history = ok(call("experiment_history", json!({"proposal":a}))?);
    assert_eq!(history["trials"].as_array().unwrap().len(), 3);
    assert_eq!(history["trials"][0]["parent"], *a);
    assert_eq!(history["trials"][0]["previewed"], true);
    assert_eq!(fs::read(&path)?, original);

    for (tool, bad) in [
        ("selection_read", json!({"draft":draft,"tick":240})),
        (
            "selection_read",
            json!({"draft":draft,"emitters":["absent"]}),
        ),
        ("candidate_render", json!({"proposal":a,"ticks":[7,7]})),
        (
            "candidate_render",
            json!({"proposal":a,"ticks":[1,2,3,4,5],"cameras":[0,1]}),
        ),
        (
            "candidate_render",
            json!({"proposal":a,"ticks":[5],"history_ticks":13}),
        ),
        ("candidate_compare", json!({"proposals":[a,a]})),
        (
            "stroke_repair",
            json!({"draft":draft,"selection":{"start":2,"end":3,"arc":[0.4,1.1]}}),
        ),
        (
            "stroke_repair",
            json!({"draft":draft,"selection":{"start":90,"end":90,"arc":[0.4,0.5]}}),
        ),
        (
            "stroke_repair",
            json!({"draft":draft,"selection":selection,"variants":[{"name":"非法","action":"protect","settings":{"screen":null}}]}),
        ),
    ] {
        assert_eq!(call(tool, bad)?["result"]["isError"], true, "{tool}");
    }
    if write {
        let plan = ok(call(
            "stroke_repair",
            json!({"id":"line74","emitters":[emitter],"selection":selection,
            "variants":[{"name":"保护","action":"protect"}]}),
        )?);
        let proposal = &plan["variants"][0]["proposal"];
        assert_eq!(plan["variants"][0]["eligible"], true, "{plan}");
        let revision = &plan["revision"];
        let apply = json!({"proposal":proposal,"revision":revision,"approve":true});
        assert_eq!(
            call("candidate_compare", json!({"proposals":[proposal,a]}))?["result"]["isError"],
            true
        );
        assert_eq!(
            call("cadence_apply", apply.clone())?["result"]["isError"],
            true
        );
        let reviewed = ok(call(
            "cadence_preview",
            json!({"proposal":proposal,"tick":96,"include_document":true}),
        )?);
        assert_eq!(reviewed["requires_approval"], true);
        assert_eq!(reviewed["review_layers"][0]["id"], *emitter);
        assert_eq!(
            call(
                "cadence_apply",
                json!({"proposal":proposal,"revision":revision})
            )?["result"]["isError"],
            true
        );
        assert_eq!(
            call(
                "cadence_apply",
                json!({"proposal":sibling,"revision":revision,"approve":true})
            )?["result"]["isError"],
            true
        );

        let built = mcfx::pack::compile(
            &serde_json::to_vec_pretty(&reviewed["document"])?,
            "fxline74",
        )?;
        let sha = built.zip_sha256()?;
        let artifact = serde_json::to_value(&built)?;
        let manifest: Value =
            serde_json::from_str(artifact["files"]["mcfx-manifest.json"].as_str().unwrap())?;
        let costs = &manifest["stats"];
        let pack = json!({"id":"line74","sha256":sha,"costs":costs,"duration":240,"loop":false});
        let run = json!({"id":"line74","sha256":sha,"group":"practice","test":"profile","view":"front","trial":1,"maxFrame":25.,"intervalMs":123.,"packets":1,"stalls":[{"tick":96}],"clientIncidents":[]});
        let request = json!({"proposal":proposal,"runs":[run],"manifest":manifest,"pack":pack});
        let review = ok(call("observer_review", request.clone())?);
        assert_eq!(review["evidence"], "supplied_receipts");
        assert_eq!(review["archive_verified"], false);
        assert_eq!(review["needs_attention"], true);
        assert_eq!(
            review["run_keys"],
            json!([["practice", "profile", "front", 1]])
        );
        assert_eq!(review["stalls"], 1);
        assert_eq!(review["packet_differences"], 1);
        for (k, v) in [
            ("/manifest/input_sha256", json!("wrong")),
            ("/runs/0/sha256", json!("wrong")),
            ("/runs", json!([run, run])),
        ] {
            let mut bad = request.clone();
            *bad.pointer_mut(k).unwrap() = v;
            assert_eq!(call("observer_review", bad)?["result"]["isError"], true);
        }
        let history = ok(call("experiment_history", json!({"proposal":proposal}))?);
        assert_eq!(history["trials"][0]["observer"], review);
        assert_eq!(fs::read(&path)?, original);
        let save = ok(call("cadence_apply", apply)?);
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&path)?)?,
            reviewed["document"]
        );
        assert_eq!(
            call(
                "candidate_render",
                json!({"proposal":proposal,"ticks":[100]})
            )?["result"]["isError"],
            true
        );
        ok(call(
            "cadence_undo",
            json!({"undo":save["undo"],"revision":save["revision"]}),
        )?);
    }
    assert_eq!(fs::read(&path)?, original);
    fs::remove_file(path)?;
    Ok(())
}

// A small, fast-moving material line provides a deterministic search budget.
// Run the complete JSON-RPC flow, including an unsaved Studio copy.
fn optimize_workflow(
    dir: &Path,
    write: bool,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    let ok = |answer: Value| {
        assert_eq!(answer["result"]["isError"], false, "{answer}");
        answer["result"]["structuredContent"].clone()
    };
    let mut doc: Value = serde_json::from_str(include_str!("../examples/line74.mcfx.json"))?;
    doc["timeline"]["duration_ticks"] = json!(42);
    let layer = &mut doc["emitters"][0];
    layer["schedule"]["end_tick"] = json!(42);
    layer["schedule"]["interval_ticks"] = json!(4);
    layer["source"]["settings"]["count"] = json!(6);
    layer["source"]["settings"]["write"]["hold"] = json!(33);
    layer["source"]["settings"]["write"]["fade"] = json!(6);
    layer["cadence"]["screen"]["profile"] = json!("screen");
    for frame in layer["transform"]["rotation_deg"]["keyframes"]
        .as_array_mut()
        .unwrap()
    {
        frame["tick"] = json!(frame["tick"].as_u64().unwrap() / 6);
    }
    let original = serde_json::to_vec(&doc)?;
    let path = dir.join("content/mcfx/line74.mcfx.json");
    fs::write(&path, &original)?;
    let draft = mcfx::exchange::Draft::copy(&doc, &Default::default())?;
    let args = if write {
        json!({"id":"line74","max_trials":3})
    } else {
        json!({"draft":draft,"max_trials":3})
    };
    let trial = ok(call("contour_optimize", args)?);
    assert_eq!(trial["ticks"].as_array().unwrap().len(), 4);
    assert_eq!(trial["variants"].as_array().unwrap().len(), 3);
    assert_eq!(trial["evidence"], "offline_estimate");
    let key = &trial["recommended"];
    assert!(key.is_string(), "{trial}");
    assert_eq!(*key, trial["ranked"][0]);
    assert_eq!(*key, trial["observer_shortlist"][0]);
    assert!(trial["observer_shortlist"].as_array().unwrap().len() <= 2);
    let row = trial["variants"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["proposal"] == *key)
        .unwrap();
    assert_eq!(row["eligible"], write);
    assert_eq!(row["summary"]["commands"], 60);
    assert_eq!(
        row["summary"]["continuity"]["checkpoints"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert!(row["summary"]["gap"].as_f64() <= trial["baseline"]["continuity"]["gap"].as_f64());
    assert_eq!(row["requires_preview"], true);
    assert!(row["summary"]["continuity"]["targets_met"].is_boolean());
    assert!(row["gap_delta"].as_f64().unwrap() <= 1e-9);
    if write {
        let approve = json!({"proposal":key,"revision":trial["revision"],"approve":true});
        assert_eq!(call("cadence_apply", approve)?["result"]["isError"], true);
    }
    let review = ok(call(
        "cadence_preview",
        json!({"proposal":key,"include_document":true}),
    )?);
    assert_eq!(
        review["document"]["emitters"][0]["source"],
        doc["emitters"][0]["source"]
    );
    if !write {
        let candidate = draft.preview(&review["studio_patch"].to_string())?;
        assert_eq!(candidate.document, review["document"]);
    }
    let blocked = ok(call(
        "contour_optimize",
        json!({"proposal":key,"ticks":[9,12],
        "target_px":70.5,"max_missing_ticks":4,"max_trials":2,"limits":{"total":59}}),
    )?);
    assert_eq!(blocked["ticks"], json!([9, 12]));
    assert_eq!(blocked["recommended"], Value::Null);
    assert_eq!(blocked["ranked"], json!([]));
    for option in blocked["variants"].as_array().unwrap() {
        assert!(option.get("proposal").is_none());
        assert!(
            option["blocked"]
                .as_array()
                .unwrap()
                .contains(&json!("total"))
        );
    }
    let manual = ok(call(
        "stroke_repair",
        json!({"draft":draft,
        "selection":{"start":12,"end":20,"arc":[0.4,0.8]},
        "variants":[{"name":"留白","action":"blank"},{"name":"关键","action":"essential"}]}),
    )?);
    let a = &manual["variants"][0]["proposal"];
    let b = &manual["variants"][1]["proposal"];
    let diff = ok(call("candidate_compare", json!({"proposals":[a,b]}))?);
    assert_eq!(diff["screen_comparable"], false);
    assert!(diff["trials"][1]["delta_vs_first"].get("gap").is_none());
    for bad in [
        json!({"max_trials":0}),
        json!({"max_trials":7}),
        json!({"ticks":[3,3]}),
        json!({"ticks":[42]}),
        json!({"ticks":[]}),
        json!({"ticks":[0]}),
        json!({"max_missing_ticks":33}),
        json!({"target_px":3.9}),
        json!({"gap_tolerance":0.021}),
        json!({"approve":true}),
    ] {
        let mut request = bad.clone();
        request["draft"] = json!(draft);
        assert_eq!(
            call("contour_optimize", request)?["result"]["isError"],
            true,
            "{bad}"
        );
    }
    let mut request = json!({"slow":[8,12],"fast":[19,20],"critical":[20]});
    if write {
        request["id"] = json!("line74");
    } else {
        request["draft"] = json!(draft);
    }
    let plan = ok(call("observer_plan", request.clone())?);
    assert_eq!(plan["evidence"], "offline_plan");
    assert_eq!(plan["items"][0]["near"]["particle_commands"], 60);
    assert_eq!(plan["passes"], 72);
    assert!(plan.get("texts").is_none());
    request["proposals"] = plan["proposals"].clone();
    request["include_inputs"] = json!(true);
    let inputs = ok(call("observer_plan", request.clone())?);
    assert_eq!(inputs["plan_sha256"], plan["plan_sha256"]);
    assert_eq!(
        inputs["lines"]["19"]["practice"].as_array().unwrap().len(),
        256
    );
    for (i, mode) in [(1, "even"), (2, "joint")] {
        let variant: Value = serde_json::from_str(inputs["texts"][i].as_str().unwrap())?;
        assert_eq!(variant["emitters"][0]["cadence"]["screen"]["balance"], mode);
        assert_eq!(
            variant["emitters"][0]["source"],
            doc["emitters"][0]["source"]
        );
    }
    let mut focused = request.clone();
    focused["views"] = json!(["detail"]);
    let detail = ok(call("observer_plan", focused.clone())?);
    assert_eq!(detail["passes"], 18);
    assert_eq!(detail["views"], json!(["detail"]));
    assert_ne!(detail["plan_sha256"], plan["plan_sha256"]);
    assert_eq!(detail["items"], inputs["items"]);
    focused["views"] = json!(["detail", "front"]);
    let pair = ok(call("observer_plan", focused)?);
    assert_eq!(pair["passes"], 36);
    assert_eq!(pair["views"], json!(["front", "detail"]));
    // A bound instance references the transformed master contour. Its
    // serialized fallback points deliberately describe a different shape.
    let mut linked = doc.clone();
    let mut parent = linked["emitters"][0].clone();
    parent["id"] = json!("bough");
    parent.as_object_mut().unwrap().remove("cadence");
    parent["source"]["settings"]["points"] = json!([[0., 0., 0.], [1., 2., 0.], [2., 0., 0.]]);
    parent["source"]["settings"]["flex"] =
        json!({"keys":[{"tick":0,"delta":[0.,0.,0.]},{"tick":20,"delta":[1.,0.,0.]}]});
    linked["emitters"].as_array_mut().unwrap().push(parent);
    linked["emitters"][0]["source"]["settings"]["bind"] =
        json!({"master":"bough", "parent":"bough", "arc":0.75});
    linked["emitters"][0]["cadence"]["screen"]["balance"] = json!("joint");
    let fx = mcfx::effect::Effect::parse(&serde_json::to_vec(&linked)?)?;
    let focused = ok(call(
        "observer_plan",
        json!({"document":linked,"emitters":["practice"],"views":["detail"],
            "slow":[8],"fast":[20],"critical":[20],"include_inputs":true}),
    )?);
    let third: Value = serde_json::from_str(focused["texts"][2].as_str().unwrap())?;
    assert_eq!(third["emitters"][0]["cadence"]["screen"]["balance"], "off");
    let tip = fx.stroke_anchor("practice", 20, 1.).unwrap();
    assert_eq!(
        focused["lines"]["20"]["practice"][255],
        json!(tip.map(|x| (x * 10000.).round() / 10000.))
    );
    for (field, invalid) in [
        ("views", json!([])),
        ("views", json!(["detail", "detail"])),
        ("views", json!("detail")),
        ("views", json!(["front", "outside"])),
        ("critical", json!([21])),
        ("slow", json!([8, 8])),
        ("slow", json!([8, 19])),
        ("slow", json!([1])),
        ("slow", json!([42])),
        (
            "proposals",
            json!([plan["proposals"][0], plan["proposals"][0]]),
        ),
        ("proposals", json!([a, b])),
        ("approve", json!(true)),
    ] {
        let mut bad = request.clone();
        bad[field] = invalid;
        assert_eq!(
            call("observer_plan", bad)?["result"]["isError"],
            true,
            "{field}"
        );
    }
    assert_eq!(fs::read(&path)?, original);
    fs::remove_file(path)?;
    Ok(())
}

fn appearance_walkthrough(
    dir: &Path,
    write: bool,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    let ok = |ans: Value| {
        assert_eq!(ans["result"]["isError"], false, "{ans}");
        ans["result"]["structuredContent"].clone()
    };
    let doc = json!({"format":"mc-particle-effect","id":"refine79","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":18,"loop":false},
        "emitters":[{"id":"petal","source":{"type":"generator","kind":"ink_stroke",
            "settings":{"points":[[-1,3,0],[1,3.5,0]],"count":7}},
            "schedule":{"type":"repeating","start_tick":0,"end_tick":16,"interval_ticks":1},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}}}]});
    if !write {
        light81_walkthrough(doc.clone(), call)?;
    }
    let orig = serde_json::to_vec(&doc)?;
    let path = dir.join("content/mcfx/refine79.mcfx.json");
    fs::write(&path, &orig)?;
    let view = ok(call("appearance_read", json!({"id":"refine79"}))?);
    assert_eq!(view["views"].as_array().unwrap().len(), 5);
    let args = json!({"id":"refine79","revision":view["revision"],"variants":[
        {"name":"rim","edits":[{"op":"base","look":{"size":0.85}},{"op":"paint","dab":{
            "arc":0.5,"radius":0.2,"look":{"mix":1,"tint":[0.2,0.8,1]}}},
            {"op":"key","tick":8,"look":{"gain":0.9}}]},
        {"name":"invalid","edits":[{"op":"scale","factor":99}]}
    ]});
    let comp = ok(call("appearance_compare", args.clone())?);
    let t = &comp["trials"][0];
    assert_eq!(t["sampling"]["identical"], true);
    assert_eq!(t["eligible"], true, "{t}");
    assert_eq!(comp["recommended"], t["proposal"]);
    assert!(comp["trials"][1]["error"].is_string());
    let approval = json!({"proposal":t["proposal"],"revision":view["revision"],"approve":true});
    if write {
        assert_eq!(
            call("appearance_apply", approval.clone())?["result"]["isError"],
            true
        );
    }
    let preview = ok(call(
        "appearance_preview",
        json!({"proposal":t["proposal"],"tick":8,"include_document":true}),
    )?);
    assert_eq!(preview["metrics"]["frame"]["commands"], 7);
    assert_eq!(
        preview["document"]["emitters"][0]["source"],
        doc["emitters"][0]["source"]
    );
    assert_eq!(
        preview["document"]["emitters"][0]["refine"]["keys"][0]["tick"],
        8
    );
    assert_eq!(preview["appearance_review"]["sampling"]["identical"], true);
    assert_eq!(fs::read(&path)?, orig);
    if write {
        assert_eq!(
            call("cadence_apply", approval.clone())?["result"]["isError"],
            true
        );
        let changed = ok(call("appearance_apply", approval.clone())?);
        assert_eq!(
            call("appearance_apply", approval)?["result"]["isError"],
            true
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&path)?)?,
            preview["document"]
        );
        ok(call(
            "appearance_undo",
            json!({"revision":changed["revision"],"undo":changed["undo"]}),
        )?);
        assert_eq!(fs::read(&path)?, orig);
    }
    let draft = mcfx::exchange::Draft::copy(&doc, &Default::default())?;
    let comp = ok(call("appearance_compare", json!({"draft":draft}))?);
    assert_eq!(comp["trials"].as_array().unwrap().len(), 5);
    assert!(comp["recommended"].is_string(), "{comp}");
    assert!(comp["baseline_within_budget"].is_boolean());
    assert!(comp["trials"][0]["gap_change"].is_number());
    assert!(comp["trials"][0]["longest_change_px"].is_number());
    assert!(matches!(
        comp["guidance"].as_str(),
        Some("review_visual_gain" | "keep_original" | "review_budget_recovery")
    ));
    let review = ok(call(
        "appearance_preview",
        json!({"proposal":comp["recommended"]}),
    )?);
    assert_eq!(review["eligible"], false);
    let patch = &review["studio_patch"];
    assert_eq!(patch["format"], "mcfx-appearance-patch-v1");
    let after = draft.preview(&patch.to_string())?;
    assert_eq!(after.emitters, vec!["petal"]);
    assert_eq!(
        after.document["emitters"][0]["output"],
        doc["emitters"][0]["output"]
    );
    let mut damaged = patch.clone();
    damaged["appearance"]["petal"]["points"] = json!([0, 1, 0]);
    assert!(draft.preview(&damaged.to_string()).is_err());
    let rejected = ok(call(
        "appearance_compare",
        json!({"draft":draft,"limits":{"upper":1}}),
    )?);
    assert!(rejected["recommended"].is_null());
    assert_eq!(
        rejected["guidance"],
        "no_visible_locked_candidate_within_budget"
    );
    let veto = ok(call(
        "appearance_preview",
        json!({"proposal":rejected["trials"][0]["proposal"]}),
    )?);
    assert!(veto.get("studio_patch").is_none());
    assert_eq!(veto["studio_blocked"], json!(["upper"]));
    let shade =
        |name: &str, gain: f64| json!({"name":name,"edits":[{"op":"base","look":{"gain":gain}}]});
    let mut tests = vec![shade("dark", 0.12), shade("light", 0.94)];
    for pass in 0..2 {
        for (bg, wanted) in [("ink", "light"), ("paper", "dark")] {
            let r = ok(call(
                "appearance_compare",
                json!({"document":doc,"background":bg,"variants":tests}),
            )?);
            let rows = r["trials"].as_array().unwrap();
            let pick = rows
                .iter()
                .find(|v| v["proposal"] == r["recommended"])
                .unwrap();
            assert_eq!(pick["name"], wanted, "{bg}, {pass}");
            assert_eq!(rows[0]["gap"], rows[1]["gap"]);
            assert_ne!(
                rows[0]["views"][0]["readability"]["contrast"],
                rows[1]["views"][0]["readability"]["contrast"]
            );
        }
        tests.reverse();
    }
    let tied = ok(call(
        "appearance_compare",
        json!({"id":"refine79","variants":[shade("B",0.7),shade("A",0.7)]}),
    )?);
    assert_eq!(tied["guidance"], "review_tie");
    assert_eq!(tied["tied_names"], json!(["A", "B"]));
    let color = ok(call(
        "appearance_compare",
        json!({"draft":draft,"mode":"color","intent":"warm","background":"paper"}),
    )?);
    assert_eq!(color["mode"], "color");
    assert_eq!(color["trials"].as_array().unwrap().len(), 6);
    for row in color["trials"].as_array().unwrap() {
        assert!(
            row["sampling"]["identical"] == true
                && row["sampling"]["resized"] == 0
                && row["delta"]["warmth"].as_f64().unwrap() > 0.
        );
    }
    let first = &color["trials"][0];
    let preview = ok(call(
        "appearance_preview",
        json!({"proposal":first["proposal"]}),
    )?);
    let after = draft.preview(&preview["studio_patch"].to_string())?;
    assert_eq!(
        after.document["emitters"][0]["refine"]["color"]["grade"]["tone"],
        first["delta"]
    );
    let rejected = ok(call(
        "appearance_compare",
        json!({"id":"refine79","mode":"color",
        "variants":[{"name":"resize","edits":[{"op":"scale","factor":0.9}]}]}),
    )?);
    assert!(rejected["trials"][0]["error"].is_string() && rejected["recommended"].is_null());
    assert_eq!(fs::read(&path)?, orig);
    assert!(tied["recommended"].is_null());
    assert_eq!(
        call(
            "appearance_read",
            json!({"document":doc,"background":"invalid"})
        )?["result"]["isError"],
        true
    );
    fs::remove_file(path)?;
    Ok(())
}

/// Exercise the read-only walkthrough as published, with the real multi-stroke asset.
fn motion_walkthrough(
    dir: &Path,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    let src = include_bytes!("../examples/snow78.mcfx.json");
    let path = dir.join("content/mcfx/snow78.mcfx.json");
    fs::write(&path, src)?;
    let server = call(
        "runtime_analyze",
        json!({"id":"snow78","distances":[12,20,28,29]}),
    )?;
    let report = &server["result"]["structuredContent"];
    assert_eq!(report["dispatch"]["checks_per_cycle"], 4748);
    assert_eq!(
        report["per_viewer"]["matrix"][0]["viewers"][3]["packets"],
        0
    );
    assert_eq!(
        report["current"]["matrix"][3]["peak_packet_ceiling"],
        45 * 16 * 4
    );
    let stations = json!({"id":"snow78","distances":[12,20,24,25]});
    let baseline = call("runtime_analyze", stations.clone())?;
    let report = &baseline["result"]["structuredContent"];
    assert_eq!(
        report["per_viewer"]["policy"]["culling"]["max_distance"],
        28
    );
    assert_eq!(
        report["per_viewer"]["matrix"][0]["viewers"][3]["packets"],
        3471
    );
    let reference = &report["reference"];
    assert_eq!(
        reference["measured_split_policy"]["culling"]["max_distance"],
        24
    );
    let profile = dir.join("content/mcfx/snow78.budget.json");
    fs::write(
        &profile,
        include_bytes!("../examples/profiles/viewers781.budget.json"),
    )?;
    let measured = call("runtime_analyze", stations)?;
    let split = &measured["result"]["structuredContent"];
    assert_eq!(split["reference"], *reference);
    assert_eq!(split["current"]["matrix"][0]["viewers"][3]["packets"], 0);
    assert_eq!(split["current"]["matrix"][0]["viewers"][2]["packets"], 3471);
    fs::remove_file(profile)?;
    assert_eq!(
        call("runtime_analyze", json!({"id":"snow78","distances":[]}))?["result"]["isError"],
        true
    );
    assert_eq!(fs::read(&path)?, src);
    let section = include_str!("../docs/MCP.md")
        .split_once("## 0.78 ")
        .unwrap()
        .1
        .split("\n## ")
        .next()
        .unwrap();
    let mut steps = section
        .split("```json\n")
        .skip(1)
        .map(|s| serde_json::from_str::<Value>(s.split_once("\n```").unwrap().0))
        .collect::<serde_json::Result<Vec<_>>>()?;
    assert_eq!(steps.len(), 5);
    let mut invoke = |step: &Value| -> Result<Value> {
        let response = call(step["name"].as_str().unwrap(), step["arguments"].clone())?;
        assert_eq!(response["result"]["isError"], false, "{response}");
        Ok(response["result"].clone())
    };
    let read = invoke(&steps[0])?;
    let original = &read["structuredContent"];
    steps[1]["arguments"]["revision"] = original["revision"].clone();
    let edit = invoke(&steps[1])?;
    let trial = &edit["structuredContent"];
    assert_eq!(trial["affected"].as_array().unwrap().len(), 9);
    assert_eq!(trial["blocked"], json!([]));
    for i in [2, 4] {
        steps[i]["arguments"]["proposal"] = trial["proposal"].clone();
    }
    let preview = invoke(&steps[2])?;
    let release = |info: &Value| {
        info["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["id"] == "fluff")
            .unwrap()["release_tick"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(release(original), 133);
    assert_eq!(release(&preview["structuredContent"]["motion_review"]), 141);
    let mut images = vec![];
    for step in &steps[3..] {
        let result = invoke(step)?;
        let image = &result["content"][1];
        assert_eq!(image["mimeType"], "image/png");
        images.push(image["data"].as_str().unwrap().to_owned());
    }
    assert_ne!(images[0], images[1]);
    assert_eq!(fs::read(&path)?, src);
    fs::remove_file(path)?;
    Ok(())
}

fn gesture_workflow(
    dir: &Path,
    write: bool,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    let ok = |answer: Value| {
        assert_eq!(answer["result"]["isError"], false, "{answer}");
        answer["result"]["structuredContent"].clone()
    };
    let original = include_bytes!("../examples/bend77.mcfx.json");
    let doc: Value = serde_json::from_slice(original)?;
    let path = dir.join("content/mcfx/bend77.mcfx.json");
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(&path, original)?;
    let layer = &doc["emitters"][0]["id"];
    let read = ok(call("motion_read", json!({"id":"bend77","tick":60}))?);
    assert_eq!(read["tick"], 60);
    assert_eq!(
        call("motion_read", json!({"id":"bend77","tick":-1}))?["result"]["isError"],
        true
    );
    let edits = json!([{"op":"extract","layer":layer,"motion":"gust"},
                     {"op":"key","motion":"gust","tick":108,"delta":[0.4,0,0]}]);
    let row = ok(call(
        "motion_edit",
        json!({"id":"bend77","edits":edits,"revision":read["revision"]}),
    )?);
    assert_eq!(row["eligible"], true, "{row}");
    assert_eq!(row["review"]["motions"][0]["id"], "gust");
    let proposal = &row["proposal"];
    let apply = json!({"proposal":proposal,"revision":read["revision"],"approve":true});
    if write {
        assert_eq!(
            call("motion_apply", apply.clone())?["result"]["isError"],
            true
        );
    }
    let preview = ok(call(
        "motion_preview",
        json!({"proposal":proposal,"tick":108,"include_document":true,"trace":{"layer":layer,"ticks":[108,0,42]}}),
    )?);
    assert!(preview["motion_review"]["layers"][0]["world_arc"][0].is_array());
    assert_eq!(preview["affected"], row["affected"]);
    assert_eq!(preview["metrics_truncated"], false);
    let poses = &preview["motion_review"]["trace"]["poses"];
    assert_eq!(
        poses[0]["tip"],
        preview["motion_review"]["layers"][0]["world_arc"][8]
    );
    assert_eq!(
        poses[0]["root"],
        preview["motion_review"]["layers"][0]["world_arc"][0]
    );
    assert_eq!(poses[1]["tick"], 0);
    assert_eq!(
        call(
            "motion_read",
            json!({"id":"bend77","trace":{"layer":layer,"ticks":[2,2]}})
        )?["result"]["isError"],
        true
    );
    let tip = &preview["motion_review"]["layers"][0]["tip_samples"][0];
    assert_eq!(tip["motion"], "gust");
    assert_eq!(tip["source_tick"], json!(108.));
    assert_eq!(tip["space"], "local");
    let child = ok(call(
        "motion_edit",
        json!({"proposal":proposal,"tick":108,"edits":[
        {"op":"field","motion":"gust","field":{"kind":"front","center":[0,3,0],"axis":[1,0,0],"radius":12,"speed":0.25}},
        {"op":"mask","layer":layer,"motion":"gust","arc":1.0,"radius":0.1,"weight":0.25}]}),
    )?);
    let r = &child["review"]["layers"][0];
    let tip = &r["tip_samples"][0];
    assert_eq!(tip["space"], "world");
    assert_eq!(tip["tip_mask"], json!(0.25));
    assert!(
        (tip["lag_ticks"].as_f64().unwrap() - 4. * r["tip_rest"][0].as_f64().unwrap()).abs() < 1e-9
    );
    let draft = mcfx::exchange::Draft::copy(&doc, &mcfx::quality::Policy::default())?;
    let inline = ok(call("motion_edit", json!({"draft":draft,"edits":edits}))?);
    assert_eq!(inline["eligible"], false);
    let clip = ok(call(
        "motion_preview",
        json!({"proposal":inline["proposal"]}),
    )?);
    assert_eq!(
        draft.preview(&clip["studio_patch"].to_string())?.document,
        preview["document"]
    );
    assert_eq!(fs::read(&path)?, original);
    if write {
        let save = json!({"clip":row["review"]["motions"][0],"revision":"new"});
        let stored = ok(call("motion_store", save.clone())?);
        assert!(stored["revision"].is_string());
        assert_eq!(
            ok(call("motion_library", json!({"id":"gust"}))?)["revision"],
            stored["revision"]
        );
        assert_eq!(call("motion_store", save)?["result"]["isError"], true);
        assert_eq!(
            call(
                "motion_apply",
                json!({"proposal":proposal,"revision":read["revision"],"approve":false})
            )?["result"]["isError"],
            true
        );
        let saved = ok(call("motion_apply", apply.clone())?);
        assert_eq!(call("motion_apply", apply)?["result"]["isError"], true);
        let now = fs::read(&path)?;
        assert_ne!(now, original);
        let undo = json!({"undo":saved["undo"],"revision":saved["revision"]});
        let mut external = now.clone();
        external.push(b' ');
        fs::write(&path, &external)?;
        assert_eq!(
            call("motion_undo", undo.clone())?["result"]["isError"],
            true
        );
        assert_eq!(fs::read(&path)?, external);
        fs::write(&path, now)?;
        ok(call("motion_undo", undo)?);
        assert_eq!(fs::read(&path)?, original);
    }
    fs::remove_file(path)?;
    Ok(())
}

/// A shared look is read independently of the source document. Do not
/// overwrite the other stroke, the asset file or its swatches when grading.
fn palette_walkthrough(
    dir: &Path,
    write: bool,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    let ok = |ans: Value| {
        assert_eq!(ans["result"]["isError"], false, "{ans}");
        ans["result"]["structuredContent"].clone()
    };
    let looks = dir.join("content/mcfx-looks");
    fs::create_dir_all(&looks)?;
    let look = looks.join("leaf.look.json");
    let original = include_bytes!("../examples/autumn80/leaf.look.json");
    fs::write(&look, original)?;
    let saved = dir.join("content/mcfx/link80.mcfx.json");
    let source = include_bytes!("../examples/link80.mcfx.json");
    fs::write(&saved, source)?;
    let base: Value = serde_json::from_slice(source)?;
    assert_eq!(
        ok(call("project_list", json!({}))?)["shared_looks"],
        json!(["leaf"])
    );
    assert_eq!(
        ok(call("schema_get", json!({"kind":"look"}))?)["properties"]["format"]["const"],
        "mcfx-look-v1"
    );
    let read = ok(call(
        "appearance_read",
        json!({"id":"link80","emitters":["end"],"library":"leaf"}),
    )?);
    assert_eq!(read["color_score"], base["color_score"]);
    assert_eq!(read["library"]["look"]["asset"]["id"], "leaf");
    assert_eq!(read["library"]["revision"], mcfx::pack::hash(original));
    let result = ok(call(
        "appearance_compare",
        json!({"id":"link80","revision":read["revision"],"emitters":["end"],"mode":"color","intent":"cool","background":"grove"}),
    )?);
    assert_eq!(result["trials"].as_array().unwrap().len(), 6);
    for r in result["trials"].as_array().unwrap() {
        assert_eq!(r["sampling"]["identical"], true, "{r}");
        assert_eq!(r["sampling"]["resized"], 0);
        assert!(r["sampling"]["output_recolored"].as_u64().unwrap() > 0);
        assert_eq!(r["rankable"], true);
        assert_eq!(r["eligible"], true);
        assert_eq!(r["commands"], 948);
        assert_eq!(r["peak"], 12);
        assert!(r["delta"]["warmth"].as_f64().unwrap() < 0.);
    }
    let proposal = &result["trials"][0]["proposal"];
    let save = json!({"proposal":proposal,"approve":true,"revision":read["revision"]});
    if write {
        assert_eq!(
            call("appearance_apply", save.clone())?["result"]["isError"],
            true
        );
    }
    let preview = ok(call(
        "appearance_preview",
        json!({"proposal":proposal,"tick":96,"include_document":true}),
    )?);
    let change = &preview["document"];
    assert_eq!(change["color_score"], base["color_score"]);
    assert_eq!(change["emitters"][0], base["emitters"][0]);
    assert_ne!(
        change["emitters"][1]["refine"],
        base["emitters"][1]["refine"]
    );
    assert_eq!(fs::read(&saved)?, source);
    if write {
        let commit = ok(call("appearance_apply", save)?);
        assert_eq!(
            &serde_json::from_slice::<Value>(&fs::read(&saved)?)?,
            change
        );
        ok(call(
            "appearance_undo",
            json!({"revision":commit["revision"],"undo":commit["undo"]}),
        )?);
        assert_eq!(fs::read(&saved)?, source);
    }
    let ticket = mcfx::exchange::Draft::copy(&base, &Default::default())?;
    for scope in ["master", "shared"] {
        let mut query =
            json!({"draft":ticket,"scope":scope,"intent":"warm","background":"ink","mode":"color"});
        if scope == "shared" {
            query["style"] = json!("lantern");
        }
        let evaluated = ok(call("appearance_compare", query.clone())?);
        let trial = &evaluated["trials"][0];
        assert_eq!(trial["scope"], scope);
        let views = &trial["view_review"];
        assert!(views["compared"].as_u64().unwrap() > 0);
        assert_eq!(
            views["views"].as_array().unwrap().len() + views["missing"].as_array().unwrap().len(),
            5
        );
        assert!(trial.get("observer_reference").is_none());
        assert_eq!(trial["affected"], json!(["start", "end"]));
        assert_eq!(trial["rankable"], true, "{trial}");
        let shown = ok(call(
            "appearance_preview",
            json!({"proposal":trial["proposal"],"include_document":true}),
        )?);
        assert_eq!(shown["review_colors"], shown["document"]["color_score"]);
        let applied = ticket.preview(&shown["studio_patch"].to_string())?;
        assert_eq!(applied.document, shown["document"]);
        assert_eq!(applied.document["emitters"], base["emitters"]);
        assert_ne!(applied.document["color_score"], base["color_score"]);
        query["emitters"] = json!(["end"]);
        assert_eq!(
            call("appearance_compare", query)?["result"]["isError"],
            true
        );
    }
    if !write {
        let hero = dir.join("content/mcfx/maple80.mcfx.json");
        let source = include_bytes!("../examples/maple80.mcfx.json");
        fs::write(&hero, source)?;
        let study: Value = serde_json::from_str(include_str!("../docs/grading-0800.json"))?;
        let trial = ok(call(
            "appearance_compare",
            study["evaluation"]["query"].clone(),
        )?);
        let mut measured = trial["trials"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t.get("observer_reference").is_some());
        let chosen = measured
            .next()
            .expect("the archived grade should have a reference");
        assert!(measured.next().is_none());
        assert_eq!(chosen["proposal"], trial["recommended"]);
        let evidence = &chosen["observer_reference"];
        for (name, drops) in [("vanilla", 3), ("shader", 0)] {
            assert_eq!(evidence[name]["compared"], 19);
            assert_eq!(evidence[name]["contrast"], study[name]["contrast"]);
            assert_eq!(
                evidence[name]["contrast_drops_beyond_repeat"]
                    .as_array()
                    .unwrap()
                    .len(),
                drops
            );
        }
        let preview = ok(call(
            "appearance_preview",
            json!({"proposal":chosen["proposal"]}),
        )?);
        assert_eq!(
            preview["appearance_review"]["observer_reference"],
            *evidence
        );
        assert_eq!(fs::read(&hero)?, source);
        fs::remove_file(hero)?;
        let lamp = dir.join("content/mcfx/qiu81_c.mcfx.json");
        let light = include_bytes!("../examples/qiu81_c.mcfx.json");
        fs::write(&lamp, light)?;
        let record: Value = serde_json::from_str(include_str!("../docs/grading-0810.json"))?;
        let mut args = record["evaluation"]["query"].clone();
        let k = ok(call("appearance_compare", args.clone())?);
        let measured: Vec<_> = k["trials"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v.get("observer_reference").is_some())
            .collect();
        assert_eq!(measured.len(), 1);
        let c = measured[0];
        assert_eq!(c["proposal"], k["recommended"]);
        assert_eq!(c["input_sha256"], record["candidate"]);
        let actual = &c["observer_reference"];
        assert!(actual["recommended"].is_null());
        assert_eq!(actual["ticks"], record["shots"]);
        for mode in ["vanilla", "shader"] {
            let a = &actual[mode];
            assert_eq!(a["archive_sha256"], record[mode]["profile"]);
            assert_eq!(a["compared"], record[mode]["count"]);
            assert_eq!(
                a["unmeasured"].as_array().unwrap().len() as u64,
                record[mode]["unmeasured"]
            );
            for metric in ["contrast", "density"] {
                assert_eq!(
                    a[format!("{metric}_drops_beyond_repeat")]
                        .as_array()
                        .unwrap()
                        .len(),
                    record[mode]["drops"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|row| row["metric"] == metric)
                        .count()
                );
            }
        }
        let preview = ok(call(
            "appearance_preview",
            json!({"proposal":c["proposal"]}),
        )?);
        assert_eq!(preview["appearance_review"]["observer_reference"], *actual);
        let auto = ok(call(
            "appearance_retest",
            json!({"proposal":c["proposal"]}),
        )?);
        let times = auto["ticks"].as_array().unwrap();
        assert_eq!(times.len(), 10);
        assert!(times.contains(&json!(134)) && times.contains(&json!(171)));
        assert!(times.contains(&auto["inspection"]["holdout"]));
        assert_eq!(auto["passes"], 12);
        assert!(auto["adjustment"]["delta"].is_object());
        let compact = ok(call(
            "appearance_retest",
            json!({"proposal":c["proposal"], "strategy":"compact"}),
        )?);
        assert_eq!(compact["passes"], 3);
        assert_ne!(compact["plan_sha256"], auto["plan_sha256"]);
        args["tolerance"] = json!(0.02);
        let changed = ok(call("appearance_compare", args)?);
        assert!(
            changed["trials"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v.get("observer_reference").is_none())
        );
        assert_eq!(fs::read(&lamp)?, light);
        fs::remove_file(lamp)?;

        // The same interface handles point and generator receivers. No stroke
        // approximation may change the order of particles in the retest plan.
        let fireflies = dir.join("content/mcfx/ferry82.mcfx.json");
        let bytes = include_bytes!("../examples/ferry82.mcfx.json");
        fs::write(&fireflies, bytes)?;
        for (style, expected) in [
            ("relay", json!(["fly", "wing_a", "wing_b"])),
            ("ripples", json!(["water"])),
        ] {
            let suggestions = ok(call(
                "appearance_compare",
                json!({"id":"ferry82","mode":"color",
                "scope":"light","style":style,"guard":"vanilla","intent":"contrast","span":32,"background":"ink"}),
            )?);
            let proposal = &suggestions["recommended"];
            assert!(proposal.is_string());
            let preview = ok(call("appearance_preview", json!({"proposal":proposal}))?);
            assert_eq!(preview["appearance_review"]["sampling"]["identical"], true);
            let retest = ok(call(
                "appearance_retest",
                json!({"proposal":proposal,"max_ticks":4}),
            )?);
            assert_eq!(retest["emitters"], expected);
            assert_eq!(retest["sampling"]["compared"], 9138);
            assert_eq!(retest["sampling"]["output_resized"], 0);
            assert!(retest["sampling"]["output_recolored"].as_u64().unwrap() > 0);
            let ticks = retest["ticks"].as_array().unwrap();
            assert_eq!(ticks.len(), 4);
            assert!(ticks.contains(&retest["inspection"]["holdout"]));
            assert_eq!(fs::read(&fireflies)?, bytes);
        }
        fs::remove_file(fireflies)?;
    }
    assert_eq!(fs::read(&look)?, original);
    fs::remove_file(look)?;
    fs::remove_file(saved)?;
    Ok(())
}

fn light81_walkthrough(
    mut doc: Value,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<()> {
    let ok = |ans: Value| {
        assert_eq!(ans["result"]["isError"], false, "{ans}");
        ans["result"]["structuredContent"].clone()
    };
    doc["emitters"][0]["output"]["config"]["color"]["const"] = json!([0.12, 0.26, 0.39]);
    doc["color_score"] = json!({"lighting":{"layers":[{"id":"spot","label":"灯芯","layers":["petal"],
        "keys":[{"tick":0,"pose":{"center":[-0.6,3.,0.]}},{"tick":12,"pose":{"center":[0.4,3.1,0.]}}]}]}});
    let draft = mcfx::exchange::Draft::copy(&doc, &Default::default())?;
    let a = json!({"draft":draft,"mode":"color","guard":"balanced","scope":"light","style":"spot","span":6});
    let r = ok(call("appearance_compare", a.clone())?);
    assert_eq!(r["guard_settings"]["backgrounds"], json!(["ink", "paper"]));
    assert_eq!(r["trials"].as_array().unwrap().len(), 6);
    let c = &r["trials"][0];
    assert!(
        c["time_review"]["windows"].as_u64().is_some_and(|n| n > 0),
        "{c}"
    );
    assert_eq!(c["sampling"]["identical"], true);
    assert_eq!(c["sampling"]["resized"], 0);
    let query = json!({"proposal":c["proposal"]});
    assert_eq!(
        call("appearance_retest", query.clone())?["result"]["isError"],
        true
    );
    let preview = ok(call("appearance_preview", query.clone())?);
    let patch = &preview["studio_patch"];
    assert_eq!(patch["format"], "mcfx-grading-patch-v1", "{preview}");
    let candidate = draft.preview(&patch.to_string())?;
    let target = mcfx::effect::stroke::palette::GradeTarget::Light("spot".into());
    target.check(&doc, &candidate.document)?;
    assert_eq!(candidate.document["emitters"], doc["emitters"]);
    let mut invalid = candidate.document.clone();
    invalid["color_score"]["lighting"]["layers"][0]["keys"][0]["pose"]["center"][0] = json!(1.);
    assert!(target.check(&doc, &invalid).is_err());
    let plan = ok(call("appearance_retest", query.clone())?);
    assert_eq!(plan["passes"], 3);
    assert_eq!(plan["order"], json!(["A", "B", "A"]));
    assert!(plan.get("texts").is_none());
    let mut custom = query.clone();
    custom["renderer"] = json!("complementary");
    custom["views"] = json!(["detail", "top"]);
    custom["ticks"] = json!([11, 7]);
    custom["include_inputs"] = json!(true);
    let b = ok(call("appearance_retest", custom.clone())?);
    assert_eq!(b["passes"], 6);
    assert_eq!(b["ticks"], json!([7, 11]));
    assert!(b["texts"][0].is_string());
    assert_ne!(plan["plan_sha256"], b["plan_sha256"]);
    custom["include_inputs"] = Value::Bool(false);
    assert_eq!(
        ok(call("appearance_retest", custom.clone())?)["plan_sha256"],
        b["plan_sha256"]
    );
    for (k, v) in [
        ("ticks", json!([8, 8])),
        ("ticks", json!([18])),
        ("renderer", json!("auto")),
        ("views", json!(["far"])),
    ] {
        let mut bad = custom.clone();
        bad[k] = v;
        assert_eq!(call("appearance_retest", bad)?["result"]["isError"], true);
    }
    for (k, v) in [
        ("scope", json!("master")),
        ("tolerance", json!(-0.1)),
        ("guard", json!("magic")),
        ("span", json!(0)),
    ] {
        let mut bad = a.clone();
        bad[k] = v;
        assert_eq!(call("appearance_compare", bad)?["result"]["isError"], true);
    }
    let control = ok(call(
        "appearance_compare",
        json!({"draft":draft,"emitters":["petal"],
        "mode":"color","guard":"vanilla","tolerance":0.,"variants":[{"name":"blackout",
            "edits":[{"op":"balance","delta":{"lightness":-1.}}]}]}),
    )?);
    assert!(control["recommended"].is_null(), "{control}");
    assert_eq!(control["guidance"], "keep_original");

    // No material samples between two discrete sites. A missing pin on an
    // otherwise readable layer must veto every automatic colour change.
    doc["color_score"]["lighting"]["watches"] = json!([{"layer":"petal","arc":[0.735271,0.735272],"pin":6,"start":2,"end":9,"tolerance":0.2}]);
    let protected = mcfx::exchange::Draft::copy(&doc, &Default::default())?;
    let guard = ok(call(
        "appearance_compare",
        json!({"draft":protected,"mode":"color","scope":"light","style":"spot"}),
    )?);
    assert!(guard["recommended"].is_null());
    assert_eq!(
        guard["guard_settings"]["backgrounds"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    for trial in guard["trials"].as_array().unwrap() {
        let rows = trial["time_review"]["protected"].as_array().unwrap();
        assert!(!rows.is_empty());
        assert!(
            rows.iter()
                .all(|row| row["pin_measured"] == false && row["veto"] == true)
        );
        assert!(
            trial["blocked"]
                .as_array()
                .unwrap()
                .contains(&json!("local_regression_or_missing"))
        );
    }
    Ok(())
}
