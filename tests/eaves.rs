//! Keep the three studies useful for learning. A change in visual budget
//! may thin the dots, but it must never change the physical demonstration.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    contact::independent::{Action, Event, Track},
};
use serde_json::{Value, json};

fn source(id: &str) -> Result<Value> {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("examples/{id}.mcfx.json"));
    Ok(serde_json::from_slice(&std::fs::read(p)?)?)
}
fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
fn touched(t: &Track, index: usize) -> bool {
    t.events
        .iter()
        .any(|e| e.event == Event::Contact && e.surface == Some(index))
}
#[test]
fn same_rain_different_contact_models() -> Result<()> {
    let mut original = source("rain60")?;
    let a = source("pond_a")?;
    for key in ["id", "label"] {
        original[key] = a[key].clone();
    }
    assert_eq!(a, original);
    assert!(parse(&a)?.simulation_report().is_none());
    let b = parse(&source("pond_b")?)?;
    let c = parse(&source("pond_c")?)?;
    let falling = b.simulation_report().unwrap();
    let windy = c.simulation_report().unwrap();
    assert_eq!(falling.tracks.len(), 18);
    assert_eq!(falling.collisions, 18);
    let births = |tracks: &[Track]| {
        tracks
            .iter()
            .filter(|t| t.parent.is_none())
            .map(|t| {
                (
                    t.birth,
                    t.seed,
                    t.samples[0].position,
                    t.samples[0].velocity,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(births(&falling.tracks), births(&windy.tracks));
    assert!(falling.tracks.iter().all(|t| touched(t, 0)));
    assert!(
        windy
            .tracks
            .iter()
            .filter(|t| t.parent.is_none())
            .all(|t| touched(t, 0) ^ touched(t, 1))
    );
    assert!(windy.tracks.iter().any(|t| {
        t.parent
            .is_some_and(|parent| touched(&windy.tracks[parent], 1))
            && touched(t, 0)
    }));
    assert!(windy.tracks.iter().all(|t| t.depth <= 1));
    Ok(())
}

#[test]
fn slide_pause_release_and_splash_only_once() -> Result<()> {
    for (id, hold, count) in [("slip61", 6, 3), ("yudi", 10, 5)] {
        let fx = parse(&source(id)?)?;
        let tracks = &fx.simulation_report().unwrap().tracks;
        assert_eq!(tracks.len(), count);
        for t in tracks {
            let steps = t
                .events
                .iter()
                .filter(|e| matches!(e.event, Event::Contact | Event::Edge | Event::Detach))
                .collect::<Vec<_>>();
            assert_eq!(steps.len(), 4, "{id} body {}", t.id);
            assert_eq!(steps[0].action, Some(Action::Slide));
            assert_eq!(steps[1].event, Event::Edge);
            assert_eq!(steps[2].event, Event::Detach);
            assert_eq!(steps[2].tick - steps[1].tick, hold);
            assert_eq!(steps[3].action, Some(Action::Vanish));
            assert_eq!(steps[3].surface, Some(1));
            assert!(steps[3].tick > steps[2].tick);
        }
    }
    Ok(())
}

#[test]
fn sparks_rebound_and_leaves_come_to_rest() -> Result<()> {
    let sparks = parse(&source("wall61")?)?;
    let s = sparks.simulation_report().unwrap();
    assert_eq!(s.tracks.len(), 12);
    for t in &s.tracks {
        let hit = t
            .events
            .iter()
            .find(|e| e.action == Some(Action::Bounce))
            .unwrap();
        assert_eq!(hit.surface, Some(0));
        assert!(t.samples[0].velocity[0] > 0.);
        assert!(t.at(hit.tick).unwrap().velocity[0] < 0.);
    }
    let leaves = parse(&source("leaf61")?)?;
    let r = leaves.simulation_report().unwrap();
    assert_eq!(r.tracks.len(), 9);
    for t in &r.tracks {
        let settle = t.events.iter().find(|e| e.event == Event::Sleep).unwrap();
        let rest = t.at(settle.tick).unwrap();
        assert!(
            t.samples
                .iter()
                .filter(|s| s.tick > settle.tick)
                .all(|s| s.sleeping && s.position == rest.position)
        );
    }
    Ok(())
}

#[test]
fn shutter_and_point_caps_leave_eaves_collisions_unchanged() -> Result<()> {
    let mut doc = source("yanyu")?;
    let full = parse(&doc)?;
    let s = full.simulation_report().unwrap();
    for index in [0, 1, 3] {
        assert!(
            s.tracks.iter().any(|t| touched(t, index)),
            "surface {index}"
        );
    }
    assert!(s.tracks.iter().any(|t| touched(t, 0) && touched(t, 1)));
    assert!(s.tracks.iter().any(|t| t.parent.is_some() && touched(t, 1)));
    doc["contacts"]["budget"] = json!(40);
    doc["contacts"]["simulation"]["visual_interval"] = json!(4);
    let light = parse(&doc)?;
    assert!(light.counts.total < full.counts.total);
    let t = light.simulation_report().unwrap();
    assert_eq!(s.tests, t.tests);
    assert_eq!(s.tracks.len(), t.tracks.len());
    for (a, b) in s.tracks.iter().zip(&t.tracks) {
        assert_eq!(a.events, b.events);
        assert_eq!(a.samples.len(), b.samples.len());
        for (p, q) in a.samples.iter().zip(&b.samples) {
            assert_eq!(p.position, q.position);
            assert_eq!(p.velocity, q.velocity);
        }
    }
    Ok(())
}

#[test]
fn study_works_stay_within_point_and_physics_caps() -> Result<()> {
    for (id, duration, peak, total) in [
        ("yanyu", 240, 90, 14080),
        ("yudi", 240, 25, 3289),
        ("pond_a", 184, 37, 3831),
        ("pond_b", 184, 37, 4000),
        ("pond_c", 184, 37, 4000),
        ("wall61", 184, 40, 3600),
        ("slip61", 184, 36, 3600),
        ("leaf61", 184, 42, 3600),
    ] {
        let doc = source(id)?;
        let fx = parse(&doc)?;
        assert_eq!(doc["timeline"]["duration_ticks"], duration);
        assert!(
            fx.counts.peak <= peak && fx.counts.total <= total,
            "{id} {:?}",
            fx.counts
        );
        if let Some(s) = fx.simulation_report() {
            assert!(s.tests <= 80000 && s.peak_live <= 96);
            assert_eq!(s.over_budget, 0, "{id}");
            assert_eq!(s.clipped, 0, "{id}");
            assert!(
                s.tracks
                    .iter()
                    .all(|t| t.events.iter().all(|e| e.event != Event::Limit))
            );
        }
    }
    Ok(())
}
