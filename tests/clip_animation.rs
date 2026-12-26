//! Event-local animation and exported dots share a schedule but never change physics.
use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        contact::independent::{Binding, Clip, ClipLayer, CurveEase, Glyph, PoseKey, Tier},
    },
    project::EventClip,
};
use serde_json::{Value, json};
use std::fs;
fn layer(id: &str) -> Value {
    let mut doc: Value =
        serde_json::from_slice(include_bytes!("../examples/ring.mcfx.json")).unwrap();
    doc["id"] = json!(id);
    let l = &mut doc["emitters"][0];
    l["schedule"]["interval_ticks"] = json!(1);
    l["output"]["delta"]["const"] = json!([0, 0, 0]);
    l["source"] = json!({"type":"points","points":[{"position":[0,0,0]}]});
    doc
}
fn scene() -> Value {
    let mut doc = layer("bead");
    doc["contacts"] = json!({"simulation":{"emitters":[{
        "source":"ring","center":[0,2,0],"velocity":[1,0,0],"gravity":0,"drag":0,
        "life":6,"end":1,"color":[0.2,0.6,0.8],"scale":0.6,
        "events":[{"event":"born","count":8,"life":4}]
    }]}});
    doc
}
fn em(doc: &mut Value) -> &mut Value {
    &mut doc["contacts"]["simulation"]["emitters"][0]
}
fn binding(doc: &mut Value) -> &mut Value {
    &mut em(doc)["events"][0]
}
fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
#[test]
fn clocks_follow_admitted_birth_not_global_time() -> Result<()> {
    let mut doc = scene();
    em(&mut doc)["end"] = json!(4);
    em(&mut doc)["interval"] = json!(2);
    *binding(&mut doc) = json!({"event":"born","life":5,"delay":1,"fade":1,"scale":2,"angle":90,
    "clip":{"smart":false,"layers":[
      {"count":1,"interval":1,"keys":[{"tick":0,"offset":[1,0,0],"size":1,"color":[1,0,0]},
        {"tick":4,"offset":[3,0,0],"size":2,"color":[0,0,1]}]},
      {"start":2,"duration":1,"attach":"particle","count":1,"inherit_size":1,"inherit_color":1}
    ]}});
    let fx = parse(&doc)?;
    let r = fx.simulation_report().unwrap();
    assert_eq!(r.instances.len(), 2);
    for (index, inst) in r.instances.iter().enumerate() {
        assert_eq!(inst.start, 1 + index as u32 * 2);
        assert_eq!(inst.layers[0].ticks, [0, 1, 2, 3, 4]);
        assert_eq!(inst.layers[1].ticks, [2]);
        let t = inst.start + 2;
        let (at, color, size) = fx.clip_samples(index, 0, t)[0];
        let root = fx.event_pose(index, 0, 0, t).unwrap();
        let pose = fx.clip_pose(index, 0, 0, 0, t).unwrap();
        assert_eq!(pose.center, root.point([2., 0., 0.]));
        assert_eq!(at, pose.point([1., 0., 0.]));
        assert_eq!(color, [0.5, 0., 0.5]);
        assert!((size - 0.6).abs() < 1e-9);
        let (_, tint, grain) = fx.clip_samples(index, 1, t)[0];
        assert_eq!(tint, [0.2, 0.6, 0.8]);
        assert_eq!(grain, 0.6);
        assert!(fx.clip_samples(index, 2, t).is_empty());
        assert!(fx.clip_samples(index, 1, t - 1).is_empty());
        assert_eq!(fx.event_samples(index, t).len(), 2);
        assert!(fx.frame(t)?.iter().any(|d| d.position == at));
    }
    assert_eq!(fx.event_samples(1, 3).len(), 1);
    Ok(())
}

#[test]
fn offsets_easing_reveal_and_corresponding_points_are_continuous() {
    let layer = ClipLayer {
        shape: Glyph::Draw,
        keys: vec![
            PoseKey {
                tick: 2,
                ease: CurveEase::EaseIn,
                points: vec![[0., 0., 0.], [0., 1., 0.]],
                reveal: 0.,
                ..Default::default()
            },
            PoseKey {
                tick: 6,
                points: vec![[4., 0., 0.], [4., 1., 0.]],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    assert!(layer.points(1).is_empty());
    assert_eq!(layer.points(4), [[1., 0., 0.]]);
    assert_eq!(layer.points(8), [[4., 0., 0.], [4., 1., 0.]]);
    let mut step = layer;
    step.keys[0].ease = CurveEase::Step;
    assert!(step.points(5).is_empty());
    assert_eq!(step.points(6).len(), 2);
}

#[test]
fn intelligent_sampling_keeps_beats_and_silhouette() {
    let mut l = ClipLayer {
        start: 5,
        duration: 16,
        shape: Glyph::Lotus,
        keys: [5, 8, 12, 16, 20]
            .map(|tick| PoseKey {
                tick,
                ..Default::default()
            })
            .to_vec(),
        ..Default::default()
    };
    assert_eq!(l.schedule(21, false), [5, 10, 15, 20]);
    assert_eq!(l.schedule(21, true), [5, 8, 12, 16, 20]);
    for petals in 3..=12 {
        l.petals = petals;
        for count in 1..=32 {
            l.count = count;
            let points = l.points(5);
            assert_eq!(points.len(), count as usize);
            let radii = points.iter().map(|p| p[0].hypot(p[2])).collect::<Vec<_>>();
            assert_eq!(
                radii.iter().filter(|&&r| r > 0.99999999).count(),
                petals.min(count) as usize
            );
            if count >= 2 * petals {
                assert_eq!(
                    radii.iter().filter(|&&r| r < 0.28000001).count(),
                    petals as usize
                );
            }
        }
    }
    l.start = 0;
    l.duration = 21;
    l.interval = 1;
    l.keys = vec![PoseKey::default()];
    assert_eq!(l.schedule(21, true), [0, 5, 10, 15, 20]);
    l.interval = 20;
    l.keys.push(PoseKey {
        tick: 20,
        angle: 360.,
        ..Default::default()
    });
    assert_eq!(l.schedule(21, true), [0, 5, 10, 15, 20]);
}

#[test]
fn constrained_frames_preserve_body_and_high_priority_tips() -> Result<()> {
    let mut d = scene();
    d["contacts"]["budget"] = json!(7);
    *binding(&mut d) = json!({"event":"born","life":1,"clip":{"layers":[
        {"count":2,"priority":1},{"count":12,"priority":9,"shape":"lotus","petals":5}
    ]}});
    let fx = parse(&d)?;
    let r = fx.simulation_report().unwrap();
    let inst = &r.instances[0];
    assert_eq!(inst.tier, Tier::Outline);
    assert_eq!((inst.emitted, r.budget_dropped, r.key_dropped), (5, 9, 0));
    assert_eq!(inst.layers[0].missed, [0]);
    assert!(fx.clip_samples(0, 0, 0).is_empty());
    let points = fx.clip_samples(0, 1, 0);
    assert_eq!(points.len(), 5);
    for (pt, _, _) in points {
        let r: f64 = pt
            .into_iter()
            .zip(inst.position)
            .map(|(a, b)| (a - b).powi(2))
            .sum();
        assert!((r - 1.).abs() < 1e-9);
    }
    assert_eq!(fx.frame(0)?.len(), 7);
    Ok(())
}
#[test]
fn clipping_does_not_use_quota_and_fixed_grid_reports_missed_beats() -> Result<()> {
    let mut d = scene();
    *binding(&mut d) = json!({"event":"born","life":6,"delay":37,"clip":{"smart":false,
      "layers":[{"count":2,"interval":2,"keys":[{"tick":0},{"tick":1},{"tick":4}]},{"enabled":false}]}});
    let fx = parse(&d)?;
    let r = fx.simulation_report().unwrap();
    let inst = &r.instances[0];
    assert_eq!(
        (inst.tier, inst.clipped, inst.emitted, r.budget_dropped),
        (Tier::Clipped, 2, 4, 0)
    );
    assert_eq!(inst.layers[0].ticks, [0, 2]);
    assert_eq!(inst.layers[0].missed, [1, 4]);
    assert_eq!(inst.layers[1].requested, 0);
    Ok(())
}

#[test]
fn malformed_tracks_and_recursive_assets_rejected() {
    let mut d = scene();
    binding(&mut d)["enabled"] = json!(false);
    for layer in [
        json!({"keys":[]}),
        json!({"count":33}),
        json!({"keys":[{"tick":2},{"tick":2}]}),
        json!({"keys":[{"tick":256}]}),
        json!({"shape":"draw","keys":[{"points":[[0,0,0]]},{"tick":1,"points":[[0,1,0],[1,0,0]]}]}),
        json!({"shape":"pattern"}),
        json!({"events":[]}),
        json!({"clip":{}}),
        json!({"priority":10}),
        json!({"interval":0}),
    ] {
        binding(&mut d)["clip"] = json!({"layers":[layer]});
        assert!(parse(&d).is_err(), "{layer}");
    }
    binding(&mut d)["clip"] = json!({"layers":vec![json!({});9]});
    assert!(parse(&d).is_err());
    binding(&mut d)["clip"] = json!({});
    binding(&mut d)["shape"] = json!("pattern");
    binding(&mut d)["pattern"] = json!({"linked":false,"source":layer("mark")});
    assert!(parse(&d).is_err());
}

#[test]
fn project_clip_snapshots_are_portable_and_immutable() -> Result<()> {
    let root = std::env::temp_dir().join(format!("mcfx-clip-test-{}", std::process::id()));
    fs::create_dir(&root)?;
    let mut a = Binding {
        life: 14,
        clip: Some(Clip::default()),
        ..Default::default()
    };
    let saved = EventClip::snapshot(&a)?;
    let id = saved.save(&root)?;
    assert_eq!(saved.save(&root)?, id);
    a.ensure_clip().layers[0].count = 19;
    assert_ne!(EventClip::snapshot(&a)?.save(&root)?, id);
    assert_eq!(EventClip::list(&root)?.len(), 2);
    let mut other = Binding {
        delay: 6,
        ..Default::default()
    };
    EventClip::open(&root, &id)?.apply(&mut other)?;
    assert_eq!((other.delay, other.life), (6, 14));
    assert_eq!(other.clip.as_ref(), Some(&saved.clip));
    assert!(EventClip::open(&root, "../../project").is_err());
    let file = root
        .join("content/mcfx-event-clips")
        .join(format!("{id}.json"));
    fs::write(&file, b"{}")?;
    assert!(EventClip::open(&root, &id).is_err());
    assert!(saved.save(&root).is_err());
    assert_eq!(fs::read(&file)?, b"{}");
    fs::remove_dir_all(root)?;
    Ok(())
}
#[test]
fn local_rest_does_not_thin_world_motion() -> Result<()> {
    let mut d = scene();
    *binding(&mut d) = json!({"event":"born","attach":"surface","life":6,"fade":1,
        "clip":{"layers":[{"attach":"particle","interval":1,"count":1},{"attach":"world","interval":1,"count":1},{"interval":1}]}});
    let fx = parse(&d)?;
    let r = fx.simulation_report().unwrap();
    let layers = &r.instances[0].layers;
    assert_eq!(layers[0].ticks, [0, 1, 2, 3, 4, 5]);
    assert_eq!(layers[1].ticks, [0, 5]);
    assert!(layers[2].ticks.is_empty());
    assert!(fx.clip_pose(0, 0, 0, 2, 0).is_none());
    Ok(())
}
