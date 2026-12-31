use anyhow::Result;
use mcfx::{
    color::Backdrop,
    effect::{
        Effect,
        cadence::screen::refine_cameras,
        stroke::palette::{
            GradePatch, Score, Tone,
            light::{Link, Part},
        },
    },
    particle::Params,
    scene::{Clip, Library, Scene, Source},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn ring(id: &str, col: [f64; 3]) -> Value {
    json!({"id":id,"source":{"type":"generator","kind":"ring","settings":{"count":{"const":8},"radius":{"const":1.}}},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":12,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":col},"scale":{"const":0.5}}}})
}
fn base() -> Value {
    json!({"format":"mc-particle-effect","id":"lamps","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":12,"loop":false},
        "emitters":[ring("spark",[1.,0.,0.]),ring("water",[0.,0.,1.])]})
}
fn link(id: &str, driver: &str, target: &str) -> Value {
    json!({"id":id,"layers":[target],"shape":"all","link":{"source":driver,"mix":1.0},"grade":{}})
}
fn fx(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}

#[test]
fn dual_links_read_before_lighting_and_keep_order_and_budget() -> Result<()> {
    let mut doc = base();
    let first = fx(&doc)?;
    doc["color_score"] = json!({"lighting":{"unified":true,"layers":[link("a","spark","water"),link("b","water","spark")]}});
    let both = fx(&doc)?;
    let changes = first.sampling_delta(&both)?;
    assert!(changes.identical && changes.output_resized == 0);
    assert_eq!(changes.output_recolored, 192);
    for d in both.frame(1)? {
        assert_eq!(
            d.dust.color,
            if d.emitter == "water" {
                [1., 0., 0.]
            } else {
                [0., 0., 1.]
            }
        );
    }
    doc["color_score"]["lighting"]["layers"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(both.frame(6)?, fx(&doc)?.frame(6)?);
    doc["color_score"]["lighting"]["protect"] = json!(["water"]);
    let protected = fx(&doc)?;
    assert_eq!(first.sampling_delta(&protected)?.output_recolored, 96);
    assert!(GradePatch::light_layers(&doc, "a").is_err());
    Ok(())
}

#[test]
fn driver_clock_decay_and_unsupported_channels_are_explicit() -> Result<()> {
    let mut doc = base();
    doc["emitters"][0]["schedule"] = json!({"type":"once","at_tick":2});
    doc["emitters"][1]["output"]["particle"] = json!("minecraft:dust_color_transition");
    doc["emitters"][1]["output"]["config"]["to_color"] = json!({"const":[0.,1.,0.]});
    let first = fx(&doc)?;
    let mut l = link("beam", "spark", "water");
    l["link"]["delay"] = json!(3);
    l["link"]["tail"] = json!(2);
    doc["color_score"] = json!({"lighting":{"unified":true,"layers":[l]}});
    let next = fx(&doc)?;
    let score = Score::read(&doc)?;
    let l = &score.lighting.as_ref().unwrap().layers[0];
    for t in 0..12 {
        let sample = next.light_sample(l, t);
        assert_eq!(sample.is_some(), (5..8).contains(&t));
        if sample.is_none() {
            assert_eq!(first.frame(t)?, next.frame(t)?);
        }
    }
    assert!(next.light_sample(l, 6).unwrap().2 > next.light_sample(l, 7).unwrap().2);
    for s in next.frame(5)? {
        assert_eq!(s.dust.color, [1., 0., 0.]);
        assert_eq!(s.dust.params, Params::Transition([1., 0., 0.]));
    }
    let mut smoke = ring("smoke", [1.; 3]);
    smoke["output"] = json!({"particle":"minecraft:smoke","config":{}});
    doc["emitters"].as_array_mut().unwrap().push(smoke);
    doc["color_score"]["lighting"]["layers"][0]["layers"] = json!(["smoke"]);
    let smoke_a = fx(&doc)?;
    doc["color_score"] = json!({});
    assert_eq!(smoke_a.frame(5)?, fx(&doc)?.frame(5)?);
    Ok(())
}

#[test]
fn appearance_delta_sees_a_changed_transition_endpoint() -> Result<()> {
    let mut doc = base();
    doc["emitters"][1]["output"]["particle"] = "minecraft:dust_color_transition".into();
    doc["emitters"][1]["output"]["config"]["to_color"] = json!({"const":[0.,1.,0.]});
    let a = fx(&doc)?;
    doc["emitters"][1]["output"]["config"]["to_color"] = json!({"const":[1.,0.,0.]});
    let d = a.sampling_delta(&fx(&doc)?)?;
    assert_eq!(
        (d.recolored, d.output_recolored, d.first_output_appearance),
        (96, 96, Some(0))
    );
    Ok(())
}

#[test]
fn delayed_light_stays_at_the_earlier_world_position() -> Result<()> {
    let mut doc = base();
    doc["motion"] = json!({"kind":"orbit","radius":6.,"height":0.,"phase_deg":0.,"turns":1});
    let mut spot = link("spot", "spark", "water");
    spot["shape"] = json!("sphere");
    spot["pose"] = json!({"center":[0.,0.,0.],"radius":2.5,"feather":0.1});
    spot["link"]["delay"] = 3.into();
    doc["color_score"] = json!({"lighting":{"unified":true,"layers":[spot]}});
    let delayed = fx(&doc)?;
    let stack = Score::read(&doc)?.lighting.unwrap();
    let center = stack.layers[0].world(&delayed, 5).unwrap().center;
    for (x, y) in center.into_iter().zip(delayed.path()[2]) {
        assert!((x - y).abs() < 1e-9);
    }
    doc["color_score"]["lighting"]["layers"][0]["link"]["delay"] = 0.into();
    let instant = fx(&doc)?;
    for (f, rgb) in [(&delayed, [0., 0., 1.]), (&instant, [1., 0., 0.])] {
        let dots = f.frame(5)?;
        let water: Vec<_> = dots.iter().filter(|s| s.emitter == "water").collect();
        assert_eq!(water.len(), 8);
        assert!(water.iter().all(|s| s.dust.color == rgb));
    }
    Ok(())
}

#[test]
fn mixed_projection_trial_and_reference_cleanup() -> Result<()> {
    let mut doc = base();
    doc["color_score"] =
        json!({"lighting":{"unified":true,"layers":[link("beam","spark","water")]}});
    let a = fx(&doc)?;
    let ids = GradePatch::light_layers(&doc, "beam")?;
    assert_eq!(ids, ["water"]);
    let variant = GradePatch::balance_light(
        &doc,
        "beam",
        Tone {
            lightness: 0.1,
            ..Default::default()
        },
    )?;
    let b = fx(&variant)?;
    assert!(a.sampling_delta(&b)?.output_recolored > 0);
    assert!(
        a.appearance_views(&ids, &refine_cameras(), Backdrop::Ink)?
            .iter()
            .any(|r| r.exposures > 0)
    );
    assert!(
        a.light_audit(&ids, &refine_cameras(), Backdrop::Ink, 6)?
            .views
            .iter()
            .any(|r| r.frames.iter().any(|f| f.measured()))
    );
    let stack = Score::read(&doc)?.lighting.unwrap();
    for removed in ["spark", "water"] {
        let mut s = stack.clone();
        s.retain_targets(&[removed]);
        assert!(s.layers.is_empty());
    }
    for (key, val) in [
        ("delay", json!(161)),
        ("mix", json!(1.1)),
        ("gain", json!(-1)),
        ("source", json!("gone")),
    ] {
        let mut bad = doc.clone();
        bad["color_score"]["lighting"]["layers"][0]["link"][key] = val;
        assert!(fx(&bad).is_err(), "{key}");
    }
    doc["color_score"]["lighting"]["unified"] = false.into();
    assert!(fx(&doc).is_err());
    assert_eq!(Link::default().receive, Part::Any);
    Ok(())
}

#[test]
fn clip_origin_and_tint_are_evaluated_on_each_master_repeat() -> Result<()> {
    let mut s = Scene::empty("concert");
    s.duration_ticks = 12;
    let mut lib = Library::new();
    for id in ["flame", "water"] {
        let mut p = base();
        p["id"] = id.into();
        p["emitters"] = json!([ring("dot", [0., 0., 1.])]);
        lib.insert(
            id.into(),
            Arc::new(Source::new(
                id,
                serde_json::to_vec(&p)?,
                Default::default(),
            )?),
        );
    }
    let mut c = Clip::new("water", 6);
    c.repeats = 2;
    let mut d = Clip::new("flame", 6);
    d.start = 6;
    d.tint = [1., 0., 0.];
    s.clips = vec![c, d];
    let plain = s.clone();
    s.color_score = Some(serde_json::from_value(
        json!({"lighting":{"unified":true,"layers":[link("spot","flame","water")]}}),
    )?);
    s.validate(&lib)?;
    assert_eq!(s.frame(&lib, 2, None)?, plain.frame(&lib, 2, None)?);
    assert_eq!(s.frame(&lib, 8, None)?[0].dust.color, [1., 0., 0.]);
    assert_eq!(
        s.compile(&lib, "lamps")?.stats["particle_commands"],
        plain.compile(&lib, "lamps")?.stats["particle_commands"]
    );
    assert_eq!(Scene::parse(&s.document_bytes()?)?, s);
    s.clips.pop();
    s.retain_light_targets();
    s.validate(&lib)?;
    let stack = s.color_score.as_mut().unwrap().lighting.as_mut().unwrap();
    assert!(stack.layers.is_empty());
    stack.layers.push(Default::default());
    s.clips.clear();
    s.retain_light_targets();
    s.validate(&lib)?;
    assert_eq!(s.color_score.unwrap().lighting.unwrap().layers.len(), 1);
    Ok(())
}
