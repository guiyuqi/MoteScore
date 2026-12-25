//! Instance-local inks use the source's layer IDs. Only names that still
//! exist in the edited child survive a source replacement.
use super::*;
use crate::studio::trajectory::tint;
use std::collections::BTreeSet;

const ROLES: [(&str, &str); 6] = [
    ("auto", "沿用源层"),
    ("main", "主体"),
    ("edge", "轮廓"),
    ("spark", "高光"),
    ("after", "余辉"),
    ("impact", "点睛"),
];
pub(in crate::studio) fn replace_source(c: &mut Value, src: Value) {
    let ids: BTreeSet<_> = src["emitters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["id"].as_str())
        .collect();
    if let Some(rows) = c.pointer_mut("/look/layers").and_then(Value::as_array_mut) {
        rows.retain(|a| a["source"].as_str().is_some_and(|s| ids.contains(s)));
    }
    c["source"] = src;
}
#[derive(Default)]
pub(in crate::studio) struct Brush {
    pub enabled: bool,
    pub role: usize,
    pub soft: bool,
    pub stroke: Option<BTreeSet<usize>>,
    pub layer: usize,
}
fn assignment(c: &mut Value, index: usize) -> Option<&mut Value> {
    let id = c["source"]["emitters"][index]["id"].as_str()?.to_owned();
    if !c["look"]["layers"].is_array() {
        c["look"]["layers"] = json!([]);
    }
    let rows = c["look"]["layers"].as_array_mut()?;
    let i = rows
        .iter()
        .position(|v| v["source"] == id)
        .unwrap_or_else(|| {
            rows.push(json!({"source":id,"role":"auto","weight":0.5}));
            rows.len() - 1
        });
    rows.get_mut(i)
}
pub(in crate::studio) fn stroke(c: &mut Value, brush: &mut Brush, ids: BTreeSet<usize>) {
    for index in ids {
        if let Some(row) = assignment(c, index) {
            brush.layer = index;
            row["weight"] = json!(if brush.soft { 0.2 } else { 1.0 });
            if brush.role > 0 {
                row["role"] = json!(ROLES[brush.role].0);
            }
        }
    }
}
fn rgb(ui: &mut Ui, obj: &mut Value, key: &str) {
    let mut color = serde_json::from_value(obj[key].clone()).unwrap_or([1.; 3]);
    let prev = color;
    tint(ui, &mut color);
    if color != prev {
        obj[key] = json!(color);
    }
}
pub(in crate::studio) fn layer(ui: &mut Ui, r: &mut Value) {
    ui.collapsing("图层外观 · 乘色与颗粒", |ui| {
        ui.horizontal(|ui| {
            if r["finish"].is_object() {
                ui.label("乘色");
                rgb(ui, &mut r["finish"], "tint");
                scalar(ui, &mut r["finish"], "grain", "颗粒 × ", 1., 0.05, 8.);
                if button(ui, "还原") {
                    r.as_object_mut().unwrap().remove("finish");
                }
            } else if button(ui, "启用图层外观") {
                r["finish"] = json!({});
            }
        });
        ui.small("只影响本层可着色的粒子。颗粒倍率仅用于彩尘，保留原动画。");
    });
}
pub(super) fn inspector(ui: &mut Ui, r: &mut Value, edit: &mut Editor, saved: usize) {
    if !r["pattern"].is_object() {
        ui.label("先在「子图案」中选择造型。");
        if button(ui, "选择造型") {
            edit.part = 3;
        }
        return;
    }
    let c = &mut r["pattern"];
    let moving = c["motion"].is_object();
    let brush = &mut edit.brush;
    ui.horizontal(|ui| {
        scalar(ui, c, "scale", "造型 × ", 1., 0.001, 1000.);
        if c["look"].is_object() {
            scalar(ui, &mut c["look"], "grain", "颗粒 × ", 1., 0.05, 8.);
        }
    });
    if !c["look"].is_object() {
        ui.small("放大造型会拉开点间距。启用外观后可单独缩小颗粒，给不同部位上色。");
        if button(ui, "启用分层外观") {
            c["look"] = json!({});
        }
        return;
    }
    let look = &mut c["look"];
    if moving {
        ui.horizontal(|ui| {
            check(ui, look, "smart", "智能余辉", false);
            ui.colored_label(MINT, format!("此规则省 {saved} 点"));
        });
        if look["smart"] == true {
            ui.horizontal(|ui| {
                scalar(ui, look, "travel", "间距 / 格 ", 0.32, 0.005, 16.);
                number(ui, look, "max_gap", "补绘 / 刻 ", 3, 1, 20);
            });
            ui.small("慢行复用余辉。未分层时自动保护每帧外沿，急转与首尾刻补绘。");
        }
    } else {
        ui.small("「实例」开启运动后可用智能余辉。");
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        hit(ui.toggle_value(&mut brush.enabled, "轮廓笔"), "轮廓笔");
        if brush.enabled {
            ui.selectable_value(&mut brush.soft, false, "保护");
            ui.selectable_value(&mut brush.soft, true, "稀疏");
        }
    });
    if brush.enabled {
        ui.horizontal(|ui| {
            ui.label("同时着色");
            egui::ComboBox::from_id_salt("brush-ink")
                .selected_text(if brush.role == 0 {
                    "不改色"
                } else {
                    ROLES[brush.role].1
                })
                .show_ui(ui, |ui| {
                    for (i, (_, name)) in ROLES.into_iter().enumerate() {
                        ui.selectable_value(
                            &mut brush.role,
                            i,
                            if i == 0 { "不改色" } else { name },
                        );
                    }
                });
        });
        ui.small("左键划过圆点，松开应用到同源层的所有副本。Esc 取消。");
    }
    let layers = c["source"]["emitters"].as_array().unwrap();
    if layers.is_empty() {
        return;
    }
    brush.layer = brush.layer.min(layers.len() - 1);
    let name = |e: &Value| {
        e["label"]
            .as_str()
            .or_else(|| e["id"].as_str())
            .unwrap_or("源层")
            .to_owned()
    };
    ui.horizontal(|ui| {
        ui.label("源层");
        egui::ComboBox::from_id_salt("mark")
            .selected_text(name(&layers[brush.layer]))
            .show_ui(ui, |ui| {
                for (i, e) in layers.iter().enumerate() {
                    ui.selectable_value(&mut brush.layer, i, name(e));
                }
            });
    });
    let id = &layers[brush.layer]["id"];
    let row = c["look"]["layers"]
        .as_array()
        .and_then(|a| a.iter().find(|e| e["source"] == *id));
    let old = row
        .map(|v| v["role"].as_str().unwrap_or("auto"))
        .unwrap_or("auto");
    let mut role = ROLES.iter().position(|s| s.0 == old).unwrap_or(0);
    let mut weight = row.and_then(|v| v["weight"].as_f64()).unwrap_or(0.5);
    let prev = (role, weight);
    ui.horizontal_wrapped(|ui| {
        for (i, (_, label)) in ROLES.into_iter().enumerate() {
            ui.selectable_value(&mut role, i, label);
        }
    });
    ui.add(
        egui::Slider::new(&mut weight, 0.0..=1.)
            .text("保护权重")
            .fixed_decimals(2),
    );
    if prev != (role, weight)
        && let Some(a) = assignment(c, brush.layer)
    {
        a["role"] = json!(ROLES[role].0);
        a["weight"] = json!(weight);
    }
    ui.small("≥ 0.90 锁定轮廓。源图案已保护的点始终保留。");
    ui.separator();
    ui.label("分层配色　·　混色 / 颗粒");
    let look = &mut c["look"];
    for (key, label) in &ROLES[1..] {
        ui.push_id(key, |ui| {
            ui.horizontal(|ui| {
                ui.label(*label);
                let i = look["inks"]
                    .as_array()
                    .and_then(|a| a.iter().position(|e| e["role"] == *key));
                if let Some(i) = i {
                    let ink = &mut look["inks"][i];
                    rgb(ui, ink, "color");
                    scalar(ui, ink, "mix", "", 1., 0., 1.);
                    scalar(ui, ink, "grain", "× ", 1., 0.05, 8.);
                    if ui.small_button("还原").clicked() {
                        look["inks"].as_array_mut().unwrap().remove(i);
                    }
                } else if ui.small_button("＋ 配色").clicked() {
                    if !look["inks"].is_array() {
                        look["inks"] = json!([]);
                    }
                    look["inks"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"role":key,"color":[1.,1.,1.],"grain":1.,"mix":1.}));
                }
            })
        });
    }
    ui.small("F6 可单看当刻、余辉与轮廓。");
    if button(ui, "移除分层外观") {
        c.as_object_mut().unwrap().remove("look");
        *brush = Brush::default();
    }
}
