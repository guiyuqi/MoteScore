//! Full-screen cost, contribution of every linked light and three lantern controls.
use anyhow::{Context, Result};
use mcfx::effect::{Effect, stroke::palette::Score};
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};
use serde_json::json;

#[test]
fn every_link_reaches_real_targets_without_moving_or_resizing_them() -> Result<()> {
    for (id, duration, peak, count, limit, zones, attention) in [
        ("ferry82", 320, 45, 9138, 488, 3, true),
        ("mote82", 320, 12, 2022, 114, 2, true),
        ("glow82", 240, 12, 948, 54, 1, false),
        ("warm82", 240, 12, 948, 54, 1, false),
        ("touch82", 240, 12, 948, 54, 1, false),
    ] {
        let doc = source(id)?;
        let full = check(&doc, duration, peak, count, limit)?;
        let lighting = Score::read(&doc)?
            .lighting
            .context("missing light tracks")?;
        assert!(lighting.unified);
        assert_eq!(lighting.layers.len(), zones);
        assert_eq!(lighting.attention.enabled, attention);
        for (i, layer) in lighting.layers.iter().enumerate() {
            let mut modified = doc.clone();
            assert!(layer.link.is_some());
            let slot = &mut modified["color_score"]["lighting"]["layers"][i];
            slot["enabled"] = json!(false);
            let off = Effect::parse(&serde_json::to_vec(&modified)?)?;
            let diff = full.sampling_delta(&off)?;
            assert!(
                diff.identical && diff.output_recolored > 0 && diff.output_resized == 0,
                "{id} {} {diff:?}",
                layer.id
            );
            for t in 0..duration {
                let frame = full.frame(t)?;
                let dark = off.frame(t)?;
                for (a, b) in frame.iter().zip(&dark) {
                    if !layer.layers.iter().any(|k| k == a.emitter) {
                        assert_eq!(a, b, "{id} {} {} tick={t}", layer.id, a.emitter);
                    }
                }
            }
            // A spatial grade alone must not explain the result. Test the
            // actual transfer of colour, with geometry and gain unchanged.
            let mut plain = doc.clone();
            plain["color_score"]["lighting"]["layers"][i]["link"]["mix"] = json!(0.);
            let apart = Effect::parse(&serde_json::to_vec(&plain)?)?;
            let diff = full.sampling_delta(&apart)?;
            assert!(
                diff.identical && diff.output_recolored > 0 && diff.output_resized == 0,
                "{id} {} {diff:?}",
                layer.id
            );
        }
        let mut dry = doc;
        dry["color_score"]
            .as_object_mut()
            .unwrap()
            .remove("lighting");
        let off = Effect::parse(&serde_json::to_vec(&dry)?)?;
        let diff = full.sampling_delta(&off)?;
        assert!(
            diff.identical && diff.output_resized == 0 && diff.output_recolored > 10,
            "{id} {diff:?}"
        );
    }
    Ok(())
}

#[test]
fn original_flat_and_borrowed_lantern_have_the_same_9138_sites() -> Result<()> {
    let prev = source("lamp81")?;
    let mut a = source("den82_a")?;
    let original = check(&a, 320, 45, 9138, 488)?;
    for key in ["id", "label"] {
        a[key] = prev[key].clone();
    }
    assert_eq!(prev, a);
    let mut pairs = vec![];
    for id in ["den82_b", "den82_c"] {
        let doc = source(id)?;
        let fx = check(&doc, 320, 45, 9138, 488)?;
        let diff = original.sampling_delta(&fx)?;
        assert!(
            diff.identical
                && diff.compared == 9138
                && diff.output_recolored > 0
                && diff.output_resized == 0,
            "{id} {diff:?}"
        );
        for t in 0..320 {
            for (x, y) in original.frame(t)?.iter().zip(fx.frame(t)?) {
                if !matches!(
                    x.emitter,
                    "wood" | "high" | "north" | "north_mid" | "east" | "east_mid"
                ) {
                    assert_eq!(x, &y, "{id}, tick {t}");
                }
            }
        }
        pairs.push(fx);
    }
    let diff = pairs[0].sampling_delta(&pairs[1])?;
    assert!(diff.identical && diff.output_recolored > 0 && diff.output_resized == 0);
    Ok(())
}
