//! Exercise the actual Studio sources through the production sampler.
use anyhow::{Context, Result};
use mcfx::effect::Effect;
use serde_json::{Value, json};

fn source(id: &str) -> Result<Value> {
    let d: Value = serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json"))?)?;
    assert_eq!(d["id"], id);
    assert!(id.len() <= 7, "{id} cannot fit the generated fx namespace");
    Ok(d)
}

fn playback(id: &str, ticks: usize, peak: usize, total: usize, alive: u64) -> Result<Effect> {
    let doc = source(id)?;
    assert_eq!(doc["timeline"]["duration_ticks"], ticks);
    let fx = Effect::parse(&serde_json::to_vec(&doc)?)?;
    let r = fx.cadence_report().context(id.to_owned())?;
    assert!(r.warning.is_empty(), "{id}: {}", r.warning);
    assert_eq!((r.before.peak, r.before.total), (peak, total), "{id}");
    assert_eq!(r.after.total, total, "{id}");
    assert!(
        r.after.peak <= peak && r.after.alive <= alive && r.after.alive <= r.alive_limit,
        "{id}"
    );
    for layer in &r.layers {
        let report = layer.screen.as_ref().context("screen report")?;
        assert!(
            report.warning.is_empty(),
            "{id}/{}: {}",
            layer.id,
            report.warning
        );
        assert_eq!(report.frames.len(), ticks);
        assert!(report.frames.iter().any(|m| m.active));
        assert!(report.frames.iter().all(|m| m.longest_px.is_finite()));
    }
    let mut actual = (0, 0);
    for t in 0..ticks {
        let frame = fx.frame(t as u32)?;
        for layer in &r.layers {
            let count = frame.iter().filter(|p| p.emitter == layer.id).count();
            assert_eq!(
                count, layer.frames[t].after as usize,
                "{id}/{} at {t}",
                layer.id
            );
        }
        actual.0 = actual.0.max(frame.len());
        actual.1 += frame.len();
    }
    assert_eq!(actual, (r.after.peak, total), "{id}");
    Ok(fx)
}

#[test]
fn willow_roots_stay_fixed_and_each_leaf_follows_until_its_own_release() -> Result<()> {
    for (id, peak, total, alive) in [("willow", 45, 9138, 488), ("twig76", 12, 2022, 114)] {
        let fx = playback(id, 320, peak, total, alive)?;
        assert!(fx.frame(1)?.is_empty());
        assert!(!fx.frame(164)?.is_empty());
        for t in 293..320 {
            assert!(fx.frame(t)?.is_empty());
        }
        for (stem, leaf, release) in [("deep", "gold", 143), ("pale", "amber", 152)] {
            let map = |id, t, point| fx.layer_map(id, t).unwrap().point(point);
            let root = map(stem, 0, [0.; 3]);
            let bud = [-0.16, -1.49, 0.11];
            for t in 0..=239 {
                assert_eq!(map(stem, t, [0.; 3]), root, "{id}/{stem} at {t}");
            }
            assert_ne!(map(stem, 132, bud), map(stem, 164, bud));
            if id == "twig76" && leaf == "amber" {
                continue;
            }
            for t in 0..=release {
                assert_eq!(map(stem, t, bud), map(leaf, t, bud), "{id}/{leaf} at {t}");
            }
            let after = release + 21;
            assert!(
                map(leaf, after, bud)[1] + 0.5 < map(stem, after, bud)[1],
                "{id}/{leaf}"
            );
        }
    }
    Ok(())
}

#[test]
fn hand_drawn_segments_appear_on_each_lesson_and_hold_preserves_the_echo() -> Result<()> {
    for (id, policy) in [
        ("slow76", "detail"),
        ("turn76", "motion"),
        ("lend76", "motion"),
    ] {
        let fx = playback(id, 240, 12, 948, 54)?;
        assert!(!fx.frame(96)?.is_empty());
        let doc = source(id)?;
        let settings = &doc["emitters"][0]["cadence"]["screen"];
        assert_eq!(settings["segments"][0]["policy"], policy);
        assert_eq!(
            settings["balance"],
            if id == "slow76" { "even" } else { "joint" }
        );
        if id == "lend76" {
            let windows = &doc["emitters"][1]["cadence"]["screen"]["segments"];
            assert_eq!(windows[0]["policy"], "hold");
            assert_eq!(windows[2]["policy"], "hold");
            let echo = fx.cadence_report().unwrap().layer("echo").unwrap();
            for (t, f) in echo.frames.iter().enumerate() {
                if !(78..141).contains(&t) {
                    assert!(
                        f.after >= f.before,
                        "echo lent during a protected segment at {t}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn three_tail_trials_only_change_balance_in_the_authorized_window() -> Result<()> {
    let original = source("fin_c")?;
    let previous = Effect::parse(&serde_json::to_vec(&original)?)?;
    for (id, mode) in [
        ("liu_a", None),
        ("liu_b", Some("even")),
        ("liu_c", Some("joint")),
    ] {
        let mut expected = original.clone();
        let trial = source(id)?;
        expected["id"] = json!(id);
        expected["label"] = trial["label"].clone();
        if let Some(mode) = mode {
            for i in 4..=5 {
                expected["emitters"][i]["cadence"]["screen"]["balance"] = json!(mode);
            }
        }
        assert!(
            trial == expected,
            "{id} unexpectedly changed geometry or timing"
        );
        let fx = playback(id, 300, 42, 4546, 248)?;
        for t in 0..300 {
            let keep = |name: &str| {
                mode.is_none()
                    || !(133..259).contains(&t)
                    || !matches!(name, "tail_high" | "tail_low")
            };
            let a = previous.frame(t)?;
            let b = fx.frame(t)?;
            assert!(
                a.iter()
                    .filter(|p| keep(p.emitter))
                    .eq(b.iter().filter(|p| keep(p.emitter))),
                "{id} modified a protected mark at {t}"
            );
        }
    }
    Ok(())
}
