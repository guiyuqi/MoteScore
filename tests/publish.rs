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
