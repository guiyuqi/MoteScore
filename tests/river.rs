use anyhow::Result;
use mcfx::effect::Effect;
use serde_json::{Value, json};
fn doc(id: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json")).unwrap()).unwrap()
}
fn effect(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn close(a: [f64; 3], b: [f64; 3]) {
    assert!(
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-8),
        "{a:?} and {b:?}"
    );
}
#[test]
fn guided_variants_change_only_their_trajectory() -> Result<()> {
    for (a, b, row, peak, total) in [
        ("drift", "reed", 0, 176, 15472),
        ("firefly", "home", 4, 410, 54356),
    ] {
        let a = doc(a);
        let mut b = doc(b);
        let (x, y) = (effect(&a)?, effect(&b)?);
        let layer = &mut b["emitters"][row];
        let id = layer["id"].as_str().unwrap().to_owned();
        let g = layer["emission"]["behaviors"]
            .as_array_mut()
            .unwrap()
            .pop()
            .unwrap();
        assert_eq!(g["end"], 100);
        assert_eq!(g["kind"], "guide");
        for k in ["id", "label"] {
            b[k] = a[k].clone();
        }
        assert!(a == b);
        assert_eq!((x.counts.peak, y.counts.peak), (peak, peak));
        let mut count = 0;
        let mut changed = 0;
        for t in 0..184 {
            let (l, r) = (x.frame(t)?, y.frame(t)?);
            assert_eq!(l.len(), r.len());
            count += l.len();
            for (s, p) in l.iter().zip(r) {
                assert_eq!(
                    (s.emitter, s.index, s.dust.color, s.dust.scale),
                    (p.emitter, p.index, p.dust.color, p.dust.scale)
                );
                if p.position != s.position {
                    assert_eq!(s.emitter, id);
                    changed += 1;
                }
            }
            if let Some(tr) = x.particle_trace(&id, t, 0) {
                let q = y.particle_trace(&id, t, 0).unwrap();
                assert_eq!(
                    (tr.origin, tr.life, tr.path[0]),
                    (q.origin, q.life, q.path[0])
                );
                if q.path.len() == q.life as usize {
                    close(
                        *q.path.last().unwrap(),
                        serde_json::from_value(g["target"].clone())?,
                    );
                }
            }
        }
        assert_eq!(count, total);
        assert!(changed > 100);
    }
    let river = effect(&doc("river"))?;
    assert_eq!(river.counts.peak, 351);
    assert_eq!(
        river
            .load_profile()
            .unwrap()
            .iter()
            .map(|r| r.commands)
            .sum::<u64>(),
        31484
    );
    Ok(())
}
#[test]
fn percent_timing_and_last_transition_rescale_without_retiming_truncated_cohorts() -> Result<()> {
    let mut d = doc("reed");
    for n in [1, 2, 12, 20, 24, 72, 80] {
        d["emitters"][0]["emission"]["trail_ticks"] = json!(n);
        let e = effect(&d)?;
        let tr = e.particle_trace("disc_1", 2, 0).unwrap();
        assert_eq!(tr.life, n);
        assert_eq!(tr.windows[3], (((n - 1) * 15 + 50) / 100, n - 1));
        if n > 1 {
            close(*tr.path.last().unwrap(), [1.32, 5.12, 0.]);
        }
    }
    let full = effect(&d)?.particle_trace("disc_1", 81, 0).unwrap();
    d["timeline"]["duration_ticks"] = json!(90);
    d["emitters"][0]["schedule"]["end_tick"] = json!(90);
    d["emitters"].as_array_mut().unwrap().truncate(1);
    let short = effect(&d)?.particle_trace("disc_1", 81, 0).unwrap();
    assert_eq!(short.life, 80);
    assert_eq!(short.path, full.path[..9]);
    assert_eq!(short.windows, full.windows);
    Ok(())
}
#[test]
fn picker_selects_cohort_and_ordinal_and_matches_simulation_after_seeking() -> Result<()> {
    let a = doc("river");
    let e = effect(&a)?;
    for k in [2, 0, 1] {
        let tr = e.particle_trace("disc_1", 23, k).unwrap();
        for age in [44, 3, 37, 0, 19] {
            let t = 23 + age;
            let q = tr.path[age as usize];
            let found = e.pick_trace("disc_1", t, |p| {
                p.into_iter()
                    .zip(q)
                    .map(|(x, y)| (x - y).abs())
                    .sum::<f64>() as f32
            });
            assert_eq!(found, Some((23, k, 0.)));
            assert!(e.frame(t)?.iter().any(|s| s.position == q));
            assert_eq!(e.batch_positions("disc_1", 23, t)[k], q);
        }
    }
    assert!(e.particle_trace("disc_1", 184, 0).is_none());
    assert!(e.particle_trace("disc_1", 23, 3).is_none());
    let e = effect(&doc("home"))?;
    let tr = (0..184)
        .find_map(|t| e.particle_trace("surface_stream_2", t, 0))
        .unwrap();
    assert_eq!(tr.birth + 1, tr.released);
    assert_eq!(tr.active.len(), tr.path.len());
    assert!(tr.active[12].contains(&4));
    Ok(())
}
#[test]
fn path_space_width_curve_and_seed_are_reproducible() -> Result<()> {
    let mut d = doc("river");
    let trace = |d: &Value, i: usize| effect(d).unwrap().particle_trace("disc_1", 20, i).unwrap();
    let a = trace(&d, 0);
    let b = trace(&d, 1);
    close(a.path[71], b.path[71]);
    assert_ne!(a.path[35], b.path[35]);
    assert_eq!(a.path, trace(&d, 0).path);
    let op = &mut d["emitters"][0]["emission"]["behaviors"][3];
    op["width"] = json!(0.);
    op["curve"] = json!({"const":1.});
    close(trace(&d, 0).path[35], trace(&d, 1).path[35]);
    d["emitters"][0]["emission"]["behaviors"][3]["shared"] = json!(false);
    let tr = trace(&d, 0);
    let origin = tr.path[tr.windows[3].0 as usize];
    close(tr.path[71], [origin[0] + 1.32, origin[1] + 5.12, origin[2]]);
    d["emitters"][0]["emission"]["behaviors"][3]["curve"] = json!({"const":0.});
    let off = trace(&d, 0);
    d["emitters"][0]["emission"]["behaviors"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert_eq!(off.path, trace(&d, 0).path);
    Ok(())
}
#[test]
fn bad_knots_curves_and_timing_rejected() {
    for (field, v) in [
        ("end", json!(101)),
        ("percent", json!(false)),
        ("width", json!(-1)),
        ("variation", json!(1.1)),
        ("via", json!(vec![[0., 1., 2.]; 17])),
        ("curve", json!({"const":1.01})),
        (
            "curve",
            json!({"keyframes":[{"tick":30,"value":0},{"tick":30,"value":1}]}),
        ),
    ] {
        let mut d = doc("reed");
        d["emitters"][0]["emission"]["behaviors"][3][field] = v;
        assert!(effect(&d).is_err(), "{field}");
    }
}
#[test]
fn fade_completes_on_the_last_sample_of_a_short_lifetime() -> Result<()> {
    let mut d = doc("drift");
    d["emitters"][0]["emission"]["trail_ticks"] = json!(12);
    d["emitters"][0]["emission"]["behaviors"] =
        json!([{"kind":"fade","percent":true,"start":48,"end":100,"strength":0.9}]);
    let e = effect(&d)?;
    assert!((e.frame(12)?[0].dust.scale - 0.047).abs() < 1e-8);
    Ok(())
}

#[test]
fn orbit_rotates_about_the_selected_center_and_variation_replays() -> Result<()> {
    let mut d = doc("drift");
    let p = &mut d["emitters"][0]["emission"];
    p["behaviors"] = json!([{"kind":"orbit","start":0,"end":3,"strength":90.,"target":[1.,0.,0.]}]);
    p["speed"] = json!({"const":0.});
    p["variation"] = json!(0.);
    let tr = |d: &Value| {
        effect(d)
            .unwrap()
            .particle_trace("disc_1", 2, 0)
            .unwrap()
            .path
    };
    let path = tr(&d);
    let [x, y, z] = path[0];
    close(path[2], [2. - x, y, -z]);
    close(path[4], path[0]);
    close(path[6], path[0]);
    d["emitters"][0]["emission"]["behaviors"][0]["variation"] = json!(0.8);
    let varied = tr(&d);
    assert_ne!(varied[2], path[2]);
    assert_eq!(varied, tr(&d));
    Ok(())
}
