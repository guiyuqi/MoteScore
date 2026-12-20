use anyhow::Result;
use mcfx::{
    accord::Policy,
    observer::Profile,
    project::Project,
    skill::{Mode, Skill},
    trial::{Output, Slot, Trial, catalog, demo::KEYS, events},
};
use serde_json::json;
use std::{fs, path::Path};

#[test]
fn all_variants_share_the_same_skill_and_decision_graph() -> Result<()> {
    for (i, k) in KEYS.iter().enumerate() {
        let base = Trial::demo(i, Policy::Independent).resolve(None)?;
        for (policy, suffix) in Policy::ALL.into_iter().zip(['r', 'o', 'f']) {
            let d = Trial::parse(&fs::read(format!("examples/trial/{k}{suffix}.trial.json"))?)?;
            assert_eq!(d, Trial::demo(i, policy));
            let p = d.resolve(None)?;
            assert_eq!(d.slots, base.doc.slots);
            assert_eq!(d.casts, base.doc.casts);
            for (a, b) in base.score.lanes.iter().zip(&p.score.lanes) {
                assert_eq!(events(a), events(b));
                assert_eq!(a.run.codes(1), b.run.codes(1));
            }
            let stats = p.compile("test", Output::Practice)?.stats;
            assert_eq!(stats["instances"], d.casts.len());
            if i < 3 {
                assert_eq!(
                    p.compile("test", Output::Solo)?.stats["area_hits"],
                    stats["area_hits"]
                );
                assert_ne!(
                    p.compile("test", Output::Score)?.zip_sha256()?,
                    p.compile("test", Output::Practice)?.zip_sha256()?
                );
            } else {
                assert!(p.compile("test", Output::Solo).is_err());
            }
        }
    }
    Ok(())
}

#[test]
fn frozen_asset_and_item_survive_project_changes() -> Result<()> {
    let root = std::env::temp_dir().join(format!("trial-project-{}", std::process::id()));
    fs::create_dir(&root)?;
    let result = (|| -> Result<()> {
        fs::create_dir_all(root.join("src/pack"))?;
        fs::create_dir_all(root.join("content/items"))?;
        fs::write(
            root.join("project.json"),
            json!({"id":"a","namespace":"a","datapack":"src/pack","minecraft_version":"1.21.8"})
                .to_string(),
        )?;
        fs::write(
            root.join("src/pack/pack.mcmeta"),
            json!({"pack":{"pack_format":81}}).to_string(),
        )?;
        fs::write(root.join("content/items/wand.json"),json!({"id":"wand","base_item":"minecraft:warped_fungus_on_a_stick","custom_data":{"wand":1}}).to_string())?;
        let mut p = Project::open(&root)?;
        let mut skill = Skill::shade(0);
        let original = p.save_skill(&skill, None)?;
        let mut d = Trial::demo(0, Policy::Fair);
        d.slots[0].link();
        d.slots[0].item = Some("wand".into());
        let bytes = p.save_trial(&d, None)?;
        assert_eq!(p.read_trial(&d.id)?, bytes);
        assert_eq!(Trial::parse(&bytes)?, d);
        assert!(p.save_trial(&d, None).is_err());
        assert!(p.save_trial(&d, Some(b"stale")).is_err());
        let c = catalog::scan(&p);
        assert!(c["技能/shcut"].used_by.contains("技能组/tcutf"));
        assert!(c["物品/wand"].used_by.contains("技能组/tcutf"));
        let a = d.resolve(Some(&p))?;
        let mut frozen = a.frozen()?;
        let game = frozen
            .resolve(None)?
            .compile("fx", Output::Game)?
            .zip_sha256()?;
        skill.label.push('改');
        p.save_skill(&skill, Some(&original))?;
        assert_ne!(d.resolve(Some(&p))?.revision, a.revision);
        fs::remove_file(root.join("content/items/wand.json"))?;
        assert!(d.resolve(Some(&p)).is_err());
        assert_eq!(
            frozen
                .resolve(None)?
                .compile("fx", Output::Game)?
                .zip_sha256()?,
            game
        );
        frozen.slots[0].snapshot.as_mut().unwrap().label.push('改');
        assert!(frozen.resolve(None).is_err());
        Ok(())
    })();
    fs::remove_dir_all(root)?;
    result
}

#[test]
fn release_keeps_equipped_skills_once_and_omits_rehearsal_roots() -> Result<()> {
    let mut d = Trial::demo(4, Policy::Fair);
    d.slots[3] = Slot::follow("shrise");
    d.slots[3].enabled = false;
    let p = d.resolve(None)?;
    assert_eq!(p.dependencies["excluded"], json!(["shrise"]));
    let game = p.compile("hub", Output::Game)?;
    assert_eq!(game.stats["entry_points"].as_array().unwrap().len(), 3);
    assert_eq!(game.stats["limit"], 12);
    assert!(game.stats["pruned_functions"].as_u64().unwrap() > 10);
    let path = std::env::temp_dir().join(format!("trial-game-{}", std::process::id()));
    game.write(&path, false)?;
    game.write(&path, true)?;
    for name in [
        "hub/function/give/shcut",
        "hub/function/cast/iceblade",
        "hub/function/start/brfront",
        "hub1/function/skill/notify/2/hit",
        "hub1/function/zone/6/test",
    ] {
        assert!(
            path.join(format!("data/{name}.mcfunction")).is_file(),
            "{name}"
        );
    }
    for name in [
        "hub/function/cast/shrise",
        "hub1/function/mock/1",
        "hub/function/spawn",
        "hub1/function/zone/targets",
        "hub1/function/trail/log",
    ] {
        assert!(
            !path.join(format!("data/{name}.mcfunction")).exists(),
            "{name}"
        );
    }
    fs::remove_dir_all(path)?;
    Ok(())
}

#[test]
fn invalid_bindings_and_unsafe_paths_fail_closed() {
    let good = Trial::demo(0, Policy::Fair);
    let mut d = good.clone();
    d.slots.push(d.slots[0].clone());
    assert!(d.resolve(None).is_err());
    for mode in [Mode::Pinned, Mode::Reference] {
        let mut d = good.clone();
        d.slots[0].mode = mode;
        assert!(d.resolve(None).is_err());
    }
    let mut d = good.clone();
    d.casts[0].skill = "missing".into();
    assert!(d.resolve(None).is_err());
    let mut d = good;
    d.slots[0].item = Some("../outside".into());
    assert!(d.resolve(None).is_err());
}

#[test]
fn actual_observer_events_in_every_environment() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_TRIAL_STUDY") else {
        return Ok(());
    };
    for (i, groups) in [[4, 4, 3], [5, 5, 6], [7, 7, 6], [2, 2, 3], [1, 1, 0]]
        .iter()
        .enumerate()
    {
        for (policy, n) in Policy::ALL.into_iter().zip(groups) {
            let p = Trial::demo(i, policy).resolve(None)?;
            let mut checks = vec![(Output::Practice, *n)];
            if i < 3 && policy == Policy::Fair {
                let j = [10, 8, 9][i];
                checks.extend([(Output::Solo, j), (Output::Score, j)]);
            }
            for (mode, n) in checks {
                let mut profile =
                    Profile::open(&Path::new(&root).join(format!("p{n}/profile.zip")))?;
                let a = profile.compare_trial(&p, mode)?;
                assert_eq!(a.differences, 0, "{}", a.summary());
                assert_eq!(a.runs, 2);
                assert_eq!(
                    a.notifications,
                    2 * p.score.lanes.iter().map(|l| events(l).len()).sum::<usize>()
                );
                assert!(a.decisions > 0);
            }
        }
    }
    Ok(())
}
