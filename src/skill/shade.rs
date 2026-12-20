//! Four swappable strokes over the same rehearsal and hit track as Temper.
use super::*;
use crate::{
    effect::trajectory::{Form, Key, Settings},
    particle::Kind as K,
    style::{Ink, Look, Style},
};
pub const IDS: [&str; 5] = ["shcut", "shrise", "shspin", "shcross", "shfour"];
pub const PATTERNS: [&str; 4] = ["sharc", "shlift", "shring", "shpair"];
pub const NAMES: [&str; 5] = ["横斩", "上挑", "回旋", "交锋", "四式合练"];
pub const THEMES: [&str; 4] = ["ivory", "peach", "jade", "orchid"];

pub fn theme(i: usize) -> Style {
    let (a, b, chip, smoke) = match i {
        0 => ([1., 1., 0.98], [0.62, 0.80, 1.], K::Crit, K::Enchanted),
        1 => ([1., 0.81, 0.38], [1., 0.18, 0.08], K::Flame, K::Smoke),
        2 => ([0.41, 1., 0.84], [0.07, 0.54, 0.97], K::Snow, K::WhiteSmoke),
        _ => ([0.90, 0.77, 1.], [0.54, 0.13, 1.], K::Spark, K::Enchanted),
    };
    let make = |k| Ink::make(k, a, b);
    let mut edge = Ink::make(K::Dust, b, b);
    edge.scale = 0.87;
    let mut after = make(K::Transition);
    after.scale = 0.8;
    Style {
        format: "mc-particle-style".into(),
        schema_version: 1,
        minecraft_version: "1.21.8".into(),
        id: THEMES[i].into(),
        label: ["月白", "朱砂", "青碧", "紫电"][i].into(),
        inks: [make(K::Transition), edge, make(chip), after, make(smoke)],
    }
}
pub fn layer(s: &Settings, end: u32) -> Value {
    json!({"id":"stroke","label":s.form.title(),"role":"main",
        "source":{"type":"generator","kind":"trajectory","settings":s},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":end,"interval_ticks":1},
        "transform":{"translation":{"const":[0.,1.04,0.]}},
        "output":{"particle":"minecraft:dust_color_transition","config":{
            "color":{"const":[1.,1.,1.]},"to_color":{"const":[0.62,0.8,1.]},"scale":{"const":0.84}}}})
}
pub fn pattern(i: usize) -> Value {
    let mut s = Settings::default();
    let mut paths = vec![];
    match i {
        0 => {
            s.spacing = 0.14;
            s.edge_density = 0.58;
        }
        1 => {
            s.form = Form::Ribbon;
            s.sweep = 6;
            s.tail = 2;
            s.width = [0.03, 0.38, 0.02];
            s.spacing = 0.15;
            s.colors = [[0.99, 0.44, 0.18], [1., 0.94, 0.79], [1.; 3]];
            s.points = vec![
                [-1.35, -0.95, 1.48],
                [-0.65, -0.38, 2.51],
                [0., 0., 2.76],
                [0.52, 0.74, 2.69],
                [0.83, 1.8, 1.83],
            ];
            let mut points = s.points.clone();
            points[3] = [0.68, 1.12, 2.39];
            points[4] = [0.46, 2.28, 1.39];
            s.keys = vec![Key { tick: 5, points }];
        }
        2 => {
            s.start = -136.;
            s.angle = 320.;
            s.radius = 1.65;
            s.bulge = 0.17;
            s.rise = 0.68;
            s.tilt = -9.;
            s.sweep = 9;
            s.tail = 2;
            s.rows = 2;
            s.spacing = 0.21;
            s.edge_density = 0.92;
            s.width = [0.03, 0.29, 0.03];
            s.colors = [[0.27, 0.92, 1.], [0.8, 1., 1.], [0.55, 1., 0.57]];
        }
        _ => {
            s.spacing = 0.175;
            s.start = -39.;
            s.angle = 78.;
            s.tilt = 35.;
            s.rise = 0.1;
            s.sweep = 5;
            s.rows = 3;
            s.width = [0.04, 0.18, 0.04];
            s.edge_density = 0.40;
            s.tail = 1;
            let mut first = layer(&s, 5);
            first["id"] = json!("first");
            first["label"] = json!("交锋 · 左");
            paths.push(first);
            s.tilt = -35.;
            s.reverse = true;
        }
    }
    let mut last = layer(&s, s.sweep);
    last["label"] = json!(NAMES[i]);
    if i == 3 {
        last["schedule"]["start_tick"] = json!(2);
        last["schedule"]["end_tick"] = json!(7);
    }
    paths.push(last);
    for (n, (kind, label, count, speed, spread)) in [
        (K::Crit, "触点碎星", 14, 0.16, 0.23),
        (K::Enchanted, "命中余光", 3, 0.02, 0.15),
    ]
    .into_iter()
    .enumerate()
    {
        paths.push(json!({"id":format!("fleck{n}"),"label":label,"role":if n==0{"spark"}else{"impact"},
            "source":{"type":"points","points":[{"position":[0.,1.05,2.8]}]},
            "schedule":{"type":"once","at_tick":3+n},"output":{"particle":kind.id(),"count":{"const":count},
            "delta":{"const":[spread,spread,spread]},"speed":{"const":speed}}}));
    }
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
        "id":PATTERNS[i],"label":format!("掠影 · {}",NAMES[i]),"seed":26,"timeline":{"duration_ticks":12,"loop":false},"emitters":paths})
}
impl Skill {
    pub fn shade(i: usize) -> Self {
        let mut d = Self::temper(i);
        d.id = IDS[i].into();
        d.label = format!("掠影 · {}", NAMES[i]);
        d.assets.clear();
        let hit = d.tracks.pop().unwrap();
        d.tracks.clear();
        for j in 0..4 {
            if i != 4 && i != j {
                continue;
            }
            let key = PATTERNS[j];
            d.assets.insert(
                key.into(),
                Binding::copy(Kind::Pattern, key, Payload::single(pattern(j))),
            );
            let mut visual = Track::new(
                if j == i || j == 0 { "cut" } else { key },
                NAMES[j],
                12,
                Action::Visual {
                    asset: key.into(),
                    scale: 1.,
                    offset: [0.; 3],
                },
            );
            visual.looks.push(Look::Copy(Box::new(theme(j))));
            if i == 4 {
                visual.paint_slot = Some(j as u32 + 1);
            }
            d.tracks.push(visual);
        }
        d.tracks.push(hit);
        d
    }
}
