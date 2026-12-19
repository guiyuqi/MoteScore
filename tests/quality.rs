use anyhow::Result;
use mcfx::{
    effect::Effect,
    pack::{compile, compile_with},
    quality::{Band, Mode, Policy, Quality, sidecar, totals},
};
use serde_json::{Value, json};
use std::path::Path;
const ABYSS: &[u8] = include_bytes!("../examples/abyss.mcfx.json");
const PROFILE: &[u8] = include_bytes!("../examples/profiles/abyss.budget.json");
const RING: &[u8] = include_bytes!("../examples/ring.mcfx.json");
const BURST: &[u8] = include_bytes!("../examples/burst.mcfx.json");
fn strict() -> Policy {
    Policy {
        mode: Mode::Enforce,
        quality: Quality::High,
        ..Policy::default()
    }
}

#[test]
fn ring_is_evenly_stratified_and_setting_is_reversible() -> Result<()> {
    let mut e = Effect::parse(RING)?;
    let ids = |e: &Effect| {
        e.frame(0)
            .unwrap()
            .iter()
            .map(|s| s.index)
            .collect::<Vec<_>>()
    };
    let original = ids(&e);
    let mut p = strict();
    p.commands = 8;
    e.set_output(&p, Band::Near)?;
    assert_eq!(ids(&e), vec![4, 12, 20, 28, 36, 44, 52, 60]);
    assert_eq!(e.load_profile().unwrap()[0].commands, 8);
    assert_eq!(e.source_profile().unwrap()[0].commands, 64);
    e.set_output(&Policy::default(), Band::Culled)?;
    assert_eq!(ids(&e), original);
    assert_eq!(compile(RING, "fxring")?.stats["budget_mode"], "report_only");
    Ok(())
}

#[test]
fn quality_tiers_are_ordered_even_with_large_caps() -> Result<()> {
    let mut p = strict();
    p.culling.enabled = false;
    for (q, n) in [
        (Quality::High, 64),
        (Quality::Balanced, 45),
        (Quality::Economy, 26),
    ] {
        p.quality = q;
        let mut e = Effect::parse(RING)?;
        e.set_output(&p, Band::Culled)?;
        assert_eq!(e.frame(0)?.len(), n);
        assert_eq!(compile_with(RING, "x", &p)?.stats["peak_sites"], n);
    }
    Ok(())
}
#[test]
fn atomic_spray_and_zero_count_direction_obey_both_limits() -> Result<()> {
    let mut p = strict();
    p.requested = 127;
    let mut e = Effect::parse(BURST)?;
    e.set_output(&p, Band::Near)?;
    assert!(!e.frame(18)?.iter().any(|s| s.dust.count == 128));
    assert_eq!(e.frame(0)?.len(), 127);
    assert!(e.frame(0)?.iter().any(|s| s.dust.count == 0));
    p.weights.insert("spark".into(), 4);
    p.requested = 128;
    e.set_output(&p, Band::Near)?;
    assert_eq!(e.frame(18)?.len(), 1);
    assert_eq!(e.frame(18)?[0].dust.count, 128);
    assert_eq!(e.load_profile().unwrap()[18].requested, 128);
    let stats = compile_with(BURST, "fxburst", &p)?.stats;
    assert_eq!(stats["peak_requested"], 128);
    assert!(stats["dropped_sites"].as_u64().unwrap() > 0);
    Ok(())
}

#[test]
fn nested_distance_masks_and_layers_match_compiled_frames() -> Result<()> {
    let p = Policy::parse(PROFILE)?;
    let mut e = Effect::parse(ABYSS)?;
    let a = compile_with(ABYSS, "fxabyssq", &p)?;
    assert_eq!(a.stats["before"]["peak_sites"], 698);
    assert!(
        a.stats["dispatch_checks_per_instance_tick"]
            .as_u64()
            .unwrap()
            < 32
    );
    let mut prior = vec![vec![]; 160];
    for (band, key) in [
        (Band::Near, "near"),
        (Band::Middle, "middle"),
        (Band::Far, "far"),
    ] {
        e.set_output(&p, band)?;
        let stats = &a.stats["tiers"][key];
        let total = totals(e.load_profile().unwrap());
        assert_eq!(stats["particle_commands"], total["particle_commands"]);
        assert_eq!(
            stats["viewer_estimate"]["peak_expected_demand"],
            total["peak_expected_demand"]
        );
        for (i, load) in e.load_profile().unwrap().iter().enumerate() {
            let frame = e.frame(i as u32)?;
            let mut ids = vec![];
            let mut prev = None;
            for (j, s) in frame.iter().enumerate() {
                let ix = e.original_index(i as u32, j);
                assert!(band == Band::Near || prior[i].binary_search(&ix).is_ok());
                if prev != Some(s.emitter) {
                    let n = e.layer_profile(s.emitter).unwrap()[i].commands;
                    assert_eq!(
                        n,
                        frame.iter().filter(|v| s.emitter == v.emitter).count() as u64
                    );
                }
                prev = Some(s.emitter);
                ids.push(ix);
            }
            prior[i] = ids;
            assert_eq!(load.commands, frame.len() as u64);
            assert!(frame.len() <= 420 && load.requested <= 640);
        }
    }
    e.set_output(&p, Band::Culled)?;
    assert_eq!(totals(e.load_profile().unwrap())["particle_commands"], 0);
    assert!(e.frame(76)?.is_empty());
    Ok(())
}
#[test]
fn stagger_is_a_phase_offset_for_loops_and_a_delay_for_one_shots() -> Result<()> {
    let e = Effect::parse(RING)?;
    let x = e.predict(4, 0)?;
    let y = e.predict(4, 1)?;
    assert_eq!(x[0].commands, 256);
    assert_eq!(y[0].commands, 128);
    assert_eq!(y[1].commands, 128);
    assert_eq!(x[0].upper(), e.load_profile().unwrap()[0].upper() * 4);
    let mut d: Value = serde_json::from_slice(RING)?;
    d["timeline"]["loop"] = json!(false);
    let e = Effect::parse(&serde_json::to_vec(&d)?)?;
    let z = e.predict(2, 50)?;
    assert_eq!(z[0].commands, 64);
    assert_eq!(z[40].commands, 0);
    assert_eq!(z[50].commands, 64);
    assert!(z[90].alive() > 0);
    assert_eq!(z.last().unwrap().alive(), 0);
    assert!(e.predict(65, 0).is_err() && e.predict(0, 1).is_err());
    Ok(())
}
#[test]
fn sidecars_are_strict_and_boundaries_are_inclusive() -> Result<()> {
    let p = Policy::parse(PROFILE)?;
    assert_eq!(p.band(None), Band::Culled);
    for (d, b) in [
        (12., Band::Near),
        (12.1, Band::Middle),
        (20., Band::Middle),
        (28., Band::Far),
        (28.1, Band::Culled),
    ] {
        assert_eq!(p.band(Some(d)), b);
    }
    assert_eq!(
        sidecar(Path::new("folder/a-001.mcfx.json")),
        Path::new("folder/a-001.budget.json")
    );
    for (at, v) in [
        ("/culling/near", json!(21)),
        ("/commands", json!(0)),
        ("/weights/iris", json!(9)),
        ("/mode", json!("auto")),
    ] {
        let mut bad: Value = serde_json::from_slice(PROFILE)?;
        *bad.pointer_mut(at).unwrap() = v;
        assert!(Policy::parse(&serde_json::to_vec(&bad)?).is_err());
    }
    Ok(())
}
#[test]
fn optional_enforcement_can_rescue_large_combined_frames() -> Result<()> {
    let mut d: Value = serde_json::from_slice(RING)?;
    d["emitters"][0]["source"]["settings"]["count"]["const"] = json!(10000);
    let mut b = d["emitters"][0].clone();
    b["id"] = json!("other");
    d["emitters"].as_array_mut().unwrap().push(b);
    let bytes = serde_json::to_vec(&d)?;
    assert!(compile(&bytes, "fx").is_err());
    let mut p = strict();
    p.commands = 90;
    p.weights.insert("other".into(), 4);
    let mut e = Effect::parse(&bytes)?;
    e.set_output(&p, Band::Near)?;
    assert_eq!(e.frame(0)?.len(), 90);
    assert_eq!(e.layer_profile("other").unwrap()[0].commands, 60);
    assert_eq!(compile_with(&bytes, "fx", &p)?.stats["peak_sites"], 90);
    Ok(())
}

#[test]
fn spacing_search_minimizes_commands_within_first_cycle() -> Result<()> {
    let mut e = Effect::parse(ABYSS)?;
    e.set_output(&Policy::parse(PROFILE)?, Band::Near)?;
    let t = e.recommend_spacing(4)?;
    assert!(t <= 53);
    let cost = |gap| {
        let s = totals(&e.predict(4, gap).unwrap());
        (
            s["peak_sites"].as_u64().unwrap(),
            s["peak_requested"].as_u64().unwrap(),
            s["peak_per_queue"].as_u64().unwrap(),
            gap,
        )
    };
    assert_eq!(cost(t), (0..=53).map(cost).min().unwrap());
    assert!(cost(t).0 < cost(0).0);
    assert!(e.recommend_spacing(0).is_err());
    let mut d: Value = serde_json::from_slice(RING)?;
    d["timeline"]["loop"] = json!(false);
    let once = Effect::parse(&serde_json::to_vec(&d)?)?;
    assert_eq!(once.recommend_spacing(1)?, 0);
    assert_eq!(once.recommend_spacing(2)? % 2, 1);
    Ok(())
}
