use super::*;
pub const CASES: [&str; 5] = [
    "横斩 · 单次出剑",
    "霜印 · 飞行与延迟",
    "破阵 · 多目标判定",
    "交锋 · 四人混战",
    "论剑 · 八人同场",
];
pub const KEYS: [&str; 5] = ["tcut", "tice", "tbreak", "tcross", "tduel"];
impl Trial {
    pub fn demo(i: usize, policy: Policy) -> Self {
        let i = i.min(4);
        let mut frost = Skill::frost(0);
        frost.id = "iceblade".into();
        frost.label = "霜印 · 延时破冰".into();
        for tr in &mut frost.tracks {
            if let Action::Area { radius, .. } = tr.action {
                tr.action = Action::Zone(crate::skill::Zone {
                    region: crate::anchor::Region::Circle { radius },
                    feedback: false,
                    ..Default::default()
                });
            }
        }
        frost.training.targets = [0., 3.5]
            .map(|x| crate::flight::Target {
                from: [x, 0., 7.],
                to: [x, 0., 7.],
                travel: 1,
            })
            .to_vec();
        let mut slots: Vec<_> = vec![Skill::shade(0), frost, Skill::breach(0), Skill::shade(1)]
            .into_iter()
            .map(Slot::copy)
            .collect();
        let mut casts = vec![];
        if i < 3 {
            slots = vec![slots.remove(i)];
        }
        for (n, s) in slots.iter_mut().enumerate() {
            s.trigger = match n {
                0 => Trigger::Item,
                2 => Trigger::Timer,
                _ => Trigger::External,
            };
            s.cooldown = 12;
            s.require_target = s.id == "iceblade";
        }
        let count = if i < 3 {
            1
        } else if i == 3 {
            4
        } else {
            8
        };
        for n in 0..count {
            let x = if i < 3 { 0. } else { (n % 4) as f64 * 5. - 7.5 };
            casts.push(Cast {
                skill: slots[(n + n / 4) % slots.len()].id.clone(),
                tick: if i < 3 { 0 } else { (n / 4 * 2) as u32 },
                pos: [x, 0., if n < 4 { -6. } else { 2. }],
                yaw: 0,
            });
        }
        let suffix = match policy {
            Policy::Independent => 'r',
            Policy::Ordered => 'o',
            Policy::Fair => 'f',
        };
        Self {
            format: "mc-particle-trial".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            id: format!("{}{suffix}", KEYS[i]),
            label: format!(
                "实战基础特效合集Ⅻ · 试剑 / {} / {}",
                CASES[i],
                policy.title()
            ),
            commands: [12, 36, 96, 127, 155][i],
            requests: [19, 36, 96, 131, 159][i],
            hold: 1,
            policy,
            slots,
            casts,
            field: None,
        }
    }
}
