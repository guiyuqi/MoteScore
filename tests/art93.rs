//! Compare the actual particle stream to its unmodified drawing, including
//! empty ticks and the protected tips of very sparse strokes.
use anyhow::{Context, Result, ensure};
use mcfx::effect::{Effect, PROTECTED_INDEX, component::wake};
use serde_json::{Value, json};
#[path = "support/ink_budget.rs"]
mod ink_budget;
use ink_budget::{check, source};

fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}

#[test]
fn skim93_all_eight_keep_their_per_tick_budget_and_visible_ink() -> Result<()> {
    for (id, peak, total, limit, expected_points, ticks) in [
        (
            "skim93",
            45,
            9138,
            488,
            1090_u64,
            &[61_u64, 61, 91, 91, 121, 121, 151, 151, 181, 181][..],
        ),
        ("touch93", 12, 2016, 114, 104, &[91]),
        ("tap93", 12, 948, 54, 40, &[106]),
        ("pair93", 12, 948, 54, 44, &[105]),
        ("chime93", 12, 948, 54, 44, &[104]),
        ("yz93_a", 45, 9138, 488, 0, &[]),
        ("yz93_b", 45, 9138, 488, 0, &[]),
        ("yz93_c", 45, 9138, 488, 505, &[112, 120, 192]),
    ] {
        let mut doc = source(id)?;
        let fx = check(&doc, 320, peak, total, limit)?;
        ensure!(fx.frame(1)?.is_empty(), "{id} needs a blank plate");
        let c = &mut doc["components"][0];
        let report = wake::cached_report(&fx, c["id"].as_str().unwrap());
        if ticks.is_empty() {
            ensure!(report.is_none() && c.get("wakes").is_none());
            continue;
        }
        let r = report.context("missing wake report")?;
        // The exercises breathe for two ticks after each stroke. Their
        // trigger time and first available response tick need not match.
        assert_eq!(r["emitted"], expected_points, "{id}");
        if limit == 54 {
            assert_eq!(r["requested"], 128);
            assert_eq!(
                r["frames"][0]["tick"],
                if id == "tap93" { 108 } else { 105 }
            );
        }
        let hits = r["hits"].as_array().unwrap();
        let actual = hits
            .iter()
            .map(|h| h["tick"].as_u64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(actual, ticks, "{id}");
        ensure!(
            hits.iter().all(|h| h["points"].as_u64().unwrap() > 0),
            "{id} lost a response"
        );
        c.as_object_mut().unwrap().remove("wakes");
        let bare = parse(&doc)?;
        let mut count = 0;
        let mut rows = r["frames"].as_array().unwrap().iter();
        for t in 0..320 {
            let (a, b) = (bare.frame(t)?, fx.frame(t)?);
            assert_eq!(a.len(), b.len(), "{id} t{t}");
            let mut indices = Vec::new();
            for (i, (p, q)) in a.iter().zip(b.iter()).enumerate() {
                assert_eq!(
                    (p.emitter, p.index, p.dust.count),
                    (q.emitter, q.index, q.dust.count)
                );
                if p.position != q.position || p.dust != q.dust {
                    assert_eq!(p.index & PROTECTED_INDEX, 0, "{id} t{t}");
                    assert!(q.dust.scale <= p.dust.scale);
                    assert_eq!(q.dust.role, mcfx::style::Role::Impact);
                    indices.push(i);
                }
            }
            if !indices.is_empty() {
                assert!(indices.len() <= a.len() / 3, "{id} t{t}");
                let row = rows.next().context("missing replacement indices")?;
                assert_eq!(row["tick"], t);
                let mut recorded: Vec<usize> = serde_json::from_value(row["indices"].clone())?;
                recorded.sort_unstable();
                assert_eq!(recorded, indices, "{id} t{t}");
                count += indices.len();
            }
        }
        assert!(rows.next().is_none());
        assert_eq!(r["emitted"], count);
        assert_eq!(
            hits.iter()
                .map(|h| h["points"].as_u64().unwrap())
                .sum::<u64>(),
            count as u64
        );
    }
    Ok(())
}

#[test]
fn skim93_the_water_level_drives_both_replies() -> Result<()> {
    let mut d = source("skim93")?;
    let report = wake::report(&d, "swift")?;
    let hits = report["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 10);
    for (pair, id) in hits
        .as_chunks::<2>()
        .0
        .iter()
        .zip(["jade", "peach", "swift", "dusk", "gold"])
    {
        assert_eq!(pair[0]["rule"], "ripple");
        assert_eq!(pair[1]["rule"], "spray");
        assert_eq!(pair[0]["members"], json!([id]));
        assert_eq!(pair[0]["position"], pair[1]["position"]);
        assert!((pair[0]["position"][1].as_f64().unwrap() - 1.7).abs() < 1e-6);
        assert!(pair[0]["velocity"][1].as_f64().unwrap() < 0.);
    }
    for rule in d["components"][0]["wakes"].as_array_mut().unwrap() {
        rule["center"][1] = json!(0.5);
    }
    let dry = wake::report(&d, "swift")?;
    assert_eq!(dry["hits"], json!([]));
    assert_eq!(dry["emitted"], 0);
    Ok(())
}

#[test]
fn skim93_reprises_only_shift_local_motion_then_add_events() -> Result<()> {
    let original = source("wing92")?;
    let mut a = source("yz93_a")?;
    let mut b = source("yz93_b")?;
    let mut c = source("yz93_c")?;
    for doc in [&mut a, &mut b, &mut c] {
        for field in ["id", "label"] {
            doc[field] = original[field].clone();
        }
    }
    assert_eq!(a, original);
    assert!(
        c["components"][0]
            .as_object_mut()
            .unwrap()
            .remove("wakes")
            .is_some()
    );
    assert_eq!(c, b);
    let (old, shifted) = (parse(&a)?, parse(&b)?);
    assert!(
        b["components"][0]
            .as_object_mut()
            .unwrap()
            .remove("nudges")
            .is_some()
    );
    assert_eq!(b, a);
    let mut moved = 0;
    for t in 0..320 {
        let p = old.frame(t)?;
        let q = shifted.frame(t)?;
        assert_eq!(p.len(), q.len());
        for (p, q) in p.into_iter().zip(q) {
            assert_eq!((p.emitter, p.index, p.dust), (q.emitter, q.index, q.dust));
            if p.position != q.position {
                assert!((33..=177).contains(&t), "moved outside window t{t}");
                moved += 1;
            }
        }
    }
    ensure!(moved > 1000);
    Ok(())
}
