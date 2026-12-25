//! A small choreography exercise for each spatial rule.
use super::{field::*, space::*, *};
use crate::{
    flight::V,
    skill::{Binding, Kind, Payload, Track},
};
pub const SCENARIOS: [&str; 5] = [
    "转身 · 跟随朝向",
    "折返 · 飞剑追踪",
    "错身 · 冲刺回斩",
    "掩体 · 撞墙碎裂",
    "围猎 · 八路交叉",
];
pub const IDS: [&str; 5] = ["eturn", "efeint", "edash", "ewall", "ehunt"];
fn key(tick: u32, pos: V, yaw: f64, ease: Ease) -> Key {
    Key {
        tick,
        pos,
        yaw,
        ease,
    }
}
fn wall(min: [i32; 3], max: [i32; 3]) -> Obstacle {
    Obstacle {
        min,
        max,
        solid: true,
        profile: Default::default(),
    }
}
fn bind(f: &mut Field, id: &str, tracks: &[&str], b: Bind) {
    for name in tracks {
        f.space
            .bindings
            .entry(id.to_string())
            .or_default()
            .insert(name.to_string(), b);
    }
}
fn wake(s: &mut Skill) {
    let d = json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":"wake","label":"步痕","timeline":{"duration_ticks":22,"loop":false},
 "emitters":[{"id":"step","label":"双线","source":{"type":"points","points":[{"position":[-0.19,0.16,0.]},{"position":[0.19,0.16,0.]}]},
 "schedule":{"type":"repeating","start_tick":0,"end_tick":22,"interval_ticks":1},
 "output":{"particle":"minecraft:dust_color_transition","config":{"color":{"const":[0.25,0.84,1.]},"to_color":{"const":[0.09,0.19,0.42]},"scale":{"const":0.78}}}}]});
    s.assets.insert(
        "wake".into(),
        Binding::copy(Kind::Pattern, "wake", Payload::single(d)),
    );
    s.tracks.push(Track::new(
        "wake",
        "残影",
        0,
        Action::Visual {
            asset: "wake".into(),
            scale: 1.,
            offset: [0.; 3],
        },
    ));
}
impl Trial {
    pub fn evade(i: usize, policy: Policy) -> Self {
        let i = i.min(4);
        let mut d = Self::clash([0, 1, 0, 1, 4][i], policy);
        d.id = format!("{}{}", IDS[i], d.id.chars().last().unwrap());
        d.label = format!(
            "实战基础特效合集ⅩⅣ · 避锋 / {} / {}",
            SCENARIOS[i],
            policy.title()
        );
        let f = d.field.as_mut().unwrap();
        let a = &mut f.actors;
        f.inputs.truncate(if i == 4 { 8 } else { 1 });
        let follow = Bind::default();
        match i {
            0 => {
                a[0].yaw = 95;
                a[0].keys = vec![
                    key(5, [0., 0., -6.], 95., Ease::Hold),
                    key(15, [0., 0., -5.9], 0., Ease::Smooth),
                ];
                a.push(Actor::new("原朝向", 2, [-2.4, 0., -6.]));
                f.inputs[0].target = Some(1);
                wake(d.slots[0].snapshot.as_mut().unwrap());
                bind(f, "shcut", &["cut", "edge", "wake"], follow);
            }
            1 => {
                a[1].keys = vec![
                    key(10, [1.8, 0., 1.], 90., Ease::Out),
                    key(14, [1.8, 0., 1.], 90., Ease::Hold),
                    key(20, [-3.6, 0., 1.], 90., Ease::In),
                    key(36, [-5., 0., -1.], 110., Ease::Out),
                ];
                a[1].face = Face::Velocity;
                a[0].keys = vec![key(12, [0.5, 0., -5.], -10., Ease::Smooth)];
                a.truncate(2);
                bind(f, "iceblade", &["focus", "arrow"], follow);
            }
            2 => {
                a[0].keys = vec![
                    key(7, [0., 0., -6.], 0., Ease::Hold),
                    key(12, [0.45, 0.75, -2.8], 0., Ease::In),
                    key(15, [0., 0., -1.1], 180., Ease::Out),
                    key(23, [0., 0., -1.1], 180., Ease::Hold),
                ];
                wake(d.slots[0].snapshot.as_mut().unwrap());
                bind(f, "shcut", &["cut", "edge", "wake"], follow);
            }
            3 => {
                a.truncate(2);
                a[1].keys = vec![
                    key(8, [0., 0., 1.], 0., Ease::Out),
                    key(30, [0., 0., 1.], 0., Ease::Hold),
                ];
                f.space.obstacles.push(wall([-2, 0, -3], [2, 3, -2]));
                bind(f, "iceblade", &["arrow", "focus"], follow);
            }
            _ => {
                for (n, s) in d.slots.iter_mut().enumerate() {
                    let actor = &mut f.actors[n];
                    let p = actor.path.from;
                    let q = [1.9 * p[0] + p[2], 0., 1.9 * p[2] - p[0]];
                    actor.path.from = q;
                    actor.path.to = q;
                    actor.face = Face::Look(8);
                    actor.keys = vec![
                        key(9, [1.6 * p[0], 0., 1.6 * p[2]], 0., Ease::In),
                        key(15, p, 0., Ease::Out),
                        key(24, [-p[2], 0., p[0]], 0., Ease::Smooth),
                    ];
                    let skill = s.snapshot.as_mut().unwrap();
                    wake(skill);
                    bind(f, &s.id, &["cut", "edge", "wake"], follow);
                    f.rules.get_mut(&s.id).unwrap().cover = true;
                }
                f.space.obstacles = vec![
                    wall([-1, 0, 1], [1, 2, 2]),
                    wall([3, 0, -4], [4, 3, -3]),
                    wall([-4, 0, -4], [-3, 3, -3]),
                ];
            }
        }
        d
    }
    pub fn evade_reference(field: bool) -> Self {
        if !field {
            let mut d = Self::frost_control();
            d.id = "eref".into();
            d.label = "避锋 · 凝霜 / 四环境基准".into();
            return d;
        }
        let mut d = Self::clash(1, Policy::Fair);
        d.id = "ecalf".into();
        d.label = "避锋 · 凝霜 / 战场基准".into();
        let f = d.field.as_mut().unwrap();
        f.actors[1].keys = vec![
            key(12, [0., 0., 1.], 0., Ease::Linear),
            key(24, [1.5, 0., 1.], 0., Ease::Linear),
        ];
        bind(f, "iceblade", &["focus", "arrow"], Bind::default());
        d
    }
}
