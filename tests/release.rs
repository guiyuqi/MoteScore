//! Surface emission is defined in material coordinates, independently of display sampling.
use anyhow::Result;
use mcfx::{
    effect::Effect,
    quality::{Band, Mode, Policy, Quality},
};
use serde_json::{Value, json};

const FAN: &[u8] = include_bytes!("../examples/gilt.mcfx.json");
const WING: &[u8] = include_bytes!("../examples/scales.mcfx.json");
const ID: &str = "surface_1";
fn parse(d: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(d)?)
}
fn plane() -> Value {
    let mut doc: Value = serde_json::from_slice(FAN).unwrap();
    doc["emitters"].as_array_mut().unwrap().truncate(1);
    doc["routes"] = json!([]);
    let l = &mut doc["emitters"][0];
    l["reveal"] = json!({"const":1.});
    let net = (0..16)
        .map(|j| [f64::from(j % 4), f64::from(j / 4), 0.])
        .collect::<Vec<_>>();
    let s = &mut l["source"]["settings"];
    s["reference"] = json!(net);
    s["keys"] = json!([{"tick":0,"net":net}]);
    s["paint"][0]["flow"] = Value::Null;
    s["paint"][0]["path"] = json!([[0., 0.5], [1., 0.5]]);
    let p = &mut l["emission"];
    p["surface"] = json!({"source":"tip","hold":2,"inherit":1.});
    p["mode"] = json!("trail");
    p["direction"] = json!("normal");
    p["speed"] = json!({"const":0.2});
    p["rate"] = json!({"const":1});
    p["variation"] = json!(0.);
    p["cone_deg"] = json!({"const":0});
    p["gravity"] = json!(0.);
    p["drag"] = json!(0.);
    p["trail_ticks"] = json!(4);
    p["timing"] = json!("once");
    p["draw_source"] = json!(false);
    doc
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} {b}");
}

#[test]
fn follow_then_detach_inherits_material_velocity_and_freezes_birth_color() -> Result<()> {
    let mut d = plane();
    let l = &mut d["emitters"][0];
    l["transform"] = json!({"translation":{"keyframes":[{"tick":0,"value":[0,0,0]},{"tick":2,"value":[2,0,0]},{"tick":3,"value":[-5,0,0]}]}});
    l["output"]["config"]["color"] =
        json!({"keyframes":[{"tick":0,"value":[1,0,0]},{"tick":1,"value":[0,0,1]}]});
    l["source"]["settings"]["tip"] = Value::Null;
    let e = parse(&d)?;
    assert_eq!(e.next_emission(ID, 0), Some(2));
    let start = e.frame(0)?[0].position[0];
    for t in [5, 1, 3, 0, 2, 4, 5] {
        let a = &e.frame(t)?[0];
        close(a.position[0], start + t as f64);
        close(a.position[1], 3.);
        close(a.position[2], 0.2 * t.saturating_sub(2) as f64);
        assert_eq!(a.dust.color, [1., 0., 0.]);
        assert_eq!(e.load_profile().unwrap()[t as usize].commands, 1);
    }
    assert!(e.frame(6)?.is_empty());
    assert_eq!(e.trail_guides(ID, 2)[0].1[3], e.frame(5)?[0].position);
    Ok(())
}

#[test]
fn same_material_for_edge_stroke_face_and_brush_on_a_resampled_plane() -> Result<()> {
    let mut d = plane();
    for src in ["base", "left", "right", "tip", "paint", "face"] {
        let l = &mut d["emitters"][0];
        l["emission"]["surface"] = json!({"source":src,"slot":0});
        l["emission"]["direction"] = json!("stroke");
        l["emission"]["rate"] = json!({"const":24});
        l["source"]["settings"]["count"] = json!(52);
        let a = parse(&d)?;
        d["emitters"][0]["source"]["settings"]["count"] = json!(101);
        d["emitters"][0]["source"]["settings"]["paint"][0]["samples"] = json!(21);
        let b = parse(&d)?;
        assert_eq!(a.frame(0)?, b.frame(0)?);
        assert_eq!(a.frame(2)?, b.frame(2)?);
        for v in a.frame(0)? {
            match src {
                "paint" => close(v.position[1], 1.5),
                "base" => close(v.position[1], 0.),
                "tip" => close(v.position[1], 3.),
                "left" => close(v.position[0], 0.),
                "right" => close(v.position[0], 3.),
                _ => {}
            }
        }
    }
    let p = &mut d["emitters"][0]["emission"];
    let mask = json!({"path":[[0.5,0.5]],"radius":2,"hardness":1,"strength":0.5,"restore":false});
    p["surface"]["density"] = json!([mask]);
    assert_eq!(parse(&d)?.frame(0)?.len(), 12);
    d["emitters"][0]["emission"]["surface"]["density"][0]["strength"] = json!(1);
    assert!(parse(&d)?.frame(0)?.is_empty());
    d["emitters"][0]["emission"]["surface"]["density"][0]["restore"] = json!(true);
    assert_eq!(parse(&d)?.frame(0)?.len(), 24);
    Ok(())
}

#[test]
fn passing_light_does_not_impart_velocity_or_retrigger_a_stationary_highlight() -> Result<()> {
    let mut d = plane();
    let l = &mut d["emitters"][0];
    let f = json!({"motion":"along","width":0.22,"keys":[{"tick":0,"phase":0.1},{"tick":10,"phase":0.5},{"tick":20,"phase":0.5},{"tick":30,"phase":1.0}]});
    l["source"]["settings"]["paint"][0]["flow"] = f;
    let p = &mut l["emission"];
    p["timing"] = json!("follow");
    p["speed"] = json!({"const":0.});
    p["surface"] = json!({"source":"paint","slot":0,"trigger":"pass","threshold":0.5,"inherit":1.});
    let e = parse(&d)?;
    assert!(e.surface_load(ID, 6).unwrap().1 > 0);
    assert!(
        e.emission_guides(ID, 6)[0]
            .1
            .windows(2)
            .all(|p| p[0] == p[1])
    );
    for t in 11..=20 {
        assert_eq!(e.surface_load(ID, t), Some((0, 0, 0)));
    }
    d["emitters"][0]["emission"]["surface"]["trigger"] = json!("light");
    assert_eq!(parse(&d)?.surface_load(ID, 16).unwrap().1, 1);
    d["emitters"][0]["emission"]["surface"]["trigger"] = json!("end");
    let e = parse(&d)?;
    assert_eq!(
        (0..184)
            .filter(|t| e.surface_load(ID, *t).unwrap().1 > 0)
            .count(),
        1
    );
    d["emitters"][0]["emission"]["surface"]["trigger"] = json!("fade");
    let e = parse(&d)?;
    assert!(e.next_emission(ID, 0).is_some());
    d["emitters"][0]["source"]["settings"]["paint"][0]["masks"] =
        json!([{"path":[[0.5,0.5]],"radius":2,"hardness":1,"strength":1,"restore":false}]);
    assert!(parse(&d)?.next_emission(ID, 0).is_none());
    Ok(())
}

#[test]
fn shared_cap_reserves_the_whole_trajectory_and_quality_protects_the_source() -> Result<()> {
    let mut d = plane();
    let l = &mut d["emitters"][0];
    l["emission"]["draw_source"] = json!(true);
    l["emission"]["timing"] = json!("follow");
    l["emission"]["rate"] = json!({"const":6});
    l["emission"]["surface"]["budget"] = json!(110);
    let mut other = l.clone();
    other["id"] = json!("second");
    d["emitters"].as_array_mut().unwrap().push(other);
    let mut e = parse(&d)?;
    assert_eq!(e.counts.peak, 110);
    for tick in 0..12 {
        assert_eq!(e.frame(tick)?.len(), 110);
    }
    let policy = Policy {
        mode: Mode::Enforce,
        quality: Quality::High,
        commands: 104,
        ..Policy::default()
    };
    e.set_output(&policy, Band::Near)?;
    let mut plain = d.clone();
    for l in plain["emitters"].as_array_mut().unwrap() {
        l.as_object_mut().unwrap().remove("emission");
    }
    let plain = parse(&plain)?;
    assert_eq!(e.frame(4)?, plain.frame(4)?);
    Ok(())
}

#[test]
fn native_hybrid_and_fields_use_the_same_release_instant() -> Result<()> {
    let mut d = plane();
    d["emitters"][0]["emission"]["mode"] = json!("native");
    let e = parse(&d)?;
    assert!(e.frame(1)?.is_empty());
    close(e.frame(2)?[0].dust.delta[2], 0.2);
    assert!(e.frame(3)?.is_empty());
    d["emitters"][0]["emission"]["mode"] = json!("hybrid");
    d["fields"] = json!([{"id":"wind","enabled":true,"kind":"wind","center":{"const":[0.,0.,0.]},"radius":{"const":20},"strength":{"const":0.04},"axis":[1,0,0],"falloff":0}]);
    d["emitters"][0]["emission"]["fields"] = json!(["wind"]);
    let e = parse(&d)?;
    assert_eq!(e.emission_load(ID, 1), Some((0, 1)));
    assert_eq!(e.emission_load(ID, 2), Some((1, 1)));
    assert!(e.frame(4)?[0].position[0] > e.frame(2)?[0].position[0]);
    assert_eq!(e.trail_guides(ID, 2)[0].1[2], e.frame(4)?[0].position);
    Ok(())
}

#[test]
fn invalid_bindings_and_time_limits_are_rejected() -> Result<()> {
    for src in [
        json!({"hold":81}),
        json!({"inherit":8}),
        json!({"source":"paint","slot":6}),
        json!({"source":"route","route":"bad"}),
        json!({"trigger":"pass"}),
        json!({"density":[{}]}),
        json!({"budget":99999}),
    ] {
        let mut d = plane();
        d["emitters"][0]["emission"]["surface"] = src;
        assert!(parse(&d).is_err());
    }
    Ok(())
}

#[test]
fn studies_keep_their_caps_and_trigger_once_per_tick_across_seams() -> Result<()> {
    for (bytes, peak, total, route) in [
        (FAN, 446, 55208, Some("path_1")),
        (
            include_bytes!("../examples/fleck.mcfx.json").as_slice(),
            239,
            29584,
            Some("path_1"),
        ),
        (WING, 449, 59283, None),
    ] {
        let e = Effect::parse(bytes)?;
        assert_eq!((e.counts.peak, e.counts.total), (peak, total));
        assert!(e.continuity(ID, 3, route, 0.015, 5)?.gaps.is_empty());
        for t in 0..184 {
            let (want, got, _) = e.surface_load(ID, t).unwrap();
            assert_eq!(want, got);
            assert!(got <= if peak == 446 { 2 } else { 1 });
            assert_eq!(
                e.load_profile().unwrap()[t as usize].commands as usize,
                e.frame(t)?.len()
            );
            if route.is_none() {
                assert_eq!(e.surface_load(ID, t), e.surface_load("link_1", t));
            }
        }
    }
    Ok(())
}

#[test]
fn two_lights_must_meet_on_the_same_material_to_trigger() -> Result<()> {
    let mut d: Value = serde_json::from_slice(FAN)?;
    let mut other = d["routes"][0].clone();
    other["id"] = json!("echo");
    d["routes"] = json!([d["routes"][0], other]);
    let src = &mut d["emitters"][0]["emission"]["surface"];
    src["trigger"] = json!("meet");
    src["partner"] = json!("echo");
    let together = parse(&d)?;
    assert!(together.next_emission(ID, 0).is_some());
    d["routes"][1]["style"]["flow"]["keys"][0]["strength"] = json!(0.);
    d["routes"][1]["style"]["flow"]["keys"][1]["strength"] = json!(0.);
    assert!(parse(&d)?.next_emission(ID, 0).is_none());
    d["emitters"][0]["emission"]["surface"]["partner"] = json!("path_1");
    assert!(parse(&d).is_err());
    Ok(())
}

#[test]
fn scales_keeps_the_entire_halo_rig_and_trades_only_fill_for_trails() -> Result<()> {
    let old: Value = serde_json::from_slice(include_bytes!("../examples/halo.mcfx.json"))?;
    let mut updated: Value = serde_json::from_slice(WING)?;
    let wing = &mut updated["emitters"][0];
    let source = wing.as_object_mut().unwrap().remove("emission").unwrap();
    let reserve = (source["trail_ticks"].as_u64().unwrap()
        + source["surface"]["hold"].as_u64().unwrap())
        * source["rate"]["const"].as_u64().unwrap();
    let count = &mut wing["source"]["settings"]["count"];
    *count = json!(count.as_u64().unwrap() + reserve);
    for k in ["id", "label"] {
        updated[k] = old[k].clone();
    }
    assert!(updated == old);
    Ok(())
}

fn stacked() -> Value {
    let mut d = plane();
    let first = &mut d["emitters"][0];
    first["emission"]["draw_source"] = json!(true);
    first["emission"]["enabled"] = json!(false);
    let mut stream = first.clone();
    stream["source"] = json!({"type":"generator","kind":"surface_stream","settings":{"parent":ID}});
    stream["emission"]["draw_source"] = json!(false);
    stream["emission"]["enabled"] = json!(true);
    stream["emission"]["surface"] = json!({"source":"tip","own_color":true});
    for (id, col) in [("cold", [0., 0., 1.]), ("warm", [1., 0., 0.])] {
        stream["id"] = json!(id);
        stream["output"]["config"]["color"] = json!({"const":col});
        d["emitters"].as_array_mut().unwrap().push(stream.clone());
    }
    d
}

#[test]
fn shared_material_is_drawn_once_and_lamps_and_independent_outputs_survive_seeking() -> Result<()> {
    let mut d = stacked();
    d["emitters"][2]["output"] = json!({"particle":"minecraft:flame"});
    d["emitters"][2]["emission"]["delay"] = json!(3);
    let e = parse(&d)?;
    let a = e.frame(0)?;
    let n = a.iter().filter(|p| p.emitter == ID).count();
    assert!(n > 0);
    assert_eq!(a.len(), n + 1);
    assert_eq!(a.last().unwrap().dust.color, [0., 0., 1.]);
    let b = e.frame(3)?;
    assert_eq!(b.len(), n + 2);
    assert_eq!(b.last().unwrap().dust.kind.id(), "minecraft:flame");
    assert_eq!(b, e.frame(3)?);
    assert_eq!(e.layer_profile("warm").unwrap()[3].commands, 1);
    d["emitters"][1]["emission"]["surface"]["solo"] = json!(true);
    let solo = parse(&d)?;
    assert_eq!(solo.frame(3)?.len(), n + 1);
    assert!(solo.frame(3)?.iter().all(|p| p.emitter != "warm"));
    d["emitters"][1]["emission"]["enabled"] = json!(false);
    assert_eq!(parse(&d)?.frame(0)?.len(), n);
    d["emitters"][2]["source"]["settings"]["parent"] = json!("cold");
    assert!(parse(&d).is_err());
    d["emitters"][2]["source"]["settings"]["parent"] = json!("missing");
    assert!(parse(&d).is_err());
    Ok(())
}
#[test]
fn priority_quota_and_equal_rank_rotation_reserve_complete_lifetimes() -> Result<()> {
    let mut d = stacked();
    let base = parse(&d)?.frame(0)?.len() - 2;
    for i in 1..3 {
        let p = &mut d["emitters"][i]["emission"];
        p["timing"] = json!("follow");
        p["surface"]["budget"] = json!(base + 2);
        p["rate"] = json!({"const":4});
    }
    d["emitters"][2]["emission"]["surface"]["priority"] = json!(3);
    d["emitters"][2]["emission"]["surface"]["quota"] = json!(1);
    let e = parse(&d)?;
    for t in 0..4 {
        let row = e.frame(t)?;
        for name in ["warm", "cold"] {
            assert_eq!(row.iter().filter(|s| s.emitter == name).count(), 1);
        }
        assert_eq!(row.len(), base + 2);
    }
    assert_eq!(e.surface_load("warm", 1), Some((4, 0, 0)));
    d["emitters"][2]["emission"]["surface"]["quota"] = json!(0);
    assert_eq!(parse(&d)?.surface_load("cold", 0), Some((4, 0, 0)));
    for i in 1..3 {
        d["emitters"][i]["emission"]["surface"]["priority"] = json!(1);
        d["emitters"][i]["emission"]["trail_ticks"] = json!(1);
    }
    let e = parse(&d)?;
    assert_eq!(e.surface_load("cold", 0), Some((4, 2, 0)));
    assert_eq!(e.surface_load("warm", 1), Some((4, 2, 0)));
    Ok(())
}
#[test]
fn age_stages_stack_in_order_and_guides_and_cost_use_the_same_motion() -> Result<()> {
    let mut d = plane();
    let p = &mut d["emitters"][0]["emission"];
    p["behaviors"] = json!([
        {"kind":"wait","start":0,"end":0},
        {"kind":"gravity","start":1,"end":1,"strength":0.12},
        {"kind":"drag","start":1,"end":1,"strength":0.5},
        {"kind":"size","start":0,"end":2,"strength":0.8},
        {"kind":"color","start":0,"end":2,"color":[0.,1.,0.]},
        {"kind":"fade","start":2,"end":3,"strength":0.5}
    ]);
    let e = parse(&d)?;
    let path = &e.trail_guides(ID, 2)[0].1;
    assert_eq!(path[1], path[0]);
    close(path[2][1] - path[1][1], -0.06);
    for t in [4, 2, 3, 5, 2, 4] {
        let f = e.frame(t)?;
        assert_eq!(f[0].position, path[t as usize - 2]);
        assert_eq!(e.load_profile().unwrap()[t as usize].commands, 1);
    }
    close(e.frame(4)?[0].dust.scale, 0.8);
    assert_eq!(e.frame(5)?[0].dust.color, [0., 0.5, 0.]);
    close(e.frame(5)?[0].dust.scale, 0.4);
    d["emitters"][0]["emission"]["behaviors"]
        .as_array_mut()
        .unwrap()
        .swap(1, 2);
    close(parse(&d)?.frame(4)?[0].position[1] - path[1][1], -0.12);
    d["emitters"][0]["emission"]["behaviors"] = json!([{"kind":"guide","control":[0.,2.,0.],"target":[1.,0.,0.],"strength":1.,"start":0,"end":1}]);
    let g = parse(&d)?;
    let guide = &g.emission_guides(ID, 2)[0].1;
    close(guide[1][1] - guide[0][1], 1.);
    close(guide[2][0] - guide[0][0], 1.);
    d["emitters"][0]["emission"]["behaviors"][0]["start"] = json!(4);
    assert!(parse(&d).is_err());
    Ok(())
}
#[test]
fn one_tick_beam_and_brushed_speed_and_direction_are_resolved_in_material_space() -> Result<()> {
    let mut d = plane();
    d["emitters"][0]["source"]["settings"]["paint"][0]["flow"] = json!({"motion":"along","width":0.065,"keys":[{"tick":0,"phase":0.0},{"tick":1,"phase":1.0}]});
    let p = &mut d["emitters"][0]["emission"];
    p["timing"] = json!("follow");
    p["surface"] = json!({"source":"paint","slot":0,"trigger":"pass","threshold":0.5});
    assert_eq!(parse(&d)?.surface_load(ID, 1), Some((0, 0, 0)));
    let s = &mut d["emitters"][0]["emission"]["surface"];
    s["continuous"] = json!(true);
    s["marks"] = json!([
        {"mode":"region","patch":ID,"path":[[0.5,0.5]],"radius":0.01,"strength":1.},
        {"mode":"speed","patch":ID,"path":[[0.5,0.5]],"radius":0.2,"strength":2.},
        {"mode":"direction","patch":ID,"path":[[0.,0.5],[1.,0.5]],"radius":0.2,"strength":1.}
    ]);
    let e = parse(&d)?;
    assert_eq!(e.surface_load(ID, 1), Some((1, 1, 0)));
    let path = &e.emission_guides(ID, 1)[0].1;
    assert!((path[0][0] - 1.5).abs() < 0.04);
    close(path[1][0] - path[0][0], 0.4);
    close(path[1][2], 0.);
    assert_eq!(e.surface_load(ID, 2), Some((0, 0, 0)));
    Ok(())
}
#[test]
fn firefly_and_stars_keep_the_old_geometry_except_for_exactly_reserved_points() -> Result<()> {
    for (name, base, limit, reserve, children) in [
        ("firefly", "pollen", 415, 5, 2),
        ("stars", "scales", 449, 14, 2),
        ("ember", "pollen", 224, 0, 1),
    ] {
        let read = |id: &str| -> Result<Value> {
            Ok(serde_json::from_slice(&std::fs::read(format!(
                "examples/{id}.mcfx.json"
            ))?)?)
        };
        let mut d = read(name)?;
        let e = parse(&d)?;
        assert!(e.counts.peak <= limit);
        let layers = d["emitters"].as_array_mut().unwrap();
        let split = layers.len() - children;
        for layer in layers.drain(split..) {
            let id = layer["id"].as_str().unwrap();
            let (wanted, released, peak) = e.release_totals(id).unwrap();
            assert!(wanted >= released && released > 0 && peak > 0);
            for t in [105, 85, 114, 105, 183, 50] {
                assert_eq!(
                    e.frame(t)?.iter().filter(|p| p.emitter == id).count() as u64,
                    e.layer_profile(id).unwrap()[t as usize].commands
                );
            }
        }
        if reserve > 0 {
            let count = &mut layers[0]["source"]["settings"]["count"];
            *count = json!(count.as_u64().unwrap() + reserve);
            let old = read(base)?;
            for key in ["id", "label"] {
                d[key] = old[key].clone();
            }
            assert!(old == d, "{name} changed its source");
        }
    }
    Ok(())
}

#[test]
fn subpixel_region_and_sequential_density_marks_survive_resampling_and_limit_bad_inputs()
-> Result<()> {
    let mut d = stacked();
    let surface = json!({"source":"face","continuous":true,"marks":[
        {"mode":"region","patch":ID,"path":[[0.313,0.742]],"radius":0.001,"strength":1.},
        {"mode":"thin","patch":ID,"path":[[0.313,0.742]],"radius":0.01,"strength":1.}
    ]});
    d["emitters"][1]["emission"]["surface"] = surface;
    let empty = parse(&d)?;
    assert_eq!(empty.release_totals("cold"), Some((0, 0, 0)));
    d["emitters"][1]["emission"]["surface"]["marks"]
        .as_array_mut()
        .unwrap()
        .push(
            json!({"mode":"recover","patch":ID,"path":[[0.313,0.742]],"radius":0.01,"strength":1.}),
        );
    let e = parse(&d)?;
    let origin = e
        .frame(0)?
        .into_iter()
        .find(|p| p.emitter == "cold")
        .unwrap()
        .position;
    assert!((origin[0] - 0.939).abs() < 0.004 && (origin[1] - 2.226).abs() < 0.004);
    d["emitters"][0]["source"]["settings"]["count"] = json!(90);
    let next = parse(&d)?;
    assert_eq!(
        next.frame(0)?
            .into_iter()
            .find(|p| p.emitter == "cold")
            .unwrap()
            .position,
        origin
    );
    for (key, x) in [("quota", 16385), ("priority", 4)] {
        let mut invalid = d.clone();
        invalid["emitters"][1]["emission"]["surface"][key] = json!(x);
        assert!(parse(&invalid).is_err());
    }
    d["emitters"][1]["emission"]["surface"]["marks"][0]["path"] = json!([[2., 0.]]);
    assert!(parse(&d).is_err());
    Ok(())
}

#[test]
fn equal_weight_spiral_rotates_radius_without_injecting_extra_velocity() -> Result<()> {
    let mut d = plane();
    d["emitters"][0]["emission"]["trail_ticks"] = json!(80);
    d["emitters"][0]["emission"]["behaviors"] =
        json!([{"kind":"spiral","start":0,"end":79,"strength":36.}]);
    let e = parse(&d)?;
    let guide = &e.emission_guides(ID, 2)[0].1;
    assert_eq!(guide.len(), 80);
    for (age, p) in guide.iter().enumerate() {
        let distance = p
            .iter()
            .zip(guide[0])
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f64>()
            .sqrt();
        close(distance, age as f64 * 0.2);
    }
    Ok(())
}
