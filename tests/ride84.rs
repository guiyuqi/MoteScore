//! Authoring-clock tests. Physical crossings are deliberately independent of pulse selection.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    ride::{self, edit, visibility},
};
use serde_json::{Value as V, json};
fn sample() -> V {
    let layer = |id: &str| {
        json!({"id":id,"source":{"type":"points","points":[{"position":[1,0,0]},{"position":[0,1,0]}]},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":6,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,0.4,0.2]},"scale":{"const":0.6}}}})
    };
    let mut s = json!({"format":"mc-particle-effect","id":"waves","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":18,"loop":false},"emitters":[layer("tip"),layer("ring")],
        "rides":[{"id":"skip","members":[{"layer":"tip"}],
         "keys":[{"tick":0,"value":[0,2,0]},{"tick":3,"value":[1,1,0]},{"tick":5,"value":[2,2,0]},
                 {"tick":7,"value":[3,1,0]},{"tick":9,"value":[4,2,0]},{"tick":11,"value":[5,1,0]}]}],
        "responses":[{"id":"drops","source":"skip","target":"ring","at":0,"anchor":[0,0,0],
                      "socket":{"layer":"tip","offset":[0,-1,0]},"repeat":{"edits":[{"key":"k7","transform":{"scale":2,"tint":[1,0.5,1]}}]}}]});
    s["emitters"][0]["schedule"]["end_tick"] = json!(18);
    s
}
fn parse(d: &V) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn ticks(f: &Effect) -> Vec<u32> {
    f.ride_plan
        .instances
        .iter()
        .filter(|i| i.active)
        .map(|i| i.contact.tick)
        .collect()
}
#[test]
fn subject_continues_flying_and_overlapping_circles_do_not_move_with_it() -> Result<()> {
    let fx = parse(&sample())?;
    assert_eq!(ticks(&fx), [3, 7, 11]);
    assert_eq!(fx.counts.total, 72);
    let row = fx.frame(7)?;
    let hits: Vec<_> = row.iter().filter(|s| s.emitter == "ring").collect();
    assert_eq!(hits.len(), 4);
    assert_eq!(hits[0].position, [2., 0., 0.]);
    assert_eq!(hits[2].position, [5., 0., 0.]);
    assert_eq!(hits[2].dust.color, [1., 0.2, 0.2]);
    assert!(fx.ride_plan.owns("drops", 2, 7, hits[2].index));
    assert!(!fx.ride_plan.owns("drops", 2, 7, hits[0].index));
    assert_eq!(
        fx.frame(8)?.iter().filter(|s| s.emitter == "ring").count(),
        4
    );
    assert_eq!(
        fx.frame(9)?.iter().filter(|s| s.emitter == "ring").count(),
        2
    );
    Ok(())
}
#[test]
fn retime_and_remove_keep_the_middle_accent() -> Result<()> {
    let ops = serde_json::from_value(json!([{"op":"remove_key","track":"skip","tick":3},
        {"op":"retime","track":"skip","tick":7,"to":8}]))?;
    let d = edit::apply(&sample(), ops)?;
    let fx = parse(&d)?;
    assert_eq!(ticks(&fx), [8, 11]);
    let a = &fx.ride_plan.instances;
    assert_eq!((&*a[0].key, a[0].scale, a[1].scale), ("k7", 2., 1.));
    let mut gone = d;
    gone["rides"][0]["keys"][2]["value"][1] = json!(3);
    assert_eq!(parse(&gone)?.ride_plan.missing[0].1, "k7");
    Ok(())
}
#[test]
fn multiple_cycles_on_a_single_segment_do_not_steal_edits() -> Result<()> {
    let mut d = sample();
    d["rides"][0]["keys"] = json!([{"tick":0,"value":[0,2,0]},{"tick":12,"value":[6,2,0]}]);
    d["emitters"][0]["transform"] = json!({"translation":{"keyframes":[{"tick":0,"value":[0,0,0]},
        {"tick":3,"value":[0,-1,0]},{"tick":4,"value":[0,0,0]},{"tick":7,"value":[0,-1,0]},{"tick":9,"value":[0,0,0]},{"tick":11,"value":[0,-1,0]}]}});
    d["responses"][0]["repeat"]["edits"][0]["key"] = json!("k12_t7");
    assert_eq!(ticks(&parse(&d)?), [3, 7, 11]);
    d["emitters"][0]["transform"]["translation"]["keyframes"][1]["value"][1] = json!(0);
    let fx = parse(&d)?;
    assert_eq!(ticks(&fx), [7, 11]);
    assert_eq!(fx.ride_plan.instances[0].scale, 2.);
    assert_eq!(fx.ride_plan.instances[1].scale, 1.);
    Ok(())
}
#[test]
fn sparse_and_merged_rules_keep_the_same_raw_contacts() -> Result<()> {
    let mut d = sample();
    for (cfg, expected) in [
        (json!({"every":2}), vec![3, 11]),
        (json!({"max":1}), vec![3]),
        (json!({"merge":2.5,"window":4}), vec![3, 11]),
        (json!({"edits":[{"key":"k7","muted":true}]}), vec![3, 11]),
    ] {
        d["responses"][0]["repeat"] = cfg;
        let fx = parse(&d)?;
        assert_eq!(ticks(&fx), expected);
        assert_eq!(fx.ride_plan.cues[0].detected, 3);
    }
    Ok(())
}
#[test]
fn protect_contact_before_leadin_even_across_rules() -> Result<()> {
    let mut d = sample();
    d["responses"][0]["at"] = json!(2);
    let mut r = d["responses"][0].clone();
    r["id"] = json!("spray");
    r["target"] = json!("foam");
    let mut e = d["emitters"][1].clone();
    e["id"] = json!("foam");
    d["emitters"].as_array_mut().unwrap().push(e);
    d["responses"].as_array_mut().unwrap().push(r);
    d["event_budget"] = json!({"peak":2,"total":6});
    let fx = parse(&d)?;
    for t in 0..18 {
        assert_eq!(
            fx.frame(t)?.len(),
            if [3, 7, 11].contains(&t) { 4 } else { 2 }
        );
    }
    for x in &fx.ride_plan.instances {
        assert_eq!((x.limit, x.assigned), (12, 1));
        assert_eq!(x.reason, "thinned");
    }
    Ok(())
}
#[test]
fn follow_speed_and_colour_and_preserve_contact_when_thinned() -> Result<()> {
    let mut d = sample();
    d["emitters"][0]["output"]["config"]["color"]["const"] = json!([0.1, 0.5, 1]);
    d["responses"][0]["repeat"] =
        json!({"input":"vertical","curve":[[0,0.5],[0.5,2]],"inherit_color":1,"channel":"height"});
    let f = parse(&d)?;
    let row = f.frame(7)?;
    assert_eq!(row.last().unwrap().position, [3., 2., 0.]);
    assert_eq!(row.last().unwrap().dust.color, [0.1, 0.5, 1.]);
    d["responses"][0]["repeat"]["total"] = json!(3);
    assert_eq!(ticks(&parse(&d)?), [3, 7, 11]);
    Ok(())
}
#[test]
fn no_recursive_targets_or_invalid_unbounded_fanout() -> Result<()> {
    for cfg in [
        json!({"every":0}),
        json!({"max":129}),
        json!({"curve":[[2,1],[1,1]]}),
        json!({"edits":[{"key":"k3"},{"key":"k3"}]}),
        json!({"peak":20000}),
        json!({"channel":"bad"}),
    ] {
        let mut d = sample();
        d["responses"][0]["repeat"] = cfg;
        assert!(parse(&d).is_err());
    }
    let mut d = sample();
    d["responses"][0]["target"] = json!("tip");
    assert!(parse(&d).is_err());
    let mut d = sample();
    d["responses"][0]["socket"]["layer"] = json!("ring");
    assert!(parse(&d).is_err());
    let mut d = sample();
    d["rides"][0]["keys"][0]["uid"] = json!(7);
    assert!(parse(&d).is_err());
    Ok(())
}
#[test]
fn second_occurrence_relative_offsets_exclude_outside_movie() -> Result<()> {
    let q = visibility::Request {
        event: "drops".into(),
        occurrence: 2,
        offsets: vec![-8, -2, 0, 6, 11],
        ..Default::default()
    };
    let w = visibility::windows(&sample(), &q)?;
    assert_eq!(w.key, "k7");
    assert_eq!(w.ticks, [5, 7, 13]);
    assert_eq!(w.omitted, [-8, 11]);
    let mut d = sample();
    d["responses"][0]["socket"]["offset"][1] = json!(0);
    assert!(visibility::windows(&d, &q).is_err());
    assert!(ride::inspect(&d)?.instances.is_empty());
    Ok(())
}

#[test]
fn skeleton_surface_and_stroke_use_their_local_geometry_even_on_silent_ticks() -> Result<()> {
    use mcfx::effect::{morph, skeleton::Skeleton, stroke::Stroke};
    for (id, selector) in [
        ("tip84", json!({"arc": 0.5})),
        ("petal", json!({"uv": [0.25, 0.875]})),
        ("dragon", json!({"joint": 1})),
    ] {
        let mut doc = sample();
        let source: V =
            serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json"))?)?;
        let n = source["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        doc["timeline"] = source["timeline"].clone();
        doc["emitters"][0]["source"] = source["emitters"][0]["source"].clone();
        doc["emitters"][0]["schedule"] = json!({"type":"once","at_tick":0});
        let options = &mut doc["responses"][0]["socket"];
        *options = selector;
        options["layer"] = json!("tip");
        let plan = ride::inspect(&doc)?;
        let settings = &doc["emitters"][0]["source"]["settings"];
        for t in [1, n / 2, n - 1] {
            let local = match id {
                "petal" => {
                    let s: morph::Settings = serde_json::from_value(settings.clone())?;
                    morph::patch(&s.lower(n)?.controls(t), [0.25, 0.875])
                }
                "tip84" => {
                    let s: Stroke = serde_json::from_value(settings.clone())?;
                    s.centerline_at(t, 129)[64]
                }
                _ => {
                    let s: Skeleton = serde_json::from_value(settings.clone())?;
                    s.frame(t).pivots[1]
                }
            };
            let expected = plan.position("skip", t).unwrap();
            let point = plan.socket("drops", t).unwrap().point([0.; 3]);
            for k in 0..3 {
                assert!(
                    (point[k] - expected[k] - local[k]).abs() < 1e-7,
                    "{id} {t} {k}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn visual_tuning_cannot_borrow_from_another_splash() -> Result<()> {
    let mut d = sample();
    let out = &mut d["emitters"][1];
    out["schedule"]["end_tick"] = json!(2);
    out["source"]["points"] = json!([{"position":[1,0,0]}]);
    d["responses"][0]["repeat"] = json!({"max":2,"total":3});
    let fx = parse(&d)?;
    assert_eq!(fx.ride_plan.instances[0].assigned, 2);
    assert_eq!(fx.ride_plan.instances[1].assigned, 1);
    let req = visibility::Request {
        event: "drops".into(),
        occurrence: 2,
        offsets: vec![0, 1],
        ..Default::default()
    };
    let report = visibility::optimize(&d, &req)?;
    let second = report
        .candidates
        .iter()
        .find(|x| x.name == "spread")
        .unwrap();
    assert!(
        second.blocked.iter().any(|s| s == "redistributed"),
        "{second:?}"
    );
    assert!(!second.eligible);
    Ok(())
}

#[test]
fn reuse_vacated_time_after_retiming_preserves_old_edit() -> Result<()> {
    let ops = serde_json::from_value(json!([
        {"op":"retime","track":"skip","tick":7,"to":8},
        {"op":"key","track":"skip","key":{"tick":7,"value":[2.5,1.5,0]}}
    ]))?;
    let updated = edit::apply(&sample(), ops)?;
    let fx = parse(&updated)?;
    assert_eq!(ticks(&fx), [3, 8, 11]);
    assert_eq!(fx.ride_plan.instances[1].key, "k7");
    assert_eq!(fx.ride_plan.instances[1].scale, 2.);
    Ok(())
}
