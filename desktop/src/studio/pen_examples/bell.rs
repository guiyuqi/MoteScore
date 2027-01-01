//! A bronze wind bell. Both the suspended drawing and the contact solver
//! refer to the same pivot and lip, with a smaller study of a single strike.
use super::skiff::{blade, curve, dots, schedule};
use super::{V, Value, json, pearl, rain};
use anyhow::{Result, ensure};
mod sound;
const GOLD: V = [1., 0.69, 0.21];
const SUN: V = [1., 0.95, 0.63];
const INK: V = [0.028, 0.25, 0.22];
const JADE: V = [0.18, 0.78, 0.58];
const SKY: V = [0.36, 0.93, 0.88];
const GILT: V = [0.83, 0.53, 0.19];
const PIN: f64 = 4.;
const LIP: f64 = 2.35;
const REACH: f64 = 1.18;

fn bronze(d: &mut Value, lite: bool) {
    d["timeline"]["duration_ticks"] = 320.into();
    // Up the left cheek, over the shoulder, down to the other flared tip.
    let body = [
        [-1.36, 2.26, 0.],
        [-1.21, LIP, 0.],
        [-0.95, 2.66, 0.08],
        [-0.89, 3.22, 0.14],
        [-0.84, 3.57, 0.05],
        [-0.58, 3.93, 0.],
        [-0.21, 4.04, 0.],
        [0., 4.13, 0.],
        [0.21, 4.04, 0.],
        [0.58, 3.93, 0.],
        [0.84, 3.57, 0.05],
        [0.89, 3.22, 0.14],
        [0.95, 2.66, 0.08],
        [1.21, LIP, 0.],
        [1.36, 2.26, 0.],
    ];
    let lip = [
        [-1.36, 2.26, 0.],
        [-1.18, 2.24, 0.51],
        [-0.55, 2.26, 0.93],
        [0., 2.21, 1.02],
        [0.57, 2.26, 0.93],
        [1.18, 2.24, 0.51],
        [1.36, 2.26, 0.],
        [0.91, 2.28, -0.79],
        [0., 2.28, -1.02],
        [-0.92, 2.28, -0.79],
        [-1.36, 2.26, 0.],
    ];
    let crown = [
        [-0.43, 4.03, 0.],
        [0., 4.16, 0.],
        [-0.17, 4.37, 0.],
        [-0.16, 4.52, 0.],
        [0., 4.6, 0.],
        [0.16, 4.52, 0.],
        [0.17, 4.37, 0.],
        [0., 4.16, 0.],
        [0.43, 4.03, 0.],
    ];
    let limit = if lite { 114 } else { 488 };
    let mut rows = vec![
        blade(
            "bronze",
            "青铜 · 双肩",
            &body,
            if lite { 11 } else { 22 },
            if lite { [17, 84] } else { [7, 92] },
            [GILT, SKY, GILT],
            limit,
        ),
        blade(
            "lips",
            "铃口 · 细金",
            &lip,
            12,
            if lite { [76, 36] } else { [4, 91] },
            [JADE, GOLD, INK],
            limit,
        ),
    ];
    if !lite {
        rows.push(blade(
            "knot",
            "提梁 · 如意",
            &crown,
            8,
            [10, 98],
            [INK, GOLD, JADE],
            limit,
        ));
    }
    for e in &mut rows {
        e["source"]["settings"]
            .as_object_mut()
            .unwrap()
            .remove("wind");
        e["source"]["settings"]["style"]["width"] = json!([[0, 0], [0.39, 0.044], [1, 0]]);
    }
    if !lite {
        // A single stroke returns to the branch between the two blades.
        let branch = [
            [-4.6, 5.76, -0.58],
            [-4.18, 5.49, -0.48],
            [-3.41, 5.17, -0.39],
            [-3.19, 4.91, -0.21],
            [-3.37, 4.37, 0.07],
            [-3.96, 3.93, 0.38],
            [-3.52, 4.49, 0.16],
            [-3.19, 4.91, -0.21],
            [-2.68, 4.86, -0.32],
            [-2.21, 4.81, -0.43],
            [-2.19, 4.35, -0.47],
            [-1.86, 3.75, -0.52],
            [-1.99, 4.36, -0.52],
            [-2.21, 4.81, -0.43],
            [-1.51, 4.74, -0.32],
            [0., 4.62, 0.],
            [0.84, 4.7, 0.22],
            [1.28, 4.88, 0.49],
        ];
        let mut leaves = blade(
            "bough",
            "风竹 · 掠影",
            &branch,
            22,
            [17, 94],
            [INK, JADE, SKY],
            limit,
        );
        leaves["source"]["settings"]["wind"] =
            json!({"vector":[0.09,0.055,0.17],"period":98,"phase":21});
        rows.push(leaves);
    }
    d["emitters"] = json!(rows);
}

fn swing(d: &mut Value, lite: bool) {
    // Sweep a sphere in the plane of the lip. The final millimetre of travel
    // puts every crossing strictly inside its interval (including the return).
    let right = REACH + 0.001;
    let strikes: &[(u32, f64)] = if lite {
        &[
            (114, 0.),
            (137, 0.45),
            (148, 0.57),
            (167, -0.15),
            (182, -1.07),
            (183, -right),
            (218, 0.18),
            (257, 0.),
        ]
    } else {
        &[
            (2, -0.12),
            (27, 0.18),
            (55, -0.36),
            (78, 0.19),
            (99, -0.42),
            (113, 0.44),
            (122, 1.126),
            (123, right),
            (134, 0.65),
            (146, -0.37),
            (159, -0.86),
            (173, -0.24),
            (182, -1.07),
            (183, -right),
            (194, -0.32),
            (210, 0.18),
            (224, 1.11),
            (225, right),
            (238, 0.69),
            (252, -0.33),
            (267, 0.12),
            (280, 0.),
        ]
    };
    let mut keys = vec![];
    let mut angles = vec![];
    let length2 = REACH * REACH + (PIN - LIP) * (PIN - LIP);
    for &(t, x) in strikes {
        let y = if x.abs() >= 1.07 {
            LIP
        } else {
            PIN - libm::sqrt(length2 - x * x)
        };
        keys.push((t, [x, y, 0.]));
        angles.push((t, [0., 0., libm::atan2(x, PIN - y).to_degrees()]));
    }
    let rows = d["emitters"].as_array_mut().unwrap();
    if !lite {
        let mut stem = dots(
            "stem",
            "悬丝 · 承舌",
            &schedule(2, 92),
            &[
                [0., -0.16, -0.03],
                [0., -0.36, -0.03],
                [0., -0.55, -0.03],
                [0., -0.74, -0.03],
                [0., -0.93, -0.03],
                [0., -1.12, -0.03],
                [0., -1.32, -0.03],
                [0., -1.51, -0.03],
                [0., -1.7, -0.03],
                [0., -1.9, -0.03],
            ],
            [0.4, 0.78, 0.68],
            0.26,
        );
        stem["transform"]["translation"] = json!({"const":[0.,PIN,0.]});
        stem["transform"]["rotation_deg"] = curve(&angles);
        rows.push(stem);
    }
    let when = if lite {
        schedule(114, 24)
    } else {
        schedule(78, 60)
    };
    let head = &[
        [0., 0.17, 0.],
        [-0.14, 0.04, 0.06],
        [-0.09, -0.12, 0.06],
        [0., -0.17, 0.],
        [0.12, -0.05, 0.03],
        [0.11, 0.10, 0.],
        [-0.14, 0., -0.08],
        [0.09, 0., -0.11],
    ][..if lite { 6 } else { 8 }];
    let clapper = dots("tongue", "铃舌 · 点金", &when, head, SUN, 0.42);
    let paper = if lite {
        vec![
            [0., -0.22, 0.],
            [-0.12, -0.48, 0.],
            [-0.13, -0.88, 0.],
            [0., -1.14, 0.],
            [0.13, -0.88, 0.],
            [0.12, -0.48, 0.],
        ]
    } else {
        vec![
            [0., -0.23, 0.],
            [-0.14, -0.43, -0.06],
            [-0.16, -0.72, -0.04],
            [-0.15, -1.03, 0.],
            [0., -1.17, 0.08],
            [0.15, -1.03, 0.11],
            [0.16, -0.72, 0.08],
            [0.14, -0.43, 0.06],
            [0., -0.65, 0.07],
        ]
    };
    let mut tag = dots("tag", "朱笺 · 迎风", &when, &paper, [1., 0.21, 0.11], 0.45);
    tag["transform"]["rotation_deg"] = curve(&[
        (78, [8., -11., -9.]),
        (110, [-8., -8., -21.]),
        (126, [8., 13., 17.]),
        (159, [-5., 28., 26.]),
        (175, [0., -16., 18.]),
        (189, [7., -19., -23.]),
        (215, [-11., 14., -18.]),
        (233, [9., 23., 18.]),
        (257, [-6., 0., -8.]),
    ]);
    rows.extend([clapper, tag]);
    d["rides"] = pearl::flight(&keys, &["tongue", "tag"]);
    d["rides"][0]["label"] = json!("悬舌 · 敲壁");
}

fn lesson(d: &mut Value, name: &str) {
    rain::lesson(d, "一式三用");
    let c = &mut d["response_clips"][0];
    c.as_object_mut().unwrap().remove("edits");
    c["params"] = sound::exercise(name);
}

fn ready(d: &Value) -> bool {
    d["emitters"][0]["id"] == "brim"
        && d["response_clips"][0]["events"] == json!(["splash", "foam", "glint"])
        && d["rides"][0]["id"] == "flight"
}

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    if d["emitters"][0]["id"] == "bronze"
        && d["timeline"]["duration_ticks"] == 320
        && d.get("responses").is_none()
        && d.get("response_clips").is_none()
        && d.get("event_budget").is_none()
    {
        return match (
            d["emitters"].as_array().map_or(0, Vec::len),
            d.get("rides").is_none(),
        ) {
            (2 | 4, true) => &["悬舌系笺"],
            (4 | 7, false) if d["rides"][0]["id"] == "flight" => &["金声回荡"],
            _ => &[],
        };
    }
    if ready(d) {
        let params = d["response_clips"][0].get("params");
        if params.is_none() {
            return &["应势赋色"];
        }
        if params == Some(&sound::rain_force()) {
            return &["缓急分声"];
        }
    }
    &[]
}
pub(super) fn apply(name: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let tick = match name {
        "风铃悬竹" | "一声勾铃" => {
            ensure!(d["emitters"][0]["id"] == "empty_canvas", "请从空白造型开始");
            bronze(d, name == "一声勾铃");
            95
        }
        "悬舌系笺" | "金声回荡" | "应势赋色" | "缓急分声" => {
            ensure!(offer(d).contains(&name), "不能覆盖已有参数，请检查前一步");
            let count = d["emitters"].as_array().unwrap().len();
            match name {
                "悬舌系笺" => swing(d, count == 2),
                "金声回荡" => sound::strike(d, count == 4),
                "应势赋色" => d["response_clips"][0]["params"] = sound::rain_force(),
                _ => d["response_clips"][0]["params"]
                    .as_array_mut()
                    .unwrap()
                    .push(sound::rain_time()),
            }
            183
        }
        "一参多用" | "轻重缓急" | "同源异形" => {
            let mut blank = json!({});
            super::study("一笔起线", &mut blank);
            ensure!(
                d["emitters"] == blank["emitters"]
                    && ["rides", "responses", "event_budget", "response_clips"]
                        .iter()
                        .all(|k| d.get(*k).is_none()),
                "请在空白造型中点一笔起线"
            );
            lesson(d, name);
            135
        }
        _ => return Ok(None),
    };
    Ok(Some((tick, 0)))
}
