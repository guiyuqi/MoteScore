use anyhow::Result;
use mcfx::{
    battle::Battle,
    practice::{IDS, Recipe, training},
};
use std::{fs, path::Path};
#[test]
fn starters_are_editable_and_reproducible() -> Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/practice");
    for (i, id) in IDS.iter().enumerate() {
        let r = Recipe::parse(&fs::read(dir.join(format!("{id}.practice.json")))?)?;
        assert_eq!(r, Recipe::preset(i));
        let (b, lib) = r.battle(false)?;
        assert_eq!(
            b,
            Battle::parse(&fs::read(dir.join(format!("{id}.battle.json")))?)?
        );
        let saved = b.load(&dir)?;
        assert_eq!(lib[*id].1[*id].digest, saved[*id].1[*id].digest);
        assert_eq!(lib[*id].0, saved[*id].0);
        let run = b.simulate(&lib, None)?;
        assert_eq!(run.summary["missed_frames"], 0);
        assert_eq!(
            run.summary["particle_commands"],
            [296, 328, 328, 144, 102, 63, 96][i]
        );
        b.compile(&lib, "fxwork")?;
    }
    let (b, lib) = training()?;
    assert_eq!(
        b,
        Battle::parse(&fs::read(dir.join("training.battle.json"))?)?
    );
    let r = b.simulate(&lib, None)?;
    assert_eq!(r.summary["peak_instances"], 7);
    assert_eq!(r.summary["missed_frames"], 0);
    assert!(r.first_failure.is_none());
    Ok(())
}

#[test]
fn authoring_and_stress_are_independent() -> Result<()> {
    let mut r = Recipe::preset(0);
    r.copies = 16;
    let (b, l) = r.battle(true)?;
    assert_eq!(b.simulate(&l, None)?.summary["missed_frames"], 38);
    r.minimum = 6;
    let (b, l) = r.battle(true)?;
    assert_eq!(b.simulate(&l, None)?.summary["missed_frames"], 0);
    assert_eq!(b.simulate(&l, None)?.summary["peak_sites"], 96);
    r.radius = 4.;
    r.span = 40;
    r.delay = 7;
    let (b, l) = r.battle(false)?;
    assert_eq!(b.casts.len(), 1);
    let run = b.simulate(&l, None)?;
    assert_eq!(run.rows[7].callbacks, ["1 · warn"]);
    assert_eq!(run.rows[47].callbacks, ["1 · hit"]);
    assert_eq!(run.rows[47].commands, 40);
    for t in [7, 47] {
        for p in run.frame(&b, &l, t)? {
            assert!((p.position[0].hypot(p.position[2]) - 4.).abs() < 0.001);
        }
    }
    r.copies = 3;
    assert!(r.battle(true).is_err());
    r.copies = 8;
    r.kind = 17;
    assert!(r.battle(true).is_err());
    Ok(())
}
