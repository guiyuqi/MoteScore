use anyhow::Result;
use mcfx::{
    accord::Policy,
    flight::{
        Event, Flight, Target, Trail,
        ccd::{self, Detection, Hurt, Q},
    },
    trial::{
        Trial, events,
        slip::IDS,
        space::{Obstacle, Profile},
    },
};
use std::{fs, path::Path};

#[test]
fn start_tangent_parallel_reverse_and_blink() {
    let a = [0., 1., 0.];
    let b = [0., 1., 1.];
    let test = |x, y, shape, mode| ccd::entry(a, b, x, y, shape, 0.25, mode);
    let point = Hurt::Point;
    let edge = [0.25, 1., 0.5];
    assert!(
        test(edge, edge, point, Detection::Sweep)
            .unwrap()
            .abs_diff(Q / 2)
            < 20
    );
    assert_eq!(test(a, b, point, Detection::Sweep), Some(0));
    assert_eq!(
        test([1., 1., 0.], [1., 1., 1.], point, Detection::Sweep),
        None
    );
    assert_eq!(test(b, a, point, Detection::Sweep), Some(192));
    let (l, r) = ([-3., 1., 0.5], [3., 1., 0.5]);
    assert!(test(l, r, point, Detection::Sweep).is_some());
    for mode in [Detection::Snapshot, Detection::Endpoint] {
        assert_eq!(test(l, r, point, mode), None);
    }
    let p = [0.5, 1., 0.5];
    assert_eq!(test(p, p, point, Detection::Sweep), None);
    assert!(test(p, p, Hurt::Sphere { radius: 0.3 }, Detection::Sweep).is_some());
    assert_eq!(
        test(
            p,
            p,
            Hurt::Box {
                width: 0.5,
                height: 0.5
            },
            Detection::Sweep
        ),
        None
    );
    assert_eq!(
        test(
            p,
            p,
            Hurt::Box {
                width: 0.5,
                height: 2.
            },
            Detection::Sweep
        ),
        Some(0)
    );
}

#[test]
fn real_observer_import_keeps_stair_facing_and_slab_half() -> Result<()> {
    let actual =
        mcfx::observer::Terrain::parse(include_bytes!("../examples/slip/gate.terrain.json"))?;
    assert_eq!(actual.boxes.len(), 4);
    let space = mcfx::trial::space::Space {
        obstacles: actual.boxes,
        ..Default::default()
    };
    for (x, y, z, hit) in [
        (-1.5, 0.4, 0.5, true),
        (-1.5, 0.6, 0.5, false),
        (-0.5, 0.6, 0.5, true),
        (-0.5, 0.4, 0.5, false),
        (0.2, 0.7, 0.5, false),
        (0.8, 0.7, 0.5, true),
        (1.5, 0.2, 0.2, true),
        (1.5, 0.2, 0.8, false),
        (1.5, 0.8, 0.8, true),
    ] {
        assert_eq!(space.solid([x, y, z]).is_some(), hit);
    }
    Ok(())
}
#[test]
fn terrain_parts_are_half_open() {
    let mut b = Obstacle {
        min: [-1, 0, -1],
        max: [0, 1, 0],
        solid: true,
        profile: Profile::Lower,
    };
    assert!(b.contains([-0.2, 0.49, -0.1]));
    assert!(!b.contains([-0.2, 0.5, -0.1]));
    b.profile = Profile::Upper;
    assert!(b.contains([-0.2, 0.5, -0.1]));
    for (profile, p) in [
        (Profile::North, [-0.5, 0.75, -0.75]),
        (Profile::South, [-0.5, 0.75, -0.25]),
        (Profile::East, [-0.25, 0.75, -0.5]),
        (Profile::West, [-0.75, 0.75, -0.5]),
    ] {
        b.profile = profile;
        assert!(b.contains(p));
        assert!(!b.contains([-1. - p[0], p[1], -1. - p[2]]));
    }
}
#[test]
fn first_contact_occlusion_and_order_are_visual_invariants() -> Result<()> {
    let mut d = Flight::preset(5);
    let s = &mut d.shots[0];
    s.radius = 0.25;
    s.wall = Some(6.);
    s.max_hits = 3;
    s.targets = [8., 5., 2.]
        .map(|z| Target {
            from: [0., 1., z],
            to: [0., 1., z],
            travel: 1,
        })
        .into();
    let mut first = None;
    for j in 0..25 {
        d.budget = if j % 2 == 0 { 1 } else { 512 };
        d.shots[0].trail = [Trail::World, Trail::Local, Trail::Off][j % 3];
        d.shots[0].spacing = 0.12 + j as f64 * 0.11;
        let result = d.simulate()?;
        let frame = &result.rows[0];
        assert_eq!(
            frame
                .contacts
                .iter()
                .map(|c| (c.event, c.victim))
                .collect::<Vec<_>>(),
            [
                (Event::Launch, None),
                (Event::Hit, Some(3)),
                (Event::Hit, Some(2)),
                (Event::Block, None)
            ]
        );
        let sig = serde_json::to_value((&frame.contacts, &frame.sweeps))?;
        assert_eq!(first.get_or_insert_with(|| sig.clone()), &sig);
    }
    Ok(())
}
#[test]
fn slip_five_cases_three_policies_and_visual_regression() -> Result<()> {
    for (i, id) in IDS.iter().enumerate() {
        let mut first = None;
        for (policy, suffix) in Policy::ALL.into_iter().zip(["r", "o", "f"]) {
            let d = Trial::parse(&fs::read(format!("examples/slip/{id}{suffix}.trial.json"))?)?;
            assert_eq!(d, Trial::slip(i, policy));
            let p = d.resolve(None)?;
            let r = p.score.simulate();
            let hits = r
                .playback
                .rows
                .iter()
                .flat_map(|row| &row.sweeps)
                .flat_map(|s| &s.pairs)
                .filter(|v| v.result == "hit")
                .collect::<Vec<_>>();
            assert_eq!(hits.len(), if i == 4 { 7 } else { 1 });
            if i == 2 {
                assert_eq!(hits[0].actor, Some(2));
            }
            if i == 3 || i == 4 {
                assert_eq!(
                    r.playback
                        .rows
                        .iter()
                        .flat_map(|row| &row.sweeps)
                        .filter(|s| s.wall == Some(s.stop))
                        .count(),
                    1
                );
            }
            let trace = &p.battle.as_ref().unwrap().trace;
            assert_eq!(first.get_or_insert_with(|| trace.clone()), trace);
            assert_eq!(Trial::replay(&p.recording()?)?.field, d.field);
            if policy == Policy::Fair {
                let report = p.visual_check()?;
                assert_eq!(report["variants"].as_array().unwrap().len(), 10);
                assert_eq!(report["differences"], 0);
                assert!(report["variants"][0]["shots"].as_u64().unwrap() > 0);
            }
        }
    }
    Ok(())
}
#[test]
fn physics_threshold_warns_without_moving_contacts() -> Result<()> {
    let mut d = Trial::slip(4, Policy::Fair);
    let orig = d.resolve(None)?;
    d.field.as_mut().unwrap().space.physics_budget = 1;
    let p = d.resolve(None)?;
    let r = p.score.simulate();
    let b = p.physics(&r);
    assert!(!b.exceeded.is_empty() && b.peak > 1);
    assert_eq!(p.battle.unwrap().trace, orig.battle.unwrap().trace);
    Ok(())
}
#[test]
fn four_environment_reference_includes_damage() -> Result<()> {
    let a = Trial::slip_reference(false).resolve(None)?;
    let b = Trial::slip_reference(true).resolve(None)?;
    let (x, y) = (&a.score.lanes[0], &b.score.lanes[0]);
    assert_eq!(events(x).len(), 18);
    assert_eq!(x.run.codes(1).len(), 2);
    assert_eq!(events(x), events(y));
    assert_eq!(x.run.codes(1), y.run.codes(1));
    assert_eq!(a.score.simulate().playback.stats["hits"], 1);
    Ok(())
}
#[test]
fn previous_recordings() -> Result<()> {
    if let Some(root) = std::env::var_os("MCFX_SLIP_PREVIOUS") {
        for stem in mcfx::trial::bounds::IDS {
            for suffix in ["r", "o", "f"] {
                Trial::replay(&fs::read(
                    Path::new(&root).join(format!("{stem}{suffix}.replay.json")),
                )?)?;
            }
        }
    }
    Ok(())
}
#[test]
fn captured_decisions_and_packets() -> Result<()> {
    use mcfx::{observer::Profile, trial::Output};
    let Some(folder) = std::env::var_os("MCFX_SLIP_STUDY") else {
        return Ok(());
    };
    let folder = Path::new(&folder);
    let mut checked = 0;
    for n in 0..11 {
        let mut a = Profile::open(&folder.join(format!("p{n}/profile.zip")))?;
        let names = a
            .report
            .plan
            .packs
            .iter()
            .map(|p| p.id.clone())
            .collect::<Vec<_>>();
        for k in names.into_iter().filter(|k| k.starts_with('s')) {
            let (name, out) = match k.as_str() {
                "sref1" => ("sref", Output::Solo),
                "sref2" => ("sref", Output::Score),
                _ => (k.as_str(), Output::Practice),
            };
            let doc = Trial::parse(&fs::read(format!("examples/slip/{name}.trial.json"))?)?;
            let audit = a.compare_trial(&doc.resolve(None)?, out)?;
            assert_eq!(audit.runs, 2);
            assert_eq!(audit.differences, 0, "{k}: {:?}", audit.first);
            checked += 1;
        }
    }
    assert_eq!(checked, 20);
    Ok(())
}
