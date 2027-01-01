//! Eight GUI-authored documents. Check the emitted particles, not just the
//! presence of parameter metadata in the source.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::Value;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

fn lower(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
const STUDIES: [&str; 8] = [
    "bell86", "tone86", "drive86", "tempo86", "share86", "shw86_a", "shw86_b", "shw86_c",
];
#[test]
fn all_eight_bell_studies_preserve_load_and_contact_times() -> Result<()> {
    for id in STUDIES {
        let d = source(id)?;
        let (duration, peak, total, limit) = match id {
            "tone86" => (320, 12, 2022, 114),
            "drive86" | "tempo86" | "share86" => (240, 12, 948, 54),
            _ => (320, 45, 9138, 488),
        };
        let fx = check(&d, duration, peak, total, limit)?;
        let times = match id {
            "drive86" | "tempo86" | "share86" => vec![90, 135, 171],
            "tone86" => vec![183],
            _ => vec![123, 183, 225],
        };
        let plan = &fx.ride_plan;
        assert!(plan.missing.is_empty());
        let rows = d["responses"].as_array().unwrap();
        assert_eq!(plan.instances.len(), times.len() * rows.len());
        for e in rows {
            let mut ticks = vec![];
            for hit in plan.instances.iter().filter(|hit| e["id"] == hit.event) {
                assert!(hit.active && !hit.clipped, "{id} {hit:?}");
                assert!(
                    hit.assigned != 0 && hit.assigned == hit.limit,
                    "{id} {hit:?}"
                );
                let [x, y, z] = hit.contact.position;
                if matches!(id, "bell86" | "tone86") {
                    let side = if hit.contact.tick == 183 { -1. } else { 1. };
                    let (speed, force) = match hit.contact.tick {
                        123 => (0.055, 0.55),
                        183 => (0.111, 1.48),
                        225 => (0.071, 0.9),
                        _ => unreachable!(),
                    };
                    assert!((hit.contact.velocity[0] - speed * side).abs() < 1e-8);
                    assert!((hit.motion.values["impact"] - force).abs() < 1e-8);
                    assert!(
                        (x - 1.18 * side).abs() < 1e-8 && (y - 2.35).abs() < 1e-8 && z.abs() < 1e-8
                    );
                } else {
                    assert!((y - 1.).abs() < 1e-8);
                }
                ticks.push(hit.contact.tick);
            }
            assert_eq!(ticks, times, "{id}");
        }
        assert_eq!(
            d["response_clips"][0]["events"].as_array().unwrap().len(),
            rows.len()
        );
        if id != "shw86_a" {
            assert!(
                d["response_clips"][0]["params"]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
            );
        }
        eprintln!(
            "{id} {peak} / {total} / {limit} · {:?}",
            fx.lifetime_range()
        );
    }
    Ok(())
}

fn pulses(fx: &Effect, layer: &str, first: u32, last: u32) -> Result<Vec<u32>> {
    let mut out = vec![];
    for t in first..=last {
        if fx.frame(t)?.iter().any(|s| s.emitter == layer) {
            out.push(t);
        }
    }
    Ok(out)
}

#[test]
fn wind_bell_and_lessons_produce_distinct_parameterized_frames() -> Result<()> {
    for id in &STUDIES[..5] {
        let mut d = source(id)?;
        let fx = lower(&d)?;
        // Remove the first driver in isolation. The bell's independent
        // retiming changes peak pressure and can legitimately reschedule
        // sparse bamboo samples in the joint screen-space budget.
        d["response_clips"][0]["params"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        let plain = lower(&d)?;
        let mut changed = std::collections::BTreeSet::new();
        for t in 0..d["timeline"]["duration_ticks"].as_u64().unwrap() as u32 {
            let (a, b) = (plain.frame(t)?, fx.frame(t)?);
            for row in d["emitters"].as_array().unwrap() {
                let name = row["id"].as_str().unwrap();
                if a.iter()
                    .filter(|s| s.emitter == name)
                    .ne(b.iter().filter(|s| s.emitter == name))
                {
                    changed.insert(name);
                }
            }
        }
        let want: &[&str] = match *id {
            "bell86" | "tone86" => &["foil", "sparks", "wave"],
            _ => &["spray", "water"],
        };
        assert_eq!(changed.into_iter().collect::<Vec<_>>(), want, "{id}");
        if *id == "bell86" {
            assert_eq!(pulses(&fx, "sparks", 183, 225)?, [184, 190, 196, 202, 208]);
        }
        if *id == "tempo86" {
            assert_eq!(
                pulses(&fx, "spray", 135, 171)?,
                [137, 143, 149, 155, 161, 167]
            );
        }
    }
    Ok(())
}

#[test]
fn rain_controls_only_change_responses_and_the_last_step_only_changes_timing() -> Result<()> {
    let [a, b, c] = [source("shw86_a")?, source("shw86_b")?, source("shw86_c")?];
    let rename = |mut d: Value| {
        d["id"] = a["id"].clone();
        d["label"] = a["label"].clone();
        d
    };
    assert_eq!(rename(source("rain85")?), a);
    let mut neutral = rename(b.clone());
    neutral["response_clips"][0]
        .as_object_mut()
        .unwrap()
        .remove("params");
    assert_eq!(neutral, a);
    let mut slower = rename(c.clone());
    let time = slower["response_clips"][0]["params"]
        .as_array_mut()
        .unwrap()
        .pop()
        .unwrap();
    assert!(
        time["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["channel"] == "duration")
    );
    assert_eq!(slower, rename(b.clone()));
    let (x, y, z) = (lower(&a)?, lower(&b)?, lower(&c)?);
    let mut changed = 0;
    let mut b_ticks = vec![vec![]; 2];
    let mut c_ticks = vec![vec![]; 2];
    for t in 0..320 {
        let (p, q, r) = (x.frame(t)?, y.frame(t)?, z.frame(t)?);
        assert_eq!(p.len(), q.len());
        for (u, v) in p.iter().zip(&q) {
            if u != v {
                assert!(matches!(u.emitter, "water" | "spray" | "glimmer"));
                changed += 1;
            }
        }
        let keep = |p: &&mcfx::effect::Site<'_>| !matches!(p.emitter, "spray" | "glimmer");
        assert!(q.iter().filter(keep).eq(r.iter().filter(keep)), "t={t}");
        for (i, layer) in ["glimmer", "spray"].iter().enumerate() {
            b_ticks[i].extend(q.iter().filter(|s| s.emitter == *layer).map(|_| t));
            c_ticks[i].extend(r.iter().filter(|s| s.emitter == *layer).map(|_| t));
        }
    }
    assert_eq!(changed, 1227);
    let mut shifted = 0;
    for (from, to) in b_ticks.into_iter().zip(c_ticks) {
        assert_eq!(from.len(), to.len());
        shifted += from.iter().zip(&to).filter(|(x, y)| x != y).count();
    }
    assert_eq!(shifted, 92);
    eprintln!(
        "雨势改动 {changed} 个发射点，缓急重新排布 {} 个发射点",
        shifted
    );
    assert_eq!(pulses(&z, "glimmer", 183, 225)?, [184, 190, 196, 202, 208]);
    assert_eq!(
        pulses(&z, "spray", 123, 182)?,
        [125, 131, 137, 143, 149, 155, 161, 167, 173]
    );
    Ok(())
}
