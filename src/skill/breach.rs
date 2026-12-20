//! Breach. One light wind-up Pattern, then a gameplay sweep. Only rehearsal
//! spawns violet target guides. Live damage stays with the author's callback.
use super::*;
use crate::flight::Target;
pub const IDS: [&str; 5] = ["brfront", "brexit", "bredge", "brmulti", "brcross"];
pub const NAMES: [&str; 5] = ["正面群击", "及时撤离", "边界判定", "多段保护", "交叉攻击"];
fn still(x: f64, y: f64, z: f64) -> Target {
    Target {
        from: [x, y, z],
        to: [x, y, z],
        travel: 1,
    }
}
impl Skill {
    pub fn breach(k: usize) -> Self {
        let mut d = Self::empty();
        d.id = IDS[k].into();
        d.label = format!("破阵 · {}", NAMES[k]);
        d.training.interval = 44;
        let mut z = Zone::default();
        let tr = &mut d.training;
        tr.targets = match k {
            1 => vec![
                Target {
                    from: [0., 0., 2.],
                    to: [0., 0., 7.],
                    travel: 20,
                },
                still(-1.8, 0., 2.5),
            ],
            2 => vec![
                still(0., 0., 5.),
                still(0., 0., 5. + 1. / 64.),
                still(-2., 1.5, 3.),
                still(2., 1.5 + 1. / 64., 3.),
                still(-3., 0., 1.),
            ],
            3 => {
                z.duration = 13;
                z.interval = 4;
                z.cooldown = 8;
                vec![
                    still(-1.25, 0., 3.),
                    Target {
                        from: [6., 0., 3.],
                        to: [2., 0., 3.],
                        travel: 28,
                    },
                ]
            }
            4 => {
                tr.instances = 4;
                tr.rounds = 6;
                tr.spacing = 3.;
                tr.fan = 38;
                z.duration = 9;
                z.interval = 4;
                z.cooldown = 0;
                vec![
                    still(-2.75, 0., 3.25),
                    still(2.75, 0., 3.25),
                    Target {
                        from: [-3., 0., 2.75],
                        to: [3., 0., 2.75],
                        travel: 32,
                    },
                    Target {
                        from: [0., 0., 2.],
                        to: [0., 0., 7.],
                        travel: 36,
                    },
                ]
            }
            _ => vec![
                still(-2., 0., 3.),
                still(0., 0., 4.),
                still(2., 0., 3.),
                still(0., 0., -1.5),
            ],
        };
        let charge = demo::wave(
            "brfocus",
            "剑势",
            "ring",
            12,
            [1.5, 0.25],
            15,
            [0.29, 0.76, 0.95],
        );
        d.assets.insert(
            "focus".into(),
            Binding::copy(Kind::Pattern, "brfocus", Payload::single(charge)),
        );
        d.tracks.push(Track::new(
            "ready",
            "收势",
            0,
            Action::Visual {
                asset: "focus".into(),
                scale: 1.,
                offset: [0., 0.17, 0.],
            },
        ));
        d.tracks.push(
            Track::new("sweep", "剑气横扫", 2, Action::Zone(z)).relative("ready", Signal::End),
        );
        d
    }
}
