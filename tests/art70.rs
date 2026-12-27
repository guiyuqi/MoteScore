//! Regression tests on the ordinary documents saved through Studio. Compare
//! authored motion before visual edits as well as actual particle output.
use anyhow::{Context, Result};
use mcfx::effect::{Effect, PROTECTED_INDEX, Site, stroke::Stroke};
use serde_json::Value;
use std::fs;

fn load(id: &str, cap: usize) -> Result<(Value, Effect)> {
    let path = format!("examples/{id}.mcfx.json");
    let bytes = fs::read(&path).with_context(|| path.clone())?;
    let effect = Effect::parse(&bytes).with_context(|| path.clone())?;
    let mut doc: Value = serde_json::from_slice(&bytes)?;
    let d = doc.as_object_mut().unwrap();
    assert_eq!(d.remove("id").unwrap(), id);
    d.remove("label");
    let mut peak = 0;
    let mut total = 0;
    for t in 0..doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 {
        let raw = effect.unfocused_frame(t)?;
        let frame = effect.frame(t)?;
        for (i, point) in frame.iter().enumerate() {
            let source = &raw[effect.original_index(t, i)];
            assert_eq!(
                (point.emitter, point.index, point.position),
                (source.emitter, source.index, source.position),
                "{id} motion at tick {t}"
            );
            assert!(point.position.iter().all(|x| x.is_finite()));
            assert!(point.dust.color.iter().all(|v| (0.0..=1.).contains(v)));
            assert!((0.01..=4.).contains(&point.dust.scale));
        }
        total += frame.len();
        peak = peak.max(frame.len());
    }
    assert_eq!((peak, total), (effect.counts.peak, effect.counts.total));
    assert!(total > 0 && peak <= cap, "{id} peak {peak} above {cap}");
    println!("{id}: peak {peak}, total {total}");
    Ok((doc, effect))
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}");
}
fn same(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        close(x, y);
    }
}
fn sample<'r>(row: &'r [Site<'_>], layer: &str, id: u32) -> &'r Site<'r> {
    row.iter()
        .find(|s| s.emitter == layer && s.index & !PROTECTED_INDEX == id)
        .unwrap_or_else(|| panic!("missing {layer} sample {id}"))
}
fn count(row: &[Site<'_>], layer: &str) -> usize {
    row.iter().filter(|p| p.emitter == layer).count()
}

#[test]
fn fish_reuses_the_original_rig_and_converges_after_writing() -> Result<()> {
    let (original, old) = load("dian69", 43)?;
    let (a_doc, a) = load("dian_a", 42)?;
    let (b_doc, b) = load("dian_b", 42)?;
    let (mut c_doc, c) = load("dian_c", 42)?;
    assert_eq!(original, a_doc);
    assert_eq!(a_doc["emitters"][0], b_doc["emitters"][0]);
    let fish = &a_doc["emitters"][1];
    let starts = [(43, 32), (49, 38), (81, 26), (89, 27), (110, 19)];
    let lines = c_doc["emitters"].as_array_mut().unwrap();
    assert_eq!(lines.len(), 7);
    for (i, (start, duration)) in starts.into_iter().enumerate() {
        let line = &mut lines[i + 2];
        for key in ["density", "schedule", "transform", "output"] {
            assert_eq!(line[key], fish[key]);
        }
        assert_eq!(line["source"]["kind"], "ink_stroke");
        let s = &mut line["source"]["settings"];
        assert_eq!(s["rig"], fish["source"]["settings"]);
        assert_eq!(s["write"]["start"], start);
        assert_eq!(s["write"]["duration"], duration);
        let static_clock = &b_doc["emitters"][i + 2]["source"]["settings"]["write"];
        assert_eq!(static_clock["duration"], 0);
        s["write"] = static_clock.clone();
    }
    assert_eq!(b_doc, c_doc, "only the writing clocks should differ");

    let mut fewer = 0;
    let mut lit = 0;
    for t in 0..300 {
        let a_row = a.frame(t)?;
        assert_eq!(old.frame(t)?, a_row, "point-for-point original at {t}");
        let rb = b.unfocused_frame(t)?;
        let rc = c.unfocused_frame(t)?;
        let fb = b.frame(t)?;
        let fc = c.frame(t)?;
        // While the fish and pool overlap, the shared visual budget may
        // trim different points. The pool trajectory itself has to match.
        if t.is_multiple_of(2) {
            let pool = a.unfocused_frame(t)?;
            assert_eq!(rb, pool, "pool B source at {t}");
            assert_eq!(rc, pool, "pool C source at {t}");
        }
        if t < 43 {
            assert_eq!(fb, a_row, "pool B at {t}");
            assert_eq!(fc, a_row, "pool C at {t}");
        }
        if t >= 129 {
            assert_eq!(rb, rc, "finished shape at {t}");
        }
        // Allow residual particles from the moving nib to age out of the
        // visual budget. The actual emitted sites then also have to agree.
        if t >= 165 {
            assert_eq!(fb, fc, "finished material at {t}");
        }
        if rb.len() > rc.len() {
            fewer += 1;
        }
        if (79..=251).contains(&t) && !t.is_multiple_of(2) {
            let src = a.unfocused_frame(t)?;
            for (j, k) in [10, 11, 12, 13, 29, 30, 31, 32].into_iter().enumerate() {
                let at = sample(&src, "silk", k).position;
                for row in [&rb, &rc] {
                    same(sample(row, "silk", j as u32).position, at);
                }
            }
            for (layer, start, end) in [
                ("belly", 0, 9),
                ("back", 0, 28),
                ("tail_high", 28, 37),
                ("tail_low", 9, 18),
                ("scale_line", 39, 42),
            ] {
                for (index, original) in [(0, start), (1, end)] {
                    let at = sample(&src, "silk", original).position;
                    same(sample(&rb, layer, index).position, at);
                }
            }
            for p in &rc {
                let fixed = sample(&rb, p.emitter, p.index & !PROTECTED_INDEX);
                same(p.position, fixed.position);
                if p.dust.scale > fixed.dust.scale {
                    assert!(t < 129);
                    lit += 1;
                }
            }
            if (91..=251).contains(&t) {
                for row in [&fb, &fc] {
                    for j in [0, 4] {
                        let p = sample(row, "silk", j);
                        same(p.dust.color, [1., 0.072, 0.037]);
                    }
                }
            }
        }
    }
    assert_eq!(b.unfocused_frame(95)?.len(), 42);
    let mid = c.unfocused_frame(95)?;
    assert!(count(&mid, "tail_high") > 0 && count(&mid, "tail_high") < 5);
    assert_eq!(count(&mid, "scale_line"), 0);
    assert_eq!(c.unfocused_frame(129)?.len(), 42);
    assert!(fewer > 0 && lit > 0);
    assert!(c.counts.total < b.counts.total);
    assert!(b.counts.total <= a.counts.total * 11 / 10);
    Ok(())
}

#[test]
fn orchid_grows_from_the_drop_then_writes_five_closed_petals() -> Result<()> {
    let (doc, e) = load("lan70", 60)?;
    let lines = doc["emitters"].as_array().unwrap();
    assert_eq!(lines.len(), 11);
    let starts = [0, 30, 43, 60, 90, 135, 144, 153, 162, 173, 185];
    let root = [-0.52, 0.72, 0.04];
    let center = [1.33, 4.58, 0.02];
    for (i, line) in lines.iter().enumerate() {
        let id = line["id"].as_str().unwrap();
        assert_eq!(line["source"]["kind"], "ink_stroke");
        let pen: Stroke = serde_json::from_value(line["source"]["settings"].clone())?;
        let w = &pen.write;
        let start = starts[i];
        assert_eq!(w.start, start);
        let finish = start + w.duration.next_multiple_of(2);
        let end = start + w.duration + w.hold + w.fade;
        if start > 0 {
            assert_eq!(count(&e.frame(start - 2)?, id), 0);
        }
        let begin = e.frame(start)?;
        assert_eq!(count(&begin, id), 1 + w.tip);
        let full = e.frame(finish)?;
        assert_eq!(count(&full, id), pen.count - w.tip);
        assert_eq!(count(&e.frame(end)?, id), 0);
        let at = sample(&full, id, 0).position;
        match i {
            0 => same(sample(&full, id, 1).position, root),
            1..=3 => same(at, root),
            4 => {
                same(at, root);
                same(sample(&full, id, 1).position, center);
            }
            5..=9 => {
                assert!(pen.closed);
                same(at, center);
                assert_eq!(
                    full.iter()
                        .filter(|p| p.emitter == id && p.position == at)
                        .count(),
                    1
                );
            }
            _ => {
                assert_eq!(id, "stamen");
                let stamen = e.frame(209)?;
                assert!(
                    stamen
                        .iter()
                        .any(|s| s.emitter == id && s.dust.color[0] > 0.95)
                );
            }
        }
    }
    assert!(e.frame(318)?.is_empty());
    Ok(())
}

#[test]
fn single_leaf_sways_around_the_same_root_and_fades_in_place() -> Result<()> {
    let (doc, e) = load("ye70", 20)?;
    let pen: Stroke = serde_json::from_value(doc["emitters"][0]["source"]["settings"].clone())?;
    assert_eq!(pen.wind.period, 96);
    assert!(e.frame(4)?.is_empty());
    assert_eq!(e.frame(6)?.len(), 2);
    let complete = e.frame(90)?;
    assert_eq!(complete.len(), 17);
    assert_eq!(complete, e.frame(186)?);
    let opposite = e.frame(138)?;
    assert_eq!(complete[0], opposite[0]);
    assert_ne!(complete[1].position, opposite[1].position);
    let axis = pen.centerline_at(90, 101);
    for (index, knot) in [0, 40, 81, 100].into_iter().enumerate() {
        let item = sample(&complete, "single_leaf", index as u32);
        assert_ne!(item.index & PROTECTED_INDEX, 0);
        same(item.position, axis[knot]);
    }
    let fade = e.frame(294)?;
    close(complete[0].dust.scale * 0.5, fade[0].dust.scale);
    assert!(e.frame(314)?.is_empty());
    Ok(())
}

#[test]
fn studies_add_pressure_then_reveal_the_same_stroke_with_a_lit_tip() -> Result<()> {
    let (basic, line) = load("line70", 24)?;
    let (pressure, press) = load("press70", 24)?;
    let (animated, light) = load("light70", 24)?;
    let path = |doc: &Value| doc["emitters"][0]["source"]["settings"]["points"].clone();
    assert_eq!(path(&basic), path(&pressure));
    assert_eq!(path(&basic), path(&animated));
    let flat = line.frame(4)?;
    assert_eq!(flat.len(), 24);
    assert!(flat.iter().all(|p| p.dust == flat[0].dust));
    let bold = press.frame(4)?;
    assert_eq!(bold.len(), 24);
    // Pinned pressure keys, from fine entry through two accents to a fine exit.
    for (i, pressure) in [0.35, 1.36, 0.61, 1.45, 0.21].into_iter().enumerate() {
        let p = sample(&bold, "practice", i as u32);
        close(p.dust.scale, pressure * 0.72);
        assert_ne!(p.index & PROTECTED_INDEX, 0);
    }
    same(bold[0].dust.color, [0.14, 0.86, 0.68]);
    same(bold[4].dust.color, [1., 0.64, 0.12]);
    assert!(light.frame(2)?.is_empty());
    let mut last = 0;
    let mut x = f64::NEG_INFINITY;
    for t in (4..138).step_by(2) {
        let points = light.brush_points(t)?;
        assert!(points.len() >= last);
        let tip = points.iter().find(|p| p.id == 16383).unwrap();
        assert!(tip.position[0] > x);
        same(tip.color, [1., 0.96, 0.78]);
        x = tip.position[0];
        last = points.len();
    }
    let full = light.frame(138)?;
    assert_eq!(full, &bold[..22]);
    assert_eq!(full, light.frame(194)?);
    let fade = light.frame(214)?;
    for (a, b) in full.iter().zip(fade) {
        same(a.position, b.position);
        close(a.dust.scale * 0.5, b.dust.scale);
    }
    assert!(light.frame(234)?.is_empty());
    assert!(light.counts.total < press.counts.total);
    Ok(())
}

#[test]
fn writing_over_a_simulation_never_retimes_its_motion_or_contacts() -> Result<()> {
    // The studies and the lantern scene share the same 240-tick timeline.
    // Overlay only the visual emitter and compare against the unmodified scene.
    let input = include_bytes!("../examples/flow_a.mcfx.json");
    let base = Effect::parse(input)?;
    let original = base.simulation_report().context("lantern simulation")?;
    assert!(!original.tracks.is_empty() && original.collisions > 0);
    let state = serde_json::to_vec(&original.tracks)?;
    for name in ["line70", "press70", "light70"] {
        let mut doc: Value = serde_json::from_slice(input)?;
        let study: Value =
            serde_json::from_slice(&fs::read(format!("examples/{name}.mcfx.json"))?)?;
        doc["emitters"]
            .as_array_mut()
            .unwrap()
            .push(study["emitters"][0].clone());
        let e = Effect::parse(&serde_json::to_vec(&doc)?)?;
        // The shared 90-command cap can drop accents and reclassify visual
        // instances. All simulation samples and contact events must survive.
        let report = e.simulation_report().context("missing simulation")?;
        assert_eq!(original.collisions, report.collisions);
        assert_eq!(original.tests, report.tests);
        assert!(
            state == serde_json::to_vec(&report.tracks)?,
            "{name} changed physical tracks"
        );
        assert!(e.counts.peak <= 90);
        let brush = Effect::parse(&serde_json::to_vec(&study)?)?;
        for t in [4, 74, 138, 214] {
            let mut row = e.frame(t)?;
            row.retain(|p| p.emitter == "practice");
            assert_eq!(
                row,
                brush.frame(t)?,
                "{name} changed the visible stroke at {t}"
            );
        }
    }
    Ok(())
}
