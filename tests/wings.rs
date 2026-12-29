#[path = "support/petal_archive.rs"]
mod petal_archive;
#[path = "support/steady.rs"]
mod steady;
use anyhow::{Result, ensure};
use mcfx::{
    effect::{
        Effect,
        morph::{Easing, Form, Key, Layout, Settings, patch},
        rig::{Edge, Instance, Seam},
    },
    observer::Profile,
    pack,
};
use serde_json::{Value, json};
use std::{
    array::from_fn,
    fs,
    io::Read,
    path::{Path, PathBuf},
};
const WING: &[u8] = include_bytes!("../examples/wing.mcfx.json");
const AIR: &[u8] = include_bytes!("../examples/airwing.mcfx.json");
const FLOWER: &[u8] = include_bytes!("../examples/flora.mcfx.json");
const PETAL: &[u8] = include_bytes!("../examples/petal.mcfx.json");
fn close(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-9, "{a:?} differs from {b:?}");
    }
}
fn sample() -> Settings {
    let reference = Form::Plane.net();
    Settings {
        count: 71,
        reference,
        layout: Layout::Mixed,
        seed: 7,
        keys: vec![Key::new(0, reference), Key::new(16, Form::Wave.net())],
        weights: None,
        paint: vec![],
        tip: None,
    }
}
fn scene(s: &Settings) -> Value {
    json!({"format":"mc-particle-effect","schema_version":1,"id":"sample","minecraft_version":"1.21.8",
        "timeline":{"duration_ticks":40,"loop":false},
        "emitters":[{"id":"left","source":{"type":"generator","kind":"surface","settings":s},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":40,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1.,0.1,0.3]},"scale":{"const":0.5}}}}]})
}
fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
#[test]
fn split_preserves_animated_shape_and_parametric_tangents() -> Result<()> {
    let mut s = sample();
    s.weights = Some(from_fn(|i| i as f64 / 15.));
    for vertical in [false, true] {
        let a = s.halves(vertical)?;
        assert_eq!(a[0].weights.unwrap()[0], 0.);
        assert_eq!(a[1].weights.unwrap()[15], 1.);
        for (i, half) in a.iter().enumerate() {
            let mask = half.weights.unwrap().map(|w| [w; 3]);
            let orig = s.weights.unwrap().map(|w| [w; 3]);
            let axis = if vertical { 0 } else { 1 };
            let mut uv = [0.35, 0.4];
            let v = patch(&mask, uv);
            uv[axis] = (uv[axis] + i as f64) * 0.5;
            close(v, patch(&orig, uv));
        }
        assert_eq!(a[0].count + a[1].count, s.count);
        for t in 0..17 {
            for i in 0..=20 {
                let u = i as f64 / 20.;
                let v = 0.38;
                let uv = |x| if vertical { [x, v] } else { [v, x] };
                let half = usize::from(u > 0.5);
                close(
                    patch(&s.controls(t), uv(u)),
                    patch(&a[half].controls(t), uv(2. * u - half as f64)),
                );
            }
        }
    }
    s.keys[1].offsets = vec![[0.; 3]; s.count];
    assert!(s.halves(true).is_err());
    Ok(())
}
#[test]
fn seam_drives_another_time_curve_including_between_keys() -> Result<()> {
    let s = sample();
    let mut scene = scene(&s);
    let mut right = scene["emitters"][0].clone();
    right["id"] = json!("right");
    right["source"]["settings"]["keys"][1]["tick"] = json!(28);
    right["seam"] = json!(Seam {
        master: "left".into(),
        from: Edge::Right,
        to: Edge::Base,
        smooth: true,
        flip: true
    });
    scene["emitters"].as_array_mut().unwrap().push(right);
    let e = parse(&scene)?;
    for t in 0..40 {
        let a = e.surface("left").unwrap().controls(t);
        let b = e.surface("right").unwrap().controls(t);
        for i in 0..4 {
            let j = 15 - 4 * i;
            close(a[j], b[i]);
            close(
                from_fn(|k| a[j][k] - a[j - 1][k]),
                from_fn(|k| b[i + 4][k] - b[i][k]),
            );
        }
        // The constraint must also reach the positions sent to the compiler.
        let q = e.surface("right").unwrap();
        close(e.frame(t)?[s.count].position, patch(&b, q.uv(0)));
    }
    scene["emitters"][0]["seam"] = json!({"master":"right","from":"left","to":"base"});
    assert!(parse(&scene).is_err());
    Ok(())
}
#[test]
fn fixed_edge_stays_fixed_when_density_layout_and_wind_change() -> Result<()> {
    for (n, layout) in [(72, Layout::Mixed), (250, Layout::Border)] {
        let mut s = sample();
        s.layout = layout;
        s.count = n;
        s.weights = Some(from_fn(|i| if i < 4 { 0. } else { 0.6 }));
        s.keys[1].wind = [1., 2., 3.];
        s.keys[1].spread = [3.; 3];
        let q = s.lower(32)?;
        let mut fixed = 0;
        for i in 0..n {
            if q.uv(i)[1] == 0. {
                fixed += 1;
                close(q.point(0, i), q.point(16, i));
            }
        }
        assert!(fixed > 0);
        assert!((0..n).any(|i| q.point(0, i) != q.point(9, i)));
    }
    Ok(())
}
#[test]
fn mirrored_retimed_tinted_copy_detaches_without_changing_pose() -> Result<()> {
    let mut s = sample();
    s.keys[0].easing = Easing::EaseIn;
    for ease in [Easing::EaseIn, Easing::Step, Easing::Smooth] {
        s.keys[0].easing = ease;
        let mut scene = scene(&s);
        let c = Instance {
            id: "right".into(),
            mirror: true,
            reverse: true,
            rate: 0.5,
            delay: 3,
            translation: [4., 0., 0.],
            tint: [0.5, 1., 1.],
            ..Default::default()
        };
        scene["emitters"][0]["copies"] = json!([c]);
        let e = parse(&scene)?;
        let detached = c.detach(&scene["emitters"][0], 40)?;
        assert_eq!(detached["output"]["config"]["color"]["const"][0], 0.5);
        scene["emitters"][0]
            .as_object_mut()
            .unwrap()
            .remove("copies");
        scene["emitters"].as_array_mut().unwrap().push(detached);
        let f = parse(&scene)?;
        for t in 0..=16 {
            let at = 3 + (16 - t) * 2;
            let b = e.surface("right").unwrap();
            for (p, q) in s.controls(t).into_iter().zip(b.controls(at)) {
                close([4. - p[0], p[1], p[2]], q);
            }
            for (p, q) in e.frame(at)?.into_iter().zip(f.frame(at)?) {
                close(p.position, q.position);
            }
        }
    }
    Ok(())
}
#[test]
fn invalid_link_or_mask_cannot_reach_export() -> Result<()> {
    let scene = scene(&sample());
    for copy in [
        json!({"id":"left"}),
        json!({"id":"copy","rate":0}),
        json!({"id":"copy","delay":24}),
        json!({"id":"copy","rate":90}),
        json!({"id":"copy","tint":[0,2,1]}),
        json!({"id":"copy","unexpected":5}),
    ] {
        let mut bad = scene.clone();
        bad["emitters"][0]["copies"] = json!([copy]);
        assert!(parse(&bad).is_err());
    }
    let mut bad = scene.clone();
    bad["emitters"][0]["copies"] = json!(vec![json!({"id":"x"}); 128]);
    assert!(parse(&bad).is_err());
    let mut bad = scene;
    bad["emitters"][0]["source"]["settings"]["weights"] = json!(vec![1.1; 16]);
    assert!(parse(&bad).is_err());
    Ok(())
}
#[test]
fn gallery_keeps_only_masters_and_accounts_for_every_copy() -> Result<()> {
    for (src, masters, total, peak) in [(WING, 6, 11, 449), (AIR, 6, 11, 243), (FLOWER, 3, 13, 415)]
    {
        let doc: Value = serde_json::from_slice(src)?;
        let layers = doc["emitters"].as_array().unwrap();
        assert_eq!(layers.len(), masters);
        assert_eq!(
            layers
                .iter()
                .map(|l| 1 + l["copies"].as_array().map_or(0, Vec::len))
                .sum::<usize>(),
            total
        );
        let e = Effect::parse(src)?;
        assert_eq!(e.counts.peak, peak);
        let mut all = vec![0; 184];
        for l in layers {
            for (t, tick) in e
                .family_profile(l["id"].as_str().unwrap())
                .unwrap()
                .iter()
                .enumerate()
            {
                all[t] += tick.commands;
            }
        }
        assert_eq!(
            all,
            e.load_profile()
                .unwrap()
                .iter()
                .take(184)
                .map(|l| l.commands)
                .collect::<Vec<_>>()
        );
        assert!(e.frame(183)?.is_empty());
        if masters == 3 {
            for i in 1..7 {
                assert_eq!(
                    e.surface(&format!("link_{i}")).unwrap().settings.keys[3].tick,
                    70 + 4 * i
                );
            }
        }
    }
    Ok(())
}

fn check_fences(
    data: &Value,
    expected: &[mcfx::effect::LoadTick],
    length: usize,
    id: &str,
    view: &str,
    phase: &str,
) -> Result<()> {
    let fences = data["fences"].as_array().unwrap();
    ensure!(fences.len() == length);
    for (t, f) in fences.iter().enumerate() {
        let (commands, requested) = expected
            .get(t)
            .map_or((0, 0), |x| (x.commands, x.requested));
        assert_eq!(f["tick"], t);
        assert_eq!(f["packets"], commands, "{id} {view} {phase} {t}");
        assert_eq!(f["requested"], requested);
    }
    Ok(())
}

// Pin every first-run anomaly before checking the alternating replay.
fn check_plume_recheck(
    folder: &Path,
    report: &mcfx::observer::Report,
    packs: &[(&str, &[u8])],
) -> Result<()> {
    let (view, warning, expected) = if packs[0].0 == "spark60" {
        (
            "side",
            "side spark60 第 1 轮有 3 次刻标记间隔超过 100 ms",
            vec![
                ("spark60", "side", 149, "服务端写包"),
                ("spark60", "side", 152, "服务端推进"),
                ("spark60", "side", 153, "服务端写包"),
            ],
        )
    } else if packs[0].0 == "mz_a" {
        (
            "detail",
            "detail mz_a 第 1 轮客户端 1 帧超过 50 ms，最长 69.515 ms",
            vec![],
        )
    } else if packs[0].0 == "yuyu" {
        (
            "side",
            "side yuyu 第 1 轮有 1 次刻标记间隔超过 100 ms",
            vec![("yuyu", "side", 16, "写包至网络回调")],
        )
    } else if packs[0].0 == "luoyu" {
        (
            "detail",
            "detail luoyu 第 1 轮有 1 次刻标记间隔超过 100 ms",
            vec![("luoyu", "detail", 237, "发射与调度")],
        )
    } else {
        (
            "front",
            "front liuyu 第 1 轮有 2 次刻标记间隔超过 100 ms",
            vec![
                ("liuyu", "front", 7, "发射与调度"),
                ("liuyu", "front", 15, "发射与调度"),
            ],
        )
    };
    assert_eq!(report.warnings, [warning]);
    let mut hits = Vec::new();
    for r in &report.rows {
        assert_eq!(r.clocks.len(), 1);
        let c = &r.clocks[0];
        assert!(c.server && c.network);
        let long_frame = r.id == "mz_a" && r.view == "detail";
        let frames = c.client_frames.as_ref().unwrap();
        assert_eq!(frames.over[0], usize::from(long_frame));
        if long_frame {
            assert_eq!(frames.worst, 69.515);
        }
        for hit in &c.stalls {
            hits.push((r.id.as_str(), r.view.as_str(), hit.tick, hit.stage.as_str()));
        }
    }
    assert_eq!(hits, expected);
    check_alternating_replay(folder, report, packs, &[view])
}

fn check_alternating_replay(
    folder: &Path,
    report: &mcfx::observer::Report,
    packs: &[(&str, &[u8])],
    views: &[&str],
) -> Result<()> {
    let issues = replay_outliers(folder, report, packs, views, "recheck.zip")?;
    // Preserve each anomalous pass and require a separate capture for its camera.
    let follow: &[&str] = match packs[0].0 {
        "bank66" => {
            assert_eq!(issues, [json!(["ring66", "top", 1, 249, "frame", 69717])]);
            &["top"]
        }
        "edge62" => {
            assert_eq!(
                issues,
                [json!(["edge62", "top", 2, 102, "gap", 177547, 181750])]
            );
            &["top"]
        }
        "pour_a" => {
            assert_eq!(issues, [json!(["pour_b", "front", 1, 296, "frame", 74040])]);
            &["front"]
        }
        "ring63" => {
            assert_eq!(
                issues,
                [json!(["silk63", "front", 2, 136, "gap", 104256, 64856])]
            );
            &["front"]
        }
        _ => {
            assert!(issues.is_empty(), "{issues:?}");
            &[]
        }
    };
    if !follow.is_empty() {
        let extra = replay_outliers(folder, report, packs, follow, "quiet.zip")?;
        assert!(extra.is_empty(), "{extra:?}");
    }
    Ok(())
}

fn replay_outliers(
    folder: &Path,
    report: &mcfx::observer::Report,
    packs: &[(&str, &[u8])],
    views: &[&str],
    archive: &str,
) -> Result<Vec<Value>> {
    let mut issues = vec![];
    let mut first = zip::ZipArchive::new(fs::File::open(folder.join("profile.zip"))?)?;
    let mut replay = zip::ZipArchive::new(fs::File::open(folder.join(archive))?)?;
    let original: Value = serde_json::from_reader(first.by_name("plan.json")?)?;
    let plan: Value = serde_json::from_reader(replay.by_name("plan.json")?)?;
    for field in ["packs", "length", "version", "lighting", "aim"] {
        assert_eq!(plan[field], original[field]);
    }
    assert_eq!(plan["runs"], 2);
    assert_eq!(plan["views"], json!(views));
    for (key, &(id, bytes)) in ["A", "B", "C"].into_iter().zip(packs) {
        let e = Effect::parse(bytes)?;
        for &view in views {
            let path = format!("{key}/{view}/exact/raw.json");
            let old: Value = serde_json::from_reader(first.by_name(&path)?)?;
            let current: Value = serde_json::from_reader(replay.by_name(&path)?)?;
            assert_eq!(old, current);
            for trial in 1..=2 {
                let phase = format!("live-{trial}");
                let data: Value = serde_json::from_reader(
                    replay.by_name(&format!("{key}/{view}/{phase}/raw.json"))?,
                )?;
                match packs[0].0 {
                    "slian" | "pour_a" | "ring63" => check_lotus_probe(&data),
                    "hua64" | "lot_a" | "ripple6" | "bin65" | "hua_a" | "late65" | "deng66"
                    | "bank66" | "bin_a" | "flow67" | "deng_a" | "line67" | "koi68" | "flow_a"
                    | "ember68" | "dian69" | "koi_a" | "red69" => steady::main_thread(&data),
                    _ => {}
                }
                check_fences(
                    &data,
                    e.load_profile().unwrap(),
                    report.plan.length,
                    id,
                    view,
                    &phase,
                )?;
                for pair in data["fences"].as_array().unwrap().windows(2) {
                    let dt = pair[1]["elapsedMs"].as_f64().unwrap()
                        - pair[0]["elapsedMs"].as_f64().unwrap();
                    assert!(dt.is_finite() && dt >= 0.);
                    if dt > 100. {
                        let write = pair[1]["writeMs"].as_f64().unwrap()
                            - pair[0]["writeMs"].as_f64().unwrap();
                        issues.push(json!([
                            id,
                            view,
                            trial,
                            pair[1]["tick"],
                            "gap",
                            (dt * 1000.).round() as u64,
                            (write * 1000.).round() as u64
                        ]));
                    }
                }
                let frames = data["frames"].as_array().unwrap();
                assert!(!frames.is_empty());
                for frame in frames {
                    let ms = frame["intervalMs"].as_f64().unwrap();
                    assert!(ms.is_finite() && ms >= 0.);
                    if ms > 50. {
                        issues.push(json!([
                            id,
                            view,
                            trial,
                            frame["tick"],
                            "frame",
                            (ms * 1000.).round() as u64
                        ]));
                    }
                }
                let samples = data["samples"].as_array().unwrap();
                assert!(samples.iter().all(|p| p["evicted"] == 0));
                assert_eq!(samples.last().unwrap()["alive"], 0);
            }
        }
    }
    Ok(issues)
}

// The 0.67 ledger pins every run, including the quiet ones. Reconcile the
// incident identities against the raw captures, irrespective of archive order.
fn check_stream_timing<'a>(
    folder: &Path,
    report: &'a mcfx::observer::Report,
    packs: &[(&str, &[u8])],
    mut pending: std::collections::BTreeSet<&'a str>,
) -> Result<()> {
    let compare = |stage: &str, views: &[&str], runs: usize, observed: Vec<Value>| -> Result<()> {
        let path = if stage == "profile" {
            folder.parent().unwrap().join("diagnosis.json")
        } else {
            folder.join(stage).join("diagnosis.json")
        };
        let rows: Vec<Value> = serde_json::from_slice(&fs::read(path)?)?;
        let mut expected = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for row in &rows {
            let id = row["id"].as_str().unwrap();
            // The same three sources rotate through all three playback slots.
            if let Some(group) = row["group"].as_str()
                && folder.file_name().and_then(|v| v.to_str()) != Some(group)
            {
                continue;
            }
            if stage == "profile" && !packs.iter().any(|p| p.0 == id) {
                continue;
            }
            let view = row["view"].as_str().unwrap();
            let trial = row["trial"].as_u64().unwrap() as usize;
            assert_eq!(row["test"], stage);
            assert!(
                packs.iter().any(|p| p.0 == id)
                    && views.contains(&view)
                    && (1..=runs).contains(&trial)
            );
            assert!(
                seen.insert((id, view, trial)),
                "duplicate {stage} trace for {id} {view} {trial}"
            );
            for (kind, incidents) in [
                ("gap", &row["stalls"]),
                ("frame", &row["clientFrames"]["incidents"]),
            ] {
                for incident in incidents.as_array().unwrap() {
                    expected.push(json!([id, view, trial, incident["tick"], kind]).to_string());
                }
            }
        }
        assert_eq!(seen.len(), packs.len() * views.len() * runs);
        let mut actual = observed
            .iter()
            .map(|v| json!(&v.as_array().unwrap()[..5]).to_string())
            .collect::<Vec<_>>();
        expected.sort_unstable();
        actual.sort_unstable();
        assert_eq!(actual, expected, "raw incidents differ from {stage} ledger");
        Ok(())
    };
    let mut first = Vec::new();
    for r in &report.rows {
        let clock = &r.clocks[0];
        for gap in &clock.stalls {
            first.push(json!([r.id, r.view, 1, gap.tick, "gap"]));
        }
        for frame in &clock.client_frames.as_ref().unwrap().incidents {
            first.push(json!([r.id, r.view, 1, frame.tick, "frame"]));
        }
    }
    let views = report
        .plan
        .views
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    compare("profile", &views, 1, first)?;
    for stage in ["recheck", "quiet", "client"] {
        let archive = format!("{stage}.zip");
        let path = folder.join(&archive);
        assert_eq!(
            path.is_file(),
            folder.join(stage).join("diagnosis.json").is_file()
        );
        if !path.is_file() {
            continue;
        }
        let mut replay = zip::ZipArchive::new(fs::File::open(&path)?)?;
        let plan: Value = serde_json::from_reader(replay.by_name("plan.json")?)?;
        assert_eq!(plan["shots"], json!(report.plan.shots));
        let angles = plan["views"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>();
        assert!(!angles.is_empty());
        for (i, view) in angles.iter().enumerate() {
            assert!(views.contains(view) && !angles[..i].contains(view));
            pending.remove(*view);
        }
        let observed = replay_outliers(folder, report, packs, &angles, &archive)?;
        compare(stage, &angles, 2, observed)?;
    }
    assert!(
        pending.is_empty(),
        "missing alternating replay for {pending:?}"
    );
    Ok(())
}

// Preserve the measured outliers. Every affected camera must also have a
// trace for all variants in both playback orders using the same ZIP hashes.
fn check_environment_timing(
    folder: &Path,
    report: &mcfx::observer::Report,
    packs: &[(&str, &[u8])],
) -> Result<()> {
    let mut gaps = vec![];
    let mut frames = vec![];
    let mut views = std::collections::BTreeSet::new();
    for row in &report.rows {
        assert_eq!(row.clocks.len(), 1);
        let c = &row.clocks[0];
        assert!(c.server && c.network);
        let f = c.client_frames.as_ref().unwrap();
        let id = row.id.as_str();
        let view = row.view.as_str();
        for gap in &c.stalls {
            gaps.push((id, view, gap.tick, gap.stage.as_str()));
            views.insert(view);
        }
        assert_eq!(f.over[0], f.incidents.len());
        for long in &f.incidents {
            frames.push((id, view, long.tick, long.ms, long.stage.as_str()));
            views.insert(view);
        }
    }
    assert!(
        report
            .warnings
            .iter()
            .all(|w| w.contains("刻标记间隔超过") || w.contains("帧超过 50 ms"))
    );
    match packs[0].0 {
        // Require paired replay for every actual incident. The ledger below
        // verifies the complete initial evidence, including quiet cameras.
        "flow67" | "deng_a" | "line67" | "koi68" | "flow_a" | "ember68" | "dian69" | "koi_a"
        | "red69" | "xing71" | "lan_a" | "join71" | "dian_c" | "yan72" | "dash72" | "swift_a"
        | "swift_b" | "swift_c" | "hui73" | "thin73" | "edge_a" | "edge_b" | "edge_c" | "yue74"
        | "line74" | "fish_a" | "fish_b" | "fish_c" | "kite75" | "line75" | "fin_a" | "fin_b"
        | "fin_c" | "willow" | "slow76" | "liu_a" | "liu_b" | "liu_c" => {
            return check_stream_timing(folder, report, packs, views);
        }
        "deng66" | "bin_a" => {
            assert!(gaps.is_empty() && frames.is_empty() && report.warnings.is_empty());
        }
        "bank66" => {
            assert!(gaps.is_empty());
            assert_eq!(
                frames,
                [("depth66", "top", 60, 55.312, "G1PauseRemark 重合 46.5 ms")]
            );
            assert_eq!(report.warnings.len(), 1);
        }
        "hua_a" => {
            assert_eq!(gaps, [("hua_c", "top", 29, "发射与调度")]);
            assert!(frames.is_empty());
            let row = report
                .rows
                .iter()
                .find(|r| r.id == "hua_c" && r.view == "top")
                .unwrap();
            let gap = &row.clocks[0].stalls[0];
            assert_eq!(gap.server_pause_ms, Some(56.099));
            assert_eq!(gap.intervals["elapsedMs"], 110.389);
            assert_eq!(report.warnings.len(), 1);
        }
        "late65" => {
            assert!(gaps.is_empty());
            assert_eq!(
                frames,
                [("pair65", "front", 123, 56.026, "G1PauseRemark 重合 39.9 ms")]
            );
            assert_eq!(report.warnings.len(), 1);
        }
        "hua64" => {
            assert_eq!(
                gaps,
                [
                    ("hua64", "detail", 37, "写包至网络回调"),
                    ("hua64", "detail", 220, "服务端写包"),
                    ("hua64", "top", 119, "客户端排队")
                ]
            );
            assert_eq!(
                frames,
                [
                    ("hua64", "detail", 36, 76.019, "G1PauseRemark 重合 68.0 ms"),
                    ("hua64", "top", 25, 62.806, "其他或混合"),
                    ("hua64", "top", 120, 94.185, "渲染区间"),
                    ("hua64", "top", 186, 51.207, "其他或混合")
                ]
            );
            let hold = report
                .rows
                .iter()
                .flat_map(|r| &r.clocks[0].stalls)
                .find(|s| s.tick == 220)
                .unwrap();
            assert_eq!(hold.server_pause_ms, Some(141.579));
            assert!(hold.main.as_ref().unwrap().particle_ms < 0.1);
        }
        "slian" => {
            assert_eq!(gaps, [("yiban", "side", 61, "发射与调度")]);
            assert!(frames.is_empty());
            let gap = report
                .rows
                .iter()
                .flat_map(|r| &r.clocks[0].stalls)
                .next()
                .unwrap();
            assert_eq!(gap.server_pause_ms, Some(483.202));
            assert_eq!(gap.completion_gap_ms, Some(533.385));
        }
        "ring63" => {
            assert_eq!(gaps, [("mark63", "front", 57, "发射与调度")]);
            assert!(frames.is_empty());
        }
        "pour_a" => {
            assert_eq!(
                gaps,
                [
                    ("pour_a", "front", 227, "服务端写包"),
                    ("pour_b", "side", 47, "服务端写包")
                ]
            );
            assert!(frames.is_empty());
            let timings = report
                .rows
                .iter()
                .flat_map(|r| &r.clocks[0].stalls)
                .map(|g| (g.completion_gap_ms.unwrap(), g.server_pause_ms.unwrap()))
                .collect::<Vec<_>>();
            assert_eq!(timings, [(104.658, 54.294), (151.155, 97.115)]);
        }
        "slip_a" => {
            assert_eq!(
                gaps,
                [
                    ("slip_b", "side", 118, "写包至网络回调"),
                    ("slip_b", "side", 121, "写包至网络回调"),
                    ("slip_c", "side", 133, "写包至网络回调"),
                    ("slip_b", "detail", 89, "写包至网络回调"),
                    ("slip_a", "top", 13, "服务端推进"),
                    ("slip_b", "top", 4, "写包至网络回调"),
                    ("slip_b", "top", 202, "服务端写包"),
                    ("slip_b", "top", 205, "服务端写包"),
                    ("slip_b", "top", 217, "发射与调度"),
                    ("slip_b", "top", 220, "服务端推进"),
                ]
            );
            assert_eq!(
                frames,
                [
                    ("slip_b", "top", 201, 119.769, "渲染区间"),
                    ("slip_b", "top", 216, 109.446, "渲染区间"),
                ]
            );
        }
        "edge62" => {
            assert_eq!(
                gaps,
                [
                    ("edge62", "side", 28, "发射与调度"),
                    ("flow62", "side", 80, "写包至网络回调"),
                    ("flow62", "side", 202, "服务端推进"),
                    ("spin62", "detail", 12, "服务端推进"),
                    ("spin62", "detail", 186, "写包至网络回调"),
                    ("spin62", "detail", 217, "服务端推进"),
                    ("flow62", "detail", 251, "发射与调度"),
                    ("spin62", "top", 98, "发射与调度"),
                ]
            );
            assert_eq!(frames, [("flow62", "detail", 250, 109.041, "渲染区间"),]);
        }
        "wall61" => {
            assert_eq!(
                gaps,
                [
                    ("slip61", "front", 163, "服务端写包"),
                    ("leaf61", "side", 64, "发射与调度"),
                    ("wall61", "top", 169, "发射与调度"),
                    ("wall61", "top", 191, "服务端推进"),
                ]
            );
            assert!(frames.is_empty());
        }
        "pond_a" => {
            assert_eq!(
                gaps,
                [
                    ("pond_c", "side", 27, "服务端写包"),
                    ("pond_a", "detail", 240, "客户端排队"),
                    ("pond_b", "detail", 236, "写包至网络回调"),
                    ("pond_b", "top", 70, "写包至网络回调"),
                    ("pond_b", "top", 98, "服务端推进"),
                ]
            );
            assert_eq!(
                frames,
                [
                    ("pond_a", "detail", 240, 112.913, "渲染区间"),
                    ("pond_c", "top", 47, 62.016, "粒子更新区间"),
                ]
            );
        }
        _ => assert!(
            gaps.is_empty() && frames.is_empty() && report.warnings.is_empty(),
            "{gaps:?} {frames:?}"
        ),
    }
    if !views.is_empty() {
        check_alternating_replay(
            folder,
            report,
            packs,
            &views.into_iter().collect::<Vec<_>>(),
        )?;
    }
    Ok(())
}

fn check_lotus_probe(data: &Value) {
    let probe = &data["serverProbe"];
    assert_eq!(probe["version"], 2);
    assert_eq!(probe["dropped"], 0);
    for key in ["heartbeats", "loops", "anchors"] {
        assert!(probe[key].as_array().is_some_and(|v| !v.is_empty()));
    }
    let mut last = f64::NEG_INFINITY;
    for row in data["fences"].as_array().unwrap() {
        let done = row["completeMs"].as_f64().unwrap();
        assert_eq!(row["packets"], row["commands"]);
        assert!(done >= row["writeMs"].as_f64().unwrap() && done >= last);
        last = done;
    }
    let samples = data["samples"].as_array().unwrap();
    assert_eq!(samples.last().unwrap()["alive"], 0);
    assert!(samples.iter().all(|s| s["evicted"] == 0));
}

fn check_archive<const M: usize>(folder: &Path, packs: [(&str, &[u8]); M]) -> Result<()> {
    let path = folder.join("profile.zip");
    let report = Profile::open(&path)?.report;
    if folder
        .parent()
        .is_some_and(|d| d.ends_with("choreo") || d.ends_with("pose"))
    {
        // Long frames and gaps retain their original telemetry. Neither can
        // excuse a mismatch in tick ordering, queue eviction or received counts.
        assert!(
            report
                .warnings
                .iter()
                .all(|w| w.contains("刻标记间隔超过") || w.contains("帧超过 50 ms"))
        );
        for row in &report.rows {
            for clock in &row.clocks {
                assert!(clock.server && clock.network && clock.client_frames.is_some());
            }
        }
    } else if matches!(
        packs[0].0,
        "pond_a"
            | "wall61"
            | "yanyu"
            | "tingzhu"
            | "slip_a"
            | "edge62"
            | "slian"
            | "pour_a"
            | "ring63"
            | "hua64"
            | "lot_a"
            | "ripple6"
            | "bin65"
            | "hua_a"
            | "late65"
            | "deng66"
            | "bank66"
            | "bin_a"
            | "flow67"
            | "deng_a"
            | "line67"
            | "koi68"
            | "flow_a"
            | "ember68"
            | "dian69"
            | "koi_a"
            | "red69"
            | "xing71"
            | "lan_a"
            | "join71"
            | "dian_c"
            | "yan72"
            | "dash72"
            | "swift_a"
            | "swift_b"
            | "swift_c"
            | "hui73"
            | "thin73"
            | "edge_a"
            | "edge_b"
            | "edge_c"
            | "yue74"
            | "line74"
            | "fish_a"
            | "fish_b"
            | "fish_c"
            | "kite75"
            | "line75"
            | "fin_a"
            | "fin_b"
            | "fin_c"
            | "willow"
            | "slow76"
            | "liu_a"
            | "liu_b"
            | "liu_c"
    ) {
        check_environment_timing(folder, &report, &packs)?;
    } else if packs
        .iter()
        .any(|(id, _)| matches!(*id, "liuyu" | "luoyu" | "yuyu" | "mz_a" | "spark60"))
    {
        check_plume_recheck(folder, &report, &packs)?;
    } else if packs.iter().any(|(id, _)| *id == "carp") {
        // Preserve the first outlier and require the original paired clock evidence.
        assert_eq!(
            report.warnings,
            ["top carp 第 1 轮有 1 次刻标记间隔超过 100 ms"]
        );
        let row = report
            .rows
            .iter()
            .find(|r| r.view == "top" && r.id == "carp")
            .unwrap();
        let hit = &row.clocks[0].stalls[0];
        assert_eq!((hit.tick, hit.stage.as_str()), (60, "服务端推进"));
    } else {
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    }
    assert_eq!(report.plan.packs.len(), M);
    assert!(report.plan.runs >= 1);
    assert!(report.plan.views.len() >= 2);
    let mut z = zip::ZipArchive::new(fs::File::open(path)?)?;
    for (key, (id, bytes)) in ["A", "B", "C"].into_iter().zip(packs) {
        let e = Effect::parse(bytes)?;
        let expected = e.load_profile().unwrap();
        let zip = PathBuf::from(format!("dist/{id}-1.21.8.zip"));
        let record = report.plan.packs.iter().find(|p| p.id == id).unwrap();
        let legacy = folder.join("legacy").join(zip.file_name().unwrap());
        if legacy.is_file() {
            petal_archive::original(&legacy, &zip, &record.sha256)?;
        } else {
            assert_eq!(record.sha256, pack::hash(&fs::read(&zip)?));
        }
        pack::compile(bytes, &format!("fx{id}"))?.write_zip(&zip, true)?;
        for view in &report.plan.views {
            let row = report
                .rows
                .iter()
                .find(|r| r.key == key && &r.view == view)
                .unwrap();
            assert_eq!((row.exact.evictions, row.exact.remaining), (0, 0));
            for n in 0..=report.plan.runs {
                let phase = if n == 0 {
                    "exact".into()
                } else {
                    format!("live-{n}")
                };
                let mut buf = String::new();
                z.by_name(&format!("{key}/{view}/{phase}/raw.json"))?
                    .read_to_string(&mut buf)?;
                let data: Value = serde_json::from_str(&buf)?;
                check_fences(&data, expected, report.plan.length, id, view, &phase)?;
                match packs[0].0 {
                    "slian" | "pour_a" | "ring63" => check_lotus_probe(&data),
                    "hua64" | "lot_a" | "ripple6" | "bin65" | "hua_a" | "late65" | "deng66"
                    | "bank66" | "bin_a" | "flow67" | "deng_a" | "line67" | "koi68" | "flow_a"
                    | "ember68" | "dian69" | "koi_a" | "red69" => steady::main_thread(&data),
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
#[test]
fn observer_matches_four_sources_each_angle_each_tick() -> Result<()> {
    let Some(d) = std::env::var_os("MCFX_WINGS_STUDY") else {
        return Ok(());
    };
    let path = PathBuf::from(d);
    check_archive(&path, [("wing", WING), ("airwing", AIR)])?;
    check_archive(&path.join("flower"), [("flora", FLOWER), ("petal", PETAL)])?;
    let movie: Value = serde_json::from_slice(&fs::read(path.join("film.json"))?)?;
    assert_eq!(
        movie["sha256"],
        pack::hash(&fs::read(path.join("legacy/wing-1.21.8.zip"))?)
    );
    assert_eq!(movie["passes"].as_array().unwrap().len(), 6);
    let e = Effect::parse(WING)?;
    let loaded = e.load_profile().unwrap();
    for (t, pair) in movie["ticks"].as_array().unwrap().iter().enumerate() {
        let (c, r) = loaded.get(t).map_or((0, 0), |x| (x.commands, x.requested));
        assert_eq!(pair, &json!([c, r]));
    }
    Ok(())
}

#[test]
fn glow_pairings_and_film_match_compiler_for_every_fence() -> Result<()> {
    let Some(d) = std::env::var_os("MCFX_GLOW_STUDY") else {
        return Ok(());
    };
    let dir = PathBuf::from(d);
    let glow = include_bytes!("../examples/glow.mcfx.json").as_slice();
    for (name, base, current) in [
        ("full", ("wing", WING), ("glow", glow)),
        (
            "lite",
            ("airwing", AIR),
            (
                "glint",
                include_bytes!("../examples/glint.mcfx.json").as_slice(),
            ),
        ),
        (
            "flower",
            ("flora", FLOWER),
            (
                "pollen",
                include_bytes!("../examples/pollen.mcfx.json").as_slice(),
            ),
        ),
    ] {
        let folder = dir.join(name);
        let plan = Profile::open(&folder.join("profile.zip"))?.report.plan;
        assert_eq!(plan.views, ["front", "side", "detail", "top"]);
        assert_eq!(plan.length, 224);
        check_archive(&folder, [base, current])?;
    }
    let movie: Value = serde_json::from_slice(&fs::read(dir.join("film.json"))?)?;
    assert_eq!(
        movie["sha256"],
        pack::hash(&fs::read(dir.join("full/legacy/glow-1.21.8.zip"))?)
    );
    assert_eq!(movie["passes"].as_array().unwrap().len(), 6);
    let e = Effect::parse(glow)?;
    let load = e.load_profile().unwrap();
    let ticks = movie["ticks"].as_array().unwrap();
    assert_eq!(ticks.len(), 192);
    for (t, pair) in ticks.iter().enumerate() {
        let (c, r) = load.get(t).map_or((0, 0), |x| (x.commands, x.requested));
        assert_eq!(pair, &json!([c, r]));
    }
    Ok(())
}

#[test]
fn fan_pairings_and_film_match_compiler_for_every_fence() -> Result<()> {
    let Some(d) = std::env::var_os("MCFX_FAN_STUDY") else {
        return Ok(());
    };
    let dir = PathBuf::from(d);
    let fan = include_bytes!("../examples/fan.mcfx.json").as_slice();
    let halo = include_bytes!("../examples/halo.mcfx.json").as_slice();
    for (name, base, current) in [
        (
            "folds",
            ("fan", fan),
            (
                "silk",
                include_bytes!("../examples/silk.mcfx.json").as_slice(),
            ),
        ),
        (
            "rings",
            (
                "glow",
                include_bytes!("../examples/glow.mcfx.json").as_slice(),
            ),
            ("halo", halo),
        ),
        (
            "light",
            (
                "glint",
                include_bytes!("../examples/glint.mcfx.json").as_slice(),
            ),
            ("halo", halo),
        ),
    ] {
        let folder = dir.join(name);
        let plan = Profile::open(&folder.join("profile.zip"))?.report.plan;
        assert_eq!(plan.views, ["front", "side", "detail", "top"]);
        assert_eq!(plan.length, 224);
        check_archive(&folder, [base, current])?;
    }
    let movie: Value = serde_json::from_slice(&fs::read(dir.join("film.json"))?)?;
    assert_eq!(
        movie["sha256"],
        pack::hash(&fs::read(dir.join("folds/legacy/fan-1.21.8.zip"))?)
    );
    assert_eq!(movie["passes"].as_array().unwrap().len(), 6);
    let e = Effect::parse(fan)?;
    let load = e.load_profile().unwrap();
    let ticks = movie["ticks"].as_array().unwrap();
    assert_eq!(ticks.len(), 192);
    for (t, pair) in ticks.iter().enumerate() {
        let (c, r) = load.get(t).map_or((0, 0), |x| (x.commands, x.requested));
        assert_eq!(pair, &json!([c, r]));
    }
    Ok(())
}

#[test]
fn gilt_pairings_and_film_match_compiler_for_every_fence() -> Result<()> {
    validate_release_study(
        "MCFX_GILT_STUDY",
        [
            ("full", "fan", "gilt"),
            ("lite", "silk", "fleck"),
            ("wings", "halo", "scales"),
        ],
        "full/legacy/gilt-1.21.8.zip",
    )
}

#[test]
fn firefly_pairings_and_film_match_compiler_for_every_fence() -> Result<()> {
    validate_release_study(
        "MCFX_FIREFLY_STUDY",
        [
            ("full", "pollen", "firefly"),
            ("lite", "pollen", "ember"),
            ("wings", "scales", "stars"),
        ],
        "full/legacy/firefly-1.21.8.zip",
    )
}

#[test]
fn river_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_RIVER_STUDY",
        [
            ("full", "reed", "river"),
            ("lite", "drift", "reed"),
            ("flower", "firefly", "home"),
        ],
        "full/legacy/river-1.21.8.zip",
    )
}

#[test]
fn tempo_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_TEMPO_STUDY",
        [
            ("full", "even", "tempo"),
            ("meter", "river", "even"),
            ("lite", "reed", "line"),
            ("flower", "home", "chime"),
        ],
        "full/legacy/tempo-1.21.8.zip",
    )
}
#[test]
fn crown_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_CROWN_STUDY",
        [
            ("full", "tempo", "crown"),
            ("lite", "line", "lune"),
            ("flower", "chime", "dew"),
        ],
        "full/legacy/crown-1.21.8.zip",
    )
}
#[test]
fn aster_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_ASTER_STUDY",
        [
            ("full", "crown", "aster"),
            ("lite", "lune", "bow"),
            ("flower", "dew", "pearl"),
        ],
        "full/legacy/aster-1.21.8.zip",
    )
}
#[test]
fn ever_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_EVER_STUDY",
        [
            ("full", "aster", "ever"),
            ("lite", "bow", "six"),
            ("flower", "pearl", "gleam"),
        ],
        "full/legacy/ever-1.21.8.zip",
    )
}
#[test]
fn meteor_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_METEOR_STUDY",
        [
            ("full", "ever", "meteor"),
            ("lite", "six", "vesper"),
            ("flower", "gleam", "zephyr"),
        ],
        "full/legacy/meteor-1.21.8.zip",
    )
}
#[test]
fn rain_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_RAIN_STUDY",
        [
            ("full", "meteor", "rain"),
            ("lite", "vesper", "twinkle"),
            ("flower", "zephyr", "scent"),
        ],
        "full/legacy/rain-1.21.8.zip",
    )
}
#[test]
fn ripple_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_RIPPLE_STUDY",
        [
            ("full", "rain", "starlet"),
            ("lite", "twinkle", "eddy"),
            ("flower", "scent", "aroma"),
        ],
        "full/legacy/starlet-1.21.8.zip",
    )
}
#[test]
fn shoal_pairings_and_movie_match_each_emission() -> Result<()> {
    validate_release_study(
        "MCFX_SHOAL_STUDY",
        [
            ("full", "starlet", "shoal"),
            ("lite", "eddy", "koi"),
            ("flower", "aroma", "nectar"),
        ],
        "full/legacy/shoal-1.21.8.zip",
    )
}
#[test]
fn fin_three_way_dust_and_movie_match_every_fence() -> Result<()> {
    validate_release_study(
        "MCFX_FIN_STUDY",
        [
            ("full", "shoal", "jin"),
            ("lite", "koi", "bai"),
            ("flower", "nectar", "wake"),
        ],
        "full/legacy/jin-1.21.8.zip",
    )
}
fn validate_release_study<const N: usize>(
    env: &str,
    pairs: [(&str, &str, &str); N],
    movie_pack: &str,
) -> Result<()> {
    let Some(d) = std::env::var_os(env) else {
        return Ok(());
    };
    let dir = PathBuf::from(d);
    let source = fs::read(format!("examples/{}.mcfx.json", pairs[0].2))?;
    // Pair order in the archive follows the Observer UI. The tuple above
    // always keeps the filmed source in the last slot of the first pair.
    let birds = matches!(
        pairs[0].0,
        "birds"
            | "water"
            | "roof"
            | "reed"
            | "bloom"
            | "time"
            | "duel"
            | "lamps"
            | "flow"
            | "fish"
            | "stroke"
            | "orchid"
            | "cloud"
            | "swift"
            | "edge"
            | "leap"
    );
    let four_view_tail = matches!(
        env,
        "MCFX_LEAP_STUDY" | "MCFX_KITE_STUDY" | "MCFX_WILLOW_STUDY"
    );
    let dual = four_view_tail || env == "MCFX_EDGE_STUDY";
    for (name, a, b) in pairs {
        let folder = dir.join(name);
        let plan = Profile::open(&folder.join("profile.zip"))?.report.plan;
        assert_eq!(plan.views, ["front", "side", "detail", "top"]);
        let expected_length = match name {
            "leap" if four_view_tail => 400,
            "edge" if env == "MCFX_EDGE_STUDY" => 400,
            "rush" | "echo" | "reprise" if dual => 380,
            "practice" if dual => 320,
            "swift" if env == "MCFX_SWIFT_STUDY" => 400,
            "rush" | "echo" | "reprise" if env == "MCFX_SWIFT_STUDY" => 380,
            "practice" if env == "MCFX_SWIFT_STUDY" => 320,
            "cloud" | "orchid" if env == "MCFX_CLOUD_STUDY" => 400,
            "rush" if env == "MCFX_CLOUD_STUDY" => 380,
            "practice" if env == "MCFX_CLOUD_STUDY" => 320,
            "orchid" if env == "MCFX_PEN_STUDY" => 400,
            "carp" if env == "MCFX_PEN_STUDY" => 380,
            "practice" if env == "MCFX_PEN_STUDY" => 320,
            "stroke" | "koi" if env == "MCFX_BRUSH_STUDY" => 380,
            "practice" | "moon" if env == "MCFX_BRUSH_STUDY" => 320,
            "fish" if env == "MCFX_INK_STUDY" => 380,
            "practice" | "wake" if env == "MCFX_INK_STUDY" => 320,
            _ if matches!(
                env,
                "MCFX_BINDI_STUDY" | "MCFX_LANTERN_STUDY" | "MCFX_STREAM_STUDY"
            ) =>
            {
                320
            }
            "water" | "swallow" | "roof" | "reed" | "bloom" | "drop" | "time" | "petals" => 320,
            "practice" if matches!(env, "MCFX_LOTUS_STUDY" | "MCFX_BLOSSOM_STUDY") => 264,
            "ramp" | "practice" if env == "MCFX_BAMBOO_STUDY" => 264,
            "pond" | "practice" if env == "MCFX_EAVES_STUDY" => 264,
            "practice" if env == "MCFX_CONTACT_STUDY" => 264,
            "birds" => 280,
            "practice" if env == "MCFX_MIRROR_STUDY" => 264,
            "dragons" if birds || env == "MCFX_CHOREO_STUDY" => 300,
            _ => 224,
        };
        assert_eq!(plan.length, expected_length);
        let fish = dual && matches!(name, "rush" | "echo" | "reprise");
        if dual {
            assert_eq!(plan.runs, 1);
            for pack in &plan.packs {
                assert_eq!(pack.duration + 80, plan.length);
            }
            if fish && env == "MCFX_WILLOW_STUDY" {
                let expected = [1, 139]
                    .into_iter()
                    .chain(154..=159)
                    .chain([165, 173])
                    .chain(182..=187)
                    .chain([191, 233])
                    .chain(245..=258)
                    .collect::<Vec<_>>();
                assert_eq!(plan.shots, expected);
            } else if fish {
                assert_eq!(
                    plan.shots,
                    [
                        1, 139, 154, 155, 156, 157, 158, 159, 160, 161, 165, 173, 182, 183, 184,
                        185, 186, 187, 188, 189, 191, 233, 245, 250, 251, 252, 253, 254, 255, 256,
                        257, 258
                    ]
                );
            } else if four_view_tail {
                let expected = match name {
                    "leap" => [
                        1, 10, 25, 42, 55, 70, 83, 92, 101, 108, 114, 124, 136, 148, 156, 164, 169,
                        178, 188, 198, 205, 214, 226, 236, 249, 269, 292,
                    ],
                    "practice" => [
                        1, 8, 21, 32, 45, 54, 64, 77, 87, 91, 94, 95, 96, 97, 98, 99, 100, 102,
                        105, 112, 119, 124, 138, 151, 168, 189, 217,
                    ],
                    _ => anyhow::bail!("Unexpected leap study {name}"),
                };
                assert_eq!(plan.shots, expected);
            }
        }
        assert_eq!(plan.shots.len(), if fish { 32 } else { 27 });
        if matches!(env, "MCFX_INK_STUDY" | "MCFX_BRUSH_STUDY") {
            let marks: &[usize] = match name {
                "stroke" | "koi" => &[21, 83, 90, 122, 132, 152, 178, 200, 243, 293],
                "fish" => &[21, 83, 122, 152, 200, 243, 293],
                "wake" | "moon" => &[174, 187, 199, 211, 216, 221, 229, 231],
                "practice" if env == "MCFX_BRUSH_STUDY" => &[26, 55, 79, 119, 122, 131, 155, 205],
                "practice" => &[26, 79, 119, 122, 131, 155, 205],
                _ => anyhow::bail!("Unexpected ink study {name}"),
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        if matches!(env, "MCFX_LANTERN_STUDY" | "MCFX_STREAM_STUDY") {
            let marks: &[usize] = if name == "depth" {
                &[131, 199, 204, 207, 211, 219]
            } else {
                &[174, 187, 199, 205, 207, 211, 219, 221, 231]
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        if env == "MCFX_BINDI_STUDY" {
            assert!(
                [
                    131, 135, 138, 141, 143, 158, 174, 199, 204, 207, 211, 219, 227
                ]
                .iter()
                .all(|t| plan.shots.contains(t))
            );
        }
        if env == "MCFX_BLOSSOM_STUDY" {
            let marks: &[usize] = match name {
                "time" | "petals" => &[120, 131, 135, 138, 143, 148, 151, 158, 199, 207, 211, 227],
                "practice" => &[22, 30, 33, 43, 56, 83, 109],
                _ => anyhow::bail!("Unexpected blossom study {name}"),
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        if env == "MCFX_LOTUS_STUDY" {
            let marks: &[usize] = match name {
                "bloom" => &[41, 120, 138, 145, 153, 207],
                "drop" => &[41, 117, 120, 138, 144, 149, 181, 218],
                "practice" => &[33, 56, 83, 117, 156],
                _ => anyhow::bail!("Unexpected lotus study {name}"),
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        if env == "MCFX_BAMBOO_STUDY" {
            let marks: &[usize] = match name {
                "reed" => &[39, 41, 87, 111, 114, 120, 155, 169, 199, 207, 233],
                "ramp" => &[16, 51, 57, 73, 123, 175],
                "practice" => &[12, 13, 45, 55, 57, 83, 129, 176],
                _ => anyhow::bail!("Unexpected bamboo study {name}"),
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        if env == "MCFX_EAVES_STUDY" {
            let marks: &[usize] = match name {
                "roof" => &[12, 13, 37, 39, 44, 47, 66, 71, 87, 202, 219, 224],
                "pond" => &[30, 33, 78, 114, 153],
                "practice" => &[16, 20, 51, 57, 65, 73],
                _ => anyhow::bail!("Unexpected eaves study {name}"),
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        if env == "MCFX_CONTACT_STUDY" {
            let marks: &[usize] = match name {
                "water" => &[128, 130, 132, 147, 279],
                "swallow" => &[129, 130, 131, 146],
                "practice" => &[48, 76, 108, 223],
                _ => anyhow::bail!("Unexpected contact study {name}"),
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        if env == "MCFX_MIRROR_STUDY" {
            let marks: &[usize] = match name {
                "birds" => &[88, 130, 150],
                "dragons" => &[137, 141, 145],
                "practice" => &[76, 92, 263],
                _ => anyhow::bail!("Unexpected mirror study {name}"),
            };
            assert!(marks.iter().all(|t| plan.shots.contains(t)));
        }
        let a_bytes = fs::read(format!("examples/{a}.mcfx.json"))?;
        let b_bytes = fs::read(format!("examples/{b}.mcfx.json"))?;
        let paint = format!("{b}_p");
        let middle = match (env, name) {
            ("MCFX_WILLOW_STUDY", "practice") => Some("turn76"),
            ("MCFX_WILLOW_STUDY", "rush") => Some("liu_b"),
            ("MCFX_WILLOW_STUDY", "echo") => Some("liu_c"),
            ("MCFX_WILLOW_STUDY", "reprise") => Some("liu_a"),
            ("MCFX_KITE_STUDY", "practice") => Some("pair75"),
            ("MCFX_KITE_STUDY", "rush") => Some("fin_b"),
            ("MCFX_KITE_STUDY", "echo") => Some("fin_c"),
            ("MCFX_KITE_STUDY", "reprise") => Some("fin_a"),
            ("MCFX_LEAP_STUDY", "practice") => Some("dash74"),
            ("MCFX_LEAP_STUDY", "rush") => Some("fish_b"),
            ("MCFX_LEAP_STUDY", "echo") => Some("fish_c"),
            ("MCFX_LEAP_STUDY", "reprise") => Some("fish_a"),
            ("MCFX_EDGE_STUDY", "practice") => Some("tip73"),
            ("MCFX_EDGE_STUDY", "rush") => Some("edge_b"),
            ("MCFX_EDGE_STUDY", "echo") => Some("edge_c"),
            ("MCFX_EDGE_STUDY", "reprise") => Some("edge_a"),
            ("MCFX_SWIFT_STUDY", "practice") => Some("flick72"),
            ("MCFX_SWIFT_STUDY", "rush") => Some("swift_b"),
            ("MCFX_SWIFT_STUDY", "echo") => Some("swift_c"),
            ("MCFX_SWIFT_STUDY", "reprise") => Some("swift_a"),
            ("MCFX_CLOUD_STUDY", "orchid") => Some("lan_b"),
            ("MCFX_CLOUD_STUDY", "practice") => Some("gap71"),
            ("MCFX_CLOUD_STUDY", "rush") => Some("rush_b"),
            ("MCFX_PEN_STUDY", "carp") => Some("dian_b"),
            ("MCFX_PEN_STUDY", "practice") => Some("press70"),
            ("MCFX_BRUSH_STUDY", "practice") => Some("tri69"),
            ("MCFX_BRUSH_STUDY", "koi") => Some("koi_b"),
            ("MCFX_BRUSH_STUDY", "moon") => Some("flow_c"),
            ("MCFX_INK_STUDY", "practice") => Some("trace68"),
            ("MCFX_INK_STUDY", "wake") => Some("flow_b"),
            ("MCFX_STREAM_STUDY", "practice") => Some("queue67"),
            ("MCFX_STREAM_STUDY", "lantern") => Some("deng_b"),
            ("MCFX_LANTERN_STUDY", "practice") => Some("ring66"),
            ("MCFX_LANTERN_STUDY", "depth") => Some("bin_b"),
            ("MCFX_BINDI_STUDY", "practice") => Some("pair65"),
            ("MCFX_BINDI_STUDY", "timing") => Some("hua_b"),
            ("MCFX_BLOSSOM_STUDY", "practice") => Some("star64"),
            ("MCFX_BLOSSOM_STUDY", "petals") => Some("lot_b"),
            ("MCFX_LOTUS_STUDY", "practice") => Some("mark63"),
            ("MCFX_LOTUS_STUDY", "drop") => Some("pour_b"),
            ("MCFX_BAMBOO_STUDY", "practice") => Some("spin62"),
            ("MCFX_BAMBOO_STUDY", "ramp") => Some("slip_b"),
            ("MCFX_EAVES_STUDY", "practice") => Some("slip61"),
            ("MCFX_EAVES_STUDY", "pond") => Some("pond_b"),
            ("MCFX_CONTACT_STUDY", "practice") => Some("rain60"),
            ("MCFX_CONTACT_STUDY", "swallow") => Some("xy_b"),
            ("MCFX_MIRROR_STUDY", "practice") => Some("stars59"),
            ("MCFX_WIND_STUDY", "practice") => Some("leaf58"),
            ("MCFX_FALL_STUDY", "practice") => Some("ember57"),
            ("MCFX_MIRROR_STUDY", "dragons") => Some("mz_b"),
            ("MCFX_WIND_STUDY", "dragons") => Some("orbs_b"),
            ("MCFX_FALL_STUDY", "dragons") => Some("beads_b"),
            ("MCFX_FEATHER_STUDY", "dragons") => Some("tuzhu_b"),
            ("MCFX_PLUME_STUDY", "dragons") => Some("orb_b"),
            ("MCFX_RETARGET_STUDY", "dragons") => Some("whelp_b"),
            ("MCFX_POSE_STUDY", "dragons") => Some("glanceb"),
            ("MCFX_CHOREO_STUDY", "koi") => Some("tide_r"),
            ("MCFX_RIG_STUDY", "koi") => Some("carp_n"),
            ("MCFX_FIN_STUDY", _) => Some(paint.as_str()),
            _ => None,
        };
        if dual {
            // The three fish have the same command budget. Checking ordered
            // IDs prevents a duplicate ABC archive from passing for BCA/CAB.
            let order = match middle {
                Some(id) => vec![a, id, b],
                None => vec![b, a],
            };
            assert_eq!(
                plan.packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
                order
            );
        }
        if let Some(id) = middle {
            let bytes = fs::read(format!("examples/{id}.mcfx.json"))?;
            check_archive(&folder, [(a, &a_bytes), (id, &bytes), (b, &b_bytes)])?;
        } else if birds || matches!(env, "MCFX_CHOREO_STUDY" | "MCFX_RIG_STUDY") {
            check_archive(&folder, [(b, &b_bytes), (a, &a_bytes)])?;
        } else {
            check_archive(&folder, [(a, &a_bytes), (b, &b_bytes)])?;
        }
    }
    let movie: Value = serde_json::from_slice(&fs::read(dir.join("film.json"))?)?;
    assert_eq!(
        movie["sha256"],
        pack::hash(&fs::read(dir.join(movie_pack))?)
    );
    if matches!(
        env,
        "MCFX_LOTUS_STUDY"
            | "MCFX_BLOSSOM_STUDY"
            | "MCFX_BINDI_STUDY"
            | "MCFX_LANTERN_STUDY"
            | "MCFX_STREAM_STUDY"
            | "MCFX_INK_STUDY"
            | "MCFX_BRUSH_STUDY"
            | "MCFX_PEN_STUDY"
            | "MCFX_CLOUD_STUDY"
            | "MCFX_SWIFT_STUDY"
            | "MCFX_EDGE_STUDY"
            | "MCFX_LEAP_STUDY"
            | "MCFX_KITE_STUDY"
            | "MCFX_WILLOW_STUDY"
    ) {
        assert_eq!(movie["view"], "detail");
        assert_eq!(movie["fps"], 20);
    }
    let passes = match (birds, env) {
        (
            _,
            "MCFX_INK_STUDY" | "MCFX_BRUSH_STUDY" | "MCFX_PEN_STUDY" | "MCFX_CLOUD_STUDY"
            | "MCFX_SWIFT_STUDY" | "MCFX_EDGE_STUDY" | "MCFX_LEAP_STUDY" | "MCFX_KITE_STUDY"
            | "MCFX_WILLOW_STUDY",
        ) => 10,
        (true, _) => 8,
        (_, "MCFX_CHOREO_STUDY") => 9,
        _ => 6,
    };
    assert_eq!(movie["passes"].as_array().unwrap().len(), passes);
    let effect = Effect::parse(&source)?;
    let load = effect.load_profile().unwrap();
    let ticks = movie["ticks"].as_array().unwrap();
    assert_eq!(ticks.len(), 32 * passes);
    for (t, pair) in ticks.iter().enumerate() {
        let (c, r) = load.get(t).map_or((0, 0), |x| (x.commands, x.requested));
        assert_eq!(pair, &json!([c, r]));
    }
    Ok(())
}

#[test]
fn rig51_legacy_motion_and_movie_match_every_fence() -> Result<()> {
    validate_release_study(
        "MCFX_RIG_STUDY",
        [("dragons", "inkline", "dragon"), ("koi", "jin", "carp")],
        "dragons/legacy/dragon-1.21.8.zip",
    )
}

#[test]
fn choreo52_rig_path_movie_and_live_fences() -> Result<()> {
    validate_release_study(
        "MCFX_CHOREO_STUDY",
        [("dragons", "brush", "coil"), ("koi", "carp", "tide")],
        "dragons/legacy/coil-1.21.8.zip",
    )
}

#[test]
fn pose53_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_POSE_STUDY",
        [("birds", "egret", "crane"), ("dragons", "coil", "glance")],
        "birds/legacy/crane-1.21.8.zip",
    )
}

#[test]
fn retarget54_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_RETARGET_STUDY",
        [("birds", "suling", "luan"), ("dragons", "whelp_a", "whelp")],
        "birds/legacy/luan-1.21.8.zip",
    )
}

#[test]
fn plume55_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_PLUME_STUDY",
        [("birds", "yihen", "liuyu"), ("dragons", "orb_a", "orb")],
        "birds/legacy/liuyu-1.21.8.zip",
    )
}

#[test]
fn feather56_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_FEATHER_STUDY",
        [
            ("birds", "yiling", "luoyu"),
            ("dragons", "tuzhu_a", "tuzhu"),
        ],
        "birds/legacy/luoyu-1.21.8.zip",
    )
}

#[test]
fn fall57_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_FALL_STUDY",
        [
            ("birds", "shuyu", "yuyu"),
            ("dragons", "beads_a", "beads"),
            ("practice", "pop57", "edge57"),
        ],
        "birds/legacy/yuyu-1.21.8.zip",
    )
}

#[test]
fn wind58_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_WIND_STUDY",
        [
            ("birds", "breeze", "huifeng"),
            ("dragons", "orbs_a", "orbs"),
            ("practice", "wind58", "pull58"),
        ],
        "birds/legacy/huifeng-1.21.8.zip",
    )
}

#[test]
fn mirror59_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_MIRROR_STUDY",
        [
            ("birds", "yuebai", "xianyue"),
            ("dragons", "mz_a", "mingzhu"),
            ("practice", "lamp59", "bird59"),
        ],
        "birds/legacy/xianyue-1.21.8.zip",
    )
}

#[test]
fn contact60_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_CONTACT_STUDY",
        [
            ("water", "yidi", "dianbo"),
            ("swallow", "xy_a", "xy_c"),
            ("practice", "spark60", "veil60"),
        ],
        "water/legacy/dianbo-1.21.8.zip",
    )
}

#[test]
fn eaves61_four_views_and_movie_verify_every_emission() -> Result<()> {
    validate_release_study(
        "MCFX_EAVES_STUDY",
        [
            ("roof", "yudi", "yanyu"),
            ("pond", "pond_a", "pond_c"),
            ("practice", "wall61", "leaf61"),
        ],
        "roof/legacy/yanyu-1.21.8.zip",
    )
}

#[test]
fn bamboo62_four_views_and_movie_verify_every_emission() -> Result<()> {
    if let Some(root) = std::env::var_os("MCFX_BAMBOO_STUDY") {
        // A clean follow-up must never clear the aggregate timing warning.
        let timing: Value =
            serde_json::from_slice(&fs::read(PathBuf::from(root).join("gaps.json"))?)?;
        assert_eq!(timing["blocked"], true);
        let repeated = timing["repeated"].as_array().unwrap();
        assert_eq!(repeated.len(), 4);
        for (id, phase, runs) in [
            ("slip_b", "播放", 3),
            ("spin62", "播放", 2),
            ("flow62", "尾段", 2),
            ("edge62", "播放", 2),
        ] {
            assert!(repeated.contains(&json!({"id":id,"phase":phase,"runs":runs})));
        }
    }
    validate_release_study(
        "MCFX_BAMBOO_STUDY",
        [
            ("reed", "yiqing", "tingzhu"),
            ("ramp", "slip_a", "slip_c"),
            ("practice", "edge62", "flow62"),
        ],
        "reed/legacy/tingzhu-1.21.8.zip",
    )
}

#[test]
fn lotus63_four_views_and_movie_verify_every_emission() -> Result<()> {
    if let Some(root) = std::env::var_os("MCFX_LOTUS_STUDY") {
        let root = PathBuf::from(root);
        let ledger: Value = serde_json::from_slice(&fs::read(root.join("gaps.json"))?)?;
        let mut runs: Vec<Value> = serde_json::from_slice(&fs::read(root.join("diagnosis.json"))?)?;
        assert_eq!(runs.len(), 32);
        assert_eq!(
            runs.iter()
                .map(|r| r["stalls"].as_array().unwrap().len())
                .sum::<usize>(),
            4
        );
        for group in ["bloom", "drop", "practice"] {
            for round in ["recheck", "quiet"] {
                let folder = root.join(group);
                if round == "quiet" && !folder.join("quiet.zip").exists() {
                    continue;
                }
                let trials: Vec<Value> =
                    serde_json::from_slice(&fs::read(folder.join(round).join("diagnosis.json"))?)?;
                runs.extend(trials);
            }
        }
        // Preserve each first measurement. Never count the stress runs in the verdict.
        assert_eq!(ledger["runs"].as_array().unwrap(), &runs);
        assert_eq!(runs.len(), 66);
        assert_eq!(
            runs.iter()
                .map(|r| r["stalls"].as_array().unwrap().len())
                .sum::<usize>(),
            5
        );
        assert_eq!(
            runs.iter()
                .map(|r| r["clientFrames"]["over"][0].as_u64().unwrap())
                .sum::<u64>(),
            1
        );
        assert_eq!(ledger["blocked"], false);
        assert_eq!(ledger["repeated"], json!([]));
        let folder = root.join("drop");
        let mut archive = zip::ZipArchive::new(fs::File::open(folder.join("pressure.zip"))?)?;
        let first = Profile::open(&folder.join("profile.zip"))?;
        let plan: Value = serde_json::from_reader(archive.by_name("plan.json")?)?;
        assert_eq!(plan["views"], json!(["side"]));
        assert_eq!(plan["runs"], 2);
        // The independent stress run is intentionally excluded from the regular
        // playback verdict. Verify its outliers directly from the client traces.
        let mut stalls = Vec::new();
        let mut frames = Vec::new();
        for (index, id) in ["pour_a", "pour_b", "pour_c"].into_iter().enumerate() {
            assert_eq!(
                plan["packs"][index]["sha256"],
                first.report.plan.packs[index].sha256
            );
            assert_eq!(first.report.plan.packs[index].id, id);
            let effect = Effect::parse(&fs::read(format!("examples/{id}.mcfx.json"))?)?;
            let key = ["A", "B", "C"][index];
            for run in 1..=2 {
                let raw: Value = serde_json::from_reader(
                    archive.by_name(&format!("{key}/side/live-{run}/raw.json"))?,
                )?;
                check_lotus_probe(&raw);
                for pair in raw["fences"].as_array().unwrap().windows(2) {
                    let delta = |field: &str| {
                        let dt =
                            pair[1][field].as_f64().unwrap() - pair[0][field].as_f64().unwrap();
                        (dt * 1000.).round() as u64
                    };
                    let us = delta("elapsedMs");
                    if us > 100_000 {
                        stalls.push(json!([id, run, pair[1]["tick"], us, delta("completeMs")]));
                    }
                }
                for f in raw["frames"].as_array().unwrap() {
                    let ms = f["intervalMs"].as_f64().unwrap();
                    if ms > 50. {
                        frames.push(json!([id, run, f["tick"], (ms * 1000.).round() as u64]));
                    }
                }
                check_fences(
                    &raw,
                    effect.load_profile().unwrap(),
                    320,
                    id,
                    "side",
                    "pressure",
                )?;
            }
        }
        assert_eq!(
            stalls,
            [
                json!(["pour_a", 1, 33, 202153, 199799]),
                json!(["pour_a", 2, 183, 204718, 201150]),
                json!(["pour_b", 2, 6, 446716, 444095]),
                json!(["pour_c", 2, 104, 109474, 108898]),
            ]
        );
        assert_eq!(frames, [json!(["pour_a", 2, 211, 54882])]);
    }
    validate_release_study(
        "MCFX_LOTUS_STUDY",
        [
            ("bloom", "yiban", "slian"),
            ("drop", "pour_a", "pour_c"),
            ("practice", "ring63", "silk63"),
        ],
        "bloom/legacy/slian-1.21.8.zip",
    )
}

#[test]
fn blossom64_four_views_layers_and_movie_match_every_tick() -> Result<()> {
    if let Some(folder) = std::env::var_os("MCFX_BLOSSOM_STUDY") {
        let root = PathBuf::from(folder);
        let read =
            |s: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(s))?)?) };
        let ledger = read("gaps.json")?;
        assert_eq!(ledger["blocked"], true);
        assert_eq!(
            ledger["repeated"],
            json!([{"id":"hua64","phase":"播放","runs":2}])
        );
        let mut live = read("diagnosis.json")?.as_array().unwrap().clone();
        assert_eq!(live.len(), 32);
        let replay = read("time/recheck/diagnosis.json")?;
        let extra = replay.as_array().unwrap();
        assert_eq!(extra.len(), 8);
        assert!(
            extra
                .iter()
                .all(|r| r["stalls"] == json!([]) && r["clientFrames"]["over"][0] == 0)
        );
        live.extend_from_slice(extra);
        assert_eq!(ledger["runs"].as_array().unwrap(), &live);
        assert_eq!(
            live.iter()
                .map(|r| r["packets"].as_u64().unwrap())
                .sum::<u64>(),
            306852
        );
        assert!(live.iter().all(|r| {
            r["serverProbe"]["main"]["maxTicksPerFrame"]
                .as_u64()
                .is_some_and(|v| v >= 1)
        }));
        let movie = read("film.json")?;
        assert_eq!(
            movie["mp4Sha256"],
            pack::hash(&fs::read(root.join("gallery/blossom.mp4"))?)
        );
        let passes = movie["passes"].as_array().unwrap();
        for pass in passes {
            assert_eq!(pass["markers"], 256);
            assert_eq!(pass["traceSha256"], passes[0]["traceSha256"]);
            assert_eq!(pass["deployment"]["sourceSha256"], movie["sha256"]);
            assert!(pass["maxCpuMs"].as_f64().is_some_and(|ms| ms > 0.));
        }
        for (group, n) in [("time", 16), ("petals", 24), ("practice", 24)] {
            let verified = read(&format!("{group}/verified.json"))?;
            assert_eq!(verified["verified"], n);
            assert_eq!(verified["needsRollback"], false);
            let checkpoint = read(&format!("{group}/checkpoint.json"))?;
            assert_eq!(checkpoint["passes"].as_object().unwrap().len(), n);
            // Restoring a stopped run must keep the verified prefix byte-for-byte.
            if group == "petals" {
                assert_eq!(read("petals/prior.json")?["needsRollback"], true);
                assert_eq!(read("petals/resumed.json")?["reused"], 15);
                for (file, count) in [("pass-one", 1), ("interrupted", 15)] {
                    let part = read(&format!("petals/{file}.json"))?;
                    assert_eq!(part["plan"], checkpoint["plan"]);
                    let saved = part["passes"].as_object().unwrap();
                    assert_eq!(saved.len(), count);
                    for (id, value) in saved {
                        assert_eq!(checkpoint["passes"][id], *value);
                    }
                }
            }
        }
    }

    validate_release_study(
        "MCFX_BLOSSOM_STUDY",
        [
            ("time", "chu64", "hua64"),
            ("petals", "lot_a", "lot_c"),
            ("practice", "ripple6", "petal64"),
        ],
        "time/legacy/hua64-1.21.8.zip",
    )
}

#[test]
fn bindi65_four_views_scores_and_movie_match_every_tick() -> Result<()> {
    if let Some(folder) = std::env::var_os("MCFX_BINDI_STUDY") {
        let root = PathBuf::from(folder);
        let read =
            |s: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(s))?)?) };
        let ledger = read("gaps.json")?;
        let mut rows = read("diagnosis.json")?.as_array().unwrap().clone();
        assert_eq!(rows.len(), 32);
        // The first checkpoint was taken across a real client disconnect.
        // Do not reuse any incomplete pass, even if it left server telemetry.
        for (name, file, n, reused) in [
            ("duel", "part", 16, 1),
            ("timing", "pass-one", 24, 1),
            ("practice", "part", 24, 12),
        ] {
            let start = read(&format!("{name}/{file}.json"))?;
            let finished = read(&format!("{name}/checkpoint.json"))?;
            let status = read(&format!("{name}/verified.json"))?;
            let resumed = read(&format!("{name}/resumed.json"))?;
            assert_eq!(status["verified"], n);
            assert_eq!(status["pending"], json!([]));
            assert_eq!(status["needsRollback"], false);
            assert_eq!(resumed["reused"], reused);
            assert_eq!(finished["passes"].as_object().unwrap().len(), n);
            assert_eq!(start["plan"], finished["plan"]);
            let saved = start["passes"].as_object().unwrap();
            assert_eq!(saved.len(), reused);
            for (id, pass) in saved {
                assert_eq!(finished["passes"][id], *pass);
            }
            for stage in ["recheck", "quiet"] {
                let path = format!("{name}/{stage}/diagnosis.json");
                if root.join(&path).is_file() {
                    rows.extend_from_slice(read(&path)?.as_array().unwrap());
                }
            }
        }
        assert_eq!(ledger["runs"].as_array().unwrap(), &rows);
        assert_eq!(ledger["blocked"], false);
        assert_eq!(ledger["repeated"], json!([]));
        assert_eq!(rows.len(), 44);
        assert_eq!(
            rows.iter()
                .map(|v| v["packets"].as_u64().unwrap())
                .sum::<u64>(),
            581334
        );
        for row in &rows[32..] {
            assert_eq!(row["stalls"], json!([]));
            assert_eq!(row["clientFrames"]["over"][0], 0);
        }
        let comparison = read("hua64.json")?;
        assert_eq!(
            comparison["nearPairs"]["counts"],
            json!({"bin65":0,"duo65":1,"hua_a":99,"hua_b":10,"hua_c":1,"late65":99,"pair65":10,"space65":1})
        );
        assert_eq!(comparison["commands"], 13796);
        assert_eq!(comparison["passes"].as_array().unwrap().len(), 8);
        for (view, widths) in [
            ("front", [116, 220, 215]),
            ("side", [53, 44, 43]),
            ("detail", [157, 294, 290]),
            ("top", [50, 86, 84]),
        ] {
            for (id, width) in ["hua_a", "hua_b", "hua_c"].into_iter().zip(widths) {
                let row = comparison["pinkPixels"]["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["view"] == view && r["id"] == id && r["tick"] == 211)
                    .unwrap();
                assert_eq!(row["width"], width);
            }
        }
        let movie = read("film.json")?;
        assert_eq!(
            movie["mp4Sha256"],
            pack::hash(&fs::read(root.join("gallery/twins65.mp4"))?)
        );
        let passes = movie["passes"].as_array().unwrap();
        for pass in passes {
            assert_eq!(pass["markers"], 256);
            assert_eq!(pass["traceSha256"], passes[0]["traceSha256"]);
            assert_eq!(pass["deployment"]["sourceSha256"], movie["sha256"]);
        }
    }
    validate_release_study(
        "MCFX_BINDI_STUDY",
        [
            ("duel", "duo65", "bin65"),
            ("timing", "hua_a", "hua_c"),
            ("practice", "late65", "space65"),
        ],
        "duel/legacy/bin65-1.21.8.zip",
    )
}

#[test]
fn lantern66_all_cameras_preserve_the_original_and_all_warnings() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_LANTERN_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    let read =
        |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(name))?)?) };
    let mut rows = read("diagnosis.json")?.as_array().unwrap().clone();
    assert_eq!(rows.len(), 32);
    for (folder, count) in [("lamps", 16), ("depth", 24), ("practice", 24)] {
        let status = read(&format!("{folder}/verified.json"))?;
        assert_eq!(status["verified"], count);
        assert_eq!(status["pending"], json!([]));
        assert_eq!(status["needsRollback"], false);
        for stage in ["recheck", "quiet", "client"] {
            let item = format!("{folder}/{stage}/diagnosis.json");
            if root.join(&item).exists() {
                rows.extend_from_slice(read(&item)?.as_array().unwrap());
            }
        }
    }
    assert_eq!(rows.len(), 44);
    assert_eq!(
        rows.iter()
            .map(|r| r["packets"].as_u64().unwrap())
            .sum::<u64>(),
        495_640
    );
    assert!(rows.iter().all(|r| r["stalls"] == json!([])));
    let ledger = read("gaps.json")?;
    assert_eq!(ledger["runs"].as_array().unwrap(), &rows);
    assert_eq!(
        ledger["blocked"],
        !ledger["repeated"].as_array().unwrap().is_empty()
    );
    for row in rows {
        assert_eq!(row["serverProbe"]["dropped"], 0);
        assert_eq!(
            row["clientFrames"]["over"][0],
            row["clientFrames"]["incidents"].as_array().unwrap().len()
        );
    }
    let before = read("bin65.json")?;
    assert_eq!(before["shots"].as_array().unwrap().len(), 27);
    assert_eq!(before["commands"], 13771);
    assert_eq!(before["pinkPixels"].as_array().unwrap().len(), 48);
    assert_eq!(
        read("film.json")?["mp4Sha256"],
        pack::hash(&fs::read(root.join("gallery/lantern66.mp4"))?)
    );
    validate_release_study(
        "MCFX_LANTERN_STUDY",
        [
            ("lamps", "dual66", "deng66"),
            ("depth", "bin_a", "bin_c"),
            ("practice", "bank66", "depth66"),
        ],
        "lamps/legacy/deng66-1.21.8.zip",
    )
}
fn check_study_ledger(root: &Path, groups: &[(&str, usize)], manifest: &str) -> Result<()> {
    let read =
        |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(name))?)?) };
    let mut rows = read("diagnosis.json")?.as_array().unwrap().clone();
    let exact: usize = groups.iter().map(|(_, count)| count / 2).sum();
    assert_eq!(rows.len(), exact);
    for &(folder, count) in groups {
        let status = read(&format!("{folder}/verified.json"))?;
        assert_eq!(status["verified"], count);
        assert_eq!(status["pending"], json!([]));
        assert_eq!(status["needsRollback"], false);
        for stage in ["recheck", "quiet", "client"] {
            let item = format!("{folder}/{stage}/diagnosis.json");
            if root.join(&item).exists() {
                rows.extend_from_slice(read(&item)?.as_array().unwrap());
            }
        }
    }
    let manifest: Value = serde_json::from_slice(&fs::read(manifest)?)?;
    assert_eq!(manifest["exactRuns"], exact);
    assert_eq!(rows.len(), manifest["liveRuns"].as_u64().unwrap() as usize);
    assert_eq!(rows.len(), manifest["runs"].as_array().unwrap().len());
    for (row, record) in rows.iter().zip(manifest["runs"].as_array().unwrap()) {
        for field in [
            "id", "test", "view", "trial", "packets", "stalls", "maxFrame",
        ] {
            assert_eq!(row[field], record[field]);
        }
        if record.get("group").is_some() {
            assert_eq!(row["group"], record["group"]);
            assert_eq!(row["deployment"]["sourceSha256"], record["sha256"]);
        }
        assert_eq!(row["clientFrames"]["incidents"], record["clientIncidents"]);
    }
    let ledger = read("gaps.json")?;
    assert_eq!(ledger["runs"].as_array().unwrap(), &rows);
    assert_eq!(
        ledger["blocked"],
        !ledger["repeated"].as_array().unwrap().is_empty()
    );
    let mut counts = std::collections::BTreeMap::new();
    for row in &rows {
        let phases = row["stalls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["phase"].as_str().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        for phase in phases {
            *counts
                .entry((row["id"].as_str().unwrap(), phase))
                .or_insert(0usize) += 1;
        }
        assert_eq!(row["serverProbe"]["dropped"], 0);
        assert_eq!(
            row["clientFrames"]["over"][0],
            row["clientFrames"]["incidents"].as_array().unwrap().len()
        );
    }
    let repeated = ledger["repeated"].as_array().unwrap();
    counts.retain(|_, n| *n >= 2);
    assert_eq!(counts.len(), repeated.len());
    for ((id, phase), runs) in counts {
        assert!(repeated.contains(&json!({"id":id,"phase":phase,"runs":runs})));
    }
    Ok(())
}

fn check_paired_images(root: &Path, before: &Value, new_frames: &str) -> Result<()> {
    assert_eq!(before["pairedFrames"].as_array().unwrap().len(), 108);
    let mut seen = std::collections::BTreeSet::new();
    for pair in before["pairedFrames"].as_array().unwrap() {
        let view = pair["view"].as_str().unwrap();
        assert!(["front", "side", "detail", "top"].contains(&view));
        assert!(before["shots"].as_array().unwrap().contains(&pair["tick"]));
        assert!(seen.insert((view, pair["tick"].as_u64().unwrap())));
        let path = format!(
            "{}/{:04}.png",
            pair["view"].as_str().unwrap(),
            pair["tick"].as_u64().unwrap()
        );
        for (dir, field) in [
            ("reference", "referenceSha256"),
            (new_frames, "remakeSha256"),
        ] {
            assert_eq!(
                pack::hash(&fs::read(root.join("gallery").join(dir).join(&path))?),
                pair[field].as_str().unwrap()
            );
        }
    }
    Ok(())
}

#[test]
fn stream67_all_cameras_preserve_the_original_and_all_warnings() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_STREAM_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    let read =
        |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(name))?)?) };
    check_study_ledger(
        &root,
        &[("flow", 16), ("lantern", 24), ("practice", 24)],
        "docs/playback-0670.json",
    )?;
    let before = read("deng66.json")?;
    assert_eq!(before["shots"].as_array().unwrap().len(), 27);
    assert!(before["shots"].as_array().unwrap().contains(&json!(216)));
    for group in ["flow", "lantern", "practice"] {
        let mut archive =
            zip::ZipArchive::new(fs::File::open(root.join(group).join("profile.zip"))?)?;
        let plan: Value = serde_json::from_reader(archive.by_name("plan.json")?)?;
        assert_eq!(plan["shots"], before["shots"]);
    }
    check_paired_images(&root, &before, "frames/deng_a")?;
    assert_eq!(before["commands"], 11376);
    assert_eq!(before["amberPixels"].as_array().unwrap().len(), 80);
    assert_eq!(
        read("film.json")?["mp4Sha256"],
        pack::hash(&fs::read(root.join("gallery/stream67.mp4"))?)
    );
    validate_release_study(
        "MCFX_STREAM_STUDY",
        [
            ("flow", "pass67", "flow67"),
            ("lantern", "deng_a", "deng_c"),
            ("practice", "line67", "meet67"),
        ],
        if root.join("flow/legacy/flow67-1.21.8.zip").is_file() {
            "flow/legacy/flow67-1.21.8.zip"
        } else {
            "../../flow67-1.21.8.zip"
        },
    )
}

fn check_vision_study(root: &Path, before: &Value, study: &str, total: usize) -> Result<()> {
    let read =
        |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(name))?)?) };
    let models: Value =
        serde_json::from_slice(&fs::read(format!("examples/{study}.vision.json"))?)?;
    assert_eq!(models.as_object().unwrap().len(), total);
    let art = read("art.json")?;
    let mut seen = std::collections::BTreeSet::new();
    for group in art.as_array().unwrap() {
        for item in group["ids"].as_array().unwrap() {
            let name = item["id"].as_str().unwrap();
            assert!(seen.insert(name));
            let model = &models[name];
            let source = fs::read(format!("examples/{name}.mcfx.json"))?;
            assert_eq!(model["sha256"], pack::hash(&source));
            assert_eq!(item["vision"], model["report"]);
            if study == "brush69" {
                let doc: Value = serde_json::from_slice(&source)?;
                let count = doc["vision"]["brushes"].as_array().map_or(0, Vec::len);
                let stats = before["brushes"][name].as_array().unwrap();
                assert_eq!(stats.len(), count);
                assert_eq!(item["brushNames"].as_array().unwrap().len(), count);
                if count > 0 {
                    assert_eq!(model["report"]["brushes"].as_array().unwrap(), stats);
                    for row in stats {
                        assert_eq!(row["stale"], false, "{name}");
                        assert!(
                            row["matched"].as_u64().unwrap() >= row["emitted"].as_u64().unwrap()
                        );
                    }
                }
            }
            let frames = model["report"]["frames"].as_array().unwrap();
            let packets = item["packets"].as_array().unwrap();
            assert!(frames.len() >= packets.len() - 80);
            for (tick, frame) in frames.iter().enumerate() {
                assert_eq!(frame["tick"], tick);
                if study == "brush69" && !before["brushes"][name].as_array().unwrap().is_empty() {
                    for phase in ["before", "after"] {
                        for key in ["intensity", "continuity", "local_risk"] {
                            let values = frame[phase][key].as_array().unwrap();
                            assert_eq!(
                                values.len(),
                                model["report"]["views"].as_array().unwrap().len()
                            );
                            assert!(
                                values
                                    .iter()
                                    .all(|x| (0.0..=1.0).contains(&x.as_f64().unwrap()))
                            );
                        }
                    }
                }
                assert_eq!(
                    frame["after"]["commands"],
                    packets.get(tick).and_then(Value::as_u64).unwrap_or(0)
                );
            }
            for camera in ["front", "side", "detail", "top"] {
                let view = &item["views"][camera];
                let samples = view["alive"].as_array().unwrap();
                let metrics = &view["accuracy"];
                assert_eq!(metrics, &before["model"][name]["views"][camera]);
                assert_eq!(metrics["ticks"], frames.len().min(samples.len()));
                let sum: f64 = samples
                    .iter()
                    .zip(frames)
                    .map(|(actual, f)| {
                        (actual.as_f64().unwrap() - f["after"]["live"].as_f64().unwrap()).abs()
                    })
                    .sum();
                assert!(
                    (metrics["meanAbsoluteError"].as_f64().unwrap()
                        - sum / metrics["ticks"].as_f64().unwrap())
                    .abs()
                        <= 0.000501
                );
                assert_eq!(view["difference"].as_object().unwrap().len(), 4);
            }
        }
    }
    assert_eq!(seen.len(), total);
    let movie = read("film.json")?;
    assert_eq!(
        movie["mp4Sha256"],
        pack::hash(&fs::read(root.join(format!("gallery/{study}.mp4")))?)
    );
    let passes = movie["passes"].as_array().unwrap();
    for pass in passes {
        assert_eq!(pass["markers"], 320);
        assert_eq!(pass["traceSha256"], passes[0]["traceSha256"]);
        assert_eq!(pass["deployment"]["sourceSha256"], movie["sha256"]);
    }
    Ok(())
}

#[test]
fn ink68_all_cameras_preserve_vision_evidence_and_playback_incidents() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_INK_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    let read =
        |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(name))?)?) };
    check_study_ledger(
        &root,
        &[("fish", 16), ("wake", 24), ("practice", 24)],
        "docs/playback-0680.json",
    )?;
    let before = read("flow67.json")?;
    assert_eq!(before["reference"]["id"], "flow67");
    assert_eq!(before["remake"]["id"], "flow_a");
    assert_eq!(before["commands"], 11_359);
    assert_eq!(before["passes"].as_array().unwrap().len(), 8);
    assert_eq!(before["cameras"].as_object().unwrap().len(), 4);
    let mut archive = zip::ZipArchive::new(fs::File::open(root.join("wake/profile.zip"))?)?;
    let plan: Value = serde_json::from_reader(archive.by_name("plan.json")?)?;
    assert_eq!(plan["shots"], before["shots"]);
    check_paired_images(&root, &before, "frames/flow_a")?;
    check_vision_study(&root, &before, "ink68", 8)?;
    validate_release_study(
        "MCFX_INK_STUDY",
        [
            ("fish", "solo68", "koi68"),
            ("wake", "flow_a", "flow_c"),
            ("practice", "ember68", "cross68"),
        ],
        if root.join("fish/legacy/koi68-1.21.8.zip").is_file() {
            "fish/legacy/koi68-1.21.8.zip"
        } else {
            "../../koi68-1.21.8.zip"
        },
    )
}

#[test]
fn brush69_four_groups_reconcile_brushes_footprints_and_every_incident() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_BRUSH_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    let read =
        |name: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(root.join(name))?)?) };
    check_study_ledger(
        &root,
        &[("stroke", 16), ("koi", 24), ("practice", 24), ("moon", 24)],
        "docs/playback-0690.json",
    )?;
    let reference = read("koi68.json")?;
    assert_eq!(reference["reference"]["id"], "koi68");
    assert_eq!(reference["remake"]["id"], "koi_a");
    assert_eq!(reference["commands"], 8279);
    assert_eq!(reference["passes"].as_array().unwrap().len(), 8);
    assert_eq!(reference["cameras"].as_object().unwrap().len(), 4);
    assert_eq!(reference["shots"].as_array().unwrap().len(), 27);
    check_paired_images(&root, &reference, "frames/koi_a")?;
    check_vision_study(&root, &reference, "brush69", 11)?;
    let art = read("art.json")?;
    let groups: [(&str, &[&str]); 4] = [
        ("stroke", &["dian69", "bai69"]),
        ("koi", &["koi_a", "koi_b", "koi_c"]),
        ("practice", &["red69", "tri69", "mist69"]),
        ("moon", &["flow_a", "flow_c", "moon69"]),
    ];
    assert_eq!(art.as_array().unwrap().len(), groups.len());
    for (i, (key, names)) in groups.into_iter().enumerate() {
        let mut archive =
            zip::ZipArchive::new(fs::File::open(root.join(key).join("profile.zip"))?)?;
        let plan: Value = serde_json::from_reader(archive.by_name("plan.json")?)?;
        assert_eq!(plan["shots"], art[i]["shots"]);
        if i < 2 {
            assert_eq!(plan["shots"], reference["shots"]);
        }
        assert_eq!(art[i]["ids"].as_array().unwrap().len(), names.len());
        for (j, &name) in names.iter().enumerate() {
            let item = &art[i]["ids"][j];
            assert_eq!(item["id"], name);
            assert_eq!(plan["packs"][j]["id"], name);
            assert_eq!(plan["packs"][j]["sha256"], item["sha"]);
            assert_eq!(item["vsKoi68"], reference["budget"][name]);
        }
    }
    let moon = &reference["moon"];
    assert_eq!(moon["view"], "front");
    assert_eq!(moon["rect"], json!([712, 207, 846, 340]));
    assert_eq!(moon["base"], 1);
    assert_eq!(moon["threshold"], 32);
    assert_eq!(moon["ticks"], json!([199, 211, 216, 221]));
    assert_eq!(moon["counts"].as_object().unwrap().len(), 3);
    for item in art[3]["ids"].as_array().unwrap() {
        let id = item["id"].as_str().unwrap();
        let counts = moon["counts"][id].as_array().unwrap();
        assert_eq!(counts.len(), 4);
        for (i, t) in ["199", "211", "216", "221"].into_iter().enumerate() {
            assert_eq!(item["views"]["front"]["moonPixels"][t], counts[i]);
            assert!(counts[i].as_u64().is_some_and(|v| v <= 134 * 133));
        }
    }
    validate_release_study(
        "MCFX_BRUSH_STUDY",
        [
            ("stroke", "bai69", "dian69"),
            ("koi", "koi_a", "koi_c"),
            ("practice", "red69", "mist69"),
            ("moon", "flow_a", "moon69"),
        ],
        if root.join("stroke/legacy/dian69-1.21.8.zip").is_file() {
            "stroke/legacy/dian69-1.21.8.zip"
        } else {
            "../../dian69-1.21.8.zip"
        },
    )
}

#[test]
fn pen70_strokes_and_same_view_reference_match_original_inputs_and_every_tick() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_PEN_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    check_study_ledger(
        &root,
        &[("orchid", 16), ("carp", 24), ("practice", 24)],
        "docs/playback-0700.json",
    )?;
    let reference: Value = serde_json::from_slice(&fs::read(root.join("dian69.json"))?)?;
    assert_eq!(reference["reference"]["id"], "dian69");
    assert_eq!(reference["remake"]["id"], "dian_a");
    assert_eq!(reference["shots"].as_array().unwrap().len(), 27);
    check_paired_images(&root, &reference, "frames/dian_a")?;
    let records = reference["strokes"].as_object().unwrap();
    assert_eq!(records.len(), 8);
    for name in [
        "lan70", "ye70", "dian_a", "dian_b", "dian_c", "line70", "press70", "light70",
    ] {
        let raw = fs::read(format!("examples/{name}.mcfx.json"))?;
        let effect = Effect::parse(&raw)?;
        let record = &records[name];
        assert_eq!(record["sha256"], pack::hash(&raw));
        assert_eq!(record["commands"], effect.counts.total);
        assert_eq!(record["peak"], effect.counts.peak);
        assert_eq!(record["layers"] == 0, name == "dian_a");
        assert_eq!(
            record["peakWriting"] != 0,
            matches!(name, "lan70" | "ye70" | "dian_c" | "light70")
        );
    }
    validate_release_study(
        "MCFX_PEN_STUDY",
        [
            ("orchid", "ye70", "lan70"),
            ("carp", "dian_a", "dian_c"),
            ("practice", "line70", "light70"),
        ],
        if root.join("orchid/legacy/lan70-1.21.8.zip").is_file() {
            "orchid/legacy/lan70-1.21.8.zip"
        } else {
            "../../lan70-1.21.8.zip"
        },
    )
}

#[test]
fn cloud71_temporal_samples_and_same_view_reference_match_original_inputs_and_every_tick()
-> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_CLOUD_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    check_study_ledger(
        &root,
        &[
            ("cloud", 16),
            ("orchid", 24),
            ("practice", 24),
            ("rush", 24),
        ],
        "docs/playback-0710.json",
    )?;
    let reference: Value = serde_json::from_slice(&fs::read(root.join("lan70.json"))?)?;
    assert_eq!(reference["reference"]["id"], "lan70");
    assert_eq!(reference["remake"]["id"], "lan_a");
    assert_eq!(reference["shots"].as_array().unwrap().len(), 27);
    check_paired_images(&root, &reference, "frames/lan_a")?;
    let records = reference["strokes"].as_object().unwrap();
    assert_eq!(records.len(), 11);
    for name in [
        "xing71", "lv71", "lan_a", "lan_b", "lan_c", "join71", "gap71", "edge71", "dian_c",
        "rush_b", "rush_c",
    ] {
        let raw = fs::read(format!("examples/{name}.mcfx.json"))?;
        let effect = Effect::parse(&raw)?;
        let record = &records[name];
        assert_eq!(record["sha256"], pack::hash(&raw));
        assert_eq!(record["commands"], effect.counts.total);
        assert_eq!(record["peak"], effect.counts.peak);
        assert_ne!(record["layers"], 0);
    }
    for group in [["lan_a", "lan_b", "lan_c"], ["dian_c", "rush_b", "rush_c"]] {
        for &id in &group[1..] {
            for key in ["commands", "peak", "layers", "points"] {
                assert_eq!(records[id][key], records[group[0]][key]);
            }
        }
    }
    for name in ["orchid", "rush"] {
        assert!(reference["continuity"][name].is_object());
    }
    validate_release_study(
        "MCFX_CLOUD_STUDY",
        [
            ("cloud", "lv71", "xing71"),
            ("orchid", "lan_a", "lan_c"),
            ("practice", "join71", "edge71"),
            ("rush", "dian_c", "rush_c"),
        ],
        if root.join("cloud/legacy/xing71-1.21.8.zip").is_file() {
            "cloud/legacy/xing71-1.21.8.zip"
        } else {
            "../../xing71-1.21.8.zip"
        },
    )
}

#[test]
fn swift72_validate_all_three_rotations_and_emission_trace() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_SWIFT_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    check_study_ledger(
        &root,
        &[
            ("swift", 16),
            ("practice", 24),
            ("rush", 24),
            ("echo", 24),
            ("reprise", 24),
            ("guard", 24),
            ("reverse", 24),
        ],
        "docs/playback-0720.json",
    )?;
    let measured: Value = serde_json::from_slice(&fs::read(root.join("cadence.json"))?)?;
    assert_eq!(measured["baseline"]["id"], "rush_c");
    assert_eq!(measured["baseline"]["frames"], 162);
    for id in [
        "yan72", "lue72", "dash72", "flick72", "pace72", "swift_a", "swift_b", "swift_c",
    ] {
        let doc = fs::read(format!("examples/{id}.mcfx.json"))?;
        let e = Effect::parse(&doc)?;
        let record = &measured["schedules"][id];
        assert_eq!(record["input"], pack::hash(&doc));
        assert_eq!(record["after"]["peak"], e.counts.peak);
        assert_eq!(record["after"]["total"], e.counts.total);
        if let Some(r) = e.cadence_report() {
            assert_eq!(record["after"]["alive"], r.after.alive);
            assert_eq!(record["before"]["alive"], r.before.alive);
            for l in &r.layers {
                assert_eq!(record["peaks"][&l.id], json!(l.peaks));
            }
        }
    }
    let expected = std::iter::once(1)
        .chain(154..=161)
        .chain(182..=189)
        .chain(250..=258)
        .chain([273])
        .collect::<Vec<_>>();
    let images = &measured["pixels"];
    for group in ["rush", "echo", "reprise"] {
        let plan: Value = serde_json::from_slice(&fs::read(root.join(group).join("plan.json"))?)?;
        assert_eq!(plan["shots"], json!(expected));
    }
    let mut unique = std::collections::BTreeSet::new();
    for f in images["frames"].as_array().unwrap() {
        let tick = f["tick"].as_u64().unwrap();
        assert!(tick != 1 && expected.contains(&tick));
        assert!(unique.insert((
            f["group"].as_str().unwrap(),
            f["id"].as_str().unwrap(),
            f["view"].as_str().unwrap(),
            tick
        )));
        assert!(f["counts"]["tailSites"].as_u64().unwrap() > 0);
    }
    assert_eq!(unique.len(), 936);
    let guard = &measured["guard"];
    let control = fs::read(root.join("guard/swift_d.mcfx.json"))?;
    assert_eq!(guard["source"], pack::hash(&control));
    let e = Effect::parse(&control)?;
    let report = e.cadence_report().unwrap();
    assert_eq!(
        (report.after.total, report.after.peak, report.after.alive),
        (4546, 42, 253)
    );
    assert_eq!(report.layers.iter().map(|l| l.borrowed).sum::<usize>(), 60);
    assert_eq!(guard["frames"].as_array().unwrap().len(), 744);
    assert_eq!(guard["calibration"].as_object().unwrap().len(), 24);
    assert_eq!(images["calibration"].as_object().unwrap().len(), 36);
    for v in images["calibration"].as_object().unwrap().values() {
        assert!(v["p90"].as_f64().unwrap() <= 2.);
    }
    let film: Value = serde_json::from_slice(&fs::read(root.join("film.json"))?)?;
    assert_eq!(
        film["mp4Sha256"],
        pack::hash(&fs::read(root.join("gallery/swift72.mp4"))?)
    );
    validate_release_study(
        "MCFX_SWIFT_STUDY",
        [
            ("swift", "lue72", "yan72"),
            ("practice", "dash72", "pace72"),
            ("rush", "swift_a", "swift_c"),
            ("echo", "swift_b", "swift_a"),
            ("reprise", "swift_c", "swift_b"),
        ],
        if root.join("swift/legacy/yan72-1.21.8.zip").is_file() {
            "swift/legacy/yan72-1.21.8.zip"
        } else {
            "../../yan72-1.21.8.zip"
        },
    )
}

#[test]
fn edge73_matches_five_capture_groups_and_two_renderers() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_EDGE_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    check_study_ledger(
        &root,
        &[
            ("edge", 16),
            ("practice", 24),
            ("rush", 24),
            ("echo", 24),
            ("reprise", 24),
        ],
        "docs/playback-0730.json",
    )?;
    check_film_pair(&root, "edge73")?;
    validate_release_study(
        "MCFX_EDGE_STUDY",
        [
            ("edge", "hua73", "hui73"),
            ("practice", "thin73", "loan73"),
            ("rush", "edge_a", "edge_c"),
            ("echo", "edge_b", "edge_a"),
            ("reprise", "edge_c", "edge_b"),
        ],
        if root.join("edge/legacy/hui73-1.21.8.zip").is_file() {
            "edge/legacy/hui73-1.21.8.zip"
        } else {
            "../../hui73-1.21.8.zip"
        },
    )
}

/// A visually different movie counts as a paired render only when the pack,
/// camera and complete playback receipts match for all ten recording passes.
fn check_film_pair(root: &Path, study: &str) -> Result<()> {
    let vanilla: Value = serde_json::from_slice(&fs::read(root.join("film.json"))?)?;
    let shader: Value = serde_json::from_slice(&fs::read(root.join("shader/film.json"))?)?;
    for key in ["sha256", "view", "aim", "fps", "ticks"] {
        assert_eq!(vanilla[key], shader[key]);
    }
    assert_eq!(vanilla["aim"], 3.15);
    assert_ne!(vanilla["mp4Sha256"], shader["mp4Sha256"]);
    // wings_film.py uses Python's json.dumps for the numeric [packets, requested] trace.
    let encoded = serde_json::to_string(&vanilla["ticks"])?.replace(',', ", ");
    let trace = pack::hash(encoded.as_bytes());
    for (movie, suffix) in [(&vanilla, ""), (&shader, "-shader")] {
        assert_eq!(
            movie["mp4Sha256"],
            pack::hash(&fs::read(
                root.join(format!("gallery/{study}{suffix}.mp4"))
            )?)
        );
        let passes = movie["passes"].as_array().unwrap();
        assert_eq!(passes.len(), 10);
        for (i, pass) in passes.iter().enumerate() {
            assert_eq!(pass["plan"]["mode"], "exact");
            assert_eq!(pass["plan"]["length"], 320);
            assert_eq!(
                pass["plan"]["shots"],
                json!((i * 32..(i + 1) * 32).collect::<Vec<_>>())
            );
            assert_eq!(pass["markers"], 320);
            assert_eq!(pass["traceSha256"], trace);
            assert_eq!(pass["deployment"]["sourceSha256"], movie["sha256"]);
            for field in ["x", "y", "z", "yaw", "pitch", "dimension", "gamemode"] {
                assert_eq!(pass["camera"][field], vanilla["passes"][0]["camera"][field]);
            }
        }
    }
    Ok(())
}

#[test]
fn leap74_matches_five_capture_groups_and_two_renderers() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_LEAP_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    check_study_ledger(
        &root,
        &[
            ("leap", 16),
            ("practice", 24),
            ("rush", 24),
            ("echo", 24),
            ("reprise", 24),
        ],
        "docs/playback-0740.json",
    )?;
    check_film_pair(&root, "leap74")?;
    validate_release_study(
        "MCFX_LEAP_STUDY",
        [
            ("leap", "yi74", "yue74"),
            ("practice", "line74", "share74"),
            ("rush", "fish_a", "fish_c"),
            ("echo", "fish_b", "fish_a"),
            ("reprise", "fish_c", "fish_b"),
        ],
        if root.join("leap/legacy/yue74-1.21.8.zip").is_file() {
            "leap/legacy/yue74-1.21.8.zip"
        } else {
            "../../yue74-1.21.8.zip"
        },
    )
}

#[test]
fn kite75_matches_five_capture_groups_and_two_renderers() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_KITE_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    let ledger = "docs/playback-0750.json";
    let fast = (154..=161)
        .chain(182..=189)
        .chain(250..=258)
        .collect::<Vec<_>>();
    check_tail_study(
        &root,
        ledger,
        "kite75",
        "0.75.0",
        ["fin_a", "fin_b", "fin_c"],
        &fast,
    )?;
    validate_release_study(
        "MCFX_KITE_STUDY",
        [
            ("leap", "silk75", "kite75"),
            ("practice", "line75", "blank75"),
            ("rush", "fin_a", "fin_c"),
            ("echo", "fin_b", "fin_a"),
            ("reprise", "fin_c", "fin_b"),
        ],
        if root.join("leap/legacy/kite75-1.21.8.zip").is_file() {
            "leap/legacy/kite75-1.21.8.zip"
        } else {
            "../../kite75-1.21.8.zip"
        },
    )
}

#[test]
fn willow76_matches_five_capture_groups_and_two_renderers() -> Result<()> {
    let Some(folder) = std::env::var_os("MCFX_WILLOW_STUDY") else {
        return Ok(());
    };
    let root = PathBuf::from(folder);
    // Four samples move from the early swings to the approach to 250.
    let fast = (154..=159)
        .chain(182..=187)
        .chain(246..=258)
        .collect::<Vec<_>>();
    check_tail_study(
        &root,
        "docs/playback-0760.json",
        "willow76",
        "0.76.0",
        ["liu_a", "liu_b", "liu_c"],
        &fast,
    )?;
    validate_release_study(
        "MCFX_WILLOW_STUDY",
        [
            ("leap", "twig76", "willow"),
            ("practice", "slow76", "lend76"),
            ("rush", "liu_a", "liu_c"),
            ("echo", "liu_b", "liu_a"),
            ("reprise", "liu_c", "liu_b"),
        ],
        if root.join("leap/legacy/willow-1.21.8.zip").is_file() {
            "leap/legacy/willow-1.21.8.zip"
        } else {
            "../../willow-1.21.8.zip"
        },
    )
}

fn check_tail_study(
    root: &std::path::Path,
    ledger: &str,
    study: &str,
    version: &str,
    fish: [&str; 3],
    fast: &[u64],
) -> Result<()> {
    check_study_ledger(
        root,
        &[
            ("leap", 16),
            ("practice", 24),
            ("rush", 24),
            ("echo", 24),
            ("reprise", 24),
        ],
        ledger,
    )?;
    check_film_pair(root, study)?;
    // Validate the two predetermined instants against all three ordered
    // rotations. A poor take must remain in the record, not disappear in
    // a cross-camera average. Quality goals are separate from trace validity.
    let record: Value = serde_json::from_slice(&fs::read(ledger)?)?;
    assert_eq!(record["version"], version);
    let data = fs::read(root.join("gallery/report.json"))?;
    assert_eq!(
        record["sourceSha256"]["gallery/report.json"],
        pack::hash(&data)
    );
    let report: Value = serde_json::from_slice(&data)?;
    let pixels = &report["pixels"];
    assert_eq!(pixels["method"]["fast"], json!(fast));
    for id in fish {
        let mut vanished = 0;
        let mut worst = [0_f64; 2];
        let mut seen = std::collections::BTreeSet::new();
        for row in pixels["frames"].as_array().unwrap() {
            let tick = row["tick"].as_u64().unwrap();
            if row["id"] != id || row["view"] != "detail" || !fast.contains(&tick) {
                continue;
            }
            let group = row["group"].as_str().unwrap();
            assert!(matches!(group, "rush" | "echo" | "reprise") && seen.insert((group, tick)));
            let arc = &row["arcs"]["tail_high"];
            if arc["missing"] == 255 {
                vanished += 1;
            }
            for (index, instant) in [250, 258].into_iter().enumerate() {
                if tick == instant {
                    worst[index] = worst[index].max(arc["longestPx"].as_f64().unwrap());
                }
            }
        }
        assert_eq!(seen.len(), fast.len() * 3);
        let summary = &pixels["fast"][id];
        assert_eq!(summary["vanished"], vanished);
        assert_eq!(summary["critical"]["250"], worst[0]);
        assert_eq!(summary["critical"]["258"], worst[1]);
    }
    Ok(())
}
