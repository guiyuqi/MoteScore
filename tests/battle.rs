use anyhow::Result;
use mcfx::battle::{Battle, Mode, Roster};
use mcfx::planning::Priority;
use std::path::Path;
fn load(simple: bool) -> Result<(Battle, Roster)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let b = Battle::parse(&std::fs::read(dir.join(if simple {
        "landing.battle.json"
    } else {
        "eclipse.battle.json"
    }))?)?;
    let roster = b.load(&dir)?;
    Ok((b, roster))
}
#[test]
fn shared_battle_has_identical_calls_and_bounded_dynamic_births() -> Result<()> {
    let (mut b, lib) = load(false)?;
    let mut calls = None;
    for (mode, expected, peak) in [
        (Mode::Full, 436895, 4788),
        (Mode::Static, 159357, 1222),
        (Mode::Dynamic, 179030, 1636),
    ] {
        b.mode = mode;
        let r = b.simulate(&lib, None)?;
        assert_eq!(r.summary["particle_commands"], expected);
        assert_eq!(r.summary["peak_sites"], peak);
        assert_eq!(r.summary["peak_instances"], 5);
        assert_eq!(r.summary["callbacks"]["sentinel/cancel"], 1);
        assert_eq!(r.summary["callbacks"]["sentinel/strike"], 3);
        assert_eq!(r.summary["callbacks"]["verdict/impact"], 1);
        assert_eq!(
            calls.get_or_insert(r.summary["callbacks"].clone()),
            &r.summary["callbacks"]
        );
        let mut bank = b.requested;
        for (t, row) in r.rows.iter().enumerate() {
            if mode == Mode::Dynamic {
                assert!(row.commands <= b.commands && row.requested <= bank);
                bank = (bank - row.requested + b.sustain).min(b.requested);
            }
            assert_eq!(r.frame(&b, &lib, t as u32)?.len() as u32, row.commands);
        }
    }
    let wide = b.simulate(&lib, Some([0., 4., 16.]))?;
    assert_eq!(wide.summary["particle_commands"], 177482);
    assert_eq!(
        wide.summary["tiers"],
        serde_json::json!([0, 214, 93, 72, 164])
    );
    Ok(())
}
#[test]
fn two_pass_fairness_and_priority() -> Result<()> {
    let (mut b, lib) = load(true)?;
    b.casts[0].focus = None;
    b.casts[0].priority = Priority::Normal;
    b.casts.push(b.casts[0].clone());
    b.casts[1].priority = Priority::Important;
    b.commands = 24;
    let r = b.simulate(&lib, None)?;
    assert_eq!(r.rows[0].tiers, vec![Some(1), Some(2)]);
    b.casts[0].focus = Some([0, 1]);
    assert_eq!(
        b.simulate(&lib, None)?.rows[0].tiers,
        vec![Some(2), Some(1)]
    );
    b.commands = 1;
    let r = b.simulate(&lib, None)?;
    assert_eq!(r.summary["particle_commands"], 0);
    assert_eq!(r.rows[32].callbacks.len(), 2);
    Ok(())
}
#[test]
fn distance_hides_births_without_suppressing_gameplay() -> Result<()> {
    let (mut b, lib) = load(true)?;
    b.distances = Some([8, 12, 16]);
    for (distance, tier) in [(8., 4), (10., 3), (16., 2), (17., 0)] {
        let r = b.simulate(&lib, Some([distance, 0., 0.]))?;
        assert_eq!(r.rows[0].tiers[0], Some(tier));
        assert_eq!(r.rows[32].callbacks, vec!["1 · hit"]);
        assert_eq!(r.duration, 36);
    }
    Ok(())
}
#[test]
fn validate_inputs_and_original_independence() -> Result<()> {
    let (b, lib) = load(true)?;
    assert_eq!(Battle::parse(&serde_json::to_vec(&b)?)?, b);
    let reject = |f: fn(&mut Battle)| {
        let mut x = b.clone();
        f(&mut x);
        assert!(x.simulate(&lib, None).is_err());
    };
    reject(|x| x.casts[0].scene = "../landing".into());
    reject(|x| x.casts[0].demo = Some("none".into()));
    reject(|x| x.casts[0].focus = Some([31, 37]));
    reject(|x| x.casts[0].static_tier = 0);
    reject(|x| x.distances = Some([9, 8, 10]));
    reject(|x| x.sustain = 101);
    reject(|x| x.casts[0].start = 4080);
    reject(|x| x.casts = vec![x.casts[0].clone(); 33]);
    let r = b.simulate(&lib, None)?;
    assert_eq!(r.summary["particle_commands"], 296);
    assert_eq!(r.summary["peak_sites"], 40);
    assert!(r.rows.len() > 36);
    assert_eq!(r.rows[36].commands, 0);
    assert!(r.rows[36].queue > 0);
    Ok(())
}

#[test]
fn protected_lanes_and_callback_parity() -> Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut b = Battle::parse(&std::fs::read(dir.join("field16.battle.json"))?)?;
    let roster = b.load(&dir)?;
    let before = Battle::parse(&std::fs::read(dir.join("field16_before.battle.json"))?)?
        .simulate(&roster, None)?;
    let after = b.simulate(&roster, None)?;
    assert_eq!(before.summary["missed_frames"], 38);
    assert_eq!(before.summary["particle_commands"], 868);
    assert_eq!(before.rows[0].missed, vec![13, 14, 15, 16]);
    assert_eq!(after.summary["callbacks"], before.summary["callbacks"]);
    assert_eq!(after.summary["particle_commands"], 864);
    assert_eq!(after.first_failure, None);
    assert_eq!(after.summary["missed_frames"], 0);
    for t in (0..=32).step_by(4) {
        assert_eq!(after.frame(&b, &roster, t)?.len(), 96);
    }
    b.commands = 95;
    assert_eq!(b.simulate(&roster, None)?.first_failure, Some((0, 16)));
    assert!(b.compile(&roster, "fxfield").is_err());
    b.distances = Some([4, 8, 12]);
    let r = b.simulate(&roster, Some([100., 0., 0.]))?;
    assert_eq!(r.rows[0].culled.len(), 16);
    assert!(r.first_failure.is_none() && r.rows[0].missed.is_empty());
    b.casts[0].min_points = 65;
    assert!(b.check().is_err());
    Ok(())
}

#[test]
fn reserve_the_next_contour_before_promoting_detail() -> Result<()> {
    let (mut b, lib) = load(true)?;
    b.commands = 32;
    b.requested = 12;
    b.sustain = 2;
    b.casts[0].min_points = 6;
    let mut second = b.casts[0].clone();
    second.start = 1;
    b.casts.push(second);
    let r = b.simulate(&lib, None)?;
    assert_eq!(r.rows[0].reserved, 10);
    assert_eq!(r.rows[0].commands, 6);
    assert_eq!(r.rows[1].commands, 6);
    assert!(r.first_failure.is_some()); // 12 each period, only 8 refilled
    b.sustain = 3;
    let r = b.simulate(&lib, None)?;
    assert!(r.first_failure.is_none());
    assert!(r.rows[0].reserved >= 3);
    b.compile(&lib, "fxbank")?;
    Ok(())
}
