use anyhow::Result;
use mcfx::effect::{
    Effect,
    component::{self as c, Timing},
    ride::edit,
};
use serde_json::{Value as V, json};
fn demo() -> V {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"demo",
 "timeline":{"duration_ticks":48,"loop":false},
 "emitters":[{"id":"tip","source":{"type":"generator","kind":"ring","settings":{"count":{"const":8},"radius":{"const":1.}}},
 "schedule":{"type":"repeating","start_tick":1,"end_tick":12,"interval_ticks":3},
 "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"keyframes":[{"tick":0,"value":0.2},{"tick":11,"value":1.3}]}}}}],
 "components":[{"id":"petal","layers":["tip"],"instances":[{"id":"mid","offset":[3.,0.,0.]},{"id":"far","offset":[6.,0.,0.]}]}]})
}
fn fx(d: &V) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
use c::motion;
fn near(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-7, "{a:?} != {b:?}")
    }
}
fn at(d: &V, t: u32) -> Result<Vec<[f64; 3]>> {
    Ok(motion::positions(&c::definitions(d)?[0], 48, &[t])?.remove(0))
}
#[test]
fn project_space_is_independent_of_local_cycles() -> Result<()> {
    let mut d = demo();
    c::set_timing(
        &mut d,
        "petal",
        None,
        Timing {
            to: Some(13),
            repeat: 3,
            ..Default::default()
        },
    )?;
    let rest = fx(&d)?;
    motion::set(
        &mut d,
        "petal",
        None,
        json!({"curve":"linear","keys":[{"tick":0},{"tick":46,"offset":[0,0,46]}]}),
    )?;
    let f = fx(&d)?;
    for t in 0..48 {
        let (a, b) = (rest.frame(t)?, f.frame(t)?);
        assert_eq!(a.len(), b.len());
        for (s, u) in a.iter().zip(&b) {
            let [x, y, z] = s.position;
            near(u.position, [x, y, z + f64::from(t.min(46))]);
        }
    }
    Ok(())
}
#[test]
fn per_copy_world_gesture_inverts_the_group_only() -> Result<()> {
    let mut d = demo();
    motion::set(
        &mut d,
        "petal",
        None,
        json!({"keys":[{"tick":0,"rotation":[15,90,30],"offset":[1,2,3],"scale":2,"form":"vee"}]}),
    )?;
    let a = at(&d, 4)?;
    motion::move_member(&mut d, "petal", 1, 4, [3., -1., 2.])?;
    let b = at(&d, 4)?;
    near(b[0], [1., 2., 3.]);
    near(b[1], [a[1][0] + 3., a[1][1] - 1., a[1][2] + 2.]);
    near(b[2], a[2]);
    let f = fx(&d)?;
    for (i, name) in ["tip", "mid_tip", "far_tip"].into_iter().enumerate() {
        let mut avg = [0.; 3];
        for s in f.frame(4)?.iter().filter(|s| s.emitter == name) {
            for (v, x) in avg.iter_mut().zip(s.position) {
                *v += x / 8.;
            }
        }
        near(b[i], avg);
    }
    Ok(())
}
#[test]
fn copy_uses_world_bearing_across_rotated_and_edge_on_parents() -> Result<()> {
    let mut d = demo();
    d["components"][0]["instances"][0]["motion"] =
        json!({"orient":"target","target":[7,0,12],"keys":[{"tick":0}]});
    for rot in [[0, 90, 0], [25, 30, -44], [22, -35, 142], [0, 0, 90]] {
        d["components"][0]["motion"] = json!({"keys":[{"tick":0,"rotation":rot,"scale":1.25}]});
        let r = motion::report(&c::definitions(&d)?[0], 48, &[0])?;
        let sample = &r["positions"][1]["samples"][0];
        let [x, _, z]: [f64; 3] = serde_json::from_value(sample["position"].clone())?;
        let [fx, _, fz]: [f64; 3] = serde_json::from_value(sample["forward"].clone())?;
        if rot[2] == 90 {
            // The tilted local X axis is vertical. Only a Z heading remains.
            assert!(fx.abs() < 1e-8 && fz > 0.);
        } else {
            assert!((fx * (12. - z) - fz * (7. - x)).abs() < 1e-8);
            assert!(fx * (7. - x) + fz * (12. - z) > 0.);
        }
    }
    Ok(())
}

#[test]
fn linked_starts_recompute_then_freeze_exactly() -> Result<()> {
    let mut d = demo();
    motion::link(
        &mut d,
        "petal",
        json!({"kind":"wave","direction":[1,0,0],"step":2}),
    )?;
    let start = |v: &V| {
        c::definitions(v).unwrap()[0].instances[0]
            .timing
            .unwrap()
            .start
    };
    assert_eq!(start(&d), 6);
    c::edit(&mut d, "petal", "mid", Some(json!({"offset":[4,0,0]})))?;
    assert_eq!(start(&d), 8);
    c::edit(&mut d, "petal", "mid", Some(json!({"locked":true})))?;
    assert_eq!(start(&d), 8);
    assert_eq!(d["components"][0]["instances"][0]["timing"]["start"], 8);
    let mut locked = d.clone();
    motion::link(&mut locked, "petal", V::Null)?;
    assert_eq!(start(&locked), 8);
    c::edit(&mut d, "petal", "mid", Some(json!({"locked":false})))?;
    assert!(c::edit(&mut d, "petal", "mid", Some(json!({"timing":{"start":2}}))).is_err());
    assert!(c::set_timing(&mut d, "petal", None, Timing::default()).is_err());
    let before = fx(&d)?;
    motion::link(&mut d, "petal", V::Null)?;
    let after = fx(&d)?;
    for t in 0..48 {
        assert_eq!(before.frame(t)?.len(), after.frame(t)?.len());
    }
    c::edit(&mut d, "petal", "mid", Some(json!({"offset":[5,0,0]})))?;
    assert_eq!(start(&d), 8);
    Ok(())
}
#[test]
fn every_layout_is_repeatable_and_bounded() -> Result<()> {
    for (form, _) in motion::FORMS {
        let mut d = demo();
        let k = json!({"tick":20,"form":form,"points":[[0,0,0],[0,2,0],[2,2,0]]});
        motion::set(
            &mut d,
            "petal",
            None,
            json!({"keys":[{"tick":0},k],"nearest":true,"seed":11}),
        )?;
        let p = at(&d, 20)?;
        assert_eq!(at(&d, 20)?, p);
        if form == "path" {
            near(p[1], [0., 2., 0.]);
            near(p[2], [2., 2., 0.]);
        }
        assert_eq!(fx(&d)?.counts.peak, 24);
    }
    Ok(())
}
#[test]
fn crossing_between_ticks_is_visible_in_swept_report() -> Result<()> {
    let mut d = demo();
    let mut single = c::definitions(&d)?.remove(0);
    single.instances[0].offset = [0.; 3];
    let r = motion::report(&single, 1, &[0])?;
    assert_eq!(r["overlap_risk"], true);
    assert_eq!(r["closest"]["tick"], 0.);
    single.instances[0].enabled = false;
    assert_eq!(motion::report(&single, 1, &[0])?["overlap_risk"], false);
    assert!(motion::sample_key(&single, 1, 0, 1).is_err());
    motion::set(
        &mut d,
        "petal",
        None,
        json!({"keys":[{"tick":0},{"tick":1,"form":"custom","points":[[0,0,0],[6,0,0],[3,0,0]]}]}),
    )?;
    let r = motion::report(&c::definitions(&d)?[0], 48, &[0, 1])?;
    assert_eq!(r["closest"]["distance"], 0.);
    assert_eq!(r["closest"]["tick"], 0.5);
    Ok(())
}
#[test]
fn ensemble_installs_with_new_ids_and_keeps_overrides() -> Result<()> {
    let mut d = demo();
    let edit: Vec<edit::Edit> = serde_json::from_value(json!([
       {"op":"component_key","id":"petal","key":{"tick":0,"form":"vee"}},
       {"op":"component_key","id":"petal","key":{"tick":15,"form":"line","spacing":2.5}},
       {"op":"link_sequence","id":"petal","plan":{"kind":"order","step":2}}]))?;
    d = edit::apply(&d, edit)?;
    let group = c::group_snapshot(&d, "petal")?;
    let mut target = demo();
    c::install(&mut target, "new", &group)?;
    assert_eq!(c::definitions(&target)?[1].instances.len(), 2);
    assert_eq!(
        motion::positions(&c::definitions(&target)?[1], 48, &[15])?[0],
        at(&d, 15)?
    );
    assert_eq!(
        fx(&target)?.counts.total,
        fx(&d)?.counts.total + fx(&demo())?.counts.total
    );
    Ok(())
}
#[test]
fn invalid_frames_leave_the_document_alone() {
    let mut d = demo();
    for m in [
        json!({"keys":[]}),
        json!({"keys":[{"tick":48}]}),
        json!({"keys":[{"tick":1},{"tick":1}]}),
        json!({"keys":[{"tick":0,"form":"path","points":[[0,0,0],[0,0,0]]}]}),
        json!({"keys":[{"tick":0,"scale":0}]}),
    ] {
        assert!(motion::set(&mut d, "petal", None, m).is_err());
        assert_eq!(d, demo());
    }
}

#[test]
fn missing_members_and_cleared_curves_are_safe_to_edit() -> Result<()> {
    let mut d = demo();
    c::edit(&mut d, "petal", "mid", Some(json!({"motion":null})))?;
    motion::edit_key(&mut d, "petal", Some("mid"), 0, Some(Default::default()))?;
    assert_eq!(
        d["components"][0]["instances"][0]["motion"]["keys"][0]["tick"],
        0
    );
    d["components"][0]
        .as_object_mut()
        .unwrap()
        .remove("instances");
    let before = d.clone();
    assert!(motion::edit_key(&mut d, "petal", Some("mid"), 0, None).is_err());
    assert_eq!(d, before);
    Ok(())
}

#[test]
fn temporal_ink_rotates_scales_and_keeps_the_copy_tint() -> Result<()> {
    let mut d = json!({"format":"mc-particle-effect","id":"ink","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"stem","schedule":{"type":"repeating","start_tick":1,"end_tick":39,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":0.8}}},
        "cadence":{"mode":"uniform","contour":0.3,"window":39,"alive_limit":488},
        "source":{"type":"generator","kind":"ink_stroke","settings":{"points":[[-1,0,0],[1,0,0]],"count":9,
        "style":{"colors":[[0,[1,0,0]],[1,[0.4,1,0]]]},"temporal":{"mode":"interleave","stable_color":false}}}}],
        "components":[{"id":"leaf","layers":["stem"],"motion":{"keys":[{"tick":0,"rotation":[0,90,0],"offset":[1,2,3],"scale":2}]},
        "instances":[{"id":"next","offset":[3,0,0],"yaw":90,"scale":2,"tint":[0,1,1]}]}]});
    for shift in [0, 1] {
        if shift == 1 {
            d["components"][0]["instances"][0]["timing"] = json!({"start":1});
        }
        let f = fx(&d)?;
        let mut positions = std::collections::BTreeSet::new();
        for t in 0..39 {
            let next = f.frame(t + shift)?;
            for s in f.frame(t)?.iter().filter(|s| s.emitter == "stem") {
                let twin = next
                    .iter()
                    .find(|p| p.emitter == "next_stem" && p.index == s.index)
                    .unwrap();
                near(s.position, [1., 2., s.position[2]]);
                near(twin.position, [1. - 2. * (3. - s.position[2]), 2., -3.]);
                assert_eq!(twin.dust.color[0], 0.);
                positions.insert((s.position[2] * 1e6).round() as i64);
            }
        }
        assert!(positions.len() > 9, "test requires actual temporal shifts");
    }
    Ok(())
}
