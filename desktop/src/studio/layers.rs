use super::{DIM, animation::Track, number, section};
use eframe::egui::{self, Button, Color32, RichText, Ui};
use serde_json::{Value, json};

const KINDS: [(&str, &str); 19] = [
    ("skeleton", "点线骨架"),
    ("surface", "形变曲面"),
    ("trajectory", "参数轨迹"),
    ("ring", "圆环"),
    ("polygon", "多边形 / 星形"),
    ("stroke", "绘制折线"),
    ("disc", "圆盘"),
    ("box", "长方体"),
    ("octahedron", "八面体"),
    ("prism", "棱柱 / 棱锥"),
    ("random_cloud", "球内点云"),
    ("burst", "定向爆发"),
    ("spray", "随机扩散"),
    ("wave", "正弦波"),
    ("line", "直线"),
    ("bezier", "贝塞尔曲线"),
    ("helix", "螺旋"),
    ("sphere", "球面"),
    ("points", "点集"),
];

fn name(kind: &str) -> &'static str {
    if kind == "ink_stroke" {
        return "书写笔触";
    }
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or("曲面发射器", |x| x.1)
}
fn kind(layer: &Value) -> &str {
    layer["source"]["kind"].as_str().unwrap_or("points")
}
pub(super) fn layer(kind: &str, duration: u32) -> Value {
    if kind == "skeleton" {
        return super::bones::starter(duration);
    }
    if kind == "surface" {
        return super::sculpt::layer(mcfx::effect::morph::Form::Plane, duration);
    }
    if kind == "trajectory" {
        return super::trajectory::layer(mcfx::effect::trajectory::Form::Arc, duration);
    }
    if matches!(kind, "burst" | "trails" | "spray") {
        let templates: Value = serde_json::from_slice(super::BURST).unwrap();
        let id = match kind {
            "burst" => "core",
            "trails" => "dust",
            _ => "spark",
        };
        let mut item = templates["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["id"] == id)
            .unwrap()
            .clone();
        if kind == "trails" {
            item["schedule"]["end_tick"] = json!(duration.min(25));
            item["output"]["config"] =
                json!({"color":{"const":[1.,0.6,0.12]},"scale":{"const":0.72}});
        } else {
            item["schedule"]["at_tick"] = json!(0);
        }
        return item;
    }
    let settings = match kind {
        "polygon" => {
            json!({"count":{"const":144},"sides":{"const":6},"step":{"const":2},"radius":{"const":2.0}})
        }
        "stroke" => {
            json!({"count":{"const":64},"closed":{"const":false},"vertices":{"const":[[-1,0,0],[0,0,-1.5],[1,0,0]]}})
        }
        "box" | "octahedron" => json!({"count":{"const":200},"radius":{"const":1.6}}),
        "prism" => {
            json!({"count":{"const":240},"radius":{"const":1.5},"sides":{"const":6},"height_ratio":{"const":1.8},"top_ratio":{"const":1.0}})
        }
        "disc" | "random_cloud" => json!({"count":{"const":256},"radius":{"const":2.0}}),
        "wave" => {
            json!({"count":{"const":128},"radius":{"const":2.6},"height":{"const":0.6},"turns":{"const":2.0}})
        }
        "ring" => json!({"count":{"const":64},"radius":{"const":2.0}}),
        "sphere" => json!({"count":{"const":160},"radius":{"const":1.4}}),
        "helix" => {
            json!({"count":{"const":128},"radius":{"const":1.25},"height":{"const":4.0},"turns":{"const":2.0}})
        }
        "line" => json!({"count":{"const":40},"start":{"const":[-2,0,0]},"end":{"const":[2,0,0]}}),
        "bezier" => {
            json!({"count":{"const":72},"start":{"const":[-2,0,0]},"control1":{"const":[-1,3,0]},"control2":{"const":[1,-3,0]},"end":{"const":[2,0,0]}})
        }
        "points" => Value::Null,
        _ => unreachable!(),
    };
    let source = if kind == "points" {
        json!({"type":"points","points":[{"position":[0,0,0]}]})
    } else {
        json!({"type":"generator","kind":kind,"settings":settings})
    };
    json!({"id":kind,"label":name(kind),"source":source,
        "schedule":{"type":"repeating","start_tick":0,"end_tick":duration,"interval_ticks":3},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[0.24,0.92,0.84]},"scale":{"const":1.0}}}})
}

pub(super) fn append(layers: &mut Vec<Value>, mut new: Value) -> usize {
    let stem = kind(&new).to_owned();
    let serial = (1..)
        .find(|n| {
            let id = format!("{stem}_{n}");
            !layers.iter().any(|l| {
                l["id"] == id
                    || l["copies"]
                        .as_array()
                        .is_some_and(|c| c.iter().any(|v| v["id"] == id))
            })
        })
        .unwrap();
    new["id"] = json!(format!("{stem}_{serial}"));
    if let Some(copies) = new.get_mut("copies").and_then(Value::as_array_mut) {
        let mut serial = 0;
        for c in copies {
            loop {
                serial += 1;
                let id = format!("link_{serial}");
                if !layers.iter().any(|l| {
                    l["id"] == id
                        || l["copies"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|v| v["id"] == id))
                }) {
                    c["id"] = json!(id);
                    break;
                }
            }
        }
    }
    new["enabled"] = json!(true);
    new["label"] = json!(format!(
        "{} {serial}",
        new["label"].as_str().unwrap_or(name(&stem))
    ));
    layers.push(new);
    layers.len() - 1
}
pub(super) fn list(
    ui: &mut Ui,
    layers: &mut Vec<Value>,
    selected: &mut usize,
    duration: u32,
    tick: u32,
) {
    let selected_id = ui.id().with("selected_layer");
    let mut reveal = ui.data(|d| d.get_temp::<usize>(selected_id)) != Some(*selected);
    let can_add = layers.len() < 128;
    let enabled = layers.iter().filter(|l| l["enabled"] != false).count();
    ui.horizontal(|ui| {
        ui.add_enabled_ui(can_add, |ui| {
            ui.menu_button("+ 添加图层", |ui| {
                if ui.button("彩色尾迹").clicked() {
                    *selected = append(layers, layer("trails", duration));
                    reveal = true;
                    ui.close();
                }
                for (kind, title) in KINDS {
                    if matches!(kind, "box" | "wave" | "points") {
                        ui.separator();
                    }
                    if ui.button(title).clicked() {
                        *selected = append(layers, layer(kind, duration));
                        reveal = true;
                        ui.close();
                    }
                }
            });
            if ui.button("复制").clicked() {
                let copy = layers[*selected].clone();
                *selected = append(layers, copy);
                reveal = true;
            }
        });
        let deletable = layers.len() > 1 && (enabled > 1 || layers[*selected]["enabled"] == false);
        if ui
            .add_enabled(deletable, Button::new("删除"))
            .on_disabled_hover_text("请至少保留一个启用的图层")
            .clicked()
        {
            layers.remove(*selected);
            *selected = (*selected).min(layers.len() - 1);
        }
    });
    ui.add_space(4.);
    egui::ScrollArea::vertical()
        .id_salt("layers")
        .animated(false)
        .max_height(4. * 29. + 3. * ui.spacing().item_spacing.y)
        .show(ui, |ui| {
            for (i, l) in layers.iter_mut().enumerate() {
                let c = Track::Color.value(l, tick);
                let [r, g, b] = std::array::from_fn(|i| (c[i].as_f64().unwrap() * 255.) as u8);
                let mut checked = l["enabled"] != false;
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !checked || enabled > 1,
                            egui::Checkbox::without_text(&mut checked),
                        )
                        .changed()
                    {
                        l["enabled"] = json!(checked);
                    }
                    let label = l["label"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(l["id"].as_str().unwrap());
                    let response = ui.add_sized(
                        [128., 24.],
                        Button::selectable(
                            *selected == i,
                            RichText::new(label).color(Color32::from_rgb(r, g, b)),
                        )
                        .truncate(),
                    );
                    if response.clicked() {
                        *selected = i;
                    }
                    if reveal && *selected == i {
                        response.scroll_to_me(None);
                    }
                    let copies = l
                        .pointer("/modifiers/0/settings/copies/const")
                        .and_then(Value::as_u64)
                        .unwrap_or(1);
                    let title = match kind(l) {
                        "polygon" => "多边形",
                        "prism" => "棱柱",
                        "stroke" => "折线",
                        "burst" if !l["output"]["config"]["scale"].is_null() => "彩色尾迹",
                        k => name(k),
                    };
                    let title = if copies > 1 {
                        format!("{title} ×{copies}")
                    } else {
                        title.to_string()
                    };
                    ui.label(RichText::new(title).size(12.).color(DIM));
                });
            }
        });
    ui.data_mut(|d| d.insert_temp(selected_id, *selected));
    ui.separator();
}
pub(super) fn vector(ui: &mut Ui, title: &str, value: &mut Value, speed: f64) {
    ui.label(RichText::new(title).size(13.).color(DIM));
    components(ui, value, speed);
}
pub(super) fn components(ui: &mut Ui, value: &mut Value, speed: f64) {
    ui.horizontal(|ui| {
        for i in 0..3 {
            let mut n = value[i].as_f64().unwrap();
            if ui
                .add_sized(
                    [72., 24.],
                    egui::DragValue::new(&mut n)
                        .prefix(["X ", "Y ", "Z "][i])
                        .speed(speed)
                        .range(-1e6..=1e6)
                        .max_decimals(4),
                )
                .changed()
            {
                value[i] = json!(n);
            }
        }
    });
}
fn points(ui: &mut Ui, layer: &mut Value, active: &mut usize, tick: u32) {
    let mut replace = layer["output"]["point_color"] == "replace";
    if Track::Color.supports(layer) && ui.checkbox(&mut replace, "优先使用点颜色").changed()
    {
        layer["output"]["point_color"] = json!(if replace { "replace" } else { "ignore" });
    }
    let fallback = Track::Color.value(layer, tick);
    let points = layer["source"]["points"].as_array_mut().unwrap();
    *active = (*active).min(points.len() - 1);
    ui.horizontal(|ui| {
        let mut idx = *active + 1;
        ui.add(
            egui::DragValue::new(&mut idx)
                .range(1..=points.len())
                .prefix("点 "),
        );
        *active = idx - 1;
        ui.label(format!("/ {}", points.len()));
        if ui
            .add_enabled(points.len() < 16384, Button::new("+ 点"))
            .clicked()
        {
            let mut p = points[*active].clone();
            p["position"][0] = json!(p["position"][0].as_f64().unwrap() + 0.5);
            points.push(p);
            *active = points.len() - 1;
        }
        if ui
            .add_enabled(points.len() > 1, Button::new("删点"))
            .clicked()
        {
            points.remove(*active);
            *active = (*active).min(points.len() - 1);
        }
    });
    let p = &mut points[*active];
    vector(ui, "局部坐标", &mut p["position"], 0.02);
    ui.add_enabled_ui(replace, |ui| {
        ui.horizontal(|ui| {
            let mut custom = p.get("color").is_some();
            if ui.checkbox(&mut custom, "独立颜色").changed() {
                if custom {
                    p["color"] = json!([fallback[0], fallback[1], fallback[2], 1]);
                } else {
                    p.as_object_mut().unwrap().remove("color");
                }
            }
            if custom {
                let mut rgb = std::array::from_fn(|i| p["color"][i].as_f64().unwrap() as f32);
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    p["color"] = json!([rgb[0], rgb[1], rgb[2], 1]);
                }
            }
        });
    });
}
fn triple(value: &Value) -> [f64; 3] {
    std::array::from_fn(|i| value[i].as_f64().unwrap())
}
pub(super) fn array(ui: &mut Ui, layer: &mut Value, total: usize) {
    let mut enabled = layer.pointer("/modifiers/0").is_some();
    ui.horizontal(|ui|{
        if ui.checkbox(&mut enabled,"环形阵列与自转").changed(){
            if enabled {
                layer["modifiers"]=json!([{"type":"radial","settings":{"copies":{"const":1},"distance":{"const":0.0},"turns":{"const":0.0},"phase_deg":{"const":0.0}}}]);
            }else{layer.as_object_mut().unwrap().remove("modifiers");}
        }
        ui.colored_label(DIM,format!("本层 {total} 点"));
    });
    if !enabled {
        return;
    }
    let s = &mut layer["modifiers"][0]["settings"];
    super::integer(ui, "总份数", &mut s["copies"]["const"], 256);
    number(
        ui,
        "离心距离",
        &mut s["distance"]["const"],
        -1e6..=1e6,
        0.02,
    );
    number(
        ui,
        "起始角 / 度",
        &mut s["phase_deg"]["const"],
        -1e6..=1e6,
        0.5,
    );
    number(
        ui,
        "圈 / 周期",
        &mut s["turns"]["const"],
        -16384.0..=16384.,
        0.005,
    );
    if s["copies"]["const"].as_u64().unwrap() > 1 && s["distance"]["const"].as_f64() == Some(0.) {
        ui.colored_label(DIM, "中心重合。调大离心距离可分开各份。");
    }
}

pub(super) fn shape(ui: &mut Ui, layer: &mut Value, active: &mut usize, tick: u32) {
    let mut label = layer["label"]
        .as_str()
        .unwrap_or(layer["id"].as_str().unwrap())
        .to_string();
    ui.horizontal(|ui| {
        ui.label(name(kind(layer)));
        if ui
            .add(
                egui::TextEdit::singleline(&mut label)
                    .desired_width(135.)
                    .char_limit(32),
            )
            .changed()
        {
            layer["label"] = json!(label);
        }
    });
    if matches!(
        kind(layer),
        "skeleton" | "trajectory" | "surface" | "surface_stream" | "ink_stroke"
    ) {
        return;
    }
    if kind(layer) == "points" {
        points(ui, layer, active, tick);
        return;
    }
    let kind = kind(layer).to_owned();
    let white = layer["output"]["config"]["scale"].is_null();
    if kind == "spray" {
        let out = &mut layer["output"];
        let mut count = out["count"].get("const").cloned().unwrap_or(json!(1));
        let before = count.clone();
        super::integer(ui, "每团数量", &mut count, i32::MAX as u32);
        if before != count {
            out["count"] = json!({"const":count});
        }
        if count.as_u64().unwrap() > 16384 {
            ui.colored_label(Color32::GOLD, "每团超过单队列容量，可能造成客户端卡顿。");
        }
        let mut speed = out["speed"]["const"].as_f64().unwrap_or(0.);
        ui.horizontal(|ui| {
            ui.label("速度标准差");
            if ui
                .add(
                    egui::DragValue::new(&mut speed)
                        .range(0.0..=1e6)
                        .speed(0.002),
                )
                .changed()
            {
                out["speed"] = json!({"const":speed});
            }
        });
        let mut delta = out["delta"]
            .get("const")
            .cloned()
            .unwrap_or(json!([0, 0, 0]));
        let old = delta.clone();
        vector(ui, "位置标准差  /  方块", &mut delta, 0.01);
        if old != delta {
            out["delta"] = json!({"const":delta});
        }
        ui.colored_label(DIM, "每团只需一条命令，客户端独立随机。");
        return;
    }
    let settings = &mut layer["source"]["settings"];
    if kind == "burst" {
        ui.horizontal(|ui| {
            ui.label("发射区域");
            for (id, title) in [("ellipsoid", "椭球"), ("box", "方盒")] {
                ui.selectable_value(&mut settings["region"]["const"], json!(id), title);
            }
            if ui.button("归零").clicked() {
                settings["extent"]["const"] = json!([0, 0, 0]);
            }
        });
        vector(
            ui,
            "半尺寸  /  全零从中心发射",
            &mut settings["extent"]["const"],
            0.01,
        );
        number(
            ui,
            "锥半角 / 度",
            &mut settings["cone_deg"]["const"],
            0.0..=180.,
            0.5,
        );
        let hi = settings["speed_max"]["const"].as_f64().unwrap();
        number(
            ui,
            "最低速度",
            &mut settings["speed_min"]["const"],
            0.0..=hi,
            0.003,
        );
        let lo = settings["speed_min"]["const"].as_f64().unwrap();
        number(
            ui,
            "最高速度",
            &mut settings["speed_max"]["const"],
            lo..=100.,
            0.003,
        );
        if white {
            ui.colored_label(DIM, "180° 全方向，0° 沿局部 Y 轴。速度单位为格 / tick。");
        } else {
            let mut g = settings["gravity"]
                .get("const")
                .cloned()
                .unwrap_or(json!(0.));
            let old = g.clone();
            number(ui, "下落加速度", &mut g, -10.0..=10., 0.0002);
            if g != old {
                settings["gravity"] = json!({"const":g});
            }
            ui.colored_label(DIM, "从首 tick 起沿抛物线逐帧发射粉尘。");
        }
    }
    if matches!(kind.as_str(), "prism" | "polygon") {
        let mut sides = settings["sides"]["const"].as_u64().unwrap();
        ui.horizontal(|ui| {
            ui.add_sized([98., 24.], egui::Label::new("边数"));
            if ui
                .add(egui::DragValue::new(&mut sides).range(3..=128))
                .changed()
            {
                settings["sides"]["const"] = json!(sides);
            }
        });
        if kind == "polygon" {
            let mut step = settings["step"]["const"].as_u64().unwrap();
            ui.horizontal(|ui| {
                ui.add_sized([98., 24.], egui::Label::new("连接跨步"));
                ui.add(egui::DragValue::new(&mut step).range(1..=(sides - 1) / 2));
            });
            settings["step"]["const"] = json!(step.clamp(1, (sides - 1) / 2));
            ui.horizontal(|ui| {
                for (s, k, label) in [(5, 2, "五芒星"), (6, 2, "六芒星"), (8, 3, "八芒星")]
                {
                    if ui.small_button(label).clicked() {
                        settings["sides"]["const"] = json!(s);
                        settings["step"]["const"] = json!(k);
                    }
                }
            });
        } else {
            number(
                ui,
                "高度比",
                &mut settings["height_ratio"]["const"],
                0.01..=1000.,
                0.02,
            );
            number(
                ui,
                "顶面半径比",
                &mut settings["top_ratio"]["const"],
                0.0..=1000.,
                0.02,
            );
            ui.horizontal(|ui| {
                for (label, t) in [("棱柱", 1.), ("棱台", 0.5), ("棱锥", 0.)] {
                    if ui.small_button(label).clicked() {
                        settings["top_ratio"]["const"] = json!(t);
                    }
                }
            });
        }
    }
    if kind == "stroke" {
        let mut closed = settings["closed"]["const"].as_bool().unwrap();
        if ui.checkbox(&mut closed, "闭合轮廓").changed() {
            settings["closed"]["const"] = json!(closed);
        }
        let verts = settings["vertices"]["const"].as_array_mut().unwrap();
        *active = (*active).min(verts.len() - 1);
        ui.horizontal(|ui| {
            let mut i = *active + 1;
            ui.add(
                egui::DragValue::new(&mut i)
                    .range(1..=verts.len())
                    .prefix("顶点 "),
            );
            *active = i - 1;
            if ui
                .add_enabled(verts.len() < 4096, Button::new("插点"))
                .clicked()
            {
                let a = &verts[*active];
                let next = (*active + 1) % verts.len();
                let mut p = triple(a);
                if !closed && next == 0 {
                    p[0] += 0.5;
                } else {
                    for (d, b) in p.iter_mut().zip(triple(&verts[next])) {
                        *d = (*d + b) * 0.5;
                    }
                }
                *active += 1;
                verts.insert(*active, json!(p));
            }
            if ui
                .add_enabled(
                    verts.len() > if closed { 3 } else { 2 },
                    Button::new("删点"),
                )
                .clicked()
            {
                verts.remove(*active);
                *active = (*active).min(verts.len() - 1);
            }
        });
        components(ui, &mut verts[*active], 0.02);
    }
    let min = minimum(&kind, settings);
    let mut n = settings["count"]["const"].as_u64().unwrap() as u32;
    if n < min {
        n = min;
        settings["count"]["const"] = json!(n);
    }
    ui.horizontal(|ui| {
        ui.add_sized([98., 24.], egui::Label::new("发射点数"));
        if ui
            .add_sized([100., 24.], egui::DragValue::new(&mut n).range(min..=16384))
            .changed()
        {
            settings["count"]["const"] = json!(n);
        }
    });
    if settings.get("height").is_some() {
        number(
            ui,
            if kind == "wave" { "振幅" } else { "高度" },
            &mut settings["height"]["const"],
            -1000.0..=1000.,
            0.02,
        );
        number(
            ui,
            "圈数",
            &mut settings["turns"]["const"],
            -1000.0..=1000.,
            0.01,
        );
    }
    for (key, label) in [
        ("start", "起点"),
        ("control1", "控制点 1"),
        ("control2", "控制点 2"),
        ("end", "终点"),
    ] {
        if let Some(v) = settings.get_mut(key) {
            vector(ui, label, &mut v["const"], 0.02);
        }
    }
    if settings.get("control1").is_some() {
        section(ui, "曲线按局部弧长近似均匀采样");
    }
}

fn minimum(kind: &str, settings: &Value) -> u32 {
    match kind {
        "ring" | "sphere" | "disc" => 3,
        "box" => 8,
        "octahedron" => 6,
        "random_cloud" | "burst" => 1,
        "polygon" => settings["sides"]["const"].as_u64().unwrap() as u32,
        "prism" => {
            let n = settings["sides"]["const"].as_u64().unwrap() as u32;
            n + if settings["top_ratio"]["const"].as_f64() == Some(0.) {
                1
            } else {
                n
            }
        }
        "stroke" => settings["vertices"]["const"].as_array().unwrap().len() as u32,
        _ => 2,
    }
}

/// Only resample procedural geometry. Explicit points can contain unique colors and topology.
pub(super) fn density(doc: &mut Value, finer: bool) {
    for i in 0..doc["emitters"].as_array().unwrap().len() {
        if !super::Node::Layer(i).visible(doc) {
            continue;
        }
        let layer = &mut doc["emitters"][i];
        if kind(layer) == "ink_stroke" {
            super::pen::density(layer, finer);
            continue;
        }
        if kind(layer) == "skeleton" {
            continue;
        }
        if kind(layer) == "trajectory" {
            let s = &mut layer["source"]["settings"];
            let old = s["spacing"]
                .as_f64()
                .unwrap_or_else(|| mcfx::effect::trajectory::Settings::default().spacing);
            s["spacing"] = json!((old * if finer { 0.8 } else { 1.25 }).clamp(0.01, 8.));
            continue;
        }
        if kind(layer) == "surface" {
            let copies = layer
                .pointer("/modifiers/0/settings/copies/const")
                .and_then(Value::as_u64)
                .unwrap_or(1) as usize;
            let mut s = super::sculpt::settings(layer);
            if !s.keys.iter().any(|k| !k.offsets.is_empty()) {
                s.count = if finer {
                    (s.count * 2).min(4096).min(16384 / copies)
                } else {
                    s.count.div_ceil(2)
                };
                layer["source"]["settings"] = json!(s);
            }
            continue;
        }
        if matches!(kind(layer), "points" | "spray" | "surface_stream") {
            continue;
        }
        let source = &layer["source"];
        let settings = &source["settings"];
        let n = settings["count"]["const"].as_u64().unwrap() as u32;
        let min = minimum(kind(layer), settings);
        let copies = layer
            .pointer("/modifiers/0/settings/copies/const")
            .and_then(Value::as_u64)
            .unwrap_or(1) as u32;
        let count = if finer {
            (2 * n).min(16384 / copies)
        } else {
            n.div_ceil(2).max(min)
        };
        layer["source"]["settings"]["count"]["const"] = json!(count);
    }
}
