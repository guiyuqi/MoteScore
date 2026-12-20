use anyhow::Result;
use mcfx::{
    melee::{Input, Melee, Policy, SLOTS, demo::STEMS},
    observer::Profile,
};
use serde_json::json;
use std::path::Path;
#[test]
fn released_demos_have_identical_inputs_and_gameplay_under_all_policies() -> Result<()> {
    for (i, stem) in STEMS.iter().enumerate() {
        let original = Melee::demo(i, Policy::Independent);
        let base = original.resolve()?.simulate()?;
        for (mode, v) in Policy::ALL.into_iter().zip(['r', 'o', 'f']) {
            let path = format!("examples/melee/{stem}{v}.melee.json");
            let d = Melee::read(&std::fs::read(path)?)?;
            assert_eq!(d, Melee::demo(i, mode));
            assert_eq!(d.actions, original.actions);
            let p = d.resolve()?;
            let r = p.simulate()?;
            assert_eq!(r.codes().0, base.codes().0);
            assert_eq!(r.ticks.len(), base.ticks.len());
            for (row, old) in r.ticks.iter().zip(&base.ticks) {
                assert_eq!(row.marks, old.marks);
                assert_eq!(row.actors, old.actors);
                assert_eq!(row.missing, 0);
            }
            if mode != Policy::Independent {
                assert!(
                    r.playback
                        .rows
                        .iter()
                        .all(|f| f.commands <= d.commands && f.requested <= d.requests)
                );
            }
            assert_eq!(r.playback.stats["casts"], r.playback.stats["done"]);
            assert_eq!(Melee::read(&serde_json::to_vec(&p.tape(&r))?)?, d);
        }
    }
    Ok(())
}
#[test]
fn same_tick_slots_are_exclusive_and_reusable_after_cancel() -> Result<()> {
    let mut d = Melee::demo(0, Policy::Fair);
    d.actions.clear();
    for _ in 0..=SLOTS {
        d.cast(0, 0, 0, 1);
    }
    d.insert(1, Input::Pause { id: 1 });
    d.insert(2, Input::Cancel { id: 2 });
    let new = d.cast(2, 1, 0, 1);
    d.insert(3, Input::Resume { id: 1 });
    let r = d.resolve()?.simulate()?;
    assert_eq!(r.ticks[0].casts.len(), SLOTS);
    assert_eq!(r.playback.stats["rejected"], 1);
    assert!(r.ticks[1].casts[0].paused);
    assert_eq!(r.ticks[1].casts[0].commands, 0);
    assert_eq!(r.ticks[2].casts[1].id, new);
    assert_eq!(r.ticks[3].casts[0].age, 1);
    assert_eq!(r.playback.stats["done"], SLOTS + 1);
    Ok(())
}
#[test]
fn shared_mark_consumed_once_and_expiry_exclusive() -> Result<()> {
    let mut d = Melee::demo(2, Policy::Fair);
    let r = d.resolve()?.simulate()?;
    let combos = |t: usize| r.ticks[t].events.iter().filter(|e| e.kind == 3).count();
    assert_eq!(combos(13), 1);
    assert_eq!(combos(14), 0);
    assert_eq!(combos(68), 0);
    assert_eq!(r.playback.stats["combos"], 2);
    d.actions.clear();
    d.insert(
        0,
        Input::Mark {
            who: 2,
            channel: 1,
            ttl: 3,
        },
    );
    d.cast(0, 1, 1, 2);
    d.cast(0, 1, 1, 2);
    let r = d.resolve()?.simulate()?;
    assert_eq!(r.playback.stats["combos"], 1);
    assert_eq!(r.playback.stats["hits"], 2);
    assert_eq!(r.ticks[2].marks[2][0], 0);
    Ok(())
}
#[test]
fn starvation_rotates_and_never_suppresses_hits() -> Result<()> {
    let mut d = Melee::demo(0, Policy::Fair);
    d.commands = 4;
    d.requests = 4;
    d.hold = 1;
    d.actions.clear();
    for _ in 0..3 {
        d.cast(0, 0, 0, 1);
    }
    let r = d.resolve()?.simulate()?;
    assert_eq!(r.playback.stats["hits"], 3);
    assert!(r.ticks[0].missing > 0);
    assert_ne!(r.ticks[0].order[0], r.ticks[1].order[0]);
    d.commands = 1000;
    d.requests = 1;
    let tiny = d.resolve()?.simulate()?;
    assert!(tiny.playback.rows.iter().all(|f| f.requested <= 1));
    assert_eq!(tiny.codes().0, r.codes().0);
    Ok(())
}
#[test]
fn seek_rebuilds_moves_and_loss_and_rejects_edited_results() -> Result<()> {
    let mut d = Melee::demo(1, Policy::Fair);
    let mut p = d.resolve()?;
    let r = p.simulate()?;
    assert_eq!(r.playback.stats["walls"], 2);
    assert_eq!(r.playback.stats["lost"], 1);
    let mut tape = p.tape(&r);
    tape["result"]["ticks"][0]["events"][0]["target"] = json!(1);
    assert!(Melee::read(&serde_json::to_vec(&tape)?).is_err());
    d.cast(65, 0, 0, 1);
    assert!(p.update(&d).is_err());
    assert_eq!(r.digest, p.simulate()?.digest);
    d.actions.pop();
    d.insert(
        74,
        Input::Move {
            who: 0,
            pos: [9., 4.],
        },
    );
    let next = p.update(&d)?;
    assert_ne!(next.digest, r.digest);
    assert_eq!(next.digest, d.resolve()?.simulate()?.digest);
    d.skills[2].radius = 0.7;
    assert_eq!(p.update(&d)?.digest, d.resolve()?.simulate()?.digest);
    Ok(())
}
#[test]
fn replay_ends_paused_casts_and_drains_late_casts() -> Result<()> {
    let mut d = Melee::demo(0, Policy::Fair);
    d.actions.clear();
    d.length = 1;
    let id = d.cast(0, 1, 0, 1);
    d.insert(0, Input::Pause { id });
    d.cast(0, 0, 0, 1);
    let r = d.resolve()?.simulate()?;
    assert_eq!(r.ticks.len(), 13);
    assert_eq!(r.playback.stats["cut"], 1);
    assert_eq!(r.playback.stats["done"], 2);
    assert_eq!(r.playback.stats["hits"], 1);
    Ok(())
}
#[test]
fn invalid_inputs_do_not_reach_datapack_codegen() {
    for f in [
        |d: &mut Melee| d.skills[0].id = "../".into(),
        |d: &mut Melee| d.skills[0].give = 5,
        |d: &mut Melee| d.actors[0].pos[0] = 1.23456,
        |d: &mut Melee| d.actions.reverse(),
        |d: &mut Melee| d.actions.push(d.actions[0]),
        |d: &mut Melee| d.insert(0, Input::Cancel { id: 123 }),
        |d: &mut Melee| {
            d.insert(
                0,
                Input::Mark {
                    who: 0,
                    channel: 0,
                    ttl: 0,
                },
            )
        },
        |d: &mut Melee| d.hold = 0,
    ] {
        let mut d = Melee::demo(2, Policy::Fair);
        f(&mut d);
        assert!(d.resolve().is_err());
    }
}
#[test]
fn observer_melee_captures() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_MELEE_STUDY") else {
        return Ok(());
    };
    let mut sums = [0; 3];
    for (i, groups) in [[4, 4, 3], [5, 5, 6], [7, 7, 6], [2, 2, 3], [1, 1, 0]]
        .iter()
        .enumerate()
    {
        for (policy, n) in Policy::ALL.into_iter().zip(groups) {
            let d = Melee::demo(i, policy);
            let mut profile = Profile::open(&Path::new(&root).join(format!("p{n}/profile.zip")))?;
            let a = profile.compare_melee(&d.resolve()?)?;
            assert_eq!(a.differences, 0, "{}", a.summary());
            sums[0] += a.runs;
            sums[1] += a.ticks;
            sums[2] += a.decisions;
        }
    }
    assert_eq!(sums, [30, 6956, 2706]);
    Ok(())
}
