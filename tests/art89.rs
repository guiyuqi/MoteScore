//! Buds open on a local clock. The field that blows the dandelions still
//! lives on the world clock. These tests inspect the emitted sites, not
//! just the timing fields authored by the GUI.
use anyhow::{Result, ensure};
use mcfx::effect::Effect;
use serde_json::Value;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}

#[test]
fn eight_bloom89_budgets_and_independent_lifetime_checks() -> Result<()> {
    for id in [
        "bloom89", "bud89", "light89", "open89", "wave89", "pf89_a", "pf89_b", "pf89_c",
    ] {
        let doc = source(id)?;
        let (peak, total, limit) = match id {
            "light89" | "open89" | "wave89" => (12, 948, 54),
            "bud89" => (12, 2022, 114),
            _ => (45, 9138, 488),
        };
        let candidate = check(&doc, 320, peak, total, limit)?;
        eprintln!(
            "{id} · {:?} · {:?}",
            candidate.cadence_report().unwrap().after,
            candidate.lifetime_range().unwrap()
        );
    }
    Ok(())
}

fn beats(fx: &Effect, label: &str) -> Result<Vec<u32>> {
    let mut rows = Vec::new();
    for t in 0..320 {
        if fx.frame(t)?.iter().any(|s| s.emitter == label) {
            rows.push(t);
        }
    }
    ensure!(!rows.is_empty(), "missing {label}");
    Ok(rows)
}

#[test]
fn lessons_expose_start_rate_and_wave() -> Result<()> {
    for id in ["light89", "wave89", "open89"] {
        let fx = parse(&source(id)?)?;
        for (i, name) in ["mark", "mid_mark", "east_mark"].into_iter().enumerate() {
            let schedule = beats(&fx, name)?;
            let dt = 36 * i as u32;
            let expect = (3..238)
                .step_by(3)
                .map(|t| {
                    if id == "open89" {
                        (t as f64 / [1., 1.125, 1.5][i]).floor() as u32
                    } else {
                        t + dt
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(schedule, expect, "{id} {name}");
        }
    }
    Ok(())
}

#[test]
fn bloom89_separate_petals_gather_then_single_petal_falls() -> Result<()> {
    let fx = parse(&source("bloom89")?)?;
    for (i, name) in ["tide_stem", "mid_tide_stem", "east_tide_stem"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(beats(&fx, name)?[0], 4 + 21 * i as u32);
    }
    for t in [147, 249] {
        let pts: Vec<_> = fx
            .frame(t)?
            .into_iter()
            .filter(|s| s.emitter.ends_with("sail"))
            .map(|s| s.position)
            .collect();
        assert_eq!(pts.len(), 15);
        if t == 147 {
            assert!(pts.iter().any(|p| p[0] < -1.2));
            assert!(pts.iter().any(|p| p[0] > 1.2));
        } else {
            for [x, y, z] in pts {
                assert!(x.abs() < 1. && y > 3.8 && z.abs() < 1.6, "{x} {y} {z}");
            }
        }
    }
    let bud = parse(&source("bud89")?)?;
    let y = |t| -> Result<f64> {
        let points: Vec<_> = bud
            .frame(t)?
            .into_iter()
            .filter(|s| s.emitter == "sail")
            .map(|s| s.position[1])
            .collect();
        assert_eq!(points.len(), 4);
        Ok(points.iter().sum::<f64>() / 4.)
    };
    assert!(y(147)? - y(255)? > 1.8);
    Ok(())
}

#[test]
fn puffs_preserve_the_world_clock_and_all_local_sites() -> Result<()> {
    let old = source("puff88")?;
    let original = parse(&old)?;
    for (id, step) in [("pf89_a", 0), ("pf89_b", 9), ("pf89_c", 12)] {
        let mut d = source(id)?;
        let fx = parse(&d)?;
        for (i, name) in ["stem", "mid_stem", "east_stem"].into_iter().enumerate() {
            assert_eq!(beats(&fx, name)?[0], 10 + step * i as u32);
        }
        for t in 0..320 {
            let a = fx.frame(t)?;
            let b = original.frame(t)?;
            if step == 0 {
                assert_eq!(a, b, "t{t}");
            } else if (90..222).contains(&t) && t % 3 == 0 {
                // Every sail follows the same world-time wind as the source.
                // Its scale and fade, however, are sampled in local time.
                let sails = |sites: &[mcfx::effect::Site<'_>]| {
                    sites
                        .iter()
                        .filter(|s| s.emitter.ends_with("sail") || s.emitter.ends_with("wake"))
                        .map(|s| s.position)
                        .collect::<Vec<_>>()
                };
                assert_eq!(sails(&a), sails(&b), "t{t}");
            }
        }
        for copy in d["components"][0]["instances"].as_array_mut().unwrap() {
            copy.as_object_mut().unwrap().remove("timing");
        }
        for key in ["id", "label"] {
            d[key] = old[key].clone();
        }
        assert_eq!(d, old);
    }
    Ok(())
}
