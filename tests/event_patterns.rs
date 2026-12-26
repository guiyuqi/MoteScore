//! Artist-authored decorations must never change the physics clock or recurse.
use anyhow::Result;
use mcfx::{
    effect::{Effect, contact::independent::Tier},
    particle::Kind,
    project::Project,
    style::Ink,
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
fn lifetime_reservation_and_stable_sampling() -> Result<()> {
    let mut doc = scene();
    let mut all = vec![];
    for (budget, tier, count) in [
        (10, Tier::Full, 32),
        (6, Tier::Outline, 16),
        (3, Tier::Flash, 1),
        (2, Tier::Skipped, 0),
    ] {
        doc["contacts"]["budget"] = json!(budget);
        let fx = parse(&doc)?;
        let r = fx.simulation_report().unwrap();
        assert_eq!(r.instances.len(), 1);
        let i = &r.instances[0];
        assert_eq!((i.tier, i.emitted), (tier, count));
        let mut points = vec![];
        for t in 0..6 {
            let frame = fx.frame(t)?;
            assert!(frame.len() <= budget);
            let samples = fx.event_points(0, t);
            assert!(
                samples
                    .iter()
                    .all(|&p| frame.iter().any(|v| p == v.position))
            );
            points.extend(samples);
        }
        assert_eq!(points.len(), count);
        assert_eq!(r.key_dropped, 0);
        all.push(points);
    }
    assert!(all[1].iter().all(|v| all[0].contains(v)));
    // The second bead is born *after* the first frame. Its future headroom
    // must lower the whole earlier instance, not truncate its last frame.
    doc["contacts"]["budget"] = json!(10);
    em(&mut doc)["end"] = json!(3);
    em(&mut doc)["interval"] = json!(2);
    let fx = parse(&doc)?;
    let r = fx.simulation_report().unwrap();
    assert_eq!(r.instances[0].tier, Tier::Outline);
    assert!((0..4).all(|t| fx.event_points(0, t).len() == 4));
    Ok(())
}
#[test]
fn speed_tint_grain_and_offsets_use_the_event_sample() -> Result<()> {
    let mut d = scene();
    *binding(&mut d) = json!({"event":"born","attach":"particle","shape":"draw","points":[[1,0,0]],
        "angle":90,"scale":0.5,"grow":2,"speed_gain":1,"life":3,"inherit_color":1,
        "inherit_size":1,"offset":[1,0,0],"fade":1});
    let fx = parse(&d)?;
    let pose = fx.event_pose(0, 0, 0, 2).unwrap();
    assert_eq!(pose.origin, [2., 2., 0.]);
    assert_eq!(pose.center, [3., 2., 0.]);
    let v = fx.event_samples(0, 2);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].0, [3., 2., 2.]);
    assert_eq!(v[0].1, [0.2, 0.6, 0.8]);
    assert_eq!(v[0].2, 0.6);
    assert_eq!(fx.event_pose(0, 0, 0, 500).unwrap(), pose);
    assert!(fx.event_pose(0, 999, 1, 1).is_none());
    assert!(fx.event_points(0, 3).is_empty());
    let ink = Ink::make(Kind::Transition, [1.; 3], [0.3, 1., 0.7]);
    em(&mut d)["trail"] = json!(1);
    em(&mut d)["trail_ink"] = json!(ink);
    em(&mut d)["body_ink"] = json!(Ink::make(Kind::Spark, [1.; 3], [1.; 3]));
    let styled = parse(&d)?;
    let frame = styled.frame(1)?;
    assert!(frame.iter().any(|v| v.dust.kind == Kind::Transition));
    assert!(frame.iter().any(|v| v.dust.kind == Kind::Spark));
    assert_eq!(
        fx.simulation_report().unwrap().tracks[0].events,
        styled.simulation_report().unwrap().tracks[0].events
    );
    Ok(())
}
#[test]
fn instance_caps_and_merging_never_suppress_a_body() -> Result<()> {
    for (key, value, tier) in [
        ("merge", 0.25, Tier::Merged),
        ("cooldown", 2., Tier::Cooldown),
        ("max_active", 1., Tier::Limited),
        ("per_tick", 1., Tier::Limited),
        ("max_events", 1., Tier::Limited),
    ] {
        let mut d = scene();
        em(&mut d)["count"] = json!(3);
        if key == "merge" {
            binding(&mut d)[key] = json!(value);
        } else if key == "per_tick" || key == "max_events" {
            d["contacts"][key] = json!(1);
        } else {
            binding(&mut d)[key] = json!(value as u32);
        }
        let fx = parse(&d)?;
        let r = fx.simulation_report().unwrap();
        assert_eq!(r.tracks.len(), 3);
        assert_eq!(r.instances.len(), 3);
        assert_eq!(r.instances[0].tier, Tier::Full);
        assert!(
            r.instances[1..]
                .iter()
                .all(|i| i.tier == tier && i.emitted == 0)
        );
    }
    Ok(())
}
#[test]
fn shared_ink_and_recursion_are_validated_even_when_disabled() -> Result<()> {
    let mut doc = scene();
    for event in [
        json!({"life":0}),
        json!({"shape":"draw"}),
        json!({"surface":"missing"}),
        json!({"shape":"pattern","pattern":{"linked":false,"source":doc.clone()},"enabled":false}),
        json!({"shape":"draw","points":[[17,0,0]]}),
        json!({"interval":0}),
        json!({"event":"limit"}),
        json!({"shape":"pattern","pattern":{"linked":false,"source":layer("bead")}}),
    ] {
        *binding(&mut doc) = event;
        assert!(parse(&doc).is_err());
    }
    em(&mut doc)["events"] = json!(vec![json!({}); 17]);
    assert!(parse(&doc).is_err());
    em(&mut doc)["events"] = json!([]);
    let mut ink = Ink::make(Kind::Dust, [1.; 3], [1.; 3]);
    ink.particle = "minecraft:invalid".into();
    em(&mut doc)["body_ink"] = json!(ink);
    assert!(parse(&doc).is_err());
    Ok(())
}
#[test]
fn project_links_refresh_freeze_and_reject_nested_children() -> Result<()> {
    let root = std::env::temp_dir().join(format!(
        "mcfx-event-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/demo"))?;
    fs::write(
        root.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        root.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&root)?;
    let mut child = layer("glyph");
    let mut doc = scene();
    *binding(&mut doc) =
        json!({"event":"born","shape":"pattern","pattern":{"linked":true,"source":child}});
    let parent = serde_json::to_vec(&doc)?;
    assert!(p.save("bead", &parent, None).is_err());
    let orig = serde_json::to_vec(&child)?;
    p.save("glyph", &orig, None)?;
    p.save("bead", &parent, None)?;
    assert_eq!(p.pattern_users("glyph")?, ["bead"]);
    child["emitters"][0]["source"]["points"] = json!([{"position":[0,0,0]},{"position":[1,0,0]}]);
    assert_eq!(
        p.pattern_impact("glyph", &child)?[0].total[1]
            - p.pattern_impact("glyph", &child)?[0].total[0],
        10
    );
    let next = serde_json::to_vec(&child)?;
    p.save("glyph", &next, Some(&orig))?;
    assert_eq!(Effect::parse(&p.read("bead")?)?.event_points(0, 1).len(), 2);
    assert_eq!(Effect::parse(&parent)?.event_points(0, 1).len(), 1);
    let mut nested = doc;
    nested["id"] = json!("glyph");
    assert!(
        p.save("glyph", &serde_json::to_vec(&nested)?, Some(&next))
            .is_err()
    );
    assert_eq!(p.raw_effect("glyph")?, next);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn a_cut_tail_and_a_missed_source_are_not_budget_failures() -> Result<()> {
    let mut d = scene();
    *binding(&mut d) = json!({"event":"born","life":20,"delay":39,"interval":2,"count":8});
    let fx = parse(&d)?;
    let r = fx.simulation_report().unwrap();
    let i = &r.instances[0];
    assert_eq!(
        (i.tier, i.start, i.end, i.emitted, i.clipped),
        (Tier::Clipped, 39, 39, 8, 72)
    );
    assert_eq!((r.clipped, r.budget_dropped), (72, 0));
    binding(&mut d)["delay"] = json!(40);
    let fx = parse(&d)?;
    let r = fx.simulation_report().unwrap();
    assert_eq!(
        (r.instances[0].tier, r.clipped, r.budget_dropped),
        (Tier::Clipped, 80, 0)
    );
    let mut asset = layer("blank");
    asset["emitters"][0]["schedule"] =
        json!({"type":"repeating","start_tick":1,"end_tick":40,"interval_ticks":2});
    *binding(&mut d) = json!({"event":"born","shape":"pattern","pattern":{"linked":false,"source":asset},
        "interval":2,"offset":[1,0,0],"attach":"particle"});
    let fx = parse(&d)?;
    let r = fx.simulation_report().unwrap();
    assert_eq!(
        (r.instances[0].tier, r.clipped, r.budget_dropped),
        (Tier::Empty, 0, 0)
    );
    binding(&mut d)["interval"] = json!(1);
    let fx = parse(&d)?;
    assert_eq!(
        fx.simulation_report().unwrap().instances[0].position,
        [2., 2., 0.]
    );
    Ok(())
}
#[test]
fn layer_contacts_and_instances_share_the_same_admission_slots() -> Result<()> {
    let mut d = scene();
    d["emitters"][0]["transform"]["translation"] = json!({"keyframes":[
        {"tick":0,"value":[0,2,0],"easing":"linear"},{"tick":1,"value":[0,-2,0],"easing":"step"}]});
    d["contacts"]["surfaces"] = json!([{"id":"water"}]);
    d["contacts"]["rules"] = json!([{"source":"ring","style":"splash","count":3}]);
    for (tick, limit) in [(1, "per_tick"), (2, "max_events")] {
        d["contacts"][limit] = json!(1);
        binding(&mut d)["delay"] = json!(tick);
        let fx = parse(&d)?;
        assert!(fx.contact_report().unwrap().hits[0].accepted);
        let r = fx.simulation_report().unwrap();
        assert_eq!(r.instances[0].tier, Tier::Limited);
        assert_eq!(r.tracks[0].samples.len(), 6);
    }
    Ok(())
}
#[test]
fn support_scale_moves_local_offsets_and_marks_together() -> Result<()> {
    let mut d = scene();
    d["contacts"]["surfaces"] = json!([{"id":"platform","shape":"panel","half":[2,1,1],"material":"water",
        "design":{"source":"ring","mode":"hidden","keys":[{"tick":1},{"tick":4,"scale":2}]}}]);
    em(&mut d)["velocity"] = json!([0, -3, 0]);
    *binding(&mut d) = json!({"event":"contact","attach":"surface","offset":[1,0,0]});
    let fx = parse(&d)?;
    let p = fx.event_pose(0, 1, 0, 4).unwrap();
    assert_eq!(p.offset_scale, 2.);
    assert!((p.center[0] - p.origin[0] - 2.).abs() < 1e-6);
    assert_eq!(fx.event_points(0, 4)[0], p.point([1., 0., 0.]));
    Ok(())
}
