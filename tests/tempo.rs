use anyhow::Result;
use mcfx::effect::{Arrival, Effect};
use serde_json::{Value, json};
fn doc(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
fn effect(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
#[test]
fn tempo42_score_and_frame_invariants() -> Result<()> {
    for (old, new, peak, total) in [
        ("river", "even", 351, 31484),
        ("river", "tempo", 351, 31484),
        ("reed", "line", 176, 15472),
        ("home", "chime", 410, 54356),
    ] {
        let a = doc(old);
        let mut b = doc(new);
        let (x, y) = (effect(&a)?, effect(&b)?);
        let mut paths = vec![];
        for layer in b["emitters"].as_array_mut().unwrap() {
            let id = layer["id"].as_str().unwrap().to_owned();
            if let Some(rows) = layer
                .pointer_mut("/emission/behaviors")
                .and_then(Value::as_array_mut)
            {
                for (i, op) in rows.iter_mut().enumerate() {
                    if op["kind"] != "guide" {
                        continue;
                    }
                    let clock = op.as_object_mut().unwrap().remove("tempo").unwrap();
                    if new == "even" {
                        assert_eq!(clock, json!({}));
                    }
                    let report = y.guide_summary(&id, i, 10000).unwrap();
                    eprintln!("{new} {id} {report:?}");
                    assert!(report.total > 0 && !report.limited);
                    assert_eq!(report.total, report.beats.values().sum::<usize>());
                    if new == "tempo" {
                        assert!(report.beats.keys().all(|t| t % 20 == 0));
                    }
                    if new == "chime" {
                        assert!(report.beats.keys().all(|t| *t == 183 || t % 9 == 6));
                    }
                    paths.push(id.clone());
                }
            }
        }
        for k in ["id", "label"] {
            b[k] = a[k].clone();
        }
        assert!(a == b, "{new} should differ only in clocks and name");
        assert_eq!((x.counts.peak, y.counts.peak), (peak, peak));
        let mut changed = 0;
        let mut sent = 0;
        for t in 0..184 {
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
            for id in &paths {
                if let Some(tr) = x.particle_trace(id, t, 0) {
                    let other = y.particle_trace(id, t, 0).unwrap();
                    assert_eq!(
                        (tr.origin, tr.life, tr.path[0]),
                        (other.origin, other.life, other.path[0])
                    );
                }
            }
        }
        assert_eq!(sent, total);
        assert!(changed > 100)
    }
    Ok(())
}
fn straight(clock: Value) -> Value {
    let mut d = doc("reed");
    d["emitters"][0]["emission"]["behaviors"] = json!([{"kind":"guide","start":0,"end":71,"strength":1.,
        "target":[0.,0.,10.],"via":[[0.,0.,0.2],[0.,0.,1.4]],"tempo":clock}]);
    d
}
#[test]
fn tempo42_clocks_pauses_and_cutoffs() -> Result<()> {
    for (clock, due, result) in [
        (json!({}), 72, Arrival::OnTime),
        (json!({"speed":0.3}), 35, Arrival::OnTime),
        (json!({"duration":32}), 33, Arrival::OnTime),
        (json!({"arrival":25}), 25, Arrival::OnTime),
        (json!({"arrival":0}), 0, Arrival::MissedBeat),
        (json!({"arrival":80}), 80, Arrival::CutShort),
        (
            json!({"arrival":0,"period":10,"lead":15}),
            20,
            Arrival::OnTime,
        ),
    ] {
        let fx = effect(&straight(clock.clone()))?;
        let tr = fx.particle_trace("disc_1", 1, 0).unwrap();
        let r = fx.guide_motion("disc_1", 0, &tr).unwrap();
        assert_eq!((r.due, r.arrival), (due, result));
        assert!((r.length - 10.).abs() < 1e-8);
        if result == Arrival::OnTime {
            let step = clock["speed"].as_f64().unwrap_or(10. / (due - 1) as f64);
            for (i, p) in tr.path.iter().enumerate() {
                assert!((p[2] - tr.path[0][2] - (i as f64 * step).min(10.)).abs() < 0.0003)
            }
        }
        if result == Arrival::CutShort {
            assert!(r.end_error > 0.9);
        }
    }
    let fx = effect(&straight(
        json!({"duration":20,"progress":{"keyframes":[{"tick":0,"value":0.},{"tick":30,"value":0.5},{"tick":70,"value":0.5},{"tick":100,"value":1.}]}}),
    ))?;
    let tr = fx.particle_trace("disc_1", 1, 0).unwrap();
    assert_eq!(fx.guide_motion("disc_1", 0, &tr).unwrap().pauses, 8);
    let mut d = straight(json!({"speed":0.04}));
    let b = &mut d["emitters"][0]["emission"]["behaviors"][0];
    b["via"] = json!([]);
    b["target"] = json!([0., 0., 0.]);
    let fx = effect(&d)?;
    let tr = fx.particle_trace("disc_1", 1, 0).unwrap();
    assert!(tr.path.iter().all(|p| *p == tr.path[0]));
    Ok(())
}
#[test]
fn tempo42_invalid_clocks() {
    for c in [
        json!({"duration":0}),
        json!({"speed":0.}),
        json!({"speed":1,"arrival":22}),
        json!({"period":1}),
        json!({"arrival":23,"lead":3}),
        json!({"progress":{"const":1}}),
        json!({"progress":{"keyframes":[{"tick":0,"value":0},{"tick":20,"value":0.7},{"tick":50,"value":0.2},{"tick":100,"value":1}]}}),
        json!({"progress":{"keyframes":[{"tick":0,"value":0,"easing":"step"},{"tick":100,"value":1}]}}),
    ] {
        assert!(effect(&straight(c)).is_err())
    }
}
