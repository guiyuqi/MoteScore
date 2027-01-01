//! Pure playback invariants that don't depend on a GUI layout or an Observer profile.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    ride::{edit, modulation::Modulator},
};
use serde_json::{Value, json};
fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn fixture() -> Value {
    let mut d: Value = serde_json::from_str(include_str!("../examples/share86.mcfx.json")).unwrap();
    d["modulators"] = json!([{"id":"air","clock":"local","shape":"envelope","attack":4,"hold":1,"release":5,
       "bindings":[{"clip":"pool","channel":"light","curve":[[0,0.5],[1,1]]}]}]);
    d
}
#[test]
fn three_clocks_waveforms_and_spatial_delay() -> Result<()> {
    let mut m: Modulator = serde_json::from_value(fixture()["modulators"][0].clone())?;
    let x = |m: &Modulator, t| m.sample(t, 10, [3., 0., 0.], 0);
    assert_eq!(
        [9, 10, 12, 14, 15, 20].map(|t| x(&m, t)),
        [0., 0., 0.5, 1., 1., 0.]
    );
    m.speed = 1.5;
    m.range = 6.;
    assert_eq!(x(&m, 16), 0.5);
    assert_eq!(x(&m, 14), 0.25);
    m.clock = "trigger".into();
    m.delay = 4;
    assert_eq!(x(&m, 70), 0.5);
    m.invert = true;
    assert_eq!(x(&m, 73), 0.);
    m.clock = "global".into();
    m.speed = 0.;
    m.range = 0.;
    m.invert = false;
    m.delay = 0;
    for shape in ["triangle", "sine", "pulse", "noise", "saw"] {
        m.shape = shape.into();
        let a: Vec<_> = (0..80).map(|t| x(&m, t)).collect();
        assert!(a.iter().all(|v| (0.0..=1.).contains(v)) && a.windows(2).any(|w| w[0] != w[1]));
        for t in (0..80).rev() {
            assert_eq!(a[t], x(&m, t as u32))
        }
        if shape == "noise" {
            m.seed += 1;
            assert_ne!(a[7], x(&m, 7));
        }
    }
    m.shape = "triangle".into();
    m.smooth = 1;
    assert!((x(&m, 20) - 0.975).abs() < 1e-12);
    Ok(())
}
#[test]
fn shared_clip_restarts_for_every_contact_and_key_is_local() -> Result<()> {
    let mut d = fixture();
    let raw = serde_json::from_str(include_str!("../examples/share86.mcfx.json"))?;
    let base = parse(&raw)?;
    let all = parse(&d)?;
    d["modulators"][0]["bindings"][0]["key"] = json!("k90");
    let first = parse(&d)?;
    let mut changed = [0; 3];
    for t in 0..240 {
        let a = base.frame(t)?;
        let b = all.frame(t)?;
        let c = first.frame(t)?;
        assert_eq!(a.len(), b.len());
        assert_eq!(a.len(), c.len());
        for ((x, y), z) in a.iter().zip(&b).zip(&c) {
            assert_eq!(x.position, y.position);
            if x.dust != y.dust {
                assert!(matches!(x.emitter, "water" | "spray"));
                let i = [90, 135, 171].partition_point(|&tick| tick <= t) - 1;
                changed[i] += 1;
                if t < 135 {
                    assert_eq!(z, y);
                } else if t >= 171 {
                    assert_eq!(z, x);
                }
            }
        }
    }
    assert!(changed.into_iter().all(|n| n > 0));
    Ok(())
}
#[test]
fn layer_transform_and_grain_are_real_and_bypass_is_exact() -> Result<()> {
    let mut d: Value = serde_json::from_str(include_str!("../examples/ring.mcfx.json"))?;
    let base = parse(&d)?;
    let m = json!({"id":"star","curve":[[0,0],[17,1]],"bindings":[
        {"layer":"ring","channel":"y","curve":[[0,0],[1,3]]},
        {"layer":"ring","channel":"grain","curve":[[0,1],[1,0.5]]}]});
    let ops = serde_json::from_value(json!([{"op":"modulator","modulator":m}]))?;
    d = edit::apply(&d, ops)?;
    let fx = parse(&d)?;
    d["modulators"][0]["enabled"] = json!(false);
    let muted = parse(&d)?;
    let removed = parse(&edit::apply(
        &d,
        vec![edit::Edit::RemoveModulator { id: "star".into() }],
    )?)?;
    let mut visible = 0;
    for t in [30, 17, 39, 2, 1, 0, 17] {
        let a = base.frame(t)?;
        let b = fx.frame(t)?;
        assert_eq!(a, muted.frame(t)?);
        assert_eq!(a, removed.frame(t)?);
        assert_eq!(a.len(), b.len());
        if t >= 17 {
            for (p, q) in a.iter().zip(b) {
                assert_eq!(q.position[1], p.position[1] + 3.);
                assert_eq!(q.dust.scale, p.dust.scale * 0.5);
                visible += 1;
            }
        }
    }
    assert!(visible > 0);
    Ok(())
}
#[test]
fn invalid_bindings_and_trigger_feedback_rejected() -> Result<()> {
    for bad in [
        json!({"clock":"scene"}),
        json!({"smooth":33}),
        json!({"speed":1,"direction":[0,0,0]}),
        json!({"shape":"curve","curve":[[0,1],[0,0]]}),
        json!({"bindings":[]}),
    ] {
        let mut d = fixture();
        d["modulators"][0]
            .as_object_mut()
            .unwrap()
            .extend(bad.as_object().unwrap().clone());
        assert!(parse(&d).is_err());
    }
    for key in ["layer", "clip", "ride"] {
        let mut d = fixture();
        let id = d["rides"][0]["id"].clone();
        d["modulators"][0]["bindings"][0] = json!({key:if key=="ride"{id}else{json!("unknown")},"channel":"x","curve":[[0,0],[1,1]]});
        assert!(parse(&d).is_err());
    }
    let d = fixture();
    assert!(edit::apply(&d, vec![edit::Edit::Unclip { id: "pool".into() }]).is_err());
    Ok(())
}
