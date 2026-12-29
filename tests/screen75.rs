//! Screen continuity contracts independent of the archived game recordings.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::{Value, json};

fn sketch() -> Value {
    serde_json::from_str(include_str!("../examples/line75.mcfx.json")).unwrap()
}
fn compile(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}

#[test]
fn guard_rejects_out_of_range_or_misspelt_controls() {
    for (key, value) in [
        ("max_break_px", json!(3.99)),
        ("max_break_px", json!(2049)),
        ("max_missing_ticks", json!(0)),
        ("max_missing_ticks", json!(33)),
        ("continuity", json!("protected")),
        ("max_gap", json!(40)),
    ] {
        let mut v = sketch();
        v["emitters"][0]["cadence"]["screen"][key] = value;
        assert!(compile(&v).is_err(), "accepted {key}");
    }
}

#[test]
fn legacy_strokes_keep_their_original_budget_and_locations() -> Result<()> {
    let mut v: Value = serde_json::from_str(include_str!("../examples/line74.mcfx.json"))?;
    let old = compile(&v)?;
    let sc = &mut v["emitters"][0]["cadence"]["screen"];
    sc["continuity"] = json!("off");
    sc["max_break_px"] = json!(4);
    sc["max_missing_ticks"] = json!(1);
    let off = compile(&v)?;
    for t in 0..240 {
        assert_eq!(old.frame(t)?, off.frame(t)?);
    }
    Ok(())
}

#[test]
fn a_painted_blank_excludes_the_arc_but_does_not_erase_the_original_points() -> Result<()> {
    let mut v = sketch();
    let mut reference = v.clone();
    reference["emitters"][0]["cadence"]
        .as_object_mut()
        .unwrap()
        .remove("screen");
    let baseline = compile(&reference)?;
    v["emitters"][0]["cadence"]["screen"]["rules"] = json!([
        {"action":"blank","arc":[0,1]},
        {"action":"essential","arc":[0.1,0.9]}
    ]);
    let blank = compile(&v)?;
    let stats = blank.cadence_report().unwrap().layers[0]
        .screen
        .as_ref()
        .unwrap();
    assert!(stats.moves.is_empty());
    assert!(
        stats
            .frames
            .iter()
            .all(|f| !f.active && f.missing_ticks == 0 && !f.vanished)
    );
    for t in 0..240 {
        assert_eq!(baseline.frame(t)?, blank.frame(t)?);
    }
    Ok(())
}

#[test]
fn local_rules_reset_persistent_gaps_and_never_borrow_across_cuts() -> Result<()> {
    let mut v = sketch();
    let cadence = &mut v["emitters"][0]["cadence"];
    cadence["boundaries"] = json!([58, 101, 150]);
    cadence["screen"]["rules"] = json!([{"action":"blank","start":90,"end":101}]);
    let effect = compile(&v)?;
    let stats = effect.cadence_report().unwrap().layers[0]
        .screen
        .as_ref()
        .unwrap();
    assert!(
        stats.frames[90..101]
            .iter()
            .all(|f| f.missing_ticks == 0 && !f.active)
    );
    assert!(stats.frames[101].missing_ticks <= 1);
    assert!(stats.frames.iter().any(|f| f.missing_ticks > 1));
    assert!(!stats.moves.is_empty());
    for m in &stats.moves {
        for k in [58, 101, 150] {
            assert_eq!(m.source < k, m.target < k);
        }
    }
    let repeated = compile(&v)?;
    assert_eq!(
        serde_json::to_value(effect.cadence_report())?,
        serde_json::to_value(repeated.cadence_report())?
    );
    Ok(())
}
