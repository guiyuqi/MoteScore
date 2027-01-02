//! Small deterministic counterexamples. Screen overlap and true proximity
//! must be distinguishable without relying on the eight showcase documents.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    component::{
        self as c,
        encounter::{self as e, Rule, Settings},
        motion,
    },
    ride::edit,
};
use serde_json::{Value as V, json};
fn demo(z: f64) -> V {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"duet",
    "timeline":{"duration_ticks":48,"loop":false},
    "emitters":[{"id":"tip","source":{"type":"generator","kind":"ring","settings":{"count":{"const":6},"radius":{"const":0.08}}},
      "schedule":{"type":"repeating","start_tick":0,"end_tick":47,"interval_ticks":1},
      "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"const":1.}}}}],
    "components":[{"id":"bird","layers":["tip"],"motion":{"keys":[{"tick":0,"offset":[0,3,0]}]},
      "instances":[{"id":"wing","offset":[0.,0.,z]}]}]})
}
fn fx(d: &V) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn at(d: &V, t: u32) -> Result<[f64; 3]> {
    Ok(motion::positions(&c::definitions(d)?[0], 48, &[t])?[0][1])
}
fn goal(kind: &str) -> Settings {
    Settings {
        mode: "rules".into(),
        limit: 6.,
        rules: vec![Rule {
            kind: kind.into(),
            member: "wing".into(),
            target: "bird".into(),
            start: 4,
            end: 44,
            offset: [1., 0.25, 0.],
            radius: 1.,
            turns: 1.,
        }],
        ..Default::default()
    }
}
fn near(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-7, "{a:?} ≠ {b:?}")
    }
}
fn edited(doc: &V, op: V) -> Result<V> {
    edit::apply(doc, serde_json::from_value(json!([op]))?)
}

#[test]
fn aligned_from_front_is_clear_from_side_and_in_world() -> Result<()> {
    let d = demo(2.);
    let s = Settings::default();
    let r = e::diagnose(&d, "bird", &s)?;
    assert_eq!(r["space_mean"], 0.);
    assert_eq!(r["views"].as_array().unwrap().len(), 4);
    assert!(r["views"][0]["mean"].as_f64().unwrap() > 0.5);
    assert_eq!(r["views"][1]["mean"], 0.);
    assert_eq!(r["views"][2]["mean"], 0.);
    assert_eq!(r["retest"][0]["view"], "front");
    assert_eq!(r["worst"]["layer_a"], "tip");
    assert_eq!(r["worst"]["layer_b"], "wing_tip");
    assert_eq!(r["protected"], json!(["bird"]));
    assert!(r["closest"]["distance"].as_f64().unwrap() > 1.7);
    let (space, unchanged) = e::plan(
        &d,
        "bird",
        &Settings {
            mode: "space".into(),
            ..s.clone()
        },
    )?;
    assert_eq!(space["changed"], false);
    assert_eq!(unchanged, d);
    let (review, next) = e::plan(&d, "bird", &s)?;
    assert_eq!(review["changed"], true);
    assert!(
        review["after"]["score"].as_f64().unwrap() < review["before"]["score"].as_f64().unwrap()
    );
    assert_eq!(e::plan(&d, "bird", &s)?.1, next);
    assert_eq!(e::plan(&next, "bird", &s)?.1, next);
    assert_eq!(
        next["components"][0]["motion"],
        d["components"][0]["motion"]
    );
    let (a, b) = (fx(&d)?, fx(&next)?);
    for tick in 0..48 {
        let (p, q) = (a.frame(tick)?, b.frame(tick)?);
        assert_eq!(p.len(), q.len());
        for (x, y) in p.iter().zip(q) {
            assert_eq!((x.emitter, x.index), (y.emitter, y.index));
            assert!(x.dust == y.dust);
            if x.emitter == "tip" {
                near(x.position, y.position)
            }
        }
    }
    Ok(())
}
#[test]
fn world_yield_and_intentional_crossings_are_different() -> Result<()> {
    let d = demo(0.);
    let (r, next) = e::plan(
        &d,
        "bird",
        &Settings {
            mode: "space".into(),
            ..Default::default()
        },
    )?;
    assert_eq!(r["before"]["space_mean"], 1.);
    assert_eq!(r["after"]["space_mean"], 0.);
    assert_ne!(next, d);
    let mut s = goal("allow");
    s.mode = "auto".into();
    s.rules[0].start = 0;
    s.rules[0].end = 47;
    let (r, mut allowed) = e::plan(&d, "bird", &s)?;
    assert_eq!(r["changed"], true);
    assert_eq!(r["keys"], 0);
    assert_eq!(r["after"]["frames"][8]["allowed"], true);
    assert_eq!(r["after"]["frames"][8]["space"], 1.);
    assert_eq!(r["after"]["score"], 0.);
    assert_eq!(e::settings(&allowed, "bird")?, s);
    e::clear(&mut allowed, "bird")?;
    assert_eq!(allowed, d);
    Ok(())
}
#[test]
fn rule_windows_taper_and_apply_at_the_requested_world_tick() -> Result<()> {
    for (kind, expected) in [
        ("meet", [1., 3.25, 0.]),
        ("follow", [1., 3.25, 0.]),
        ("orbit", [-1., 3.25, 0.]),
        ("separate", [0., 3., 2.]),
        ("distance", [0., 3., 1.]),
    ] {
        let d = demo(2.);
        let (_, b) = e::plan(&d, "bird", &goal(kind))?;
        near(at(&b, 24)?, expected);
        for t in [0, 4, 44, 47] {
            near(at(&b, t)?, at(&d, t)?)
        }
    }
    let (_, b) = e::plan(&demo(0.), "bird", &goal("separate"))?;
    near(at(&b, 24)?, [1., 3., 0.]);
    let mut capped = goal("follow");
    capped.limit = 0.125;
    let (report, b) = e::plan(&demo(2.), "bird", &capped)?;
    assert!(report["constrained_ticks"].as_u64().unwrap() > 0);
    let [x, y, z] = at(&b, 24)?;
    assert!((x * x + (y - 3.).powi(2) + (z - 2.).powi(2) - 0.125f64.powi(2)).abs() < 1e-7);
    Ok(())
}

#[test]
fn keys_are_world_space_sorted_reversible_and_portable() -> Result<()> {
    let d = demo(2.);
    let (_, b) = e::plan(&d, "bird", &goal("meet"))?;
    let mut knob = json!({"op":"correction_key","id":"bird","copy":"wing","tick":24,"key":{"tick":24,"offset":[0,1,-2],"bank":25}});
    let mut changed = edited(&b, knob.clone())?;
    near(at(&changed, 24)?, [0., 4., 0.]);
    let asset = c::group_snapshot(&changed, "bird")?;
    let mut target = demo(1.);
    c::install(&mut target, "pair", &asset)?;
    assert_eq!(e::settings(&target, "pair")?.rules[0].target, "pair");
    near(
        motion::positions(&c::definitions(&target)?[1], 48, &[24])?[0][1],
        [0., 4., 0.],
    );
    knob["key"]["bank"] = json!(61);
    assert!(edited(&b, knob.clone()).is_err());
    knob["key"] = V::Null;
    changed = edited(&changed, knob.clone())?;
    assert!(edited(&changed, knob).is_err());
    assert!(
        edited(
            &changed,
            json!({"op":"remove_copy","id":"bird","copy":"wing"})
        )
        .is_err()
    );
    e::clear(&mut changed, "bird")?;
    assert_eq!(changed, d);
    Ok(())
}

#[test]
fn unavailable_members_conflicting_windows_and_invalid_bakes_fail_closed() -> Result<()> {
    for flag in [json!({"locked":true}), json!({"enabled":false})] {
        let mut d = demo(0.);
        c::edit(&mut d, "bird", "wing", Some(flag))?;
        assert!(e::plan(&d, "bird", &goal("meet")).is_err());
    }
    let d = demo(0.);
    let mut s = goal("follow");
    s.rules.push(goal("orbit").rules.remove(0));
    assert!(e::plan(&d, "bird", &s).is_err());
    for (k, v) in [
        ("target", json!("missing")),
        ("member", json!("bird")),
        ("end", json!(48)),
        ("kind", json!("silent")),
    ] {
        let mut rule = json!(goal("orbit"));
        rule["rules"][0][k] = v;
        assert!(e::plan(&d, "bird", &serde_json::from_value(rule)?).is_err());
    }
    let mut b = e::plan(&d, "bird", &goal("follow"))?.1;
    let mut pin = goal("follow");
    pin.locked = vec!["wing".into()];
    assert!(e::plan(&b, "bird", &pin).is_err());
    for keys in [
        json!([]),
        json!([{"tick":0},{"tick":0}]),
        json!([{"tick":48}]),
        json!([{"tick":0,"offset":[6,6,6]}]),
    ] {
        b["components"][0]["encounter"]["tracks"]["wing"] = keys;
        assert!(fx(&b).is_err());
    }
    Ok(())
}
#[test]
fn interpolation_clamps_both_ends_and_does_not_drift() {
    let a = e::Key {
        tick: 3,
        offset: [0., 1., 0.],
        bank: 10.,
    };
    let b = e::Key {
        tick: 7,
        offset: [0., 3., 0.],
        bank: -10.,
    };
    let keys = [a, b];
    assert_eq!(e::sample(&[], 19), ([0.; 3], 0.));
    for (t, y, r) in [
        (0, 1., 10.),
        (3, 1., 10.),
        (5, 2., 0.),
        (7, 3., -10.),
        (10, 3., -10.),
    ] {
        let (v, w) = e::sample(&keys, t);
        near(v, [0., y, 0.]);
        assert_eq!(w, r);
    }
}

#[test]
fn letting_two_copies_cross_does_not_waive_the_source() -> Result<()> {
    let mut d = demo(0.);
    d["components"][0]["instances"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"tail"}));
    let mut s = goal("allow");
    s.mode = "auto".into();
    s.rules[0].target = "tail".into();
    s.rules[0].start = 0;
    s.rules[0].end = 47;
    let (r, b) = e::plan(&d, "bird", &s)?;
    assert_eq!(r["changed"], true);
    assert_eq!(r["after"]["space_mean"], 0.);
    for id in ["wing", "tail"] {
        assert!(b["components"][0]["encounter"]["tracks"][id].is_array());
    }
    Ok(())
}

#[test]
fn crossing_the_origin_takes_a_continuous_detour_instead_of_flipping() -> Result<()> {
    let mut d = demo(0.);
    motion::set(
        &mut d,
        "bird",
        Some("wing"),
        json!({"curve":"linear","keys":[
      {"tick":0,"offset":[2.4,0.,0.]},{"tick":24},{"tick":47,"offset":[-2.3,0.,0.]}]}),
    )?;
    for kind in ["distance", "separate"] {
        let (_, b) = e::plan(&d, "bird", &goal(kind))?;
        let mut prev = at(&b, 16)?;
        for t in 17..=32 {
            let here = at(&b, t)?;
            let [x, y, z] = here;
            let dist = (x * x + (y - 3.).powi(2) + z * z).sqrt();
            assert!((dist - 1.).abs() < 0.003, "{kind} at {t}: {dist}");
            let step = here
                .into_iter()
                .zip(prev)
                .map(|(x, y)| (x - y).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(step < 0.22, "{kind} at {t}: {step}");
            prev = here;
        }
    }
    Ok(())
}

#[test]
fn roll_estimate_tracks_real_local_axes_under_yaw_and_pitch() -> Result<()> {
    let mut d = demo(0.);
    d["components"][0]["motion"]["keys"][0]["rotation"] = json!([25, 75, 15]);
    d["emitters"][0]["source"]["settings"]["radius"]["const"] = json!(0.7);
    let s = Settings {
        mode: "bank".into(),
        ..Default::default()
    };
    let (r, _) = e::plan(&d, "bird", &s)?;
    assert_eq!(r["changed"], true);
    let min = r["trials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["score"].as_f64().unwrap())
        .fold(f64::INFINITY, f64::min);
    assert!((min - r["after"]["score"].as_f64().unwrap()).abs() < 1e-7);
    Ok(())
}

#[test]
fn check_every_birth_against_all_frames_even_when_the_cloud_is_sampled() -> Result<()> {
    let mut d = demo(0.);
    d["emitters"][0]["source"]["settings"]["count"]["const"] = json!(64);
    let mut s = goal("follow");
    s.limit = 16.;
    // At eight blocks a 77° vertical FOV spans ~22.6 blocks horizontally.
    s.rules[0].offset = [13., 0., 0.];
    let (r, _) = e::plan(&d, "bird", &s)?;
    assert_eq!(r["after"]["sampled"], true);
    let views = r["after"]["views"].as_array().unwrap();
    for row in views {
        if matches!(row["view"].as_str(), Some("front" | "detail")) {
            assert!(row["cut_births"].as_u64().unwrap() >= 64 * 16);
            assert_eq!(row["edge"]["member"], "wing");
            assert!(r["review_views"].as_array().unwrap().contains(&row["view"]));
        } else {
            assert_eq!(row["cut_births"], 0);
        }
    }
    Ok(())
}

#[test]
fn close_up_flags_tight_framing_even_when_birth_centres_are_inside() -> Result<()> {
    let d: V = serde_json::from_slice(include_bytes!("../examples/gy91_b.mcfx.json"))?;
    let r = e::diagnose(&d, "goose", &e::settings(&d, "goose")?)?;
    let edge = &r["views"][3]["edge"];
    assert_eq!(edge["watch"], true);
    assert_eq!(edge["tick"], 159);
    assert_eq!(edge["member"], "west");
    Ok(())
}
