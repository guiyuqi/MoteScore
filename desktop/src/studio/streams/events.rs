//! UI operates on the same batches as the compiler, including suppressed groups.
pub(in crate::studio) mod instances;
pub(in crate::studio) mod looks;
mod patterns;
use super::*;
use crate::studio::assembly::hit;
use mcfx::effect::events::{Batch, Outcome};
pub(in crate::studio) use patterns::Asset;
pub(in crate::studio) const LIBRARY: [(&str, &str, &[u8]); 5] = [
    (
        "tidelet",
        "扩散金环",
        include_bytes!("../../../../examples/tidelet.mcfx.json"),
    ),
    (
        "moonlet",
        "弦月轻弧",
        include_bytes!("../../../../examples/moonlet.mcfx.json"),
    ),
    (
        "petalpair",
        "双瓣香痕",
        include_bytes!("../../../../examples/petalpair.mcfx.json"),
    ),
    (
        "minnow",
        "摆尾金鳞",
        include_bytes!("../../../../examples/minnow.mcfx.json"),
    ),
    (
        "moth",
        "振翅粉蝶",
        include_bytes!("../../../../examples/moth.mcfx.json"),
    ),
];
pub(super) fn lesson(book: &mut Value, j: usize) {
    let r = &mut book["rules"][0];
    r.as_object_mut().unwrap().retain(|k, _| {
        matches!(
            k.as_str(),
            "on" | "progress"
                | "protected"
                | "key"
                | "delay"
                | "ticks"
                | "flash"
                | "color"
                | "size"
        )
    });
    let source: Value = serde_json::from_slice(LIBRARY[j].2).unwrap();
    let last = source["timeline"]["duration_ticks"].as_u64().unwrap() - 1;
    let rotation = [[34., 0., -9.], [0., 0., 14.], [0., 0., -14.]][j];
    r["pattern"] = json!({"source":source,"to":last,"gather":if j==2{"each"}else{"center"},"rotation":rotation,"offset":[0.,([0.25,0.35,0.12][j]),0.]});
    if j == 2 {
        r["inherit"] = json!(0.3);
        r["pattern"]["jitter"] = json!(0.24);
    }
}
const TRIGGERS: [(&str, &str); 8] = [
    ("birth", "出生"),
    ("progress", "寿命进度"),
    ("arrival", "到达"),
    ("stay_end", "驻留结束"),
    ("exit", "离场进度"),
    ("death", "轨迹结束"),
    ("enter", "进入球区"),
    ("child_end", "子粒子结束"),
];

#[derive(Default)]
pub(in crate::studio) struct Editor {
    pub rule: usize,
    pub anchor: usize,
    pub selected: std::collections::BTreeSet<usize>,
    pub local: bool,
    pub marquee: Option<(egui::Pos2, egui::Pos2)>,
    pub hide: bool,
    pub(in crate::studio) part: usize,
    pub(in crate::studio) brush: looks::Brush,
    search: String,
    notice: String,
    pub(in crate::studio) enter: bool,
    pub(in crate::studio) solo: u8,
}
pub(super) fn result(o: Outcome) -> &'static str {
    match o {
        Outcome::Full => "完整",
        Outcome::Reduced => "减量",
        Outcome::Outline => "轮廓",
        Outcome::Threshold => "未满一组",
        Outcome::Flash => "改单闪",
        Outcome::Budget => "余量不足",
        Outcome::End => "超出片尾",
        Outcome::Cooldown => "冷却中",
        Outcome::Depth => "达到层级上限",
        Outcome::Limit => "达到总量上限",
        Outcome::Chance => "未抽中",
    }
}
impl Editor {
    pub(in crate::studio) fn focus(&mut self, anchor: usize, id: Option<usize>) {
        self.anchor = anchor;
        self.selected.clear();
        if let Some(id) = id {
            self.selected.insert(id);
            self.local = true;
            self.part = 4;
        }
    }
}
fn trigger(r: &Value) -> &'static str {
    TRIGGERS
        .iter()
        .find(|(id, _)| r["on"] == *id)
        .map_or("出生", |a| a.1)
}
fn number(ui: &mut Ui, r: &mut Value, k: &str, title: &str, base: u64, min: u64, max: u64) {
    let mut n = r[k].as_u64().unwrap_or(base);
    ui.push_id(k, |ui| {
        if ui
            .add(egui::DragValue::new(&mut n).range(min..=max).prefix(title))
            .changed()
        {
            r[k] = json!(n);
        }
    });
}
fn scalar(ui: &mut Ui, r: &mut Value, k: &str, title: &str, base: f64, min: f64, max: f64) {
    let mut n = r[k].as_f64().unwrap_or(base);
    ui.push_id(k, |ui| {
        if ui
            .add(
                egui::DragValue::new(&mut n)
                    .range(min..=max)
                    .speed(if k == "spread" { 0.5 } else { 0.005 })
                    .max_decimals(4)
                    .prefix(title),
            )
            .changed()
        {
            r[k] = json!(n);
        }
    });
}
fn check(ui: &mut Ui, r: &mut Value, k: &str, title: &str, base: bool) {
    let mut v = r[k].as_bool().unwrap_or(base);
    if ui.checkbox(&mut v, title).changed() {
        r[k] = json!(v);
    }
}
fn vector(ui: &mut Ui, r: &mut Value, k: &str, title: &str, base: [f64; 3]) {
    let mut v = serde_json::from_value::<[f64; 3]>(r[k].clone()).unwrap_or(base);
    ui.label(title);
    ui.horizontal_wrapped(|ui| {
        for i in 0..3 {
            if ui
                .add(
                    egui::DragValue::new(&mut v[i])
                        .prefix(["X ", "Y ", "Z "][i])
                        .speed(0.01)
                        .max_decimals(4),
                )
                .changed()
            {
                r[k] = json!(v);
            }
        }
    });
}
fn budget(ui: &mut Ui, book: &mut Value, donors: &[(String, String)]) {
    let mut donor = book["donor"].as_str().unwrap_or("").to_owned();
    let title = donors
        .iter()
        .find(|(id, _)| *id == donor)
        .map_or("不调配装饰层", |(_, label)| label);
    ui.label("优先从下列装饰层调配");
    egui::ComboBox::from_id_salt("event-source")
        .width(185.)
        .selected_text(title)
        .show_ui(ui, |ui| {
            if ui
                .selectable_value(&mut donor, String::new(), "不调配装饰层")
                .clicked()
            {
                book.as_object_mut().unwrap().remove("donor");
            }
            for (id, name) in donors {
                if ui.selectable_value(&mut donor, id.clone(), name).clicked() {
                    book["donor"] = json!(id);
                }
            }
        });
    ui.horizontal_wrapped(|ui| {
        number(ui, book, "reserve", "至少保留 ", 0, 0, 16384);
        number(ui, book, "extra", "允许新增 ", 0, 0, 16384);
        number(ui, book, "limit", "每刻上限 ", 128, 0, 16384);
    });
    ui.small("先保留原轨迹和驻留，再按触发顺序预留整段。新增为 0 时不加点。");
    ui.separator();
    ui.label("全层连锁保护");
    ui.horizontal_wrapped(|ui| {
        number(ui, book, "max_depth", "最多层数 ", 2, 1, 4);
        number(ui, book, "max_events", "触发点上限 ", 1024, 0, 16384);
    });
    ui.small("首轮为第 1 层。子粒子只能触发后面的规则。整批超过上限时跳过。");
}
fn trigger_ui(ui: &mut Ui, r: &mut Value, i: usize) {
    let mut on = r["on"].as_str().unwrap_or("birth").to_owned();
    egui::ComboBox::from_id_salt("when")
        .selected_text(trigger(r))
        .width(170.)
        .show_ui(ui, |ui| {
            for &(id, title) in &TRIGGERS {
                if id == "child_end" && i == 0 {
                    continue;
                }
                if ui.selectable_value(&mut on, id.to_owned(), title).changed() {
                    r["on"] = json!(id);
                    if id == "child_end" {
                        r["parent"] = json!(i - 1);
                    } else {
                        r.as_object_mut().unwrap().remove("parent");
                    }
                }
            }
        });
    if on == "child_end" {
        let mut p = r["parent"].as_u64().unwrap_or(0) + 1;
        if ui
            .add(
                egui::DragValue::new(&mut p)
                    .prefix("来自规则 ")
                    .range(1..=i as u64),
            )
            .changed()
        {
            r["parent"] = json!(p - 1);
        }
        ui.small("只接实际发出的子粒子，沿用原触发点编号。");
    }
    if matches!(on.as_str(), "exit" | "stay_end") {
        let mut k = r["key"].as_u64().unwrap_or(0) + 1;
        if ui
            .add(egui::DragValue::new(&mut k).prefix("造型帧 ").range(1..=24))
            .changed()
        {
            r["key"] = json!(k - 1);
        }
        check(ui, r, "protected", "仅受保护的轮廓", false);
    }
    if matches!(on.as_str(), "exit" | "progress") {
        let mut w = r["progress"].as_f64().unwrap_or(0.5) * 100.;
        if ui
            .add(
                egui::Slider::new(&mut w, 0.0..=100.)
                    .suffix("%")
                    .text("进度"),
            )
            .changed()
        {
            r["progress"] = json!(w / 100.);
        }
    }
    if on == "enter" {
        vector(ui, r, "center", "球心 · 作品坐标", [0.; 3]);
        scalar(ui, r, "radius", "触发半径 ", 1., 0.01, 10000.);
        ui.small("首次接触球体触发。出生在球内时立即触发。");
    }
    ui.horizontal_wrapped(|ui| {
        number(ui, r, "delay", "延迟 ", 1, 0, 72000);
        number(ui, r, "cooldown", "冷却 ", 0, 0, 72000);
        scalar(ui, r, "chance", "概率 ", 1., 0., 1.);
    });
    ui.small("冷却按整条规则计时。概率为 0 至 1，可重复回放。");
}
fn appearance(ui: &mut Ui, r: &mut Value) {
    ui.horizontal_wrapped(|ui| {
        for (id, name) in [
            ("cone", "锥形"),
            ("ring", "环形"),
            ("rain", "星雨"),
            ("flash", "单闪"),
        ] {
            if hit(
                ui.selectable_label(r["style"].as_str().unwrap_or("cone") == id, name),
                name,
            ) {
                r["style"] = json!(id);
            }
        }
    });
    let flash = r["style"] == "flash";
    if !flash {
        ui.horizontal_wrapped(|ui| {
            number(ui, r, "count", "每点 ", 3, 1, 64);
            number(ui, r, "ticks", "寿命 ", 5, 1, 80);
            scalar(ui, r, "speed", "速度 ", 0.24, 0., 100.);
            if r["style"] != "ring" {
                scalar(ui, r, "spread", "张角 ° ", 46., 0., 180.);
            }
            scalar(ui, r, "gravity", "重力 ", 0.04, -10., 10.);
            scalar(ui, r, "drag", "阻力 ", 0.05, 0., 1.);
            scalar(ui, r, "inherit", "继承速度 ", 0., -4., 4.);
        });
        check(ui, r, "align", "朝向跟随父粒子", false);
        if r["align"] != true {
            ui.collapsing("方向向量", |ui| {
                vector(ui, r, "axis", "方向", [0., 1., 0.])
            });
        }
        check(ui, r, "flash", "余量不足时尝试单闪", false);
    } else {
        ui.small("每个触发点只发一次彩尘，余辉自然消散。");
    }
    ui.separator();
    ui.label("颜色与大小 · 留空随父粒子");
    for (k, s, title, base) in [
        ("color", "size", "起点", [1., 0.86, 0.48]),
        ("end_color", "end_size", "末端", [1., 0.32, 0.08]),
    ] {
        if flash && k == "end_color" {
            continue;
        }
        ui.push_id(k, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut rgb = serde_json::from_value::<[f32; 3]>(r[k].clone()).unwrap_or(base);
                ui.label(title);
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    r[k] = json!(rgb);
                }
                if !r[k].is_array() {
                    ui.small("自动");
                }
                scalar(
                    ui,
                    r,
                    s,
                    if r[s].is_number() {
                        "大小 "
                    } else {
                        "自动 "
                    },
                    0.4,
                    0.01,
                    4.,
                );
                if ui.small_button("还原").clicked() {
                    for f in [k, s] {
                        r.as_object_mut().unwrap().remove(f);
                    }
                }
            });
        });
    }
}

impl Studio {
    pub(in crate::studio) fn events_open(&self) -> bool {
        self.motion_open() && self.channels.detail == 5
    }
    pub(in crate::studio) fn active_batch(&self) -> Option<(usize, &Batch)> {
        let id = self.doc["emitters"][self.selected]["id"].as_str()?;
        self.effect
            .particle_events(id)
            .iter()
            .enumerate()
            .filter(|(_, b)| b.rule == self.channels.events.rule)
            .min_by_key(|(_, b)| {
                (
                    self.tick
                        .abs_diff(self.tick.clamp(b.tick, b.start + b.ticks.saturating_sub(1))),
                    self.tick.abs_diff(b.start),
                )
            })
    }
    pub(in crate::studio) fn resume_events(&mut self) -> bool {
        let Some((i, layer)) = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .find(|(_, l)| {
                l["enabled"] != false
                    && l["emission"]["enabled"] == true
                    && l["emission"]["mode"] != "native"
                    && l["emission"]["events"]["rules"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
            })
        else {
            return false;
        };
        let id = layer["id"].as_str().unwrap();
        let k = layer["emission"]["behaviors"]
            .as_array()
            .and_then(|a| a.iter().position(|v| v["kind"] == "guide"))
            .unwrap_or(0);
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let first = self.effect.particle_events(id).iter().find(|b| b.ticks > 0);
        let tick = match self.doc["id"].as_str() {
            Some("carp" | "carp_n" | "jin_p" | "bai_p" | "jin" | "bai" | "shoal" | "koi") => 105,
            Some("wake" | "wake_p" | "nectar") => 110,
            Some("rain" | "starlet") => 109,
            Some("twinkle" | "eddy") => 111,
            Some("scent" | "aroma") => 116,
            _ => first.map_or(0, |b| b.start),
        };
        let layer_has_pattern =
            layer["emission"]["events"]["rules"][first.map_or(0, |b| b.rule)]["pattern"]
                .is_object();
        let dynamic = layer["emission"]["events"]["rules"][first.map_or(0, |b| b.rule)]["pattern"]
            ["motion"]
            .is_object();
        let looks =
            layer["emission"]["events"]["rules"][first.map_or(0, |b| b.rule)]["pattern"]["look"]
                .is_object();
        self.channels.events = Editor {
            rule: first.map_or(0, |b| b.rule),
            ..Editor::default()
        };
        self.open_source(i);
        self.channels.behavior = k;
        self.channels.page = 1;
        self.channels.detail = 5;
        self.jump(tick.min(last));
        if layer_has_pattern {
            if looks {
                self.channels.events.part = 5;
                self.message =
                    "外观 · 拉开造型间距，单独控制颗粒大小。开启轮廓笔标记重点，F6 查看余辉。"
                        .into();
                return true;
            }
            if dynamic {
                self.channels.events.part = 4;
                self.message =
                    "Alt 点选或框选实例 · 拖动手柄调整位置、方向、大小与相位 · 双击编辑源图案"
                        .into();
                return true;
            }
            self.channels.events.part = 3;
            self.message = "双击金圈进入子图案 · 拖动手柄改变大小、旋转和位置".into();
            return true;
        }
        self.message = "金圈标记触发位置 · 拖动方向和张角 · 下方点击批次查看预算".into();
        true
    }
    pub(super) fn events_panel(&mut self, ui: &mut Ui) {
        ui.spacing_mut().button_padding.x = 4.;
        ui.spacing_mut().item_spacing = egui::vec2(5., 5.);
        if !self.motion_open() {
            ui.label("事件跟随可计算的轨迹。");
            if button(ui, "切换到轨迹") {
                self.doc["emitters"][self.selected]["emission"]["mode"] = json!("trail");
            }
            return;
        }
        let row = self.selected;
        let id = self.doc["emitters"][row]["id"].as_str().unwrap();
        let list = self.effect.particle_events(id);
        let active = self.active_batch().map(|(_, b)| {
            let n = self.channels.events.anchor.min(b.anchors.len() - 1);
            (
                b.tick,
                b.start,
                b.ticks,
                b.count,
                b.anchors.len(),
                b.inputs,
                b.anchors[n].slot,
                b.outcome,
                b.first_short,
                b.borrowed,
                b.extra,
            )
        });
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let stream = &mut self.doc["emitters"][row]["emission"];
        if !stream["events"].is_object() {
            ui.label("从当前轨迹发出一束新粒子。");
            if button(ui, "＋ 规则") {
                stream["events"] =
                    json!({"rules":[{"on":"progress","progress":0.5,"style":"cone","flash":true}]});
                self.channels.events = Editor {
                    part: 2,
                    ..Editor::default()
                };
            }
            ui.small("先分配预算，再选择触发时刻和发射形状。");
            return;
        }
        let mut jump = None;
        let book = &mut stream["events"];
        let len = book["rules"].as_array().map_or(0, Vec::len);
        let edit = &mut self.channels.events;
        let mut i = edit.rule.min(len.saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            ui.strong("二次发射");
            if len > 0 {
                check(ui, book, "enabled", "启用", true);
            }
            if len < 16 && button(ui, "＋ 规则") {
                if !book.is_object() {
                    *book = json!({});
                }
                if !book["rules"].is_array() {
                    book["rules"] = json!([]);
                }
                book["rules"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"on":"progress","progress":0.5,"style":"cone","flash":true}));
                i = len;
                edit.part = 0;
            }
        });
        if len == 0 {
            ui.label("选一段轨迹，在出生、途中、抵达或离场时发出新的粒子。");
            ui.colored_label(
                Color32::GOLD,
                "请在预算页指定可让出点数的装饰层，或明确允许每刻新增。",
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("event-rules")
                .width(109.)
                .selected_text(format!("{} · {}", i + 1, trigger(&book["rules"][i])))
                .show_ui(ui, |ui| {
                    for (k, r) in book["rules"].as_array().unwrap().iter().enumerate() {
                        ui.selectable_value(
                            &mut i,
                            k,
                            format!(
                                "{} · {}{}",
                                k + 1,
                                trigger(r),
                                if r["enabled"] == false { " · 关" } else { "" }
                            ),
                        );
                    }
                });
            check(ui, &mut book["rules"][i], "enabled", "运行", true);
        });
        if edit.rule != i {
            edit.focus(0, None);
            edit.local = false;
            edit.rule = i;
            self.channels.grip = 0;
        }
        let disabled = book["enabled"] == false || book["rules"][i]["enabled"] == false;
        let blocked = book["extra"].as_u64().unwrap_or(0) == 0
            && book["donor"].as_str().is_none_or(str::is_empty);
        if disabled {
            ui.label("已停用");
        } else if blocked {
            ui.colored_label(Color32::GOLD, "未分配点数 · 请打开预算");
        } else if let Some((
            tick,
            start,
            ticks,
            count,
            n,
            inputs,
            slot,
            outcome,
            short,
            paid,
            extra,
        )) = active
        {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    if outcome == Outcome::Full {
                        MINT
                    } else {
                        Color32::GOLD
                    },
                    result(outcome),
                );
                if ui.small_button(format!("{tick} t 触发")).clicked() {
                    jump = Some(tick.min(last));
                }
                ui.label(format!("发射 {start} t"));
            });
            if book["rules"][i]["pattern"].is_object() {
                ui.label(format!("{inputs} 个输入  ·  {n} 个起点"));
                let scope = if book["rules"][i]["pattern"]["motion"].is_object() {
                    "整批"
                } else {
                    "每处"
                };
                ui.label(format!("{scope}峰值 {count} 点 · 持续 {ticks} 刻"));
            } else {
                ui.label(format!("{n} 点 × {count} 粒 × {ticks} 刻"));
            }
            ui.colored_label(DIM, format!("调配 {paid}  ·  新增 {extra}"));
            if let Some(t) = short {
                ui.colored_label(Color32::GOLD, format!("第 {t} 刻起无法完整发出"));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("‹").clicked() {
                    edit.focus((edit.anchor.min(n - 1) + n - 1) % n, None);
                }
                ui.label(format!("起点 {} / {n}", edit.anchor.min(n - 1) + 1));
                if ui.small_button("›").clicked() {
                    edit.focus((edit.anchor + 1) % n, None);
                }
                if !book["rules"][i]["pattern"].is_object() && button(ui, "只用此位") {
                    book["rules"][i]["slots"] = json!([slot]);
                    edit.focus(0, None);
                    edit.local = false;
                }
            });
        } else {
            ui.colored_label(Color32::GOLD, "没有触发点 · 请检查轨迹和触发条件");
        }
        if book["rules"][i]["slots"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
            && button(ui, "恢复全部位置")
        {
            book["rules"][i].as_object_mut().unwrap().remove("slots");
        }
        ui.horizontal_wrapped(|ui| {
            for (n, label) in [(0, "全部"), (1, "只看本批"), (2, "只看本实例")] {
                hit(ui.selectable_value(&mut edit.solo, n, label), label);
            }
        });
        let mut show = !edit.hide;
        ui.checkbox(&mut show, "显示触发点和子轨迹");
        edit.hide = !show;
        ui.separator();
        ui.collapsing("逐批检查", |ui| {
            for b in list.iter().filter(|b| b.rule == i).take(128) {
                if ui
                    .small_button(format!(
                        "{} t · {} 点 · {}",
                        b.tick,
                        b.anchors.len(),
                        result(b.outcome)
                    ))
                    .clicked()
                {
                    jump = Some(b.start.min(last));
                }
            }
        });
        if len < 16 && button(ui, "＋ 接续子粒子") {
            edit.rule = book["rules"].as_array().unwrap().len();
            edit.focus(0, None);
            edit.local = false;
            edit.part = 1;
            book["rules"]
                .as_array_mut()
                .unwrap()
                .push(json!({"on":"child_end","parent":i,"style":"flash"}));
        }
        let rules = book["rules"].as_array_mut().unwrap();
        if rules.iter().any(|r| r["parent"] == i) {
            ui.small("移除前请先删除引用它的后续规则。");
        } else if button(ui, "删除规则") {
            rules.remove(i);
            edit.rule = i.saturating_sub(1);
            edit.focus(0, None);
            edit.local = false;
            for r in &mut *rules {
                if let Some(p) = r["parent"].as_u64()
                    && p > i as u64
                {
                    r["parent"] = json!(p - 1);
                }
            }
            if rules.is_empty() {
                stream.as_object_mut().unwrap().remove("events");
            }
        }
        if let Some(t) = jump {
            self.jump(t);
        }
    }
    pub(in crate::studio) fn events_inspector(&mut self, ui: &mut Ui) {
        self.emission_picker(ui);
        if !self.events_open() {
            return;
        }
        let row = self.selected;
        let owner = self.doc["id"].as_str().unwrap().to_owned();
        let info = self
            .active_batch()
            .map(|(_, b)| instances::Info::read(b, &self.channels.events, self.tick));
        let edit = &mut self.channels.events;
        let i = edit.rule;
        let saved = self
            .effect
            .particle_events(self.doc["emitters"][row]["id"].as_str().unwrap())
            .iter()
            .filter(|b| b.rule == i)
            .map(|b| b.saved)
            .sum();
        let donors = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| {
                let id = v["id"].as_str()?;
                self.effect
                    .can_lend(id)
                    .then(|| (id.to_owned(), v["label"].as_str().unwrap_or(id).to_owned()))
            })
            .collect::<Vec<_>>();
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let stream = &mut self.doc["emitters"][row]["emission"];
        if !stream["events"]["rules"][i].is_object() {
            ui.label("左侧添加规则后，在这里指定触发条件和可用点数。");
            return;
        }
        let book = &mut stream["events"];
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.spacing_mut().button_padding.x = 3.;
            for (n, name) in [
                (0, "触发"),
                (1, "发射器"),
                (3, "子图案"),
                (4, "实例"),
                (5, "外观"),
                (2, "预算"),
            ] {
                hit(ui.selectable_value(&mut edit.part, n, name), name);
            }
        });
        ui.separator();
        let mut jump = None;
        ui.push_id((row, i), |ui| match edit.part {
            0 => trigger_ui(ui, &mut book["rules"][i], i),
            1 if book["rules"][i]["pattern"].is_object() => {
                ui.label("此规则正在播放子图案。");
                if button(ui, "编辑子图案") {
                    edit.part = 3;
                }
                if button(ui, "改用普通发射器") {
                    book["rules"][i].as_object_mut().unwrap().remove("pattern");
                }
            }
            1 => appearance(ui, &mut book["rules"][i]),
            5 => looks::inspector(ui, &mut book["rules"][i], edit, saved),
            4 => {
                instances::inspector(ui, &mut book["rules"][i], edit, info);
                if !edit.local
                    && let Some(motion) = book["rules"][i]["pattern"]
                        .get_mut("motion")
                        .filter(|m| m.is_object())
                    && let Some(t) =
                        crate::studio::bones::inline_physics(ui, motion, self.tick, duration, false)
                {
                    jump = Some(t);
                }
            }
            3 => patterns::inspector(
                ui,
                &mut book["rules"][i],
                edit,
                &mut self.workspace.project,
                &owner,
                &mut self.message,
            ),
            _ => budget(ui, book, &donors),
        });
        if let Some(t) = jump {
            self.jump(t);
            return;
        }
        if edit.part == 2 {
            ui.separator();
            let id = self.doc["emitters"][row]["id"].as_str().unwrap();
            let list = self.effect.particle_events(id);
            let (n, x) = list
                .iter()
                .fold((0, 0), |(a, b), v| (a + v.borrowed, b + v.extra));
            ui.colored_label(MINT, format!("全层调配 {n} · 新增 {x}"));
            ui.label(format!(
                "本刻二次发射 {} 点",
                self.effect.child_samples(id, self.tick).len()
            ));
        }
    }
}
