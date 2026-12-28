//! Validate the screen pass against the same 0.73 material plan used by the
//! editor. No renderer, network, or external worlds required.
use anyhow::Result;
use mcfx::effect::{Effect, cadence::screen::Camera};
use serde_json::{Value, json};

fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn sample() -> Value {
    serde_json::from_str(include_str!("../examples/line74.mcfx.json")).unwrap()
}
fn reference(v: &Value) -> Result<Effect> {
    let mut v = v.clone();
    for row in v["emitters"].as_array_mut().unwrap() {
        if let Some(c) = row["cadence"].as_object_mut() {
            c.remove("screen");
        }
    }
    parse(&v)
}

#[test]
fn camera_and_local_rule_contract() {
    for bad in [
        json!({"cameras":[]}),
        json!({"cameras":[{"weight":0}]}),
        json!({"cameras":[{"name":"p"},{"name":" p"}]}),
        json!({"cameras":[{"eye":[0,0,2],"target":[0,0,0],"end_eye":[0,0,-2]}]}),
        json!({"cameras":[{"fov":145}]}),
        json!({"rules":[{"arc":[0.6,0.1]}]}),
        json!({"rules":[{"start":243}]}),
        json!({"lend":1.2}),
        json!({"spacng_px":3}),
        json!({"group":"?"}),
        json!({"rules":[{"action":"jump"}]}),
    ] {
        let mut v = sample();
        v["emitters"][0]["cadence"]["screen"] = bad.clone();
        assert!(parse(&v).is_err(), "accepted {bad}");
    }
    let mut v = sample();
    v["emitters"][0]["cadence"]["mode"] = "smart".into();
    assert!(parse(&v).is_err());
    let c = Camera::default();
    assert!(c.project([0., 3., 12.], 0, 96).is_none());
    assert!(c.project([100., 3., 0.], 0, 96).unwrap()[0] > 1280.);
}
#[test]
fn protected_or_invisible_arc_is_unchanged() -> Result<()> {
    let mut v = sample();
    let baseline = reference(&v)?;
    for param in [
        json!({"profile":"repair","rules":[{"action":"protect"}]}),
        json!({"profile":"repair","cameras":[{"eye":[0,3,13],"target":[0,3,15]}]}),
    ] {
        v["emitters"][0]["cadence"]["screen"] = param;
        let fx = parse(&v)?;
        let stats = fx.cadence_report().unwrap().layers[0]
            .screen
            .as_ref()
            .unwrap();
        assert!(stats.moves.is_empty());
        for t in 0..stats.frames.len() as u32 {
            assert_eq!(fx.frame(t)?, baseline.frame(t)?);
        }
    }
    Ok(())
}
#[test]
fn projected_gap_and_transfers_match_actual_frames() -> Result<()> {
    let v = sample();
    let fx = parse(&v)?;
    let original = reference(&v)?;
    let report = fx.cadence_report().unwrap();
    let c = report.layers[0].screen.as_ref().unwrap();
    assert!(c.interpolated > 0);
    assert!(c.frames.iter().map(|m| m.before - m.after).sum::<f64>() > 0.);
    assert_eq!(original.counts.total, fx.counts.total);
    assert!(fx.counts.peak <= original.counts.peak);
    for (t, m) in c.frames.iter().enumerate() {
        assert_eq!(
            fx.frame(t as u32)?.len() + m.removed as usize,
            original.frame(t as u32)?.len() + m.added as usize
        );
    }
    let second = parse(&v)?;
    assert_eq!(
        serde_json::to_value(report)?,
        serde_json::to_value(second.cadence_report())?
    );
    Ok(())
}
#[test]
fn explicit_cuts_isolate_loans_and_lend_requires_shared_consent() -> Result<()> {
    let mut doc: Value = serde_json::from_str(include_str!("../examples/share74.mcfx.json"))?;
    for e in doc["emitters"].as_array_mut().unwrap() {
        if e.get("cadence").is_some() {
            e["cadence"]["boundaries"] = json!([44, 103, 157]);
        }
    }
    for allow in [true, false] {
        if !allow {
            for e in doc["emitters"].as_array_mut().unwrap() {
                if e.get("cadence").is_some() {
                    e["cadence"]["screen"]["lend"] = json!(0);
                }
            }
        }
        let fx = parse(&doc)?;
        let mut received = 0;
        let mut donated = 0;
        for l in &fx.cadence_report().unwrap().layers {
            let c = l.screen.as_ref().unwrap();
            received += c.received;
            donated += c.donated;
            for op in &c.moves {
                for cut in [44, 103, 157] {
                    assert_eq!(op.source < cut, op.target < cut);
                }
            }
        }
        assert_eq!(received, donated);
        assert_eq!(received > 0, allow);
    }
    Ok(())
}
