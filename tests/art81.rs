//! Exercise the source saved by real Studio controls, including every costed tick.
use anyhow::{Context, Result};
use mcfx::effect::{Effect, stroke::palette::Score};
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

#[test]
fn exercises_and_both_lamps_keep_all_sites_when_lit() -> Result<()> {
    for (id, duration, peak, count, limit, zones, attention) in [
        ("lamp81", 320, 45, 9138, 488, 4, true),
        ("wick81", 320, 12, 2022, 114, 2, true),
        ("pool81", 240, 12, 948, 54, 1, false),
        ("hues81", 240, 12, 948, 54, 2, false),
        ("gaze81", 240, 12, 948, 54, 0, true),
    ] {
        let mut doc = source(id)?;
        let fx = check(&doc, duration, peak, count, limit)?;
        let stack = Score::read(&doc)?
            .lighting
            .context("missing light tracks")?;
        assert_eq!(stack.layers.len(), zones);
        assert_eq!(stack.attention.enabled, attention);
        // No inactive demonstrations. Removing any single light or the
        // attention track must change at least one exported six-decimal RGB.
        for layer in 0..zones + usize::from(attention) {
            let mut solo = doc.clone();
            let lighting = &mut solo["color_score"]["lighting"];
            if layer == zones {
                lighting["attention"]["enabled"] = false.into();
            } else {
                lighting["layers"][layer]["enabled"] = false.into();
            }
            let d = fx.sampling_delta(&Effect::parse(&serde_json::to_vec(&solo)?)?)?;
            assert!(
                d.identical && d.output_resized == 0 && d.output_recolored > 0,
                "{id} layer {layer} {d:?}"
            );
        }
        doc["color_score"]
            .as_object_mut()
            .unwrap()
            .remove("lighting");
        let unlit = Effect::parse(&serde_json::to_vec(&doc)?)?;
        let d = unlit.sampling_delta(&fx)?;
        assert!(
            d.identical && d.resized == 0 && d.output_recolored > 40,
            "{id} {d:?}"
        );
    }
    Ok(())
}

#[test]
fn dye_autumn_original_and_two_lighting_policies_share_every_sample() -> Result<()> {
    let old = source("maple80")?;
    let mut a = source("qiu81_a")?;
    let original = check(&a, 320, 45, 9138, 488)?;
    for field in ["id", "label"] {
        a[field] = old[field].clone();
    }
    assert_eq!(old, a);
    for id in ["qiu81_b", "qiu81_c"] {
        let doc = source(id)?;
        let fx = check(&doc, 320, 45, 9138, 488)?;
        let d = original.sampling_delta(&fx)?;
        assert!(
            d.identical && d.resized == 0 && d.compared == 9138,
            "{id} {d:?}"
        );
        if id == "qiu81_b" {
            assert_eq!(
                (d.output_recolored, d.first_output_appearance),
                (2140, Some(75))
            );
        } else {
            assert!(d.output_recolored > 0 && d.output_recolored < 2140, "{d:?}");
            assert_eq!(Score::read(&doc)?.lighting.unwrap().layers[0].id, "pool");
        }
        // Compare the emitted sites in order, so a stray leaf change is
        // caught even if the global cost and number of recolours are equal.
        for tick in 0..320 {
            for (x, y) in original.frame(tick)?.iter().zip(fx.frame(tick)?) {
                if !matches!(x.emitter, "wood" | "high" | "low") {
                    assert_eq!(x, &y, "{id} t={tick}");
                }
            }
        }
    }
    Ok(())
}
