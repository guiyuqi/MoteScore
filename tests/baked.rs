use mcfx::{effect::Effect, pack::compile};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
const SAMPLE: &[u8] = include_bytes!("../examples/ring.mcfx.json");
fn doc() -> Value {
    serde_json::from_slice(SAMPLE).unwrap()
}
fn effect(v: &Value) -> Effect {
    Effect::parse(v.to_string().as_bytes()).unwrap()
}
fn close(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-9, "{x} != {y}")
    }
}
struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("mcfx-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn axes_and_origin() {
    let mut d = doc();
    let r = &mut d["emitters"][0];
    r["source"]["settings"] = json!({"count":{"const":4},"radius":{"const":2}});
    r["transform"]["translation"] = json!({"const":[1,2,3]});
    let e = effect(&d);
    let sites = e.frame(0).unwrap();
    assert_eq!(sites.len(), 4);
    for (p, expected) in sites
        .iter()
        .zip([[3., 2., 3.], [1., 2., 5.], [-1., 2., 3.], [1., 2., 1.]])
    {
        close(p.position, expected);
    }
}
#[test]
fn timeline_and_interpolation() {
    let e = effect(&doc());
    for (tick, radius) in [(0, 1.5), (10, 2.), (20, 2.5), (38, 2.5)] {
        let frame = e.frame(tick).unwrap();
        assert_eq!(frame.len(), 64);
        close(frame[0].position, [radius, 0., 0.]);
        assert!(e.frame(tick + 1).unwrap().is_empty());
    }
    assert!(e.frame(40).is_err());
}
#[test]
fn step_once_and_disabled() {
    let mut d = doc();
    let mut second = d["emitters"][0].clone();
    second["id"] = json!("once");
    second["schedule"] = json!({"type":"once","at_tick":5});
    d["emitters"].as_array_mut().unwrap().push(second);
    d["emitters"][0]["source"]["settings"]["radius"]["keyframes"][0]["easing"] = json!("step");
    let e = effect(&d);
    close(e.frame(18).unwrap()[0].position, [1.5, 0., 0.]);
    assert_eq!(e.frame(5).unwrap()[0].emitter, "once");
    assert_eq!(e.frame(20).unwrap().len(), 64);
    d["emitters"][1]["enabled"] = json!(false);
    assert!(effect(&d).frame(5).unwrap().is_empty());
}
#[test]
fn rotate_motion_but_keep_world_spread() {
    let mut d = doc();
    let r = &mut d["emitters"][0];
    r["transform"]["rotation_deg"] = json!({"const":[0,90,0]});
    r["transform"]["scale"] = json!({"const":[2,3,4]});
    r["output"]["delta"] = json!({"const":[1,0,0]});
    close(effect(&d).frame(0).unwrap()[0].dust.delta, [1., 0., 0.]);
    d["emitters"][0]["output"]["count"] = json!({"const":0});
    let e = effect(&d);
    let site = &e.frame(0).unwrap()[0];
    close(site.position, [0., 0., -3.]);
    close(site.dust.delta, [0., 0., -1.]);
    let a = compile(d.to_string().as_bytes(), "test").unwrap();
    assert_eq!(a.stats["requested_particles"], 1280);
}
#[test]
fn invalid_or_unimplemented_inputs_fail() {
    for (path, value) in [
        ("/minecraft_version", json!("26.3")),
        ("/schema_version", json!(2)),
        ("/timeline/duration_ticks", json!(0)),
        ("/emitters/0/source/kind", json!("helix")),
        ("/emitters/0/schedule/interval_ticks", json!(0)),
        ("/emitters/0/schedule/end_tick", json!(41)),
        ("/emitters/0/source/settings/count", json!({"const":2})),
        (
            "/emitters/0/source/settings/radius/keyframes/1/tick",
            json!(0),
        ),
        (
            "/emitters/0/source/settings/radius",
            json!({"param":"size"}),
        ),
        (
            "/emitters/0/source/settings/radius",
            json!({"const":1,"keyframes":[]}),
        ),
        ("/emitters/0/output/count", json!({"const":-1})),
        ("/emitters/0/output/config/color/const", json!([1, 2, 3])),
        ("/emitters/0/output/config/scale/const", json!(5)),
        ("/emitters/0/output/particle", json!("minecraft:flame")),
        (
            "/emitters/0/modifiers",
            json!([{"type":"noise","settings":{}}]),
        ),
    ] {
        let mut d = doc();
        *d.pointer_mut(path).unwrap() = value;
        assert!(
            Effect::parse(d.to_string().as_bytes()).is_err(),
            "accepted {path}"
        );
    }
    let mut d = doc();
    let same = d["emitters"][0].clone();
    d["emitters"].as_array_mut().unwrap().push(same);
    assert!(Effect::parse(d.to_string().as_bytes()).is_err());
    for ns in ["minecraft", "../x", "a/b", "CON", "aux", "xx\nkill", ""] {
        assert!(compile(SAMPLE, ns).is_err());
    }
}
fn time_table(dir: &std::path::Path) -> String {
    let mut table = fs::read_to_string(dir.join("tick.mcfunction")).unwrap();
    if let Ok(routes) = fs::read_dir(dir.join("routes")) {
        for child in routes {
            table += &fs::read_to_string(child.unwrap().path()).unwrap();
        }
    }
    table
}

#[test]
fn golden_commands_and_reuse() {
    let temp = Temp::new("golden");
    let a = compile(SAMPLE, "fxring").unwrap();
    assert_eq!(a.stats["events"], 20);
    assert_eq!(a.stats["unique_frames"], 11);
    assert_eq!(a.stats["particle_commands"], 1280);
    assert_eq!(a.stats["stored_particle_commands"], 704);
    a.write(&temp.0, false).unwrap();
    let dir = temp.0.join("data/fxring/function");
    let body = fs::read_to_string(dir.join("frames/0.mcfunction")).unwrap();
    assert_eq!(
        body.lines().filter(|s| s.starts_with("particle ")).count(),
        64
    );
    assert_eq!(
        body.lines().nth(2).unwrap(),
        "particle minecraft:dust{color:[1,0.55,0.15],scale:1.2} ~1.5 ~0 ~0 0.02 0.02 0.02 0 1 normal"
    );
    let tick = time_table(&dir);
    assert!(tick.contains("matches 38 run function fxring:frames/10\n"));
    assert!(!tick.contains("matches 39 run"));
    compile(SAMPLE, "fxring")
        .unwrap()
        .write(&temp.0, true)
        .unwrap();
}
#[test]
fn check_is_read_only_and_rebuild_protects_user_files() {
    let temp = Temp::new("check");
    let a = compile(SAMPLE, "fxring").unwrap();
    a.write(&temp.0, false).unwrap();
    let mut changed = doc();
    changed["emitters"][0]["source"]["settings"]["radius"] = json!({"const":1});
    let b = compile(changed.to_string().as_bytes(), "fxring").unwrap();
    assert!(b.write(&temp.0, true).is_err());
    a.write(&temp.0, true).unwrap();
    b.write(&temp.0, false).unwrap();
    assert!(
        !temp
            .0
            .join("data/fxring/function/frames/10.mcfunction")
            .exists()
    );
    b.write(&temp.0, true).unwrap();
    for name in ["notes.txt", "pack.mcmeta"] {
        let path = temp.0.join(name);
        fs::write(&path, "keep").unwrap();
        assert!(b.write(&temp.0, true).is_err());
        assert!(b.write(&temp.0, false).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn occupancy_counts_prior_cycles_and_distinguishes_dispersal() {
    let base = compile(SAMPLE, "ring").unwrap().stats;
    assert_eq!(base["viewer_estimate"]["mean_demand"], 617);
    let mut d = doc();
    d["emitters"][0]["output"]["count"] = json!({"const":16});
    d["emitters"][0]["output"]["visibility"] = json!("force");
    let clouds = compile(d.to_string().as_bytes(), "ring").unwrap().stats;
    assert_eq!(clouds["force_requested_particles"], 20480);
    d["emitters"][0]["output"]["count"] = json!({"const":1});
    d["emitters"][0]["schedule"]["interval_ticks"] = json!(1);
    d["emitters"][0]["source"]["settings"]["count"] = json!({"const":512});
    let points = compile(d.to_string().as_bytes(), "ring").unwrap().stats;
    assert_eq!(
        points["viewer_estimate"]["mean_demand"],
        clouds["viewer_estimate"]["mean_demand"]
    );
    assert_eq!(
        points["particle_commands"].as_u64().unwrap(),
        16 * clouds["particle_commands"].as_u64().unwrap()
    );
    d["emitters"][0]["source"]["settings"]["count"] = json!({"const":1024});
    d["emitters"][0]["source"]["settings"]["radius"] = json!({"const":2});
    d["timeline"]["duration_ticks"] = json!(1);
    d["emitters"][0]["schedule"]["end_tick"] = json!(1);
    let steady = compile(d.to_string().as_bytes(), "ring").unwrap().stats;
    assert_eq!(
        steady["viewer_estimate"]["warning"],
        "expected_overlap_overflow"
    );
    d["timeline"]["loop"] = json!(false);
    let once = compile(d.to_string().as_bytes(), "ring").unwrap().stats;
    assert_eq!(once["viewer_estimate"]["peak_expected_demand"], 1024);
}

fn with_source(source: Value) -> Value {
    let mut d = doc();
    d["emitters"][0]["source"] = source;
    d
}
fn generator(kind: &str, settings: Value) -> Value {
    with_source(json!({"type":"generator","kind":kind,"settings":settings}))
}
#[test]
fn line_and_bezier_cover_endpoints_at_even_distances() {
    let mut settings =
        json!({"start":{"const":[0,0,0]},"end":{"const":[4,0,0]},"count":{"const":5}});
    let line = effect(&generator("line", settings.clone()));
    for (i, p) in line.frame(0).unwrap().iter().enumerate() {
        close(p.position, [i as f64, 0., 0.]);
    }
    // B(t) = 4t^3. Uniform t would produce very unequal spacings.
    settings["control1"] = json!({"const":[0,0,0]});
    settings["control2"] = json!({"const":[0,0,0]});
    let bez = effect(&generator("bezier", settings.clone()));
    assert_eq!(line.frame(0).unwrap(), bez.frame(0).unwrap());
    settings["control1"] = json!({"const":[0,4,0]});
    settings["control2"] = json!({"const":[4,4,0]});
    close(
        effect(&generator("bezier", settings)).frame(0).unwrap()[2].position,
        [2., 3., 0.],
    );
}
#[test]
fn helix_transforms_and_interpolates_without_stretching_height() {
    let mut d = generator(
        "helix",
        json!({"count":{"const":5},"radius":{"keyframes":[{"tick":0,"value":1},{"tick":4,"value":3}]},"height":{"const":4},"turns":{"const":-1}}),
    );
    let tf = &mut d["emitters"][0]["transform"];
    tf["scale"]["const"] = json!([2, 3, 1]);
    tf["rotation_deg"]["const"] = json!([0, 0, 90]);
    tf["translation"]["const"] = json!([1, 0, 2]);
    let e = effect(&d);
    let f = e.frame(2).unwrap();
    close(f[0].position, [7., 4., 2.]);
    close(f[1].position, [4., 0., 0.]);
    close(f[4].position, [-5., 4., 2.]);
    close(e.frame(0).unwrap()[4].position, [-5., 2., 2.]);
}
#[test]
fn sphere_has_equal_area_latitude_bands() {
    let e = effect(&generator(
        "sphere",
        json!({"count":{"const":100},"radius":{"const":2}}),
    ));
    let f = e.frame(0).unwrap();
    assert_eq!(f.len(), 100);
    for (i, p) in f.iter().enumerate() {
        let [x, y, z] = p.position;
        assert!((x * x + y * y + z * z - 4.).abs() < 1e-10);
        assert!((y - (1.98 - i as f64 * 0.04)).abs() < 1e-10);
    }
}
#[test]
fn points_keep_order_and_fallback_color_in_both_outputs() {
    let mut d = with_source(
        json!({"type":"points","provenance":{"format":"manual"},"points":[{"position":[1,2,3],"color":[0.2,0.4,1,1]},{"position":[0,0,0]}]}),
    );
    assert_eq!(effect(&d).frame(0).unwrap()[0].dust.color, [1., 0.55, 0.15]);
    d["emitters"][0]["output"]["point_color"] = json!("replace");
    let e = effect(&d);
    let f = e.frame(0).unwrap();
    close(f[0].position, [1., 2., 3.]);
    close(f[0].dust.color, [0.2, 0.4, 1.]);
    close(f[1].dust.color, [1., 0.55, 0.15]);
    let temp = Temp::new("points");
    let a = compile(d.to_string().as_bytes(), "points").unwrap();
    assert_eq!(a.stats["requested_particles"], 40);
    a.write(&temp.0, false).unwrap();
    let frame =
        fs::read_to_string(temp.0.join("data/points/function/frames/0.mcfunction")).unwrap();
    assert!(frame.contains("color:[0.2,0.4,1],scale:1.2} ~1 ~2 ~3"));
    assert!(frame.contains("color:[1,0.55,0.15],scale:1.2} ~0 ~0 ~0"));
    d["emitters"][0]["source"]["points"][0]["color"][3] = json!(0.5);
    assert!(Effect::parse(d.to_string().as_bytes()).is_err());
}
#[test]
fn reject_invalid_geometry() {
    for d in [
        with_source(json!({"type":"points","points":[]})),
        with_source(json!({"type":"points","points":[{"position":[0,0,0],"color":[1,2,3,1]}]})),
        generator(
            "line",
            json!({"start":{"const":[0,0,0]},"end":{"const":[0,0,0]},"count":{"const":4}}),
        ),
        generator("sphere", json!({"radius":{"const":-1},"count":{"const":4}})),
        generator(
            "helix",
            json!({"radius":{"const":1},"count":{"const":4},"height":{"const":4},"turns":{"const":0}}),
        ),
        generator(
            "bezier",
            json!({"count":{"const":2},"start":{"const":[0,0,0]}}),
        ),
    ] {
        assert!(Effect::parse(d.to_string().as_bytes()).is_err());
    }
}
#[test]
fn nova_uses_all_six_source_kinds() {
    let src = include_bytes!("../examples/nova.mcfx.json");
    let e = Effect::parse(src).unwrap();
    assert_eq!(e.frame(0).unwrap().len(), 646);
    assert!(e.frame(1).unwrap().is_empty());
    let a = compile(src, "fxnova").unwrap();
    assert_eq!(a.stats["particle_commands"], 646 * 20);
}

const WISP: &[u8] = include_bytes!("../examples/wisp.mcfx.json");
#[test]
fn group_orbit_reuses_local_frame_and_preserves_anchor() {
    let e = Effect::parse(WISP).unwrap();
    let a = compile(WISP, "fxwisp").unwrap();
    assert_eq!(a.stats["events"], 80);
    assert_eq!(a.stats["unique_frames"], 1);
    assert_eq!(a.stats["stored_particle_commands"], 64);
    assert_eq!(a.stats["particle_commands"], 5120);
    close(e.path()[5], [2.35, 1.15, 0.]);
    close(e.path()[25], [0., 1.15, 2.35]);
    let start = e.frame(5).unwrap();
    let end = e.frame(25).unwrap();
    for (p, q) in start.iter().zip(end) {
        close(
            std::array::from_fn(|i| q.position[i] - p.position[i]),
            [-2.35, 0., 2.35],
        );
    }
    let temp = Temp::new("orbit_translation");
    a.write(&temp.0, false).unwrap();
    let commands = time_table(&temp.0.join("data/fxwisp/function"));
    assert!(commands.contains("matches 25 positioned ~0 ~1.15 ~2.35 run function fxwisp:frames/0"));
}

#[test]
fn motion_samples_distance_and_return_trip() {
    let mut d = doc();
    d["motion"] = json!({"kind":"polyline","points":[[0,0,0],[1,0,0],[1,3,0]],"ping_pong":true});
    let e = effect(&d);
    for (tick, p) in [
        (0, [0., 0., 0.]),
        (5, [1., 0., 0.]),
        (20, [1., 3., 0.]),
        (35, [1., 0., 0.]),
        (39, [0.2, 0., 0.]),
    ] {
        close(e.path()[tick], p);
    }
    d["motion"] = json!({"kind":"bezier","start":[0,0,0],"control1":[0,0,0],"control2":[0,0,0],"end":[39,0,0],"ping_pong":false});
    let e = effect(&d);
    for (i, p) in e.path().iter().enumerate() {
        close(*p, [i as f64, 0., 0.]);
    }
    d["motion"] = json!({"kind":"polyline","points":[[0,0,0],[0,0,0]],"ping_pong":true});
    assert!(Effect::parse(d.to_string().as_bytes()).is_err());
    d["motion"] = json!({"kind":"orbit","radius":2,"height":1,"phase_deg":0,"turns":-1});
    close(effect(&d).path()[10], [0., 1., -2.]);
    d["motion"]["turns"] = json!(0);
    assert!(Effect::parse(d.to_string().as_bytes()).is_err());
}

fn shared_project(temp: &Temp) -> mcfx::project::Project {
    let root = &temp.0;
    for dir in [
        "src/test/data/minecraft/tags/function",
        "content/items",
        "content/poses",
        "content/fx",
    ] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    for (name, bytes) in [
        (
            "project.json",
            r#"{"minecraft_version":"1.21.8","id":"test","namespace":"long_namespace","datapack":"src/test","other_tool":true}"#,
        ),
        (
            "src/test/pack.mcmeta",
            r#"{"pack":{"pack_format":81,"description":"Keep me"}}"#,
        ),
        (
            "src/test/data/minecraft/tags/function/load.json",
            r#"{"replace":true,"values":["long_namespace:load",{"id":"optional:f","required":false}]}"#,
        ),
        ("content/items/apple.json", "{}"),
        ("content/poses/idle.json", "{}"),
        ("content/fx/first.json", "{}"),
    ] {
        fs::write(root.join(name), bytes).unwrap();
    }
    mcfx::project::Project::open(&root.join("project.json")).unwrap()
}
#[test]
fn project_roundtrip_keeps_other_tools_and_detects_conflicts() {
    let temp = Temp::new("shared");
    let root = &temp.0;
    let mut p = shared_project(&temp);
    assert_eq!(p.items, ["apple"]);
    assert_eq!(p.poses, ["idle"]);
    assert_eq!(p.legacy, ["first"]);
    p.save("wisp", WISP, None).unwrap();
    p.save("example_ring", SAMPLE, None).unwrap();
    assert!(p.save("wisp", WISP, None).is_err());
    assert!(p.save("wisp", WISP, Some(b"changed")).is_err());
    assert!(p.build(true).is_err());
    let dir = root.join("src/test/data/long_namespace/function/mcfx");
    assert!(!dir.exists());
    let stats = p.build(false).unwrap();
    assert_ne!(
        stats["wisp"]["scoreboard"],
        stats["example_ring"]["scoreboard"]
    );
    for _ in 0..2 {
        p.build(false).unwrap();
        p.build(true).unwrap();
    }
    let load = root.join("src/test/data/minecraft/tags/function/load.json");
    let tag: Value = serde_json::from_slice(&fs::read(&load).unwrap()).unwrap();
    assert_eq!(
        tag,
        json!({"replace":true,"values":["long_namespace:load",{"id":"optional:f","required":false},"long_namespace:mcfx/load"]})
    );
    assert_eq!(
        fs::read_to_string(root.join("content/fx/first.json")).unwrap(),
        "{}"
    );
    assert!(
        time_table(&dir.join("wisp")).contains("run function long_namespace:mcfx/wisp/frames/0")
    );
    let mut bytes = WISP.to_vec();
    bytes.push(b'\n');
    p.save("wisp", &bytes, Some(WISP)).unwrap();
    assert!(p.build(true).is_err());
    p.build(false).unwrap();
    fs::write(dir.join("manual.mcfunction"), "say keep").unwrap();
    assert!(p.build(false).is_err());
    assert!(p.build(true).is_err());
    assert_eq!(
        fs::read_to_string(dir.join("manual.mcfunction")).unwrap(),
        "say keep"
    );
}

#[test]
fn project_rejects_wrong_version_unsafe_paths_and_invalid_hooks() {
    let temp = Temp::new("bad_project");
    let root = &temp.0;
    let mut p = shared_project(&temp);
    assert!(p.read("../x").is_err());
    p.save("wisp", WISP, None).unwrap();
    fs::write(
        root.join("src/test/data/minecraft/tags/function/tick.json"),
        "{}",
    )
    .unwrap();
    assert!(p.build(false).is_err());
    assert!(!root.join("src/test/data/long_namespace").exists());
    let cfg = root.join("project.json");
    let original: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
    for (key, val) in [
        ("datapack", "../test"),
        ("minecraft_version", "26.3"),
        ("namespace", "../x"),
    ] {
        let mut changed = original.clone();
        changed[key] = json!(val);
        fs::write(&cfg, changed.to_string()).unwrap();
        assert!(mcfx::project::Project::open(root).is_err());
    }
}

#[test]
fn wireframes_spend_the_exact_budget_without_repeating_corners() {
    for (kind, n, vertices) in [("box", 116, 8), ("octahedron", 114, 6)] {
        let d = generator(kind, json!({"count":{"const":n},"radius":{"const":2}}));
        let e = effect(&d);
        let sites = e.frame(0).unwrap();
        assert_eq!(sites.len(), n);
        for s in &sites {
            let coords = s.position.map(f64::abs);
            if kind == "box" {
                assert!(coords.iter().filter(|&&v| (v - 2.).abs() < 1e-9).count() >= 2);
            } else {
                assert!((coords.iter().sum::<f64>() - 2.).abs() < 1e-9);
            }
        }
        for corner in &sites[..vertices] {
            assert_eq!(
                sites
                    .iter()
                    .filter(|p| p.position == corner.position)
                    .count(),
                1
            );
        }
    }
    let prism = |top: f64| {
        generator(
            "prism",
            json!({"count":{"const":105},"sides":{"const":5},"height_ratio":{"const":2},"top_ratio":{"const":top},"radius":{"const":2}}),
        )
    };
    for top in [0., 0.5, 1.] {
        let e = effect(&prism(top));
        let sites = e.frame(0).unwrap();
        assert_eq!(sites.len(), 105);
        close(sites[0].position, [2., -2., 0.]);
        close(sites[5].position, [top * 2., 2., 0.]);
        assert_eq!(
            sites.iter().filter(|p| p.position == [0., 2., 0.]).count(),
            usize::from(top == 0.)
        );
    }
}
#[test]
fn equal_wire_edges_break_ties_by_source_order() {
    for n in 3..=128 {
        let d = generator(
            "polygon",
            json!({"sides":{"const":n},"step":{"const":1},"radius":{"const":1},"count":{"const":n+1}}),
        );
        let e = effect(&d);
        let sites = e.frame(0).unwrap();
        let p = sites[1].position;
        close(sites[n].position, [(1. + p[0]) / 2., 0., p[2] / 2.]);
    }
    // 43 interior points. The three leftover sites belong to the first
    // three equal base edges, including on Windows where sin/cos differ.
    let d = generator(
        "prism",
        json!({"count":{"const":48},"sides":{"const":4},"height_ratio":{"const":2.8},"top_ratio":{"const":0},"radius":{"const":1}}),
    );
    let e = effect(&d);
    let sites = e.frame(0).unwrap();
    assert_eq!(sites.len(), 48);
    close(sites[5].position, [0.8, -1.4, 0.2]);
    close(sites[16].position, [-0.2, -1.4, 0.8]);
    close(sites[27].position, [-0.8, -1.4, -0.2]);
    close(sites[38].position, [0.25, -1.4, -0.75]);
}
#[test]
fn star_cycles_and_strokes_keep_disconnected_edges() {
    let d = generator(
        "polygon",
        json!({"sides":{"const":6},"step":{"const":2},"radius":{"const":2},"count":{"const":12}}),
    );
    let e = effect(&d);
    let sites = e.frame(0).unwrap();
    assert_eq!(sites.len(), 12);
    close(sites[6].position, [0.5, 0., 3_f64.sqrt() / 2.]);
    for site in &sites[6..] {
        assert!((site.position[0].hypot(site.position[2]) - 1.).abs() < 1e-9);
    }
    let d = generator(
        "stroke",
        json!({"vertices":{"const":[[0,0,0],[3,0,0],[3,1,0]]},"count":{"const":7},"closed":{"const":false}}),
    );
    let e = effect(&d);
    let s = e.frame(0).unwrap();
    assert_eq!(s.len(), 7);
    close(s[2].position, [3., 1., 0.]);
    close(s[3].position, [0.75, 0., 0.]);
    close(s[6].position, [3., 0.5, 0.]);
}
#[test]
fn disc_wave_and_cloud_are_deterministic() {
    let settings = json!({"radius":{"const":2},"count":{"const":150}});
    let mut d = generator("random_cloud", settings.clone());
    let e = effect(&d);
    let f = effect(&d);
    assert_eq!(e.frame(0).unwrap(), f.frame(2).unwrap());
    for p in e.frame(0).unwrap() {
        assert!(p.position.iter().map(|c| c * c).sum::<f64>() <= 4.);
    }
    d["seed"] = json!(931);
    assert_ne!(
        e.frame(0).unwrap()[0].position,
        effect(&d).frame(0).unwrap()[0].position
    );
    for (i, s) in effect(&generator("disc", settings))
        .frame(0)
        .unwrap()
        .iter()
        .enumerate()
    {
        assert!(
            (s.position[0].hypot(s.position[2]).powi(2) - 4. * (i as f64 + 0.5) / 150.).abs()
                < 1e-9
        );
        assert_eq!(s.position[1], 0.);
    }
    let d = generator(
        "wave",
        json!({"height":{"const":2},"turns":{"const":1},"count":{"const":5},"radius":{"const":4}}),
    );
    close(effect(&d).frame(0).unwrap()[1].position, [-2., 0., 2.]);
}
#[test]
fn array_maps_positions_directions_colors_and_gizmo_inverse() {
    let mut d =
        with_source(json!({"type":"points","points":[{"position":[1,2,0],"color":[0.3,1,0,1]}]}));
    let r = &mut d["emitters"][0];
    r["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":4},"distance":{"const":2},"phase_deg":{"const":0},"turns":{"const":1}}}]);
    r["output"]["point_color"] = json!("replace");
    r["output"]["count"] = json!({"const":0});
    r["output"]["delta"] = json!({"const":[1,0,0]});
    r["transform"] = json!({"translation":{"const":[1,0,1]},"scale":{"const":[2,1,3]}});
    let e = effect(&d);
    let sites = e.frame(0).unwrap();
    assert_eq!(sites.len(), 4);
    close(sites[0].position, [7., 2., 1.]);
    close(sites[1].position, [1., 2., 10.]);
    close(sites[1].dust.delta, [0., 0., 1.]);
    close(sites[1].dust.color, [0.3, 1., 0.]);
    close(e.frame(10).unwrap()[0].position, sites[1].position);
    let map = e.layer_map(sites[0].emitter, 4).unwrap();
    close(
        map.local(e.frame(4).unwrap()[0].position).unwrap(),
        [1., 2., 0.],
    );
    let mut over = d.clone();
    over["emitters"][0]["source"]["points"] = json!(vec![json!({"position":[1,0,0]}); 4097]);
    assert!(Effect::parse(over.to_string().as_bytes()).is_err());
}
#[test]
fn malformed_shapes_fail_before_export() {
    for d in [
        generator(
            "polygon",
            json!({"count":{"const":50},"sides":{"const":6},"step":{"const":3},"radius":{"const":2}}),
        ),
        generator(
            "stroke",
            json!({"vertices":{"const":[[1,2,0],[1,2,0]]},"closed":{"const":false},"count":{"const":3}}),
        ),
        generator("box", json!({"count":{"const":7},"radius":{"const":1}})),
        generator(
            "prism",
            json!({"count":{"const":60},"sides":{"const":4},"height_ratio":{"const":0},"top_ratio":{"const":1},"radius":{"const":1}}),
        ),
    ] {
        assert!(Effect::parse(d.to_string().as_bytes()).is_err());
    }
}
#[test]
fn sample_patterns_export_as_animated_frames() {
    for (src, n) in [
        (
            include_bytes!("../examples/crystal.mcfx.json").as_slice(),
            1538,
        ),
        (
            include_bytes!("../examples/sigil.mcfx.json").as_slice(),
            2403,
        ),
    ] {
        let a = compile(src, "test").unwrap();
        assert_eq!(a.stats["events"], 20);
        assert_eq!(a.stats["peak_sites"], n);
        assert_eq!(a.stats["particle_commands"], 20 * n);
        assert_eq!(a.stats["unique_frames"], 20);
        assert_eq!(a.stats["viewer_estimate"]["warning"], "none_under_model");
    }
}

#[test]
fn animated_transform_color_and_scale_share_the_baked_curve() {
    let mut d = generator(
        "line",
        json!({"count":{"const":2},"start":{"const":[1,0,0]},"end":{"const":[2,0,0]}}),
    );
    let l = &mut d["emitters"][0];
    l["transform"] = json!({
        "translation":{"keyframes":[{"tick":0,"value":[0,0,0],"easing":"ease_in"},{"tick":8,"value":[4,8,0]}]},
        "rotation_deg":{"keyframes":[{"tick":0,"value":[0,0,0]},{"tick":8,"value":[0,180,0]}]},
        "scale":{"keyframes":[{"tick":0,"value":[1,1,1],"easing":"ease_out"},{"tick":8,"value":[5,1,1]}]}
    });
    l["output"]["config"] = json!({"color":{"keyframes":[{"tick":0,"value":[1,0,0],"easing":"smooth"},{"tick":8,"value":[0,1,1]}]},"scale":{"keyframes":[{"tick":0,"value":0.5,"easing":"step"},{"tick":8,"value":1.6}]}});
    let e = effect(&d);
    let f = e.frame(4).unwrap();
    close(f[0].position, [1., 2., -4.]);
    close(
        e.layer_map("ring", 4)
            .unwrap()
            .local(f[0].position)
            .unwrap(),
        [1., 0., 0.],
    );
    close(
        e.frame(2).unwrap()[0].dust.color,
        [0.84375, 0.15625, 0.15625],
    );
    assert_eq!(f[0].dust.scale, 0.5);
    assert_eq!(e.frame(14).unwrap()[0].dust.scale, 1.6);
    let temp = Temp::new("animation");
    compile(d.to_string().as_bytes(), "test")
        .unwrap()
        .write(&temp.0, false)
        .unwrap();
    let frame = fs::read_to_string(temp.0.join("data/test/function/frames/2.mcfunction")).unwrap();
    assert!(frame.contains("color:[0.5,0.5,0.5],scale:0.5} ~1 ~2 ~-4"));
}
#[test]
fn reveal_follows_strokes_and_separate_cycles_instead_of_vertex_storage() {
    let mut d = generator(
        "stroke",
        json!({"vertices":{"const":[[0,0,0],[2,0,0],[2,2,0]]},"closed":{"const":false},"count":{"const":5}}),
    );
    d["emitters"][0]["reveal"] = json!({"keyframes":[{"tick":0,"value":0},{"tick":10,"value":1}]});
    let e = effect(&d);
    let expected = [
        [0., 0., 0.],
        [1., 0., 0.],
        [2., 0., 0.],
        [2., 1., 0.],
        [2., 2., 0.],
    ];
    for i in 0..=5 {
        assert_eq!(
            e.frame(2 * i)
                .unwrap()
                .iter()
                .map(|p| p.position)
                .collect::<Vec<_>>(),
            expected[..i as usize]
        );
    }
    d["emitters"][0]["source"] = json!({"type":"generator","kind":"polygon","settings":{"sides":{"const":6},"step":{"const":2},"count":{"const":12},"radius":{"const":1}}});
    d["emitters"][0]["reveal"] = json!({"const":0.5});
    let e = effect(&d);
    assert_eq!(
        e.frame(0)
            .unwrap()
            .iter()
            .map(|p| p.index)
            .collect::<Vec<_>>(),
        vec![0, 6, 2, 8, 4, 10]
    );
}
#[test]
fn density_then_reveal_counts_actual_array_sites_and_quiet_ticks() {
    let mut d = generator(
        "line",
        json!({"start":{"const":[0,0,0]},"end":{"const":[9,0,0]},"count":{"const":10}}),
    );
    let r = &mut d["emitters"][0];
    r["density"] = json!({"keyframes":[{"tick":0,"value":0},{"tick":4,"value":0.5}]});
    r["reveal"] = json!({"const":0.7});
    r["reveal_mode"] = json!("sequential");
    r["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":2},"distance":{"const":1},"turns":{"const":0},"phase_deg":{"const":0}}}]);
    let e = effect(&d);
    assert!(e.frame(0).unwrap().is_empty());
    assert_eq!(
        e.frame(4)
            .unwrap()
            .iter()
            .map(|p| p.index)
            .collect::<Vec<_>>(),
        vec![0, 2, 5, 7, 9, 10, 12]
    );
    let stats = compile(d.to_string().as_bytes(), "test").unwrap().stats;
    assert_eq!(stats["events"], 19);
    assert_eq!(stats["particle_commands"], e.counts.total);
    assert_eq!(e.counts.peak, 7);
    d["emitters"][0]["reveal_mode"] = json!("together");
    assert_eq!(effect(&d).frame(4).unwrap().len(), 8);
}
#[test]
fn invalid_curves_rejected_on_all_layers() {
    for (path, value) in [
        ("density", json!({"const":-0.1})),
        ("reveal", json!({"keyframes":[{"tick":1,"value":1.1}]})),
        ("reveal_mode", json!("teleport")),
        (
            "density",
            json!({"keyframes":[{"tick":3,"value":1},{"tick":3,"value":0}]}),
        ),
        (
            "reveal",
            json!({"keyframes":[{"tick":0,"value":1,"easing":"unknown"}]}),
        ),
        (
            "transform",
            json!({"scale":{"keyframes":[{"tick":40,"value":[1,2,3]}]}}),
        ),
        (
            "transform",
            json!({"translation":{"keyframes":[{"tick":1,"value":[1,2]}]}}),
        ),
    ] {
        let mut d = doc();
        d["emitters"][0][path] = value;
        assert!(Effect::parse(d.to_string().as_bytes()).is_err());
    }
    for (prop, value) in [("color", json!([1.2, 0, 0])), ("scale", json!(0))] {
        let mut d = doc();
        d["emitters"][0]["output"]["config"][prop] =
            json!({"keyframes":[{"tick":3,"value":value}]});
        assert!(Effect::parse(d.to_string().as_bytes()).is_err());
    }
}
#[test]
fn unfolding_examples_reach_full_density_then_retract() {
    for bytes in [
        include_bytes!("../examples/bloom.mcfx.json").as_slice(),
        include_bytes!("../examples/glyph.mcfx.json").as_slice(),
    ] {
        let e = Effect::parse(bytes).unwrap();
        let n = |t| e.frame(t).unwrap().len();
        assert!(n(0) > 0 && n(0) < n(28) && n(28) < n(78) && n(78) > n(96));
        assert_eq!(n(79), 0);
        assert_eq!(n(78), e.counts.peak);
        let stats = compile(bytes, "demo").unwrap().stats;
        assert_eq!(stats["particle_commands"], (0..100).map(n).sum::<usize>());
        assert_eq!(stats["events"], 50);
    }
}

#[test]
fn parent_pivots_precede_path_and_directions_only_rotate() {
    let mut d = doc();
    let l = &mut d["emitters"][0];
    l["group"] = json!("halo");
    l["source"] = json!({"type":"points","points":[{"position":[1,0,0]}]});
    l["transform"] = json!({"translation":{"const":[1,0,0]}});
    l["output"]["count"] = json!({"const":0});
    l["output"]["delta"] = json!({"const":[1,0,0]});
    d["groups"] = json!([{"id":"halo","pivot":[1,0,0],"transform":{
        "rotation_deg":{"keyframes":[{"tick":0,"value":[0,0,0]},{"tick":20,"value":[0,0,180]}]},
        "scale":{"const":[2,3,1]},"translation":{"const":[0,1,0]}}}]);
    d["pivot"] = json!([0, 1, 0]);
    d["transform"] = json!({"rotation_deg":{"const":[90,0,0]},"scale":{"const":[1,3,1]},"translation":{"const":[0,4,1]}});
    d["motion"] = json!({"kind":"orbit","radius":2,"height":1,"phase_deg":0,"turns":1});
    let e = effect(&d);
    let site = e.frame(10).unwrap()[0].position;
    // local [2,0,0] -> group [1,3,0] -> effect [1,5,7] -> path.
    close(site, [1., 6., 9.]);
    close(e.frame(10).unwrap()[0].dust.delta, [0., 0., 1.]);
    let map = e.layer_map("ring", 10).unwrap();
    close(map.point([1., 0., 0.]), site);
    close(map.local(site).unwrap(), [1., 0., 0.]);
    let parent = e.parent_map(10, false, Some("halo")).unwrap();
    close(parent.local(site).unwrap(), [2., 0., 0.]);
    assert_eq!(
        compile(d.to_string().as_bytes(), "fxgroup").unwrap().stats["particle_commands"],
        20
    );
}

#[test]
fn group_validation_and_visibility_are_shared_with_budget() {
    let mut d = doc();
    d["groups"] = json!([{"id":"halo","enabled":false}]);
    let mut second = d["emitters"][0].clone();
    second["id"] = json!("other");
    second["group"] = json!("halo");
    d["emitters"].as_array_mut().unwrap().push(second);
    assert_eq!(effect(&d).counts.peak, 64);
    d["groups"][0]["enabled"] = json!(true);
    assert_eq!(effect(&d).frame(0).unwrap().len(), 128);
    for (path, value) in [
        ("/groups", json!([{"id":"halo"},{"id":"halo"}])),
        ("/groups", json!([{"id":"halo","pivot":[1000001,0,0]}])),
        (
            "/groups",
            json!([{"id":"halo","transform":{"translation":{"keyframes":[{"tick":40,"value":[0,0,1]}]}}}]),
        ),
        ("/emitters/1/group", json!("typo")),
    ] {
        let mut bad = d.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert!(Effect::parse(bad.to_string().as_bytes()).is_err());
    }
}
#[test]
fn clip_library_is_validated_and_independent_of_playback() {
    let mut d = doc();
    let keys = json!({"keyframes":[{"tick":0,"value":0},{"tick":79,"value":1}]});
    d["clips"] = json!([{"label":"draw","duration_ticks":80,"tracks":{"reveal":keys}}]);
    assert_eq!(
        effect(&doc()).frame(20).unwrap(),
        effect(&d).frame(20).unwrap()
    );
    for tracks in [
        json!({"scale":keys}),
        json!({"bad":keys}),
        json!({"radius":keys}),
        json!({}),
        json!({"density":{"keyframes":[{"tick":0,"value":0},{"tick":42,"value":1}]}}),
    ] {
        d["clips"][0]["tracks"] = tracks;
        assert!(Effect::parse(d.to_string().as_bytes()).is_err());
    }
}
const BURST: &[u8] = include_bytes!("../examples/burst.mcfx.json");
fn explosion() -> Value {
    serde_json::from_slice(BURST).unwrap()
}
#[test]
fn burst_vectors_are_seeded_and_rotated_independently_of_scale() {
    let mut d = explosion();
    let e = effect(&d);
    let f = e.frame(0).unwrap();
    assert_eq!(f, e.frame(0).unwrap());
    assert_eq!(f.len(), 444);
    assert_eq!(
        f.iter()
            .filter(|p| p.dust.kind == mcfx::particle::Kind::EndRod)
            .count(),
        288
    );
    for p in &f[..288] {
        assert_eq!(p.position, [0.; 3]);
        assert_eq!(p.dust.count, 0);
        assert_eq!(p.dust.speed, 1.);
        let speed = p.dust.delta.iter().map(|x| x * x).sum::<f64>().sqrt();
        assert!((0.13..=0.42).contains(&speed));
    }
    for i in 0..3 {
        for sign in [-1., 1.] {
            assert!(f[..288].iter().any(|p| p.dust.delta[i] * sign > 0.25));
        }
    }
    d["seed"] = json!(343);
    assert_ne!(f[0].dust.delta, effect(&d).frame(0).unwrap()[0].dust.delta);
    d["transform"] = json!({"rotation_deg":{"const":[0,0,90]},"scale":{"const":[2,3,4]},"translation":{"const":[2,3,-5]}});
    let s = &mut d["emitters"][0]["source"]["settings"];
    s["cone_deg"]["const"] = json!(0);
    s["speed_min"]["const"] = json!(0.42);
    let e = effect(&d);
    for p in &e.frame(0).unwrap()[..288] {
        close(p.position, [2., 3., -5.]);
        close(p.dust.delta, [-0.42, 0., 0.]);
    }
    let tmp = Temp::new("burst");
    compile(d.to_string().as_bytes(), "fxburst")
        .unwrap()
        .write(&tmp.0, false)
        .unwrap();
    let text = fs::read_to_string(tmp.0.join("data/fxburst/function/frames/0.mcfunction")).unwrap();
    assert_eq!(
        text.lines()
            .filter(|s| *s == "particle minecraft:end_rod ~2 ~3 ~-5 -0.42 0 0 1 0 normal")
            .count(),
        288
    );
}
#[test]
fn burst_regions_trails_and_invalid_combinations() {
    let mut d = explosion();
    d["emitters"][0]["source"]["settings"]["extent"]["const"] = json!([2, 1, 3]);
    let e = effect(&d);
    for p in &e.frame(0).unwrap()[..288] {
        let [x, y, z] = p.position;
        assert!(x * x / 4. + y * y + z * z / 9. <= 1.);
    }
    d["emitters"][0]["source"]["settings"]["region"]["const"] = json!("box");
    let e = effect(&d);
    assert!(e.frame(0).unwrap()[..288].iter().any(|p| {
        let [x, y, z] = p.position;
        assert!(x.abs() <= 2. && y.abs() <= 1. && z.abs() <= 3.);
        x * x / 4. + y * y + z * z / 9. > 1.
    }));
    d["emitters"][1]["schedule"]["start_tick"] = json!(3);
    let s = &mut d["emitters"][1]["source"]["settings"];
    s["extent"]["const"] = json!([0, 0, 0]);
    s["cone_deg"]["const"] = json!(0);
    s["speed_min"]["const"] = json!(0.16);
    let e = effect(&d);
    close(e.frame(3).unwrap()[0].position, [0.; 3]);
    close(e.frame(13).unwrap()[0].position, [0., 1.45, 0.]);
    for (key, bad) in [
        ("count", json!(0)),
        ("speed_min", json!(0.5)),
        ("cone_deg", json!(181)),
        ("extent", json!([-1, 0, 1])),
        ("gravity", json!(1)),
        ("region", json!("invalid")),
    ] {
        let mut invalid = d.clone();
        invalid["emitters"][0]["source"]["settings"][key]["const"] = bad;
        assert!(
            Effect::parse(invalid.to_string().as_bytes()).is_err(),
            "{key}"
        );
    }
    for i in [0, 3] {
        let mut invalid = d.clone();
        invalid["emitters"][i]["output"]["count"]["const"] = json!(if i == 0 { 1 } else { 0 });
        assert!(Effect::parse(invalid.to_string().as_bytes()).is_err());
    }
}
#[test]
fn chart_matches_compiler_without_sampling_positions() {
    for src in [
        SAMPLE,
        BURST,
        RISE,
        include_bytes!("../examples/abyss.mcfx.json"),
        include_bytes!("../examples/orrery.mcfx.json"),
    ] {
        let e = Effect::parse(src).unwrap();
        let load = e.load_profile().unwrap();
        assert!(std::ptr::eq(load, e.load_profile().unwrap()));
        let stats = compile(src, "load").unwrap().stats;
        assert_eq!(
            stats["requested_particles"],
            load.iter().map(|v| v.requested).sum::<u64>()
        );
        assert_eq!(
            stats["particle_commands"],
            load.iter().map(|v| v.commands).sum::<u64>()
        );
        assert_eq!(
            stats["viewer_estimate"]["peak_expected_demand"],
            load.iter().map(|v| v.alive()).max().unwrap()
        );
        assert_eq!(
            stats["viewer_estimate"]["peak_upper_bound"],
            load.iter().map(|v| v.upper()).max().unwrap()
        );
        for (t, l) in load.iter().enumerate() {
            let sites = e.frame(t as u32).unwrap();
            assert_eq!(l.commands, sites.len() as u64);
            assert_eq!(
                l.requested,
                sites
                    .iter()
                    .map(|s| s.dust.count.max(1) as u64)
                    .sum::<u64>()
            );
        }
    }
}
#[test]
fn queues_are_independent_and_loops_include_old_cohorts() {
    let mut d = explosion();
    let mut spray = d["emitters"][3].take();
    spray["output"]["count"]["const"] = json!(12);
    spray["schedule"]["at_tick"] = json!(0);
    d["emitters"] = json!([spray]);
    d["timeline"]["loop"] = json!(false);
    let e = effect(&d);
    let l = e.load_profile().unwrap();
    assert_eq!((l[0].commands, l[0].requested), (1, 12));
    assert_eq!([60, 61, 71, 72].map(|t| l[t].alive()), [12, 11, 1, 0]);
    d["timeline"]["duration_ticks"] = json!(1);
    assert_eq!(effect(&d).preview_duration(), 72);
    d["timeline"]["loop"] = json!(true);
    let e = effect(&d);
    let t = e.load_profile().unwrap()[0];
    assert_eq!((t.alive(), t.upper()), (798, 864));
    d["timeline"]["loop"] = json!(false);
    d["emitters"][0]["output"]["count"]["const"] = json!(12000);
    let mut dust = doc()["emitters"][0].clone();
    dust["schedule"] = json!({"type":"once","at_tick":0});
    dust["source"]["settings"]["radius"] = json!({"const":1.5});
    dust["output"]["count"]["const"] = json!(180);
    dust["output"]["config"]["scale"] = json!({"const":1});
    d["emitters"].as_array_mut().unwrap().push(dust);
    let e = effect(&d);
    let t = e.load_profile().unwrap()[0];
    assert!(t.alive() > 16384 && t.worst_queue() == 12000);
    assert_eq!(
        compile(d.to_string().as_bytes(), "queues").unwrap().stats["viewer_estimate"]["warning"],
        "none_under_model"
    );
}

const RISE: &[u8] = include_bytes!("../examples/rise.mcfx.json");

fn with_emission() -> Value {
    let rise: Value = serde_json::from_slice(RISE).unwrap();
    let mut d = doc();
    let l = &mut d["emitters"][0];
    l["source"]["settings"] = json!({"count":{"const":4},"radius":{"const":1}});
    l["emission"] = rise["emitters"][0]["emission"].clone();
    let s = &mut l["emission"];
    s["draw_source"] = json!(false);
    s["timing"] = json!("follow");
    s["delay"] = json!(0);
    s["rate"] = json!({"const":4});
    s["speed"] = json!({"const":0.25});
    s["cone_deg"] = json!({"const":0});
    s["variation"] = json!(0);
    s["reroll"] = json!(false);
    d
}

#[test]
fn pattern_launch_uses_visible_samples_and_rotates_without_stretching_velocity() {
    let mut d = with_emission();
    let l = &mut d["emitters"][0];
    l["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":2},"distance":{"const":0},"turns":{"const":0},"phase_deg":{"const":0}}}]);
    l["group"] = json!("g");
    l["reveal_mode"] = json!("sequential");
    l["reveal"] = json!({"const":0.75});
    l["emission"]["rate"] = json!({"const":8});
    d["groups"] = json!([{"id":"g","transform":{"rotation_deg":{"const":[0,0,90]},"scale":{"const":[2,3,4]}}}]);
    let e = effect(&d);
    let sites = e.frame(0).unwrap();
    assert_eq!(
        sites.iter().map(|x| x.index).collect::<Vec<_>>(),
        vec![0, 1, 2, 3, 4, 5]
    );
    close(sites[0].position, [0., 2., 0.]);
    for (s, (native, g)) in sites.iter().zip(e.emission_guides("ring", 0)) {
        assert!(
            native
                && s.dust.kind == mcfx::particle::Kind::EndRod
                && s.dust.count == 0
                && s.dust.speed == 1.
        );
        close(s.dust.delta, [-0.25, 0., 0.]);
        close(s.position, g[0]);
    }
    let tmp = Temp::new("launch");
    compile(d.to_string().as_bytes(), "test")
        .unwrap()
        .write(&tmp.0, false)
        .unwrap();
    let f = fs::read_to_string(tmp.0.join("data/test/function/frames/0.mcfunction")).unwrap();
    assert!(
        f.contains("particle minecraft:end_rod ~0 ~2 ~0 -0.25 0 0 1 0 normal"),
        "{f}"
    );
    d["emitters"][0]["emission"]["draw_source"] = json!(true);
    assert_eq!(effect(&d).frame(0).unwrap().len(), 12);
}

#[test]
fn cadence_stops_new_shots_while_existing_trails_overlap_and_expire() {
    let mut d = with_emission();
    let l = &mut d["emitters"][0];
    l["schedule"] = json!({"type":"repeating","start_tick":2,"end_tick":13,"interval_ticks":4});
    let s = &mut l["emission"];
    s["timing"] = json!("pulse");
    s["mode"] = json!("hybrid");
    s["delay"] = json!(1);
    s["period"] = json!(7);
    s["width"] = json!(3);
    s["trail_ticks"] = json!(4);
    let e = effect(&d);
    assert_eq!(e.next_emission("ring", 6), Some(10));
    assert_eq!(e.next_emission("ring", 13), Some(3));
    for t in 0..40 {
        let frames = [3u32, 5, 10, 12];
        let a = usize::from(frames.contains(&t)) * 4;
        let b = frames
            .iter()
            .filter(|&&birth| birth <= t && t < birth + 4)
            .count()
            * 4;
        assert_eq!(e.emission_load("ring", t), Some((a, b)));
        assert_eq!(e.frame(t).unwrap().len(), a + b);
    }
    d["emitters"][0]["emission"]["rate"] = json!({"const":0});
    assert_eq!(effect(&d).next_emission("ring", 0), None);
}

#[test]
fn trail_tracks_birth_transform_and_orbit_even_on_a_quiet_tick() {
    let mut d = with_emission();
    let l = &mut d["emitters"][0];
    l["transform"]["translation"] =
        json!({"keyframes":[{"tick":0,"value":[0,0,0]},{"tick":4,"value":[10,0,0]}]});
    let s = &mut l["emission"];
    s["timing"] = json!("once");
    s["mode"] = json!("trail");
    s["trail_ticks"] = json!(3);
    s["gravity"] = json!(0.1);
    s["drag"] = json!(0.5);
    s["spin_deg"] = json!(45);
    d["motion"] = json!({"kind":"orbit","radius":2,"height":1,"phase_deg":0,"turns":1});
    let e = effect(&d);
    let guides = e.emission_guides("ring", 0);
    close(guides[0].1[0], [3., 1., 0.]);
    close(guides[0].1[2], [2., 1.175, -1.]);
    for (i, (native, g)) in guides.iter().enumerate() {
        assert!(!native);
        for (t, &p) in g.iter().enumerate() {
            close(e.frame(t as u32).unwrap()[i].position, p);
        }
    }
    assert!(e.frame(3).unwrap().is_empty());
    assert_eq!(
        compile(d.to_string().as_bytes(), "test").unwrap().stats["particle_commands"],
        12
    );
}

#[test]
fn seeded_spread_uses_independent_regions_and_stable_directions() {
    let mut d = with_emission();
    for (dir, expected) in [
        ("outward", [0.25, 0., 0.]),
        ("inward", [-0.25, 0., 0.]),
        ("tangent", [0., 0., -0.25]),
    ] {
        d["emitters"][0]["emission"]["direction"] = json!(dir);
        close(effect(&d).frame(0).unwrap()[0].dust.delta, expected);
    }
    for shape in ["box", "ellipsoid", "cone"] {
        let s = &mut d["emitters"][0]["emission"];
        s["direction"] = json!("axis");
        s["region"] = json!(shape);
        s["extent"] = json!([1, 1, 1]);
        s["cone_deg"] = json!({"const":40});
        s["rate"] = json!({"const":80});
        s["reroll"] = json!(false);
        let e = effect(&d);
        let a = e.frame(0).unwrap();
        assert_eq!(a, e.frame(2).unwrap());
        assert_eq!(e.emission_guides("ring", 0).len(), 18);
        for shot in &a {
            let mut p = shot.position;
            let ring = [[1., 0., 0.], [0., 0., 1.], [-1., 0., 0.], [0., 0., -1.]];
            for (c, v) in p.iter_mut().zip(ring[shot.index as usize]) {
                *c -= v;
            }
            assert!(p.iter().all(|v| v.abs() <= 1.));
            if shape == "ellipsoid" {
                assert!(p.iter().map(|v| v * v).sum::<f64>() <= 1.);
            }
            if shape == "cone" {
                assert!(p[1] >= 0. && p[0].hypot(p[2]) <= p[1]);
            }
            assert!(shot.dust.delta[1] >= 0.25 * 40f64.to_radians().cos());
        }
        d["emitters"][0]["emission"]["reroll"] = json!(true);
        let e = effect(&d);
        assert_ne!(e.frame(2).unwrap(), a);
        assert_eq!(effect(&d).frame(2).unwrap(), e.frame(2).unwrap());
    }
}

#[test]
fn disabled_settings_preserve_legacy_output_and_invalid_streams_fail() {
    let mut d = with_emission();
    d["emitters"][0]["emission"]["enabled"] = json!(false);
    let muted = effect(&d);
    d["emitters"][0].as_object_mut().unwrap().remove("emission");
    let legacy = effect(&d);
    for t in 0..40 {
        assert_eq!(muted.frame(t).unwrap(), legacy.frame(t).unwrap());
    }
    for (key, value) in [
        ("axis", json!([0, 0, 0])),
        ("trail_ticks", json!(81)),
        ("rate", json!({"const":16385})),
        ("speed", json!({"const":-1})),
        ("width", json!(19)),
        ("interval", json!(0)),
        ("cone_deg", json!({"const":181})),
        ("seed", json!(-1)),
        ("drag", json!(1.01)),
        ("mistyped", json!(true)),
    ] {
        let mut d = with_emission();
        d["emitters"][0]["emission"][key] = value;
        assert!(Effect::parse(d.to_string().as_bytes()).is_err(), "{key}");
    }
    let mut d = with_emission();
    d["emitters"][0]["emission"]["mode"] = json!("hybrid");
    d["emitters"][0]["emission"]["rate"] = json!({"const":16384});
    assert!(effect(&d).frame(0).is_err());
    assert!(compile(d.to_string().as_bytes(), "test").is_err());
}

#[test]
fn shared_budget_guards_files_and_rebuilds_all_distance_variants() -> anyhow::Result<()> {
    use mcfx::quality::{Mode, Policy};
    let temp = Temp::new("deployment");
    let mut p = shared_project(&temp);
    let config = Policy {
        mode: Mode::Enforce,
        commands: 21,
        ..Policy::default()
    };
    let old = p
        .save_with_policy("example_ring", SAMPLE, None, &config, None)?
        .unwrap();
    assert_eq!(p.effects, ["example_ring"]);
    assert_eq!(p.read_policy("example_ring")?.unwrap(), old);
    let stats = p.build(false)?;
    assert_eq!(stats["example_ring"]["stats"]["peak_sites"], 21);
    p.build(true)?;
    let dir = temp
        .0
        .join("src/test/data/long_namespace/function/mcfx/example_ring");
    assert!(
        fs::read_to_string(dir.join("distance/0.mcfunction"))?
            .contains("long_namespace:mcfx/example_ring/frames/")
    );
    let path = temp.0.join("content/mcfx/example_ring.budget.json");
    let revised = serde_json::to_vec(&Policy::default())?;
    fs::write(&path, &revised)?;
    assert!(p.build(true).is_err());
    assert!(
        p.save_with_policy("example_ring", SAMPLE, Some(SAMPLE), &config, Some(&old))
            .is_err()
    );
    assert_eq!(fs::read(&path)?, revised);
    assert_eq!(p.read("example_ring")?, SAMPLE);
    p.build(false)?;
    assert!(!dir.join("distance/0.mcfunction").exists());
    p.build(true)?;
    Ok(())
}
