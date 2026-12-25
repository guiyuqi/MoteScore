use anyhow::Result;
use mcfx::{
    accord::Policy,
    anchor::Region,
    observer::Profile,
    skill::{
        Action, Warning, Zone,
        warning::{Animation, PROBES, Surface},
    },
    trial::{Output, Trial, bounds::IDS, events},
};
use std::{fs, path::Path};

#[test]
fn boundaries_are_invariant_under_style_and_scale() {
    let mut z = Zone::default();
    for region in [
        Region::Circle { radius: 3. },
        Region::Sector {
            radius: 4.,
            angle: 75,
        },
        Region::Lane {
            length: 4.,
            width: 1.,
        },
    ] {
        z.region = region;
        for animation in Animation::ALL {
            let w = Warning {
                animation,
                lead: 15,
                scale: 1.9,
                ..Default::default()
            };
            assert!(!w.due(13));
            for t in [0, 8, 15] {
                let dots = w.samples(&z, t);
                for j in 0..w.points {
                    let p = &dots[j as usize];
                    assert_eq!(p.emitter, "boundary");
                    let mut e = region.edge(j as f64 / w.points as f64);
                    e[1] += w.lift;
                    assert_eq!(p.position, e);
                }
            }
        }
    }
}
#[test]
fn linking_roundtrip_and_muting_do_not_change_hit_timing() -> Result<()> {
    let mut d = Trial::bounds(1, Policy::Fair);
    let baseline = d.resolve(None)?.battle.unwrap();
    d.slots[0].snapshot.as_mut().unwrap().tracks[0].enabled = false;
    let p = d.resolve(None)?;
    let run = p.score.simulate();
    assert_eq!(p.warning_checks(&run)[0].status, "预警隐藏");
    assert_eq!(p.battle.unwrap().trace, baseline.trace);
    assert!(run.playback.stats["warnings"].is_null());
    let sk = d.slots[0].snapshot.as_mut().unwrap();
    sk.remove_warning("edge")?;
    assert_eq!(sk.tracks[0].delay, 15);
    let key = sk.warn("edge", 10)?;
    assert_eq!(sk.tracks[sk.index(&key)].delay, 5);
    assert!(sk.warn("edge", 5).is_err());
    sk.tracks[1].delay = 1;
    assert!(sk.resolve(None).is_err());
    sk.tracks[1].delay = 0;
    let Action::Warning(w) = &mut sk.tracks[0].action else {
        panic!()
    };
    w.interval = 0;
    assert!(sk.resolve(None).is_err());
    Ok(())
}
#[test]
fn lock_turn_wall_and_reach() -> Result<()> {
    let p = Trial::bounds(1, Policy::Fair).resolve(None)?;
    let pos = |t| p.warning_shape(0, "edge", t).unwrap().pose.pos;
    assert_ne!(pos(8), pos(10));
    assert_eq!(pos(10), pos(15));
    let check = p.warning_checks(&p.score.simulate());
    assert_eq!((check[0].lock, check[0].check), (Some(10), Some(15)));
    let p = Trial::bounds(2, Policy::Fair).resolve(None)?;
    let yaw = |t| p.warning_shape(0, "edge", t).unwrap().pose.yaw;
    assert!((yaw(0) - 90.).abs() < 1e-5 && yaw(15).abs() < 1e-5);
    let mut d = Trial::bounds(3, Policy::Fair);
    let p = d.resolve(None)?;
    let r = p.score.simulate();
    let v = r.ticks[0].lanes[0].guides["guide1"];
    assert_eq!((v.masked, v.visible), (10, 22));
    assert_eq!(r.playback.stats["area_hits"], 1);
    assert!(p.spatial_checks().iter().any(|c| c.reason == "区域被遮挡"));
    assert!(r.playback.stats["warnings"]["projected"].as_u64().unwrap() > 0);
    d.field.as_mut().unwrap().space.obstacles.remove(0);
    let r = d.resolve(None)?.score.simulate();
    assert_eq!(r.playback.stats["area_hits"], 2);
    assert_eq!(r.playback.stats["warnings"]["masked"], 0);
    let mut d = Trial::bounds(0, Policy::Fair);
    let Action::Zone(z) = &mut d.slots[0].snapshot.as_mut().unwrap().tracks[1].action else {
        panic!()
    };
    z.region = Region::Circle { radius: 1. };
    let p = d.resolve(None)?;
    let v = p.warning_shape(0, "edge", 15).unwrap();
    assert!((v.points[0].0[2] - v.pose.pos[2] - 1.).abs() < 1e-5);
    assert_eq!(p.score.simulate().playback.stats["area_hits"], 0);
    Ok(())
}
#[test]
fn budget_never_consumes_gameplay() -> Result<()> {
    let mut d = Trial::bounds(4, Policy::Independent);
    let original = d.resolve(None)?.battle.unwrap();
    for slot in &mut d.slots {
        let sk = slot.snapshot.as_mut().unwrap();
        let j = sk.warning_for("edge").unwrap();
        let Action::Warning(w) = &mut sk.tracks[j].action else {
            panic!()
        };
        w.surface = Surface::Drape;
        w.points = 64;
    }
    let p = d.resolve(None)?;
    let r = p.score.simulate();
    assert_eq!(r.playback.stats["warnings"]["peak_probes"], PROBES);
    assert!(r.playback.stats["warnings"]["missed"].as_u64().unwrap() > 0);
    assert_eq!(p.battle.unwrap().trace, original.trace);
    d.policy = Policy::Fair;
    d.commands = 1;
    d.requests = 1;
    let p = d.resolve(None)?;
    let r = p.score.simulate();
    assert!(p.warning_checks(&r).iter().any(|c| c.status == "保底不足"));
    assert_eq!(p.battle.unwrap().trace, original.trace);
    Ok(())
}
#[test]
fn previous_tapes_still_verify() -> Result<()> {
    if let Some(root) = std::env::var_os("MCFX_BOUNDS_PREVIOUS") {
        for stem in mcfx::trial::evade::IDS {
            for suffix in ["r", "o", "f"] {
                let file = Path::new(&root).join(format!("{stem}{suffix}.replay.json"));
                Trial::replay(&fs::read(file)?)?;
            }
        }
    }
    Ok(())
}
#[test]
fn all_fifteen_demos_replay_and_preserve_their_events() -> Result<()> {
    for (i, id) in IDS.iter().enumerate() {
        let reference = Trial::bounds(i, Policy::Independent)
            .resolve(None)?
            .battle
            .unwrap();
        for (policy, suffix) in Policy::ALL.into_iter().zip(['r', 'o', 'f']) {
            let doc = Trial::parse(&fs::read(format!(
                "examples/bounds/{id}{suffix}.trial.json"
            ))?)?;
            assert_eq!(doc, Trial::bounds(i, policy));
            let p = doc.resolve(None)?;
            let b = p.battle.as_ref().unwrap();
            let r = p.score.simulate();
            let checks = p.warning_checks(&r);
            assert_eq!(checks.len(), if i == 4 { 8 } else { 1 });
            assert!(checks.iter().all(|c| c.status == "同步" && c.strike == 15));
            assert_eq!(b.trace, reference.trace);
            assert_eq!(b.events, reference.events);
            assert!(p.score.simulate().playback.stats["first_missing"].is_null());
            let next = Trial::replay(&p.recording()?)?;
            assert_eq!(next.field, doc.field);
        }
    }
    let a = Trial::bounds_reference(false).resolve(None)?;
    let b = Trial::bounds_reference(true).resolve(None)?;
    let (x, y) = (&a.score.lanes[0], &b.score.lanes[0]);
    assert_eq!(events(x), events(y));
    assert_eq!(x.run.codes(1), y.run.codes(1));
    Ok(())
}
#[test]
fn captured_decisions_and_packets() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_BOUNDS_STUDY") else {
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
        for k in names.into_iter().filter(|k| k.starts_with('b')) {
            let (name, out) = match k.as_str() {
                "bref1" => ("bref", Output::Solo),
                "bref2" => ("bref", Output::Score),
                _ => (k.as_str(), Output::Practice),
            };
            let doc = Trial::parse(&fs::read(format!("examples/bounds/{name}.trial.json"))?)?;
            let audit = a.compare_trial(&doc.resolve(None)?, out)?;
            assert_eq!(audit.runs, 2);
            assert_eq!(audit.differences, 0, "{k}: {:?}", audit.first);
            checked += 1;
        }
    }
    assert_eq!(checked, 19);
    Ok(())
}
