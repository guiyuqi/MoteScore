//! Reopened GUI projects. Check the authored dependency, its world motion and
//! the full scheduler envelope independently of the game captures.
use anyhow::{Context, Result};
use mcfx::effect::Effect;
use mcfx::effect::stroke::{MotionEdit, edit_motions};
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

fn connected(fx: &Effect, doc: &Value) {
    let duration = doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
    for l in doc["emitters"].as_array().unwrap() {
        let s = &l["source"]["settings"];
        let b = &s["bind"];
        let Some(parent) = b["parent"].as_str() else {
            continue;
        };
        let id = l["id"].as_str().unwrap();
        let at = b["arc"].as_f64().unwrap();
        let detach = fx.stroke_release(id);
        if b["cue"].is_object() {
            assert!(detach.is_some(), "{id} cue unreachable");
            eprintln!("{} {id} last attached at {}", doc["id"], detach.unwrap());
        }
        let end = detach.unwrap_or(duration - 1);
        let root = |t| fx.stroke_anchor(id, t, 0.).unwrap();
        let socket = |t| fx.stroke_anchor(parent, t, at).unwrap();
        for t in 0..=end {
            assert!(distance(root(t), socket(t)) < 1e-9, "{id} gap at {t}");
        }
        if end + 20 < duration {
            assert!(distance(root(end + 20), socket(end + 20)) > 0.01);
        }
    }
}

#[test]
fn reeds_have_distinct_wind_arrivals_and_unchanged_emitters() -> Result<()> {
    for (id, baseline, peak, total, cap, n) in [
        ("snow78", "reed77", 45, 9138, 488, 9),
        ("ear78", "sprig77", 12, 2022, 114, 3),
    ] {
        let d = source(id)?;
        let old = source(baseline)?;
        let fx = check(&d, 320, peak, total, cap)?;
        connected(&fx, &d);
        assert_eq!(d["emitters"].as_array().unwrap().len(), n);
        assert_eq!(d["stroke_motions"].as_array().unwrap().len(), 1);
        for (a, b) in d["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .zip(old["emitters"].as_array().unwrap())
        {
            let s = &a["source"]["settings"];
            assert_eq!(a["schedule"], b["schedule"]);
            assert_eq!(s["count"], b["source"]["settings"]["count"]);
            assert_eq!(s["drives"][0]["motion"], "breeze");
        }
        if id == "snow78" {
            let first = |name| {
                (0..145)
                    .find(|&t| {
                        distance(
                            fx.stroke_anchor(name, t, 1.).unwrap(),
                            fx.stroke_rest(name, t, 1.).unwrap(),
                        ) > 0.03
                    })
                    .unwrap()
            };
            let times = ["bank", "rush", "pool"].map(first);
            eprintln!("wind arrival {:?}", times);
            assert_eq!(times, [59, 66, 79]);
            let t = fx.stroke_release("fluff").unwrap();
            assert_eq!(t, 133);
            let mut calm = d.clone();
            calm["emitters"][8]["source"]["settings"]["bind"]["cue"]["drift"] = json!(0.);
            let calm = Effect::parse(&serde_json::to_vec(&calm)?)?;
            assert_eq!(Some(t), calm.stroke_release("fluff"));
            let pos = |f: &Effect, at| f.stroke_anchor("fluff", at, 0.).unwrap();
            assert_eq!(pos(&fx, t), pos(&calm, t));
            assert!(distance(pos(&fx, t + 50), pos(&calm, t + 50)) > 0.02);
        } else {
            assert!(fx.stroke_release("snow").is_none());
        }
    }
    Ok(())
}

#[test]
fn lessons_add_propagation_then_one_threshold_event() -> Result<()> {
    let [mut fixed, mut wave, free] = [source("sync78")?, source("wave78")?, source("shed78")?];
    let sync_fx = check(&fixed, 240, 12, 948, 54)?;
    let wave_fx = check(&wave, 240, 12, 948, 54)?;
    let free_fx = check(&free, 240, 12, 948, 54)?;
    for (fx, doc) in [(&sync_fx, &fixed), (&wave_fx, &wave), (&free_fx, &free)] {
        connected(fx, doc);
    }
    let moved = |fx: &Effect, id, t| {
        distance(
            fx.stroke_anchor(id, t, 1.).unwrap(),
            fx.stroke_rest(id, t, 1.).unwrap(),
        )
    };
    for t in 0..240 {
        assert!((moved(&sync_fx, "left", t) - moved(&sync_fx, "right", t)).abs() < 1e-9);
    }
    assert!(moved(&wave_fx, "left", 66) > moved(&wave_fx, "right", 66) + 0.25);
    for k in ["id", "label"] {
        fixed[k] = wave[k].clone();
    }
    fixed["stroke_motions"][0]["field"] = wave["stroke_motions"][0]["field"].clone();
    assert_eq!(fixed, wave);
    for k in ["id", "label"] {
        wave[k] = free[k].clone();
    }
    for k in ["cue", "spin", "gravity", "inherit"] {
        wave["emitters"][3]["source"]["settings"]["bind"][k] =
            free["emitters"][3]["source"]["settings"]["bind"][k].clone();
    }
    assert_eq!(wave, free);
    assert_eq!(free_fx.stroke_release("seed"), Some(92));
    Ok(())
}

#[test]
fn bamboo_abc_uses_one_extraction_and_one_zone_only() -> Result<()> {
    let [a, b, c] = [source("zhu78_a")?, source("zhu78_b")?, source("zhu78_c")?];
    let mut old = source("reed77")?;
    for k in ["id", "label"] {
        old[k] = a[k].clone();
    }
    assert_eq!(old, a);
    let mut extracted = edit_motions(
        &a,
        &[MotionEdit::Extract {
            layer: "culm".into(),
            motion: "gust".into(),
            matching: true,
            link_releases: true,
        }],
    )?;
    for k in ["id", "label"] {
        extracted[k] = b[k].clone();
    }
    assert_eq!(extracted, b);
    for k in ["id", "label"] {
        extracted[k] = c[k].clone();
    }
    extracted["stroke_motions"][0]["field"] = c["stroke_motions"][0]["field"].clone();
    assert_eq!(extracted, c);
    let initial = check(&a, 320, 45, 9138, 488)?;
    let linked = check(&b, 320, 45, 9138, 488)?;
    let windy = check(&c, 320, 45, 9138, 488)?;
    connected(&linked, &b);
    connected(&windy, &c);
    for fx in [&initial, &linked] {
        assert_eq!(fx.stroke_release("dew"), Some(142));
        assert_eq!(fx.stroke_release("sun"), Some(164));
    }
    assert_eq!(windy.stroke_release("dew"), Some(135));
    assert_eq!(windy.stroke_release("sun"), Some(177));
    let mut differences = 0;
    for t in 0..320 {
        let p = serde_json::to_vec(&initial.frame(t)?)?;
        assert_eq!(p, serde_json::to_vec(&linked.frame(t)?)?, "t={t}");
        differences += usize::from(p != serde_json::to_vec(&windy.frame(t)?)?);
    }
    assert!(differences > 80);
    Ok(())
}
