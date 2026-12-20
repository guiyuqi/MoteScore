use super::*;
use crate::flight::Target;
pub const IDS: [&str; 5] = ["icecast", "icemove", "icewall", "icecut", "ice12"];
pub const NAMES: [&str; 5] = ["正常命中", "移动目标", "撞墙消散", "蓄力打断", "十二路并发"];
fn pattern(id: &str, label: &str, ticks: u32, emitters: Value) -> Value {
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8","id":id,"label":label,"timeline":{"duration_ticks":ticks,"loop":false},"emitters":emitters})
}
fn output(color: V) -> Value {
    json!({"particle":"minecraft:dust","config":{"color":{"const":color},"scale":{"const":0.78}}})
}
pub(super) fn wave(
    id: &str,
    label: &str,
    kind: &str,
    n: u32,
    r: [f64; 2],
    ticks: u32,
    color: V,
) -> Value {
    pattern(
        id,
        label,
        ticks,
        json!([{"id":"ice","label":label,"source":{"type":"generator","kind":kind,"settings":{
       "count":{"const":n},"radius":{"keyframes":[{"tick":0,"value":r[0],"easing":"linear"},{"tick":ticks-1,"value":r[1],"easing":"step"}]}}},
       "schedule":{"type":"repeating","start_tick":0,"end_tick":ticks,"interval_ticks":2},"output":output(color)}]),
    )
}
fn spines() -> Payload {
    let mut spikes = vec![];
    for j in 0..6 {
        let (x, z) = libm::sincos(j as f64 * std::f64::consts::PI / 3.);
        spikes.push(json!({"id":format!("tip{j}"),"label":"冰刺","source":{"type":"generator","kind":"line","settings":{
        "count":{"const":5},"start":{"const":[x*0.5,0.,z*0.5]},"end":{"const":[x*1.05,1.7+(j%2) as f64*0.5,z*1.05]}}},
        "schedule":{"type":"repeating","start_tick":j%3,"end_tick":7,"interval_ticks":3},"output":output([0.57,0.91,1.])}));
    }
    let patterns = BTreeMap::from([
        (
            "icetips".into(),
            pattern("icetips", "六棱冰刺", 7, json!(spikes)),
        ),
        (
            "icehalo".into(),
            wave(
                "icehalo",
                "冰纹",
                "ring",
                18,
                [0.18, 1.65],
                7,
                [0.23, 0.55, 1.],
            ),
        ),
    ]);
    Payload {
        patterns,
        document: json!({"format":"mc-particle-scene","schema_version":1,"minecraft_version":"1.21.8",
        "id":"iceburst","label":"破印","duration_ticks":9,"loop":false,
        "clips":[{"effect":"icehalo","label":"冰纹","lane":1,"start":0,"length":7},
        {"effect":"icetips","label":"冰刺","lane":2,"start":2,"length":7}]}),
    }
}
impl Skill {
    pub fn frost(k: usize) -> Self {
        let mut d = Self::empty();
        d.id = IDS[k].into();
        d.label = format!("霜印 · {}", NAMES[k]);
        if k == 3 {
            d.training.interrupt = Some(6);
        }
        if k == 4 {
            d.training.instances = 12;
            d.training.rounds = 8;
        }
        let mut flight = Flight::preset(usize::from(k == 1));
        flight.id = match k {
            1 => "icechase",
            2 => "icebrick",
            _ => "icebolt",
        }
        .into();
        flight.label = "寒霜箭".into();
        let s = &mut flight.shots[0];
        s.accel = 0.;
        s.speed = 0.8;
        s.ticks = 18;
        s.range = 14.;
        s.height = 1.;
        s.color = [0.31, 0.85, 1.];
        s.wall = (k == 2).then_some(4.);
        s.targets = vec![if k == 1 {
            Target {
                from: [-1.8, 1., 10.],
                to: [1.8, 1., 10.],
                travel: 18,
            }
        } else {
            Target {
                from: [0., 1., 7.],
                to: [0., 1., 7.],
                travel: 1,
            }
        }];
        d.assets.insert(
            "bolt".into(),
            Binding::copy(Kind::Flight, &flight.id, Payload::single(json!(flight))),
        );
        d.assets.insert(
            "burst".into(),
            Binding::copy(Kind::Scene, "iceburst", spines()),
        );
        for (key, doc) in [
            (
                "charge",
                wave(
                    "icefocus",
                    "聚霜",
                    "ring",
                    14,
                    [1.15, 0.15],
                    11,
                    [0.39, 0.72, 1.],
                ),
            ),
            (
                "shard",
                wave(
                    "iceshard",
                    "碎晶",
                    "sphere",
                    10,
                    [0.12, 0.82],
                    5,
                    [0.83, 0.97, 1.],
                ),
            ),
            (
                "warn",
                wave(
                    "icewarn",
                    "束环",
                    "ring",
                    24,
                    [1.65, 0.34],
                    11,
                    [0.18, 0.84, 1.],
                ),
            ),
            (
                "mist",
                wave(
                    "icemist",
                    "余雾",
                    "sphere",
                    8,
                    [0.4, 1.18],
                    9,
                    [0.68, 0.81, 1.],
                ),
            ),
        ] {
            d.assets.insert(
                key.into(),
                Binding::copy(
                    Kind::Pattern,
                    doc["id"].as_str().unwrap(),
                    Payload::single(doc.clone()),
                ),
            );
        }
        let visual = |key: &str, y| Action::Visual {
            asset: key.into(),
            scale: 1.,
            offset: [0., y, 0.],
        };
        d.tracks = vec![
            Track::new("focus", "聚霜", 0, visual("charge", 1.)),
            Track::new("power", "蓄力完成", 11, Action::Power { value: 120 }),
            Track::new(
                "arrow",
                "寒霜箭",
                12,
                Action::Projectile {
                    asset: "bolt".into(),
                    lane: 1,
                },
            ),
            Track::new("impact", "命中碎晶", 0, visual("shard", 0.)).relative("arrow", Signal::Hit),
            Track::new(
                "mark",
                "霜印回调",
                0,
                Action::Callback {
                    function: String::new(),
                },
            )
            .relative("arrow", Signal::Hit),
            Track::new("warning", "收束预警", 0, visual("warn", -0.91))
                .relative("arrow", Signal::Hit),
            Track::new(
                "zone",
                "范围判定",
                10,
                Action::Area {
                    radius: 1.65,
                    callback: String::new(),
                },
            )
            .relative("arrow", Signal::Hit),
            Track::new("bloom", "破印冰刺", 10, visual("burst", -0.91))
                .relative("arrow", Signal::Hit),
            Track::new("mist", "冰雾消散", 1, visual("mist", 0.)).relative("bloom", Signal::End),
            Track::new("wall", "撞墙碎裂", 0, visual("shard", 0.)).relative("arrow", Signal::Block),
            Track::new("lost", "脱锁消散", 0, visual("mist", 0.)).relative("arrow", Signal::Lost),
        ];
        d
    }
}
