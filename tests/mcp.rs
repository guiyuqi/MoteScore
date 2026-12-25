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
            if write { 22 } else { 18 }
        );
        let mut call = |name: &str, arguments: Value| {
            send("tools/call", json!({"name":name,"arguments":arguments}))
        };
        let result = |v: Value| {
            assert_eq!(v["result"]["isError"], false, "{v}");
            v["result"]["structuredContent"].clone()
        };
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
