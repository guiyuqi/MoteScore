//! Small editable marks built from the current bamboo, rain and shield studies.
//! Ink and event steps keep the original physics and trajectories.
use super::*;
use eaves::{ICE, JADE};
const PEARL: V = [1., 0.7, 0.81];
const ROSE: V = [0.99, 0.26, 0.5];

fn tint(color: V, end: V, scale: f64) -> Value {
    json!({"active":true,"particle":"minecraft:dust_color_transition",
        "color":color,"end":end,"scale":scale,"speed":1.,"alpha":1.,"resource":""})
}

fn rim() -> Value {
    // Broken chevron wrapping the mouth of the spout in the local plane.
    json!({"shape":"draw","count":32,"event":"edge","surface":"spout","attach":"surface",
      "color":GOLD,"scale":0.5,"size":0.72,"offset":[0.,0.08,0.],
      "life":7,"interval":3,"fade":0.41,"grow":1.23,
      "points":[[-0.17,0.08,-0.68],[0.22,0.28,0.],[-0.17,0.08,0.68]]})
}
fn filament(practice: bool) -> Value {
    let mut mark = json!({"shape":"draw","count":32,"event":"detach","surface":"spout","attach":"particle",
      "direction":"up","color":ICE,"scale":0.31,"size":0.58,"life":10,"interval":2,
      "inherit_color":0.31,"inherit_size":0.56,"speed_gain":0.67,"grow":1.51,"fade":0.41,
      "points":[[-0.08,0.39,0.],[-0.21,0.76,0.],[-0.45,1.15,0.]]});
    if practice {
        mark["surface"] = json!("tile");
        mark["interval"] = json!(1);
        mark["color"] = json!(GOLD);
        mark["life"] = json!(13);
        mark["scale"] = json!(0.47);
        mark["spin"] = json!(14.);
        mark["size"] = json!(0.74);
        mark["speed_gain"] = json!(2.8);
        mark["inherit_color"] = json!(0.19);
    }
    mark
}
fn flower(large: bool) -> Value {
    // Lift each tip off the pond and set the troughs close to the water.
    // A folded silhouette remains visible at a grazing angle.
    let mut petals = vec![];
    for i in 0..5 {
        let a = std::f64::consts::TAU * f64::from(i) / 5.;
        let point = |angle: f64, r: f64, h: f64| [r * libm::cos(angle), h, r * libm::sin(angle)];
        petals.push(point(a, 1., 0.59));
        if large {
            petals.push(point(a + 0.32, 0.65, 0.21))
        }
        petals.push(point(a + std::f64::consts::PI * 0.2, 0.37, 0.07));
        if large {
            petals.push(point(a + 0.93, 0.65, 0.21))
        }
    }
    json!({"shape":"draw","count":32,"event":"contact","surface":"pond","attach":"world",
      "ink":tint(PEARL,ROSE,1.),"points":petals,
      "life":if large{21}else{15},"interval":5,"delay":if large{0}else{1},"size":if large{0.87}else{1.01},"scale":0.49,
      "grow":if large{2.96}else{2.52},"fade":0.62,"spin":1.1,"speed_gain":0.22})
}
fn petal() -> Value {
    // A single broad arc with a glowing seam.
    json!({"event":"contact","shape":"draw","count":32,"surface":"pond","ink":tint(PEARL,ROSE,1.),
      "life":28,"interval":2,"size":0.94,"scale":0.64,"grow":2.41,"fade":0.46,"spin":-0.94,
      "angle":17.,"points":[[0.,0.,0.],[0.03,0.05,0.19],[0.14,0.12,0.32],[0.32,0.27,0.41],
      [0.55,0.46,0.36],[0.77,0.66,0.21],[0.94,0.97,0.],[0.77,0.66,-0.21],
      [0.55,0.46,-0.36],[0.32,0.27,-0.41],[0.14,0.12,-0.32],[0.03,0.05,-0.19],
      [0.46,0.24,0.]]})
}
fn crest() -> Value {
    // Leave two gaps in the ring to distinguish the current from its wake.
    let mut waves = vec![];
    for sign in [1., -1.] {
        for i in 0..8 {
            let t = f64::from(i) / 8.;
            waves.push([
                sign * libm::cos(t * 2.98),
                0.03 + 0.3 * t * t,
                sign * libm::sin(t * 2.98),
            ]);
        }
    }
    json!({"event":"contact","shape":"draw","count":32,"surface":"pool","ink":tint(ICE,JADE,1.),
      "life":27,"interval":2,"size":0.81,"scale":0.3,"grow":5.12,"spin":2.3,
      "fade":0.44,"points":waves})
}
fn seal() -> Value {
    json!({"shape":"draw","count":32,"event":"contact","surface":"mirror","attach":"surface",
      "offset":[0.,0.06,0.],"color":GOLD,"life":20,"scale":0.37,"grow":1.63,
      "interval":4,"size":0.82,"cooldown":6,"fade":0.55,
      "points":[[-1.,0.,0.],[-0.5,0.,0.34],[0.,0.,0.74],[0.5,0.,0.34],
       [1.,0.,0.],[0.5,0.,-0.34],[0.,0.,-0.74],[-0.5,0.,-0.34],[0.,0.,0.]]})
}

fn split_bamboo(doc: &mut Value) {
    // Keep all 37 points per five ticks. The stand uses phase 1 and the
    // moving spout is busy on phase 2, leaving phases 0, 3 and 4 for leaves.
    let layers = doc["emitters"].as_array_mut().unwrap();
    let mut grove = layers[1].clone();
    let points = grove["source"]["settings"]["points"].take();
    for (i, (id, name, phase)) in [
        ("grove", "远岸 · 竹骨", 0),
        ("shoot", "远岸 · 细枝", 3),
        ("leaves", "远岸 · 青叶", 4),
    ]
    .into_iter()
    .enumerate()
    {
        let mut next = grove.clone();
        next["id"] = json!(id);
        next["label"] = json!(name);
        next["schedule"]["start_tick"] = json!(phase);
        next["source"]["settings"]["points"] = Value::Array(
            points
                .as_array()
                .unwrap()
                .iter()
                .skip(i)
                .step_by(3)
                .cloned()
                .collect(),
        );
        if i == 0 {
            layers[1] = next
        } else {
            layers.push(next)
        }
    }
    doc["contacts"]["simulation"]["emitters"][1]["overrides"][0]["count"] = json!(5);
}

fn do_step(doc: &mut Value, label: &str) -> u32 {
    if label == "竹影错峰" {
        split_bamboo(doc);
        return 111;
    }
    let rain = &mut doc["contacts"]["simulation"]["emitters"][0];
    let large = rain["source"] == "stand";
    match label {
        "银珠青尾" => {
            rain["body_ink"] = tint(ICE, JADE, 1.04);
            rain["trail_ink"] = tint([0.22, 0.94, 0.9], [0.21, 0.43, 0.74], 0.83);
            110
        }
        "留第一滴" => {
            rain["end"] = json!(1);
            117
        }
        "四滴疏雨" => {
            rain["interval"] = json!(39);
            rain["scale"] = json!(0.97);
            40
        }
        "筒口贴金" => {
            rain["events"] = json!([rim()]);
            if large { 111 } else { 117 }
        }
        "挂上银丝" => {
            rain["events"].as_array_mut().unwrap().push(filament(false));
            if large { 121 } else { 127 }
        }
        "池上生莲" => {
            rain["events"].as_array_mut().unwrap().push(flower(large));
            if large { 145 } else { 144 }
        }
        "一瓣迎水" => {
            rain["events"] = json!([petal()]);
            154
        }
        "画一圈纹" => {
            rain["events"] = json!([crest()]);
            43
        }
        "盾上刻印" => {
            rain["events"] = json!([seal()]);
            64
        }
        "离面牵丝" => {
            rain["events"] = json!([filament(true)]);
            63
        }
        _ => unreachable!(),
    }
}
impl Studio {
    pub(super) fn lotus_guide(&mut self, ui: &mut Ui) -> bool {
        let Some(rain) = self.doc.pointer("/contacts/simulation/emitters/0") else {
            return false;
        };
        let Some(source) = rain["source"].as_str() else {
            return false;
        };
        if source != self.doc["emitters"][0]["id"] || !self.doc["contacts"]["surfaces"].is_array() {
            return false;
        }
        let has = |id: &str| {
            self.doc["contacts"]["surfaces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["id"] == id)
        };
        let count = rain
            .get("events")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let plain = rain.get("body_ink").is_none() && rain.get("trail_ink").is_none();
        let ready = self.doc["emitters"].as_array().is_some_and(|layers| {
            layers.len() == 3
                && layers[1]["id"] == "grove"
                && layers[1]
                    .pointer("/source/settings/points")
                    .and_then(Value::as_array)
                    .is_some_and(|pts| pts.len() == 37)
                && layers[1]
                    .pointer("/source/settings/edges")
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty)
        }) && self
            .doc
            .pointer("/contacts/simulation/emitters/1/overrides/0/surface")
            == Some(&json!("pond"));
        let mut choice = None;
        match source {
            "stem" | "stand"
                if has("spout") && has("pond") && (source == "stem" || has("rock")) =>
            {
                let (label, hint) = match count {
                    0 if source == "stem" && rain["end"] == 1 => {
                        ("一瓣迎水", "在水面描出一瓣翘起的莲。")
                    }
                    0 if plain => ("银珠青尾", "只改主体和拖尾的转色，或先单独看第一滴。"),
                    0 if source == "stand" && ready => (
                        "竹影错峰",
                        "把静态竹影分三刻画完，池面蓝纹减一点，留足预算给莲花。",
                    ),
                    0 => ("筒口贴金", "跟住旋转的竹筒，在水珠到边时点亮金印。"),
                    1 if rain["events"][0]["event"] == "edge" => {
                        ("挂上银丝", "让一绺银线跟着离开筒口的水滴。")
                    }
                    2 if rain["events"][1]["event"] == "detach" => {
                        ("池上生莲", "只替换池面的涟漪，保留水滴原来的路线。")
                    }
                    _ => return false,
                };
                ui.small(hint);
                ui.horizontal_wrapped(|ui| {
                    if button(ui, label) {
                        choice = Some(label)
                    }
                    if label == "银珠青尾" && source == "stem" && button(ui, "留第一滴") {
                        choice = Some("留第一滴")
                    }
                });
            }
            _ if count == 0 => {
                let (label, hint) = match source {
                    "cloud" if has("pool") && !has("bank") && rain["interval"] == 7 => {
                        ("四滴疏雨", "把雨点间隔拉开，留足时间看清每次入水。")
                    }
                    "cloud" if has("pool") && !has("bank") && rain["interval"] == 39 => {
                        ("画一圈纹", "在两段水纹之间留出缺口。")
                    }
                    "pivot" if has("mirror") => {
                        ("盾上刻印", "一轮反弹只留一个金印，跟着盾面转动。")
                    }
                    "mist" if has("tile") => ("离面牵丝", "在离面时挂上丝带，让丝线随速度伸长。"),
                    _ => return false,
                };
                ui.small(hint);
                if button(ui, label) {
                    choice = Some(label)
                }
            }
            _ => return false,
        }
        let Some(label) = choice else { return false };
        let tick = do_step(&mut self.doc, label);
        self.mirror_step(vec![], None, tick);
        if !self.message.starts_with("无法修改") {
            self.message =
                "视图 → 粒子物理 → 外观 / 图案   ·   F6 看成品   ·   Ctrl+Z 撤销这一步".into();
        }
        true
    }
}
