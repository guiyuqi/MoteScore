use anyhow::Result;
use mcfx::effect::{Effect, component::fit_stagger};
use serde_json::{Value, json};

fn document() -> Value {
    json!({
        "format":"mc-particle-effect", "id":"clock", "schema_version":1, "minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":48,"loop":false},
        "emitters":[{
            "id":"tip",
            "source":{"type":"generator","kind":"ring","settings":{"count":{"const":8},"radius":{"const":1.}}},
            "schedule":{"type":"once","at_tick":0},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"const":1.}}}
        }],
        "components":[{"id":"petal","layers":["tip"]}]
    })
}

fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}

#[test]
fn large_native_batches_keep_exact_stagger_costs() -> Result<()> {
    let mut doc = document();
    doc["components"][0]["instances"] = json!([{"id":"east"}]);
    let (small, _) = fit_stagger(&doc, "petal", 1)?;
    assert_eq!(small["before"]["energy"], 256);
    // Two eight-point bursts, with no expansion of the native particle count.
    doc["emitters"][0]["output"]["count"] = json!({"const":1_000_000_000});
    let (report, winner) = fit_stagger(&doc, "petal", 1)?;
    assert_eq!(report["before"]["energy"], "256000000000000000000");
    assert_eq!(report["after"]["energy"], "128000000000000000000");
    assert_eq!(
        report["trials"][0]["cost"]["energy"],
        report["after"]["energy"]
    );
    let fx = parse(&winner.unwrap())?;
    assert_eq!((fx.counts.peak, fx.counts.total), (8, 16));
    Ok(())
}

fn arrival() -> Value {
    let mut doc = document();
    let mut wave = doc["emitters"][0].clone();
    wave["id"] = json!("wave");
    doc["emitters"].as_array_mut().unwrap().push(wave);
    doc["components"][0]["layers"] = json!(["tip", "wave"]);
    doc["rides"] = json!([{"id":"line","keys":[
        {"tick":0,"value":[0,0,0]},
        {"tick":7,"value":[7,0,0]},
        {"tick":10,"value":[7,0,0]}
    ],"members":[{"layer":"tip"}]}]);
    doc["responses"] = json!([{"id":"hit","source":"line","target":"wave","kind":"arrive",
        "at":0,"anchor":[0,0,0]}]);
    doc
}

#[test]
fn arrival_precedes_end_in_every_delayed_cycle() -> Result<()> {
    let mut doc = arrival();
    doc["components"][0]["timing"] =
        json!({"start":12,"to":12,"repeat":2,"hold_in":2,"hold_out":3});
    for (kind, first) in [("arrive", 21), ("end", 24)] {
        doc["responses"][0]["kind"] = json!(kind);
        for occurrence in 0..2 {
            doc["responses"][0]["occurrence"] = json!(occurrence);
            let fx = parse(&doc)?;
            let cue = &fx.ride_plan.cues[0];
            let tick = first + 12 * occurrence;
            assert_eq!((cue.detected, cue.start), (2, Some(tick)));
            assert_eq!(cue.contact.unwrap().position, [7., 0., 0.]);
            assert_eq!(fx.frame(tick)?.len(), 8);
            assert_eq!(fx.counts.total, 24);
        }
    }
    Ok(())
}

#[test]
fn fast_key_uses_its_own_half_open_source_window() -> Result<()> {
    let mut doc = arrival();
    doc["components"][0]["timing"] = json!({"start":4,"speed":2.});
    doc["responses"][0]["from"] = json!(7);
    doc["responses"][0]["until"] = json!(8);
    assert_eq!(parse(&doc)?.ride_plan.cues[0].start, Some(7));
    doc["responses"][0]["from"] = json!(6);
    doc["responses"][0]["until"] = json!(7);
    assert_eq!(parse(&doc)?.ride_plan.cues[0].detected, 0);
    Ok(())
}

#[test]
fn timed_decorations_cannot_fund_stays_or_secondary_births() -> Result<()> {
    let mut doc: Value = serde_json::from_slice(include_bytes!("../examples/rain.mcfx.json"))?;
    doc["components"] = json!([{"id":"stars","layers":["points_1"]}]);
    let original = parse(&doc)?;
    assert_eq!((original.counts.peak, original.counts.total), (351, 31484));
    assert!(original.can_lend("points_1"));

    doc["components"][0]["timing"] = json!({"start":1});
    let err = parse(&doc).err().expect("timed stay donor");
    assert!(err.to_string().contains("接力来源 points_1"));

    doc["components"][0] = json!({"id":"stars","layers":["points_1"],
        "instances":[{"id":"echo","timing":{"start":1}}]});
    let with_copy = parse(&doc)?;
    assert!(!with_copy.can_lend("echo_points_1"));
    assert_eq!(with_copy.stay_transfer("echo_points_1", 68), Some((0, 0)));
    assert_eq!(with_copy.stay_transfer("echo_points_1", 69), Some((0, 64)));
    doc["emitters"][0]["emission"]["events"]["donor"] = json!("echo_points_1");
    let err = parse(&doc).err().expect("timed secondary donor");
    assert!(err.to_string().contains("二次发射的预算来源 echo_points_1"));
    Ok(())
}
