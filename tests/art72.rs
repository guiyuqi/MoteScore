//! Exercise the same Studio exports that go through Observer. The model tracks
//! material travel, not pixels. Measured images have a separate three-run test.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::Value;

fn art(id: &str) -> Result<(Value, Effect)> {
    let bytes = std::fs::read(format!("examples/{id}.mcfx.json"))?;
    let mut doc: Value = serde_json::from_slice(&bytes)?;
    let obj = doc.as_object_mut().unwrap();
    assert_eq!(obj.remove("id").unwrap(), id);
    obj.remove("label");
    Ok((doc, Effect::parse(&bytes)?))
}
fn strip(doc: &mut Value) -> Vec<(String, Value)> {
    doc["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter_map(|e| {
            let opts = e.as_object_mut()?.remove("cadence")?;
            Some((e["id"].as_str()?.to_string(), opts))
        })
        .collect()
}

#[test]
fn every_emission_in_both_pieces_and_three_lessons_matches_the_admission_report() -> Result<()> {
    for (name, peak, total, alive, extra) in [
        ("yan72", 51, 11109, 467, 255),
        ("lue72", 15, 2581, 166, 79),
        ("dash72", 12, 881, 39, 144),
        ("flick72", 12, 1313, 67, 102),
        ("pace72", 5, 546, 28, 10),
    ] {
        let (mut doc, e) = art(name)?;
        let report = e.cadence_report().unwrap();
        assert!(report.warning.is_empty(), "{name}: {}", report.warning);
        assert_eq!(strip(&mut doc).len(), report.layers.len());
        doc["id"] = name.into();
        let reference = Effect::parse(&serde_json::to_vec(&doc)?)?;
        assert!(reference.cadence_report().is_none());
        assert_eq!(
            (reference.counts.total, reference.counts.peak),
            (report.before.total, report.before.peak)
        );
        assert_eq!(
            (report.after.total, report.after.peak, report.after.alive),
            (total, peak, alive)
        );
        assert!(
            peak <= report.before.peak
                && total == report.before.total
                && alive <= report.alive_limit
        );
        let mut count = 0;
        let mut high = 0;
        let mut filled = 0;
        let profile = e.load_profile().unwrap();
        for (t, load) in profile.iter().enumerate().rev() {
            let old = reference.frame(t as u32)?;
            let frame = e.frame(t as u32)?;
            count += frame.len();
            high = high.max(frame.len());
            assert_eq!(frame.len() as u64, load.commands);
            for l in &report.layers {
                let f = l.frames[t];
                let n = old.iter().filter(|p| p.emitter == l.id).count();
                let m = frame.iter().filter(|p| p.emitter == l.id).count();
                assert_eq!(
                    (n, m),
                    (f.before as usize, f.after as usize),
                    "{name} {} tick {t}",
                    l.id
                );
                if f.active {
                    filled += i64::from(m > 0) - i64::from(n > 0);
                }
            }
            assert!(
                frame
                    .iter()
                    .all(|p| p.position.iter().all(|x| x.is_finite()))
            );
        }
        assert_eq!((count, high, filled), (total, peak, extra), "{name}");
    }
    Ok(())
}

#[test]
fn compare_only_the_tails_during_the_fast_section_and_keep_the_eyes_and_clock() -> Result<()> {
    let (base, old) = art("rush_c")?;
    let (a, original) = art("swift_a")?;
    assert_eq!(base, a);
    assert!(original.cadence_report().is_none());
    for (name, mode, added, alive) in [
        ("swift_b", "uniform", 126, 244),
        ("swift_c", "smart", 26, 245),
    ] {
        let (mut d, e) = art(name)?;
        let settings = strip(&mut d);
        assert_eq!(d, base);
        assert_eq!(settings.len(), 2);
        for (layer, opt) in settings {
            assert!(matches!(layer.as_str(), "tail_high" | "tail_low"));
            assert_eq!(
                opt,
                serde_json::json!({"mode":mode,"start":133,"end":259,"window":32,"sensitivity":0.34,"contour":0.38})
            );
        }
        let r = e.cadence_report().unwrap();
        assert!(r.warning.is_empty() && r.alive_limit == 260);
        for b in [r.before, r.after] {
            assert_eq!((b.total, b.peak), (4546, 42));
        }
        assert_eq!((r.before.alive, r.after.alive), (244, alive));
        assert_eq!(
            r.layers
                .iter()
                .map(|l| l.empty_before - l.empty_after)
                .sum::<u32>(),
            added
        );
        for l in &r.layers {
            assert_eq!(l.peaks[0], 254);
            let f = l.frames[254];
            assert!(
                f.lag_before > 0.35
                    && f.lag_after == 0.
                    && f.before == 0
                    && f.after == if mode == "smart" { 3 } else { 2 }
            );
            for range in l.frames[133..259].chunks(32) {
                assert_eq!(
                    range.iter().map(|f| f.before).sum::<u32>(),
                    range.iter().map(|f| f.after).sum::<u32>()
                );
            }
        }
        let mut resized = 0;
        for t in 0..300 {
            let mut src = original.frame(t)?;
            assert_eq!(old.frame(t)?, src);
            let mut frame = e.frame(t)?;
            if (133..259).contains(&t) {
                for row in [&mut src, &mut frame] {
                    row.retain(|p| !matches!(p.emitter, "tail_high" | "tail_low"))
                }
            }
            // The first unmodified beat follows a shorter birth interval.
            // Vision::crisp recalculates only the grain size of tail interiors.
            if t == 259 {
                for (p, q) in src.iter().zip(&mut frame) {
                    if p.dust.scale != q.dust.scale {
                        assert!(matches!(p.emitter, "tail_high" | "tail_low"));
                        assert!(matches!(p.index, 3 | 4));
                        assert!((p.dust.scale..p.dust.scale * 1.16).contains(&q.dust.scale));
                        q.dust.scale = p.dust.scale;
                        resized += 1;
                    }
                }
            }
            assert_eq!(src, frame, "{name} {t}");
        }
        assert_eq!(resized, if mode == "smart" { 2 } else { 4 });
    }
    Ok(())
}
