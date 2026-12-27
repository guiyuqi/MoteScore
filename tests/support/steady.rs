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

/// Validate the public memory comparison against the original client captures.
/// A fast startup may not suppress a missed marker, a lost packet or an alert.
#[test]
fn memory641_same_sources_every_jvm_and_every_tick() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_MEMORY_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(root);
    let index = read(&root.join("summary.json"))?;
    assert_eq!(index["schema"], 1);
    let groups = index["groups"].as_array().unwrap();
    let specs = [
        ("p0", None),
        ("pour_b", Some("lotus/drop")),
        ("hua64", Some("blossom/time")),
    ];
    let mut expected = vec![];
    for (name, dir) in specs {
        if let Some(dir) = dir {
            let effect = Effect::parse(&fs::read(format!("examples/{name}.mcfx.json"))?)?;
            expected.push(effect.load_profile().unwrap().to_vec());
            let original = root
                .parent()
                .unwrap()
                .join(dir)
                .join(format!("legacy/{name}-1.21.8.zip"));
            assert_eq!(
                groups[0]["packs"][expected.len() - 1]["sha256"],
                pack::hash(&fs::read(original)?)
            )
        } else {
            expected.push(vec![])
        }
    }
    let mut checked = std::collections::BTreeSet::new();
    for item in fs::read_dir(&root)? {
        let path = item?.path();
        if !path.join("completed.json").is_file() {
            continue;
        }
        let plan = read(&path.join("plan.json"))?;
        let summary = read(&path.join("summary.json"))?;
        let (i, batch) = groups
            .iter()
            .enumerate()
            .find(|(_, v)| v["summary"] == summary["summary"])
            .expect("unreported group");
        assert!(checked.insert(i));
        assert_eq!(batch["packs"], groups[0]["packs"]);
        assert_eq!(plan["version"], "1.21.8");
        assert_eq!(plan["view"], "detail");
        assert_eq!(plan["lighting"], "studio");
        assert_eq!(plan["length"], 320);
        assert_eq!(plan["tail"], 80);
        for (j, (name, _)) in specs.iter().enumerate() {
            assert_eq!(batch["packs"][j]["id"], *name);
            assert_eq!(
                batch["packs"][j]["sha256"],
                pack::hash(&fs::read(path.join(format!("source-{j}.zip")))?)
            );
        }
        let rows = batch["rows"].as_array().unwrap();
        let s = &batch["summary"];
        assert_eq!(s["runs"], rows.len());
        assert_eq!(s["ticks"], 320 * rows.len());
        assert_eq!(plan["sequence"].as_array().unwrap().len(), rows.len());
        assert_eq!(s["gaps"], batch["gaps"].as_array().unwrap().len());
        assert_eq!(s["longFrames"], batch["frames"].as_array().unwrap().len());
        assert_eq!(s["gaps"], summary["gaps"].as_array().unwrap().len());
        assert_eq!(s["longFrames"], summary["frames"].as_array().unwrap().len());
        let mut received = 0;
        let mut allocated = 0;
        let pid = read(&path.join("jvm.json"))?;
        for (r, row) in rows.iter().enumerate() {
            let j = [0, 1, 2, 2, 1, 0][r % 6];
            let id = specs[j].0;
            assert_eq!(plan["sequence"][r], j);
            assert_eq!(row["id"], id);
            let raw = read(&path.join(format!("live-{r:03}/raw.json")))?;
            assert_eq!(
                raw["serverProbe"]["processId"].to_string(),
                pid["pid"].to_string().trim_matches('"')
            );
            main_thread(&raw);
            check_fences(&raw, &expected[j], 320, id, "detail", "live")?;
            let packets = expected[j].iter().map(|x| x.commands).sum::<u64>();
            assert_eq!(row["packets"], packets);
            received += packets;
            allocated += raw["fences"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f["main"]["allocatedBytes"].as_u64().unwrap())
                .sum::<u64>();
        }
        assert_eq!(s["mainAllocatedBytes"], allocated);
        assert_eq!(s["packets"], received);
        assert_eq!(rows.len() % 3, 0);
    }
    assert_eq!(checked.len(), groups.len());
    assert_eq!(groups[0]["summary"]["gaps"], 5);
    assert_eq!(groups[0]["summary"]["serverGcIntersections"], 3);
    assert_eq!(groups[0]["summary"]["longFrames"], 3);
    assert_eq!(groups[1]["summary"]["gaps"], 1);
    assert_eq!(groups[1]["summary"]["serverGcIntersections"], 1);
    Ok(())
}
