//! Editable movement, local wing animation and the budget paid for a water ring.
use anyhow::Result;
use mcfx::effect::{Effect, ride};
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};
use serde_json::{Value, json};

#[test]
fn flight_exercises_keep_their_point_envelopes() -> Result<()> {
    for (id, peak, total, life, touch, delay, points) in [
        ("skiff83", 45, 9138, 488, 183, 0, 14),
        ("dip83", 12, 2022, 114, 183, 1, 9),
        ("join83", 12, 948, 54, 0, 0, 0),
        ("flap83", 12, 948, 54, 0, 0, 0),
        ("pond83", 12, 948, 54, 171, 0, 6),
    ] {
        let doc = source(id)?;
        let duration = if total == 948 { 240 } else { 320 };
        let fx = check(&doc, duration, peak, total, life)?;
        let plan = ride::inspect(&doc)?;
        let members = doc["rides"][0]["members"].as_array().unwrap();
        assert!(members.len() >= 2);
        for m in members {
            let key = m["layer"].as_str().unwrap();
            let row = doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|l| l["id"] == key)
                .unwrap();
            assert!(row["transform"].get("translation").is_none(), "{id} {key}");
            if key.starts_with("wing_") {
                assert!(
                    row["transform"]["rotation_deg"]["keyframes"]
                        .as_array()
                        .unwrap()
                        .len()
                        > 20
                );
            }
            for t in [60, 93, 117, 171, 204] {
                let centre = fx.layer_map(key, t).unwrap().point([0.; 3]);
                assert_eq!(Some(centre), plan.position("flight", t), "{id} {key} {t}");
            }
        }
        if touch == 0 {
            assert!(plan.cues.is_empty());
            continue;
        }
        let [cue] = plan.cues.as_slice() else {
            panic!("{id} expected one water cue")
        };
        assert!(cue.active && !cue.clipped);
        assert_eq!(cue.detected, 1);
        assert_eq!(cue.contact.unwrap().tick, touch);
        let at = touch + delay;
        assert_eq!(cue.start, Some(at));
        assert!(fx.frame(at - 1)?.iter().all(|s| s.emitter != "water"));
        assert_eq!(
            fx.frame(at)?
                .iter()
                .filter(|s| s.emitter == "water")
                .count(),
            points
        );
    }
    Ok(())
}

#[test]
fn extracting_the_three_translations_is_lossless_and_only_the_pool_changes_in_c() -> Result<()> {
    let old = source("ferry82")?;
    let mut a = source("fly83_a")?;
    let b = source("fly83_b")?;
    let c = source("fly83_c")?;
    let original = check(&a, 320, 45, 9138, 488)?;
    let shared = check(&b, 320, 45, 9138, 488)?;
    let waves = check(&c, 320, 45, 9138, 488)?;
    for key in ["id", "label"] {
        a[key] = old[key].clone();
    }
    assert_eq!(old, a);
    assert_eq!(b["rides"], c["rides"]);
    assert_eq!(b["rides"][0]["members"].as_array().unwrap().len(), 3);
    for i in 7..10 {
        let prev = &old["emitters"][i]["transform"];
        let next = &b["emitters"][i]["transform"];
        assert_eq!(b["rides"][0]["keys"], prev["translation"]["keyframes"]);
        assert!(next.get("translation").is_none());
        assert_eq!(prev["rotation_deg"], next["rotation_deg"]);
        assert_eq!(prev["scale"], next["scale"]);
    }
    let mut moved = 0;
    let mut compared = 0;
    for t in 0..320 {
        let first = original.frame(t)?;
        let second = shared.frame(t)?;
        assert_eq!(first, second, "extraction drift tick={t}");
        let third = waves.frame(t)?;
        assert_eq!(first.len(), third.len(), "new births tick={t}");
        compared += first.len();
        for (x, y) in first.iter().zip(third) {
            if x.emitter == "water" {
                assert_eq!(y.emitter, if t < 207 { "pond" } else { "water" });
                assert_eq!(x.dust.scale, y.dust.scale);
                assert_ne!(x.position, y.position);
                moved += 1;
            } else {
                assert_eq!(x, &y, "changed {} tick={t}", x.emitter);
            }
        }
    }
    assert_eq!((compared, moved), (9138, 50 * 14));
    Ok(())
}

fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}

#[test]
fn editing_the_dip_moves_retimes_or_removes_just_the_response() -> Result<()> {
    let mut doc = source("fly83_c")?;
    let base = parse(&doc)?;
    let key = doc["rides"][0]["keys"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|k| k["tick"] == 207)
        .unwrap();
    key["tick"] = json!(201);
    key["value"][0] = json!(1.12);
    let next = parse(&doc)?;
    let plan = ride::inspect(&doc)?;
    assert_eq!(plan.cues[0].start, Some(201));
    assert_eq!(plan.cues[0].detected, 1);
    assert!(next.frame(200)?.iter().all(|s| s.emitter != "water"));
    // The original and relocated ring must have the same age, including size,
    // angle and expansion. The original scene's lighting may change their RGB.
    let mut seen = 0;
    for old in (207..310).step_by(3) {
        let points = |fx: &Effect, t| -> Result<Vec<_>> {
            Ok(fx
                .frame(t)?
                .into_iter()
                .filter(|s| s.emitter == "water")
                .map(|s| (s.position, s.dust.scale))
                .collect())
        };
        let x = points(&base, old)?;
        let y = points(&next, old - 6)?;
        assert_eq!(x.len(), y.len());
        seen += y.len();
        for ((a, u), (b, v)) in x.into_iter().zip(y) {
            assert!(
                (a[0] - b[0] - 1.).abs() < 1e-9
                    && (a[1] - b[1]).abs() < 1e-9
                    && (a[2] - b[2]).abs() < 1e-9
            );
            assert_eq!(u, v);
        }
    }
    assert_eq!(seen, 35 * 14);

    doc["responses"][0]["level"] = json!(1.35);
    let early = ride::inspect(&doc)?;
    assert!(early.cues[0].start.unwrap() < 201);
    assert!((early.cues[0].contact.unwrap().position[1] - 1.35).abs() < 1e-9);

    doc["responses"][0]["level"] = json!(0.5);
    let miss = ride::inspect(&doc)?;
    assert!(miss.cues[0].start.is_none() && !miss.cues[0].active);
    let dry = parse(&doc)?;
    let mut remaining = 0;
    for t in 0..320 {
        let frame = dry.frame(t)?;
        assert!(frame.iter().all(|s| s.emitter != "water"));
        remaining += frame.iter().filter(|s| s.emitter == "pond").count();
    }
    assert_eq!(remaining, 15 * 14);
    Ok(())
}
