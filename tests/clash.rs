use anyhow::Result;
use mcfx::{
    accord::Policy,
    observer::Profile,
    skill::Signal,
    trial::{
        Output, Trial,
        clash::IDS,
        events,
        field::{Actor, Input, Outcome, Side},
    },
};
use std::{fs, path::Path};

#[test]
fn same_inputs_same_outcomes_for_all_versions() -> Result<()> {
    for (i, id) in IDS.iter().enumerate() {
        let base = Trial::clash(i, Policy::Independent).resolve(None)?;
        let reference = base.battle.unwrap();
        for (mode, suffix) in Policy::ALL.into_iter().zip(["r", "o", "f"]) {
            let d = Trial::parse(&fs::read(format!(
                "examples/clash/{id}{suffix}.trial.json"
            ))?)?;
            assert_eq!(d, Trial::clash(i, mode));
            let p = d.resolve(None)?;
            let log = p.battle.as_ref().unwrap();
            assert_eq!(log.trace, reference.trace);
            assert_eq!(log.events, reference.events);
            let run = p.score.simulate();
            assert!(run.playback.stats["first_missing"].is_null());
            if mode != Policy::Independent {
                assert!(
                    run.playback
                        .rows
                        .iter()
                        .all(|f| f.commands <= d.commands && f.requested <= d.requests)
                );
            }
            let tape = p.recording()?;
            let next = Trial::replay(&tape)?.resolve(None)?;
            assert_eq!(next.recording()?, tape);
            assert_eq!(next.battle.unwrap().events, reference.events);
            let a = p.compile("clash", Output::Game)?;
            assert_eq!(a.stats["field"]["team"], "clash.team");
            if i == 2 && mode == Policy::Fair {
                let dir = std::env::temp_dir().join(format!("clash-{}", std::process::id()));
                fs::create_dir(&dir)?;
                a.write(&dir, false)?;
                let base = dir.join("data/clash/function");
                for v in ["trace", "input", "role", "spawn.mcfunction"] {
                    assert!(!base.join(v).exists());
                }
                assert!(base.join("interrupt.mcfunction").is_file());
                fs::remove_dir_all(dir)?;
            }
        }
    }
    Ok(())
}
#[test]
fn admission_is_per_actor_and_mark_is_atomic() -> Result<()> {
    let mut d = Trial::clash(2, Policy::Fair);
    let f = d.field.as_mut().unwrap();
    let mut second = f.inputs[2].clone();
    second.actor = 0;
    f.inputs.push(second);
    let p = d.resolve(None)?;
    let b = p.battle.unwrap();
    assert_eq!(
        b.receipts.iter().map(|v| v.result).collect::<Vec<_>>(),
        [
            Outcome::Cast,
            Outcome::State,
            Outcome::Cast,
            Outcome::State,
            Outcome::State
        ]
    );
    assert_eq!(
        (b.stacks(1, 1, 19), b.stacks(1, 1, 20), b.stacks(1, 1, 22)),
        (0, 1, 0)
    );
    let f = d.field.as_mut().unwrap();
    f.states[0].ttl = 2;
    let expired = d.resolve(None)?.battle.unwrap();
    assert_eq!(expired.accepted, [0]);
    assert_eq!(expired.changes.last().unwrap().tick, 22);
    let f = d.field.as_mut().unwrap();
    f.inputs[2].tick = 20;
    f.inputs[4].tick = 21;
    let later = d.resolve(None)?.battle.unwrap();
    assert_eq!(later.accepted, [0, 4]);
    let b = Trial::clash(0, Policy::Ordered)
        .resolve(None)?
        .battle
        .unwrap();
    assert_eq!(b.receipts[1].result, Outcome::Cooldown);
    assert_eq!(b.receipts[1].ready, 12);
    assert_eq!(b.accepted, [0, 2]);
    Ok(())
}
#[test]
fn interrupt_leave_loadout_and_locked_target() -> Result<()> {
    let p = Trial::clash(3, Policy::Fair).resolve(None)?;
    assert_eq!(p.score.lanes[0].end, 6);
    assert_eq!(p.score.lanes[0].run.events.len(), 1);
    assert_eq!(p.battle.unwrap().receipts[1].result, Outcome::Cut);
    let mut d = Trial::clash(1, Policy::Fair);
    let f = d.field.as_mut().unwrap();
    f.actors[1].exit = Some(16);
    let p = d.resolve(None)?;
    let lane = &p.score.lanes[0];
    assert!(
        lane.run
            .events
            .iter()
            .any(|e| e.signal == Signal::Lost && e.tick == 16)
    );
    assert!(p.battle.unwrap().changes.is_empty());
    d.field.as_mut().unwrap().actors[1].exit = Some(0);
    assert_eq!(
        d.resolve(None)?.battle.unwrap().receipts[0].result,
        Outcome::Target
    );
    let f = d.field.as_mut().unwrap();
    f.inputs[0].target = None;
    f.rules.get_mut("iceblade").unwrap().side = Side::Ally;
    f.actors[2].team = 1;
    assert_eq!(d.resolve(None)?.battle.unwrap().receipts[0].target, Some(2));
    let mut d = Trial::clash(2, Policy::Fair);
    d.slots[1].enabled = false;
    let p = d.resolve(None)?;
    assert_eq!(p.battle.as_ref().unwrap().receipts[2].result, Outcome::Gear);
    Trial::replay(&p.recording()?)?;
    Ok(())
}
#[test]
fn thirteenth_and_empty_and_invalid_recordings() -> Result<()> {
    let mut d = Trial::clash(0, Policy::Fair);
    let f = d.field.as_mut().unwrap();
    f.inputs.clear();
    assert!(d.resolve(None)?.score.lanes.is_empty());
    let f = d.field.as_mut().unwrap();
    f.actors.remove(0);
    for j in 1..=13 {
        f.actors
            .push(Actor::new("剑士", 1, [j as f64 * 0.1, 0., -6.]));
        f.inputs.push(Input {
            actor: j,
            skill: "shcut".into(),
            tick: 0,
            target: Some(0),
        });
    }
    let p = d.resolve(None)?;
    let b = p.battle.as_ref().unwrap();
    assert_eq!(b.peak, 12);
    assert_eq!(b.receipts[12].result, Outcome::Full);
    let mut tape: serde_json::Value = serde_json::from_slice(&p.recording()?)?;
    tape["trial"]["field"]["inputs"][0]["tick"] = 1.into();
    assert!(Trial::replay(&serde_json::to_vec(&tape)?).is_err());
    d.field.as_mut().unwrap().inputs[0].actor = 17;
    assert!(d.resolve(None).is_err());
    Ok(())
}
#[test]
fn shared_clock_normalizes_target_ids() -> Result<()> {
    let a = Trial::frost_control().resolve(None)?;
    let b = Trial::clash(1, Policy::Fair).resolve(None)?;
    let x = &a.score.lanes[0];
    let y = &b.score.lanes[0];
    assert_eq!(events(x), events(y));
    assert_eq!(events(y).len(), 18);
    assert_eq!(x.run.codes(1), y.run.codes(1));
    assert_eq!(y.run.codes(1).len(), 2);
    assert_eq!(b.battle.unwrap().targets, [vec![1, 2]]);
    Ok(())
}
#[test]
fn original_observer_archives_match_both_capture_modes() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_CLASH_STUDY") else {
        return Ok(());
    };
    let folder = Path::new(&folder);
    let mut n = 0;
    for i in 0..10 {
        let mut profile = Profile::open(&folder.join(format!("p{i}/profile.zip")))?;
        let docs = profile
            .report
            .plan
            .packs
            .iter()
            .map(|p| p.id.to_owned())
            .collect::<Vec<_>>();
        for k in docs.into_iter().filter(|k| k.starts_with('c')) {
            let name = k.trim_end_matches(['1', '2']);
            let d = Trial::parse(&fs::read(format!("examples/clash/{name}.trial.json"))?)?;
            let mode = if k.ends_with('1') {
                Output::Solo
            } else if k.ends_with('2') {
                Output::Score
            } else {
                Output::Practice
            };
            let a = profile.compare_trial(&d.resolve(None)?, mode)?;
            assert_eq!(a.differences, 0, "{} {:?}", k, a.first);
            assert_eq!(a.runs, 2);
            n += 1;
        }
    }
    assert_eq!(n, 18);
    Ok(())
}

#[test]
fn optional_lock_cannot_track_outside_range_and_delayed_shot_loses_exited_target() -> Result<()> {
    let mut d = Trial::clash(1, Policy::Fair);
    let f = d.field.as_mut().unwrap();
    f.inputs[0].target = None;
    d.slots[0].range = 2;
    d.slots[0].require_target = false;
    let p = d.resolve(None)?;
    assert!(
        p.score.lanes[0]
            .run
            .events
            .iter()
            .any(|e| e.tick == 12 && e.signal == Signal::Lost)
    );
    let mut d = Trial::clash(1, Policy::Fair);
    let s = d.slots[0].snapshot.as_mut().unwrap();
    let k = &mut s.tracks[2];
    k.after = Some("power".into());
    k.delay = 4;
    d.field.as_mut().unwrap().actors[1].exit = Some(14);
    let p = d.resolve(None)?;
    assert!(
        p.score.lanes[0]
            .run
            .events
            .iter()
            .any(|e| e.tick == 15 && e.signal == Signal::Lost)
    );
    Ok(())
}
