//! The motion lesson changes how existing impact lamps travel, never whether
//! or when the source drops collide. Keep the 0.66 reference independent.
use anyhow::Result;
use mcfx::effect::{Effect, contact::independent::Encounter};
use serde_json::Value;
use std::fs;

fn source(id: &str) -> Result<Value> {
    let mut v: Value = serde_json::from_slice(&fs::read(format!("examples/{id}.mcfx.json"))?)?;
    let dict = v.as_object_mut().unwrap();
    dict.remove("id");
    dict.remove("label");
    Ok(v)
}
fn study(id: &str) -> Result<Effect> {
    Effect::parse(&fs::read(format!("examples/{id}.mcfx.json"))?)
}
fn busiest(rows: &[Encounter], start: u32, end: u32) -> Encounter {
    *rows
        .iter()
        .filter(|e| (start..=end).contains(&e.tick))
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .unwrap()
}

#[test]
fn remake_retains_every_pin_and_only_changes_avoidance_in_c() -> Result<()> {
    let mut a = source("deng_a")?;
    assert_eq!(source("deng66")?, a);
    let mut b = source("deng_b")?;
    let c = source("deng_c")?;
    let group = "/contacts/simulation/emitters/0/events/2/score/groups/0";
    let avoid = format!("{group}/guide/avoid");
    assert_eq!(b.pointer(&avoid).unwrap(), "off");
    *b.pointer_mut(&avoid).unwrap() = "auto".into();
    assert_eq!(b, c);
    b.pointer_mut(group)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("guide");
    assert_eq!(b, a);
    let old = study("deng66")?;
    let after = study("deng_c")?;
    let keys = a.pointer_mut(group).unwrap()["keys"].as_array().unwrap();
    let r = after.guidance_report(0, 2, 0).unwrap();
    for key in keys {
        let tick = key["tick"].as_u64().unwrap() as u32 + r.start;
        assert_eq!(
            old.spatial_frame(0, 2, 0, tick).unwrap().centers,
            after.spatial_frame(0, 2, 0, tick).unwrap().centers
        );
    }
    let rb = study("deng_b")?.guidance_report(0, 2, 0).unwrap();
    assert_eq!(r.before, rb.after);
    assert!(r.tracks.iter().any(|t| t.original != t.planned));
    assert!(r.tracks.iter().any(|t| t.planned != t.centers));
    let from = busiest(&r.before, 211, 220);
    let to = busiest(&r.after, 211, 220);
    println!("late crossing {from:?} -> {to:?}");
    assert!(to.distance > from.distance);
    Ok(())
}

#[test]
fn eight_streams_share_particle_limits_hits_and_physical_trajectories() -> Result<()> {
    let old = study("deng66")?;
    let reference = old.simulation_report().unwrap();
    let gallery: Value = serde_json::from_slice(&fs::read("examples/stream67.motion.json")?)?;
    assert_eq!(gallery.as_object().unwrap().len(), 8);
    for name in [
        "flow67", "pass67", "deng_a", "deng_b", "deng_c", "line67", "queue67", "meet67",
    ] {
        let dual = matches!(name, "pass67" | "meet67");
        let e = study(name)?;
        let rep = e.simulation_report().unwrap();
        assert_eq!((rep.orphans, rep.tracks.len(), rep.collisions), (0, 27, 43));
        assert_eq!(rep.tests, reference.tests);
        for (got, orig) in rep.tracks.iter().zip(&reference.tracks) {
            assert_eq!(got.events, orig.events);
            assert_eq!(got.samples.len(), orig.samples.len());
            for (x, y) in got.samples.iter().zip(&orig.samples) {
                assert_eq!(
                    (x.tick, x.position, x.velocity, x.sleeping),
                    (y.tick, y.position, y.velocity, y.sleeping)
                );
            }
        }
        for v in rep.instances.iter().filter(|v| v.binding == 2) {
            assert!(v.layers.iter().all(|l| l.missed.is_empty()));
            assert_eq!(v.clipped, 0);
        }
        let profile = e.load_profile().unwrap();
        let peak = profile.iter().map(|v| v.commands).max().unwrap();
        let total = profile.iter().map(|v| v.commands).sum::<u64>();
        let r = e.guidance_report(0, 2, 0).unwrap();
        assert_eq!(r.tracks.len(), if dual { 2 } else { 5 });
        assert!(!r.limited);
        // The gallery can otherwise show an old solution after a solver change
        // even if the source file and its hash are identical.
        let panel = &gallery[name];
        let bytes = fs::read(format!("examples/{name}.mcfx.json"))?;
        assert_eq!(panel["sha256"], mcfx::pack::hash(&bytes));
        assert_eq!(panel["members"], r.tracks.len());
        assert_eq!(panel["start"], r.start);
        assert_eq!(panel["clearance"], r.clearance);
        let rows = panel["ticks"].as_array().unwrap();
        assert_eq!(rows.len(), r.before.len());
        assert_eq!(rows.len(), r.after.len());
        for ((before, after), row) in r.before.iter().zip(&r.after).zip(rows) {
            assert_eq!(before.tick, after.tick);
            assert_eq!(row[0], before.tick);
            assert_eq!(row[1], (before.distance * 1000.).round() as u64);
            assert_eq!(row[2], (after.distance * 1000.).round() as u64);
            assert_eq!(row[3], before.locked);
            assert_eq!(row[4], after.locked);
        }
        let (start, end) = if dual { (209, 227) } else { (190, 228) };
        let a = busiest(&r.before, start, end);
        let b = busiest(&r.after, start, end);
        let count = |rows: &[Encounter]| {
            rows.iter()
                .filter(|e| (start..=end).contains(&e.tick) && e.distance < r.clearance)
                .count()
        };
        println!(
            "{name} peak {peak} total {total} t{} {:.4} -> t{} {:.4} risk {} -> {} origin {:?}",
            a.tick,
            a.distance,
            b.tick,
            b.distance,
            count(&r.before),
            count(&r.after),
            r.origin
        );
        if std::env::var_os("MCFX_GUIDE_DETAILS").is_some() {
            for t in &r.tracks {
                for at in (start..=end).step_by(4) {
                    let point = t.centers[(at - t.start) as usize];
                    print!("{at}: {:.1} {:.1} {:.1} | ", point[0], point[1], point[2]);
                }
                println!();
            }
        }
        assert!(peak <= if dual { 80 } else { 90 });
        assert!(total <= if dual { 8975 } else { 11376 });
        if matches!(name, "flow67" | "pass67" | "meet67" | "deng_c") {
            assert!(r.after.iter().all(|e| e.distance >= r.clearance), "{name}");
        }
        if dual {
            assert!(b.distance > a.distance + 0.3);
        }
    }
    Ok(())
}
