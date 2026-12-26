//! Actual server CPU counters and JFR correspondence, checked independently
//! of the aggregate table. Reuse the 0.63 historical ZIP and its source.
use super::*;
pub(super) fn main_thread(raw: &Value) {
    check_lotus_probe(raw);
    assert_eq!(raw["serverProbe"]["mainThread"], 1);
    for f in raw["fences"].as_array().unwrap() {
        let m = &f["main"];
        for key in [
            "tickMs",
            "cpuMs",
            "allocatedBytes",
            "blockedMs",
            "waitedMs",
            "beforeMarkerMs",
            "markerMs",
            "particleMs",
        ] {
            assert!(
                m[key].as_f64().is_some_and(|x| x.is_finite() && x >= 0.),
                "missing {key}"
            );
        }
        assert_eq!(m["commands"], f["commands"]);
        for (mkey, fkey) in [("tickMs", "tickCostMs"), ("particleMs", "particleMs")] {
            assert!((m[mkey].as_f64().unwrap() - f[fkey].as_f64().unwrap()).abs() < 0.0001);
        }
    }
}
fn read(p: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}

#[test]
fn steady631_recheck_costs_without_changing_the_emitted_workload() -> Result<()> {
    let Some(env) = std::env::var_os("MCFX_STEADY_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(env);
    let legacy = root.parent().unwrap().join("lotus/drop/legacy");
    let mut ids = std::collections::BTreeSet::new();
    for (preset, group, policy, order, reload) in [
        ("default", "memory", "auto", "BB", false),
        ("warm", "memory", "auto", "BB", false),
        ("fixed", "memory", "auto", "BB", false),
        ("zgc", "memory", "auto", "BB", false),
        ("default", "single", "auto", "BBBB", false),
        ("default", "reload", "reload", "BBBB", true),
        ("default", "multi", "resident", "ABAB", false),
        ("default", "switch", "auto", "ABAB", true),
    ] {
        let dir = root.join(preset).join(group);
        let evidence = read(&dir.join("lab.evidence.json"))?;
        assert_eq!(
            evidence["sha256"],
            pack::hash(&fs::read(dir.join("lab.jfr"))?)
        );
        assert_eq!(evidence["recording"]["lostBytes"], 0);
        let runs = evidence["runs"].as_array().unwrap();
        assert_eq!(runs.len(), order.len());
        for (i, key) in order.chars().enumerate() {
            let run = dir.join(format!("{i}-{key}"));
            let id = if key == 'B' { "pour_b" } else { "pour_a" };
            let bytes = fs::read(format!("examples/{id}.mcfx.json"))?;
            let fx = Effect::parse(&bytes)?;
            let raw = read(&run.join("raw.json"))?;
            main_thread(&raw);
            check_fences(&raw, fx.load_profile().unwrap(), 320, id, "side", group)?;
            let nonce = raw["plan"]["id"].as_str().unwrap();
            assert!(ids.insert(nonce.to_owned()));
            let data = read(&run.join("checked.json"))?;
            assert_eq!(data["nonce"], nonce);
            let rec = runs.iter().find(|r| r["id"] == nonce).unwrap();
            assert_eq!(rec["pidMatched"], true);
            assert!(rec["wallSpreadMs"].is_number());
            assert_eq!(data["id"], id);
            assert_eq!(data["mode"], preset);
            assert_eq!(data["group"], group);
            let deployment = &raw["deployment"];
            assert_eq!(data["deployment"], *deployment);
            assert_eq!(deployment["policy"], policy);
            assert_eq!(
                deployment["sourceSha256"],
                pack::hash(&fs::read(legacy.join(format!("{id}-1.21.8.zip")))?)
            );
            assert_eq!(deployment["reloaded"], reload);
            assert_eq!(deployment["reloadMs"].is_number(), reload);
            assert!(
                data["serverProbe"]["main"]["maxTicksPerFrame"]
                    .as_u64()
                    .is_some_and(|v| v >= 1)
            );
            let stalls = raw["fences"]
                .as_array()
                .unwrap()
                .windows(2)
                .filter(|pair| {
                    pair[1]["elapsedMs"].as_f64().unwrap() - pair[0]["elapsedMs"].as_f64().unwrap()
                        > 100.
                })
                .map(|p| p[1]["tick"].clone())
                .collect::<Vec<_>>();
            let reported = data["stalls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s["tick"].clone())
                .collect::<Vec<_>>();
            assert_eq!(stalls, reported);
            if group == "single" && i == 3 {
                assert!(stalls.contains(&json!(239)));
                let target = &raw["fences"][239]["main"];
                assert_eq!(target["commands"], 0);
                assert!(target["tickMs"].as_f64().unwrap() > 800.);
                assert!(target["cpuMs"].as_f64().unwrap() < 3.);
                let sample = data["stalls"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["tick"] == 239)
                    .unwrap();
                assert_eq!(sample["stage"], "服务端写包");
                assert_eq!(sample["serverPauseMs"], json!(806.977));
                assert_eq!(sample["catchUp"], 16);
            }
            if preset == "fixed" && i == 1 {
                assert!(stalls.contains(&json!(207)));
                let target = &raw["fences"][207]["main"];
                assert!(target["particleMs"].as_f64().unwrap() < 0.2);
                assert!(target["tickMs"].as_f64().unwrap() < 5.);
            }
        }
    }
    assert_eq!(ids.len(), 24);
    Ok(())
}
