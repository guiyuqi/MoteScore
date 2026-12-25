use super::*;
pub(super) const OPS: [(&str, &str, f64); 14] = [
    ("glide", "直飞", 0.),
    ("accelerate", "加减速", 0.01),
    ("gravity", "重力", 0.008),
    ("drag", "阻力", 0.1),
    ("spin", "转向", 12.),
    ("spiral", "螺旋", 9.),
    ("float", "漂浮", 0.012),
    ("attract", "吸引", 0.01),
    ("orbit", "环绕目标", 8.),
    ("guide", "跟随路径", 1.),
    ("wait", "停留", 0.),
    ("color", "变色", 0.),
    ("size", "缩放", 0.35),
    ("fade", "淡出", 0.9),
];
#[derive(Clone, Copy)]
struct Step(usize);
impl Studio {
    pub(in crate::studio::streams) fn behaviors(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 1.;
            ui.spacing_mut().button_padding.x = 2.;
            for (i, label) in ["编排", "调试", "资产", "节奏", "编队", "事件"]
                .iter()
                .enumerate()
            {
                if super::super::assembly::hit(
                    ui.selectable_value(&mut self.channels.detail, i, *label),
                    label,
                ) && i >= 3
                {
                    if i == 3 {
                        self.open_tempo();
                    }
                    if let Some(items) =
                        self.doc["emitters"][self.selected]["emission"]["behaviors"].as_array()
                        && items
                            .get(self.channels.behavior)
                            .is_none_or(|b| b["kind"] != "guide")
                        && let Some(index) = items
                            .iter()
                            .position(|b| b["kind"] == "guide" && b["enabled"] != false)
                    {
                        self.channels.behavior = index;
                    }
                }
            }
        });
        if self.channels.detail == 5 {
            self.events_panel(ui);
            return;
        }
        if self.channels.detail == 4 {
            self.formation_panel(ui);
            return;
        }
        if self.channels.detail == 3 {
            self.tempo_panel(ui);
            return;
        }
        if self.channels.detail == 2 {
            self.asset_panel(ui);
            return;
        }
        if self.channels.detail == 1 && self.motion_open() {
            self.probe_panel(ui);
            return;
        }
        self.arc_tools(ui);
        let p = &mut self.doc["emitters"][self.selected]["emission"];
        if p["mode"] == "native" {
            ui.colored_label(Color32::GOLD, "原版粒子脱离后由游戏控制。");
            if button(ui, "切换到轨迹") {
                p["mode"] = json!("trail");
            }
            return;
        }
        if p["mode"] == "hybrid" {
            ui.label("只作用于烘焙轨迹。");
        }
        let last = p["trail_ticks"].as_u64().unwrap() - 1;
        let simple = p["life"].is_null();
        let mut new = None;
        ui.menu_button("+ 添加行为", |ui| {
            for (kind, name, k) in OPS {
                if ui.button(name).clicked() {
                    let mut b = json!({"kind":kind,"start":0,"end":last,"strength":k});
                    if kind == "color" {
                        b["color"] = json!([1., 0.5, 0.12]);
                    }
                    if matches!(kind, "guide" | "attract" | "orbit") {
                        b["target"] = json!([0., 2., 0.]);
                    }
                    if kind == "guide" {
                        b["percent"] = json!(true);
                        b["end"] = json!(100);
                        b["control"] = json!([1., 1., 0.]);
                    }
                    new = Some(b);
                    ui.close();
                }
            }
        });
        if let Some(b) = new {
            if !p["behaviors"].is_array() {
                p["behaviors"] = json!([]);
            }
            let items = p["behaviors"].as_array_mut().unwrap();
            self.channels.behavior = items.len();
            items.push(b);
        }
        let Some(items) = p
            .get_mut("behaviors")
            .and_then(Value::as_array_mut)
            .filter(|v| !v.is_empty())
        else {
            ui.label("从脱离时计龄。可将多个行为按顺序叠加。");
            return;
        };
        let index = &mut self.channels.behavior;
        *index = (*index).min(items.len() - 1);
        let mut shift = None;
        for (i, b) in items.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    let mut on = b["enabled"] != false;
                    if ui.checkbox(&mut on, "").changed() {
                        b["enabled"] = json!(on);
                    }
                    let title = OPS.iter().find(|x| b["kind"] == x.0).unwrap().1;
                    let r = ui.add(
                        egui::Button::selectable(
                            *index == i,
                            format!(
                                "{}  {}–{}{}",
                                title,
                                b["start"],
                                b["end"],
                                if b["percent"] == true { "%" } else { " t" }
                            ),
                        )
                        .sense(egui::Sense::click_and_drag()),
                    );
                    if r.clicked() {
                        *index = i;
                    }
                    r.dnd_set_drag_payload(Step(i));
                    if let Some(k) = r.dnd_release_payload::<Step>() {
                        shift = Some((k.0, i));
                    }
                })
            });
        }
        let mut delete = false;
        ui.horizontal(|ui| {
            if ui.small_button("上移").clicked() && *index > 0 {
                shift = Some((*index, *index - 1));
            }
            if ui.small_button("下移").clicked() && *index + 1 < items.len() {
                shift = Some((*index, *index + 1));
            }
            delete = ui.small_button("移除行为").clicked();
        });
        if delete {
            items.remove(*index);
            return;
        }
        if let Some((from, to)) = shift
            && from < items.len()
        {
            let b = items.remove(from);
            items.insert(to, b);
            *index = to;
        }
        let b = &mut items[*index];
        let mut start = b["start"].as_u64().unwrap();
        let mut end = b["end"].as_u64().unwrap();
        let mut pct = b["percent"] == true;
        ui.horizontal(|ui| {
            let before = pct;
            ui.selectable_value(&mut pct, false, "固定刻");
            ui.selectable_value(&mut pct, true, "寿命比例");
            if before != pct {
                let map = |v: u64| {
                    if pct {
                        ((100 * v + last / 2) / last.max(1)).min(100)
                    } else {
                        (last * v + 50) / 100
                    }
                };
                start = map(start);
                end = map(end);
                b["percent"] = json!(pct);
                b["start"] = json!(start);
                b["end"] = json!(end);
            }
        });
        let limit = if pct { 100 } else { 79 };
        ui.horizontal(|ui| {
            ui.label(if pct { "占比" } else { "年龄" });
            if ui
                .add(egui::DragValue::new(&mut start).range(0..=end))
                .changed()
            {
                b["start"] = json!(start);
            }
            ui.label("至");
            if ui
                .add(egui::DragValue::new(&mut end).range(start..=limit))
                .changed()
            {
                b["end"] = json!(end);
            }
        });
        if !pct && end > last && start <= last {
            ui.colored_label(Color32::GOLD, "行为超出最长寿命，可改用寿命比例。");
        }
        if !pct && start > last && simple {
            ui.colored_label(Color32::GOLD, "起点超出轨迹寿命");
        }
        let kind = b["kind"].as_str().unwrap().to_owned();
        if kind == "color" {
            let mut rgb = serde_json::from_value(b["color"].clone()).unwrap_or([0.; 3]);
            if ui.color_edit_button_rgb(&mut rgb).changed() {
                b["color"] = json!(rgb);
            }
        } else if !matches!(kind.as_str(), "glide" | "wait") {
            let range = match kind.as_str() {
                "spin" | "spiral" | "orbit" => -360.0..=360.,
                "guide" | "drag" | "fade" => 0.0..=1.,
                "size" => 0.01..=4.,
                _ => -10.0..=10.,
            };
            let mut v = b["strength"].as_f64().unwrap_or(0.);
            ui.horizontal(|ui| {
                ui.label("强度");
                if ui
                    .add(
                        egui::DragValue::new(&mut v)
                            .speed(if range.end() > &10. { 0.5 } else { 0.001 })
                            .range(range),
                    )
                    .changed()
                {
                    b["strength"] = json!(v);
                }
            });
        }
        let mut variation = b["variation"].as_f64().unwrap_or_default();
        if ui
            .add(egui::Slider::new(&mut variation, 0.0..=1.).text("随机量"))
            .changed()
        {
            b["variation"] = json!(variation);
        }
        let mut shared = b["shared"] == true;
        if kind == "guide" {
            ui.horizontal(|ui| {
                let old = shared;
                ui.selectable_value(&mut shared, false, "相对路径");
                ui.selectable_value(&mut shared, true, "共同路径");
                if old != shared {
                    b["shared"] = json!(shared);
                }
            });
            let mut width = b["width"].as_f64().unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label("散开半径");
                if ui
                    .add(
                        egui::DragValue::new(&mut width)
                            .range(0.0..=1000.)
                            .speed(0.01),
                    )
                    .changed()
                {
                    b["width"] = json!(width);
                }
            });
            let n = b["via"].as_array().map_or(0, Vec::len);
            let grip = &mut self.channels.grip;
            *grip = (*grip).min(n + 1);
            ui.horizontal(|ui| {
                if n < 16 && ui.small_button("加控制点").clicked() {
                    let from = if n == 0 {
                        &b["control"]
                    } else {
                        &b["via"][n - 1]
                    };
                    let p: [f64; 3] = std::array::from_fn(|i| {
                        (from[i].as_f64().unwrap_or(0.) + b["target"][i].as_f64().unwrap_or(0.))
                            * 0.5
                    });
                    if n == 0 {
                        b["via"] = json!([])
                    }
                    b["via"].as_array_mut().unwrap().push(json!(p));
                    *grip = n + 1;
                } else if n > 0 && ui.small_button("删控制点").clicked() {
                    let i = (*grip).clamp(1, n) - 1;
                    b["via"].as_array_mut().unwrap().remove(i);
                    *grip = i;
                }
            });
            ui.colored_label(DIM, "双击路径加点 · 末点为目标");
        }
        if kind == "guide"
            && let Some(points) = b.get_mut("via").and_then(Value::as_array_mut)
            && !points.is_empty()
        {
            let i = self.channels.grip.saturating_sub(1).min(points.len() - 1);
            ui.label(format!("中间控制点 {} / {}", i + 1, points.len()));
            ui.horizontal(|ui| {
                for (j, x) in points[i].as_array_mut().unwrap().iter_mut().enumerate() {
                    let mut n = x.as_f64().unwrap();
                    if ui
                        .add(
                            egui::DragValue::new(&mut n)
                                .speed(0.02)
                                .prefix(["X ", "Y ", "Z "][j]),
                        )
                        .changed()
                    {
                        *x = json!(n);
                    }
                }
            });
        }
        for (key, title) in [
            (
                "control",
                if shared {
                    "控制点"
                } else {
                    "控制点偏移"
                },
            ),
            (
                "target",
                if kind == "guide" {
                    if shared {
                        "共同终点"
                    } else {
                        "终点偏移"
                    }
                } else {
                    if kind == "orbit" {
                        "环绕中心"
                    } else {
                        "吸引点"
                    }
                },
            ),
        ] {
            if kind == "guide" || (key == "target" && matches!(kind.as_str(), "attract" | "orbit"))
            {
                let mut v: [f64; 3] = serde_json::from_value(b[key].clone()).unwrap_or_default();
                ui.label(title);
                ui.horizontal(|ui| {
                    for (i, x) in v.iter_mut().enumerate() {
                        if ui
                            .add(
                                egui::DragValue::new(x)
                                    .speed(0.02)
                                    .prefix(["X ", "Y ", "Z "][i]),
                            )
                            .changed()
                        {
                            if !b[key].is_array() {
                                b[key] = json!([0., 0., 0.]);
                            }
                            b[key][i] = json!(x);
                        }
                    }
                });
            }
        }
    }
}
