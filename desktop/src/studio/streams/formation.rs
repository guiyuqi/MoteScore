//! Arrival choreography belongs to an individual guide, independent of its clock.
use super::*;
mod departure;
mod hold;
mod sequence;
fn lesson(id: usize, stream: usize) -> Value {
    match id {
        0 if stream.is_multiple_of(2) => {
            json!({"shape":"ring","order":"spread","radius":1.65,"tilt":56.,"roll":24.,"phase":12.,"expand":4,"spin":3.,"spin_start":2,"hold":8,"collapse":8})
        }
        0 => {
            json!({"shape":"ring","order":"spread","radius":1.33,"tilt":-54.,"roll":-29.,"phase":50.,"expand":4,"spin":-4.,"spin_start":2,"hold":8,"collapse":10})
        }
        1 => {
            json!({"shape":"arc","order":"spread","slots":44,"radius":1.82,"phase":-72.,"span":208.,"tilt":18.,"direct":true,"approach":38})
        }
        _ => {
            json!({"shape":"ring","order":"spread","slots":9,"radius":0.98,"tilt":70.,"roll":-9.,"direct":true,"approach":10,"spin":2.,"bob":0.09})
        }
    }
}
impl Studio {
    pub(in crate::studio) fn formation_open(&self) -> bool {
        self.motion_open() && self.channels.detail == 4
    }
    pub(in crate::studio) fn open_formation(&mut self) {
        self.channels.page = 1;
        self.channels.detail = 4;
    }
    pub(in crate::studio) fn resume_formation(&mut self) -> bool {
        for (row, op) in tempo::guides(&self.doc) {
            let layer = &self.doc["emitters"][row];
            let f = &layer["emission"]["behaviors"][op]["formation"];
            if !f.is_object() {
                continue;
            }
            let Some(report) = self.effect.formation_report(layer["id"].as_str().unwrap()) else {
                continue;
            };
            let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
            let ticks = if f["direct"] == true {
                0
            } else {
                (f["delay"].as_u64().unwrap_or(0) + f["expand"].as_u64().unwrap_or(4)) as u32
            };
            let peak = report
                .beats
                .iter()
                .max_by_key(|(t, n)| (**n, std::cmp::Reverse(**t)))
                .map_or(0, |(&t, _)| t);
            let tick = match self.doc["id"].as_str() {
                Some("meteor") => 103,
                Some("vesper") => 106,
                Some("zephyr") => 168,
                Some("ever") => 97,
                Some("six") => 98,
                Some("gleam") => 180,
                Some("aster") => 90,
                Some("bow") => 105,
                Some("pearl") => 183,
                Some("crown") => 84,
                Some("lune") => 80,
                Some("dew") => 105,
                _ => peak.saturating_add_signed(
                    f["track"]["keys"][0]["at"].as_i64().unwrap_or(ticks as i64) as i32,
                ),
            };
            self.open_source(row);
            self.channels.behavior = op;
            self.open_formation();
            self.jump(tick.min(last));
            self.select_sequence(peak);
            self.message = if self.channels.formation.sequence.hold.departure {
                "拖动离场曲线与落点 · 点下方紫色条逐刻查看 · F6 独立渲染"
            } else if self.channels.formation.sequence.hold.open {
                "拖动时间轴金条末端调驻留  ·  右侧框选或涂画轮廓  ·  F6 独立渲染"
            } else if self.sequence_index().is_some() {
                "拖动手柄编辑本帧  ·  蓝色为上一帧，金色为下一帧  ·  F6 独立渲染"
            } else {
                "拖动中心、外圈或方向手柄  ·  下方查看到达时刻  ·  F6 独立渲染"
            }
            .into();
            return true;
        }
        false
    }
    pub(super) fn formation_panel(&mut self, ui: &mut Ui) {
        ui.spacing_mut().button_padding.x = 4.;
        ui.spacing_mut().item_spacing = egui::vec2(5., 5.);
        let rows = tempo::guides(&self.doc);
        if rows.is_empty() {
            ui.label("请先在编排中添加启用的跟随路径，并选轨迹或混合模式。");
            return;
        }
        if button(ui, "编队练习") {
            self.channels.formation_lessons = !self.channels.formation_lessons
        }
        if self.channels.formation_lessons {
            ui.label("替换各层首条引导的编队");
            ui.horizontal_wrapped(|ui| {
                for (i, name) in [
                    "交错双环",
                    "月弧留白",
                    "露珠环",
                    "双环星绽",
                    "开弓月弦",
                    "露华花冠",
                    "长明星花",
                    "六芒留白",
                    "凝光花冠",
                    "星落离场",
                    "余芒离场",
                    "风种离场",
                ]
                .iter()
                .enumerate()
                {
                    if button(ui, name) {
                        let mut no_source = false;
                        let mut used = std::collections::BTreeSet::new();
                        for &(row, j) in &rows {
                            if !used.insert(row) {
                                continue;
                            }
                            let ops = self.doc["emitters"][row]["emission"]["behaviors"]
                                .as_array_mut()
                                .unwrap();
                            for b in &mut *ops {
                                if b["enabled"] != false {
                                    b.as_object_mut().unwrap().remove("formation");
                                }
                            }
                            let stream = used.len() - 1;
                            if i < 3 {
                                ops[j]["formation"] = lesson(i, stream);
                            } else if i >= 6 {
                                let departure = i >= 9;
                                let i = if departure { i - 3 } else { i };
                                let tracks: Value = serde_json::from_str(if departure {
                                    include_str!("formation/departures.json")
                                } else {
                                    include_str!("formation/stays.json")
                                })
                                .unwrap();
                                let mut f = lesson(if i == 8 { 2 } else { 0 }, stream);
                                f["track"] =
                                    tracks[if i == 6 { stream % 2 } else { i - 5 }].clone();
                                for k in f["track"]["keys"].as_array_mut().unwrap() {
                                    if let Some(id) = k["stay"]["donor"].as_str()
                                        && !self.effect.can_lend(id)
                                    {
                                        k["stay"].as_object_mut().unwrap().remove("donor");
                                        no_source = true;
                                    }
                                }
                                let clock = &mut ops[j]["tempo"];
                                if !clock.is_object() {
                                    *clock = json!({});
                                }
                                for key in ["duration", "speed", "closing"] {
                                    clock.as_object_mut().unwrap().remove(key);
                                }
                                let mut timing = if i == 8 {
                                    json!({"arrival":74,"period":9,"lead":11,"closing":180})
                                } else {
                                    json!({"arrival":60,"lead":41,"period":20})
                                };
                                if departure && i != 8 {
                                    timing["closing"] = json!(if i == 6 { 132 } else { 128 });
                                }
                                clock
                                    .as_object_mut()
                                    .unwrap()
                                    .extend(timing.as_object().unwrap().clone());
                                ops[j]["formation"] = f;
                            } else {
                                let tracks: Value =
                                    serde_json::from_str(include_str!("formation/lessons.json"))
                                        .unwrap();
                                let mut f = lesson(i - 3, stream);
                                f["track"] =
                                    tracks[if i == 3 { stream % 2 } else { i - 2 }].clone();
                                ops[j]["formation"] = f;
                            }
                            if row == self.selected {
                                self.channels.behavior = j;
                            }
                        }
                        self.finish_edit();
                        if i >= 3 {
                            self.select_sequence(if i == 5 {
                                183
                            } else if i == 4 {
                                105
                            } else {
                                80
                            });
                        }
                        self.message =
                            format!("已将「{name}」应用到 {} 层 • 可一次撤销", used.len());
                        if no_source {
                            self.message.push_str(" · 请在驻留面板指定让出预算的装饰层");
                        }
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let lessons = [
                    "星雨事件",
                    "点星事件",
                    "留香事件",
                    "星漪金环",
                    "微澜轻弧",
                    "香痕双瓣",
                    "游鳞鱼群",
                    "一尾金鳞",
                    "逐香光蝶",
                    "锦游外观",
                    "白描外观",
                    "蝶醒外观",
                    "锦游智能",
                    "白描智能",
                    "蝶醒智能",
                    "灵鲤骨架",
                    "灵鲤保护",
                    "洄游整移",
                    "洄游跟随",
                ];
                for k in (15..19).chain(9..15).chain(0..9) {
                    let j = if k >= 15 { 12 } else { k };
                    let label = &lessons[k];
                    if button(ui, label) {
                        let books: Value =
                            serde_json::from_str(include_str!("formation/bursts.json")).unwrap();
                        let mut book = books[j % 3].clone();
                        if j >= 6 {
                            let lessons: Value =
                                serde_json::from_str(include_str!("formation/shoal.json")).unwrap();
                            book = lessons[j % 3].clone();
                            for r in book["rules"].as_array_mut().unwrap() {
                                let src = &mut r["pattern"]["source"];
                                let asset =
                                    super::events::LIBRARY.iter().find(|v| *src == v.0).unwrap();
                                *src = serde_json::from_slice(asset.2).unwrap();
                            }
                        } else if j >= 3 {
                            super::events::lesson(&mut book, j - 3);
                        }
                        if !self.effect.can_lend(book["donor"].as_str().unwrap()) {
                            self.message = "请先完成灯岸或花信的装饰层，再添加对应事件".into();
                            continue;
                        }
                        if j >= 9 {
                            let presets: Value =
                                serde_json::from_str(include_str!("formation/fin.json")).unwrap();
                            let preset = &presets[j % 3];
                            let pat = &mut book["rules"][0]["pattern"];
                            pat["look"] = preset["look"].clone();
                            pat["look"]["smart"] = json!(j >= 12);
                            pat["scale"] = preset["scale"].clone();
                            if k >= 15 {
                                pat["source"] = if k >= 17 {
                                    crate::studio::bones::forms::migration(k == 17)
                                } else {
                                    crate::studio::bones::forms::fish(k == 16)
                                };
                                pat["look"].as_object_mut().unwrap().remove("layers");
                                pat["look"].as_object_mut().unwrap().remove("inks");
                            }
                            for layer in self.doc["emitters"].as_array_mut().unwrap() {
                                if preset["background"]
                                    .as_array()
                                    .unwrap()
                                    .contains(&layer["id"])
                                {
                                    layer["finish"] = preset["finish"].clone();
                                }
                            }
                        }
                        if j >= 6 && j % 3 != 2 {
                            for (row, _) in &rows {
                                if let Some(ops) =
                                    self.doc["emitters"][*row]["emission"]["behaviors"]
                                        .as_array_mut()
                                {
                                    for op in ops {
                                        if let Some(stay) = op
                                            .pointer_mut("/formation/track/keys/0/stay")
                                            .filter(|s| s["donor"] == book["donor"])
                                        {
                                            stay["reserve"] = book["reserve"].clone();
                                        }
                                    }
                                }
                            }
                        }
                        self.doc["emitters"][rows[0].0]["emission"]["events"] = book;
                        self.finish_edit();
                        self.message = format!("已应用{name}，可在事件页微调", name = label);
                    }
                }
            });
        }
        self.formation_settings(ui, &rows);
    }
}

pub(in crate::studio) struct Settings {
    pub sequence: sequence::Editor,
    pub heat: bool,
    pub spacing: f64,
    pub joint: bool,
    pub links: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            sequence: Default::default(),
            heat: false,
            spacing: 0.14,
            joint: true,
            links: false,
        }
    }
}
fn scalar(
    ui: &mut Ui,
    v: &mut Value,
    id: &str,
    label: &str,
    base: f64,
    range: std::ops::RangeInclusive<f64>,
    speed: f64,
) {
    let mut x = v[id].as_f64().unwrap_or(base);
    ui.push_id(id, |ui| {
        if ui
            .add(
                egui::DragValue::new(&mut x)
                    .range(range)
                    .speed(speed)
                    .max_decimals(3)
                    .prefix(label),
            )
            .changed()
        {
            v[id] = json!(x);
        }
    });
}
fn integer(ui: &mut Ui, v: &mut Value, id: &str, label: &str, base: u64, lo: u64, hi: u64) {
    let mut x = v[id].as_u64().unwrap_or(base);
    ui.push_id(id, |ui| {
        if ui
            .add(egui::DragValue::new(&mut x).range(lo..=hi).prefix(label))
            .changed()
        {
            v[id] = json!(x);
        }
    });
}
fn pick(ui: &mut Ui, f: &mut Value, key: &str, default: &str, choices: &[(&str, &str)]) {
    ui.horizontal_wrapped(|ui| {
        for &(id, name) in choices {
            let selected = f[key].as_str().unwrap_or(default) == id;
            if super::super::assembly::hit(ui.selectable_label(selected, name), name) && !selected {
                f[key] = json!(id);
            }
        }
    });
}
impl Studio {
    fn formation_settings(&mut self, ui: &mut Ui, rows: &[(usize, usize)]) {
        ui.separator();
        let active = (self.selected, self.channels.behavior);
        let label = if rows.contains(&active) {
            tempo::name(&self.doc, active.0, active.1)
        } else {
            "选择引导路径".into()
        };
        let mut next = None;
        egui::ComboBox::from_id_salt("formation_guide")
            .width(ui.available_width() - 6.)
            .selected_text(label)
            .show_ui(ui, |ui| {
                for &(i, j) in rows {
                    if ui
                        .selectable_label(active == (i, j), tempo::name(&self.doc, i, j))
                        .clicked()
                    {
                        next = Some((i, j))
                    }
                }
            });
        if let Some((i, j)) = next {
            self.focus_node(Node::Layer(i));
            self.channels.behavior = j;
            self.channels.pinned = None;
            self.channels.grip = 0;
            self.open_formation();
            self.select_sequence(self.tick);
            return;
        }
        if !rows.contains(&active) {
            return;
        }
        let sources: Vec<_> = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| {
                l["enabled"] != false
                    && l["source"]["kind"] != "surface_stream"
                    && l["source"]["kind"] != "trajectory"
            })
            .map(|l| {
                (
                    l["id"].as_str().unwrap().to_owned(),
                    l["label"]
                        .as_str()
                        .unwrap_or(l["id"].as_str().unwrap())
                        .to_owned(),
                )
            })
            .collect();
        let ops = self.doc["emitters"][active.0]["emission"]["behaviors"]
            .as_array_mut()
            .unwrap();
        if !ops[active.1]["formation"].is_object() {
            if ops
                .iter()
                .any(|b| b["enabled"] != false && b["formation"].is_object())
            {
                ui.label("本层已有编队，先在原引导上移除。");
                return;
            }
            if button(ui, "添加编队") {
                ops[active.1]["formation"] = json!({"shape":"ring"});
            }
            ui.label("选择一条路径，再安排抵达时的轮廓。");
            return;
        }
        self.sequence_controls(ui);
        let index = self.sequence_index();

        let b = &mut self.doc["emitters"][active.0]["emission"]["behaviors"][active.1];
        if b["shared"] != true {
            ui.colored_label(Color32::GOLD, "相对路径的编队中心随每颗粒子的起点平移。");
            if button(ui, "使用共同终点") {
                b["shared"] = json!(true);
            }
        }
        let f = if let Some(i) = index {
            &mut b["formation"]["track"]["keys"][i]["pose"]
        } else {
            &mut b["formation"]
        };
        ui.colored_label(MINT, "轮廓");
        pick(
            ui,
            f,
            "shape",
            "ring",
            &[
                ("point", "单点"),
                ("ring", "圆环"),
                ("arc", "圆弧"),
                ("helix", "螺旋"),
                ("sphere", "球面"),
                ("petal", "花瓣"),
                ("path", "折线"),
                ("layer", "图层"),
            ],
        );
        let shape = f["shape"].as_str().unwrap_or("ring").to_owned();
        if shape == "layer" {
            if f["layer"].is_null()
                && let Some((id, _)) = sources.first()
            {
                f["layer"] = json!(id)
            }
            let name = sources
                .iter()
                .find(|(i, _)| *i == f["layer"])
                .map_or("选择图层", |(_, n)| n.as_str());
            egui::ComboBox::from_id_salt("formation_source")
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for (id, name) in &sources {
                        if ui.selectable_label(f["layer"] == *id, name).clicked() {
                            f["layer"] = json!(id)
                        }
                    }
                });
            ui.label("使用图层的几何与姿态。倍率 1、角度 0 时对应原图。");
        }
        egui::Grid::new("figure_values")
            .num_columns(2)
            .spacing([6., 5.])
            .show(ui, |ui| {
                if shape != "point" {
                    scalar(
                        ui,
                        f,
                        "radius",
                        if shape == "layer" {
                            "倍率 "
                        } else {
                            "半径 "
                        },
                        1.,
                        0.0..=1000.,
                        0.015,
                    );
                }
                if shape == "arc" {
                    scalar(ui, f, "span", "弧度数 ", 180., 1.0..=360., 1.);
                }
                if shape == "petal" {
                    integer(ui, f, "petals", "瓣数 ", 6, 2, 32);
                }
                if shape == "helix" {
                    scalar(ui, f, "turns", "圈数 ", 2., 0.1..=32., 0.05);
                    ui.end_row();
                    scalar(ui, f, "height", "轴长 ", 2., -1000.0..=1000., 0.05);
                }
                if matches!(shape.as_str(), "arc" | "petal") {
                    ui.end_row();
                }
                scalar(ui, f, "phase", "起角 ", 0., -360.0..=360., 1.);
                ui.end_row();
                scalar(ui, f, "tilt", "倾角 ", 0., -360.0..=360., 1.);
                scalar(ui, f, "yaw", "偏航 ", 0., -360.0..=360., 1.);
                ui.end_row();
                scalar(ui, f, "roll", "翻转 ", 0., -360.0..=360., 1.);
            });
        if shape == "path" {
            if f["points"].as_array().is_none_or(|p| p.len() < 2) {
                f["points"] = json!([[-1., 0., 0.], [0., 0.8, 0.], [1., 0., 0.]])
            }
            let pts = f["points"].as_array_mut().unwrap();
            ui.horizontal(|ui| {
                if pts.len() < 128 && button(ui, "增点") {
                    let mut last = pts.last().unwrap().clone();
                    last[0] = json!(last[0].as_f64().unwrap() + 0.4);
                    pts.push(last)
                }
                if pts.len() > 2 && button(ui, "删末点") {
                    pts.pop();
                }
            });
            ui.label("在视口拖点编辑折线。");
        }
        if index.is_some() {
            let mut reverse = f["reverse"] == true;
            if ui.checkbox(&mut reverse, "反转取样方向").changed() {
                f["reverse"] = json!(reverse);
            }
            return;
        }
        ui.separator();
        ui.colored_label(MINT, "位置分配");
        pick(
            ui,
            f,
            "order",
            "spread",
            &[
                ("spread", "均匀"),
                ("birth", "出生"),
                ("nearest", "就近"),
                ("color", "颜色"),
            ],
        );
        ui.horizontal_wrapped(|ui| {
            let mut reverse = f["reverse"] == true;
            if ui.checkbox(&mut reverse, "逆序").changed() {
                f["reverse"] = json!(reverse)
            }
            integer(ui, f, "slots", "循环位置 ", 0, 0, 16384);
        });
        ui.label("0 按到达刻分组，正数按脱离顺序循环使用固定位置。");
        if button(ui, "移除编队") {
            b.as_object_mut().unwrap().remove("formation");
        }
    }
    pub(in crate::studio) fn formation_inspector(&mut self, ui: &mut Ui) {
        let active = (self.selected, self.channels.behavior);
        let row = &self.doc["emitters"][active.0];
        let id = row["id"].as_str().unwrap().to_owned();
        if !row["emission"]["behaviors"][active.1]["formation"].is_object() {
            ui.label("左侧选择引导并添加编队。");
            return;
        }
        if let Some(i) = self.sequence_index() {
            if !self.hold_inspector(ui, i) {
                self.sequence_inspector(ui, i);
            }
            return;
        }
        let f = &mut self.doc["emitters"][active.0]["emission"]["behaviors"][active.1]["formation"];
        let direct = f["direct"] == true;
        ui.horizontal(|ui| {
            for (v, name) in [(false, "先合后展"), (true, "直接成形")] {
                if super::super::assembly::hit(ui.selectable_label(direct == v, name), name)
                    && direct != v
                {
                    f["direct"] = json!(v)
                }
            }
        });
        egui::Grid::new("arrival_actions")
            .num_columns(2)
            .spacing([8., 5.])
            .show(ui, |ui| {
                if direct {
                    integer(ui, f, "approach", "提前靠拢 ", 12, 1, 80);
                } else {
                    integer(ui, f, "delay", "停留 ", 0, 0, 80);
                    integer(ui, f, "expand", "展开 ", 4, 1, 80);
                }
                ui.end_row();
                integer(ui, f, "spin_start", "起转 ", 0, 0, 80);
                scalar(ui, f, "spin", "度 / 刻 ", 0., -360.0..=360., 0.2);
                ui.end_row();
                integer(ui, f, "hold", "保持 ", 8, 0, 80);
                integer(ui, f, "collapse", "收尾 ", 0, 0, 80);
            });
        ui.label("起转从到达刻算，收尾 0 表示保持。");
        ui.collapsing("漂移、起伏与散开", |ui| {
            scalar(ui, f, "lift", "升降 / 刻 ", 0., -100.0..=100., 0.005);
            scalar(ui, f, "bob", "起伏 ", 0., -100.0..=100., 0.01);
            scalar(ui, f, "scatter", "收尾半径 ", 0., -100.0..=100., 0.025);
        });
        ui.separator();
        let Some(r) = self.effect.formation_report(&id) else {
            return;
        };
        let mut jump = None;
        ui.colored_label(
            MINT,
            format!("分配 {} / {}  ·  {} 拍", r.assigned, r.total, r.beats.len()),
        );
        if r.cut > 0 {
            ui.colored_label(
                Color32::GOLD,
                format!("{} 条未赶上目标，请检查时钟与寿命。", r.cut),
            );
        }
        if r.short > 0 {
            ui.colored_label(
                Color32::GOLD,
                format!("{} 条来不及展开，{} 条抵达即结束", r.short, r.no_tail),
            );
            if button(ui, "定位首处不足") {
                jump = r.first_short;
            }
            if button(ui, "改为直接成形") {
                f["direct"] = json!(true);
            }
        } else if r.no_tail > 0 {
            ui.label(format!("{} 条抵达即结束", r.no_tail));
        }
        ui.horizontal(|ui| {
            ui.label(format!("峰速 {:.3} 格 / 刻", r.peak_step));
            if button(ui, "定位峰速") {
                jump = r.peak;
            }
        });
        ui.separator();
        let s = &mut self.channels.formation;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.joint, "合看各层");
            ui.checkbox(&mut s.heat, "密度");
            ui.checkbox(&mut s.links, "连线");
        });
        ui.add(
            egui::DragValue::new(&mut s.spacing)
                .prefix("间距下限 ")
                .suffix(" 格")
                .speed(0.005)
                .range(0.001..=10.),
        );
        let d =
            self.effect
                .formation_density((!s.joint).then_some(id.as_str()), self.tick, s.spacing);
        ui.colored_label(
            MINT,
            format!(
                "本刻 {} 点 · 重合 {} · 过近 {}",
                d.total, d.coincident, d.close
            ),
        );
        if d.points.len() > 1 {
            ui.label(format!("最近邻 {:.3} – {:.3} 格", d.min, d.max));
        }
        if d.limited() {
            ui.colored_label(Color32::GOLD, "密度只检查前 512 点");
        }
        let slots = f["slots"].as_u64().unwrap_or(0) as usize;
        let n = if slots == 0 {
            r.beats.values().copied().max().unwrap_or(0)
        } else {
            slots
        };
        match f["shape"].as_str().unwrap_or("ring") {
            "layer" => {
                let available = self
                    .effect
                    .layer_count(f["layer"].as_str().unwrap_or_default());
                if n > available {
                    ui.colored_label(
                        Color32::GOLD,
                        format!("{n} 个位置共用 {available} 个图层采样点，部分位置会重合。"),
                    );
                } else {
                    ui.label(format!(
                        "图层有 {available} 个采样点，编队最多 {n} 个位置。"
                    ));
                }
            }
            "ring" | "arc" if n > 1 => {
                let span = if f["shape"] == "arc" {
                    f["span"].as_f64().unwrap_or(180.)
                } else {
                    360.
                };
                // An almost closed arc can have its closest pair across the opening.
                let step = if span == 360. {
                    360. / n as f64
                } else {
                    (span / (n - 1) as f64).min(360. - span)
                };
                let min =
                    (s.spacing / (2. * (step.to_radians() * 0.5).sin()) * 1000.).ceil() / 1000.;
                let radius = f["radius"].as_f64().unwrap_or(1.);
                if min > 1000. {
                    ui.colored_label(Color32::GOLD, "间距所需半径超限，可减少位置或调整弧度。");
                } else if radius < min {
                    ui.colored_label(
                        Color32::GOLD,
                        format!("单层 {n} 个位置，完整成形建议半径 ≥ {min:.3} 格。"),
                    );
                    if button(ui, "按间距放大") {
                        f["radius"] = json!(min);
                    }
                }
            }
            _ => {}
        }
        ui.label("只计本刻编队，不含客户端残留。");
        if let Some((t, k, at)) = jump {
            self.channels.pinned = Some((id, t, k));
            self.jump(at);
        }
    }
}

impl Studio {
    pub(super) fn formation_chart(&mut self, ui: &mut Ui, bounds: egui::Rect) {
        use egui::{Align2, FontId, pos2, vec2};
        if bounds.width() < 125. || bounds.height() < 70. {
            return;
        }
        if let Some(i) = self.sequence_index() {
            self.sequence_chart(ui, bounds, i);
            return;
        }
        let row = &self.doc["emitters"][self.selected];
        let id = row["id"].as_str().unwrap();
        let Some(r) = self.effect.formation_report(id) else {
            return;
        };
        let f = &row["emission"]["behaviors"][self.channels.behavior]["formation"];
        let Some((&due, &size)) = r.beats.iter().min_by_key(|(n, _)| n.abs_diff(self.tick)) else {
            return;
        };
        let chart =
            egui::Rect::from_min_max(bounds.min + vec2(8., 29.), bounds.max - vec2(14., 26.));
        let last = self.doc["timeline"]["duration_ticks"]
            .as_u64()
            .unwrap()
            .saturating_sub(1)
            .max(1) as u32;
        let x = |t: u32| chart.left() + chart.width() * t.min(last) as f32 / last as f32;
        let painter = ui.painter_at(bounds);
        let txt = |p, a, s: String, c| {
            painter.text(p, a, s, FontId::proportional(13.), c);
        };
        txt(
            bounds.min + vec2(4., 4.),
            Align2::LEFT_TOP,
            format!("本层到达  ·  {due} 刻  {size} 点"),
            MINT,
        );
        painter.rect_filled(chart, 3, Color32::from_rgb(20, 35, 53));
        let max = r.beats.values().max().copied().unwrap_or(1) as f32;
        let len = (chart.width() * 0.55 / r.beats.len() as f32).clamp(1., 8.);
        for (&t, &n) in &r.beats {
            let y = chart.bottom() - chart.height() * n as f32 / max;
            painter.line_segment(
                [pos2(x(t), chart.bottom()), pos2(x(t), y)],
                (len, if due == t { Color32::GOLD } else { MINT }),
            );
        }
        let n = |key: &str, base: u32| f[key].as_u64().map_or(base, |n| n as u32);
        let ready = if f["direct"] == true {
            due
        } else {
            due + n("delay", 0) + n("expand", 4)
        };
        let start = if f["direct"] == true {
            due.saturating_sub(n("approach", 12))
        } else {
            due + n("delay", 0)
        };
        let collapse = n("collapse", 0);
        let end = if collapse == 0 {
            last
        } else {
            ready + n("hold", 8)
        };
        for (a, b, c) in [
            (start, ready, Color32::GOLD),
            (ready, end, MINT),
            (end, end + collapse, Color32::LIGHT_BLUE),
        ] {
            if x(a) < x(b) {
                painter.line_segment(
                    [
                        pos2(x(a), chart.bottom() + 4.),
                        pos2(x(b), chart.bottom() + 4.),
                    ],
                    (4., c),
                );
            }
        }
        painter.vline(x(self.tick), chart.y_range(), (1.5, Color32::WHITE));
        txt(bounds.left_bottom(), Align2::LEFT_BOTTOM, "0".into(), DIM);
        txt(
            bounds.right_bottom() - vec2(8., 0.),
            Align2::RIGHT_BOTTOM,
            last.to_string(),
            DIM,
        );
        if bounds.width() > 225. {
            txt(
                bounds.center_bottom(),
                Align2::CENTER_BOTTOM,
                "金 成形   青 保持   蓝 收尾".into(),
                DIM,
            );
        }
        let action = ui.interact(
            chart,
            ui.id().with("formation-beats"),
            egui::Sense::click_and_drag(),
        );
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("formation-beats"), chart));
        if (action.clicked() || action.dragged())
            && let Some(q) = action.interact_pointer_pos()
        {
            let mut time = ((q.x - chart.left()) / chart.width() * last as f32)
                .clamp(0., last as f32)
                .round() as u32;
            if action.clicked()
                && let Some(&t) = r.beats.keys().min_by_key(|t| t.abs_diff(time))
                && (x(t) - q.x).abs() < 8.
            {
                time = t;
            }
            self.jump(time);
        }
    }
}
