use mcfx::effect::skeleton::{animation::*, *};
use mcfx::project::PoseAsset;
use serde_json::json;
fn chain() -> Skeleton {
    let mut s:Skeleton=serde_json::from_value(json!({"joints":[],"points":[],"edges":[],"actions":[],"views":[false,false,false],"gap":0.1})).unwrap();
    for i in 0usize..3 {
        let p = [i as f64, 0., 0.];
        s.joints.push(Joint {
            pivot: p,
            parent: i.checked_sub(1),
            gain: 1.,
            bias: [0.; 3],
            poses: vec![],
        });
        s.points.push(Point {
            weights: vec![],
            at: p,
            joint: i,
            weight: 1.,
            color: [1.; 3],
            grain: 1.,
            pin: true,
        });
    }
    s
}
fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}
#[test]
fn rotation_curve_and_turns() {
    let mut keys = [Key::new(0, [170., 0., 0.]), Key::new(10, [-170., 0., 0.])];
    assert_eq!(sample(&keys, 5., true)[0], 180.);
    keys[0].turns[0] = 1;
    assert_eq!(sample(&keys, 5., true)[0], 360.);
    keys[0].ease = Ease::Step;
    assert_eq!(sample(&keys, 9.999, true)[0], 170.);
    assert_eq!(sample(&keys, 10., true)[0], -170.);
    let a = rotate([0., 0., 90.], [1., 0., 0.], 60., true);
    let b = rotate([0., 0., 90.], [1., 0., 0.], 60., false);
    assert!(dist(a, b) > 1.);
}
fn compare(s: &Skeleton, d: u32) {
    let baked = s.bake_fk(d).unwrap();
    for t in (0..d).rev() {
        let (x, y) = (s.frame(t), baked.frame(t));
        for (i, (a, b)) in x
            .pivots
            .iter()
            .chain(&x.dots)
            .zip(y.pivots.iter().chain(&y.dots))
            .enumerate()
        {
            assert!(dist(*a, *b) < 1e-7, "t {t} #{i} {a:?} != {b:?}");
        }
    }
}
#[test]
fn lock_pole_weights_and_bake() {
    let mut s = chain();
    let a = s.edit_animation();
    a.take.offset = vec![Key::new(0, [0.; 3]), Key::new(10, [0., 0.3, 0.])];
    let mut target = Target::new(Kind::Lock, 0, 2, 0, 11, [1., 0., 0.]);
    target.pole = Some([0., 2., 0.]);
    a.take.targets.push(target);
    assert!(s.frame(0).pivots[1][1] > 0.8);
    assert!(s.analyze_poses(11).unwrap().drift.0 < 1e-9);
    compare(&s, 11);
    s.edit_animation().take.targets[0].pole = Some([0., -1., 0.]);
    assert!(s.frame(0).pivots[1][1] < -0.8);
    s.edit_animation().take.targets[0].weight = 0.;
    assert_eq!(s.frame(0).pivots[2], [2., 0., 0.]);
    s.edit_animation().take.targets[0].tip = 42;
    assert!(s.validate(11).is_err());
}
#[test]
fn path_ik_to_local_fk_every_tick() {
    let d: serde_json::Value =
        serde_json::from_slice(include_bytes!("../examples/coil.mcfx.json")).unwrap();
    let s: Skeleton =
        serde_json::from_value(d["emitters"][0]["source"]["settings"].clone()).unwrap();
    compare(&s, 260)
}
#[test]
fn pose_asset_round_trip() {
    let mut s = chain();
    let a = s.edit_animation();
    a.take.tracks[0] = vec![Key::new(0, [0.; 3]), Key::new(10, [0., 0., 90.])];
    let asset = PoseAsset {
        format: "mcfx-motion-v1".into(),
        id: "look".into(),
        label: "回望".into(),
        motion: s.motion(11).unwrap(),
    };
    let path = std::env::temp_dir().join(format!("mcfx-pose53-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    asset.save(&path, None).unwrap();
    assert!(asset.save(&path, None).is_err());
    assert_eq!(asset, PoseAsset::open(&path, "look").unwrap());
    assert!(PoseAsset::open(&path, "../look").is_err());
    let mut inst = Instance::new("倒放", asset.motion, 2, 13);
    inst.reverse = true;
    let mut r = chain();
    r.edit_animation().clips.push(inst);
    r.validate(13).unwrap();
    assert!(dist(r.frame(2).pivots[2], [0., 2., 0.]) < 1e-8);
    assert_eq!(r.frame(12).pivots[2], [2., 0., 0.]);
    r.edit_animation().parts[1].id = "foo".into();
    assert!(r.validate(13).is_err());
    std::fs::remove_dir_all(path).unwrap()
}
fn sample_rig(id: &str) -> (Skeleton, u32) {
    let d: serde_json::Value =
        serde_json::from_slice(&std::fs::read(format!("examples/{id}.mcfx.json")).unwrap())
            .unwrap();
    (
        serde_json::from_value(d["emitters"][0]["source"]["settings"].clone()).unwrap(),
        d["timeline"]["duration_ticks"].as_u64().unwrap() as u32,
    )
}
#[test]
fn pose53_art_budget_and_continuity() {
    for (name, n) in [
        ("crane", 91),
        ("egret", 26),
        ("glanceb", 97),
        ("glance", 97),
    ] {
        let (s, d) = sample_rig(name);
        let stats = s.analyze_poses(d).unwrap();
        eprintln!("{name} {stats:?}");
        let mut max = (0., 0, 0);
        for t in 1..d {
            let f = s.frame(t);
            let last = s.frame(t - 1);
            for (k, (&a, &b)) in f.dots.iter().zip(last.dots.iter()).enumerate() {
                let v = dist(a, b);
                if v > max.0 {
                    max = (v, t, k)
                }
            }
        }
        eprintln!("{name} max dot {max:?}");
        assert_eq!(s.count(), n);
        if d == 240 {
            assert!(stats.drift.0 < 0.001)
        }
        compare(&s, d);
    }
    let (s, _) = sample_rig("crane");
    let (p, _) = sample_rig("egret");
    assert_eq!(s.animation, p.animation);
    let (a, _) = sample_rig("coil");
    let (mut b, _) = sample_rig("glanceb");
    let (mut c, _) = sample_rig("glance");
    c.edit_animation().take.targets.clear();
    assert_eq!(b, c);
    b.animation = None;
    assert_eq!(a, b);
}
#[test]
fn linked_and_detached_motion_resolve_independently() {
    use std::fs;
    let temp = std::env::temp_dir().join(format!("mcfx-linked-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let project = (|| -> anyhow::Result<()> {
        fs::create_dir_all(temp.join("src/demo"))?;
        fs::write(temp.join("project.json"),br#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#)?;
        fs::write(
            temp.join("src/demo/pack.mcmeta"),
            br#"{"pack":{"pack_format":81}}"#,
        )?;
        let mut doc: serde_json::Value =
            serde_json::from_slice(include_bytes!("../examples/crane.mcfx.json"))?;
        let mut s: Skeleton =
            serde_json::from_value(doc["emitters"][0]["source"]["settings"].clone())?;
        let asset = PoseAsset {
            format: "mcfx-motion-v1".into(),
            id: "flight".into(),
            label: "起飞".into(),
            motion: s.motion(240)?,
        };
        asset.save(&temp, None)?;
        let mut c = Instance::new("起飞", asset.motion.clone(), 0, 240);
        s.edit_animation().clips.push(c.clone());
        c.source = Some(asset.id.clone());
        s.edit_animation().clips.push(c);
        doc["emitters"][0]["source"]["settings"] = json!(s);
        let p = mcfx::project::Project::open(&temp)?;
        let bytes = serde_json::to_vec(&doc)?;
        let mut next = asset.clone();
        next.motion.take.tracks[0][0].value[0] += 9.;
        next.save(&temp, Some(&asset))?;
        assert!(asset.save(&temp, Some(&asset)).is_err());
        let resolved: serde_json::Value =
            serde_json::from_slice(&p.resolve_behaviors(bytes.clone())?)?;
        let refs = &resolved["emitters"][0]["source"]["settings"]["animation"]["clips"];
        assert_eq!(refs[0]["motion"], json!(asset.motion));
        assert_eq!(refs[1]["motion"], json!(next.motion));
        fs::remove_file(temp.join("content/mcfx-actions/flight.motion.json"))?;
        assert!(p.resolve_behaviors(bytes.clone()).is_err());
        mcfx::effect::Effect::parse(&bytes)?;
        Ok(())
    })();
    fs::remove_dir_all(temp).unwrap();
    project.unwrap();
}

#[test]
fn transition_compares_real_motion_and_preserves_masks_and_short_clips() {
    let mut a = chain();
    a.edit_animation().take.tracks[0] = vec![Key::new(0, [0., 0., 90.])];
    a.edit_animation().take.offset = vec![Key::new(0, [1., 0., 0.])];
    let mut s = chain();
    let mut clip = Instance::new("抬起", a.motion(41).unwrap(), 5, 51);
    clip.repeat = true;
    clip.reverse = true;
    clip.speed = 2.;
    assert_eq!(clip.clock(26), Some((39., 1.)));
    assert_eq!(clip.clock(46), None);
    s.edit_animation().clips.push(clip);
    let (enter, exit) = s.suggest_transition(0, 51).unwrap();
    assert!((2..=16).contains(&enter) && (2..=16).contains(&exit));
    let before = s.analyze_poses(51).unwrap();
    let c = &mut s.edit_animation().clips[0];
    c.fade_in = enter;
    c.fade_out = exit;
    let after = s.analyze_poses(51).unwrap();
    assert!(after.angular.0 < before.angular.0 * 0.35 && after.jump.0 < before.jump.0 * 0.35);
    assert_eq!(s.frame(25).pivots[0], [1., 0., 0.]);
    s.edit_animation().clips[0].mask.push(1);
    assert_eq!(s.suggest_transition(0, 51).unwrap(), (0, 0));
    assert_eq!(s.frame(25).pivots[0], [0.; 3]);
    let c = &mut s.edit_animation().clips[0];
    c.mask.clear();
    c.end = c.start + 1;
    assert_eq!(s.suggest_transition(0, 51).unwrap(), (0, 0));
    assert!(s.suggest_transition(1, 51).is_err());
}
