//! Cross-rig tests deliberately use the archived 0.53 sources as inputs.
use mcfx::{
    effect::skeleton::{
        animation::*,
        retarget::{Mapping, Mode as Pass},
        *,
    },
    project::{MapAsset, RigAsset},
};
use serde_json::Value;
use std::{fs, path::Path};

fn read(id: &str) -> Skeleton {
    let mut doc: Value =
        serde_json::from_slice(&fs::read(format!("examples/{id}.mcfx.json")).unwrap()).unwrap();
    serde_json::from_value(doc["emitters"][0]["source"]["settings"].take()).unwrap()
}
fn rest(s: &Skeleton) -> Skeleton {
    let mut target = s.clone();
    target.edit_animation().take = Animation::empty(s.joints.len()).take;
    target
}
fn dist(x: [f64; 3], y: [f64; 3]) -> f64 {
    x.into_iter()
        .zip(y)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt()
}
#[test]
fn bird_flight_retargets_to_two_skins_at_original_cost() {
    let source = read("crane");
    let m = source.motion(240).unwrap();
    for (name, n) in [("luan", 91), ("suling", 26)] {
        let r = read(name);
        let base = rest(&r);
        let map = Mapping::auto(&m, &base).unwrap();
        assert_eq!(r.count(), n);
        assert_eq!(map.coverage(), (21, 17, 2));
        assert!((map.root_scale - 0.84).abs() < 1e-8);
        assert!(
            map.rows[7].drivers[0].joint == 7 && (map.rows[7].drivers[0].weight - 0.5).abs() < 1e-8
        );
        let attached = map.transfer(&m, &base, 240, Pass::Protect).unwrap();
        assert_eq!(attached, r);
        let check = map.review(&m, &r, 240).unwrap();
        eprintln!("{name} {check:?}");
        let plain = map.transfer(&m, &base, 240, Pass::Direct).unwrap();
        let fit = map.transfer(&m, &base, 240, Pass::Fit).unwrap();
        let drift = |s: &Skeleton| {
            map.review_against(&m, &source, s, 240)
                .unwrap()
                .contact
                .unwrap()
                .0
        };
        eprintln!("A/B/C {} {} {}", drift(&plain), drift(&fit), drift(&r));
        assert!(drift(&fit) > drift(&r));
        assert!(check.motion.drift.0 < 0.002);
        assert!(check.motion.miss.0 < 0.05);
        assert_eq!(r.animation.as_ref().unwrap().take.targets.len(), 4);
        assert!(
            r.animation
                .as_ref()
                .unwrap()
                .take
                .tracks
                .iter()
                .map(Vec::len)
                .sum::<usize>()
                < 240 * 10
        );
        for t in 0..240 {
            assert_eq!(r.frame(t).dots.len(), n);
        }
    }
}
#[test]
fn dragon_resampling_conserves_bend_and_only_c_inherits_targets() {
    let source = read("glance");
    let m = source.motion(260).unwrap();
    let target = rest(&read("whelp"));
    let map = Mapping::auto(&m, &target).unwrap();
    assert_eq!(map.coverage(), (10, 15, 0));
    for i in 1..=12 {
        let sum = map
            .rows
            .iter()
            .flat_map(|r| &r.drivers)
            .filter(|e| e.joint == i)
            .map(|e| e.weight)
            .sum::<f64>();
        assert!((sum - 1.).abs() < 1e-9);
    }
    for (id, pass) in [
        ("whelp_a", Pass::Direct),
        ("whelp_b", Pass::Fit),
        ("whelp", Pass::Protect),
    ] {
        let r = map.transfer(&m, &target, 260, pass).unwrap();
        assert_eq!(r, read(id));
        assert_eq!(r.count(), 97);
        assert_eq!(r.performance.as_ref().unwrap().spine.len(), 8);
        eprintln!("{id} {:?}", map.review(&m, &r, 260).unwrap());
    }
    let mut c = read("whelp");
    let b = read("whelp_b");
    assert_ne!(read("whelp_a").frame(121).pivots, b.frame(121).pivots);
    assert_ne!(b.frame(121).pivots, c.frame(121).pivots);
    assert_eq!(c.edit_animation().take.targets.len(), 2);
    c.edit_animation().take.targets.clear();
    assert_eq!(c, b);
}
#[test]
fn compatible_identity_and_legacy_reference() {
    let s = read("crane");
    let mut m = s.motion(240).unwrap();
    m.reference = None;
    assert!(Mapping::auto(&m, &s).is_err());
    assert!(m.attach_reference(&read("luan")).is_err());
    m.attach_reference(&s).unwrap();
    let map = Mapping::auto(&m, &s).unwrap();
    assert_eq!(map.coverage(), (17, 17, 0));
    let out = map.transfer(&m, &rest(&s), 240, Pass::Protect).unwrap();
    for t in [0, 46, 78, 96, 120, 180, 239] {
        for (a, b) in s.frame(t).dots.into_iter().zip(out.frame(t).dots) {
            assert!(dist(a, b) < 1e-7, "{t} {a:?} {b:?}");
        }
    }
    let mut stale = s.clone();
    stale.joints[7].pivot[1] += 0.12;
    assert!(map.transfer(&m, &stale, 240, Pass::Fit).is_err());
    let mut corrupt = m;
    corrupt.reference.as_mut().unwrap()[2].id = "other".into();
    assert!(corrupt.validate().is_err());
}
#[test]
fn manual_links_mirror_mask_and_bad_contact() {
    let m = read("crane").motion(240).unwrap();
    let s = rest(&read("suling"));
    let mut map = Mapping::auto(&m, &s).unwrap();
    map.pair(5, 8, true).unwrap();
    assert_eq!(map.rows[15].drivers[0].joint, 11);
    assert!(map.distribute([5, 3], [5, 8]).is_err());
    assert!(map.distribute([0, 64], [5, 8]).is_err());
    map.distribute([5, 7], [5, 8]).unwrap();
    map.rows[11] = Default::default();
    assert!(map.unmapped_goals(&m) > 0);
    assert!(map.transfer(&m, &s, 240, Pass::Protect).is_err());
    assert!(map.transfer(&m, &s, 240, Pass::Fit).is_ok());
    assert!(map.transfer(&m, &s, 239, Pass::Fit).is_err());
    map.rows[5].drivers[0].weight = 1.4;
    assert!(map.validate().is_err());
}
#[test]
fn split_turn_stays_at_the_end_of_its_arc() {
    let mut r = rest(&read("crane"));
    let mut start = Key::new(0, [0.; 3]);
    start.turns[2] = 1;
    r.edit_animation().take.tracks[7] = vec![start, Key::new(80, [0.; 3]), Key::new(95, [0.; 3])];
    let m = r.motion(100).unwrap();
    let dest = rest(&read("luan"));
    let mut map = Mapping::auto(&m, &dest).unwrap();
    map.strength = 0.5;
    let out = map.transfer(&m, &dest, 100, Pass::Fit).unwrap();
    let track = &out.animation.as_ref().unwrap().take.tracks[7];
    let end = sample(track, 99., true);
    assert!(end[2].abs() > 75.);
    assert!(dist(end, sample(track, 80., true)) < 0.06);
}
#[test]
fn sparse_skin_is_normalized_and_drives_dots_and_edges() {
    let mut r = read("luan");
    r.bind_segments(0.2);
    r.validate(240).unwrap();
    r.paint_weight(10, 2, 0.61);
    assert!(
        (r.influences(10)
            .iter()
            .find(|w| w.joint == 2)
            .unwrap()
            .weight
            - 0.61)
            .abs()
            < 1e-8
    );
    let was = r.frame(112);
    r.paint_weight(10, 4, 1.);
    let new = r.frame(112);
    assert_ne!(was.dots[10], new.dots[10]);
    assert_ne!(was.dots[r.points.len()..], new.dots[r.points.len()..]);
    r.paint_weight(10, 5, 1.);
    assert!(r.mirror_weights(true, 0.01) >= 10);
    assert_eq!(r.points[25].joint, 12);
    r.blur_weights(&[10, 11, 12, 13], 0.8);
    r.remove_joint(7);
    for p in &r.points {
        assert!((1..=4).contains(&p.weights.len()));
        assert!((p.weights.iter().map(|w| w.weight).sum::<f64>() - 1.).abs() < 1e-6);
    }
    r.validate(240).unwrap();
    let duplicate = r.points[0].weights[0];
    r.points[0].weights.push(duplicate);
    assert!(r.validate(240).is_err());
}
#[test]
fn project_template_roundtrip_and_safe_swaps() {
    let path = std::env::temp_dir().join(format!("mcfx-rig54-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let mut s = read("luan");
    for id in ["luan", "suling", "whelp"] {
        let data = read(id);
        let bytes = fs::read(Path::new("examples/rigs").join(format!("{id}.rig.json"))).unwrap();
        let a: RigAsset = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(a, RigAsset::capture(id, &a.label, &data));
        a.save_new(&path).unwrap();
        assert!(a.save_new(&path).is_err());
        assert_eq!(RigAsset::open(&path, id).unwrap(), a);
        let b: MapAsset =
            serde_json::from_slice(&fs::read(format!("examples/rigs/{id}.map.json")).unwrap())
                .unwrap();
        b.save_new(&path).unwrap();
        assert_eq!(MapAsset::open(&path, id).unwrap(), b);
        if id == "suling" {
            a.replace_skin(&mut s, 240).unwrap();
            assert_eq!(s, data);
        }
        if id == "whelp" {
            assert!(a.replace_skin(&mut s, 240).is_err());
        }
    }
    assert_eq!(RigAsset::list(&path).unwrap().len(), 3);
    assert!(MapAsset::open(&path, "../luan").is_err());
    fs::remove_dir_all(path).unwrap();
}
