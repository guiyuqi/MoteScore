//! Art acceptance on the effects saved by Studio. These tests compare actual
//! emitted sites and material addresses. Observer's images are checked separately.
use anyhow::{Context, Result, ensure};
use mcfx::effect::{Effect, PROTECTED_INDEX, Site, vision::Brush};
use serde_json::Value;
use std::{collections::BTreeMap, fs};

fn load(id: &str) -> Result<(Value, Effect)> {
    let path = format!("examples/{id}.mcfx.json");
    let bytes = fs::read(&path).with_context(|| path.clone())?;
    let effect = Effect::parse(&bytes).with_context(|| path.clone())?;
    let mut doc: Value = serde_json::from_slice(&bytes)?;
    let d = doc.as_object_mut().unwrap();
    assert_eq!(d.remove("id").unwrap(), id);
    d.remove("label");
    Ok((doc, effect))
}
fn strip_paint(doc: &mut Value) -> Value {
    doc["vision"]
        .as_object_mut()
        .unwrap()
        .remove("brushes")
        .unwrap()
}
fn validate_layers(doc: &Value, e: &Effect, n: usize) -> Result<Vec<Brush>> {
    let layers: Vec<Brush> = serde_json::from_value(doc["vision"]["brushes"].clone())?;
    let report = e.vision_report().unwrap();
    assert_eq!(layers.len(), n);
    assert_eq!(report.brushes.len(), n);
    for (b, s) in layers.iter().zip(&report.brushes) {
        ensure!(
            !b.signature.is_empty() && e.brush_signature(&b.emitter) == Some(b.signature.as_str()),
            "{} has an incorrect address on {}",
            b.name,
            b.emitter
        );
        ensure!(
            !s.stale
                && s.missing == 0
                && s.unsupported == 0
                && s.matched >= s.emitted
                && s.emitted > 0,
            "inactive layer {}: {s:?}",
            b.name
        );
    }
    assert_eq!(report.views.len(), 4);
    assert!(report.unmatched.is_empty());
    assert_eq!(report.after.commands, e.counts.total);
    assert!(report.after.commands <= report.before.commands);
    let cap = doc["vision"]["budget"].as_f64().unwrap_or_default();
    let duration = doc["timeline"]["duration_ticks"].as_u64().unwrap() as usize;
    assert!(report.frames.len() >= duration);
    let mut peak = 0;
    for frame in &report.frames {
        let expected = if (frame.tick as usize) < duration {
            e.frame(frame.tick)?.len()
        } else {
            0
        };
        assert_eq!(expected, frame.after.commands);
        peak = peak.max(expected);
        for s in [&frame.before, &frame.after] {
            for metric in [
                &s.coverage,
                &s.intensity,
                &s.continuity,
                &s.local_risk,
                &s.risk,
            ] {
                assert_eq!(metric.len(), 4);
                assert!(metric.iter().all(|x| (0.0..=1.).contains(x)));
            }
        }
        if cap > 0. {
            close(frame.after.over, (frame.after.live - cap).max(0.));
            if frame.after.over > 1e-6 {
                // The shared cap can be exceeded only by mandatory samples.
                assert!(
                    e.vision_frame(frame.tick, false)
                        .iter()
                        .all(|m| m.protected)
                );
            }
        }
    }
    assert_eq!(e.counts.peak, peak);
    Ok(layers)
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}");
}
fn material(s: &Site<'_>) -> u32 {
    s.index & !PROTECTED_INDEX
}
fn is_eye(s: &Site<'_>) -> bool {
    matches!(s.emitter, "ivory" | "wash") && matches!(material(s), 10 | 29)
}
fn is_fin(s: &Site<'_>) -> bool {
    matches!(s.emitter, "ivory" | "wash") && matches!(material(s),13..=19|32..=38)
}
// For dust of one type, luminance times squared scale is proportional to
// the area-weighted brightness at birth, before projection or random decay.
fn light(s: &Site<'_>) -> f64 {
    let [r, g, b] = s.dust.color;
    (0.2126 * r + 0.7152 * g + 0.0722 * b) * s.dust.scale.powi(2)
}

#[test]
fn koi_keeps_every_source_motion_and_eye_and_recovers_fin_detail() -> Result<()> {
    let (old_doc, old) = load("koi68")?;
    let (a_doc, a) = load("koi_a")?;
    let (mut b_doc, b) = load("koi_b")?;
    let (mut c_doc, c) = load("koi_c")?;
    validate_layers(&b_doc, &b, 4)?;
    validate_layers(&c_doc, &c, 8)?;
    let first = strip_paint(&mut b_doc);
    let full = strip_paint(&mut c_doc);
    assert_eq!(first.as_array().unwrap(), &full.as_array().unwrap()[..4]);
    for d in [&a_doc, &b_doc, &c_doc] {
        assert_eq!(d, &old_doc);
    }
    assert_eq!((old.counts.total, old.counts.peak), (8279, 43));
    let mut eyes = [0; 3];
    let mut fins = [0; 3];
    let mut energy = [0.; 3];
    for t in 0..300 {
        let raw = old.unfocused_frame(t)?;
        assert_eq!(old.frame(t)?, a.frame(t)?, "old recording {t}");
        let expected: Vec<_> = raw.iter().filter(|p| is_eye(p)).collect();
        if (82..=251).contains(&t) {
            assert_eq!(expected.len(), 2, "missing eye pair {t}");
        }
        for (i, e) in [&a, &b, &c].into_iter().enumerate() {
            assert_eq!(e.unfocused_frame(t)?, raw, "variant {i}, source motion {t}");
            let row = e.frame(t)?;
            for (j, s) in row.iter().enumerate() {
                let r = &raw[e.original_index(t, j)];
                assert_eq!(
                    (s.emitter, s.index, s.position),
                    (r.emitter, r.index, r.position),
                    "variant {i}, motion {t}/{j}"
                );
                if is_fin(s) {
                    fins[i] += 1;
                    energy[i] += light(s);
                }
            }
            let actual: Vec<_> = row.iter().filter(|p| is_eye(p)).collect();
            assert_eq!(
                actual.len(),
                expected.len(),
                "variant {i}, fixed red eyes at {t}"
            );
            eyes[i] += actual.len();
            for (s, r) in actual.into_iter().zip(&expected) {
                assert_eq!(
                    (s.emitter, s.index, s.position, s.dust.color),
                    (r.emitter, r.index, r.position, r.dust.color)
                );
                let factor = if i == 0 { 1. } else { 0.72 * 0.86 };
                close(s.dust.scale, (r.dust.scale * factor).max(0.01));
            }
        }
    }
    for e in [&b, &c] {
        assert!(e.counts.peak <= old.counts.peak && e.counts.total <= old.counts.total * 11 / 10);
        assert_eq!(e.vision_report().unwrap().before.commands, 9511);
    }
    // The smaller dots should actually leave less residual red at the
    // turns. This measures predicted history only, excluding fresh eyes.
    let residue = |e: &Effect| {
        [131, 152, 180, 201, 222]
            .into_iter()
            .flat_map(|t| e.vision_frame(t, false))
            .filter(|m| {
                m.age > 0
                    && matches!(m.emitter.as_str(), "ivory" | "wash")
                    && matches!(m.id, 10 | 29)
            })
            .map(|m| m.radius * m.radius * m.opacity * m.weight)
            .sum::<f64>()
    };
    let history = [residue(&a), residue(&b), residue(&c)];
    println!(
        "koi commands {:?}, eyes {eyes:?}, historical eye area {history:?}, fin commands {fins:?}, fin light {energy:?}",
        [a.counts.total, b.counts.total, c.counts.total]
    );
    assert!(history[0] > 0. && history[1] < 0.5 * history[0]);
    close(history[1], history[2]);
    assert!(energy[2] > energy[1] && fins[2] * 10 >= fins[1] * 9);
    Ok(())
}

fn non_moon(e: &Effect, tick: u32) -> Result<BTreeMap<usize, Site<'_>>> {
    Ok(e.frame(tick)?
        .into_iter()
        .enumerate()
        .filter(|(_, p)| p.emitter != "moon")
        .map(|(i, p)| (e.original_index(tick, i), p))
        .collect())
}

#[test]
fn moon_uses_the_moving_lanterns_of_c_and_every_lunar_command_of_a() -> Result<()> {
    let (a_doc, a) = load("flow_a")?;
    let (c_doc, c) = load("flow_c")?;
    let (mut doc, moon) = load("moon69")?;
    let layers = validate_layers(&doc, &moon, 1)?;
    let layer = &layers[0];
    assert_eq!(layer.emitter, "moon");
    assert!((0..8).all(|i| layer.weight(i) == 1.));
    assert!(
        layer.locks.emission
            && layer.locks.position
            && layer.locks.grain
            && layer.locks.color
            && layer.locks.continuity
            && layer.locks.intensity
    );
    strip_paint(&mut doc);
    assert_eq!(doc, c_doc);
    doc.as_object_mut().unwrap().remove("vision");
    assert_eq!(doc, a_doc);
    let reference = serde_json::to_vec(a.simulation_report().context("flow_a simulation")?)?;
    for variant in [&c, &moon] {
        ensure!(
            serde_json::to_vec(variant.simulation_report().context("missing lanterns")?)?
                == reference,
            "lantern births, trajectories or events changed"
        );
    }
    let mut total = [0; 3];
    let mut power = [0.; 3];
    let (mut changed, mut restored, mut removed) = (0, 0, 0);
    for tick in 0..240 {
        let raw = a.frame(tick)?;
        assert_eq!(c.unfocused_frame(tick)?, raw);
        assert_eq!(moon.unfocused_frame(tick)?, raw);
        let centers = |e: &Effect| e.spatial_frame(0, 2, 0, tick).map(|s| s.centers);
        assert_eq!(centers(&c), centers(&moon), "lantern placement at {tick}");
        let original: Vec<_> = raw.iter().filter(|s| s.emitter == "moon").collect();
        assert_eq!(original.len(), if tick % 4 == 0 { 8 } else { 0 });
        for (i, e) in [&a, &c, &moon].into_iter().enumerate() {
            let row = e.frame(tick)?;
            let points: Vec<_> = row.iter().filter(|s| s.emitter == "moon").collect();
            total[i] += points.len();
            power[i] += points.iter().map(|s| light(s)).sum::<f64>();
            if i == 2 {
                assert_eq!(
                    points, original,
                    "lunar positions, colors, scale and particle parameters at {tick}"
                );
            }
            for (j, p) in row.iter().enumerate() {
                let r = &raw[e.original_index(tick, j)];
                assert_eq!(
                    (p.emitter, p.index, p.position),
                    (r.emitter, r.index, r.position)
                );
            }
        }
        let previous = non_moon(&c, tick)?;
        let now = non_moon(&moon, tick)?;
        for (id, p) in &now {
            match previous.get(id) {
                None => restored += 1,
                Some(old) if old != p => changed += 1,
                _ => (),
            }
        }
        removed += previous.keys().filter(|id| !now.contains_key(*id)).count();
    }
    println!(
        "moon A / C / protected: commands {total:?}, area-weighted light {power:?}, other commands vs C: edited {changed}, restored {restored}, removed {removed}"
    );
    assert_eq!((total[0], total[2]), (480, 480));
    assert!(power[1] < power[0]);
    close(power[2], power[0]);
    assert!(moon.counts.peak <= a.counts.peak && moon.counts.total <= a.counts.total);
    assert!(moon.vision_report().unwrap().after.live < c.vision_report().unwrap().before.live);
    Ok(())
}

#[test]
fn portraits_share_the_same_animation_and_bring_in_the_eyes_after_the_gold() -> Result<()> {
    let (doc, dian) = load("dian69")?;
    let (sparse, bai) = load("bai69")?;
    let pens = validate_layers(&doc, &dian, 6)?;
    validate_layers(&sparse, &bai, 3)?;
    assert_eq!(doc["emitters"][0], sparse["emitters"][0]);
    let shape = |d: &Value| {
        let mut fish = d["emitters"][1].clone();
        fish.as_object_mut().unwrap().remove("id");
        fish.as_object_mut().unwrap().remove("label");
        fish
    };
    assert_eq!(shape(&doc), shape(&sparse));
    assert!(pens[0].opacity_at(61, 300) > pens[1].opacity_at(61, 300));
    assert!(pens[1].opacity_at(61, 300) > pens[2].opacity_at(61, 300));
    let mut reds = vec![];
    for tick in [83, 85, 89, 91] {
        let row = dian.frame(tick)?;
        let eyes: Vec<_> = row
            .iter()
            .filter(|p| p.emitter == "silk" && matches!(material(p), 10 | 29))
            .collect();
        assert_eq!(eyes.len(), 2);
        assert_eq!(eyes[0].dust.color, eyes[1].dust.color);
        reds.push(eyes[0].dust.color[0]);
    }
    assert!(reds.windows(2).all(|w| w[0] < w[1]));
    close(reds[3], 1.);
    let negative_space = &bai.vision_report().unwrap().brushes[0];
    assert!(negative_space.emitted * 2 < negative_space.matched);
    for e in [&dian, &bai] {
        assert!(e.counts.peak <= 43 && e.counts.total <= 8279);
    }
    println!(
        "painted eye red channel {reds:?}, open space retained {}/{}",
        negative_space.emitted, negative_space.matched
    );
    Ok(())
}

#[test]
fn introductory_studies_retain_their_individual_lessons() -> Result<()> {
    let (doc, red) = load("red69")?;
    validate_layers(&doc, &red, 2)?;
    let center = |tick| -> Result<[f64; 3]> {
        Ok(red
            .frame(tick)?
            .into_iter()
            .find(|s| material(s) == 0)
            .unwrap()
            .dust
            .color)
    };
    assert!(center(35)?[1] > center(42)?[1] && center(42)?[1] > center(48)?[1]);
    let (doc, tri) = load("tri69")?;
    validate_layers(&doc, &tri, 3)?;
    let row = tri.frame(123)?;
    assert_eq!(row.len(), 27);
    for p in row {
        let expected =
            [[1., 0.072, 0.037], [1., 0.68, 0.18], [0.21, 0.87, 0.77]][material(&p) as usize / 9];
        for (a, b) in p.dust.color.into_iter().zip(expected) {
            close(a, b);
        }
    }
    let (doc, mist) = load("mist69")?;
    let strokes = validate_layers(&doc, &mist, 3)?;
    assert!(strokes[0].density > strokes[1].density && strokes[1].density > strokes[2].density);
    let report = mist.vision_report().unwrap();
    assert!(report.after.commands < report.before.commands);
    assert!(report.brushes[2].emitted < report.brushes[2].matched);
    Ok(())
}
