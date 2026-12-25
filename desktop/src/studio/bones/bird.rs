//! Both silhouettes use the same hierarchy, stance and gait.
use super::*;
use mcfx::effect::skeleton::animation::*;
const IVORY: V = [1., 0.958, 0.838];
const MIST: V = [0.61, 0.84, 0.93];
const AMBER: V = [1., 0.635, 0.18];
const STEEL: V = [0.24, 0.50, 0.70];
fn add(r: &mut Skeleton, joint: usize, at: V, color: V, grain: f64) -> usize {
    r.points.push(Point {
        weights: vec![],
        at,
        joint,
        color,
        grain,
        pin: grain >= 0.75,
        weight: 1.,
    });
    r.points.len() - 1
}
fn stroke(r: &mut Skeleton, ends: [usize; 2], n: usize, bend: V) {
    r.edges.push(Edge {
        ends,
        samples: n,
        bend,
    })
}
pub(super) fn body(fine: bool) -> Skeleton {
    let mut r = forms::empty();
    r.points.clear();
    r.gap = 0.115;
    r.views = [true; 3];
    let mut meta = vec![Part {
        id: "body".into(),
        name: "胸腔".into(),
        ..Part::numbered(0)
    }];
    for (name, id, parent, at) in [
        ("颈根", "neck", 0, [0.57, 0.12, 0.]),
        ("颈中", "arch", 1, [0.94, 0.79, 0.]),
        ("头部", "head", 2, [1.15, 1.57, 0.]),
        ("尾羽", "tail", 0, [-0.79, 0.01, 0.]),
    ] {
        r.joints.push(forms::joint(at, Some(parent), 1.));
        meta.push(Part {
            id: id.into(),
            name: name.into(),
            ..Part::numbered(parent)
        });
    }
    for (side, cn, id) in [(1., "左", "l"), (-1., "右", "r")] {
        let i = r.joints.len();
        for (name, k, parent, [x, y, z]) in [
            ("翼根", "wing", 0, [0.22, 0.13, 0.18]),
            ("翼肘", "elbow", i, [0.04, 0.22, 1.44]),
            ("翼腕", "wrist", i + 1, [0.25, 0.23, 2.55]),
            ("腿", "hip", 0, [-0.23, -0.08, 0.16]),
            ("膝", "knee", i + 3, [-0.53, -1.01, 0.17]),
            ("足", "foot", i + 4, [-0.12, -2.01, 0.18]),
        ] {
            r.joints
                .push(forms::joint([x, y, z * side], Some(parent), 1.));
            let idx = meta.len();
            meta.push(Part {
                id: format!("{id}_{k}"),
                name: format!("{cn}{name}"),
                mirror: Some(if side > 0. { idx + 6 } else { idx - 6 }),
                ..Part::numbered(idx)
            });
        }
    }
    let a = r.edit_animation();
    a.parts = meta;
    for (joint, pos, col, g) in [
        (0, [0., 0., 0.], IVORY, 0.85),
        (1, [0.57, 0.12, 0.], IVORY, 0.8),
        (2, [0.94, 0.79, 0.], MIST, 0.62),
        (3, [1.15, 1.57, 0.], IVORY, 0.85),
        (3, [1.36, 1.60, 0.], AMBER, 0.71),
        (3, [2.18, 1.49, 0.], AMBER, 0.5),
        (4, [-0.79, 0.01, 0.], IVORY, 0.69),
        (4, [-1.67, 0.26, 0.], MIST, 0.5),
    ] {
        add(&mut r, joint, pos, col, g);
    }
    let samples = |n: usize| if fine { n.saturating_sub(1) } else { 0 };
    for (a, b, n, y) in [
        (0, 1, 1, 0.18),
        (1, 2, 3, -0.17),
        (2, 3, 3, 0.21),
        (3, 4, 0, 0.),
        (4, 5, 2, 0.01),
        (0, 6, 2, 0.13),
        (6, 7, 2, 0.05),
    ] {
        stroke(&mut r, [a, b], samples(n), [0., y, 0.]);
    }
    if fine {
        let k = add(&mut r, 0, [0.1, -0.31, 0.], MIST, 0.71);
        stroke(&mut r, [1, k], 2, [0.1, -0.05, 0.]);
        stroke(&mut r, [k, 6], 2, [0., -0.04, 0.]);
        let crest = add(&mut r, 3, [1.10, 1.735, 0.], [1., 0.14, 0.045], 0.66);
        stroke(&mut r, [3, crest], 0, [0.; 3]);
    }
    for (s, i) in [(1., 5), (-1., 11)] {
        let k = r.points.len();
        for (j, [x, y, z], c, g) in [
            (0, [0.22, 0.13, 0.18], IVORY, 0.77),
            (1, [0.04, 0.22, 1.44], IVORY, 0.77),
            (2, [0.25, 0.23, 2.55], IVORY, 0.76),
            (2, [-0.41, 0.32, 4.12], AMBER, 0.50),
            (2, [-1.07, 0.12, 3.22], MIST, 0.53),
            (1, [-0.96, 0.02, 1.73], MIST, 0.57),
            (3, [-0.23, -0.08, 0.16], MIST, 0.5),
            (4, [-0.53, -1.01, 0.17], STEEL, 0.48),
            (5, [-0.12, -2.01, 0.18], AMBER, 0.48),
        ] {
            add(&mut r, i + j, [x, y, z * s], c, g);
        }
        for (a, b, n) in [
            (0, 1, 3),
            (1, 2, 3),
            (2, 3, 4),
            (2, 4, 3),
            (1, 5, 2),
            (6, 7, 2),
            (7, 8, 2),
        ] {
            stroke(
                &mut r,
                [k + a, k + b],
                samples(n),
                [0., if b < 6 { 0.08 } else { 0. }, 0.],
            );
        }
        if fine {
            for (j, [x, y, z], col, n, origin) in [
                (2, [-0.8, 0.23, 3.81], IVORY, 2, k + 2),
                (2, [-1.11, 0.11, 2.73], STEEL, 2, k + 2),
                (1, [-1.06, 0.08, 2.22], IVORY, 2, k + 1),
                (0, [-0.85, 0.01, 1.13], IVORY, 1, k),
                (4, [-1.38, 0.02, 0.38], AMBER, 1, 6),
                (5, [0.15, -2.04, 0.27], AMBER, 0, k + 8),
            ] {
                let id = add(
                    &mut r,
                    if j == 4 { 4 } else { i + j },
                    [x, y, z * s],
                    col,
                    0.46,
                );
                stroke(&mut r, [origin, id], n, [0.06, 0.08, 0.]);
            }
        }
    }
    r
}
fn keys(pairs: &[(u32, V)]) -> Vec<Key> {
    pairs.iter().map(|&(t, v)| Key::new(t, v)).collect()
}
pub(super) fn stance(s: &mut Skeleton) {
    let a = s.edit_animation();
    for track in &mut a.take.tracks {
        track.clear()
    }
    a.take.offset = keys(&[
        (0, [-1.55, -0.22, 0.]),
        (50, [-1.55, -0.22, 0.]),
        (78, [-1.53, -0.36, 0.]),
        (90, [-1.45, -0.66, 0.]),
        (105, [-1.29, -0.1, 0.]),
        (126, [-0.87, 0.48, -0.27]),
        (166, [-0.1, 0.89, -0.64]),
        (203, [0.82, 1.16, -0.21]),
        (239, [1.85, 1.44, 0.5]),
    ]);
    a.take.tracks[0] = keys(&[
        (0, [0., -22., 0.]),
        (46, [0., -22., 2.]),
        (72, [0., -22., 0.]),
        (91, [0., -22., -13.]),
        (112, [0., -34., 12.]),
        (142, [9., -49., 4.]),
        (182, [-8., -71., 0.]),
        (239, [8., -38., 4.]),
    ]);
    for (t, neck, mid, head, yaw) in [
        (0, 17., -23., 0., 0.),
        (31, -18., -14., -2., 6.),
        (43, -16., -13., -3., 6.),
        (58, 19., -24., 13., 48.),
        (72, 20., -26., 9., 24.),
        (90, 8., -22., 15., -9.),
        (106, -36., -16., 46., 0.),
        (133, -50., -12., 58., 0.),
        (181, -51., -15., 65., 0.),
        (239, -48., -16., 61., 0.),
    ] {
        for (i, v) in [
            (1, [0., 0., neck]),
            (2, [0., yaw * 0.25, mid]),
            (3, [0., yaw, head]),
            (4, [0., 0., -neck * 0.28]),
        ] {
            a.take.tracks[i].push(Key::new(t, v))
        }
    }
    for (k, side) in [(5, 1.), (11, -1.)] {
        for (t, lift, fold) in [
            (0, 16., 76.),
            (40, 13., 76.),
            (64, 24., 67.),
            (88, 5., 80.),
            (107, 59., 14.),
            (122, -21., 7.),
            (136, 40., 5.),
            (151, -24., 9.),
            (165, 31., 0.),
            (180, -13., 6.),
            (201, 12., 7.),
            (239, 5., 15.),
        ] {
            for (j, x, y) in [
                (0, -lift, -fold),
                (1, lift * 0.34, fold * 0.26),
                (2, -lift * 0.19, -fold * 0.32),
            ] {
                a.take.tracks[k + j].push(Key::new(t, [side * x, side * y, 0.]));
            }
        }
        for (t, hip, knee, foot) in [
            (0, 0., 0., 0.),
            (90, -12., 18., 0.),
            (106, -8., 6., 0.),
            (129, -54., -24., -27.),
            (161, -67., -35., -32.),
            (239, -68., -32., -31.),
        ] {
            for (j, z) in [(3, hip), (4, knee), (5, foot)] {
                a.take.tracks[k + j].push(Key::new(t, [0., 0., z]));
            }
        }
    }
}
pub(super) fn legs(s: &mut Skeleton) {
    let f = s.frame(0);
    let a = s.edit_animation();
    a.take.targets.clear();
    for i in [8, 14] {
        let mut at = f.pivots[i + 2];
        at[1] = -2.16;
        let mut g = Target::new(Kind::Lock, i, i + 2, 0, 104, at);
        g.pole = Some([-5., -1.2, at[2]]);
        // One-sided release, leaving the planted phase at full weight.

        a.take.targets.push(g.clone());
        g.kind = Kind::Pin;
        g.start = 104;
        g.end = 118;
        g.release = 10;
        g.keys.push(Key::new(117, [at[0] - 1.5, -0.4, at[2] - 0.4]));
        g.keys[0].tick = 104;
        a.take.targets.push(g);
    }
}
pub(super) fn glance(s: &mut Skeleton, follow: bool) {
    let a = s.edit_animation();
    for i in [0, 1, 2, 13, 14] {
        a.take.tracks[i].clear()
    }
    for (i, p) in a.parts.iter_mut().enumerate() {
        p.name = match i {
            0 => "龙首".into(),
            12 => "尾尖".into(),
            13 => "左须".into(),
            14 => "右须".into(),
            _ => format!("脊柱 {i}"),
        };
    }
    a.parts[13].mirror = Some(14);
    a.parts[14].mirror = Some(13);
    for (t, y, z) in [
        (0, -9., -6.),
        (42, 9., 7.),
        (86, -8., -5.),
        (103, 16., 16.),
        (121, 51., 23.),
        (132, 48., 21.),
        (154, -6., -10.),
        (184, 7., -6.),
        (216, -9., 14.),
        (259, 3., 0.),
    ] {
        a.take.tracks[0].push(Key::new(t, [0., y, z]));
        a.take.tracks[1].push(Key::new(t, [0., -y * 0.78, -z * 0.7]));
        a.take.tracks[2].push(Key::new(t, [0., -y * 0.18, -z * 0.18]));
        for i in [13, 14] {
            a.take.tracks[i].push(Key::new(t, [0., -y * 0.25, z * 0.6]))
        }
    }
    if follow {
        let mut look = Target::new(Kind::Look, 0, 0, 91, 157, [3.8, 2., -1.]);
        look.keys = keys(&[
            (91, [3.8, 2., -1.]),
            (116, [3.7, 3.5, 1.6]),
            (133, [4., 2.4, 3.4]),
            (156, [4., 1., 1.8]),
        ]);
        look.weight = 0.67;
        look.fade = 18;
        look.max_deg = 48.;
        a.take.targets.push(look);
        let mut g = Target::new(Kind::Pin, 0, 12, 94, 153, [-1.6, 0.4, -1.6]);
        g.keys = keys(&[
            (94, [-1.6, 0.4, -1.6]),
            (120, [-2.4, 1.25, -0.8]),
            (153, [-1.2, 0., -1.9]),
        ]);
        g.weight = 0.24;
        g.fade = 17;
        a.take.targets.push(g);
    }
}
