use super::*;
const JADE: V = [0.12, 0.92, 0.86];
const EYE: V = [1., 0.45, 0.09];
const GOLD: V = [1., 0.77, 0.22];
const LIGHT: V = [1., 0.96, 0.77];
const BLUE: V = [0.11, 0.55, 0.96];

pub(super) fn joint(pivot: V, parent: Option<usize>, gain: f64) -> Joint {
    Joint {
        pivot,
        parent,
        gain,
        bias: [0.; 3],
        poses: vec![],
    }
}
fn point(at: V, joint: usize, color: V, grain: f64, pin: bool) -> Point {
    Point {
        weights: vec![],
        at,
        joint,
        color,
        grain,
        pin,
        weight: 1.,
    }
}
pub(super) fn empty() -> Skeleton {
    Skeleton {
        joints: vec![joint([0.; 3], None, 1.)],
        points: vec![point([0.; 3], 0, LIGHT, 0.76, true)],
        edges: vec![],
        actions: vec![],
        views: [false; 3],
        gap: 0.18,
        performance: None,
        plume: None,
        animation: None,
    }
}
fn line(r: &mut Skeleton, i: usize, j: usize, n: usize, bend: V) {
    r.edges.push(Edge {
        ends: [i, j],
        samples: n,
        bend,
    });
}
pub(super) fn action(mode: Mode) -> Action {
    let (amplitude, period, delay) = match mode {
        Mode::Wave => ([0., 0., 16.], 64, 0.125),
        Mode::Flap => ([0., 40., 0.], 22, 0.),
        Mode::Open => ([0., 0., 55.], 20, 0.02),
        Mode::Breath => ([12., 0., 0.], 52, 0.),
        Mode::Follow => ([0., 12., 0.], 64, 0.1),
    };
    Action {
        mode,
        amplitude,
        period,
        delay,
        phase: 0.,
        start: 0,
        end: None,
    }
}
pub(super) fn dragon(fine: bool) -> Skeleton {
    let mut r = empty();
    r.gap = 0.152;
    r.points.clear();
    r.joints.clear();
    // The crest and whiskers stay attached to the head. The tail narrows
    // progressively; opposing tines have different depths in profile.
    for i in 0..=12usize {
        let f = i as f64 / 12.;
        let pos = [
            2.62 - 6.25 * f,
            0.32 * libm::sin(f * 9.4),
            0.58 * libm::sin(f * 7.25),
        ];
        r.joints.push(joint(
            pos,
            i.checked_sub(1),
            if i == 0 {
                0.24
            } else if i == 1 {
                -0.8
            } else {
                1.
            },
        ));
        r.points.push(point(
            pos,
            i,
            if i < 4 { GOLD } else { JADE },
            0.89 - f * 0.47,
            i == 0 || i == 12,
        ));
        if i != 0 {
            line(&mut r, i - 1, i, usize::from(fine), [0.; 3]);
        }
        if i == 0 {
            r.joints[0].poses = vec![
                Pose {
                    tick: 0,
                    angle: [0., -9., -6.],
                },
                Pose {
                    tick: 42,
                    angle: [0., 9., 7.],
                },
                Pose {
                    tick: 91,
                    angle: [0., -11., -7.],
                },
                Pose {
                    tick: 142,
                    angle: [0., 5., 6.],
                },
                Pose {
                    tick: 183,
                    angle: [0., -9., -6.],
                },
            ];
        }
    }
    if fine {
        let mut last = 0;
        for i in 1..12 {
            let [x, y, z] = r.joints[i].pivot;
            let a = 0.32 * (12 - i) as f64 / 12.;
            let k = r.points.len();
            r.points
                .push(point([x, y + a, z + 0.08], i, LIGHT, 0.47, false));
            r.points[k].weight = 0.76;
            line(&mut r, last, k, 0, [0.; 3]);
            last = k;
            if i % 2 == 0 {
                r.points
                    .push(point([x - 0.11, y - a, z - 0.15], i, BLUE, 0.57, false));
                line(&mut r, k + 1, i, 0, [0.; 3]);
            }
        }
    }
    let nose = r.points.len();
    r.points.push(point([3.51, 0.01, 0.], 0, LIGHT, 0.85, true));
    line(&mut r, 0, nose, usize::from(fine), [0., -0.12, 0.]);
    for side in [-1., 1.] {
        let k = r.points.len();
        r.points
            .push(point([3., 0.17, 0.25 * side], 0, EYE, 0.95, true));
        r.points
            .push(point([2.11, 0.88, 0.56 * side], 0, GOLD, 0.7, true));
        r.points
            .push(point([3.67, -0.58, 1.12 * side], 0, LIGHT, 0.49, true));
        line(&mut r, 0, k, usize::from(fine), [0.; 3]);
        line(&mut r, k, k + 1, if fine { 4 } else { 1 }, [0.06, 0.34, 0.]);
        line(
            &mut r,
            nose,
            k + 2,
            if fine { 5 } else { 1 },
            [0.59, 0.25, 0.],
        );
        let j = r.joints.len();
        r.joints.push(joint([3.51, 0.01, 0.], Some(0), side * 0.9));
        r.points[k + 2].joint = j;
        if fine {
            r.points
                .push(point([2.53, 0.95, 0.38 * side], 0, LIGHT, 0.52, true));
            line(&mut r, k + 3, k + 1, 1, [0., -0.24, 0.]);
            r.points
                .push(point([2.37, -0.46, 0.43 * side], 0, JADE, 0.7, false));
            line(&mut r, k + 4, nose, 3, [0., 0.14, 0.]);
            for i in [3, 8] {
                let [x, y, z] = r.joints[i].pivot;
                let h = r.points.len();
                r.points.push(point(
                    [x + 0.05, y - 0.46, z + side * 0.44],
                    i,
                    GOLD,
                    0.58,
                    true,
                ));
                r.points.push(point(
                    [x + 0.4, y - 0.61, z + side * 0.64],
                    i,
                    LIGHT,
                    0.46,
                    true,
                ));
                line(&mut r, i, h, 1, [-0.18, 0., 0.]);
                line(&mut r, h, h + 1, 1, [0.; 3]);
            }
        }
    }
    r
}
pub(super) fn layer(mut rig: Skeleton, duration: u32, name: &str) -> Value {
    for j in &mut rig.joints {
        j.poses.retain(|key| key.tick < duration);
    }
    let mut l = layers::layer("points", duration);
    l["label"] = json!(name);
    l["source"] = json!({"type":"generator","kind":"skeleton","settings":rig});
    l["output"]["config"]["color"] = json!({"const":[1.,1.,1.]});
    l["schedule"]["interval_ticks"] = json!(1);
    l["transform"] = json!({"translation":{"const":[0.,3.15,0.]}});
    l
}
pub(in crate::studio) fn fish(guard: bool) -> Value {
    let mut r = empty();
    r.gap = 0.16;
    r.views = [guard; 3];
    r.joints = [(0.49, 0.), (0.18, 0.32), (-0.15, 0.71), (-0.45, 1.)]
        .into_iter()
        .enumerate()
        .map(|(i, (y, g))| joint([0., y, 0.], i.checked_sub(1), g))
        .collect();
    r.points = vec![
        point([0., 0.86, 0.], 0, LIGHT, 0.96, true),
        point([-0.25, 0.49, -0.04], 0, GOLD, 0.64, false),
        point([0.25, 0.49, 0.04], 0, GOLD, 0.64, false),
        point([0., 0.23, 0.18], 1, GOLD, 0.64, false),
        point([-0.36, 0.06, -0.13], 1, JADE, 0.56, false),
        point([0.36, 0.06, 0.11], 1, JADE, 0.56, false),
        point([0., -0.17, -0.08], 2, EYE, 0.58, false),
        point([0., -0.45, 0.03], 3, GOLD, 0.57, false),
        point([-0.32, -0.91, 0.07], 3, LIGHT, 0.62, true),
        point([0.32, -0.91, -0.07], 3, LIGHT, 0.62, true),
    ];
    for [a, b] in [
        [0, 1],
        [0, 2],
        [1, 4],
        [2, 5],
        [3, 6],
        [4, 6],
        [5, 6],
        [6, 7],
        [7, 8],
        [7, 9],
    ] {
        line(&mut r, a, b, 0, [0.; 3]);
    }
    r.points[6].weight = 0.62;
    r.actions = vec![Action {
        amplitude: [12., 0., 23.],
        period: 8,
        delay: 0.135,
        ..action(Mode::Wave)
    }];
    let mut l = layer(r, 8, "灵鲤 · 脊与尾");
    l.as_object_mut().unwrap().remove("transform");
    json!({"id":if guard{"carp_f"}else{"carp_b"},"label":"灵鲤","schema_version":1,"format":"mc-particle-effect",
        "minecraft_version":"1.21.8","timeline":{"duration_ticks":8,"loop":false},"emitters":[l]})
}

// Both drawings use the same choreography. The original shape, colors and
// whisker weights are left alone, so artists can also apply it to a new chain.
pub(super) fn cloud_path(s: &Skeleton, duration: u32) -> Performance {
    let knots = [
        (0, [1.1, -1.56, 0.5]),
        (20, [2.86, -1.28, 0.05]),
        (40, [2.18, -0.68, -2.06]),
        (56, [0., 0.08, -2.72]),
        (73, [-2.36, 0.8, -1.36]),
        (88, [-2.7, 1.45, 0.98]),
        (100, [-1.45, 1.9, 2.21]),
        (121, [0.56, 2.12, 2.4]),
        (140, [2.17, 1.54, 1.35]),
        (154, [2.68, 0.44, -0.22]),
        (168, [1.86, -0.8, -1.74]),
        (180, [0.5, -1.52, -2.16]),
        (200, [-1.94, -1.89, -1.08]),
        (220, [-2.55, -1.42, 1.32]),
        (239, [-0.34, -0.24, 2.44]),
        (259, [3.28, 2.4, 1.3]),
    ];
    let tip = (1..s.joints.len())
        .max_by_key(|&i| Performance::chain(s, i).len())
        .unwrap();
    Performance {
        path: knots
            .into_iter()
            .map(|(t, at)| Knot {
                tick: (duration - 1) * t / 259,
                at,
            })
            .collect(),
        spine: Performance::chain(s, tip),
        bend_deg: 38.,
        ..Performance::default()
    }
}
pub(super) fn sequence(p: &mut Performance, duration: u32) {
    let ratio = |t: u32| duration * t / 260;
    for (label, start, end, period, amplitude) in [
        ("出云", 0, 47, 54, [1., 2., 4.]),
        ("盘升", 33, 107, 68, [1., 4., 2.]),
        ("回望", 93, 147, 66, [0., 3., 3.]),
        ("俯冲", 133, 187, 46, [0., 1.5, 2.]),
        ("掠地", 173, 227, 52, [0., 3., 1.]),
        ("腾空", 213, 260, 61, [1., 1.5, 4.]),
    ] {
        let mut c = Clip::new(
            label,
            Action {
                period,
                amplitude,
                delay: 0.115,
                ..action(Mode::Follow)
            },
            ratio(start),
            ratio(end),
        );
        c.fade_in = if start == 0 { 0 } else { ratio(14) };
        c.fade_out = if end == 260 { 0 } else { ratio(14) };
        c.reverse = start == 93;
        p.clips.push(c);
    }
}
pub(in crate::studio) fn migration(rigid: bool) -> Value {
    let mut src = fish(true);
    let settings = &mut src["emitters"][0]["source"]["settings"];
    let mut r: Skeleton = serde_json::from_value(settings.clone()).unwrap();
    r.performance = Some(Performance {
        path: [
            (0, [0., 0.49, 0.]),
            (2, [0.12, 0.61, 0.06]),
            (4, [0.23, 0.74, 0.]),
            (7, [0.14, 0.94, -0.12]),
        ]
        .into_iter()
        .map(|(tick, at)| Knot { tick, at })
        .collect(),
        mode: if rigid { Travel::Rigid } else { Travel::Spine },
        spine: vec![0, 1, 2, 3],
        bend_deg: 42.,
        ..Default::default()
    });
    *settings = json!(r);
    src
}
