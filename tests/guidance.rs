//! The guide is a visual operation over stable event identities. Check the
//! compiler and editor using the same inputs, including unconstrained poses.
use anyhow::Result;
use mcfx::effect::{
    Effect,
    contact::independent::{
        Avoidance, Detour, EventGroup, Guidance, GuideHeading, GuideTrack, TravelMode,
    },
};
use serde_json::{Value, json};
type Point = [f64; 3];

fn lamps() -> Value {
    serde_json::from_slice(include_bytes!("../examples/deng66.mcfx.json")).unwrap()
}
fn score(d: &mut Value) -> &mut Value {
    &mut d["contacts"]["simulation"]["emitters"][0]["events"][2]["score"]
}
fn group(d: &mut Value) -> &mut Value {
    &mut score(d)["groups"][0]
}
fn pair() -> Value {
    let mut v: Value =
        serde_json::from_slice(include_bytes!("../examples/dual66.mcfx.json")).unwrap();
    group(&mut v)["keys"] = json!([]);
    for e in score(&mut v)["edits"].as_array_mut().unwrap() {
        e["transform"]["delay"] = json!(0);
    }
    v
}
fn read(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn position(t: &GuideTrack, tick: u32) -> Point {
    t.centers[(tick - t.start) as usize]
}
fn distance(a: Point, b: Point) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f64>()
        .sqrt()
}
fn close(a: Point, b: Point) {
    assert!(distance(a, b) < 1e-8, "{a:?} ≠ {b:?}");
}
fn line() -> Guidance {
    Guidance {
        points: vec![[-2., 0., 0.], [2., 0., 0.]],
        blend: 0,
        end: 9,
        spacing: 0.,
        alternate: true,
        ..Default::default()
    }
}

#[test]
fn absent_or_empty_guide_is_inert_and_invalid_routes_are_rejected() -> Result<()> {
    let mut v = lamps();
    let g: EventGroup = serde_json::from_value(group(&mut v).clone())?;
    assert_eq!(serde_json::to_value(g)?, *group(&mut v));
    let before = read(&v)?;
    group(&mut v)["guide"] = json!({});
    let after = read(&v)?;
    for tick in [174, 182, 199, 211, 216, 221, 231, 239] {
        assert_eq!(
            serde_json::to_vec(&before.frame(tick)?)?,
            serde_json::to_vec(&after.frame(tick)?)?
        );
    }
    for bad in [
        json!({"points":[[0,0,0]]}),
        json!({"points":[[0,0,0],[0,0,0]]}),
        json!({"points":[[0,0,0],[65,0,0]]}),
        json!({"points":vec![[0;3];129]}),
        json!({"start":40,"end":40}),
        json!({"end":4096}),
        json!({"mode":"rewind"}),
        json!({"speed":0}),
        json!({"heading":"spin"}),
        json!({"turn":181}),
        json!({"smooth":17}),
        json!({"bank":61}),
        json!({"delay":65}),
        json!({"weight":1.1}),
        json!({"spacing":-1}),
        json!({"limit":-1}),
        json!({"clearance":0}),
        json!({"avoid":"force"}),
        json!({"locks":[[10,9]]}),
        json!({"locks":vec![[0,1];33]}),
        json!({"detours":[{"key":"bad","start":3,"end":2,"offset":[0,0,0]}]}),
    ] {
        group(&mut v)["guide"] = bad.clone();
        assert!(read(&v).is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn shared_curve_has_constant_distance_and_closes_smoothly() {
    let mut g = Guidance {
        points: vec![
            [0.; 3],
            [0.25, 0., 0.],
            [0.25, 0., 0.],
            [4., 1., 2.],
            [4., 1., 5.],
        ],
        ..Default::default()
    };
    assert!(g.length() > 7.);
    close(g.path(0.), [0.; 3]);
    close(g.path(1.), [4., 1., 5.]);
    let n = 250;
    let expected = g.length() / n as f64;
    for i in 1..=n {
        let d = distance(
            g.path((i - 1) as f64 / n as f64),
            g.path(i as f64 / n as f64),
        );
        assert!(d <= expected + 1e-8);
    }
    let straight = Guidance {
        points: vec![[0.; 3], [1., 0., 0.], [5., 0., 0.]],
        ..Default::default()
    };
    close(straight.path(0.5), [2.5, 0., 0.]);
    g.mode = TravelMode::Loop;
    close(g.path(0.), g.path(1.));
    let a = g.path(1. - 1e-4);
    let b = g.path(1e-4);
    assert!(distance(a, b) > g.length() * 0.00019);
}

#[test]
fn timing_spacing_detour_heading_and_return() -> Result<()> {
    let e = read(&pair())?;
    let mut g = Guidance {
        alternate: false,
        end: 16,
        spacing: 0.75,
        delay: 2,
        ..line()
    };
    let r = e.preview_guidance(0, 2, 0, &g).unwrap();
    assert_eq!(r.start, 199);
    let [x, y, z] = r.origin;
    let t = r.start;
    close(position(&r.tracks[0], t + 8), [x, y, z]);
    close(position(&r.tracks[1], t + 8), [x - 1.25, y, z]);
    close(position(&r.tracks[1], t + 2), [x - 2.75, y, z]);
    close(position(&r.tracks[0], t + 27), [x + 2., y, z]);
    g.speed = 2.;
    g.mode = TravelMode::PingPong;
    g.reverse = true;
    g.detours.push(Detour {
        key: r.tracks[0].key.clone(),
        start: 4,
        end: 12,
        offset: [0., 1., 0.],
    });
    g.heading = GuideHeading::Velocity;
    g.turn = 15.;
    g.bank = 30.;
    let a = e.preview_guidance(0, 2, 0, &g).unwrap();
    let tr = &a.tracks[0];
    close(position(tr, t), [x + 2., y, z]);
    close(position(tr, t + 8), [x - 2., y + 1., z]);
    close(position(tr, t + 16), [x + 2., y, z]);
    assert!(tr.yaw.windows(2).all(|p| (p[1] - p[0]).abs() <= 15. + 1e-9));
    assert!(tr.bank.iter().any(|a| a.abs() > 1.));
    assert!(tr.bank.iter().all(|a| a.abs() <= 30.));
    g.mode = TravelMode::Return;
    g.blend = 2;
    let a = e.preview_guidance(0, 2, 0, &g).unwrap();
    assert_eq!(a.tracks[0].centers[16..], a.tracks[0].original[16..]);
    Ok(())
}

#[test]
fn swept_crossing_between_ticks_with_no_integer_overlap() -> Result<()> {
    let mut v = pair();
    let e = read(&v)?;
    let mut g = Guidance {
        clearance: 0.4,
        avoid: Avoidance::Side,
        ..line()
    };
    for mode in [Avoidance::Side, Avoidance::Lift, Avoidance::Auto] {
        g.avoid = mode;
        let p = e.preview_guidance(0, 2, 0, &g).unwrap();
        assert_eq!(p.tracks.len(), 2);
        assert!(
            p.tracks[0]
                .planned
                .iter()
                .zip(&p.tracks[1].planned)
                .all(|(&a, &b)| distance(a, b) > g.clearance)
        );
        let nearest = p
            .before
            .iter()
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
            .unwrap();
        assert_eq!(nearest.tick, p.start + 4);
        assert!((nearest.fraction - 0.5).abs() < 1e-8);
        assert!(nearest.distance < 1e-8);
        assert!(
            p.after.iter().all(|a| a.distance > 0.39),
            "{mode:?} {:?}",
            p.after
        );
        group(&mut v)["guide"] = serde_json::to_value(&g)?;
        let baked = read(&v)?;
        assert_eq!(baked.guidance_report(0, 2, 0).unwrap(), p);
    }
    g.locks = vec![[4, 5]];
    let locked = e.preview_guidance(0, 2, 0, &g).unwrap();
    assert!(locked.after.iter().any(|x| x.locked && x.distance < 1e-8));
    assert_eq!(locked.before, locked.after);
    g.locks.clear();
    g.limit = 0.02;
    let tight = e.preview_guidance(0, 2, 0, &g).unwrap();
    assert!(tight.after.iter().any(|x| x.distance < g.clearance));
    for tr in tight.tracks {
        assert!(
            tr.centers
                .iter()
                .zip(&tr.planned)
                .all(|(&a, &b)| distance(a, b) <= g.limit + 1e-8)
        );
    }
    Ok(())
}

#[test]
fn local_time_adjustment_stays_on_path_and_never_reverses() -> Result<()> {
    let mut v = pair();
    group(&mut v)["keys"] = json!([
        {"shape":"free","points":[[-1,0,0],[0,0,-1]]},
        {"shape":"free","tick":12,"points":[[1,0,0],[0,0,1]]}
    ]);
    group(&mut v)["guide"] = json!({"avoid":"time","clearance":0.4});
    let r = read(&v)?.guidance_report(0, 2, 0).unwrap();
    assert!(r.before.iter().any(|a| a.distance < 1e-8));
    assert!(r.after.iter().all(|a| a.distance > 0.35), "{:?}", r.after);
    for (t, axis) in r.tracks.iter().zip([0, 2]) {
        assert_eq!(t.centers[0], t.original[0]);
        assert_eq!(t.centers[12], t.original[12]);
        assert!(
            t.centers
                .windows(2)
                .all(|p| p[0][axis] <= p[1][axis] + 1e-9)
        );
        assert!(
            t.centers
                .iter()
                .all(|p| (p[2 - axis] - r.origin[2 - axis]).abs() < 1e-8)
        );
    }
    Ok(())
}

#[test]
fn lamp_guidance_protects_keys_physics_and_visual_budget() -> Result<()> {
    let mut v = lamps();
    let original = read(&v)?;
    let a = original.guidance_report(0, 2, 0).unwrap();
    assert_eq!(a.tracks.len(), 5);
    assert_eq!(a.start, 174);
    let d = distance(position(&a.tracks[0], 216), position(&a.tracks[1], 216));
    assert!((d - 0.455950358).abs() < 1e-6, "{d}");
    let guide = original.guide_from_group(0, 2, 0).unwrap();
    let preview = original.preview_guidance(0, 2, 0, &guide).unwrap();
    let t = preview.after.iter().find(|a| a.tick == 216).unwrap();
    assert!(t.distance > 0.8, "{t:?}");
    group(&mut v)["guide"] = serde_json::to_value(guide)?;
    let e = read(&v)?;
    let r = e.guidance_report(0, 2, 0).unwrap();
    assert_eq!(preview, r);
    let physics = e.simulation_report().unwrap();
    assert_eq!(
        serde_json::to_vec(&physics.tracks)?,
        serde_json::to_vec(&original.simulation_report().unwrap().tracks)?
    );
    for (old, new) in a.tracks.iter().zip(&r.tracks) {
        let inst = &physics.instances[new.id];
        for tick in [187, 195, 205, 211, 221, 231] {
            close(position(old, tick), position(new, tick));
        }
        for (i, p) in new.centers.iter().enumerate() {
            let tick = new.start + i as u32;
            close(
                *p,
                e.event_pose(inst.track, inst.event, 2, tick)
                    .unwrap()
                    .center,
            );
        }
    }
    for tick in 174..240 {
        let emitted: usize = r
            .tracks
            .iter()
            .map(|t| e.event_points(t.id, tick).len())
            .sum();
        assert!(emitted <= 34);
    }
    score(&mut v)["cap"] = json!(1);
    for edit in score(&mut v)["edits"].as_array_mut().unwrap() {
        edit["locked"] = json!(true);
    }
    let scarce = read(&v)?;
    assert_eq!(r, scarce.guidance_report(0, 2, 0).unwrap());
    v["motion"] = json!({"kind":"polyline","points":[[1,2,3],[3,2,1]],"ping_pong":false});
    let translated = read(&v)?;
    assert_eq!(r, translated.guidance_report(0, 2, 0).unwrap());
    Ok(())
}

#[test]
fn stationary_heading_manual_offsets_and_pinning_a_live_pose() -> Result<()> {
    let mut v = pair();
    let id = group(&mut v)["members"][0].clone();
    group(&mut v)["transform"]["offset"] = json!([0.5, 0.2, -0.15]);
    let rule = &mut v["contacts"]["simulation"]["emitters"][0]["events"][2];
    rule["direction"] = json!("up");
    rule["angle"] = json!(23);
    rule["spin"] = json!(2);
    rule["offset"] = json!([0.2, 0.3, -0.25]);
    let edit = rule["score"]["edits"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|v| v["key"] == id)
        .unwrap();
    edit["transform"]["offset"] = json!([0.3, 0.5, -0.6]);
    edit["transform"]["angle"] = json!(17.);
    let original = read(&v)?;
    let g = Guidance {
        start: 8,
        end: 18,
        heading: GuideHeading::Velocity,
        smooth: 0,
        ..line()
    };
    let predicted = original.preview_guidance(0, 2, 0, &g).unwrap();
    group(&mut v)["guide"] = serde_json::to_value(&g)?;
    let guided = read(&v)?;
    assert_eq!(predicted, guided.guidance_report(0, 2, 0).unwrap());
    let first = &predicted.tracks[0];
    let [x, y, z] = predicted.origin;
    let t = predicted.start;
    let inst = &guided.simulation_report().unwrap().instances[first.id];
    for age in 0..7 {
        let p = guided
            .event_pose(inst.track, inst.event, 2, t + age)
            .unwrap();
        close(p.center, first.original[age as usize]);
        assert!((p.angle - (40. + 2. * age as f64)).abs() < 1e-9);
    }
    close(position(first, t + 8), [x - 1., y + 1., z - 1.]);
    let at = t + 11;
    let key = guided.spatial_handles(0, 2, 0, at).unwrap().key;
    assert_eq!(key.tick, 11);
    group(&mut v)["keys"] = json!([key]);
    let pinned = read(&v)?;
    let captured = pinned.guidance_report(0, 2, 0).unwrap();
    for (a, b) in predicted.tracks.iter().zip(&captured.tracks) {
        close(position(a, at), position(b, at));
    }
    Ok(())
}

#[test]
fn camera_advice_replans_the_guide_for_new_keys() -> Result<()> {
    let mut d: Value = serde_json::from_slice(include_bytes!("../examples/bin65.mcfx.json"))?;
    let g = group(&mut d);
    g["keys"] = json!([
        {"shape":"origin","ease":"smooth"},
        {"shape":"line","tick":10,"radius":1.16,"height":0.36,"turn":35}
    ]);
    g["guide"] =
        json!({"points":[[-0.3,0,0],[0.4,0,0.2]],"weight":0.05,"avoid":"auto","clearance":0.4});
    let e = read(&d)?;
    let advice = e.spatial_suggestions(0, 2, 0, 211);
    let best = advice.first().expect("the side view can be improved");
    group(&mut d)["keys"] = json!(best.keys);
    let applied = read(&d)?.spatial_frame(0, 2, 0, 211).unwrap();
    for ((id, p), (actual, q)) in best.centers.iter().zip(&applied.centers) {
        assert_eq!(id, actual);
        close(*p, *q);
    }
    for (x, y) in best.risk.iter().zip(&applied.risk) {
        assert!((x - y).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn large_group_is_bounded_before_continuous_iterations() -> Result<()> {
    let mut v: Value = serde_json::from_slice(include_bytes!("../examples/ring.mcfx.json"))?;
    v["contacts"] = json!({
      "surfaces":[{"id":"floor","material":"water"}],
      "simulation":{"emitters":[{"source":"ring","center":[0,2,0],"count":225,"end":1,"life":2,
          "events":[{"event":"born","life":40,"count":1}]}]}
    });
    let first = read(&v)?;
    let ids = first
        .simulation_report()
        .unwrap()
        .instances
        .iter()
        .map(|x| x.key.clone())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 225);
    let path = "/contacts/simulation/emitters/0/events/0";
    v.pointer_mut(path).unwrap()["score"] = json!({"groups":[{"members":ids}]});
    // 40 × C(225,2) = 1,008,000 even when most visual instances are culled.
    let e = read(&v)?;
    let r = e.guidance_report(0, 0, 0).unwrap();
    assert!(r.limited && r.after.is_empty());
    v.pointer_mut(path).unwrap()["score"]["groups"][0]["guide"] = json!({"avoid":"auto"});
    let result = read(&v);
    let message = format!(
        "{:#}",
        result.err().expect("should reject over-budget avoidance")
    );
    assert!(message.contains("连续避让"), "{message}");
    Ok(())
}
