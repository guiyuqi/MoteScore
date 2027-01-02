//! Check the editable documents saved through Studio, including the appearance
//! and timing of each emitted point after component expansion.
use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::Value;
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}

#[test]
fn preserve_all_eight_emission_and_lifetime_budgets() -> Result<()> {
    for id in [
        "puff88", "tuft88", "ink88", "lamp88", "bend88", "hl88_a", "hl88_b", "hl88_c",
    ] {
        let d = source(id)?;
        let fx = match id {
            "ink88" | "lamp88" | "bend88" => check(&d, 240, 12, 948, 54)?,
            "tuft88" => check(&d, 320, 12, 2022, 114)?,
            _ => check(&d, 320, 45, 9138, 488)?,
        };
        let p = &fx.ride_plan;
        assert!(p.missing.is_empty(), "{id}");
        assert!(
            p.instances
                .iter()
                .all(|h| h.active && !h.clipped && h.assigned == h.limit && h.limit != 0),
            "{id}"
        );
        let mut hits = p
            .instances
            .iter()
            .map(|h| h.contact.tick)
            .collect::<Vec<_>>();
        hits.sort_unstable();
        if id.starts_with("hl88_") {
            let east = if id == "hl88_c" { 231 } else { 225 };
            assert_eq!(
                hits,
                [123, 123, 123, 183, 183, 183, east, east, east],
                "{id}"
            );
        } else {
            assert!(hits.is_empty());
        }
        eprintln!(
            "{id} {:?} · {:?}",
            fx.cadence_report().unwrap().after,
            fx.lifetime_range().unwrap()
        );
    }
    Ok(())
}

// Compare against the same spatial copies in still air, at the same tick.
// Sampling a moving stroke at two different ticks would include its own
// temporal dithering and produce a false positive.
fn moved(d: &Value, checks: &[(u32, usize)]) -> Result<()> {
    let wind = parse(d)?;
    let mut calm = d.clone();
    calm.as_object_mut().unwrap().remove("modulators");
    let still = parse(&calm)?;
    for &(t, expected) in checks {
        let a = wind.frame(t)?;
        let b = still.frame(t)?;
        assert!(!a.is_empty());
        assert_eq!(a.len(), b.len());
        let mut layers = std::collections::BTreeSet::new();
        for (p, q) in a.iter().zip(&b) {
            assert_eq!(p.emitter, q.emitter);
            if p.position != q.position {
                layers.insert(p.emitter);
            }
        }
        assert_eq!(layers.len(), expected, "{} t{t} {layers:?}", d["id"]);
    }
    Ok(())
}

#[test]
fn gust_releases_two_parachutes_per_head_in_spatial_order() -> Result<()> {
    let d = source("puff88")?;
    assert_eq!(d["emitters"].as_array().unwrap().len(), 4);
    assert_eq!(d["components"][0]["instances"].as_array().unwrap().len(), 2);
    moved(
        &d,
        &[
            (93, 0),
            (105, 1),
            (117, 2),
            (135, 3),
            (147, 4),
            (165, 5),
            (177, 6),
        ],
    )?;
    moved(&source("tuft88")?, &[(93, 0), (105, 1), (117, 2), (177, 2)])?;
    Ok(())
}

#[test]
fn exercises_isolate_color_placement_and_gust() -> Result<()> {
    let mut d = source("ink88")?;
    let colored = parse(&d)?;
    for i in d["components"][0]["instances"].as_array_mut().unwrap() {
        i.as_object_mut().unwrap().remove("tint");
    }
    let white = parse(&d)?;
    let a = colored.frame(135)?;
    let b = white.frame(135)?;
    assert_eq!(a.len(), 12);
    assert_eq!(a.len(), b.len());
    assert!(a.iter().zip(&b).all(|(p, q)| p.position == q.position));
    assert_eq!(
        a.iter()
            .zip(&b)
            .filter(|(p, q)| p.dust.color != q.dust.color)
            .count(),
        8
    );
    let lamp = source("lamp88")?;
    for (i, offset) in [[2., -0.93, 0.60], [4., 0., 1.20]].iter().enumerate() {
        let p: [f64; 3] =
            serde_json::from_value(lamp["components"][0]["instances"][i]["offset"].clone())?;
        assert!(p.iter().zip(offset).all(|(a, b)| (a - b).abs() < 1e-8));
    }
    moved(&source("bend88")?, &[(51, 0), (81, 1), (111, 2), (144, 3)])?;
    Ok(())
}

#[test]
fn hall_links_preserve_every_site_and_only_the_east_bell_moves() -> Result<()> {
    let old = source("hall87")?;
    let mut a = source("hl88_a")?;
    for key in ["id", "label"] {
        a[key] = old[key].clone();
    }
    assert_eq!(a, old);
    let plain = parse(&a)?;
    let mut b = source("hl88_b")?;
    let mut c = source("hl88_c")?;
    let linked = parse(&b)?;
    let shifted = parse(&c)?;
    // In production the joint allocator can trade a point of the eave for
    // a point of the east bell. Remove only its policy in a second pass to
    // distinguish this from an unintended layout change.
    let fixed = |doc: &mut Value| -> Result<Effect> {
        for row in doc["emitters"].as_array_mut().unwrap() {
            row.as_object_mut().unwrap().remove("cadence");
        }
        parse(doc)
    };
    let fixed_linked = fixed(&mut b)?;
    let fixed_shifted = fixed(&mut c)?;
    let untouched = |p: &&mcfx::effect::Site<'_>| !p.emitter.starts_with("east_");
    for t in 0..320 {
        let sites = plain.frame(t)?;
        let mut same = linked.frame(t)?;
        let left = fixed_linked.frame(t)?;
        let right = fixed_shifted.frame(t)?;
        assert!(
            left.iter()
                .filter(untouched)
                .eq(right.iter().filter(untouched)),
            "t{t} · 固定采样"
        );
        let moved = shifted.frame(t)?;
        let stable = |p: &&mcfx::effect::Site<'_>| {
            untouched(p) && !matches!(p.emitter, "eave" | "leaves" | "west_bell" | "middle_bell")
        };
        assert!(
            sites.iter().filter(stable).eq(moved.iter().filter(stable)),
            "t{t} · 未参与采样的图层"
        );
        for p in &sites {
            // Match a multiset, including duplicate points. Component layer
            // order and the spelling of generated IDs do not affect the pack.
            let i = same
                .iter()
                .position(|q| q.position == p.position && q.dust == p.dust)
                .unwrap_or_else(|| panic!("t{t} · 同源 {p:?}"));
            same.swap_remove(i);
        }
        assert!(same.is_empty());
    }
    let east = |fx: &Effect| {
        fx.ride_plan
            .instances
            .iter()
            .max_by_key(|h| h.contact.tick)
            .unwrap()
            .contact
            .position
    };
    for (i, (p, q)) in east(&plain).into_iter().zip(east(&shifted)).enumerate() {
        let delta = if i == 0 { 0.36 } else { 0. };
        assert!((q - p - delta).abs() < 1e-8);
    }
    Ok(())
}
