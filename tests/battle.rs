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
