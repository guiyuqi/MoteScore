use super::*;

fn template(i: usize) -> Value {
    match i {
        1 => json!({"arrival":60,"period":20,"lead":41,
            "progress":{"keyframes":[{"tick":0,"value":0.,"easing":"ease_in"},{"tick":21,"value":0.13},{"tick":52,"value":0.52,"easing":"ease_out"},{"tick":66,"value":0.61,"easing":"ease_in"},{"tick":83,"value":0.78,"easing":"ease_out"},{"tick":100,"value":1.}]},
            "spread":{"keyframes":[{"tick":0,"value":1.},{"tick":50,"value":0.72},{"tick":88,"value":0.18},{"tick":100,"value":0.}]}}),
        2 => {
            json!({"progress":{"keyframes":[{"tick":0,"value":0.},{"tick":22,"value":0.15,"easing":"ease_in"},{"tick":51,"value":0.45},{"tick":80,"value":0.87,"easing":"ease_out"},{"tick":100,"value":1.}]},
        "spread":{"keyframes":[{"tick":0,"value":0.18},{"tick":100,"value":0.05}]}})
        }
        3 => json!({"arrival":78,"period":9,"lead":11,"closing":183,
        "progress":{"keyframes":[{"tick":0,"value":0.,"easing":"ease_out"},{"tick":31,"value":0.39,"easing":"ease_in"},{"tick":55,"value":0.46},{"tick":83,"value":0.88,"easing":"ease_out"},{"tick":100,"value":1.}]}}),
        _ => json!({}),
    }
}
pub(super) fn guides(doc: &Value) -> Vec<(usize, usize)> {
    let mut rows = vec![];
    for (i, l) in doc["emitters"].as_array().unwrap().iter().enumerate() {
        let p = &l["emission"];
        if l["enabled"] == false || p["enabled"] != true || p["mode"] == "native" {
            continue;
        }
        if let Some(ops) = p["behaviors"].as_array() {
            for (j, b) in ops.iter().enumerate() {
                if b["kind"] == "guide" && b["enabled"] != false {
                    rows.push((i, j))
                }
            }
        }
    }
    rows
}
impl Studio {
    pub(super) fn tempo_panel(&mut self, ui: &mut Ui) {
        let rows = guides(&self.doc);
        if rows.is_empty() {
            ui.label("先在编排中添加「跟随路径」。");
            return;
        }
        if button(ui, "节奏练习") {
            self.channels.presets = !self.channels.presets;
        }
        if self.channels.presets {
            self.tempo_lessons(ui, &rows);
        }
        self.tempo_settings(ui, &rows);
    }
    fn tempo_lessons(&mut self, ui: &mut Ui, rows: &[(usize, usize)]) {
        ui.label(format!("替换 {} 条已启用路径的节奏", rows.len()));
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["等距行进", "双流合星", "一线收束", "同步回归"]
                .iter()
                .enumerate()
            {
                if button(ui, name) {
                    for &(layer, j) in rows {
                        self.doc["emitters"][layer]["emission"]["behaviors"][j]["tempo"] =
                            template(i);
                    }
                    self.finish_edit();
                    self.message = format!("已给 {} 条路径应用「{name}」", rows.len());
                }
            }
        });
    }
}

use mcfx::effect::{Arrival, GuideMotion, GuideSummary};
use std::collections::BTreeSet;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
pub(super) enum Graph {
    #[default]
    Progress,
    Speed,
    Spread,
    Weight,
}
#[derive(Default)]
pub(super) struct Editor {
    pub(super) graph: Graph,
    pub(super) key: usize,
    first: u32,
    step: u32,
    lead: u32,
    style: usize,
    except: BTreeSet<(String, usize)>,
    report: Option<(Vec<u8>, Vec<Report>)>,
}
struct Report {
    layer: usize,
    index: usize,
    summary: GuideSummary,
}
pub(super) fn name(doc: &Value, i: usize, j: usize) -> String {
    let l = &doc["emitters"][i];
    format!(
        "{} · #{}",
        l["label"]
            .as_str()
            .unwrap_or_else(|| l["id"].as_str().unwrap()),
        j + 1
    )
}
fn clock_controls(ui: &mut Ui, original: &Value, tick: u32, last: u32) -> Option<Value> {
    let mut c = original.clone();
    if !c.is_object() {
        c = json!({});
    }
    let mut choice = if !original.is_object() {
        0
    } else if c["duration"].is_number() {
        2
    } else if c["speed"].is_number() {
        3
    } else if c["arrival"].is_number() {
        4
    } else {
        1
    };
    let old = choice;
    ui.horizontal_wrapped(|ui| {
        for (i, label) in ["原参数", "等弧长", "定时", "定速", "到拍"]
            .iter()
            .enumerate()
        {
            super::super::assembly::hit(ui.selectable_value(&mut choice, i, *label), label);
        }
    });
    if choice == 0 {
        return (old != 0).then_some(Value::Null);
    }
    if old != choice {
        for k in ["duration", "speed", "arrival", "period", "lead", "closing"] {
            c.as_object_mut().unwrap().remove(k);
        }
        match choice {
            2 => c["duration"] = json!(20),
            3 => {
                c.as_object_mut().unwrap().remove("progress");
                c["speed"] = json!(0.25);
            }
            4 => c["arrival"] = json!(tick),
            _ => (),
        }
    }
    match choice {
        1 => {
            ui.label("按实际可用的行为时长走完整条路径。");
        }
        2 => {
            let mut n = c["duration"].as_u64().unwrap();
            if ui
                .add(
                    egui::DragValue::new(&mut n)
                        .range(1..=72000)
                        .suffix(" 刻走完"),
                )
                .changed()
            {
                c["duration"] = json!(n)
            }
        }
        3 => {
            let mut v = c["speed"].as_f64().unwrap();
            if ui
                .add(
                    egui::DragValue::new(&mut v)
                        .range(0.0001..=1e6)
                        .speed(0.005)
                        .max_decimals(4)
                        .suffix(" 格 / 刻"),
                )
                .changed()
            {
                c["speed"] = json!(v)
            }
            ui.label("定速会清除变速曲线，末步只走剩余距离。");
        }
        4 => {
            let mut t = c["arrival"].as_u64().unwrap();
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::DragValue::new(&mut t)
                            .range(0..=72000)
                            .prefix("首拍 "),
                    )
                    .changed()
                {
                    c["arrival"] = json!(t)
                }
                if ui.small_button("用当前刻").clicked() {
                    c["arrival"] = json!(tick);
                    t = tick as u64;
                }
            });
            let mut n = c["period"].as_u64().unwrap_or(0);
            if ui
                .add(
                    egui::DragValue::new(&mut n)
                        .range(0..=72000)
                        .prefix("周期 ")
                        .suffix(" 刻 · 0 单次"),
                )
                .changed()
            {
                if n > 0 {
                    c["period"] = json!(n)
                } else {
                    for k in ["period", "lead", "closing"] {
                        c.as_object_mut().unwrap().remove(k);
                    }
                }
            }
            if n > 0 {
                let mut lead = c["lead"].as_u64().unwrap_or(1);
                if ui
                    .add(
                        egui::DragValue::new(&mut lead)
                            .range(1..=72000)
                            .prefix("最短行程 ")
                            .suffix(" 刻"),
                    )
                    .changed()
                {
                    c["lead"] = json!(lead)
                }
                let mut close = c["closing"].is_number();
                if ui.checkbox(&mut close, "收尾拍 · 允许提前引导").changed() {
                    if close {
                        c["closing"] = json!((last as u64).max(t));
                    } else {
                        c.as_object_mut().unwrap().remove("closing");
                    }
                }
                if close {
                    let mut end = c["closing"].as_u64().unwrap();
                    if ui
                        .add(
                            egui::DragValue::new(&mut end)
                                .range(t..=72000)
                                .prefix("末拍 "),
                        )
                        .changed()
                        || end < t
                    {
                        c["closing"] = json!(end.max(t));
                    }
                }
            }
        }
        _ => (),
    }
    (c != *original).then_some(c)
}
impl Studio {
    pub(in crate::studio) fn open_tempo(&mut self) {
        self.channels.detail = 3;
        self.channels.rhythm.graph = Graph::Progress;
    }
    pub(in crate::studio) fn tempo_open(&self) -> bool {
        self.motion_open() && self.channels.detail == 3
    }
    pub(in crate::studio) fn tempo_probe(&self) -> Option<GuideMotion> {
        if !self.tempo_open() {
            return None;
        }
        let id = self.doc["emitters"][self.selected]["id"].as_str()?;
        self.effect
            .guide_motion(id, self.channels.behavior, &self.motion_trace()?)
    }
    fn tempo_settings(&mut self, ui: &mut Ui, rows: &[(usize, usize)]) {
        ui.separator();
        let mut next = None;
        let active = (self.selected, self.channels.behavior);
        let label = if rows.contains(&active) {
            name(&self.doc, active.0, active.1)
        } else {
            "选择引导路径".into()
        };
        egui::ComboBox::from_id_salt("path_picker")
            .width(ui.available_width() - 12.)
            .selected_text(label)
            .show_ui(ui, |ui| {
                for &(i, j) in rows {
                    if ui
                        .selectable_label(active == (i, j), name(&self.doc, i, j))
                        .clicked()
                    {
                        next = Some((i, j));
                    }
                }
            });
        if let Some((i, j)) = next {
            self.focus_node(Node::Layer(i));
            self.channels.behavior = j;
            self.channels.pinned = None;
            self.channels.rhythm.key = 0;
            self.channels.page = 1;
            self.open_tempo();
            return;
        }
        if rows.contains(&active) {
            let op = &self.doc["emitters"][active.0]["emission"]["behaviors"][active.1];
            let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
            if let Some(c) = clock_controls(ui, &op["tempo"], self.tick, last) {
                let b = &mut self.doc["emitters"][active.0]["emission"]["behaviors"][active.1];
                if c.is_null() {
                    b.as_object_mut().unwrap().remove("tempo");
                } else {
                    b["tempo"] = c;
                }
                self.channels.rhythm.key = 0;
                self.finish_edit();
            }
        }
    }
    pub(in crate::studio) fn tempo_inspector(&mut self, ui: &mut Ui) {
        let rows = guides(&self.doc);
        let active = (self.selected, self.channels.behavior);
        if rows.is_empty() {
            ui.label("请在编排中添加路径引导。");
            return;
        }
        if rows.contains(&active) {
            if self.doc["emitters"][active.0]["emission"]["behaviors"][active.1]["tempo"]
                .is_object()
            {
                ui.colored_label(MINT, "运动曲线");
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [
                        (Graph::Progress, "进度"),
                        (Graph::Speed, "速度"),
                        (Graph::Spread, "束宽"),
                        (Graph::Weight, "强度"),
                    ] {
                        if super::super::assembly::hit(
                            ui.selectable_value(&mut self.channels.rhythm.graph, mode, label),
                            label,
                        ) {
                            self.channels.rhythm.key = 0;
                        }
                    }
                });
                ui.colored_label(
                    DIM,
                    match self.channels.rhythm.graph {
                        Graph::Progress => "纵轴为已走距离占比，横段为停驻。",
                        Graph::Speed => "拖动速度柱调分段均速，面积自动归一。",
                        Graph::Spread => "宽度倍率 0–4 倍，基础宽度在编排设置。",
                        Graph::Weight => "只调整跟随力度。",
                    },
                );
            }
            self.edit_motion_key(ui);
            if let Some(r) = self.tempo_probe() {
                ui.separator();
                ui.colored_label(MINT, format!("引导 {} 至 {} 刻", r.start, r.due));
                ui.label(format!(
                    "弧长 {:.2} 格 · 均速 {:.3}",
                    r.length, r.mean_speed
                ));
                ui.label(format!("实走 {:.2} · 峰速 {:.3}", r.traveled, r.peak_speed));
                ui.label(format!(
                    "末端偏差 {:.3} 格 · 最大偏差 {:.3}",
                    r.end_error, r.max_error
                ));
                if !r.speeds.is_empty() {
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 47.),
                        egui::Sense::click(),
                    );
                    let paint = ui.painter_at(rect);
                    paint.rect_filled(rect, 4, crate::studio::INK);
                    let n = r.speeds.len() as f32;
                    let top = r.mean_speed.max(r.peak_speed).max(1e-6);
                    let y = |v: f64| rect.bottom() - (rect.height() - 4.) * (v / top) as f32;
                    for (i, &v) in r.speeds.iter().enumerate() {
                        let x = rect.left() + (i as f32 + 0.5) / n * rect.width();
                        paint.vline(
                            x,
                            y(v)..=rect.bottom(),
                            (
                                (rect.width() / n - 1.).max(1.),
                                if v > r.mean_speed * 1.5 {
                                    Color32::GOLD
                                } else {
                                    MINT
                                },
                            ),
                        );
                    }
                    paint.hline(rect.x_range(), y(r.mean_speed), (1., DIM));
                    if let Some(p) = response.hover_pos() {
                        let j = (((p.x - rect.left()) / rect.width() * n) as usize)
                            .min(r.speeds.len() - 1);
                        let t = r.start + j as u32 + 1;
                        if response.clicked() {
                            self.pin_tick(t);
                        }
                        response.on_hover_text(format!(
                            "{t} 刻 · {:.3} 格 / 刻 · 点击定位",
                            r.speeds[j]
                        ));
                    }
                }
                if r.arrival != Arrival::OnTime {
                    ui.colored_label(
                        Color32::GOLD,
                        match r.arrival {
                            Arrival::CutShort => format!("行程截断，最多到第 {} 刻", r.last),
                            Arrival::MissedBeat => "起步时已错过该拍".into(),
                            _ => "偏离终点，检查跟随力度和叠加行为".into(),
                        },
                    );
                }
                ui.horizontal(|ui| {
                    if ui.small_button("看峰速").clicked() {
                        self.pin_tick(r.peak_tick);
                    }
                    if ui.small_button("看到达").clicked() {
                        self.pin_tick(r.due.clamp(r.start, r.last));
                    }
                    if self.channels.pinned.is_some() && ui.small_button("解锁").clicked() {
                        self.channels.pinned = None;
                    }
                });
                ui.colored_label(DIM, "金点沿线拖动 · 双击加拍\n冷色慢，暖色快 · Alt 选实轨");
            } else {
                ui.colored_label(Color32::GOLD, "该粒子没有进入引导窗口。");
            }
        }
        ui.separator();
        self.sync_paths(ui, &rows);
        self.analyze_tempo(ui, &rows);
    }
    fn pin_tick(&mut self, t: u32) {
        if let Some(tr) = self.motion_trace() {
            self.channels.pinned = Some((
                self.doc["emitters"][self.selected]["id"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                tr.released,
                tr.ordinal,
            ));
            self.jump(t);
        }
    }
    fn sync_paths(&mut self, ui: &mut Ui, rows: &[(usize, usize)]) {
        let ed = &mut self.channels.rhythm;
        if ed.step == 0 {
            ed.first = self.tick;
            ed.step = 10;
            ed.lead = 5;
        }
        let mut chosen = vec![];
        let mut apply = false;
        let toggle = egui::CollapsingHeader::new("多路径同步")
            .id_salt("tempo_sync")
            .show(ui, |ui| {
                for &(i, j) in rows {
                    let key = (
                        self.doc["emitters"][i]["id"].as_str().unwrap().to_owned(),
                        j,
                    );
                    let mut on = !ed.except.contains(&key);
                    if ui.checkbox(&mut on, name(&self.doc, i, j)).changed() {
                        if on {
                            ed.except.remove(&key);
                        } else {
                            ed.except.insert(key);
                        }
                    }
                    if on {
                        chosen.push((i, j));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for (k, label) in ["齐到", "分波", "接力", "向外", "向内"].iter().enumerate()
                    {
                        super::super::assembly::hit(
                            ui.selectable_value(&mut ed.style, k, *label),
                            label,
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut ed.first)
                            .range(0..=72000)
                            .prefix("首拍 "),
                    );
                    if ui.small_button("当前刻").clicked() {
                        ed.first = self.tick;
                    }
                });
                if ed.style > 0 {
                    ui.add(
                        egui::DragValue::new(&mut ed.step)
                            .range(1..=72000)
                            .prefix("间隔 ")
                            .suffix(" 刻"),
                    );
                }
                if ed.style == 1 {
                    ui.add(
                        egui::DragValue::new(&mut ed.lead)
                            .range(1..=72000)
                            .prefix("最短行程 "),
                    );
                }
                ui.label(
                    [
                        "指定同一效果刻到达",
                        "不同批次赶上下一拍",
                        "按路径列表顺序错开",
                        "按终点离原点由近到远",
                        "按终点离原点由远到近",
                    ][ed.style],
                );
                if !chosen.is_empty() {
                    apply = button(ui, "应用同步");
                }
            });
        super::super::assembly::hit(toggle.header_response, "多路径同步");
        if !apply {
            return;
        }
        if ed.style >= 3 {
            let radius = |(i, j): &(usize, usize)| {
                let b = &self.doc["emitters"][*i]["emission"]["behaviors"][*j];
                let id = self.doc["emitters"][*i]["id"].as_str().unwrap();
                let anchor = self
                    .effect
                    .next_emission(id, 0)
                    .and_then(|t| self.effect.particle_trace(id, t, 0))
                    .and_then(|tr| tr.path.get(tr.windows[*j].0 as usize).copied())
                    .unwrap_or_default();
                let target: [f64; 3] =
                    serde_json::from_value(b["target"].clone()).unwrap_or_default();
                (0..3)
                    .map(|k| (target[k] + if b["shared"] == true { 0. } else { anchor[k] }).powi(2))
                    .sum::<f64>()
            };
            let mut order: Vec<_> = chosen.iter().map(|p| (*p, radius(p))).collect();
            order.sort_by(|a, b| a.1.total_cmp(&b.1));
            if ed.style == 4 {
                order.reverse();
            }
            chosen = order.into_iter().map(|p| p.0).collect();
        }
        if ed.style >= 2
            && ed
                .first
                .saturating_add((chosen.len() as u32 - 1).saturating_mul(ed.step.max(1)))
                > 72000
        {
            self.message = "末拍超出范围，请缩短间隔".into();
            return;
        }
        for (k, &(i, j)) in chosen.iter().enumerate() {
            let b = &mut self.doc["emitters"][i]["emission"]["behaviors"][j];
            let mut c = json!({"arrival":ed.first});
            for field in ["progress", "spread"] {
                if b["tempo"][field].is_object() {
                    c[field] = b["tempo"][field].clone();
                }
            }
            if ed.style == 1 {
                c["period"] = json!(ed.step.max(1));
                c["lead"] = json!(ed.lead.max(1));
            } else if ed.style >= 2 {
                c["arrival"] = json!(ed.first + k as u32 * ed.step.max(1));
            }
            b["tempo"] = c;
        }
        self.finish_edit();
        self.scan_tempo(&chosen);
    }
    fn scan_tempo(&mut self, rows: &[(usize, usize)]) {
        let mut reports = vec![];
        let mut remaining = 10000;
        for &(i, j) in rows {
            let id = self.doc["emitters"][i]["id"].as_str().unwrap();
            if let Some(summary) = self.effect.guide_summary(id, j, remaining) {
                remaining -= summary.total;
                reports.push(Report {
                    layer: i,
                    index: j,
                    summary,
                });
            }
        }
        self.channels.rhythm.report = Some((self.snapshot.clone(), reports));
    }
    fn analyze_tempo(&mut self, ui: &mut Ui, rows: &[(usize, usize)]) {
        if button(ui, "分析全部路径") {
            self.scan_tempo(rows);
        }
        let mut focus = None;
        if let Some((snapshot, reports)) = &self.channels.rhythm.report {
            if *snapshot != self.snapshot {
                ui.label("工程已有变化，请重新分析。");
                return;
            }
            for r in reports {
                ui.push_id((r.layer, r.index), |ui| {
                    let s = &r.summary;
                    let fails = s.cut + s.missed + s.off;
                    ui.colored_label(
                        if fails > 0 || s.limited {
                            Color32::GOLD
                        } else {
                            MINT
                        },
                        format!(
                            "{}  到拍 {}/{}",
                            name(&self.doc, r.layer, r.index),
                            s.total - fails,
                            s.total
                        ),
                    );
                    if s.limited {
                        ui.label("已达一万条分析上限，仅显示抽查结果。");
                    }
                    if fails > 0 {
                        ui.label(format!(
                            "错拍 {} · 截断 {} · 偏离 {}",
                            s.missed, s.cut, s.off
                        ));
                        if let Some((t, k)) = s.first_issue
                            && ui.small_button("定位第一处问题").clicked()
                        {
                            focus = Some((r.layer, r.index, t, k, t));
                        }
                    }
                    if let Some((t, k)) = s.fastest
                        && ui
                            .link(format!("峰速 {:.3} · 第 {} 刻", s.peak, s.peak_tick))
                            .clicked()
                    {
                        focus = Some((r.layer, r.index, t, k, s.peak_tick));
                    }
                    ui.label(format!("急跳 {} · 停驻 {} 步", s.jumps, s.pauses))
                        .on_hover_text(
                            "位移大于均速三倍且超过 0.05 格计急跳，少于 0.001 格计停驻。",
                        );
                    ui.collapsing(format!("到达分布 · {} 拍", s.beats.len()), |ui| {
                        for (t, n) in s.beats.iter().take(80) {
                            ui.label(format!("{t} 刻  ·  {n} 颗"));
                        }
                        if s.beats.len() > 80 {
                            ui.label("仅列前 80 拍");
                        }
                    });
                });
            }
        }
        if let Some((i, j, t, k, at)) = focus {
            self.focus_node(Node::Layer(i));
            self.channels.behavior = j;
            self.channels.pinned = Some((
                self.doc["emitters"][i]["id"].as_str().unwrap().to_owned(),
                t,
                k,
            ));
            self.jump(at);
        }
    }
}
