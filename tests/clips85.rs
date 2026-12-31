//! Cross-layer motion edits must not rewrite the trigger, the shelf or other contacts.
use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        ride::{Socket, clip, edit},
    },
    project::ResponseClip,
};
use serde_json::{Value, json};
fn sample() -> Value {
    let mut d: Value = serde_json::from_str(include_str!("../examples/pearl84.mcfx.json")).unwrap();
    d["response_clips"] = json!([{"id":"pool","label":"点水","events":["splash","foam"]}]);
    d
}
fn fx(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn apply(d: &Value, op: Value) -> Result<Value> {
    edit::apply(d, serde_json::from_value(json!([op]))?)
}
fn start(f: &Effect, e: &str) -> Vec<u32> {
    f.ride_plan
        .instances
        .iter()
        .filter(|x| x.event == e && x.active)
        .map(|x| x.start)
        .collect()
}
#[test]
fn group_and_layer_offsets_compose_and_bake() -> Result<()> {
    let mut d = sample();
    d["response_clips"][0]["transform"] = json!({"delay":3,"scale":1.1,"tint":[1,0.9,1]});
    let d = apply(
        &d,
        json!({"op":"clip_instance","id":"pool","edit":{"key":"k183","locked":true,"transform":{"delay":6,"scale":1.3,"angle":24,"offset":[1,0,0]}}}),
    )?;
    let d = apply(
        &d,
        json!({"op":"instance","id":"foam","edit":{"key":"k183","transform":{"delay":3}}}),
    )?;
    let a = fx(&d)?;
    assert_eq!(start(&a, "splash"), [126, 192, 228]);
    assert_eq!(start(&a, "foam"), [128, 197, 230]);
    for i in a.ride_plan.instances.iter().filter(|i| i.key == "k183") {
        assert!(i.locked);
        assert_eq!(i.contact.tick, 183);
        assert_eq!(i.offset, [1., 0., 0.]);
    }
    let baked = apply(&d, json!({"op":"unclip","id":"pool"}))?;
    assert!(baked.get("response_clips").is_none());
    let b = fx(&baked)?;
    for t in 0..320 {
        let row = |f: &Effect| -> Result<_> {
            Ok(f.frame(t)?
                .into_iter()
                .map(|s| (s.position, s.dust.color, s.dust.scale))
                .collect::<Vec<_>>())
        };
        assert_eq!(row(&a)?, row(&b)?);
    }
    let reset = apply(
        &d,
        json!({"op":"reset_clip_instance","id":"pool","key":"k183"}),
    )?;
    assert_eq!(start(&fx(&reset)?, "foam"), [128, 191, 230]);
    Ok(())
}
#[test]
fn shared_trigger_is_validated_once_and_detached_hit_has_own_source() -> Result<()> {
    let d = sample();
    let raised = apply(
        &d,
        json!({"op":"clip_socket","id":"pool","socket":{"layer":"dew","offset":[0,0,0]}}),
    )?;
    assert!(fx(&raised)?.ride_plan.instances.is_empty());
    let mut fork = apply(&d, json!({"op":"detach_clip","id":"pool","key":"k183"}))?;
    fork = apply(
        &fork,
        json!({"op":"clip","clip":{"id":"pool","label":"新名称","events":["splash","foam"]}}),
    )?;
    assert_eq!(fork["response_clips"][0]["detached"], json!(["k183"]));
    assert_eq!(fx(&fork)?.counts.total, 9138);
    fork["response_clips"][0]["transform"] = json!({"delay":3,"tint":[0,1,0]});
    fork["emitters"][7]["output"]["config"]["scale"] = json!({"const":0.05});
    let f = fx(&fork)?;
    assert_eq!(start(&f, "splash"), [126, 228]);
    assert_eq!(start(&f, "pool_01_r1"), [183]);
    assert_eq!(start(&f, "pool_01_r2"), [185]);
    assert!(
        f.frame(183)?
            .iter()
            .any(|s| s.emitter == "pool_01_l1" && s.dust.scale > 0.05)
    );
    assert!(apply(&fork, json!({"op":"detach_clip","id":"pool","key":"k183"})).is_err());
    let retimed = apply(
        &fork,
        json!({"op":"retime","track":"flight","tick":183,"to":184}),
    )?;
    assert_eq!(start(&fx(&retimed)?, "pool_01_r1"), [184]);
    Ok(())
}
#[test]
fn invalid_members_and_drift_are_rejected() {
    let d = sample();
    for events in [
        json!([]),
        json!(["foam", "foam"]),
        json!(["splash", "gone"]),
    ] {
        let mut x = d.clone();
        x["response_clips"][0]["events"] = events;
        assert!(fx(&x).is_err());
    }
    for key in ["source", "level", "cooldown", "socket", "kind"] {
        let mut x = d.clone();
        x["responses"][1][key] = match key {
            "source" => json!("bad"),
            "level" => json!(2.),
            "cooldown" => json!(10),
            "socket" => json!({"offset":[0,0,0]}),
            _ => json!("leave"),
        };
        assert!(fx(&x).is_err());
    }
    for add in [
        json!({"id":"other","events":["foam"]}),
        json!({"id":"pool","events":["foam"]}),
    ] {
        let mut x = d.clone();
        x["response_clips"].as_array_mut().unwrap().push(add);
        assert!(fx(&x).is_err());
    }
    assert!(
        apply(
            &d,
            json!({"op":"clip_instance","id":"pool","edit":{"key":"k183","hidden":[2]}})
        )
        .is_err()
    );
}
#[test]
fn layer_mask_caps_and_priority_share_one_admission_pass() -> Result<()> {
    let mut d = sample();
    d["response_clips"][0]["edits"] = json!([{"key":"k183","hidden":[0]}]);
    let f = fx(&d)?;
    assert_eq!(start(&f, "splash"), [123, 225]);
    assert_eq!(start(&f, "foam"), [125, 185, 227]);
    d["response_clips"][0] = json!({"id":"pool","events":["splash","foam"],"total":3,"peak":1,"priorities":{"foam":100}});
    d["responses"][1]["delay"] = json!(0);
    let f = fx(&d)?;
    assert_eq!(start(&f, "foam"), [123, 183, 225]);
    assert!(start(&f, "splash").is_empty());
    assert_eq!(
        f.ride_plan
            .instances
            .iter()
            .map(|i| i.assigned)
            .sum::<u32>(),
        3
    );
    Ok(())
}
#[test]
fn library_restores_local_tracks_without_carrying_another_instances_edits() -> Result<()> {
    let mut d = sample();
    d["response_clips"][0]["edits"] = json!([{"key":"k183","muted":true}]);
    let asset = clip::snapshot(&d, "pool")?;
    assert_eq!(asset["clip"]["edits"], json!([]));
    let root = std::env::temp_dir().join(format!(
        "mcfx-shelf-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    std::fs::create_dir(&root)?;
    let id = ResponseClip::save(&root, &asset)?;
    assert_eq!(ResponseClip::save(&root, &asset)?, id);
    assert_eq!(
        ResponseClip::list(&root)?.as_slice(),
        std::slice::from_ref(&id)
    );
    assert!(ResponseClip::open(&root, "../bad").is_err());
    let snapshot = ResponseClip::open(&root, &id)?;
    let target: Value = serde_json::from_str(include_str!("../examples/win84_c.mcfx.json"))?;
    let next = clip::install(&target, &snapshot, "echo", "splash")?;
    // Missing optional coordinates and explicit nulls both mean no binding.
    let socket = |r: &Value| serde_json::from_value::<Socket>(r["socket"].clone());
    let expected = socket(&target["responses"][0])?;
    assert_eq!(socket(&next["responses"][1])?, expected);
    assert_eq!(socket(&next["responses"][2])?, expected);
    assert_eq!(next["responses"][1]["repeat"]["edits"], json!([]));
    assert!(clip::install(&next, &snapshot, "echo", "splash").is_err());
    std::fs::write(
        root.join("content/mcfx-response-clips")
            .join(format!("{id}.json")),
        b"{}",
    )?;
    assert!(ResponseClip::open(&root, &id).is_err());
    std::fs::remove_dir_all(&root)?;
    assert!(fx(&next)?.ride_plan.clips.iter().any(|c| c.id == "echo"));
    Ok(())
}

#[test]
fn detached_hit_follows_its_key_not_the_old_stride() -> Result<()> {
    let mut d = sample();
    for r in d["responses"].as_array_mut().unwrap() {
        r["repeat"]["every"] = json!(2);
    }
    let mut fork = apply(&d, json!({"op":"detach_clip","id":"pool","key":"k225"}))?;
    for k in fork["rides"][0]["keys"].as_array_mut().unwrap() {
        if k["tick"] == 123 {
            k["value"][1] = json!(2.)
        }
    }
    let f = fx(&fork)?;
    assert_eq!(start(&f, "pool_01_r1"), [225]);
    assert_eq!(start(&f, "splash"), [183]);
    Ok(())
}

#[test]
fn a_historical_stamp_is_common_to_every_track() -> Result<()> {
    let mut d = sample();
    d["responses"][1]["repeat"]["edits"] = json!([{"key":"k183_t183","transform":{"delay":1}}]);
    let f = fx(&d)?;
    assert_eq!(
        f.ride_plan
            .instances
            .iter()
            .filter(|x| x.key == "k183_t183")
            .count(),
        2
    );
    let muted = apply(
        &d,
        json!({"op":"clip_instance","id":"pool","edit":{"key":"k183_t183","muted":true}}),
    )?;
    let f = fx(&muted)?;
    assert_eq!(start(&f, "splash"), [123, 225]);
    assert_eq!(start(&f, "foam"), [125, 227]);
    Ok(())
}

#[test]
fn snapshot_rebases_the_storage_clock_and_restores_equivalent_particle_motion() -> Result<()> {
    let d = sample();
    let asset = clip::snapshot(&d, "pool")?;
    assert_eq!(asset["rules"][0]["at"], 0);
    let mut t = d.clone();
    t["responses"].as_array_mut().unwrap().truncate(1);
    t.as_object_mut().unwrap().remove("response_clips");
    t["responses"][0]["enabled"] = false.into();
    t["emitters"][7]["enabled"] = false.into();
    t["emitters"][8]["enabled"] = false.into();
    let restored = clip::install(&t, &asset, "copy", "splash")?;
    let a = fx(&d)?;
    let b = fx(&restored)?;
    for tick in 0..320 {
        let row = |f: &Effect| -> Result<_> {
            Ok(f.frame(tick)?
                .into_iter()
                .map(|s| (s.position, s.dust.color, s.dust.scale))
                .collect::<Vec<_>>())
        };
        assert_eq!(row(&a)?, row(&b)?, "tick {tick}");
    }
    Ok(())
}

#[test]
fn independent_contact_survives_older_editors() -> Result<()> {
    let fork = apply(
        &sample(),
        json!({"op":"detach_clip","id":"pool","key":"k225"}),
    )?;
    let mut row = fork["responses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "pool_01_r1")
        .unwrap()
        .clone();
    assert_eq!(
        row["repeat"].as_object_mut().unwrap().remove("only_key"),
        Some(json!("k225"))
    );
    for op in [
        json!({"op":"repeat","id":row["id"],"repeat":row["repeat"]}),
        json!({"op":"link","response":row}),
    ] {
        assert_eq!(start(&fx(&apply(&fork, op)?)?, "pool_01_r1"), [225]);
    }
    row["repeat"]["only_key"] = json!("k183");
    assert!(apply(&fork, json!({"op":"link","response":row})).is_err());
    assert!(apply(&fork, json!({"op":"repeat","id":row["id"],"repeat":null})).is_err());
    Ok(())
}
