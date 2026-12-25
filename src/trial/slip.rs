//! Stress cases for relative motion, occlusion and rendering independence.
use super::{field::*, space::*, *};
use crate::flight::ccd::Hurt;
pub const IDS: [&str; 5] = ["sgraze", "scross", "sblink", "sgap", "sraid"];
pub const SCENARIOS: [&str; 5] = [
    "擦锋 · 毫厘之间",
    "横穿 · 高速交错",
    "闪移 · 冲刺与瞬移",
    "越隙 · 半砖双门",
    "交错 · 八路齐射",
];
fn bolt(s: &mut Skill) -> &mut Value {
    &mut s
        .assets
        .get_mut("bolt")
        .unwrap()
        .snapshot
        .as_mut()
        .unwrap()
        .document["shots"][0]
}
fn moving(name: &str, z: f64, ease: Ease) -> Actor {
    let mut a = Actor::new(name, 2, [-1., 0., z]);
    for (tick, x) in [(18, -1.), (19, 1.)] {
        a.put(Key {
            tick,
            pos: [x, 0., z],
            yaw: 0.,
            ease,
        });
    }
    a
}
impl Trial {
    pub fn slip_reference(field: bool) -> Self {
        let mut d = Self::bounds_reference(field);
        d.id = if field { "scalf" } else { "sref" }.into();
        d.label = format!(
            "穿隙 · 凝霜 / {}基准",
            if field { "战场" } else { "四环境" }
        );
        let s = bolt(d.slots[0].snapshot.as_mut().unwrap());
        s["motion"] = json!("line");
        s["yaw"] = json!(0.);
        s["speed"] = json!(1.5);
        s["gravity"] = json!(0.);
        s["label"] = json!("穿隙 · 白矢");
        s["color"] = json!([0.87, 0.96, 1.]);
        d
    }
    pub fn slip(i: usize, policy: Policy) -> Self {
        let i = i.min(4);
        let mut d = Self::slip_reference(true);
        d.policy = policy;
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
            "实战基础特效合集ⅩⅥ · 穿隙 / {} / {}",
            SCENARIOS[i],
            policy.title()
        );
        d.commands = 45;
        d.requests = 50;
        let f = d.field.as_mut().unwrap();
        f.actors.truncate(1);
        let s = bolt(d.slots[0].snapshot.as_mut().unwrap());
        s["speed"] = json!(1.);
        match i {
            0 => {
                s["spacing"] = json!(0.4);
                f.actors.push(Actor::new("擦边", 2, [0.546875, 0., 1.5]));
                f.actors.push(Actor::new("界外", 2, [-0.578125, 0., 1.5]));
            }
            1 => {
                let mut a = moving("横穿", 1.5, Ease::Linear);
                a.hurt = Hurt::Sphere { radius: 0.18 };
                f.actors.push(a);
                f.actors.push(Actor::new("远端", 2, [3., 0., 1.5]));
            }
            2 => {
                f.actors.push(moving("瞬移 · 断开", 1.5, Ease::Hold));
                f.actors.push(moving("冲刺 · 连续", 1.5, Ease::Linear));
            }
            3 => {
                s["height"] = json!(0.75);
                s["radius"] = json!(0.18);
                f.actors[0].path.from[0] = -1.5;
                f.actors[0].path.to[0] = -1.5;
                for x in [-1.5, 1.5] {
                    let mut a = Actor::new("守卫", 2, [x, 0., 1.5]);
                    a.hurt = Hurt::Box {
                        width: 0.6,
                        height: 1.8,
                    };
                    f.actors.push(a);
                }
                f.actors.push(Actor::new("右路", 1, [1.5, 0., -6.]));
                f.inputs.push(Input {
                    tick: 0,
                    actor: 3,
                    skill: "iceblade".into(),
                    target: Some(2),
                });
                f.space.obstacles = vec![
                    Obstacle {
                        min: [-3, 0, -2],
                        max: [0, 1, -1],
                        solid: true,
                        profile: Profile::Lower,
                    },
                    Obstacle {
                        min: [-3, 1, -2],
                        max: [0, 2, -1],
                        solid: true,
                        profile: Profile::Upper,
                    },
                    Obstacle {
                        min: [0, 0, -2],
                        max: [3, 1, -1],
                        solid: true,
                        profile: Profile::South,
                    },
                ];
                d.commands = 50;
                d.requests = 54;
            }
            _ => {
                let mut template = d.slots[0].snapshot.clone().unwrap();
                template.tracks.retain(|t| {
                    matches!(
                        t.id.as_str(),
                        "focus" | "power" | "arrow" | "impact" | "mark" | "wall"
                    )
                });
                let mut base = Self::clash(4, policy);
                let group = base.field.as_mut().unwrap();
                for (n, slot) in base.slots.iter_mut().enumerate() {
                    let a = &mut group.actors[n];
                    a.path.from = a.path.from.map(|c| c * 2.4);
                    a.path.to = a.path.from;
                    a.put(Key {
                        tick: 12,
                        pos: a.path.from.map(|c| c * 0.875),
                        yaw: a.yaw as f64,
                        ease: Ease::Smooth,
                    });
                    let mut sk = template.clone();
                    sk.id = slot.id.clone();
                    let s = bolt(&mut sk);
                    s["color"] = if n % 2 == 0 {
                        json!([0.28, 0.85, 1.])
                    } else {
                        json!([1., 0.72, 0.29])
                    };
                    s["radius"] = json!(0.26);
                    slot.snapshot = Some(sk);
                    group.rules.get_mut(&slot.id).unwrap().projectile = true;
                    group
                        .space
                        .bindings
                        .insert(slot.id.clone(), f.space.bindings["iceblade"].clone());
                }
                let target = &mut group.actors[8];
                target.hurt = Hurt::Box {
                    width: 1.,
                    height: 2.,
                };
                target.put(Key {
                    tick: 16,
                    pos: [-0.125, 0., 0.],
                    yaw: 0.,
                    ease: Ease::Linear,
                });
                target.put(Key {
                    tick: 17,
                    pos: [0.125, 0., 0.],
                    yaw: 0.,
                    ease: Ease::Linear,
                });
                group.space.obstacles.push(Obstacle {
                    min: [-1, 0, 2],
                    max: [1, 2, 3],
                    solid: true,
                    profile: Profile::Full,
                });
                d.slots = base.slots;
                d.field = base.field;
                d.commands = 148;
                d.requests = 152;
            }
        }
        d
    }
}
