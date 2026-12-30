use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        cadence::screen::refine_cameras,
        stroke::{
            Dab, Look, Refine,
            refine::{RefineEdit, edit_refine},
        },
    },
    pack,
    quality::{Band, Mode, Policy},
};
use serde_json::{Value, json};

const SNOW: &[u8] = include_bytes!("../examples/snow78.mcfx.json");
fn simple() -> Value {
    json!({"format":"mc-particle-effect","id":"petal","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"stem","source":{"type":"generator","kind":"ink_stroke","settings":{
            "points":[[-2,3,0],[2,3,0]],"count":7}},
            "schedule":{"type":"repeating","start_tick":0,"end_tick":40,"interval_ticks":1},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}}}]})
}
fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn edit(v: &Value, edits: Value) -> Result<Value> {
    edit_refine(
        v,
        &["stem".into()],
        &serde_json::from_value::<Vec<RefineEdit>>(edits)?,
    )
}
#[test]
fn locked_whole_cycle_survives_wind_repairs_temporal_and_per_viewer_export() -> Result<()> {
    let doc: Value = serde_json::from_slice(SNOW)?;
    let ids = doc["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().into())
        .collect::<Vec<_>>();
    let factor = 0.74 / 0.78;
    let obj = edit_refine(&doc, &ids, &[RefineEdit::Scale { factor }])?;
    let mut a = parse(&doc)?;
    let mut c = parse(&obj)?;
    let b = parse(&edit_refine(
        &obj,
        &ids,
        &[RefineEdit::Lock { locked: false }],
    )?)?;
    let mut legacy = doc.clone();
    for row in legacy["emitters"].as_array_mut().unwrap() {
        row["output"]["config"]["scale"]["const"] = json!(0.74);
    }
    let expected = parse(&legacy)?;
    let rebased = edit_refine(
        &obj,
        &ids,
        &[
            RefineEdit::Lock { locked: false },
            RefineEdit::Lock { locked: true },
        ],
    )?;
    let relocked = parse(&rebased)?;
    let delta = b.sampling_delta(&relocked)?;
    assert!(delta.identical && delta.resized == 0 && delta.recolored == 0);
    let next = parse(&edit_refine(
        &rebased,
        &ids,
        &[RefineEdit::Scale { factor: 1.2 }],
    )?)?;
    assert!(next.sampling_delta(&b)?.identical);

    let locked = a.sampling_delta(&c)?;
    let open = a.sampling_delta(&b)?;
    eprintln!(
        "A {:?} B {:?} C {:?} unlocked {:?} locked {:?} vs legacy {:?}",
        a.lifetime_range(),
        b.lifetime_range(),
        c.lifetime_range(),
        open,
        locked,
        b.sampling_delta(&expected)?
    );
    assert!(
        locked.identical
            && locked.compared == 9138
            && locked.resized > 8500
            && locked.recolored == 0
    );
    assert!(open.moved > 0);
    assert!(b.sampling_delta(&expected)?.identical);
    let stats = c.finish_stats().unwrap();
    assert!(
        stats.locked && stats.before == a.lifetime_range().unwrap() && stats.after.upper <= 488
    );
    assert_eq!(
        c.cadence_report().unwrap().after.alive,
        stats.after.expected
    );
    for t in 0..320 {
        let row = c.frame(t)?;
        assert_eq!(
            c.load_profile().unwrap()[t as usize].commands,
            row.len() as u64
        );
        assert_eq!(
            c.lifetimes()[t as usize],
            row.iter()
                .map(|s| s.dust.max_age())
                .max()
                .unwrap_or_default()
        );
        for id in &ids {
            assert_eq!(
                c.layer_profile(id).unwrap()[t as usize].commands,
                row.iter().filter(|s| s.emitter == id).count() as u64
            );
        }
    }
    let policy = Policy {
        mode: Mode::Enforce,
        per_viewer: true,
        ..Policy::default()
    };
    for band in [Band::Near, Band::Middle, Band::Far] {
        a.set_output(&policy, band)?;
        c.set_output(&policy, band)?;
        assert!(a.sampling_delta(&c)?.identical);
    }
    Ok(())
}
#[test]
fn relocking_a_clipped_or_faded_reflow_restores_the_unclipped_material() -> Result<()> {
    for (scale, initial, final_size, expected) in [
        (1.3, json!({"fade":1}), 1., 1.3),
        (3.8, json!({"size":2}), 0.5, 1.9),
        (0.02, json!({"size":0.1}), 3., 0.06),
    ] {
        let mut doc = simple();
        doc["emitters"][0]["output"]["config"]["scale"]["const"] = json!(scale);
        let open = edit(
            &doc,
            json!([
                {"op":"lock","locked":false}, {"op":"base","look":initial}
            ]),
        )?;
        let frozen = edit(&open, json!([{"op":"lock","locked":true}]))?;
        let revised = edit(&frozen, json!([{"op":"base","look":{"size":final_size}}]))?;
        let mut hot = parse(&frozen)?;
        assert_eq!(hot.frame(0)?, parse(&open)?.frame(0)?);
        let cold = parse(&revised)?;
        assert!(hot.sampling_delta(&cold)?.identical);
        assert!(hot.try_refine_edit(
            &serde_json::to_vec(&frozen)?,
            &serde_json::to_vec(&revised)?
        )?);
        assert_eq!(hot.frame(0)?, cold.frame(0)?);
        for site in hot.frame(0)? {
            assert!((site.dust.scale - expected).abs() < 1e-9);
        }
        assert_eq!(hot.lifetime_range(), cold.lifetime_range());
    }
    Ok(())
}
#[test]
fn keys_paint_and_fade_change_only_new_dust_and_recharge_the_real_output() -> Result<()> {
    let src = simple();
    let doc = edit(
        &src,
        json!([
            {"op":"paint","dab":{"arc":0,"radius":0.1,"look":{"size":1.5,"tint":[1,0,0],"mix":1}}},
            {"op":"key","tick":0,"look":{"size":0.5}},{"op":"key","tick":20,"look":{"size":1.5}},
            {"op":"key","tick":39,"look":{"fade":1}}
        ]),
    )?;
    let a = parse(&src)?;
    let c = parse(&doc)?;
    let v = a.sampling_delta(&c)?;
    assert!(v.identical && v.resized > 200 && v.recolored > 35);
    assert_eq!((v.first_change, v.first_appearance), (None, Some(0)));
    for (tick, scale) in [(0, 0.75), (10, 1.5), (20, 2.25), (39, 0.01)] {
        let frame = c.frame(tick)?;
        let output = frame
            .iter()
            .enumerate()
            .position(|(i, _)| c.refined_arc(tick, i) == Some(0.))
            .unwrap();
        let d = frame[output].dust;
        assert_eq!(d.scale, scale);
        assert_eq!(d.color, if tick == 39 { [0.; 3] } else { [1., 0., 0.] });
        assert_eq!(frame.len(), 7);
    }
    assert!(c.refined_arc(100, 0).is_none());
    let artifact = pack::compile(&serde_json::to_vec(&doc)?, "test")?;
    let out = serde_json::to_value(&artifact)?;
    let commands = out["files"]
        .as_object()
        .unwrap()
        .values()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(commands.contains("scale:2.25"));
    assert_eq!(
        c.lifetime_range().unwrap().expected,
        c.layer_profile("stem")
            .unwrap()
            .iter()
            .map(|r| r.alive())
            .max()
            .unwrap()
    );
    assert!(c.preview_duration() > 40);
    assert_eq!(edit(&doc, json!([{"op":"reset"}]))?, src);
    Ok(())
}
#[test]
fn closed_seam_and_dense_mouse_events_do_not_multiply_the_ink() -> Result<()> {
    let d = Dab {
        arc: 0.99,
        radius: 0.1,
        hardness: 0.6,
        look: Look {
            size: 2.,
            ..Default::default()
        },
    };
    let mut r = Refine::default();
    for _ in 0..1000 {
        r.paint(d, true, false)?;
    }
    assert_eq!(r.marks.len(), 1);
    assert_eq!(r.local(0.02, true).size, 2.);
    assert_eq!(r.local(0.02, false).size, 1.);
    r.paint(Dab { arc: 0.01, ..d }, true, true)?;
    assert!(r.marks.is_empty());
    Ok(())
}
#[test]
fn readback_uses_finished_size_and_only_visible_projected_contours() -> Result<()> {
    let doc = simple();
    let small = parse(&doc)?;
    let large = parse(&edit(&doc, json!([{"op":"scale","factor":3}]))?)?;
    let cams = refine_cameras();
    let a = small.refine_views(&[], &cams)?;
    let b = large.refine_views(&[], &cams)?;
    assert_eq!(a.len(), 5);
    assert!(a[0].visible_births > 0 && a[0].mean_diameter_px > a[1].mean_diameter_px);
    assert!(a[0].mean_gap > b[0].mean_gap && a[0].longest_px > b[0].longest_px);
    assert!((a[0].mean_diameter_px * 3. - b[0].mean_diameter_px).abs() < 1e-8);
    assert!(large.refine_views(&["absent".into()], &cams).is_err());
    Ok(())
}
#[test]
fn interactive_finish_reuses_only_the_same_validated_sampler() -> Result<()> {
    let source = simple();
    let mut fx = parse(&source)?;
    let mut bytes = serde_json::to_vec(&source)?;
    let mut doc = source;
    let policy = Policy {
        mode: Mode::Enforce,
        per_viewer: true,
        ..Policy::default()
    };
    for size in [1.5, 0.75, 0.45, 1.1] {
        let next = edit(&doc, json!([{"op":"base","look":{"size":size}}]))?;
        let encoded = serde_json::to_vec(&next)?;
        assert!(fx.try_refine_edit(&bytes, &encoded)?);
        let mut full = parse(&next)?;
        assert_eq!(fx.lifetime_range(), full.lifetime_range());
        assert_eq!(
            fx.finish_stats().unwrap().before,
            full.finish_stats().unwrap().before
        );
        assert_eq!(fx.preview_duration(), full.preview_duration());
        fx.set_output(&policy, Band::Middle)?;
        full.set_output(&policy, Band::Middle)?;
        for t in 0..40 {
            assert_eq!(fx.frame(t)?, full.frame(t)?);
        }
        bytes = encoded;
        doc = next;
    }
    let mut conflict = edit(&doc, json!([{"op":"scale","factor":0.8}]))?;
    conflict["seed"] = json!(21);
    assert!(!fx.try_refine_edit(&bytes, &serde_json::to_vec(&conflict)?)?);
    let reflow = edit(&doc, json!([{"op":"lock","locked":false}]))?;
    assert!(!fx.try_refine_edit(&bytes, &serde_json::to_vec(&reflow)?)?);
    Ok(())
}
#[test]
fn reject_unbounded_or_out_of_scope_edits() {
    for cfg in [
        json!({"base":{"gain":9}}),
        json!({"marks":[{"arc":0,"radius":0,"look":{}}]}),
        json!({"keys":[{"tick":3,"look":{}},{"tick":3,"look":{}}]}),
        json!({"keys":[{"tick":40,"look":{}}]}),
        json!({"keys":[{"tick":2,"look":{"fade":-0.01}}]}),
        json!({"sweep":{"start":12,"end":12,"from":0,"to":1,"radius":0.1,"look":{}}}),
        json!({"sweep":{"start":12,"end":40,"from":0,"to":1,"radius":0.1,"look":{}}}),
        json!({"output":{}}),
    ] {
        let mut v = simple();
        v["emitters"][0]["refine"] = cfg;
        assert!(parse(&v).is_err());
    }
    let mut circle: Value =
        serde_json::from_slice(include_bytes!("../examples/ring.mcfx.json")).unwrap();
    circle["emitters"][0]["refine"] = json!({});
    assert!(parse(&circle).is_err());
}

#[test]
fn reverse_sweep_uses_absolute_time_and_can_be_removed_without_resampling() -> Result<()> {
    let original = simple();
    let doc = edit(
        &original,
        json!([{"op":"sweep","sweep":{"start":5,"end":25,"from":1,"to":0,
        "radius":0.16,"look":{"size":1.8,"tint":[1,0,0],"mix":1}}}]),
    )?;
    let fx = parse(&doc)?;
    let base = parse(&original)?;
    assert!(base.sampling_delta(&fx)?.identical);
    for (t, u) in [(25, 0.), (5, 1.), (15, 0.5)] {
        let frame = fx.frame(t)?;
        let i = frame
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.dust.scale.total_cmp(&b.1.dust.scale))
            .unwrap()
            .0;
        assert!((fx.refined_arc(t, i).unwrap() - u).abs() < 1e-4);
        assert!(frame[i].dust.color[1] < 0.001);
    }
    let reset = parse(&edit(&doc, json!([{"op":"sweep","sweep":null}]))?)?;
    let d = base.sampling_delta(&reset)?;
    assert!(d.identical && d.recolored == 0 && d.resized == 0);
    Ok(())
}
