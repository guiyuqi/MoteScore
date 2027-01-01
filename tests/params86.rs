//! Event parameters are sampled with the contact and baked into vanilla ticks.
use anyhow::Result;
use mcfx::{
    effect::{
        Effect,
        ride::{
            clip, edit,
            param::{self, Motion},
        },
    },
    project::ResponseClip,
};
use serde_json::{Value, json};
fn sample() -> Value {
    let mut doc: Value =
        serde_json::from_str(include_str!("../examples/pearl84.mcfx.json")).unwrap();
    doc["response_clips"] = json!([{"id":"pool","events":["splash","foam"],"params":[{
    "id":"force","source":"order","min":0,"max":4,"value":1,
    "overrides":{"k183":3.5},"bindings":[
        {"event":"splash","channel":"width","curve":[[0,0.5],[4,1.5]]},
        {"event":"foam","channel":"delay","curve":[[1,0],[4,6]]}
    ]}]}]);
    doc
}
fn effect(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
fn edit(doc: &Value, op: Value) -> Result<Value> {
    edit::apply(doc, serde_json::from_value(json!([op]))?)
}
fn pulses(fx: &Effect) -> Result<Vec<Value>> {
    (0..320)
        .map(|t| {
            Ok(json!(
                fx.frame(t)?
                    .into_iter()
                    .map(|s| (s.position, s.dust.color, s.dust.scale))
                    .collect::<Vec<_>>()
            ))
        })
        .collect()
}
#[test]
fn shared_values_overrides_and_layer_routes_are_stable() -> Result<()> {
    let doc = sample();
    let fx = effect(&doc)?;
    for i in &fx.ride_plan.instances {
        let x = match i.key.as_str() {
            "k123" => 1.,
            "k183" => 3.5,
            "k225" => 3.,
            _ => unreachable!(),
        };
        assert_eq!(i.motion.values["force"], x);
        if i.event == "splash" {
            assert_eq!(i.motion.width, 0.5 + x * 0.25);
            assert_eq!(i.start, i.contact.tick)
        } else {
            assert_eq!(i.motion.width, 1.);
            assert_eq!(i.start, i.contact.tick + 2 + ((x - 1.) * 2.) as u32)
        }
    }
    let reset = edit(
        &doc,
        json!({"op":"set_parameter","id":"pool","param":"force","key":"k183","value":null}),
    )?;
    assert!(
        effect(&reset)?
            .ride_plan
            .instances
            .iter()
            .filter(|i| i.key == "k183")
            .all(|i| i.motion.values["force"] == 2.)
    );
    let mut random = sample();
    random["response_clips"][0]["params"][0]["source"] = json!("random");
    let a = effect(&random)?;
    let mut swapped = random.clone();
    swapped["response_clips"][0]["events"] = json!(["foam", "splash"]);
    let b = effect(&swapped)?;
    for x in &a.ride_plan.instances {
        assert!(
            b.ride_plan
                .instances
                .iter()
                .filter(|y| y.key == x.key)
                .all(|y| y.motion.values == x.motion.values)
        );
    }
    Ok(())
}
#[test]
fn time_mapping_preserves_anchor_pre_roll_and_rounds_once() {
    let rate = Motion {
        duration: 1.5,
        warp: vec![[0., 0.], [0.5, 0.75], [1., 1.]],
        ..Default::default()
    };
    assert_eq!(
        [-3, 0, 2, 4, 8].map(|x| rate.offset(x, 8)),
        [-3, 0, 5, 9, 12]
    );
    assert_eq!(rate.offset(0, 0), 0);
    assert!(!param::valid_time(0.2499, &[]));
    assert!(!param::valid_time(
        1.,
        &[[0., 0.], [0.4, 0.6], [0.5, 0.3], [1., 1.]]
    ));
    assert_eq!(param::sample(&[[2., 3.], [3., 6.]], -2.), 3.);
}
#[test]
fn retime_and_bake_preserve_actual_geometry_and_energy() -> Result<()> {
    // This synthetic clip overlaps spray with the first ring. Give it enough
    // headroom for both so that clocking is isolated from the allocator here.
    let mut doc = sample();
    doc["event_budget"]["peak"] = json!(38);
    doc["responses"][1]["repeat"]["peak"] = json!(10);
    let mut timed = edit(
        &doc,
        json!({"op":"time_map","id":"pool","duration":1.25,"warp":[[0,0],[0.5,0.6],[1,1]]}),
    )?;
    timed["response_clips"][0]["time_overrides"] = json!({"k183":1.5});
    let fx = effect(&timed)?;
    let old = effect(&doc)?;
    assert_eq!(fx.counts.total, old.counts.total);
    for (a, b) in old.ride_plan.instances.iter().zip(&fx.ride_plan.instances) {
        assert_eq!(a.contact.tick, b.contact.tick);
        assert_eq!(a.start, b.start);
        assert_eq!(b.motion.duration, if b.key == "k183" { 1.5 } else { 1.25 });
    }
    // When tails overlap, splitting would allow the child to bypass the
    // per-rule peak. Keep the original and diagnose the attempted split.
    let mut limited = timed.clone();
    limited["responses"][1]["repeat"]["peak"] = json!(5);
    let clipped = effect(&limited)?;
    assert!(
        clipped
            .ride_plan
            .instances
            .iter()
            .any(|x| x.reason == "thinned")
    );
    assert!(clipped.counts.total < fx.counts.total);
    assert!(
        edit(
            &limited,
            json!({"op":"detach_clip","id":"pool","key":"k183"})
        )
        .is_err()
    );
    let baked = edit(&timed, json!({"op":"unclip","id":"pool"}))?;
    assert!(baked["response_clips"].is_null());
    for (t, (a, b)) in pulses(&fx)?
        .iter()
        .zip(pulses(&effect(&baked)?)?)
        .enumerate()
    {
        assert!(a == &b, "baked frame {t}");
    }
    let detached = edit(&timed, json!({"op":"detach_clip","id":"pool","key":"k183"}))?;
    assert!(detached["response_clips"][0]["time_overrides"]["k183"].is_null());
    assert!(
        effect(&detached)?
            .ride_plan
            .instances
            .iter()
            .filter(|i| i.active && i.key == "k183")
            .all(|i| i.motion.duration == 1.5)
    );
    Ok(())
}
#[test]
fn reject_invalid_drivers_or_duplicate_bindings() {
    for (key, value) in [
        ("max", json!(0)),
        ("source", json!("unknown")),
        ("overrides", json!({"k123":9})),
        ("curve", json!([[0, 1], [0, 2]])),
        (
            "bindings",
            json!([{"event":"absent","channel":"light","curve":[[0,1]]}]),
        ),
    ] {
        let mut d = sample();
        d["response_clips"][0]["params"][0][key] = value;
        assert!(effect(&d).is_err(), "{key}");
    }
    let mut d = sample();
    let p = &mut d["response_clips"][0]["params"][0];
    p["bindings"][1] = p["bindings"][0].clone();
    assert!(effect(&d).is_err());
}
#[test]
fn pinned_assets_rebind_and_update_only_by_explicit_preview() -> Result<()> {
    let root = std::env::temp_dir().join(format!(
        "mcfx-pin-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    std::fs::create_dir(&root)?;
    let mut doc = sample();
    let asset = clip::snapshot(&doc, "pool")?;
    let rev = ResponseClip::save(&root, &asset)?;
    doc["response_clips"][0]["params"][0]["value"] = json!(2);
    doc["response_clips"][0]["label"] = json!("new");
    let newer = ResponseClip::save(&root, &clip::snapshot(&doc, "pool")?)?;
    let target: Value = serde_json::from_str(include_str!("../examples/win84_c.mcfx.json"))?;
    let mut inst = ResponseClip::install_linked(&root, &target, &rev, "echo", "splash")?;
    let row = &mut inst["response_clips"][0];
    assert_eq!(row["params"][0]["bindings"][0]["event"], "echo_r1");
    assert_eq!(row["params"][0]["overrides"], json!({}));
    row["params"][0]["overrides"] = json!({"k183":1.8});
    let next = ResponseClip::preview_update(&root, &inst, "echo", &newer)?;
    assert_eq!(inst["response_clips"][0]["revision"], rev);
    assert_eq!(next["response_clips"][0]["revision"], newer);
    assert_eq!(next["response_clips"][0]["params"][0]["value"], 2.);
    assert_eq!(
        next["response_clips"][0]["params"][0]["overrides"]["k183"],
        1.8
    );
    let layer = inst["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|l| l["id"] == "echo_l1")
        .unwrap();
    layer["label"] = json!("locally-edited");
    assert!(ResponseClip::preview_update(&root, &inst, "echo", &newer).is_err());
    std::fs::remove_dir_all(&root)?;
    effect(&next)?;
    Ok(())
}
