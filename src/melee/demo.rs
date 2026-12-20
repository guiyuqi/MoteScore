use super::*;
pub const STEMS: [&str; 5] = ["mchain", "mchase", "mice", "mclash", "mhunt"];
pub const NAMES: [&str; 5] = ["连击", "追猎", "碎冰", "混战", "围猎"];
pub const VERSIONS: [&str; 3] = ["独立原始", "顺序共享", "动态智能"];
fn skill(i: usize) -> Ability {
    let (id, name, kind, windup, life, radius, speed) = match i {
        0 => ("slash", "轻斩", Kind::Blade, 1, 12, 3.6, 0.4),
        1 => ("curve", "曲刃", Kind::Blade, 2, 13, 4., 0.4),
        2 => ("ice", "寒霜箭", Kind::Bolt, 2, 30, 0.58, 0.55),
        3 => ("dash", "疾影", Kind::Dash, 1, 17, 0.65, 0.85),
        _ => ("wave", "震地", Kind::Nova, 12, 8, 5.3, 0.5),
    };
    Ability {
        id: id.into(),
        name: name.into(),
        kind,
        windup,
        life,
        radius,
        speed,
        urgent: i == 4,
        give: if i == 2 { 1 } else { 0 },
        consume: if i == 1 { 1 } else { 0 },
        ttl: 22,
        pattern: if i < 2 {
            Some(crate::skill::veil::pattern(i))
        } else {
            None
        },
    }
}
impl Melee {
    pub fn cast(&mut self, t: u32, skill: usize, from: usize, to: usize) -> u32 {
        let id = self.next_id();
        self.insert(
            t,
            Input::Cast {
                id,
                skill,
                from,
                to,
            },
        );
        id
    }
    pub fn demo(i: usize, policy: Policy) -> Self {
        let pos = match i {
            0 => vec![[0., -4.], [0., -1.35]],
            1 => vec![[-4., -5.], [-4., 3.], [3., -5.], [3., 3.]],
            2 => vec![[-4., -4.], [2.4, -1.], [0., 0.]],
            3 => vec![[-1.6, -2.], [-1.6, 1.], [1.6, 1.], [1.6, -2.]],
            _ => vec![
                [0., 0.],
                [-2., -2.],
                [2., -2.],
                [2., 2.],
                [-2., 2.],
                [-5.5, -3.],
                [5.5, -3.],
                [-5.5, 3.],
                [5.5, 3.],
            ],
        };
        let mut d = Self {
            format: "mc-particle-melee".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            label: format!("乱战 · {}", NAMES[i]),
            id: format!(
                "{}{}",
                STEMS[i],
                match policy {
                    Policy::Independent => "r",
                    Policy::Ordered => "o",
                    Policy::Fair => "f",
                }
            ),
            seed: 7,
            length: [64, 82, 84, 136, 196][i],
            policy,
            commands: [16, 21, 40, 54, 108][i],
            requests: [18, 26, 48, 66, 126][i],
            hold: 2,
            actors: pos
                .into_iter()
                .enumerate()
                .map(|(j, pos)| Actor {
                    name: if j == 0 && i == 4 {
                        "首领".into()
                    } else {
                        format!("角色 {}", j + 1)
                    },
                    pos,
                })
                .collect(),
            obstacles: vec![],
            skills: (0..5).map(skill).collect(),
            actions: vec![],
        };
        match i {
            0 => {
                for base in [0, 26] {
                    for offset in [0, 3, 6] {
                        d.cast(base + offset, 0, 0, 1);
                    }
                }
            }
            1 => {
                d.obstacles.push([3., -0.5]);
                for base in [0, 31] {
                    d.cast(base, 2, 0, 1);
                    d.cast(base + 1, 2, 2, 3);
                    for j in 1..=13 {
                        d.insert(
                            base + 2 + j,
                            Input::Move {
                                who: 1,
                                pos: [
                                    if base == 0 {
                                        -4. + j as f64 * 0.22
                                    } else {
                                        -1.14 - j as f64 * 0.22
                                    },
                                    3.,
                                ],
                            },
                        );
                    }
                }
                d.cast(56, 3, 0, 1);
                d.insert(61, Input::Leave { who: 1 });
            }
            2 => {
                for base in [0, 34] {
                    d.cast(base, 2, 0, 2);
                    d.cast(base + 11, 1, 1, 2);
                    d.cast(base + 12, 1, 1, 2);
                }
                d.insert(
                    65,
                    Input::Mark {
                        who: 2,
                        channel: 1,
                        ttl: 2,
                    },
                );
                d.cast(66, 1, 1, 2);
            }
            3 => {
                for j in 0..4 {
                    for t in (j as u32..121).step_by([12, 17, 13, 19][j]) {
                        d.cast(t, [0, 2, 1, 3][j], j, (j + 1) % 4);
                    }
                }
                let ticket = d.cast(24, 4, 1, 2);
                d.insert(29, Input::Pause { id: ticket });
                d.insert(34, Input::Resume { id: ticket });
                let ticket = d.cast(74, 4, 3, 2);
                d.insert(82, Input::Cancel { id: ticket });
            }
            _ => {
                for r in 0..6 {
                    let base = r * 31;
                    d.cast(base, 4, 0, 1);
                    for j in 1..=8 {
                        d.cast(
                            base + if j < 5 { 6 + (j as u32 + r) % 3 } else { 1 },
                            if j < 5 { j % 2 } else { 2 },
                            j,
                            0,
                        );
                    }
                    d.cast(base + 16, 1, 1, 0);
                    d.cast(base + 19, 3, 6, 0);
                    if r >= 3 {
                        d.cast(base + 12, 4, 0, 2);
                    }
                }
            }
        }
        d
    }
}
