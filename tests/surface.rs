//! Physical reference cases for moving surfaces, independent of the gallery.
use anyhow::Result;
use mcfx::effect::{Effect, contact::independent::Event};
use serde_json::{Value, json};

fn case() -> Value {
    let mut doc: Value =
        serde_json::from_slice(include_bytes!("../examples/ring.mcfx.json")).unwrap();
    let layer = &mut doc["emitters"][0];
    layer["schedule"]["interval_ticks"] = json!(1);
    layer["source"] = json!({"type":"points","points":[{"position":[1,1,0]}]});
    doc["contacts"] = json!({
        "surfaces":[{"id":"platform","shape":"panel","material":"mud","half":[2,1,1],
            "design":{"source":"ring","replace":true,"keys":[{"tick":1,"angle":90},{"tick":2,"angle":180}]}}],
        "simulation":{"emitters":[{"source":"ring","center":[1,1,0],"velocity":[0,0,0],"gravity":0,"drag":0,"end":1,"life":4,"radius":0}]}
    });
    doc
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn design(d: &mut Value) -> &mut Value {
    &mut d["contacts"]["surfaces"][0]["design"]
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}
fn same(x: [f64; 3], y: [f64; 3]) {
    for (a, b) in x.into_iter().zip(y) {
        close(a, b)
    }
}

#[test]
fn spinning_panel_sweeps_stationary_particles_and_carries_their_feet() -> Result<()> {
    let mut doc = case();
    let e = parse(&doc)?;
    let r = e.simulation_report().unwrap();
    assert_eq!((r.collisions, r.sleeping), (1, 1));
    let t = &r.tracks[0];
    let h = t.events[1];
    let a = 2f64.sqrt();
    close(h.fraction, 0.5);
    same(h.normal, [-a / 2., a / 2., 0.]);
    same(h.position, [1., 1., 0.]);
    same(t.samples[1].position, [0., a, 0.]);
    same(t.samples[2].position, [-a, 0., 0.]);
    doc["contacts"]["simulation"]["max_tests"] = json!(12);
    assert!(parse(&doc).is_err());
    doc["contacts"]["simulation"]["max_tests"] = json!(1000);
    doc["contacts"]["surfaces"][0]["half"] = json!([1, 1, 1]);
    assert_eq!(parse(&doc)?.simulation_report().unwrap().collisions, 0);
    Ok(())
}

#[test]
fn old_probe_rules_share_the_moving_frame_and_transform_stick_points() -> Result<()> {
    let mut doc = case();
    doc["contacts"]["simulation"] = Value::Null;
    doc["contacts"]["rules"] = json!([{"source":"ring","surface":"platform","response":"stick"}]);
    *design(&mut doc) = json!({"source":"ring","mode":"hidden","keys":[{"tick":1,"angle":90},{"tick":2,"angle":180}]});
    let e = parse(&doc)?;
    let h = &e.contact_report().unwrap().hits[0];
    close(h.fraction, 0.5);
    same(h.position, [1., 1., 0.]);
    same(
        h.velocity,
        [
            std::f64::consts::FRAC_PI_2,
            -std::f64::consts::FRAC_PI_2,
            0.,
        ],
    );
    same(e.frame(2)?[0].position, [-2f64.sqrt(), 0., 0.]);
    doc["contacts"]["rules"][0]["response"] = json!("pass");
    design(&mut doc)["keys"] = json!([{"tick":1,"angle":90},{"tick":2,"angle":0}]);
    for (on, tick, f) in [
        ("enter", 1, 0.5),
        ("cross", 1, 0.5),
        ("exit", 2, 0.5),
        ("stay", 1, 1.),
    ] {
        doc["contacts"]["rules"][0]["on"] = json!(on);
        let e = parse(&doc)?;
        let h = &e.contact_report().unwrap().hits[0];
        assert_eq!(h.tick, tick);
        close(h.fraction, f);
    }
    Ok(())
}

#[test]
fn contour_points_lie_on_the_physical_surface_at_every_pose() -> Result<()> {
    let mut d = case();
    d["contacts"]["simulation"] = Value::Null;
    *design(&mut d) = json!({"source":"ring","mode":"fill","replace":true,"glow":12,
        "interval":1,"divisions":5,"angle":-14,"axis":[1,-2,3],"pivot":[-1,0,0],
        "keys":[{"tick":4,"angle":99,"scale":2,"offset":[3,2,1]}]});
    for kind in ["plane", "panel", "curve", "box", "sphere", "cylinder"] {
        d["contacts"]["surfaces"][0]["shape"] = json!(kind);
        let e = parse(&d)?;
        assert!(e.simulation_report().is_none());
        for tick in 0..=4 {
            let (s, center) = e.contact_surface(0, tick).unwrap();
            let pose = e.surface_pose(0, tick).unwrap();
            same(center, pose.center);
            let emitted = e.frame(tick)?;
            let points = s.outline(pose, tick);
            assert_eq!(emitted.len(), points.len());
            assert!(!points.is_empty());
            for (p, q) in points.iter().zip(emitted) {
                same(p.position, q.position);
                close(s.distance(pose.local(p.position)).0, 0.);
            }
            if tick == 4 {
                same(pose.point([-1., 0., 0.]), [2., 2., 1.]);
                close(pose.scale, 2.);
            }
        }
    }
    Ok(())
}

#[test]
fn adaptive_refresh_and_corner_priority_are_visual_only() -> Result<()> {
    let mut d = case();
    let a = parse(&d)?;
    let events = &a.simulation_report().unwrap().tracks[0].events;
    d["contacts"]["budget"] = json!(5);
    design(&mut d)["interval"] = json!(10);
    design(&mut d)["mode"] = json!("fill");
    let b = parse(&d)?;
    let stats = b.surface_stats(0).unwrap();
    assert_eq!((stats.refresh, stats.missed, stats.protected), (6, 0, 24));
    assert!(stats.dropped > 0);
    assert_eq!(&b.simulation_report().unwrap().tracks[0].events, events);
    design(&mut d)["adaptive"] = json!(false);
    d["contacts"]["budget"] = json!(1);
    let c = parse(&d)?;
    assert_eq!(c.surface_stats(0).unwrap().refresh, 3);
    assert!(c.surface_stats(0).unwrap().missed > 0);
    assert_eq!(&c.simulation_report().unwrap().tracks[0].events, events);
    Ok(())
}

#[test]
fn expanding_sphere_meets_a_particle_with_finite_radius() -> Result<()> {
    let mut d = case();
    d["contacts"]["surfaces"][0]["shape"] = json!("sphere");
    design(&mut d)["keys"] = json!([{"tick":1,"scale":2}]);
    let particle = &mut d["contacts"]["simulation"]["emitters"][0];
    particle["center"] = json!([1.75, 0, 0]);
    particle["radius"] = json!(0.25);
    let e = parse(&d)?;
    let tr = &e.simulation_report().unwrap().tracks[0];
    let h = tr.events[1];
    assert_eq!(h.event, Event::Contact);
    close(h.fraction, 0.5);
    same(h.position, [1.5, 0., 0.]);
    same(tr.samples[1].position, [2.25, 0., 0.]);
    Ok(())
}

#[test]
fn inherited_speed_changes_the_rebound_not_the_contact() -> Result<()> {
    let mut d = case();
    design(&mut d)["keys"] = json!([{"tick":1,"offset":[0,2,0]}]);
    d["contacts"]["simulation"]["emitters"][0]["overrides"] = json!([
        {"surface":"platform","action":"bounce","restitution":1,"style":"none"}]);
    for inherit in [0., 0.5, 1.] {
        design(&mut d)["inherit"] = json!(inherit);
        let e = parse(&d)?;
        let tr = &e.simulation_report().unwrap().tracks[0];
        close(tr.events[1].fraction, 0.5);
        close(tr.samples[1].velocity[1], 2. + inherit * 2.);
    }
    Ok(())
}

#[test]
fn invalid_controls_fail_before_sampling() {
    for (key, value) in [
        ("axis", json!([0, 0, 0])),
        ("angle", json!(36001)),
        ("source", json!("missing")),
        ("keys", json!([{"tick":1},{"tick":1}])),
        ("keys", json!([{"tick":40}])),
        ("keys", json!([{"tick":1,"angle":181}])),
        ("keys", json!([{"tick":0,"scale":0}])),
        ("unknown", json!(false)),
        ("color", json!([-1, 0, 1])),
        ("inherit", json!(1.1)),
        ("divisions", json!(129)),
    ] {
        let mut d = case();
        design(&mut d)[key] = value;
        assert!(parse(&d).is_err(), "accepted {key}");
    }
}
