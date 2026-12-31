//! Three beats per exposure. Separate the dragonfly's flight, the wingbeat
//! in its moving frame and the ring that lives on in the pond after contact.
use super::{V, Value, json, stroke};
use anyhow::{Context, Result, ensure};
use mcfx::effect::ride::edit::{self, Edit};
const CONTACT: V = [0.72, 1.02, 0.42];
const POND: V = [0., 1.62, 0.08];
const INK: V = [0.055, 0.24, 0.34];
const LEAF: V = [0.08, 0.75, 0.61];
const SKY: V = [0.39, 0.87, 1.];
const GOLD: V = [1., 0.74, 0.18];
const CORAL: V = [1., 0.23, 0.12];

pub(super) fn curve<T: serde::Serialize>(keys: &[(u32, T)]) -> Value {
    let keys = keys
        .iter()
        .map(|(t, v)| json!({"tick":t,"value":v,"easing":"smooth"}))
        .collect::<Vec<_>>();
    json!({"keyframes":keys})
}
pub(super) fn schedule(start: u32, beats: u32) -> Value {
    json!({"type":"repeating","start_tick":start,"end_tick":start+beats*3,"interval_ticks":3})
}
pub(super) fn blade(
    id: &str,
    label: &str,
    path: &[V],
    count: u32,
    timing: [u32; 2],
    colors: [V; 3],
    budget: u32,
) -> Value {
    let [start, beats] = timing;
    let end = start + beats * 3;
    let mut row = stroke(id, label, path, count, [start, 0, end - 40], colors);
    row["schedule"] = schedule(start, beats);
    row["cadence"]["alive_limit"] = budget.into();
    row["cadence"]["screen"]["balance"] = json!("joint");
    let width = if budget == 488 { 0.56 } else { 0.44 };
    row["output"]["config"]["scale"] = curve(&[
        (start, 0.17),
        (start + 23, width),
        (end - 38, width * 0.92),
        (end - 1, 0.13),
    ]);
    let s = &mut row["source"]["settings"];
    s["style"]["grain"] = json!([[0, 0.82], [0.37, 1.06], [0.85, 0.97], [1, 0.7]]);
    s["style"]["width"] = json!([[0, 0], [0.4, 0.077], [0.94, 0.025], [1, 0]]);
    s["write"]["glow"] = json!(0.3);
    s["wind"] = json!({"vector":[0.15,0.035,0.14],"period":134,"phase":start});
    row
}

fn shore(d: &mut Value, lite: bool) {
    d["timeline"]["duration_ticks"] = 320.into();
    let sedge = [
        [-3.22, 0.86, -0.63],
        [-2.97, 1.49, -0.64],
        [-2.86, 2.23, -0.41],
        [-2.49, 3.05, -0.07],
        [-1.94, 3.44, 0.18],
        [-1.31, 3.46, 0.37],
        [-0.94, 3.16, 0.47],
    ];
    let mut reeds = vec![if lite {
        blade(
            "reed",
            "新蒲 · 一茎",
            &sedge,
            12,
            [14, 74],
            [INK, LEAF, SKY],
            114,
        )
    } else {
        blade(
            "reed",
            "青蒲 · 长叶",
            &sedge,
            17,
            [4, 90],
            [INK, LEAF, SKY],
            488,
        )
    }];
    if !lite {
        reeds.push(blade(
            "bend",
            "折叶 · 映碧",
            &[
                [-3.22, 0.84, -0.66],
                [-3.12, 1.28, -0.51],
                [-2.6, 1.83, -0.2],
                [-1.82, 2.17, 0.05],
                [-1.25, 2.07, 0.26],
                [-1.04, 1.6, 0.46],
            ],
            11,
            [13, 94],
            [INK, [0.17, 0.55, 0.37], [0.62, 0.91, 0.48]],
            488,
        ));
        reeds.push(blade(
            "spike",
            "蒲芯 · 金穗",
            &[
                [-3.22, 0.81, -0.67],
                [-3.5, 1.93, -0.78],
                [-3.78, 2.57, -0.43],
                [-4.01, 3.04, -0.08],
                [-4.13, 3.43, 0.13],
                [-4.19, 3.81, 0.24],
            ],
            14,
            [22, 97],
            [INK, LEAF, GOLD],
            488,
        ));
    }
    d["emitters"] = Value::Array(reeds);
}

fn pads(d: &mut Value) {
    let mut small = blade(
        "pad",
        "浮萍 · 远瓣",
        &[
            [2.63, 1., -1.46],
            [2.29, 0.99, -1.18],
            [2.12, 1.04, -1.49],
            [2.38, 1.06, -1.83],
            [2.92, 1.18, -1.96],
            [3.23, 1.1, -1.61],
            [3.05, 1.05, -1.27],
            [2.72, 1., -1.22],
        ],
        11,
        [29, 85],
        [SKY, INK, LEAF],
        488,
    );
    let mut broad = blade(
        "lotus",
        "睡莲 · 缺月",
        &[
            [3.35, 1.08, -0.42],
            [2.78, 0.94, 0.04],
            [2.58, 1.04, -0.49],
            [2.76, 1.12, -0.97],
            [3.45, 1.25, -1.18],
            [4.09, 1.18, -0.85],
            [4.24, 1.04, -0.23],
            [3.92, 1., 0.21],
            [3.49, 0.96, 0.24],
            [3.38, 1.08, -0.22],
        ],
        16,
        [38, 70],
        [LEAF, [0.29, 0.74, 0.41], [0.9, 1., 0.58]],
        488,
    );
    for row in [&mut small, &mut broad] {
        row["source"]["settings"]["wind"] = json!({"vector":[0.04,0.1,-0.05],"period":87});
    }
    d["emitters"].as_array_mut().unwrap().extend([small, broad]);
}

pub(super) fn dots(
    id: &str,
    label: &str,
    sched: &Value,
    points: &[V],
    color: V,
    scale: f64,
) -> Value {
    let pts = points
        .iter()
        .map(|p| json!({"position":p}))
        .collect::<Vec<_>>();
    json!({"id":id,"label":label,"source":{"type":"points","points":pts},"schedule":sched,
         "transform":{},"output":{"particle":"minecraft:dust","config":{"color":{"const":color},"scale":{"const":scale}}}})
}

fn ride(keys: Value, members: &[&str], orient: bool) -> Value {
    let members = members
        .iter()
        .map(|layer| json!({"layer":layer}))
        .collect::<Vec<_>>();
    json!([{"id":"flight","label":"掠水","keys":keys,"members":members,"orient":orient,"bank":if orient{19.}else{0.}}])
}

fn beats(start: u32, end: u32, side: f64) -> Value {
    let frames: Vec<_> = (start..end)
        .step_by(6)
        .enumerate()
        .map(|(i, t)| {
            let lift = if i % 2 == 0 { -32. } else { 13. };
            (t, [side * lift, side * 5., 0.])
        })
        .collect();
    curve(&frames)
}

pub(super) fn takeoff(d: &mut Value, lite: bool) {
    // Wing coordinates run along local Z. Local +X always points towards
    // the dragonfly's paired gold eyes, regardless of the turn in the path.
    let route = [
        (36, [-4.65, 2.59, 0.75]),
        (60, [-2.35, 3.75, 0.42]),
        (78, [-1.04, 4.15, -0.39]),
        (93, [0.59, 4.07, -0.91]),
        (109, [2.21, 3.53, -0.47]),
        (122, [2.46, 2.92, 0.54]),
        (135, [1.43, 2.65, 1.22]),
        (150, [-0.12, 2.56, 1.07]),
        (162, [-0.81, 2.02, 0.61]),
        (174, [-0.29, 1.32, 0.29]),
        (183, CONTACT),
        (195, [1.78, 1.48, 0.77]),
        (213, [2.56, 2.57, 1.14]),
        (234, [2.18, 3.63, 0.25]),
        (249, [1.08, 3.82, -0.74]),
        (270, [-1.11, 4.54, -1.09]),
        (294, [-3.62, 5.34, -0.56]),
    ];
    let keys = route
        .iter()
        .map(|(t, v)| json!({"tick":t,"value":v,"easing":"linear"}))
        .collect();
    let active = schedule(42, if lite { 84 } else { 83 });
    let body: &[V] = if lite {
        &[
            [0.23, 0., 0.],
            [0., 0., 0.],
            [-0.23, 0., 0.],
            [-0.5, 0.01, 0.],
            [-0.77, 0.05, 0.],
        ]
    } else {
        &[
            [0.1, 0., 0.],
            [-0.06, 0., 0.],
            [-0.27, -0.03, 0.],
            [-0.48, -0.05, 0.],
            [-0.74, -0.03, 0.],
            [-0.98, 0., 0.],
            [-1.22, 0.05, 0.],
        ]
    };
    let mut abdomen = dots(
        "dragon",
        "赤蜓 · 朱尾",
        &active,
        body,
        CORAL,
        if lite { 0.55 } else { 0.74 },
    );
    abdomen["output"]["config"]["color"] = curve(&[
        (42, GOLD),
        (82, CORAL),
        (137, [1., 0.39, 0.13]),
        (183, [1., 0.84, 0.36]),
        (213, CORAL),
        (289, GOLD),
    ]);
    let rows = d["emitters"].as_array_mut().unwrap();
    rows.push(abdomen);
    let mut names = vec!["dragon", "wing_a", "wing_b"];
    for (name, label, s) in [
        ("wing_a", "左翅 · 蝉纱", -1.),
        ("wing_b", "右翅 · 冰绡", 1.),
    ] {
        let veil = if lite {
            vec![[0.14, 0.03, s * 0.66], [-0.33, 0.04, s * 0.57]]
        } else {
            vec![
                [0.13, 0.04, s * 0.21],
                [0.25, 0.04, s * 0.57],
                [0.35, 0.08, s * 0.94],
                [0.31, 0.11, s * 1.18],
                [0.09, 0.11, s * 0.98],
                [0.03, 0.07, s * 0.61],
                [-0.09, 0.07, s * 0.32],
                [-0.16, 0.05, s * 0.69],
                [-0.31, 0.05, s * 1.04],
                [-0.54, 0.09, s * 1.11],
                [-0.45, 0.09, s * 0.76],
            ]
        };
        let mut wing = dots(
            name,
            label,
            &active,
            &veil,
            SKY,
            if lite { 0.43 } else { 0.49 },
        );
        wing["output"]["config"]["color"] = curve(&[
            (42, LEAF),
            (93, SKY),
            (150, [0.83, 0.91, 1.]),
            (183, [1., 0.94, 0.63]),
            (249, SKY),
            (289, [0.15, 0.62, 0.82]),
        ]);
        wing["transform"]["rotation_deg"] = beats(42, 294, s);
        wing["transform"]["scale"] = curve(&[
            (42, [0.45; 3]),
            (60, [1.; 3]),
            (165, [0.96; 3]),
            (183, [0.62; 3]),
            (199, [1.; 3]),
            (288, [0.59; 3]),
        ]);
        rows.push(wing);
    }
    if !lite {
        rows.push(dots(
            "eyes",
            "复眼 · 双金",
            &active,
            &[[0.25, 0.03, -0.105], [0.25, 0.03, 0.105]],
            GOLD,
            0.72,
        ));
        names.push("eyes");
    }
    d["rides"] = ride(Value::Array(keys), &names, true);
}

fn splash(at: u32, anchor: V, delay: u32) -> Value {
    json!([{"id":"splash","source":"flight","target":"water","kind":"touch",
        "level":anchor[1],"at":at,"delay":delay,"anchor":anchor}])
}

fn wave(start: u32, length: u32, count: u32, anchor: V, width: f64) -> Value {
    // Put the entire expansion inside the layer's local transform, so that
    // moving contact shifts even the first tiny ring and its fade together.
    let end = start + 3 * (length - 1);
    let radial = curve(&[
        (start, [0.14, 1., 0.13]),
        (start + 14, [0.83, 1., 0.76]),
        (end - 24, [1.61, 1., 1.42]),
        (end, [2.34, 1., 1.98]),
    ]);
    json!({"id":"water","label":"回波 · 水环","schedule":schedule(start,length),
        "source":{"type":"generator","kind":"ring","settings":{"count":{"const":count},"radius":{"const":1.}}},
        "transform":{"translation":{"const":anchor},"scale":radial,
           "rotation_deg":curve(&[(start,[8.,3.,-2.]),(end,[6.,79.,0.])])},
        "output":{"particle":"minecraft:dust","config":{
            "scale":curve(&[(start,width*0.69),(start+12,width),(end-35,width*0.85),(end,0.09)]),
            "color":curve(&[(start,GOLD),(start+16,SKY),(end-41,LEAF),(end,INK)])}}})
}
fn touch(d: &mut Value, lite: bool) {
    // In the sparse take the ring occupies the next tick after the wings.
    let delay = if lite { 1 } else { 0 };
    let ring = wave(
        183 + delay,
        42,
        if lite { 9 } else { 14 },
        CONTACT,
        if lite { 0.43 } else { 0.54 },
    );
    d["emitters"].as_array_mut().unwrap().push(ring);
    d["responses"] = splash(183 + delay, CONTACT, delay);
    d["color_score"]["lighting"] = json!({"unified":true,"layers":[
        {"id":"mirror","label":"赤蜓 · 水色相传","layers":["water"],
         "link":{"source":"dragon","tail":11,"mix":0.73},
         "pose":{"center":[0.,0.,0.],"radius":1.12,"feather":0.72},
         "grade":{"tone":{"lightness":0.08,"warmth":0.17}}},
        {"id":"tint","label":"草梢 · 掠影","layers":if lite{vec!["reed"]}else{vec!["reed","bend","spike","pad","lotus"]},
         "link":{"source":"wing_a","tail":8,"mix":0.54},"pose":{"center":[0.,0.,0.],"radius":1.45},
         "grade":{"tone":{"lightness":0.15}}}
    ]});
}

fn lesson(step: &str, d: &mut Value) {
    let pond = step == "触水";
    let both = step == "同飞";
    let mut rows = vec![blade(
        "bank",
        "岸线",
        &[
            [-2.18, 1.5, -0.3],
            [-1.1, 1.68, 0.11],
            [0., 1.63, 0.08],
            [1.34, 1.42, 0.11],
            [2.12, 1.49, -0.23],
        ],
        6,
        [3, if pond { 56 } else { 79 }],
        [INK, SKY, LEAF],
        54,
    )];
    let active = schedule(3, 79);
    let keys = curve(&[
        (3, [-2.13, 2.32, -0.41]),
        (60, [-1.24, 3.51, 0.52]),
        (93, [-0.11, 3.67, 0.56]),
        (117, [0.94, 3.3, -0.01]),
        (144, [1.31, 2.83, -0.36]),
        (171, if pond { POND } else { [1.68, 2.71, -0.26] }),
        (201, [1.29, 2.95, 0.67]),
        (237, [2.18, 3.57, 0.32]),
    ]);
    if both {
        for (id, label, s, col) in [("crimson", "朱砂", -1., CORAL), ("jade", "青碧", 1., SKY)]
        {
            rows.push(dots(
                id,
                label,
                &active,
                &[
                    [-0.18, 0., s * 0.28],
                    [0., s * 0.07, s * 0.33],
                    [0.14, s * 0.14, s * 0.37],
                ],
                col,
                0.51,
            ));
        }
        d["rides"] = ride(keys["keyframes"].clone(), &["crimson", "jade"], false);
    } else {
        rows.push(dots(
            "dragon",
            "双珠",
            &active,
            &[[0.12, 0., 0.], [-0.17, 0., 0.]],
            GOLD,
            0.51,
        ));
        for (id, s) in [("wing_a", -1.), ("wing_b", 1.)] {
            let mut w = dots(
                id,
                if s < 0. { "左羽" } else { "右羽" },
                &active,
                &[[0.18, 0., s * 0.6], [-0.25, 0., s * 0.48]],
                SKY,
                0.42,
            );
            w["transform"]["rotation_deg"] = beats(3, 240, s);
            rows.push(w);
        }
        d["rides"] = ride(
            keys["keyframes"].clone(),
            &["dragon", "wing_a", "wing_b"],
            true,
        );
        if pond {
            rows.push(wave(171, 23, 6, POND, 0.44));
            d["responses"] = splash(171, POND, 0);
        }
    }
    d["emitters"] = Value::Array(rows);
}

fn names(d: &Value, ids: &[&str]) -> bool {
    d["emitters"].as_array().is_some_and(|l| {
        l.iter()
            .map(|e| e["id"].as_str())
            .eq(ids.iter().copied().map(Some))
    })
}
fn is_ferry(d: &Value) -> bool {
    names(
        d,
        &[
            "wood",
            "high",
            "low",
            "north",
            "north_mid",
            "south",
            "south_mid",
            "fly",
            "wing_a",
            "wing_b",
            "water",
        ],
    ) && d["color_score"]["lighting"]["unified"] == true
}
fn can_join(d: &Value) -> bool {
    d.get("rides").is_none()
        && edit::repeats(d).iter().any(|ids| {
            ids.iter()
                .map(String::as_str)
                .eq(["fly", "wing_a", "wing_b"])
        })
}
fn extract(d: &mut Value) -> Result<()> {
    let mut next = edit::apply(
        d,
        vec![Edit::Extract {
            track: "flight".into(),
            layers: vec!["fly".into(), "wing_a".into(), "wing_b".into()],
        }],
    )?;
    let track = &mut next["rides"][0];
    track["label"] = json!("掠水");
    track["orient"] = json!(false);
    track["bank"] = json!(0.);
    *d = next;
    Ok(())
}
fn echo(d: &mut Value) {
    let rows = d["emitters"].as_array_mut().unwrap();
    // The original sketched 15 frames of water before the insect arrived.
    // Keep that budget on a separate reflection, away from the touch point.
    let mut reflection = rows[10].clone();
    reflection["id"] = json!("pond");
    reflection["label"] = json!("浅滩 · 斜光");
    reflection["schedule"]["end_tick"] = json!(207);
    reflection["transform"]["translation"] =
        curve(&[(162, [-1.68, 0.79, 0.12]), (204, [-1.11, 0.84, 0.28])]);
    reflection["transform"]["scale"] = json!({"const":[1.84,1.,0.51]});
    reflection["output"]["config"]["color"] = curve(&[(162, INK), (192, LEAF), (204, SKY)]);
    let water = &mut rows[10];
    let touch = [2.12, 0.87, 0.56];
    water["schedule"]["start_tick"] = json!(207);
    water["source"]["settings"]["radius"] = json!({"const":1.});
    water["transform"]["translation"] = json!({"const":touch});
    water["transform"]["rotation_deg"] = curve(&[(207, [9., 0., 0.]), (309, [6., 96., -2.])]);
    water["transform"]["scale"] = curve(&[
        (207, [0.12, 1., 0.11]),
        (221, [0.96, 1., 0.85]),
        (264, [1.73, 1., 1.65]),
        (309, [2.59, 1., 2.34]),
    ]);
    water["output"]["config"]["color"] = curve(&[(207, GOLD), (224, SKY), (257, LEAF), (309, INK)]);
    water["output"]["config"]["scale"]["keyframes"]
        .as_array_mut()
        .unwrap()
        .retain(|k| k["tick"].as_u64() >= Some(207));
    rows.push(reflection);
    d["responses"] = splash(207, touch, 0);
}

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    if d["timeline"]["duration_ticks"] != 320 || d.get("responses").is_some() {
        return &[];
    }
    if d["emitters"][0]["id"] == "reed"
        && d["emitters"][0]["source"]["kind"] == "ink_stroke"
        && d["color_score"].get("lighting").is_none()
    {
        if d.get("rides").is_none() {
            if names(d, &["reed", "bend", "spike"]) {
                return &["池上浮萍"];
            }
            if names(d, &["reed", "bend", "spike", "pad", "lotus"]) || names(d, &["reed"]) {
                return &["赤蜓同轨"];
            }
        } else if d["rides"][0]["id"] == "flight"
            && (names(
                d,
                &[
                    "reed", "bend", "spike", "pad", "lotus", "dragon", "wing_a", "wing_b", "eyes",
                ],
            ) || names(d, &["reed", "dragon", "wing_a", "wing_b"]))
        {
            return &["蜻蜓点水"];
        }
    }
    if is_ferry(d) {
        if can_join(d) {
            return &["合并航线"];
        }
        if d["rides"][0]["id"] == "flight" && d["emitters"][10]["schedule"]["start_tick"] == 162 {
            return &["触水随波"];
        }
    }
    &[]
}
pub(super) fn apply(step: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let tick = match step {
        "蜓戏立蒲" | "轻点立蒲" => {
            ensure!(names(d, &["empty_canvas"]), "请从空白画布开始");
            shore(d, step == "轻点立蒲");
            60
        }
        "同飞" | "振翅" | "触水" => {
            ensure!(
                names(d, &["practice"]) && d.get("rides").is_none(),
                "请从一笔起线开始"
            );
            lesson(step, d);
            if step == "触水" { 171 } else { 117 }
        }
        "池上浮萍" | "赤蜓同轨" | "蜻蜓点水" | "合并航线" | "触水随波" => {
            ensure!(offer(d).contains(&step), "请从对应的图层继续制作");
            let lite = d["emitters"].as_array().context("缺少图层")?.len() <= 4;
            match step {
                "池上浮萍" => {
                    pads(d);
                    82
                }
                "赤蜓同轨" => {
                    takeoff(d, lite);
                    93
                }
                "蜻蜓点水" => {
                    touch(d, lite);
                    183
                }
                "合并航线" => {
                    extract(d)?;
                    210
                }
                _ => {
                    let mut original = json!({"emitters":[]});
                    super::ferry::water(&mut original);
                    ensure!(
                        d["emitters"][10] == original["emitters"][0],
                        "水圈已修改，保留原稿。请在轨迹编辑器里给它添加触水响应。"
                    );
                    echo(d);
                    210
                }
            }
        }
        _ => return Ok(None),
    };
    Ok(Some((tick, 0)))
}

#[test]
fn skiff83_protects_an_edited_lane_and_water_layer() {
    let mut work: Value =
        serde_json::from_slice(include_bytes!("../../../../examples/ferry82.mcfx.json")).unwrap();
    assert_eq!(offer(&work), &["合并航线"]);
    work["emitters"][8]["transform"]["translation"]["keyframes"][0]["value"][0] = json!(-1.);
    assert!(offer(&work).is_empty());
    let mut work: Value =
        serde_json::from_slice(include_bytes!("../../../../examples/fly83_b.mcfx.json")).unwrap();
    work["emitters"][10]["output"]["config"]["scale"] = json!({"const":0.5});
    let before = work.clone();
    assert!(apply("触水随波", &mut work).is_err());
    assert_eq!(work, before);
}
