//! Regression fixtures are small enough to check every tick including rest,
//! partial cycles, array copies, the loop seam and the post-emission tail.
use anyhow::Result;
use mcfx::effect::{
    Effect, PROTECTED_INDEX,
    cadence::{Mode, Settings},
};
use serde_json::{Value, json};

fn doc(c: Value) -> Value {
    json!({"format":"mc-particle-effect","id":"pulse","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"line","schedule":{"type":"repeating","start_tick":1,"end_tick":40,"interval_ticks":3},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":0.8}}},
        "cadence":c,
        "source":{"type":"generator","kind":"ink_stroke","settings":{"points":[[0,0,0],[8,0,0]],"count":9}}}]})
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn row(d: &mut Value) -> &mut Value {
    &mut d["emitters"][0]
}
fn pen(d: &mut Value) -> &mut Value {
    &mut row(d)["source"]["settings"]
}
fn layer(e: &Effect) -> &mcfx::effect::cadence::Layer {
    e.cadence_report().unwrap().layer("line").unwrap()
}

#[test]
fn fixed_is_legacy_and_invalid_documents_are_rejected() -> Result<()> {
    let mut d = doc(json!({}));
    let a = parse(&d)?;
    row(&mut d).as_object_mut().unwrap().remove("cadence");
    let b = parse(&d)?;
    assert!(a.cadence_report().is_none() && b.cadence_report().is_none());
    assert_eq!(Settings::default().mode, Mode::Fixed);
    for t in 0..40 {
        assert_eq!(a.frame(t)?, b.frame(t)?);
    }
    for input in [
        json!({"mode":"automatic"}),
        json!({"window":1}),
        json!({"window":257}),
        json!({"start":40}),
        json!({"start":3,"end":3}),
        json!({"end":41}),
        json!({"minimum":0}),
        json!({"alive_limit":16385}),
        json!({"contour":1.2}),
        json!({"afterglow":-1}),
        json!({"sensitivity":2}),
        json!({"boundaries":[3,2]}),
        json!({"boundaries":[40]}),
        json!({"pins":[[0.2,0.2]]}),
        json!({"pin":[]}),
    ] {
        assert!(parse(&doc(input.clone())).is_err(), "{input}");
    }
    Ok(())
}
#[test]
fn equal_pulses_are_seekable_and_preserve_the_original_budgets() -> Result<()> {
    let mut d = doc(json!({"mode":"uniform","contour":0.3,"window":39,"alive_limit":100}));
    pen(&mut d)["temporal"] = json!({"mode":"interleave"});
    let e = parse(&d)?;
    let r = e.cadence_report().unwrap();
    assert_eq!(
        (r.before.peak, r.after.peak, r.before.total, r.after.total),
        (9, 3, 117, 117)
    );
    assert_eq!((layer(&e).empty_before, layer(&e).empty_after), (26, 0));
    for t in (1..40).rev() {
        let a = e.frame(t)?;
        assert_eq!(a.len(), 3);
        assert_eq!(
            a.iter().filter(|p| p.index & PROTECTED_INDEX != 0).count(),
            2
        );
        assert_eq!(a, e.frame(t)?);
        assert_eq!(
            a.len() as u64,
            e.load_profile().unwrap()[t as usize].commands
        );
    }
    assert!(e.frame(0)?.is_empty());
    Ok(())
}
#[test]
fn respect_clock_cuts_short_sections_and_explicit_material_gaps() -> Result<()> {
    let mut d = doc(
        json!({"mode":"uniform","start":4,"end":31,"boundaries":[9,10,16],"pins":[[0.48,0.52]],"alive_limit":512}),
    );
    pen(&mut d)["temporal"] = json!({"mode":"smart","gaps":[[0.21,0.26]]});
    let e = parse(&d)?;
    assert_eq!(e.frame(1)?.len(), 8);
    assert!(e.frame(2)?.is_empty() && e.frame(8)?.is_empty() && e.frame(32)?.is_empty());
    assert_eq!(e.frame(7)?.len(), 8);
    assert!(!e.frame(5)?.is_empty());
    for t in 0..40 {
        let p = e.brush_points(t)?;
        assert!(!p.iter().any(|p| (1720..=2130).contains(&p.id)));
        if !p.is_empty() {
            assert!(p.iter().any(|p| p.id == 4096));
        }
    }
    Ok(())
}
#[test]
fn pressure_locks_and_silent_beats_never_spend_another_layers_peak() -> Result<()> {
    let mut d = doc(json!({"mode":"uniform","window":39,"alive_limit":1024}));
    let mut other = row(&mut d).clone();
    other["id"] = json!("counter");
    other["cadence"] = json!({});
    other["schedule"]["start_tick"] = json!(2);
    d["emitters"].as_array_mut().unwrap().push(other);
    let e = parse(&d)?;
    assert!(e.counts.peak <= 9);
    for t in (2..40).step_by(3) {
        assert!(e.frame(t)?.iter().all(|p| p.emitter == "counter"));
    }
    row(&mut d)["cadence"]["lock_peak"] = json!(false);
    let f = parse(&d)?;
    assert!(f.counts.peak > 9);
    row(&mut d)["cadence"]["alive_limit"] = json!(1);
    let l = parse(&d)?;
    assert!(l.cadence_report().unwrap().warning.contains("原排程"));
    assert_eq!(l.counts.peak, 9);
    Ok(())
}
#[test]
fn a_candidate_over_the_temporal_limit_keeps_the_valid_original() -> Result<()> {
    let mut d = doc(json!({"mode":"uniform","lock_total":false,"contour":1.0}));
    d["timeline"]["duration_ticks"] = json!(1003);
    row(&mut d)["schedule"]["end_tick"] = json!(4);
    pen(&mut d)["count"] = json!(500);
    pen(&mut d)["temporal"] = json!({"mode":"interleave"});
    // The other layer has cheap, regular batches outside the temporal pass.
    // 999,000 + 500 original sites fit. Three pulses of 500 would not.
    let mut other = row(&mut d).clone();
    other["id"] = json!("later");
    other["schedule"] =
        json!({"type":"repeating","start_tick":4,"end_tick":1003,"interval_ticks":1});
    other["source"] = json!({"type":"generator","kind":"line","settings":{
        "start":{"const":[0,0,0]},"end":{"const":[10,0,0]},"count":{"const":1000}}});
    other.as_object_mut().unwrap().remove("cadence");
    d["emitters"].as_array_mut().unwrap().push(other);
    let e = parse(&d)?;
    let report = e.cadence_report().unwrap();
    assert_eq!(report.after.total, 999_500);
    assert_eq!(report.before.total, report.after.total);
    assert!(
        report.warning.contains("时域采样") && report.warning.contains("原排程"),
        "{}",
        report.warning
    );
    assert!(e.frame(2)?.is_empty());
    Ok(())
}

#[test]
fn world_motion_includes_parent_rotation_wind_and_constant_translation() -> Result<()> {
    for kind in 0..3 {
        let mut d = doc(json!({"mode":"motion","sensitivity":1,"alive_limit":1024}));
        let still = parse(&d)?;
        assert!(layer(&still).peaks.is_empty());
        match kind {
            0 => {
                d["transform"] = json!({"rotation_deg":{"keyframes":[{"tick":0,"value":[0,0,0]},{"tick":39,"value":[0,0,170]}]}})
            }
            1 => pen(&mut d)["wind"] = json!({"vector":[0,1,0],"period":12}),
            _ => {
                row(&mut d)["transform"] = json!({"translation":{"keyframes":[{"tick":0,"value":[0,0,0]},{"tick":39,"value":[39,0,0]}]}})
            }
        };
        let moving = parse(&d)?;
        let m = layer(&moving);
        assert!(m.empty_before > m.empty_after && !m.peaks.is_empty());
        assert!(m.frames.iter().any(|f| f.lag_after < f.lag_before));
        if kind == 2 {
            assert_eq!(m.frames[12].speed, 1.);
        }
    }
    Ok(())
}
#[test]
fn slow_to_fast_funding_is_window_local_and_never_takes_a_pin() -> Result<()> {
    let mut d = doc(
        json!({"mode":"smart","contour":0.58,"sensitivity":0.8,"alive_limit":1000,"window":20}),
    );
    row(&mut d)["schedule"]["interval_ticks"] = json!(2);
    pen(&mut d)["count"] = json!(5);
    row(&mut d)["transform"] = json!({"translation":{"keyframes":[{"tick":9,"value":[0,0,0]},{"tick":19,"value":[11,0,0]}]}});
    let e = parse(&d)?;
    let r = layer(&e);
    assert!(r.borrowed > 0);
    assert!(e.frame(1)?.len() >= 3 && e.frame(1)?.len() <= 5);
    assert!(
        r.frames[10..20]
            .iter()
            .any(|f| f.before == 0 && f.after == 3)
    );
    for section in [&r.frames[1..21], &r.frames[21..40]] {
        assert_eq!(
            section.iter().map(|f| f.after).sum::<u32>(),
            section.iter().map(|f| f.before).sum::<u32>()
        );
    }
    row(&mut d)["cadence"]["boundaries"] = json!([9, 19]);
    let e = parse(&d)?;
    assert_eq!(layer(&e).borrowed, 0);
    row(&mut d)["cadence"]["lock_total"] = json!(false);
    let e = parse(&d)?;
    let c = e.cadence_report().unwrap();
    assert!(c.after.total > c.before.total);
    Ok(())
}
#[test]
fn painted_array_copy_remains_locked_and_fully_protected_bends_fall_back() -> Result<()> {
    let mut d = doc(json!({"mode":"uniform","window":39,"alive_limit":2000,"contour":0.3}));
    row(&mut d)["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":2},"distance":{"const":1},"phase_deg":{"const":0},"turns":{"const":0}}}]);
    d["vision"] =
        json!({"brushes":[{"emitter":"line","weights":{"18432":1.0},"locks":{"emission":true}}]});
    let e = parse(&d)?;
    for t in 1..40 {
        assert_eq!(e.frame(t)?.len(), 6);
        assert!(e.brush_points(t)?.iter().any(|p| p.id == 18432));
    }
    row(&mut d)["cadence"]["pins"] = json!([[0., 1.]]);
    let e = parse(&d)?;
    assert_eq!(layer(&e).empty_before, layer(&e).empty_after);
    Ok(())
}
#[test]
fn a_dead_density_interval_and_a_single_shot_stay_silent() -> Result<()> {
    let mut d = doc(json!({"mode":"uniform","window":39,"alive_limit":1024}));
    row(&mut d)["density"] = json!({"keyframes":[{"tick":0,"value":1,"easing":"step"},{"tick":5,"value":0,"easing":"step"},{"tick":14,"value":1}]});
    let e = parse(&d)?;
    assert!((5..14).all(|t| e.frame(t).unwrap().is_empty()));
    row(&mut d)["schedule"] = json!({"type":"once","at_tick":3});
    let e = parse(&d)?;
    assert_eq!(e.counts.events, 1);
    assert!(layer(&e).note.contains("单次"));
    Ok(())
}

#[test]
fn a_visual_mask_cannot_finance_a_later_pulse_with_rejected_points() -> Result<()> {
    let mut d = doc(json!({"mode":"fixed"}));
    let muted = parse(&d)?
        .brush_points(4)?
        .into_iter()
        .filter(|p| p.id > 0 && p.id < 8191)
        .take(4)
        .map(|p| (p.id.to_string(), json!(1.)))
        .collect::<serde_json::Map<_, _>>();
    assert_eq!(muted.len(), 4);
    d["vision"] = json!({"budget":500, "brushes":[
        {"emitter":"line","start":4,"end":5,"density":0.,"weights":muted}
    ]});
    let fixed = parse(&d)?;
    assert_eq!(fixed.frame(4)?.len(), 5);
    row(&mut d)["cadence"] = json!({"mode":"uniform","contour":0.3,"window":39});
    let adjusted = parse(&d)?;
    let rows = &layer(&adjusted).frames;
    assert_eq!((rows[4].before, rows[4].after), (5, 5));
    for t in 4..7 {
        assert_eq!(fixed.frame(t)?, adjusted.frame(t)?);
    }
    assert_eq!(adjusted.frame(3)?.len(), 3);
    assert_eq!(adjusted.frame(8)?.len(), 3);
    assert_eq!(adjusted.counts.total, fixed.counts.total);
    assert!(adjusted.cadence_report().unwrap().warning.is_empty());
    Ok(())
}
#[test]
fn streams_probes_and_contact_events_keep_their_authored_clock() -> Result<()> {
    let mut d = doc(json!({"mode":"fixed"}));
    row(&mut d)["emission"] = json!({
        "enabled":true,"draw_source":true,"mode":"trail","timing":"follow",
        "delay":0,"interval":1,"period":1,"width":1,"direction":"axis",
        "axis":[0,1,0],"region":"point","extent":[0,0,0],"rate":{"const":9},
        "speed":{"const":0.1},"cone_deg":{"const":0},"variation":0,"seed":1,"reroll":false,
        "trail_ticks":5,"gravity":0,"drag":1,"spin_deg":0
    });
    d["contacts"] = json!({"rules":[],"surfaces":[]});
    let a = parse(&d)?;
    row(&mut d)["cadence"] = json!({"mode":"uniform","alive_limit":2048,"window":39});
    let b = parse(&d)?;
    assert_ne!(a.frame(2)?.len(), b.frame(2)?.len());
    for t in 0..40 {
        let (n, m) = a.emission_load("line", t).unwrap();
        assert_eq!(b.emission_load("line", t), Some((n, m)));
        let r = layer(&b).frames[t as usize];
        assert_eq!(r.before as usize + n + m, a.frame(t)?.len());
        assert_eq!(r.after as usize + n + m, b.frame(t)?.len());
        if t > 0 && t % 3 != 1 {
            assert_eq!(r.before, 0, "trail mistaken for a material birth at {t}");
        }
        assert_eq!(a.frame(t)?[..n + m], b.frame(t)?[..n + m]);
        assert_eq!(
            a.probe_position("line", 4, t),
            b.probe_position("line", 4, t)
        );
    }
    Ok(())
}

#[test]
fn measured_single_pulse_decay_is_used_in_the_old_trace_overlay() -> Result<()> {
    let mut d = doc(json!({"mode":"uniform","window":39,"alive_limit":500}));
    row(&mut d)["transform"] = json!({"translation":{"keyframes":[
        {"tick":0,"value":[0,0,0],"easing":"linear"},{"tick":39,"value":[39,0,0]}]}});
    let default = parse(&d)?;
    assert!(layer(&default).frames[2].ghost_before > 0.);
    d["vision"] = json!({"calibration":{"scale":1.0,"radius":0.1,"survival":[1.,0.]}});
    let measured = parse(&d)?;
    assert_eq!(layer(&measured).frames[2].ghost_before, 0.);
    assert_eq!(layer(&measured).frames[2].ghost_after, 0.);
    assert_eq!(layer(&measured).frames[2].lag_before, 1.);
    Ok(())
}

#[test]
fn an_impact_on_an_original_blank_keeps_its_tick_and_subtick_location() -> Result<()> {
    let mut d = doc(json!({}));
    row(&mut d)["transform"] = json!({"translation":{"keyframes":[
        {"tick":0,"value":[0,3,0],"easing":"linear"},{"tick":2,"value":[0,-1,0],"easing":"step"}]}});
    d["contacts"] = json!({"surfaces":[{"id":"water"}],"rules":[{"source":"line","style":"none"}]});
    let old = parse(&d)?;
    row(&mut d)["cadence"] = json!({"mode":"uniform","window":39,"alive_limit":512});
    let new = parse(&d)?;
    let a = old.contact_report().unwrap();
    let b = new.contact_report().unwrap();
    assert_eq!(
        serde_json::to_value(&a.hits)?,
        serde_json::to_value(&b.hits)?
    );
    assert!(
        a.hits
            .iter()
            .any(|h| h.tick == 2 && (h.fraction - 0.5).abs() < 1e-6)
    );
    assert!(old.frame(2)?.is_empty());
    assert!(!new.frame(2)?.is_empty());
    Ok(())
}

#[test]
fn no_partial_cycle_is_carried_to_a_loop_start() -> Result<()> {
    let mut d = doc(json!({"mode":"uniform","window":39,"alive_limit":1024}));
    d["timeline"]["loop"] = true.into();
    row(&mut d)["schedule"]["start_tick"] = 0.into();
    // 38% of nine requires at least four sites per pulse. A fresh cycle
    // starts with the larger half, unaffected by the unfinished final beat.
    let default = parse(&d)?;
    assert_eq!(default.frame(39)?.len(), 9);
    assert_eq!(default.frame(0)?.len(), 5);
    assert_eq!(default.frame(1)?.len(), 4);
    assert!(default.frame(2)?.is_empty());
    row(&mut d)["cadence"]["contour"] = json!(0.3);
    let fx = parse(&d)?;
    assert_eq!(fx.frame(39)?.len(), 9);
    assert_eq!(fx.frame(0)?.len(), 3);
    assert_eq!(fx.frame(1)?.len(), 3);
    assert_eq!(fx.counts.total, 126);
    for t in (0..40).rev() {
        assert_eq!(
            layer(&fx).frames[t].after as usize,
            fx.frame(t as u32)?.len()
        );
    }
    Ok(())
}

#[test]
fn contact_edits_count_surviving_material_without_moving_the_hit() -> Result<()> {
    for response in ["tint", "stick", "bounce", "slide", "vanish"] {
        let mut d = doc(json!({}));
        row(&mut d)["transform"] = json!({"translation":{"keyframes":[
            {"tick":0,"value":[0,3,0],"easing":"linear"},{"tick":2,"value":[0,-1,0],"easing":"step"}]}});
        d["contacts"] = json!({"surfaces":[{"id":"water"}],"rules":[
            {"source":"line","point":4,"response":response,"style":"none","end":7}]});
        let raw = parse(&d)?;
        pen(&mut d)["temporal"] = json!({"mode":"interleave"});
        let fixed = parse(&d)?;
        row(&mut d)["cadence"] =
            json!({"mode":"uniform","contour":0.3,"window":39,"alive_limit":512});
        let adjusted = parse(&d)?;
        assert_eq!(adjusted.contact_report().unwrap().hits[0].tick, 2);
        assert_eq!(
            serde_json::to_value(&adjusted.contact_report().unwrap().hits)?,
            serde_json::to_value(&raw.contact_report().unwrap().hits)?
        );
        for t in 0..40 {
            let frame = layer(&adjusted).frames[t as usize];
            let old = fixed.frame(t)?;
            let new = adjusted.frame(t)?;
            assert_eq!(frame.before as usize, old.len(), "{response} before {t}");
            assert_eq!(frame.after as usize, new.len(), "{response} after {t}");
            if t < 7 {
                assert_eq!(old, new, "{response} changed a contact cycle at {t}");
            }
        }
        // The first hit was on an originally silent tick. Preserve that
        // cycle, resume splitting after the response, and only lock point 4.
        assert!(adjusted.frame(2)?.is_empty());
        assert_eq!(adjusted.frame(8)?.len(), 3);
        let expected = raw.frame(4)?;
        let actual = adjusted.frame(4)?;
        assert_eq!(actual.len(), if response == "vanish" { 8 } else { 9 });
        assert_eq!(
            actual.iter().find(|s| s.index & !PROTECTED_INDEX == 4),
            expected.iter().find(|s| s.index & !PROTECTED_INDEX == 4)
        );
        assert_ne!(actual, expected, "untouched samples still interleave");
    }
    Ok(())
}
