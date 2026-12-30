//! Frost on a chrysanthemum. The three interleaved groups each hold at
//! most 45 points. Bloom and frost have separate clocks: the white glints
//! borrow the petals' already admitted grains, including the low-cost solo.
use super::{V, Value, json, stroke};
use anyhow::Result;
use mcfx::effect::stroke::refine::{RefineEdit, edit_refine};
const TEAL: V = [0.06, 0.36, 0.38];
const MOSS: V = [0.23, 0.72, 0.54];
const INDIGO: V = [0.14, 0.23, 0.45];
const MIST: V = [0.61, 0.85, 0.99];
const PEARL: V = [0.945, 0.985, 1.];
const AMBER: V = [1., 0.59, 0.12];
const WHEAT: V = [1., 0.91, 0.61];

fn line(
    id: &str,
    name: &str,
    path: &[V],
    n: u32,
    t: [u32; 3],
    colors: [V; 3],
    lite: bool,
) -> Value {
    let mut l = stroke(id, name, path, n, t, colors);
    l["group"] = json!("frost");
    l["schedule"]["interval_ticks"] = json!(3);
    l["cadence"]["alive_limit"] = json!(if lite { 114 } else { 488 });
    l["cadence"]["screen"]["balance"] = json!("joint");
    l["output"]["config"]["scale"]["const"] = json!(if lite { 0.50 } else { 0.67 });
    let s = &mut l["source"]["settings"];
    s["style"]["grain"] = json!([[0, 0.94], [0.28, 1.08], [0.7, 1.01], [1, 0.85]]);
    s["write"]["glow"] = json!(0.32);
    l
}
fn stem(doc: &mut Value, lite: bool) {
    doc["timeline"]["duration_ticks"] = json!(320);
    let mut layers = vec![];
    doc["groups"] = json!([{"id":"frost","label":"露华","pivot":[-0.47,-3.1,0],
        "transform":{"translation":{"const":if lite{[0.,3.36,0.]}else{[0.23,3.87,0.]}},
        "rotation_deg":{"keyframes":[
            {"tick":0,"value":[0,0,2]},{"tick":122,"value":[-1.5,-4,0]},
            {"tick":186,"value":[0,2,-2]},{"tick":276,"value":[-1,7,1.2]}]}}}]);
    if lite {
        layers.push(line(
            "quill",
            "承露 · 一笔",
            &[
                [-1.92, -2.45, 0.48],
                [-1.19, -1.09, 0.32],
                [-0.86, -0.68, 0.04],
                [-0.55, -0.31, -0.08],
                [-0.71, 0.31, -0.38],
                [-1.19, 0.84, -0.9],
            ],
            12,
            [3, 56, 203],
            [TEAL, MOSS, MIST],
            true,
        ));
    } else {
        layers.push(line(
            "stem",
            "虬茎",
            &[
                [-0.52, -3.25, 0.32],
                [-0.19, -2.51, 0.19],
                [-0.29, -1.93, 0.01],
                [-0.61, -1.38, -0.28],
                [-0.56, -0.66, -0.32],
                [-0.23, -0.23, -0.14],
                [0.; 3],
            ],
            15,
            [3, 48, 233],
            [TEAL, MOSS, TEAL],
            false,
        ));
        layers.push(line(
            "fan",
            "左叶 · 回折",
            &[
                [-0.2, -2.58, 0.19],
                [-0.96, -2.19, 0.44],
                [-1.46, -1.72, 0.59],
                [-1.94, -1.64, 0.57],
                [-2.62, -1.78, 0.27],
                [-1.99, -1.96, 0.54],
                [-1.54, -2.31, 0.58],
                [-0.83, -2.41, 0.33],
            ],
            12,
            [19, 35, 222],
            [TEAL, MOSS, TEAL],
            false,
        ));
        layers.push(line(
            "blade",
            "右叶 · 提锋",
            &[
                [-0.28, -1.91, 0.01],
                [0.34, -2.15, 0.3],
                [0.77, -2.36, 0.41],
                [1.38, -2.18, 0.6],
                [2.27, -1.8, 0.51],
                [1.49, -1.92, 0.58],
                [1.06, -2.01, 0.6],
            ],
            10,
            [32, 35, 225],
            [TEAL, MOSS, MIST],
            false,
        ));
        layers.push(line(
            "heart",
            "金蕊",
            &[
                [0.06, 0.01, 0.2],
                [0.27, 0.04, 0.24],
                [0.16, 0.26, 0.24],
                [-0.11, 0.26, 0.36],
                [-0.18, 0.02, 0.34],
                [-0.02, -0.15, 0.41],
                [0.27, -0.15, 0.37],
            ],
            6,
            [47, 18, 241],
            [AMBER, WHEAT, AMBER],
            false,
        ));
    }
    doc["emitters"] = json!(layers);
}
fn open(doc: &mut Value, lite: bool) {
    let l = doc["emitters"].as_array_mut().unwrap();
    if lite {
        l.push(line(
            "snowcup",
            "迎霜 · 扬锋",
            &[
                [-0.55, -0.31, -0.08],
                [-0.51, 0.42, 0.19],
                [-0.02, 1.19, 0.38],
                [0.87, 1.59, 0.27],
                [2.08, 2.37, -0.54],
                [1.97, 1.68, -0.09],
                [1.24, 0.86, 0.41],
            ],
            12,
            [58, 69, 216],
            [INDIGO, MIST, PEARL],
            true,
        ));
        l.push(line(
            "filament",
            "内瓣 · 勾丝",
            &[
                [-0.53, -0.34, -0.08],
                [0.27, -0.12, 0.21],
                [1.09, 0.48, 0.64],
                [1.35, 1.13, 0.64],
                [1.02, 1.07, 0.87],
                [0.14, 0.42, 0.49],
                [-0.13, 0.31, 0.33],
            ],
            12,
            [95, 39, 207],
            [AMBER, WHEAT, MIST],
            true,
        ));
    } else {
        // Direction, reach and hook. Short, cupped inner petals open first.
        for (i, (u, v, len, hook, n, start, vanish)) in [
            (0.180, 0.984, 1.23, 0.19, 7, 48, 235),
            (-0.926, 0.377, 1.36, -0.26, 7, 54, 241),
            (0.932, 0.362, 1.42, 0.29, 7, 58, 241),
            (-0.682, -0.731, 1.00, 0.21, 6, 62, 244),
            (0.621, -0.784, 1.18, -0.22, 7, 68, 245),
            (-0.296, 0.955, 2.19, 0.24, 8, 72, 245),
            (0.667, 0.745, 2.32, -0.26, 8, 78, 243),
            (-0.805, 0.593, 2.28, -0.23, 9, 82, 243),
            (0.999, 0.035, 2.44, 0.28, 9, 88, 243),
            (-0.998, -0.071, 2.41, 0.28, 8, 94, 242),
            (0.823, -0.568, 2.23, -0.26, 8, 98, 246),
            (-0.822, -0.570, 1.99, 0.26, 8, 104, 240),
        ]
        .into_iter()
        .enumerate()
        {
            let small = i < 5;
            let point = |r: f64, w: f64, z: f64| {
                let x = len * (r * u - w * v);
                let y = len * (r * v + w * u);
                let z = z + if small { 0.16 } else { -0.08 };
                [
                    0.965 * x + 0.035 * y + 0.26 * z,
                    0.93 * y - 0.11 * x + 0.36 * z,
                    -0.26 * x - 0.365 * y + 0.89 * z,
                ]
            };
            let path = [
                point(0.12, 0., 0.),
                point(0.38, -0.38 * hook, 0.14),
                point(0.67, -0.3 * hook, 0.08),
                point(0.9, 0.16 * hook, -0.08),
                point(1., 0.61 * hook, -0.12),
                point(0.91, hook, 0.12),
                point(0.74, hook, 0.33),
            ];
            let name = format!("{}瓣 · {:02}", if small { "内" } else { "外" }, i + 1);
            let id = format!("ray{:02}", i + 1);
            let colors = if small {
                [TEAL, [0.6, 0.83, 0.89], WHEAT]
            } else {
                [INDIGO, MIST, PEARL]
            };
            let mut layer = line(
                &id,
                &name,
                &path,
                n,
                [start, if small { 24 } else { 33 }, vanish],
                colors,
                false,
            );
            let tip = path[6];
            let folded = [-tip[0] * 0.55, -tip[1] * 0.52, 0.87];
            layer["source"]["settings"]["flex"] = json!({"keys":[
                {"tick":start,"delta":folded},{"tick":start+37,"delta":[0,0,0]},
                {"tick":185,"delta":[0.06*u,0.08*v,-0.12]},{"tick":259,"delta":[0,-0.13,0.08]}],
                "delay":6,"pin":0.09,"length":0.32,"rebound":0.14});
            l.push(layer);
        }
    }
}
fn frost(doc: &mut Value, lite: bool) {
    for (i, layer) in doc["emitters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        let petal = i >= if lite { 1 } else { 4 };
        let light = if lite {
            146 + (i as u32) * 17
        } else {
            136 + i as u32 * 4
        };
        let mut ink = json!({"locked":true,"base":{"size":if petal{0.94}else{0.89}},
            "marks":[{"arc":0.13,"radius":0.30,"hardness":0.15,"look":{"size":1.21,"gain":0.90}},
                {"arc":0.86,"radius":0.23,"look":{"size":0.76,"tint":MIST,"mix":0.25}}],
            "keys":[{"tick":75,"look":{"gain":0.86},"smooth":true},
                {"tick":135,"look":{"gain":1.05},"smooth":true},
                {"tick":204,"look":{"size":0.96,"gain":1.08},"smooth":true},
                {"tick":251,"look":{"size":0.87,"tint":MIST,"mix":0.42,"fade":0.06}}]});
        if petal {
            ink["sweep"] = json!({"start":light,"end":light+if lite{54}else{37},"from":0.18,"to":1.,
                "radius":0.18,"look":{"size":1.47,"mix":0.97,"tint":PEARL,"gain":1.08}});
        }
        layer["refine"] = ink;
    }
}
fn lesson(doc: &mut Value, step: &str) {
    let mut layer = stroke(
        "practice",
        "折枝",
        &[
            [-2.31, 2.31, 0.2],
            [-1.41, 3.36, -0.27],
            [-0.59, 3.54, -0.43],
            [0.61, 2.88, 0.25],
            [1.48, 3.1, 0.4],
            [2.34, 4.17, 0.15],
        ],
        12,
        [3, 0, 200],
        [TEAL, MIST, WHEAT],
    );
    layer["schedule"]["interval_ticks"] = json!(3);
    layer["output"]["config"]["scale"]["const"] = json!(0.55);
    layer["source"]["settings"]["protect"] = json!([0.27, 0.64]);
    layer["refine"] = match step {
        "锁点调锋" => json!({"locked":true,"base":{"size":0.9}}),
        "淡墨点霜" => json!({"locked":true,"base":{"size":0.76},"marks":[
            {"arc":0.27,"radius":0.18,"look":{"size":1.61,"tint":PEARL,"mix":1}},
            {"arc":0.64,"radius":0.23,"look":{"size":0.74,"tint":INDIGO,"mix":1}}]}),
        _ => json!({"locked":true,"base":{"size":0.77},"keys":[
            {"tick":0,"look":{"gain":0.86},"smooth":true},
            {"tick":94,"look":{"tint":WHEAT,"mix":0.79},"smooth":true},
            {"tick":155,"look":{"size":0.87,"tint":MIST,"mix":0.66},"smooth":true},
            {"tick":218,"look":{"fade":0.67}}],
            "sweep":{"start":52,"end":144,"from":0.,"to":1.,"radius":0.16,
                "look":{"size":1.28,"mix":1.,"tint":PEARL}}}),
    };
    doc["emitters"] = json!([layer]);
}
pub(super) fn apply(step: &str, doc: &mut Value) -> Result<Option<(u32, usize)>> {
    Ok(Some(match step {
        "霜菊立茎" | "一瓣起笔" => {
            stem(doc, step == "一瓣起笔");
            (54, 0)
        }
        "依次舒瓣" => {
            let lite = doc["emitters"][0]["id"] == "quill";
            open(doc, lite);
            (123, if lite { 1 } else { 5 })
        }
        "凝霜点光" => {
            let lite = doc["emitters"][0]["id"] == "quill";
            frost(doc, lite);
            (181, if lite { 1 } else { 6 })
        }
        "锁点调锋" | "淡墨点霜" | "渐变收锋" => {
            lesson(doc, step);
            (102, 0)
        }
        "细毫重采" | "锁点精修" => {
            let ids = doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>();
            *doc = edit_refine(
                doc,
                &ids,
                &[
                    RefineEdit::Lock {
                        locked: step == "锁点精修",
                    },
                    RefineEdit::Scale {
                        factor: 0.74 / 0.78,
                    },
                ],
            )?;
            (142, 0)
        }
        _ => return Ok(None),
    }))
}
pub(super) fn offer(doc: &Value, l: &[Value]) -> &'static [&'static str] {
    if l.iter().any(|p| p.get("refine").is_some()) {
        return &[];
    }
    if doc["groups"][0]["id"] == "marsh"
        && l.len() == 9
        && doc["stroke_motions"].is_array()
        && l.iter()
            .all(|p| p["group"] == "marsh" && p["output"]["config"]["scale"]["const"] == 0.78)
    {
        return &["细毫重采", "锁点精修"];
    }
    if doc["groups"][0]["id"] != "frost" || l.iter().any(|p| p["group"] != "frost") {
        return &[];
    }
    match (l[0]["id"].as_str(), l.len()) {
        (Some("stem"), 4) | (Some("quill"), 1) => &["依次舒瓣"],
        (Some("stem"), 16) | (Some("quill"), 3) => &["凝霜点光"],
        _ => &[],
    }
}
