//! Analytic sweeps, moving frames, independent lifetimes and safety caps.
//! None of these tests derives its expected result from an exported pack.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    contact::independent::{Action, Event},
};
use serde_json::{Value, json};

fn probe() -> Value {
    let mut d: Value =
        serde_json::from_slice(include_bytes!("../examples/ring.mcfx.json")).unwrap();
    let layer = &mut d["emitters"][0];
    layer["schedule"]["interval_ticks"] = json!(1);
    layer["source"] = json!({"type":"points","points":[{"position":[0,0,0]}]});
    d["contacts"] = json!({"surfaces":[{"id":"floor","material":"water"}],"simulation":{
        "emitters":[{"source":"ring","center":[0,1,0],"velocity":[0,-2,0],"gravity":0,"drag":0,"end":1,"life":5,"radius":0}]
    }});
    d
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn emitter(d: &mut Value) -> &mut Value {
    &mut d["contacts"]["simulation"]["emitters"][0]
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

fn corridor() -> Value {
    let mut d = probe();
    d["contacts"]["surfaces"] = json!([
        {"id":"left","normal":[1,0,0],"center":[-1,0,0]},
        {"id":"right","normal":[-1,0,0],"center":[1,0,0]}
    ]);
    emitter(&mut d)["velocity"] = json!([5, 0, 0]);
    emitter(&mut d)["life"] = json!(2);
    emitter(&mut d)["overrides"] = json!([
        {"surface":"right","action":"bounce","restitution":1,"style":"none"},
        {"surface":"left","action":"bounce","restitution":1,"style":"none"}
    ]);
    d
}
#[test]
fn high_speed_impacts_consume_only_elapsed_fraction() -> Result<()> {
    let mut d = corridor();
    for _ in 0..2 {
        let e = parse(&d)?;
        let r = e.simulation_report().unwrap();
        assert_eq!(r.collisions, 3);
        let tr = &r.tracks[0];
        for (j, (u, x)) in [(0.2, 1.), (0.6, -1.), (1., 1.)].into_iter().enumerate() {
            let h = tr.events[j + 1];
            assert_eq!(
                (h.tick, h.event, h.action),
                (1, Event::Contact, Some(Action::Bounce))
            );
            close(h.fraction, u);
            close(h.position[0], x);
            close(h.normal[0], -x);
        }
        close(tr.samples[1].velocity[0], -5.);
        d["contacts"]["surfaces"].as_array_mut().unwrap().reverse();
    }
    d["contacts"]["simulation"]["max_impacts"] = json!(2);
    let e = parse(&d)?;
    let r = e.simulation_report().unwrap();
    assert_eq!((r.collisions, r.limited), (2, 1));
    assert!(r.tracks[0].events.iter().any(|h| h.event == Event::Limit));
    Ok(())
}
#[test]
fn swept_radius_hits_thin_bodies_and_ignores_farther_surfaces() -> Result<()> {
    for shape in ["sphere", "box", "cylinder"] {
        let mut d = probe();
        d["contacts"]["surfaces"] = json!([
            {"id":"far","center":[0,-3,0]},
            {"id":"thin","material":"mud","shape":shape,"radius":0.01,"half":[0.01,0.01,0.01]}
        ]);
        emitter(&mut d)["velocity"] = json!([0, -10, 0]);
        emitter(&mut d)["radius"] = json!(0.09);
        let e = parse(&d)?;
        let r = e.simulation_report().unwrap();
        assert_eq!((r.collisions, r.sleeping), (1, 1));
        let h = r.tracks[0].events[1];
        assert_eq!(h.surface, Some(1));
        close(h.fraction, 0.09);
        close(h.position[1], 0.01);
        close(r.tracks[0].samples[4].position[1], 0.1);
    }
    Ok(())
}
#[test]
fn moving_support_hits_stationary_particle_and_carries_it() -> Result<()> {
    let mut d = probe();
    d["contacts"]["surfaces"] = json!([{"id":"moving","bind":"ring","material":"mud"}]);
    d["emitters"][0]["transform"]["translation"] = json!({"keyframes":[
        {"tick":0,"value":[0,0,0],"easing":"linear"},{"tick":3,"value":[3,6,0],"easing":"step"}]});
    emitter(&mut d)["velocity"] = json!([0, 0, 0]);
    let e = parse(&d)?;
    let r = e.simulation_report().unwrap();
    let t = &r.tracks[0];
    let hit = t.events[1];
    close(hit.fraction, 0.5);
    close(hit.position[1], 1.);
    close(hit.velocity[1], -2.);
    close(t.samples[3].position[0], 2.5);
    close(t.samples[3].position[1], 6.);
    assert!(t.samples[3].sleeping);
    assert_eq!(r.tests, 1);
    Ok(())
}
#[test]
fn birth_seed_generation_and_frame_quotas_do_not_change_physics() -> Result<()> {
    let mut d = probe();
    emitter(&mut d)["count"] = json!(4);
    emitter(&mut d)["spread"] = json!([0.4, 0, 0.4]);
    emitter(&mut d)["overrides"] =
        json!([{"surface":"floor","action":"vanish","children":3,"style":"ripple"}]);
    d["contacts"]["simulation"]["max_live"] = json!(6);
    let e = parse(&d)?;
    let r = e.simulation_report().unwrap();
    assert_eq!((r.peak_live, r.tracks.len(), r.limited), (6, 10, 6));
    assert!(
        r.tracks[4..]
            .iter()
            .all(|t| t.depth == 1 && t.birth == 1 && t.life == 2 && t.parent.is_some())
    );
    assert_ne!(
        r.tracks[0].samples[0].velocity,
        r.tracks[1].samples[0].velocity
    );
    d["contacts"]["budget"] = json!(2);
    d["contacts"]["simulation"]["visual_interval"] = json!(4);
    let reduced = parse(&d)?;
    let lite = reduced.simulation_report().unwrap();
    assert!(reduced.counts.peak <= 2 && lite.dropped > r.dropped);
    assert_eq!((r.tests, r.collisions), (lite.tests, lite.collisions));
    for (t, u) in r.tracks.iter().zip(&lite.tracks) {
        assert_eq!(t.events, u.events);
        assert_eq!(t.samples.len(), u.samples.len());
        for (s, q) in t.samples.iter().zip(&u.samples) {
            assert_eq!(
                (s.position, s.velocity, s.force),
                (q.position, q.velocity, q.force)
            );
        }
    }
    d["contacts"]["simulation"]["max_depth"] = json!(0);
    let e = parse(&d)?;
    let r = e.simulation_report().unwrap();
    assert_eq!((r.tracks.len(), r.limited), (4, 12));
    Ok(())
}
#[test]
fn material_defaults_and_pair_override_are_independent() -> Result<()> {
    for (kind, material, action) in [
        ("rain", "water", Action::Vanish),
        ("feather", "water", Action::Float),
        ("spark", "metal", Action::Bounce),
        ("spark", "leaf", Action::Pass),
        ("light", "shield", Action::Bounce),
        ("rain", "ice", Action::Slide),
    ] {
        let mut d = probe();
        d["contacts"]["surfaces"][0]["material"] = json!(material);
        emitter(&mut d)["kind"] = json!(kind);
        let e = parse(&d)?;
        let r = e.simulation_report().unwrap();
        assert_eq!(r.collisions, 1);
        assert_eq!(r.tracks[0].events[1].action, Some(action));
    }
    let mut d = probe();
    emitter(&mut d)["overrides"] =
        json!([{"surface":"floor","action":"tint","style":"none","friction":0,"color":[1,0,0]}]);
    let e = parse(&d)?;
    assert!(e.frame(2)?.iter().any(|s| s.dust.color == [1., 0., 0.]));
    close(
        e.simulation_report().unwrap().tracks[0].samples[2].position[1],
        -3.,
    );
    Ok(())
}
#[test]
fn point_array_and_inherited_translation_use_world_space() -> Result<()> {
    let mut d = probe();
    d["emitters"][0]["transform"]["translation"] = json!({"keyframes":[
        {"tick":0,"value":[0,0,0],"easing":"linear"},{"tick":1,"value":[3,0,0],"easing":"step"}]});
    d["emitters"][0]["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":3},
        "distance":{"const":2},"phase_deg":{"const":0},"turns":{"const":0}}}]);
    let a = emitter(&mut d);
    a["start"] = json!(1);
    a["end"] = json!(2);
    a["inherit"] = json!(0.5);
    for (origin, count) in [
        ("array", 3),
        ("all", 1),
        ("point", 1),
        ("layer", 1),
        ("world", 1),
    ] {
        emitter(&mut d)["origin"] = json!(origin);
        let e = parse(&d)?;
        let r = e.simulation_report().unwrap();
        assert_eq!(r.tracks.len(), count);
        let s = r.tracks[0].samples[0];
        assert_eq!(s.position, e.simulation_origin(0, 1).unwrap());
        close(s.velocity[0], if origin == "world" { 0. } else { 1.5 });
        if count > 1 {
            assert_ne!(s.position, r.tracks[1].samples[0].position)
        }
    }
    Ok(())
}
#[test]
fn stream_handoff_replaces_history_and_preserves_launch_vector() -> Result<()> {
    let mut d = probe();
    d["emitters"][0]["emission"] = json!({
        "enabled":true,"draw_source":true,"mode":"trail","timing":"follow",
        "delay":0,"interval":1,"period":1,"width":1,"direction":"axis",
        "axis":[1,0,0],"region":"point","extent":[0,0,0],"rate":{"const":1},
        "speed":{"const":0.25},"cone_deg":{"const":0},"variation":0,"seed":1,"reroll":false,
        "trail_ticks":3,"gravity":0,"drag":1,"spin_deg":0
    });
    let a = emitter(&mut d);
    a["origin"] = json!("stream");
    a["velocity"] = json!([0, 0, 0]);
    a["physics"] = json!({"stages":[{"op":"accelerate","axis":[0,1,0],"curve":[0.1,0.1,0.1]}]});
    let e = parse(&d)?;
    let r = e.simulation_report().unwrap();
    assert_eq!(r.tracks.len(), 1);
    let t = &r.tracks[0];
    close(t.samples[0].velocity[0], 0.25);
    close(t.samples[1].velocity[1], 0.1);
    assert_eq!(e.frame(0)?.len(), 2);
    assert_eq!(e.frame(8)?.len(), 1);
    let duplicate = emitter(&mut d).clone();
    d["contacts"]["simulation"]["emitters"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert!(parse(&d).is_err());
    Ok(())
}
#[test]
fn invalid_budget_or_reference_fails_instead_of_skipping_collisions() {
    let mut d = corridor();
    d["contacts"]["simulation"]["max_tests"] = json!(1);
    assert!(parse(&d).err().unwrap().to_string().contains("物理检测"));
    for (key, bad) in [
        ("interval", json!(0)),
        ("mass", json!(0)),
        ("source", json!("disabled")),
        ("overrides", json!([{"surface":"gone"}])),
        ("origin", json!("stream")),
        ("drag", json!(1.2)),
    ] {
        let mut d = probe();
        emitter(&mut d)[key] = bad;
        assert!(parse(&d).is_err(), "{key}");
    }
}
#[test]
fn sliding_follows_curvature_and_moving_normal() -> Result<()> {
    for shape in ["sphere", "curve"] {
        let mut d = probe();
        d["contacts"]["surfaces"] =
            json!([{"id":"round","shape":shape,"material":"ice","radius":2}]);
        let a = emitter(&mut d);
        a["center"] = json!([0, 3, 0]);
        a["velocity"] = json!([0.25, -4, 0]);
        a["radius"] = json!(0.1);
        let e = parse(&d)?;
        let t = &e.simulation_report().unwrap().tracks[0];
        assert_eq!(t.events[1].action, Some(Action::Slide));
        for sample in &t.samples[1..] {
            let [x, y, _] = sample.position;
            let [u, v, _] = sample.velocity;
            if shape == "sphere" {
                close(x * x + y * y, 2.1 * 2.1);
                close(x * u + y * v, 0.);
            } else {
                close(y + x * x / 2., 0.1);
                close(x * u + v, 0.);
            }
        }
    }
    Ok(())
}
#[test]
fn substep_and_draw_limits_have_separate_diagnostics() -> Result<()> {
    let mut d = corridor();
    d["contacts"]["simulation"]["max_impacts"] = json!(1);
    d["contacts"]["budget"] = json!(1);
    let e = parse(&d)?;
    let r = e.simulation_report().unwrap();
    assert_eq!(
        (
            r.step_limited,
            r.live_limited,
            r.event_limited,
            r.depth_limited
        ),
        (1, 0, 0, 0)
    );
    assert_eq!((r.peak_tests, r.peak_test_tick), (2, 1));
    assert_eq!((r.dropped, r.key_dropped, r.budget_dropped), (2, 2, 2));
    assert_eq!(r.interval_dropped, 0);
    Ok(())
}
#[test]
fn two_solid_terrain_parts_charge_two_tests() -> Result<()> {
    let mut d = probe();
    d["contacts"]["surfaces"] = json!([{"id":"stair","shape":"terrain","material":"mud","boxes":[
        {"min":[-1,-1,-1],"max":[1,0,1],"profile":"north","solid":true}
    ]}]);
    let e = parse(&d)?;
    let r = e.simulation_report().unwrap();
    assert_eq!((r.tests, r.sleeping), (2, 1));
    Ok(())
}
