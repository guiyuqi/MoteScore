use anyhow::Result;
use mcfx::effect::{
    Effect,
    ride::rhythm::{self, Request},
};
use serde_json::{Value, json};
fn dragon() -> Value {
    serde_json::from_str(include_str!("../examples/win84_c.mcfx.json")).unwrap()
}
fn req() -> Request {
    Request {
        event: "splash".into(),
        ..Default::default()
    }
}
#[test]
fn reject_invalid_orders_weights_and_unmeasurable_clocks() -> Result<()> {
    let d = dragon();
    for bad in [
        json!({"occurrences":[1]}),
        json!({"occurrences":[3,2]}),
        json!({"occurrences":[1,2,2]}),
        json!({"occurrences":[1,4]}),
        json!({"preset":"custom","weights":[0.2,0.5]}),
        json!({"preset":"custom","weights":[0.1,1.,1.1]}),
        json!({"preset":"missing"}),
        json!({"event":"absent"}),
        json!({"offsets":[1000,2000]}),
    ] {
        let mut r = json!(req());
        for (k, v) in bad.as_object().unwrap() {
            r[k] = v.clone();
        }
        assert!(rhythm::windows(&d, &serde_json::from_value(r)?).is_err());
    }
    let mut r = req();
    r.offsets = vec![-6, -2];
    let no = rhythm::optimize(&d, &r)?;
    assert_eq!(no.selected, "original");
    assert!(no.candidates.iter().all(|c| !c.eligible));
    Ok(())
}
#[test]
fn read_all_three_and_preserve_protected_second_beat() -> Result<()> {
    let d = dragon();
    let f = |d: &Value| Effect::parse(&serde_json::to_vec(d).unwrap());
    let r = rhythm::optimize(
        &d,
        &Request {
            joint: true,
            ..req()
        },
    )?;
    assert_eq!(
        r.windows.iter().map(|w| w.contact).collect::<Vec<_>>(),
        [123, 183, 225]
    );
    assert_eq!(r.candidates.len(), 6);
    let a = f(&d)?;
    let b = f(&r.document)?;
    for t in 0..320 {
        let frozen = |fx: &Effect| -> Result<_> {
            Ok(fx
                .frame(t)?
                .into_iter()
                .filter(|s| s.emitter != "water" || fx.ride_plan.owns("splash", 2, t, s.index))
                .map(|s| (s.position, s.dust.scale, s.dust.color))
                .collect::<Vec<_>>())
        };
        assert_eq!(frozen(&a)?, frozen(&b)?);
    }
    for c in &r.candidates {
        if !c.eligible {
            continue;
        }
        assert_eq!(c.budget.total, 9138);
        assert!(c.budget.peak <= 45 && c.events.len() == 3);
        assert!(c.events.iter().all(|e| e.views.len() == 4));
        assert!(c.strengths.iter().all(|v| *v > 0. && *v <= 1.));
    }
    let baseline = r.candidates.iter().find(|c| c.name == "original").unwrap();
    assert!(r.candidates[0].score > baseline.score);
    assert_ne!(r.selected, "original");
    Ok(())
}
#[test]
fn constrained_contacts_can_exchange_without_stealing_their_birth() -> Result<()> {
    let mut d = dragon();
    let e = d["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["id"] == "water")
        .unwrap();
    e["schedule"]["end_tick"] = json!(207);
    let cfg = &mut d["responses"][0]["repeat"];
    cfg["edits"] = json!([]);
    cfg["total"] = json!(0);
    cfg["peak"] = json!(14);
    d["event_budget"] = json!({});
    let fx = |d: &Value| Effect::parse(&serde_json::to_vec(d).unwrap());
    let base = fx(&d)?;
    d["responses"][0]["repeat"]["shares"] = json!({"k123":0.1,"k183":1.});
    let after = fx(&d)?;
    let count = |f: &Effect, t| -> Result<usize> {
        Ok(f.frame(t)?
            .iter()
            .filter(|s| s.emitter == "water" && f.ride_plan.owns("splash", 2, t, s.index))
            .count())
    };
    for t in 0..320 {
        assert_eq!(base.frame(t)?.len(), after.frame(t)?.len())
    }
    assert_eq!(count(&base, 183)?, count(&after, 183)?);
    assert!(count(&after, 186)? > count(&base, 186)?);
    d["responses"][0]["repeat"]["edits"] = json!([{"key":"k123","locked":true}]);
    let locked = fx(&d)?;
    assert_eq!(count(&locked, 186)?, count(&base, 186)?);
    Ok(())
}
