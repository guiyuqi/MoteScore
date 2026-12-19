use anyhow::Result;
use mcfx::{
    anchor::{Heading, Impact, Pose, Region},
    battle::Battle,
    practice::{HUNT_IDS, Recipe, hunt},
};
use std::{fs, path::Path};

#[test]
fn offline_and_studio_share_the_five_sources() -> Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/hunt");
    for (i, id) in HUNT_IDS.iter().enumerate() {
        let r = Recipe::parse(&fs::read(dir.join(format!("{id}.practice.json")))?)?;
        assert_eq!(r, Recipe::hunt(i));
        let (doc, lib) = r.battle(false)?;
        assert_eq!(
            doc,
            Battle::parse(&fs::read(dir.join(format!("{id}.battle.json")))?)?
        );
        let src = doc.load(&dir)?;
        assert_eq!(lib[*id].0, src[*id].0);
        assert_eq!(lib[*id].1[*id].digest, src[*id].1[*id].digest);
        doc.compile(&src, &format!("fx{id}"))?;
    }
    let (b, lib) = hunt()?;
    assert_eq!(b, Battle::parse(&fs::read(dir.join("hunt.battle.json"))?)?);
    let run = b.simulate(&lib, None)?;
    assert_eq!(
        run.rows[19]
            .anchors
            .iter()
            .filter(|s| s.sample.locked)
            .count(),
        0
    );
    assert_eq!(
        run.rows[20]
            .anchors
            .iter()
            .filter(|s| s.sample.locked)
            .count(),
        6
    );
    assert_eq!(
        run.rows[30]
            .anchors
            .iter()
            .filter_map(|s| s.hit)
            .collect::<Vec<_>>(),
        [false, true, true, true, false, true]
    );
    assert_eq!(run.summary["particle_commands"], 3049);
    assert_eq!(run.summary["missed_frames"], 0);
    Ok(())
}

#[test]
fn mc_yaw_forward_and_locked_position() {
    let b = Recipe::hunt(0).binding.unwrap();
    let before = b.sample(19);
    let lock = b.sample(20);
    let hit = b.sample(30);
    assert_ne!(before.frame.pos, lock.frame.pos);
    assert_eq!(lock.frame.pos, hit.frame.pos);
    assert_ne!(lock.target, hit.target);
    assert_eq!(lock.target, hit.frame.pos);
    let p = Pose {
        pos: [1., 2., 3.],
        yaw: 90.,
    }
    .world([1., 2., 3.]);
    assert!((p[0] + 2.).abs() < 1e-10 && p[1] == 4. && (p[2] - 4.).abs() < 1e-10);
}

#[test]
fn rotating_regions_share_their_footprint() {
    let pivot = Pose {
        pos: [-75., -2., 50.],
        yaw: 90.,
    };
    let mut hit = Impact {
        tick: 0,
        region: Region::Lane {
            length: 5.,
            width: 2.,
        },
        height: 1.5,
        on_hit: String::new(),
    };
    let inside = |h: &Impact, x, y, z| h.contains(pivot, pivot.world([x, y, z]), 1.);
    assert!(inside(&hit, 0., 1.5, 4.));
    assert!(!inside(&hit, 0., 1.6, 4.));
    assert!(!inside(&hit, 0., 0., -1.));
    assert!(!inside(&hit, 1.1, 0., 2.));
    assert!(hit.contains(pivot, pivot.world([1.1, 0., 2.]), 2.));
    hit.region = Region::Sector {
        angle: 90,
        radius: 4.,
    };
    assert!(inside(&hit, 1., 0., 2.));
    assert!(!inside(&hit, 2., 0., 1.));
    assert!(!inside(&hit, 0., 0., 5.));
    hit.region = Region::Sector {
        angle: 270,
        radius: 4.,
    };
    assert!(inside(&hit, 2., 0., -1.));
    assert!(!inside(&hit, 1., 0., -2.));
    hit.region = Region::Circle { radius: 3. };
    assert!(inside(&hit, 0., 0., -3.));
    assert!(!inside(&hit, 2.5, 0., 2.5));
}

#[test]
fn link_interpolates_endpoints_and_does_not_lock() -> Result<()> {
    let mut recipe = Recipe::hunt(3);
    let (b, lib) = recipe.battle(false)?;
    let run = b.simulate(&lib, None)?;
    for t in [0, 6, 28] {
        let sample = recipe.binding.as_ref().unwrap().sample(t);
        let pts = run.frame(&b, &lib, t)?;
        for mut endpoint in [sample.caster.pos, sample.target] {
            endpoint[1] += 1.;
            assert!(pts.iter().any(|p| {
                p.position
                    .iter()
                    .zip(endpoint)
                    .all(|(x, y)| (x - y).abs() < 1e-8)
            }));
        }
    }
    recipe.binding.as_mut().unwrap().lock = Some(0);
    assert!(recipe.check().is_err());
    Ok(())
}

#[test]
fn validation_blocks_invalid_route_and_command_injection() -> Result<()> {
    let mut r = Recipe::hunt(0);
    r.binding.as_mut().unwrap().heading = Heading::Target;
    assert!(r.check().is_err());
    let mut r = Recipe::hunt(1);
    r.on_hit = "bad:foo\nsay bad".into();
    assert!(r.check().is_err());
    r.on_hit = "fx:dispatch".into();
    let (b, lib) = r.battle(false)?;
    assert!(b.compile(&lib, "fx").is_err());
    r.binding.as_mut().unwrap().lock = Some(31);
    assert!(r.check().is_err());
    Ok(())
}

#[test]
fn culling_tracks_the_moving_or_frozen_pivot_not_the_spawn() -> Result<()> {
    let (mut b, lib) = Recipe::hunt(0).battle(false)?;
    b.distances = Some([1, 2, 3]);
    let r = b.simulate(&lib, Some([1., 0., 0.]))?;
    assert_eq!(r.rows[0].culled, vec![1]);
    assert!(r.rows[20].culled.is_empty());
    assert!(r.rows[30].culled.is_empty());
    assert_eq!(r.rows[30].anchors[0].hit, Some(false));
    Ok(())
}
