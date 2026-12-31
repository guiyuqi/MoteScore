//! Point envelopes and editing invariants for all eight authored works.
use anyhow::Result;
use mcfx::effect::{Effect, ride::visibility};
use serde_json::json;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

#[test]
fn every_pattern_keeps_its_vanilla_envelope() -> Result<()> {
    for id in [
        "pearl84", "skip84", "tip84", "three84", "heft84", "win84_a", "win84_b", "win84_c",
    ] {
        let d = source(id)?;
        let (duration, peak, total, limit) = match id {
            "skip84" => (320, 12, 2022, 114),
            "tip84" | "three84" | "heft84" => (240, 12, 948, 54),
            _ => (320, 45, 9138, 488),
        };
        let e = check(&d, duration, peak, total, limit)?;
        let a = &e.ride_plan;
        assert!(a.missing.is_empty());
        let mut contacts = vec![];
        for x in &a.instances {
            assert!(x.active, "{id} {x:?}");
            if x.event == "splash" {
                contacts.push(x.contact.tick)
            }
            assert!((x.contact.position[1] - 1.).abs() < 1e-8);
        }
        assert_eq!(
            contacts,
            match id {
                "win84_a" => vec![],
                "tip84" => vec![135],
                "three84" | "heft84" => vec![90, 135, 171],
                _ => vec![123, 183, 225],
            },
            "{id}"
        );
        if id == "pearl84" {
            assert_eq!(a.instances.len(), 6);
        }
    }
    Ok(())
}

#[test]
fn middle_accent_belongs_to_the_same_contact_after_removing_the_first() -> Result<()> {
    let mut d = source("win84_c")?;
    let first = Effect::parse(&serde_json::to_vec(&d)?)?;
    let p = &first.ride_plan.instances[1];
    assert!(p.locked && p.key == "k183");
    let key = d["rides"][0]["keys"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|k| k["tick"] == 123)
        .unwrap();
    key["value"][1] = json!(3.);
    let later = Effect::parse(&serde_json::to_vec(&d)?)?;
    let next = &later.ride_plan.instances[0];
    assert_eq!(later.ride_plan.instances.len(), 2);
    assert_eq!(p.key, next.key);
    assert_eq!(
        (p.contact, p.scale, p.tint),
        (next.contact, next.scale, next.tint)
    );
    assert!(next.locked);
    assert!(!later.ride_plan.instances[1].locked);
    Ok(())
}

#[test]
fn three_skiff_editions_only_change_the_water() -> Result<()> {
    let [a, b, c] = ["win84_a", "win84_b", "win84_c"]
        .map(|id| Effect::parse(&serde_json::to_vec(&source(id).unwrap()).unwrap()).unwrap());
    let mut changed = 0;
    for t in 0..320 {
        let (x, y, z) = (a.frame(t)?, b.frame(t)?, c.frame(t)?);
        assert_eq!((x.len(), y.len()), (y.len(), z.len()), "t={t}");
        for ((p, q), r) in x.iter().zip(y).zip(z) {
            assert!(
                p.position
                    .iter()
                    .zip(q.position)
                    .all(|(l, m)| (*l - m).abs() < 1e-6),
                "A/B t={t} {:?} {:?}",
                p.position,
                q.position
            );
            assert_eq!(p.dust.color, q.dust.color);
            assert_eq!(p.dust.scale, q.dust.scale);
            if q.position != r.position
                || q.dust.color != r.dust.color
                || q.dust.scale != r.dust.scale
            {
                assert_eq!(q.emitter, "water", "t={t}");
                changed += 1;
            }
        }
    }
    assert!((1..=588).contains(&changed));
    Ok(())
}

#[test]
fn select_second_contact_with_local_windows() -> Result<()> {
    let q = visibility::Request {
        event: "splash".into(),
        occurrence: 2,
        ..Default::default()
    };
    for id in ["pearl84", "win84_c"] {
        let w = visibility::windows(&source(id)?, &q)?;
        assert_eq!(w.contact, 183);
        assert_eq!(w.ticks, [177, 183, 186, 192, 201, 213]);
    }
    Ok(())
}
