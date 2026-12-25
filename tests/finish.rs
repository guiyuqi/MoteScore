use anyhow::Result;
use serde_json::{Value, json};
#[path = "support/event_fixture.rs"]
mod fixture;
use fixture::*;

#[test]
fn all_three_treatments_preserve_motion_peak_and_protected_points() -> Result<()> {
    for (old, base, i, peak, original, saved) in [
        ("shoal", "jin", 0, 351, 31484, 154),
        ("koi", "bai", 0, 176, 15472, 64),
        ("nectar", "wake", 4, 410, 54356, 223),
    ] {
        let a = source(old);
        let mut b = source(&format!("{base}_p"));
        let c = source(base);
        let id = a["emitters"][i]["id"].as_str().unwrap();
        let (x, y, z) = (parse(&a)?, parse(&b)?, parse(&c)?);
        for key in ["id", "label"] {
            b[key] = c[key].clone();
        }
        b["emitters"][i]["emission"]["events"]["rules"][0]["pattern"]["look"]["smart"] =
            json!(true);
        assert!(b == c);
        assert_eq!(
            (x.counts.total, y.counts.total, z.counts.total),
            (original, original, original - saved)
        );
        assert_eq!(
            (x.counts.peak, y.counts.peak, z.counts.peak),
            (peak, peak, peak)
        );
        let groups = z.particle_events(id);
        assert_eq!(groups.iter().map(|b| b.saved).sum::<usize>(), saved);
        let mut total = 0;
        for t in 0..184 {
            let size = x.frame(t)?.len();
            let paid = z.frame(t)?.len();
            assert_eq!(y.frame(t)?.len(), size);
            assert!(paid <= size);
            total += paid;
            let now = z.child_samples(id, t);
            let full = y.child_samples(id, t);
            assert_eq!(size - paid, full.len() - now.len());
            assert_eq!(
                groups.iter().map(|b| b.total_at(t)).sum::<usize>(),
                now.len()
            );
            for p in full {
                let g = &groups[p.batch];
                if let Some(u) = g.instances.get(p.origin) {
                    let prev = x.particle_events(id)[p.batch].instances[p.origin].pose(t);
                    assert_eq!(prev.position, u.pose(t).position);
                    assert_eq!(prev.direction, u.pose(t).direction);
                    assert_eq!(prev.source_tick, u.pose(t).source_tick);
                    if !p.protected && t != u.start && u.active(t + 1) {
                        continue;
                    }
                }
                assert!(now.iter().any(|q| q.batch == p.batch
                    && q.origin == p.origin
                    && q.ray == p.ray
                    && q.position == p.position
                    && q.dust == p.dust));
            }
        }
        assert_eq!(total, z.counts.total);
        for g in groups {
            assert_eq!(
                g.borrowed + g.extra,
                (g.start..g.start + g.ticks)
                    .map(|t| g.total_at(t))
                    .sum::<usize>()
            );
        }
    }
    Ok(())
}
fn fixture_doc() -> Value {
    simple(
        json!([{"on":"birth","ticks":8,"pattern":{"source":source("minnow"),"to":7,
        "motion":{"attach":"world"},"look":{"smart":false,"grain":0.5}}}]),
    )
}
fn pat(d: &mut Value) -> &mut Value {
    &mut emitter(d)["events"]["rules"][0]["pattern"]
}
#[test]
fn paint_is_local_and_independent_of_shape() -> Result<()> {
    let mut d = fixture_doc();
    let a = parse(&d)?;
    pat(&mut d)["look"]["grain"] = json!(1.);
    let b = parse(&d)?;
    pat(&mut d)["scale"] = json!(2.);
    let c = parse(&d)?;
    let t = b.particle_events(ID)[0].start;
    let points = b.child_samples(ID, t);
    assert_eq!(points.len(), 10);
    let mut moved = false;
    for (i, p) in points.iter().enumerate() {
        let small = a.child_samples(ID, t)[i];
        let large = c.child_samples(ID, t)[i];
        assert_eq!(small.position, p.position);
        assert_eq!(small.dust.scale * 2., p.dust.scale);
        assert_eq!(large.dust.scale, p.dust.scale);
        moved |= large.position != p.position;
    }
    assert!(moved);
    let mut rule = emitter(&mut d)["events"]["rules"][0].clone();
    rule["pattern"]["look"]["grain"] = json!(0.25);
    emitter(&mut d)["events"]["rules"]
        .as_array_mut()
        .unwrap()
        .push(rule);
    let fx = parse(&d)?;
    let group = fx.child_samples(ID, t);
    assert_eq!(group[0].dust.scale, group[10].dust.scale * 4.);
    Ok(())
}
#[test]
fn invalid_inks_dangling_sources_and_unsafe_spacing_are_rejected() {
    for v in [
        json!({"grain":0}),
        json!({"max_gap":0}),
        json!({"travel":22}),
        json!({"layers":[{"source":"lost","role":"edge","weight":1}]}),
        json!({"layers":[{"source":"mark_0","role":"edge","weight":1},{"source":"mark_0","role":"main","weight":0}]}),
        json!({"inks":[{"role":"main","color":[0,0,2],"mix":1,"grain":1}]}),
    ] {
        let mut d = fixture_doc();
        pat(&mut d)["look"] = v;
        assert!(parse(&d).is_err());
    }
    let mut d = fixture_doc();
    pat(&mut d).as_object_mut().unwrap().remove("motion");
    pat(&mut d)["look"]["smart"] = json!(true);
    assert!(parse(&d).is_err());
    d = source("minnow");
    d["emitters"][0]["finish"] = json!({"tint":[3,1,1]});
    assert!(parse(&d).is_err());
}

#[test]
fn smart_sampling_preserves_moving_extremes_and_allocation_identity() -> Result<()> {
    let mut v = fixture_doc();
    pat(&mut v)["look"] = json!({"smart":true,"travel":12.,"max_gap":8});
    let z = parse(&v)?;
    let b = &z.particle_events(ID)[0];
    assert!(b.saved > 0);
    assert_eq!(b.extra + b.borrowed + b.saved, 80);
    pat(&mut v)["look"]["smart"] = json!(false);
    let y = parse(&v)?;
    for t in b.start..b.start + b.ticks {
        let raw = y.child_samples(ID, t);
        let points = z.child_samples(ID, t);
        for k in 0..3 {
            let extent = |samples: &[mcfx::effect::events::Sample]| {
                samples
                    .iter()
                    .map(|p| p.position[k])
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                        (lo.min(x), hi.max(x))
                    })
            };
            assert_eq!(extent(raw), extent(points));
        }
    }
    Ok(())
}
#[test]
fn layer_tint_and_grain_do_not_rewrite_child_or_site_positions() -> Result<()> {
    let mut doc = source("minnow");
    let original = parse(&doc)?;
    doc["emitters"][0]["finish"] = json!({"tint":[0.,1.,1.],"grain":0.5});
    let changed = parse(&doc)?;
    for t in 0..8 {
        for (p, q) in original.frame(t)?.iter().zip(changed.frame(t)?) {
            assert_eq!(p.position, q.position);
            if p.emitter == "mark_0" {
                assert_eq!(q.dust.color[0], 0.);
                assert_eq!(q.dust.scale * 2., p.dust.scale);
            } else {
                assert_eq!(q.dust, p.dust);
            }
        }
    }
    Ok(())
}
