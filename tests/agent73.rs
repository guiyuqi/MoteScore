//! Exercise real stdio sessions and on-disk project sources, including a
//! simultaneous editor and a mutable shared behavior.
use anyhow::{Result, ensure};
use mcfx::{
    exchange::{Draft, PATCH_BYTES},
    project::Project,
    quality::{Mode, Policy},
};
use serde_json::{Value as V, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

struct Studio {
    dir: PathBuf,
    child: Child,
    reader: BufReader<ChildStdout>,
}

#[test]
fn unsaved_studio_trials_preserve_policy_scope_and_disk() -> Result<()> {
    let mut s = Studio::open(true)?;
    let original = fs::read(s.file())?;
    let mut doc: V = serde_json::from_slice(&original)?;
    doc["label"] = json!("未保存的笔触");
    let policy = Policy {
        mode: Mode::Enforce,
        commands: 4,
        ..Default::default()
    };
    let draft = Draft::copy(&doc, &policy)?;
    let plan=s.call("cadence_compare",json!({"draft":draft,"emitters":["dash"],
        "variants":[{"name":"转折","settings":{"mode":"contour","view":"side"}},{"name":"匀时","settings":{"mode":"uniform"}}]}))?;
    assert!(plan["revision"].is_null());
    assert_eq!(plan["baseline"]["near"]["peak_sites"], 4);
    assert_eq!(plan["variants"][0]["eligible"], false);
    let parent = &plan["variants"][0]["proposal"];
    let iterate = s.call(
        "cadence_compare",
        json!({"proposal":parent,"emitters":["dash"],
        "variants":[{"name":"前瞻","settings":{"forecast":4}}]}),
    )?;
    let handle = &iterate["variants"][0]["proposal"];
    let preview = s.call(
        "cadence_preview",
        json!({"proposal":handle,"tick":80,"include_document":true}),
    )?;
    let patch = &preview["studio_patch"];
    assert_eq!(patch["changes"][0]["emitter"], "dash", "{preview}");
    let text = patch.to_string();
    let trial = draft.preview(&text)?;
    doc["emitters"][0]["cadence"]["mode"] = json!("contour");
    doc["emitters"][0]["cadence"]["view"] = json!("side");
    doc["emitters"][0]["cadence"]["forecast"] = json!(4);
    assert_eq!(trial.document, doc);
    assert_eq!(trial.document, preview["document"]);
    let rev = s.call("pattern_get", json!({"id":"flick72"}))?["revision"].clone();
    assert!(
        s.call("cadence_apply", json!({"proposal":handle,"revision":rev}))
            .is_err()
    );
    let restricted = s.call(
        "cadence_compare",
        json!({"proposal":parent,"emitters":["dash"],"limits":{"peak":1},
        "variants":[{"name":"前瞻","settings":{"forecast":4}}]}),
    )?;
    let blocked = s.call(
        "cadence_preview",
        json!({"proposal":restricted["variants"][0]["proposal"]}),
    )?;
    assert!(blocked["studio_patch"].is_null());
    assert!(
        blocked["studio_blocked"]
            .as_array()
            .unwrap()
            .contains(&json!("peak"))
    );
    assert_eq!(original, fs::read(s.file())?);
    Ok(())
}

#[test]
fn studio_patches_only_replace_cadence_on_the_original_copy() -> Result<()> {
    let mut doc: V = serde_json::from_slice(include_bytes!("../examples/flick72.mcfx.json"))?;
    let first = Draft::copy(&doc, &Policy::default())?;
    let second = Draft::copy(&doc, &Policy::default())?;
    assert!(first.patch(&doc).is_err());
    doc["emitters"][0]["cadence"]["mode"] = json!("smart");
    let patch = first.patch(&doc)?;
    assert_eq!(first.preview(&patch.to_string())?.document, doc);
    assert!(second.preview(&patch.to_string()).is_err());
    assert!(first.preview(&"a".repeat(PATCH_BYTES + 1)).is_err());
    for (pointer, bad) in [
        ("/id", json!("another")),
        ("/changes/0/emitter", json!("missing")),
        ("/changes/0/cadence/mode", json!("fixed")),
        ("/changes/0/cadence", json!({"mode":"fixed","label":"bad"})),
        (
            "/changes",
            json!([patch["changes"][0], patch["changes"][0]]),
        ),
    ] {
        let mut corrupt = patch.clone();
        *corrupt.pointer_mut(pointer).unwrap() = bad;
        assert!(first.preview(&corrupt.to_string()).is_err(), "{pointer}");
    }
    doc["label"] = json!("更名");
    assert!(first.patch(&doc).is_err());
    Ok(())
}
impl Drop for Studio {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}
impl Studio {
    fn open(write: bool) -> Result<Self> {
        let dir = std::env::temp_dir().join(format!(
            "mcfx-cadence-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        fs::create_dir(&dir)?;
        fs::create_dir_all(dir.join("src/game"))?;
        fs::create_dir_all(dir.join("content/mcfx"))?;
        fs::write(
            dir.join("src/game/pack.mcmeta"),
            r#"{"pack":{"pack_format":81}}"#,
        )?;
        fs::write(
            dir.join("project.json"),
            r#"{"minecraft_version":"1.21.8","id":"game","namespace":"game","datapack":"src/game"}"#,
        )?;
        fs::write(
            dir.join("content/mcfx/flick72.mcfx.json"),
            include_bytes!("../examples/flick72.mcfx.json"),
        )?;
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mcfx"));
        cmd.args(["mcp", "--project"]).arg(&dir);
        if write {
            cmd.arg("--write");
        }
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let reader = BufReader::new(child.stdout.take().unwrap());
        let mut server = Self { dir, child, reader };
        server.request("initialize", json!({"protocolVersion":"2025-11-25"}))?;
        writeln!(
            server.child.stdin.as_mut().unwrap(),
            "{}",
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})
        )?;
        Ok(server)
    }
    fn file(&self) -> PathBuf {
        self.dir.join("content/mcfx/flick72.mcfx.json")
    }
    fn request(&mut self, method: &str, params: V) -> Result<V> {
        writeln!(
            self.child.stdin.as_mut().unwrap(),
            "{}",
            json!({"jsonrpc":"2.0","method":method,"params":params,"id":1})
        )?;
        let mut line = String::new();
        self.reader.read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    }
    fn call(&mut self, name: &str, args: V) -> Result<V> {
        let v = self.request("tools/call", json!({"name":name,"arguments":args}))?;
        ensure!(v["result"]["isError"] == false, "{v}");
        Ok(v["result"]["structuredContent"].clone())
    }
    fn compare(&mut self) -> Result<V> {
        self.call("cadence_compare",json!({"id":"flick72","emitters":["dash"],
            "variants":[{"name":"急转","settings":{"mode":"contour","view":"side","balance":0.6,"forecast":4}}]}))
    }
}

#[test]
fn stdio_compare_contour_branch_preview_apply_and_undo_exact_source() -> Result<()> {
    let mut s = Studio::open(true)?;
    let path = s.file();
    let original = fs::read(&path)?;
    let raw: V = serde_json::from_slice(&original)?;
    let rev = s.call("pattern_get", json!({"id":"flick72"}))?["revision"].clone();
    let a=s.call("cadence_compare",json!({"id":"flick72","revision":rev,"emitters":["dash"],
        "variants":[{"name":"匀时","settings":{"mode":"uniform"}},
                    {"name":"过长","settings":{"mode":"contour","forecast":15}},
                    {"name":"检验未知字段","settings":{"random_key":1}},
                    {"name":"急转","settings":{"mode":"contour","view":"worst","balance":0.6,"forecast":4}}]}))?;
    assert_eq!(a["revision"], rev);
    assert_eq!(a["baseline"]["source"]["particle_commands"], 1313);
    assert_eq!(a["variants"][0]["metrics"]["layers"][0]["mode"], "uniform");
    for i in [1, 2] {
        assert!(a["variants"][i]["error"].is_string());
        assert!(a["variants"][i].get("proposal").is_none());
    }
    let row = &a["variants"][3];
    assert_eq!(row["eligible"], true, "{row}");
    let m = &row["metrics"];
    assert_eq!(m["source"]["particle_commands"], 1313);
    assert_eq!(m["lifetime"]["confidence_percent"], 90);
    assert!(m["lifetime"]["stress"].is_u64());
    for view in ["front", "side", "world", "top"] {
        assert!(m["layers"][0]["contour"][view]["gap"].is_number(), "{row}");
    }
    let candidate=s.call("cadence_compare",json!({"proposal":row["proposal"],"emitters":["dash"],"variants":[{"name":"再试","settings":{"balance":0.7}}]}))?;
    assert_eq!(candidate["baseline"], *m);
    let next = &candidate["variants"][0]["proposal"];
    let view = s.call(
        "cadence_preview",
        json!({"proposal":next,"tick":80,"include_document":true}),
    )?;
    let mut expected = raw.clone();
    let c = &mut expected["emitters"][0]["cadence"];
    c["mode"] = json!("contour");
    c["view"] = json!("worst");
    c["balance"] = json!(0.7);
    c["forecast"] = json!(4);
    assert_eq!(view["document"], expected);
    assert_eq!(view["metrics"]["frame"]["tick"], 80);
    assert!(view["metrics"]["layers"][0]["contour"]["frame"]["after"]["gap"].is_array());
    assert!(
        s.call("cadence_preview", json!({"proposal":next,"tick":99_999}))
            .is_err()
    );
    assert_eq!(fs::read(&path)?, original);
    let apply = json!({"proposal":next,"revision":rev});
    let saved = s.call("cadence_apply", apply.clone())?;
    assert_eq!(saved["built"], false);
    assert_eq!(serde_json::from_slice::<V>(&fs::read(&path)?)?, expected);
    assert!(s.call("cadence_apply", apply).is_err());
    assert_eq!(
        s.call("pattern_get", json!({"id":"flick72"}))?["revision"],
        saved["revision"]
    );
    let undo = json!({"undo":saved["undo"],"revision":saved["revision"]});
    assert_eq!(s.call("cadence_undo", undo.clone())?["revision"], rev);
    assert_eq!(fs::read(&path)?, original);
    assert!(s.call("cadence_undo", undo).is_err());
    Ok(())
}

#[test]
fn rejects_stale_edits_sidecar_changes_and_undo_after_external_save() -> Result<()> {
    let mut s = Studio::open(true)?;
    let path = s.file();
    let old = fs::read(&path)?;
    let plan = s.compare()?;
    let args = json!({"proposal":plan["variants"][0]["proposal"],"revision":plan["revision"]});
    assert!(
        s.call(
            "cadence_apply",
            json!({"proposal":args["proposal"],"revision":"old"})
        )
        .is_err()
    );
    fs::write(&path, [&old[..], b" "].concat())?;
    assert!(s.call("cadence_apply", args.clone()).is_err());
    fs::write(&path, &old)?;
    let policy = Policy {
        mode: Mode::Enforce,
        commands: 4,
        ..Default::default()
    };
    let sidecar = path.with_file_name("flick72.budget.json");
    let bytes = serde_json::to_vec(&policy)?;
    fs::write(&sidecar, &bytes)?;
    assert!(s.call("cadence_apply", args).is_err());
    let b = s.compare()?;
    assert_eq!(b["baseline"]["near"]["peak_sites"], 4);
    let saved = s.call(
        "cadence_apply",
        json!({"proposal":b["variants"][0]["proposal"],"revision":b["revision"]}),
    )?;
    let external = [&fs::read(&path)?[..], b"\n"].concat();
    fs::write(&path, &external)?;
    assert!(
        s.call(
            "cadence_undo",
            json!({"undo":saved["undo"],"revision":saved["revision"]})
        )
        .is_err()
    );
    assert_eq!(fs::read(&path)?, external);
    assert_eq!(fs::read(&sidecar)?, bytes);
    Ok(())
}

#[test]
fn drafts_and_over_budget_branches_are_inspectable_only() -> Result<()> {
    let mut s = Studio::open(true)?;
    let raw = fs::read(s.file())?;
    let draft: V = serde_json::from_slice(&raw)?;
    let mut args = json!({"document":draft,"emitters":["dash"],"variants":[{"name":"试写","settings":{"mode":"smart"}}]});
    let a = s.call("cadence_compare", args.clone())?;
    args.as_object_mut().unwrap().remove("document");
    args["id"] = json!("flick72");
    args["limits"] = json!({"peak":1,"stress":1});
    let b = s.call("cadence_compare", args.clone())?;
    args.as_object_mut().unwrap().remove("id");
    args["proposal"] = b["variants"][0]["proposal"].clone();
    args["limits"] = json!({"peak":20});
    args["variants"][0]["settings"] = json!({"minimum":3});
    let c = s.call("cadence_compare", args)?;
    assert_eq!(c["limits"]["peak"], 1);
    for (test, label) in [(&a, "inline_document"), (&b, "stress"), (&c, "peak")] {
        let row = &test["variants"][0];
        assert!(row["blocked"].as_array().unwrap().contains(&json!(label)));
        let token = &row["proposal"];
        assert!(s.call("cadence_preview", json!({"proposal":token}))?["document"].is_null());
        assert!(
            s.call(
                "cadence_apply",
                json!({"proposal":token,"revision":b["revision"]})
            )
            .is_err()
        );
    }
    assert_eq!(fs::read(s.file())?, raw);
    Ok(())
}

#[test]
fn read_only_batch_filters_and_expiration() -> Result<()> {
    let mut s = Studio::open(false)?;
    let plan = s.compare()?;
    let token = &plan["variants"][0]["proposal"];
    let err = s.request(
        "tools/call",
        json!({"name":"cadence_apply","arguments":{"proposal":token,"revision":plan["revision"]}}),
    )?;
    assert_eq!(err["error"]["code"], -32602);
    let row = json!({"name":"空拍","settings":{"mode":"fixed"}});
    let mut args = json!({"id":"flick72","emitters":["dash"],"variants":[row]});
    for field in [
        json!({"emitters":["dash","dash"]}),
        json!({"emitters":["none"]}),
        json!({"limits":{"signed":-1}}),
        json!({"id":"../elsewhere"}),
        json!({"document":{}}),
        json!({"revision":"old"}),
        json!({"variants":vec![row.clone();7]}),
    ] {
        let mut invalid = args.clone();
        invalid
            .as_object_mut()
            .unwrap()
            .extend(field.as_object().unwrap().clone());
        assert!(s.call("cadence_compare", invalid).is_err());
    }
    args["variants"] = json!(vec![row; 6]);
    for _ in 0..2 {
        s.call("cadence_compare", args.clone())?;
    }
    assert!(
        s.call("cadence_preview", json!({"proposal":token}))
            .is_err()
    );
    Ok(())
}

#[test]
fn linked_behavior_revision_conflicts_and_preservation() -> Result<()> {
    let mut s = Studio::open(true)?;
    let mut p = Project::open(&s.dir)?;
    let mut doc: V = serde_json::from_slice(include_bytes!("../examples/reed.mcfx.json"))?;
    let stream = &mut doc["emitters"][0]["emission"];
    let mut asset = json!({"id":"gold","format":"mcfx-behavior-v1","label":"长河","behaviors":stream["behaviors"]});
    let old = p.save_behavior(&asset, None)?;
    stream["behavior_link"] = json!({"id":"gold","base":asset["behaviors"]});
    let raw = serde_json::to_vec_pretty(&doc)?;
    p.save("reed", &raw, None)?;
    let args = json!({"id":"reed","emitters":["disc_1"],"variants":[{"name":"固定","settings":{"mode":"fixed"}}]});
    let launch =
        |plan: &V| json!({"proposal":plan["variants"][0]["proposal"],"revision":plan["revision"]});
    let plan = s.call("cadence_compare", args.clone())?;
    asset["behaviors"][3]["target"] = json!([1., 4., 2.]);
    p.save_behavior(&asset, Some(&old))?;
    assert!(s.call("cadence_apply", launch(&plan)).is_err());
    let plan = s.call("cadence_compare", args)?;
    let resp = s.call("cadence_apply", launch(&plan))?;
    doc["emitters"][0]["cadence"] = json!({"mode":"fixed"});
    assert_eq!(serde_json::from_slice::<V>(&p.raw_effect("reed")?)?, doc);
    s.call(
        "cadence_undo",
        json!({"undo":resp["undo"],"revision":resp["revision"]}),
    )?;
    assert_eq!(p.raw_effect("reed")?, raw);
    Ok(())
}

#[test]
fn fish_tail_trials_match_the_two_published_controls_without_overwriting_the_baseline() -> Result<()>
{
    let mut s = Studio::open(false)?;
    let raw = include_bytes!("../examples/edge_a.mcfx.json");
    let path = s.dir.join("content/mcfx/edge_a.mcfx.json");
    fs::write(&path, raw)?;
    let report = s.call(
        "cadence_compare",
        json!({"id":"edge_a","emitters":["tail_high","tail_low"],
        "limits":{"peak":42,"total":4546},
        "variants":[{"name":"四点保底","settings":{"minimum":4}},
            {"name":"衡锋","settings":{"mode":"contour"}}]}),
    )?;
    for (i, reference) in [
        include_str!("../examples/edge_b.mcfx.json"),
        include_str!("../examples/edge_c.mcfx.json"),
    ]
    .into_iter()
    .enumerate()
    {
        let expected: V = serde_json::from_str(reference)?;
        let row = &report["variants"][i];
        assert_eq!(row["eligible"], true, "{row}");
        assert_eq!(row["metrics"]["source"]["peak_sites"], 42);
        assert_eq!(row["metrics"]["source"]["particle_commands"], 4546);
        let view = s.call(
            "cadence_preview",
            json!({"proposal":row["proposal"],"tick":258,"include_document":true}),
        )?;
        assert_eq!(view["document"]["emitters"], expected["emitters"]);
        assert_eq!(row["metrics"]["lifetime"], view["metrics"]["lifetime"]);
        if i == 1 {
            for layer in view["metrics"]["layers"].as_array().unwrap() {
                assert!(layer["contour"]["side"]["gap"].is_number());
                assert_eq!(
                    layer["contour"]["frame"]["after"]["gap"]
                        .as_array()
                        .unwrap()
                        .len(),
                    4
                );
            }
        }
    }
    assert_eq!(fs::read(&path)?, raw);
    Ok(())
}
