//! A small insect flies from a branch to the lantern and down to the water.
//! Reuse one phase of the lantern's three-tick rhythm for all moving sources.
use super::{V, Value, autumn, json, lamp};
use anyhow::{Context, Result, ensure};
const TWIGS: &[&str] = &["wood", "high", "north", "north_mid", "east", "east_mid"];
const GREEN: V = [0.67, 1., 0.36];
const GOLD: V = [1., 0.68, 0.11];
const CYAN: V = [0.12, 0.66, 0.93];

fn key(t: u32, center: V, radius: f64, amount: f64) -> Value {
    json!({"tick":t,"smooth":true,"pose":{"center":center,"radius":radius,"feather":0.83,"amount":amount}})
}
fn path(keys: &[(u32, V)]) -> Value {
    json!({"keyframes":keys.iter().map(|(tick,value)|json!({"tick":tick,"value":value,"easing":"smooth"})).collect::<Vec<_>>()})
}
fn size(keys: &[(u32, f64)]) -> Value {
    json!({"keyframes":keys.iter().map(|(tick,value)|json!({"tick":tick,"value":value,"easing":"smooth"})).collect::<Vec<_>>()})
}
fn moving(
    id: &str,
    label: &str,
    start: u32,
    end: u32,
    points: &[V],
    curve: &Value,
    scale: f64,
) -> Value {
    json!({"id":id,"label":label,"source":{"type":"points","points":points.iter().map(|p|json!({"position":p})).collect::<Vec<_>>()},
       "schedule":{"type":"repeating","start_tick":start,"end_tick":end,"interval_ticks":3},
       "transform":{"translation":curve},
       "output":{"particle":"minecraft:dust","config":{"color":{"const":GREEN},"scale":{"const":scale}}}})
}
fn lamp_start(d: &mut Value, lite: bool) -> Result<()> {
    // Build with the original brushes. Reclaim the two right-hand layers,
    // or just the hanging tassel on the low-density version, before editing.
    for step in [
        if lite { "初红起枝" } else { "染秋起枝" },
        "勾勒枫叶",
        "循枝染秋",
    ] {
        autumn::apply(step, d)?.context("缺少枝叶")?;
    }
    lamp::apply(if lite { "一盏垂灯" } else { "悬灯结穗" }, d)?.context("缺少灯衣")?;
    let keep = if lite { 3 } else { 7 };
    d["emitters"]
        .as_array_mut()
        .context("需要枫灯图层")?
        .truncate(keep);
    d["groups"][0]["label"] = json!("溪上灯");
    Ok(())
}
fn takeoff(d: &mut Value, lite: bool) {
    let route = path(&[
        (30, [-3.12, 1.32, 0.22]),
        (57, [-2.33, 2.33, 0.52]),
        (78, [-2.05, 3.24, 0.13]),
        (95, [-1.22, 2.65, 0.91]),
        (111, [-0.83, 2.03, 0.72]),
        (126, [0.34, 2.33, 1.04]),
        (141, [1.31, 2.59, 0.28]),
        (156, [1.75, 3.52, -0.05]),
        (165, [2.43, 3.71, 0.17]),
        (177, [3.16, 2.99, 0.66]),
        (192, [2.83, 1.98, 0.86]),
        (207, [2.12, 0.87, 0.56]),
        (219, [1.54, 1.26, 0.08]),
        (237, [2.53, 1.93, -0.18]),
        (258, [3.57, 1.59, -0.62]),
        (276, [4.41, 2.84, -1.21]),
        (297, [4.73, 3.58, -1.75]),
    ]);
    let start = if lite { 39 } else { 42 };
    let end = if lite { 298 } else { 271 };
    let mut body = moving(
        "fly",
        "流萤 · 灯腹",
        start,
        end,
        &[[-0.05, 0.036, 0.04], [0., 0., 0.], [0.047, -0.047, -0.029]],
        &route,
        0.64,
    );
    let ink = &mut body["output"]["config"];
    ink["color"] = path(&[
        (42, CYAN),
        (89, GREEN),
        (126, [1., 0.98, 0.54]),
        (168, GOLD),
        (207, [1., 0.99, 0.78]),
        (250, GREEN),
        (288, CYAN),
    ]);
    ink["scale"] = size(&[
        (39, 0.26),
        (76, 0.61),
        (96, 0.49),
        (126, 0.72),
        (166, 0.59),
        (183, 0.47),
        (207, 0.83),
        (237, 0.56),
        (end - 1, 0.17),
    ]);
    let layers = d["emitters"].as_array_mut().unwrap();
    layers.push(body);
    if lite {
        return;
    }
    for (id, label, s) in [
        ("wing_a", "左羽 · 青霭", -1.),
        ("wing_b", "右羽 · 薄荷", 1.),
    ] {
        let mut wing = moving(
            id,
            label,
            start,
            end,
            &[
                [s * 0.08, 0.07, -0.035],
                [s * 0.26, 0.19, -0.13],
                [s * 0.29, 0.11, -0.04],
                [s * 0.17, 0.07, 0.01],
            ],
            &route,
            0.36,
        );
        wing["output"]["config"]["color"] = path(&[
            (42, CYAN),
            (84, [0.42, 0.91, 0.79]),
            (147, [0.94, 0.81, 0.34]),
            (207, CYAN),
            (244, GREEN),
        ]);
        let wingbeats: Vec<_> = (0..=38)
            .map(|k| {
                let pitch = if k % 2 == 0 { 23. } else { -47. };
                (start + 6 * k, [8., s * 17., s * pitch])
            })
            .collect();
        wing["transform"]["rotation_deg"] = path(&wingbeats);
        wing["transform"]["scale"] = path(&[
            (42, [0.21; 3]),
            (73, [1.; 3]),
            (192, [0.91; 3]),
            (207, [0.35; 3]),
            (222, [1.; 3]),
            (270, [0.08; 3]),
        ]);
        layers.push(wing);
    }
}
pub(super) fn water(d: &mut Value) {
    // A narrow ellipse under the lantern opens when the abdomen grazes it.
    let wave = json!({"id":"water","label":"波心 · 环纹",
        "source":{"type":"generator","kind":"ring","settings":{"count":{"const":14},
           "radius":size(&[(162,0.41),(190,0.57),(204,0.22),(211,0.54),(237,1.42),(264,1.98),(309,2.53)])}},
        "schedule":{"type":"repeating","start_tick":162,"end_tick":310,"interval_ticks":3},
        "transform":{"translation":{"const":[2.12,0.71,0.56]},"rotation_deg":path(&[(162,[15.,0.,-4.]),(309,[13.,110.,-1.])]),
           "scale":{"const":[1.,1.,0.74]}},
        "output":{"particle":"minecraft:dust","config":{"color":path(&[(162,[0.06,0.21,0.45]),(198,CYAN),(237,[0.16,0.9,0.91]),(285,CYAN),(309,[0.08,0.17,0.33])]),
           "scale":size(&[(162,0.12),(192,0.37),(207,0.43),(223,0.58),(253,0.43),(309,0.08)])}}});
    d["emitters"].as_array_mut().unwrap().push(wave);
}

fn join(d: &mut Value, lite: bool) {
    let lamp = if lite {
        vec!["dawn", "dusk"]
    } else {
        vec!["low", "south", "south_mid"]
    };
    let receiver = if lite {
        vec!["spray", "dawn", "dusk"]
    } else {
        vec!["wood", "high", "north", "north_mid", "south", "low"]
    };
    let swarm = if lite {
        vec!["fly"]
    } else {
        vec!["fly", "wing_a", "wing_b"]
    };
    let mut lights = vec![
        json!({"id":"relay","label":"借灯 · 杏黄","layers":swarm,
           "link":{"source":if lite{"dawn"}else{"south_mid"},"delay":1,"tail":8,"mix":0.65},
           "pose":{"center":[0.,0.22,0.16],"radius":1.65},"grade":{"tone":{"lightness":0.14,"warmth":0.42}}}),
        json!({"id":"passing","label":"萤过 · 枝间返照","layers":receiver,
           "link":{"source":"fly","delay":2,"tail":12,"mix":0.57},
           "pose":{"center":[0.,0.,0.],"radius":1.7,"feather":0.88},
           "grade":{"tone":{"lightness":0.13,"saturation":1.18}}}),
    ];
    if !lite {
        lights.push(json!({"id":"ripples","label":"点水 · 余金","layers":["water"],
            "link":{"source":"fly","delay":3,"tail":15,"mix":0.87},
            "pose":{"center":[0.,0.,0.],"amount":0.},
            "keys":[key(186,[0.;3],0.5,0.),key(210,[0.;3],1.29,1.),key(231,[0.;3],1.98,0.87),key(260,[0.;3],1.16,0.)],
            "grade":{"tone":{"lightness":0.11,"warmth":0.27}}}));
    }
    d["color_score"]["lighting"] = json!({"unified":true,"layers":lights,
        "attention":{"enabled":true,"subject":{"lightness":0.044,"warmth":0.16},
        "background":{"lightness":-0.055,"warmth":-0.24,"saturation":0.71},
        "keys":[{"tick":0,"subjects":lamp,"amount":0.},{"tick":89,"subjects":lamp,"amount":0.75,"smooth":true},
            {"tick":126,"subjects":swarm,"amount":0.84,"smooth":true},{"tick":173,"subjects":swarm,"amount":1.,"smooth":true},
            {"tick":211,"subjects":if lite{vec!["fly"]}else{vec!["water"]},"amount":0.92,"smooth":true},
            {"tick":258,"subjects":swarm,"amount":0.58,"smooth":true},{"tick":297,"subjects":swarm,"amount":0.}]}});
}

fn practice(d: &mut Value, step: &str) {
    autumn::lesson(d, "一色多笔");
    let first = &mut d["emitters"][0];
    let water = step == "点水";
    first["label"] = json!(if water { "水线" } else { "岸草" });
    first["source"]["settings"]["points"] = if water {
        json!([
            [-2.5, 2.51, -0.38],
            [-1.17, 2.36, 0.22],
            [0., 2.48, 0.32],
            [1.3, 2.62, 0.08],
            [2.49, 2.42, -0.28]
        ])
    } else {
        json!([
            [-2.25, 2.35, -0.35],
            [-1., 3.17, 0.],
            [0., 3.45, 0.31],
            [1.07, 3.41, 0.13],
            [2.35, 2.85, -0.22]
        ])
    };
    let route = if water {
        path(&[
            (3, [-1.11, 4.51, 0.33]),
            (78, [0.21, 4.38, -0.39]),
            (114, [-0.29, 3.35, 0.]),
            (135, [0., 2.50, 0.42]),
            (158, [0.84, 3.26, 0.33]),
            (237, [1.67, 4.25, -0.15]),
        ])
    } else {
        path(&[
            (3, [-2.46, 2.82, -0.27]),
            (60, [-1.41, 3.61, -0.04]),
            (111, [0.21, 3.77, 0.45]),
            (150, [1.31, 3.81, 0.35]),
            (195, [2.32, 3.06, 0.22]),
            (237, [2.87, 2.68, -0.16]),
        ])
    };
    d["color_score"]["assets"][0]["grade"]["stops"] = json!([{"at":0.,"color":[0.07,0.29,0.55]},{"at":0.56,"color":[0.11,0.59,0.84]},{"at":1.,"color":[0.07,0.42,0.61]}]);
    let mut fly = moving(
        "fly",
        "萤 · 六点",
        3,
        240,
        &[
            [-0.21, 0.09, 0.02],
            [-0.09, 0.10, 0.01],
            [-0.03, 0., 0.05],
            [0.03, -0.09, -0.03],
            [0.10, 0.12, -0.06],
            [0.21, 0.09, -0.12],
        ],
        &route,
        0.38,
    );
    fly["output"]["config"]["color"] = path(&[
        (3, GREEN),
        (94, GOLD),
        (159, [1., 0.46, 0.21]),
        (225, GREEN),
    ]);
    d["emitters"][1] = fly;
    let delay = match step {
        "余温" => 18,
        "点水" => 3,
        _ => 0,
    };
    d["color_score"]["lighting"] = json!({"unified":true,"layers":[{
        "id":"echo","label":step,"layers":["start"],"link":{"source":"fly","delay":delay,"tail":8,"mix":0.89},
        "pose":{"center":[0.,0.,0.],"radius":if water{1.31}else{1.19},"feather":0.58},
        "grade":{"tone":{"lightness":0.14,"warmth":0.18}}}]});
}

fn compare(d: &mut Value, local: bool) {
    let mut layer = json!({"id":"reflection","label":"同染 · 满树金","layers":TWIGS,
        "shape":"all","pose":{"center":[0.,0.,0.],"amount":0.},
        "grade":{"tone":{"lightness":0.102,"warmth":0.53,"saturation":1.09}},
        "keys":[key(70,[0.,0.72,0.],2.91,0.),key(95,[0.,0.65,0.],3.66,0.67),key(135,[0.,0.68,0.],3.96,0.94),
            key(167,[0.,0.78,0.],4.88,1.),key(210,[0.,0.56,0.],3.62,0.72),key(261,[0.,0.43,0.],2.59,0.)]});
    if local {
        layer["label"] = json!("映夜 · 借灯芯色");
        layer["shape"] = json!("sphere");
        layer["link"] = json!({"source":"south_mid","delay":1,"tail":12,"mix":0.56});
    }
    let stack = &mut d["color_score"]["lighting"];
    stack["unified"] = json!(true);
    stack["layers"].as_array_mut().unwrap().push(layer);
}

pub(super) fn offer(d: &Value) -> &'static [&'static str] {
    let Some(rows) = d["emitters"].as_array() else {
        return &[];
    };
    let ids = |expected: &[&str]| {
        rows.iter()
            .filter_map(|l| l["id"].as_str())
            .eq(expected.iter().copied())
    };
    let stack = &d["color_score"]["lighting"];
    if d["groups"][0]["id"] == "maples"
        && stack["unified"] != true
        && ids(&[
            "wood",
            "high",
            "low",
            "north",
            "north_mid",
            "south",
            "south_mid",
            "east",
            "east_mid",
        ])
        && stack["layers"].as_array().is_some_and(|a| {
            a.iter()
                .filter_map(|l| l["id"].as_str())
                .eq(["twilight", "wick", "passing", "ember"])
        })
    {
        return &["满树同染", "灯芯映夜"];
    }
    if d["groups"][0]["label"] != "溪上灯" || stack.is_object() {
        return &[];
    }
    let mut stem = vec![
        "wood",
        "high",
        "low",
        "north",
        "north_mid",
        "south",
        "south_mid",
    ];
    if ids(&stem) {
        return &["绕灯振翅"];
    }
    if ids(&["spray", "dawn", "dusk"]) {
        return &["引一萤"];
    }
    stem.extend(["fly", "wing_a", "wing_b"]);
    if ids(&stem) {
        return &["落水成环"];
    }
    stem.push("water");
    if ids(&stem) || ids(&["spray", "dawn", "dusk", "fly"]) {
        return &["灯萤相映"];
    }
    &[]
}

pub(super) fn apply(step: &str, d: &mut Value) -> Result<Option<(u32, usize)>> {
    let lite = d["emitters"][0]["id"] == "spray";
    let at = match step {
        "渡萤起枝" | "一萤起枝" => {
            ensure!(d["emitters"][0]["id"] == "empty_canvas", "需要空白画布");
            lamp_start(d, step == "一萤起枝")?;
            (105, 0)
        }
        "借光" | "余温" | "点水" => {
            practice(d, step);
            (if step == "点水" { 135 } else { 102 }, 0)
        }
        "满树同染" | "灯芯映夜" | "绕灯振翅" | "引一萤" | "落水成环" | "灯萤相映" =>
        {
            ensure!(offer(d).contains(&step), "请从匹配的灯架继续");
            match step {
                "满树同染" | "灯芯映夜" => {
                    compare(d, step == "灯芯映夜");
                    (167, 0)
                }
                "落水成环" => {
                    water(d);
                    (237, 0)
                }
                "灯萤相映" => {
                    join(d, lite);
                    (if lite { 126 } else { 210 }, 0)
                }
                _ => {
                    takeoff(d, lite);
                    (126, 0)
                }
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(at))
}
