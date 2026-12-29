//! Independent of the eight showcase schedules and the Windows client.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    cadence::screen::{Policy, Settings},
};
use serde_json::{Value, json};

fn sketch() -> Value {
    serde_json::from_str(include_str!("../examples/line75.mcfx.json")).unwrap()
}
fn compile(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}

#[test]
fn an_older_screen_needs_no_migration() -> Result<()> {
    let old = serde_json::to_value(Settings::default())?;
    for key in ["balance", "segments", "max_loss_px"] {
        assert!(old.get(key).is_none());
    }
    let mut v = sketch();
    let reference = compile(&v)?;
    let s = &mut v["emitters"][0]["cadence"]["screen"];
    s["balance"] = json!("off");
    s["segments"] = json!([{"policy":"hold","start":0,"end":240}]);
    s["max_loss_px"] = json!(0.);
    let off = compile(&v)?;
    assert_eq!(
        serde_json::to_value(reference.cadence_report())?,
        serde_json::to_value(off.cadence_report())?
    );
    for t in 0..240 {
        assert_eq!(reference.frame(t)?, off.frame(t)?);
    }
    Ok(())
}
#[test]
fn malformed_segments_never_fall_back_to_automatic() {
    for (k, q) in [
        ("balance", json!("maybe")),
        ("max_loss_px", json!(-0.1)),
        ("max_loss_px", json!(257.)),
        ("segments", json!([{"start":10,"end":10}])),
        (
            "segments",
            json!([{"start":15,"end":18},{"start":10,"end":16}]),
        ),
        ("segments", json!([{"start":210,"end":241}])),
        ("segments", json!([{"start":0,"end":15,"floor":1.1}])),
        (
            "segments",
            json!([{"start":10,"end":15,"policy":"unknown"}]),
        ),
        ("segments", json!([{"end":15,"policy":"detail"}])),
        (
            "segments",
            json!(
                (0..33)
                    .map(|i| json!({"start":i,"end":i+1}))
                    .collect::<Vec<_>>()
            ),
        ),
    ] {
        let mut v = sketch();
        let s = &mut v["emitters"][0]["cadence"]["screen"];
        s["balance"] = json!("joint");
        s[k] = q;
        assert!(compile(&v).is_err(), "{k}");
    }
}

#[test]
fn cut_blank_hold_and_reordered_ranges_survive_bake() -> Result<()> {
    let mut v = sketch();
    let c = &mut v["emitters"][0]["cadence"];
    c["boundaries"] = json!([80, 140]);
    let s = &mut c["screen"];
    s["balance"] = json!("joint");
    s["max_loss_px"] = json!(0.);
    s["segments"] = json!([{"start":141,"end":171,"policy":"hold"},
        {"start":75,"end":103,"policy":"detail","floor":1.0},{"start":103,"end":132,"policy":"motion"}]);
    s["rules"] = json!([{"start":120,"end":125,"action":"blank"}]);
    let fx = compile(&v)?;
    let r = fx.cadence_report().unwrap();
    let l = &r.layers[0];
    assert_eq!(r.before.total, r.after.total);
    assert!(r.after.peak <= r.before.peak);
    let s = l.screen.as_ref().unwrap();
    assert!(s.phases.iter().any(|p| p.policy == Policy::Hold));
    assert!(
        s.phases
            .iter()
            .any(|p| p.policy == Policy::Motion && p.manual)
    );
    let mut seen = vec![false; s.frames.len()];
    for p in &s.phases {
        assert!(p.start < p.end && (p.end <= 120 || p.start >= 125));
        for cut in [80, 140] {
            assert!(p.end <= cut || p.start >= cut);
        }
        assert!(p.mean_after <= p.mean_before + 1e-7 && p.loss_px <= 1e-6);
        assert_eq!(
            p.initial + p.received as usize,
            p.retained + p.donated as usize
        );
        assert!(p.retained as f64 + 1e-7 >= p.floor * p.initial as f64);
        for i in p.start as usize..p.end as usize {
            assert!(!seen[i]);
            seen[i] = true;
            if p.policy == Policy::Hold {
                assert_eq!(s.frames[i].added + s.frames[i].removed, 0);
                assert_eq!(l.frames[i].before, l.frames[i].after);
            }
        }
    }
    assert!(s.frames.iter().zip(seen).all(|(m, k)| m.active == k));
    Ok(())
}

#[test]
fn adaptive_replay_is_bounded_by_the_admitted_continuity_plan() -> Result<()> {
    let reference = compile(&serde_json::from_str(include_str!(
        "../examples/liu_a.mcfx.json"
    ))?)?;
    let reference = reference.cadence_report().unwrap();
    for raw in [
        include_str!("../examples/liu_b.mcfx.json"),
        include_str!("../examples/liu_c.mcfx.json"),
    ] {
        let fx = Effect::parse(raw.as_bytes())?;
        let r = fx.cadence_report().unwrap();
        assert_eq!(reference.after.total, r.after.total);
        assert!(r.after.peak <= reference.after.peak && r.after.alive <= reference.after.alive);
        let mut gained = false;
        for l in &r.layers {
            let s = l.screen.as_ref().unwrap();
            let before = reference.layer(&l.id).unwrap().screen.as_ref().unwrap();
            for p in &s.phases {
                let span = &before.frames[p.start as usize..p.end as usize];
                let mean = span.iter().map(|f| f.after).sum::<f64>() / span.len() as f64;
                assert!((p.mean_before - mean).abs() < 1e-7);
                assert!(p.mean_after <= mean + 1e-7);
                gained |= p.mean_after < mean - 1e-5;
            }
            for (a, b) in before.frames.iter().zip(&s.frames) {
                assert!(b.longest_px <= a.longest_px + 12.000001);
                assert!(a.vanished || !b.vanished);
            }
        }
        assert!(gained);
    }
    Ok(())
}
