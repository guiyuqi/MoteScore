//! The eight kite exercises share one production path. Check actual births and
//! visible marks, including the scene outside of the continuity pass.
use anyhow::{Context, Result};
use mcfx::effect::Effect;
use serde_json::Value;

fn doc(id: &str) -> Result<Value> {
    let d: Value = serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json"))?)?;
    // The blank-canvas exporter prepends "fx" to fit a 9-byte namespace.
    assert_eq!(d["id"], id);
    assert!(
        (1..=7).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
        "{id} cannot be created from a blank Studio canvas"
    );
    Ok(d)
}

fn cost(id: &str, ticks: usize, peak: usize, total: usize, limit: u64) -> Result<Effect> {
    let fx = Effect::parse(&serde_json::to_vec(&doc(id)?)?)?;
    let report = fx.cadence_report().context(id.to_owned())?;
    assert!(report.warning.is_empty(), "{id}: {}", report.warning);
    assert_eq!(report.before.total, total, "{id}");
    assert_eq!(report.after.total, total, "{id}");
    assert_eq!(report.after.peak, peak, "{id}");
    assert!(
        report.after.alive <= limit && report.after.alive <= report.alive_limit,
        "{id}"
    );
    let mut count = 0;
    let mut max = 0;
    for t in 0..ticks {
        let frame = fx.frame(t as u32)?;
        count += frame.len();
        max = max.max(frame.len());
        for layer in &report.layers {
            assert_eq!(
                frame.iter().filter(|x| x.emitter == layer.id).count(),
                layer.frames[t].after as usize,
                "{id} {} {t}",
                layer.id
            );
        }
    }
    assert_eq!((max, count), (peak, total), "{id}");
    let mut transfers = 0;
    for layer in &report.layers {
        let sc = layer.screen.as_ref().context("missing screen report")?;
        assert!(sc.warning.is_empty(), "{id}/{}: {}", layer.id, sc.warning);
        assert_eq!(sc.frames.len(), ticks);
        transfers += sc.moves.len();
        assert!(sc.frames.iter().any(|m| m.active));
        assert!(
            sc.frames
                .iter()
                .all(|m| m.original_px.is_finite() && m.longest_px.is_finite())
        );
    }
    assert!(transfers > 0, "{id} returned to the input schedule");
    Ok(fx)
}

#[test]
fn both_kites_have_one_flight_and_preserve_the_ribbon_knot() -> Result<()> {
    let a = doc("kite75")?;
    let b = doc("silk75")?;
    assert_eq!(a["groups"], b["groups"]);
    let left = &a["emitters"][6]["source"]["settings"];
    let right = &b["emitters"][3]["source"]["settings"];
    assert!(left["rig"].is_object());
    assert_eq!(left["rig"], right["rig"]);
    assert_eq!(left["points"], right["points"]);
    for (id, peak, total, alive) in [("kite75", 45, 9138, 488), ("silk75", 12, 2022, 114)] {
        let fx = cost(id, 320, peak, total, alive)?;
        assert!(fx.frame(1)?.is_empty());
        assert!(
            fx.frame(164)?
                .iter()
                .any(|x| matches!(x.emitter, "left_sail" | "right_sail"))
        );
        assert!((293..320).all(|t| fx.frame(t).unwrap().is_empty()));
        for t in 96..=236 {
            let foot = [0., -1.44, 0.];
            let knot = fx.layer_map("keel", t).unwrap().point(foot);
            for piece in ["left_sail", "right_sail", "silk_red", "silk_blue"] {
                if piece == "silk_blue" && id == "silk75" {
                    continue;
                }
                assert_eq!(
                    knot,
                    fx.layer_map(piece, t).unwrap().point(foot),
                    "{id}/{piece} {t}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn the_three_lessons_keep_the_original_budget_and_the_painted_blank() -> Result<()> {
    for id in ["line75", "pair75", "blank75"] {
        let fx = cost(id, 240, 12, 948, 54)?;
        assert!(!fx.frame(96)?.is_empty());
        if id == "blank75" {
            // This dry arc is an authored break in the material, tracking
            // the same area through all rotations of the open circle.
            let d = doc(id)?;
            let p = &d["emitters"][0];
            let gap = &p["source"]["settings"]["temporal"]["gaps"][0];
            let rule = &p["cadence"]["screen"]["rules"][0];
            assert_eq!(rule["action"], "blank");
            assert_eq!(gap, &rule["arc"]);
            let lo = gap[0].as_f64().unwrap();
            let hi = gap[1].as_f64().unwrap();
            for t in 0..240 {
                let map = fx.layer_map("dry_circle", t).unwrap();
                let center = map.point([0.17, 1.95, 0.18]);
                for site in fx.frame(t)? {
                    let arc = f64::from(site.index % 16384) / 8191.;
                    assert!(!(lo..=hi).contains(&arc));
                    let delta = std::array::from_fn::<_, 3, _>(|j| site.position[j] - center[j]);
                    assert!(
                        delta.iter().map(|v| v * v).sum::<f64>() > 0.1,
                        "filled the gap at {t}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn fin_trials_only_rearrange_the_two_selected_tails() -> Result<()> {
    let base = cost("fin_a", 300, 42, 4546, 260)?;
    let previous = Effect::parse(&serde_json::to_vec(&doc("fish_c")?)?)?;
    let b = cost("fin_b", 300, 42, 4546, 260)?;
    let c = cost("fin_c", 300, 42, 4546, 260)?;
    // The 120 px goal applies to captured images. A different coverage model
    // is used offline, so guard the relative result at 258 against the old
    // upper-tail estimate instead of rounding that estimate down to 120.
    let old = &base
        .cadence_report()
        .unwrap()
        .layer("tail_high")
        .unwrap()
        .screen
        .as_ref()
        .unwrap()
        .frames;
    assert!(old[250].longest_px > 200.);
    for trial in [&b, &c] {
        let upper = trial.cadence_report().unwrap().layer("tail_high").unwrap();
        let m = &upper.screen.as_ref().unwrap().frames;
        assert!(upper.frames[250].after > 0 && upper.frames[258].after > 0);
        assert!(m[250].longest_px <= 120. && m[258].longest_px <= old[258].longest_px + 1e-6);
    }
    for t in 0..300 {
        let source = base.frame(t)?;
        assert_eq!(previous.frame(t)?, source, "0.74 baseline changed at {t}");
        let protected =
            |layer: &str| !(133..259).contains(&t) || !matches!(layer, "tail_high" | "tail_low");
        for variant in [&b, &c] {
            let target = variant.frame(t)?;
            assert!(
                source
                    .iter()
                    .filter(|x| protected(x.emitter))
                    .eq(target.iter().filter(|x| protected(x.emitter))),
                "outside target at {t}"
            );
        }
    }
    Ok(())
}
