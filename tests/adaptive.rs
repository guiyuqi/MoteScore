use anyhow::Result;
use mcfx::{
    color::Backdrop,
    effect::{
        Effect,
        cadence::screen::{
            LightAudit, LightFrame, LightView, LightWindow,
            adaptive::{Objectives, Strategy},
        },
        stroke::palette::{GradePatch, Tone},
    },
};
use serde_json::{Value, json};

#[test]
fn adaptive821_tradeoffs_and_dominance_are_distinct_from_weights() {
    let outline = Objectives {
        contour: 0.1,
        glare: 0.5,
        ..Default::default()
    };
    let glow = Objectives {
        contour: 0.5,
        glare: 0.1,
        ..Default::default()
    };
    assert!(!outline.dominates(glow) && !glow.dominates(outline));
    assert!(Strategy::Contour.cost(outline) < Strategy::Contour.cost(glow));
    assert!(Strategy::Atmosphere.cost(outline) > Strategy::Atmosphere.cost(glow));
    assert!(!outline.dominates(Objectives {
        glare: 0.5 + 1e-10,
        ..outline
    }));
    assert!(outline.dominates(Objectives {
        glare: 0.50001,
        ..outline
    }));
    for s in Strategy::ALL {
        let unity = Objectives {
            contrast: 1.,
            contour: 1.,
            glare: 1.,
            flicker: 1.,
            worst: 1.,
            restraint: 1.,
        };
        assert!((s.cost(unity) - 1.).abs() < 1e-9);
        assert_eq!(serde_json::from_value::<Strategy>(json!(s)).unwrap(), s);
    }
}

#[test]
fn adaptive821_equal_view_weight_unknown_support_and_worst_frame() {
    let camera = |name: &str, count: usize, contrast: f64| {
        let frame = LightFrame {
            tick: 1,
            support: 1.,
            contrast,
            weak: 0.2,
            hidden: 0.6,
            glare: 0.,
            jump: 0.,
            risk: 1. - contrast,
            legibility: 0.7,
            layer: "ink".into(),
        };
        let window = LightWindow {
            start: 0,
            end: 2,
            frames: 1,
            mean: frame.risk,
            contrast,
            weak: frame.weak,
            hidden: frame.hidden,
            glare: 0.,
            flicker: 0.,
            worst: frame.clone(),
        };
        LightView {
            camera: name.into(),
            summary: None,
            frames: vec![frame],
            windows: vec![window; count],
        }
    };
    let mut a = [LightAudit {
        background: Backdrop::Ink,
        span: 10,
        targets: vec!["ink".into()],
        views: vec![camera("front", 4, 0.2), camera("side", 1, 0.8)],
    }];
    let axes = Objectives::projected(&a).unwrap();
    assert!((axes.contrast - 0.5).abs() < 1e-9);
    assert!((axes.contour - 0.3).abs() < 1e-9);
    assert_eq!(axes.worst, 0.8);
    a[0].views[0].frames[0].support = 0.;
    assert!(Objectives::projected(&a).is_none());
    assert!(Objectives::projected(&[]).is_none());
}

#[test]
fn adaptive821_restraint_cost_requires_aligned_exported_slots() -> Result<()> {
    let doc: Value = serde_json::from_str(include_str!("../examples/glow82.mcfx.json"))?;
    let source = Effect::parse(&serde_json::to_vec(&doc)?)?;
    let version = GradePatch::balance_light(
        &doc,
        "echo",
        Tone {
            lightness: -0.14,
            ..Default::default()
        },
    )?;
    let changed = Effect::parse(&serde_json::to_vec(&version)?)?;
    assert_eq!(source.grade_distance(&source)?, 0.);
    let cost = source.grade_distance(&changed)?;
    assert!(cost > 0. && cost < 1.);
    assert_eq!(changed.grade_distance(&source)?, cost);
    let mut longer = doc;
    longer["timeline"]["duration_ticks"] = json!(242);
    let other = Effect::parse(&serde_json::to_vec(&longer)?)?;
    assert!(source.grade_distance(&other).is_err());
    Ok(())
}
