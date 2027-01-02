//! A wake reuses existing sites. Moving the contact changes both the
//! location and the time of the response, independently of the wingbeat.
use super::{V, Value, json, swarm};
use anyhow::{Result, ensure};

fn part_shadows(c: &mut Value) {
    // Ease the inner pair apart in depth. Keep the lead bird untouched.
    c["nudges"] = json!([
        {"member":"dusk","start":36,"end":96,"offset":[-0.37,0.15,-0.22]},
        {"member":"dusk","start":78,"end":162,"offset":[-0.12,0.42,-1.22]},
        {"member":"jade","start":42,"end":94,"offset":[0.22,-0.23,-0.62]},
        {"member":"jade","start":70,"end":150,"offset":[0.02,0.05,-0.88]},
        {"member":"peach","start":54,"end":174,"offset":[0.,-0.08,1.12]},
        {"member":"gold","start":32,"end":110,"offset":[0.73,0.38,0.2]},
        {"member":"gold","start":122,"end":178,"offset":[0.21,0.85,0.]}
    ]);
}

fn surf(c: &mut Value) {
    c["wakes"] = json!([
        {"id":"glaze","kind":"plane","members":["jade"],"center":[0.,2.2,0.],"start":84,"end":136,
          "pattern":"ring","duration":28,"points":5,"scale":0.53,"size":1.42,"color":[0.21,0.95,1.]},
        {"id":"amber","kind":"plane","members":["peach"],"center":[0.,2.2,0.],"start":84,"end":136,
          "pattern":"ring","duration":28,"points":5,"scale":0.53,"size":1.25,"color":[1.,0.69,0.29]},
        {"id":"reunion","kind":"merge","start":180,"end":210,"first":true,"pattern":"arc",
          "duration":25,"size":1.6,"points":9,"scale":0.48,"color":[1.,0.82,0.37]}
    ]);
}

const POOL: V = [0., 1.7, 0.];

fn wings(d: &mut Value, brief: bool) {
    swarm::draw(d, brief);
    d["components"][0]["label"] = json!(if brief {
        "轻沾 · 两翼"
    } else {
        "剪水 · 五翼"
    });
    for wing in d["emitters"].as_array_mut().unwrap().iter_mut().take(2) {
        wing["source"]["settings"]["style"]["colors"] = json!([
            [0, [1., 0.86, 0.54]],
            [0.28, [0.96, 1., 1.]],
            [0.69, [0.39, 0.93, 0.94]],
            [1, [0.24, 0.44, 0.88]]
        ]);
    }
}

// Author the bottom of each swoop, letting the water level decide its
// actual contact time. Each shoulder has its own lane and bank.
fn swoop(d: &mut Value, brief: bool) {
    swarm::flight(d, brief);
    let c = &mut d["components"][0];
    let mut clips = vec![];
    let long = [
        ("swift", 127, 0., 0.52, 1.),
        ("dusk", 157, -4.01, -0.94, 1.),
        ("jade", 67, -2.06, 0.25, -1.),
        ("peach", 97, 2.14, -0.35, 1.),
        ("gold", 187, 4.13, -0.67, -1.),
    ];
    let short = [
        ("swift", 97, -1.12, 0.3, 1.),
        ("peach", 97, 2.45, -1.6, -1.),
    ];
    let lanes = if brief {
        short.as_slice()
    } else {
        long.as_slice()
    };
    for (i, &(member, t, x, z, side)) in lanes.iter().enumerate() {
        let high = brief && i == 1;
        let floor = if high { 3.4 } else { 1.27 };
        let (start_y, depth) = match member {
            "jade" => (3.63, 5.08),
            "peach" if !brief => (5.82, 4.74),
            "dusk" | "peach" => (5., 4.2),
            _ => (4.4, 4.2),
        };
        let lane = [
            (0, [x - side * 0.05, start_y, z - depth]),
            (
                t - 24,
                [x - side * 0.21, if high { 4.87 } else { 3.37 }, z - 1.27],
            ),
            (t, [x, floor, z]),
            (
                t + 24,
                [x + side * 0.45, if high { 4.68 } else { 3.07 }, z + 0.53],
            ),
            (t + 55, [x + side * 0.19, 4.18, z - 0.74]),
            (
                if brief { 174 } else { 300 },
                [x * 0.94, 4.54 + (i % 2) as f64 * 0.66, z - 4.61],
            ),
        ];
        let keys = lane.map(|(tick, point)| json!({"tick":tick,"form":"custom","points":[point]}));
        clips.push(json!({"id":format!("dive_{member}"),"members":[member],"start":0,"end":319,"matching":"fixed","keys":keys}));
        let mut turns = vec![];
        // Local heading relative to the lead's gradual turn out of the pool.
        let scale = if brief {
            0.92
        } else if i == 0 {
            0.76
        } else {
            0.89
        };
        let end = if brief { 174 } else { 300 };
        for (tick, [pitch, yaw, bank]) in attitude(t, end) {
            let relative = if i == 0 {
                [pitch, yaw, bank]
            } else {
                let home_tick = if brief { 97 } else { 127 };
                let origin = lead_pose(tick, home_tick, end);
                [
                    pitch - origin[0],
                    side * yaw - origin[1],
                    side * bank - origin[2],
                ]
            };
            let size = if i == 0 && tick > t + 55 {
                scale * 0.75
            } else {
                scale
            };
            turns.push(json!({"tick":tick,"rotation":relative,"scale":size}));
        }
        let target = if i == 0 {
            &mut *c
        } else {
            &mut c["instances"][i - 1]
        };
        target["motion"] = json!({"keys":turns});
    }
    c["formation"] = json!({"clips":clips});
}

fn attitude(t: u32, end: u32) -> [(u32, V); 6] {
    [
        (0, [-9., 10., -4.]),
        (t - 24, [7., 18., -8.]),
        (t, [1., 26., 3.]),
        (t + 24, [-17., 70., 23.]),
        (t + 55, [11., 152., 7.]),
        (end, [14., 174., 0.]),
    ]
}

fn lead_pose(tick: u32, t: u32, end: u32) -> V {
    let keys = attitude(t, end);
    for w in keys.windows(2) {
        let [(a, p), (b, q)] = [w[0], w[1]];
        if tick <= b {
            let u = f64::from(tick - a) / f64::from(b - a);
            let s = u * u * (3. - 2. * u);
            return std::array::from_fn(|i| p[i] + (q[i] - p[i]) * s);
        }
    }
    keys[5].1
}

fn touches(c: &mut Value, brief: bool) {
    let mut rules = vec![json!({
        "id":"ripple","kind":"plane","center":POOL,"pattern":"ring","duration":26,
        "points":if brief{4}else{7},"size":if brief{1.27}else{1.44},"scale":0.48,
        "color":[0.33,0.91,1.]
    })];
    if !brief {
        rules.push(json!({
            "id":"spray","kind":"plane","center":POOL,"pattern":"splash","duration":12,
            "points":3,"size":0.72,"scale":0.45,"inherit":0.16,"color":[1.,0.78,0.29]
        }));
    }
    c["wakes"] = rules.into();
}

fn exercise(d: &mut Value, name: &str) {
    swarm::exercise(d, name);
    let c = &mut d["components"][0];
    let (positions, rule) = match name {
        "触水" => (
            [
                [-1.4, 1.67, 0.06],
                [-0.81, 4.45, -0.58],
                [1.68, 3.69, -0.54],
                [3.19, 4.02, 0.97],
            ],
            json!({"id":"drop","kind":"plane","members":["blue"],"center":POOL,"pattern":"ring","size":1.35,"color":[0.34,0.93,1.]}),
        ),
        "相遇" => (
            [
                [-0.46, 2.45, 0.11],
                [-1.86, 4.28, -0.74],
                [1.86, 4.28, 0.74],
                [0.46, 2.45, -0.11],
            ],
            json!({"id":"greet","kind":"near","members":["blue","red"],"radius":1.06,"pattern":"arc","size":1.32,"color":[1.,0.67,0.25]}),
        ),
        _ => (
            [
                [-1.22, 2.62, -0.36],
                [-0.45, 3.67, 0.98],
                [0.45, 3.67, 0.98],
                [1.22, 2.62, -0.36],
            ],
            json!({"id":"sing","kind":"arrive","center":[0.,3.,0.],"radius":1.39,"pattern":"star","size":1.45,"color":[1.,0.84,0.37]}),
        ),
    };
    c["formation"] = json!({"clips":[{"id":"voices","members":["blue","green","rose","red"],"start":0,"end":319,"matching":"fixed","keys":[
        {"tick":0,"form":"line","spacing":2.43,"offset":[0.,4.46,-2.1]},
        {"tick":66,"form":"line","spacing":2.24,"offset":[0.,3.74,-0.91]},
        {"tick":108,"form":"custom","points":positions},
        {"tick":159,"form":"guide","points":[[-3.15,2.44,0.31],[0.,4.72,-1.07],[3.15,2.44,0.31]]},
        {"tick":237,"form":"line","spacing":1.74,"offset":[0.,4.22,-2.53]}
    ]}]});
    c["wakes"] = json!([rule]);
    let w = &mut c["wakes"][0];
    w["duration"] = json!(32);
    w["points"] = json!(4);
    w["scale"] = json!(0.45);
    w["first"] = json!(true);
}

// UI steps

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let c = &d["components"][0];
    if c["id"] != "swift"
        || !d["components"].as_array().is_some_and(|v| v.len() == 1)
        || c.get("wakes").is_some()
        || c.get("encounter").is_some()
    {
        return &[];
    }
    let Some(copies) = c["instances"].as_array() else {
        return &[];
    };
    let blank = copies.is_empty() && c.get("motion").is_none() && c.get("formation").is_none();
    let names = |list: &[&str]| {
        copies
            .iter()
            .map(|v| v["id"].as_str().unwrap_or(""))
            .eq(list.iter().copied())
    };
    let five = names(&["dusk", "jade", "peach", "gold"]);
    let two = names(&["peach"]);
    let routed = |n: usize| {
        c["motion"].is_object()
            && c["formation"]["clips"]
                .as_array()
                .is_some_and(|v| v.len() == n)
    };
    match c["label"].as_str() {
        Some("燕阵 · 五翼") if five && routed(4) => {
            if c.get("nudges").is_none() {
                &["燕阵错影"]
            } else {
                &["燕阵掠波"]
            }
        }
        Some("剪水 · 五翼") if blank => &["五燕俯冲"],
        Some("轻沾 · 两翼") if blank => &["单燕俯冲"],
        Some("剪水 · 五翼") if five && routed(5) => &["水纹飞珠"],
        Some("轻沾 · 两翼") if two && routed(2) => &["一点微澜"],
        _ => &[],
    }
}

pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let tick = match name {
        "剪水青翼" | "轻沾青翼" => {
            ensure!(
                d["emitters"][0]["id"] == "empty_canvas"
                    && d["emitters"].as_array().is_some_and(|v| v.len() == 1)
                    && d.get("components").is_none(),
                "请从空白造型开始"
            );
            wings(d, name == "轻沾青翼");
            48
        }
        "折翼触水" | "相遇" | "齐鸣" => {
            let mut blank = json!({});
            super::study("一笔起线", &mut blank);
            ensure!(
                d["emitters"] == blank["emitters"] && d.get("components").is_none(),
                "请从空白造型点「一笔起线」"
            );
            exercise(d, name.strip_prefix("折翼").unwrap_or(name));
            120
        }
        "五燕俯冲" | "单燕俯冲" | "水纹飞珠" | "一点微澜" | "燕阵错影" | "燕阵掠波" =>
        {
            ensure!(
                offer(d).contains(&name),
                "请先完成前一步，已有动作和事件会保留"
            );
            match name {
                "五燕俯冲" | "单燕俯冲" => {
                    swoop(d, name == "单燕俯冲");
                    90
                }
                "燕阵错影" => {
                    part_shadows(&mut d["components"][0]);
                    122
                }
                "燕阵掠波" => {
                    surf(&mut d["components"][0]);
                    122
                }
                _ => {
                    touches(&mut d["components"][0], name == "一点微澜");
                    102
                }
            }
        }
        _ => return Ok(None),
    };
    Ok(Some((tick, 0)))
}

#[test]
fn skim93_never_replaces_an_existing_flight_or_rule() -> Result<()> {
    let mut d = json!({"emitters":[{"id":"empty_canvas"}]});
    apply("剪水青翼", &mut d)?;
    apply("五燕俯冲", &mut d)?;
    apply("水纹飞珠", &mut d)?;
    d["components"][0]["wakes"][0]["size"] = json!(1.5);
    let before = d.clone();
    for name in ["五燕俯冲", "水纹飞珠", "燕阵掠波", "燕阵错影"] {
        assert!(apply(name, &mut d).is_err());
    }
    assert_eq!(d, before);
    assert!(offer(&d).is_empty());
    Ok(())
}

#[test]
fn skim93_water_step_keeps_the_skiff83_lesson_available() -> Result<()> {
    let mut d = json!({});
    super::study("一笔起线", &mut d);
    let initial = d.clone();
    assert!(apply("触水", &mut d)?.is_none());
    assert_eq!(initial, d);
    assert!(apply("折翼触水", &mut d)?.is_some());
    assert_eq!(d["components"][0]["wakes"][0]["id"], "drop");
    Ok(())
}
