//! The ink lesson uses the normal skeleton, transform and renewal tracks.
//! Its bends, individual grains, timing and visual rules remain editable.
use super::*;
mod brush;

const PEARL: V = [1., 0.929, 0.771];
const RED: V = [1., 0.176, 0.083];
const WASH: V = [0.197, 0.415, 0.586];
const SILVER: V = [0.575, 0.858, 0.942];

fn draw_fish(pale: bool) -> Value {
    let (body, fins, light) = if pale {
        (PEARL, [0.98, 0.624, 0.34], WHITE)
    } else {
        (SILVER, WASH, [0.775, 0.97, 1.])
    };
    let mut s = forms::empty();
    s.points.clear();
    s.joints = [
        (0.64, 0.11),
        (0.19, 0.21),
        (-0.42, 0.42),
        (-0.91, 0.61),
        (-1.28, 0.88),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (x, w))| forms::joint([x, 0., 0.], i.checked_sub(1), w))
    .collect();
    // Taper the belly early. Leave a notch of uninterrupted water between
    // the two long lobes and between the breast and pectoral fins.
    dot(&mut s, 0, [1.52, 0., 0.], light, 0.92);
    for side in [-1., 1.] {
        for (j, x, y, z, size) in [
            (0, 1.37, 0.19, 0.03, 0.77),
            (0, 1.09, 0.36, 0.05, 0.81),
            (0, 0.78, 0.475, 0.03, 0.85),
            (1, 0.45, 0.49, 0., 0.82),
            (1, 0.1, 0.45, -0.03, 0.78),
            (1, -0.2, 0.37, -0.07, 0.73),
            (2, -0.49, 0.25, -0.06, 0.71),
            (2, -0.77, 0.15, 0., 0.65),
            (3, -1.05, 0.094, 0.02, 0.61),
        ] {
            dot(
                &mut s,
                j,
                [x, side * y, z],
                if side > 0. { light } else { body },
                size,
            );
        }
        dot(&mut s, 0, [1.125, 0.096, side * 0.238], RED, 1.05);
        dot(&mut s, 1, [0.49, side * 0.23, side * 0.24], fins, 0.72);
        dot(&mut s, 1, [0.18, side * 0.49, side * 0.46], body, 0.64);
        dot(&mut s, 1, [-0.17, side * 0.71, side * 0.59], light, 0.61);
        let length = if side > 0. { 1. } else { 0.81 };
        for (x, y, w) in [
            (0.02, 0.07, 0.77),
            (0.25, 0.28, 0.82),
            (0.5, 0.49, 0.77),
            (0.78, 0.61, 0.67),
            (1.09, 0.72, 0.54),
        ] {
            dot(
                &mut s,
                4,
                [-1.23 - x * length, side * y * length, side * x * 0.29],
                if x > 0.74 { light } else { fins },
                w,
            );
        }
        dot(&mut s, 4, [-1.76, 0.21 * side, 0.08 * side], body, 0.65);
    }
    for (j, x, y, z) in [
        (0, 0.74, 0.107, 0.),
        (1, 0.32, 0.017, 0.),
        (1, -0.036, -0.082, 0.),
        (2, -0.42, -0.061, 0.),
    ] {
        dot(
            &mut s,
            j,
            [x, y, z],
            if pale && x > 0.3 { RED } else { fins },
            0.81,
        );
    }
    let (id, name) = if pale {
        ("ivory", "朱砂 · 白鲤")
    } else {
        ("wash", "烟青 · 墨鲤")
    };
    // The older mirror helper pins every dot. Anchor only the two eyes,
    // leaving the fins and the moving outline available for grading.
    for p in &mut s.points {
        p.pin = p.at[0] == 1.125;
    }
    let mut l = rig(s, id, name, 300);
    l["schedule"] = json!({"type":"repeating","start_tick":if pale{43}else{50},"end_tick":295,"interval_ticks":2});
    l["transform"] = json!({"translation":{"const":[0.,3.15,0.]},
        "scale":keys(&[(40,[0.12;3]),(86,[1.;3]),(256,[1.;3]),(298,[1.49;3])])});
    l["density"] = keys(&[(40, 0.15), (82, 1.), (251, 1.), (296, 0.)]);
    l["output"]["config"]["scale"] = keys(&[(40, 0.53), (83, 1.08), (248, 1.04), (298, 0.33)]);
    l
}

fn swim(layer: &mut Value, pale: bool) {
    let d = if pale { 1. } else { -1. };
    let mut travel = vec![];
    let mut tilt = vec![];
    // Screen-space opposites with separate depths at the crossing.
    for (t, x, y, z, angle, bank) in [
        (40, 0., 0., 0., 159., 18.),
        (66, -1.7, 0.37, 0.36, 144., 35.),
        (87, -3.15, 1.24, 0.68, 77., 43.),
        (105, -2.32, 2.08, 0.74, 5., 26.),
        (130, 0.49, 1.85, 0.19, -11., 15.),
        (151, 2.96, 1.28, -0.51, -49., -26.),
        (163, 2.86, 0.55, -0.83, -154., -40.),
        (180, 0., 0.08, -0.95, -173., -17.),
        (197, -2.91, -0.56, -0.37, -127., 17.),
        (208, -2.35, -1.62, 0.29, -34., 35.),
        (221, 0., -1.96, 0.74, 0., 19.),
        (235, 2.12, -1.17, 0.87, 41., 4.),
        (247, 2.81, 0.25, 0.24, 103., -16.),
        (263, 1.43, 1.72, -0.54, 159., -35.),
        (281, -1.14, 1.85, -1.18, 186., -26.),
        (299, -3.8, 0.84, -1.61, 205., -13.),
    ] {
        travel.push(json!({"tick":t,"value":[x*d,3.15+y*d,z*d]}));
        tilt.push(json!({"tick":t,"value":[bank*d,10.*d,angle+if pale{0.}else{180.}]}));
    }
    layer["transform"]["translation"] = json!({"keyframes":travel});
    layer["transform"]["rotation_deg"] = json!({"keyframes":tilt});
    layer["source"]["settings"]["actions"] = json!([Action {
        amplitude: [0., 7., 16.],
        phase: if pale { 0. } else { 0.34 },
        delay: 0.137,
        period: 38,
        ..forms::action(Mode::Wave)
    }]);
}

fn ripple() -> Value {
    let mut l = ring("pool", "落墨 · 水心", 300, 19, 1., SILVER, 0.75);
    l["schedule"] = json!({"type":"repeating","start_tick":1,"end_tick":80,"interval_ticks":3});
    l["transform"] = json!({"rotation_deg":{"const":[26.,0.,0.]},
        "translation":keys(&[(0,[0.,5.76,0.]),(19,[0.,3.15,0.])]),
        "scale":keys(&[(0,[0.033;3]),(17,[0.042;3]),(22,[0.37;3]),(52,[2.3;3]),(79,[3.1;3])])});
    l["density"] = keys(&[(0, 0.12), (17, 0.12), (22, 1.), (43, 1.), (79, 0.)]);
    l["output"]["config"]["scale"] = keys(&[(0, 1.32), (19, 1.21), (33, 0.85), (79, 0.43)]);
    l
}

fn light(id: &str) -> Value {
    let ember = id == "cinder";
    let other = id == "counter";
    let mut s = forms::empty();
    s.points.clear();
    let color = if other { SILVER } else { RED };
    dot(
        &mut s,
        0,
        [0., 0., 0.],
        if other { WHITE } else { PEARL },
        1.19,
    );
    for i in 0..6 {
        let phi = std::f64::consts::TAU * i as f64 / 6.;
        dot(
            &mut s,
            0,
            [-0.22, 0.16 * libm::cos(phi), 0.16 * libm::sin(phi)],
            color,
            0.62,
        );
    }
    for point in &mut s.points {
        point.pin = false;
    }
    let mut l = rig(
        s,
        id,
        if ember {
            "星火"
        } else if other {
            "回锋"
        } else {
            "运笔"
        },
        240,
    );
    l["schedule"]["end_tick"] = json!(223);
    let d = if other { -1. } else { 1. };
    if ember {
        l["transform"]["translation"] = keys(&[
            (0, [0., 1.5, 0.]),
            (33, [0.44, 2.13, -0.2]),
            (72, [-0.58, 3.01, 0.1]),
            (125, [0.63, 4., -0.54]),
            (175, [-0.16, 4.83, 0.21]),
            (224, [0.24, 5.6, 0.]),
        ]);
        l["transform"]["rotation_deg"] = json!({"const":[0.,0.,90.]});
        l["density"] = keys(&[(0, 1.), (60, 1.), (220, 0.22)]);
        l["output"]["config"]["scale"] = keys(&[(0, 1.32), (55, 1.28), (222, 0.4)]);
    } else {
        l["transform"]["translation"] = keys(&[
            (0, [-4.2 * d, 2., 1.]),
            (58, [-2.9 * d, 4.48, -0.95]),
            (121, [0., 3.15, 0.18 * d]),
            (181, [2.45 * d, 2., 0.86]),
            (225, [4.17 * d, 4.24, 0.]),
        ]);
        l["transform"]["rotation_deg"] = json!({"const":[0.,if other{180.}else{0.},0.]});
    }
    l
}

fn offer(doc: &Value) -> Option<(&'static str, &'static [&'static str])> {
    let layers = doc["emitters"].as_array()?;
    let has_plan = doc.get("vision").is_some();
    let id = layers.first()?["id"].as_str()?;
    match (id, layers.len(), has_plan) {
        ("empty_canvas", 1, false)
            if layers[0]["density"]["const"] == 0. && doc.get("contacts").is_none() =>
        {
            Some((
                "从落墨开始画鱼，或用一束光练习控制残影。",
                &["落墨入水", "点起星火", "落笔起势"],
            ))
        }
        ("pool", 1, false) => Some(("添一条点线白鲤，先看静态轮廓。", &["勾出白鲤"])),
        ("pool", 2, false)
            if layers[1]["id"] == "ivory" && layers[1]["source"]["kind"] == "skeleton" =>
        {
            Some((
                "把白鲤沿关键帧送入水中。用清晰模式收窄残影。",
                &["摆尾入画"],
            ))
        }
        ("pool", 2, true) if layers[1]["id"] == "ivory" => {
            Some(("保存「一尾」后，添烟青色的第二条鱼。", &["双鱼回转"]))
        }
        ("pool", 3, true) if layers[2]["id"] == "wash" && doc["vision"]["avoid"] == false => {
            Some(("保留远近交错，收窄转身后的余辉。", &["过隙留白"]))
        }
        ("cinder", 1, false) => Some(("把余烬调成渐散，查看亮点如何熄灭。", &["渐熄"])),
        ("stroke", 1, false) => Some(("让运笔保留连贯的尾迹。", &["保留笔痕"])),
        ("stroke", 1, true) => Some(("先保存「一笔留痕」。再画反向的一笔。", &["回锋交错"])),
        ("stroke", 2, true) if layers[1]["id"] == "counter" && doc["vision"]["avoid"] == false => {
            Some(("让主笔穿过交会点，在交错时暂时收短副笔。", &["主笔优先"]))
        }
        ("stand", 5, _)
            if doc
                .pointer("/contacts/simulation/emitters/0/events/2/score/groups/0/guide/detours")?
                .as_array()?
                .len()
                == 3 =>
        {
            if !has_plan {
                Some(("先保存「逐流」原版，单独比较历史粒子。", &["收拢灯影"]))
            } else if doc["vision"]["avoid"] == false {
                Some(("保留运动轨迹，再启用多视角余辉避让。", &["灯影避让"]))
            } else {
                None
            }
        }
        _ => None,
    }
}
fn step(doc: &mut Value, label: &str) -> u32 {
    let mut add = None;
    let tick = match label {
        "落墨入水" => {
            doc["timeline"]["duration_ticks"] = json!(300);
            add = Some(ripple());
            35
        }
        "勾出白鲤" => {
            add = Some(draw_fish(true));
            100
        }
        "摆尾入画" => {
            swim(&mut doc["emitters"][1], true);
            doc["vision"] = json!({"mode":"crisp","strength":0.46,"history":36,"budget":203,
                "rules":[{"emitter":"pool","mode":"trail"},{"emitter":"ivory","start":252,"mode":"dissolve"}]});
            114
        }
        "双鱼回转" => {
            let mut l = draw_fish(false);
            swim(&mut l, false);
            add = Some(l);
            doc["vision"]["budget"] = json!(380);
            doc["vision"]["avoid"] = json!(false);
            doc["vision"]["rules"]
                .as_array_mut()
                .unwrap()
                .push(json!({"emitter":"wash","start":252,"mode":"dissolve"}));
            180
        }
        "过隙留白" => {
            doc["vision"]["avoid"] = json!(true);
            doc["vision"]["rules"].as_array_mut().unwrap().push(
                json!({"emitter":"ivory","mode":"crisp","protect":true,"start":168,"end":193}),
            );
            132
        }
        "点起星火" | "落笔起势" => {
            doc["timeline"]["duration_ticks"] = json!(240);
            add = Some(light(if label == "点起星火" {
                "cinder"
            } else {
                "stroke"
            }));
            55
        }
        "渐熄" => {
            doc["vision"] = json!({"mode":"dissolve","strength":0.92,"history":32});
            55
        }
        "保留笔痕" => {
            doc["vision"] = json!({"mode":"trail","strength":0.86,"history":40,"avoid":false});
            127
        }
        "回锋交错" => {
            add = Some(light("counter"));
            122
        }
        "主笔优先" => {
            doc["vision"]["avoid"] = json!(true);
            doc["vision"]["rules"] = json!([{"emitter":"stroke","mode":"trail","protect":true},
                {"emitter":"counter","start":93,"end":147,"mode":"crisp"}]);
            122
        }
        "收拢灯影" => {
            doc["vision"] = json!({"mode":"crisp","strength":0.9,"history":36,"avoid":false});
            211
        }
        "灯影避让" => {
            doc["vision"]["avoid"] = json!(true);
            211
        }
        _ => unreachable!(),
    };
    if let Some(layer) = add {
        let v = doc["emitters"].as_array_mut().unwrap();
        if v[0]["id"] == "empty_canvas" {
            v.clear();
        }
        v.push(layer);
    }
    tick
}
impl Studio {
    pub(super) fn ink_guide(&mut self, ui: &mut Ui) -> bool {
        let local = brush::offer(&self.doc);
        let Some((hint, buttons)) = local.or_else(|| offer(&self.doc)) else {
            return false;
        };
        ui.heading(if local.is_some() {
            "墨境 · 局部绘制"
        } else {
            "墨境 · 视觉寿命"
        });
        ui.small(hint);
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            for &label in buttons {
                if button(ui, label) {
                    picked = Some(label);
                }
            }
        });
        ui.separator();
        let Some(label) = picked else {
            return false;
        };
        let n = self.doc["vision"]["brushes"].as_array().map_or(0, Vec::len);
        let t = brush::step(&mut self.doc, label);
        if let Some(brushes) = self
            .doc
            .pointer_mut("/vision/brushes")
            .and_then(Value::as_array_mut)
        {
            for b in brushes.iter_mut().skip(n) {
                if let Some(signature) = b["emitter"]
                    .as_str()
                    .and_then(|id| self.effect.brush_signature(id))
                {
                    b["signature"] = json!(signature);
                }
            }
        }
        self.mirror_step(vec![], None, t);
        if !self.message.starts_with("无法修改") {
            self.message = if local.is_some() {
                "视图 → 局部绘制   ·   F6 看笔触   ·   Ctrl+Z 撤销这一步".into()
            } else {
                "视图 → 动态轮廓   ·   F6 检查余辉   ·   Ctrl+Z 撤销这一步".into()
            };
        }
        true
    }
}
