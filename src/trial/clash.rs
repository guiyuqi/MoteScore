use super::{field::*, *};
use crate::{flight::Target, skill::Zone};
pub const SCENARIOS: [&str; 5] = [
    "试探 · 冷却重试",
    "凝霜 · 追踪移动靶",
    "碎冰 · 双人接力",
    "破势 · 打断蓄力",
    "围攻 · 八人同场",
];
pub const IDS: [&str; 5] = ["cprobe", "cfrost", "csplit", "cbreak", "craid"];
fn frost() -> Skill {
    let mut s = Skill::frost(1);
    s.id = "iceblade".into();
    s.label = "凝霜 · 追踪印记".into();
    for k in &mut s.tracks {
        if let Action::Area { radius, .. } = k.action {
            k.action = Action::Zone(Zone {
                region: crate::anchor::Region::Circle { radius },
                feedback: false,
                ..Default::default()
            });
        }
    }
    // A common reference fixture in the source editor. The projectile clock
    // starts 12 ticks after the caster clock.
    s.training.targets = vec![
        Target {
            from: [-1.5, 0., 7.],
            to: [1.5, 0., 7.],
            travel: 24,
        },
        Target {
            from: [4., 0., 7.],
            to: [4., 0., 7.],
            travel: 1,
        },
    ];
    let data = &mut s
        .assets
        .get_mut("bolt")
        .unwrap()
        .snapshot
        .as_mut()
        .unwrap()
        .document;
    data["shots"][0]["targets"] = json!([
        Target {
            from: [0., 1., 7.],
            to: [1.5, 1., 7.],
            travel: 12
        },
        Target {
            from: [4., 1., 7.],
            to: [4., 1., 7.],
            travel: 1
        }
    ]);
    s
}
impl Trial {
    /// Same source, formation and target trajectories as the shared arena.
    pub fn frost_control() -> Self {
        let mut d = Self::clash(1, Policy::Fair);
        d.field = None;
        d.id = "cfref".into();
        d.label = "交刃 · 凝霜 / 源技能对照".into();
        d.casts = vec![Cast {
            tick: 0,
            skill: "iceblade".into(),
            pos: [0., 0., -6.],
            yaw: 0,
        }];
        d
    }
    pub fn clash(i: usize, policy: Policy) -> Self {
        let i = i.min(4);
        let mut d = Self::demo(0, policy);
        d.id = format!(
            "{}{}",
            IDS[i],
            match policy {
                Policy::Independent => "r",
                Policy::Ordered => "o",
                Policy::Fair => "f",
            }
        );
        d.label = format!(
            "实战基础特效合集ⅩⅢ · 交刃 / {} / {}",
            SCENARIOS[i],
            policy.title()
        );
        d.casts.clear();
        let mut f = Field::default();
        let mut skills = Vec::new();
        let mut add = |tick, actor, skill: &str, target| {
            f.inputs.push(Input {
                tick,
                actor,
                skill: skill.into(),
                target,
            })
        };
        if i == 0 {
            skills.push(Skill::shade(0));
            for t in [0, 5, 12] {
                add(t, 0, "shcut", None);
            }
        } else if i == 4 {
            f.actors.clear();
            for n in 0..8 {
                let mut s = Skill::shade(n % 4);
                s.id = format!("blade{n}");
                // The ring is omnidirectional. Other blades face inwards.
                if let Action::Zone(z) = &mut s.tracks[1].action {
                    z.region = crate::anchor::Region::Circle { radius: 3. };
                }
                let angle = n as i32 * 45 - 180;
                let (sin, cos) = libm::sincos((angle as f64).to_radians());
                let mut a = Actor::new(&format!("剑士 {}", n + 1), 1, [2.5 * sin, 0., -2.5 * cos]);
                a.yaw = angle;
                a.gear.push(s.id.clone());
                add(0, n, &s.id, Some(8));
                f.actors.push(a);
                f.rules.insert(
                    s.id.clone(),
                    Rule {
                        grant: 1,
                        ..Default::default()
                    },
                );
                skills.push(s);
            }
            f.actors.push(Actor::new("首领", 2, [0.; 3]));
        } else {
            skills.push(frost());
            f.actors[0].name = "霜术师".into();
            f.actors[1].path = Target {
                from: [0., 0., 1.],
                to: [0., 0., 1.],
                travel: 1,
            };
            f.rules.insert(
                "iceblade".into(),
                Rule {
                    grant: 1,
                    projectile: true,
                    ..Default::default()
                },
            );
            add(0, 0, "iceblade", Some(1));
            if i == 1 {
                f.actors[1].path = Target {
                    from: [-1.5, 0., 1.],
                    to: [1.5, 0., 1.],
                    travel: 24,
                };
                f.actors.push(Actor::new("侧翼", 2, [4., 0., 1.]));
            } else if i == 2 {
                let mut s = Skill::shade(1);
                s.id = "shatter".into();
                s.label = "碎冰 · 上挑".into();
                skills.push(s);
                f.actors.push(Actor::new("剑士", 1, [0., 0., -1.5]));
                f.rules.insert(
                    "shatter".into(),
                    Rule {
                        need: 1,
                        ..Default::default()
                    },
                );
                for t in [8, 22, 35] {
                    add(t, 2, "shatter", Some(1));
                }
            } else {
                add(6, 0, "", None);
                add(12, 0, "iceblade", Some(1));
            }
        }
        d.slots = skills
            .into_iter()
            .map(|s| {
                let mut a = Slot::copy(s);
                a.require_target = true;
                a.cooldown = 12;
                a.range = 16;
                a
            })
            .collect();
        d.commands = [32, 70, 90, 70, 155][i];
        d.requests = [40, 80, 100, 80, 159][i];
        d.field = Some(f);
        d
    }
}
