//! Validate the actual particle frames in addition to the component pivots.
use anyhow::{Result, ensure};
use mcfx::effect::{
    Effect,
    component::{Definition, motion},
};
use serde_json::Value;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

type Point = [f64; 3];
fn positions(id: &str, ticks: &[u32]) -> Result<Vec<Vec<Point>>> {
    let c: Definition = serde_json::from_value(source(id)?["components"][0].clone())?;
    motion::positions(&c, 320, ticks)
}
fn near(a: Point, b: Point) {
    assert!(
        a.iter().zip(b).all(|(v, w)| (v - w).abs() < 1e-6),
        "{a:?} differs from {b:?}"
    );
}

#[test]
fn wing92_eight_budgets_hold_even_when_seeking_backwards() -> Result<()> {
    for (id, peak, total, limit) in [
        ("wing92", 45, 9138, 488),
        ("split92", 12, 2016, 114),
        ("arc92", 12, 948, 54),
        ("fork92", 12, 948, 54),
        ("join92", 12, 948, 54),
        ("sy92_a", 32, 8624, 488),
        ("sy92_b", 32, 8624, 488),
        ("sy92_c", 32, 8624, 488),
    ] {
        let fx = check(&source(id)?, 320, peak, total, limit)?;
        ensure!(fx.frame(1)?.is_empty(), "{id} needs a blank plate");
        eprintln!("{id} {:?}", fx.lifetime_range().unwrap());
    }
    Ok(())
}

#[test]
fn wing92_five_swifts_keep_identity_across_both_splices() -> Result<()> {
    let rows = positions("wing92", &(0..320).collect::<Vec<_>>())?;
    // The source is emitted before the copies, but the guide runs west to east.
    let order = [1, 2, 0, 3, 4];
    for (t, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), 5);
        for pair in order.windows(2) {
            ensure!(row[pair[0]][0] < row[pair[1]][0], "swapped swifts t{t}");
        }
        if t > 0 {
            for (p, q) in row.iter().zip(&rows[t - 1]) {
                ensure!(
                    p.iter().zip(q).all(|(a, b)| (a - b).abs() < 0.21),
                    "pivot jump at t{t}"
                );
            }
        }
    }
    for splice in [73, 192] {
        for (&p, &q) in rows[splice].iter().zip(&rows[splice - 1]) {
            near(p, q);
        }
    }
    near(rows[105][0], [0.76, 4.59, 0.25]);
    near(rows[105][2], [-2.51, 2.47, 0.63]);
    near(rows[192][0], [0., 4.6, -2.34]);
    ensure!(rows[132][0][0] - rows[132][2][0] > 4.);
    ensure!(rows[249].iter().all(|p| p[2] < -2.));
    let fx = Effect::parse(&serde_json::to_vec(&source("wing92")?)?)?;
    for t in [74, 104, 155, 191, 194, 248] {
        let frame = fx.frame(t)?;
        for (prefix, pivot) in ["", "dusk_", "jade_", "peach_", "gold_"]
            .iter()
            .zip(&rows[t as usize])
        {
            let spine = frame
                .iter()
                .find(|s| s.emitter == format!("{prefix}spine"))
                .unwrap();
            ensure!(
                spine
                    .position
                    .iter()
                    .zip(pivot)
                    .all(|(a, b)| (a - b).abs() < 0.04),
                "wrong bird emitted near t{t}"
            );
        }
    }
    Ok(())
}

#[test]
fn wing92_short_cut_and_exercises_isolate_guide_split_merge() -> Result<()> {
    let pair = positions("split92", &[60, 61, 153])?;
    for (&a, &b) in pair[0].iter().zip(&pair[1]) {
        near(a, b);
    }
    near(pair[0][0], [-1.62, 2.65, 0.24]);
    ensure!(pair[2][1][0] - pair[2][0][0] > 8.);
    let arc = positions("arc92", &[0, 120, 234])?;
    near(arc[1][0], [-3.8, 2.1, -1.]);
    near(arc[1][3], [3.8, 2.1, -1.]);
    ensure!(arc[1][1][1] > arc[1][0][1] && arc[2][1][1] < arc[2][0][1]);
    let ticks = [0, 120, 126, 127, 192, 234];
    let fork = positions("fork92", &ticks)?;
    let join = positions("join92", &ticks)?;
    for i in 0..4 {
        near(arc[0][i], fork[0][i]);
        for t in 0..4 {
            near(fork[t][i], join[t][i]);
        }
        near(fork[4][i], fork[1][i]);
        near(join[4][i], [(i as f64 - 1.5) * 1.65, 3.15, 0.]);
    }
    ensure!(join[1][1][1] - join[1][2][1] > 2.4);
    ensure!(join[5][0][2] < join[5][1][2]);
    Ok(())
}

#[test]
fn wing92_three_reprises_retain_every_swallow_site_and_the_original_encounter() -> Result<()> {
    let original = source("swal91")?;
    let parse = |doc: &Value| Effect::parse(&serde_json::to_vec(doc)?);
    let old = parse(&original)?;
    let mut routes = vec![];
    for id in ["sy92_a", "sy92_b", "sy92_c"] {
        let mut doc = source(id)?;
        let fx = parse(&doc)?;
        let score = doc["components"][0]
            .as_object_mut()
            .unwrap()
            .remove("formation");
        assert_eq!(score.is_some(), id != "sy92_a");
        for field in ["id", "label"] {
            doc[field] = original[field].clone();
        }
        assert_eq!(doc, original);
        let (mut changed, mut moved) = (0, 0);
        for t in 0..320 {
            let a = old.frame(t)?;
            let b = fx.frame(t)?;
            assert_eq!(a.len(), b.len(), "{id} t{t}");
            let mut count = 0;
            for (p, q) in a.iter().zip(&b) {
                assert_eq!((p.emitter, p.index, &p.dust), (q.emitter, q.index, &q.dust));
                count += usize::from(p.position != q.position);
            }
            moved += count;
            changed += usize::from(count > 0);
            if (90..=150).contains(&t) {
                assert_eq!(count, 0, "crossing t{t}");
            }
        }
        if id == "sy92_a" {
            assert_eq!(moved, 0);
        } else {
            ensure!(changed > 110 && moved > 3000);
        }
        eprintln!("{id} {moved} moved in {changed} ticks");
        routes.push(
            fx.frame(195)?
                .iter()
                .map(|p| p.position)
                .collect::<Vec<_>>(),
        );
    }
    assert_ne!(routes[0], routes[1]);
    assert_ne!(routes[0], routes[2]);
    assert_ne!(routes[1], routes[2]);
    Ok(())
}
