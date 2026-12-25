use mcfx::effect::skeleton::*;
use serde_json::json;

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    libm::sqrt((0..3).map(|i| (a[i] - b[i]).powi(2)).sum())
}
fn chain() -> Skeleton {
    let mut s: Skeleton = serde_json::from_value(json!({
        "joints":[],"points":[],"edges":[],"actions":[],"views":[false,false,false],"gap":0.1}))
    .unwrap();
    for i in 0usize..3 {
        let p = [-(i as f64), 0., 0.];
        s.joints.push(Joint {
            parent: i.checked_sub(1),
            pivot: p,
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
    s.performance = Some(Performance::default());
    s
}
fn route() -> Performance {
    Performance {
        path: vec![
            Knot {
                tick: 0,
                at: [0.; 3],
            },
            Knot {
                tick: 12,
                at: [0., 2., 0.],
            },
            Knot {
                tick: 30,
                at: [1., 2., 3.],
            },
        ],
        spine: vec![0, 1, 2],
        ..Default::default()
    }
}
fn lengths(s: &Skeleton, t: u32) {
    let f = s.frame(t);
    for w in f.pivots.windows(2) {
        assert!((dist(w[0], w[1]) - 1.).abs() < 1e-7)
    }
    for (&v, &p) in f.pivots.iter().zip(&f.dots) {
        assert!(dist(v, p) < 1e-7);
    }
}
#[test]
fn route_has_fixed_lengths_seam_and_random_access() {
    let mut s = chain();
    let mut p = route();
    p.bend_deg = 25.;
    s.performance = Some(p.clone());
    assert!(dist(s.frame(12).pivots[0], p.path[1].at) < 1e-6);
    let a = s.analyze_motion(31).unwrap();
    assert!(a.stretch < 1e-7 && a.bend <= 25.000001);
    for t in (0..31).rev() {
        lengths(&s, t)
    }
    p.closed = true;
    p.path.push(Knot {
        tick: 45,
        at: p.path[0].at,
    });
    p.uniform = true;
    s.performance = Some(p.clone());
    s.validate(46).unwrap();
    for mode in [Travel::Rigid, Travel::Spine] {
        s.performance.as_mut().unwrap().mode = mode;
        for (&a, &b) in s.frame(0).dots.iter().zip(&s.frame(45).dots) {
            assert!(dist(a, b) < 1e-6)
        }
    }
    p.spine = vec![0, 2];
    assert!(p.validate(&s, 46).is_err());
    p = route();
    p.path[1].at = p.path[0].at;
    assert!(p.validate(&s, 46).is_err());
}
#[test]
fn reachable_unreachable_and_collinear() {
    for (target, miss) in [([-1., 1., 0.], 0.), ([-1., 0., 0.], 0.), ([3., 0., 0.], 1.)] {
        let mut s = chain();
        let p = s.performance.as_mut().unwrap();
        p.bend_deg = 180.;
        p.goals.push(Goal {
            base: 0,
            tip: 2,
            at: target,
            start: 1,
            end: 3,
            fade: 0,
            weight: 1.,
        });
        lengths(&s, 1);
        assert_eq!(s.frame(0).dots, s.frame(3).dots);
        assert!((s.analyze_motion(4).unwrap().miss - miss).abs() < 0.001);
        assert_eq!(s.frame(1).pivots[0], [0.; 3]);
        s.remove_joint(2);
        assert!(s.performance.unwrap().goals.is_empty());
    }
}
#[test]
fn clips_masks_and_exclusive_end() {
    let mut s = chain();
    let mut c = Clip::new(
        "偏转",
        Action {
            mode: Mode::Wave,
            amplitude: [0., 0., 90.],
            period: 8,
            delay: 0.,
            phase: 0.,
            start: 1,
            end: None,
        },
        2,
        12,
    );
    c.mask = vec![1];
    c.reverse = true;
    c.speed = 2.;
    c.fade_out = 1;
    s.performance.as_mut().unwrap().clips.push(c);
    let f = s.frame(3);
    assert_eq!(f.pivots[1], [-1., 0., 0.]);
    assert!(dist(f.pivots[2], [-1., 1., 0.]) < 1e-6);
    assert_eq!(s.frame(3).dots, s.frame(7).dots);
    assert_eq!(s.frame(11).dots, s.frame(12).dots);
    assert!(s.validate(11).is_err());
    s.remove_joint(1);
    assert!(s.performance.unwrap().clips.is_empty());
}
#[test]
fn studio_sources_preserve_budgets_and_mode_control() {
    let load = |name: &str| -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(format!("examples/{name}.mcfx.json")).unwrap())
            .unwrap()
    };
    for (id, n) in [("coil", 97), ("brush", 24)] {
        let doc = load(id);
        let rig: Skeleton =
            serde_json::from_value(doc["emitters"][0]["source"]["settings"].clone()).unwrap();
        let a = rig.analyze_motion(260).unwrap();
        println!("{id} {a:?}");
        assert_eq!(rig.count(), n);
        assert!(a.speed < 0.45);
        assert!(a.stretch < 0.00001 && a.bend < 38.0001);
    }
    let mut b = load("tide_r");
    let c = load("tide");
    let p = "/emitters/0/emission/events/rules/0/pattern/source/emitters/0/source/settings/performance/mode";
    assert_eq!(b.pointer(p).unwrap(), "rigid");
    assert_eq!(c.pointer(p).unwrap(), "spine");
    *b.pointer_mut(p).unwrap() = json!("spine");
    b["id"] = c["id"].clone();
    b["label"] = c["label"].clone();
    assert!(b == c);
    for id in ["carp", "tide_r", "tide"] {
        let effect = mcfx::effect::Effect::parse(
            &std::fs::read(format!("examples/{id}.mcfx.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(effect.counts.peak, 351);
    }
}

#[test]
fn aim_turns_free_descendants_without_moving_the_spine() {
    let mut r = chain();
    let mut settings = route();
    settings.path[1].at = [1., 0., 0.];
    settings.path[2].at = [2., 0., 0.];
    r.points.push(Point {
        weights: vec![],
        at: [1., 0., 0.],
        ..r.points[0].clone()
    });
    r.performance = Some(settings.clone());
    let original = r.frame(0);
    settings.aim = Some(Aim {
        joint: 0,
        at: [0., 3., 0.],
        axis: [1., 0., 0.],
        max_deg: 30.,
        weight: 1.,
        start: 0,
        end: 10,
        fade: 0,
    });
    r.performance = Some(settings);
    r.validate(31).unwrap();
    let aimed = r.frame(0);
    assert_eq!(original.pivots, aimed.pivots);
    assert!((aimed.dots[3][1] - 0.5).abs() < 1e-6);
    r.performance.as_mut().unwrap().aim.as_mut().unwrap().axis = [0.; 3];
    assert!(r.validate(31).is_err());
}
