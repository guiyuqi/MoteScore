//! Steps in the water-lantern lesson. These build ordinary editable routes
//! from the current group's members. No file is opened or substituted here.
use super::*;
use mcfx::effect::contact::independent::{Avoidance, Detour, Guidance, GuideHeading};

pub(super) fn lesson(
    clip: &str,
    group: &EventGroup,
) -> Option<(&'static str, &'static [&'static str])> {
    match (
        clip,
        group.members.len(),
        group.keys.len(),
        group.guide.as_ref(),
    ) {
        ("流灯", 5, 7, None) => Some((
            "保留原作。沿原有构图添引导，或从单线开始重新编队。",
            &["灯随弯道", "拉出水线"],
        )),
        ("流灯", 5, 7, Some(q)) if q.avoid == Avoidance::Off => {
            Some(("保留引导版。只启用自动避让，对比第 216 刻。", &["灯间让行"]))
        }
        ("流灯", 5, 0, Some(q)) if q.points.len() == 2 => {
            Some(("沿线看队距。弯曲水线，让五盏灯依次过弯。", &["鱼贯过弯"]))
        }
        ("流灯", 5, 0, Some(q)) if q.detours.is_empty() => Some((
            "保留鱼贯练习。让中间三灯分流，绕过水心后归队。",
            &["分汊再合"],
        )),
        ("双灯", 2, 6, None) => Some(("将双灯放到同一条路上相向而行。", &["双灯相向"])),
        ("双灯", 2, 0, Some(q)) if q.avoid == Avoidance::Off => {
            Some(("保留正面相遇版本。先试侧向避让。", &["擦肩让路"]))
        }
        ("双灯", 2, 0, Some(q)) if q.avoid == Avoidance::Side => {
            Some(("保留擦肩练习。弯道交会时，一灯借高处越过。", &["借势起伏"]))
        }
        _ => None,
    }
}

pub(super) fn apply(g: &mut EventGroup, step: &str) -> Option<u32> {
    let road = || {
        vec![
            [-0.55, 0.14, -1.25],
            [0.88, 0.22, -0.97],
            [1.27, 0.12, 0.02],
            [0.38, 0.18, 0.91],
            [-1.42, 0.28, 0.47],
            [-2.94, 0.16, -0.73],
            [-4.33, 0.27, -0.57],
            [-5.42, 0.38, 0.65],
        ]
    };
    Some(match step {
        "灯随弯道" => {
            // Keep every spatial key exactly. Use a low bias between pins.
            g.guide = Some(Guidance {
                points: road(),
                end: 57,
                weight: 0.12,
                blend: 4,
                spacing: 1.08,
                clearance: 1.28,
                limit: 0.83,
                ..Default::default()
            });
            216
        }
        "灯间让行" => {
            g.guide.as_mut()?.avoid = Avoidance::Auto;
            216
        }
        "拉出水线" => {
            g.keys.clear();
            g.guide = Some(Guidance {
                points: vec![[-0.9, 0.13, -0.44], [1.9, 0.3, 0.55]],
                end: 57,
                spacing: 1.26,
                blend: 11,
                heading: GuideHeading::Upright,
                ..Default::default()
            });
            201
        }
        "鱼贯过弯" => {
            let q = g.guide.as_mut()?;
            q.points = road();
            q.delay = 2;
            q.spacing = 1.;
            q.heading = GuideHeading::Velocity;
            q.bank = 9.;
            205
        }
        "分汊再合" => {
            let q = g.guide.as_mut()?;
            q.avoid = Avoidance::Auto;
            q.clearance = 1.28;
            q.limit = 1.1;
            q.detours = [
                (1, 14, 46, [0.18, 0.53, -1.28]),
                (2, 17, 50, [-0.28, 0.07, 1.05]),
                (3, 22, 55, [0.37, 0.74, -1.33]),
            ]
            .into_iter()
            .map(|(i, start, end, offset)| Detour {
                key: g.members[i].clone(),
                start,
                end,
                offset,
            })
            .collect();
            211
        }
        "双灯相向" => {
            g.keys.clear();
            g.guide = Some(Guidance {
                points: vec![[-3.27, 0.14, 0.], [1.67, 0.14, 0.]],
                end: 37,
                alternate: true,
                blend: 7,
                heading: GuideHeading::Velocity,
                clearance: 1.6,
                limit: 1.15,
                ..Default::default()
            });
            218
        }
        "擦肩让路" => {
            g.guide.as_mut()?.avoid = Avoidance::Side;
            218
        }
        "借势起伏" => {
            let q = g.guide.as_mut()?;
            q.points = vec![
                [-3.54, 0.14, -0.57],
                [-2.31, 0.13, 0.64],
                [-0.73, 0.26, 0.23],
                [0.41, 0.18, -0.85],
                [1.83, 0.16, 0.51],
            ];
            q.bank = 12.;
            q.avoid = Avoidance::Lift;
            q.detours = vec![Detour {
                key: g.members[1].clone(),
                start: 6,
                end: 33,
                offset: [0., 0.86, 0.18],
            }];
            218
        }
        _ => return None,
    })
}
