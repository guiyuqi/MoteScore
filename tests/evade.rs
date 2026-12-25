use anyhow::Result;
use mcfx::{
    accord::Policy,
    observer::{Profile, Terrain},
    skill::Signal,
    trial::{
        Output, Trial,
        evade::IDS,
        events,
        field::{Actor, Outcome},
        space::*,
    },
};
use std::{fs, path::Path};

#[test]
fn keyframes_short_arc_holds_and_limits() -> Result<()> {
    let mut a = Actor::new("motion", 1, [0.; 3]);
    a.yaw = 170;
    a.put(Key {
        tick: 10,
        pos: [10., 1., -10.],
        yaw: -170.,
        ease: Ease::Linear,
    });
    a.put(Key {
        tick: 20,
        pos: [5., 0., 0.],
        yaw: 0.,
        ease: Ease::Hold,
    });
    assert_eq!(a.sample(5).pos, [5., 0.5, -5.]);
    assert_eq!(a.sample(5).yaw.abs(), 180.);
    assert_eq!(a.sample(10).pos, a.sample(19).pos);
    assert_eq!(a.sample(20).pos, a.sample(100).pos);
    a.put(Key {
        tick: 10,
        pos: [6., 0., 0.],
        yaw: 0.,
        ease: Ease::In,
    });
    assert_eq!(a.keys.len(), 2);
    assert_eq!(a.sample(5).pos[0], 1.5);
    let mut doc = Trial::evade(2, Policy::Fair);
    let f = doc.field.as_mut().unwrap();
    f.actors[0] = a;
    f.actors[0].keys.swap(0, 1);
    assert!(doc.validate().is_err());
    Ok(())
}
#[test]
fn half_open_walls_and_observer_masks() -> Result<()> {
    let mut o = Obstacle {
        min: [-1, -3, 0],
        max: [1, 2, 1],
        solid: true,
        profile: Default::default(),
    };
    assert!(o.contains([-1., 1., 0.]));
    assert!(!o.contains([1., 1., 0.]));
    let terrain = |count, boxes| {
        serde_json::to_vec(&serde_json::json!({"format":"mcfx-terrain","minecraft_version":"1.21.8","region":{},"world":"minecraft:overworld","count":count,"boxes":boxes})).unwrap()
    };
    let mask = Terrain::parse(&terrain(10, vec![o]))?;
    assert!(Terrain::parse(&terrain(20, vec![o, o])).is_err());
    assert!(Terrain::parse(&terrain(9, vec![o])).is_err());
    let field = Space {
        obstacles: mask.boxes,
        ..Default::default()
    };
    assert_eq!(field.ground([0., 6., 0.5]), [0., 2., 0.5]);
    assert!(field.ray([0., 0., -4.], [0., 0., 2.]).is_some());
    assert!(field.ray([0., 2., -4.], [0., 2., 2.]).is_none());
    o.translate([80, -180, 500]);
    assert!(o.valid());
    Ok(())
}
#[test]
fn sight_projectile_cover_and_ground_are_independent() -> Result<()> {
    let mut d = Trial::evade(3, Policy::Fair);
    let base = d.resolve(None)?;
    let c = &base.spatial_checks()[0];
    assert_eq!((c.reason, c.tick, c.obstacle), ("撞墙", 15, Some(0)));
    let rule = |d: &mut Trial, sight, pass| {
        let slot = &d.slots[0].id;
        let r = d
            .field
            .as_mut()
            .unwrap()
            .rules
            .entry(slot.clone())
            .or_default();
        r.sight = sight;
        r.pass = pass;
    };
    rule(&mut d, true, false);
    let rejected = d.resolve(None)?;
    assert_eq!(
        rejected.battle.as_ref().unwrap().receipts[0].result,
        Outcome::Target
    );
    assert_eq!(rejected.spatial_checks()[0].reason, "视线受阻");
    rule(&mut d, false, true);
    assert!(
        d.resolve(None)?.score.lanes[0]
            .run
            .events
            .iter()
            .any(|e| e.signal == Signal::Hit)
    );
    let mut hunt = Trial::evade(4, Policy::Fair);
    assert_eq!(
        hunt.resolve(None)?
            .spatial_checks()
            .iter()
            .filter(|v| v.obstacle.is_some())
            .count(),
        1
    );
    for r in hunt.field.as_mut().unwrap().rules.values_mut() {
        r.cover = false
    }
    assert_eq!(
        hunt.resolve(None)?.score.simulate().playback.stats["area_hits"],
        8
    );
    Ok(())
}
#[test]
fn delayed_release_and_note_lock() -> Result<()> {
    let mut d = Trial::evade(2, Policy::Fair);
    let p = d.resolve(None)?;
    let checks = p.spatial_checks();
    assert_eq!(checks[0].from, [0., 0., -1.1]);
    assert_eq!(checks[0].reason, "命中");
    let b = d
        .field
        .as_mut()
        .unwrap()
        .space
        .bindings
        .get_mut("shcut")
        .unwrap();
    b.get_mut("wake").unwrap().lock = Some(7);
    let opt = b.get_mut("edge").unwrap();
    opt.source = Source::Target;
    opt.turn = Turn::World;
    opt.offset = [1., 0., 0.];
    let locked = d.resolve(None)?;
    assert_eq!(locked.spatial_checks()[0].from, [1., 0., -3.5]);
    let pos = |p: &mcfx::trial::Plan| {
        p.score.lanes[0]
            .run
            .events
            .iter()
            .find(|e| e.track == "wake" && e.signal == Signal::End)
            .unwrap()
            .pos
    };
    assert_ne!(pos(&p), pos(&locked));
    assert_eq!(pos(&locked), [0., 0., -6.]);
    Ok(())
}
#[test]
fn all_fifteen_demos_replay_and_preserve_their_events() -> Result<()> {
    for (i, id) in IDS.iter().enumerate() {
        let reference = Trial::evade(i, Policy::Independent)
            .resolve(None)?
            .battle
            .unwrap();
        for (policy, suffix) in Policy::ALL.into_iter().zip(['r', 'o', 'f']) {
            let doc = Trial::parse(&fs::read(format!(
                "examples/evade/{id}{suffix}.trial.json"
            ))?)?;
            assert_eq!(doc, Trial::evade(i, policy));
            let p = doc.resolve(None)?;
            let b = p.battle.as_ref().unwrap();
            assert_eq!(b.trace, reference.trace);
            assert_eq!(b.events, reference.events);
            assert!(p.score.simulate().playback.stats["first_missing"].is_null());
            let next = Trial::replay(&p.recording()?)?;
            assert_eq!(next.field, doc.field);
        }
    }
    let a = Trial::evade_reference(false).resolve(None)?;
    let b = Trial::evade_reference(true).resolve(None)?;
    let (x, y) = (&a.score.lanes[0], &b.score.lanes[0]);
    assert_eq!(events(x), events(y));
    assert_eq!(x.run.codes(1), y.run.codes(1));
    Ok(())
}
#[test]
fn captured_decisions_and_packets() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_EVADE_STUDY") else {
        return Ok(());
    };
    let folder = Path::new(&folder);
    let mut checked = 0;
    for n in 0..10 {
        let mut a = Profile::open(&folder.join(format!("p{n}/profile.zip")))?;
        let names = a
            .report
            .plan
            .packs
            .iter()
            .map(|p| p.id.clone())
            .collect::<Vec<_>>();
        for k in names.into_iter().filter(|k| k.starts_with('e')) {
            let (name, out) = match k.as_str() {
                "eref1" => ("eref", Output::Solo),
                "eref2" => ("eref", Output::Score),
                _ => (k.as_str(), Output::Practice),
            };
            let doc = Trial::parse(&fs::read(format!("examples/evade/{name}.trial.json"))?)?;
            let audit = a.compare_trial(&doc.resolve(None)?, out)?;
            assert_eq!(audit.runs, 2);
            assert_eq!(audit.differences, 0, "{k}: {:?}", audit.first);
            checked += 1;
        }
    }
    assert_eq!(checked, 19);
    Ok(())
}

#[test]
fn follow_parent_flight_retains_the_terminal_contact() -> Result<()> {
    let mut d = Trial::evade(3, Policy::Fair);
    let skill = d.slots[0].snapshot.as_mut().unwrap();
    let mut stamp = skill
        .tracks
        .iter()
        .find(|k| k.id == "focus")
        .unwrap()
        .clone();
    stamp.id = "halo".into();
    stamp.after = Some("arrow".into());
    stamp.delay = 1;
    skill.tracks.push(stamp);
    d.field
        .as_mut()
        .unwrap()
        .space
        .bindings
        .get_mut("iceblade")
        .unwrap()
        .insert(
            "halo".into(),
            Bind {
                source: Source::Projectile,
                ..Default::default()
            },
        );
    let p = d.resolve(None)?;
    let events = &p.score.lanes[0].run.events;
    let start = events
        .iter()
        .find(|e| e.track == "halo" && e.signal == Signal::Start)
        .unwrap();
    let end = events
        .iter()
        .find(|e| e.track == "halo" && e.signal == Signal::End)
        .unwrap();
    let block = events.iter().find(|e| e.signal == Signal::Block).unwrap();
    assert_ne!(start.pos, end.pos);
    assert_eq!(end.pos, block.pos);
    p.compile("follow", Output::Game)?;
    Ok(())
}
#[test]
fn local_observer_import() -> Result<()> {
    let Ok(root) = std::env::var("MCFX_EVADE_OBSERVER") else {
        return Ok(());
    };
    let d = Terrain::capture(&root, [30, -57, 0, 6, 4, 4])?;
    assert_eq!((d.count, d.boxes.len()), (240, 2));
    let mut doc = Trial::evade(0, Policy::Fair);
    doc.field.as_mut().unwrap().space.obstacles = d.boxes;
    let p = doc.resolve(None)?;
    assert_eq!(Trial::replay(&p.recording()?)?.field, doc.field);
    p.compile("readmap", Output::Practice)?;
    Ok(())
}

#[test]
fn legacy_recording_still_requires_the_full_digest() -> Result<()> {
    let plan = Trial::clash(2, Policy::Fair).resolve(None)?;
    let mut old: serde_json::Value = serde_json::from_slice(&plan.recording()?)?;
    old["engine"] = "0.31.0".into();
    Trial::replay(&serde_json::to_vec(&old)?)?;
    old["digest"] = "bad".into();
    assert!(Trial::replay(&serde_json::to_vec(&old)?).is_err());
    Ok(())
}
