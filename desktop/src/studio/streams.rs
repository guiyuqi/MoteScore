//! A linked emitter is a normal timeline row with a reference to a material.
//! No mesh or animation data is copied into a second layer.
mod behavior;
mod debug;
pub(super) mod events;
mod formation;
mod lane;
mod lantern;
mod library;
mod painting;
mod tempo;
use super::{DIM, MINT, Node, Studio, Tab, assembly::button, emission_ui, layers};
use eframe::egui::{self, Color32, Ui};
use mcfx::effect::Effect;
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct Panel {
    pub(super) page: usize,
    pub(super) behavior: usize,
    pub(super) grip: usize,
    drag: Option<lane::Gesture>,
    pub(super) pinned: Option<(String, u32, usize)>,
    pub(super) isolate: bool,
    lesson: bool,
    presets: bool,
    formation_lessons: bool,
    pub(super) events: events::Editor,
    pub(super) formation: formation::Settings,
    rhythm: tempo::Editor,
    detail: usize,
    key: usize,
    library: library::Picker,
    brush: painting::Brush,
}
#[derive(Clone, Copy)]
struct Reorder(usize);
fn parent(l: &Value) -> Option<&str> {
    (l["source"]["kind"] == "surface_stream")
        .then(|| l["source"]["settings"]["parent"].as_str())
        .flatten()
}
fn layer(id: &str, duration: u32, name: &str, coat: Option<usize>) -> Value {
    let mut layer = layers::layer("ring", duration);
    layer["source"] = json!({"type":"generator","kind":"surface_stream","settings":{"parent":id}});
    layer["label"] = json!(name);
    layer["schedule"]["interval_ticks"] = json!(1);
    let mut p = emission_ui::defaults();
    p["mode"] = json!("trail");
    p["draw_source"] = json!(false);
    p["timing"] = json!("stream");
    p["surface"] = json!({"source":"tip","threshold":0.36,"trigger":"steady","own_color":true,
        "continuous":true,"priority":1,"inherit":0.55,"hold":1,"density":[],"marks":[],"quota":18,"budget":0,"flip":false});
    p["direction"] = json!("edge");
    p["gravity"] = json!(0.);
    p["cone_deg"] = json!({"const":32.});
    p["variation"] = json!(0.32);
    p["rate"] = json!({"const":1});
    p["interval"] = json!(2);
    p["speed"] = json!({"const":0.092});
    p["trail_ticks"] = json!(24);
    p["drag"] = json!(0.036);
    let (color, size) = match name {
        "掠光" | "星屑" => {
            if let Some(slot) = coat {
                p["surface"]["source"] = json!("paint");
                p["surface"]["slot"] = json!(slot);
                p["surface"]["trigger"] = json!("pass");
            }
            p["surface"]["priority"] = json!(2);
            p["surface"]["quota"] = json!(24);
            p["direction"] = json!("outward");
            p["interval"] = json!(1);
            p["trail_ticks"] = json!(20);
            p["behaviors"] = json!([
                {"kind":"drag","strength":0.14,"start":4,"end":10},
                {"kind":"float","strength":0.012,"start":6,"end":18},
                {"kind":"color","color":[1.,0.42,0.06],"start":4,"end":16},
                {"kind":"fade","strength":0.84,"start":12,"end":19}]);
            if name == "星屑" {
                p["speed"] = json!({"const":0.067});
                p["behaviors"][2]["color"] = json!([0.48, 0.18, 1.]);
                p["behaviors"][0] = json!({"kind":"spin","strength":11.,"start":1,"end":9});
                (json!([0.65, 1., 1.]), 0.53)
            } else {
                (json!([1., 0.94, 0.24]), 0.64)
            }
        }
        "萤点" | "星尘" => {
            p["delay"] = json!(55.min(duration - 1));
            p["surface"]["priority"] = json!(0);
            p["surface"]["quota"] = json!(10);
            p["interval"] = json!(if name == "星尘" { 4 } else { 3 });
            p["speed"] = json!({"const":0.11});
            p["behaviors"] = json!([
                {"kind":"gravity","strength":-0.0025,"start":2,"end":18},
                {"kind":"float","strength":0.017,"start":3,"end":22},
                {"kind":"size","strength":0.67,"start":0,"end":9},
                {"kind":"fade","strength":0.9,"start":11,"end":23}]);
            if name == "星尘" {
                (json!([1., 0.68, 0.21]), 0.38)
            } else {
                (json!([0.9, 1., 0.16]), 0.42)
            }
        }
        _ => (json!([1., 0.74, 0.28]), 0.52),
    };
    if name == "新发射器" {
        p["surface"]["source"] = json!("face");
    }
    layer["output"]["config"] = json!({"color":{"const":color},"scale":{"const":size}});
    layer["emission"] = p;
    layer
}
impl Studio {
    pub(super) fn material_index(&self, i: usize) -> Option<usize> {
        let layers = self.doc["emitters"].as_array()?;
        let l = layers.get(i)?;
        if l["source"]["kind"] == "surface" {
            Some(i)
        } else {
            let id = parent(l)?;
            layers.iter().position(|l| l["id"] == id)
        }
    }
    fn add_stream(&mut self, root: usize, name: &str, copy: bool) {
        let d = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let l = &self.doc["emitters"][root];
        let coat = l["source"]["settings"]["paint"].as_array().and_then(|a| {
            a.iter()
                .rposition(|p| p["flow"].is_object() && p["visible"] != false)
        });
        let mut next = layer(l["id"].as_str().unwrap(), d, name, coat);
        if copy {
            let from = &self.doc["emitters"][self.selected];
            next["emission"] = from["emission"].clone();
            next["output"] = from["output"].clone();
            next["schedule"] = from["schedule"].clone();
            for key in ["density", "reveal", "reveal_mode"] {
                if let Some(v) = from.get(key) {
                    next[key] = v.clone();
                }
            }
            next["label"] = json!(format!(
                "{} 副本",
                from["label"].as_str().unwrap_or("发射器")
            ));
            next["emission"]["draw_source"] = json!(false);
            next["emission"]["surface"]["solo"] = json!(false);
            next["emission"]["enabled"] = json!(true);
        }
        let index = layers::append(self.doc["emitters"].as_array_mut().unwrap(), next);
        self.finish_edit();
        if !self.doc["emitters"][index].is_null() {
            self.open_source(index);
            self.channels.page = 0;
        }
    }
    fn remove_stream(&mut self, root: usize) {
        if root == self.selected {
            return;
        }
        let old = self.selected;
        self.doc["emitters"].as_array_mut().unwrap().remove(old);
        super::focus::prune_layers(&mut self.doc);
        self.focus_node(Node::Layer(if root > old { root - 1 } else { root }));
        self.finish_edit();
        self.channels = Panel::default();
    }
    fn reserve_streams(&mut self, root: usize) {
        let mut base = self.doc.clone();
        let id = self.doc["emitters"][root]["id"].as_str().unwrap();
        let related = |l: &Value| {
            parent(l) == Some(id) && l["enabled"] != false && l["emission"]["enabled"] == true
        };
        for l in base["emitters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter(|l| related(l))
        {
            if l["emission"]["surface"]["budget"].as_u64().unwrap_or(0) > 0 {
                self.message = "本组已设上限。再次分配前请先恢复原始点数并清除本组上限。".into();
                return;
            }
            l["enabled"] = json!(false);
        }
        let parse = |doc: &Value| Effect::parse(&serde_json::to_vec(doc).unwrap());
        let Ok(base) = parse(&base) else { return };
        let limit = base.counts.peak.min(16384);
        let mut next = self.doc.clone();
        // Measure the simultaneous extra cost with the shared cap lifted. This
        // also handles animated rates, overlapping release tails and hybrids.
        for l in next["emitters"].as_array_mut().unwrap() {
            if l["emission"]["surface"].is_object() {
                l["emission"]["surface"]["budget"] = json!(0);
            }
        }
        let Ok(demand) = parse(&next) else {
            self.message = "无上限时需求超出工程保护范围，请先调低独立配额".into();
            return;
        };
        let mut next = self.doc.clone();
        let l = &mut next["emitters"][root];
        let copies = 1 + l["copies"].as_array().map_or(0, Vec::len);
        let n = demand.counts.peak.saturating_sub(limit);
        let reserve = n.div_ceil(copies);
        let count = &mut l["source"]["settings"]["count"];
        *count = json!(count.as_u64().unwrap().saturating_sub(reserve as u64));
        for l in next["emitters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter(|l| related(l))
        {
            l["emission"]["surface"]["budget"] = json!(limit);
        }
        if let Err(e) = parse(&next) {
            self.message = format!("无法预留，已保护原曲面 · {e:#}");
            return;
        }
        self.doc = next;
        self.finish_edit();
        self.message = format!("每片预留 {reserve} 点 · 峰值上限 {limit} · Ctrl+Z 撤销");
    }
    pub(super) fn stream_shortcuts(&mut self, ctx: &egui::Context) {
        let Some(root) = self.material_index(self.selected) else {
            return;
        };
        if self.tab != Tab::Emit || self.motion_open() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D))
            && self.doc["emitters"][self.selected]["emission"]["surface"].is_object()
        {
            self.add_stream(root, "新发射器", true);
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)) {
            self.remove_stream(root);
        } else if ctx.input(|i| i.key_pressed(egui::Key::F)) {
            self.locate_emission();
            if let Some((p, _)) = self.effect.surface_handle(
                self.doc["emitters"][self.selected]["id"].as_str().unwrap(),
                self.tick,
            ) {
                self.camera.target = p.map(|x| x as f32);
            }
        }
    }
    pub(super) fn stream_panel(&mut self, ctx: &egui::Context) {
        if self.tab != Tab::Emit {
            return;
        }
        let Some(root) = self.material_index(self.selected) else {
            if self.emitter_active() {
                egui::SidePanel::left("free_motion")
                    .exact_width(238.)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.add_space(8.);
                        ui.heading("粒子运动");
                        if self.parent.is_none() {
                            ui.horizontal(|ui| {
                                if button(ui, "保存副本") {
                                    self.save_button(true)
                                }
                                if super::assembly::hit(
                                    ui.add_enabled(
                                        self.exporting.is_none(),
                                        egui::Button::new("导出数据包"),
                                    ),
                                    "导出数据包",
                                ) {
                                    self.export()
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.channels.page, 0, "发射");
                            super::assembly::hit(
                                ui.selectable_value(&mut self.channels.page, 1, "行为"),
                                "行为",
                            );
                        });
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            if self.channels.page == 1 {
                                if self.doc["timeline"]["duration_ticks"] == 184
                                    && self.channels.detail == 0
                                {
                                    if ui
                                        .small_button(if self.channels.lesson {
                                            "收起练习"
                                        } else {
                                            "+ 灯河练习"
                                        })
                                        .clicked()
                                    {
                                        self.channels.lesson = !self.channels.lesson;
                                    }
                                    if self.channels.lesson {
                                        self.lamp_parts(ui);
                                    }
                                    ui.separator();
                                }
                                self.behaviors(ui)
                            } else {
                                ui.label("拖动方向和速度手柄。在「行为」中编排脱离后的运动。");
                            }
                        });
                    });
            }
            return;
        };
        egui::SidePanel::left("streams")
            .exact_width(238.)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.heading("曲面发射");
                    ui.spacing_mut().button_padding.x = 4.;
                    if button(ui, "返回面片") {
                        self.focus_node(Node::Layer(root));
                        self.assemble();
                        self.assembly.page = 0;
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("stack")
                    .show(ui, |ui| {
                        ui.spacing_mut().button_padding.x = 4.;
                        ui.spacing_mut().item_spacing.x = 4.;
                        if self.channels.page == 1
                            && self.doc["emitters"][self.selected]["emission"]["surface"]
                                .is_object()
                        {
                            ui.horizontal(|ui| {
                                if button(ui, "发射组") {
                                    self.channels.page = 0;
                                }
                                for (i, s) in ["预算", "行为", "笔刷"].iter().enumerate() {
                                    super::assembly::hit(
                                        ui.selectable_value(&mut self.channels.page, i, *s),
                                        s,
                                    );
                                }
                            });
                            ui.colored_label(
                                MINT,
                                self.doc["emitters"][self.selected]["label"]
                                    .as_str()
                                    .unwrap_or("当前发射器"),
                            );
                            ui.separator();
                            if self.channels.page == 1 {
                                self.behaviors(ui);
                            }
                            return;
                        }
                        self.stream_list(ui, root);
                        if self.tab != Tab::Emit {
                            return;
                        }
                        ui.separator();
                        let i = self.selected;
                        if !self.doc["emitters"][i]["emission"]["surface"].is_object() {
                            ui.label("上方选择预设，给同一曲面添加独立发射。");
                            return;
                        }
                        let item = &self.doc["emitters"][i];
                        let mut label = item["label"]
                            .as_str()
                            .unwrap_or(item["id"].as_str().unwrap())
                            .to_owned();
                        if ui.text_edit_singleline(&mut label).changed() {
                            self.doc["emitters"][i]["label"] = json!(label);
                        }
                        ui.horizontal(|ui| {
                            if button(ui, "复制") {
                                self.add_stream(root, "新发射器", true);
                            }
                            if i != root && button(ui, "删除") {
                                self.remove_stream(root);
                            }
                            if button(ui, "定位") {
                                self.locate_emission();
                            }
                        });
                        if i != self.selected {
                            return;
                        }
                        ui.horizontal(|ui| {
                            for (i, s) in ["预算", "行为", "笔刷"].iter().enumerate() {
                                super::assembly::hit(
                                    ui.selectable_value(&mut self.channels.page, i, *s),
                                    s,
                                );
                            }
                        });
                        ui.separator();
                        match self.channels.page {
                            1 => self.behaviors(ui),
                            2 => self.mark_controls(ui),
                            _ => self.stream_cost(ui, root),
                        }
                    });
            });
    }
    fn stream_list(&mut self, ui: &mut Ui, root: usize) {
        let id = self.doc["emitters"][root]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let indices: Vec<_> = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(i, l)| *i == root || parent(l) == Some(&id))
            .map(|(i, _)| i)
            .collect();
        let mut swap = None;
        for i in indices {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    let l = &mut self.doc["emitters"][i];
                    let name = l["label"]
                        .as_str()
                        .unwrap_or(l["id"].as_str().unwrap())
                        .to_owned();
                    if l["emission"]["surface"].is_object() {
                        let p = &mut l["emission"];
                        let on = p["enabled"] == true;
                        let solo = p["surface"]["solo"] == true;
                        let (rect, r) =
                            ui.allocate_exact_size(egui::vec2(22., 24.), egui::Sense::click());
                        let r = r.on_hover_text("左键开关发射，右键独奏。保留主体。");
                        let tint = if solo { Color32::GOLD } else { MINT };
                        ui.painter().circle_stroke(
                            rect.center(),
                            7.,
                            (1.3, if on || r.hovered() { tint } else { DIM }),
                        );
                        if on {
                            ui.painter().circle_filled(rect.center(), 4.5, tint);
                        }
                        if solo {
                            ui.colored_label(Color32::GOLD, "独");
                        }
                        if r.clicked() {
                            p["enabled"] = json!(!on);
                        }
                        if r.secondary_clicked() {
                            p["surface"]["solo"] = json!(!solo);
                            p["enabled"] = json!(true);
                        }
                    } else {
                        ui.colored_label(MINT, "面");
                    }
                    let r = ui.add(
                        egui::Button::selectable(i == self.selected, name)
                            .truncate()
                            .sense(egui::Sense::click_and_drag()),
                    );
                    if i != root {
                        r.dnd_set_drag_payload(Reorder(i));
                        if let Some(from) = r.dnd_release_payload::<Reorder>()
                            && from.0 != i
                        {
                            swap = Some((from.0, i));
                        }
                    }
                    if let Some(row) = self
                        .effect
                        .family_tick(l["id"].as_str().unwrap(), self.tick)
                    {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.colored_label(DIM, format!("{}", row.commands))
                                .on_hover_text(format!(
                                    "本刻 {} 条命令 · 预计存活 {} · 含关联副本",
                                    row.commands,
                                    row.alive()
                                ));
                        });
                    }
                    if r.clicked() {
                        self.focus_node(Node::Layer(i));
                        self.channels.page = 0;
                        self.channels.brush = Default::default();
                    }
                });
            });
        }
        if let Some((from, to)) = swap {
            let layers = self.doc["emitters"].as_array_mut().unwrap();
            let moved = layers.remove(from);
            layers.insert(to, moved);
            self.focus_node(Node::Layer(to));
            self.finish_edit();
        }
        ui.horizontal_wrapped(|ui| {
            for name in ["新发射器", "掠光", "萤点", "星屑", "星尘"] {
                if button(ui, name) {
                    self.add_stream(root, name, false);
                }
            }
        });
        ui.colored_label(DIM, "右键独奏 · 拖名排序 · Alt 点选");
    }
    fn stream_cost(&mut self, ui: &mut Ui, root: usize) {
        let i = self.selected;
        if i != root
            && self.doc["emitters"][i]["emission"]["surface"]["budget"]
                .as_u64()
                .unwrap_or(0)
                == 0
            && button(ui, "联合预留")
        {
            self.reserve_streams(root);
        }
        let l = &mut self.doc["emitters"][i];
        let id = l["id"].as_str().unwrap();
        if let Some(row) = self.effect.family_tick(id, self.tick) {
            ui.colored_label(
                MINT,
                format!("本层  {} 命令  /  {} 请求", row.commands, row.requested),
            );
            ui.label(format!(
                "预计存活 {}  ·  全图峰值 {}",
                row.alive(),
                self.effect.counts.peak
            ));
        }
        if let Some((want, got, peak)) = self.effect.release_totals(id) {
            ui.label(format!("全程释放 {got}/{want} · 峰值 {peak}"));
            if got < want {
                ui.colored_label(Color32::GOLD, format!("配额节省 {} 次出生", want - got));
            }
        }
        if let Some(rows) = self.effect.family_profile(id) {
            ui.label(format!(
                "全程 {} 条命令",
                rows.iter().map(|r| r.commands).sum::<u64>()
            ));
        }
        let p = &mut l["emission"]["surface"];
        for (key, label, hi) in [("priority", "优先级", 3), ("quota", "每刻配额", 16384)] {
            let mut n = p[key].as_u64().unwrap_or(0);
            if ui
                .add(
                    egui::Slider::new(&mut n, 0..=hi)
                        .text(label)
                        .logarithmic(hi > 10),
                )
                .changed()
            {
                p[key] = json!(n);
            }
        }
        for (key, title) in [
            ("continuous", "连续采样"),
            ("own_color", "使用独立粒子颜色"),
        ] {
            let mut b = p[key] == true;
            if ui.checkbox(&mut b, title).changed() {
                p[key] = json!(b);
            }
        }
        ui.colored_label(
            DIM,
            "优先级 3 最高，同级轮换。0 点不限额。\nCtrl+D 复制 · Delete 删除 · F 聚焦",
        );
    }
}
