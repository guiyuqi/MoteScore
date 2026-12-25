//! Motion is sampled before LOD. Equivalence is asserted on the emitted world
//! positions as well as the Studio diagnostic stream.
use anyhow::Result;
use mcfx::effect::{
    Effect, LayerMap, MotionSample,
    skeleton::{Skeleton, plume::*},
};
use serde_json::{Value, json};
fn doc(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap()).unwrap()
}
fn rig(v: &Value) -> Skeleton {
    serde_json::from_value(v["emitters"][0]["source"]["settings"].clone()).unwrap()
}
fn compile(v: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(v)?)
}
fn miniature(track: Value) -> Value {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"flight","timeline":{"duration_ticks":6,"loop":false},
        "motion":{"kind":"polyline","points":[[0,0,0],[10,0,0]],"ping_pong":false},
        "emitters":[{"id":"rig","enabled":true,"schedule":{"type":"repeating","start_tick":0,"end_tick":6,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":1}}},
        "source":{"type":"generator","kind":"skeleton","settings":{"views":[false,false,false],"gap":0.2,
        "joints":[{"pivot":[0,0,0],"gain":1,"poses":[{"tick":0,"angle":[0,0,0]},{"tick":1,"angle":[0,0,90]}]},{"pivot":[2,0,0],"gain":1,"parent":0}],
        "points":[{"at":[0,0,0],"joint":0,"weight":1,"color":[1,0,0],"grain":1},{"at":[3,0,0],"joint":1,"weight":1,"color":[0,1,0],"grain":1}],
        "actions":[],"edges":[{"ends":[0,1],"samples":1}],
        "plume":{"budget":12,"memory":4,"smart":false,"tracks":[track]}}}}]})
}
fn near(a: [f64; 3], b: [f64; 3]) {
    assert!(
        a.into_iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-7),
        "{a:?} vs {b:?}"
    );
}
#[test]
fn release_inherits_rotation_and_path_once() -> Result<()> {
    let e = compile(&miniature(
        json!({"mode":"release","route":[0,1],"u":0.5,"offset":[1,0,0],"inherit":1,"vector":[0,0,0],"gravity":0.25,"spread":0,"life":3,"drive":"marker","markers":[1],"quota":1}),
    ))?;
    let signal = |t| &e.accents("rig", t).unwrap().signals[0];
    near(signal(0).sample.position, [2., 0., 0.]);
    near(signal(1).sample.position, [2., 2., 0.]);
    near(signal(1).sample.velocity, [0., 2., 0.]);
    assert!((signal(1).sample.spin - 90.).abs() < 1e-6);
    for (t, p) in [(3, [2., 5.5, 0.]), (1, [2., 2., 0.]), (2, [2., 3.875, 0.])] {
        near(e.frame(t)?.last().unwrap().position, p);
        assert_eq!(signal(t).emitted, 1);
    }
    assert_eq!(signal(4).emitted, 0);
    Ok(())
}
#[test]
fn thresholds_turn_contact_markers_and_duplicates() {
    let map = LayerMap::rotation([0.; 3]);
    let sample = |v, prev| MotionSample::at(map, v, prev);
    let a = sample([0., 1., 0.], None);
    let b = sample([0., 0., 0.], Some(&a));
    let c = sample([1., 0., 0.], Some(&b));
    let mut t = Track {
        drive: Drive::Contact,
        threshold: 0.,
        ..Default::default()
    };
    assert!(t.fires(1, &b, Some(&a)) && !t.fires(2, &c, Some(&b)));
    t.drive = Drive::Turn;
    t.threshold = 89.;
    assert!(t.fires(2, &c, Some(&b)));
    t.drive = Drive::Spin;
    assert!(!t.fires(2, &c, Some(&b)));
    t.drive = Drive::Speed;
    t.threshold = 0.1;
    assert!(t.fires(2, &c, Some(&b)) && !t.fires(0, &a, None));
    t.drive = Drive::Marker;
    t.markers = vec![1, 2];
    t.end = Some(2);
    assert!(!t.fires(2, &c, Some(&b)));
    for bad in [
        json!({"route":[3]}),
        json!({"route":[]}),
        json!({"markers":[1,1]}),
        json!({"life":129}),
        json!({"interval":0}),
        json!({"color":[1,-0.1,0]}),
        json!({"end":9}),
        json!({"quota":33}),
        json!({"motif":{"id":"x","frames":[]}}),
    ] {
        assert!(compile(&miniature(bad.clone())).is_err(), "{bad}");
    }
}
#[test]
fn unchanged_motion_under_budget_density_and_projection_edits() -> Result<()> {
    let mut src = doc("liuyu");
    let original = compile(&src)?;
    let layer = &mut src["emitters"][0];
    layer["density"] = json!({"const":0.6});
    let rig = &mut layer["source"]["settings"];
    rig["plume"]["budget"] = json!(30);
    rig["plume"]["smart"] = json!(false);
    rig["gap"] = json!(0.7);
    rig["views"] = json!([false, false, false]);
    for edge in rig["edges"].as_array_mut().unwrap() {
        edge["samples"] = json!(0);
    }
    let small = compile(&src)?;
    for t in 0..240 {
        assert!(small.frame(t)?.len() <= 30);
        let (a, b) = (
            original.accents("skeleton_1", t).unwrap(),
            small.accents("skeleton_1", t).unwrap(),
        );
        for (x, y) in a.signals.iter().zip(&b.signals) {
            assert_eq!(x.sample.position, y.sample.position);
            assert_eq!(x.sample.velocity, y.sample.velocity);
            assert_eq!(x.fired, y.fired);
        }
    }
    Ok(())
}
#[test]
fn mirror_retarget_and_removal_repair_bindings() -> Result<()> {
    let mut a = rig(&doc("liuyu"));
    let b = rig(&doc("suling"));
    let p = a.plume.as_ref().unwrap();
    assert_eq!(p.tracks[2].mirrored(&a)?.route, [28]);
    let copied = p.transfer(&a, &b, None)?;
    assert_eq!(copied.tracks[2].route, [11]);
    assert_eq!(copied.tracks[3].route, [20]);
    copied.validate(&b, 240)?;
    a.remove_point(0);
    a.validate(240)?;
    assert_eq!(a.plume.as_ref().unwrap().tracks[2].route, [12]);
    a.remove_point(12);
    a.validate(240)?;
    assert_eq!(a.plume.as_ref().unwrap().tracks.len(), 5);
    Ok(())
}

#[test]
fn every_preview_frame_matches_the_bill_and_old_rigs_are_intact() -> Result<()> {
    for (id, old, peak, d) in [
        ("luoyu", "luan", 91, 240),
        ("yiling", "suling", 26, 240),
        ("tuzhu_a", "whelp", 97, 260),
        ("tuzhu_b", "whelp", 97, 260),
        ("tuzhu", "whelp", 97, 260),
        ("liuyu", "luan", 91, 240),
        ("yihen", "suling", 26, 240),
        ("orb_a", "whelp", 97, 260),
        ("orb_b", "whelp", 97, 260),
        ("orb", "whelp", 97, 260),
    ] {
        let data = doc(id);
        let e = compile(&data)?;
        let mut body = rig(&data);
        body.plume = None;
        assert_eq!(body, rig(&doc(old)));
        let mut total = 0;
        let mut effects = 0;
        let mut heat = [0usize; 3];
        let profile = e.load_profile().unwrap();
        let mut per = vec![0; rig(&data).plume.as_ref().map_or(0, |p| p.tracks.len())];
        for t in 0..d {
            let row = e.frame(t)?;
            assert!(row.len() <= peak);
            assert_eq!(profile[t as usize].commands, row.len() as u64);
            assert_eq!(profile[t as usize].requested, row.len() as u64);
            if let Some(r) = e.accents("skeleton_1", t) {
                assert_eq!(r.body + r.accents, row.len());
                effects += r.accents;
                for (a, v) in heat.iter_mut().zip(r.overlaps) {
                    *a += v;
                }
                for (j, v) in r.signals.iter().enumerate() {
                    per[j] += v.emitted;
                }
            }
            total += row.len();
        }
        eprintln!("{id} total={total} accents={effects} tracks={per:?} overdraw={heat:?}");
        assert_eq!(e.counts.total, total);
        assert_eq!(e.counts.peak, peak);
        if id != "orb_a" {
            assert!(effects > 0);
        }
        if let Some(p) = rig(&data).plume {
            for (i, a) in p.tracks.iter().enumerate() {
                if a.mode != Follow::Paint {
                    assert!(per[i] > 0, "{id} track {i} was never visible")
                }
            }
        }
    }
    Ok(())
}
#[test]
fn only_the_scheduler_changes_in_the_dragon_pair_and_lod_cannot_change_events() -> Result<()> {
    use mcfx::quality::{Band, Mode, Policy, Quality};
    let (mut b, c) = (doc("orb_b"), doc("orb"));
    for key in ["label", "id"] {
        b[key] = c[key].clone();
    }
    let mut fixed = compile(&b)?;
    b["emitters"][0]["source"]["settings"]["plume"]["smart"] = json!(true);
    assert!(b == c);
    let smart = compile(&c)?;
    assert!(smart.counts.total < fixed.counts.total);
    let policy = Policy {
        mode: Mode::Enforce,
        quality: Quality::Economy,
        ..Policy::default()
    };
    fixed.set_output(&policy, Band::Far)?;
    assert!(fixed.frame(121)?.len() < 97);
    let mut cover = [0; 2];
    for t in 0..260 {
        let rows = [&fixed, &smart].map(|e| e.accents("skeleton_1", t).unwrap());
        for (o, r) in cover.iter_mut().zip(rows) {
            *o += r.overlaps[0];
        }
        for (x, y) in rows[0].signals.iter().zip(&rows[1].signals) {
            assert_eq!(x.fired, y.fired);
            assert_eq!(x.sample.position, y.sample.position);
        }
        assert!(rows[1].signals[0].emitted >= 1);
    }
    assert!(cover[1] < cover[0]);
    Ok(())
}
#[test]
fn material_paint_spans_subdivisions_and_motif_is_a_frozen_value() -> Result<()> {
    let mut source = miniature(
        json!({"points":true,"route":[0,1],"mode":"paint","period":4,"width":0.2,"fade":[0,0,0],"color":[1,1,1]}),
    );
    let e = compile(&source)?;
    let row = e.frame(2)?;
    assert!(row[2].dust.color[0] > 0.99 && row[1].dust.color[0] < 0.3);
    let snap = Motif::capture(&serde_json::to_vec(&source)?, 2)?;
    assert_eq!(snap.frames[2].len(), 2);
    source["emitters"][0]["source"]["settings"]["plume"]["tracks"][0] =
        json!({"motif":snap,"mode":"locked","route":[1],"quota":2});
    let baked = compile(&source)?;
    assert_eq!(baked.accents("rig", 2).unwrap().accents, 2);
    Ok(())
}

#[test]
fn feather56_release_freezes_launch_frame_but_keeps_source_phase() -> Result<()> {
    let mut v = doc("luoyu");
    let a = &mut v["emitters"][0]["source"]["settings"]["plume"]["tracks"][2];
    a["drive"] = json!("marker");
    a["markers"] = json!([95, 110, 127]);
    let x = &mut a["instance"];
    x["rate"] = json!(0.5);
    x["phase"] = json!(5);
    x["bindings"] = json!([]);
    x["wind"] = json!([0.01, 0., 0.]);
    x["sway"] = json!(0);
    let track = rig(&v).plume.unwrap().tracks.remove(2);
    let e = compile(&v)?;
    let sig = |t| &e.accents("skeleton_1", t).unwrap().signals[2];
    let pose = |t| sig(t).pose.unwrap();
    assert!(!pose(81).visible);
    assert_eq!(pose(109).released, None);
    let first = sig(110).sample;
    let vel = first.basis.vector(track.vector);
    for k in 0..track.life {
        let p = pose(110 + k);
        assert!(p.visible);
        assert_eq!(p.released, Some(110));
        assert_eq!(p.source_tick, (5 + (110 + k - track.start) / 2) % 17);
        let t = f64::from(k);
        near(
            p.center,
            std::array::from_fn(|j| {
                first.position[j]
                    + (first.velocity[j] * track.inherit + vel[j]) * t
                    + 0.5 * t * t * [0.01, -track.gravity, 0.][j]
            }),
        );
    }
    assert!(!pose(110 + track.life).visible);
    assert!(pose(110 + track.life - 1).grain < pose(110).grain);
    Ok(())
}

#[test]
fn feather56_response_ranges_clamp_and_bad_dependencies_fail_closed() -> Result<()> {
    let curve = Response {
        range: [-1., 1.],
        knee: 0.25,
        values: [2., 0., 4.],
        ..Default::default()
    };
    assert_eq!(
        [-2., -0.75, -0.5, 0.25, 9.].map(|v| curve.eval(v)),
        [2., 1., 0., 2., 4.]
    );
    let mut v = doc("yiling");
    let path = "/emitters/0/source/settings/plume/tracks/0/instance";
    for (key, bad) in [
        ("bindings", json!([curve, curve])),
        ("depart", json!(0)),
        ("trail", json!(25)),
        ("pattern", json!({"linked":false,"source":doc("luoyu")})),
        ("pattern", json!({"linked":false,"source":doc("starlet")})),
    ] {
        let mut u = v.clone();
        u.pointer_mut(path).unwrap()[key] = bad;
        assert!(compile(&u).is_err(), "{key}");
    }
    let p = &mut v.pointer_mut(path).unwrap()["pattern"];
    p["linked"] = json!(true);
    p["source"]["id"] = json!("yiling");
    assert!(compile(&v).is_err());
    Ok(())
}

#[test]
fn feather56_three_versions_share_original_motion_and_budget() -> Result<()> {
    let mut a = doc("tuzhu_a");
    let mut b = doc("tuzhu_b");
    let c = doc("tuzhu");
    let orb = doc("orb");
    for k in ["id", "label"] {
        a[k] = orb[k].clone();
        b[k] = c[k].clone();
    }
    assert!(a == orb);
    let fixed = compile(&b)?;
    b["emitters"][0]["source"]["settings"]["plume"]["smart"] = json!(true);
    assert!(b == c);
    let smart = compile(&c)?;
    assert_eq!(
        [
            compile(&a)?.counts.total,
            fixed.counts.total,
            smart.counts.total
        ],
        [18017, 25220, 18229]
    );
    for t in 0..260 {
        let [x, y] =
            [&fixed, &smart].map(|e| e.accents("skeleton_1", t).unwrap().signals[0].pose.unwrap());
        assert_eq!(x.released, (t >= 114).then_some(114));
        assert_eq!(
            (x.center, x.source_tick, x.released, x.visible),
            (y.center, y.source_tick, y.released, y.visible)
        );
    }
    Ok(())
}

#[test]
fn feather56_shared_source_preflight_and_safe_asset_round_trip() -> Result<()> {
    use mcfx::project::{MountAsset, Project};
    use std::fs;
    let root = std::env::temp_dir().join(format!(
        "mount56-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src/demo"))?;
    fs::write(
        root.join("project.json"),
        r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
    )?;
    fs::write(
        root.join("src/demo/pack.mcmeta"),
        r#"{"pack":{"pack_format":81}}"#,
    )?;
    let mut p = Project::open(&root)?;
    let mut v = doc("luoyu");
    let tr = &mut v["emitters"][0]["source"]["settings"]["plume"]["tracks"];
    for j in 2..5 {
        tr[j]["instance"]["pattern"]["linked"] = json!(true);
    }
    let mut child = tr[2]["instance"]["pattern"]["source"].clone();
    let original = serde_json::to_vec(&child)?;
    let bytes = serde_json::to_vec(&v)?;
    assert!(p.save("luoyu", &bytes, None).is_err());
    p.save("goldwing", &original, None)?;
    p.save("luoyu", &bytes, None)?;
    assert_eq!(p.pattern_users("goldwing")?, ["luoyu"]);
    child["label"] = json!("新羽");
    let effects = p.pattern_impact("goldwing", &child)?;
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].peak, [91; 2]);
    assert_eq!(effects[0].total, [18167; 2]);
    assert_eq!(p.raw_effect("goldwing")?, original);
    let updated = serde_json::to_vec(&child)?;
    p.save("goldwing", &updated, Some(&original))?;
    let resolved: Value = serde_json::from_slice(&p.read("luoyu")?)?;
    for j in 2..5 {
        assert!(
            resolved["emitters"][0]["source"]["settings"]["plume"]["tracks"][j]["instance"]["pattern"]
                ["source"]
                == child
        );
    }
    let mut nested = doc("yiling");
    nested["id"] = json!("goldwing");
    assert!(
        p.save("goldwing", &serde_json::to_vec(&nested)?, Some(&updated))
            .is_err()
    );
    assert!(p.save("goldwing", &original, Some(&original)).is_err());
    assert_eq!(p.raw_effect("goldwing")?, updated);
    let asset = MountAsset::capture("wings", "金色飞羽", &rig(&resolved), 240)?;
    asset.save_new(&root)?;
    assert!(asset.save_new(&root).is_err());
    assert_eq!(MountAsset::list(&root)?, ["wings"]);
    assert!(MountAsset::open(&root, "wings")? == asset);
    let target = rig(&doc("suling"));
    let copy = asset
        .rig
        .plume
        .as_ref()
        .unwrap()
        .transfer(&asset.rig, &target, None)?;
    copy.validate(&target, 240)?;
    assert_eq!(copy.tracks[2].instance.as_ref().unwrap().depart, Some(108));
    fs::remove_dir_all(root)?;
    Ok(())
}
