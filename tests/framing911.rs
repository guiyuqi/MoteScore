//! Window separation, framing loss and fallback to historical decisions.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    component::encounter::{self as e, Settings},
};
use serde_json::{Value as V, json};
fn birds() -> V {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"shadows",
    "timeline":{"duration_ticks":48,"loop":false},
    "emitters":[{"id":"dot","source":{"type":"generator","kind":"ring","settings":{"count":{"const":6},"radius":{"const":0.06}}},
    "schedule":{"type":"repeating","start_tick":0,"end_tick":47,"interval_ticks":1},
    "output":{"particle":"minecraft:dust","config":{"color":{"const":[0.6,0.5,1.]},"scale":{"const":1.2}}}}],
    "components":[{"id":"pair","layers":["dot"],"motion":{"keys":[{"tick":0,"offset":[0,3,0]}]},
    "instances":[{"id":"wing","offset":[0.,0.,2.]}]}]})
}
fn balanced() -> Settings {
    Settings {
        preference: "balanced".into(),
        ..Default::default()
    }
}
#[test]
fn four_camera_evidence_is_bounded_and_points_to_actual_ticks() -> Result<()> {
    let r = e::diagnose(&birds(), "pair", &balanced())?;
    assert_eq!(r["estimated"], true);
    assert_eq!(r["history_ticks"], 12);
    assert_eq!(r["redraw_ticks"], 3);
    assert_eq!(r["speed"], 0.);
    assert_eq!(r["deviation"], 0.);
    assert_eq!(r["acceleration"], 0.);
    assert_eq!(r["compactness"], 1.);
    assert_eq!(r["views"][1]["fresh"], 0.);
    for v in r["views"].as_array().unwrap() {
        for (i, label) in ["fresh", "redraw", "tail"].iter().enumerate() {
            let avg = v[*label].as_f64().unwrap();
            let hi = v["peak_risks"][i].as_f64().unwrap();
            assert!(avg >= 0. && avg <= hi + 1e-9 && hi <= 1.);
            assert!(v["peak_ticks"][i].as_u64().unwrap() < 48);
            if v["view"] == "front" {
                assert!(avg > 0.)
            }
        }
    }
    Ok(())
}
#[test]
fn the_tail_can_bridge_a_silent_gap_without_simultaneous_births() -> Result<()> {
    let mut d = birds();
    // Translate two short pulses through the same line of sight four ticks
    // apart. Their refresh windows are disjoint.
    d["emitters"][0]["schedule"]["interval_ticks"] = json!(20);
    d["components"][0]["instances"][0]["timing"] = json!({"start":4});
    let r = e::diagnose(&d, "pair", &balanced())?;
    let v = &r["views"][0];
    assert_eq!(v["fresh"], 0.);
    assert_eq!(v["redraw"], 0.);
    assert!(v["tail"].as_f64().unwrap() > 0.);
    assert!(v["peak_ticks"][2].as_u64().unwrap() >= 4);
    assert_eq!(r["space_mean"], 0.);
    Ok(())
}
#[test]
fn near_edge_penalty_is_view_specific_even_before_clipping() -> Result<()> {
    let d: V = serde_json::from_slice(include_bytes!("../examples/gy91_b.mcfx.json"))?;
    let settings = balanced();
    let r = e::diagnose(&d, "goose", &settings)?;
    let edge = &r["views"][3];
    assert_eq!(edge["edge"]["watch"], true);
    assert_eq!(edge["cut_births"], 0);
    assert!(edge["margin_loss"].as_f64().unwrap() > 0.);
    let none = e::diagnose(
        &d,
        "goose",
        &Settings {
            margin: 0.,
            ..settings
        },
    )?;
    assert_eq!(none["views"][3]["margin_loss"], 0.);
    assert_eq!(none["views"][3]["edge"]["watch"], false);
    assert_eq!(
        r["views"][3]["edge"]["margin_px"],
        none["views"][3]["edge"]["margin_px"]
    );
    assert!(none["score"].as_f64() < r["score"].as_f64());
    Ok(())
}
#[test]
fn explicit_preferences_validate_and_legacy_round_trips_without_new_fields() -> Result<()> {
    let s = Settings::default();
    let raw = serde_json::to_value(&s)?;
    assert!(raw.get("preference").is_none() && raw.get("margin").is_none());
    assert_eq!(serde_json::from_value::<Settings>(raw)?, s);
    let d = birds();
    let mut scores = vec![];
    for name in ["outline", "balanced", "motion", "frame", "original"] {
        let mode = Settings {
            preference: name.into(),
            ..s.clone()
        };
        let r = e::diagnose(&d, "pair", &mode)?;
        assert_eq!(r["preference"], name);
        scores.push(r["score"].as_f64().unwrap());
    }
    assert!(scores[0] > scores[2]);
    for bad in [
        json!({"preference":"fast"}),
        json!({"margin":-1}),
        json!({"margin":181}),
    ] {
        assert!(e::diagnose(&d, "pair", &serde_json::from_value(bad)?).is_err());
    }
    Ok(())
}
#[test]
fn balanced_plan_preserves_per_tick_appearance_and_checks_all_views() -> Result<()> {
    let d = birds();
    let s = balanced();
    let (r, b) = e::plan(&d, "pair", &s)?;
    assert_eq!(r["changed"], true);
    assert!(r["after"]["score"].as_f64() < r["before"]["score"].as_f64());
    for i in 0..4 {
        assert!(
            r["after"]["views"][i]["cut_births"].as_u64()
                <= r["before"]["views"][i]["cut_births"].as_u64()
        );
    }
    assert_eq!(e::settings(&b, "pair")?, s);
    assert_eq!(e::diagnose(&b, "pair", &s)?["speed"], r["after"]["speed"]);
    let old = Effect::parse(&serde_json::to_vec(&d)?)?;
    let new = Effect::parse(&serde_json::to_vec(&b)?)?;
    for t in 0..48 {
        let x = old.frame(t)?;
        let y = new.frame(t)?;
        assert_eq!(x.len(), y.len());
        for (u, v) in x.iter().zip(y) {
            assert_eq!((u.emitter, u.index, &u.dust), (v.emitter, v.index, &v.dust));
        }
    }
    Ok(())
}
