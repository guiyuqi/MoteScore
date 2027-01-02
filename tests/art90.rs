//! A wingbeat is local, steering is shared, and a formation has its own time.
//! Verify both the authored motion and the final Minecraft emission sites.
use anyhow::{Context, Result, ensure};
use mcfx::effect::{
    Effect,
    component::{Definition, motion},
};
use serde_json::Value;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}

#[test]
fn eight_flock90_budgets_survive_backward_seeking() -> Result<()> {
    for id in [
        "flock90", "solo90", "boat90", "line90", "gust90", "hc90_a", "hc90_b", "hc90_c",
    ] {
        let (peak, total, limit) = match id {
            "boat90" | "line90" | "gust90" => (12, 948, 54),
            "solo90" => (12, 2022, 114),
            _ => (45, 9138, 488),
        };
        let fx = check(&source(id)?, 320, peak, total, limit)?;
        ensure!(
            fx.frame(1)?.is_empty(),
            "{id} lacks a clean background at tick 1"
        );
        eprintln!(
            "{id} {:?} {:?}",
            fx.cadence_report().unwrap().after,
            fx.lifetime_range().unwrap()
        );
    }
    Ok(())
}

fn first(fx: &Effect, name: &str) -> Result<u32> {
    for t in 0..320 {
        if fx.frame(t)?.iter().any(|p| p.emitter == name) {
            return Ok(t);
        }
    }
    anyhow::bail!("no sites for {name}")
}

fn center(fx: &Effect, name: &str, tick: u32) -> Result<[f64; 3]> {
    let sites = fx.frame(tick)?;
    let mut sum = [0.; 3];
    let mut count = 0;
    for p in sites.iter().filter(|p| p.emitter == name) {
        for (x, v) in sum.iter_mut().zip(p.position) {
            *x += v;
        }
        count += 1;
    }
    ensure!(count > 0, "{name} missing at {tick}");
    Ok(sum.map(|v| v / f64::from(count)))
}

fn group(doc: &Value) -> Result<Definition> {
    Ok(serde_json::from_value(doc["components"][0].clone())?)
}

#[test]
fn flock90_turns_bank_locally_while_every_member_keeps_beating() -> Result<()> {
    let d = source("flock90")?;
    let flight = parse(&d)?;
    let g = group(&d)?;
    let sample = motion::positions(&g, 320, &[60, 146, 224, 282])?;
    let vee = &sample[0];
    ensure!(vee[1][0] < vee[0][0] - 2. && vee[2][0] > vee[0][0] + 2.);
    ensure!(vee[1][2] < vee[0][2] && vee[2][2] < vee[0][2]);
    let column = &sample[1];
    ensure!(column[2][0] < column[1][0] - 1.9 && column[1][0] < column[0][0] - 1.9);
    let fan = &sample[2];
    ensure!(fan[1][0] > fan[0][0] + 2. && fan[2][0] < fan[0][0] - 2.);
    ensure!(fan[1][2] < fan[0][2] && fan[2][2] < fan[0][2]);
    ensure!(sample[3][0][1] > column[0][1] + 1.8);
    let ledger = motion::report(&g, 320, &[60, 146, 224])?;
    let closest = ledger["closest"]["distance"]
        .as_f64()
        .context("no swept separation")?;
    ensure!(closest > 1.5, "nearest pivots {closest}");
    for (prefix, shift) in [("", 0), ("west_", 3), ("east_", 6)] {
        let wing = format!("{prefix}port");
        let neck = format!("{prefix}neck");
        assert_eq!(first(&flight, &wing)?, 3 + shift);
        let height = |t| -> Result<_> {
            Ok(center(&flight, &wing, t + shift)?[1] - center(&flight, &neck, t + shift)?[1])
        };
        ensure!(height(54)? - height(75)? > 0.29, "{wing} does not flap");
    }
    let solo = parse(&source("solo90")?)?;
    ensure!(
        solo.frame(66)?
            .iter()
            .all(|p| !p.emitter.starts_with("west_") && !p.emitter.starts_with("east_"))
    );
    ensure!(center(&solo, "bill", 146)?[0] - center(&solo, "bill", 62)?[0] > 3.);
    Ok(())
}

#[test]
fn flock90_lessons_expose_three_distinct_controls() -> Result<()> {
    let boat = parse(&source("boat90")?)?;
    ensure!(center(&boat, "hull", 237)?[0] - center(&boat, "hull", 3)?[0] > 6.);
    let marks = parse(&source("line90")?)?;
    let east = center(&marks, "third_mark", 3)?[0];
    ensure!(east > 1.9 && center(&marks, "third_mark", 138)?[0] < -1.);
    let mut grass = source("gust90")?;
    let fx = parse(&grass)?;
    assert_eq!(first(&fx, "mark")?, 3);
    assert_eq!(first(&fx, "second_mark")?, 39);
    assert_eq!(first(&fx, "third_mark")?, 75);
    // Change only an X coordinate. A linked wave recalculates the entry.
    grass["components"][0]["instances"][0]["offset"][0] = 1.into();
    let moved = parse(&grass)?;
    assert_eq!(first(&moved, "second_mark")?, 21);
    assert_eq!(first(&moved, "third_mark")?, 75);
    Ok(())
}

#[test]
fn bloom90_control_link_is_exact_and_the_breeze_keeps_every_tick() -> Result<()> {
    let old = source("bloom89")?;
    let a = source("hc90_a")?;
    let b = source("hc90_b")?;
    let c = source("hc90_c")?;
    let [orig, a_fx, b_fx, c_fx] = [parse(&old)?, parse(&a)?, parse(&b)?, parse(&c)?];
    let mut moved = 0;
    for t in 0..320 {
        let before = orig.frame(t)?;
        assert_eq!(a_fx.frame(t)?, before, "A t{t}");
        assert_eq!(b_fx.frame(t)?, before, "B t{t}");
        let after = c_fx.frame(t)?;
        assert_eq!(before.len(), after.len(), "C t{t}");
        if before
            .iter()
            .zip(&after)
            .any(|(p, q)| p.position != q.position)
        {
            moved += 1;
        }
    }
    ensure!(moved > 100, "C moved only {moved} ticks");
    for variant in [&a, &b, &c] {
        assert_eq!(old["emitters"], variant["emitters"]);
        assert_eq!(
            old["components"][0]["instances"],
            variant["components"][0]["instances"]
        );
    }
    Ok(())
}
