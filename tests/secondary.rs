use anyhow::Result;
use mcfx::effect::{Effect, events::Outcome};
use serde_json::{Value, json};
fn source(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
fn parse(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn emitter(d: &mut Value) -> &mut Value {
    &mut d["emitters"][0]["emission"]
}
const ID: &str = "disc_1";
fn simple(rules: Value) -> Value {
    let mut v = source("rain");
    v["emitters"].as_array_mut().unwrap().truncate(1);
    let s = emitter(&mut v);
    s.as_object_mut().unwrap().remove("life");
    s["behaviors"] = json!([]);
    s["rate"] = json!({"const":1});
    s["timing"] = json!("once");
    s["speed"] = json!({"const":1.});
    s["axis"] = json!([1, 0, 0]);
    s["cone_deg"] = json!({"const":0.});
    s["variation"] = json!(0);
    s["drag"] = json!(0);
    s["trail_ticks"] = json!(7);
    s["events"] = json!({"extra":80,"rules":rules});
    v
}
#[test]
fn examples_only_redistribute_decoration_and_match_every_tick() -> Result<()> {
    for (old, new, row, total, peak, moved) in [
        ("meteor", "rain", 0, 31484, 351, 486),
        ("vesper", "twinkle", 0, 15472, 176, 30),
        ("zephyr", "scent", 4, 54356, 410, 367),
    ] {
        let mut v = source(new);
        let id = v["emitters"][row]["id"].as_str().unwrap().to_string();
        let a = parse(&source(old))?;
        let b = parse(&v)?;
        let settings = v["emitters"][row]["emission"]
            .as_object_mut()
            .unwrap()
            .remove("events")
            .unwrap();
        for f in ["id", "label"] {
            v[f] = source(old)[f].clone();
        }
        assert!(v == source(old));
        let donor = settings["donor"].as_str().unwrap();
        let min = settings["reserve"].as_u64().unwrap() as usize;
        assert_eq!((b.counts.peak, b.counts.total), (peak, total));
        let groups = b.particle_events(&id);
        assert_eq!(groups.iter().map(|q| q.borrowed).sum::<usize>(), moved);
        assert!(groups.iter().all(|q| q.extra == 0));
        let load = b.load_profile().unwrap();
        let mut sum = 0;
        for t in 0..184 {
            let first = a.frame(t)?;
            let second = b.frame(t)?;
            let n = b.child_samples(&id, t).len();
            assert_eq!(first.len(), second.len());
            assert_eq!(second.len() as u64, load[t as usize].commands);
            assert_eq!(second.len() as u64, load[t as usize].requested);
            let old = a.stay_transfer(donor, t).unwrap().1;
            let left = b.stay_transfer(donor, t).unwrap().1;
            assert_eq!(old, left + n);
            assert!(left >= min.min(old));
            assert_eq!(
                first.iter().filter(|s| s.emitter != donor).count() + n,
                second.iter().filter(|s| s.emitter != donor).count()
            );
            for l in v["emitters"].as_array().unwrap() {
                let layer = l["id"].as_str().unwrap();
                let count = second.iter().filter(|p| p.emitter == layer).count();
                assert_eq!(
                    b.layer_profile(layer).unwrap()[t as usize].commands,
                    count as u64
                );
                if layer != donor {
                    assert!(
                        first.iter().filter(|s| s.emitter == layer).eq(second
                            .iter()
                            .filter(|s| s.emitter == layer)
                            .take(count - if layer == id { n } else { 0 }))
                    );
                }
            }
            sum += n;
        }
        assert_eq!(sum, moved);
    }
    Ok(())
}
#[test]
fn each_wave_owns_its_six_endpoints_and_tail_flashes_once() -> Result<()> {
    let d = source("rain");
    let e = parse(&d)?;
    let b = e.particle_events(ID);
    assert_eq!(
        b.iter().map(|b| b.tick).collect::<Vec<_>>(),
        [86, 106, 126, 146, 158]
    );
    for g in b {
        assert_eq!(g.anchors.len(), 6);
        for o in &g.anchors {
            assert_eq!(
                1,
                e.stay_points(ID, g.tick)
                    .iter()
                    .filter(|p| p.due == g.due
                        && p.birth == o.birth
                        && p.ordinal == o.ordinal
                        && p.position == o.position
                        && p.protected)
                    .count()
            );
        }
    }
    assert_eq!(
        (b[4].outcome, b[4].first_short),
        (Outcome::Flash, Some(160))
    );
    assert!(e.child_samples(ID, 160).is_empty());
    for p in e.child_samples(ID, 159) {
        assert_eq!(p.position, b[4].anchors[p.origin].position);
    }
    let other = parse(&d)?;
    for t in (85..=161).rev() {
        assert_eq!(e.frame(t)?, other.frame(t)?);
    }
    Ok(())
}
#[test]
fn continuous_entry_and_birth_age_end_see_the_same_moving_parent() -> Result<()> {
    let mut v = simple(
        json!([{"on":"birth","style":"flash","delay":0},{"on":"progress","progress":0.5},{"on":"death"}]),
    );
    let a = parse(&v)?;
    let groups = a.particle_events(ID);
    assert_eq!(groups.len(), 3);
    let first = groups[0].tick;
    assert_eq!((groups[1].tick, groups[2].tick), (first + 3, first + 6));
    let o = groups[0].anchors[0];
    let event = a.child_samples(ID, first)[0];
    assert_eq!(
        (event.position, event.dust.color, event.dust.scale),
        (o.position, o.color, o.size)
    );
    let mut center = o.position;
    center[0] += 0.5;
    emitter(&mut v)["events"]["rules"] =
        json!([{"on":"enter","center":center,"radius":0.1,"style":"flash","delay":0}]);
    let b = parse(&v)?;
    let g = b.particle_events(ID);
    assert_eq!((g.len(), g[0].tick), (1, first + 1));
    assert!((g[0].anchors[0].position[0] - o.position[0] - 0.4).abs() < 1e-8);
    emitter(&mut v)["events"]["rules"][0]["center"] = json!(o.position);
    assert_eq!(parse(&v)?.particle_events(ID)[0].tick, first);
    Ok(())
}
#[test]
fn arrival_stay_end_and_outgoing_seam_do_not_duplicate_or_use_the_wrong_look() -> Result<()> {
    let mut d = source("rain");
    let s = emitter(&mut d);
    s["behaviors"][3]["formation"]["track"]["keys"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "at":30,"pose":{"shape":"ring","radius":1.8},"mapping":"order",
            "stay":{"mode":"full","ticks":2,"donor":"points_1","limit":6,"color":[0.2,0.75,0.91]}
        }));
    s["events"] = json!({"extra":128,"rules":[{"on":"arrival","style":"flash"},{"on":"stay_end","style":"flash"},{"on":"exit","progress":1,"protected":true,"style":"flash"}]});
    let e = parse(&d)?;
    let b = e.particle_events(ID);
    assert!(b.iter().any(|g| g.rule == 0 && g.tick == 80));
    assert!(b.iter().any(|g| g.rule == 1 && g.tick == 99));
    let group = b.iter().find(|g| g.rule == 2 && g.due == 80).unwrap();
    assert_eq!((group.tick, group.anchors.len()), (110, 6));
    assert!(group.anchors.iter().all(|o| o.color == [0.2, 0.75, 0.91]));
    Ok(())
}
#[test]
fn same_tick_child_ends_inherit_only_allocated_rays_and_obey_depth() -> Result<()> {
    let mut v = simple(json!([
        {"on":"birth","style":"ring","ticks":2,"count":7,"speed":0.35,"end_color":[1,0,0],"end_size":0.26},
        {"on":"child_end","parent":0,"style":"flash","delay":0},
        {"on":"child_end","parent":1,"style":"flash","delay":0}
    ]));
    emitter(&mut v)["events"]["extra"] = json!(3);
    let a = parse(&v)?;
    let rules = a.particle_events(ID);
    assert_eq!((rules[0].count, rules[0].outcome), (3, Outcome::Reduced));
    assert_eq!(rules.len(), 2);
    assert_eq!(
        (rules[1].anchors.len(), rules[1].outcome),
        (3, Outcome::Budget)
    );
    emitter(&mut v)["events"]["rules"][1]["delay"] = json!(1);
    let e = parse(&v)?;
    let b = e.particle_events(ID);
    assert_eq!(b.len(), 3);
    assert_eq!(
        (b[1].extra, b[2].outcome, b[2].extra),
        (3, Outcome::Depth, 0)
    );
    let tail = e.child_samples(ID, b[1].tick);
    for p in e.child_samples(ID, b[1].start) {
        assert_eq!(p.position, tail[p.origin].position);
        assert_eq!(p.dust.color, [1., 0., 0.]);
        assert_eq!(p.dust.scale, 0.26);
    }
    assert_eq!(e.counts.total, 7 + 9);
    Ok(())
}
#[test]
fn shared_reserve_no_source_no_extra_and_rule_gates() -> Result<()> {
    let mut v = source("rain");
    let rule = &mut emitter(&mut v)["events"];
    rule["reserve"] = json!(58);
    let dup = rule.clone();
    v["emitters"][1]["emission"]["events"] = dup;
    let e = parse(&v)?;
    for t in 0..184 {
        let left = e.stay_transfer("points_1", t).unwrap().1;
        if !e.child_samples(ID, t).is_empty() || !e.child_samples("disc_2", t).is_empty() {
            assert!(left >= 58);
        }
    }
    let mut d = simple(json!([{"on":"birth","style":"flash","cooldown":3}]));
    let s = emitter(&mut d);
    s["timing"] = json!("stream");
    s["events"]["max_events"] = json!(2);
    let e = parse(&d)?;
    let b = e.particle_events(ID);
    assert_eq!(
        (b[0].outcome, b[1].outcome, b[3].outcome, b[6].outcome),
        (
            Outcome::Full,
            Outcome::Cooldown,
            Outcome::Full,
            Outcome::Limit
        )
    );
    emitter(&mut d)["events"] =
        json!({"rules":[{"on":"birth"},{"on":"birth","chance":0},{"on":"birth","delay":300}]});
    let e = parse(&d)?;
    assert!(
        e.particle_events(ID)
            .iter()
            .all(|b| b.outcome == [Outcome::Budget, Outcome::Chance, Outcome::End][b.rule])
    );
    assert_eq!(
        e.counts.total,
        parse(&{
            emitter(&mut d).as_object_mut().unwrap().remove("events");
            d
        })?
        .counts
        .total
    );
    Ok(())
}
#[test]
fn reject_cycles_invalid_geometry_and_invalid_limits() {
    for item in [
        json!({"on":"child_end","parent":0}),
        json!({"on":"child_end","parent":1}),
        json!({"on":"child_end"}),
        json!({"on":"arrival","parent":0}),
        json!({"axis":[0,0,0]}),
        json!({"slots":[1,1]}),
        json!({"ticks":81}),
        json!({"count":0}),
        json!({"chance":1.1}),
        json!({"radius":0}),
        json!({"style":"bogus"}),
    ] {
        assert!(parse(&simple(json!([item]))).is_err(), "{item}");
    }
    for (k, x) in [
        ("max_depth", json!(5)),
        ("limit", json!(16385)),
        ("donor", json!("disc_1")),
    ] {
        let mut d = simple(json!([{}]));
        emitter(&mut d)["events"][k] = x;
        assert!(parse(&d).is_err(), "{k}");
    }
}
