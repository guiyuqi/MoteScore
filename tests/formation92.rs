//! Counterexamples with tiny components independent of the art samples.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    component::{self as c, encounter, formation as f, motion},
    ride::edit,
};
use serde_json::{Value as V, json};
fn base() -> V {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"array",
    "timeline":{"duration_ticks":48,"loop":false},
    "emitters":[{"id":"tip","source":{"type":"generator","kind":"ring","settings":{"count":{"const":3},"radius":{"const":0.08}}},
      "schedule":{"type":"repeating","start_tick":0,"end_tick":47,"interval_ticks":1},
      "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"const":1.}}}}],
    "components":[{"id":"bird","layers":["tip"],"instances":[{"id":"wing","offset":[-2.,0.,0.]},{"id":"tail","offset":[2.,0.,0.]}]}]})
}
fn clip() -> V {
    json!({"id":"arc","members":["wing","tail","bird"],"start":4,"end":40,"matching":"short",
    "keys":[{"tick":0,"form":"line","spacing":2.,"offset":[0,3,0]},
        {"tick":20,"form":"guide","points":[[-3,2,0],[0,4,0],[3,2,0]]}]})
}
fn put(d: &mut V, clauses: V) -> Result<()> {
    f::set(
        d,
        "bird",
        Some(serde_json::from_value(json!({"clips":clauses}))?),
    )
}
fn pos(d: &V, t: u32) -> Result<Vec<[f64; 3]>> {
    Ok(motion::positions(&c::definitions(d)?[0], 48, &[t])?.remove(0))
}
fn parse(d: &V) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn near(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-8, "{a:?} != {b:?}")
    }
}
#[test]
fn actual_emission_including_source_without_shared_motion() -> Result<()> {
    let mut d = base();
    let a = parse(&d)?;
    put(&mut d, json!([clip()]))?;
    let b = parse(&d)?;
    for t in 0..48 {
        let p = pos(&d, t)?;
        if !(4..=40).contains(&t) {
            assert_eq!(p, pos(&base(), t)?)
        }
        let old = a.frame(t)?;
        let new = b.frame(t)?;
        assert_eq!(old.len(), new.len());
        for (x, y) in old.iter().zip(&new) {
            assert_eq!((x.emitter, x.index, &x.dust), (y.emitter, y.index, &y.dust));
            if x.emitter == "tip" {
                near(std::array::from_fn(|i| y.position[i] - x.position[i]), p[0]);
            }
        }
    }
    near(pos(&d, 4)?[0], [0., 3., 0.]);
    near(pos(&d, 24)?[0], [0., 4., 0.]);
    near(pos(&d, 40)?[1], [-3., 2., 0.]);
    f::set(&mut d, "bird", None)?;
    assert_eq!(d, base());
    Ok(())
}
#[test]
fn slot_identity_survives_rotation_and_is_pinned_in_each_mode() -> Result<()> {
    let mut d = base();
    for mode in ["fixed", "auto", "order", "short", "turn", "cross"] {
        let mut g = clip();
        g["matching"] = json!(mode);
        g["pins"] = json!({"bird":0});
        g["keys"][1] = json!({"tick":20,"form":"line","yaw":180,"spacing":2,"offset":[0,3,0]});
        put(&mut d, json!([g]))?;
        let c = &c::definitions(&d)?[0];
        let r = f::report(c, 48, &[3, 4, 14, 24, 41])?;
        assert_eq!(r, f::report(c, 48, &[3, 4, 14, 24, 41])?);
        let slots = &r["clips"][0]["assignments"];
        assert_eq!(slots[0]["slots"][2], 0);
        assert_eq!(slots[0]["slots"], slots[1]["slots"]);
        near(pos(&d, 14)?[0], [0., 3., 2.]);
        near(pos(&d, 24)?[0], [2., 3., 0.]);
        assert_eq!(r["samples"][4]["active"], json!([]));
    }
    Ok(())
}
#[test]
fn guide_traverses_by_distance_instead_of_handle_count() -> Result<()> {
    let mut k: f::Key = serde_json::from_value(
        json!({"tick":0,"form":"guide","points":[[0,0,0],[1,0,0],[1,0,0],[10,0,0]]}),
    )?;
    let a = f::slots(&k, 6);
    for (i, p) in a.iter().enumerate() {
        near(*p, [i as f64 * 2., 0., 0.]);
    }
    k.phase = 0.25;
    near(f::slots(&k, 1)[0], [7.5, 0., 0.]);
    k.density = 2.;
    near(f::slots(&k, 3)[1], [5., 0., 0.]);
    near(f::slots(&k, 3)[2], [12.5, 0., 0.]);
    Ok(())
}
#[test]
fn split_and_rejoin_inherit_the_last_subgroup_even_when_unordered() -> Result<()> {
    let mut d = base();
    let mut g = clip();
    g["start"] = json!(10);
    let left = json!({"id":"left","members":["wing"],"start":0,"end":9,
      "keys":[{"tick":0,"form":"custom","points":[[2,3,0]]}]});
    let right = json!({"id":"right","members":["tail"],"start":0,"end":9,
      "keys":[{"tick":0,"form":"custom","points":[[-2,3,0]]}]});
    put(&mut d, json!([g, right, left]))?;
    let a = pos(&d, 9)?;
    let b = pos(&d, 10)?;
    near(a[1], b[1]);
    near(a[2], b[2]);
    near(b[1], [2., 3., 0.]);
    let r = f::report(&c::definitions(&d)?[0], 48, &[9, 10])?;
    assert_eq!(r["samples"][0]["active"], json!(["right", "left"]));
    assert_eq!(r["samples"][1]["active"], json!(["arc"]));
    put(&mut d, json!([left, g, right]))?;
    assert_eq!(b, pos(&d, 10)?);
    Ok(())
}
#[test]
fn relative_offsets_do_not_erase_local_animation() -> Result<()> {
    let mut d = base();
    motion::set(
        &mut d,
        "bird",
        Some("wing"),
        json!({"keys":[{"tick":0,"offset":[0,1,0]},{"tick":40,"offset":[2,3,0]}]}),
    )?;
    let orig = d.clone();
    put(
        &mut d,
        json!([{"id":"carry","members":["wing"],"start":4,"end":30,"blend":3,
      "keys":[{"form":"offset","tick":0,"offset":[1,0,0]}]}]),
    )?;
    for t in [3, 4, 7, 20, 27, 30, 31] {
        let mut p = pos(&orig, t)?[1];
        if (7..=27).contains(&t) {
            p[0] += 1.;
        }
        near(pos(&d, t)?[1], p);
    }
    Ok(())
}
#[test]
fn invalid_clips_and_locked_members_leave_the_source_unchanged() -> Result<()> {
    let mut d = base();
    for (path, value) in [
        ("/members/1", json!("gone")),
        ("/members/2", json!("wing")),
        ("/matching", json!("new")),
        ("/end", json!(48)),
        ("/start", json!(41)),
        ("/keys/0/tick", json!(1)),
        ("/keys/1/tick", json!(0)),
        ("/keys/1/form", json!("bad")),
        ("/keys/1/points", json!([[0, 0, 0], [0, 0, 0]])),
        ("/keys/0/spacing", json!(0)),
        ("/keys/1/tick", json!(37)),
    ] {
        let mut g = clip();
        *g.pointer_mut(path).unwrap() = value;
        assert!(put(&mut d, json!([g])).is_err(), "{path}");
        assert_eq!(d, base());
    }
    for field in [
        json!({"blend":19}),
        json!({"pins":{"bird":1,"tail":1}}),
        json!({"pins":{"bird":3}}),
        json!({"pins":{"missing":0}}),
    ] {
        let mut g = clip();
        g.as_object_mut()
            .unwrap()
            .extend(field.as_object().unwrap().clone());
        assert!(put(&mut d, json!([g])).is_err());
    }
    let mut second = clip();
    second["id"] = json!("second");
    assert!(put(&mut d, json!([clip(), second])).is_err());
    d["components"][0]["instances"][0]["locked"] = json!(true);
    let baseline = d.clone();
    assert!(put(&mut d, json!([clip()])).is_err());
    assert_eq!(d, baseline);
    Ok(())
}
#[test]
fn keys_portable_groups_and_root_pins_round_trip() -> Result<()> {
    let mut d = base();
    let mut g = clip();
    g["pins"] = json!({"bird":1});
    let edits = json!([{"op":"group_clip","id":"bird","clip":g},
        {"op":"formation_key","id":"bird","clip":"arc","key":{"tick":8,"form":"ring","spacing":2}}]);
    d = edit::apply(&d, serde_json::from_value(edits)?)?;
    let asset = c::group_snapshot(&d, "bird")?;
    let mut dest = base();
    c::install(&mut dest, "guest", &asset)?;
    let member = f::get(&dest, "guest")?.clips.remove(0);
    assert_eq!(member.members[2], "guest");
    assert_eq!(member.pins["guest"], 1);
    let paths = motion::positions(&c::definitions(&dest)?[1], 48, &[12])?;
    assert_eq!(paths[0], pos(&d, 12)?);
    f::edit_key(&mut d, "bird", "arc", 8, None)?;
    assert_eq!(f::get(&d, "bird")?.clips[0].keys.len(), 2);
    Ok(())
}
#[test]
fn optimizer_declines_identical_results_with_all_slots_pinned() -> Result<()> {
    let mut d = base();
    let mut g = clip();
    g["pins"] = json!({"bird":1,"wing":0,"tail":2});
    put(&mut d, json!([g]))?;
    let (r, next) = f::optimize(
        &d,
        "bird",
        Some("arc"),
        &encounter::Settings {
            preference: "balanced".into(),
            ..Default::default()
        },
    )?;
    assert!(next.is_none());
    assert_eq!(r["matching"], "original");
    assert!(!r["choices"].as_array().unwrap().is_empty());
    Ok(())
}
