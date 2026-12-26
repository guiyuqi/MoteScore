//! A visible edge and its physical support share the same coordinates.
//! Recipes build editable shapes and animation keys from the active canvas.
use super::*;
use eaves::{AMBER, ICE, JADE, SLATE, drawing, panel, plane, surface_set};

fn tilt(keys: &[(u32, f64)]) -> Value {
    json!(
        keys.iter()
            .map(|(tick, angle)| json!({"tick":tick,"angle":angle}))
            .collect::<Vec<_>>()
    )
}

fn ice_edges() -> Value {
    json!({"source":"sill","mode":"rails","divisions":9,"interval":3,"size":0.52,
       "color":JADE,"back":SLATE,"accent":GOLD,"adaptive":false,"replace":true})
}

// Each exercise starts with a small, editable detail that remains independent
// of the generated edges. The physical emitter uses its layer as the source.
const CLOUD: V = [-2.46, 6.07, 0.];
const WALL: V = [1.72, 3.59, 0.];
const WATER: f64 = 0.93;
const REED: V = [0.35, 0.88, 0.49];
const DEEP: V = [0.09, 0.56, 0.47];

fn bead(id: &str, name: &str, center: V) -> Value {
    let [x, y, z] = center;
    drawing(
        id,
        name,
        184,
        3,
        &[
            ([x - 0.27, y + 0.1, z], SLATE, 0.35),
            (center, ICE, 0.55),
            ([x + 0.27, y + 0.1, z], SLATE, 0.35),
        ],
    )
}
fn lip() -> Value {
    let mut ice = panel("tile", [-0.5, 3.5, 0.], 2.65, 1.28, 0.47, "ice");
    ice["design"] = json!({"source":"mist","mode":"outline","divisions":6,"interval":4,
        "color":BLUE,"back":SLATE,"accent":GOLD,"size":0.54,"glow":52});
    let rain = json!({"kind":"rain","source":"mist","center":CLOUD,
    "half":[0.18,0.,0.65],"velocity":[0.,-0.04,0.],"start":0,"end":87,"interval":41,
    "life":88,"radius":0.08,"trail":2,"scale":0.96,"color":WHITE,"seed":17,"gravity":0.014,
    "overrides":[
        {"surface":"tile","action":"slide","friction":0.012,"style":"flash","count":3,"life":6,"color":JADE,"radius":0.2,"hold":5},
        {"surface":"water","action":"vanish","style":"ripple","count":9,"life":20,"radius":1.21,"color":BLUE}
    ]});
    surface_set(36, vec![ice, plane("water", WATER, "water")], vec![rain])
}

fn axle() -> Value {
    let [x, y, _] = WALL;
    drawing(
        "pivot",
        "盾心 · 铜轴",
        184,
        3,
        &[
            ([x, y, 1.12], GOLD, 0.92),
            ([x, y, -1.12], GOLD, 0.92),
            ([x, y, 1.43], AMBER, 0.42),
            ([x, y, -1.43], AMBER, 0.42),
            ([-2.84, 3.43, 0.], GOLD, 0.53),
            ([-3.11, 3.43, 0.], AMBER, 0.89),
        ],
    )
}
fn parry() -> Value {
    let plate = json!({"id":"mirror","shape":"panel","normal":[-1.,0.,0.],
        "center":WALL,"half":[1.89,1.,1.12],"material":"shield",
        "design":{"source":"pivot","mode":"outline","divisions":5,"interval":4,"size":0.6,
         "color":BLUE,"back":JADE,"accent":ICE,
         "keys":tilt(&[(0,-17.),(37,13.),(78,-8.),(118,21.),(153,-14.),(183,0.)])}});
    let sparks = json!({"kind":"spark","source":"pivot","center":[-2.84,3.43,0.],
    "start":0,"end":124,"interval":35,"count":3,"life":60,"seed":74,
    "half":[0.,0.2,0.16],"velocity":[0.245,0.057,0.],"spread":[0.015,0.019,0.024],
    "gravity":0.006,"drag":0.012,"radius":0.059,"trail":2,"color":AMBER,"scale":0.89,
    "overrides":[
      {"surface":"mirror","action":"bounce","style":"spark","restitution":0.72,"friction":0.08,
        "color":GOLD,"count":3,"radius":0.72,"life":7},
      {"surface":"base","action":"vanish","style":"flash","count":3,"radius":0.25,"life":5,"color":AMBER}
    ]});
    surface_set(39, vec![plate, plane("base", WATER, "stone")], vec![sparks])
}

fn channel(id: &str, source: &str, center: V, width: f64, slope: f64) -> Value {
    let mut ledge = panel(id, center, width, 0.53, slope, "stone");
    ledge["design"] = json!({"source":source,"mode":"rails","divisions":6,"interval":4,
        "color":REED,"back":DEEP,"accent":GOLD,"size":0.61});
    ledge
}
fn transfer() -> Value {
    let a = channel("high", "bridge", [-1.85, 4.61, 0.], 1.46, 0.38);
    let b = channel("low", "bridge", [1.24, 2.62, 0.], 1.94, 0.47);
    let drops = json!({"kind":"rain","source":"bridge","center":CLOUD,
    "half":[0.15,0.,0.34],"velocity":[0.005,-0.03,0.],"start":0,"end":70,
    "interval":31,"life":118,"radius":0.078,"trail":2,"scale":0.89,"seed":26,
    "color":ICE,"gravity":0.013,"drag":0.008,
    "overrides":[
        {"surface":"high","action":"slide","friction":0.009,"hold":2,"style":"none"},
        {"surface":"low","action":"slide","friction":0.01,"hold":4,"style":"flash","count":4,"life":5,"color":WHITE,"radius":0.2},
        {"surface":"water","action":"vanish","style":"ripple","count":9,"life":17,"radius":1.25,"color":GOLD}
    ]});
    surface_set(42, vec![a, b, plane("water", WATER, "water")], vec![drops])
}

const AXIS: V = [0., 2.92, 0.];

fn stand(sparse: bool) -> Value {
    let [x, y, _] = AXIS;
    let mut pins = vec![];
    for side in [-1., 1.] {
        pins.push(([x, y, 0.69 * side], GOLD, 1.01));
        pins.push(([x, y, 0.97 * side], AMBER, 0.56));
        if !sparse {
            for k in 1..=6 {
                pins.push((
                    [x, y - 0.35 * f64::from(k), 0.69 * side],
                    if k == 4 { REED } else { DEEP },
                    0.57,
                ));
            }
        }
    }
    let (id, label) = if sparse {
        ("stem", "铜钉 · 一轴")
    } else {
        ("stand", "竹架 · 铜钉")
    };
    let mut hinge = drawing(id, label, 240, if sparse { 4 } else { 5 }, &pins);
    hinge["schedule"]["start_tick"] = json!(1);
    hinge
}
fn grove() -> Value {
    // A broken line of nodes and tapering strokes on the far bank.
    let mut leaves = vec![];
    for i in 0..=12 {
        leaves.push((
            [
                -3.99 + 0.043 * f64::from(i),
                0.89 + 0.45 * f64::from(i),
                -0.64,
            ],
            if i % 4 == 0 { REED } else { DEEP },
            0.62,
        ));
    }
    for (k, x, y, z) in [
        (4, 1.42, 0.63, 0.74),
        (4, -0.83, -1.19, 0.42),
        (4, 1.1, -0.52, 0.64),
        (12, 1.33, 0.38, -0.65),
        (12, 1.67, -0.4, 0.61),
        (12, -0.84, -1.08, 0.35),
    ] {
        for i in 1usize..=4 {
            let t = i as f64 * 0.25;
            leaves.push((
                [
                    -3.99 + 0.043 * f64::from(k) + x * t,
                    0.89 + 0.45 * f64::from(k) + y * t + 0.71 * t * (1. - t),
                    -0.64 + z * t,
                ],
                if i == 4 { REED } else { DEEP },
                [0.44, 0.63, 0.47, 0.29][i - 1],
            ));
        }
    }
    let mut layer = drawing("grove", "远岸 · 竹影", 240, 5, &leaves);
    layer["schedule"]["start_tick"] = json!(2);
    layer
}

fn harvest_moon() -> Value {
    let mut moon = ring("moon", "月满 · 远山", 240, 8, 1.04, GOLD, 0.56);
    moon["transform"] = json!({"translation":keys(&[(0,[3.02,4.12,-1.52]),(239,[3.02,5.03,-1.52])]),
        "rotation_deg":{"keyframes":[{"tick":0,"value":[89.,-16.,0.]},{"tick":239,"value":[89.,-16.,1900.]}]}});
    moon["output"]["config"]["color"] = keys(&[(0, [1., 0.87, 0.59]), (107, GOLD), (229, ICE)]);
    moon
}

fn rain_spout(sparse: bool) -> Value {
    let source = if sparse { "stem" } else { "stand" };
    let mut spout = panel("spout", AXIS, 2.23, 0.52, 0.025, "stone");
    spout["design"] = json!({"source":source,"mode":"rails","divisions":if sparse{5}else{9},
      "interval":if sparse{4}else{3},"color":REED,"back":DEEP,"accent":GOLD,"size":0.69,
      "glow":64,"keys":tilt(&[(0,3.),(55,3.),(94,-25.),(112,-25.),(135,4.),(141,4.),(164,-25.),(191,-25.),(218,3.)])});
    let mut stream = json!({"kind":"rain","source":source,"center":[-2.8,6.47,0.],
    "half":[0.32,0.12,0.27],"start":0,"end":103,"interval":14,"life":166,"seed":23,
    "velocity":[0.,-0.03,0.],"gravity":0.013,"drag":0.009,
    "radius":0.076,"trail":2,"scale":0.93,"color":WHITE,
    "overrides":[
       {"surface":"spout","action":"slide","hold":3,"friction":0.014,"style":"none"},
       {"surface":"pond","action":"vanish","style":"ripple","count":9,"life":20,"color":GOLD,"radius":1.3}
    ]});
    if sparse {
        stream["center"] = json!([-0.77, 5.96, 0.]);
        stream["interval"] = json!(34);
        stream["end"] = json!(137);
        stream["scale"] = json!(1.19);
        return surface_set(25, vec![spout, plane("pond", WATER, "water")], vec![stream]);
    }
    let mut feed = channel("feed", source, [-2.18, 4.93, 0.], 1.68, 0.33);
    feed["design"]["divisions"] = json!(7);
    stream["overrides"].as_array_mut().unwrap().push(json!(
      {"surface":"feed","action":"slide","friction":0.012,"hold":2,"style":"flash","color":ICE,"count":3,"radius":0.21,"life":6}
    ));
    let mist = json!({"kind":"rain","source":"stand","center":[0.36,6.06,1.46],
       "half":[3.75,0.45,0.71],"start":12,"end":165,"interval":11,"life":70,"seed":23,
       "velocity":[0.007,-0.038,0.],"gravity":0.008,"trail":1,"scale":0.52,"color":BLUE,
       "overrides":[{"surface":"pond","action":"vanish","style":"ripple","count":6,"life":20,"color":BLUE,"radius":0.91}]});
    surface_set(
        90,
        vec![spout, feed, plane("pond", WATER, "water")],
        vec![stream, mist],
    )
}

fn do_step(doc: &mut Value, name: &str) -> u32 {
    let mut added: Vec<Value> = vec![];
    let tick = match name {
        "绑定冰轨" => {
            doc["contacts"]["surfaces"][0]["design"] = ice_edges();
            51
        }
        "冰面倾转" => {
            doc["contacts"]["surfaces"][0]["design"]["keys"] = tilt(&[
                (0, 0.),
                (20, 0.),
                (49, 12.),
                (88, -12.),
                (123, 5.),
                (160, 0.),
            ]);
            88
        }
        "设斜台" => {
            added.push(bead("mist", "檐头 · 悬珠", CLOUD));
            0
        }
        "描出四边" => {
            doc["contacts"] = lip();
            44
        }
        "画出盾轴" => {
            added.push(axle());
            0
        }
        "转盾反弹" => {
            doc["contacts"] = parry();
            56
        }
        "错开水渠" => {
            added.push(bead("bridge", "渠头 · 三星", CLOUD));
            0
        }
        "引水过桥" => {
            doc["contacts"] = transfer();
            83
        }
        "竹下支架" | "一节青竹" => {
            doc["timeline"]["duration_ticks"] = json!(240);
            added.push(stand(name == "一节青竹"));
            1
        }
        "疏竹映月" => {
            added.extend([grove(), harvest_moon()]);
            185
        }
        "承雨倾竹" | "竹端滴水" => {
            doc["contacts"] = rain_spout(name == "竹端滴水");
            95
        }
        "水过石阶" => {
            let mut bank = eaves::step_box("rock", [2.08, 1.11, 0.], [0.31, 0.19, 0.09]);
            bank["design"] = json!({"source":"stand","mode":"outline","divisions":1,
            "interval":4,"color":SLATE,"back":BLUE,"accent":ICE,"size":0.48});
            doc["contacts"]["surfaces"]
                .as_array_mut()
                .unwrap()
                .push(bank);
            doc["contacts"]["simulation"]["emitters"][0]["overrides"]
                .as_array_mut()
                .unwrap()
                .push(
                    json!({"surface":"rock","action":"vanish","style":"splash","children":1,
                 "count":4,"life":7,"radius":0.32,"color":ICE}),
                );
            110
        }
        _ => unreachable!(),
    };
    let layers = doc["emitters"].as_array_mut().unwrap();
    if layers.len() == 1 && layers[0]["id"] == "empty_canvas" {
        layers.clear();
    }
    layers.extend(added);
    tick
}
impl Studio {
    pub(super) fn bamboo_guide(&mut self, ui: &mut Ui) -> bool {
        let Some(layers) = self.doc["emitters"].as_array() else {
            return false;
        };
        let Some(first) = layers.first() else {
            return false;
        };
        let len = self.doc["timeline"]["duration_ticks"]
            .as_u64()
            .unwrap_or_default();
        let id = first["id"].as_str().unwrap_or("");
        let linked = self.doc.get("contacts").is_some();
        let mut next = None;
        if id == "empty_canvas"
            && len == 184
            && !linked
            && layers.len() == 1
            && first["density"]["const"] == 0.
        {
            ui.heading("交互面造型");
            ui.horizontal_wrapped(|ui| {
                for label in ["竹下支架", "一节青竹", "设斜台", "画出盾轴", "错开水渠"]
                {
                    if button(ui, label) {
                        next = Some(label)
                    }
                }
            });
            ui.separator();
        } else {
            let surfaces = self.doc["contacts"]["surfaces"].as_array();
            let edge = &self.doc["contacts"]["surfaces"][0];
            let (label, hint) = match (id, len, linked) {
                ("stand", 240, false) if layers.len() == 1 => {
                    ("疏竹映月", "在后岸勾两簇竹叶，留出右侧的月亮。")
                }
                ("stand", 240, false) if layers.iter().any(|e| e["id"] == "moon") => (
                    "承雨倾竹",
                    "上渠引水，竹筒绕铜钉倾转两次。在「交互造型 → 动画」调整角度。",
                ),
                ("stand", 240, true)
                    if surfaces
                        .is_some_and(|s| s.len() == 3 && s.iter().all(|v| v["id"] != "rock"))
                        && edge["id"] == "spout"
                        && self
                            .doc
                            .pointer("/contacts/simulation/emitters/0/overrides")
                            .is_some_and(Value::is_array) =>
                {
                    (
                        "水过石阶",
                        "在筒口下垫一块青石，观察水珠落在石面和水面的差别。",
                    )
                }
                ("stem", 240, false) => ("竹端滴水", "只留一节竹筒、五滴水和两次倾转。"),
                ("sill", 184, true) if edge["id"] == "ice" && edge.get("design").is_none() => (
                    "绑定冰轨",
                    "用冰面本身绘制双轨，保留原图层的发射和水珠轨迹。",
                ),
                ("sill", 184, true)
                    if edge["id"] == "ice"
                        && edge["design"]["source"] == "sill"
                        && edge["design"].get("keys").is_none() =>
                {
                    (
                        "冰面倾转",
                        "添加六个角度关键帧，观察水珠抵达边缘的时间变化。",
                    )
                }
                ("mist", 184, false) => ("描出四边", "用同一块斜面控制描边和滑动。"),
                ("pivot", 184, false) => ("转盾反弹", "让盾面绕铜轴旋转，对比四束火星的反射方向。"),
                ("bridge", 184, false) => ("引水过桥", "让三颗水珠从上渠落至下渠，再流入池塘。"),
                _ => return false,
            };
            ui.small(hint);
            if button(ui, label) {
                next = Some(label)
            }
        }
        let Some(name) = next else { return false };
        let tick = do_step(&mut self.doc, name);
        self.mirror_step(vec![], None, tick);
        if !self.message.starts_with("无法修改") {
            self.message = "视图 → 交互造型   ·   F6 看成品   ·   Ctrl+Z 撤销这一步".into();
        }
        true
    }
}
