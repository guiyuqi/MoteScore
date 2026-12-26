//! Construct the eaves lessons with editable layer geometry, surfaces and
//! emitters. Every step works from the live document, never a finished file.
use super::*;

pub(super) const SLATE: V = [0.25, 0.53, 0.76];
pub(super) const JADE: V = [0.28, 0.97, 0.85];
pub(super) const ICE: V = [0.73, 0.94, 1.];
pub(super) const AMBER: V = [1., 0.43, 0.12];

pub(super) fn drawing(
    id: &str,
    name: &str,
    duration: u32,
    interval: u32,
    points: &[(V, V, f64)],
) -> Value {
    let mut s = forms::empty();
    s.points.clear();
    for &(at, color, grain) in points {
        dot(&mut s, 0, at, color, grain);
    }
    let mut layer = rig(s, id, name, duration);
    layer["transform"]["translation"] = json!({"const":[0.,0.,0.]});
    layer["schedule"]["interval_ticks"] = json!(interval);
    layer
}
pub(super) fn plane(id: &str, y: f64, material: &str) -> Value {
    json!({"id":id,"material":material,"shape":"plane","center":[0.,y,0.]})
}
pub(super) fn step_box(id: &str, center: V, half: V) -> Value {
    json!({"id":id,"material":"stone","shape":"box","center":center,"half":half})
}
fn step_light(id: &str, name: &str, end: u32, stone: &Value) -> Value {
    let [x, y, z]: V = serde_json::from_value(stone["center"].clone()).unwrap();
    let [a, b, c]: V = serde_json::from_value(stone["half"].clone()).unwrap();
    let mut line = vec![];
    for i in [-1., 1.] {
        line.push(([x + i * a, y + b, z - c], SLATE, 0.38));
        line.push(([x + i * a, y + b, z], SLATE, 0.36));
        line.push(([x + i * a, y + b, z + c], GOLD, 0.38));
        line.push(([x + i * a, y - b, z + c], SLATE, 0.33));
    }
    line.push(([x, y + b, z + c], ICE, 0.33));
    drawing(id, name, end, 4, &line)
}
pub(super) fn surface_set(budget: usize, surfaces: Vec<Value>, emitters: Vec<Value>) -> Value {
    json!({"surfaces":surfaces,"budget":budget,"per_tick":12,"max_events":256,"merge":0.15,
      "simulation":{"emitters":emitters,"max_live":96,"max_depth":1,"max_impacts":6,"max_tests":80000}})
}
fn pond_rain() -> Value {
    json!({"kind":"rain","source":"cloud","origin":"layer","center":[0.,0.,0.],
    "half":[2.91,0.4,1.21],"start":0,"end":120,"interval":7,"count":1,"life":62,"seed":61,
    "velocity":[0.005,-0.07,0.],"spread":[0.002,0.008,0.001],"gravity":0.006,"drag":0.01,"radius":0.029,
    "trail":1,"scale":0.62,"color":ICE,"overrides":[
      {"surface":"pool","action":"vanish","style":"ripple","count":6,"life":25,"radius":0.89,"color":BLUE}
    ]})
}
fn cloud() -> Value {
    // A sparse, movable point in the sky anchors all births. Moving the
    // layer moves the rain front but does not drag drops already in flight.
    let mut layer = drawing(
        "cloud",
        "云隙 · 发射原点",
        184,
        4,
        &[([0., 0., 0.], GOLD, 0.23)],
    );
    layer["transform"]["translation"] = json!({"const":[0.,5.87,0.]});
    layer
}

const SPARK_ORIGIN: [f64; 3] = [-2.8, 314. / 100., 0.];
fn wall() -> Value {
    let mut lines = vec![];
    for sign in [-1., 1.] {
        for i in 0..=6 {
            lines.push((
                [2., 1.22 + 0.72 * f64::from(i), sign * 1.24],
                if i == 0 || i == 6 { ICE } else { SLATE },
                0.56,
            ));
        }
        lines.push(([2., 3.38, sign * 0.34], JADE, 0.4));
    }
    lines.push((SPARK_ORIGIN, AMBER, 0.84));
    lines.push(([-2.56, 3.17, 0.], GOLD, 0.4));
    drawing("wall", "金属壁 · 边角", 184, 3, &lines)
}
fn rebound() -> Value {
    let mut metal = step_box("metal", [2.19, 3.38, 0.], [0.19, 2.16, 1.24]);
    metal["material"] = json!("metal");
    let sparks = json!({"kind":"spark","source":"wall","center":SPARK_ORIGIN,
    "start":0,"end":128,"interval":40,"count":3,"life":56,"seed":27,
    "velocity":[0.249,0.074,0.],"spread":[0.029,0.082,0.049],"gravity":0.006,"drag":0.008,"radius":0.047,
    "trail":2,"color":GOLD,"scale":0.76,"overrides":[
      {"surface":"metal","action":"bounce","style":"spark","restitution":0.72,"friction":0.08,
        "color":AMBER,"count":4,"radius":0.65,"life":7},
      {"surface":"base","action":"vanish","style":"flash","count":3,"radius":0.2,"life":5,"color":AMBER}
    ]});
    surface_set(40, vec![metal, plane("base", 1.22, "stone")], vec![sparks])
}

// The tangent of the panel in the x-y plane is (1, -slope). A common
// construction keeps the geometry and collider coincident at all angles.
pub(super) fn panel(
    id: &str,
    center: V,
    width: f64,
    depth: f64,
    slope: f64,
    material: &str,
) -> Value {
    json!({"id":id,"shape":"panel","material":material,"center":center,
       "normal":[slope,1.,0.],"half":[width*(1.+slope*slope).sqrt(),1.,depth]})
}
fn sill() -> Value {
    panel("ice", [-0.92, 3.61, 0.], 1.97, 0.87, 0.58, "ice")
}
fn rails(id: &str, name: &str, end: u32, plane: &Value, divisions: u32, interval: u32) -> Value {
    let [x, y, z]: V = serde_json::from_value(plane["center"].clone()).unwrap();
    let slope = plane["normal"][0].as_f64().unwrap();
    let [a, _, c]: V = serde_json::from_value(plane["half"].clone()).unwrap();
    let width = a / (1. + slope * slope).sqrt();
    let mut dots = vec![];
    for sign in [-1., 1.] {
        for i in 0..=divisions {
            let d = width * (2. * f64::from(i) / f64::from(divisions) - 1.);
            let (color, size) = if i == divisions {
                (GOLD, 0.71)
            } else if sign > 0. {
                (JADE, 0.52)
            } else {
                (SLATE, 0.46)
            };
            dots.push(([x + d, y - d * slope, z + sign * c], color, size));
        }
    }
    drawing(id, name, end, interval, &dots)
}
fn slip() -> Value {
    let water = json!({"kind":"rain","source":"sill","center":[-2.55,6.16,0.],
    "half":[0.14,0.,0.4],"start":0,"end":98,"interval":33,"count":1,"life":94,"seed":21,
    "velocity":[0.001,-0.02,0.],"gravity":0.01,"drag":0.009,"radius":0.095,
    "trail":3,"color":WHITE,"scale":1.03,"overrides":[
      {"surface":"ice","action":"slide","hold":6,"friction":0.017,"style":"flash","count":3,"life":6,"color":JADE,"radius":0.19},
      {"surface":"pool","action":"vanish","style":"ripple","count":11,"life":24,"color":BLUE,"radius":1.32}
    ]});
    surface_set(36, vec![sill(), plane("pool", 1.04, "water")], vec![water])
}
fn autumn() -> Value {
    let mut branch = vec![
        ([0.9, 5.2, 0.], GOLD, 0.87),
        ([0.58, 5.05, 0.], AMBER, 0.52),
        ([0.12, 4.95, 0.], GOLD, 0.43),
        ([-0.4, 4.89, 0.], AMBER, 0.49),
        ([-1.03, 4.62, 0.], AMBER, 0.59),
        ([-1.49, 4.25, 0.], GOLD, 0.5),
        ([-1.87, 3.74, 0.], AMBER, 0.58),
        ([-2.03, 3.17, 0.], AMBER, 0.65),
        ([-2.02, 2.48, 0.], AMBER, 0.73),
        ([-1.8, 1.86, 0.], AMBER, 0.81),
        ([-1.88, 1.17, 0.], GOLD, 0.94),
        ([-2.46, 1.17, -0.17], AMBER, 0.5),
        ([-1.22, 1.17, 0.34], AMBER, 0.55),
        ([-1.6, 4.75, -0.26], AMBER, 0.47),
        ([-1.8, 5.23, -0.44], GOLD, 0.76),
    ];
    for (x, z) in [(-1.91, -0.4), (-0.42, 0.26), (0.62, -0.06), (1.34, 0.39)] {
        branch.push(([x, 5.56, z], AMBER, 0.68));
        branch.push(([x + 0.26, 5.71, z - 0.06], GOLD, 0.48));
    }
    drawing("twig", "秋枝 · 叶柄", 184, 4, &branch)
}
fn root() -> Value {
    let leaves = json!({"kind":"feather","source":"twig","origin":"point","point":0,"center":[0.,0.,0.],
    "half":[0.36,0.15,0.21],"start":0,"end":115,"interval":14,"life":87,"seed":82,
    "velocity":[0.027,0.011,0.002],"spread":[0.036,0.013,0.026],"gravity":0.0046,"drag":0.047,"radius":0.06,
    "wind":[0.00086,0.,0.00041],"wind_end":[-0.0033,0.,-0.00032],
    "trail":2,"color":GOLD,"scale":1.02,"overrides":[
      {"surface":"soil","action":"stick","style":"spark","color":AMBER,"count":2,"radius":0.34,"life":8}
    ]});
    surface_set(42, vec![plane("soil", 1.17, "mud")], vec![leaves])
}

fn eave() -> Value {
    panel("roof", [-1.92, 4.73, 0.], 2.18, 1.16, 0.33, "stone")
}
fn lamp() -> Value {
    // A little vermilion lantern on the far rail. Its tassel catches the wind.
    let red = [1., 0.17, 0.086];
    let mut layer = drawing(
        "lamp",
        "灯暖 · 朱灯",
        240,
        2,
        &[
            ([0., 0.39, 0.], GOLD, 0.48),
            ([0., 0.13, 0.], AMBER, 0.55),
            ([0., 0., 0.], GOLD, 0.68),
            ([0., -0.31, 0.], GOLD, 1.17),
            ([0., -0.62, 0.], GOLD, 0.71),
            ([0., -0.86, 0.], AMBER, 0.56),
            ([0.065, -1.07, 0.], red, 0.4),
            ([0.2, -0.17, 0.], red, 0.89),
            ([0.23, -0.35, 0.], red, 0.94),
            ([0.16, -0.51, 0.], red, 0.82),
            ([-0.2, -0.17, 0.], red, 0.89),
            ([-0.23, -0.35, 0.], red, 0.94),
            ([-0.16, -0.51, 0.], red, 0.82),
        ],
    );
    layer["transform"]["translation"] = json!({"const":[-2.94,4.68,-1.16]});
    layer["transform"]["rotation_deg"] = keys(&[
        (0, [0.; 3]),
        (42, [0., 10., 12.]),
        (76, [0., -15., -6.]),
        (102, [0., -5., 8.]),
        (135, [0., -17., -13.]),
        (171, [0., 7., 3.]),
        (202, [0., 2., -5.]),
        (239, [0.; 3]),
    ]);
    layer["output"]["config"]["scale"] =
        keys(&[(0, 0.77), (78, 1.1), (92, 0.82), (144, 1.06), (239, 0.97)]);
    layer["schedule"]["start_tick"] = json!(1);
    layer
}
fn moonrise() -> Value {
    // Spin the samples along the same arc instead of increasing point count.
    let mut lunar = ring("luna", "月出 · 云隙", 240, 9, 1.07, GOLD, 0.66);
    lunar["transform"] = json!({"translation":keys(&[(0,[2.66,3.61,-1.88]),(214,[2.66,4.69,-1.88])]),
       "rotation_deg":{"keyframes":[{"tick":0,"value":[84.,-12.,136.]},{"tick":239,"value":[84.,-12.,2066.]}]}});
    lunar["output"]["config"]["scale"] =
        keys(&[(0, 0.24), (49, 0.58), (104, 0.36), (158, 0.64), (231, 0.79)]);
    lunar["output"]["config"]["color"] =
        keys(&[(0, ICE), (114, [1., 0.67, 0.28]), (239, [1., 0.93, 0.61])]);
    lunar
}
fn bank(index: usize) -> Value {
    if index == 0 {
        step_box("upper", [-2.21, 1.4, 0.05], [1.75, 0.42, 1.14])
    } else {
        step_box("lower", [-0.04, 1.16, 0.74], [0.42, 0.21, 0.58])
    }
}
fn stairs() -> Vec<Value> {
    let mut upper = step_light("steps", "石阶 · 上", 240, &bank(0));
    let mut lower = step_light("landing", "石阶 · 下", 240, &bank(1));
    upper["schedule"]["start_tick"] = json!(1);
    lower["schedule"]["start_tick"] = json!(3);
    vec![upper, lower]
}
fn runoff(sparse: bool) -> Value {
    // A first stream falls on the roof. Drops that clear the lower step
    // become the main ripples. Two shorter showers thicken the middle.
    let mut rain = json!({"kind":"rain","source":if sparse{"corner"}else{"beams"},
      "center":[-1.65,6.15,0.],"half":[1.59,0.23,0.91],"velocity":[0.009,-0.057,0.],
      "spread":[0.007,0.012,0.002],"wind":[0.00086,0.,0.00019],"wind_end":[-0.00043,0.,-0.0002],
      "start":0,"end":if sparse{159}else{136},"interval":14,"count":1,"life":108,"seed":124,"gravity":0.011,
      "drag":0.013,"radius":0.062,"color":ICE,"trail":1,"scale":0.81,
      "overrides":[{"surface":"roof","action":"slide","friction":0.022,"hold":5},
       {"surface":"pool","action":"vanish","style":"ripple","color":BLUE,"count":8,"life":23,"radius":1.27}]});
    let mut planes = vec![eave(), plane("pool", 0.94, "water")];
    if sparse {
        rain["center"] = json!([-1.68, 6.18, 0.]);
        rain["half"] = json!([0.81, 0.03, 0.5]);
        rain["interval"] = json!(37);
        rain["trail"] = json!(3);
        rain["scale"] = json!(1.21);
        rain["radius"] = json!(0.1);
        rain["overrides"][0]["hold"] = json!(10);
        rain["overrides"][1]["life"] = json!(20);
        rain["overrides"][1]["count"] = json!(11);
        rain["overrides"][1]["radius"] = json!(1.56);
        rain["overrides"][1]["color"] = json!(GOLD);
        return surface_set(25, planes, vec![rain]);
    }
    for (i, id) in ["upper", "lower"].iter().enumerate() {
        planes.push(bank(i));
        rain["overrides"]
            .as_array_mut()
            .unwrap()
            .push(json!({"surface":id,"action":"vanish",
          "style":"splash","children":1,"color":WHITE,"count":3,"life":7,"radius":0.27}));
    }
    let mut mist = rain.clone();
    mist["seed"] = json!(13);
    mist["start"] = json!(29);
    mist["end"] = json!(135);
    mist["interval"] = json!(11);
    mist["color"] = json!(BLUE);
    mist["center"] = json!([0.4, 6.25, 0.]);
    mist["half"] = json!([3.93, 0.36, 1.96]);
    mist["scale"] = json!(0.52);
    mist["overrides"][1]["color"] = json!(JADE);
    mist["overrides"][1]["count"] = json!(6);
    mist["overrides"][1]["radius"] = json!(0.88);
    let mut streak = mist.clone();
    streak["seed"] = json!(33);
    streak["start"] = json!(54);
    streak["end"] = json!(106);
    streak["interval"] = json!(9);
    streak["center"] = json!([1.7, 6.41, 0.12]);
    streak["half"] = json!([2.64, 0.31, 1.83]);
    streak["scale"] = json!(0.66);
    streak["color"] = json!(WHITE);
    streak["overrides"][1]["color"] = json!(GOLD);
    surface_set(90, planes, vec![rain, mist, streak])
}

fn do_step(doc: &mut Value, name: &str) -> u32 {
    let mut added = vec![];
    let tick = match name {
        "新雨带" => {
            added.push(cloud());
            0
        }
        "遇水消散" => {
            doc["contacts"] =
                surface_set(37, vec![plane("pool", 1.32, "water")], vec![pond_rain()]);
            58
        }
        "迎风架石" => {
            let rock = step_box("bank", [1.05, 1.57, -0.42], [1.18, 0.25, 1.02]);
            let mut ledge = step_light("ledge", "池畔 · 青石", 184, &rock);
            ledge["schedule"]["interval_ticks"] = json!(5);
            added.push(ledge);
            doc["contacts"]["surfaces"]
                .as_array_mut()
                .unwrap()
                .push(rock);
            let rain = &mut doc["contacts"]["simulation"]["emitters"][0];
            rain["wind"] = json!([0.0016, 0., 0.00015]);
            rain["wind_end"] = json!([-0.0021, 0., 0.0003]);
            rain["overrides"].as_array_mut().unwrap().push(json!({
                "surface":"bank","action":"vanish","style":"splash","count":3,"life":7,
                "radius":0.39,"color":WHITE,"children":1
            }));
            85
        }
        "火星撞墙" => {
            added.push(wall());
            0
        }
        "金属反弹" => {
            doc["contacts"] = rebound();
            24
        }
        "水珠滑落" => {
            added.push(rails("sill", "斜冰 · 双轨", 184, &sill(), 9, 3));
            0
        }
        "滑至边缘" => {
            doc["contacts"] = slip();
            51
        }
        "落叶归根" => {
            added.push(autumn());
            0
        }
        "随风入土" => {
            doc["contacts"] = root();
            92
        }
        "画出屋檐" => {
            doc["timeline"]["duration_ticks"] = json!(240);
            added.push(rails("beams", "青檐 · 双脊", 240, &eave(), 11, 2));
            8
        }
        "描灯升月" => {
            added.extend([lamp(), moonrise()]);
            190
        }
        "砌两级石阶" => {
            added.extend(stairs());
            181
        }
        "三阵檐雨" => {
            doc["contacts"] = runoff(false);
            102
        }
        "一角残檐" => {
            doc["timeline"]["duration_ticks"] = json!(240);
            added.push(rails("corner", "檐角 · 浅描", 240, &eave(), 5, 3));
            6
        }
        "余滴入水" => {
            doc["contacts"] = runoff(true);
            81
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
    pub(super) fn eaves_guide(&mut self, ui: &mut Ui) -> bool {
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
        let has = |id: &str| layers.iter().any(|layer| layer["id"] == id);
        let mut next = None;
        if id == "empty_canvas"
            && len == 184
            && !linked
            && layers.len() == 1
            && first["density"]["const"] == 0.
        {
            ui.heading("独立粒子");
            ui.horizontal_wrapped(|ui| {
                for label in [
                    "画出屋檐",
                    "一角残檐",
                    "新雨带",
                    "火星撞墙",
                    "水珠滑落",
                    "落叶归根",
                ] {
                    if button(ui, label) {
                        next = Some(label)
                    }
                }
            });
            ui.separator();
        } else {
            let (label, hint) = match (id, len, linked) {
                ("cloud", 184, false) => {
                    ("遇水消散", "连续发射 18 滴雨，让每滴雨在自己的落点起环。")
                }
                ("cloud", 184, true)
                    if !has("ledge")
                        && self.doc["contacts"]["surfaces"]
                            .as_array()
                            .is_some_and(|s| s.len() == 1 && s[0]["id"] == "pool")
                        && self
                            .doc
                            .pointer("/contacts/simulation/emitters/0/overrides")
                            .is_some_and(Value::is_array) =>
                {
                    (
                        "迎风架石",
                        "保留雨带和随机种子，加入风与石岸。击石溅起的水珠会再落入池塘。",
                    )
                }
                ("wall", 184, false) => ("金属反弹", "从左边发射四束火星。观察每一颗的反弹路径。"),
                ("sill", 184, false) => ("滑至边缘", "让水珠沿冰面滑行，在边缘停留 6 刻再落水。"),
                ("twig", 184, false) => ("随风入土", "从枝头发射，风向渐变，遇泥土停留。"),
                ("beams", 240, false) if !has("lamp") && !has("luna") => {
                    ("描灯升月", "檐下挂一盏暖灯，远处月亮从雨中升起。")
                }
                ("beams", 240, false) if !has("steps") && !has("landing") => {
                    ("砌两级石阶", "在檐下画出承接溅水的两级青石台阶。")
                }
                ("beams", 240, false) if has("steps") && has("landing") => (
                    "三阵檐雨",
                    "风雨渐密又收住。沿檐的雨撞上石阶，池中泛起水纹。",
                ),
                ("corner", 240, false) => {
                    ("余滴入水", "每隔 37 刻发一滴水，檐边停留 10 刻后入水。")
                }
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
            self.message = "视图 → 粒子物理   ·   F6 看成品   ·   Ctrl+Z 撤销这一步".into();
        }
        true
    }
}
