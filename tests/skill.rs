use anyhow::Result;
use mcfx::{
    flight::Flight,
    project::Project,
    skill::{Action, Binding, Kind, Mode, Payload, Signal, Skill, Track, demo::IDS},
};
use serde_json::json;
use std::{fs, path::PathBuf};

#[test]
fn seal_cases_and_causal_times() -> Result<()> {
    for (k, id) in IDS.iter().enumerate() {
        let bytes = fs::read(format!("examples/seal/{id}.skill.json"))?;
        let skill = Skill::parse(&bytes)?;
        assert_eq!(skill, Skill::frost(k));
        let plan = skill.resolve(None)?;
        let run = plan.simulate()?;
        let s = &run.playback.stats;
        let at = |name: &str| {
            run.occurrences
                .iter()
                .find(|o| o.track == skill.index(name))
                .map(|o| o.start)
        };
        assert_eq!(s["particle_commands"], [491, 506, 150, 42, 47136][k]);
        assert_eq!(s["hits"], [1, 1, 0, 0, 96][k]);
        assert_eq!(s["zones"], s["hits"]);
        assert_eq!(s["hooks"], s["hits"]);
        assert_eq!(s["dropped_sites"], 0);
        assert_eq!(at("wall"), (k == 2).then_some(16));
        assert_eq!(at("arrow"), (k != 3).then_some(12));
        if let Some(t) = at("impact") {
            assert_eq!(t, if k == 1 { 24 } else { 20 });
            assert_eq!(at("zone"), Some(t + 10));
            assert_eq!(at("bloom"), Some(t + 10));
            assert_eq!(at("mist"), Some(t + 19));
            let zone = run
                .occurrences
                .iter()
                .find(|o| o.track == skill.index("zone"))
                .unwrap();
            let hit = run.events.iter().find(|e| e.signal == Signal::Hit).unwrap();
            assert_eq!(zone.context.parent_id, hit.parent_id);
            assert_eq!(zone.context.pos, hit.pos);
            assert_eq!(zone.context.power, 120);
            assert_eq!(zone.context.victim, hit.target);
            assert_eq!(hit.hit_index, 1);
            assert_eq!(hit.instance_id, 1);
        }
        assert_eq!(
            plan.compile(&format!("fx{id}"))?.stats["battle"]["skill"],
            true
        );
    }
    Ok(())
}
#[test]
fn graph_gates_and_runaway_inputs() -> Result<()> {
    let mut skill = Skill::frost(0);
    skill.tracks.reverse();
    assert_eq!(skill.resolve(None)?.simulate()?.playback.stats["zones"], 1);
    let arrow = skill.index("arrow");
    skill.tracks[arrow].after = Some("mist".into());
    assert!(skill.resolve(None).is_err());
    skill.tracks[arrow].after = None;
    skill.tracks[arrow].min_power = 121;
    assert_eq!(skill.resolve(None)?.simulate()?.playback.stats["shots"], 0);
    skill.tracks[arrow].min_power = 100;
    skill.tracks[arrow].enabled = false;
    assert_eq!(skill.resolve(None)?.simulate()?.playback.stats["zones"], 0);
    skill.tracks[arrow].enabled = true;
    skill.training.interrupt = Some(26);
    let run = skill.resolve(None)?.simulate()?;
    assert_eq!(run.playback.stats["hits"], 1);
    assert_eq!(run.playback.stats["zones"], 0);
    assert!(run.playback.rows[26..].iter().all(|r| r.sites.is_empty()));
    skill.training.interrupt = None;
    skill.budget = 1;
    let run = skill.resolve(None)?.simulate()?;
    assert!(run.playback.rows.iter().all(|r| r.commands <= 1));
    assert_eq!(run.playback.stats["zones"], 1);
    skill.tracks.push(Track::new(
        "bad",
        "",
        0,
        Action::Callback {
            function: "x:go\nkill @s".into(),
        },
    ));
    assert!(skill.resolve(None).is_err());
    skill.tracks.last_mut().unwrap().action = Action::Callback {
        function: "ice:dispatch".into(),
    };
    assert!(skill.resolve(None)?.compile("ice").is_err());
    Ok(())
}
#[test]
fn lanes_reuse_nested_effects_and_strip_old_callbacks() -> Result<()> {
    let mut d = Skill::empty();
    let mut f = Flight::chain_demo(0);
    f.shots[0]
        .callbacks
        .insert(mcfx::flight::Event::Hit, "test:legacy".into());
    d.assets.insert(
        "x".into(),
        Binding::copy(Kind::Flight, &f.id, Payload::single(json!(f))),
    );
    for id in ["a", "b"] {
        d.tracks.push(Track::new(
            id,
            id,
            2,
            Action::Projectile {
                asset: "x".into(),
                lane: 1,
            },
        ));
    }
    let p = d.resolve(None)?;
    assert_eq!(p.flight.chain.assets.len(), 2);
    assert!(p.flight.shots.iter().all(|s| s.callbacks.is_empty()));
    assert_eq!(p.compile("ice")?.stats["hits"], 2);
    Ok(())
}
#[test]
fn follow_pin_detach_and_safe_save() -> Result<()> {
    let root = std::env::temp_dir().join(format!("mcfx-skills-{}", std::process::id()));
    fs::create_dir(&root)?;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    fs::create_dir(root.join("pack"))?;
    fs::write(
        root.join("project.json"),
        br#"{"id":"ice","namespace":"ice","minecraft_version":"1.21.8","datapack":"pack"}"#,
    )?;
    fs::write(
        root.join("pack/pack.mcmeta"),
        br#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut d = Skill::frost(0);
    let data = d.assets["burst"].data()?;
    let fx = root.join("content/mcfx");
    let scenes = root.join("content/mcfx-scenes");
    fs::create_dir_all(&fx)?;
    fs::create_dir_all(&scenes)?;
    fs::write(
        scenes.join("iceburst.scene.json"),
        serde_json::to_vec(&data.document)?,
    )?;
    for (key, p) in &data.patterns {
        fs::write(fx.join(format!("{key}.mcfx.json")), serde_json::to_vec(p)?)?;
    }
    let mut project = Project::open(&root)?;
    let mut pinned = d.clone();
    pinned.assets.insert(
        "burst".into(),
        Binding::from_project(Kind::Scene, "iceburst", Mode::Pinned, &project)?,
    );
    let mut follow = d.clone();
    follow.assets.insert(
        "burst".into(),
        Binding::from_project(Kind::Scene, "iceburst", Mode::Reference, &project)?,
    );
    let rev = d.resolve(None)?.revision;
    assert_eq!(follow.resolve(Some(&project))?.revision, rev);
    assert_eq!(pinned.resolve(None)?.revision, rev);
    let old = project.save_skill(&follow, None)?;
    assert_eq!(project.read_skill("icecast")?, old);
    let mut changed = data.patterns["icetips"].clone();
    changed["label"] = json!("改动");
    fs::write(fx.join("icetips.mcfx.json"), serde_json::to_vec(&changed)?)?;
    assert_ne!(follow.resolve(Some(&project))?.revision, rev);
    assert_eq!(pinned.resolve(None)?.revision, rev);
    pinned
        .assets
        .get_mut("burst")
        .unwrap()
        .snapshot
        .as_mut()
        .unwrap()
        .patterns
        .clear();
    assert!(pinned.resolve(None).is_err());
    fs::write(
        root.join("content/mcfx-skills/icecast.skill.json"),
        b"external",
    )?;
    assert!(project.save_skill(&follow, Some(&old)).is_err());
    d.assets
        .insert("unused".into(), follow.assets["burst"].clone());
    assert_eq!(d.resolve(None)?.revision, rev);
    Ok(())
}
#[test]
fn observer_skill_accounting() -> Result<()> {
    let Some(path) = std::env::var_os("MCFX_SEAL_STUDY") else {
        return Ok(());
    };
    let mut ticks = 0;
    for case in ["demo", "branches", "stress"] {
        let dir = PathBuf::from(&path).join(case);
        let mut zip = zip::ZipArchive::new(fs::File::open(dir.join("profile.zip"))?)?;
        let profile =
            mcfx::observer::Profile::open(&PathBuf::from(&path).join(case).join("profile.zip"))?;
        for r in &profile.report.rows {
            let index = IDS.iter().position(|&id| r.id == id).unwrap();
            let doc = Skill::frost(index);
            let plan = doc.resolve(None)?;
            let run = plan.simulate()?;
            let duration = (plan.period * doc.training.rounds) as usize;
            assert_eq!(r.exact.remaining, 0);
            assert_eq!(r.exact.evictions, 0);
            assert_eq!(r.battle_live.len(), 1);
            for mode in ["exact", "live-1"] {
                let f = zip.by_name(&format!("{}/{}/{mode}/raw.json", r.key, r.view))?;
                let raw: serde_json::Value = serde_json::from_reader(f)?;
                let fences = raw["fences"].as_array().unwrap();
                assert_eq!(fences.len(), duration + 100);
                for (t, v) in fences.iter().enumerate() {
                    let row = &run.playback.rows[t % plan.period as usize];
                    assert_eq!(v["tick"], t);
                    assert_eq!(v["packets"], if t < duration { row.commands } else { 0 });
                    assert_eq!(v["requested"], if t < duration { row.requested } else { 0 });
                    ticks += 1;
                }
            }
            for b in r.battle.iter().chain(&r.battle_live) {
                assert!(b.skill);
                assert_eq!(b.hits, b.zones);
                assert_eq!(b.hits, b.hooks);
                assert_eq!(b.dropped, Some(0));
                assert_eq!(b.shots, b.arrived);
                assert_eq!(json!(b.hits), run.playback.stats["hits"]);
                assert_eq!(json!(b.cut), run.playback.stats["cut"]);
                assert_eq!(json!(b.walls), run.playback.stats["walls"]);
            }
        }
    }
    assert_eq!(ticks, 3600);
    Ok(())
}
