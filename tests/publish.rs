use anyhow::Result;
use mcfx::{
    project::Project,
    quality::{Mode, Policy, Quality},
    scene::{Clip, Scene},
};
use serde_json::Value;
use std::{fs, io::Read, path::PathBuf, process::Command};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn project() -> Result<(Scratch, Project)> {
    let root = std::env::temp_dir().join(format!(
        "score-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&root)?;
    let tmp = Scratch(root.clone());
    fs::create_dir_all(root.join("src/show"))?;
    fs::write(
        root.join("project.json"),
        r#"{"id":"show","namespace":"show","datapack":"src/show","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        root.join("src/show/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&root)?;
    p.save("fall", include_bytes!("../examples/fall.mcfx.json"), None)?;
    p.save("arc", include_bytes!("../examples/arc.mcfx.json"), None)?;
    for (id, t) in [("first", 0), ("second", 3), ("unused", 8)] {
        let mut doc = Scene::empty(id);
        let mut c = Clip::new("fall", 4);
        c.start = t;
        let mut b = Clip::new("arc", 4);
        b.enabled = false;
        doc.clips = vec![c, b];
        p.save_scene(&doc, None)?;
    }
    Ok((tmp, p))
}

#[test]
fn zip_is_self_contained_deterministic_and_preserves_hooks() -> Result<()> {
    let (tmp, p) = project()?;
    p.build(false)?;
    let r = p.publication(&["second".into(), "first".into()], 1500, true)?;
    let a = p.publication(&["first".into(), "second".into()], 512, false)?;
    assert_eq!(r.revision(), a.revision());
    assert_eq!(r.report["omitted_patterns"], serde_json::json!(["arc"]));
    assert_eq!(r.report["omitted_scenes"], serde_json::json!(["unused"]));
    assert_eq!(
        r.report["patterns"]["fall"],
        serde_json::json!(["first", "second"])
    );
    assert!(r.report["shared_particle_commands"].as_u64().unwrap() > 0);
    assert!(r.report["full_load"]["commands"].as_u64() > r.report["load"]["commands"].as_u64());
    assert!(!tmp.0.join("dist").exists());
    let path = p.publication_path(&r)?;
    r.write(&path, false)?;
    a.write(&path, true)?;
    let path2 = tmp.0.join("copy.zip");
    a.write(&path2, false)?;
    assert_eq!(fs::read(&path)?, fs::read(&path2)?);
    let mut z = zip::ZipArchive::new(fs::File::open(&path)?)?;
    let (mut lines, mut count) = (0, 0);
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let mut body = String::new();
        f.read_to_string(&mut body)?;
        assert!(!f.name().contains("unused") && !body.contains("unused"));
        assert!(!f.name().contains("/arc/") && !body.contains("\"arc\""));
        if f.name().ends_with(".mcfunction") {
            lines += body.lines().filter(|s| s.starts_with("particle ")).count();
            count += 1;
        }
        assert!(!f.name().contains("/mcfx/fall/"));
    }
    assert_eq!(r.report["load"]["functions"], count);
    assert_eq!(r.report["load"]["particle_commands"], lines);
    assert_eq!(
        serde_json::from_reader::<_, Value>(z.by_name("pack.mcmeta")?)?["pack"]["pack_format"],
        81
    );
    for key in ["load", "tick"] {
        let v: Value = serde_json::from_reader(
            z.by_name(&format!("data/minecraft/tags/function/{key}.json"))?,
        )?;
        assert_eq!(v["values"][0], format!("show:mcfx/{key}"));
    }
    assert!(
        z.by_name("data/show/function/mcfx/scenes/first/spawn.mcfunction")
            .is_ok()
    );
    p.build(true)?;
    Ok(())
}

#[test]
fn unreachable_drafts_do_not_block_export_and_changed_inputs_require_a_new_plan() -> Result<()> {
    let (d, p) = project()?;
    let ids = ["first".to_string()];
    let a = p.publication(&ids, 1500, false)?;
    fs::remove_file(d.0.join("content/mcfx/arc.mcfx.json"))?;
    fs::write(d.0.join("content/mcfx-scenes/unused.scene.json"), "{}")?;
    let b = p.publication(&ids, 1500, true)?;
    assert!(b.report["comparison_error"].is_string());
    assert_eq!(a.revision(), b.revision());
    let out = d.0.join("out");
    a.write(&out, false)?;
    b.write(&out, true)?;
    let config = Policy {
        mode: Mode::Enforce,
        quality: Quality::Economy,
        ..Policy::default()
    };
    fs::write(
        d.0.join("content/mcfx/fall.budget.json"),
        serde_json::to_vec(&config)?,
    )?;
    let c = p.publication(&ids, 1500, false)?;
    assert!(c.ensure_revision(a.revision()).is_err());
    assert!(
        c.report["load"]["particle_commands"].as_u64()
            < a.report["load"]["particle_commands"].as_u64()
    );
    assert!(c.write(&out, true).is_err());
    fs::remove_file(d.0.join("content/mcfx/fall.mcfx.json"))?;
    assert!(p.publication(&ids, 1500, false).is_err());
    Ok(())
}

#[test]
fn invalid_selection_and_foreign_targets_are_safe() -> Result<()> {
    let (d, p) = project()?;
    for names in [vec![], vec!["../bad"], vec!["none"], vec!["first", "first"]] {
        let ids = names.into_iter().map(String::from).collect::<Vec<_>>();
        assert!(p.publication(&ids, 1500, false).is_err());
    }
    let ids = ["first".to_owned()];
    assert!(p.publication(&ids, 0, false).is_err());
    let r = p.publication(&ids, 1500, false)?;
    let z = d.0.join("mine.zip");
    fs::write(&z, b"keep")?;
    assert!(r.write(&z, false).is_err());
    assert_eq!(fs::read(&z)?, b"keep");
    assert!(r.write(&d.0.join("src/show"), false).is_err());
    assert!(!d.0.join("src/show/data").exists());
    let exe = env!("CARGO_BIN_EXE_mcfx");
    for flags in [
        vec!["--check"],
        vec!["--out", "--check"],
        vec!["--bogus"],
        vec!["--heap-mib", "0"],
    ] {
        assert!(
            !Command::new(exe)
                .args(["publish", "--project"])
                .arg(&d.0)
                .args(["--scene", "first"])
                .args(flags)
                .output()?
                .status
                .success()
        );
    }
    Ok(())
}

#[test]
fn estimates_include_dispatch() -> Result<()> {
    let (_tmp, p) = project()?;
    let names = ["first".to_string()];
    let plan = p.publication(&names, 1500, false)?;
    let cost = &plan.report["load"];
    let lines = cost["commands"].as_u64().unwrap();
    assert!(lines > cost["particle_commands"].as_u64().unwrap());
    assert_eq!(cost["estimated_heap_mib"], 122 + lines.div_ceil(750));
    assert_eq!(cost["risk"], "within");
    Ok(())
}

#[test]
fn example_selector_never_compiles_unselected_drafts_and_checks_what_was_installed() -> Result<()> {
    let (tmp, p) = project()?;
    assert!(p.build_example(Some("arc")).is_err());
    fs::write(
        tmp.0.join("mcfx-preview.json"),
        r#"{"format":"mcfx-preview-v1","effect":"fall"}"#,
    )?;
    let p = p.fresh()?;
    fs::write(tmp.0.join("content/mcfx/bad.mcfx.json"), b"unfinished")?;
    assert!(p.on_demand());
    assert_eq!(p.build(false)?.as_object().unwrap().len(), 1);
    p.build(true)?;
    let dir = tmp.0.join("src/show/data/show/function/mcfx");
    assert!(dir.join("fall/spawn.mcfunction").is_file());
    assert!(!dir.join("scenes").exists());
    assert!(p.build_example(Some("bad")).is_err());
    p.build_example(Some("arc"))?;
    assert!(dir.join("arc/spawn.mcfunction").is_file());
    assert!(!dir.join("fall").exists());
    assert!(p.build_example(None).is_err());
    let p = p.fresh()?;
    assert_eq!(p.preview.as_deref(), Some("arc"));
    assert!(p.build_example(None).is_err());
    p.build(true)?;
    fs::remove_file(tmp.0.join("content/mcfx/bad.mcfx.json"))?;
    p.build_example(None)?;
    assert!(dir.join("scenes/second/spawn.mcfunction").is_file());
    assert!(p.fresh()?.preview.is_none());
    p.build(true)?;
    Ok(())
}
#[test]
fn cache_observes_dependencies_budget_and_changed_outputs() -> Result<()> {
    let (tmp, p) = project()?;
    p.build(false)?;
    let (hits, misses, bytes) = p.cache_stats();
    assert_eq!((hits, misses), (0, 5));
    assert!((1..=96 * 1024 * 1024).contains(&bytes));
    p.build(true)?;
    assert_eq!(p.cache_stats(), (5, 5, bytes));
    let src = tmp.0.join("content/mcfx/fall.mcfx.json");
    fs::write(&src, [fs::read(&src)?, vec![b' ']].concat())?;
    assert!(p.build(true).is_err());
    assert_eq!(p.cache_stats().1, 9);
    let mut settings = Policy::default();
    settings.commands += 5;
    fs::write(
        tmp.0.join("content/mcfx/fall.budget.json"),
        serde_json::to_vec(&settings)?,
    )?;
    p.build(false)?;
    assert_eq!(p.cache_stats().1, 13);
    let first = tmp.0.join("content/mcfx-scenes/first.scene.json");
    fs::remove_file(first)?;
    p.build(false)?;
    Project::open(&tmp.0)?.build(true)?;
    fs::write(
        tmp.0
            .join("src/show/data/show/function/mcfx/fall/spawn.mcfunction"),
        b"custom",
    )?;
    assert!(p.build(true).is_err());
    assert!(p.build(false).is_err());
    Ok(())
}

#[test]
fn behavior_library_follows_revisions_without_overwriting_local_values_or_raw_sources() -> Result<()>
{
    use serde_json::json;
    let (_dir, mut p) = project()?;
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/reed.mcfx.json"))?;
    let stream = &mut d["emitters"][0]["emission"];
    let mut asset = json!({"id":"gold","format":"mcfx-behavior-v1","label":"长河","behaviors":stream["behaviors"]});
    let old = p.save_behavior(&asset, None)?;
    stream["behavior_link"] = json!({"id":"gold","base":asset["behaviors"]});
    stream["behaviors"][3]["width"] = json!(0.71);
    let original = serde_json::to_vec_pretty(&d)?;
    p.save("reed", &original, None)?;
    assert_eq!(p.behavior_users("gold")?, ["reed"]);
    let catalog = mcfx::trial::catalog::scan(&p);
    assert!(catalog["图案/reed"].uses.contains("行为/gold"));
    assert_eq!(catalog["行为/gold"].label, "长河");
    assert!(catalog["行为/gold"].used_by.contains("图案/reed"));
    p.build(false)?;
    p.build(true)?;
    let before = p.cache_stats();
    asset["behaviors"][3]["width"] = json!(0.2);
    asset["behaviors"][3]["target"] = json!([1., 4., 2.]);
    let revision = p.save_behavior(&asset, Some(&old))?;
    let resolved: Value = serde_json::from_slice(&p.read("reed")?)?;
    assert_eq!(p.raw_effect("reed")?, original);
    let op = &resolved["emitters"][0]["emission"]["behaviors"][3];
    assert_eq!(op["width"], 0.71);
    assert_eq!(op["target"], json!([1., 4., 2.]));
    assert!(p.save_behavior(&asset, Some(&old)).is_err());
    assert!(p.build(true).is_err());
    p.build(false)?;
    p.build(true)?;
    assert!(p.cache_stats().1 > before.1);
    let mut stale = asset.clone();
    stale["behaviors"].as_array_mut().unwrap().remove(1);
    assert!(p.save_behavior(&stale, Some(&revision)).is_err());
    assert_eq!(p.read_behavior("gold")?.1, revision);
    assert!(p.read_behavior("../gold").is_err());
    assert!(
        p.save_behavior(
            &json!({"id":"a","label":"x","format":"mcfx-behavior-v1","behaviors":[]}),
            None
        )
        .is_err()
    );
    let mut scene = Scene::empty("lantern");
    scene.duration_ticks = 184;
    scene.clips.push(Clip::new("reed", 184));
    assert_eq!(p.scene_library(&scene)?.len(), 1);
    std::fs::remove_file(p.root.join("content/mcfx-behaviors/gold.behavior.json"))?;
    assert!(p.scene_library(&scene).is_err());
    assert!(p.build(false).is_err());
    mcfx::effect::Effect::parse(&original)?;
    Ok(())
}

#[test]
fn tempo42_shared_guides_reorder_and_local_clock_overrides_follow_ids() -> Result<()> {
    use serde_json::json;
    let (_dir, mut p) = project()?;
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/line.mcfx.json"))?;
    let stream = &mut d["emitters"][0]["emission"];
    let mut a = stream["behaviors"][3].clone();
    a["uid"] = json!("left");
    a["tempo"] = json!({"arrival":50,"period":10});
    let mut b = a.clone();
    b["uid"] = json!("right");
    b["target"] = json!([2., 3., 1.]);
    let mut asset =
        json!({"id":"clocks","format":"mcfx-behavior-v1","label":"双路","behaviors":[a,b]});
    let old = p.save_behavior(&asset, None)?;
    stream["behavior_link"] = json!({"id":"clocks","base":asset["behaviors"]});
    stream["behaviors"] = asset["behaviors"].clone();
    stream["behaviors"][1]["tempo"]["arrival"] = json!(62);
    stream["behaviors"][1]["width"] = json!(0.11);
    let src = serde_json::to_vec(&d)?;
    p.save("line", &src, None)?;
    asset["behaviors"].as_array_mut().unwrap().reverse();
    asset["behaviors"][0]["tempo"] = json!({"duration":16,"spread":{"const":0.5}});
    asset["behaviors"][0]["target"] = json!([5., 3., 1.]);
    let revision = p.save_behavior(&asset, Some(&old))?;
    let resolved: Value = serde_json::from_slice(&p.read("line")?)?;
    let rows = &resolved["emitters"][0]["emission"]["behaviors"];
    assert_eq!(rows[0]["uid"], "right");
    assert_eq!(rows[0]["width"], 0.11);
    assert_eq!(rows[0]["target"], json!([5., 3., 1.]));
    assert_eq!(
        rows[0]["tempo"],
        json!({"arrival":62,"period":10,"spread":{"const":0.5}})
    );
    assert_eq!(rows[1], a);
    assert_eq!(p.raw_effect("line")?, src);
    asset["behaviors"][1]["uid"] = json!("right");
    assert!(p.save_behavior(&asset, Some(&revision)).is_err());
    asset["behaviors"] = json!([a]);
    assert!(p.save_behavior(&asset, Some(&revision)).is_err());
    assert_eq!(p.read_behavior("clocks")?.1, revision);
    Ok(())
}
