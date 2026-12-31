use anyhow::Result;
use mcfx::{
    color::Backdrop,
    effect::{
        Effect,
        cadence::screen::refine_cameras,
        stroke::palette::{Score, light::*},
    },
};
use serde_json::{Value, json};

fn sample() -> Value {
    let layers:Vec<_>=["stem","leaf","bud"].iter().enumerate().map(|(i,id)|{
        let y=2.+i as f64;
        json!({"id":id,"source":{"type":"generator","kind":"ink_stroke","settings":{
            "points":[[-1.,y,0.],[1.,y,0.]],"count":11}},
            "schedule":{"type":"repeating","start_tick":0,"end_tick":50,"interval_ticks":1},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[0.1,0.4,0.6]},"scale":{"const":0.5}}}})
    }).collect();
    json!({"format":"mc-particle-effect","id":"lantern","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":64,"loop":false},"emitters":layers})
}
fn fx(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn eq(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} {b}");
}

#[test]
fn published_follow_and_focus_example_lights_real_strokes_without_resampling() -> Result<()> {
    let mut doc: Value = serde_json::from_str(include_str!("../examples/maple80.mcfx.json"))?;
    let before = fx(&doc)?;
    let (_, section) = include_str!("../docs/EFFECT-SCHEMA.md")
        .split_once("`color_score.lighting`")
        .expect("lighting section");
    let (_, block) = section.split_once("```json\n").expect("JSON example");
    let (snippet, _) = block.split_once("```").expect("end of JSON");
    let fragment: Value = serde_json::from_str(snippet)?;
    doc["color_score"]["lighting"] = fragment["lighting"].clone();
    let after = fx(&doc)?;
    let delta = before.sampling_delta(&after)?;
    assert!(delta.identical && delta.output_resized == 0 && delta.output_recolored > 0);
    Ok(())
}

#[test]
fn moving_zones_and_antipodal_axes() {
    let p = Pose {
        center: [0.; 3],
        radius: 2.,
        length: 4.,
        feather: 0.5,
        ..Default::default()
    };
    let hit = |shape, q| p.coverage(shape, &[[-6., 0., 0.], [6., 0., 0.]], q);
    eq(hit(Shape::Sphere, [1.5, 0., 0.]), 0.5);
    eq(hit(Shape::Sphere, [1.5, 1.5, 0.]), 0.);
    eq(hit(Shape::Cylinder, [1.5, 1.5, 0.]), 0.5);
    eq(hit(Shape::Plane, [55., 0., 0.]), 1.);
    eq(hit(Shape::Plane, [0., 2., 0.]), 0.);
    eq(hit(Shape::Cone, [0., -0.1, 0.]), 0.);
    eq(hit(Shape::Cone, [0.5, 2., 0.]), 1.);
    eq(hit(Shape::Cone, [1.2, 2., 0.]), 0.);
    eq(hit(Shape::Path, [7.5, 0., 0.]), 0.5);
    eq(hit(Shape::Path, [6., 0., 2.]), 0.);
    let mut l = Light::default();
    l.key(10, p);
    l.key(
        30,
        Pose {
            axis: [0., -1., 0.],
            center: [4., 4., 0.],
            ..p
        },
    );
    let m = l.at(20);
    eq(m.axis[2].abs(), 1.);
    eq(m.center[0], 2.);
    l.key(30, Pose { amount: 0., ..p });
    assert_eq!(l.keys.len(), 2);
    eq(l.at(20).amount, 0.5);
    assert_eq!(l.at(1), l.pose);
}

#[test]
fn ordered_grade_is_rgb_only_and_fast_editor_matches_new_compile() -> Result<()> {
    let d = sample();
    let a = fx(&d)?;
    let mut e = d.clone();
    let solid = |id: &str, c: [f64; 3]| json!({"id":id,"shape":"all","grade":{"stops":[{"at":0,"color":c}]}});
    e["color_score"] = json!({"lighting":{"protect":["bud"],"layers":[solid("first",[1.,0.,0.]),
        solid("last",[0.,0.,1.])]}});
    let b = fx(&e)?;
    let delta = a.sampling_delta(&b)?;
    assert!(delta.identical && delta.output_resized == 0 && delta.output_recolored > 0);
    for t in 0..64 {
        for (x, y) in a.frame(t)?.iter().zip(b.frame(t)?) {
            assert_eq!(
                y.dust.color,
                if x.emitter == "bud" {
                    x.dust.color
                } else {
                    [0., 0., 1.]
                }
            );
        }
    }
    let mut preview = fx(&d)?;
    let mut prior = serde_json::to_vec(&d)?;
    for (solo, enabled) in [(true, true), (true, false), (false, true)] {
        e["color_score"]["lighting"]["layers"][0]["solo"] = json!(solo);
        e["color_score"]["lighting"]["layers"][0]["enabled"] = json!(enabled);
        let next = serde_json::to_vec(&e)?;
        assert!(preview.try_refine_edit(&prior, &next)?);
        prior = next;
        let check = fx(&e)?;
        for t in 0..64 {
            assert_eq!(preview.frame(t)?, check.frame(t)?);
        }
        let x = preview.frame(25)?;
        assert_eq!(
            x[0].dust.color,
            if solo && enabled {
                [1., 0., 0.]
            } else {
                [0., 0., 1.]
            }
        );
    }
    Ok(())
}

#[test]
fn follow_real_stroke_with_mask_and_preserve_roles() -> Result<()> {
    let mut d = sample();
    d["focus"] = json!({"cues":[
        {"emitter":"leaf","role":"contour","start":0,"end":64},
        {"emitter":"bud","role":"decoration","allow":true,"start":0,"end":64}]});
    let old = fx(&d)?;
    d["color_score"] = json!({"lighting":{"layers":[{"id":"pool","follow":{"layer":"stem","arc":0.5},
        "pose":{"center":[0,0,0],"radius":4,"feather":0},"mask":[[0,0],[0.4,0],[0.6,1],[1,1]],
        "grade":{"stops":[{"at":0,"color":[1,0,0]}]}}]}});
    let b = fx(&d)?;
    let stack = Score::read(&d)?.lighting.unwrap();
    let l = &stack.layers[0];
    assert_eq!(
        l.world(&b, 30).unwrap().center,
        b.stroke_anchor("stem", 30, 0.5).unwrap()
    );
    let mut changed = 0;
    for (i, (a, c)) in old.frame(30)?.iter().zip(b.frame(30)?).enumerate() {
        if a.emitter != "stem" || b.refined_arc(30, i).unwrap() <= 0.4 {
            assert_eq!(a, &c);
        } else if a.dust.color != c.dust.color {
            changed += 1;
        }
    }
    assert!(changed > 0);
    d["color_score"]["lighting"]["respect_roles"] = json!(false);
    d["color_score"]["lighting"]["layers"][0]["role"] = json!("contour");
    let unprotected = fx(&d)?;
    assert!(
        old.frame(30)?
            .iter()
            .zip(unprotected.frame(30)?)
            .any(|(a, b)| a != &b && a.emitter == "leaf")
    );
    Ok(())
}
#[test]
fn attention_handoff_reaches_both_subjects_and_fades_ground() {
    use mcfx::effect::focus::Role;
    let mut a = Attention {
        enabled: true,
        ..Default::default()
    };
    assert_eq!(a.weights(10, "bud", Some(Role::Subject)), [1., 0.]);
    assert_eq!(a.weights(10, "bud", None), [0.; 2]);
    for (tick, id, amount) in [(10, "bud", 1.), (30, "leaf", 1.), (50, "leaf", 0.)] {
        a.put(FocusKey {
            tick,
            subjects: vec![id.into()],
            amount,
            smooth: true,
        });
    }
    assert_eq!(a.weights(9, "bud", None), [0.; 2]);
    assert_eq!(a.weights(10, "bud", None), [1., 0.]);
    assert_eq!(a.weights(20, "bud", None), [0.5; 2]);
    assert_eq!(a.weights(30, "leaf", None), [1., 0.]);
    assert_eq!(a.weights(40, "stem", None), [0., 0.5]);
    assert_eq!(a.weights(50, "stem", None), [0.; 2]);
}
#[test]
fn missing_reference_timing_and_invalid_masks_do_not_change_preview() -> Result<()> {
    let d = sample();
    let mut a = fx(&d)?;
    let original = serde_json::to_vec(&d)?;
    for l in [
        json!({"layers":["no"]}),
        json!({"mask":[[0.2,0],[0.1,1]]}),
        json!({"shape":"path","route":[[0,0,0],[0,0,0]]}),
        json!({"pose":{"axis":[0,0,0]}}),
        json!({"pose":{"radius":0}}),
        json!({"keys":[{"tick":64,"pose":{}}]}),
        json!({"follow":{"layer":"no","arc":0.3}}),
        json!({"grade":{"stops":[{"at":0,"color":"missing"}]}}),
    ] {
        let mut q = d.clone();
        q["color_score"] = json!({"lighting":{"layers":[l]}});
        assert!(fx(&q).is_err());
        assert!(
            a.try_refine_edit(&original, &serde_json::to_vec(&q)?)
                .is_err()
        );
    }
    let b = fx(&d)?;
    assert_eq!(a.frame(30)?, b.frame(30)?);
    Ok(())
}
#[test]
fn segmented_audit_preserves_silent_gaps_and_multiple_views() -> Result<()> {
    let mut d = sample();
    let a = fx(&d)?;
    let views = refine_cameras();
    let s = a.light_audit(&["leaf".into()], &views, Backdrop::Ink, 8)?;
    assert_eq!(s.views.len(), 5);
    for v in &s.views {
        assert!(!v.windows.is_empty());
        assert_eq!(
            v.frames.len(),
            v.windows.iter().map(|w| w.frames).sum::<usize>()
        );
        for w in &v.windows {
            assert!(w.mean <= w.worst.risk + 1e-8 && (w.start..w.end).contains(&w.worst.tick));
            assert_eq!(w.worst.layer, "leaf");
        }
    }
    d["color_score"] =
        json!({"lighting":{"layers":[{"shape":"all","grade":{"tone":{"lightness":-1}}}]}});
    let b = fx(&d)?;
    let dark = b.light_audit(&["leaf".into()], &views, Backdrop::Ink, 8)?;
    assert!(
        dark.views[0].summary.as_ref().unwrap().mean > s.views[0].summary.as_ref().unwrap().mean
    );
    assert!(a.light_audit(&[], &views, Backdrop::Ink, 0).is_err());
    Ok(())
}

#[test]
fn watch_is_an_arc_and_a_time_window_not_a_change_to_paint() -> Result<()> {
    let mut doc = sample();
    let a = fx(&doc)?;
    let w = json!({"layer":"leaf","arc":[0.36,0.64],"start":5,"pin":11,"end":19,"tolerance":0.01});
    doc["color_score"] = json!({"lighting":{"watches":[w]}});
    let b = fx(&doc)?;
    let delta = a.sampling_delta(&b)?;
    assert!(delta.identical && delta.output_recolored == 0 && delta.output_resized == 0);
    let check = &b.light_watches()[0];
    let ids = [String::from("leaf")];
    let cams = refine_cameras();
    let full = b.light_audit(&ids, &cams, Backdrop::Ink, 10)?;
    let local = b.local_light_audit(&ids, &cams, Backdrop::Ink, 10, Some(check))?;
    for (v, g) in local.views.iter().zip(&full.views) {
        assert!(v.frames.iter().map(|f| f.tick).eq(5..19));
        let mid = &v.frames[6];
        assert!(mid.measured() && mid.support < g.frames[11].support);
        assert_eq!(mid.loss(mid), Some(0.));
    }
    for (field, value) in [
        ("layer", json!("unknown")),
        ("arc", json!([0.7, 0.3])),
        ("pin", json!(19)),
        ("end", json!(65)),
        ("tolerance", json!(-0.1)),
    ] {
        let mut invalid = doc.clone();
        invalid["color_score"]["lighting"]["watches"][0][field] = value;
        assert!(fx(&invalid).is_err(), "{field}");
    }
    Ok(())
}

#[test]
fn protected_grade_is_local_and_preserves_knots_stops_and_sampling() -> Result<()> {
    use mcfx::effect::stroke::palette::{GradePatch, GradeTarget, Tone};
    let mut d = sample();
    d["color_score"] = json!({"lighting":{"layers":[{"id":"beam","shape":"all","grade":{
        "stops":[{"at":0.,"color":[0.2,0.3,0.6]}],"keys":[{"tick":4,"smooth":false,"tone":{"warmth":0.11}},{"tick":39,"tone":{"warmth":0.32}}]
    }}]}});
    let delta = Tone {
        lightness: 0.08,
        ..Tone::default()
    };
    let e = GradePatch::guard_light(&d, "beam", delta, &[17, 23], 0., 6)?;
    GradeTarget::Light("beam".into()).check(&d, &e)?;
    let old = Score::read(&d)?.lighting.unwrap().layers.remove(0).grade;
    let next = Score::read(&e)?.lighting.unwrap().layers.remove(0).grade;
    assert_eq!(old.stops, next.stops);
    for k in old.keys {
        assert!(
            next.keys
                .iter()
                .any(|n| n.tick == k.tick && n.smooth == k.smooth)
        );
    }
    for t in [11, 17, 19, 23, 26] {
        eq(next.at(t).lightness, 0.);
    }
    for t in [0, 4, 39] {
        eq(next.at(t).lightness, 0.08);
    }
    let diff = fx(&d)?.sampling_delta(&fx(&e)?)?;
    assert!(diff.identical && diff.output_resized == 0 && diff.output_recolored > 0);
    for points in [vec![], vec![0], vec![13, 12], vec![23, 23], vec![64]] {
        assert!(GradePatch::guard_light(&d, "beam", delta, &points, 0., 6).is_err());
    }
    Ok(())
}
