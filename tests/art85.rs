//! Conversion to a reusable clip must leave the original drawing unchanged.
use anyhow::Result;
use mcfx::effect::Effect;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

#[test]
fn all_eight_rain_studies_respect_their_budgets_and_contacts() -> Result<()> {
    for id in [
        "rain85", "drop85", "chime85", "trio85", "pace85", "dew85_a", "dew85_b", "dew85_c",
    ] {
        let d = source(id)?;
        let (duration, peak, total, limit) = match id {
            "drop85" => (320, 12, 2022, 114),
            "chime85" | "trio85" | "pace85" => (240, 12, 948, 54),
            _ => (320, 45, 9138, 488),
        };
        let fx = check(&d, duration, peak, total, limit)?;
        let times = match id {
            "chime85" => vec![135],
            "trio85" | "pace85" => vec![90, 135, 171],
            "drop85" => vec![183],
            _ => vec![123, 183, 225],
        };
        let plan = &fx.ride_plan;
        assert!(plan.missing.is_empty());
        assert_eq!(
            plan.instances.len(),
            times.len() * d["responses"].as_array().unwrap().len()
        );
        for e in d["responses"].as_array().unwrap() {
            let mut ticks = vec![];
            for hit in plan.instances.iter().filter(|hit| e["id"] == hit.event) {
                assert!(hit.active && !hit.clipped, "{id} {hit:?}");
                assert!(
                    hit.assigned != 0 && hit.assigned == hit.limit,
                    "{id} {hit:?}"
                );
                assert!((hit.contact.position[1] - 1.).abs() < 1e-8);
                ticks.push(hit.contact.tick);
            }
            assert_eq!(ticks, times, "{id}");
        }
        if id != "dew85_a" {
            assert_eq!(
                d["response_clips"][0]["events"].as_array().unwrap().len(),
                d["responses"].as_array().unwrap().len()
            );
        }
        if id == "pace85" {
            for (event, tick, start) in [
                ("foam", 135, 143),
                ("splash", 135, 141),
                ("foam", 171, 182),
                ("splash", 171, 171),
            ] {
                assert!(
                    plan.instances
                        .iter()
                        .any(|i| i.event == event && i.contact.tick == tick && i.start == start)
                );
            }
        }
        eprintln!(
            "{id} {peak} / {total} / {limit} · {:?}",
            fx.lifetime_range()
        );
    }
    Ok(())
}

#[test]
fn clip_conversion_is_lossless_and_only_responses_change_with_accents() -> Result<()> {
    let mut baseline = source("pearl84")?;
    let a = source("dew85_a")?;
    baseline["id"] = a["id"].clone();
    baseline["label"] = a["label"].clone();
    assert_eq!(baseline, a);
    let [a, b, c] = ["dew85_a", "dew85_b", "dew85_c"]
        .map(|id| Effect::parse(&serde_json::to_vec(&source(id).unwrap()).unwrap()).unwrap());
    let mut changed = 0;
    for t in 0..320 {
        let (x, y, z) = (a.frame(t)?, b.frame(t)?, c.frame(t)?);
        assert_eq!((x.len(), y.len()), (y.len(), z.len()));
        for ((left, mid), right) in x.iter().zip(y).zip(z) {
            assert_eq!(left.emitter, mid.emitter);
            assert_eq!(mid.emitter, right.emitter);
            assert_eq!(left.position, mid.position);
            assert_eq!(left.dust.color, mid.dust.color);
            assert_eq!(left.dust.scale, mid.dust.scale);
            if mid.position != right.position
                || mid.dust.color != right.dust.color
                || mid.dust.scale != right.dust.scale
            {
                assert!(mid.emitter == "water" || mid.emitter == "spray", "t={t}");
                changed += 1;
            }
        }
    }
    assert!((1..=1230).contains(&changed));
    eprintln!("余韵 改动 {changed} 点");
    Ok(())
}
