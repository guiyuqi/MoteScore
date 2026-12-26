//! Regression fixtures for the 0.60 water and contact lessons.
use anyhow::Result;
use mcfx::effect::{CHILD_INDEX, Effect, PROTECTED_INDEX};
use serde_json::{Value, json};

const A: &[u8] = include_bytes!("../examples/xy_a.mcfx.json");
const B: &[u8] = include_bytes!("../examples/xy_b.mcfx.json");
const C: &[u8] = include_bytes!("../examples/xy_c.mcfx.json");
const SWEEP: &[u8] = include_bytes!("../examples/dianbo.mcfx.json");

fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}

#[test]
fn water_original_flight_and_counts_are_preserved() -> Result<()> {
    let mut old: Value = serde_json::from_slice(include_bytes!("../examples/xianyue.mcfx.json"))?;
    let a: Value = serde_json::from_slice(A)?;
    for key in ["id", "label"] {
        old[key] = a[key].clone()
    }
    assert_eq!(old, a);
    let reference = Effect::parse(A)?;
    for bytes in [B, C] {
        let doc: Value = serde_json::from_slice(bytes)?;
        assert_eq!(doc["emitters"][0], a["emitters"][0]);
        let e = Effect::parse(bytes)?;
        assert!(e.counts.peak <= reference.counts.peak && e.counts.total <= reference.counts.total);
        let hits = &e.contact_report().unwrap().hits;
        assert_eq!(hits[0].tick, 130);
        let p = reference.probe_position("swallow", 5, 129).unwrap();
        let q = reference.probe_position("swallow", 5, 130).unwrap();
        for i in 0..3 {
            let expected = p[i] + (q[i] - p[i]) * hits[0].fraction;
            assert!((expected - hits[0].position[i]).abs() < 1e-8)
        }
    }
    let main = Effect::parse(SWEEP)?;
    let take = main.contact_report().unwrap();
    assert!(main.counts.peak <= 91 && main.counts.total <= 14450);
    assert_eq!((take.dropped, take.clipped, take.secondary), (0, 0, 4));
    let stays: Vec<_> = take
        .hits
        .iter()
        .filter(|h| h.rule == 3)
        .map(|h| h.tick)
        .collect();
    assert_eq!(stays, [128, 129, 130, 131]);
    let drop = Effect::parse(include_bytes!("../examples/yidi.mcfx.json"))?;
    assert!(drop.counts.peak <= 24 && drop.counts.total <= 3666);
    assert_eq!(drop.contact_report().unwrap().hits[0].tick, 130);
    Ok(())
}

#[test]
fn water_contact_retargets_and_disappears_above_the_plane() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(C)?;
    doc["contacts"]["surfaces"][0]["center"][1] = json!(1.15);
    let raised = parse(&doc)?;
    assert!(raised.contact_report().unwrap().hits[0].tick < 130);
    for key in doc["emitters"][0]["transform"]["translation"]["keyframes"]
        .as_array_mut()
        .unwrap()
    {
        key["value"][1] = json!(key["value"][1].as_f64().unwrap() + 2.);
    }
    let clear = parse(&doc)?;
    let report = clear.contact_report().unwrap();
    assert!(report.hits.is_empty());
    assert_eq!((report.emitted, report.secondary), (0, 0));
    for tick in 0..240 {
        assert!(clear.frame(tick)?.iter().all(
            |p| !matches!(p.emitter, "splash" | "echo") && p.index & CHILD_INDEX != CHILD_INDEX
        ));
    }
    Ok(())
}

#[test]
fn water_thinning_and_scheduling_cannot_move_contact_points() -> Result<()> {
    let main = Effect::parse(SWEEP)?;
    let mut doc: Value = serde_json::from_slice(SWEEP)?;
    doc["emitters"][0]["schedule"]["interval_ticks"] = json!(7);
    doc["emitters"][0]["density"] = json!({"const":0.3});
    let reduced = parse(&doc)?;
    assert!(reduced.counts.total < main.counts.total);
    assert_eq!(
        serde_json::to_value(&main.contact_report().unwrap().hits)?,
        serde_json::to_value(&reduced.contact_report().unwrap().hits)?
    );
    Ok(())
}

#[test]
fn water_three_exercises_keep_motion_independent_of_visual_admission() -> Result<()> {
    let sparks = Effect::parse(include_bytes!("../examples/spark60.mcfx.json"))?;
    let hits = &sparks.contact_report().unwrap().hits;
    for i in 0..8 {
        assert_eq!(hits.iter().filter(|h| h.point == i).count(), 4);
    }
    let shower = Effect::parse(include_bytes!("../examples/rain60.mcfx.json"))?;
    let rain = shower.contact_report().unwrap();
    assert_eq!((rain.hits.len(), rain.merged), (18, 3));
    assert!(rain.dropped > 0 && shower.counts.peak <= 37);
    // Both inputs disappear, even though the second ripple is merged.
    let f = shower.frame(45)?;
    for i in [1, 2] {
        assert!(
            !f.iter()
                .any(|s| s.emitter == "shower" && (s.index & !PROTECTED_INDEX) == i)
        );
    }
    let veil = Effect::parse(include_bytes!("../examples/veil60.mcfx.json"))?;
    let timeline = &veil.contact_report().unwrap().hits;
    for (rule, expected) in [(1, 76), (2, 108)] {
        assert_eq!(
            timeline.iter().find(|h| h.rule == rule).unwrap().tick,
            expected
        );
    }
    for t in [75, 76, 108, 140] {
        let row = veil.frame(t)?;
        let pin = row
            .iter()
            .find(|p| p.emitter == "comet" && p.index & !PROTECTED_INDEX == 0)
            .unwrap();
        assert_eq!(pin.dust.color == [0.2, 0.79, 1.], t >= 76);
    }
    Ok(())
}
