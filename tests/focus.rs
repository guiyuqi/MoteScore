use anyhow::Result;
use mcfx::effect::{
    Effect,
    focus::{Program, Role, View, track},
};
use serde_json::{Value, json};

fn load(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
fn rings() -> Value {
    let mut d: Value = serde_json::from_str(include_str!("../examples/ring.mcfx.json")).unwrap();
    d["timeline"]["loop"] = json!(false);
    d["emitters"][0]["source"]["settings"]["count"]["const"] = json!(8);
    let mut b = d["emitters"][0].clone();
    b["id"] = json!("mist");
    d["emitters"].as_array_mut().unwrap().push(b);
    d["focus"] = json!({"history":5,"cues":[
        {"emitter":"ring","role":"subject","start":0,"end":40},
        {"emitter":"mist","role":"ambient","start":0,"end":40}
    ]});
    d
}

#[test]
fn lens_basis_and_vertical_observer_match_the_lab() {
    for (i, v) in Program::default().views.iter().enumerate() {
        let (center, k) = v.project(v.target).unwrap();
        assert!(center.iter().all(|x| x.abs() < 1e-12) && k > 0.);
        assert_eq!(v.project(v.eye), None);
        let up = if i == 3 {
            [0., 3.15, -1.]
        } else {
            [0., 4.15, 0.]
        };
        assert!(v.project(up).unwrap().0[1] > 0.);
        let right = if i == 1 {
            [0., 3.15, 1.]
        } else {
            [1., 3.15, 0.]
        };
        assert!(v.project(right).unwrap().0[0] > 0.);
    }
    let v = View {
        eye: [0., 0., 1.],
        target: [0.; 3],
        fov: 90.,
        aspect: 2.,
        ..Default::default()
    };
    let (ndc, _) = v.project([2., 1., 0.]).unwrap();
    assert!((ndc[0] - 1.).abs() < 1e-12 && (ndc[1] - 1.).abs() < 1e-12);
    assert!(v.project([0., 0., 2.]).is_none());
}
#[test]
fn invalid_lenses_cues_and_work_limits_are_rejected() {
    for (key, value) in [
        ("budget", json!(16385)),
        ("history", json!(41)),
        ("strength", json!(-0.001)),
        ("views", json!([])),
        ("views", json!([{"eye":[0.,0.,0.],"target":[0.,0.,0.]}])),
        ("cues", json!([{"emitter":"ring","end":41}])),
        ("cues", json!([{"emitter":"missing","end":20}])),
        ("cues", json!([{"emitter":"ring","point":8}])),
        ("cues", json!([{"emitter":"ring","track":0}])),
        ("cues", json!([{"emitter":"ring","point":0,"body":true}])),
        ("unexpected", json!(1)),
    ] {
        let mut d = rings();
        d["focus"][key] = value;
        assert!(load(&d).is_err(), "{key}");
    }
}
#[test]
fn duration_wrap_allow_and_native_survival_are_distinct() -> Result<()> {
    let mut d = rings();
    d["focus"]["cues"][1]["allow"] = json!(true);
    let effect = load(&d)?;
    assert!(
        effect
            .focus_report()
            .unwrap()
            .views
            .iter()
            .flatten()
            .all(|s| s.risk == 0.)
    );
    assert_eq!(effect.frame(4)?, effect.unfocused_frame(4)?);
    assert!(effect.focus_frame(0)?.iter().all(|m| m.age == 0));
    d["timeline"]["loop"] = json!(true);
    let looped = load(&d)?;
    let marks = looped.focus_frame(0)?;
    assert!(marks.iter().any(|m| m.age == 2 && m.weight == 1.));
    assert!(marks.iter().all(|m| m.age <= 5 && m.risk.len() == 4));
    d["focus"]["history"] = json!(0);
    assert!(load(&d)?.focus_frame(0)?.iter().all(|m| m.age == 0));
    Ok(())
}

#[test]
fn minimum_budget_protects_subject_and_matches_the_load_chart() -> Result<()> {
    let mut d = rings();
    d["focus"]["budget"] = json!(6);
    let e = load(&d)?;
    let r = e.focus_report().unwrap();
    assert_eq!(e.counts.peak, 8);
    assert_eq!(r.over_budget, 20);
    assert_eq!(r.removed, 160);
    assert_eq!(e.layer_profile("mist").unwrap()[0].commands, 0);
    assert_eq!(e.busiest(0), Some(("ring", 8)));
    assert_eq!(e.source_profile().unwrap()[0].commands, 8);
    for t in (0..40).rev() {
        let output = e.frame(t)?;
        let source = e.unfocused_frame(t)?;
        assert!(
            output
                .iter()
                .eq(source.iter().filter(|s| s.emitter == "ring"))
        );
        assert_eq!(
            output.len() as u64,
            e.load_profile().unwrap()[t as usize].commands
        );
    }
    d["focus"]["smart"] = json!(false);
    let manual = load(&d)?;
    assert_eq!(manual.counts.total, 320);
    assert_eq!(manual.focus_report().unwrap().over_budget, 20);
    Ok(())
}
#[test]
fn a_trail_can_yield_before_the_next_subject_arrives() -> Result<()> {
    let mut d = rings();
    d["emitters"][0]["schedule"] = json!({"type":"once","at_tick":3});
    d["emitters"][1]["schedule"] = json!({"type":"once","at_tick":0});
    d["focus"]["cues"][1]["role"] = json!("secondary");
    let ahead = load(&d)?;
    let stats = &ahead.focus_report().unwrap().before[0][3];
    assert!(stats.glow > 0. && stats.glow == stats.risk);
    assert_eq!(stats.blocker, "mist");
    assert!(ahead.focus_report().unwrap().views[0][3].risk < stats.risk);
    assert!(ahead.frame(0)?[0].dust.scale < ahead.unfocused_frame(0)?[0].dust.scale);
    d["focus"]["history"] = json!(0);
    let off = load(&d)?;
    assert_eq!(off.frame(0)?, off.unfocused_frame(0)?);
    Ok(())
}
#[test]
fn manual_curves_override_whole_layer_then_recover() -> Result<()> {
    let mut d = rings();
    d["focus"]["smart"] = json!(false);
    d["focus"]["cues"][1] =
        json!({"emitter":"mist","role":"decoration","start":2,"end":9,"fade":3,"grain":0.5});
    d["focus"]["cues"]
        .as_array_mut()
        .unwrap()
        .push(json!({"emitter":"mist","start":2,"end":9,"point":0,"role":"contour"}));
    let e = load(&d)?;
    let size = |t| e.frame(t).unwrap()[9].dust.scale;
    assert_eq!(size(0), size(10));
    assert!(size(0) > size(2) && size(2) > size(4) && size(2) == size(8));
    assert!(
        e.focus_frame(4)?
            .iter()
            .any(|m| m.role == Some(Role::Contour) && m.age == 0 && m.scale == size(0))
    );
    Ok(())
}
#[test]
fn three_pearl_editions_preserve_birth_identity_and_selected_trajectory() -> Result<()> {
    let src = Effect::parse(include_bytes!("../examples/orbs.mcfx.json"))?;
    let a = Effect::parse(include_bytes!("../examples/mz_a.mcfx.json"))?;
    let b = Effect::parse(include_bytes!("../examples/mz_b.mcfx.json"))?;
    let c = Effect::parse(include_bytes!("../examples/mingzhu.mcfx.json"))?;
    assert_eq!(
        [a.counts.total, b.counts.total, c.counts.total],
        [18606, 18606, 18534]
    );
    for t in 0..260 {
        let before = src.frame(t)?;
        let manual = b.frame(t)?;
        let smart = c.frame(t)?;
        assert_eq!(before, a.frame(t)?);
        assert_eq!(before, c.unfocused_frame(t)?);
        assert!(
            before
                .iter()
                .map(|x| (x.index, x.position))
                .eq(manual.iter().map(|x| (x.index, x.position)))
        );
        assert!(
            manual
                .iter()
                .filter(|x| track(x.index) == Some(0))
                .eq(smart.iter().filter(|x| track(x.index) == Some(0)))
        );
        let centers = |e: &Effect| {
            e.accents("skeleton_1", t)
                .unwrap()
                .members
                .iter()
                .map(|m| (m.start, m.seed, m.slot, m.pose.center))
                .collect::<Vec<_>>()
        };
        assert_eq!(centers(&a), centers(&c));
        assert_eq!(centers(&a), centers(&b));
    }
    let report = c.focus_report().unwrap();
    for i in 0..4 {
        assert!(report.views[i][141].risk <= report.before[i][141].risk);
    }
    assert!(report.views[0][141].risk < report.before[0][141].risk);
    Ok(())
}
#[test]
fn mirror_examples_stay_below_original_peak() -> Result<()> {
    for (data, peak, total) in [
        (
            &include_bytes!("../examples/xianyue.mcfx.json")[..],
            91,
            14450,
        ),
        (include_bytes!("../examples/yuebai.mcfx.json"), 24, 3666),
        (include_bytes!("../examples/lamp59.mcfx.json"), 20, 3667),
        (include_bytes!("../examples/stars59.mcfx.json"), 18, 3312),
        (include_bytes!("../examples/bird59.mcfx.json"), 31, 5258),
    ] {
        let e = Effect::parse(data)?;
        assert_eq!((e.counts.peak, e.counts.total), (peak, total));
        assert_eq!(e.focus_report().unwrap().over_budget, 0);
        let chart = e.load_profile().unwrap();
        assert_eq!(
            chart.iter().map(|x| x.commands as usize).sum::<usize>(),
            total
        );
        for (t, row) in chart.iter().enumerate() {
            assert_eq!(e.frame(t as u32)?.len(), row.commands as usize);
        }
    }
    Ok(())
}

#[test]
fn independent_protected_subjects_are_reported_without_removal() -> Result<()> {
    let mut d = rings();
    d["focus"]["cues"][1]["role"] = json!("subject");
    let e = load(&d)?;
    assert!(e.focus_report().unwrap().views[0][0].risk > 0.);
    assert_eq!(e.frame(2)?, e.unfocused_frame(2)?);
    Ok(())
}

#[test]
fn original_ordinals_survive_both_screen_and_distance_sampling() -> Result<()> {
    use mcfx::quality::{Band, Mode, Policy};
    let mut d = rings();
    d["focus"]["budget"] = json!(10);
    let mut e = load(&d)?;
    for band in [None, Some(Band::Near), Some(Band::Far)] {
        if let Some(b) = band {
            e.set_output(
                &Policy {
                    mode: Mode::Enforce,
                    ..Default::default()
                },
                b,
            )?;
        }
        let source = e.unfocused_frame(0)?;
        for (n, dot) in e.frame(0)?.iter().enumerate() {
            let birth = &source[e.original_index(0, n)];
            assert_eq!((dot.emitter, dot.position), (birth.emitter, birth.position));
        }
    }
    Ok(())
}
