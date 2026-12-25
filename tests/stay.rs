use anyhow::Result;
use mcfx::effect::{Effect, formation::RelayStatus};
use serde_json::{Value, json};
fn doc(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
fn effect(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
#[test]
fn ever_preserves_the_previous_budget_every_tick() -> Result<()> {
    for (old, new, peak, total) in [
        ("aster", "ever", 351, 31484),
        ("bow", "six", 176, 15472),
        ("pearl", "gleam", 410, 54356),
    ] {
        let a = effect(&doc(old))?;
        let d = doc(new);
        let b = effect(&d)?;
        assert_eq!((b.counts.peak, b.counts.total), (peak, total));
        for e in d["emitters"].as_array().unwrap() {
            let id = e["id"].as_str().unwrap();
            let Some(r) = b.formation_report(id) else {
                continue;
            };
            let Some(ops) = e["emission"]["behaviors"].as_array() else {
                continue;
            };
            for (i, op) in ops.iter().enumerate() {
                let Some(keys) = op["formation"]["track"]["keys"].as_array() else {
                    continue;
                };
                let m = b.guide_summary(id, i, 10000).unwrap();
                assert_eq!((m.off, m.missed, m.cut), (0, 0, 0));
                assert_eq!(r.assigned, r.beats.values().copied().sum::<usize>());
                eprintln!(
                    "{new} {id} {:?} off/missed/cut {:?} ",
                    r.beats,
                    (m.off, m.missed, m.cut)
                );
                for &t in r.beats.keys() {
                    for j in 0..keys.len() {
                        if let Some(h) = b.stay_report(id, t, j) {
                            let s = b.formation_stage(id, t, j, 0.14).unwrap();
                            eprintln!("{t}: {}/{} {h:?}", s.alive, s.total);
                            assert_eq!((h.extra, h.missing, h.clipped), (0, 0, 0));
                            if new == "gleam" && t == 180 {
                                assert_eq!((h.alive_end, h.protected, h.end), (7, 7, 183));
                            }
                        }
                    }
                }
            }
        }
        let profile = b.load_profile().unwrap();
        for t in (0..184).rev() {
            let sites = b.frame(t)?;
            assert_eq!(sites.len(), a.frame(t)?.len());
            assert_eq!(sites.len(), profile[t as usize].commands as usize);
            assert_eq!(profile[t as usize].requested as usize, sites.len());
            for e in d["emitters"].as_array().unwrap() {
                let id = e["id"].as_str().unwrap();
                let n = sites.iter().filter(|s| s.emitter == id).count();
                assert_eq!(
                    b.layer_profile(id).unwrap()[t as usize].commands as usize,
                    n
                );
            }
            if (94..=99).contains(&t) && new != "gleam" {
                let pts = b.stay_points("disc_1", t);
                eprintln!(
                    "{new} {t} {} donor {} relays {}",
                    sites.len(),
                    sites.iter().filter(|s| s.emitter == "points_1").count(),
                    pts.iter()
                        .filter(|p| p.status == RelayStatus::Borrowed)
                        .count()
                );
            }
        }
    }
    Ok(())
}

fn hold(d: &mut Value, i: usize) -> &mut Value {
    &mut d["emitters"][i]["emission"]["behaviors"][3]["formation"]["track"]["keys"][0]["stay"]
}
#[test]
fn protected_slots_keep_identity_and_count_through_a_handoff() -> Result<()> {
    use mcfx::quality::{Band, Mode, Policy};
    let mut b = effect(&doc("ever"))?;
    let mut ids = vec![];
    for t in 90..=99 {
        let pts = b.stay_points("disc_1", t);
        let slots: Vec<_> = pts
            .iter()
            .filter(|p| p.protected)
            .map(|p| (p.birth, p.ordinal, p.index))
            .collect();
        if ids.is_empty() {
            ids = slots.clone();
        }
        assert_eq!(ids, slots);
        assert_eq!(ids.len(), 18);
        for tip in (0..60).step_by(10) {
            for k in [tip, (tip + 59) % 60, tip + 1] {
                assert!(ids.iter().any(|&(_, _, j)| j == k));
            }
        }
        let sites = b.frame(t)?;
        for p in pts.iter().filter(|p| p.protected) {
            let matches: Vec<_> = sites
                .iter()
                .filter(|s| s.emitter == "disc_1" && s.position == p.position)
                .collect();
            assert_eq!(matches.len(), 1);
            assert_eq!(Some(matches[0].dust.color), p.color);
            assert_ne!(matches[0].index & mcfx::effect::PROTECTED_INDEX, 0);
            if t == 97 {
                assert!(matches[0].dust.scale >= 0.46);
            }
            if t == 99 {
                assert!(matches[0].dust.scale < 0.22);
            }
        }
    }
    let r = b.stay_report("disc_1", 80, 0).unwrap();
    assert_eq!(
        (r.borrowed, r.peak, r.protected, r.alive_end),
        (45, 15, 18, 3)
    );
    assert_eq!(b.stay_transfer("points_1", 97), Some((11, 53)));
    assert_eq!(b.stay_transfer("points_1", 100), Some((0, 64)));
    assert!(b.stay_points("disc_1", 100).is_empty());
    let p = Policy {
        mode: Mode::Enforce,
        commands: 24,
        requested: 24,
        ..Default::default()
    };
    b.set_output(&p, Band::Near)?;
    let reduced = b.frame(97)?;
    assert_eq!(reduced.len(), 24);
    assert!(
        reduced
            .iter()
            .all(|s| s.index & mcfx::effect::PROTECTED_INDEX != 0)
    );
    Ok(())
}

#[test]
fn donors_are_shared_with_floor_limit_and_explicit_new_budget() -> Result<()> {
    let mut d = doc("ever");
    hold(&mut d, 0)["reserve"] = json!(62);
    hold(&mut d, 1)["reserve"] = json!(63);
    let e = effect(&d)?;
    assert_eq!(e.stay_transfer("points_1", 97), Some((1, 63)));
    let count = |e: &Effect, status| {
        ["disc_1", "disc_2"]
            .iter()
            .flat_map(|id| e.stay_points(id, 97))
            .filter(|p| p.status == status)
            .count()
    };
    assert_eq!(count(&e, RelayStatus::Missing), 10);
    assert_eq!(e.frame(97)?.len(), 308);
    assert!(e.stay_report("disc_1", 80, 0).unwrap().first_gap.is_some());
    for i in 0..2 {
        hold(&mut d, i)["reserve"] = json!(64);
    }
    hold(&mut d, 0)["limit"] = json!(2);
    hold(&mut d, 0)["extra"] = json!(3);
    let x = effect(&d)?;
    assert_eq!(x.stay_transfer("points_1", 97), Some((0, 64)));
    assert_eq!(count(&x, RelayStatus::Extra), 2);
    assert_eq!(x.frame(97)?.len(), 310);
    assert_eq!(x.load_profile().unwrap()[97].requested, 310);
    assert_eq!(
        x.counts.total,
        (0..184).map(|t| x.frame(t).unwrap().len()).sum::<usize>()
    );
    hold(&mut d, 0)["mode"] = json!("natural");
    let x = effect(&d)?;
    assert_eq!(count(&x, RelayStatus::Extra), 0);
    assert_eq!(x.stay_report("disc_1", 80, 0).unwrap().protected, 0);
    Ok(())
}
#[test]
fn weighting_promotes_one_position_and_rejects_invalid_stays() -> Result<()> {
    let mut d = doc("ever");
    let h = hold(&mut d, 0);
    h["weights"] = json!([[0, 0], [2, 100]]);
    h["points"] = json!(1);
    let e = effect(&d)?;
    let pts = e.stay_points("disc_1", 97);
    assert_eq!(
        pts.iter()
            .filter(|p| p.protected)
            .map(|p| p.index)
            .collect::<Vec<_>>(),
        [2]
    );
    for (field, v) in [
        ("ticks", json!(16)),
        ("ticks", json!(0)),
        ("ticks", json!(-1)),
        ("fade", json!(10)),
        ("spin", json!(1450)),
        ("color", json!([1, 0, 1.1])),
        ("weights", json!([[1, 100], [1, 50]])),
        ("weights", json!([[3, 101]])),
        ("size", json!(0.)),
        ("points", json!(0)),
        ("extra", json!(17000)),
        ("mode", json!("unknown")),
        ("donor", json!("disc_2")),
        ("donor", json!("missing")),
    ] {
        let mut bad = d.clone();
        hold(&mut bad, 0)[field] = v;
        assert!(effect(&bad).is_err(), "{field}");
    }
    let mut clipped = doc("gleam");
    clipped["emitters"][4]["emission"]["behaviors"][4]["formation"]["track"]["keys"][1]["stay"]["ticks"] =
        json!(6);
    let e = effect(&clipped)?;
    assert_eq!(
        e.stay_report("surface_stream_2", 180, 1).unwrap().clipped,
        3
    );
    Ok(())
}
