//! Continuous sweeps and edit regressions independent of the showcase projects.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::{Value, json};

fn probe(a: [f64; 3], b: [f64; 3]) -> Value {
    let mut d: Value =
        serde_json::from_slice(include_bytes!("../examples/ring.mcfx.json")).unwrap();
    let l = &mut d["emitters"][0];
    l["source"] = json!({"type":"points","points":[{"position":[0,0,0]}]});
    l["schedule"]["interval_ticks"] = json!(1);
    l["transform"]["translation"] = json!({"keyframes":[
        {"tick":0,"value":a,"easing":"linear"},{"tick":1,"value":b,"easing":"step"}]});
    d["contacts"] = json!({"surfaces":[{"id":"water"}],"rules":[{"source":"ring","style":"none"}]});
    d
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn fall() -> Value {
    probe([0., 2., 0.], [0., -2., 0.])
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

#[test]
fn sweeps_find_both_faces_in_a_single_tick() -> Result<()> {
    for shape in ["sphere", "box", "cylinder", "curve"] {
        let mut d = probe([-10., -0.5, 0.], [10., -0.5, 0.]);
        d["contacts"]["surfaces"][0]["shape"] = json!(shape);
        d["contacts"]["rules"][0]["on"] = json!("enter");
        d["contacts"]["rules"]
            .as_array_mut()
            .unwrap()
            .push(json!({"source":"ring","on":"exit","style":"none"}));
        let effect = parse(&d)?;
        let hits = &effect.contact_report().unwrap().hits;
        assert_eq!(hits.len(), 2);
        let x = match shape {
            "sphere" => 0.75_f64.sqrt(),
            "curve" => 0.5_f64.sqrt(),
            _ => 1.,
        };
        for h in hits {
            assert_eq!(h.tick, 1);
            close(h.position[0], if h.rule == 0 { -x } else { x });
            close(h.fraction, (h.position[0] + 10.) / 20.);
        }
    }
    Ok(())
}

#[test]
fn terrain_ignores_shared_seams_and_uses_first_exit() -> Result<()> {
    let mut d = probe([0.5, 0.5, 0.5], [6., 0.5, 0.5]);
    let boxes: Vec<_> = [0, 1, 4]
        .map(|x| json!({"min":[x,0,0],"max":[x+1,1,1],"solid":true}))
        .into();
    d["contacts"]["surfaces"][0] = json!({"id":"water","shape":"terrain","boxes":boxes});
    d["contacts"]["rules"][0]["on"] = json!("cross");
    close(parse(&d)?.contact_report().unwrap().hits[0].position[0], 2.);
    d["contacts"]["surfaces"][0]["boxes"][0]["profile"] = json!("upper");
    d["emitters"][0]["transform"]["translation"]["keyframes"][0]["value"][1] = json!(0.2);
    close(parse(&d)?.contact_report().unwrap().hits[0].position[0], 1.);
    Ok(())
}

#[test]
fn relative_motion_and_sticking_use_the_moving_frame() -> Result<()> {
    let mut d = probe([0.; 3], [0.; 3]);
    let mut platform = probe([0., -2., 0.], [0., 2., 0.])["emitters"][0].clone();
    platform["id"] = json!("platform");
    d["emitters"].as_array_mut().unwrap().push(platform);
    d["contacts"]["surfaces"][0]["bind"] = json!("platform");
    d["contacts"]["surfaces"][0]["anchor"] = json!(0);
    d["contacts"]["rules"][0]["response"] = json!("stick");
    let e = parse(&d)?;
    let h = &e.contact_report().unwrap().hits[0];
    close(h.fraction, 0.5);
    close(h.position[1], 0.);
    close(h.velocity[1], -4.);
    close(e.frame(3)?[0].position[1], 2.);
    Ok(())
}

#[test]
fn proximity_has_distinct_boundary_and_center_modes() -> Result<()> {
    let mut d = fall();
    d["contacts"]["rules"][0]["on"] = json!("near");
    close(
        parse(&d)?.contact_report().unwrap().hits[0].position[1],
        0.25,
    );
    for y in [-100., 0.1] {
        let mut d = probe([-1., y, 0.], [1., y, 0.]);
        d["contacts"]["rules"][0]["on"] = json!("closest");
        assert_eq!(
            parse(&d)?.contact_report().unwrap().hits.len(),
            usize::from(y > 0.)
        );
    }
    Ok(())
}

#[test]
fn tint_composes_but_two_motion_writers_are_rejected() -> Result<()> {
    let mut d = probe([0., 2., 0.], [2., -2., 0.]);
    d["contacts"]["rules"] = json!([
        {"source":"ring","response":"bounce","restitution":1,"gravity":0,"style":"none"},
        {"source":"ring","response":"tint","color":[0,1,1],"style":"none"}]);
    let e = parse(&d)?;
    let p = &e.frame(2)?[0];
    close(p.position[1], 6.);
    assert_eq!(p.dust.color, [0., 1., 1.]);
    d["contacts"]["rules"][0]["response"] = json!("slide");
    let s = parse(&d)?;
    let p = &s.frame(2)?[0];
    close(p.position[1], 0.);
    assert!(p.position[0] > 2.);
    d["contacts"]["rules"][1]["response"] = json!("stick");
    assert!(parse(&d).is_err());
    d["contacts"]["rules"][0]["end"] = json!(2);
    d["contacts"]["rules"][1]["start"] = json!(2);
    parse(&d)?;
    Ok(())
}

#[test]
fn vanish_does_not_erase_detached_particle_history() -> Result<()> {
    let mut d = fall();
    d["emitters"][0]["emission"] = json!({
        "enabled":true,"draw_source":true,"mode":"trail","timing":"follow",
        "delay":0,"interval":1,"period":1,"width":1,"direction":"axis",
        "axis":[0,1,0],"region":"point","extent":[0,0,0],"rate":{"const":1},
        "speed":{"const":0},"cone_deg":{"const":0},"variation":0,"seed":1,"reroll":false,
        "trail_ticks":3,"gravity":0,"drag":1,"spin_deg":0
    });
    let before = parse(&d)?;
    d["contacts"]["rules"][0]["response"] = json!("vanish");
    let after = parse(&d)?;
    let post = after.frame(1)?;
    assert_eq!(before.frame(1)?.len(), post.len() + 1);
    assert!(post.iter().any(|s| s.position[1] > 1.9));
    Ok(())
}

#[test]
fn delayed_template_rotates_velocity_and_cannot_recurse() -> Result<()> {
    let mut d = probe([2., 0., 0.], [-2., 0., 0.]);
    d["contacts"]["surfaces"][0]["normal"] = json!([1, 0, 0]);
    d["contacts"]["rules"][0]["delay"] = json!(2);
    d["contacts"]["rules"][0]["template"] = json!("ring");
    assert!(parse(&d).is_err());
    let mut temp = fall()["emitters"][0].clone();
    temp["output"] = json!({"particle":"minecraft:flame","count":{"const":0},"delta":{"const":[0,1,0]},"speed":{"const":1}});
    temp["id"] = json!("flame");
    d["emitters"].as_array_mut().unwrap().push(temp);
    d["contacts"]["rules"][0]["template"] = json!("flame");
    let e = parse(&d)?;
    assert_eq!(e.frame(2)?.len(), 1);
    let t = e.frame(3)?;
    assert_eq!(t.len(), 2);
    assert_eq!(t[1].dust.delta, [1., 0., 0.]);
    assert_eq!(e.contact_report().unwrap().clipped, 3);
    Ok(())
}

#[test]
fn visual_limits_do_not_change_the_simulation() -> Result<()> {
    let mut d = fall();
    d["contacts"]["rules"] = json!([{"source":"ring","style":"splash","secondary":true,"count":8},
        {"source":"ring","response":"bounce","style":"ripple"}]);
    d["contacts"]["per_tick"] = json!(1);
    d["contacts"]["budget"] = json!(2);
    let e = parse(&d)?;
    let report = e.contact_report().unwrap();
    assert_eq!(report.limited, 1);
    assert_eq!(report.secondary, 8);
    assert!(report.dropped > 0 && e.counts.peak <= 2);
    assert!(e.frame(2)?[0].position[1] > 0.);
    Ok(())
}
