//! Regression fixtures for the shared clock, world-space editor and sampler.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    contact::independent::{EventGroup, SpatialKey, SpatialShape},
};
use serde_json::{Value, json};

fn source() -> Value {
    serde_json::from_slice(include_bytes!("../examples/bin65.mcfx.json")).unwrap()
}
fn load(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn mark(v: &mut Value) -> &mut Value {
    &mut v["contacts"]["simulation"]["emitters"][0]["events"][2]
}
fn group(v: &mut Value) -> &mut Value {
    &mut mark(v)["score"]["groups"][0]
}
fn close(a: [f64; 3], b: [f64; 3]) {
    for i in 0..3 {
        assert!((a[i] - b[i]).abs() < 1e-8, "{a:?} vs {b:?}")
    }
}

#[test]
fn arc_length_slots_and_handles_are_invertible() {
    let mut key = SpatialKey {
        shape: SpatialShape::Path,
        points: vec![[0., 0., 0.], [1., 0., 0.], [1., 0., 0.], [1., 3., 0.]],
        center: [0., 1., 2.],
        turn: 90.,
        radius: 2.,
        ..Default::default()
    };
    close(key.slot(0, 3), [0., 1., 2.]);
    close(key.slot(1, 3), [0., 3., 4.]);
    close(key.slot(2, 3), [0., 7., 4.]);
    let origin = [2., 5., -6.];
    let local = [1.1, -0.6, 0.4];
    close(key.from_world(origin, key.to_world(origin, local)), local);
    key.density = 2.;
    close(key.slot(1, 3), [0., 1., 4.]);
    key.jitter = 0.12;
    for shape in [
        SpatialShape::Origin,
        SpatialShape::Line,
        SpatialShape::Arc,
        SpatialShape::Ring,
        SpatialShape::Rings,
        SpatialShape::Helix,
        SpatialShape::Sphere,
        SpatialShape::Grid,
        SpatialShape::Surface,
        SpatialShape::Path,
        SpatialShape::Free,
    ] {
        key.shape = shape;
        for n in [1, 2, 7, 25] {
            for i in 0..n {
                let pt = key.slot(i, n);
                assert_eq!(pt, key.slot(i, n));
                assert!(pt.iter().all(|v| v.is_finite()));
            }
        }
    }
}

#[test]
fn old_scores_stay_sparse_and_invalid_layouts_fail() -> Result<()> {
    let mut doc = source();
    let g: EventGroup = serde_json::from_value(group(&mut doc).clone())?;
    assert_eq!(serde_json::to_value(&g)?, *group(&mut doc));
    let a = load(&doc)?;
    group(&mut doc)["keys"] = json!([]);
    group(&mut doc)["stable"] = json!(false);
    let b = load(&doc)?;
    for t in 199..226 {
        assert_eq!(
            serde_json::to_vec(&a.frame(t)?)?,
            serde_json::to_vec(&b.frame(t)?)?
        );
    }
    for keys in [
        json!([{"tick":1},{"tick":1}]),
        json!([{"tick":3},{"tick":2}]),
        json!([{"shape":"free"}]),
        json!([{"shape":"path","points":[[0,0,0]]}]),
        json!([{"scale":0}]),
        json!([{"radius":0}]),
        json!([{"center":[33,0,0]}]),
        json!([{"facing":"unknown"}]),
        json!([{"tick":4096}]),
        json!([{"density":5}]),
        json!([{"sweep":1441}]),
        json!([{"target":[0,33,0]}]),
        json!([{"points":vec![[0;3];129]}]),
        Value::Array((0..33).map(|i| json!({"tick":i})).collect()),
    ] {
        group(&mut doc)["keys"] = keys;
        assert!(load(&doc).is_err());
    }
    Ok(())
}

#[test]
fn one_clock_keeps_staggered_members_and_legacy_shared_layers() -> Result<()> {
    let mut doc = source();
    let old = load(&doc)?;
    let g = group(&mut doc);
    g["motion"] = json!("sequence");
    g["stagger"] = json!(4);
    g["keys"] = json!([
        {"shape":"line","radius":1,"turn":0,"scale":1,"facing":"tangent"},
        {"tick":8,"shape":"line","radius":3,"turn":180,"scale":2,"facing":"tangent"}
    ]);
    let a = load(&doc)?;
    let r = a.simulation_report().unwrap();
    assert_eq!(
        serde_json::to_vec(&r.tracks)?,
        serde_json::to_vec(&old.simulation_report().unwrap().tracks)?
    );
    let f = a.spatial_frame(0, 2, 0, 203).unwrap();
    assert_eq!((f.start, f.key.tick, f.centers.len()), (199, 4, 2));
    assert_eq!(f.key.turn, 90.);
    assert_eq!(f.key.radius, 2.);
    let [x, y, z] = f.origin;
    close(f.centers[0].1, [x, y, z - 2.]);
    close(f.centers[1].1, [x, y, z + 2.]);
    for (i, (id, _)) in f.centers.iter().enumerate() {
        let inst = &r.instances[*id];
        assert_eq!(inst.start, if i == 0 { 199 } else { 203 });
        let pose = a.event_pose(inst.track, inst.event, 2, 203).unwrap();
        assert!((pose.scale - 1.5 * 0.76).abs() < 1e-8);
        assert!((pose.angle - (if i == 0 { 72. } else { 108. })).abs() < 1e-8);
        if i == 0 {
            let shared = a.clip_pose(inst.track, inst.event, 2, 0, 203).unwrap();
            let baseline = old.clip_pose(inst.track, inst.event, 2, 0, 203).unwrap();
            close(shared.center, baseline.center);
            assert_eq!(
                (shared.scale, shared.angle),
                (baseline.scale, baseline.angle)
            );
        } else {
            assert!(a.clip_samples(*id, 0, 203).is_empty());
        }
    }
    Ok(())
}

#[test]
fn arbitrary_morph_keeps_each_slot_when_baked_to_free_points() -> Result<()> {
    let mut doc = source();
    group(&mut doc)["keys"] = json!([
        {"shape":"origin","ease":"smooth"},
        {"shape":"path","tick":10,"scale":1.25,"points":[[-1,0,0],[0,0,2],[2,1,1]]}
    ]);
    let a = load(&doc)?;
    let f = a.spatial_frame(0, 2, 0, 204).unwrap();
    let h = a.spatial_handles(0, 2, 0, 204).unwrap();
    assert_eq!(f.key, h.key);
    assert!(h.risk.is_empty());
    assert_eq!(
        (f.key.tick, f.key.shape, f.key.points.len()),
        (5, SpatialShape::Free, 2)
    );
    group(&mut doc)["keys"]
        .as_array_mut()
        .unwrap()
        .insert(1, serde_json::to_value(f.key)?);
    let baked = load(&doc)?.spatial_frame(0, 2, 0, 204).unwrap();
    for ((i, p), (j, q)) in f.centers.iter().zip(&baked.centers) {
        assert_eq!(i, j);
        close(*p, *q);
    }
    assert!(a.spatial_frame(0, 2, 0, 240).is_none());
    assert!(a.spatial_frame(0, 2, 70, 211).is_none());
    Ok(())
}

#[test]
fn projected_advice_is_reversible_and_matches_applied_pose() -> Result<()> {
    let mut doc = source();
    let legacy = load(&doc)?;
    let old = legacy.spatial_frame(0, 2, 0, 211).unwrap();
    assert_eq!(old.risk.len(), 4);
    assert!(old.risk[1] > old.risk[0]);
    assert!(old.glow[1] > 0.);
    assert_eq!(old.pair[1], Some([old.centers[0].0, old.centers[1].0]));
    assert!(!legacy.spatial_suggestions(0, 2, 0, 211).is_empty());
    group(&mut doc)["keys"] = json!([
        {"shape":"origin","ease":"smooth"},
        {"shape":"line","tick":10,"radius":1.16,"height":0.36,"turn":35}
    ]);
    let b = load(&doc)?;
    let before = b.spatial_frame(0, 2, 0, 211).unwrap();
    let alternatives = b.spatial_suggestions(0, 2, 0, 211);
    let best = alternatives.first().expect("at least one safe improvement");
    assert_eq!(
        before.centers,
        b.spatial_frame(0, 2, 0, 211).unwrap().centers
    );
    group(&mut doc)["keys"] = serde_json::to_value(&best.keys)?;
    group(&mut doc)["stable"] = json!(true);
    let c = load(&doc)?;
    let after = c.spatial_frame(0, 2, 0, 211).unwrap();
    assert_eq!(best.centers, after.centers);
    assert_eq!(best.risk, after.risk);
    assert!(after.risk[1] < old.risk[1]);
    assert!(
        after
            .clipped
            .iter()
            .zip(&before.clipped)
            .all(|(a, b)| a <= b)
    );
    assert!(c.counts.peak <= 90);
    for t in 199..226 {
        assert!(c.frame(t)?.len() <= 90);
    }
    doc["focus"] = json!({"views":[{"name":"自定义","eye":[0,1,-12],"target":[0,1,0]}]});
    let custom = load(&doc)?;
    assert_eq!(custom.spatial_views()[0].name, "自定义");
    assert_eq!(custom.spatial_frame(0, 2, 0, 211).unwrap().risk.len(), 1);
    Ok(())
}

#[test]
fn surface_placement_uses_physical_plane_and_keeps_world_hits() -> Result<()> {
    let mut doc = source();
    group(&mut doc)["keys"] =
        json!([{"shape":"surface","height":0.2,"radius":0.5,"center":[1,3,0]}]);
    let e = load(&doc)?;
    let f = e.spatial_frame(0, 2, 0, 211).unwrap();
    assert_eq!(f.centers.len(), 2);
    for (_, p) in f.centers {
        assert!((p[1] - 1.13).abs() < 1e-7);
    }
    assert_eq!(e.simulation_report().unwrap().collisions, 43);
    Ok(())
}

#[test]
fn scarce_budget_rotates_feedback_and_retains_authored_turns() -> Result<()> {
    let mut doc = source();
    let b = mark(&mut doc);
    b["clip"]["layers"].as_array_mut().unwrap().truncate(2);
    b["clip"]["layers"][0]["enabled"] = json!(false);
    b["clip"]["layers"][1]["interval"] = json!(1);
    b["score"]["cap"] = json!(1);
    b["score"]["groups"][0]["stable"] = json!(true);
    b["score"]["groups"][0]["keys"] = json!([
        {"shape":"line","turn":0},
        {"shape":"line","tick":4,"turn":45}
    ]);
    let e = load(&doc)?;
    let r = e.simulation_report().unwrap();
    let members = r
        .instances
        .iter()
        .enumerate()
        .filter(|(_, x)| x.binding == 2 && x.group == Some(0))
        .collect::<Vec<_>>();
    assert_eq!(members.len(), 2);
    let mut wins = [0; 2];
    for t in 199..207 {
        let mut allocated = 0;
        for (i, (id, _)) in members.iter().enumerate() {
            let n = e.event_points(*id, t).len();
            allocated += n;
            wins[i] += n;
        }
        assert!(allocated <= 1);
    }
    assert!(wins.into_iter().all(|n| n >= 2), "{wins:?}");
    for (_, x) in members {
        let stats = &x.layers[1];
        assert!(stats.ticks.contains(&4) ^ stats.missed.contains(&4));
    }
    Ok(())
}

#[test]
fn path_translation_never_moves_world_events_a_second_time() -> Result<()> {
    let mut doc = source();
    let g = group(&mut doc);
    g["stable"] = json!(true);
    g["keys"] = json!([{"shape":"line","turn":28,"radius":1.21}]);
    mark(&mut doc)["score"]["cap"] = json!(7);
    let fixed = load(&doc)?;
    doc["motion"] = json!({"kind":"polyline","points":[[1,2,3],[3,2,1]],"ping_pong":false});
    let moving = load(&doc)?;
    let r = moving.simulation_report().unwrap();
    assert_ne!(moving.path()[209], [0.; 3]);
    let mut compared = 0;
    for t in [199, 204, 209, 214, 219] {
        let a = fixed.spatial_frame(0, 2, 0, t).unwrap();
        let b = moving.spatial_frame(0, 2, 0, t).unwrap();
        let controls = moving.spatial_handles(0, 2, 0, t).unwrap();
        let leader = &r.instances[b.centers[0].0];
        let hit = r.tracks[leader.track].events[leader.event].position;
        close(controls.origin, hit);
        close(b.origin, hit);
        assert_eq!(a.risk, b.risk);
        for (id, center) in b.centers {
            let x = &r.instances[id];
            let pose = moving.event_pose(x.track, x.event, 2, t).unwrap();
            close(center, pose.center);
            let pts = fixed.event_points(id, t);
            let world = moving.event_points(id, t);
            assert_eq!(pts.len(), world.len());
            for (u, v) in pts.into_iter().zip(world) {
                close(u, v);
                compared += 1;
            }
        }
    }
    assert!(compared > 0);
    Ok(())
}
