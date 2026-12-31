//! Small, analytic fixtures. The full works and exposure limits live in art83.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    ride::{
        self,
        edit::{self, Edit},
    },
};
use serde_json::{Value, json};

type Point = [f64; 3];
const ZERO: Point = [0.; 3];
const X: Point = [1., 0., 0.];
const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];

fn base() -> Value {
    let layer = |id: &str| {
        json!({"id":id,"source":{"type":"points","points":[{"position":ZERO}]},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":12,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,0.4,0.1]},"scale":{"const":0.53}}}})
    };
    json!({"format":"mc-particle-effect","id":"pool","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":12,"loop":false}, "emitters":[layer("a"),layer("b")]})
}
fn track(id: &str, keys: &[(u32, Point)], layers: &[&str]) -> Value {
    let keys = keys
        .iter()
        .map(|(t, p)| json!({"tick":t,"value":p}))
        .collect::<Vec<_>>();
    let members = layers
        .iter()
        .map(|l| json!({"layer":l}))
        .collect::<Vec<_>>();
    json!({"id":id,"keys":keys,"members":members})
}
fn with_response() -> Value {
    let mut doc = base();
    doc["rides"] = json!([track(
        "line",
        &[
            (0, [0., 2., 0.]),
            (1, [0., 1.8, 0.]),
            (2, [0., -0.2, 0.]),
            (3, [0., 0.8, 0.]),
            (5, [0., 0.8, 0.]),
            (7, [2., 0.8, 0.]),
            (10, [2., 0.8, 0.])
        ],
        &["a"]
    )]);
    doc["responses"] =
        json!([{"id":"splash","source":"line","target":"b","kind":"touch","at":2,"anchor":ZERO}]);
    doc
}
fn compile(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
fn close(a: Point, b: Point) {
    assert!(
        a.into_iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9),
        "{a:?} != {b:?}"
    );
}
fn dot(a: Point, b: Point) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn reject(doc: &Value, patches: &[(&str, Value)]) {
    for (path, value) in patches {
        let mut invalid = doc.clone();
        *invalid
            .pointer_mut(path)
            .unwrap_or_else(|| panic!("bad test path {path}")) = value.clone();
        assert!(
            ride::inspect(&invalid).is_err(),
            "accepted {path} = {value}"
        );
        assert!(compile(&invalid).is_err(), "compiled {path} = {value}");
    }
}

#[test]
fn children_can_precede_parents_and_delay_is_per_member() -> Result<()> {
    let mut doc = base();
    let mut root = track("root", &[(0, [1., 2., 0.]), (11, [1., 2., 11.])], &[]);
    root["orient"] = json!(true);
    let mut child = track("child", &[(0, [2., 1., -1.]), (11, [2., 1., -1.])], &[]);
    child["parent"] = json!("root");
    let mut tip = track("tip", &[(0, [0., 0., -1.]), (11, [0., 0., -1.])], &[]);
    tip["parent"] = json!("child");
    tip["members"] = json!([{"layer":"a","delay":2,"offset":[1,2,3]},
        {"layer":"b","rotate":false,"offset":[1,2,3]}]);
    doc["rides"] = json!([tip, child, root]);
    let fx = compile(&doc)?;
    let plan = ride::inspect(&doc)?;
    for t in 0_u32..12 {
        // Local x maps to +Z, local z to -X. Only a inherits this orientation.
        close(
            plan.position("tip", t).unwrap(),
            [3., 3., f64::from(t) + 2.],
        );
        close(
            fx.layer_map("a", t).unwrap().point(ZERO),
            [0., 5., f64::from(t.saturating_sub(2)) + 3.],
        );
        close(
            fx.layer_map("b", t).unwrap().point(ZERO),
            [4., 5., f64::from(t) + 5.],
        );
    }
    let mut cycle = doc.clone();
    cycle["rides"][2]["parent"] = json!("tip");
    assert!(ride::inspect(&cycle).is_err());
    reject(
        &doc,
        &[
            ("/rides/0/parent", json!("missing")),
            ("/rides/0/parent", json!("tip")),
            ("/rides/2/id", json!("child")),
            ("/rides/0/members/0/layer", json!("b")),
            ("/rides/1/members", json!([{"layer":"a"}])),
            ("/rides/0/members/0/layer", json!("orphan")),
        ],
    );
    Ok(())
}

#[test]
fn equal_distance_and_a_stable_basis_through_vertical_tangents_and_holds() -> Result<()> {
    let mut doc = base();
    // A duplicate point and very uneven authored times. The three lengths
    // are 4, 3, 4, so equal-distance playback must advance one block per tick.
    let mut line = track(
        "line",
        &[
            (0, ZERO),
            (1, [0., 4., 0.]),
            (2, [0., 4., 0.]),
            (3, [3., 4., 0.]),
            (11, [3., 4., 4.]),
        ],
        &["a"],
    );
    line["uniform"] = json!(true);
    line["orient"] = json!(true);
    line["bank"] = json!(30.);
    let mut turn = track(
        "returning",
        &[(0, ZERO), (2, Y), (4, Y), (8, ZERO), (11, Y)],
        &["b"],
    );
    turn["orient"] = json!(true);
    doc["rides"] = json!([line, turn]);
    let fx = compile(&doc)?;
    for t in 0_u32..12 {
        let expect = [
            f64::from(t.saturating_sub(4).min(3)),
            f64::from(t.min(4)),
            f64::from(t.saturating_sub(7)),
        ];
        close(fx.layer_map("a", t).unwrap().point(ZERO), expect);
        for id in ["a", "b"] {
            let m = fx.layer_map(id, t).unwrap();
            let [x, y, z] = [X, Y, Z].map(|v| m.vector(v));
            for v in [x, y, z] {
                assert!((dot(v, v) - 1.).abs() < 1e-9);
            }
            assert!(dot(x, y).abs() < 1e-9);
            close(
                [
                    x[1] * y[2] - x[2] * y[1],
                    x[2] * y[0] - x[0] * y[2],
                    x[0] * y[1] - x[1] * y[0],
                ],
                z,
            );
            close(
                m.local(m.point([0.2, 0.4, -0.1])).unwrap(),
                [0.2, 0.4, -0.1],
            );
        }
    }
    for (t, forward) in [(1, Y), (6, X), (9, Z)] {
        close(fx.layer_map("a", t).unwrap().vector(X), forward);
    }
    Ok(())
}

#[test]
fn baking_a_bank_with_local_rotation_and_nonuniform_scale_preserves_every_site() -> Result<()> {
    let mut doc = base();
    let mut line = track(
        "line",
        &[
            (0, ZERO),
            (3, [0., 0., 3.]),
            (7, [0., 4., 3.]),
            (11, [2., 6., 1.]),
        ],
        &["a"],
    );
    line["members"][0] = json!({"layer":"a","delay":1,"offset":[0.7,-0.5,0.3]});
    line["orient"] = json!(true);
    line["bank"] = json!(27.);
    doc["rides"] = json!([line]);
    doc["emitters"][0]["source"]["points"] =
        json!([{"position":ZERO},{"position":X},{"position":Y},{"position":Z}]);
    doc["emitters"][0]["transform"] = json!({
        "translation":{"keyframes":[{"tick":0,"value":[0.3,-0.7,0.6],"easing":"smooth"},{"tick":11,"value":[-1,0,0.5]}]},
        "rotation_deg":{"keyframes":[{"tick":0,"value":ZERO},{"tick":4,"value":[36,22,8]},{"tick":11,"value":[-20,55,240]}]},
        "scale":{"const":[0.77,1.3,0.86]}
    });
    let before = compile(&doc)?;
    assert!(
        edit::apply(
            &doc,
            vec![Edit::RemoveTrack {
                track: "line".into()
            }]
        )
        .is_err()
    );
    let detached = edit::apply(
        &doc,
        vec![
            Edit::Detach {
                layer: "a".into(),
                bake: true,
            },
            Edit::RemoveTrack {
                track: "line".into(),
            },
        ],
    )?;
    assert_eq!(detached["rides"], json!([]));
    assert_eq!(
        doc["emitters"][0]["transform"]["scale"],
        detached["emitters"][0]["transform"]["scale"]
    );
    let after = compile(&detached)?;
    for t in 0..12 {
        let points = before.frame(t)?;
        let baked = after.frame(t)?;
        assert_eq!((points.len(), baked.len()), (5, 5));
        for (a, b) in points.iter().zip(baked) {
            assert_eq!((a.emitter, a.index, a.dust), (b.emitter, b.index, b.dust));
            close(a.position, b.position);
        }
    }
    Ok(())
}

#[test]
fn moving_spheres_detect_both_crossings_inside_one_tick_and_rearm() -> Result<()> {
    // Neither endpoint is inside the moving sphere. Both centres move,
    // so using only the sphere centre at the end of a tick gives a wrong hit.
    let mut doc = base();
    let sweep = |id: &str, side: f64| {
        let keys = (0..=5)
            .map(|i| (i, [if i % 2 == 0 { -side } else { side }, 1., 0.]))
            .collect::<Vec<_>>();
        track(id, &keys, &[])
    };
    doc["rides"] = json!([sweep("line", 2.), sweep("goal", -2.)]);
    let event = |kind: &str, target: &str| {
        json!({"id":kind,"source":"line","target":target,"kind":kind,"other":"goal",
        "radius":1.,"anchor":ZERO,"at":2})
    };
    doc["responses"] = json!([event("enter", "a"), event("exit", "b")]);
    for e in doc["emitters"].as_array_mut().unwrap() {
        e["schedule"] = json!({"type":"once","at_tick":2});
    }
    let plan = ride::inspect(&doc)?;
    let frame = compile(&doc)?;
    let points = frame.frame(1)?;
    assert_eq!(points.len(), 2);
    for (i, part, x) in [(0, 0.375, -0.5), (1, 0.625, 0.5)] {
        let cue = &plan.cues[i];
        assert_eq!(cue.detected, 5);
        let hit = cue.contact.unwrap();
        assert_eq!(hit.tick, 1);
        assert!((hit.fraction - part).abs() < 1e-10);
        close(hit.position, [x, 1., 0.]);
        close(points[i].position, hit.position);
    }
    for cue in doc["responses"].as_array_mut().unwrap() {
        cue["margin"] = json!(0.15);
        cue["cooldown"] = json!(2);
        cue["occurrence"] = json!(1);
        cue["from"] = json!(1);
        cue["until"] = json!(5);
    }
    let plan = ride::inspect(&doc)?;
    for cue in plan.cues {
        assert_eq!(cue.detected, 2, "{}", cue.id);
        assert_eq!(cue.start, Some(3));
        assert!(!cue.clipped && cue.active);
    }
    Ok(())
}

#[test]
fn exit_at_the_tick_boundary_is_counted_once() -> Result<()> {
    let mut doc = with_response();
    doc["rides"][0] = track("line", &[(0, ZERO), (2, [2., 0., 0.])], &["a"]);
    doc["responses"][0]["kind"] = json!("exit");
    let plan = ride::inspect(&doc)?;
    assert_eq!(plan.cues[0].detected, 1);
    let hit = plan.cues[0].contact.unwrap();
    assert_eq!(hit.tick, 1);
    assert_eq!(hit.fraction, 1.);
    Ok(())
}

#[test]
fn water_speed_arrival_and_end_observe_different_instants() -> Result<()> {
    let mut doc = with_response();
    for (kind, threshold, tick, fraction) in [
        ("touch", 0., 2, 0.9),
        ("leave", 0., 3, 0.2),
        ("speed", 1.6, 2, 1.),
        ("arrive", 0., 7, 1.),
        ("end", 0., 10, 1.),
    ] {
        doc["responses"][0]["kind"] = json!(kind);
        doc["responses"][0]["level"] = json!(threshold);
        let cue = ride::inspect(&doc)?.cues.remove(0);
        assert_eq!(cue.detected, 1, "{kind}");
        let hit = cue.contact.unwrap();
        assert_eq!(hit.tick, tick, "{kind}");
        assert!((hit.fraction - fraction).abs() < 1e-9, "{kind}");
    }
    Ok(())
}

#[test]
fn moving_a_clip_preserves_phase_and_easing_at_both_crop_edges() -> Result<()> {
    let mut doc = with_response();
    doc["emitters"][1]["schedule"] =
        json!({"type":"repeating","start_tick":1,"end_tick":12,"interval_ticks":3});
    doc["emitters"][1]["transform"] = json!({"translation":{"keyframes":[
        {"tick":0,"value":ZERO,"easing":"smooth"},{"tick":11,"value":[6,1,2]}]}});
    doc["emitters"][1]["output"]["config"] = json!({
        "scale":{"keyframes":[{"tick":0,"value":0.16,"easing":"ease_in"},{"tick":11,"value":1.3}]},
        "color":{"keyframes":[{"tick":0,"value":[1,0,0],"easing":"ease_out"},{"tick":11,"value":[0,1,1]}]}
    });
    let original = compile(&doc)?;
    // The source emits at 1, 4, 7, 10. Cropping at tick zero cannot reset phase.
    for (at, delay, shift, expected) in [
        (7, 0, -5, vec![2, 5]),
        (0, 2, 4, vec![5, 8, 11]),
        (0, 10, 12, vec![]),
    ] {
        doc["responses"][0]["at"] = json!(at);
        doc["responses"][0]["delay"] = json!(delay);
        let moved = compile(&doc)?;
        let cue = ride::inspect(&doc)?.cues.remove(0);
        assert_eq!(cue.start, Some(2 + delay));
        assert!(cue.clipped);
        assert_eq!(cue.active, !expected.is_empty());
        let mut ticks = vec![];
        for t in 0..12 {
            for site in moved.frame(t)?.iter().filter(|p| p.emitter == "b") {
                ticks.push(t);
                let source = (t as i32 - shift) as u32;
                let frame = original.frame(source)?;
                let old = frame.iter().find(|p| p.emitter == "b").unwrap();
                close(site.position, old.position);
                assert_eq!(site.dust, old.dust);
            }
        }
        assert_eq!(ticks, expected);
    }
    Ok(())
}

#[test]
fn new_response_anchors_use_the_position_at_the_reference_tick() -> Result<()> {
    let mut doc = with_response();
    let layer = &mut doc["emitters"][1];
    close(edit::translation_at(layer, 6, 12)?, ZERO);
    layer["transform"] = json!({"translation":{"const":[2.12,0.87,0.56]}});
    close(edit::translation_at(layer, 6, 12)?, [2.12, 0.87, 0.56]);
    layer["transform"]["translation"] = json!({"keyframes":[
        {"tick":2,"value":[1,2,-1],"easing":"ease_in"},
        {"tick":10,"value":[5,10,3]}
    ]});
    layer["schedule"] = json!({"type":"once","at_tick":6});
    // Halfway through an accelerating segment, only a quarter of the offset applies.
    let anchor = edit::translation_at(layer, 6, 12)?;
    close(anchor, [2., 4., 0.]);
    assert!(edit::translation_at(layer, 12, 12).is_err());
    doc["responses"][0]["at"] = json!(6);
    doc["responses"][0]["anchor"] = json!(anchor);
    let fx = compile(&doc)?;
    let sites = fx.frame(2)?;
    close(
        sites.iter().find(|s| s.emitter == "b").unwrap().position,
        ZERO,
    );
    Ok(())
}

#[test]
fn inheritance_starts_after_delay_at_the_swept_contact() -> Result<()> {
    let mut doc = with_response();
    doc["emitters"][1]["transform"] = json!({"translation":{"const":[2,1,0]}});
    doc["responses"][0]["anchor"] = json!([2, 1, 0]);
    doc["responses"][0]["velocity"] = json!(0.5);
    doc["responses"][0]["delay"] = json!(1);
    doc["emitters"][1]["schedule"] =
        json!({"type":"repeating","start_tick":2,"end_tick":10,"interval_ticks":1});
    let fx = compile(&doc)?;
    assert!(fx.frame(2)?.iter().all(|s| s.emitter != "b"));
    for t in 3..11 {
        let frame = fx.frame(t)?;
        let b = frame.iter().find(|s| s.emitter == "b").unwrap();
        close(b.position, [0., -f64::from(t - 3), 0.]);
    }
    Ok(())
}

#[test]
fn invalid_bindings_ranges_and_unbounded_plans_are_rejected() -> Result<()> {
    let mut doc = with_response();
    compile(&doc)?;
    reject(
        &doc,
        &[
            ("/rides/0/keys/1/tick", json!(0)),
            ("/rides/0/keys/6/tick", json!(12)),
            ("/rides/0/keys/1/value", json!([0, 1000001, 0])),
            ("/rides/0/keys", json!([])),
            ("/rides/0/members", json!([{"layer":"a","delay":12}])),
            (
                "/rides/0/members",
                json!([{"layer":"a","offset":[0,0,-1e7]}]),
            ),
            ("/responses/0/source", json!("absent")),
            ("/responses/0/target", json!("missing")),
            ("/responses/0/target", json!("a")),
            ("/responses/0/id", json!("line")),
            ("/responses/0/at", json!(12)),
            ("/responses/0/anchor", json!([1e7, 0, 0])),
            ("/responses/0/kind", json!("unexpected")),
        ],
    );
    for (key, value) in [
        ("delay", json!(12)),
        ("from", json!(12)),
        ("until", json!(0)),
        ("until", json!(13)),
        ("occurrence", json!(128)),
        ("cooldown", json!(13)),
        ("velocity", json!(4.01)),
        ("radius", json!(0)),
        ("margin", json!(-1)),
        ("level", json!(1.1e6)),
        ("other", json!("line")),
    ] {
        let mut invalid = doc.clone();
        invalid["responses"][0][key] = value;
        assert!(ride::inspect(&invalid).is_err(), "accepted invalid {key}");
    }
    let mut duplicate = doc["responses"][0].clone();
    duplicate["id"] = json!("second");
    doc["responses"].as_array_mut().unwrap().push(duplicate);
    assert!(ride::inspect(&doc).is_err());
    doc["responses"].as_array_mut().unwrap().pop();
    doc["responses"][0]["kind"] = json!("speed");
    assert!(ride::inspect(&doc).is_err());
    doc["responses"][0]["kind"] = json!("enter");
    doc["responses"][0]["other"] = json!("line");
    assert!(ride::inspect(&doc).is_err());

    let mut big = base();
    big["timeline"]["duration_ticks"] = json!(72000);
    big["rides"] = Value::Array(
        (0..14)
            .map(|i| track(&format!("f{i}"), &[(0, ZERO), (11, X)], &[]))
            .collect(),
    );
    assert!(ride::inspect(&big).is_err());
    Ok(())
}
