use anyhow::Result;
use mcfx::effect::{Effect, PROTECTED_INDEX};
use serde_json::{Value, json};

fn setup() -> Value {
    let layer = |id: &str, settings: Value| {
        json!({"id":id,"source":{"type":"generator","kind":"ink_stroke","settings":settings},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":40,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}}})
    };
    json!({"format":"mc-particle-effect","id":"branch","schema_version":1,"minecraft_version":"1.21.8",
    "timeline":{"duration_ticks":40,"loop":false},
    "emitters":[
      layer("child",json!({"points":[[2,3,1],[1,0,0]],"bind":{"parent":"branch","arc":0.63,"master":"leaf","scale":2}})),
      layer("leaf",json!({"points":[[1,1,0],[1,2,0]],"bind":{"parent":"branch","arc":0.8,"release":19,"spin":3.4}})),
      layer("branch",json!({"points":[[0,0,0],[0,4,0]],"count":8,"flex":{"pin":0.25,"length":1,"keys":[{"tick":0,"delta":[0,0,0]},{"tick":30,"delta":[3,0,1]}]}}))
    ]})
}
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}
#[test]
fn slots_are_stable_and_never_consume_an_extra_particle() -> Result<()> {
    let mut d = setup();
    let a = parse(&d)?;
    d["emitters"][2]["source"]["settings"]["count"] = json!(65);
    let b = parse(&d)?;
    for t in (0..40).rev() {
        let socket = a.stroke_anchor("branch", t, 0.63).unwrap();
        assert_eq!(socket, b.stroke_anchor("branch", t, 0.63).unwrap());
        let q = |s| a.stroke_anchor("child", t, s).unwrap();
        assert!(dist(q(0.), socket) < 1e-9);
        assert!((dist(q(0.), q(1.)) - 2.).abs() < 1e-9);
        assert_eq!(a.stroke_anchor("branch", t, 0.25), Some([0., 1., 0.]));
        let arc = |i| {
            a.stroke_anchor("branch", t, 0.25 + 0.75 * i as f64 / 32.)
                .unwrap()
        };
        let length: f64 = (0..32).map(|i| dist(arc(i), arc(i + 1))).sum();
        assert!((length - 3.).abs() < 1e-8);
        let frame = a.frame(t)?;
        assert_eq!(frame.len(), 72);
        assert!(
            frame
                .iter()
                .filter(|p| p.emitter == "branch" && p.index & PROTECTED_INDEX != 0)
                .count()
                >= 3
        );
    }
    d["emitters"][1]["source"]["settings"]["points"][1] = json!([1, 4, 0]);
    let c = parse(&d)?;
    assert!(
        (dist(
            c.stroke_anchor("child", 23, 0.).unwrap(),
            c.stroke_anchor("child", 23, 1.).unwrap()
        ) - 6.)
            .abs()
            < 1e-8
    );
    Ok(())
}
#[test]
fn rejects_cycles_missing_templates_and_bad_clocks() {
    for (index, key, v) in [
        (2, "bind", json!({"parent":"leaf"})),
        (1, "bind", json!({"parent":"branch","master":"child"})),
        (0, "bind", json!({"parent":"branch","master":"unknown"})),
        (0, "bind", json!({"parent":"x"})),
        (0, "bind", json!({"parent":"leaf","release":40})),
        (0, "bind", json!({"parent":"branch","arc":1.0001})),
        (2, "flex", json!({"pin":1.0})),
        (
            2,
            "flex",
            json!({"keys":[{"tick":3,"delta":[0,0,0]},{"tick":3,"delta":[1,1,0]}]}),
        ),
    ] {
        let mut d = setup();
        d["emitters"][index]["source"]["settings"][key] = v;
        assert!(parse(&d).is_err(), "{d}");
    }
}
#[test]
fn hiding_a_parent_hides_its_descendants_without_hiding_the_template() -> Result<()> {
    let mut d = setup();
    d["emitters"][0]["source"]["settings"]["bind"] = json!({"parent":"leaf","arc":0.5});
    d["emitters"][1]["enabled"] = json!(false);
    let a = parse(&d)?;
    assert_eq!(a.frame(23)?.len(), 8);
    assert!(a.stroke_anchor("child", 23, 0.).is_none());
    Ok(())
}

#[test]
fn single_slot_retains_ancestor_even_in_reverse_document_order() -> Result<()> {
    use mcfx::quality::{Band, Mode, Policy};
    let mut d = setup();
    d["emitters"][0]["source"]["settings"]["bind"] = json!({"parent":"leaf","arc":0.4});
    let mut e = parse(&d)?;
    let policy = Policy {
        mode: Mode::Enforce,
        commands: 1,
        requested: 1,
        ..Default::default()
    };
    e.set_output(&policy, Band::Near)?;
    for t in 0..=19 {
        let sites = e.frame(t)?;
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].emitter, "branch");
    }
    e.set_output(
        &Policy {
            commands: 2,
            requested: 2,
            ..policy
        },
        Band::Near,
    )?;
    for t in 0..=19 {
        let sites = e.frame(t)?;
        assert_eq!(sites.len(), 2);
        assert!(sites.iter().any(|s| s.emitter == "branch"));
        assert!(sites.iter().any(|s| s.emitter == "leaf"));
    }
    Ok(())
}
