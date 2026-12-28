//! Recreate the actual 0.73 inputs underneath each new example. Count every
//! admitted birth, including the eye, drops, and rings outside the optimizer.
use anyhow::{Context, Result};
use mcfx::effect::Effect;
use serde_json::Value;

fn sample(id: &str) -> Result<(Value, Effect)> {
    let bytes = std::fs::read(format!("examples/{id}.mcfx.json"))?;
    let doc: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(doc["id"], id);
    Ok((doc, Effect::parse(&bytes)?))
}

// The published B/C pair also changes spacing and sharing. Isolate interpolation
// in a copy of B, keeping the same 11 px spacing, cameras, timing and per-stroke budget.
#[test]
fn fish_tail_interpolation_alone_keeps_the_two_stroke_budgets() -> Result<()> {
    let (mut doc, screen) = sample("fish_b")?;
    let mut tails = Vec::new();
    for layer in doc["emitters"].as_array_mut().unwrap() {
        if layer["cadence"]["screen"].is_object() {
            let settings = &mut layer["cadence"]["screen"];
            assert_eq!(settings["profile"], "screen");
            assert_eq!(settings["spacing_px"], 11);
            assert!(settings.get("group").is_none());
            settings["profile"] = "repair".into();
            tails.push(layer["id"].as_str().unwrap().to_owned());
        }
    }
    assert_eq!(tails.len(), 2);
    let repair = Effect::parse(&serde_json::to_vec(&doc)?)?;
    assert_eq!(repair.counts.total, screen.counts.total);
    assert!(repair.counts.peak <= screen.counts.peak);
    let baseline = screen.cadence_report().unwrap();
    let trial = repair.cadence_report().unwrap();
    assert!(trial.warning.is_empty(), "{}", trial.warning);
    let mut interpolated = 0;
    for name in tails {
        let a = baseline.layers.iter().find(|l| l.id == name).unwrap();
        let b = trial.layers.iter().find(|l| l.id == name).unwrap();
        let births =
            |frames: &[mcfx::effect::cadence::Frame]| frames.iter().map(|m| m.after).sum::<u32>();
        assert_eq!(births(&a.frames), births(&b.frames));
        let a = a.screen.as_ref().unwrap();
        let b = b.screen.as_ref().unwrap();
        assert_eq!(a.interpolated, 0);
        assert_eq!((b.donated, b.received), (0, 0));
        assert!(
            a.frames
                .iter()
                .map(|m| m.before)
                .eq(b.frames.iter().map(|m| m.before))
        );
        interpolated += b.interpolated;
    }
    assert!(interpolated > 0);
    Ok(())
}

#[test]
fn the_eight_gui_projects_keep_the_original_cost_and_unselected_material() -> Result<()> {
    for (id, ticks, cap, requests, alive, selected) in [
        ("yue74", 320, 51, 9138, 488, 8),
        ("yi74", 320, 12, 2022, 114, 2),
        ("line74", 240, 12, 948, 54, 1),
        ("dash74", 240, 12, 948, 54, 1),
        ("share74", 240, 12, 948, 54, 2),
        ("fish_a", 300, 42, 4546, 248, 0),
        ("fish_b", 300, 42, 4546, 248, 2),
        ("fish_c", 300, 42, 4546, 248, 2),
    ] {
        let (mut doc, fx) = sample(id)?;
        let mut changed = vec![];
        for layer in doc["emitters"].as_array_mut().unwrap() {
            if let Some(c) = layer.get_mut("cadence")
                && c.as_object_mut().unwrap().remove("screen").is_some()
            {
                changed.push(layer["id"].as_str().unwrap().to_owned());
            }
        }
        assert_eq!(changed.len(), selected, "{id}");
        let baseline = Effect::parse(&serde_json::to_vec(&doc)?)?;
        let report = fx.cadence_report().context(id)?;
        assert!(report.warning.is_empty(), "{id} {}", report.warning);
        assert_eq!(report.after.total, requests, "{id}");
        assert_eq!(report.after.total, baseline.counts.total, "{id}");
        assert_eq!(report.before.total, requests, "{id}");
        assert!(report.after.peak <= cap, "{id}");
        assert!(report.after.alive <= alive, "{id}");
        assert!(report.after.alive <= report.alive_limit, "{id}");
        let loads = fx.source_profile().context(id)?;
        assert_eq!(loads.len(), ticks, "{id}");
        let mut peak = 0;
        let mut total = 0;
        for (i, load) in loads.iter().enumerate().rev() {
            let current = fx.frame(i as u32)?;
            let reference = baseline.frame(i as u32)?;
            peak = peak.max(current.len());
            total += current.len();
            assert_eq!(load.commands, current.len() as u64, "{id} {i}");
            for layer in &report.layers {
                assert_eq!(
                    layer.frames[i].after as usize,
                    current.iter().filter(|p| p.emitter == layer.id).count(),
                    "{id} {} tick {i}",
                    layer.id,
                );
            }
            let preserve = |name: &str| {
                !changed.iter().any(|s| s == name)
                    || id.starts_with("fish_") && !(133..259).contains(&i)
            };
            assert!(
                current
                    .iter()
                    .filter(|s| preserve(s.emitter))
                    .eq(reference.iter().filter(|s| preserve(s.emitter))),
                "{id} tick {i} changed a mark outside its stroke or time interval"
            );
        }
        assert_eq!((total, peak), (report.after.total, report.after.peak));
        for layer in &report.layers {
            assert_eq!(
                layer.screen.is_some(),
                changed.contains(&layer.id),
                "{id} {}",
                layer.id
            );
            if let Some(s) = &layer.screen {
                assert_eq!(s.frames.len(), ticks);
                assert!(s.frames.iter().any(|f| f.active));
                for f in s.frames.iter().filter(|m| m.active) {
                    assert!((0.0..=1.).contains(&f.before));
                    assert!((0.0..=1.).contains(&f.after));
                    assert!(f.longest_px.is_finite() && f.longest_px >= 0.);
                    assert!(f.arc[0] <= f.arc[1] && f.arc[0] >= 0. && f.arc[1] <= 1.);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn reductions_keep_the_same_jump_and_leave_splashes_on_the_water() -> Result<()> {
    let (full, fx) = sample("yue74")?;
    let (light, simple) = sample("yi74")?;
    assert_eq!(full["groups"], light["groups"]);
    for i in 0..3 {
        let spine = |layer: &Value| layer["source"]["settings"]["rig"].clone();
        assert_eq!(spine(&full["emitters"][i]), spine(&light["emitters"][i]));
    }
    let mut eyes = 0;
    let mut ripples = 0;
    for tick in 0..320 {
        let a = fx.frame(tick)?;
        let b = simple.frame(tick)?;
        // The lighter version fades two ticks later. Compare the eye
        // positions only while both paintings are emitting them.
        if tick < 209 {
            for eye in b.iter().filter(|p| p.emitter == "cinnabar") {
                assert!(
                    a.iter().any(|p| p.emitter == eye.emitter
                        && p.index == eye.index
                        && p.position == eye.position),
                    "eye drifted at {tick}"
                );
                eyes += 1;
            }
        }
        for site in a.iter().chain(&b) {
            if matches!(site.emitter, "wake" | "impact" | "last_wave") {
                assert!((site.position[1] - 1.86).abs() < 1e-8);
                ripples += 1;
            }
        }
    }
    assert!(eyes > 40 && ripples > 1000);
    for (phase, start) in [("mist", 112), ("drops", 202)] {
        for flight in [16, 24, 32] {
            let id = format!("{phase}_{flight}");
            let mut heights = vec![];
            for dt in (0..=flight).step_by(2) {
                let frame = fx.frame(start + dt)?;
                let mut group = frame.iter().filter(|p| p.emitter == id);
                if dt == flight {
                    assert!(group.next().is_none());
                } else {
                    let h = group.next().context("missing splash")?.position[1];
                    assert!(h >= 1.86);
                    assert_eq!(
                        group.filter(|p| (p.position[1] - h).abs() < 1e-8).count(),
                        2
                    );
                    heights.push(h);
                }
            }
            let apex = heights.len() / 2;
            assert!(heights[..=apex].windows(2).all(|ab| ab[0] < ab[1]));
            assert!(heights[apex..].windows(2).all(|ab| ab[0] > ab[1]));
        }
    }
    Ok(())
}
