//! Playable examples for the warning and area pipeline.
use super::{field::*, space::*, *};
use crate::{
    anchor::Region,
    skill::{
        Warning,
        warning::{Animation, Surface},
    },
};
pub const SCENARIOS: [&str; 5] = ["定点落印", "追踪锁圈", "转身扇斩", "隔墙冲击", "八路交叠"];
pub const IDS: [&str; 5] = ["bseal", "bseek", "bturn", "bwall", "braid"];
fn wall(min: [i32; 3], max: [i32; 3]) -> Obstacle {
    Obstacle {
        min,
        max,
        solid: true,
        profile: Default::default(),
    }
}
impl Trial {
    pub fn bounds(i: usize, policy: Policy) -> Self {
        let i = i.min(4);
        let mut d = Self::evade(if i == 4 { 4 } else { 2 }, policy);
        d.id = format!("{}{}", IDS[i], d.id.chars().last().unwrap());
        d.label = format!(
            "实战基础特效合集ⅩⅤ · 示界 / {} / {}",
            SCENARIOS[i],
            policy.title()
        );
        let f = d.field.as_mut().unwrap();
        let mut bind = Bind::default();
        if i != 4 {
            d.commands = 42;
            d.requests = 46;
            f.space = Space::default();
            let actor = |name, x, z| Actor::new(name, 2, [x, 0., z]);
            f.actors = vec![
                Actor::new("剑士", 1, [0., 0., -2.]),
                actor("圈内", 1.5, -1.),
                actor("圈外", -3.5, -2.),
            ];
            let keys = |tick, x, z, yaw| Key {
                tick,
                pos: [x, 0., z],
                yaw,
                ease: Ease::Smooth,
            };
            match i {
                0 => {
                    f.space.obstacles =
                        vec![wall([-6, -1, -6], [6, 0, 5]), wall([1, 0, -4], [4, 1, 1])];
                    f.actors[1] = Actor::new("台上", 2, [1.5, 1., -1.]);
                    bind.lock = Some(0);
                }
                1 => {
                    f.actors[1] = actor("脱离", -2.6, 0.);
                    f.actors[1].keys = vec![keys(10, 0., 0., 0.), keys(15, 3.8, 0., 0.)];
                    f.actors[2] = actor("误入", 1., 0.6);
                    f.inputs[0].target = Some(1);
                    bind = Bind {
                        source: Source::Target,
                        turn: Turn::World,
                        lock: Some(10),
                        ..Default::default()
                    };
                }
                2 => {
                    f.actors[0].yaw = 90;
                    f.actors[0].keys = vec![keys(3, 0., -2., 90.), keys(14, 0., -2., 0.)];
                    f.actors[1] = actor("正面", 0., 0.5);
                    f.actors[2] = actor("侧翼", -2.5, -2.);
                }
                _ => {
                    f.actors[0] = Actor::new("剑士", 1, [0.25, 0., -3.25]);
                    f.actors[1] = actor("墙后", 1.75, 1.5);
                    f.actors[2] = actor("开阔处", -1.75, 1.5);
                    f.space.obstacles = vec![
                        wall([0, 0, -1], [4, 3, 0]),
                        wall([-6, -1, -6], [6, 0, 5]),
                        wall([-4, 0, 1], [-2, 1, 4]),
                    ];
                }
            }
        } else {
            f.space.obstacles.truncate(1);
        }
        for (n, s) in d.slots.iter_mut().enumerate() {
            let sk = s.snapshot.as_mut().unwrap();
            if i < 4 {
                sk.assets.clear();
                sk.tracks.retain(|k| k.id == "edge");
            }
            let k = sk.tracks.iter_mut().find(|k| k.id == "edge").unwrap();
            k.after = None;
            k.on = Signal::Start;
            k.delay = 15;
            let Action::Zone(z) = &mut k.action else {
                unreachable!()
            };
            z.region = match i {
                1 => Region::Circle { radius: 2. },
                2 => Region::Sector {
                    radius: 3.4,
                    angle: 86,
                },
                3 => Region::Lane {
                    width: 6.,
                    length: 6.,
                },
                _ => Region::Circle { radius: 3. },
            };
            let key = sk.warn("edge", 15).unwrap();
            let k = sk.tracks.iter_mut().find(|k| k.id == key).unwrap();
            let Action::Warning(w) = &mut k.action else {
                unreachable!()
            };
            w.animation = [
                Animation::Contract,
                Animation::Countdown,
                Animation::Scan,
                Animation::Expand,
                Animation::Chase,
            ][i];
            w.surface = [
                Surface::Drape,
                Surface::Plane,
                Surface::Plane,
                Surface::Ledge,
                Surface::Plane,
            ][i];
            w.points = if i == 4 { 16 } else { 32 };
            w.interval = if i == 4 { 4 } else { 2 };
            if i == 4 {
                k.contour.as_mut().unwrap().points = 6;
                w.color = if n % 2 == 0 {
                    [0.14, 0.83, 1.]
                } else {
                    [1., 0.47, 0.12]
                };
            }
            let binds = f.space.bindings.entry(s.id.clone()).or_default();
            binds.remove("edge");
            binds.insert(key, bind);
            f.rules.entry(s.id.clone()).or_default().cover = i == 3 || (i == 4 && n == 0);
        }
        d
    }
    pub fn bounds_reference(field: bool) -> Self {
        let mut d = Self::evade_reference(field);
        d.id = if field { "bcalf" } else { "bref" }.into();
        d.label = format!(
            "示界 · 凝霜 / {}基准",
            if field { "战场" } else { "四环境" }
        );
        let sk = d.slots[0].snapshot.as_mut().unwrap();
        sk.assets.remove("warn");
        for k in &mut sk.tracks {
            match k.id.as_str() {
                "warning" => {
                    k.action = Action::Warning(Warning {
                        area: "zone".into(),
                        lead: 10,
                        points: 24,
                        lift: -0.91,
                        ..Default::default()
                    })
                }
                "zone" => {
                    k.after = Some("warning".into());
                    k.on = Signal::End;
                    k.delay = 0;
                }
                _ => {}
            }
        }
        d
    }
}
