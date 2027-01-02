use anyhow::Result;
use mcfx::effect::{Effect, ride::visibility::fidelity};
use serde_json::json;
#[test]
fn both_renderers_prioritize_disputes_and_reject_unrelated_receipts() -> Result<()> {
    let fx = Effect::parse(include_bytes!("../examples/chm87_a.mcfx.json"))?;
    let mut q = json!({"priority":"balanced","ledger":{"format":"mcfx-dual-fidelity-v1","minecraft":"1.21.8","source":"chm87_a","sourceSha256":"test","policy":{"balanced":{"status":"inspect"}},"audit":{"rows":[
    {"tick":123,"pixels":0,"view":"front","vanilla":0.01,"shader":0.01},
    {"tick":192,"pixels":300,"view":"detail","vanilla":-0.01,"shader":0.01},
    {"tick":234,"pixels":34,"view":"detail","vanilla":0.01,"shader":0.01}
    ]}}});
    let r = fidelity::review(&fx, "test", &q)?;
    assert_eq!(r["attention"].as_array().unwrap().len(), 2);
    assert_eq!(r["attention"][1]["reason"], "opposed");
    let ticks: Vec<Vec<u32>> = serde_json::from_value(r["batches"].clone())?;
    assert!(
        ticks
            .iter()
            .all(|t| t.len() <= 12 && t.windows(2).all(|w| w[0] < w[1]))
    );
    assert!(ticks[0].contains(&124) && ticks[0].contains(&192));
    assert!(fidelity::review(&fx, "new", &q).is_err());
    q["priority"] = json!("unknown");
    assert!(fidelity::review(&fx, "test", &q).is_err());
    let empty = fidelity::review(&fx, "new", &json!({}))?;
    assert_eq!(empty["evidence"], "unmeasured");
    Ok(())
}

#[test]
fn current_receipt_keeps_the_first_run_separate_and_orders_rechecks() -> Result<()> {
    use serde_json::Value;
    let ledger: Value = serde_json::from_str(include_str!("../docs/grading-0871.json"))?;
    let bytes = include_bytes!("../examples/chm87_c.mcfx.json");
    let fx = Effect::parse(bytes)?;
    let hash = mcfx::pack::hash(bytes);
    for mode in ["vanilla", "balanced", "shader"] {
        let report = fidelity::review(&fx, &hash, &json!({"ledger":ledger,"priority":mode}))?;
        assert_eq!(report["attention"].as_array().unwrap().len(), 34);
        assert_eq!(report["policy"]["status"], "blocked");
        assert_eq!(report["history"].as_array().unwrap().len(), 9);
        let opposed: Vec<_> = report["attention"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["reason"] == "opposed")
            .map(|x| (&x["view"], &x["tick"]))
            .collect();
        assert!(opposed.iter().any(|(v, t)| *v == "top" && *t == 183));
        assert!(opposed.iter().any(|(v, t)| *v == "front" && *t == 235));
        assert_eq!(opposed.len(), 2);
        assert!(
            report["attention"]
                .as_array()
                .unwrap()
                .iter()
                .zip(ledger["policy"][mode]["queue"].as_array().unwrap())
                .all(|(a, b)| a["tick"] == b["tick"] && a["view"] == b["view"])
        );
    }
    Ok(())
}
