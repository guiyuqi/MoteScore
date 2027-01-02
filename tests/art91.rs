//! Compare the authored routes, the corrected pivots and the emitted particles.
//! A successful plan still fails the exercise if it changes the budget or inks.
use anyhow::{Result, ensure};
use mcfx::effect::{
    Effect,
    component::{Definition, motion},
};
use serde_json::Value;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}

#[test]
fn eight_swallow91_budgets_survive_backward_seeking() -> Result<()> {
    for (id, peak, total, limit) in [
        ("swal91", 32, 8624, 488),
        ("pass91", 12, 2016, 114),
        ("yield91", 12, 948, 54),
        ("ring91", 12, 948, 54),
        ("meet91", 12, 948, 54),
        ("gy91_a", 45, 9138, 488),
        ("gy91_b", 45, 9138, 488),
        ("gy91_c", 45, 9138, 488),
    ] {
        let fx = check(&source(id)?, 320, peak, total, limit)?;
        ensure!(fx.frame(1)?.is_empty(), "{id} lacks a clean background");
        eprintln!("{id} {:?}", fx.lifetime_range().unwrap());
    }
    Ok(())
}

type P = [f64; 3];

fn relative(doc: &Value, ticks: &[u32]) -> Result<Vec<P>> {
    let c: Definition = serde_json::from_value(doc["components"][0].clone())?;
    Ok(motion::positions(&c, 320, ticks)?
        .into_iter()
        .map(|row| std::array::from_fn(|i| row[1][i] - row[0][i]))
        .collect())
}

fn near(actual: P, expected: P) {
    assert!(
        actual
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 0.01),
        "{actual:?} outside tolerance of {expected:?}"
    );
}

#[test]
fn swallows_cross_at_different_heights_and_only_the_long_cut_returns() -> Result<()> {
    for id in ["swal91", "pass91"] {
        let mut doc = source(id)?;
        let fx = parse(&doc)?;
        let gap = relative(&doc, &[66, 120, 150, 195, 253])?;
        let crossing = (90..=150).collect::<Vec<_>>();
        let corrected = relative(&doc, &crossing)?;
        ensure!(gap[0][0] > 4. && gap[2][0] < -3.5);
        near(gap[1], [0., 1.49, -1.14]);
        // Inspect the actual left wing at the crossing. A tint and a
        // delayed beat identify the second swallow even in the short cut.
        let count =
            |t, id| -> Result<_> { Ok(fx.frame(t)?.iter().filter(|p| p.emitter == id).count()) };
        assert_eq!(count(3, "wingmate_sickle_l")?, 0);
        assert_eq!(count(3, "sickle_l")?, count(6, "wingmate_sickle_l")?);
        let frame = fx.frame(120)?;
        let lead = frame.iter().find(|p| p.emitter == "sickle_l").unwrap();
        let second = frame
            .iter()
            .find(|p| p.emitter == "wingmate_sickle_l")
            .unwrap();
        ensure!(second.position[1] > lead.position[1] + 1.);
        ensure!(second.dust != lead.dust);
        doc["components"][0]
            .as_object_mut()
            .unwrap()
            .remove("encounter");
        let authored = relative(&doc, &crossing)?;
        near(authored[30], [0., 0., -1.14]);
        // The pivots already cross in X. Lifting the wingmate must not
        // make it slow down and backtrack in the horizontal direction.
        for (tick, (a, b)) in crossing.iter().zip(authored.iter().zip(&corrected)) {
            ensure!((a[0] - b[0]).abs() < 0.01, "{id} t{tick}: {a:?} -> {b:?}");
        }
        ensure!(parse(&doc)?.frame(120)? != frame);
        if id == "swal91" {
            ensure!(gap[3][2] > 3.);
            near(gap[4], [3.63, -0.9, 0.08]);
            for tail in ["fork_l", "fork_r", "wingmate_fork_l", "wingmate_fork_r"] {
                assert_eq!(count(254, tail)?, 5);
            }
        } else {
            assert_eq!(count(122, "split")?, 4);
            ensure!(fx.frame(174)?.is_empty());
        }
    }
    Ok(())
}

#[test]
fn one_arc_teaches_clearance_orbit_and_intentional_contact() -> Result<()> {
    let mut yield_doc = source("yield91")?;
    let moved = relative(&yield_doc, &[3, 120, 237])?;
    near(moved[0], [6., 0., 0.]);
    ensure!(moved[1][1] > 1.);
    near(moved[2], [-6., 0., 0.]);
    yield_doc["components"][0]
        .as_object_mut()
        .unwrap()
        .remove("encounter");
    near(relative(&yield_doc, &[120])?[0], [0.; 3]);

    let ring = relative(&source("ring91")?, &[63, 120, 177, 237])?;
    near(ring[0], [0., 0.42, -2.]);
    near(ring[1], [-2., 0.42, 0.]);
    near(ring[2], [0., 0.42, 2.]);
    near(ring[3], [2., 0.42, 0.]);

    let meet = relative(&source("meet91")?, &[3, 120, 237])?;
    // Each half-arc has an extent of 0.52 blocks on either side.
    near(meet[0], [3.28, 0., 0.]);
    near(meet[1], [1.04, 0., 0.]);
    near(meet[2], meet[0]);
    Ok(())
}

#[test]
fn geese_keep_the_0_90_route_and_every_site_except_copy_positions() -> Result<()> {
    let original = source("flock90")?;
    let before = parse(&original)?;
    let mut touched = [0; 3];
    let mut passages = vec![];
    for (slot, id) in ["gy91_a", "gy91_b", "gy91_c"].into_iter().enumerate() {
        let mut doc = source(id)?;
        let fx = parse(&doc)?;
        passages.push(
            fx.frame(135)?
                .iter()
                .map(|p| p.position)
                .collect::<Vec<_>>(),
        );
        let correction = doc["components"][0]
            .as_object_mut()
            .unwrap()
            .remove("encounter");
        assert_eq!(correction.is_some(), slot > 0);
        assert_eq!(doc["emitters"], original["emitters"]);
        assert_eq!(doc["components"], original["components"]);
        for t in 0..320 {
            let original_frame = before.frame(t)?;
            let current = fx.frame(t)?;
            assert_eq!(original_frame.len(), current.len(), "{id} t{t}");
            let mut changed = false;
            for (p, q) in original_frame.iter().zip(&current) {
                assert_eq!((p.emitter, p.index, &p.dust), (q.emitter, q.index, &q.dust));
                if p.position != q.position {
                    ensure!(q.emitter.starts_with("west_") || q.emitter.starts_with("east_"));
                    changed = true;
                }
            }
            touched[slot] += usize::from(changed);
        }
    }
    assert_eq!(touched[0], 0);
    ensure!(touched[1] > 50 && touched[2] > 50, "{touched:?}");
    assert_ne!(passages[0], passages[1]);
    assert_ne!(passages[1], passages[2]);
    assert_ne!(passages[0], passages[2]);
    Ok(())
}
