//! Every work uses the same physics. Check what the editor changes, including
//! ticks where two flowers and the falling water compete for a single slot.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::{Value, json};
use std::fs;

fn source(id: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(format!(
        "examples/{id}.mcfx.json"
    ))?)?)
}
fn study(id: &str) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(&source(id)?)?)
}
#[test]
fn the_original_is_preserved_and_c_changes_only_joint_sampling() -> Result<()> {
    let mut original = source("hua64")?;
    let a = source("hua_a")?;
    let mut b = source("hua_b")?;
    let c = source("hua_c")?;
    for name in ["id", "label"] {
        original[name] = a[name].clone();
        b[name] = c[name].clone();
    }
    assert_eq!(a, original);
    let smart = &mut b["contacts"]["simulation"]["emitters"][0]["events"][2]["score"]["smart"];
    assert_ne!(*smart, true);
    *smart = json!(true);
    assert_eq!(b, c);
    Ok(())
}

#[test]
fn compare_all_water_contacts_and_each_tick_of_final_output() -> Result<()> {
    let old = study("hua64")?;
    let base = old.simulation_report().unwrap();
    let samples = |fx: &Effect| {
        fx.load_profile()
            .unwrap()
            .iter()
            .map(|x| (x.commands, x.requested))
            .collect::<Vec<_>>()
    };
    // name, event peak, event total, missed keys, whole work total.
    for (name, cap, events, lost, total) in [
        ("hua_a", 44, 792, 0, 13796),
        ("hua_b", 38, 696, 1, 13687),
        ("hua_c", 24, 632, 0, 13636),
        ("bin65", 32, 775, 0, 13771),
        ("duo65", 18, 90, 0, 8219),
        ("late65", 49, 784, 0, 13769),
        ("pair65", 44, 776, 0, 13780),
        ("space65", 14, 542, 13, 13561),
    ] {
        let fx = study(name)?;
        let rep = fx.simulation_report().unwrap();
        assert_eq!(rep.orphans, 0);
        assert_eq!(rep.tests, base.tests);
        assert_eq!((rep.collisions, rep.tracks.len()), (43, 27));
        for (a, b) in rep.tracks.iter().zip(&base.tracks) {
            assert_eq!(a.events, b.events);
            assert_eq!((a.seed, a.parent), (b.seed, b.parent));
            assert_eq!(a.samples.len(), b.samples.len());
            for (p, q) in a.samples.iter().zip(&b.samples) {
                assert_eq!(
                    (p.tick, p.position, p.velocity, p.force, p.sleeping),
                    (q.tick, q.position, q.velocity, q.force, q.sleeping)
                );
            }
        }
        let mut totals = [0; 240];
        let mut hits = vec![];
        let mut missed = 0;
        let mut saved = 0;
        let mut shared = 0;
        for (i, v) in rep
            .instances
            .iter()
            .enumerate()
            .filter(|(_, v)| v.binding == 2)
        {
            let tick = rep.tracks[v.track].events[v.event].tick;
            hits.push(tick);
            assert!(v.start >= tick);
            let mut n = 0;
            for (t, sum) in totals.iter_mut().enumerate() {
                let points = fx.event_points(i, t as u32).len();
                assert_eq!(
                    points,
                    v.layers
                        .iter()
                        .enumerate()
                        .map(|(j, _)| fx.clip_samples(i, j, t as u32).len())
                        .sum::<usize>()
                );
                *sum += points;
                n += points;
            }
            assert_eq!(v.emitted, n);
            missed += v.layers.iter().map(|l| l.missed.len()).sum::<usize>();
            for (j, l) in v.layers.iter().enumerate() {
                if !l.missed.is_empty() {
                    println!(
                        "{name} #{} layer {j} missed {:?}",
                        rep.tracks[v.track].id, l.missed
                    );
                }
            }
            saved += v.saved;
            shared += v.shared;
        }
        hits.sort_unstable();
        assert_eq!(hits, [131, 135, 138, 158, 174, 199, 199, 207], "{name}");
        let high = *totals.iter().max().unwrap();
        let count = totals.iter().sum::<usize>();
        println!(
            "{name} {} {} event={count} peak={high} t199={} shared={shared} saved={saved} missed={missed} trails={}",
            fx.counts.peak, fx.counts.total, totals[199], rep.trail_dropped
        );
        assert_eq!(
            (high, count, missed, fx.counts.total),
            (cap, events, lost, total),
            "{name}"
        );
        assert!(fx.counts.peak <= 90 && fx.counts.total <= 13796, "{name}");
        if name == "hua_a" {
            assert_eq!(samples(&fx), samples(&old));
        }
        let load = samples(&fx);
        assert_eq!(load.len(), 240);
        for (t, &(n, _)) in load.iter().enumerate() {
            assert_eq!(fx.frame(t as u32)?.len(), n as usize);
        }
    }
    Ok(())
}
#[test]
fn a_single_stagger_and_a_shared_ring_leave_the_other_drops_alone() -> Result<()> {
    let a = study("late65")?;
    let (i, d) = a
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .enumerate()
        .find(|(_, v)| v.signed_delay() != 0)
        .unwrap();
    assert_eq!((d.start, d.signed_delay()), (143, 8));
    assert!(a.event_points(i, 135).is_empty());
    assert!(!a.event_points(i, 143).is_empty());
    for name in ["bin65", "duo65", "pair65", "hua_b", "hua_c"] {
        let a = study(name)?;
        let r = a.simulation_report().unwrap();
        let mut x = vec![];
        let mut rings = 0;
        for (i, v) in r
            .instances
            .iter()
            .enumerate()
            .filter(|(_, v)| v.binding == 2 && v.start == 199)
        {
            let p = a.event_pose(v.track, v.event, 2, 209).unwrap();
            x.push(p.center[0] - p.origin[0]);
            rings += usize::from(!a.clip_samples(i, 0, 199).is_empty());
        }
        x.sort_by(f64::total_cmp);
        assert_eq!(rings, 1);
        assert_eq!(x.len(), 2);
        assert!((x[0] + 1.16).abs() < 1e-6 && (x[1] - 1.16).abs() < 1e-6);
    }
    Ok(())
}
