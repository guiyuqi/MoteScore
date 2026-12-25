use anyhow::Result;
use mcfx::effect::{
    Effect,
    ink::{Flow, Layer, Travel},
    morph::patch,
    weave::Route,
};
use serde_json::{Value, json};
const FAN: &[u8] = include_bytes!("../examples/fan.mcfx.json");
const SILK: &[u8] = include_bytes!("../examples/silk.mcfx.json");
const HALO: &[u8] = include_bytes!("../examples/halo.mcfx.json");
const GLOW: &[u8] = include_bytes!("../examples/glow.mcfx.json");
const GLINT: &[u8] = include_bytes!("../examples/glint.mcfx.json");

fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn route<'a>(e: &'a Effect, id: &str, path: &str) -> &'a Layer {
    e.surface(id)
        .unwrap()
        .settings
        .paint
        .iter()
        .find(|l| l.span.as_ref().is_some_and(|s| s.route == path))
        .unwrap()
}
#[test]
fn chain_closes_on_every_key_even_when_flipped_and_bent() -> Result<()> {
    let mut d: Value = serde_json::from_slice(FAN)?;
    d.as_object_mut().unwrap().remove("routes");
    for i in 1..8 {
        d["emitters"][i]["seam"]["smooth"] = json!(true);
        d["emitters"][i]["seam"]["flip"] = json!(i % 2 == 1);
    }
    let e = parse(&d)?;
    for t in 0..184 {
        for i in 1..8 {
            let a = e.surface(&format!("surface_{i}")).unwrap().controls(t);
            let b = e
                .surface(&format!("surface_{}", i + 1))
                .unwrap()
                .controls(t);
            for v in [0., 0.25, 0.8, 1.] {
                let p = patch(&a, [1., if i % 2 == 1 { 1. - v } else { v }]);
                let q = patch(&b, [0., v]);
                assert!(p.iter().zip(q).all(|(x, y)| (x - y).abs() < 1e-9));
            }
        }
    }
    d["emitters"][0]["seam"] = json!({"master":"surface_8","from":"right","to":"left"});
    assert!(parse(&d).is_err());
    Ok(())
}
#[test]
fn allocate_more_to_long_bends_within_caps() -> Result<()> {
    let doc: Value = serde_json::from_slice(FAN)?;
    let mut r: Route = serde_json::from_value(doc["routes"][0].clone())?;
    r.style.samples = 16;
    assert_eq!(r.allocation(&[2., 1.], &[5, 18])?, [5, 11]);
    assert!(r.allocation(&[1., 2.], &[2, 18]).is_err());
    assert!(r.allocation(&[1., 2.], &[8, 7]).is_err());
    assert!(r.allocation(&[1., f64::NAN], &[20, 20]).is_err());
    for (src, peak, total) in [(FAN, 448, 56736), (SILK, 240, 30320)] {
        let e = Effect::parse(src)?;
        assert_eq!((e.counts.peak, e.counts.total), (peak, total));
        let doc: Value = serde_json::from_slice(src)?;
        for r in serde_json::from_value::<Vec<Route>>(doc["routes"].clone())? {
            let mut n = 0;
            let mut end = 0.;
            for (i, p) in r.parts.iter().enumerate() {
                let l = route(&e, &p.surface, &r.id);
                n += l.samples;
                let s = l.span.as_ref().unwrap();
                assert_eq!(s.start, end);
                assert_eq!(s.omit_end, i + 1 < r.parts.len());
                end = s.end;
            }
            assert_eq!(end, 1.);
            assert_eq!(n, r.style.samples);
        }
        for t in 0..184 {
            assert_eq!(
                e.frame(t)?.len() as u64,
                e.load_profile().unwrap()[t as usize].commands
            );
        }
        let scan = e.continuity("", 0, Some("path_1"), 0.015, 4)?;
        assert!(scan.gaps.is_empty(), "{:?}", scan.gaps);
        let s = e.surface("surface_1").unwrap();
        let samples = |t| {
            (0..s.settings.count)
                .filter(|&i| s.uv(i) != s.uv_at(t, i))
                .collect::<Vec<_>>()
        };
        assert_eq!(samples(58).len(), 1);
        assert!(samples(67).is_empty());
        let frame = e.frame(59)?;
        let _ = e.frame(82)?;
        assert_eq!(frame, e.frame(59)?);
    }
    Ok(())
}
#[test]
fn branch_offset_uses_both_clocks_and_cannot_cycle() -> Result<()> {
    let mut d: Value = serde_json::from_slice(FAN)?;
    let compiled = |d: &Value| -> Result<Flow> {
        Ok(route(&parse(d)?, "surface_4", "path_3")
            .flow
            .clone()
            .unwrap())
    };
    assert_eq!(compiled(&d)?.time(69), 58.);
    d["routes"][0]["style"]["flow"]["clock"] = json!([2, 1]);
    d["routes"][2]["style"]["flow"]["clock"] = json!([0.5, 13]);
    d["routes"][2]["branch"]["delay"] = json!(2);
    assert_eq!(compiled(&d)?.time(36), 58.);
    d["routes"][2]["branch"]["mode"] = json!("gather");
    let f = compiled(&d)?;
    assert!(f.reverse);
    assert_eq!(f.time(36), 146.);
    d["routes"][2]["branch"]["mode"] = json!("relay");
    assert_eq!(compiled(&d)?.time(75), 58.25);
    d["routes"][0]["branch"] = json!({"parent":"path_3","at":0.4,"delay":0,"mode":"fork"});
    assert!(parse(&d).is_err());
    Ok(())
}

#[test]
fn reject_disconnected_paths_masks_and_unbudgeted_segments() -> Result<()> {
    let d: Value = serde_json::from_slice(FAN)?;
    for (pointer, bad) in [
        ("/routes/0/parts/1/path/0", json!([0.5, 0.3])),
        ("/routes/0/parts/1/surface", json!("surface_5")),
        ("/routes/0/parts/1/path", json!([])),
        ("/routes/0/parts/0/path", json!([[0.2, 0.3], [0.2, 0.3]])),
        ("/routes/0/style/samples", json!(23)),
        ("/routes/0/style/flow/bands", json!(0)),
        ("/routes/0/style/flow/motion", json!("fade")),
        ("/routes/1/id", json!("path_1")),
        ("/routes/2/branch/parent", json!("dangling")),
        ("/emitters/1/seam/flip", json!(true)),
    ] {
        let mut v = d.clone();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        if let Some(value) = v.pointer_mut(pointer) {
            *value = bad;
        } else {
            v.pointer_mut(parent).unwrap()[key] = bad;
        }
        assert!(parse(&v).is_err(), "{pointer}");
    }
    let mut v = d;
    let mut mask =
        json!({"path":[[0.5,0.5]],"radius":1.0,"strength":1.0,"hardness":1.0,"restore":false});
    for part in v["routes"][0]["parts"].as_array_mut().unwrap() {
        part["masks"] = json!([mask]);
    }
    let scan = parse(&v)?.continuity("", 0, Some("path_1"), 0.015, 10)?;
    assert_eq!(scan.peak, 0);
    assert_eq!(scan.gaps, scan.cloud_gaps);
    mask["restore"] = json!(true);
    for part in v["routes"][0]["parts"].as_array_mut().unwrap() {
        part["masks"].as_array_mut().unwrap().push(mask.clone());
    }
    assert!(
        parse(&v)?
            .continuity("", 0, Some("path_1"), 0.015, 10)?
            .gaps
            .is_empty()
    );
    Ok(())
}

#[test]
fn ring_carries_highlight_across_wrap_and_only_changes_color() -> Result<()> {
    let halo = Effect::parse(HALO)?;
    let glow = Effect::parse(GLOW)?;
    let glint = Effect::parse(GLINT)?;
    let mut a: Value = serde_json::from_slice(GLOW)?;
    let b: Value = serde_json::from_slice(HALO)?;
    for key in ["id", "label"] {
        a[key] = b[key].clone();
    }
    a["emitters"][0]["source"]["settings"]["paint"][3]["flow"]["travel"] = json!("loop");
    assert_eq!(a, b);
    assert_eq!((halo.counts.peak, halo.counts.total), (449, 60783));
    for (id, effect) in [("glow", &glow), ("glint", &glint), ("halo", &halo)] {
        let check = effect.continuity("surface_1", 3, None, 0.015, 5)?;
        if id == "halo" {
            assert!(check.gaps.is_empty());
            assert_eq!(check.minimum, 4);
            assert_eq!(&check.counts[79..=81], &[Some(6), Some(7), Some(6)]);
        } else {
            assert_eq!(check.gaps, [58, 79, 80, 101, 102, 123, 124, 145, 146]);
            assert!(!check.cloud_gaps.contains(&80));
        }
    }
    assert!(halo.continuity("surface_1", 3, None, f64::NAN, 0).is_err());
    let mut f = halo.surface("surface_1").unwrap().settings.paint[3]
        .flow
        .clone()
        .unwrap();
    assert_eq!(f.travel, Travel::Loop);
    f.bands = 3;
    assert_eq!(f.intensity(80, 0.), f.intensity(80, 1.));
    assert!(f.intensity(80, 1. / 3.) > 0.9);
    for t in 0..184 {
        let a = halo.frame(t)?;
        let b = glow.frame(t)?;
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            assert_eq!(
                (x.position, x.emitter, x.index),
                (y.position, y.emitter, y.index)
            );
            if !matches!(x.emitter, "surface_1" | "link_1") || x.index < 112 {
                assert_eq!(x, &y);
            }
        }
    }
    Ok(())
}

#[test]
fn painted_subdivision_retains_original_mask_coordinates_and_rejoins_each_crossing() -> Result<()> {
    use mcfx::effect::{ink::Kind, morph::Settings, weave::subdivide};
    let base: Value = serde_json::from_slice(GLOW)?;
    let mut s: Settings =
        serde_json::from_value(base["emitters"][0]["source"]["settings"].clone())?;
    s.paint.truncate(3);
    s.paint[2].path = vec![[0.1, 0.2], [0.72, 0.65], [0.2, 0.75], [0.9, 0.92]];
    s.paint[2].masks = s.paint[0].masks.clone();
    assert_eq!(s.paint[2].kind, Kind::Line);
    for vertical in [true, false] {
        let mut routes = vec![];
        let halves = subdivide(s.clone(), vertical, ["left", "right"], &mut routes)?;
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].parts.len(), if vertical { 4 } else { 2 });
        assert_eq!(halves[0].count + halves[1].count, s.count);
        let mut left = base["emitters"][0].clone();
        left.as_object_mut().unwrap().remove("copies");
        let mut right = left.clone();
        left["id"] = json!("left");
        right["id"] = json!("right");
        let (a, b) = if vertical {
            ("right", "left")
        } else {
            ("tip", "base")
        };
        right["seam"] = json!({"from":a,"to":b,"master":"left","smooth":true});
        left["source"]["settings"] = json!(halves[0]);
        right["source"]["settings"] = json!(halves[1]);
        let mut d = base.clone();
        d["emitters"] = json!([left, right]);
        d["routes"] = json!(routes);
        let e = parse(&d)?;
        let mut count = 0;
        for (j, id) in ["left", "right"].into_iter().enumerate() {
            let side = e.surface(id).unwrap();
            for l in &side.settings.paint {
                let domain = l.domain.unwrap();
                let q = [0.38, 0.16];
                let original = domain.map(q);
                let axis = usize::from(!vertical);
                assert_eq!(original[axis], (q[axis] + j as f64) * 0.5);
                if l.kind == Kind::Line {
                    assert_eq!(l.mask_at(q), s.paint[2].mask_at(original));
                    count += l.samples;
                }
            }
        }
        assert_eq!(count, s.paint[2].samples);
        assert!(e.continuity("", 0, Some("path_1"), 0.015, 5)?.peak > 0);
    }
    Ok(())
}

#[test]
fn coverage_uses_exact_retained_indices_after_budget_and_distance_culling() -> Result<()> {
    use mcfx::quality::{Band, Mode, Policy};
    let mut halo = Effect::parse(HALO)?;
    let mut off: Value = serde_json::from_slice(HALO)?;
    let layer = &mut off["emitters"][0]["source"]["settings"]["paint"][3];
    for key in layer["flow"]["keys"].as_array_mut().unwrap() {
        key["strength"] = json!(0.);
    }
    let mut dark = parse(&off)?;
    let policy = Policy {
        mode: Mode::Enforce,
        commands: 70,
        ..Policy::default()
    };
    for band in [Band::Near, Band::Far, Band::Culled] {
        halo.set_output(&policy, band)?;
        dark.set_output(&policy, band)?;
        let scan = halo.continuity("surface_1", 3, None, 0.015, 5)?;
        for t in 58..=146u32 {
            let actual = halo
                .frame(t)?
                .into_iter()
                .zip(dark.frame(t)?)
                .filter(|(a, b)| {
                    a.emitter == "surface_1"
                        && a.dust
                            .color
                            .iter()
                            .zip(b.dust.color)
                            .any(|(x, y)| (x - y).abs() > 0.015)
                })
                .count();
            assert_eq!(scan.counts[t as usize], Some(actual), "{band:?} {t}");
        }
        if band == Band::Culled {
            assert_eq!(scan.peak, 0);
        }
    }
    Ok(())
}
