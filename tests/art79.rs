//! Re-open saved GUI artifacts, not an independent hand-written recipe.
use anyhow::{Context, Result};
use mcfx::effect::Effect;
use serde_json::Value;

fn source(id: &str) -> Result<Value> {
    let doc: Value = serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json"))?)?;
    assert_eq!(doc["id"], id);
    Ok(doc)
}

fn check(doc: &Value, duration: u32, peak: usize, total: usize, limit: u64) -> Result<Effect> {
    let id = doc["id"].as_str().unwrap();
    let fx = Effect::parse(&serde_json::to_vec(doc)?)?;
    assert_eq!(doc["timeline"]["duration_ticks"], duration);
    let r = fx.cadence_report().context("missing cadence analysis")?;
    assert!(r.warning.is_empty(), "{id} {}", r.warning);
    assert_eq!((r.before.peak, r.before.total), (peak, total));
    assert_eq!((r.after.peak, r.after.total), (peak, total));
    let life = fx.lifetime_range().context("missing lifetime")?;
    assert_eq!(r.after.alive, life.expected);
    assert_eq!(r.alive_limit, limit);
    if id != "lu79_a" {
        assert!(life.upper <= limit, "{id} {life:?}");
    }
    // Seek backwards to catch stale brush, sweep or wind state.
    let mut count = (0, 0);
    for t in (0..duration).rev() {
        let frame = fx.frame(t)?;
        count.0 = count.0.max(frame.len());
        count.1 += frame.len();
        for layer in &r.layers {
            assert_eq!(
                frame.iter().filter(|s| s.emitter == layer.id).count(),
                layer.frames[t as usize].after as usize,
                "{id} {} t={t}",
                layer.id
            );
        }
    }
    assert_eq!(count, (peak, total));
    for layer in &r.layers {
        assert!(
            layer
                .screen
                .as_ref()
                .context("missing screen profile")?
                .warning
                .is_empty()
        );
    }
    Ok(fx)
}

#[test]
fn stem_inner_and_outer_bloom_then_frost_within_existing_slots() -> Result<()> {
    for (id, peak, total, limit, n) in [
        ("frost79", 45, 9138, 488, 16),
        ("petal79", 12, 2022, 114, 3),
    ] {
        let mut doc = source(id)?;
        let fx = check(&doc, 320, peak, total, limit)?;
        let layers = doc["emitters"].as_array_mut().unwrap();
        assert_eq!(layers.len(), n);
        let mut glints = Vec::new();
        for l in layers {
            let r = l
                .as_object_mut()
                .unwrap()
                .remove("refine")
                .context("missing ink")?;
            assert_eq!(r["locked"], true);
            assert_eq!(r["marks"].as_array().unwrap().len(), 2);
            if let Some(t) = r["sweep"]["start"].as_u64() {
                let start = l["schedule"]["start_tick"].as_u64().unwrap();
                assert!(start < t && t < r["sweep"]["end"].as_u64().unwrap());
                glints.push((start, t));
            }
        }
        assert_eq!(glints.len(), if n == 16 { 12 } else { 2 });
        assert!(
            glints
                .windows(2)
                .all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1)
        );
        assert!(glints.last().unwrap().0 < glints[0].1);
        let unpainted = Effect::parse(&serde_json::to_vec(&doc)?)?;
        let delta = unpainted.sampling_delta(&fx)?;
        assert!(
            delta.identical && delta.recolored > 0 && delta.resized > 0,
            "{delta:?}"
        );
        assert_eq!(delta.compared, total as u64);
    }
    Ok(())
}

#[test]
fn progression_adds_dabs_and_time_without_redrawing_the_branch() -> Result<()> {
    let plain = check(&source("pin79")?, 240, 12, 948, 54)?;
    for id in ["touch79", "tint79"] {
        let doc = source(id)?;
        let fx = check(&doc, 240, 12, 948, 54)?;
        let diff = plain.sampling_delta(&fx)?;
        assert!(diff.identical && diff.recolored > 0 && diff.resized > 0);
        let ink = &doc["emitters"][0]["refine"];
        assert_eq!(ink["marks"].is_array(), id == "touch79");
        assert_eq!(ink["sweep"].is_object(), id == "tint79");
    }
    Ok(())
}

#[test]
fn same_size_request_different_sample_contracts_against_original_snow() -> Result<()> {
    let old = source("snow78")?;
    let mut a = source("lu79_a")?;
    let origin = check(&a, 320, 45, 9138, 488)?;
    a["id"] = old["id"].clone();
    a["label"] = old["label"].clone();
    assert_eq!(a, old);
    assert!(origin.lifetime_range().unwrap().upper > 488);
    for (name, lock) in [("lu79_b", false), ("lu79_c", true)] {
        let mut d = source(name)?;
        let changed = check(&d, 320, 45, 9138, 488)?;
        let diff = origin.sampling_delta(&changed)?;
        assert_eq!(diff.identical, lock);
        assert!(diff.resized > 9000);
        if lock {
            assert_eq!(
                (
                    diff.compared,
                    diff.moved,
                    diff.unpaired,
                    diff.reassigned,
                    diff.recolored
                ),
                (9138, 0, 0, 0, 0)
            );
        } else {
            assert_eq!(diff.first_change, Some(38));
            assert!(diff.moved > 0 && diff.unpaired > 0);
        }
        d["id"] = old["id"].clone();
        d["label"] = old["label"].clone();
        for l in d["emitters"].as_array_mut().unwrap() {
            let ink = l
                .as_object_mut()
                .unwrap()
                .remove("refine")
                .context("missing finish")?;
            assert_eq!(ink["locked"], lock);
            assert_eq!(ink["base"]["size"], 0.74 / 0.78);
        }
        assert_eq!(old, d);
    }
    Ok(())
}
