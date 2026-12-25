use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::{Value, json};
fn doc(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
fn effect(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}

#[test]
fn sequence44_reuses_every_emission_and_keeps_the_clock() -> Result<()> {
    for (old, new, peak, total, assigned) in [
        ("crown", "aster", 351, 31484, 332),
        ("lune", "bow", 176, 15472, 174),
        ("dew", "pearl", 410, 54356, 42),
    ] {
        let a = doc(old);
        let mut b = doc(new);
        let (x, y) = (effect(&a)?, effect(&b)?);
        let mut paths = vec![];
        let mut count = 0;
        for layer in b["emitters"].as_array_mut().unwrap() {
            let id = layer["id"].as_str().unwrap().to_owned();
            if let Some(rows) = layer
                .pointer_mut("/emission/behaviors")
                .and_then(Value::as_array_mut)
            {
                for (i, op) in rows.iter_mut().enumerate() {
                    if !op["formation"]["track"].is_object() {
                        continue;
                    }

                    let keys = op["formation"]
                        .as_object_mut()
                        .unwrap()
                        .remove("track")
                        .unwrap();
                    let r = y.formation_report(&id).unwrap();
                    assert_eq!(r.beats, x.formation_report(&id).unwrap().beats);
                    let m = y.guide_summary(&id, i, 10000).unwrap();
                    assert_eq!((m.off, m.missed, m.cut), (0, 0, 0));
                    for (j, k) in keys["keys"].as_array().unwrap().iter().enumerate() {
                        let mut ready = 0;
                        let mut peak = 0f64;
                        for (&t, &n) in &r.beats {
                            let s = y.formation_stage(&id, t, j, 0.14).unwrap();
                            assert_eq!(s.total, n);
                            assert_eq!(s.total, s.alive + s.early + s.late);
                            assert_eq!(s.links.iter().filter(|l| l.alive).count(), s.alive);
                            assert_eq!(
                                s.coverage.iter().find(|p| k["at"] == p.0).unwrap().1,
                                s.alive
                            );
                            assert_eq!(s.first_loss.is_none(), s.total == s.alive);
                            if j > 0 {
                                let prev = y.formation_stage(&id, t, j - 1, 0.14).unwrap();
                                for (a, b) in prev.links.iter().zip(&s.links) {
                                    assert_eq!(
                                        (a.birth, a.ordinal, a.dest),
                                        (b.birth, b.ordinal, b.source)
                                    );
                                }
                            }
                            if t == 80 || t == 183 || t == 105 && new == "bow" {
                                eprintln!(
                                    "{new} {id} {t} key {j} {}/{} misses {}+{} best {:?} peak {:.4} cross {}",
                                    s.alive,
                                    s.total,
                                    s.early,
                                    s.late,
                                    s.recommended,
                                    s.peak,
                                    s.crossings
                                );
                            }
                            peak = peak.max(s.peak);
                            ready += s.alive;
                        }
                        eprintln!(
                            "{new} {id} key {j} all {ready}/{} peak {peak:.3}",
                            r.assigned
                        );
                        if new == "bow" && j == 3 {
                            assert_eq!(ready, 174);
                        }
                    }
                    paths.push(id.clone());
                    count += r.assigned;
                }
            }
        }
        assert_eq!(count, assigned);
        for k in ["id", "label"] {
            b[k] = a[k].clone();
        }
        assert!(a == b);
        assert_eq!((x.counts.peak, y.counts.peak), (peak, peak));
        let mut sent = 0;
        let mut changed = 0;
        for t in (0..184).rev() {
            let (p, q) = (x.frame(t)?, y.frame(t)?);
            sent += q.len();
            assert_eq!(p.len(), q.len());
            for (l, r) in p.iter().zip(q) {
                assert_eq!(
                    (l.emitter, l.index, l.dust.color, l.dust.scale),
                    (r.emitter, r.index, r.dust.color, r.dust.scale)
                );
                if l.position != r.position {
                    assert!(paths.iter().any(|id| id == l.emitter));
                    changed += 1
                }
            }
        }
        assert_eq!(sent, total);
        assert!(changed > 100);
    }
    Ok(())
}
fn score(formation: Value) -> Value {
    let mut d = doc("reed");
    d["emitters"][0]["emission"]["behaviors"] = json!([{"kind":"guide","start":0,"end":71,"strength":1.,"shared":true,"target":[0.,3.,1.],"tempo":{"arrival":25},"formation":formation}]);
    d
}

#[test]
fn sequence44_mappings_and_tweens_use_fixed_particle_ids() -> Result<()> {
    for map in ["order", "shortest", "contour", "lifetime", "manual"] {
        for (j, motion) in [
            "line", "curve", "spiral", "outline", "radial", "wave", "random",
        ]
        .iter()
        .enumerate()
        {
            let k = json!({"at":0,"mapping":map,"motion":motion,"pose":{"shape":"petal","radius":2.,"phase":17.},"pins":[[0,3],[3,4],[9,40]],"ease":(["linear","smooth","in","out"][j%4])});
            let d = score(
                json!({"direct":true,"track":{"start":-14,"keys":[k,{"at":5,"pose":{"shape":"layer","layer":"points_1"}}]}}),
            );
            let fx = effect(&d)?;
            let s = fx.formation_stage("disc_1", 25, 0, 0.1).unwrap();
            let mut slots = s.links.iter().map(|p| p.dest).collect::<Vec<_>>();
            slots.sort_unstable();
            assert_eq!(slots, (0..48).collect::<Vec<_>>());
            let mut h = 0.;
            for link in &s.links {
                if map == "order" {
                    assert_eq!(link.dest, link.source);
                }
                if map == "manual" && [0, 3, 9].contains(&link.source) {
                    assert_eq!(
                        link.dest,
                        match link.source {
                            0 => 3,
                            3 => 4,
                            _ => 40,
                        }
                    );
                }
                let tr = fx
                    .particle_trace("disc_1", link.birth, link.ordinal)
                    .unwrap();
                if link.alive {
                    for (a, b) in tr.path[(25 - link.birth) as usize].iter().zip(link.to) {
                        assert!((a - b).abs() < 1e-8);
                    }
                }
                if link.birth < 22 {
                    h += tr.path[(22 - link.birth) as usize][1];
                }
            }
            assert!(h.is_finite());
            assert!(fx.formation_stage("disc_1", 24, 0, 0.1).is_none());
        }
    }
    Ok(())
}

#[test]
fn sequence44_hold_and_scatter_do_not_renumber_survivors() -> Result<()> {
    let before = effect(&doc("crown"))?;
    let fx = effect(&doc("aster"))?;
    for t in [84, 80, 82] {
        let points = |e: &Effect| {
            e.formation_density(None, t, 0.14)
                .points
                .into_iter()
                .map(|p| p.at)
                .collect::<Vec<_>>()
        };
        assert_eq!(points(&before), points(&fx));
    }
    for (id, n) in [("disc_1", 30), ("disc_2", 14)] {
        let a = fx.formation_stage(id, 80, 0, 0.14).unwrap();
        let b = fx.formation_stage(id, 80, 1, 0.14).unwrap();
        assert_eq!(a.alive, n);
        assert_eq!(a.recommended, Some(5));
        assert!(b.peak < 1e-9);
        for (p, q) in a.links.iter().zip(b.links) {
            assert_eq!(p.dest, q.dest);
            assert_eq!(p.to, q.to);
        }
    }
    assert_eq!(fx.formation_density(None, 90, 0.14).total, 44);
    Ok(())
}
#[test]
fn sequence44_rejects_ambiguous_or_unbounded_edits() {
    let key = json!({"at":5,"pose":{"shape":"ring"}});
    let track = json!({"start":0,"keys":[key]});
    for (path, value) in [
        ("/start", json!(5)),
        ("/keys", json!([])),
        ("/keys", json!([key, key])),
        (
            "/keys",
            json!(
                (1..=25)
                    .map(|at| json!({"at":at,"pose":{}}))
                    .collect::<Vec<_>>()
            ),
        ),
        ("/keys/0/at", json!(81)),
        ("/keys/0/pose", json!({"track":track})),
        (
            "/keys/0/pose",
            json!({"shape":"layer","layer":"no_such_layer"}),
        ),
        ("/keys/0", json!({"at":1,"pose":{},"pins":[[1,0],[2,0]]})),
        ("/keys/0", json!({"at":1,"pose":{},"pins":[[0,1],[0,2]]})),
        ("/keys/0", json!({"at":1,"pose":{},"stagger":1})),
        ("/keys/0", json!({"at":1,"pose":{},"offset":[1,2,1001]})),
    ] {
        let mut bad = track.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(effect(&score(json!({"track":bad}))).is_err(), "{bad}");
    }
    assert!(
        effect(&score(
            json!({"slots":97,"track":{"start":0,"keys":[{"at":1,"pose":{},"mapping":"shortest"}]}})
        ))
        .is_err()
    );
}

#[test]
fn sequence44_minimum_distance_preserves_a_rotated_ring_and_avoids_crossing() -> Result<()> {
    // A half-turn maps every position to its antipode in one tick under
    // order mapping. The closest solution is a zero-distance permutation.
    let inspect = |map: &str| -> Result<_> {
        let f = effect(&score(json!({
            "shape":"ring","order":"birth","direct":true,
            "track":{"start":0,"keys":[{"at":1,"mapping":map,"pose":{"shape":"ring","phase":180.}}]}
        })))?;
        Ok(f.formation_stage("disc_1", 25, 0, 0.14).unwrap())
    };
    let original = inspect("order")?;
    assert_eq!(original.total, 48);
    assert!(original.crossings > 0);
    for map in ["shortest", "contour"] {
        let s = inspect(map)?;
        assert_eq!(s.crossings, 0);
        for p in s.links {
            assert_eq!(p.dest, (p.source + 24) % 48);
            assert!(p.from.iter().zip(p.to).all(|(a, b)| (a - b).abs() < 1e-8));
        }
    }
    Ok(())
}

#[test]
fn sequence44_retiming_reaches_the_predicted_members_without_reemission() -> Result<()> {
    let mut d = doc("aster");
    let old = effect(&d)?;
    let s = old.formation_stage("disc_1", 80, 0, 0.14).unwrap();
    let at = s.recommended.unwrap();
    d["emitters"][0]["emission"]["behaviors"][3]["formation"]["track"]["keys"][0]["at"] = json!(at);
    let new = effect(&d)?;
    let shifted = new.formation_stage("disc_1", 80, 0, 0.14).unwrap();
    assert_eq!(shifted.alive, 45);
    assert_eq!(
        s.coverage.iter().find(|v| v.0 == at).unwrap().1,
        shifted.alive
    );
    for (p, q) in s.links.iter().zip(&shifted.links) {
        assert_eq!((p.birth, p.ordinal, p.dest), (q.birth, q.ordinal, q.dest));
    }
    for t in 0..184 {
        assert_eq!(old.frame(t)?.len(), new.frame(t)?.len());
    }
    let late = effect(&doc("pearl"))?
        .formation_stage("surface_stream_2", 183, 2, 0.14)
        .unwrap();
    assert_eq!(
        (late.total, late.early, late.late, late.alive),
        (6, 0, 6, 0)
    );
    assert_eq!(late.recommended, Some(5));
    let early = effect(&score(
        json!({"track":{"start":-80,"keys":[{"at":-79,"pose":{}}]}}),
    ))?
    .formation_stage("disc_1", 25, 0, 0.14)
    .unwrap();
    assert_eq!(early.total, early.early);
    assert!(early.recommended.is_some_and(|n| n > -25 && n <= 0));
    Ok(())
}
