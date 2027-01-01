//! Authoring steps for the rain studies. Keep the three exposure phases
//! separate: each new layer uses a slot already present in the old budget.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json, pearl};
use anyhow::{Result, ensure};
const BLUE: V = [0.055, 0.28, 0.49];
const TEAL: V = [0.075, 0.74, 0.61];
const MINT: V = [0.49, 1., 0.84];
const FROST: V = [0.74, 0.97, 1.];
const FOAM: V = [0.36, 0.79, 1.];
const SUN: V = [1., 0.81, 0.43];

fn leaf(d: &mut Value, lite: bool) {
    d["timeline"]["duration_ticks"] = 320.into();
    // The blade folds up to the left and tips forward on the right.
    let rim = [
        [-4.61, 3.49, -0.44],
        [-4.33, 3.24, 0.19],
        [-3.68, 3.13, 0.68],
        [-3.02, 2.84, 0.85],
        [-2.62, 2.93, 0.73],
        [-2.39, 2.78, 0.51],
        [-1.79, 2.98, 0.26],
        [-1.18, 2.85, -0.28],
        [-1.06, 3.19, -0.9],
        [-1.39, 3.63, -1.33],
    ];
    let stalk = [
        [-3.74, 1.01, -0.94],
        [-3.41, 1.29, -0.81],
        [-3.02, 1.82, -0.68],
        [-2.77, 2.34, -0.61],
        [-2.66, 2.91, -0.44],
        [-2.57, 3.13, -0.38],
    ];
    let mut rows = if lite {
        vec![
            blade(
                "brim",
                "一叶 · 翠线",
                &rim,
                11,
                [8, 84],
                [BLUE, MINT, TEAL],
                114,
            ),
            blade(
                "stalk",
                "细梗 · 收笔",
                &stalk,
                12,
                [6, 36],
                [BLUE, TEAL, MINT],
                114,
            ),
        ]
    } else {
        vec![
            blade(
                "brim",
                "雨荷 · 前缘",
                &rim,
                22,
                [7, 92],
                [BLUE, MINT, TEAL],
                488,
            ),
            blade(
                "curl",
                "翻卷 · 背光",
                &[
                    rim[0],
                    [-4.22, 3.86, -0.92],
                    [-3.74, 4.02, -1.31],
                    [-3.36, 3.78, -1.29],
                    [-2.54, 3.99, -1.68],
                    [-1.87, 3.83, -1.74],
                    rim[9],
                    [-2.56, 3.1, -0.49],
                ],
                12,
                [4, 91],
                [TEAL, BLUE, TEAL],
                488,
            ),
            blade(
                "fan",
                "叶脉 · 分青",
                &[
                    [-4.07, 3.43, -0.21],
                    [-2.63, 3.07, -0.47],
                    [-3.15, 3.66, -1.08],
                    [-2.6, 3.06, -0.42],
                    [-1.64, 3.02, -0.19],
                ],
                8,
                [10, 98],
                [TEAL, FOAM, TEAL],
                488,
            ),
            blade(
                "stalk",
                "细梗 · 引水",
                &stalk,
                10,
                [2, 92],
                [BLUE, TEAL, MINT],
                488,
            ),
            blade(
                "lotus",
                "半开 · 海棠红",
                &[
                    [4.48, 1.02, -1.72],
                    [4.09, 1.45, -1.51],
                    [3.59, 2.45, -1.12],
                    [3.11, 2.63, -0.95],
                    [2.66, 3.24, -0.59],
                    [3.04, 3.06, -0.57],
                    [3.61, 2.49, -1.07],
                    [3.21, 3.32, -1.05],
                    [3.42, 3.98, -1.32],
                    [3.83, 3.34, -1.25],
                    [3.63, 2.49, -1.02],
                    [4.26, 3.25, -1.42],
                    [4.62, 3.43, -1.59],
                    [4.38, 2.76, -1.28],
                    [3.63, 2.49, -1.02],
                ],
                22,
                [17, 94],
                [TEAL, [1., 0.31, 0.52], SUN],
                488,
            ),
        ]
    };
    // Anchor the stem to the waterline and let only the blades flex.
    for e in &mut rows {
        if e["id"] == "stalk" || e["id"] == "lotus" {
            e["source"]["settings"]
                .as_object_mut()
                .unwrap()
                .remove("wind");
        }
    }
    d["emitters"] = json!(rows);
}
fn rain(d: &mut Value, lite: bool) {
    // A single socket draws three drops in order. Reset between *emission*
    // ticks so no trail connects the last impact to the next starting point.
    let mut keys = vec![];
    let falls = if lite {
        vec![(114, 183, 0.65, 5.38, 0.31)]
    } else {
        vec![
            (48, 123, -1.21, 5.38, 0.51),
            (126, 183, 0.46, 6.21, 1.33),
            (186, 225, 1.84, 3.81, 0.18),
        ]
    };
    for (start, end, x, y, z) in falls {
        for i in 0..=6 {
            let f = i as f64 / 6.;
            let u = (1. - f) * (1. + 0.52 * f);
            keys.push((
                start + (end - start) * i / 6,
                [x - 0.62 * (1. - f), 1. + (y - 1.) * u, z - 0.25 * (1. - f)],
            ));
        }
    }
    let timing = if lite {
        schedule(114, 24)
    } else {
        schedule(48, 60)
    };
    let n = if lite { 10 } else { 15 };
    let mut stroke = vec![[0.; 3]];
    for i in 1..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        let rise = (1. - libm::cos(a)) * 0.5;
        let half = 0.117 - 0.086 * rise;
        stroke.push([
            libm::sin(a) * half - 0.065 * rise,
            0.37 * rise,
            libm::sin(2. * a) * half,
        ]);
    }
    let mut dew = dots("dew", "新雨 · 水线", &timing, &stroke, FOAM, 0.44);
    dew["output"]["config"]["scale"] = if lite {
        curve(&[(114, 0.15), (151, 0.46), (183, 0.35)])
    } else {
        curve(&[
            (48, 0.19),
            (81, 0.42),
            (123, 0.36),
            (126, 0.18),
            (162, 0.52),
            (183, 0.43),
            (186, 0.16),
            (213, 0.37),
            (225, 0.26),
        ])
    };
    let light = dots(
        "light",
        "亮边 · 晶粒",
        &timing,
        &[[0., 0.08, 0.065], [-0.074, 0.19, 0.04]],
        FROST,
        0.55,
    );
    d["emitters"].as_array_mut().unwrap().extend([dew, light]);
    d["rides"] = pearl::flight(&keys, &["dew", "light"]);
    d["rides"][0]["label"] = json!("细雨 · 斜落");
}

fn arc(start: u32, n: u32, count: usize) -> Value {
    let mut spray = dots(
        "spray",
        "跃起 · 碎玉",
        &schedule(start, n),
        &[
            [0.81, 0.19, 0.07],
            [-0.52, 0.41, 0.38],
            [-0.93, 0., -0.46],
            [0.27, 0.31, -0.8],
            [0.57, 0.04, 0.71],
        ][..count],
        FROST,
        0.48,
    );
    let mid = start + n - 1;
    let end = start + (n - 1) * 3;
    spray["transform"]["translation"] = curve(&[
        (start, [0.; 3]),
        (mid, [0., 0.56, 0.]),
        (end, [0., 0.03, 0.]),
    ]);
    spray["transform"]["scale"] = curve(&[
        (start, [0.08; 3]),
        (mid, [0.39, 0.98, 0.39]),
        (end, [0.83, 0.07, 0.83]),
    ]);
    spray["output"]["config"]["scale"] = curve(&[(start, 0.43), (mid, 0.37), (end, 0.12)]);
    spray["output"]["config"]["color"] = curve(&[(start, SUN), (mid, FROST), (end, FOAM)]);
    spray
}
fn glint(at: u32, n: u32) -> Value {
    let mut row = dots(
        "glimmer",
        "映光 · 银针",
        &schedule(at, n),
        &[[-0.16, 0.02, 0.01], [0., 0.06, 0.], [0.22, 0.01, -0.02]],
        FROST,
        0.53,
    );
    let end = at + 3 * (n - 1);
    row["transform"]["scale"] = curve(&[(at, [0.3; 3]), (end, [2.3, 1., 1.])]);
    row["output"]["config"]["scale"] = curve(&[(at, 0.74), (end, 0.12)]);
    row["output"]["config"]["color"] = curve(&[(at, SUN), (end, FROST)]);
    row
}
fn bind(d: &mut Value, name: &str, row: Value, delay: u32, total: u32, peak: u32) {
    let mut rule = d["responses"][0].clone();
    rule["repeat"] = json!({"max":3,"peak":peak,"total":total});
    rule["id"] = name.into();
    rule["at"] = row["schedule"]["start_tick"].clone();
    rule["delay"] = delay.into();
    rule["target"] = row["id"].clone();
    d["emitters"].as_array_mut().unwrap().push(row);
    d["responses"].as_array_mut().unwrap().push(rule);
}
fn pool(d: &mut Value, events: &[&str]) {
    d["response_clips"] = json!([{"id":"pool","label":"点水","events":events}]);
}
fn pond(d: &mut Value, lite: bool) {
    let (at, n, count, delay, peak, total, foam, flash, dc) = if lite {
        (183, 36, 9, 1, 9, 324, 12, 6, 3)
    } else {
        (123, 25, 14, 0, 28, 1050, 9, 5, 2)
    };
    let mut water = pearl::ripple(
        "water",
        at + delay,
        n,
        count,
        [0.; 3],
        if lite { 0.42 } else { 0.53 },
    );
    water["output"]["config"]["color"] = curve(&[
        (at + delay, FROST),
        (at + delay + 24, MINT),
        (at + delay + 3 * (n - 1), BLUE),
    ]);
    water["transform"]["rotation_deg"] = curve(&[
        (at + delay, [8., 0., 0.]),
        (at + delay + 3 * (n - 1), [3., -46., 0.]),
    ]);
    d["emitters"].as_array_mut().unwrap().push(water);
    let mut main = pearl::response("dew", [0.; 3], at, delay, peak, total);
    main["repeat"]["input"] = json!("order");
    main["repeat"]["curve"] = json!([[1., 0.92], [2., 1.16], [3., 0.84]]);
    d["responses"] = json!([main]);
    bind(
        d,
        "foam",
        arc(at + dc, foam, if lite { 3 } else { 5 }),
        dc,
        if lite { 36 } else { 135 },
        5,
    );
    d["responses"][1]["repeat"]["input"] = json!("vertical");
    d["responses"][1]["repeat"]["channel"] = json!("height");
    d["responses"][1]["repeat"]["curve"] = json!([[0., 0.54], [0.105, 0.8], [0.14, 1.17]]);
    bind(
        d,
        "glint",
        glint(at + 1, flash),
        1,
        if lite { 18 } else { 45 },
        3,
    );
    pool(d, &["splash", "foam", "glint"]);
    if !lite {
        d["response_clips"][0]["edits"] = json!([
            {"key":"k183","transform":{"tint":[1.,0.93,0.83]},"locked":true},
            {"key":"k225","transform":{"tint":[0.72,0.86,1.],"angle":19.}}
        ]);
    }
    d["event_budget"] = if lite {
        json!({"peak":12,"total":378})
    } else {
        json!({"peak":28,"total":1230})
    };
}

pub(super) fn lesson(d: &mut Value, name: &str) {
    let one = name == "一触多响";
    pearl::lesson(d, if one { "尾尖" } else { "三触" });
    // Shorten the trailing gold afterimage so the new spray retains its
    // highlights without raising the 90% occupancy bound of the old lesson.
    d["emitters"][1]["output"]["config"]["scale"]["const"] = json!(0.4);
    let (at, beats, water_total, foam_total, shots, count) = if one {
        (135, 24, 144, 36, 9, 4)
    } else {
        (90, 9, 162, 54, 6, 3)
    };
    d["emitters"][2] = pearl::ripple("water", at, beats, 6, [0.; 3], 0.4);
    d["responses"][0]["repeat"] = json!({"max":3,"peak":6,"total":water_total});
    bind(
        d,
        "foam",
        arc(at + 2, shots, count),
        2,
        foam_total,
        count as u32,
    );
    pool(d, &["splash", "foam"]);
    if !one {
        d["response_clips"][0]["edits"] = json!([
            {"key":"k90","transform":{"scale":0.66,"tint":[0.54,1.,0.83]}},
            {"key":"k135","transform":{"scale":1.1,"angle":37.,"tint":[1.,0.84,0.69]}},
            {"key":"k171","transform":{"scale":0.89,"tint":[0.43,0.8,1.]}}
        ]);
        if name == "错落有致" {
            d["response_clips"][0]["edits"][1]["transform"]["delay"] = 6.into();
            d["responses"][1]["repeat"]["edits"] = json!([{"key":"k171","transform":{"delay":9}}]);
        }
    }
    d["event_budget"] = json!({"peak":6,"total":water_total+foam_total});
}

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    if d["emitters"][0]["id"] == "brim"
        && d["timeline"]["duration_ticks"] == 320
        && d.get("responses").is_none()
    {
        return match (
            d["emitters"].as_array().map_or(0, Vec::len),
            d.get("rides").is_none(),
        ) {
            (2 | 5, true) => &["斜雨入池"],
            (4 | 7, false)
                if d["rides"][0]["id"] == "flight"
                    && d.get("response_clips").is_none()
                    && d.get("event_budget").is_none() =>
            {
                &["映光溅玉"]
            }
            _ => &[],
        };
    }
    if d["emitters"][0]["id"] == "rim"
        && d["responses"][0]["id"] == "splash"
        && d["responses"][1]["id"] == "foam"
    {
        if d.get("response_clips").is_none() {
            return &["合轨点水"];
        }
        if d["response_clips"] == json!([{"id":"pool","label":"点水","events":["splash","foam"]}])
        {
            return &["余韵收笔"];
        }
    }
    &[]
}
pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let tick = match name {
        "听雨荷叶" | "一响勾叶" => {
            ensure!(d["emitters"][0]["id"] == "empty_canvas", "请从空白画布开始");
            leaf(d, name == "一响勾叶");
            72
        }
        "一触多响" | "一式三用" | "错落有致" => {
            let mut blank = json!({});
            super::study("一笔起线", &mut blank);
            ensure!(
                d["emitters"] == blank["emitters"]
                    && ["rides", "responses", "event_budget", "response_clips"]
                        .iter()
                        .all(|k| d.get(*k).is_none()),
                "当前起线已编辑，请从空白画布重新起线"
            );
            lesson(d, name);
            135
        }
        "斜雨入池" | "映光溅玉" | "合轨点水" | "余韵收笔" => {
            ensure!(offer(d).contains(&name), "请先完成上一步");
            let lite = d["emitters"].as_array().unwrap().len() <= 4;
            match name {
                "斜雨入池" => rain(d, lite),
                "映光溅玉" => pond(d, lite),
                "合轨点水" => pool(d, &["splash", "foam"]),
                _ => {
                    // Keep all contact times, counts and inherited gains. Catch
                    // light in the final ring after the two older ones fade.
                    d["response_clips"][0]["edits"] = json!([
                        {"key":"k123","transform":{"scale":0.91,"tint":[0.77,0.91,1.]}},
                        {"key":"k183","locked":true,"transform":{"scale":1.08,"tint":[1.,0.9,0.65]}},
                        {"key":"k225","transform":{"scale":1.16,"angle":14.,"tint":[0.88,1.,0.94]}}
                    ]);
                }
            }
            183
        }
        _ => return Ok(None),
    };
    Ok(Some((tick, 0)))
}
