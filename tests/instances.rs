use anyhow::Result;
use mcfx::effect::{Effect, events::Outcome};
use serde_json::{Value, json};
#[path = "support/event_fixture.rs"]
mod fixture;
use fixture::*;
#[test]
fn three_pairs_keep_every_tick_and_only_replace_events() -> Result<()> {
    for (old, new, i, total, peak, moved) in [
        ("rain", "starlet", 0, 31484, 351, 486),
        ("twinkle", "eddy", 0, 15472, 176, 30),
        ("scent", "aroma", 4, 54356, 410, 367),
    ] {
        let mut v = source(new);
        let id = v["emitters"][i]["id"].as_str().unwrap().to_string();
        let a = parse(&source(old))?;
        let b = parse(&v)?;
        let before = source(old);
        v["emitters"][i]["emission"]["events"] =
            before["emitters"][i]["emission"]["events"].clone();
        for k in ["label", "id"] {
            v[k] = before[k].clone();
        }
        assert!(v == before);
        let groups = b.particle_events(&id);
        eprintln!(
            "{new} {:?}",
            groups
                .iter()
                .map(|b| (
                    b.tick,
                    b.inputs,
                    b.anchors.len(),
                    b.count,
                    b.ticks,
                    b.outcome,
                    b.borrowed
                ))
                .collect::<Vec<_>>()
        );
        assert_eq!((b.counts.peak, b.counts.total), (peak, total));
        assert_eq!(groups.iter().map(|b| b.borrowed).sum::<usize>(), moved);
        assert!(groups.iter().all(|b| b.extra == 0));
        for t in 0..184 {
            let first = a.frame(t)?;
            let second = b.frame(t)?;
            assert_eq!(first.len(), second.len());
            let n = b.child_samples(&id, t).len();
            assert_eq!(a.child_samples(&id, t).len(), n, "{new} {t}");
            assert_eq!(
                n,
                groups
                    .iter()
                    .filter_map(|g| g
                        .rates
                        .get(t.checked_sub(g.start)? as usize)
                        .map(|cost| cost * g.anchors.len()))
                    .sum::<usize>()
            );
            let load = b.load_profile().unwrap()[t as usize];
            assert_eq!(
                (load.commands, load.requested),
                (second.len() as u64, second.len() as u64)
            );
            assert!(
                first
                    .iter()
                    .filter(|p| p.emitter != id)
                    .eq(second.iter().filter(|p| p.emitter != id))
            );
        }
        if i == 0 {
            assert_eq!((groups[0].inputs, groups[0].anchors.len()), (6, 1));
        }
    }
    Ok(())
}

fn pattern(id: &str, gather: &str) -> Value {
    let x = source(id);
    let ticks = x["timeline"]["duration_ticks"].as_u64().unwrap();
    json!({"on":"birth","ticks":ticks,"pattern":{"source":x,"gather":gather,"to":ticks-1}})
}

#[test]
fn batch_center_threshold_and_nearby_do_not_cross_waves() -> Result<()> {
    for (g, n) in [
        ("each", 6),
        ("batch", 1),
        ("center", 1),
        ("nearby", 1),
        ("count", 2),
    ] {
        let mut v = source("starlet");
        let b = &mut emitter(&mut v)["events"];
        b["limit"] = json!(256);
        b["extra"] = json!(160);
        let p = &mut b["rules"][0]["pattern"];
        p["gather"] = json!(g);
        p["every"] = json!(3);
        p["distance"] = json!(100.);
        let fx = parse(&v)?;
        let groups = fx.particle_events(ID);
        assert_eq!(groups.len(), 5);
        for b in groups {
            assert_eq!(
                (b.inputs, b.anchors.len(), b.outcome),
                (6, n, Outcome::Full)
            );
        }
        if g == "center" {
            let all = parse(&source("rain"))?;
            for k in 0..3 {
                let mean = all.particle_events(ID)[0]
                    .anchors
                    .iter()
                    .map(|a| a.position[k])
                    .sum::<f64>()
                    / 6.;
                assert!((groups[0].anchors[0].position[k] - mean).abs() < 1e-10);
            }
        }
    }
    let mut v = source("starlet");
    let p = &mut emitter(&mut v)["events"]["rules"][0]["pattern"];
    p["gather"] = json!("count");
    p["every"] = json!(7);
    assert!(
        parse(&v)?
            .particle_events(ID)
            .iter()
            .all(|b| b.outcome == Outcome::Threshold && b.borrowed == 0)
    );
    Ok(())
}
#[test]
fn reserve_full_timeline_and_only_chain_paid_instances() -> Result<()> {
    for (money, out, n) in [
        (24, Outcome::Full, 24),
        (12, Outcome::Reduced, 12),
        (6, Outcome::Outline, 6),
        (5, Outcome::Budget, 0),
    ] {
        let mut v = simple(
            json!([pattern("tidelet","each"),{"on":"child_end","parent":0,"style":"flash"}]),
        );
        let book = &mut emitter(&mut v)["events"];
        book["extra"] = json!(money);
        let fx = parse(&v)?;
        let batches = fx.particle_events(ID);
        let b = &batches[0];
        assert_eq!((b.outcome, b.count, b.extra), (out, n, n * 5));
        if n == 0 {
            assert_eq!(batches.len(), 1)
        } else {
            assert_eq!(batches.len(), 2);
            assert_eq!(
                (batches[1].start, batches[1].extra, batches[1].anchors.len()),
                (b.start + 5, 1, 1)
            );
        }
    }
    Ok(())
}
#[test]
fn sparse_animation_has_true_cost_and_stable_source_time() -> Result<()> {
    let mut rule = pattern("tidelet", "each");
    rule["pattern"]["source"]["emitters"][0]["schedule"]["interval_ticks"] = json!(2);
    rule["pattern"]["from"] = json!(1);
    rule["pattern"]["to"] = json!(3);
    rule["pattern"]["jitter"] = json!(0.4);
    rule["ticks"] = json!(3);
    let src = simple(json!([rule]));
    let fx = parse(&src)?;
    let b = &fx.particle_events(ID)[0];
    assert_eq!(b.rates, [0, 24, 0]);
    assert_eq!(b.extra, 24);
    assert_eq!(fx.child_samples(ID, b.start + 1).len(), 24);
    assert_eq!(fx.frame(b.start + 1)?, parse(&src)?.frame(b.start + 1)?);
    Ok(())
}
#[test]
fn rotation_tint_and_inheritance_are_local_to_each_instance() -> Result<()> {
    let mut r = pattern("moonlet", "each");
    let c = &mut r["pattern"];
    c["rotation"] = json!([0, 0, 90]);
    c["tint"] = json!(1);
    c["scale"] = json!(2);
    c["offset"] = json!([1., 2., 0.]);
    let fx = parse(&simple(json!([r])))?;
    let b = &fx.particle_events(ID)[0];
    let a = b.anchors[0];
    let s = fx.child_samples(ID, b.start)[0];
    assert_eq!(s.dust.color, a.color);
    assert!((s.position[0] - a.position[0] - (1. - 0.8 * 2.)).abs() < 1e-8);
    assert!((s.position[1] - a.position[1] - (2. - 1.65 * 2.)).abs() < 1e-8);
    Ok(())
}
#[test]
fn invalid_clips_rejected_even_while_disabled() {
    for (path, x) in [
        ("scale", json!(0)),
        ("to", json!(5)),
        ("from", json!(6)),
        ("every", json!(0)),
        ("jitter", json!(1.1)),
        ("source", source("starlet")),
    ] {
        let mut r = pattern("tidelet", "center");
        r["pattern"][path] = x;
        r["enabled"] = json!(false);
        assert!(parse(&simple(json!([r]))).is_err(), "{path}");
    }
    let mut r = pattern("tidelet", "each");
    r["pattern"]["source"]["id"] = json!("rain");
    assert!(parse(&simple(json!([r]))).is_err());
    let mut r = pattern("tidelet", "each");
    r["pattern"]["source"]["emitters"][0]["output"]["count"]["const"] = json!(2);
    assert!(parse(&simple(json!([r]))).is_err());
}

#[test]
fn linked_project_refresh_invalidation_and_rollback() -> Result<()> {
    use mcfx::project::Project;
    use std::fs;
    let root = std::env::temp_dir().join(format!(
        "ripple48-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/demo"))?;
    fs::write(
        root.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        root.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&root)?;
    let mut v = source("starlet");
    emitter(&mut v)["events"]["rules"][0]["pattern"]["linked"] = json!(true);
    let bytes = serde_json::to_vec(&v)?;
    assert!(p.save("starlet", &bytes, None).is_err());
    let mut child = source("tidelet");
    let old = serde_json::to_vec(&child)?;
    p.save("tidelet", &old, None)?;
    p.save("starlet", &bytes, None)?;
    assert_eq!(p.pattern_users("tidelet")?, ["starlet"]);
    let before = p.read("starlet")?;
    child["emitters"][0]["source"]["settings"]["count"]["const"] = json!(20);
    let updated = serde_json::to_vec(&child)?;
    p.save("tidelet", &updated, Some(&old))?;
    let after = p.read("starlet")?;
    assert_ne!(before, after);
    assert_eq!(Effect::parse(&after)?.child_samples(ID, 109).len(), 20);
    assert_eq!(Effect::parse(&bytes)?.child_samples(ID, 109).len(), 24);
    let mut nested = source("eddy");
    nested["id"] = json!("tidelet");
    assert!(
        p.save("tidelet", &serde_json::to_vec(&nested)?, Some(&updated))
            .is_err()
    );
    assert!(p.save("tidelet", &old, Some(&old)).is_err());
    assert_eq!(p.raw_effect("tidelet")?, updated);
    fs::remove_dir_all(root)?;
    Ok(())
}
