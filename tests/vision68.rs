//! The same world-space admissions feed the studio, pack and load charts.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    vision::{Confidence, Mode, Program},
};
use serde_json::{Value, json};

fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
fn ring() -> Value {
    let mut d: Value = serde_json::from_str(include_str!("../examples/ring.mcfx.json")).unwrap();
    d["timeline"]["loop"] = false.into();
    d["emitters"][0]["source"]["settings"]["count"]["const"] = 8.into();
    d["emitters"][0]["output"]["delta"]["const"] = json!([0., 0., 0.]);
    d["emitters"][0]["output"]["config"]["scale"]["const"] = 1.0.into();
    d
}
fn flow() -> Value {
    serde_json::from_str(include_str!("../examples/flow67.mcfx.json")).unwrap()
}

#[test]
fn natural_keeps_legacy_samples_counts_and_f6_ordinals() -> Result<()> {
    let mut d = ring();
    let original = parse(&d)?;
    assert!(original.vision_report().is_none());
    assert!(original.vision_frame(3, false).is_empty());
    d["vision"] = serde_json::to_value(Program {
        history: 64,
        ..Default::default()
    })?;
    let e = parse(&d)?;
    assert!(e.focus_report().is_none());
    let r = e.vision_report().unwrap();
    assert_eq!(
        serde_json::to_value(&r.before)?,
        serde_json::to_value(&r.after)?
    );
    assert_eq!(r.after.commands, e.counts.total);
    assert!(!r.truncated);
    assert_eq!(r.frames.len(), 104);
    for t in (0..40).rev() {
        assert_eq!(e.frame(t)?, original.frame(t)?);
        assert_eq!(
            e.load_profile().unwrap()[t as usize].alive(),
            r.frames[t as usize].after.live.round() as u64
        );
    }
    let at39 = e.vision_frame(39, false);
    assert!(at39.iter().all(|m| m.age > 0
        && m.birth + m.age == 39
        && m.confidence == Confidence::Analytic
        && m.risk.len() == 4));
    assert!(
        at39.iter()
            .any(|m| m.birth == 0 && m.weight < 0.01 && m.position[1] > m.origin[1])
    );
    assert!(!e.vision_frame(41, false).is_empty());
    assert!(e.vision_frame(104, false).is_empty());
    Ok(())
}

#[test]
fn motion_and_calibration_distinguish_probability_from_opacity() -> Result<()> {
    let mut d = ring();
    d["vision"] = json!({"history":64});
    let out = &mut d["emitters"][0]["output"];
    out["particle"] = "minecraft:end_rod".into();
    out.as_object_mut().unwrap().remove("config");
    out["count"]["const"] = 0.into();
    out["speed"]["const"] = 0.2.into();
    out["delta"]["const"] = json!([1., 0., 0.]);
    let e = parse(&d)?;
    let m = e
        .vision_frame(62, false)
        .into_iter()
        .find(|m| m.birth == 0)
        .unwrap();
    assert!(e.vision_report().unwrap().truncated);
    assert!(m.position[0] > m.origin[0] + 2. && m.position[1] < m.origin[1]);
    assert_eq!(m.weight, 10. / 12.);
    assert!(m.opacity < m.weight);
    let mut d = ring();
    d["vision"] = json!({"calibration":{"scale":1.,"radius":0.15,"survival":[1.,0.6,0.25,0.]}});
    let e = parse(&d)?;
    let m = &e.vision_frame(1, false)[0];
    assert_eq!(m.confidence, Confidence::Measured);
    assert_eq!((m.weight, m.opacity, m.radius), (0.6, 1., 0.15));
    assert!(e.vision_frame(3, false).iter().all(|m| m.birth > 0));
    d["emitters"][0]["output"]["delta"]["const"] = json!([0., 0., 0.5]);
    assert_eq!(
        parse(&d)?.vision_frame(1, false)[0].confidence,
        Confidence::Approximate
    );
    Ok(())
}

#[test]
fn mode_windows_custom_interval_and_non_dust_budget_are_real_output() -> Result<()> {
    let mut d = ring();
    d["vision"] = json!({"mode":"trail","rules":[
        {"mode":"custom","start":1,"end":12,"grain":0.4,"refresh":4},
        {"mode":"dissolve","start":12,"end":21},
        {"mode":"crisp","start":21,"end":28},
        {"mode":"natural","start":28,"protect":true},
        {"instance":"deleted","mode":"custom"}]});
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    assert_eq!(r.unmatched, [4]);
    for t in [2, 6, 10] {
        let row = e.frame(t)?;
        assert_eq!(row.len(), 8);
        assert!(row.iter().all(|s| s.dust.scale == 0.4));
        assert!(e.frame(t + 2)?.is_empty() || t == 10);
    }
    assert!(e.frame(20)?.len() < 8);
    assert!(
        e.vision_frame(22, false)
            .iter()
            .any(|m| m.mode == Mode::Crisp)
    );
    assert_eq!(e.frame(28)?, e.unfocused_frame(28)?);
    for t in 0..40 {
        let raw = e.unfocused_frame(t)?;
        let sites = e.frame(t)?;
        assert_eq!(sites.len(), r.frames[t as usize].after.commands);
        assert_eq!(
            sites.len() as u64,
            e.layer_profile("ring").unwrap()[t as usize].commands
        );
        for (i, s) in sites.iter().enumerate() {
            assert_eq!(raw[e.original_index(t, i)].position, s.position);
        }
    }
    d["vision"] = json!({"budget":24,"history":64});
    let out = &mut d["emitters"][0]["output"];
    out["particle"] = "minecraft:smoke".into();
    out.as_object_mut().unwrap().remove("config");
    out["count"]["const"] = 3.into();
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    assert!(r.before.live > 24. && r.after.live <= 24.);
    assert_eq!(e.vision_frame(0, false)[0].confidence, Confidence::Measured);
    assert_eq!(r.after.commands, e.counts.total);
    Ok(())
}

#[test]
fn protected_crossing_changes_earlier_birth_not_the_future_subject() -> Result<()> {
    let mut d = ring();
    let mut b = d["emitters"][0].clone();
    b["id"] = "subject".into();
    b["schedule"] = json!({"type":"once","at_tick":3});
    d["emitters"][0]["schedule"] = json!({"type":"once","at_tick":0});
    d["emitters"].as_array_mut().unwrap().push(b);
    d["vision"] = json!({"avoid":true,"rules":[{"emitter":"subject","protect":true}]});
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    let at = &r.frames[3];
    assert!(
        at.before
            .risk
            .iter()
            .zip(&at.after.risk)
            .any(|(a, b)| a > b)
    );
    assert_eq!(e.frame(3)?, e.unfocused_frame(3)?);
    assert_ne!(e.frame(0)?, e.unfocused_frame(0)?);
    assert_eq!(at.after.protected, 8);
    d["vision"]["budget"] = 1.into();
    let e = parse(&d)?;
    assert_eq!(e.vision_report().unwrap().after.over, 7.);
    assert_eq!(e.frame(3)?.len(), 8);
    assert!(e.frame(0)?.is_empty());
    Ok(())
}

#[test]
fn loop_counts_each_age_once_and_rejects_invalid_programs() -> Result<()> {
    let mut d = ring();
    d["timeline"] = json!({"duration_ticks":2,"loop":true});
    d["emitters"][0]["source"]["settings"]["radius"] = json!({"const":1.5});
    d["emitters"][0]["schedule"]["end_tick"] = 2.into();
    d["vision"] = json!({"history":64,"budget":12});
    let e = parse(&d)?;
    let r = e.vision_report().unwrap();
    assert!(r.after.live <= 12. && r.before.live > 12.);
    assert_eq!(r.frames.len(), 2);
    for t in 0..2 {
        let m = e.vision_frame(t, false);
        assert!(m.iter().any(|m| m.age > 2));
        assert_eq!(
            e.load_profile().unwrap()[t as usize].alive(),
            r.frames[t as usize].after.live.round() as u64
        );
    }
    for bad in [
        json!({"history":65}),
        json!({"strength":1.1}),
        json!({"grain":0.}),
        json!({"budget":16385}),
        json!({"mode":"other"}),
        json!({"refresh":0}),
        json!({"rules":[{"binding":16}]}),
        json!({"rules":[{"layer":8}]}),
        json!({"rules":[{"start":1,"end":1}]}),
        json!({"calibration":{"scale":1.,"radius":0.1,"survival":[1.,0.2,0.4,0.]}}),
    ] {
        d["vision"] = bad;
        assert!(parse(&d).is_err(), "{}", d["vision"]);
    }
    Ok(())
}

#[test]
fn flow_abc_keep_every_physical_event_and_protect_authored_clip_keys() -> Result<()> {
    let mut d = flow();
    let a = parse(&d)?;
    d["vision"] = json!({"mode":"crisp","strength":0.9,"history":36});
    let b = parse(&d)?;
    d["vision"]["avoid"] = true.into();
    let c = parse(&d)?;
    let rb = b.vision_report().unwrap();
    let rc = c.vision_report().unwrap();
    println!("A {:?}\nB {:?}\nC {:?}", rb.before, rb.after, rc.after);
    assert_eq!(a.counts.total, rb.before.commands);
    assert_eq!(b.counts.total, rb.after.commands);
    assert_eq!(c.counts.total, rc.after.commands);
    assert!(a.counts.total >= b.counts.total && b.counts.total >= c.counts.total);
    assert!(rc.after.live <= rb.after.live && rb.after.live < rb.before.live);
    assert!(rc.after.risk.iter().zip(&rb.after.risk).any(|(c, b)| c < b));
    for e in [&b, &c] {
        assert_eq!(
            serde_json::to_value(a.simulation_report())?,
            serde_json::to_value(e.simulation_report())?
        );
        for t in 0..240 {
            let raw = a.frame(t)?;
            let sites = e.frame(t)?;
            assert!(sites.len() <= raw.len());
            for (i, s) in sites.iter().enumerate() {
                let original = &raw[e.original_index(t, i)];
                assert_eq!(original.position, s.position);
                assert_eq!(original.index, s.index);
                assert!(s.dust.scale <= original.dust.scale + 1e-12);
            }
        }
    }
    let layers = &a.event_binding(0, 2).unwrap().clip.as_ref().unwrap().layers;
    let mut protected = 0;
    for inst in a
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .filter(|m| m.binding == 2 && m.emitted > 0)
    {
        for (layer, track) in layers.iter().enumerate() {
            for key in &track.keys {
                let t = inst.start + key.tick;
                let events = |before| {
                    c.vision_frame(t, before)
                        .into_iter()
                        .filter(|m| {
                            m.age == 0
                                && m.binding == Some(2)
                                && m.layer == Some(layer)
                                && m.instance == inst.key
                        })
                        .map(|m| (m.index, m.scale))
                        .collect::<Vec<_>>()
                };
                let expected = events(true);
                protected += expected.len();
                assert_eq!(expected, events(false));
            }
        }
    }
    assert!(protected > 10);
    Ok(())
}

#[test]
fn clip_filter_matches_instance_identity_not_position_in_a_queue() -> Result<()> {
    let mut d = flow();
    let key =
        d["contacts"]["simulation"]["emitters"][0]["events"][2]["score"]["edits"][0]["key"].clone();
    d["vision"] = json!({"rules":[{"binding":2,"instance":key,"layer":0,"start":180,"end":230,"mode":"custom","grain":0.5,"refresh":1}]});
    let e = parse(&d)?;
    assert!(e.vision_report().unwrap().unmatched.is_empty());
    let mut changed = 0;
    for t in 180..230 {
        let before = e.vision_frame(t, true);
        let after = e.vision_frame(t, false);
        for (b, a) in before
            .iter()
            .zip(after.iter())
            .filter(|(_, a)| a.age == 0 && a.binding == Some(2))
        {
            if a.scale != b.scale {
                assert_eq!(a.instance, key.as_str().unwrap());
                assert_eq!(a.layer, Some(0));
                assert_eq!(a.mode, Mode::Custom);
                changed += 1;
            }
        }
    }
    assert!(changed > 0);
    Ok(())
}
