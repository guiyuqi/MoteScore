//! The checked-in GUI drawings, their full compiled output and the geometric
//! sockets are separate evidence. A sampled particle is not a joint.
use anyhow::{Context, Result};
use mcfx::effect::Effect;
use serde_json::{Value, json};

fn source(id: &str) -> Result<Value> {
    let doc: Value = serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json"))?)?;
    assert_eq!(doc["id"], id);
    assert!(id.len() <= 7);
    Ok(doc)
}

fn check(doc: &Value, duration: u32, peak: usize, total: usize, limit: u64) -> Result<Effect> {
    let id = doc["id"].as_str().unwrap();
    assert_eq!(doc["timeline"]["duration_ticks"], duration);
    let fx = Effect::parse(&serde_json::to_vec(doc)?)?;
    let r = fx.cadence_report().context("missing cadence analysis")?;
    assert!(r.warning.is_empty(), "{id}: {}", r.warning);
    assert_eq!((r.before.peak, r.before.total), (peak, total), "{id}");
    assert_eq!((r.after.peak, r.after.total), (peak, total), "{id}");
    assert_eq!(r.alive_limit, limit);
    assert!(r.after.alive <= limit);
    for layer in &r.layers {
        let s = layer.screen.as_ref().context("missing screen analysis")?;
        assert!(s.warning.is_empty(), "{id}/{}: {}", layer.id, s.warning);
        assert!(s.frames.iter().any(|m| m.active));
    }
    let mut actual = (0, 0);
    // Seek backward to expose any accidental dependence on playback direction.
    for t in (0..duration).rev() {
        let frame = fx.frame(t)?;
        for layer in &r.layers {
            assert_eq!(
                frame.iter().filter(|p| p.emitter == layer.id).count(),
                layer.frames[t as usize].after as usize,
                "{id}/{} at {t}",
                layer.id
            );
        }
        actual.0 = actual.0.max(frame.len());
        actual.1 += frame.len();
    }
    assert_eq!(actual, (peak, total), "{id}");
    Ok(fx)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

fn attachment(fx: &Effect, doc: &Value) {
    let duration = doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
    for p in doc["emitters"].as_array().unwrap() {
        let b = &p["source"]["settings"]["bind"];
        if b.is_null() {
            continue;
        }
        let child = p["id"].as_str().unwrap();
        let parent = b["parent"].as_str().unwrap();
        let arc = b["arc"].as_f64().unwrap();
        let root = |t| fx.stroke_anchor(child, t, 0.).unwrap();
        let socket = |t| fx.stroke_anchor(parent, t, arc).unwrap();
        let release = b["release"].as_u64().map_or(duration - 1, |t| t as u32);
        for t in 0..=release {
            assert!(
                distance(root(t), socket(t)) < 1e-10,
                "{} {parent}/{child} at {t}",
                doc["id"]
            );
        }
        if release == duration - 1 {
            continue;
        }
        let from = socket(release - 1);
        let at = socket(release);
        let inherit = b["inherit"].as_f64().unwrap();
        assert!(distance(from, at) > 1e-5);
        for t in release + 1..duration {
            let age = f64::from(t - release);
            let expected = std::array::from_fn(|i| {
                at[i]
                    + age * (at[i] - from[i]) * inherit
                    + 0.5 * age * age * b["gravity"][i].as_f64().unwrap()
            });
            assert!(distance(expected, root(t)) < 1e-9, "{child} at {t}");
        }
    }
}

#[test]
fn bamboo_keeps_its_root_and_sends_leaves_down_the_chain() -> Result<()> {
    for (id, peak, total, limit, masters) in
        [("reed77", 45, 9138, 488, 5), ("sprig77", 12, 2022, 114, 1)]
    {
        let d = source(id)?;
        let fx = check(&d, 320, peak, total, limit)?;
        attachment(&fx, &d);
        let strokes = d["emitters"].as_array().unwrap();
        assert_eq!(
            strokes
                .iter()
                .filter(|p| p["source"]["settings"]["bind"]["master"] == "blade")
                .count(),
            masters
        );
        let at = |t, s| fx.stroke_anchor("culm", t, s).unwrap();
        for t in 0..320 {
            assert_eq!(at(0, 0.), at(t, 0.));
            assert_eq!(at(0, 0.1), at(t, 0.1));
        }
        assert!(distance(at(0, 1.), at(146, 1.)) > 0.25);
        assert_eq!(at(0, 1.), at(223, 1.));
        assert!(!fx.frame(154)?.is_empty());
        assert!((284..320).all(|t| fx.frame(t).unwrap().is_empty()));
    }
    Ok(())
}

#[test]
fn three_lessons_hold_the_same_budget_and_only_one_leaf_is_freed() -> Result<()> {
    let fixed = source("trio77")?;
    let falling = source("drift77")?;
    let mut before = falling.clone();
    for k in ["id", "label"] {
        before[k] = fixed[k].clone()
    }
    let b = before["emitters"][2]["source"]["settings"]["bind"]
        .as_object_mut()
        .unwrap();
    assert_eq!(b.remove("release"), Some(json!(96)));
    for k in ["spin", "gravity", "inherit"] {
        assert!(b.remove(k).is_some());
    }
    assert_eq!(before, fixed);
    for d in [source("bend77")?, fixed, falling] {
        let fx = check(&d, 240, 12, 948, 54)?;
        attachment(&fx, &d);
        assert!(!fx.frame(96)?.is_empty());
    }
    Ok(())
}

#[test]
fn willow_controls_isolate_bending_then_attachment_with_the_same_cost() -> Result<()> {
    let a = source("liu77_a")?;
    let b = source("liu77_b")?;
    let c = source("liu77_c")?;
    let mut expected = source("willow")?;
    let old = Effect::parse(&serde_json::to_vec(&expected)?)?;
    for d in [&a, &b, &c] {
        for k in ["id", "label"] {
            expected[k] = d[k].clone();
        }
        if d == &b {
            for i in 2..6 {
                expected["emitters"][i]["source"]["settings"]["flex"] =
                    d["emitters"][i]["source"]["settings"]["flex"].clone();
            }
        }
        if d == &c {
            for i in 6..8 {
                expected["emitters"][i]["source"]["settings"]["bind"] =
                    d["emitters"][i]["source"]["settings"]["bind"].clone();
                expected["emitters"][i]["transform"] = json!({});
            }
        }
        assert_eq!(expected, *d);
    }
    let baseline = check(&a, 320, 45, 9138, 488)?;
    let bent = check(&b, 320, 45, 9138, 488)?;
    let linked = check(&c, 320, 45, 9138, 488)?;
    attachment(&linked, &c);
    for t in 0..320 {
        assert_eq!(baseline.frame(t)?, old.frame(t)?);
    }
    for (i, name, leaf, release) in [(6, "deep", "gold", 143), (7, "pale", "amber", 152)] {
        let arc = c["emitters"][i]["source"]["settings"]["bind"]["arc"]
            .as_f64()
            .unwrap();
        let error = |fx: &Effect, t| {
            distance(
                fx.stroke_anchor(name, t, arc).unwrap(),
                fx.stroke_anchor(leaf, t, 0.).unwrap(),
            )
        };
        let mut max: f64 = 0.;
        for t in 0..=release {
            assert!(error(&baseline, t) < 1e-10);
            max = max.max(error(&bent, t));
            assert!(error(&linked, t) < 1e-10);
            assert_eq!(
                bent.stroke_anchor(name, t, arc),
                linked.stroke_anchor(name, t, arc)
            );
        }
        assert!(max > 0.01, "{leaf} needs a nonzero bending displacement");
        eprintln!("{leaf} max stalk distance under separate motion {max:.6}");
    }
    Ok(())
}
