//! One impact track, several envelopes. The water budget stays separate from
//! the drawing and from the travelling point, including the hand-placed study.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json, skiff};
use anyhow::{Context, Result, ensure};
const DEEP: V = [0.045, 0.22, 0.36];
const JADE: V = [0.09, 0.82, 0.62];
const SKY: V = [0.31, 0.81, 1.];
const GLINT: V = [1., 0.96, 0.72];
const GOLD: V = [1., 0.58, 0.13];
const TIP: V = [-1.1875, -0.375, 0.];
const EVENTS: [u32; 3] = [123, 183, 225];

fn lotus(d: &mut Value, lite: bool) {
    // Leave the middle open for the low flights. A thinner rim on the far
    // side makes the curled leaf legible from both the side and above.
    d["timeline"]["duration_ticks"] = json!(320);
    let lip = [
        [-4.61, 4.16, -0.32],
        [-4.32, 4.12, 0.03],
        [-3.97, 3.85, 0.35],
        [-3.41, 3.71, 0.53],
        [-2.98, 3.88, 0.41],
        [-2.58, 3.83, 0.1],
        [-2.23, 3.57, -0.13],
        [-1.96, 3.23, -0.18],
    ];
    let mut edge = blade(
        "rim",
        "碧荷 · 叶缘",
        &lip,
        if lite { 11 } else { 22 },
        if lite { [8, 84] } else { [7, 92] },
        [DEEP, JADE, GLINT],
        if lite { 114 } else { 488 },
    );
    // Bend about the left edge, with the lowest point under the droplet.
    edge["source"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("wind");
    edge["transform"]["translation"] = curve(&[
        (24, [0.; 3]),
        (57, [0., -0.05, 0.]),
        (81, [0., -0.17, 0.]),
        (101, [0., 0.085, 0.]),
        (119, [0., -0.02, 0.]),
        (144, [0.; 3]),
    ]);
    let mut layers = vec![edge];
    if !lite {
        layers.push(blade(
            "fold",
            "回锋 · 叶背",
            &[
                [-4.57, 4.1, -0.36],
                [-4.11, 4.28, -0.92],
                [-3.63, 4.32, -1.19],
                [-3.17, 4.05, -0.68],
                [-2.89, 4.21, -1.02],
                [-2.51, 4.16, -0.77],
                [-2.18, 3.64, -0.31],
            ],
            12,
            [4, 91],
            [JADE, SKY, DEEP],
            488,
        ));
        layers.push(blade(
            "veins",
            "叶脉 · 承露",
            &[
                [-3.98, 3.89, 0.15],
                [-3.36, 3.79, -0.2],
                [-3.49, 4.09, -0.91],
                [-3.34, 3.84, -0.23],
                [-2.63, 3.74, -0.05],
            ],
            8,
            [10, 98],
            [JADE, GLINT, JADE],
            488,
        ));
        layers.push(blade(
            "stem",
            "留青 · 荷梗",
            &[
                [-4.62, 0.95, -0.57],
                [-4.08, 1.18, -0.62],
                [-3.56, 1.93, -0.58],
                [-3.33, 2.86, -0.43],
                [-3.37, 3.85, -0.25],
            ],
            10,
            [2, 92],
            [DEEP, JADE, DEEP],
            488,
        ));
        layers.push(blade(
            "bud",
            "浅绛 · 菡萏",
            &[
                [3.76, 0.98, -1.35],
                [3.37, 1.53, -1.65],
                [3.21, 2.17, -1.64],
                [2.95, 2.56, -1.48],
                [3.04, 3.17, -1.53],
                [3.22, 3.54, -1.75],
                [3.53, 3.05, -1.92],
                [3.63, 2.66, -1.71],
                [3.45, 2.29, -1.54],
                [3.21, 2.17, -1.64],
                [3.26, 2.74, -1.91],
                [3.22, 3.54, -1.75],
            ],
            22,
            [17, 94],
            [JADE, [1., 0.31, 0.39], [1., 0.78, 0.56]],
            488,
        ));
    }
    d["emitters"] = Value::Array(layers);
}
pub(super) fn flight(keys: &[(u32, V)], members: &[&str]) -> Value {
    let keys = keys
        .iter()
        .map(|(t, v)| json!({"tick":t,"uid":t,"value":v}))
        .collect::<Vec<_>>();
    let members = members
        .iter()
        .map(|s| json!({"layer":s}))
        .collect::<Vec<_>>();
    json!([{"id":"flight","label":"三叠 · 掠水","keys":keys,"members":members}])
}
fn pearl(d: &mut Value, lite: bool) {
    // Ballistic arcs sampled into the editable flight. Only the instant of
    // mounting is keyed by hand. The lower rim sits exactly on y=1 at contact.
    let mut keys = vec![
        (42, [-3.41, 3.91, 0.43]),
        (54, [-3.35, 3.86, 0.41]),
        (69, [-2.76, 3.95, 0.17]),
        (81, [-2.12, 3.35, -0.05]),
        (87, [-1.89, 3.23, -0.18]),
    ];
    for i in 1..=6 {
        let f = i as f64 / 6.;
        keys.push((
            87 + 6 * i,
            [
                -1.89 + 0.49 * f,
                3.23 + (1.1875 - 3.23) * f * f,
                -0.18 + 0.39 * f,
            ],
        ));
    }
    for (start, duration, x, dx, z, dz, h) in [
        (123, 60, -1.4, 1.88, 0.21, 0.61, 1.75),
        (183, 42, 0.48, 1.46, 0.82, -0.63, 0.93),
    ] {
        for i in 1..=10 {
            let f = i as f64 / 10.;
            keys.push((
                start + (duration * i + 5) / 10,
                [x + dx * f, 1.1875 + 4. * h * f * (1. - f), z + dz * f],
            ));
        }
    }
    let schedule = schedule(48, 60);
    let count = if lite { 10 } else { 15 };
    let outline = (0..count)
        .map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / count as f64;
            [
                angle.sin() * 0.185,
                -angle.cos() * 0.1875,
                0.09 * (2. * angle).sin(),
            ]
        })
        .collect::<Vec<_>>();
    let mut rim = dots("dew", "露珠 · 水蓝轮廓", &schedule, &outline, SKY, 0.54);
    rim["output"]["config"]["scale"] = curve(&[
        (48, 0.16),
        (72, 0.54),
        (123, 0.5),
        (153, 0.58),
        (183, 0.54),
        (225, 0.33),
    ]);
    rim["output"]["config"]["color"] = curve(&[
        (48, GLINT),
        (88, SKY),
        (123, JADE),
        (153, SKY),
        (183, GOLD),
        (211, SKY),
        (225, GLINT),
    ]);
    let light = dots(
        "light",
        "映日 · 金芯",
        &schedule,
        &[[-0.06, 0.077, 0.102], [0.03, 0.013, 0.09]],
        GLINT,
        0.75,
    );
    d["emitters"].as_array_mut().unwrap().extend([rim, light]);
    d["rides"] = flight(&keys, &["dew", "light"]);
}

/// Independent, local time. The same keyed envelope is also used for the three
/// hand-placed clips, so a correspondence check includes every single grain.
pub(super) fn ripple(name: &str, t: u32, beats: u32, count: u32, origin: V, width: f64) -> Value {
    let span = 3 * (beats - 1);
    let mid = t + span / 3;
    let end = t + span;
    json!({"id":name,"label":"涟漪 · 逐水","schedule":schedule(t,beats),
      "source":{"type":"generator","kind":"ring","settings":{"count":{"const":count},"radius":{"const":1.}}},
      "transform":{"translation":{"const":origin},
          "scale":curve(&[(t,[0.23,1.,0.21]),(mid,[0.93,1.,0.85]),(end,[1.94,1.,1.69])]),
          "rotation_deg":curve(&[(t,[9.,0.,0.]),(end,[4.,48.,0.])])},
      "output":{"particle":"minecraft:dust","config":{
          "scale":curve(&[(t,width*0.78),(mid,width),(end,0.13)]),
          "color":curve(&[(t,GOLD),(mid,SKY),(end,DEEP)])}}})
}
pub(super) fn response(
    layer: &str,
    offset: V,
    start: u32,
    delay: u32,
    count: u32,
    total: u32,
) -> Value {
    json!({"id":"splash","source":"flight","target":"water","kind":"touch",
          "socket":{"layer":layer,"offset":offset},"level":1.0,"at":start+delay,"delay":delay,"anchor":[0.,0.,0.],
          "repeat":{"every":1,"max":3,"peak":count,"total":total}})
}
fn bounce(d: &mut Value, lite: bool) {
    let (delay, pulses, n) = if lite { (1, 14, 9) } else { (0, 25, 14) };
    let offset = [0., -0.1875, 0.];
    let mut water = response(
        "dew",
        offset,
        123,
        delay,
        if lite { n } else { n * 2 },
        3 * pulses * n,
    );
    water["repeat"]["input"] = json!("vertical");
    water["repeat"]["curve"] = json!([[0., 0.48], [0.055, 0.74], [0.09, 1.0], [0.14, 1.24]]);
    let layers = d["emitters"].as_array_mut().unwrap();
    layers.push(ripple(
        "water",
        123 + delay,
        pulses,
        n,
        [0.; 3],
        if lite { 0.46 } else { 0.55 },
    ));
    d["responses"] = json!([water]);
}
fn spray(d: &mut Value) {
    // Slightly asymmetrical fan, with the back two droplets thrown higher.
    let mut arc = dots(
        "spray",
        "碎金 · 珠沫",
        &schedule(125, 12),
        &[
            [-0.84, 0.07, 0.22],
            [-0.51, 0.19, -0.44],
            [0.17, 0.11, 0.79],
            [0.67, 0.16, -0.31],
            [1., 0., 0.25],
        ],
        GOLD,
        0.46,
    );
    arc["transform"]["translation"] = curve(&[
        (125, [0.; 3]),
        (138, [0., 0.85, 0.]),
        (147, [0., 0.69, 0.]),
        (158, [0., 0.03, 0.]),
    ]);
    arc["transform"]["scale"] = curve(&[
        (125, [0.12, 0.2, 0.12]),
        (138, [0.64, 1., 0.64]),
        (158, [1.04, 0.12, 1.04]),
    ]);
    arc["output"]["config"]["scale"] = curve(&[(125, 0.59), (143, 0.44), (158, 0.14)]);
    arc["output"]["config"]["color"] = curve(&[(125, GLINT), (141, GOLD), (158, SKY)]);
    d["emitters"].as_array_mut().unwrap().push(arc);
    let mut r = response("dew", [0., -0.1875, 0.], 123, 2, 5, 180);
    r["id"] = json!("foam");
    r["target"] = json!("spray");
    r["repeat"]["input"] = json!("vertical");
    r["repeat"]["curve"] = json!([[0., 0.4], [0.08, 0.73], [0.14, 1.15]]);
    r["repeat"]["heading"] = json!(true);
    r["repeat"]["channel"] = json!("height");
    r["repeat"]["inherit_color"] = json!(0.3);
    d["event_budget"] = json!({"peak":28,"total":1230});
    d["responses"].as_array_mut().unwrap().push(r);
}

pub(super) fn lesson(d: &mut Value, mode: &str) {
    let single = mode == "尾尖";
    let mut rows = vec![blade(
        "bank",
        "岸线 · 分水",
        &[
            [-2.53, 0.99, -0.62],
            [-1.02, 1.03, -0.26],
            [-0.23, 1.12, -0.12],
            [0.94, 1.03, -0.08],
            [2.53, 0.96, -0.14],
        ],
        6,
        [4, if single { 49 } else { 43 }],
        [DEEP, JADE, SKY],
        54,
    )];
    if !single {
        // Start fading the bank before the first ring, so the water and
        // needle stay legible without removing a single transmitted point.
        rows[0]["output"]["config"]["scale"] =
            curve(&[(4, 0.17), (27, 0.44), (56, 0.40), (86, 0.14), (132, 0.13)]);
    }
    let tip = [-0.62, -0.375, 0.];
    rows.push(dots(
        "needle",
        "针尾 · 金梭",
        &schedule(3, 79),
        &[
            tip,
            [-0.41, -0.19, 0.],
            [-0.23, -0.06, 0.],
            [0., 0., 0.],
            [0.21, 0.06, -0.16],
            [0.21, 0.06, 0.16],
        ],
        GOLD,
        0.5,
    ));
    let keys = [
        (3, [-2.54, 3.29, -0.2]),
        (60, [-1.66, 2.98, 0.2]),
        (90, [-0.98, if single { 2.42 } else { 1.375 }, 0.45]),
        (105, [-0.15, 2.56, 0.13]),
        (135, [0.62, 1.375, 0.22]),
        (147, [1.43, 2.26, -0.12]),
        (171, [2.04, if single { 2.85 } else { 1.375 }, 0.25]),
        (237, [2.88, 3.23, 0.29]),
    ];
    d["rides"] = flight(&keys, &["needle"]);
    let (at, count) = if single { (135, 30) } else { (90, 12) };
    rows.push(ripple("water", at, count, 6, [0.; 3], 0.43));
    let mut r = response("needle", tip, at, 0, 6, 216);
    if single {
        r.as_object_mut().unwrap().remove("repeat");
    } else if mode == "轻重" {
        r["repeat"]["input"] = json!("vertical");
        r["repeat"]["curve"] = json!([[0., 0.43], [0.037, 0.72], [0.04, 0.89], [0.051, 1.35]]);
        r["repeat"]["edits"] = json!([{"key":"k135","transform":{"tint":[1.,0.68,0.39]}}]);
    }
    d["responses"] = json!([r]);
    d["emitters"] = Value::Array(rows);
}

fn tail(d: &mut Value) {
    // Use the same reed, lily pads, wing beat and eyes as 0.83. The local
    // tip, not the centre of the flight, reaches the water.
    skiff::takeoff(d, false);
    let body = d["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["id"] == "dragon")
        .unwrap();
    for (i, p) in [
        [-0.48, -0.06, 0.],
        [-0.74, -0.11, 0.],
        [-0.98, -0.24, 0.],
        TIP,
    ]
    .iter()
    .enumerate()
    {
        body["source"]["points"][i + 3]["position"] = json!(p);
    }
    let keys = [
        (36, [-4.65, 2.59, 0.75]),
        (60, [-2.35, 3.75, 0.42]),
        (75, [-1.15, 3.71, 0.26]),
        (89, [-0.82, 3.48, 0.6]),
        (111, [-0.4, 1.94, 0.72]),
        (123, [-0.125, 1.375, 0.75]),
        (135, [0.25, 2.17, 0.84]),
        (150, [0.71, 2.91, 0.45]),
        (165, [1.18, 2.60, -0.07]),
        (183, [1.5625, 1.375, 0.125]),
        (195, [1.84, 2.16, 0.36]),
        (207, [2.32, 1.98, 0.77]),
        (225, [2.9375, 1.375, 1.125]),
        (243, [3.53, 2.83, 1.07]),
        (258, [3.63, 3.54, 0.42]),
        (276, [4.12, 4.64, -0.84]),
        (294, [4.71, 5.14, -1.43]),
    ];
    d["rides"] = flight(&keys, &["dragon", "wing_a", "wing_b", "eyes"]);
}
fn manual(d: &mut Value) {
    let layers = d["emitters"].as_array_mut().unwrap();
    for ((name, at), p) in ["water", "water_2", "water_3"]
        .into_iter()
        .zip(EVENTS)
        .zip([[-1.3125, 1., 0.75], [0.375, 1., 0.125], [1.75, 1., 1.125]])
    {
        layers.push(ripple(name, at, 14, 14, p, 0.54));
    }
}
fn linked(d: &mut Value) {
    d["emitters"]
        .as_array_mut()
        .unwrap()
        .push(ripple("water", 123, 14, 14, [0.; 3], 0.54));
    d["responses"] = json!([response("dragon", TIP, 123, 0, 14, 588)]);
}
fn weighted(d: &mut Value) {
    let wave = &mut d["responses"][0]["repeat"];
    wave["input"] = json!("vertical");
    wave["curve"] = json!([[0., 0.53], [0.038, 0.68], [0.047, 0.94], [0.068, 1.21]]);
    wave["heading"] = json!(true);
    wave["edits"] =
        json!([{"key":"k183","locked":true,"transform":{"scale":1.12,"tint":[1.,0.76,0.48]}}]);
}
pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let rows = d["emitters"].as_array().map_or(&[][..], Vec::as_slice);
    if d["timeline"]["duration_ticks"] != 320 {
        return &[];
    }
    if d["emitters"][0]["id"] == "rim" {
        if d.get("rides").is_none() && d.get("responses").is_none() && [1, 5].contains(&rows.len())
        {
            return &["叶尖凝珠"];
        }
        if d["rides"][0]["id"] == "flight"
            && d.get("responses").is_none()
            && [3, 7].contains(&rows.len())
        {
            return &["三次入水"];
        }
        if d["responses"][0]["id"] == "splash"
            && d.get("event_budget").is_none()
            && d["emitters"][7]["id"] == "water"
            && rows.len() == 8
        {
            return &["珠沫散金"];
        }
    } else if d["emitters"][0]["id"] == "reed" && d["emitters"][4]["id"] == "lotus" {
        if rows.len() == 9 && d["rides"][0]["keys"][5]["uid"] == 123 && d.get("responses").is_none()
        {
            return &["手排三圈", "尾尖连点"];
        }
        if rows.len() == 10
            && d["responses"][0] == response("dragon", TIP, 123, 0, 14, 588)
            && d["responses"].as_array().is_some_and(|v| v.len() == 1)
        {
            return &["轻重叠波"];
        }
    }
    &[]
}
pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let t = match name {
        "跳珠展叶" | "三涟勾叶" => {
            ensure!(d["emitters"][0]["id"] == "empty_canvas", "请从空白画布开始");
            lotus(d, name == "三涟勾叶");
            72
        }
        "尾尖" | "三触" | "轻重" => {
            let mut blank = json!({});
            super::study("一笔起线", &mut blank);
            ensure!(
                d["emitters"] == blank["emitters"]
                    && d.get("rides").is_none()
                    && d.get("responses").is_none(),
                "起线已经编辑，保留当前作品。请从新画布点「一笔起线」开始"
            );
            lesson(d, name);
            135
        }
        "赤蜓三落" => {
            ensure!(
                skiff::offer(d).contains(&"赤蜓同轨") && d["emitters"][4]["id"] == "lotus",
                "请从蜓戏的池上浮萍开始"
            );
            tail(d);
            150
        }
        "叶尖凝珠" | "三次入水" | "珠沫散金" | "手排三圈" | "尾尖连点" | "轻重叠波" =>
        {
            ensure!(offer(d).contains(&name), "请先完成上一步");
            let lite = d["emitters"].as_array().context("请先选择图层")?.len() <= 3;
            match name {
                "叶尖凝珠" => pearl(d, lite),
                "三次入水" => bounce(d, lite),
                "珠沫散金" => spray(d),
                "手排三圈" => manual(d),
                "尾尖连点" => linked(d),
                _ => weighted(d),
            }
            if name == "叶尖凝珠" { 72 } else { 183 }
        }
        _ => return Ok(None),
    };
    Ok(Some((t, 0)))
}

#[test]
fn pearl84_keeps_the_authors_individual_changes() {
    let mut d: Value =
        serde_json::from_slice(include_bytes!("../../../../examples/win84_b.mcfx.json")).unwrap();
    assert_eq!(offer(&d), &["轻重叠波"]);
    d["responses"][0]["repeat"]["edits"] = json!([{"key":"k183","muted":true}]);
    assert!(offer(&d).is_empty());
    let original = d.clone();
    assert!(apply("轻重叠波", &mut d).is_err());
    assert_eq!(d, original);
    let mut line = json!({});
    super::study("一笔起线", &mut line);
    line["emitters"][0]["label"] = json!("我的笔触");
    let original = line.clone();
    assert!(apply("三触", &mut line).is_err());
    assert_eq!(line, original);
}
