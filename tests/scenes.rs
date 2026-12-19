use anyhow::Result;
use mcfx::{
    project::Project,
    quality::{Mode, Policy},
    scene::{Clip, Library, Mix, Scene, Source},
};
use std::{
    fs,
    path::{Path, PathBuf},
};
fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")
}
fn demo() -> Result<(Scene, Library)> {
    let scene = Scene::parse(&fs::read(dir().join("skyfall.scene.json"))?)?;
    let lib = scene.load(|id| Source::read(&dir(), id))?;
    Ok((scene, lib))
}
#[test]
fn references_are_bounded_and_windows_are_not_silently_repaired() -> Result<()> {
    let (mut scene, lib) = demo()?;
    let good = scene.clips[0].clone();
    for (i, mut bad) in vec![good.clone(); 6].into_iter().enumerate() {
        match i {
            0 => bad.effect = "../bloom".into(),
            1 => bad.repeats = u32::MAX,
            2 => bad.first = 1,
            3 => bad.scale = 0.,
            4 => bad.window = Some([1, 10]),
            _ => bad.effect = "absent".into(),
        }
        scene.clips[0] = bad;
        assert!(scene.validate(&lib).is_err());
    }
    assert!(Scene::parse(b"{}").is_err());
    Ok(())
}
#[test]
fn locked_impact_and_source_trims_match_real_scene_frames() -> Result<()> {
    let (mut scene, lib) = demo()?;
    assert_eq!(scene.clips[3].local(147), Some(105));
    assert_eq!(scene.clips[4].local(170), Some(23));
    assert_eq!(scene.clips[4].local(171), None);
    let mut mix = Mix::new(&scene, &lib, Some(8.))?;
    assert_eq!(mix.summary()["peak_sites"], 2592);
    mix.stagger(&scene);
    assert_eq!(mix.starts, [0, 17, 34, 42, 147, 170]);
    for (c, &s) in scene.clips.iter_mut().zip(&mix.starts) {
        c.start = s
    }
    let result = mix.summary();
    assert_eq!(result["peak_sites"], 1614);
    assert_eq!(result["particle_commands"], 113882);
    for (t, v) in mix.ticks.iter().enumerate().take(220) {
        let pts = scene.frame(&lib, t as u32, Some(8.))?;
        assert_eq!(pts.len() as u64, v.commands);
        assert_eq!(
            pts.iter()
                .map(|p| u64::from(p.dust.count.max(1)))
                .sum::<u64>(),
            v.requested
        );
    }
    assert_eq!(mix.ticks[220].commands, 0);
    assert!(mix.ticks[220].alive() > 0);
    assert_eq!(scene.compile(&lib, "fxsky")?.stats["peak_sites"], 1614);
    Ok(())
}
#[test]
fn one_tick_stagger_preserves_exact_cycle_and_never_drifts() -> Result<()> {
    let mut doc = Scene::empty("duo");
    doc.duration_ticks = 100;
    doc.looping = true;
    doc.clips = vec![Clip::new("bloom", 100), Clip::new("glyph", 99)];
    doc.clips[1].window = Some([0, 1]);
    let lib = doc.load(|id| Source::read(&dir(), id))?;
    let mut mix = Mix::new(&doc, &lib, Some(0.))?;
    assert_eq!(mix.summary()["peak_sites"], 2831);
    mix.stagger(&doc);
    assert_eq!(mix.starts, [0, 1]);
    assert_eq!(mix.summary()["peak_sites"], 1460);
    assert_eq!(mix.summary()["particle_commands"], 82746);
    assert!(mix.ticks[0].alive() > mix.ticks[0].requested);
    Ok(())
}
#[test]
fn same_source_reused_with_independent_placements_and_repeats() -> Result<()> {
    let mut doc = Scene::empty("test");
    let mut a = Clip::new("burst", 1);
    a.start = 3;
    a.repeats = 2;
    let mut b = a.clone();
    b.rotation_deg[1] = 90.;
    b.scale = 2.;
    b.offset = [1., 3., 4.];
    doc.clips = vec![a, b];
    let lib = doc.load(|id| Source::read(&dir(), id))?;
    assert_eq!(lib.len(), 1);
    let v = doc.frame(&lib, 3, None)?;
    assert_eq!(v, doc.frame(&lib, 4, None)?);
    assert!(doc.frame(&lib, 2, None)?.is_empty());
    assert_eq!(v.len(), 888);
    assert_eq!(v[444].position, [1., 3., 4.]);
    let d = v[0].dust.delta;
    let other = v[444].dust.delta;
    assert!((other[0] - 2. * d[2]).abs() < 1e-9 && (other[2] + 2. * d[0]).abs() < 1e-9);
    assert_eq!(doc.compile(&lib, "fxscene")?.stats["unique_frames"], 2);
    doc.clips[0].enabled = false;
    assert_eq!(doc.frame(&lib, 3, None)?.len(), 444);
    Ok(())
}
#[test]
fn independent_distance_bands_do_not_cull_unconfigured_tracks() -> Result<()> {
    let mut doc = Scene::empty("test");
    doc.clips = vec![Clip::new("burst", 1), Clip::new("arc", 1)];
    let lib = doc.load(|id| {
        let mut s = Source::read(&dir(), id)?;
        if id == "burst" {
            s.policy = Policy {
                mode: Mode::Enforce,
                ..Default::default()
            };
        }
        Ok(s)
    })?;
    let none = doc.frame(&lib, 0, None)?.len();
    let at = |d| doc.frame(&lib, 0, Some(d)).unwrap().len();
    assert!(at(8.) > at(24.) && at(24.) > none && none > 0);
    assert_eq!(at(29.), none);
    assert!(doc.compile(&lib, "fxscene")?.stats["events"] == 1);
    Ok(())
}
#[test]
fn scene_project_reload_conflict_check_and_regeneration() -> Result<()> {
    let tmp = std::env::temp_dir().join(format!(
        "mcfx-scenetest-{}-{}",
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
    let mut p = Project::open(&tmp)?;
    let mut doc = Scene::empty("test");
    doc.clips.push(Clip::new("arc", 10));
    assert!(p.save_scene(&doc, None).is_err());
    p.save("arc", &fs::read(dir().join("arc.mcfx.json"))?, None)?;
    let old = p.save_scene(&doc, None)?;
    assert_eq!(p.scenes, ["test"]);
    assert_eq!(p.read_scene("test")?, old);
    assert!(p.save_scene(&doc, None).is_err());
    p.build(false)?;
    p.build(true)?;
    let tree = tmp.join("src/game/data/game/function/mcfx");
    assert!(
        fs::read_to_string(tree.join("tick.mcfunction"))?
            .contains("game:mcfx/scenes/test/dispatch")
    );
    doc.clips[0].offset[0] = 2.;
    p.save_scene(&doc, Some(&old))?;
    assert!(p.build(true).is_err());
    assert!(p.save_scene(&doc, Some(&old)).is_err());
    p.build(false)?;
    p.build(true)?;
    // A second arrangement should reference the exact same particle functions,
    // even with different offsets and start times. Its dispatch stays private.
    let mut second = doc.clone();
    second.id = "edit".into();
    second.clips[0].start = 2;
    second.clips[0].offset[0] = 7.;
    p.save_scene(&second, None)?;
    p.build(false)?;
    p.build(true)?;
    let event = |path: &str| -> Result<String> {
        let text = fs::read_to_string(tree.join(path))?;
        let id = text
            .lines()
            .find_map(|s| {
                s.split_once("run function game:mcfx/scenes/_frames/")
                    .map(|(_, id)| id)
            })
            .unwrap();
        let body = fs::read_to_string(tree.join(format!("scenes/_frames/{id}.mcfunction")))?;
        assert!(body.contains("particle minecraft:"));
        assert!(body.contains("scoreboard players set #sent "));
        Ok(id.to_owned())
    };
    assert_eq!(
        event("scenes/test/scene/0.mcfunction")?,
        event("scenes/edit/scene/2.mcfunction")?
    );
    assert_ne!(
        fs::read(tree.join("scenes/test/dispatch.mcfunction"))?,
        fs::read(tree.join("scenes/edit/dispatch.mcfunction"))?
    );
    assert!(!tree.join("scenes/test/frames").exists());
    fs::remove_dir_all(tmp)?;
    Ok(())
}
