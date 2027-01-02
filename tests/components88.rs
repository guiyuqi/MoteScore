//! Linked components preserve authoring data and share the vanilla evaluator.
use anyhow::Result;
use mcfx::effect::{Effect, component as c, ride::edit};
use serde_json::{Value, json};
fn ring() -> Value {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"study",
    "timeline":{"duration_ticks":16,"loop":false},
    "emitters":[{"id":"ring","source":{"type":"generator","kind":"ring","settings":{"count":{"const":8},"radius":{"const":1.}}},
    "schedule":{"type":"repeating","start_tick":0,"end_tick":16,"interval_ticks":1},
    "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"const":0.6}}}}],
    "components":[{"id":"flower","layers":["ring"],"instances":[{"id":"bud","offset":[3.,1.,0.],"tint":[0.2,1.,1.],"scale":2.}]}]})
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
#[test]
fn linked_sites_are_independent_and_follow_source_changes() -> Result<()> {
    let mut d = ring();
    for count in [8, 16] {
        d["emitters"][0]["source"]["settings"]["count"]["const"] = json!(count);
        let fx = parse(&d)?;
        let f = fx.frame(2)?;
        assert_eq!(f.len(), count * 2);
        for (p, q) in f[..count].iter().zip(&f[count..]) {
            assert_eq!(q.emitter, "bud_ring");
            assert_eq!(q.dust.color, [0.2, 0.6, 0.2]);
            assert_eq!(p.dust.scale, q.dust.scale);
            for (k, offset) in [3., 1., 0.].into_iter().enumerate() {
                assert!((q.position[k] - 2. * p.position[k] - offset).abs() < 1e-8)
            }
        }
        assert_eq!(d["emitters"].as_array().unwrap().len(), 1);
    }
    c::edit(&mut d, "flower", "bud", Some(json!({"enabled":false})))?;
    assert_eq!(parse(&d)?.frame(2)?.len(), 16);
    Ok(())
}
#[test]
fn resampling_and_locks_survive_layout_edits() -> Result<()> {
    let mut d = ring();
    let path = json!({"kind":"path","count":3,"points":[[0,0,0],[1,0,0],[1,3,0]]});
    c::arrange(&mut d, "flower", &path)?;
    assert_eq!(
        d["components"][0]["instances"][0]["offset"],
        json!([1., 1., 0.])
    );
    c::edit(&mut d, "flower", "bud", Some(json!({"locked":true})))?;
    for mode in [
        json!({"kind":"scatter","extent":[1,2,3],"count":6,"seed":9}),
        json!({"kind":"line","count":6,"step":[1,0,0]}),
        json!({"kind":"ring","count":6,"radius":2.,"face":true}),
    ] {
        c::arrange(&mut d, "flower", &mode)?;
        let old = d.clone();
        c::arrange(&mut d, "flower", &mode)?;
        assert_eq!(old, d);
        assert_eq!(
            d["components"][0]["instances"][0]["offset"],
            json!([1., 1., 0.])
        );
        assert_eq!(parse(&d)?.counts.peak, 48);
    }
    assert!(c::edit(&mut d, "flower", "bud", None).is_err());
    assert!(
        c::arrange(
            &mut d,
            "flower",
            &json!({"kind":"line","count":1,"step":[1,0,0]})
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn legacy_siblings_project_track_socket_and_contacts_once() -> Result<()> {
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/hl88_b.mcfx.json"))?;
    let a = parse(&d)?;
    let b = parse(&serde_json::from_slice(include_bytes!(
        "../examples/hl88_c.mcfx.json"
    ))?)?;
    for (fx, t) in [(&a, 225), (&b, 231)] {
        let paths = &fx.ride_plan;
        let hit = paths
            .instances
            .iter()
            .find(|x| x.event == "east_pulse")
            .unwrap()
            .contact;
        assert_eq!(hit.tick, t);
        let pos = paths.position("east_swing", t).unwrap();
        let socket = paths.socket("east_pulse", t).unwrap().point([0.; 3]);
        for axis in 0..3 {
            assert!((pos[axis] - socket[axis]).abs() < 1e-9)
        }
        assert!((hit.position[0] - pos[0]).abs() < 0.06);
    }
    let a0 = a.ride_plan.position("east_swing", 2).unwrap()[0];
    assert!((b.ride_plan.position("east_swing", 2).unwrap()[0] - a0 - 0.36).abs() < 1e-9);
    c::arrange(
        &mut d,
        "bells",
        &json!({"kind":"line","step":[2,0,0],"count":3}),
    )?;
    let report = c::inventory(&d)?;
    let start = report[0]["pivot"][0].as_f64().unwrap();
    for (k, copy) in report[0]["instances"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let x = copy["pivot"][0].as_f64().unwrap();
        assert!((x - start - 2. * (k + 1) as f64).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn clips_and_exposed_parameters_are_scoped_per_copy() -> Result<()> {
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/hl88_b.mcfx.json"))?;
    let params = json!([{"id":"glow","bindings":[{"channel":"light","event":"west_pulse","curve":[[0.,0.2],[2.,1.8]]}]}]);
    d["response_clips"][0]["params"] = params;
    let knobs = c::parameters(&d, "bells")?;
    assert_eq!(knobs.len(), 1);
    assert_eq!(knobs[0].key, "west_chime.glow");
    c::edit(
        &mut d,
        "bells",
        "middle",
        Some(json!({"parameters":{"west_chime.glow":1.7}})),
    )?;
    let fx = parse(&d)?;
    for (i, clip) in fx.ride_plan.clips.iter().enumerate() {
        assert_eq!(clip.params[0].value, if i == 1 { 1.7 } else { 1. });
        assert_eq!(
            clip.params[0].bindings[0].event.as_ref(),
            clip.events.first()
        );
    }
    let mut trial = d.clone();
    trial["response_clips"][0]["params"][0]["exposed"] = json!(false);
    assert!(parse(&trial).is_err());
    c::edit(
        &mut d,
        "bells",
        "middle",
        Some(json!({"parameters":{"west_chime.glow":4.}})),
    )?;
    assert!(parse(&d).is_err());
    Ok(())
}

#[test]
fn bound_strokes_are_an_indivisible_asset() -> Result<()> {
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/liu77_c.mcfx.json"))?;
    c::capture(&mut d, "willow", &["gold".to_owned()], [0.; 3])?;
    assert!(
        d["components"][0]["layers"]
            .as_array()
            .unwrap()
            .contains(&json!("deep"))
    );
    let sheet = c::snapshot(&d, "willow")?;
    let mut host = ring();
    host["timeline"] = d["timeline"].clone();
    c::install(&mut host, "new", &sheet)?;
    let gold = host["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "new_gold")
        .unwrap();
    assert_eq!(gold["source"]["settings"]["bind"]["parent"], "new_deep");
    let before = host.clone();
    assert!(c::install(&mut host, "new", &sheet).is_err());
    assert_eq!(host, before);
    Ok(())
}
#[test]
fn invalid_or_nested_sources_do_not_mutate_the_original() -> Result<()> {
    let d = ring();
    for op in [
        json!({"op":"capture_component","id":"twice","layers":["ring"]}),
        json!({"op":"capture_component","id":"recursive","layers":["bud_ring"]}),
        json!({"op":"set_copy","id":"flower","copy":"bud","values":{"scale":0.}}),
        json!({"op":"set_copy","id":"flower","copy":"bud","values":{"adopt":"steal"}}),
        json!({"op":"arrange_component","id":"flower","layout":{"kind":"line","count":33,"step":[1,0,0]}}),
        json!({"op":"arrange_component","id":"flower","layout":{"kind":"path","count":3,"points":[[0,0,0],[0,0,0]]}}),
    ] {
        let ops = vec![serde_json::from_value(op)?];
        assert!(edit::apply(&d, ops).is_err());
    }
    assert_eq!(d, ring());
    Ok(())
}

#[test]
fn bound_templates_follow_the_new_namespace() -> Result<()> {
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/reed77.mcfx.json"))?;
    c::capture(&mut d, "cane", &["sky".to_owned()], [0.; 3])?;
    let sheet = c::snapshot(&d, "cane")?;
    let mut host = ring();
    host["timeline"] = d["timeline"].clone();
    c::install(&mut host, "fresh", &sheet)?;
    let sky = host["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == "fresh_sky")
        .unwrap();
    let bind = &sky["source"]["settings"]["bind"];
    assert_eq!(bind["parent"], "fresh_high");
    assert_eq!(bind["master"], "fresh_blade");
    assert!(!parse(&host)?.frame(70)?.is_empty());
    Ok(())
}

#[test]
fn implicit_wind_anchors_keep_dynamic_positions_instead_of_the_pivot() -> Result<()> {
    let mut d = ring();
    d["components"][0]["pivot"] = json!([8., 0., 0.]);
    d["components"][0]["instances"][0]["scale"] = json!(1.);
    d["modulators"] = json!([{"id":"breeze","speed":1.,"curve":[[0.,0.],[10.,1.]],
        "bindings":[{"layer":"ring","channel":"x","curve":[[0.,0.],[1.,1.]]}]}]);
    let fx = parse(&d)?;
    let m = &fx.ride_plan.modulators[0];
    let b = &m.bindings[1];
    assert_eq!(b.position, None);
    for x in [0., 1., 4.] {
        assert!(
            (m.value(b, 9, 0, [x, 0., 0.]) - m.value(&m.bindings[0], 9, 0, [x + 3., 1., 0.])).abs()
                < 1e-10
        );
    }
    let f = fx.frame(8)?;
    assert!((f[8].position[0] - f[0].position[0] - 2.7).abs() < 1e-8);
    Ok(())
}

#[test]
fn editing_an_adopted_sibling_marks_only_the_edited_fields() -> Result<()> {
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/hl88_b.mcfx.json"))?;
    let index = |id: &str| {
        d["responses"]
            .as_array()
            .unwrap()
            .iter()
            .position(|x| x["id"] == id)
            .unwrap()
    };
    let (west, east) = (index("west_pulse"), index("east_pulse"));
    let mut trial = d.clone();
    trial["responses"][east]["radius"] = json!(0.7);
    c::localize_edits(&d, &mut trial)?;
    c::localize_edits(&d, &mut trial)?;
    trial["responses"][west]["cooldown"] = json!(9);
    let (_, resolved) = c::controls(&trial)?;
    assert_eq!(resolved[east]["radius"], 0.7);
    assert_eq!(resolved[east]["cooldown"], 9);
    assert_ne!(resolved[west]["radius"], 0.7);
    c::edit(&mut d, "bells", "east", Some(json!({"locked":true})))?;
    let mut blocked = d.clone();
    blocked["responses"][east]["radius"] = json!(0.7);
    assert!(c::localize_edits(&d, &mut blocked).is_err());
    Ok(())
}
