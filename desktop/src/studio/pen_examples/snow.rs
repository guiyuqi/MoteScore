//! The same per-tick particle envelopes as Wind Bamboo. The clump has
//! three independently rooted reeds, leaving room for the left-to-right wave.
use super::{V, Value, json, reed, stroke};
use anyhow::Result;
use mcfx::effect::stroke::{MotionEdit, WindKind, WindZone, edit_motions};

const INK: V = [0.043, 0.27, 0.34];
const MOSS: V = [0.17, 0.68, 0.62];
const RIME: V = [0.68, 0.92, 0.98];
const STRAW: V = [0.98, 0.64, 0.24];
const MILK: V = [1., 0.965, 0.81];
const PEARL: V = [0.985, 0.997, 1.];
const FEATHER: [V; 5] = [
    [0.; 3],
    [0.15, 0.27, -0.025],
    [0.38, 0.59, -0.08],
    [0.69, 0.85, -0.15],
    [1.07, 1.01, -0.14],
];

fn ink(mut l: Value, lite: bool) -> Value {
    l["group"] = json!("marsh");
    l["schedule"]["interval_ticks"] = json!(if lite { 3 } else { 2 });
    l["cadence"]["alive_limit"] = json!(if lite { 114 } else { 488 });
    l["cadence"]["screen"]["balance"] = json!("joint");
    l
}

fn stems(doc: &mut Value, lite: bool) {
    let mut reeds = vec![];
    for (id, label, p, n, start, duration, end) in [
        (
            "rush",
            "苇 · 中锋",
            [
                [-0.64, -2.64, 0.27],
                [-0.29, -1.49, 0.36],
                [-0.17, -0.49, 0.14],
                [-0.25, 0.28, -0.09],
                [-0.62, 1.27, -0.28],
            ],
            18,
            4,
            48,
            244,
        ),
        (
            "bank",
            "苇 · 远岸",
            [
                [-0.79, -2.49, -0.27],
                [-0.88, -1.76, -0.43],
                [-1.15, -0.87, -0.71],
                [-1.55, -0.24, -0.93],
                [-2.12, 0.19, -0.99],
            ],
            10,
            35,
            29,
            238,
        ),
        (
            "pool",
            "苇 · 近水",
            [
                [-0.27, -2.58, 0.35],
                [0.27, -1.46, 0.52],
                [0.69, -0.76, 0.88],
                [1.12, -0.17, 1.03],
                [1.73, 0.26, 0.99],
            ],
            12,
            45,
            29,
            242,
        ),
    ] {
        let mut l = if lite {
            ink(
                stroke(
                    id,
                    label,
                    &[
                        [-1.37, -1.95, -0.48],
                        [-0.71, -1.04, -0.18],
                        [-0.44, -0.35, 0.07],
                        [-0.15, 0.25, 0.24],
                        [0.29, 0.85, 0.43],
                    ],
                    12,
                    [4, 48, 239],
                    [INK, MOSS, STRAW],
                ),
                true,
            )
        } else {
            ink(
                stroke(id, label, &p, n, [start, duration, end], [INK, MOSS, STRAW]),
                false,
            )
        };
        l["cadence"]["screen"]["priority"] = json!(if id == "rush" { 100 } else { 90 });
        let s = &mut l["source"]["settings"];
        s["style"]["width"] = json!([[0, 0.09], [0.37, 0.057], [0.71, 0.048], [1, 0.022]]);
        s["style"]["grain"] = json!([[0, 0.83], [0.26, 1.09], [0.86, 0.93], [1, 0.65]]);
        s["protect"] = json!([0.33, 0.63]);
        reeds.push(l);
        if lite {
            break;
        }
    }
    doc["timeline"]["duration_ticks"] = json!(320);
    doc["groups"] =
        json!([{"id":"marsh","label":"秋汀","transform":{"translation":{"const":[0.,3.23,0.]}}}]);
    doc["emitters"] = json!(reeds);
}

fn plumes(doc: &mut Value, lite: bool) {
    for (id, label, parent, arc, path, n, start) in [
        (
            "edge",
            "叶 · 水青",
            "rush",
            0.33,
            [
                [0.; 3],
                [0.58, 0.52, 0.06],
                [1.06, 0.68, 0.27],
                [1.75, 0.69, 0.58],
                [2.61, 0.25, 0.6],
            ],
            8,
            60,
        ),
        (
            "slip",
            "叶 · 折光",
            "bank",
            0.4,
            [
                [0.; 3],
                [-0.54, 0.51, 0.16],
                [-1.11, 0.68, 0.41],
                [-1.69, 0.57, 0.54],
                [-2.15, 0.28, 0.64],
            ],
            8,
            67,
        ),
        (
            "snow",
            "穗 · 月白",
            "rush",
            1.,
            [
                [0.; 3],
                [-0.12, 0.37, -0.04],
                [-0.17, 0.75, -0.07],
                [-0.11, 1.13, 0.01],
                [0.06, 1.54, 0.17],
            ],
            8,
            72,
        ),
        (
            "ice",
            "穗 · 冷霜",
            "bank",
            1.,
            [
                [0.; 3],
                [-0.24, 0.22, -0.07],
                [-0.59, 0.45, -0.26],
                [-0.99, 0.58, -0.1],
                [-1.35, 0.53, 0.18],
            ],
            7,
            77,
        ),
        ("glint", "穗 · 暖光", "pool", 1., FEATHER, 8, 82),
        (
            "fluff",
            "絮 · 飞雪",
            "snow",
            0.46,
            [
                [0.; 3],
                [0.12, 0.17, 0.04],
                [0.23, 0.35, 0.01],
                [0.38, 0.46, -0.07],
                [0.54, 0.54, -0.13],
            ],
            8,
            87,
        ),
    ] {
        if lite && !matches!(id, "edge" | "snow") {
            continue;
        }
        let leaf = matches!(id, "edge" | "slip");
        let colors = match id {
            "edge" => [INK, MOSS, RIME],
            "slip" => [INK, MOSS, [0.72, 0.89, 0.49]],
            "fluff" => [MILK, PEARL, RIME],
            "ice" => [STRAW, RIME, PEARL],
            _ => [STRAW, MILK, PEARL],
        };
        let mut l = if lite {
            if leaf {
                ink(
                    stroke(
                        id,
                        label,
                        &[
                            [0.; 3],
                            [-0.14, 0.73, 0.17],
                            [-0.52, 1.34, 0.31],
                            [-1.08, 1.73, 0.38],
                            [-1.63, 1.82, 0.41],
                        ],
                        7,
                        [35, 24, 220],
                        colors,
                    ),
                    true,
                )
            } else {
                ink(stroke(id, label, &FEATHER, 8, [51, 24, 220], colors), true)
            }
        } else {
            ink(stroke(id, label, &path, n, [start, 24, 232], colors), false)
        };
        l["cadence"]["screen"]["priority"] = json!(if leaf { 65 } else { 85 });
        let s = &mut l["source"]["settings"];
        // Writing samples depend on rest-arc placement. Drop one late emission
        // per affected stroke, keeping the original cadence and peak intact.
        let trim = match (lite, id) {
            (true, "edge") => 3,
            (false, "slip" | "fluff") => 1,
            _ => 0,
        };
        if trim > 0 {
            s["write"]["hold"] = json!(s["write"]["hold"].as_u64().unwrap() - trim);
        }
        s["bind"] = json!({"parent":parent,"arc":arc,"tangent":true,"scale":if lite && !leaf{1.38}else{1.}});
        if leaf {
            s["style"]["width"] =
                json!([[0, 0.01], [0.23, 0.12], [0.48, 0.19], [0.68, 0.09], [1, 0.]]);
        } else {
            s["style"]["width"] = json!([
                [0, 0.033],
                [0.14, 0.22],
                [0.42, 0.31],
                [0.72, 0.24],
                [0.94, 0.08],
                [1, 0.]
            ]);
            s["style"]["grain"] = json!([
                [0, 0.65],
                [0.23, 1.12],
                [0.54, 1.27],
                [0.73, 0.98],
                [1, 0.36]
            ]);
            s["style"]["feather"] = json!(0.37);
            s["style"]["scatter"] = json!(0.022);
            s["style"]["twist"] = json!(68.);
        }
        doc["emitters"].as_array_mut().unwrap().push(l);
    }
}

fn wind(doc: &mut Value, lite: bool) {
    doc["stroke_motions"] = json!([{
        "id":"breeze","label":"汀上西风","markers":{"crest":142,"rest":234},
        "keys":[
            {"tick":0,"delta":[0,0,0]},{"tick":61,"delta":[0,0,0]},
            {"tick":83,"delta":[0.22,-0.06,0.12]},{"tick":108,"delta":[-0.085,0.025,-0.03]},
            {"tick":142,"delta":[1.17,-0.41,-0.26]},{"tick":169,"delta":[-0.31,0.09,0.14]},
            {"tick":199,"delta":[0.26,-0.07,0.12]},{"tick":234,"delta":[0,0,0]}],
        "field":{"kind":"front","center":[0,3.3,0],"radius":6.7,"axis":[1,0,0.18],"speed":0.185,
                 "falloff":0.37,"path":[{"tick":0,"delta":[0,0,0]},{"tick":74,"delta":[-0.28,0,0]},{"tick":170,"delta":[0.43,0.3,0.12]},
                    {"tick":244,"delta":[0.43,-0.16,0.16]}]}
    }]);
    for l in doc["emitters"].as_array_mut().unwrap() {
        let id = l["id"].as_str().unwrap().to_owned();
        let (gain, pin, delay, length) = match id.as_str() {
            "rush" => (if lite { 0.81 } else { 0.98 }, 0.11, 9, 0.76),
            "bank" => (0.76, 0.14, 8, 0.68),
            "pool" => (0.83, 0.08, 11, 0.8),
            "edge" | "slip" => (0.32, 0., 13, 0.72),
            "fluff" => (0.32, 0., 4, 0.48),
            _ => (0.24, 0., 7, 0.78),
        };
        let s = &mut l["source"]["settings"];
        s["flex"] = json!({"pin":pin,"delay":delay,"length":length,"rebound":0.17});
        s["drives"] = json!([{"motion":"breeze","gain":gain}]);
        if id == "edge" || id == "slip" {
            s["drives"][0]["mask"] = json!([[0, 0], [0.42, 0.3], [0.74, 0.91], [1, 1]]);
        }
        if id == "fluff" {
            let b = &mut s["bind"];
            b["cue"] = json!({"motion":"breeze","marker":"crest","offset":-11,"drift":0.0012});
            b["inherit"] = json!(0.29);
            b["gravity"] = json!([0.00004, -0.00017, 0.00009]);
            b["spin"] = json!(-1.46);
        }
    }
}

fn lesson(doc: &mut Value, step: &str) {
    let moving = step != "同起同落";
    let release = step == "借风而去";
    let mut track = json!({"id":"sway","label":"摇曳","markers":{"crest":102},"keys":[
        {"tick":0,"delta":[0,0,0]},{"tick":45,"delta":[0,0,0]},
        {"tick":102,"delta":[0.98,-0.41,0.21]},{"tick":147,"delta":[-0.31,0.15,0.13]},
        {"tick":193,"delta":[0,0,0]}]});
    if moving {
        track["field"] = json!({"kind":"front","center":[0,3.2,0],"radius":6.,"speed":0.105});
    }
    doc["stroke_motions"] = json!([track]);
    let mut layers = vec![];
    for (i, (id, label, x)) in [
        ("left", "西", -2.),
        ("middle", "中", 0.),
        ("right", "东", 2.),
        ("seed", "絮", 0.),
    ]
    .into_iter()
    .enumerate()
    {
        let path = if i == 3 {
            [[0.; 3], [0.21, 0.42, -0.04], [0.57, 0.71, -0.13]]
        } else {
            [[x, -1.22, 0.], [x + 0.08, -0.31, 0.12], [x, 0.86, 0.06]]
        };
        let mut l = stroke(
            id,
            label,
            &path,
            6,
            [3, 0, 200],
            if i == 3 {
                [STRAW, MILK, PEARL]
            } else {
                [INK, MOSS, RIME]
            },
        );
        l["schedule"]["start_tick"] = json!(if i >= 2 { 6 } else { 3 });
        l["schedule"]["interval_ticks"] = json!(6);
        l["group"] = json!("study");
        let s = &mut l["source"]["settings"];
        s["drives"] = json!([{"motion":"sway","gain":if i==3{0.38}else{1.}}]);
        s["flex"] = json!({"pin":0.08,"length":0.51});
        if i == 3 {
            s["bind"] = json!({"parent":"middle","arc":1.,"tangent":true});
            if release {
                s["bind"]["cue"] = json!({"motion":"sway","threshold":0.305,"drift":0.001});
                s["bind"]["spin"] = json!(1.6);
                s["bind"]["inherit"] = json!(0.64);
                s["bind"]["gravity"] = json!([0.00011, -0.00028, 0.00006]);
            }
        }
        layers.push(l);
    }
    doc["groups"] = json!([{"id":"study","label":"风的方向","transform":{"translation":{"const":[0.,3.23,0.]}}}]);
    doc["emitters"] = json!(layers);
}

pub(super) fn apply(step: &str, doc: &mut Value) -> Result<Option<(u32, usize)>> {
    Ok(Some(match step {
        "芦雪立苇" | "一穗起笔" => {
            stems(doc, step == "一穗起笔");
            (76, 0)
        }
        "扫叶点穗" => {
            plumes(doc, doc["emitters"].as_array().unwrap().len() == 1);
            (114, 0)
        }
        "西风飞絮" => {
            wind(doc, doc["emitters"].as_array().unwrap().len() == 3);
            (142, 0)
        }
        "同起同落" | "风过草低" | "借风而去" => {
            lesson(doc, step);
            (102, 1)
        }
        "提取竹风" => {
            *doc = edit_motions(
                doc,
                &[MotionEdit::Extract {
                    motion: "gust".into(),
                    layer: "culm".into(),
                    matching: true,
                    link_releases: true,
                }],
            )?;
            (154, 0)
        }
        "竹林过风" => {
            *doc = edit_motions(
                doc,
                &[MotionEdit::Field {
                    motion: "gust".into(),
                    field: Some(WindZone {
                        kind: WindKind::Front,
                        center: [0., 3.23, 0.],
                        radius: 9.,
                        speed: 0.17,
                        ..Default::default()
                    }),
                }],
            )?;
            (154, 0)
        }
        _ => return Ok(None),
    }))
}
pub(super) fn offer(doc: &Value, l: &[Value]) -> &'static [&'static str] {
    let ids = l
        .iter()
        .filter_map(|v| v["id"].as_str())
        .collect::<Vec<_>>();
    if ids.len() != l.len() {
        return &[];
    }
    if doc["groups"][0]["id"] == "bamboo" {
        let prior = reed::offer(l);
        if !prior.is_empty() {
            return prior;
        }
        if ids.as_slice()
            != [
                "culm", "low", "high", "blade", "tip", "dew", "sky", "rain", "sun",
            ]
            || l.iter().any(|p| p["group"] != "bamboo")
        {
            return &[];
        }
        if doc.get("stroke_motions").is_none()
            && l.iter().all(|p| {
                let s = &p["source"]["settings"];
                s.get("drives").is_none()
                    && s["flex"]["keys"].as_array().is_some_and(|a| !a.is_empty())
            })
        {
            return &["提取竹风"];
        }
        if doc["stroke_motions"][0]["id"] == "gust"
            && doc["stroke_motions"][0]["field"].is_null()
            && l.iter()
                .all(|p| p["source"]["settings"]["drives"][0]["motion"] == "gust")
        {
            return &["竹林过风"];
        }
        return &[];
    }
    if doc.get("stroke_motions").is_some()
        || l.iter().any(|p| {
            let s = &p["source"]["settings"];
            p["group"] != "marsh"
                || s.get("flex").is_some()
                || s.get("drives").is_some()
                || ["cue", "release", "spin", "inherit", "gravity"]
                    .iter()
                    .any(|k| s["bind"].get(k).is_some())
        })
    {
        return &[];
    }
    match ids.as_slice() {
        ["rush"] | ["rush", "bank", "pool"] => &["扫叶点穗"],
        ["rush", "edge", "snow"]
        | [
            "rush",
            "bank",
            "pool",
            "edge",
            "slip",
            "snow",
            "ice",
            "glint",
            "fluff",
        ] => &["西风飞絮"],
        _ => &[],
    }
}
