use anyhow::Result;
use mcfx::effect::{Effect, ride::visibility::risk::*};
use serde_json::{Value, json};
const SOURCE: &[u8] = include_bytes!("../examples/share86.mcfx.json");
fn opts() -> Result<Options> {
    let ledger: Value = serde_json::from_str(include_str!("../docs/playback-0860.json"))?;
    let alert = &ledger["overruns"][0];
    assert_eq!(alert["id"], "share86");
    assert_eq!(alert["limit"], 54);
    Ok(serde_json::from_value(
        json!({"observations":[{"tick":alert["t"],"alive":alert["peak"]}]}),
    )?)
}
#[test]
fn reproduce_local_warning_and_preserve_subject() -> Result<()> {
    let doc: Value = serde_json::from_slice(SOURCE)?;
    let o = opts()?;
    let r = optimize(&doc, &o)?;
    let a = &r.before;
    let b = &r.after;
    assert_eq!(a.limit, 54);
    assert_eq!(a.ticks[105].observed, Some(55));
    assert!(a.ticks[105].guarded >= 57);
    assert_eq!(r.phases.len(), 3 * 2 * 4 * 5);
    assert!(r.eligible);
    assert_eq!(r.selected.as_ref().unwrap().event, "foam");
    assert!(b.ticks[105].guarded < a.ticks[105].guarded);
    assert_eq!(a.ticks[105].margin, b.ticks[105].margin);
    assert_eq!(b.ticks[105].observed, None);
    assert!(b.observations.is_empty());
    assert!(
        a.ticks
            .iter()
            .zip(&b.ticks)
            .all(|(p, q)| p.births == q.births && p.guarded >= q.guarded)
    );
    assert_eq!(r.document["responses"][0], doc["responses"][0]);
    assert!(r.phases.iter().all(|p| !p.regression));
    Ok(())
}
#[test]
fn aligned_draws_honor_seed_tail_and_input_limits() -> Result<()> {
    let fx = Effect::parse(SOURCE)?;
    let mut o = opts()?;
    o.observations.push(Observation {
        tick: 105,
        alive: 46,
    });
    let a = forecast(&fx, &o)?;
    assert_eq!(a, forecast(&fx, &o)?);
    assert_eq!(a.ticks.len(), 400);
    assert_eq!(a.observations, o.observations);
    assert_eq!(a.ticks[104].observed, None);
    assert_eq!(a.ticks[105].observed, Some(55));
    assert!(a.ticks[240..].iter().all(|p| p.births == 0));
    assert_eq!(a.ticks.last().unwrap().median, 0);
    assert!(
        a.ticks
            .iter()
            .all(|p| p.p95 >= p.median && p.guarded >= p.p95 && p.guarded >= p.late)
    );
    o.seed += 1;
    assert_ne!(a.ticks, forecast(&fx, &o)?.ticks);
    o.rounds = 1;
    assert!(forecast(&fx, &o).is_err());
    o.rounds = 16;
    o.observations[0].tick = 400;
    assert!(forecast(&fx, &o).is_err());
    assert!(serde_json::from_value::<Options>(json!({"limti":5})).is_err());
    assert!(
        serde_json::from_value::<Observation>(json!({"tick":0,"alive":2,"view":"top"})).is_err()
    );
    Ok(())
}
#[test]
fn detect_lost_detail_per_hit_per_phase() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(SOURCE)?;
    doc["responses"][1]["repeat"]["looks"]["k90"] = json!({"grain":0.1});
    let a = Effect::parse(SOURCE)?;
    let b = Effect::parse(&serde_json::to_vec(&doc)?)?;
    let p = compare(&a, &b)?;
    assert!(
        p.iter()
            .any(|x| x.event == "foam" && x.key == "k90" && x.regression)
    );
    assert!(
        p.iter()
            .filter(|x| x.event == "foam" && x.key == "k90")
            .count()
            == 20
    );
    assert!(
        p.iter()
            .filter(|x| x.event == "foam" && x.key != "k90")
            .all(|x| !x.regression)
    );
    Ok(())
}

#[test]
fn locked_details_and_low_demand_stay_unchanged() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(SOURCE)?;
    let safe = optimize(
        &doc,
        &Options {
            limit: 200,
            ..Default::default()
        },
    )?;
    assert!(!safe.eligible && safe.selected.is_none());
    assert_eq!(safe.document, doc);
    let fx = Effect::parse(SOURCE)?;
    doc["response_clips"][0]["edits"] = json!(
        fx.ride_plan
            .instances
            .iter()
            .filter(|i| i.event == "foam")
            .map(|i| json!({"key":i.key,"locked":true}))
            .collect::<Vec<_>>()
    );
    let locked = optimize(&doc, &opts()?)?;
    assert!(!locked.eligible && locked.selected.is_none());
    assert!(locked.before.risk_ticks > 0);
    assert_eq!(locked.document, doc);
    Ok(())
}

#[test]
fn loop_warmup_and_dust_minimum_age_are_accounted_once() -> Result<()> {
    let mut doc = json!({
        "format":"mc-particle-effect","id":"tiny","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"loop":true,"duration_ticks":3},
        "emitters":[{"id":"dust","source":{"type":"points","points":[{"position":[0,0,0]}]},
          "schedule":{"type":"repeating","start_tick":0,"end_tick":3,"interval_ticks":1},
          "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,0,0]},"scale":{"const":0.01}}}}]
    });
    let parse = |d: &Value| Effect::parse(&serde_json::to_vec(d)?);
    let a = forecast(&parse(&doc)?, &Options::default())?;
    assert_eq!(a.ticks.len(), 3);
    assert!(
        a.ticks
            .iter()
            .all(|p| p.births == 1 && p.p95 == 2 && p.late == 3)
    );
    doc["timeline"]["loop"] = json!(false);
    let b = forecast(&parse(&doc)?, &Options::default())?;
    assert_eq!(b.ticks[0].p95, 1);
    assert_eq!(b.ticks[3].p95, 1);
    assert_eq!(b.ticks[4].p95, 0);
    Ok(())
}
