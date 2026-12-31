use anyhow::Result;
use mcfx::effect::{
    Effect,
    ride::visibility::{self, Request},
};
use serde_json::{Value, json};

fn source() -> Value {
    serde_json::from_str(include_str!("../examples/fly83_c.mcfx.json")).unwrap()
}
#[test]
fn event_clock_follows_the_sweep_and_preserves_missing_offsets() -> Result<()> {
    let mut d = source();
    let mut req = Request::default();
    let first = visibility::windows(&d, &req)?;
    assert_eq!(
        (first.event.as_str(), first.target.as_str()),
        ("splash", "water")
    );
    assert_eq!((first.contact, first.start), (207, 207));
    assert_eq!(first.ticks, [201, 207, 210, 216, 225, 237]);
    for k in d["rides"][0]["keys"].as_array_mut().unwrap() {
        if k["tick"] == 207 {
            k["tick"] = json!(201);
        }
    }
    d["responses"][0]["delay"] = json!(1);
    req.offsets = vec![-202, -201, 0, 1, 118, 119];
    let moved = visibility::windows(&d, &req)?;
    assert_eq!((moved.contact, moved.start), (201, 202));
    assert_eq!(moved.ticks, [0, 201, 202, 319]);
    assert_eq!(moved.offsets, [-201, 0, 1, 118]);
    assert_eq!(moved.omitted, [-202, 119]);
    d["responses"][0]["level"] = json!(0.5);
    assert!(visibility::windows(&d, &req).is_err());
    Ok(())
}

#[test]
fn reject_ambiguous_phases_and_unknown_events() -> Result<()> {
    let d = source();
    for args in [
        json!({"event":"absent"}),
        json!({"occurrence":0}),
        json!({"occurrence":2}),
        json!({"primary":"unknown"}),
        json!({"tolerance":0.11}),
        json!({"offsets":[4,4]}),
        json!({"offsets":[3,-1]}),
        json!({"offsets":[-240]}),
        json!({"offsets":[]}),
    ] {
        let req: Request = serde_json::from_value(args)?;
        assert!(visibility::windows(&d, &req).is_err());
    }
    let mut disabled = d;
    disabled["responses"][0]["enabled"] = json!(false);
    assert!(visibility::windows(&disabled, &Request::default()).is_err());
    Ok(())
}

#[test]
fn budget_neutral_projection_is_repeatable_and_only_edits_the_target() -> Result<()> {
    let d = source();
    let req = Request::default();
    let report = visibility::optimize(&d, &req)?;
    let old = report
        .candidates
        .iter()
        .find(|c| c.name == "original")
        .unwrap();
    assert_eq!((old.budget.peak, old.budget.total), (45, 9138));
    assert!(old.budget.upper <= 488);
    assert_eq!(report.candidates.len(), 7);
    for c in &report.candidates {
        assert!(c.score.is_finite() && (0.0..=1.).contains(&c.score));
        assert!(c.eligible == c.blocked.is_empty());
        if !c.eligible {
            continue;
        }
        assert_eq!(c.views.len(), 4);
        assert!(
            c.budget.peak <= 45 && c.budget.total == 9138 && c.budget.upper <= old.budget.upper
        );
        for (v, base) in c.views.iter().zip(&old.views) {
            assert_eq!(v.frames.len(), 6);
            assert!(!v.frames[0].active);
            assert!(v.worst_tick.is_some());
            assert!(v.score + req.tolerance >= base.score);
            for (f, a) in v.frames.iter().zip(&base.frames) {
                assert!(f.score + req.tolerance >= a.score);
                assert_eq!(f.tick, a.tick);
                assert!((0.0..=1.).contains(&f.overpaint));
            }
        }
    }
    assert_eq!(report.selected, "spread");
    let top = &report.candidates[0];
    assert_eq!(top.name, report.selected);
    assert!(top.score > old.score && top.worst > old.worst);
    let candidate = |name: &str| report.candidates.iter().find(|c| c.name == name).unwrap();
    let delayed = candidate("delay");
    assert!(delayed.score > old.score && delayed.budget.peak > old.budget.peak);
    assert!(!delayed.eligible && delayed.blocked.contains(&"peak".into()));
    assert!(candidate("grain").blocked.contains(&"lifetime".into()));
    assert!(
        candidate("tilt_down")
            .blocked
            .contains(&"regression".into())
    );
    let selected = visibility::variant(&d, &req, &report.selected)?;
    assert_eq!(selected, report.document);
    let mut source = d.clone();
    let mut proposed = selected.clone();
    for doc in [&mut source, &mut proposed] {
        doc["emitters"]
            .as_array_mut()
            .unwrap()
            .retain(|e| e["id"] != "water");
    }
    assert_eq!(source, proposed);
    let a = Effect::parse(&serde_json::to_vec(&d)?)?;
    let b = Effect::parse(&serde_json::to_vec(&selected)?)?;
    let mut diff = 0;
    for t in 0..320 {
        let f = a.frame(t)?;
        let g = b.frame(t)?;
        assert_eq!(f.len(), g.len());
        for (x, y) in f.iter().zip(g) {
            if x != &y {
                assert_eq!(x.emitter, "water");
                diff += 1;
            }
        }
    }
    assert_eq!(diff, 490);
    assert!(visibility::variant(&d, &req, "unknown").is_err());
    assert!(serde_json::to_value(&report)?.get("document").is_none());
    Ok(())
}
