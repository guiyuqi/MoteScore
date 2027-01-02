use anyhow::Result;
use mcfx::effect::{
    Effect,
    component::{self as c, Timing},
    ride::edit,
};
use serde_json::{Value as V, json};
fn demo() -> V {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"demo",
 "timeline":{"duration_ticks":48,"loop":false},
 "emitters":[{"id":"tip","source":{"type":"generator","kind":"ring","settings":{"count":{"const":8},"radius":{"const":1.}}},
 "schedule":{"type":"repeating","start_tick":1,"end_tick":12,"interval_ticks":3},
 "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.6,0.2]},"scale":{"keyframes":[{"tick":0,"value":0.2},{"tick":11,"value":1.3}]}}}}],
 "components":[{"id":"petal","layers":["tip"],"instances":[{"id":"mid","offset":[3.,0.,0.]},{"id":"far","offset":[6.,0.,0.]}]}]})
}
fn fx(d: &V) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn ticks(f: &Effect, id: &str) -> Vec<u32> {
    (0..f.load_profile().unwrap().len() as u32)
        .filter(|&t| f.frame(t).unwrap().iter().any(|s| s.emitter == id))
        .collect()
}
#[test]
fn local_time_repeats_and_holds_do_not_drop_sparse_births() -> Result<()> {
    let d = edit::apply(
        &demo(),
        serde_json::from_value(json!([
 {"op":"component_timing","id":"petal","copy":"mid","timing":{"from":1,"to":11,"start":5,"speed":1.5,"repeat":2}},
 {"op":"component_timing","id":"petal","copy":"far","timing":{"from":1,"to":11,"start":2,"hold_in":3,"hold_out":3}}]))?,
    )?;
    let f = fx(&d)?;
    assert_eq!(ticks(&f, "mid_tip"), [5, 7, 9, 11, 12, 14, 16, 18]);
    assert_eq!(ticks(&f, "far_tip"), [2, 5, 8, 11, 14, 17]);
    assert_eq!(f.counts.total, 144);
    for t in 0..f.load_profile().unwrap().len() as u32 {
        assert_eq!(
            f.frame(t)?.len() as u64,
            f.load_profile().unwrap()[t as usize].commands
        );
    }
    assert_eq!(
        f.frame(5)?
            .iter()
            .find(|s| s.emitter == "mid_tip")
            .unwrap()
            .dust
            .scale,
        f.frame(1)?[0].dust.scale
    );
    Ok(())
}
#[test]
fn propagation_preserves_pins_and_rejects_overflow() -> Result<()> {
    let mut d = demo();
    c::edit(&mut d, "petal", "mid", Some(json!({"locked":true})))?;
    c::sequence(
        &mut d,
        "petal",
        &json!({"kind":"wave","step":2.05,"snap":3}),
    )?;
    let f = fx(&d)?;
    assert_eq!(ticks(&f, "mid_tip"), [1, 4, 7, 10]);
    assert_eq!(ticks(&f, "far_tip"), [13, 16, 19, 22]);
    let before = d.clone();
    assert!(c::sequence(&mut d, "petal", &json!({"kind":"order","step":90})).is_err());
    assert_eq!(d, before);
    assert!(c::set_timing(&mut d, "petal", Some("mid"), Timing::default()).is_err());
    c::set_timing(
        &mut d,
        "petal",
        None,
        Timing {
            start: 45,
            ..Timing::default()
        },
    )?;
    assert!(fx(&d).is_err());
    Ok(())
}
#[test]
fn scatter_and_path_are_reproducible() -> Result<()> {
    for kind in [
        "path", "scatter", "order", "sync", "radial", "wave", "converge",
    ] {
        let mut doc = demo();
        let plan = json!({"kind":kind,"step":2,"seed":532});
        c::sequence(&mut doc, "petal", &plan)?;
        let once = doc.clone();
        c::sequence(&mut doc, "petal", &plan)?;
        assert_eq!(once, doc);
        assert_eq!(fx(&doc)?.counts.total, 96);
    }
    Ok(())
}
#[test]
fn dandelions_keep_global_wind_and_costs() -> Result<()> {
    let mut d: V = serde_json::from_slice(include_bytes!("../examples/puff88.mcfx.json"))?;
    let original = fx(&d)?;
    for (step, delay) in [(3.15, 18), (4.2, 24)] {
        c::sequence(
            &mut d,
            "flower",
            &json!({"kind":"wave","step":step,"snap":3}),
        )?;
        let f = fx(&d)?;
        assert_eq!((f.counts.peak, f.counts.total), (45, 9138));
        assert!(f.lifetime_range().unwrap().upper <= 488);
        assert_eq!(*ticks(&f, "east_stem").first().unwrap(), 10 + delay);
        for t in [153, 156, 171, 189] {
            let pos = |fx: &Effect| {
                fx.frame(t)
                    .unwrap()
                    .into_iter()
                    .find(|p| p.emitter == "east_sail")
                    .unwrap()
                    .position
            };
            assert_eq!(pos(&f), pos(&original));
        }
    }
    Ok(())
}
#[test]
fn local_time_moves_contacts_but_never_sweeps_a_loop_jump() -> Result<()> {
    let mut d = demo();
    d["components"][0]["layers"] = json!(["tip", "wave"]);
    d["components"][0]["instances"] = json!([]);
    let mut wave = d["emitters"][0].clone();
    wave["id"] = json!("wave");
    wave["schedule"] = json!({"type":"once","at_tick":0});
    d["emitters"].as_array_mut().unwrap().push(wave);
    d["rides"] = json!([{"id":"fall","keys":[{"tick":0,"value":[0,2,0]},{"tick":10,"value":[0,-2,0]}],"members":[{"layer":"tip"}]}]);
    d["responses"] =
        json!([{"id":"touch","source":"fall","target":"wave","at":0,"anchor":[0,0,0]}]);
    c::set_timing(
        &mut d,
        "petal",
        None,
        Timing {
            start: 9,
            to: Some(12),
            repeat: 2,
            ..Default::default()
        },
    )?;
    let f = fx(&d)?;
    let q = &f.ride_plan.cues[0];
    assert_eq!((q.detected, q.start), (2, Some(14)));
    assert_eq!(ticks(&f, "wave"), [14]);
    d["responses"][0]["kind"] = json!("leave");
    assert_eq!(fx(&d)?.ride_plan.cues[0].detected, 0);
    Ok(())
}

#[test]
fn stagger_optimizer_and_shortcut_are_non_destructive() -> Result<()> {
    let mut d = demo();
    let (report, winner) = c::fit_stagger(&d, "petal", 6)?;
    assert_eq!(report["before"]["peak"], 24);
    let winner = winner.unwrap();
    let f = fx(&winner)?;
    assert!(f.counts.peak < 24);
    assert_eq!(f.counts.total, 96);
    assert_eq!(demo(), d);
    d["timeline"]["duration_ticks"] = json!(12);
    c::sequence(
        &mut d,
        "petal",
        &json!({"kind":"order","step":6,"extend":true}),
    )?;
    assert_eq!(d["timeline"]["duration_ticks"], 24);
    assert_eq!(ticks(&fx(&d)?, "far_tip"), [13, 16, 19, 22]);
    Ok(())
}

#[test]
fn validate_local_overrides_even_when_hidden() -> Result<()> {
    let mut d: V = serde_json::from_str(include_str!("../examples/puff88.mcfx.json"))?;
    d["components"][0]["instances"][0]["enabled"] = json!(false);
    for pins in [
        json!({"other":[0.2]}),
        json!({"stem":[]}),
        json!({"stem":[0.4,0.3]}),
        json!({"stem":[-0.1]}),
        json!({"stem":[0.5,0.5]}),
        json!({"stem":(0..64).map(|t|t as f64/64.).collect::<Vec<_>>()}),
    ] {
        d["components"][0]["instances"][0]["pins"] = pins;
        assert!(fx(&d).is_err());
    }
    d["components"][0]["instances"][0]["pins"] = json!({"stem":[0.5]});
    d["components"][0]["instances"][0]["timing"] = json!({"speed":0});
    assert!(fx(&d).is_err());
    d["components"][0]["instances"][0]["timing"] = json!({});
    fx(&d)?;
    Ok(())
}

#[test]
fn asset_keeps_source_time_without_inheriting_sibling_clocks() -> Result<()> {
    let mut original = demo();
    let time = Timing {
        start: 4,
        from: 1,
        to: Some(14),
        ..Default::default()
    };
    c::set_timing(&mut original, "petal", None, time)?;
    c::set_timing(
        &mut original,
        "petal",
        Some("far"),
        Timing { start: 11, ..time },
    )?;
    let asset = c::snapshot(&original, "petal")?;
    assert!(asset.get("instances").is_none());
    let mut target = demo();
    c::install(&mut target, "ivory", &asset)?;
    assert_eq!(ticks(&fx(&target)?, "ivory_tip"), [4, 7, 10, 13]);
    let before = target.clone();
    let mut bad = asset;
    bad["timing"]["from"] = json!(17);
    assert!(c::install(&mut target, "late", &bad).is_err());
    assert_eq!(target, before);
    Ok(())
}
