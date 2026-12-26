//! Reusable settings built from editable field keys and age stages.
use super::*;
use mcfx::effect::physics::{Keyframe, Kind, Op, Program, Shape, Stage, Zone};
fn zone(name: &str, kind: Kind, axis: V, keys: &[(u32, V, f64, f64)]) -> Zone {
    Zone {
        name: name.into(),
        kind,
        shape: if kind == Kind::Vortex {
            Shape::Cylinder
        } else {
            Shape::Sphere
        },
        aspect: 1.25,
        falloff: 0.55,
        keys: keys
            .iter()
            .map(|&(tick, center, radius, strength)| Keyframe {
                tick,
                center,
                radius,
                axis,
                strength,
            })
            .collect(),
        ..Default::default()
    }
}
fn stage(op: Op, start: u32, end: u32, curve: V) -> Stage {
    Stage {
        op,
        start,
        end,
        curve,
        ..Default::default()
    }
}
pub(super) fn preset(i: usize) -> Program {
    let mut p = Program {
        max_speed: [0.235, 0.34, 0.21, 0.24][i],
        ..Default::default()
    };
    p.stages = match i {
        0 => vec![
            stage(Op::Drag, 12, 92, [0.0, 0.068, 0.02]),
            stage(Op::Influence, 0, 100, [0.25, 1.28, 0.05]),
            stage(Op::Spin, 8, 96, [-0.2, 4., -0.8]),
            stage(Op::Gravity, 70, 100, [0., 0.005, 0.006]),
            stage(Op::Light, 78, 100, [1., 1.22, 0.51]),
        ],
        1 => vec![
            stage(Op::Drag, 0, 76, [0.001, 0.024, 0.006]),
            stage(Op::Influence, 0, 100, [0.58, 1.22, 0.]),
            stage(Op::Spin, 0, 100, [2., 7., 3.]),
            stage(Op::Light, 0, 100, [1., 1.31, 0.86]),
        ],
        2 => vec![
            stage(Op::Drag, 0, 100, [0.008, 0.052, 0.12]),
            stage(Op::Light, 40, 100, [1.15, 1., 0.38]),
        ],
        _ => vec![
            stage(Op::Drag, 0, 100, [0.035, 0.12, 0.34]),
            stage(Op::Size, 0, 100, [0.7, 1.2, 0.5]),
        ],
    };
    p
}
pub(super) fn assign(s: &mut Skeleton, list: &mut [Track], i: usize) -> bool {
    let p = s.plume.get_or_insert_with(Default::default);
    let up = [0., 1., 0.];
    let zones = match i {
        0 => vec![
            zone(
                "回风 · 旋眼",
                Kind::Vortex,
                up,
                &[
                    (69, [-3., 3., 0.], 4., 0.),
                    (99, [-3.5, 3.6, 0.], 6.5, 0.018),
                    (133, [-1., 3.8, -0.5], 7.4, 0.012),
                    (170, [1.8, 3.2, -0.7], 8., 0.017),
                    (208, [3., 3., 0.], 5., 0.),
                ],
            ),
            zone(
                "振翅 · 上升",
                Kind::Lift,
                up,
                &[
                    (76, [-4., 3., 0.], 6., 0.),
                    (98, [-4., 3., 0.], 7., 0.009),
                    (130, [-2., 3., 0.], 8., 0.002),
                    (155, [0., 3., 0.], 10., 0.009),
                    (198, [2., 3., 0.], 7., 0.),
                ],
            ),
            zone(
                "卷入",
                Kind::Attract,
                up,
                &[
                    (82, [-3., 3., 0.], 9., 0.),
                    (126, [-1., 4., 0.], 10., 0.012),
                    (180, [0., 3., 0.], 10., 0.009),
                    (201, [1., 3., 0.], 8., 0.),
                ],
            ),
        ],
        1 => vec![zone(
            "轻风",
            Kind::Wind,
            [1., 0.3, -0.3],
            &[
                (69, [-4., 4., 0.], 5., 0.),
                (99, [-4., 4., 0.], 6., 0.009),
                (148, [-3., 4., 0.], 6., 0.004),
                (184, [-2., 3., 0.], 5., 0.),
            ],
        )],
        _ => vec![
            zone(
                "龙首 · 引力",
                Kind::Attract,
                up,
                &[
                    (97, [0.6, 4., 0.], 10., 0.026),
                    (121, [1.4, 4.3, 0.], 10., 0.035),
                    (145, [2.6, 3.9, -0.1], 10., 0.036),
                    (163, [3.8, 3.2, 0.2], 10., 0.003),
                ],
            ),
            zone(
                "环流",
                Kind::Vortex,
                up,
                &[
                    (97, [0., 4., 0.], 9., 0.009),
                    (119, [1.4, 4.3, 0.], 10., 0.01),
                    (146, [2.6, 3.9, -0.1], 10., 0.006),
                    (169, [3., 3., 0.], 9., 0.),
                ],
            ),
        ],
    };
    if p.zones.len() + zones.len() > 16 || p.tracks.len() + list.len() > 24 {
        return false;
    }
    let start = p.zones.len();
    p.zones.extend(zones);
    for a in list {
        let x = a.instance.as_mut().unwrap();
        let mut prog = preset(usize::from(i >= 2));
        prog.links = (start..p.zones.len()).collect();
        if i >= 2 {
            a.name = "环珠".into();
            a.gravity = 0.001;
            x.wind = [0.; 3];
            prog.adaptive = i == 3;
            prog.spacing = if i == 3 { 0.95 } else { 0. };
            prog.heading = if i == 3 { 90. } else { 0. };
        } else {
            a.name = a.name.replace("羽雨", "回风").replace("疏羽", "轻风");
            x.sway = 0.16;
            x.wind = [0.; 3];
        }
        x.physics = Some(prog);
    }
    true
}
pub(in crate::studio::bones) fn exercise(i: usize) -> Skeleton {
    let mut s = super::exercise(1);
    let p = s.plume.as_mut().unwrap();
    let a = &mut p.tracks[0];
    let x = a.instance.as_mut().unwrap();
    let r = x.stream.as_mut().unwrap();
    x.wind = [0.; 3];
    let up = [0., 1., 0.];
    let mut prog = preset([2, 0, 3][i]);
    p.zones = match i {
        0 => {
            a.name = "风吹余烬".into();
            let mut z = zone(
                "阵风",
                Kind::Wind,
                [1., 0.2, 0.],
                &[
                    (0, [0.; 3], 4., 0.001),
                    (37, [0.3, 0., 0.], 4., 0.009),
                    (73, [0.5, 0.3, 0.], 4., 0.),
                    (108, [0., 0.4, 0.], 4., -0.008),
                    (178, [0.; 3], 4., 0.),
                ],
            );
            z.shape = Shape::Box;
            vec![z]
        }
        1 => {
            a.name = "落叶回旋".into();
            a.life = 72;
            a.quota = 5;
            a.gravity = 0.0023;
            a.grain = 0.8;
            a.offset = [0., 2., 0.];
            a.vector = [0., -0.026, 0.];
            a.color = [0.72, 1., 0.22];
            a.fade = [1., 0.39, 0.05];
            r.timing = Timing::Pulse;
            a.interval = 18;
            r.region = Region::Disk;
            r.radius = 1.8;
            r.max_live = 5;
            r.speed = [0.004, 0.018];
            r.shorter = 5;
            x.pattern = Some(recipes::jewel(false, true));
            x.tumble = [1.2, 0., 2.5];
            x.size = 1.5;
            vec![
                zone(
                    "秋风",
                    Kind::Vortex,
                    up,
                    &[
                        (0, [0.; 3], 5., 0.009),
                        (68, [0.6, 0., 0.], 5., 0.016),
                        (159, [0.; 3], 5., 0.006),
                    ],
                ),
                zone("归拢", Kind::Attract, up, &[(0, [0.; 3], 6., 0.012)]),
            ]
        }
        _ => {
            a.name = "灵气归心".into();
            a.life = 44;
            a.gravity = 0.;
            a.grain = 0.96;
            a.offset = [0.; 3];
            a.vector = [0.; 3];
            a.color = [0.17, 0.83, 1.];
            a.fade = [0.96, 1., 1.];
            a.interval = 57;
            r.timing = Timing::Pulse;
            r.region = Region::Sphere;
            r.radius = 3.5;
            r.count = [22; 2];
            r.speed = [0.012, 0.022];
            r.shorter = 5;
            vec![
                zone("归心", Kind::Attract, up, &[(0, [0.; 3], 7., 0.026)]),
                zone("中心缓冲", Kind::Resistance, up, &[(0, [0.; 3], 1.2, 0.68)]),
            ]
        }
    };
    prog.links = (0..p.zones.len()).collect();
    x.physics = Some(prog);
    s
}
