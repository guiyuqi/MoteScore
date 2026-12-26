use mcfx::effect::Effect;
use serde_json::{Value, json};

const ABYSS: &[u8] = include_bytes!("../examples/abyss.mcfx.json");

fn fixture() -> Value {
    let mut doc: Value = serde_json::from_slice(ABYSS).unwrap();
    doc["emitters"].as_array_mut().unwrap().truncate(1);
    doc["timeline"] = json!({"duration_ticks":12,"loop":false});
    doc["fields"] = json!([{"id":"wind","enabled":true,"kind":"wind","center":{"const":[0,0,0]},
        "radius":{"const":10},"strength":{"const":1},"axis":[0,0,2],"falloff":0}]);
    let l = &mut doc["emitters"][0];
    l["transform"] = json!({});
    l["schedule"] = json!({"type":"repeating","start_tick":0,"end_tick":6,"interval_ticks":2});
    l["source"] = json!({"type":"points","points":[{"position":[1,0,0]}]});
    let s = &mut l["emission"];
    s["fields"] = json!(["wind"]);
    s["rate"] = json!({"const":1});
    s["speed"] = json!({"const":1});
    s["cone_deg"] = json!({"const":0});
    s["region"] = json!("point");
    s["direction"] = json!("axis");
    s["variation"] = json!(0);
    s["trail_ticks"] = json!(3);
    s["life"] = json!({"enabled":true,"shorten":0,"size_variation":0,
        "size":{"keyframes":[{"tick":0,"value":1},{"tick":100,"value":0.5}]},
        "color":{"keyframes":[{"tick":0,"value":[1,0,0]},{"tick":100,"value":[0,0,1]}]},
        "speed":{"const":1},"gravity":{"const":0.25},"drag":{"const":0},"spin_deg":{"const":0}});
    doc
}
fn effect(v: &Value) -> Effect {
    Effect::parse(&serde_json::to_vec(v).unwrap()).unwrap()
}
fn close(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-10, "{x} != {y}");
    }
}
#[test]
fn each_birth_has_a_separate_clock_and_exact_endpoints() {
    let doc = fixture();
    let e = effect(&doc);
    let later = e.frame(2).unwrap();
    assert_eq!(later.len(), 2);
    close(later[0].dust.color, [0., 0., 1.]);
    close(later[1].dust.color, [1., 0., 0.]);
    assert_eq!(later[0].dust.scale, 0.5);
    assert_eq!(later[1].dust.scale, 1.);
    close(later[0].position, [1., 1.5, 2.]);
    close(e.frame(1).unwrap()[0].position, [1., 0.875, 0.5]);
    close(e.frame(1).unwrap()[0].dust.color, [0.5, 0., 0.5]);
    assert!(e.frame(7).unwrap().is_empty());
    for (age, p) in e.emission_guides("spiral", 0)[0].1.iter().enumerate() {
        close(*p, e.frame(age as u32).unwrap()[0].position);
    }
    let mut d = doc;
    let s = &mut d["emitters"][0]["emission"];
    s["trail_ticks"] = json!(1);
    s["mode"] = json!("hybrid");
    let e = effect(&d);
    assert_eq!(e.emission_load("spiral", 0), Some((1, 1)));
    close(e.frame(0).unwrap()[1].dust.color, [1., 0., 0.]);
    assert!(e.frame(1).unwrap().is_empty());
}
#[test]
fn all_fields_use_scene_time_and_have_finite_support() {
    let mut d = fixture();
    for (kind, direction) in [
        ("attract", [-1., 0., 0.]),
        ("repel", [1., 0., 0.]),
        ("wind", [0., 0., 1.]),
        ("vortex", [0., 1., 0.]),
        ("guide", [1., 0., 0.]),
    ] {
        let f = &mut d["fields"][0];
        f["kind"] = json!(kind);
        if kind == "guide" {
            f["points"] = json!([[0, 0, 0], [2, 0, 0]]);
        }
        let e = effect(&d);
        close(e.field_force("wind", 1, [1., 0., 0.]).unwrap(), direction);
        close(e.field_force("wind", 1, [15., 0., 0.]).unwrap(), [0.; 3]);
    }
    let f = &mut d["fields"][0];
    f["kind"] = json!("turbulence");
    f["strength"] = json!({"keyframes":[{"tick":0,"value":0},{"tick":2,"value":1}]});
    let e = effect(&d);
    close(e.field_force("wind", 0, [1., 0., 0.]).unwrap(), [0.; 3]);
    assert_ne!(
        e.field_force("wind", 1, [1., 0., 0.]),
        e.field_force("wind", 2, [1., 0., 0.])
    );
    assert_eq!(e.frame(4).unwrap(), effect(&d).frame(4).unwrap());
}
#[test]
fn fields_are_shared_selectively_and_native_launch_is_unaffected() {
    let mut d = fixture();
    let mut second = d["emitters"][0].clone();
    second["id"] = json!("second");
    second["emission"]["fields"] = json!([]);
    d["emitters"].as_array_mut().unwrap().push(second);
    d["emitters"][0]["emission"]["mode"] = json!("hybrid");
    let e = effect(&d);
    close(e.frame(0).unwrap()[0].dust.delta, [0., 1., 0.]);
    let sites = e.frame(1).unwrap();
    assert_eq!(sites[0].position[2], 0.5);
    assert_eq!(sites[1].position[2], 0.);
    d["emitters"][1]["emission"]["fields"] = json!(["wind"]);
    let e = effect(&d);
    assert_eq!(e.frame(1).unwrap()[1].position[2], 0.5);
    d["fields"][0]["enabled"] = json!(false);
    assert!(
        effect(&d)
            .frame(1)
            .unwrap()
            .iter()
            .all(|s| s.position[2] == 0.)
    );
}
#[test]
fn varying_motion_and_drag_control_each_step() {
    let mut d = fixture();
    let s = &mut d["emitters"][0]["emission"];
    s["fields"] = json!([]);
    s["life"]["speed"] = json!({"keyframes":[{"tick":0,"value":2},{"tick":100,"value":0}]});
    s["life"]["drag"] = json!({"const":0.5});
    s["life"]["gravity"] = json!({"const":0});
    s["life"]["spin_deg"] = json!({"const":90});
    let e = effect(&d);
    close(e.frame(1).unwrap()[0].position, [0., 2., -1.]);
    close(e.frame(2).unwrap()[0].position, [-1., 2.5, 0.]);
}
#[test]
fn random_lives_match_each_layer_after_backward_seeks_and_wrap() {
    let e = Effect::parse(ABYSS).unwrap();
    let d: Value = serde_json::from_slice(ABYSS).unwrap();
    let load = e.load_profile().unwrap();
    let mut total = 0;
    for t in (0..160).rev() {
        let sites = e.frame(t).unwrap();
        let mut result = [0; 3];
        for l in d["emitters"].as_array().unwrap() {
            let id = l["id"].as_str().unwrap();
            let tick = e.layer_profile(id).unwrap()[t as usize];
            let layer = sites.iter().filter(|s| s.emitter == id);
            assert_eq!(layer.clone().count() as u64, tick.commands);
            assert_eq!(
                layer.map(|s| s.dust.count.max(1) as u64).sum::<u64>(),
                tick.requested
            );
            result[0] += tick.commands;
            result[1] += tick.requested;
            result[2] += tick.upper();
        }
        let v = load[t as usize];
        assert_eq!(result, [v.commands, v.requested, v.upper()]);
        total += sites.len();
    }
    assert_eq!(e.counts.total, total);
    assert!(e.layer_profile("missing").is_none());
    let a = e.frame(82).unwrap();
    assert_eq!(a, Effect::parse(ABYSS).unwrap().frame(82).unwrap());
    assert_eq!(
        e.frame(105)
            .unwrap()
            .iter()
            .filter(|s| s.emitter == "burst")
            .count(),
        126
    );
    let end = e.frame(133).unwrap().len();
    assert!(end > 0 && end < 126);
}
#[test]
fn reject_bad_age_curves_force_volumes_and_references() {
    for (path, value) in [
        ("/fields/0/axis", json!([0, 0, 0])),
        ("/fields/0/strength/const", json!(11)),
        ("/fields/0/radius/const", json!(0)),
        ("/fields/0/kind", json!("guide")),
        ("/emitters/0/emission/fields", json!(["wind", "wind"])),
        ("/emitters/0/emission/fields", json!(["absent"])),
        (
            "/emitters/0/emission/life/size/keyframes/1/tick",
            json!(101),
        ),
        (
            "/emitters/0/emission/life/color/keyframes/1/value",
            json!([1, 0, 1.1]),
        ),
        ("/emitters/0/emission/life/shorten", json!(1.1)),
        ("/emitters/0/emission/life/speed/const", json!(-1)),
    ] {
        let mut d = fixture();
        *d.pointer_mut(path).unwrap() = value;
        assert!(
            Effect::parse(&serde_json::to_vec(&d).unwrap()).is_err(),
            "{path}"
        );
    }
}

#[test]
fn preview_excludes_native_and_preserves_age_when_clipped() {
    let mut doc = fixture();
    let p = &mut doc["emitters"][0]["emission"];
    p["mode"] = json!("hybrid");
    p["trail_ticks"] = json!(11);
    let e = effect(&doc);
    let guides = e.trail_guides("invalid", 4);
    assert!(guides.is_empty());
    let id = doc["emitters"][0]["id"].as_str().unwrap().to_owned();
    let guides = e.trail_guides(&id, 4);
    assert_eq!(guides.len(), 1);
    let (life, path) = &guides[0];
    assert_eq!((*life, path.len()), (11, 8));
    assert_eq!(e.emission_guides(&id, 4).len(), 2);
    doc["emitters"][0]["emission"]["mode"] = json!("native");
    assert!(effect(&doc).trail_guides(&id, 4).is_empty());
}

#[test]
fn wind58_dynamic_wind_overlays_existing_trails_without_affecting_native_particles() {
    let mut doc = fixture();
    let f = &mut doc["emitters"][0]["emission"];
    f["physics"] = json!({"zones":[{"kind":"wind","falloff":0,"keys":[
 {"tick":0,"axis":[1,0,0],"center":[0,0,0],"strength":0,"radius":10},
 {"tick":2,"axis":[1,0,0],"center":[0,0,0],"strength":0.2,"radius":10}]}],
 "stages":[{"op":"light","curve":[0.5,1,0.25]},{"op":"size","curve":[1,2,1]}]});
    let e = effect(&doc);
    close(e.frame(1).unwrap()[0].position, [1., 0.875, 0.5]);
    let row = e.frame(2).unwrap();
    close(row[0].position, [1.05, 1.5, 2.]);
    close(row[0].dust.color, [0., 0., 0.25]);
    close(row[1].dust.color, [0.5, 0., 0.]);
    assert_eq!(e.frame(1).unwrap()[0].dust.scale, 1.5);
    close(e.frame(3).unwrap()[0].position, [1.1, 0.875, 0.5]);
    close(
        e.emission_guides("spiral", 2)[0].1[1],
        e.frame(3).unwrap()[0].position,
    );
    doc["emitters"][0]["emission"]["mode"] = json!("native");
    assert!(Effect::parse(&serde_json::to_vec(&doc).unwrap()).is_err());
}
