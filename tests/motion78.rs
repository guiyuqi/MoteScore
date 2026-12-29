use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        stroke::{Drive, StrokeMotion, WindKind, WindZone, edit_motions, motion_layers},
    },
    exchange::Draft,
    quality::Policy,
};
use serde_json::{Value, json};

fn setup() -> Value {
    let layer = |id: &str, x: f64| {
        json!({
            "id":id,"source":{"type":"generator","kind":"ink_stroke","settings":{
                "points":[[x,0,0],[x,2,0]],"count":8,"drives":[{"motion":"wind"}]}},
            "schedule":{"type":"repeating","start_tick":0,"end_tick":40,"interval_ticks":1},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}}
        })
    };
    json!({"format":"mc-particle-effect","id":"meadow","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "stroke_motions":[{"id":"wind","markers":{"crest":10},
            "keys":[{"tick":0,"delta":[0,0,0]},{"tick":10,"delta":[1,0,0]},{"tick":20,"delta":[0,0,0]}]}],
        "emitters":[layer("left",0.),layer("right",2.)]})
}
fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn edit(v: &Value, edits: Value) -> Result<Value> {
    edit_motions(v, &serde_json::from_value::<Vec<_>>(edits)?)
}
fn pos(f: &Effect, id: &str, t: u32) -> [f64; 3] {
    f.stroke_anchor(id, t, 1.).unwrap()
}
fn close(a: [f64; 3], b: [f64; 3]) {
    assert!(
        a.into_iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9),
        "{a:?} vs {b:?}"
    );
}
#[test]
fn extraction_reuses_one_curve_and_keeps_all_original_anchors_and_commands() -> Result<()> {
    let original: Value = serde_json::from_slice(include_bytes!("../examples/reed77.mcfx.json"))?;
    let linked = edit(
        &original,
        json!([{"op":"extract","motion":"gust","layer":"culm","matching":true,"link_releases":true}]),
    )?;
    assert_eq!(motion_layers(&original, &linked)?.len(), 9);
    assert_eq!(linked["stroke_motions"][0]["markers"]["crest"], 146);
    let a = parse(&original)?;
    let b = parse(&linked)?;
    assert_eq!(b.stroke_release("dew"), Some(142));
    assert_eq!(b.stroke_release("sun"), Some(164));
    for t in (0..320).rev() {
        for layer in original["emitters"].as_array().unwrap() {
            let id = layer["id"].as_str().unwrap();
            for arc in [0., 0.4, 0.88, 1.] {
                assert_eq!(
                    a.stroke_anchor(id, t, arc),
                    b.stroke_anchor(id, t, arc),
                    "{id} {t}"
                );
            }
        }
        assert_eq!(
            serde_json::to_vec(&a.frame(t)?)?,
            serde_json::to_vec(&b.frame(t)?)?,
            "tick {t}"
        );
    }
    let retimed = edit(
        &linked,
        json!([{"op":"key","motion":"gust","from":146,"tick":158,"delta":[1,-0.28,-0.29]}]),
    )?;
    let c = parse(&retimed)?;
    assert_eq!(c.stroke_release("dew"), Some(154));
    assert_eq!(c.stroke_release("sun"), Some(176));
    assert!(
        edit(
            &linked,
            json!([{"op":"delete_key","motion":"gust","tick":146}])
        )
        .is_err()
    );
    assert!(
        edit(
            &linked,
            json!([{"op":"key","motion":"gust","from":146,"tick":119,"delta":[0,0,0]}])
        )
        .is_err()
    );
    Ok(())
}
#[test]
fn front_propagates_through_world_positions_not_list_order_or_particle_indices() -> Result<()> {
    let mut doc = setup();
    doc["stroke_motions"][0]["field"] =
        json!({"kind":"front","speed":0.2,"center":[0,2,0],"radius":12});
    let a = parse(&doc)?;
    close(pos(&a, "left", 10), [1., 2., 0.]);
    close(pos(&a, "right", 10), [2., 2., 0.]);
    close(pos(&a, "right", 20), [3., 2., 0.]);
    doc["emitters"][1]["source"]["settings"]["count"] = json!(67);
    doc["emitters"].as_array_mut().unwrap().reverse();
    let b = parse(&doc)?;
    let trace = b.stroke_trace("right", &[20, 10, 0]).unwrap();
    assert_eq!(trace[0].tick, 20);
    assert_eq!(trace[0].tip, pos(&a, "right", 20));
    assert_eq!(trace[0].bend, 1.);
    assert_eq!(trace[1].bend, 0.);
    assert!(b.stroke_trace("right", &[0, 40]).is_none());
    for t in 0..40 {
        assert_eq!(pos(&a, "right", t), pos(&b, "right", t));
        assert_eq!(b.stroke_anchor("right", t, 0.), Some([2., 0., 0.]));
        let line = b.stroke_line("right", t, 97).unwrap();
        let map = b.layer_map("right", t).unwrap();
        for (i, p) in line.into_iter().enumerate() {
            assert_eq!(
                Some(map.point(p)),
                a.stroke_anchor("right", t, i as f64 / 96.)
            );
        }
    }
    assert!(a.stroke_line("left", 40, 2).is_none());
    assert!(a.stroke_line("left", 30, usize::MAX).is_none());
    doc["emitters"][1]["transform"] = json!({"translation":{"const":[2,0,0]}});
    close(pos(&parse(&doc)?, "left", 20), [3., 2., 0.]);
    Ok(())
}
#[test]
fn a_shared_key_updates_all_bound_strokes_but_respects_instance_and_local_controls() -> Result<()> {
    let a = edit(
        &setup(),
        json!([
            {"op":"key","motion":"wind","tick":10,"delta":[2,0,0]},
            {"op":"bind","layer":"left","drive":{"motion":"wind","gain":0.5}},
            {"op":"local","layer":"right","flex":{"keys":[{"tick":10,"delta":[0,0,0.2]}]}}
        ]),
    )?;
    let f = parse(&a)?;
    close(pos(&f, "left", 10), [1., 2., 0.]);
    close(pos(&f, "right", 10), [4., 2., 0.2]);
    let b = edit(&a, json!([{"op":"switch","motion":"wind","enabled":false}]))?;
    let f = parse(&b)?;
    close(pos(&f, "left", 10), [0., 2., 0.]);
    close(pos(&f, "right", 10), [2., 2., 0.2]);
    let c = edit(
        &a,
        json!([{"op":"unbind","layer":"left","motion":"wind"},
        {"op":"unbind","layer":"right","motion":"wind"},{"op":"remove","motion":"wind"}]),
    )?;
    assert!(c.get("stroke_motions").is_none());
    close(pos(&parse(&c)?, "right", 10), [2., 2., 0.2]);
    Ok(())
}
#[test]
fn local_and_world_space_mix_under_rotation_and_nonuniform_scale() -> Result<()> {
    let mut doc = setup();
    doc["emitters"][0]["transform"] =
        json!({"rotation_deg":{"const":[0,0,90]},"scale":{"const":[2,3,1]}});
    close(pos(&parse(&doc)?, "left", 10), [-6., 2., 0.]);
    doc["stroke_motions"][0]["field"] = json!({"radius":32});
    close(pos(&parse(&doc)?, "left", 10), [-5., 0., 0.]);
    doc["emitters"][0]["source"]["settings"]["flex"] =
        json!({"keys":[{"tick":0,"delta":[0.5,0,0]}]});
    close(pos(&parse(&doc)?, "left", 10), [-5., 1., 0.]);
    let isolated = edit(
        &doc,
        json!([
        {"op":"put","clip":{"id":"alone","solo":true,"keys":[{"tick":0,"delta":[0,0,1]}]}},
        {"op":"bind","layer":"right","drive":{"motion":"alone"}}]),
    )?;
    close(pos(&parse(&isolated)?, "left", 10), [-6., 1., 0.]);
    close(pos(&parse(&isolated)?, "right", 10), [2., 2., 1.]);
    Ok(())
}
#[test]
fn weight_mask_retime_reverse_fade_and_field_path_are_stable() -> Result<()> {
    let doc = edit(
        &setup(),
        json!([
        {"op":"bind","layer":"right","drive":{"motion":"wind","gain":-2,"delay":3,"rate":2,"reverse":true,"repeat":true}},
        {"op":"mask","layer":"left","motion":"wind","arc":1.,"weight":0.,"radius":0.2}]),
    )?;
    let e = parse(&doc)?;
    close(pos(&e, "right", 8), [0., 2., 0.]);
    close(pos(&e, "right", 29), [0., 2., 0.]);
    close(pos(&e, "left", 10), [0., 2., 0.]);
    close(e.stroke_anchor("left", 10, 0.5).unwrap(), [0.25, 1., 0.]);
    let mut m: StrokeMotion = serde_json::from_value(doc["stroke_motions"][0].clone())?;
    let d = Drive {
        fade_in: 20,
        fade_out: 20,
        ..Default::default()
    };
    close(d.sample(&m, 10., [0.; 3], 1., 0.), [0.25, 0., 0.]);
    let mut zone = WindZone {
        center: [2., 1., 0.],
        radius: 1.,
        ..Default::default()
    };
    zone.move_origin(0, [0.; 3]);
    zone.move_origin(10, [0., 2., 0.]);
    close(zone.origin(5.), [0., 1., 0.]);
    assert_eq!(zone.coverage(5., [0., 2., 0.]), 0.);
    for (kind, want) in [
        (WindKind::Directional, [1., 0., 0.]),
        (WindKind::Radial, [0., 1., 0.]),
        (WindKind::Vortex, [0., 0., 1.]),
    ] {
        zone.kind = kind;
        m.field = Some(zone.clone());
        close(
            Drive::default().sample(&m, 10., [0., 2.25, 0.], 1., 0.),
            want,
        );
    }
    zone.kind = WindKind::Turbulence;
    m.field = Some(zone);
    let sample = |m: &StrokeMotion| d.sample(m, 10., [0., 2.25, 0.], 1., 0.);
    let v = sample(&m);
    assert_eq!(v, sample(&m));
    m.field.as_mut().unwrap().seed += 1;
    assert_ne!(v, sample(&m));
    Ok(())
}
#[test]
fn a_moving_volume_keeps_one_world_clock_and_missed_markers_wait_for_the_next_loop() -> Result<()> {
    let mut doc = setup();
    doc["stroke_motions"][0]["field"] = json!({"center":[0,1,0],"radius":0.4,"falloff":0,
        "path":[{"tick":0,"delta":[0,0,0]},{"tick":10,"delta":[7,0,0]}]});
    doc["emitters"][0]["source"]["settings"]["flex"] = json!({"delay":20});
    let fx = parse(&doc)?;
    // At t0 the middle sees t10 in the bend curve but is still inside the t0 volume.
    close(fx.stroke_anchor("left", 0, 0.5).unwrap(), [0.25, 1., 0.]);
    close(fx.stroke_anchor("left", 10, 0.5).unwrap(), [0., 1., 0.]);
    doc["emitters"][1]["source"]["settings"]["bind"] = json!({
        "parent":"left","arc":0.5,"cue":{"motion":"wind","marker":"crest"}});
    doc["stroke_motions"][0]["field"] = json!({"center":[0,1,0],"radius":3,
        "path":[{"tick":0,"delta":[7,0,0]},{"tick":12,"delta":[7,0,0]},{"tick":20,"delta":[0,0,0]}]});
    assert_eq!(parse(&doc)?.stroke_release("right"), None);
    doc["emitters"][1]["source"]["settings"]["drives"][0]["repeat"] = json!(true);
    assert_eq!(parse(&doc)?.stroke_release("right"), Some(31));
    Ok(())
}
#[test]
fn cue_threshold_release_and_wind_acceleration_keep_a_continuous_boundary() -> Result<()> {
    let mut doc = setup();
    doc["stroke_motions"][0]["field"] = json!({"radius":100.});
    doc["emitters"][1]["source"]["settings"]["bind"] = json!({"parent":"left","arc":0.7,"gravity":[0,0,0],
        "cue":{"motion":"wind","threshold":0.5,"offset":1,"drift":0.01}});
    let e = parse(&doc)?;
    assert_eq!(e.stroke_release("right"), Some(6));
    for t in 0..=6 {
        close(
            e.stroke_anchor("right", t, 0.).unwrap(),
            e.stroke_anchor("left", t, 0.7).unwrap(),
        );
    }
    doc["emitters"][1]["source"]["settings"]["bind"]["cue"]["drift"] = json!(0.);
    let n = parse(&doc)?;
    assert!(
        e.stroke_anchor("right", 13, 0.).unwrap()[0] > n.stroke_anchor("right", 13, 0.).unwrap()[0]
    );
    let shifted = edit(
        &doc,
        json!([{"op":"bind","layer":"right","drive":{"motion":"wind","delay":7}},
        {"op":"release","layer":"right","cue":{"motion":"wind","marker":"crest"}}]),
    )?;
    assert_eq!(parse(&shifted)?.stroke_release("right"), Some(17));
    doc["stroke_motions"][0]["enabled"] = json!(false);
    assert_eq!(parse(&doc)?.stroke_release("right"), None);
    Ok(())
}
#[test]
fn invalid_references_masks_and_ticks_reject_the_entire_batch() -> Result<()> {
    let doc = setup();
    for op in [
        json!({"op":"remove","motion":"wind"}),
        json!({"op":"marker","motion":"wind","name":"bad","tick":8}),
        json!({"op":"bind","layer":"left","drive":{"motion":"missing"}}),
        json!({"op":"bind","layer":"left","drive":{"motion":"wind","mask":[[0.6,1],[0.4,0]]}}),
        json!({"op":"field","motion":"wind","field":{"axis":[0,0,0]}}),
        json!({"op":"release","layer":"left","tick":7}),
        json!({"op":"mask","motion":"wind","layer":"right","radius":-0.2,"weight":0.4,"arc":0.3}),
    ] {
        assert!(
            edit(
                &doc,
                json!([{"op":"switch","motion":"wind","solo":true},op])
            )
            .is_err(),
            "{op}"
        );
        assert_eq!(doc, setup());
    }
    let mut invalid = doc.clone();
    invalid["emitters"][0]["enabled"] = json!(false);
    invalid["emitters"][0]["source"]["settings"]["drives"][0]["rate"] = json!(0);
    assert!(parse(&invalid).is_err());
    let drafted = Draft::copy(&doc, &Policy::default())?;
    let edited = edit(
        &doc,
        json!([{"op":"key","motion":"wind","from":10,"tick":12,"delta":[1,1,0]}]),
    )?;
    let patch = drafted.patch(&edited)?;
    assert_eq!(drafted.preview(&patch.to_string())?.document, edited);
    assert!(
        Draft::copy(&doc, &Policy::default())?
            .preview(&patch.to_string())
            .is_err()
    );
    let mut unsafe_patch = patch;
    unsafe_patch["motion"]["layers"]["left"] = json!({"points":[[1,0,0],[0,0,0]]});
    assert!(drafted.preview(&unsafe_patch.to_string()).is_err());
    let mut reparent = edited;
    reparent["emitters"][0]["source"]["settings"]["bind"] = json!({"parent":"right"});
    assert!(drafted.patch(&reparent).is_err());
    Ok(())
}

#[test]
fn drag_preview_matches_commit_with_mask_length_rebound_and_a_moving_origin() -> Result<()> {
    let original = setup();
    let fx = parse(&original)?;
    let reference = pos(&fx, "right", 8);
    let draft = edit(
        &original,
        json!([
            {"op":"field","motion":"wind","field":{"kind":"front","speed":0.5,"center":[1,1,0],"radius":5}},
            {"op":"origin","motion":"wind","tick":0,"point":[1,0,0]},
            {"op":"origin","motion":"wind","tick":12,"point":[2,1,0]},
            {"op":"mask","layer":"right","motion":"wind","arc":0.8,"radius":0.3,"weight":0.25},
            {"op":"local","layer":"right","flex":{"length":0.6,"pin":0.21,"delay":3,"rebound":0.5,
               "keys":[{"tick":0,"delta":[0,0,0]},{"tick":14,"delta":[0,0,0.29]}]}}
        ]),
    )?;
    let changed = parse(&draft)?;
    let pen = serde_json::from_value(draft["emitters"][1]["source"]["settings"].clone())?;
    let bank = mcfx::effect::stroke::motions(&draft)?;
    for tick in [8, 12, 0, 39, 5] {
        let line = fx.preview_stroke_motion("right", tick, &pen, &bank)?;
        assert_eq!(line.len(), 65);
        for (i, point) in line.into_iter().enumerate() {
            close(
                point,
                changed
                    .stroke_anchor("right", tick, i as f64 / 64.)
                    .unwrap(),
            );
        }
    }
    assert_ne!(reference, pos(&changed, "right", 8));
    assert_eq!(reference, pos(&fx, "right", 8));
    assert!(fx.preview_stroke_motion("right", 40, &pen, &bank).is_err());
    Ok(())
}
