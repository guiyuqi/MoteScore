//! Temporal sampling spends the already admitted material slots. Keep this
//! suite independent of the 0.71 examples, in particular for the 0.70 repro.
use anyhow::Result;
use mcfx::effect::{
    Effect, PROTECTED_INDEX,
    stroke::{Stroke, Temporal, TemporalMode},
    vision::Brush,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn doc(temporal: Value) -> Value {
    json!({"format":"mc-particle-effect","id":"pen","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"line","schedule":{"type":"repeating","start_tick":1,"end_tick":40,"interval_ticks":3},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}},
        "source":{"type":"generator","kind":"ink_stroke","settings":{"points":[[0,0,0],[8,0,0]],"count":9,"temporal":temporal}}}]})
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn pen(d: &mut Value) -> &mut Value {
    &mut d["emitters"][0]["source"]["settings"]
}
fn coords(e: &Effect, t: u32) -> Result<Vec<i32>> {
    Ok(e.frame(t)?
        .iter()
        .map(|p| (p.position[0] * 10000.).round() as i32)
        .collect())
}

#[test]
fn defaults_legacy_validation_and_explicit_gaps() -> Result<()> {
    let mut d = doc(json!({}));
    let stroke: Stroke = serde_json::from_value(pen(&mut d).clone())?;
    assert_eq!(stroke.temporal, Temporal::default());
    assert_eq!(stroke.temporal.mode, TemporalMode::Fixed);
    assert!(serde_json::to_value(stroke)?.get("temporal").is_none());
    let fixed = parse(&d)?;
    pen(&mut d).as_object_mut().unwrap().remove("temporal");
    let old = parse(&d)?;
    for t in 0..40 {
        assert_eq!(old.frame(t)?, fixed.frame(t)?)
    }
    for bad in [
        json!({"mode":"smarter"}),
        json!({"phases":1}),
        json!({"phases":7}),
        json!({"continuity":1.01}),
        json!({"persistence":-0.1}),
        json!({"compensation":1.1}),
        json!({"gaps":[[0.4,0.3]]}),
        json!({"gaps":[[0.4,0.4]]}),
        json!({"gaps":[[0,1.1]]}),
        json!({"gaps":vec![[0.,1.];33]}),
        json!({"gap":[]}),
    ] {
        assert!(parse(&doc(bad.clone())).is_err(), "{bad}");
    }
    for mode in ["fixed", "interleave", "progressive", "smart"] {
        let mut d = doc(json!({"mode":mode,"gaps":[[0.25,0.5]],"preserve_gaps":false}));
        pen(&mut d)["protect"] = json!([0.5]);
        pen(&mut d)["write"] = json!({"start":1,"duration":12,"ease":0,"tip":1});
        let e = parse(&d)?;
        for t in 0..40 {
            assert!(
                e.frame(t)?
                    .iter()
                    .all(|p| !(2.0..=4.).contains(&p.position[0]))
            );
        }
        assert!(e.brush_points(4)?.iter().all(|p| p.id != 16383));
        assert!(e.brush_points(10)?.iter().any(|p| p.id == 16383));
    }
    Ok(())
}

#[test]
fn interleave_counts_emissions_and_silent_slots_do_not_advance() -> Result<()> {
    for phases in 2..=6 {
        let mut d = doc(json!({"mode":"interleave","phases":phases}));
        d["emitters"][0]["density"] =
            json!({"keyframes":[{"tick":1,"value":1},{"tick":4,"value":0},{"tick":7,"value":1}]});
        let e = parse(&d)?;
        assert!(e.frame(4)?.is_empty());
        let mut pattern = BTreeSet::new();
        for k in 0..phases {
            let t = if k == 0 { 1 } else { 4 + k * 3 };
            let row = coords(&e, t)?;
            assert_eq!(&row[..2], &[0, 80000]);
            assert_eq!(row.len(), 9);
            assert!(pattern.insert(row));
        }
        assert_eq!(coords(&e, 1)?, coords(&e, 4 + phases * 3)?);
    }
    Ok(())
}

#[test]
fn afterglow_fills_holes_but_expired_dust_does_not_count() -> Result<()> {
    for mode in ["progressive", "smart"] {
        let mut d = doc(json!({"mode":mode}));
        let e = parse(&d)?;
        let mut seen = BTreeSet::new();
        for t in [1, 4, 7] {
            seen.extend(coords(&e, t)?);
        }
        assert!(seen.len() >= 21, "{mode} covered {} positions", seen.len());
        let x = seen.into_iter().collect::<Vec<_>>();
        assert!(x.windows(2).map(|w| w[1] - w[0]).max().unwrap() < 8000);
        assert_eq!(e.counts.total, 117);
        d["emitters"][0]["output"]["config"]["scale"]["const"] = json!(0.01);
        let short = parse(&d)?;
        assert_eq!(short.frame(1)?, short.frame(4)?);
        d["emitters"][0]["output"]["config"]["scale"]["const"] = json!(1);
        pen(&mut d)["temporal"]["persistence"] = json!(0);
        let forget = parse(&d)?;
        assert_eq!(forget.frame(1)?, forget.frame(4)?);
    }
    Ok(())
}

#[test]
fn world_motion_compensation_tracks_fast_transform_and_wind() -> Result<()> {
    let mut d = doc(json!({"mode":"smart","compensation":1}));
    d["emitters"][0]["transform"] = json!({"translation":{"keyframes":[{"tick":1,"value":[0,0,0]},{"tick":4,"value":[0,3,0]}]}});
    let e = parse(&d)?;
    assert_eq!(coords(&e, 1)?, coords(&e, 4)?);
    assert_ne!(coords(&e, 4)?, coords(&e, 7)?);
    pen(&mut d)["temporal"]["compensation"] = json!(0);
    let untracked = parse(&d)?;
    assert_ne!(coords(&untracked, 1)?, coords(&untracked, 4)?);
    d["emitters"][0]["transform"] = json!({});
    pen(&mut d)["temporal"]["compensation"] = json!(1);
    pen(&mut d)["wind"] = json!({"vector":[0,3,0],"period":12});
    let wind = parse(&d)?;
    assert_eq!(coords(&wind, 1)?[2], coords(&wind, 4)?[2]);
    assert_ne!(wind.frame(1)?[2].position[1], wind.frame(4)?[2].position[1]);
    Ok(())
}

#[test]
fn corners_protection_and_density_blanks_are_material_constraints() -> Result<()> {
    let mut d = doc(json!({"mode":"interleave"}));
    pen(&mut d)["points"] = json!([[0, 0, 0], [4, 0, 0], [4, 4, 0]]);
    pen(&mut d)["smooth"] = json!(0);
    pen(&mut d)["protect"] = json!([0.25]);
    pen(&mut d)["style"] = json!({"density":[[0,1],[0.6,1],[0.7,0],[0.8,0],[0.9,1]]});
    let e = parse(&d)?;
    for t in [1, 4, 7] {
        let row = e.frame(t)?;
        assert!(row.iter().any(|p| p.position == [4., 0., 0.]));
        assert!(
            row.iter()
                .any(|p| p.position == [2., 0., 0.] && p.index & PROTECTED_INDEX != 0)
        );
        assert!(row.iter().all(|p| !(1.6..=2.4).contains(&p.position[1])));
    }
    pen(&mut d)["temporal"]["corners"] = json!(false);
    assert!(
        parse(&d)?
            .frame(4)?
            .iter()
            .all(|p| p.position != [4., 0., 0.])
    );
    Ok(())
}

#[test]
fn gradient_and_local_paint_stay_bound_to_the_correct_array_copy() -> Result<()> {
    let mut d = doc(json!({"mode":"interleave"}));
    pen(&mut d)["style"] = json!({"colors":[[0,[1,0,0]],[1,[0,0,1]]]});
    let e = parse(&d)?;
    assert_eq!(e.frame(1)?[2].dust.color, e.frame(4)?[2].dust.color);
    pen(&mut d)["temporal"]["stable_color"] = json!(false);
    for p in parse(&d)?.frame(4)? {
        assert!((p.dust.color[2] - p.position[0] / 8.).abs() < 1e-9);
    }
    d["emitters"][0]["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":2},"distance":{"const":1},"phase_deg":{"const":0},"turns":{"const":0}}}]);
    let e = parse(&d)?;
    let points = e.brush_points(1)?;
    let pick = points.iter().find(|p| p.id == 16384 + 4096).unwrap();
    let mut paint = Brush::from_point(pick);
    paint.weights.insert(pick.id, 1.);
    paint.color = Some([0., 1., 0.]);
    paint.locks.position = true;
    d["vision"] = json!({"brushes":[paint]});
    let e = parse(&d)?;
    for t in [1, 4, 7] {
        let row = e.frame(t)?;
        let marks = e.vision_frame(t, false);
        assert_eq!(
            row.iter().filter(|p| p.dust.color == [0., 1., 0.]).count(),
            1
        );
        let painted = marks
            .iter()
            .find(|p| p.age == 0 && p.id == pick.id)
            .unwrap();
        assert_eq!(painted.origin, pick.position);
        assert_eq!(painted.color, [0., 1., 0.]);
        for (b, p) in marks.iter().filter(|p| p.age == 0).zip(&row) {
            assert_eq!(b.origin, p.position);
            assert_eq!(b.color, p.dust.color);
        }
    }
    Ok(())
}

#[test]
fn orchid_and_dynamic_fish_retain_exact_birth_budgets_and_skin_anchors() -> Result<()> {
    for (id, peak, total) in [("lan70", 57, 10924), ("dian_c", 42, 4546)] {
        let mut d: Value =
            serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json"))?)?;
        let old = parse(&d)?;
        for e in d["emitters"].as_array_mut().unwrap() {
            if e["source"]["kind"] == "ink_stroke" {
                e["source"]["settings"]["temporal"] = json!({"mode":"smart"});
            }
        }
        let new = parse(&d)?;
        assert_eq!((new.counts.peak, new.counts.total), (peak, total));
        assert_eq!(new.lifetimes(), old.lifetimes());
        let mut moved = 0;
        let mut largest = 0.0_f64;
        for t in (0..d["timeline"]["duration_ticks"].as_u64().unwrap() as u32).rev() {
            let row = new.frame(t)?;
            let source = new.unfocused_frame(t)?;
            let reference = old.frame(t)?;
            assert_eq!(row.len(), reference.len());
            for (i, (a, b)) in reference.iter().zip(&row).enumerate() {
                assert_eq!((a.emitter, a.index, a.dust), (b.emitter, b.index, b.dust));
                assert_eq!(source[new.original_index(t, i)].position, b.position);
                if a.index & PROTECTED_INDEX != 0 || matches!(a.emitter, "pool" | "silk") {
                    assert_eq!(a, b);
                } else if a.position != b.position {
                    moved += 1;
                    largest = largest.max(
                        a.position
                            .iter()
                            .zip(b.position)
                            .map(|(x, y)| (x - y).powi(2))
                            .sum::<f64>()
                            .sqrt(),
                    );
                }
            }
        }
        println!("{id} {moved} adjusted slots, largest deviation {largest:.4}");
        assert!(moved > 0);
    }
    Ok(())
}

#[test]
fn stream_history_and_contact_probes_ignore_both_phases_and_visual_blanks() -> Result<()> {
    for contacts in [false, true] {
        let mut d = doc(json!({}));
        d["emitters"][0]["emission"] = json!({
            "enabled":true,"draw_source":true,"mode":"trail","timing":"follow",
            "delay":0,"interval":1,"period":1,"width":1,"direction":"axis",
            "axis":[0,1,0],"region":"point","extent":[0,0,0],"rate":{"const":9},
            "speed":{"const":0.1},"cone_deg":{"const":0},"variation":0,"seed":1,"reroll":false,
            "trail_ticks":5,"gravity":0,"drag":1,"spin_deg":0
        });
        if contacts {
            d["contacts"] = json!({"rules":[],"surfaces":[]});
        }
        let fixed = parse(&d)?;
        pen(&mut d)["temporal"] = json!({"mode":"interleave","gaps":[[0.49,0.51]]});
        let changed = parse(&d)?;
        let mut moved = false;
        for t in 0..40 {
            let a = fixed.frame(t)?;
            let b = changed.frame(t)?;
            let (native, trail) = fixed.emission_load("line", t).unwrap();
            assert_eq!(changed.emission_load("line", t), Some((native, trail)));
            assert_eq!(a[..native + trail], b[..native + trail]);
            assert_eq!(
                fixed.probe_position("line", 4, t),
                changed.probe_position("line", 4, t)
            );
            if t % 3 == 1 {
                assert_eq!(b.len() + 1, a.len());
                assert!(b[native + trail..].iter().all(|p| p.position[0] != 4.));
                moved |= b[native + trail..]
                    .iter()
                    .any(|p| p.position[0].fract() != 0.);
            } else {
                assert_eq!(a, b);
            }
        }
        assert!(moved);
    }
    Ok(())
}

#[test]
fn extreme_counts_keep_unique_addresses_and_reverse_seeks_are_reproducible() -> Result<()> {
    let mut d = doc(json!({"mode":"smart","phases":6}));
    d["timeline"]["duration_ticks"] = json!(9);
    d["emitters"][0]["schedule"]["end_tick"] = json!(9);
    pen(&mut d)["count"] = json!(2048);
    let a = parse(&d)?;
    let b = parse(&d)?;
    for t in [7, 1, 4, 7] {
        let dots = a.brush_points(t)?;
        assert_eq!(dots.len(), 2048);
        assert_eq!(
            dots.iter().map(|p| p.id).collect::<BTreeSet<_>>().len(),
            2048
        );
        assert_eq!(dots, b.brush_points(t)?);
    }
    assert_ne!(a.frame(1)?, a.frame(4)?);
    pen(&mut d)["count"] = json!(2);
    let pins = parse(&d)?;
    assert_eq!(pins.frame(1)?, pins.frame(7)?);
    pen(&mut d)["temporal"]["gaps"] = json!([[0., 1.]]);
    assert_eq!(parse(&d)?.counts.total, 0);
    Ok(())
}

#[test]
fn calibration_and_manual_tint_are_honored_before_release_quality() -> Result<()> {
    use mcfx::quality::{Band, Mode, Policy};
    let mut d = doc(json!({"mode":"smart","stable_color":false}));
    pen(&mut d)["style"] = json!({"colors":[[0,[1,0,0]],[1,[0,0,1]]]});
    d["vision"] = json!({"calibration":{"scale":1.,"radius":0.15,"survival":[1.,0.6,0.25,0.]}});
    let calibrated = parse(&d)?;
    assert_eq!(calibrated.frame(1)?, calibrated.frame(4)?);
    d["vision"] = json!({});
    d["focus"] = json!({"smart":false,"cues":[{"emitter":"line","gain":0.5,"end":40}]});
    let mut e = parse(&d)?;
    let full = e.frame(4)?;
    assert_ne!(full, e.frame(1)?);
    for p in &full {
        assert!((p.dust.color[2] - p.position[0] / 16.).abs() < 1e-9);
    }
    let raw = e.unfocused_frame(4)?;
    for p in &raw {
        assert!((p.dust.color[2] - p.position[0] / 8.).abs() < 1e-9);
    }
    let copy = full
        .iter()
        .map(|p| (p.index, p.position, p.dust))
        .collect::<Vec<_>>();
    let budget = Policy {
        mode: Mode::Enforce,
        commands: 5,
        ..Default::default()
    };
    e.set_output(&budget, Band::Near)?;
    let selected = e.frame(4)?;
    assert_eq!(selected.len(), 5);
    for (i, p) in selected.iter().enumerate() {
        // Focus marks all subject sites as protected for the deployment selector.
        let (slot, position, dust) = copy[e.original_index(4, i)];
        assert_eq!(
            (slot | PROTECTED_INDEX, position, dust),
            (p.index, p.position, p.dust)
        );
    }
    Ok(())
}

#[test]
fn looping_budget_and_painted_silent_interval_do_not_count_unseen_births() -> Result<()> {
    let mut d = doc(json!({"mode":"interleave","phases":3}));
    d["timeline"]["loop"] = json!(true);
    d["vision"] = json!({"budget":40,"history":24,"brushes":[
        {"emitter":"line","start":4,"end":7,"weights":{"4096":1.0},"density":0.0},
        {"emitter":"line","start":7,"weights":{"4096":1.0},"color":[0.,1.,0.],"locks":{"color":true,"emission":true}}
    ]});
    let e = parse(&d)?;
    pen(&mut d).as_object_mut().unwrap().remove("temporal");
    let old = parse(&d)?;
    let at = |t| {
        e.vision_frame(t, false)
            .into_iter()
            .find(|p| p.id == 4096 && p.age == 0)
    };
    assert_eq!(at(1).unwrap().origin[0], 4.);
    assert!(at(4).is_none());
    let shifted = at(7).unwrap();
    assert!(shifted.origin[0] > 4.);
    assert_eq!(shifted.color, [0., 1., 0.]);
    assert_eq!(at(13).unwrap().origin[0], 4.);
    for t in 0..40 {
        let a = e.frame(t)?;
        let b = old.frame(t)?;
        assert_eq!(a.len(), b.len());
        for (p, q) in a.iter().zip(b) {
            assert_eq!((p.index, p.dust), (q.index, q.dust));
        }
        assert_eq!(
            a.len(),
            e.vision_report().unwrap().frames[t as usize].after.commands
        );
    }
    Ok(())
}

#[test]
fn seam_fill_and_bidirectional_nibs_never_borrow_a_temporal_slot() -> Result<()> {
    for direction in ["forward", "reverse", "center"] {
        let mut d = doc(json!({"mode":"progressive","gaps":[[0.95,1.]]}));
        let s = pen(&mut d);
        s["points"] = json!([[0, 0, 0], [2, 0, 0], [2, 2, 0], [0, 2, 0]]);
        s["closed"] = json!(true);
        s["fill"] = json!(true);
        s["count"] = json!(36);
        s["write"] = json!({"start":1,"tip":2,"duration":21,"direction":direction});
        let e = parse(&d)?;
        pen(&mut d)["temporal"]["mode"] = json!("fixed");
        let fixed = parse(&d)?;
        for t in 0..40 {
            let row = e.brush_points(t)?;
            assert!(row.iter().all(|p| p.id != 0));
            let stable = fixed.brush_points(t)?;
            assert_eq!(stable.len(), row.len());
            for (p, q) in stable.iter().zip(row) {
                assert_eq!(p.id, q.id);
                if p.id >= 8192 {
                    assert_eq!(p, &q);
                }
            }
        }
    }
    Ok(())
}
