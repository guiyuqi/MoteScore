use anyhow::Result;
use mcfx::effect::events::Outcome;
use serde_json::{Value, json};
#[path = "support/event_fixture.rs"]
mod fixture;
use fixture::*;

fn dynamic(m: Value) -> Value {
    simple(json!([{"on":"birth","delay":0,"ticks":8,"inherit":0.5,
        "pattern":{"source":source("minnow"),"to":7,"motion":m}}]))
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} vs {b}");
}

#[test]
fn three_comparisons_preserve_the_parent_and_every_tick_budget() -> Result<()> {
    for (name, old, i, peak, total, paid) in [
        ("shoal", "starlet", 0, 351, 31484, 1528),
        ("koi", "eddy", 0, 176, 15472, 480),
        ("nectar", "aroma", 4, 410, 54356, 1350),
    ] {
        let mut d = source(name);
        let base = source(old);
        let id = d["emitters"][i]["id"].as_str().unwrap().to_string();
        let fx = parse(&d)?;
        let prev = parse(&base)?;
        d["emitters"][i]["emission"]["events"] = base["emitters"][i]["emission"]["events"].clone();
        for key in ["label", "id"] {
            d[key] = base[key].clone();
        }
        for j in 0..if name == "shoal" {
            2
        } else if name == "koi" {
            1
        } else {
            0
        } {
            let p =
                format!("/emitters/{j}/emission/behaviors/3/formation/track/keys/0/stay/reserve");
            *d.pointer_mut(&p).unwrap() = base.pointer(&p).unwrap().clone();
        }
        assert!(d == base, "{name}: edits outside the intended scope");
        assert_eq!((fx.counts.peak, fx.counts.total), (peak, total));
        let batches = fx.particle_events(&id);
        assert_eq!(batches.iter().map(|b| b.borrowed).sum::<usize>(), paid);
        assert!(batches.iter().all(|b| b.extra == 0));
        for t in 0..184 {
            assert_eq!(prev.frame(t)?.len(), fx.frame(t)?.len(), "{name} t={t}");
            assert_eq!(
                fx.child_samples(&id, t).len(),
                batches.iter().map(|b| b.total_at(t)).sum::<usize>()
            );
        }
        if name == "shoal" {
            let b = &batches[0];
            assert_eq!(
                b.instances
                    .iter()
                    .map(|u| (u.id, u.start, u.poses.len()))
                    .collect::<Vec<_>>(),
                [(0, 80, 10), (1, 79, 11), (2, 80, 10)]
            );
            assert_eq!(
                (
                    batches[1].start,
                    batches[1].inputs,
                    batches[1].anchors.len()
                ),
                (90, 3, 1)
            );
            let end = &batches[1].anchors[0];
            for (k, &coord) in end.position.iter().enumerate() {
                near(
                    coord,
                    b.instances
                        .iter()
                        .map(|u| u.pose(89).position[k])
                        .sum::<f64>()
                        / 3.,
                );
            }
        }
        if name == "koi" {
            assert!(
                batches[0].instances[0].poses[..11]
                    .iter()
                    .all(|p| p.attached)
            );
        }
        if name == "nectar" {
            for u in batches.iter().flat_map(|b| &b.instances) {
                assert!(u.poses[..6].iter().all(|p| p.attached));
                assert!(u.poses[6..].iter().all(|p| !p.attached));
            }
        }
    }
    Ok(())
}

#[test]
fn follow_baked_trace_then_release_with_measured_velocity() -> Result<()> {
    for mode in ["world", "velocity", "position", "heading", "center"] {
        let mut v = dynamic(json!({"attach":mode,"release":3,"coast":0.25}));
        emitter(&mut v)["gravity"] = json!(0.08);
        let fx = parse(&v)?;
        let b = &fx.particle_events(ID)[0];
        let a = b.anchors[0];
        let p = &b.instances[0].poses;
        let tr = fx.particle_trace(ID, a.birth, a.ordinal).unwrap();
        for (j, pose) in p.iter().enumerate() {
            for k in 0..3 {
                let expected = match mode {
                    "world" => a.position[k],
                    "velocity" => a.position[k] + a.velocity[k] * 0.5 * j as f64,
                    _ if j < 3 => tr.path[j][k],
                    _ => tr.path[2][k] + (tr.path[2][k] - tr.path[1][k]) * 0.25 * (j - 2) as f64,
                };
                near(pose.position[k], expected);
            }
            assert_eq!(
                pose.attached,
                j < 3 && !matches!(mode, "world" | "velocity")
            );
            near(
                (0..3)
                    .map(|k| pose.direction[k] * pose.side[k])
                    .sum::<f64>(),
                0.,
            );
        }
        if mode == "heading" {
            assert!(p[1].direction[0] > 0.9);
        }
    }
    Ok(())
}

#[test]
fn centroid_retains_each_relative_offset_and_stops_on_death() -> Result<()> {
    let mut v = dynamic(json!({"attach":"center","coast":0}));
    let e = emitter(&mut v);
    e["rate"] = json!({"const":3});
    e["cone_deg"] = json!({"const":45.});
    let fx = parse(&v)?;
    let b = &fx.particle_events(ID)[0];
    assert_eq!(b.instances.len(), 3);
    let start = b.start;
    for u in &b.instances {
        for k in 0..3 {
            near(
                u.pose(start + 4).position[k] - u.pose(start).position[k],
                b.instances[0].pose(start + 4).position[k] - b.instances[0].pose(start).position[k],
            );
        }
        assert!(u.pose(start + 6).attached && !u.pose(start + 7).attached);
        assert_eq!(u.pose(start + 6).position, u.pose(start + 7).position);
    }
    Ok(())
}

#[test]
fn stable_ids_do_not_renumber_when_quality_or_visibility_changes() -> Result<()> {
    let mut v = dynamic(
        json!({"copies":4,"layout":"ring","order":"reverse","stagger":1,"repeat":true,"phase_step":0.25,"seed":42,"keep_shape":true,"edits":[{"id":2,"priority":true,"color":[0,1,1],"duration":4}]}),
    );
    emitter(&mut v)["events"]["rules"][0]["pattern"]["jitter"] = json!(0.5);
    let full = parse(&v)?;
    let b = &full.particle_events(ID)[0];
    assert_eq!(b.instances.len(), 4);
    let u = &b.instances[2];
    assert_eq!(
        (u.id, u.start, u.pose(u.start).source_tick),
        (2, b.start + 1, 4)
    );
    let sample = full
        .child_samples(ID, u.start)
        .iter()
        .find(|x| x.origin == 2)
        .unwrap();
    assert_eq!(sample.dust.color[0], 0.);
    let e = &mut emitter(&mut v)["events"];
    e["extra"] = json!(10);
    e["rules"][0]["pattern"]["motion"]["edits"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":0,"hidden":true}));
    let reduced = parse(&v)?;
    let b = &reduced.particle_events(ID)[0];
    assert_eq!(
        (b.requested, b.instances.len(), b.instances[0].id, b.extra),
        (4, 1, 2, 40)
    );
    assert_eq!(
        sample.position,
        reduced.child_samples(ID, u.start)[0].position
    );
    assert_eq!(b.outcome, Outcome::Reduced);
    Ok(())
}
#[test]
fn lifetime_gap_filter_and_quality_reserve_before_emitting() -> Result<()> {
    for (delay, n) in [(0, 1), (8, 3)] {
        let v =
            dynamic(json!({"copies":3,"spacing":0,"min_gap":1,"stagger":delay,"attach":"world"}));
        let fx = parse(&v)?;
        let b = &fx.particle_events(ID)[0];
        assert_eq!((b.instances.len(), b.extra), (n, n * 80));
    }
    let mut v = dynamic(
        json!({"copies":2,"maps":[{"input":"age","target":"spread","curve":[1,0,1]}],"min_gap":0.5}),
    );
    let fx = parse(&v)?;
    assert_eq!(fx.particle_events(ID)[0].instances.len(), 1);
    emitter(&mut v)["events"]["extra"] = json!(1);
    let low = parse(&v)?;
    assert!(low.particle_events(ID)[0].rates.iter().all(|n| *n <= 1));
    Ok(())
}

#[test]
fn mappings_control_playback_scale_and_color_deterministically() -> Result<()> {
    let v = dynamic(json!({"attach":"world","repeat":true,"maps":[
        {"target":"scale","input":"age","curve":[0,1,2]},
        {"target":"rate","input":"speed","curve":[2,2,2]},
        {"target":"tint","input":"index","curve":[1,1,1]}
    ]}));
    let fx = parse(&v)?;
    let b = &fx.particle_events(ID)[0];
    let t = b.start;
    let u = &b.instances[0];
    assert_eq!(u.pose(t + 3).source_tick, 6);
    assert_eq!(u.pose(t + 4).source_tick, 0);
    assert!(
        fx.child_samples(ID, t)
            .iter()
            .all(|s| s.position == u.pose(t).position)
    );
    assert!(
        fx.child_samples(ID, t + 1)
            .iter()
            .any(|s| s.position != u.pose(t + 1).position)
    );
    assert_eq!(fx.frame(t + 3)?, parse(&v)?.frame(t + 3)?);
    Ok(())
}

#[test]
fn invalid_inputs_fail_closed_even_when_disabled() {
    for m in [
        json!({"rate":0}),
        json!({"copies":129}),
        json!({"edits":[{"id":7},{"id":7}]}),
        json!({"maps":[{"input":"age","target":"rate","curve":[0,-1,2]}]}),
        json!({"maps":[{"input":"age","target":"scale","curve":[1,1,1]},{"input":"speed","target":"scale","curve":[1,1,1]}]}),
        json!({"edits":[{"id":3,"duration":81}]}),
        json!({"seed":-1}),
        json!({"attach":"nowhere"}),
    ] {
        let mut v = dynamic(m.clone());
        emitter(&mut v)["events"]["rules"][0]["enabled"] = json!(false);
        assert!(parse(&v).is_err(), "{m}");
    }
    assert!(parse(&dynamic(json!({"stagger":80,"copies":5}))).is_err());
    let mut v = dynamic(json!({}));
    emitter(&mut v)["events"]["rules"][0]["pattern"]["source"] = source("shoal");
    assert!(parse(&v).is_err());
}

#[test]
fn wind58_pattern_holds_then_accelerates_as_one_body() -> Result<()> {
    let mut v = dynamic(json!({"attach":"position","release":3,"coast":0.25}));
    let base = parse(&v)?;
    emitter(&mut v)["events"]["rules"][0]["pattern"]["motion"]["physics"] = json!({
 "stages":[{"op":"accelerate","axis":[0,0,1],"curve":[0.25,0.25,0.25]}]});
    let test = parse(&v)?;
    let a = &base.particle_events(ID)[0].instances[0].poses;
    let b = &test.particle_events(ID)[0].instances[0].poses;
    assert!(b.len() > 4);
    for (j, (v, w)) in a.iter().zip(b).enumerate() {
        let n = j.saturating_sub(3) as f64;
        near(w.position[2] - v.position[2], 0.125 * n * n);
        assert_eq!(v.attached, w.attached);
    }
    assert_eq!(test.counts.total, base.counts.total);
    Ok(())
}
