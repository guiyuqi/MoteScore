//! Render the same study with independent artwork, a static binding, then a
//! moving binding. Check the particle commands as well as the simulated motion.
use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        contact::independent::{Action, Event, Track},
    },
    pack,
};
use serde_json::{Value, json};
use std::path::Path;

fn source(id: &str) -> Result<Value> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("examples/{id}.mcfx.json"));
    Ok(serde_json::from_slice(&std::fs::read(file)?)?)
}
fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
fn touches(track: &Track) -> Vec<usize> {
    track
        .events
        .iter()
        .filter(|r| r.event == Event::Contact)
        .map(|r| r.surface.unwrap())
        .collect()
}
fn check_tracks(a: &Effect, b: &Effect, same_visibility: bool) {
    let a = a.simulation_report().unwrap();
    let b = b.simulation_report().unwrap();
    assert_eq!(a.tests, b.tests);
    assert_eq!(a.tracks.len(), b.tracks.len());
    for (x, y) in a.tracks.iter().zip(&b.tracks) {
        assert_eq!(x.events, y.events);
        assert_eq!(x.samples.len(), y.samples.len());
        for (p, q) in x.samples.iter().zip(&y.samples) {
            assert_eq!(p.tick, q.tick);
            assert_eq!(p.position, q.position);
            assert_eq!(p.velocity, q.velocity);
            assert_eq!(p.force, q.force);
            assert_eq!(p.sleeping, q.sleeping);
            if same_visibility {
                assert_eq!(p.visible, q.visible);
            }
        }
    }
}

#[test]
fn binding_the_old_rails_preserves_every_baked_frame() -> Result<()> {
    let mut old = source("slip61")?;
    let a = source("slip_a")?;
    let b = source("slip_b")?;
    for key in ["id", "label"] {
        old[key] = a[key].clone();
    }
    assert_eq!(old, a);
    let fixed = parse(&b)?;
    check_tracks(&parse(&a)?, &fixed, true);
    let rails = fixed.surface_stats(0).unwrap();
    assert_eq!(
        (rails.emitted, rails.dropped, rails.protected),
        (1240, 0, 248)
    );

    // Corner priority can reorder commands. Keep repeated particles and
    // compare each exported function, including the tick dispatch table.
    let export = |doc: &Value| -> Result<Value> {
        let pack = pack::compile(&serde_json::to_vec(doc)?, "study")?;
        Ok(serde_json::to_value(pack)?["files"].take())
    };
    let a = export(&a)?;
    let b = export(&b)?;
    let tick = "data/study/function/tick.mcfunction";
    assert!(a[tick].is_string());
    assert_eq!(a[tick], b[tick]);
    let mut compared = 0;
    for (name, body) in a.as_object().unwrap() {
        if !name.contains("/function/frames/") {
            continue;
        }
        let mut left = body.as_str().unwrap().lines().collect::<Vec<_>>();
        let mut right = b[name].as_str().unwrap().lines().collect::<Vec<_>>();
        left.sort_unstable();
        right.sort_unstable();
        assert_eq!(left, right, "{name}");
        compared += 1;
    }
    assert!(compared > 0);
    Ok(())
}

#[test]
fn six_angle_keys_alone_retime_the_three_drops() -> Result<()> {
    let mut c = source("slip_c")?;
    let b = source("slip_b")?;
    let fx = parse(&c)?;
    let keys = c["contacts"]["surfaces"][0]["design"]
        .as_object_mut()
        .unwrap()
        .remove("keys")
        .unwrap();
    assert_eq!(keys.as_array().unwrap().len(), 6);
    for key in ["id", "label"] {
        c[key] = b[key].clone();
    }
    assert_eq!(c, b);
    let tracks = &fx.simulation_report().unwrap().tracks;
    assert_eq!(tracks.len(), 3);
    for (track, expected) in
        tracks
            .iter()
            .zip([[16, 53, 59, 75], [51, 91, 97, 113], [80, 111, 117, 136]])
    {
        let ticks = track
            .events
            .iter()
            .filter(|r| matches!(r.event, Event::Contact | Event::Edge | Event::Detach))
            .map(|r| r.tick)
            .collect::<Vec<_>>();
        assert_eq!(ticks, expected);
        let local = |tick| {
            let pos = track.at(tick).unwrap().position;
            fx.surface_pose(0, tick).unwrap().local(pos)
        };
        let hanging = local(expected[1]);
        for tick in expected[1] + 1..expected[2] {
            for (a, b) in hanging.into_iter().zip(local(tick)) {
                assert!(
                    (a - b).abs() < 1e-7,
                    "the rim lost drop {} at {tick}",
                    track.id
                );
            }
        }
    }
    Ok(())
}

#[test]
fn rim_speed_changes_where_the_first_drop_lands() -> Result<()> {
    let mut doc = source("yiqing")?;
    for (inherit, landing_tick, x) in [(1., 138, 2.502), (0., 133, 2.122)] {
        doc["contacts"]["surfaces"][0]["design"]["inherit"] = json!(inherit);
        let fx = parse(&doc)?;
        let water = &fx.simulation_report().unwrap().tracks[0];
        let leave = water
            .events
            .iter()
            .find(|r| r.event == Event::Detach)
            .unwrap();
        let land = water
            .events
            .iter()
            .find(|r| r.event == Event::Contact && r.surface == Some(1))
            .unwrap();
        assert_eq!(leave.tick, 120);
        assert!((leave.position[0] - 2.122).abs() < 0.001);
        assert_eq!(land.tick, landing_tick);
        assert!((land.position[0] - x).abs() < 0.001);
    }
    Ok(())
}

#[test]
fn two_tips_feed_the_pond_and_reduced_refresh_keeps_the_contacts() -> Result<()> {
    let mut doc = source("tingzhu")?;
    let fx = parse(&doc)?;
    let sim = fx.simulation_report().unwrap();
    let mut counts = [0; 4];
    for t in &sim.tracks {
        match (t.parent, touches(t).as_slice()) {
            (None, [1, 0, 3]) => counts[0] += 1, // feed, pivoting spout, rock
            (None, [1, 0, 2]) => counts[1] += 1, // clear the rock
            (None, [2]) => counts[2] += 1,       // fine rain in front
            (Some(parent), [2]) => {
                assert_eq!(touches(&sim.tracks[parent]), [1, 0, 3]);
                counts[3] += 1;
            }
            _ => panic!("unexpected route for particle {}", t.id),
        }
    }
    assert_eq!(counts, [5, 3, 14, 5]);
    let spout = fx.surface_stats(0).unwrap();
    assert!(spout.refresh > 80 && spout.dropped > 0 && spout.missed == 0);
    let sparse = parse(&source("yiqing")?)?;
    let drops = &sparse.simulation_report().unwrap().tracks;
    assert_eq!(drops.len(), 5);
    assert!(drops.iter().all(|t| touches(t) == [0, 1]));
    for tick in 0..240 {
        let at = |e: &Effect| e.surface_pose(0, tick).unwrap().point([2.23, 0., 0.]);
        assert_eq!(at(&fx), at(&sparse));
    }
    doc["contacts"]["surfaces"][0]["design"]["adaptive"] = json!(false);
    doc["contacts"]["surfaces"][0]["design"]["interval"] = json!(8);
    doc["contacts"]["simulation"]["visual_interval"] = json!(3);
    let light = parse(&doc)?;
    assert!(light.counts.total < fx.counts.total);
    check_tracks(&fx, &light, false);
    Ok(())
}

#[test]
fn practice_routes_include_rotating_reflections_and_two_distinct_slides() -> Result<()> {
    for (id, expected, count) in [
        ("edge62", &[0, 1][..], 3),
        ("spin62", &[0, 1], 12),
        ("flow62", &[0, 1, 2], 3),
    ] {
        let fx = parse(&source(id)?)?;
        let sim = fx.simulation_report().unwrap();
        assert_eq!(sim.tracks.len(), count);
        for t in &sim.tracks {
            assert_eq!(touches(t), expected);
            if id == "spin62" {
                let hit = t
                    .events
                    .iter()
                    .find(|r| r.action == Some(Action::Bounce))
                    .unwrap();
                assert!(t.at(hit.tick).unwrap().velocity[0] < 0.);
            } else {
                let releases = t.events.iter().filter(|r| r.event == Event::Detach).count();
                assert_eq!(releases, expected.len() - 1);
            }
        }
    }
    Ok(())
}

#[test]
fn eight_studies_keep_their_caps_and_all_key_points() -> Result<()> {
    for (id, duration, peak, limit) in [
        ("tingzhu", 240, 90, 14027),
        ("yiqing", 240, 25, 3219),
        ("slip_a", 184, 36, 2866),
        ("slip_b", 184, 36, 2866),
        ("slip_c", 184, 36, 2890),
        ("edge62", 184, 36, 2866),
        ("spin62", 184, 39, 3156),
        ("flow62", 184, 42, 3108),
    ] {
        let doc = source(id)?;
        let fx = parse(&doc)?;
        assert_eq!(doc["timeline"]["duration_ticks"], duration);
        assert!(
            fx.counts.peak <= peak && fx.counts.total <= limit,
            "{id} {:?}",
            fx.counts
        );
        let s = fx.simulation_report().unwrap();
        assert!(s.peak_live <= 96 && s.tests <= 80000);
        assert_eq!(
            (s.limited, s.key_dropped, s.clipped, s.over_budget),
            (0, 0, 0, 0),
            "{id}"
        );
        assert!(s.surfaces.iter().all(|m| m.missed == 0), "{id}");
    }
    Ok(())
}
