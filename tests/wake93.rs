//! Verify contact timing and budget protection independently of the eight tutorials.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    component::{self as c, wake},
};
use serde_json::{Value as V, json};
fn base() -> V {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"pool",
    "timeline":{"duration_ticks":32,"loop":false},
    "emitters":[{"id":"tip","source":{"type":"generator","kind":"ring","settings":{"count":{"const":6},"radius":{"const":0.08}}},
      "schedule":{"type":"repeating","start_tick":0,"end_tick":32,"interval_ticks":1},
      "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"const":1.}}}}],
    "components":[{"id":"bird","layers":["tip"],"instances":[{"id":"wing","offset":[-2.,0.,0.]}],
    "nudges":[{"member":"wing","start":4,"end":6,"offset":[4,0,0]}],
    "wakes":[{"id":"enter","kind":"enter","center":[0,0,0],"members":["wing"],"delay":2,"radius":0.5,"duration":5}]}]})
}
fn run(d: &V) -> Result<V> {
    wake::report(d, "bird")
}
fn fx(d: &V) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
#[test]
fn swept_hit_between_samples_is_delayed_once_and_anchored() -> Result<()> {
    let d = base();
    let r = run(&d)?;
    let h = &r["hits"][0];
    assert_eq!(h["tick"], 5);
    assert_eq!(h["position"], json!([-0.5, 0.0, 0.0]));
    assert_eq!(h["start"], 7);
    assert_eq!(h["end"], 11);
    assert_eq!(h["points"], 20);
    assert_eq!(r["suppressed"], 1);
    let mut clean = d.clone();
    clean["components"][0]["wakes"] = json!([]);
    let a = fx(&clean)?;
    let b = fx(&d)?;
    for t in 0..32 {
        let before = a.frame(t)?;
        let after = b.frame(t)?;
        assert_eq!(before.len(), after.len());
        let count = before
            .iter()
            .zip(after)
            .filter(|(x, y)| x.position != y.position)
            .count();
        assert_eq!(count, if (7..=11).contains(&t) { 4 } else { 0 });
    }
    let mut moved = d.clone();
    moved["components"][0]["nudges"][0]["start"] = json!(12);
    moved["components"][0]["nudges"][0]["end"] = json!(14);
    assert_eq!(run(&moved)?["hits"][0]["tick"], 13);
    Ok(())
}
#[test]
fn pairs_turns_arrivals_merge_and_socket_inverse() -> Result<()> {
    let mut d = base();
    d["components"][0]["wakes"] = json!([
        {"id":"cross","kind":"near","radius":0.5,"first":true,"duration":4},
        {"id":"bend","kind":"turn","angle":170,"duration":4},
        {"id":"all","kind":"arrive","radius":3,"first":true,"duration":4},
    ]);
    let r = run(&d)?;
    assert_eq!(r["hits"][0]["rule"], "all");
    assert_eq!(r["hits"][0]["tick"], 0);
    assert_eq!(r["hits"][1]["position"], json!([-0.25, 0.0, 0.0]));
    assert_eq!(r["hits"][2]["rule"], "bend");
    assert!(r["emitted"].as_u64() < r["requested"].as_u64());
    assert!(
        r["hits"]
            .as_array()
            .unwrap()
            .iter()
            .all(|h| h["points"].as_u64() > Some(0))
    );
    let mut c = c::definitions(&d)?.remove(0);
    c.instances[0].yaw = 80.;
    c.instances[0].scale = 3.;
    let mut rule = wake::Rule::default();
    let from = wake::sockets(&c, 32, 5, &rule)?[1].1;
    rule.socket = wake::local_delta(&c, 32, 5, "wing", [1., 2., 3.])?;
    let to = wake::sockets(&c, 32, 5, &rule)?[1].1;
    for i in 0..3 {
        assert!((to[i] - from[i] - (i + 1) as f64).abs() < 1e-8);
    }
    Ok(())
}
#[test]
fn immutable_samples_and_bad_rules() -> Result<()> {
    let mut d = base();
    d["components"][0]["instances"][0]["locked"] = json!(true);
    let r = run(&d)?;
    assert_eq!(r["emitted"], 10);
    let mut copy = d.clone();
    copy["components"][0]["wakes"] = json!([]);
    let a = fx(&copy)?;
    let b = fx(&d)?;
    assert_eq!(a.frame(7)?[6..], b.frame(7)?[6..]);
    for (name, value) in [
        ("kind", json!("unset")),
        ("members", json!(["bird", "bird"])),
        ("start", json!(32)),
        ("limit", json!(129)),
        ("duration", json!(0)),
        ("color", json!([-1, 0, 0])),
        ("pattern", json!("recursive")),
    ] {
        let mut bad = d.clone();
        bad["components"][0]["wakes"][0][name] = value;
        assert!(fx(&bad).is_err(), "{name}");
    }
    Ok(())
}
#[test]
fn splitting_and_rejoining_are_events_not_continuous_emission() -> Result<()> {
    let mut d: V = serde_json::from_slice(include_bytes!("../examples/wing92.mcfx.json"))?;
    d["components"][0]["wakes"] =
        json!([{"kind":"split","id":"fork"},{"kind":"merge","id":"join"}]);
    let r = wake::report(&d, "swift")?;
    let h = r["hits"].as_array().unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[0]["tick"], 73);
    assert_eq!(h[1]["tick"], 192);
    for hit in h {
        assert_eq!(hit["members"].as_array().unwrap().len(), 5);
    }
    Ok(())
}
#[test]
fn final_cadence_includes_changed_grain_sizes() -> Result<()> {
    for (source, expected) in [
        (&include_bytes!("../examples/skim93.mcfx.json")[..], 273),
        (&include_bytes!("../examples/yz93_c.mcfx.json")[..], 271),
    ] {
        let fx = Effect::parse(source)?;
        let actual = fx
            .source_profile()
            .unwrap()
            .iter()
            .map(|tick| tick.alive())
            .max()
            .unwrap();
        assert_eq!(actual, expected);
        assert_eq!(fx.cadence_report().unwrap().after.alive, actual);
    }
    Ok(())
}

#[test]
fn library_install_keeps_instance_names_and_renames_the_source() -> Result<()> {
    let mut d = base();
    d["components"][0]["wakes"][0]["members"] = json!(["bird", "wing"]);
    d["components"][0]["nudges"][0]["member"] = json!("bird");
    let group = c::group_snapshot(&d, "bird")?;
    let mut dest = base();
    c::install(&mut dest, "second", &group)?;
    let c = &c::definitions(&dest)?[1];
    assert_eq!(c.wakes[0].members, ["second", "wing"]);
    assert_eq!(c.nudges[0].member, "second");
    assert_eq!(dest["components"][0], base()["components"][0]);
    Ok(())
}

#[test]
fn motion_feedback_does_not_fill_the_wing_projection() -> Result<()> {
    let mut d = base();
    let q = c::trail::Request {
        member: "wing".into(),
        other: "bird".into(),
        tick: 10,
        start: 4,
        end: 11,
        ..Default::default()
    };
    let a = c::trail::inspect(&d, "bird", &q)?;
    d["components"][0]["wakes"][0]["size"] = json!(8.0);
    d["components"][0]["wakes"][0]["inherit"] = json!(1.);
    let b = c::trail::inspect(&d, "bird", &q)?;
    assert_eq!(a, b);
    Ok(())
}
