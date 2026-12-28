//! End-to-end checks on the 0.71 documents as saved by Studio.
//! World-space displacement is measurable here. Screen coverage needs
//! the matching camera/Observer comparison, including client-side decay.
use anyhow::Result;
use mcfx::effect::{Effect, PROTECTED_INDEX, stroke::Stroke};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

fn load(id: &str, cap: usize) -> Result<(Value, Effect)> {
    let bytes = std::fs::read(format!("examples/{id}.mcfx.json"))?;
    let mut d: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(d.as_object_mut().unwrap().remove("id").unwrap(), id);
    d.as_object_mut().unwrap().remove("label");
    let e = Effect::parse(&bytes)?;
    let mut total = 0;
    let mut peak = 0;
    for t in 0..d["timeline"]["duration_ticks"].as_u64().unwrap() as u32 {
        let frame = e.frame(t)?;
        let raw = e.unfocused_frame(t)?;
        assert_eq!(
            frame.len() as u64,
            e.load_profile().unwrap()[t as usize].commands
        );
        for (i, p) in frame.iter().enumerate() {
            let r = &raw[e.original_index(t, i)];
            assert_eq!(
                (r.emitter, r.index, r.position),
                (p.emitter, p.index, p.position)
            );
            assert!(p.position.iter().all(|v| v.is_finite()));
            assert!(p.dust.color.iter().all(|x| (0.0..=1.).contains(x)));
            assert!((0.01..=4.).contains(&p.dust.scale));
        }
        total += frame.len();
        peak = peak.max(frame.len());
    }
    println!("{id}: peak {peak}, total {total}");
    assert_eq!((peak, total), (e.counts.peak, e.counts.total));
    assert!(total > 0 && peak <= cap);
    Ok((d, e))
}

fn remove_temporal(d: &mut Value, expected: &str) -> usize {
    let mut count = 0;
    for layer in d["emitters"].as_array_mut().unwrap() {
        if layer["source"]["kind"] != "ink_stroke" {
            continue;
        }
        let opt = layer["source"]["settings"]
            .as_object_mut()
            .unwrap()
            .remove("temporal")
            .unwrap();
        assert_eq!(opt["mode"], expected);
        count += 1;
    }
    count
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn compare(a: &Effect, b: &Effect, t: u32) -> Result<usize> {
    let fixed = a.frame(t)?;
    let temporal = b.frame(t)?;
    assert_eq!(fixed.len(), temporal.len(), "tick {t}");
    let mut moved = 0;
    for (p, q) in fixed.iter().zip(&temporal) {
        assert_eq!((p.emitter, p.index, p.dust), (q.emitter, q.index, q.dust));
        if p.index & PROTECTED_INDEX != 0 || matches!(p.emitter, "silk" | "pool") {
            assert_eq!(p.position, q.position)
        }
        if p.position != q.position {
            moved += 1
        }
    }
    Ok(moved)
}

#[test]
fn orchid_uses_identical_geometry_clocks_and_commands() -> Result<()> {
    let (legacy, old) = load("lan70", 57)?;
    let (a_doc, a) = load("lan_a", 57)?;
    assert_eq!(legacy, a_doc);
    for t in 0..320 {
        assert_eq!(old.frame(t)?, a.frame(t)?)
    }
    for (id, mode) in [("lan_b", "interleave"), ("lan_c", "smart")] {
        let (mut d, e) = load(id, 57)?;
        assert_eq!(remove_temporal(&mut d, mode), 11);
        assert_eq!(d, a_doc);
        assert_eq!((e.counts.peak, e.counts.total), (57, 10924));
        assert_eq!(e.lifetimes(), a.lifetimes());
        let mut moved = 0;
        for t in 0..320 {
            moved += compare(&a, &e, t)?;
        }
        assert!(moved > 1000);
    }
    Ok(())
}

#[test]
fn turning_tail_suppresses_displacement_while_the_eyes_stay_put() -> Result<()> {
    let (original, a) = load("dian_c", 42)?;
    let (mut db, b) = load("rush_b", 42)?;
    let (mut dc, c) = load("rush_c", 42)?;
    assert_eq!(remove_temporal(&mut db, "interleave"), 5);
    assert_eq!(remove_temporal(&mut dc, "smart"), 5);
    assert!(db == original && dc == original);
    assert_eq!(original["vision"]["budget"], 260);
    for e in [&a, &b, &c] {
        assert_eq!((e.counts.peak, e.counts.total), (42, 4546));
        assert_eq!(e.lifetimes(), a.lifetimes());
    }
    let mut prev = HashMap::new();
    let (mut fast, mut ib, mut ic) = (0, 0., 0.);
    let mut shifted = 0;
    for t in 0..300 {
        compare(&a, &b, t)?;
        shifted += compare(&a, &c, t)?;
        let reference = a.frame(t)?;
        let interleaved = b.frame(t)?;
        let smart = c.frame(t)?;
        if (91..=251).contains(&t) && t % 2 == 1 {
            for id in [0, 4] {
                let eye = smart
                    .iter()
                    .find(|p| p.emitter == "silk" && p.index & !PROTECTED_INDEX == id)
                    .unwrap();
                assert!(dist(eye.dust.color, [1., 0.072, 0.037]) < 1e-8);
            }
        }
        for ((anchor, p), q) in reference.iter().zip(&interleaved).zip(&smart) {
            if anchor.index & PROTECTED_INDEX != 0
                || !matches!(anchor.emitter, "tail_high" | "tail_low")
            {
                continue;
            }
            if let Some((tick, old)) =
                prev.insert((anchor.emitter, anchor.index), (t, anchor.position))
                && dist(anchor.position, old) / f64::from(t - tick) > 0.06
            {
                fast += 1;
                ib += dist(anchor.position, p.position);
                ic += dist(anchor.position, q.position);
            }
        }
    }
    println!("{fast} fast tail samples, displacement sum {ib:.5} vs {ic:.5}");
    assert!(shifted > 50 && fast > 20 && ib > 0. && ic < ib * 0.6);
    Ok(())
}

#[test]
fn one_thread_and_cloud_share_the_primary_path_with_different_wind() -> Result<()> {
    let (sky, a) = load("xing71", 60)?;
    let (single, b) = load("lv71", 20)?;
    assert_eq!(sky["emitters"].as_array().unwrap().len(), 6);
    assert_eq!(single["emitters"].as_array().unwrap().len(), 1);
    let mut primary = sky["emitters"][0].clone();
    for key in ["count", "wind"] {
        let variant = single["emitters"][0]["source"]["settings"][key].clone();
        assert_ne!(primary["source"]["settings"][key], variant);
        primary["source"]["settings"][key] = variant;
    }
    assert_eq!(primary, single["emitters"][0]);
    for (d, e) in [(&sky, &a), (&single, &b)] {
        for layer in d["emitters"].as_array().unwrap() {
            let id = layer["id"].as_str().unwrap();
            let stroke: Stroke = serde_json::from_value(layer["source"]["settings"].clone())?;
            let w = &stroke.write;
            let count =
                |t| -> Result<usize> { Ok(e.frame(t)?.iter().filter(|p| p.emitter == id).count()) };
            assert_eq!(count(w.start - 1)?, 0);
            assert_eq!(count(w.start)?, 1 + w.tip);
            assert_eq!(
                count(w.start + w.duration.next_multiple_of(2))?,
                stroke.count - w.tip
            );
            assert_eq!(count(w.start + w.duration + w.hold + w.fade)?, 0);
        }
    }
    for (d, e) in [(&sky, &a), (&single, &b)] {
        let stroke: Stroke =
            serde_json::from_value(d["emitters"][0]["source"]["settings"].clone())?;
        for t in (108..314).step_by(2) {
            let line = stroke.centerline_at(t, 101);
            let frame = e.frame(t)?;
            for (i, k) in [0, 36, 73, 91, 100].into_iter().enumerate() {
                let p = frame
                    .iter()
                    .find(|q| q.emitter == "silk_sky" && q.index == PROTECTED_INDEX | i as u32)
                    .unwrap();
                assert!(dist(p.position, line[k]) < 1e-8);
            }
        }
    }
    Ok(())
}

#[test]
fn exercises_interleave_leave_two_gaps_and_follow_the_wind() -> Result<()> {
    let (basic, join) = load("join71", 24)?;
    let (gapdoc, gap) = load("gap71", 24)?;
    let (edge_doc, edge) = load("edge71", 24)?;
    let pen = |d: &Value| -> Stroke {
        serde_json::from_value(d["emitters"][0]["source"]["settings"].clone()).unwrap()
    };
    let (j, g, s) = (pen(&basic), pen(&gapdoc), pen(&edge_doc));
    assert_eq!(j.points, g.points);
    assert_eq!(j.points, s.points);
    let mut unique = BTreeSet::new();
    for t in [4, 6, 8, 10] {
        for p in join.frame(t)? {
            unique.insert(p.position.map(|x| (x * 10000.).round() as i32));
        }
    }
    assert!(unique.len() >= 80);
    assert_eq!(join.frame(4)?, join.frame(12)?);
    assert_eq!(g.temporal.gaps, vec![[0.3, 0.42], [0.69, 0.77]]);
    assert!(gap.counts.total < join.counts.total);
    assert_ne!(gap.frame(4)?, gap.frame(6)?);
    // Project actual positions onto the monotonic-X centerline. Checking
    // material IDs alone would miss a displaced sample crossing a blank.
    let reference = g.centerline(4097);
    for t in (4..240).step_by(2) {
        for p in gap.frame(t)? {
            let n = reference.partition_point(|q| q[0] < p.position[0]);
            let arc = n as f64 / 4096.;
            assert!(
                g.temporal
                    .gaps
                    .iter()
                    .all(|&[a, b]| arc <= a + 0.00025 || arc >= b)
            );
        }
    }
    assert_eq!(s.protect, vec![0.23, 0.49, 0.75]);
    for t in (4..138).step_by(2) {
        let points = edge.brush_points(t)?;
        let tip = points.iter().find(|p| p.id == 16383).unwrap();
        assert_eq!(tip.color, [1., 0.96, 0.78]);
    }
    for t in (138..234).step_by(2) {
        let points = edge.frame(t)?;
        let line = s.centerline_at(t, 101);
        for (slot, k) in [0, 23, 49, 75, 100].into_iter().enumerate() {
            assert_eq!(points[slot].index, slot as u32 | PROTECTED_INDEX);
            assert!(dist(points[slot].position, line[k]) < 1e-8);
        }
    }
    assert_ne!(edge.frame(138)?[3].position, edge.frame(150)?[3].position);
    Ok(())
}
