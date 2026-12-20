use anyhow::Result;
use mcfx::{
    effect::Effect,
    observer::Profile,
    pack,
    particle::{Kind, catalog},
    quality::{Band, Mode, Policy},
    skill::{
        Skill,
        temper::{self, IDS, Style},
    },
};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn fixture(kinds: &[Kind]) -> Value {
    let emitters: Vec<_> = kinds
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            let mut out = json!({"particle":k.id(),"count":{"const":i+1}});
            if !k.config().is_null() {
                out["config"] = k.config();
            }
            json!({"id":format!("k{i}"),"source":{"type":"points","points":[{"position":[0,0,0]}]},
            "schedule":{"type":"once","at_tick":0},"output":out})
        })
        .collect();
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"types",
        "timeline":{"duration_ticks":50,"loop":false},"emitters":emitters})
}
#[test]
fn calibrated_types_share_real_queues() -> Result<()> {
    assert_eq!(catalog().len(), 114);
    let schema: Value = serde_json::from_str(include_str!("../schema/effect-v1.schema.json"))?;
    let ids = schema["$defs"]["output"]["properties"]["particle"]["enum"]
        .as_array()
        .unwrap();
    assert_eq!(ids.len(), Kind::ALL.len());
    let mut n = 0;
    for &k in Kind::ALL {
        assert!(catalog().iter().any(|e| e["id"] == k.id()));
        assert!(ids.iter().any(|id| id == k.id()));
        assert_eq!(Kind::find(k.id()), Some(k));
        let p = k.profile();
        n += p.sampled;
        assert_eq!(p.queue, k.queue(), "{}", k.id());
        assert!(p.ages.len() <= k.max_age() as usize + 1);
        assert_eq!(p.ages[0][0], 1.);
        assert!(p.ages.windows(2).all(|w| w[0][0] >= w[1][0]));
        assert!(p.ages.iter().flatten().all(|x| x.is_finite()));
    }
    assert_eq!(n, 4612);
    let source = serde_json::to_vec(&fixture(Kind::ALL))?;
    let pack = pack::compile(&source, "mix")?;
    let v = &pack.stats["particles"];
    assert_eq!(v["types"].as_array().unwrap().len(), 20);
    assert_eq!(v["queues"].as_array().unwrap().len(), 3);
    assert_eq!(pack.stats["requested_particles"], 210);
    for i in 0..3 {
        let expected: usize = Kind::ALL
            .iter()
            .enumerate()
            .filter(|(_, k)| k.queue() == i)
            .map(|(j, _)| j + 1)
            .sum();
        assert_eq!(v["queues"][i]["expected"], expected);
    }
    Ok(())
}
#[test]
fn contextual_config_rejects_wrong_types_and_commands() -> Result<()> {
    for k in [
        Kind::Transition,
        Kind::Dust,
        Kind::Block,
        Kind::Item,
        Kind::Flash,
        Kind::Entity,
    ] {
        let mut doc = fixture(&[k]);
        doc["emitters"][0]["output"]["config"] = json!({});
        assert!(Effect::parse(&serde_json::to_vec(&doc)?).is_err());
    }
    for (k, key, value) in [
        (
            Kind::Block,
            "block_state",
            json!("minecraft:ice\"\nkill @a"),
        ),
        (Kind::Item, "item", json!("minecraft:stone")),
        (Kind::Flash, "alpha", json!(1.5)),
        (Kind::Transition, "to_color", json!([0., 1., -0.1])),
        (Kind::Smoke, "color", json!([0., 1., 0.])),
    ] {
        let mut doc = fixture(&[k]);
        doc["emitters"][0]["output"]["config"][key] = json!({"const":value});
        assert!(pack::compile(&serde_json::to_vec(&doc)?, "mix").is_err());
    }
    let mut doc = fixture(&[Kind::Flame]);
    doc["emitters"][0]["output"]["particle"] = json!("minecraft:portal");
    assert!(Effect::parse(&serde_json::to_vec(&doc)?).is_err());
    Ok(())
}
#[test]
fn enforce_keeps_cheaper_types_and_reports_real_demand() -> Result<()> {
    let mut doc = fixture(&[Kind::Crit, Kind::Smoke, Kind::Flame, Kind::Spark]);
    doc["emitters"][1]["output"]["count"]["const"] = json!(20000);
    let bytes = serde_json::to_vec(&doc)?;
    let art = pack::compile(&bytes, "mix")?;
    assert_eq!(
        art.stats["viewer_estimate"]["warning"],
        "single_tick_overflow"
    );
    let mut effect = Effect::parse(&bytes)?;
    let p = Policy {
        mode: Mode::Enforce,
        commands: 3,
        requested: 8,
        ..Default::default()
    };
    effect.set_output(&p, Band::Near)?;
    let v = effect.particles().unwrap();
    assert_eq!(v["types"].as_array().unwrap().len(), 3);
    assert_eq!(v["queues"][0]["expected"], 4);
    assert_eq!(v["queues"][1]["expected"], 4);
    assert_eq!(effect.frame(0)?.len(), 3);
    Ok(())
}
#[test]
fn one_source_five_rehearsals_and_unchanged_collision() -> Result<()> {
    let blade: Value = serde_json::from_slice(&fs::read("examples/temper/txarc.mcfx.json")?)?;
    assert_eq!(blade, temper::blade());
    for (i, id) in IDS.into_iter().enumerate() {
        let mut skill = Skill::parse(&fs::read(format!("examples/temper/{id}.skill.json"))?)?;
        assert_eq!(skill, Skill::temper(i));
        let run = skill.resolve(None)?.simulate()?;
        let s = &run.playback.stats;
        assert_eq!(s["dependencies"]["unique_sources"], 1);
        let casts = if i == 4 { 24 } else { 1 };
        assert_eq!(s["particle_commands"], 120 * casts);
        assert_eq!(s["requested_particles"], 135 * casts);
        assert_eq!(s["area_tests"], if i == 4 { 96 } else { 1 });
        assert_eq!(s["area_hits"], casts);
        assert_eq!(s["dropped_sites"], 0);
        let rows = s["particles"]["types"].as_array().unwrap();
        for st in &skill.tracks[0].styles {
            let (_, _, k, w) = st.palette();
            for id in [k.id(), w.id()] {
                assert!(rows.iter().any(|r| r["id"] == id));
            }
        }
        skill.tracks[0].styles.clear();
        let other = skill.resolve(None)?.simulate()?;
        assert_eq!(
            run.codes(skill.training.rounds),
            other.codes(skill.training.rounds)
        );
        skill.tracks[0].styles = vec![Style::Frost; 5];
        assert!(skill.resolve(None).is_err());
    }
    Ok(())
}
#[test]
fn observer_audits_all_five_and_rejects_style_drift() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_TEMPER_STUDY") else {
        return Ok(());
    };
    let mut totals = [0, 0, 0];
    for (k, case) in ["fire", "fire", "ice", "ice", "stress"].iter().enumerate() {
        let mut p = Profile::open(&Path::new(&root).join(case).join("profile.zip"))?;
        let mut skill = Skill::temper(k);
        let audit = p.compare_skill(&skill.resolve(None)?)?;
        assert_eq!(audit.differences, 0, "{}", audit.summary());
        totals[0] += audit.runs;
        totals[1] += audit.ticks;
        totals[2] += audit.decisions;
        skill.tracks[0].styles.clear();
        assert!(p.compare_skill(&skill.resolve(None)?).is_err());
    }
    assert_eq!(totals, [20, 3960, 400]);
    Ok(())
}
