use anyhow::Result;
use mcfx::effect::{
    Effect,
    cadence::isolation::{compare, lock, unlock},
    ride::visibility::phase,
};
use mcfx::pack::hash;
use serde_json::{Value, json};

fn sample() -> Value {
    json!({"format":"mc-particle-effect","id":"group","schema_version":1,"minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"stem","schedule":{"type":"repeating","start_tick":1,"end_tick":40,"interval_ticks":3},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":0.8}}},
        "cadence":{"mode":"uniform","contour":0.3,"window":39,"alive_limit":488},
        "source":{"type":"generator","kind":"ink_stroke","settings":{"points":[[-1,2,0],[1,4,1]],"count":9,"temporal":{"mode":"interleave"}}}}]})
}
fn group() -> Value {
    let mut d = sample();
    d["components"] = json!([{"id":"motif","layers":["stem"],"instances":[
        {"id":"mid","offset":[2,0,0]},
        {"id":"east","offset":[3,0,0]}]}]);
    d
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn same_layer(a: &Effect, b: &Effect, id: &str) -> Result<()> {
    for t in (0..a.load_profile().unwrap().len() as u32).rev() {
        let first = a
            .frame(t)?
            .into_iter()
            .filter(|s| s.emitter == id)
            .collect::<Vec<_>>();
        let second = b
            .frame(t)?
            .into_iter()
            .filter(|s| s.emitter == id)
            .collect::<Vec<_>>();
        assert_eq!(first, second, "{id} {t}");
    }
    Ok(())
}

#[test]
fn floor_and_reserve_are_independent_and_account_for_every_tick() -> Result<()> {
    let mut d = sample();
    let old = parse(&d)?;
    assert!(old.sampling_report().is_none());
    assert_eq!((old.counts.peak, old.counts.total), (3, 117));
    d["sampling"] = json!({"base":0.,"reserve":0.});
    let neutral = parse(&d)?;
    same_layer(&old, &neutral, "stem")?;
    for setting in [
        json!({"base":1.,"reserve":0.}),
        json!({"base":0.,"reserve":0.9}),
    ] {
        d["sampling"] = setting;
        let fixed = parse(&d)?;
        assert_eq!((fixed.counts.peak, fixed.counts.total), (9, 117));
        let report = fixed.sampling_report().unwrap();
        assert_eq!((report.peak, report.used, report.total), (9, 9, 117));
        assert_eq!(report.ticks.len(), 40);
        for (t, tick) in report.ticks.iter().enumerate() {
            let n = fixed.frame(t as u32)?.len();
            assert_eq!(tick.locked + tick.base + tick.shared + tick.surge, n);
            if n > 0 && report.reserved == 0 {
                assert_eq!(tick.base, n);
            } else if n > 0 {
                assert_eq!((tick.surge, tick.shared), (8, 1));
                assert!(!report.warning.is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn lock_uses_expanded_identity_and_reports_conflicts_before_export() -> Result<()> {
    let d = group();
    let before = parse(&d)?;
    let ids = ["stem".into(), "east_stem".into()];
    let mut held = lock(&d, &ids)?;
    assert!(
        held["sampling"]["locks"]["stem"]["rows"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
    );
    held["components"][0]["instances"][0]["offset"] = json!([-3, 0, 0]);
    let after = parse(&held)?;
    for id in &ids {
        same_layer(&before, &after, id)?;
    }
    let report = after.sampling_report().unwrap();
    assert_eq!(report.layers.iter().filter(|s| s.locked).count(), 2);
    assert!(report.ticks[1..].iter().all(|t| t.locked == 6));
    assert_ne!(before.frame(2)?, after.frame(2)?);
    let check = compare(&after, &after, &ids)?;
    assert_eq!(check.members.len(), 2);
    assert!(check.accepted, "{:?}", check.blocked);
    let copy = held.clone();
    held["components"][0]["instances"][1]["offset"] = json!([4, 0, 1]);
    assert!(
        parse(&held)
            .err()
            .unwrap()
            .to_string()
            .contains("east_stem")
    );
    let free = parse(&unlock(&held, &[ids[1].clone()])?)?;
    same_layer(&after, &free, "stem")?;
    assert!(!compare(&after, &free, &ids)?.accepted);
    let mut over = copy.clone();
    over["sampling"]["peak"] = json!(5);
    assert!(
        parse(&over)
            .err()
            .unwrap()
            .to_string()
            .contains("采样预算冲突")
    );
    assert!(lock(&d, &["absent".into()]).is_err());
    assert!(unlock(&copy, &["mid_stem".into()]).is_err());
    Ok(())
}

#[test]
fn malformed_locks_and_invalid_pool_ratios_are_not_silently_ignored() -> Result<()> {
    let mut d = sample();
    for bad in [
        json!({"peak":16385}),
        json!({"base":0.9,"reserve":0.2}),
        json!({"reserve":-0.5}),
        json!({"locks":{"absent":{"signature":"00"}}}),
        json!({"typo":0}),
    ] {
        d["sampling"] = bad;
        assert!(parse(&d).is_err());
    }
    let held = lock(&sample(), &["stem".into()])?;
    for row in [
        json!([400, [0]]),
        json!([1, [0, 0]]),
        json!([1, [99]]),
        json!([1, [1]]),
    ] {
        let mut changed = held.clone();
        changed["sampling"]["locks"]["stem"]["rows"][0] = row;
        assert!(parse(&changed).is_err());
    }
    Ok(())
}

#[test]
fn replay_real_stem_repairs_through_neighbor_edits() -> Result<()> {
    let d: Value = serde_json::from_str(include_str!("../examples/pf89_a.mcfx.json"))?;
    let base = parse(&d)?;
    let mut held = lock(&d, &["stem".into()])?;
    assert!(
        held["sampling"]["locks"]["stem"]["repairs"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
    );
    held["components"][0]["instances"][0]["offset"][1] = json!(0.5);
    let next = parse(&held)?;
    same_layer(&base, &next, "stem")?;
    assert_eq!(next.counts.total, 9138);
    assert!(next.counts.peak <= 45);
    let layer = next.cadence_report().unwrap().layer("stem").unwrap();
    assert_eq!(layer.frames.len(), 320);
    assert_eq!(layer.screen.as_ref().unwrap().frames.len(), 320);
    Ok(())
}

#[test]
fn timed_copy_lock_protects_local_time_without_writing_redundant_keyframes() -> Result<()> {
    let d: Value = serde_json::from_str(include_str!("../examples/bloom89.mcfx.json"))?;
    let before = parse(&d)?;
    let mut held = lock(&d, &["mid_tide_stem".into()])?;
    let row = &held["sampling"]["locks"]["mid_tide_stem"];
    assert_eq!(row.as_object().unwrap().len(), 1);
    same_layer(&before, &parse(&held)?, "mid_tide_stem")?;
    held["components"][0]["instances"][0]["timing"]["start"] = json!(24);
    assert!(parse(&held).is_err());
    Ok(())
}

#[test]
fn phase_review_uses_each_editions_own_tick_and_exact_revision() -> Result<()> {
    let ledger: Value = serde_json::from_str(include_str!("../docs/isolation-0891.json"))?;
    let versions: [(&[u8], u32, usize); 3] = [
        (include_bytes!("../examples/pf89_a.mcfx.json"), 0, 0),
        (include_bytes!("../examples/pf89_b.mcfx.json"), 18, 10),
        (include_bytes!("../examples/pf89_c.mcfx.json"), 24, 11),
    ];
    for (bytes, east, issues) in versions {
        let fx = Effect::parse(bytes)?;
        let revision = hash(bytes);
        let review = phase::review(&fx, &revision, &ledger)?;
        assert_eq!(review["type"], "isolation");
        assert_eq!(review["bundled"], true);
        assert_eq!(review["summary"]["vanilla"]["east_stem"]["shift"], east);
        assert_eq!(review["summary"]["shader"].as_object().unwrap().len(), 3);
        assert!(review["proposal"].is_null());
        assert!(serde_json::to_vec(&review)?.len() < 8192);
        let flags = review["attention"].as_array().unwrap();
        assert_eq!(
            flags.iter().filter(|v| v["reason"] == "loss").count(),
            issues
        );
        for v in flags {
            let shift = review["summary"][v["mode"].as_str().unwrap()]
                [v["layer"].as_str().unwrap()]["shift"]
                .as_u64()
                .unwrap();
            assert_eq!(v["tick"], v["phase"].as_u64().unwrap() + shift);
        }
        if east == 18 {
            assert!(flags.iter().any(|v| v["mode"] == "vanilla"
                && v["view"] == "detail"
                && v["layer"] == "east_stem"
                && v["tick"] == 201
                && v["phase"] == 183
                && v["longestPx"] == 34.2912
                && v["loss"] == json!(["gapRate", "longestPx"])));
            let mut altered = ledger.clone();
            altered["modes"]["shader"]["receipt"]["imageDigest"] = json!("0".repeat(64));
            assert!(phase::review(&fx, &revision, &altered).is_err());
        }
        assert!(phase::review(&fx, &"0".repeat(64), &ledger).is_err());
    }
    Ok(())
}

#[test]
fn custom_ledgers_must_reconcile_both_renderers_and_every_view() -> Result<()> {
    // Use compact editor bytes as a different input to exercise the open
    // format independently of the bundled study's additional digest check.
    let saved = include_bytes!("../examples/pf89_b.mcfx.json");
    let compact = serde_json::to_vec(&serde_json::from_slice::<Value>(saved)?)?;
    let fx = Effect::parse(&compact)?;
    let mut ledger: Value = serde_json::from_str(include_str!("../docs/isolation-0891.json"))?;
    assert!(phase::review(&fx, &hash(saved), &ledger).is_err());
    assert_eq!(
        phase::review_snapshot(&fx, saved, &compact, &ledger)?["bundled"],
        true
    );
    let hash = hash(&compact);
    ledger["inputs"]["pf89_b"]["source"] = json!(hash);
    assert_eq!(phase::review(&fx, &hash, &ledger)?["bundled"], false);
    for (path, bad) in [
        ("/modes/shader", Value::Null),
        ("/modes/vanilla/receipt/frames", json!(263)),
        ("/plan/ticks/1", json!(210)),
        (
            "/modes/vanilla/views/pf89_b~1east_stem~1detail/candidate/worst/tick",
            json!(183),
        ),
        (
            "/modes/vanilla/views/pf89_b~1east_stem~1detail/loss",
            json!([]),
        ),
        (
            "/modes/shader/phase/pf89_b~1stem/candidate/missing",
            json!(9999),
        ),
        (
            "/modes/shader/phase/pf89_c~1east_stem/shift",
            json!(u32::MAX),
        ),
    ] {
        let mut edited = ledger.clone();
        *edited.pointer_mut(path).unwrap() = bad;
        assert!(phase::review(&fx, &hash, &edited).is_err(), "{path}");
    }
    Ok(())
}
