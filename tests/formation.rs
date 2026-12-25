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
fn formation43_reuses_every_emission_and_keeps_the_clock() -> Result<()> {
    for (old, new, peak, total, assigned) in [
        ("tempo", "crown", 351, 31484, 332),
        ("line", "lune", 176, 15472, 174),
        ("chime", "dew", 410, 54356, 42),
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
                    if op.as_object_mut().unwrap().remove("formation").is_none() {
                        continue;
                    }
                    let r = y.formation_report(&id).unwrap();
                    let motion = y.guide_summary(&id, i, 10000).unwrap();
                    eprintln!("{new} {id} {r:?} {motion:?}");
                    assert_eq!(r.assigned, r.total);
                    assert_eq!(r.beats, motion.beats);
                    assert_eq!(r.beats, x.guide_summary(&id, i, 10000).unwrap().beats);
                    assert_eq!((motion.off, motion.missed, motion.cut), (0, 0, 0));
                    if new == "crown" && id == "disc_1" {
                        assert_eq!((r.short, r.no_tail), (48, 12));
                    } else {
                        assert_eq!(r.short, 0);
                    }
                    if new == "lune" {
                        assert_eq!(r.no_tail, 174);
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
#[test]
fn formation43_slots_survive_seek_and_expiry() -> Result<()> {
    let fx = effect(&doc("crown"))?;
    let d = fx.formation_density(None, 80, 0.14);
    assert_eq!((d.total, d.coincident), (80, 80));
    let next = fx.formation_density(None, 84, 0.14);
    assert_eq!((next.total, next.coincident, next.close), (68, 0, 0));
    assert!(next.min > 0.17);
    for id in ["disc_1", "disc_2"] {
        let late = fx.formation_density(Some(id), 84, 0.14);
        let all = fx.formation_density(Some(id), 80, 0.14);
        let copy = effect(&doc("crown"))?.formation_density(Some(id), 84, 0.14);
        for (p, again) in late.points.iter().zip(copy.points) {
            let start = all
                .points
                .iter()
                .find(|q| (p.birth, p.ordinal) == (q.birth, q.ordinal))
                .unwrap();
            assert_eq!((start.index, start.count), (p.index, p.count));
            assert_eq!(p.count, all.total);
            assert_eq!(p.at, again.at);
            assert_eq!(p.at, p.destination);
        }
    }
    let dew = effect(&doc("dew"))?;
    let last = dew.formation_density(None, 183, 0.14);
    assert_eq!(last.total, 7);
    assert_eq!(last.points.iter().filter(|m| m.due == 183).count(), 6);
    assert_eq!(dew.formation_density(None, 184, 0.14).total, 0);
    Ok(())
}
fn score(formation: Value) -> Value {
    let mut d = doc("reed");
    d["emitters"][0]["emission"]["behaviors"] = json!([{"kind":"guide","start":0,"end":71,"strength":1.,"shared":true,"target":[0.,3.,1.],"tempo":{"arrival":25},"formation":formation}]);
    d
}
#[test]
fn formation43_shapes_orders_and_limits() -> Result<()> {
    for shape in [
        "point", "ring", "arc", "helix", "sphere", "petal", "path", "layer",
    ] {
        for order in ["birth", "spread", "nearest", "color"] {
            let d = score(
                json!({"shape":shape,"order":order,"reverse":true,"direct":true,"points":[[0,0,0],[1,0,0],[1,3,0]],"layer":"points_1"}),
            );
            let fx = effect(&d)?;
            let at = fx.formation_density(None, 25, 0.005);
            assert_eq!(at.total, 48);
            let mut indices = at.points.iter().map(|m| m.index).collect::<Vec<_>>();
            indices.sort_unstable();
            assert_eq!(indices, (0..48).collect::<Vec<_>>());
            assert!(at.points.iter().all(|p| p.at.iter().all(|x| x.is_finite())));
            assert_eq!(
                at.coincident,
                match shape {
                    "point" => 48,
                    // 48 slots address 32 material vertices. Sixteen pairs must overlap.
                    "layer" => 32,
                    _ => 0,
                },
                "{shape} {order}"
            );
            assert_eq!(fx.formation_outline("disc_1", 25, [0.; 3]).len(), 128);
            assert!(fx.formation_report("disc_1").unwrap().cut > 0);
        }
    }
    let mut d = score(json!({"direct":true}));
    d["emitters"][0]["emission"]["rate"] = json!({"const":24});
    let fx = effect(&d)?;
    let heat = fx.formation_density(None, 25, 0.01);
    assert!(heat.limited());
    assert_eq!(heat.points.len(), 512);
    assert_eq!(heat.total, 576);
    Ok(())
}
#[test]
fn formation43_moving_surface_and_validation() -> Result<()> {
    let mut dew = doc("dew");
    dew["emitters"][4]["emission"]["behaviors"][4]["formation"] =
        json!({"shape":"layer","order":"nearest","layer":"surface_1","direct":true,"slots":9});
    let fx = effect(&dew)?;
    assert_eq!(
        fx.formation_report("surface_stream_2").unwrap().assigned,
        42
    );
    let sample = |t| fx.formation_outline("surface_stream_2", t, [0.; 3]);
    assert_ne!(sample(78), sample(140));
    for f in [
        json!({"slots":16385}),
        json!({"expand":0}),
        json!({"shape":"path","points":[[0,0,1],[0,0,1]]}),
        json!({"shape":"layer","layer":"missing"}),
        json!({"tilt":361}),
        json!({"order":"nearest","slots":513}),
        json!({"shape":"unknown"}),
        json!({"wrong":true}),
    ] {
        assert!(effect(&score(f.clone())).is_err(), "{f}");
    }
    let mut d = score(json!({}));
    let op = &mut d["emitters"][0]["emission"]["behaviors"][0];
    op["enabled"] = json!(false);
    assert!(effect(&d)?.formation_report("disc_1").is_none());
    let mut invalid = score(json!({}));
    invalid["emitters"][0]["emission"]["behaviors"][0] = json!({"kind":"float","formation":{}});
    assert!(effect(&invalid).is_err());
    Ok(())
}

#[test]
fn formation43_arrival_actions_use_the_beat_and_keep_base_motion() -> Result<()> {
    let doc = score(
        json!({"shape":"ring","order":"birth","radius":2,"delay":2,"expand":4,
        "spin":90,"spin_start":6,"hold":2,"collapse":4,"scatter":1}),
    );
    let mut original = doc.clone();
    original["emitters"][0]["emission"]["behaviors"][0]
        .as_object_mut()
        .unwrap()
        .remove("formation");
    let (base, fx) = (effect(&original)?, effect(&doc)?);
    // The first slot starts at local +X. Compare displacement so the
    // assertion also covers continuing life and force-field motion.
    let a = base.particle_trace("disc_1", 1, 0).unwrap();
    let b = fx.particle_trace("disc_1", 1, 0).unwrap();
    assert_eq!(
        (a.life, a.released, a.path.len()),
        (b.life, b.released, b.path.len())
    );
    let offset = |age: usize| -> [f64; 3] {
        let i = 25 + age - 1;
        std::array::from_fn(|axis| b.path[i][axis] - a.path[i][axis])
    };
    assert_eq!(&a.path[..27], &b.path[..27]);
    for (age, expected) in [
        (2, [0., 0., 0.]),
        (4, [1., 0., 0.]),
        (6, [2., 0., 0.]),
        (7, [0., 2., 0.]),
        (8, [-2., 0., 0.]),
        (10, [1.5, 0., 0.]),
        (12, [-1., 0., 0.]),
    ] {
        assert!(
            offset(age)
                .iter()
                .zip(expected)
                .all(|(v, x)| (v - x).abs() < 1e-7),
            "{age} {:?}",
            offset(age)
        );
    }
    let mut direct = doc;
    direct["emitters"][0]["emission"]["behaviors"][0]["formation"] =
        json!({"order":"birth","direct":true,"approach":5,"radius":2});
    let direct = effect(&direct)?;
    let tr = direct.particle_trace("disc_1", 1, 0).unwrap();
    assert_eq!(&tr.path[..20], &a.path[..20]);
    assert_ne!(tr.path[20], a.path[20]);
    assert_eq!(tr.path[24], [2., 3., 1.]);
    Ok(())
}
