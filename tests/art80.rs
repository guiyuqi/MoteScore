//! Shared colours, original sampling and final six-decimal command precision.
use anyhow::{Context, Result};
use mcfx::{
    effect::{Effect, stroke::palette::Score},
    project::LibraryLook,
};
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
    assert!(life.upper <= limit, "{id} {life:?}");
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
fn coordinated_palette_and_lesson_budgets_survive_seeking() -> Result<()> {
    for (id, duration, peak, total, limit, n) in [
        ("maple80", 320, 45, 9138, 488, 9),
        ("red80", 320, 12, 2022, 114, 4),
        ("link80", 240, 12, 948, 54, 2),
        ("vein80", 240, 12, 948, 54, 2),
        ("relay80", 240, 12, 948, 54, 2),
    ] {
        let doc = source(id)?;
        let fx = check(&doc, duration, peak, total, limit)?;
        let score = Score::read(&doc)?;
        assert_eq!(doc["emitters"].as_array().unwrap().len(), n);
        if duration == 320 {
            assert_eq!(score.users(&doc, "leaf").len(), if n == 9 { 3 } else { 2 });
            if n == 9 {
                let file = LibraryLook::capture(&score, "leaf")?;
                assert_eq!(
                    file.bytes()?,
                    include_bytes!("../examples/autumn80/leaf.look.json")
                );
            }
            let mut changed = doc.clone();
            changed["color_score"]["active"] = "snow".into();
            let delta = fx.sampling_delta(&Effect::parse(&serde_json::to_vec(&changed)?)?)?;
            assert!(delta.identical && delta.resized == 0);
            assert!(delta.output_recolored > 1000, "{id} {delta:?}");
        } else {
            assert_eq!(score.users(&doc, "lantern"), ["start", "end"]);
            assert_eq!(
                doc["color_score"]["assets"][0]["flow"]["mode"],
                match id {
                    "link80" => Value::Null,
                    "vein80" => "arrival".into(),
                    _ => "branch".into(),
                }
            );
        }
    }
    Ok(())
}

#[test]
fn original_equal_shared_and_only_rgb_changes_after_119() -> Result<()> {
    let old = source("frost79")?;
    let mut a = source("ju80_a")?;
    let original = check(&a, 320, 45, 9138, 488)?;
    for key in ["id", "label"] {
        a[key] = old[key].clone();
    }
    assert_eq!(old, a);
    for (id, recolored, output, first) in
        [("ju80_b", 0, 0, None), ("ju80_c", 3832, 3830, Some(120))]
    {
        let doc = source(id)?;
        let fx = check(&doc, 320, 45, 9138, 488)?;
        let score = Score::read(&doc)?;
        assert_eq!(score.users(&doc, "petals").len(), 12);
        let d = original.sampling_delta(&fx)?;
        assert!(d.identical);
        assert_eq!(
            (d.compared, d.moved + d.reassigned + d.unpaired + d.resized),
            (9138, 0)
        );
        assert_eq!(
            (d.recolored, d.output_recolored, d.first_output_appearance),
            (recolored, output, first)
        );
    }
    Ok(())
}

// This is a material-space gap prior, distinct from visibility in a real movie.
#[test]
fn maple_interleave_keeps_the_leaf_boundary_stocked_within_nine_ticks() -> Result<()> {
    let doc = source("maple80")?;
    let fx = Effect::parse(&serde_json::to_vec(&doc)?)?;
    let mut leaves: Vec<_> = Score::read(&doc)?
        .users(&doc, "leaf")
        .into_iter()
        .map(|id| (id, Vec::new()))
        .collect();
    let mut gaps = Vec::new();
    for t in 115..=215 {
        for (i, site) in fx.frame(t)?.iter().enumerate() {
            if let Some((_, points)) = leaves.iter_mut().find(|(id, _)| *id == site.emitter) {
                points.push((t, fx.refined_arc(t, i).context("missing material arc")?));
            }
        }
        if t < 124 {
            continue;
        }
        for (_, points) in &mut leaves {
            points.retain(|(birth, _)| t - *birth < 9);
            points.sort_by(|a, b| a.1.total_cmp(&b.1));
            assert!(points.len() >= 20);
            let mut gap = 1. - points.last().unwrap().1 + points[0].1;
            for pair in points.windows(2) {
                gap = gap.max(pair[1].1 - pair[0].1);
            }
            gaps.push(gap);
        }
    }
    assert_eq!(gaps.len(), 3 * 92);
    let avg = gaps.iter().sum::<f64>() / gaps.len() as f64;
    assert!(avg < 0.035, "{avg}");
    Ok(())
}
