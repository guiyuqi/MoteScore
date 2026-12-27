//! Pick, bake and inspect actual commands rather than editor-only overlays.
use anyhow::Result;
use mcfx::effect::{
    Effect, PROTECTED_INDEX,
    vision::{Brush, Locks, Span},
};
use serde_json::{Value, json};

fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn ring() -> Value {
    let mut d: Value = serde_json::from_str(include_str!("../examples/ring.mcfx.json")).unwrap();
    d["timeline"]["loop"] = false.into();
    let e = &mut d["emitters"][0];
    e["source"]["settings"]["count"] = json!({"const":8});
    e["source"]["settings"]["radius"] = json!({"const":1.});
    e["schedule"]["interval_ticks"] = 1.into();
    e["output"]["config"]["scale"] = json!({"const":1.});
    e["output"]["delta"]["const"] = json!([0., 0., 0.]);
    d
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn time_weights_zero_and_locks_apply_only_to_births() -> Result<()> {
    let mut d = ring();
    let a = parse(&d)?;
    let point = a.brush_points(0)?.remove(0);
    assert_eq!(a.brush_signature("ring"), Some(point.signature.as_str()));
    let mut paint = Brush::from_point(&point);
    paint.spans = vec![Span {
        first: 0,
        last: 2,
        weight: 1.,
    }];
    paint.weights.insert(1, 0.5);
    paint.weights.insert(2, 0.);
    paint.start = 1;
    paint.end = 9;
    paint.fade_in = 2;
    paint.fade_out = 2;
    paint.grain = 0.5;
    paint.offset = [0.4, 0., 0.];
    paint.color = Some([0., 0., 1.]);
    paint.locks = Locks {
        position: true,
        grain: true,
        color: true,
        emission: true,
        ..Default::default()
    };
    assert_eq!(
        (paint.weight(0), paint.weight(1), paint.weight(2)),
        (1., 0.5, 0.)
    );
    assert_eq!(
        (
            paint.opacity_at(1, 40),
            paint.opacity_at(2, 40),
            paint.opacity_at(6, 40),
            paint.opacity_at(8, 40)
        ),
        (0., 0.5, 1., 0.)
    );
    let mut second = paint.clone();
    second.offset = [-0.2, 0., 0.];
    second.color = Some([0., 1., 0.]);
    second.density = 0.;
    d["vision"] = json!({"brushes":[paint,second]});
    let e = parse(&d)?;
    let report = e.vision_report().unwrap();
    assert_eq!(
        (
            report.brushes[0].matched,
            report.brushes[0].emitted,
            report.brushes[0].missing
        ),
        (12, 12, 0)
    );
    for t in [0, 1, 8, 9, 35] {
        assert_eq!(a.frame(t)?, e.frame(t)?);
        assert!(
            e.vision_frame(t, false)
                .iter()
                .filter(|m| m.age == 0)
                .all(|m| m.brushes.is_empty() && !m.protected)
        );
    }
    for t in [2, 5, 7] {
        let raw = a.frame(t)?;
        let sites = e.frame(t)?;
        assert_eq!(raw.len(), sites.len());
        let marks = e.vision_frame(t, false);
        for (s, r) in sites.iter().zip(raw) {
            let m = marks
                .iter()
                .find(|m| m.age == 0 && m.index == s.index)
                .unwrap();
            assert_eq!(m.origin, s.position);
            assert_eq!(m.color, s.dust.color);
            close(m.scale, s.dust.scale);
            let amount = paint.opacity_at(t, 40) * paint.weight(s.index);
            assert_eq!(m.protected, amount > 0.);
            close(s.position[0], r.position[0] + 0.4 * amount);
            close(s.dust.scale, 1. - 0.5 * amount);
            close(s.dust.color[0], 1. - amount);
            if s.index == 2 {
                assert_eq!(s, &r);
                assert!(m.brushes.is_empty());
            }
        }
    }
    let after = e.vision_frame(9, false);
    let old = after.iter().find(|m| m.birth == 5 && m.id == 0).unwrap();
    assert_eq!(old.brushes, [0, 1]);
    assert!(Brush::from_mark(old).matches(&point));
    Ok(())
}

#[test]
fn density_and_continuity_have_different_costs_under_pressure() -> Result<()> {
    let mut d = ring();
    d["vision"] = json!({"history":16,"budget":1,"brushes":[
        {"emitter":"ring","density":0.,"spans":[{"first":0,"last":7}]},
        {"emitter":"ring","weights":{"0":1.},"locks":{"emission":true},"glow":0.5},
        {"emitter":"ring","weights":{"1":1.},"locks":{"continuity":true}}
    ]});
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    assert_eq!(r.brushes[1].emitted, 40);
    assert!(r.brushes[2].emitted > 1 && r.brushes[2].emitted < 40);
    assert!(r.after.over > 0.);
    for t in 0..40 {
        let row = e.frame(t)?;
        assert!(row.iter().all(|s| s.index < 2));
        assert_eq!(row.iter().find(|s| s.index == 0).unwrap().dust.scale, 0.5);
        assert!(
            e.vision_frame(t, false)
                .iter()
                .any(|m| m.id == 1 && m.age <= 4)
        );
        assert_eq!(
            e.load_profile().unwrap()[t as usize].commands,
            row.len() as u64
        );
    }
    Ok(())
}

#[test]
fn local_overlap_coverage_and_intensity_follow_actual_output() -> Result<()> {
    let mut d = ring();
    d["emitters"][0]["source"]["settings"]["radius"]["const"] = 0.04.into();
    d["vision"] = json!({"brushes":[{"emitter":"ring","weights":{"0":1.},"color":[0.,0.,0.],"grain":0.5,"offset":[0.02,0.,0.]}]});
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    let f = &r.frames[0];
    assert!(f.after.local_risk[0] > 0. && f.after.risk[0] >= f.after.local_risk[0]);
    assert!(f.after.intensity[0] < f.before.intensity[0]);
    assert!(f.after.coverage[0] < f.before.coverage[0]);
    assert_eq!(f.after.continuity[0], 1.);
    let v = &r.views[0];
    let mut area = 0.;
    let mut intensity = 0.;
    for s in e.frame(0)? {
        let (_, k) = v.project(s.position).unwrap();
        let projected =
            std::f64::consts::PI * (0.1125 * s.dust.scale * k).powi(2) / (4. * v.aspect);
        area += projected;
        let [red, green, blue] = s.dust.color;
        intensity += projected * (0.2126 * red + 0.7152 * green + 0.0722 * blue);
    }
    close(area, f.after.coverage[0]);
    close(intensity, f.after.intensity[0]);
    let m = e.vision_frame(0, false);
    assert!(m.iter().find(|m| m.id == 0).unwrap().local_risk[0] > 0.);
    d["vision"]["brushes"][0]["density"] = 0.into();
    let removed = parse(&d)?;
    let r = removed.vision_report().unwrap();
    assert!(r.frames[0].after.continuity[0] < 1.);
    assert_eq!(removed.frame(0)?.len(), 7);
    Ok(())
}

#[test]
fn surface_material_moves_without_retargeting_by_distance() -> Result<()> {
    let mut d: Value = serde_json::from_str(include_str!("../examples/petal.mcfx.json"))?;
    d["emitters"].as_array_mut().unwrap().truncate(1);
    let original = parse(&d)?;
    let points = original.brush_points(65)?;
    let later = original.brush_points(88)?;
    let p = points
        .iter()
        .find(|p| {
            later
                .iter()
                .any(|q| q.id == p.id && q.position != p.position)
        })
        .unwrap();
    let mut b = Brush::from_point(p);
    b.weights.insert(p.id, 1.);
    b.color = Some([0., 1., 0.]);
    d["vision"] = json!({"history":2,"brushes":[b]});
    let painted = parse(&d)?;
    for t in [65, 88] {
        let before = original.frame(t)?;
        let after = painted.frame(t)?;
        assert_eq!(before.len(), after.len());
        for (raw, final_site) in before.iter().zip(after) {
            assert_eq!(raw.position, final_site.position);
            if raw.index & !PROTECTED_INDEX == p.id {
                for (a, b) in final_site.dust.color.into_iter().zip([0., 1., 0.]) {
                    close(a, b);
                }
            } else {
                assert_eq!(raw, &final_site);
            }
        }
    }
    Ok(())
}

#[test]
fn pinned_fish_eye_keeps_motion_and_can_still_shrink() -> Result<()> {
    let mut d: Value = serde_json::from_str(include_str!("../examples/koi68.mcfx.json"))?;
    let old = parse(&d)?;
    let eye = old
        .brush_points(151)?
        .into_iter()
        .find(|p| p.emitter == "ivory" && p.id == 10)
        .unwrap();
    assert_ne!(eye.index & PROTECTED_INDEX, 0);
    assert_eq!(Some(eye.signature.as_str()), old.brush_signature("ivory"));
    let mut b = Brush::from_point(&eye);
    b.weights.extend([(10, 1.), (29, 1.)]);
    b.locks.emission = true;
    b.locks.color = true;
    b.glow = 0.6;
    d["vision"]["brushes"] = json!([b]);
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    assert_eq!(r.brushes[0].matched, r.brushes[0].emitted);
    assert!(r.brushes[0].emitted > 100);
    for t in [131, 151, 179, 193, 231] {
        let raw = old.brush_points(t)?;
        let after = e.frame(t)?;
        for id in [10, 29] {
            let a = raw
                .iter()
                .find(|p| p.emitter == "ivory" && p.id == id)
                .unwrap();
            let b = after
                .iter()
                .find(|p| p.emitter == "ivory" && p.index & !PROTECTED_INDEX == id)
                .unwrap();
            assert_eq!(a.position, b.position);
            assert_eq!(a.color, b.dust.color);
            close((a.scale * 0.6).max(0.01), b.dust.scale);
        }
    }
    // A source edit must not silently redirect the mask to a different point.
    d["emitters"][1]["source"]["settings"]["points"]
        .as_array_mut()
        .unwrap()
        .swap(10, 11);
    let stale = parse(&d)?;
    let issue = &stale.vision_report().unwrap().brushes[0];
    assert!(issue.stale && issue.matched == 0 && issue.missing == 2);
    Ok(())
}

#[test]
fn event_point_and_binding_are_scoped_without_changing_hits() -> Result<()> {
    let mut d: Value = serde_json::from_str(include_str!("../examples/flow67.mcfx.json"))?;
    let a = parse(&d)?;
    let (tick, point) = (181..232)
        .find_map(|t| {
            a.brush_points(t)
                .ok()?
                .into_iter()
                .find(|p| p.binding == Some(2) && p.layer == Some(0))
                .map(|p| (t, p))
        })
        .unwrap();
    assert!(point.id < 32 && !point.instance.is_empty());
    let mut b = Brush::from_point(&point);
    b.weights.insert(point.id, 1.);
    b.offset = [0.125, 0., 0.];
    b.grain = 0.71;
    b.locks.emission = true;
    d["vision"] = json!({"history":3,"brushes":[b]});
    let e = parse(&d)?;
    assert_eq!(json!(a.simulation_report()), json!(e.simulation_report()));
    let r = e.vision_report().unwrap();
    assert!(r.brushes[0].matched > 0 && r.brushes[0].missing == 0 && !r.brushes[0].stale);
    assert_eq!(a.brush_points(tick)?, e.brush_points(tick)?);
    let m = e.vision_frame(tick, false);
    let selected: Vec<_> = m
        .iter()
        .filter(|m| m.age == 0 && !m.brushes.is_empty())
        .collect();
    assert_eq!(selected.len(), 1);
    let m = selected[0];
    assert_eq!(m.instance, point.instance);
    close(m.origin[0], point.position[0] + 0.125);
    close(m.scale, (point.scale * 0.71).max(0.01));
    assert_eq!(a.frame(tick)?.len(), e.frame(tick)?.len());
    Ok(())
}

#[test]
fn moon_regains_intensity_without_spawning_more_than_originally_authored() -> Result<()> {
    let mut d: Value = serde_json::from_str(include_str!("../examples/flow_c.mcfx.json"))?;
    let soft = parse(&d)?;
    d["vision"]["brushes"] = json!([{"name":"护月","emitter":"moon",
        "signature":soft.brush_signature("moon").unwrap(),
        "spans":[{"first":0,"last":7}],"locks":{"intensity":true,"emission":true}}]);
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    assert_eq!(r.brushes[0].emitted, 480);
    assert_eq!(r.brushes[0].missing, 0);
    assert!(e.counts.total <= 11359 && e.counts.peak <= 90);
    assert_eq!(
        json!(soft.simulation_report()),
        json!(e.simulation_report())
    );
    let mut original = 0.;
    let mut dim = 0.;
    let mut restored = 0.;
    for t in (0..240).step_by(4) {
        let brightness = |rgb: [f64; 3], scale: f64| {
            (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) * scale * scale
        };
        for p in soft.brush_points(t)?.iter().filter(|p| p.emitter == "moon") {
            original += brightness(p.color, p.scale);
        }
        for p in soft.frame(t)?.iter().filter(|p| p.emitter == "moon") {
            dim += brightness(p.dust.color, p.dust.scale);
        }
        for p in e.frame(t)?.iter().filter(|p| p.emitter == "moon") {
            restored += brightness(p.dust.color, p.dust.scale);
        }
    }
    close(original, restored);
    assert!(restored > dim);
    Ok(())
}

#[test]
fn empty_stale_and_disabled_brush_layers_are_neutral() -> Result<()> {
    let mut d = ring();
    d["vision"] = json!({"mode":"crisp","avoid":true,"budget":35});
    let original = parse(&d)?;
    assert!(
        json!(original.vision_report().unwrap())
            .get("brushes")
            .is_none()
    );
    d["vision"]["brushes"] = json!([
        {},
        {"emitter":"ring","weights":{"0":0.},"spans":[{"first":0,"last":0}],"locks":{"emission":true,"color":true}},
        {"emitter":"ring","weights":{"2":1.},"opacity":0.,"grain":0.3,"locks":{"emission":true}},
        {"emitter":"gone","weights":{"3":1.}},
        {"emitter":"ring","weights":{"98":1.}},
        {"emitter":"ring","weights":{"2":1.},"signature":"obsolete","grain":0.1,"locks":{"emission":true}},
        {"emitter":"ring","weights":{"1":1.},"enabled":false,"offset":[2.,3.,0.]}
    ]);
    let e = parse(&d)?;
    let issues = &e.vision_report().unwrap().brushes;
    assert!(issues.iter().all(|b| b.matched == 0 && b.emitted == 0));
    assert_eq!(
        (issues[3].missing, issues[4].missing, issues[5].stale),
        (1, 1, true)
    );
    for t in 0..40 {
        assert_eq!(e.frame(t)?, original.frame(t)?);
        assert!(e.vision_frame(t, true).iter().all(|m| m.brushes.is_empty()));
    }
    Ok(())
}

#[test]
fn native_unsupported_channels_warn_without_replacing_particle_kind() -> Result<()> {
    let mut d = ring();
    let out = &mut d["emitters"][0]["output"];
    out["particle"] = "minecraft:end_rod".into();
    out.as_object_mut().unwrap().remove("config");
    let a = parse(&d)?;
    d["vision"] =
        json!({"brushes":[{"emitter":"ring","weights":{"2":1.},"color":[1.,0.,0.],"grain":3.}]});
    let e = parse(&d)?;
    assert_eq!(e.vision_report().unwrap().brushes[0].unsupported, 40);
    for t in 0..40 {
        assert_eq!(e.frame(t)?, a.frame(t)?);
    }
    Ok(())
}

#[test]
fn brush_limits_reject_invalid_weights_intervals_offsets_and_unbounded_expansion() -> Result<()> {
    let mut d = ring();
    for bad in [
        json!({"offset":[0.,0.,8.1]}),
        json!({"color":[0.,1.1,0.]}),
        json!({"grain":3.1}),
        json!({"density":-0.1}),
        json!({"opacity":2.}),
        json!({"glow":2.1}),
        json!({"weights":{"1":-0.01}}),
        json!({"weights":{"abc":0.5}}),
        json!({"locks":{"keep_all":true}}),
        json!({"start":12,"end":12}),
        json!({"fade_in":72001}),
        json!({"end":41}),
        json!({"instance":"\n"}),
        json!({"spans":[{"first":6,"last":5}]}),
        json!({"spans":[{"first":0,"last":16384}]}),
        json!({"spans":vec![json!({"first":0,"last":16383});9]}),
        json!({"weights":{"1073741824":1.}}),
    ] {
        d["vision"] = json!({"brushes":[bad]});
        assert!(parse(&d).is_err(), "{}", d["vision"]);
    }
    d["vision"] = json!({"brushes":vec![json!({});65]});
    assert!(parse(&d).is_err());
    Ok(())
}
