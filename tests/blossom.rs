//! Keep the incoming water, its split trajectories and the old edition intact.
//! A rendered clip may add marks, but it cannot cause another contact.
use anyhow::Result;
use mcfx::effect::{Effect, contact::independent::Tier};
use serde_json::{Value, json};
use std::path::Path;

fn source(id: &str) -> Result<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("examples/{id}.mcfx.json"));
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}
fn study(id: &str) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(&source(id)?)?)
}

#[test]
fn changing_the_schedule_is_the_only_edit_between_b_and_c() -> Result<()> {
    let mut base = source("slian")?;
    let a = source("lot_a")?;
    let mut b = source("lot_b")?;
    let c = source("lot_c")?;
    for key in ["id", "label"] {
        base[key] = a[key].clone();
        b[key] = c[key].clone();
    }
    assert_eq!(base, a);
    let smart = &mut b["contacts"]["simulation"]["emitters"][0]["events"][2]["clip"]["smart"];
    assert_eq!(*smart, false);
    *smart = json!(true);
    assert_eq!(b, c);
    for (id, ticks, missed, points) in [
        ("lot_b", &[5, 10, 15, 20][..], &[8, 12, 16][..], 94),
        ("lot_c", &[5, 8, 12, 16, 20], &[], 100),
    ] {
        let fx = study(id)?;
        let rep = fx.simulation_report().unwrap();
        assert_eq!(rep.instances.len(), 24);
        let mut starts = vec![];
        for (i, inst) in rep.instances.iter().enumerate() {
            if inst.binding != 2 {
                assert!(inst.layers.is_empty());
                continue;
            }
            starts.push(inst.start);
            assert_eq!(inst.emitted, points);
            assert_eq!(inst.layers.len(), 3);
            assert_eq!(inst.layers[1].ticks, ticks);
            assert_eq!(inst.layers[1].missed, missed);
            let white = fx.clip_samples(i, 1, inst.start + 12);
            if id == "lot_c" {
                assert_eq!(white.len(), 6);
                assert_eq!(white[0].1, [1., 1., 0.95]);
            } else {
                assert!(white.is_empty());
            }
        }
        assert_eq!(starts, [131, 135, 138, 158, 174, 199, 199, 207]);
    }
    let fixed = study("lot_b")?;
    let smart = study("lot_c")?;
    for (i, inst) in fixed
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .enumerate()
    {
        if inst.binding != 2 {
            continue;
        }
        for t in inst.start..=inst.end {
            for layer in [0, 2] {
                // Frames that reach capacity may sort candidates differently.
                let a = fixed.clip_samples(i, layer, t);
                let b = smart.clip_samples(i, layer, t);
                assert_eq!(a.len(), b.len());
                assert!(a.iter().all(|dot| b.contains(dot)));
            }
        }
    }
    Ok(())
}

#[test]
fn simultaneous_pond_clips_keep_separate_origins_and_ages() -> Result<()> {
    let fx = study("hua64")?;
    let rep = fx.simulation_report().unwrap();
    let mut pair = vec![];
    for (i, v) in rep
        .instances
        .iter()
        .enumerate()
        .filter(|(_, v)| v.binding == 2)
    {
        assert_eq!(v.emitted, 99);
        assert_eq!(v.layers.len(), 4);
        assert_eq!(v.layers[0].ticks, [0, 5]);
        assert_eq!(v.layers[1].ticks, [0, 5, 10, 15, 20]);
        assert_eq!(v.layers[2].ticks, [8, 12, 16, 20]);
        assert_eq!(v.layers[3].ticks, [10, 15, 20]);
        assert_eq!(fx.event_points(i, v.start).len(), 18);
        assert_eq!(fx.event_points(i, v.start + 12).len(), 6);
        assert!(fx.event_points(i, v.start + 13).is_empty());
        assert!(fx.event_points(i, v.start + 21).is_empty());
        if v.start == 199 {
            pair.push(i)
        }
    }
    assert_eq!(pair.len(), 2);
    assert_ne!(fx.event_points(pair[0], 211), fx.event_points(pair[1], 211));
    let late = rep
        .instances
        .iter()
        .position(|v| v.binding == 2 && v.start == 207)
        .unwrap();
    // At 207 the first pair have reached the inner petals but the third
    // ripple just began. No marks from another copy may pass the index mask.
    for i in pair {
        assert_eq!(fx.clip_samples(i, 2, 207).len(), 6);
        assert!(fx.clip_samples(i, 0, 207).is_empty());
    }
    assert_eq!(fx.clip_samples(late, 0, 207).len(), 8);
    assert!(fx.clip_samples(late, 2, 207).is_empty());
    Ok(())
}

#[test]
fn physical_tracks_caps_and_per_layer_positions_match_the_editor() -> Result<()> {
    // Each new mark releases a known number of requests. A freed slot may
    // display a trailing speck again, depending on the absolute event tick.
    // Caps are the measured peaks and totals in examples/BLOSSOM.md.
    for (id, base, saved, peak, ceiling) in [
        ("hua64", "slian", 8, 90, 13796),
        ("chu64", "yiban", 52, 22, 1615),
        ("lot_a", "slian", 0, 90, 13785),
        ("lot_b", "slian", 48, 90, 13744),
        ("lot_c", "slian", 0, 90, 13799),
        ("ripple6", "ring63", 464, 15, 728),
        ("star64", "mark63", 20, 39, 3071),
        ("petal64", "ring63", 428, 12, 764),
    ] {
        let fx = study(id)?;
        let old = study(base)?;
        let rep = fx.simulation_report().unwrap();
        let prev = old.simulation_report().unwrap();
        assert!(
            fx.counts.peak <= peak && fx.counts.total <= ceiling,
            "{id}: {:?}",
            fx.counts
        );
        assert_eq!(
            fx.counts.total + rep.trail_dropped + saved,
            old.counts.total + prev.trail_dropped,
            "{id}: {:?}",
            fx.counts
        );
        assert_eq!(rep.budget_dropped, rep.trail_dropped);
        assert_eq!(rep.tests, prev.tests);
        assert_eq!(rep.collisions, prev.collisions);
        assert_eq!(rep.tracks.len(), prev.tracks.len());
        for (a, b) in rep.tracks.iter().zip(&prev.tracks) {
            assert_eq!(a.events, b.events);
            assert_eq!(a.parent, b.parent);
            assert_eq!(a.seed, b.seed);
            assert_eq!(a.samples.len(), b.samples.len());
            for (p, q) in a.samples.iter().zip(&b.samples) {
                assert_eq!(
                    (p.tick, p.position, p.velocity, p.force, p.sleeping),
                    (q.tick, q.position, q.velocity, q.force, q.sleeping)
                );
            }
        }
        assert_eq!(
            (rep.limited, rep.key_dropped, rep.clipped, rep.over_budget),
            (if id == "star64" { 8 } else { 0 }, 0, 0, 0),
            "{id}"
        );
        assert!(rep.surfaces.iter().all(|s| s.missed == 0), "{id}");
        for (i, v) in rep.instances.iter().enumerate() {
            if id == "star64" && v.tier == Tier::Cooldown {
                continue;
            }
            assert_eq!(v.tier, Tier::Full, "{id}: {v:?}");
            if v.layers.is_empty() {
                continue;
            }
            let tr = &rep.tracks[v.track];
            let clip = fx
                .event_binding(tr.emitter, v.binding)
                .unwrap()
                .clip
                .as_ref()
                .unwrap();
            assert_eq!(clip.layers.len(), v.layers.len());
            for (j, stats) in v.layers.iter().enumerate() {
                assert_eq!(stats.requested, stats.emitted);
                if clip.smart {
                    assert!(stats.missed.is_empty(), "{id}: {stats:?}")
                }
                for &age in &stats.ticks {
                    let t = v.start + age;
                    let pose = fx.clip_pose(v.track, v.event, v.binding, j, t).unwrap();
                    let dots = fx.clip_samples(i, j, t);
                    let local = clip.layers[j].points(age);
                    assert_eq!(dots.len(), local.len());
                    for ((actual, _, _), point) in dots.into_iter().zip(local) {
                        let expected = pose.point(point);
                        for axis in 0..3 {
                            assert!(
                                (actual[axis] - expected[axis]).abs() < 1e-8,
                                "{id} {t} {actual:?} {expected:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
