use anyhow::Result;
use mcfx::effect::{
    Effect,
    component::{self, trail::*},
};
use serde_json::{Value, json};
fn doc() -> Value {
    serde_json::from_slice(include_bytes!("../examples/sy92_b.mcfx.json")).unwrap()
}
fn query() -> Request {
    Request {
        member: "wingmate".into(),
        other: "swift".into(),
        tick: 33,
        start: 14,
        end: 34,
        ..Default::default()
    }
}
#[test]
fn side_history_reproduces_geometry_and_tracks_the_worst_neighbour() -> Result<()> {
    let d = doc();
    let r = inspect(&d, "swift", &query())?;
    let f = &r["focus"];
    assert!((f["total"].as_f64().unwrap() - 0.33521).abs() < 0.0001);
    assert_eq!(
        f["counts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_u64().unwrap())
            .sum::<u64>(),
        (f["area"].as_f64().unwrap() * f["total"].as_f64().unwrap()).round() as u64
    );
    assert_eq!(r["last"], 45);
    assert!(
        f["origins"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["member"] == "wingmate" && v["tick"].as_u64().unwrap() <= 30)
    );
    let mut bait = d.clone();
    bait["components"][0]["nudges"] =
        json!([{"member":"wingmate","start":14,"end":34,"offset":[0,-0.5,0]}]);
    let worse = inspect(&bait, "swift", &query())?;
    assert!(worse["focus"]["total"].as_f64() < f["total"].as_f64());
    assert!(worse["views"][1]["peak"].as_f64() > r["views"][1]["peak"].as_f64());
    assert_eq!(worse["views"][1]["peak_tick"], 37);
    Ok(())
}
#[test]
fn time_envelope_is_local_and_does_not_reschedule_births() -> Result<()> {
    let d = doc();
    let mut e = d.clone();
    e["components"][0]["nudges"] =
        json!([{"member":"wingmate","start":14,"end":34,"offset":[0,0,0.5],"pace":1.0}]);
    let a = Effect::parse(&serde_json::to_vec(&d)?)?;
    let b = Effect::parse(&serde_json::to_vec(&e)?)?;
    for t in 0..320 {
        let x = a.frame(t)?;
        let y = b.frame(t)?;
        if !(15..34).contains(&t) {
            assert_eq!(x, y);
        }
        assert_eq!(x.len(), y.len());
        assert!(
            x.iter()
                .zip(&y)
                .all(|(i, j)| i.dust == j.dust && i.index == j.index && i.emitter == j.emitter)
        );
    }
    assert_ne!(a.frame(24)?, b.frame(24)?);
    e["components"][0]["instances"][0]["locked"] = json!(true);
    assert!(validate(&e, "swift").is_err());
    let mut removed = e.clone();
    removed["components"][0]["nudges"] = json!([]);
    assert!(validate_change(&e, &removed, "swift").is_err());
    assert!(validate_change(&e, &e, "swift").is_ok());
    assert!(optimize(&e, "swift", &query()).is_err());
    e["components"][0]["nudges"][0]["enabled"] = json!(false);
    let off = Effect::parse(&serde_json::to_vec(&e)?)?;
    assert_eq!(a.frame(24)?, off.frame(24)?);
    let c = component::definitions(&e)?;
    assert_eq!(c[0].nudges.len(), 1);
    Ok(())
}
#[test]
fn local_solver_rejects_moving_the_peak_and_respects_other_cameras() -> Result<()> {
    let d = doc();
    let (r, chosen) = optimize(&d, "swift", &query())?;
    let chosen = chosen.expect("the longitudinal movement is safe");
    assert_eq!(chosen["components"][0]["nudges"][0]["member"], "wingmate");
    let a = &r["before"]["views"];
    let b = &r["after"]["views"];
    for k in 0..4 {
        for metric in ["mean", "peak", "short_mean", "short_peak"] {
            assert!(b[k][metric].as_f64() <= a[k][metric].as_f64());
        }
    }
    assert!(b[1]["peak"].as_f64() < a[1]["peak"].as_f64());
    assert!(
        r["choices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["edit"]["offset"] == json!([0.0, -0.5, 0.0]) && x["safe"] == false)
    );
    Ok(())
}
