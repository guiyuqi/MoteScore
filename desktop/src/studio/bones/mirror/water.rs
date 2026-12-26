//! Workshop for the contact study. Each step creates editable source layers
//! or connects them to a surface. Nothing reads a completed example.
use super::*;

const LAKE: f64 = 0.775;

fn surface(id: &str, y: f64) -> Value {
    json!({"id":id,"shape":"plane","center":[0.,y,0.],"normal":[0.,1.,0.]})
}
fn contacts(budget: usize, zone: Value, rules: Vec<Value>) -> Value {
    json!({"budget":budget,"per_tick":8,"max_events":96,"merge":0.15,"surfaces":[zone],"rules":rules})
}

fn dew() -> Value {
    // A hollow droplet, bright down its left edge. The lower pin is the
    // detector, so the reflected ripple begins at the leading point.
    let mut s = forms::empty();
    s.points.clear();
    let toe = dot(&mut s, 0, [0.; 3], WHITE, 1.23);
    let crown = dot(&mut s, 0, [0., 0.92, 0.], BLUE, 0.54);
    for sign in [-1., 1.] {
        let p = dot(
            &mut s,
            0,
            [sign * 0.24, 0.27, 0.],
            if sign < 0. { WHITE } else { BLUE },
            0.82,
        );
        connect(&mut s, toe, p, 1, [0.08 * sign, -0.08, 0.]);
        connect(&mut s, p, crown, 2, [0.06 * sign, 0., 0.]);
    }
    dot(&mut s, 0, [-0.085, 0.33, 0.08], GOLD, 0.57);
    let mut l = rig(s, "droplet", "一滴水", 131);
    l["transform"]["translation"] = keys(&[
        (0, [0., 5.53, 0.]),
        (38, [0., 4.95, 0.]),
        (82, [0., 4.56, 0.]),
        (101, [0., 4.35, 0.]),
        (115, [0., 3.66, 0.]),
        (123, [0., 2.68, 0.]),
        (130, [0., 1.17, 0.]),
    ]);
    l["transform"]["scale"] = keys(&[
        (0, [0.12; 3]),
        (62, [1.2, 0.96, 1.]),
        (103, [0.91, 1.36, 1.]),
        (130, [0.46, 0.77, 1.]),
    ]);
    l["output"]["config"]["scale"] = keys(&[(0, 0.18), (57, 0.83), (111, 1.08), (130, 0.56)]);
    l
}

fn long_wave(second: bool) -> Value {
    let start = if second { 143 } else { 130 };
    let mut l = ring(
        if second { "echo" } else { "splash" },
        if second {
            "月色回波"
        } else {
            "冰蓝涟漪"
        },
        start + 88,
        if second { 9 } else { 12 },
        0.08,
        if second { GOLD } else { BLUE },
        0.75,
    );
    l["schedule"]["start_tick"] = json!(start);
    l["source"]["settings"]["radius"] = keys(&[
        (start, 0.08),
        (start + 13, 0.85),
        (start + 44, if second { 1.92 } else { 2.67 }),
        (start + 87, if second { 2.4 } else { 3.5 }),
    ]);
    l["transform"] = json!({"translation":{"const":[0.,1.2,0.]},"rotation_deg":{"keyframes":[
        {"tick":start,"value":[0.,0.,0.]},{"tick":start+87,"value":[0.,if second {-768.} else {696.},0.]}
    ]}});
    l["output"]["config"]["scale"] = keys(&[
        (start, 0.75),
        (start + 24, 0.65),
        (start + 63, 0.45),
        (start + 87, 0.12),
    ]);
    l
}

fn bind_wave(source: &str, point: usize, template: &str, delay: u32, gain: f64) -> Value {
    json!({"source":source,"point":point,"surface":"water","on":"touch","start":44,"end":206,
        "cooldown":14,"template":template,"delay":delay,"gain":gain})
}
fn one_drop() -> Value {
    contacts(
        24,
        surface("water", 1.2),
        vec![
            bind_wave("droplet", 0, "splash", 0, 0.),
            bind_wave("droplet", 0, "echo", 13, 0.),
        ],
    )
}
fn contact_wing(rich: bool, skim: bool) -> Value {
    let gain = if rich { 0.68 } else { 0. };
    let mut rules = vec![
        bind_wave("swallow", 5, "splash", 0, gain),
        bind_wave("swallow", 5, "echo", if rich { 7 } else { 13 }, gain),
    ];
    if rich {
        rules.push(
            json!({"source":"swallow","point":5,"surface":"water","on":"exit",
            "start":44,"end":206,"style":"splash","count":4,"life":15,"radius":1.17,
            "scale":0.63,"color":WHITE,"secondary":true,"inherit":0.25,"gain":0.75,"cooldown":24}),
        );
        rules.push(
            json!({"source":"swallow","point":5,"surface":"water","on":"stay",
            "start":44,"end":206,"style":"ripple","count":if skim {3} else {4},"life":if skim {5} else {9},"radius":0.52,
            "scale":0.32,"color":BLUE,"cooldown":if skim {1} else {4}}),
        );
    }
    contacts(91, surface("water", if skim { 0.91 } else { LAKE }), rules)
}

fn sparks() -> Value {
    let mut s = forms::empty();
    s.points.clear();
    for i in 0..8 {
        let t = i as f64;
        dot(
            &mut s,
            0,
            [
                -0.79 + t * 0.198,
                (i * 5 % 8) as f64 * 0.17 - 0.45,
                (i * 3 % 8) as f64 * 0.216 - 0.8,
            ],
            if i % 3 == 0 { GOLD } else { [1., 0.29, 0.07] },
            0.54 + 0.12 * (i % 4) as f64,
        );
    }
    let mut l = rig(s, "embers", "火星", 184);
    l["transform"]["translation"] = json!({"keyframes":[
        {"tick":0,"value":[-3.86,5.77,0.]},{"tick":60,"value":[-0.91,0.,0.]},
        {"tick":183,"value":[5.,-11.7,0.]}
    ]});
    l["output"]["config"]["scale"] =
        keys(&[(0, 0.27), (42, 0.92), (70, 0.69), (143, 0.18), (183, 0.05)]);
    l
}
fn bounce() -> Value {
    contacts(
        35,
        surface("floor", 1.46),
        vec![json!({
            "source":"embers","surface":"floor","on":"touch","start":0,"end":184,
            "response":"bounce","gravity":0.008,"restitution":0.81,"friction":0.125,"bounces":4,
            "style":"spark","color":GOLD,"scale":0.46,"radius":0.51,"count":3,"life":9,"cooldown":4
        })],
    )
}

fn rain(bank: usize) -> Value {
    let mut s = forms::empty();
    s.points.clear();
    for (i, [x, y, z]) in [
        [-2.7, 0.1, -0.8],
        [-1.3, -0.5, 1.25],
        [-1.21, -0.5, 1.18],
        [0.12, 0.78, -1.23],
        [1.55, -0.19, 0.92],
        [2.86, 0.36, -0.28],
    ]
    .into_iter()
    .enumerate()
    {
        dot(
            &mut s,
            0,
            if bank == 1 { [-x, y, -z] } else { [x, y, z] },
            if i % 3 == 0 { WHITE } else { BLUE },
            0.74,
        );
    }
    let start = bank as u32 * 47;
    let mut l = rig(
        s,
        ["shower", "drizzle", "mist"][bank],
        ["初雨", "阵雨", "尾雨"][bank],
        start + 68,
    );
    l["schedule"]["start_tick"] = json!(start);
    let drift = [-0.32, 0., 0.42][bank];
    l["transform"]["translation"] = json!({"keyframes":[
        {"tick":start,"value":[drift,5.87,0.]},
        {"tick":start+67,"value":[drift+0.35,-0.26,0.]}
    ]});
    l
}
fn pooling() -> Value {
    contacts(37,surface("pool",1.32),["shower","drizzle","mist"].iter().map(|id| json!({
        "source":id,"surface":"pool","on":"touch","start":0,"end":184,"response":"vanish",
        "style":"ripple","count":7,"life":29,"radius":0.89,"scale":0.42,"color":BLUE
    })).collect())
}

fn comet() -> Value {
    let mut s = forms::empty();
    let origin = &mut s.points[0];
    origin.color = GOLD;
    origin.grain = 1.16;
    for i in 0..5 {
        let angle = std::f64::consts::TAU * i as f64 / 5.;
        let pos = [0., libm::sin(angle) * 0.43, libm::cos(angle) * 0.43];
        dot(&mut s, 0, pos, [1., 0.51, 0.13], 0.59);
    }
    let mut l = rig(s, "comet", "金星", 184);
    l["transform"]["translation"] = json!({"keyframes":[
        {"tick":0,"value":[-4.75,2.02,0.55]}, {"tick":183,"value":[4.75,4.08,-0.55]}
    ]});
    l["transform"]["rotation_deg"] = json!({"keyframes":[
        {"tick":0,"value":[0.,0.,0.]},{"tick":183,"value":[1950.,0.,0.]}
    ]});
    l
}
fn portal() -> Value {
    let mut s = forms::empty();
    s.points.clear();
    for x in [-0.81, 0.81] {
        for sign in [-1., 1.] {
            let a = dot(&mut s, 0, [x, 0.98, 1.24 * sign], BLUE, 0.44);
            let b = dot(&mut s, 0, [x, 5.32, 1.24 * sign], [0.67, 0.43, 1.], 0.44);
            connect(&mut s, a, b, 5, [0.; 3]);
            if sign > 0. {
                connect(&mut s, a - 2, a, 2, [0.; 3]);
                connect(&mut s, b - 2, b, 2, [0.; 3]);
            }
        }
    }
    let mut l = rig(s, "gate", "光幕边框", 184);
    l["transform"]["translation"] = json!({"const":[0.,0.,0.]});
    l["output"]["config"]["scale"] =
        keys(&[(0, 0.31), (76, 0.85), (94, 0.63), (107, 0.85), (183, 0.31)]);
    l
}
fn through() -> Value {
    contacts(
        56,
        json!({"id":"curtain","shape":"box","center":[0.,3.15,0.],"half":[0.81,2.17,1.24]}),
        vec![
            json!({"source":"comet","surface":"curtain","on":"touch","start":0,"end":184,
                "response":"tint","color":[0.2,0.79,1.],"style":"none"}),
            json!({"source":"comet","surface":"curtain","on":"touch","point":0,"start":0,"end":184,
                "style":"ripple","count":9,"life":18,"radius":1.55,"color":GOLD,"scale":0.55}),
            json!({"source":"comet","surface":"curtain","on":"exit","point":0,"start":0,"end":184,
                "style":"spark","count":11,"life":22,"radius":1.76,"color":BLUE,"scale":0.61}),
        ],
    )
}

// Carry the bird further across the water as it banks. The original xy
// controls never call this operation; the comparison shares one flight.
fn skim(layers: &mut [Value]) {
    let Some(bird) = layers.iter_mut().find(|l| l["id"] == "swallow") else {
        return;
    };
    bird["transform"]["translation"] = json!({"keyframes":[
        {"tick":44,"value":[-6.6,3.1,-0.72],"easing":"smooth"},
        {"tick":88,"value":[-1.19,4.38,0.12],"easing":"smooth"},
        {"tick":120,"value":[0.46,2.42,0.12]},
        {"tick":130,"value":[1.97,2.12,0.15]},
        {"tick":138,"value":[3.13,2.42,0.15]},
        {"tick":164,"value":[4.42,4.05,-0.46],"easing":"smooth"},
        {"tick":205,"value":[7.35,5.63,-1.11]}
    ]});
    for layer in layers {
        if layer["id"] == "reflection"
            && let Some(keys) = layer["transform"]["translation"]["keyframes"].as_array_mut()
        {
            for k in keys {
                k["value"][1] = json!(0.91);
            }
        }
    }
}

impl Studio {
    fn water_step(&mut self, layers: Vec<Value>, contacts: Option<Value>, tick: u32) {
        if let Some(program) = contacts {
            self.doc["contacts"] = program;
        }
        self.mirror_step(layers, None, tick);
    }
    pub(super) fn water_guide(&mut self, ui: &mut Ui) -> bool {
        let len = self.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(0);
        let layers = self.doc["emitters"].as_array().unwrap();
        let Some(first) = layers.first() else {
            return false;
        };
        let id = first["id"].as_str().unwrap_or("");
        if id == "empty_canvas"
            && layers.len() == 1
            && len == 184
            && first["density"]["const"] == 0.
        {
            ui.heading("接触练习");
            let mut selected = None;
            ui.horizontal_wrapped(|ui| {
                for label in ["悬水滴", "火星落地", "雨落池塘", "穿越光幕"] {
                    if button(ui, label) {
                        selected = Some(label);
                    }
                }
            });
            if let Some(label) = selected {
                let (layer, tick) = match label {
                    "悬水滴" => {
                        self.doc["timeline"]["duration_ticks"] = json!(240);
                        (dew(), 88)
                    }
                    "火星落地" => (sparks(), 36),
                    "雨落池塘" => (rain(0), 34),
                    _ => (comet(), 85),
                };
                self.water_step(vec![layer], None, tick);
                return true;
            }
            ui.small("飞鸟点水从下方「白羽燕」开始。");
            ui.separator();
            return false;
        }
        let linked = self.doc.get("contacts").is_some();
        let has = |other: &str| layers.iter().any(|layer| layer["id"] == other);
        let (label, hint) = match (id, len, linked) {
            ("embers", 184, false) => ("接住火星", "在火星下方放置地面，逐次反弹并减速。"),
            ("shower", 184, false) if !has("drizzle") => {
                ("两阵新雨", "加入第二、第三阵雨，在时间轴错开。")
            }
            ("shower", 184, false) if has("drizzle") && has("mist") => {
                ("遇水成环", "水滴碰到水面就消失。靠近的落点共用水纹。")
            }
            ("comet", 184, false) if !has("gate") => ("描出光幕", "勾勒金星将要穿过的盒形空间。"),
            ("comet", 184, false) => ("入幕变色", "入幕变蓝，出幕时向外散开。"),
            ("droplet", 240, false) if !has("splash") => ("冰蓝涟漪", "先画出第一圈涟漪。"),
            ("droplet", 240, false) if !has("echo") => {
                ("月色回波", "让金色的回波比第一圈晚 13 刻。")
            }
            ("droplet", 240, false) => ("落水联动", "将两圈水纹绑定到水滴的底端。"),
            ("swallow", 240, false)
                if self.doc["focus"]["smart"] == true && has("splash") && has("echo") =>
            {
                ("追踪翼尖", "按翼尖穿过水面的实际位置播放涟漪与回波。")
            }
            ("swallow", 240, true)
                if self.doc["contacts"]["rules"].as_array().is_some_and(|r| {
                    r.len() == 2 && r[0]["template"] == "splash" && r[1]["template"] == "echo"
                }) =>
            {
                ("水痕与回落", "从两圈水纹借出点数，给掠水和水珠回落。")
            }
            ("swallow", 240, true)
                if self.doc["contacts"]["rules"]
                    .as_array()
                    .is_some_and(|r| r.len() == 4 && r[2]["secondary"] == true)
                    && self.doc["contacts"]["surfaces"][0]["center"][1] == LAKE =>
            {
                ("低空长掠", "延长贴水动作并抬升水面，保留轨迹关键帧。")
            }
            _ => return false,
        };
        ui.small(hint);
        if !button(ui, label) {
            return false;
        }
        match label {
            "接住火星" => self.water_step(vec![], Some(bounce()), 52),
            "两阵新雨" => self.water_step(vec![rain(1), rain(2)], None, 64),
            "遇水成环" => self.water_step(vec![], Some(pooling()), 59),
            "描出光幕" => self.water_step(vec![portal()], None, 88),
            "入幕变色" => self.water_step(vec![], Some(through()), 109),
            "冰蓝涟漪" => self.water_step(vec![long_wave(false)], None, 162),
            "月色回波" => self.water_step(vec![long_wave(true)], None, 185),
            "落水联动" => self.water_step(vec![], Some(one_drop()), 162),
            "追踪翼尖" => self.water_step(vec![], Some(contact_wing(false, false)), 150),
            "水痕与回落" => {
                for layer in self.doc["emitters"].as_array_mut().unwrap() {
                    // The four drops land together. Thin the glints and
                    // precessing moon briefly so all four arcs are drawn.
                    if layer["id"] == "reflection" || layer["id"] == "moon" {
                        layer["density"] = keys(&[
                            (118, 1.),
                            (128, 0.66),
                            (140, 0.66),
                            (145, 0.54),
                            (157, 0.54),
                            (167, 1.),
                        ]);
                    }
                    if layer["id"] == "splash" || layer["id"] == "echo" {
                        layer["source"]["settings"]["count"] =
                            json!({"const":if layer["id"]=="splash" {8} else {6}});
                    }
                }
                self.water_step(vec![], Some(contact_wing(true, false)), 143)
            }
            _ => {
                skim(self.doc["emitters"].as_array_mut().unwrap());
                self.water_step(vec![], Some(contact_wing(true, true)), 146)
            }
        }
        true
    }
}
