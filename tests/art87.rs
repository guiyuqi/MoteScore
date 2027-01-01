//! These are the saved Studio documents. Compare actual emitted sites and
//! contacts as well as source edits and replay totals.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::Value;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

const HALL: &[&str] = &["hall87", "gust87"];
const STUDIES: &[&str] = &["air87", "fade87", "relay87"];
const CHIME: &[&str] = &["chm87_a", "chm87_b", "chm87_c"];

fn lower(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}

#[test]
fn all_eight_studies_preserve_load_and_complete_each_trigger() -> Result<()> {
    for &id in HALL.iter().chain(STUDIES).chain(CHIME) {
        let d = source(id)?;
        let fx = if STUDIES.contains(&id) {
            check(&d, 240, 12, 948, 54)?
        } else if id == "gust87" {
            check(&d, 320, 12, 2022, 114)?
        } else {
            check(&d, 320, 45, 9138, 488)?
        };
        let plan = &fx.ride_plan;
        assert!(plan.missing.is_empty(), "{id}");
        let mut ticks = vec![];
        for h in &plan.instances {
            assert!(
                h.active && !h.clipped && h.assigned == h.limit && h.assigned != 0,
                "{id} {h:?}"
            );
            ticks.push(h.contact.tick);
        }
        ticks.sort_unstable();
        let expected = if STUDIES.contains(&id) {
            vec![90, 90, 135, 135, 171, 171]
        } else if id == "gust87" {
            vec![183; 3]
        } else {
            vec![123, 123, 123, 183, 183, 183, 225, 225, 225]
        };
        assert_eq!(ticks, expected, "{id}");
        eprintln!(
            "{id} {:?} · {:?}",
            fx.cadence_report().unwrap().after,
            fx.lifetime_range().unwrap()
        );
    }
    Ok(())
}

#[test]
fn wind_propagates_to_the_physical_socket_before_the_ring_is_created() -> Result<()> {
    for &id in HALL {
        let mut d = source(id)?;
        let fx = lower(&d)?;
        for e in d["responses"].as_array().unwrap() {
            let hit = fx
                .ride_plan
                .instances
                .iter()
                .find(|h| e["id"] == h.event)
                .unwrap();
            let p = hit.contact.position;
            let center: [f64; 3] = serde_json::from_value(e["center"].clone())?;
            let dist = p
                .iter()
                .zip(center)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(
                (dist - e["radius"].as_f64().unwrap()).abs() < 1e-7,
                "{id} {hit:?}"
            );
            assert!(hit.contact.velocity[0] > 0. && hit.contact.velocity[1] > 0.);
            let projection = (center[0] + 3.6) / 0.06;
            assert_eq!(hit.contact.tick, 123 + projection.round() as u32);
        }
        // Change just the wind clock without editing tracks, contacts, or
        // template cues. The collisions and all three onsets move together.
        d["modulators"][0]["delay"] = 3.into();
        let late = lower(&d)?;
        assert_eq!(late.ride_plan.instances.len(), fx.ride_plan.instances.len());
        for (a, b) in fx.ride_plan.instances.iter().zip(&late.ride_plan.instances) {
            assert_eq!(a.contact.tick + 3, b.contact.tick);
            assert_eq!(a.contact.position, b.contact.position);
            assert_eq!(a.event, b.event);
            assert!(b.active && !b.clipped);
        }
        // At half strength the clappers miss the lips altogether.
        d["modulators"][0]["gain"] = 0.5.into();
        let quiet = lower(&d)?;
        assert!(quiet.ride_plan.instances.is_empty());
        for t in 0..320 {
            assert!(quiet.frame(t)?.iter().all(|s| {
                !["_wave", "_gilt", "_flecks"]
                    .iter()
                    .any(|x| s.emitter.ends_with(x))
            }));
        }
    }
    Ok(())
}

#[test]
fn the_three_exercises_change_only_the_intended_layers() -> Result<()> {
    for &id in STUDIES {
        let mut d = source(id)?;
        let active = lower(&d)?;
        d.as_object_mut().unwrap().remove("modulators");
        let plain = lower(&d)?;
        let mut layers = std::collections::BTreeSet::new();
        for t in 0..240 {
            let a = active.frame(t)?;
            let b = plain.frame(t)?;
            assert_eq!(a.len(), b.len());
            for (p, q) in a.iter().zip(b) {
                assert_eq!(p.emitter, q.emitter);
                if *p != q {
                    layers.insert(p.emitter);
                }
            }
        }
        let expected: &[&str] = if id == "air87" {
            &["needle", "spray", "water"]
        } else {
            &["spray", "water"]
        };
        assert_eq!(layers.into_iter().collect::<Vec<_>>(), expected, "{id}");
    }
    Ok(())
}

#[test]
fn wind_bell_controls_change_only_the_responses_without_moving_any_emission_tick() -> Result<()> {
    let original = source("bell86")?;
    let canonical = |mut d: Value| {
        d["id"] = original["id"].clone();
        d["label"] = original["label"].clone();
        d
    };
    let (a, b, c) = (
        canonical(source(CHIME[0])?),
        canonical(source(CHIME[1])?),
        canonical(source(CHIME[2])?),
    );
    assert_eq!(original, a);
    let mut neutral = c.clone();
    let shared = neutral["modulators"].as_array_mut().unwrap().pop().unwrap();
    assert_eq!(shared["clock"], "global");
    assert_eq!(neutral, b);
    assert_eq!(neutral["modulators"][0]["clock"], "local");
    neutral.as_object_mut().unwrap().remove("modulators");
    assert_eq!(neutral, a);

    let (x, y, z) = (lower(&a)?, lower(&b)?, lower(&c)?);
    let mut changed = [0; 3];
    for t in 0..320 {
        let (p, q, r) = (x.frame(t)?, y.frame(t)?, z.frame(t)?);
        assert_eq!((p.len(), p.len()), (q.len(), r.len()), "t={t}");
        for ((u, v), w) in p.iter().zip(q.iter()).zip(r.iter()) {
            assert_eq!((u.emitter, u.index), (v.emitter, v.index));
            assert_eq!((u.emitter, u.index), (w.emitter, w.index));
            if !matches!(u.emitter, "wave" | "foil" | "sparks") {
                assert!(u == v && u == w, "{t} {}", u.emitter);
            }
            for (count, modified) in changed.iter_mut().zip([u != v, v != w, u != w]) {
                *count += usize::from(modified);
            }
        }
    }
    assert_eq!(changed, [1230; 3]);
    eprintln!("风铃响应变化 A/B · B/C · A/C {changed:?}");
    Ok(())
}
