//! A droplet changes ink, hangs a mark on a moving support, trails a filament
//! and opens a floating flower. None of these visual changes may steer a drop.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    contact::independent::{Event, Tier, Track},
};
use serde_json::Value;
use std::path::Path;

fn source(id: &str) -> Result<Value> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("examples/{id}.mcfx.json"));
    Ok(serde_json::from_slice(&std::fs::read(file)?)?)
}
fn study(id: &str) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(&source(id)?)?)
}
fn same_drop(a: &Track, b: &Track) {
    assert_eq!(a.parent, b.parent);
    assert_eq!(a.events, b.events);
    assert_eq!(a.samples.len(), b.samples.len());
    for (p, q) in a.samples.iter().zip(&b.samples) {
        assert_eq!(p.tick, q.tick);
        assert_eq!(p.position, q.position);
        assert_eq!(p.velocity, q.velocity);
        assert_eq!(p.force, q.force);
        assert_eq!(p.sleeping, q.sleeping);
    }
}
fn same_physics(a: &Effect, b: &Effect) {
    let a = a.simulation_report().unwrap();
    let b = b.simulation_report().unwrap();
    assert_eq!(a.tests, b.tests);
    assert_eq!(a.tracks.len(), b.tracks.len());
    for (p, q) in a.tracks.iter().zip(&b.tracks) {
        same_drop(p, q)
    }
}

#[test]
fn five_drops_keep_their_paths_through_all_three_versions() -> Result<()> {
    let mut original = source("yiqing")?;
    let a = source("pour_a")?;
    for key in ["id", "label"] {
        original[key] = a[key].clone();
    }
    assert_eq!(original, a);
    let a = study("pour_a")?;
    let b = study("pour_b")?;
    let c = study("pour_c")?;
    same_physics(&a, &b);
    same_physics(&b, &c);
    let mut repainted = 0;
    for tick in 0..240 {
        let left = a.frame(tick)?;
        let right = b.frame(tick)?;
        assert_eq!(left.len(), right.len());
        for (x, y) in left.iter().zip(right) {
            assert_eq!(x.index, y.index);
            assert_eq!(x.position, y.position);
            if x.dust.kind != y.dust.kind {
                repainted += 1
            }
        }
    }
    assert!(repainted > 500);
    let r = c.simulation_report().unwrap();
    assert_eq!(r.tracks.len(), 5);
    for (track, ticks) in r.tracks.iter().zip([
        [117, 120, 138],
        [116, 119, 136],
        [108, 111, 123],
        [166, 169, 181],
        [181, 184, 196],
    ]) {
        let actual = track
            .events
            .iter()
            .filter_map(|e| match (e.event, e.surface) {
                (Event::Edge | Event::Detach, Some(0)) | (Event::Contact, Some(1)) => Some(e.tick),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(actual, ticks);
    }
    assert_eq!(r.instances.len(), 15);
    Ok(())
}

#[test]
fn rim_follows_the_spout_filament_follows_the_bead_and_lotus_stays_on_the_pond() -> Result<()> {
    let study = study("pour_c")?;
    let report = study.simulation_report().unwrap();
    for (slot, (start, end)) in [(117, 123), (120, 128), (139, 149)].into_iter().enumerate() {
        let (i, m) = report
            .instances
            .iter()
            .enumerate()
            .find(|(_, i)| i.track == 0 && i.binding == slot)
            .unwrap();
        assert_eq!(m.start, start);
        assert!(m.end >= end && m.emitted > 0);
        let pose = |t| study.event_pose(0, m.event, slot, t).unwrap().origin;
        let a = pose(start);
        let b = pose(end);
        let close = |a: [f64; 3], b: [f64; 3]| {
            for (x, y) in a.into_iter().zip(b) {
                assert!((x - y).abs() < 1e-7, "{x} vs {y}")
            }
        };
        match slot {
            0 => {
                assert!(a[1] < b[1]);
                close(
                    study.surface_pose(0, start).unwrap().local(a),
                    study.surface_pose(0, end).unwrap().local(b),
                );
            }
            1 => {
                assert!(a[1] > b[1]);
                close(b, report.tracks[0].at(end).unwrap().position);
            }
            _ => {
                close(a, b);
                assert!((b[1] - 0.93).abs() < 1e-7);
            }
        }
        let width = [3, 3, 10][slot];
        assert_eq!(study.event_points(i, start).len(), width);
        assert_eq!(study.event_points(i, end).len(), width);
    }
    Ok(())
}

#[test]
fn stone_splashes_and_one_petal_share_their_original_motion() -> Result<()> {
    let full = study("slian")?;
    same_physics(&study("tingzhu")?, &full);
    let r = full.simulation_report().unwrap();
    assert_eq!(r.tracks.len(), 27);
    assert_eq!(r.instances.len(), 24);
    let mut child = 0;
    for i in &r.instances {
        if r.tracks[i.track].parent.is_some() {
            assert_eq!(i.binding, 2);
            child += 1;
        }
    }
    assert_eq!(child, 5);
    let single = study("yiban")?;
    let r = single.simulation_report().unwrap();
    assert_eq!(
        (r.tracks.len(), r.instances.len(), r.instances[0].start),
        (1, 1, 138)
    );
    same_drop(
        &r.tracks[0],
        &study("yiqing")?.simulation_report().unwrap().tracks[0],
    );
    Ok(())
}

#[test]
fn practice_timings_follow_impacts_and_detachments() -> Result<()> {
    for (id, old, ticks) in [
        ("ring63", None, &[33, 70, 109, 149][..]),
        ("mark63", Some("spin62"), &[22, 56, 90, 127]),
        ("silk63", Some("edge62"), &[55, 95, 136]),
    ] {
        let fx = study(id)?;
        if let Some(old) = old {
            same_physics(&study(old)?, &fx)
        }
        let report = fx.simulation_report().unwrap();
        let starts = report
            .instances
            .iter()
            .filter(|i| i.emitted > 0)
            .map(|i| i.start)
            .collect::<Vec<_>>();
        assert_eq!(starts, ticks);
        if id == "mark63" {
            assert_eq!(
                report
                    .instances
                    .iter()
                    .filter(|i| i.tier == Tier::Cooldown)
                    .count(),
                8
            );
        }
    }
    Ok(())
}

#[test]
fn protected_samples_and_physics_caps_hold_for_all_eight_studies() -> Result<()> {
    for (id, duration, peak, limit) in [
        ("slian", 240, 90, 13998),
        ("yiban", 240, 25, 3055),
        ("pour_a", 240, 25, 3055),
        ("pour_b", 240, 25, 3055),
        ("pour_c", 240, 25, 3055),
        ("ring63", 184, 37, 2900),
        ("mark63", 184, 39, 3123),
        ("silk63", 184, 36, 2866),
    ] {
        let fx = study(id)?;
        assert_eq!(source(id)?["timeline"]["duration_ticks"], duration);
        assert!(
            fx.counts.peak <= peak && fx.counts.total <= limit,
            "{id} {:?}",
            fx.counts
        );
        let s = fx.simulation_report().unwrap();
        assert!(s.peak_live <= 96 && s.tests <= 80000);
        assert_eq!(
            (s.limited, s.key_dropped, s.clipped, s.over_budget),
            (if id == "mark63" { 8 } else { 0 }, 0, 0, 0),
            "{id}"
        );
        assert!(
            s.instances
                .iter()
                .all(|v| v.tier == Tier::Full || (id == "mark63" && v.tier == Tier::Cooldown)),
            "{id}"
        );
        assert!(s.surfaces.iter().all(|m| m.missed == 0), "{id}");
    }
    Ok(())
}

#[test]
fn distributing_the_same_grove_preserves_the_departing_filament() -> Result<()> {
    let base = source("tingzhu")?;
    let mut lotus = source("slian")?;
    let shadow = &base["emitters"][1]["source"]["settings"]["points"];
    let layers = lotus["emitters"].as_array().unwrap();
    let phases = [&layers[1], &layers[3], &layers[4]];
    for (layer, start) in phases.into_iter().zip([0, 3, 4]) {
        assert_eq!(layer["schedule"]["interval_ticks"], 5);
        assert_eq!(layer["schedule"]["start_tick"], start);
    }
    for (k, point) in shadow.as_array().unwrap().iter().enumerate() {
        assert_eq!(&phases[k % 3]["source"]["settings"]["points"][k / 3], point);
    }
    // Keep the same inks, bindings and physical budget. Scheduling the entire
    // grove together again makes the fourth track lose the filament at t112.
    lotus["emitters"] = base["emitters"].clone();
    lotus["contacts"]["simulation"]["emitters"][1] =
        base["contacts"]["simulation"]["emitters"][1].clone();
    let crowded = Effect::parse(&serde_json::to_vec(&lotus)?)?;
    let spaced = study("slian")?;
    same_physics(&crowded, &spaced);
    let strand = |fx: &Effect| {
        fx.simulation_report()
            .unwrap()
            .instances
            .iter()
            .find(|i| i.track == 4 && i.binding == 1 && i.start == 112)
            .copied()
            .unwrap()
    };
    assert_eq!(strand(&crowded).tier, Tier::Skipped);
    assert_eq!(strand(&spaced).tier, Tier::Full);
    Ok(())
}
