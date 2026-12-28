use anyhow::Result;
use mcfx::effect::{
    Effect,
    cadence::{Mode, Settings, View},
};
use serde_json::{Value, json};
fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
fn swift() -> Value {
    let mut doc: Value =
        serde_json::from_str(include_str!("../examples/swift_c.mcfx.json")).unwrap();
    for e in doc["emitters"].as_array_mut().unwrap() {
        if let Some(cfg) = e.get_mut("cadence") {
            cfg["mode"] = "contour".into();
        }
    }
    doc
}

#[test]
fn swift_tails() -> Result<()> {
    let doc = swift();
    let e = parse(&doc)?;
    let report = e.cadence_report().unwrap();
    assert!(report.warning.is_empty());
    assert_eq!(report.layers.len(), 2);
    assert!(report.after.alive <= report.alive_limit);
    let mut back = false;
    let mut forward = false;
    for l in &report.layers {
        let c = l.contour.as_ref().unwrap();
        let fast: Vec<_> = (154..162).chain(182..190).chain(250..259).collect();
        assert!(l.borrowed > 0 && c.guarded > 0);
        assert_eq!(
            l.borrowed,
            c.frames.iter().map(|f| f.donated as usize).sum::<usize>()
        );
        assert_eq!(
            l.borrowed,
            c.frames.iter().map(|f| f.received as usize).sum::<usize>()
        );
        assert!(fast.iter().any(|&i| l.frames[i].after == 3));
        assert!(fast.iter().any(|&i| l.frames[i].after == 4));
        for k in 0..4 {
            let before: f64 = fast.iter().map(|&i| c.frames[i].before.gap[k]).sum();
            let after: f64 = fast.iter().map(|&i| c.frames[i].after.gap[k]).sum();
            assert!(after < before, "{} view {k}: {after} vs {before}", l.id);
        }
        for t in &c.transfers {
            assert!(t.gain.is_finite() && t.gain > 0. && t.cost >= 0.);
            assert_eq!((t.from - 133) / 32, (t.to - 133) / 32);
            back |= t.from > t.to;
            forward |= t.from < t.to;
            for frame in &c.frames[t.from as usize..t.from as usize + 2] {
                for k in 0..4 {
                    assert!(frame.after.longest[k] - frame.before.longest[k] <= 7. / 32.);
                    assert!(frame.after.gap[k] - frame.before.gap[k] <= 7. / 32.);
                }
            }
        }
        for window in l.frames[133..259].chunks(32) {
            assert_eq!(
                window.iter().map(|r| r.before).sum::<u32>(),
                window.iter().map(|r| r.after).sum::<u32>()
            );
        }
        for (t, f) in c.frames.iter().enumerate() {
            assert_eq!(f.risk, f.after.longest.into_iter().fold(0., f64::max));
            assert_eq!(
                l.frames[t].after as usize,
                e.frame(t as u32)?
                    .iter()
                    .filter(|p| p.emitter == l.id)
                    .count()
            );
            if !(133..259).contains(&t) {
                assert_eq!((f.donated, f.received), (0, 0));
            }
        }
    }
    assert!(back && forward);
    assert_eq!((report.after.total, report.after.peak), (4546, 42));
    Ok(())
}

#[test]
fn opt_in_and_validation() -> Result<()> {
    let s: Settings = serde_json::from_value(json!({"mode":"contour"}))?;
    assert_eq!(s.mode, Mode::Contour);
    assert_eq!((s.view, s.forecast, s.balance), (View::Balanced, 4, 0.5));
    let old = serde_json::to_value(Settings::default())?;
    for key in ["view", "forecast", "balance"] {
        assert!(old.get(key).is_none());
    }
    for view in ["front", "side", "top", "worst", "balanced"] {
        let s: Settings = serde_json::from_value(json!({"mode":"contour","view":view}))?;
        s.validate(100)?;
    }
    for invalid in [
        json!({"forecast":0}),
        json!({"forecast":13}),
        json!({"balance":-0.1}),
        json!({"balance":1.5}),
    ] {
        assert!(
            serde_json::from_value::<Settings>(invalid)?
                .validate(100)
                .is_err()
        );
    }
    assert!(serde_json::from_value::<Settings>(json!({"view":"left"})).is_err());
    Ok(())
}
fn line(n: usize) -> Value {
    json!({"format":"mc-particle-effect","id":"p","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"line","schedule":{"type":"repeating","start_tick":1,"end_tick":40,"interval_ticks":2},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}},
        "cadence":{"mode":"contour","sensitivity":0.8,"window":20,"alive_limit":1000,"start":1},
        "transform":{"translation":{"keyframes":[{"tick":9,"value":[0,0,0]},{"tick":19,"value":[0,10,0]}]}},
        "source":{"type":"generator","kind":"ink_stroke","settings":{"points":[[0,0,0],[2,0,0]],"count":n}}}]})
}

#[test]
fn masked_pins_and_barriers_are_hard_constraints() -> Result<()> {
    let mut d = line(5);
    d["emitters"][0]["source"]["settings"]["points"][1][0] = json!(1.);
    d["emitters"][0]["cadence"]["boundaries"] = json!([9, 19]);
    let split = parse(&d)?;
    let r = &split.cadence_report().unwrap().layers[0];
    assert_eq!(r.borrowed, 0);
    d["emitters"][0]["cadence"]["boundaries"] = json!([]);
    let e = parse(&d)?;
    let l = &e.cadence_report().unwrap().layers[0];
    assert!(l.borrowed > 0);
    assert!(
        l.frames[10..20]
            .iter()
            .any(|f| f.before == 0 && f.after >= 3)
    );
    for tick in 0..40 {
        let sites = e.frame(tick)?;
        if sites.is_empty() {
            continue;
        }
        assert!(sites.iter().any(|p| p.position[0] == 0.));
        assert!(sites.iter().any(|p| p.position[0] == 1.));
    }
    d["emitters"][0]["cadence"]["pins"] = json!([[0., 1.]]);
    let pinned = parse(&d)?;
    assert_eq!(pinned.cadence_report().unwrap().layers[0].borrowed, 0);
    for t in 0..40 {
        assert_eq!(split.frame(t)?, pinned.frame(t)?);
    }
    Ok(())
}

#[test]
fn projections_follow_world_motion_and_calibration() -> Result<()> {
    let mut d = line(5);
    d["emitters"][0]["cadence"]["forecast"] = json!(1);
    let single = parse(&d)?;
    let trace = &single.cadence_report().unwrap().layers[0]
        .contour
        .as_ref()
        .unwrap()
        .frames;
    assert_eq!(trace[2].before.gap, [1.; 4]);
    assert_eq!(
        trace[1].before.gap[2], 0.,
        "the side view collapses the X axis"
    );
    assert!(trace[1].before.gap[0] > 0.);
    d["emitters"][0]["cadence"]["forecast"] = json!(4);
    let longer = parse(&d)?;
    assert!(
        longer.cadence_report().unwrap().layers[0]
            .contour
            .as_ref()
            .unwrap()
            .frames[2]
            .before
            .gap[0]
            < 1.
    );
    d["vision"] = json!({"calibration":{"scale":1.0,"radius":0.05,"survival":[1.,0.]}});
    let calibrated = parse(&d)?;
    assert_eq!(
        calibrated.cadence_report().unwrap().layers[0]
            .contour
            .as_ref()
            .unwrap()
            .frames[2]
            .before
            .gap,
        [1.; 4]
    );
    Ok(())
}

#[test]
fn unsupported_or_large_strokes_keep_exact_original() -> Result<()> {
    let mut d = line(129);
    for n in 0..2 {
        if n == 1 {
            d["emitters"][0]["source"] = json!({"type":"points","points":[{"position":[0,0,0]}]});
        }
        let now = parse(&d)?;
        let l = &now.cadence_report().unwrap().layers[0];
        assert!(l.contour.is_none() && !l.note.is_empty());
        let mut original = d.clone();
        original["emitters"][0]["cadence"]["mode"] = "fixed".into();
        let before = parse(&original)?;
        for t in 0..40 {
            assert_eq!(before.frame(t)?, now.frame(t)?);
        }
    }
    Ok(())
}

#[test]
fn losing_a_visible_slow_segment_vetoes_a_split() -> Result<()> {
    let d = line(5);
    let fx = parse(&d)?;
    let l = &fx.cadence_report().unwrap().layers[0];
    let trace = l.contour.as_ref().unwrap();
    assert!(trace.guarded > 0);
    assert_eq!(l.borrowed, 0);
    assert!(trace.transfers.is_empty());
    assert!(
        trace
            .frames
            .iter()
            .all(|f| f.before == f.after && f.donated == 0 && f.received == 0)
    );
    let mut old = d;
    old["emitters"][0]["cadence"]["mode"] = "fixed".into();
    let reference = parse(&old)?;
    for t in 0..40 {
        assert_eq!(reference.frame(t)?, fx.frame(t)?);
    }
    Ok(())
}

#[test]
fn view_selection_and_cyclic_history_are_repeatable() -> Result<()> {
    for view in ["balanced", "front", "side", "top", "worst"] {
        let mut d = line(9);
        d["timeline"]["loop"] = true.into();
        d["emitters"][0]["cadence"]["view"] = view.into();
        d["emitters"][0]["cadence"]["balance"] = if view == "worst" { 1. } else { 0. }.into();
        let first = parse(&d)?;
        let second = parse(&d)?;
        let report = first.cadence_report().unwrap();
        assert_eq!(
            serde_json::to_value(report)?,
            serde_json::to_value(second.cadence_report().unwrap())?
        );
        assert!(report.after.peak <= report.before.peak);
        assert_eq!(report.after.total, report.before.total);
        for t in (0..40).rev() {
            assert_eq!(first.frame(t)?, second.frame(t)?);
        }
    }
    Ok(())
}
