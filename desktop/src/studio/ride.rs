//! One inspector for routes, their local passengers and offline event clips.
use super::{DIM, MINT, Studio, Tab, assembly::button};
use eframe::egui::{self, ComboBox, DragValue, Ui};
use mcfx::effect::ride::{
    Easing, Key, Member, Response, Track, Trigger,
    edit::{self, Edit},
};
use serde_json::{Value, json};
mod audit;
mod clips;
mod component;
mod cues;
mod rhythm;
mod score;
#[derive(Default, Clone, Copy, Eq, PartialEq)]
pub(super) enum Page {
    #[default]
    Cue,
    Socket,
    Score,
    Clips,
    Audit,
    Rhythm,
    Component,
}
mod lane;
mod modulation;
mod viewport;
#[derive(Default)]
pub(super) struct Desk {
    pub open: bool,
    pub track: usize,
    pub key: usize,
    pub cue: usize,
    pub events: bool,
    pub drag: Option<viewport::Drag>,
    members: bool,
    signal: modulation::Editor,
    component: component::Editor,
    pub page: Page,
    instance: String,
    pub delay: Option<lane::Delay>,
    pub return_tick: Option<u32>,
    audit: audit::Audit,
    rhythm: rhythm::Rhythm,
    rack: clips::Rack,
    slide: Option<clips::Slide>,
    target: usize,
    #[cfg(test)]
    lane_rect: Option<egui::Rect>,
    pub retime: Option<(usize, u32, String, u32)>,
}
fn label(v: &Value) -> String {
    v["label"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| v["id"].as_str())
        .unwrap_or("未命名")
        .to_owned()
}
fn options(d: &Value, k: &str) -> Vec<(String, String)> {
    d[k].as_array()
        .into_iter()
        .flatten()
        .map(|v| (v["id"].as_str().unwrap_or("").to_string(), label(v)))
        .collect()
}
fn select(ui: &mut Ui, id: &str, name: &mut String, rows: &[(String, String)]) -> bool {
    let mut changed = false;
    ComboBox::from_id_salt(id)
        .width(175.)
        .selected_text(
            rows.iter()
                .find(|v| &v.0 == name)
                .map_or("选择图层", |v| v.1.as_str()),
        )
        .show_ui(ui, |ui| {
            for (k, title) in rows {
                changed |= ui.selectable_value(name, k.clone(), title).changed();
            }
        });
    changed
}
fn response_picker(ui: &mut Ui, d: &Value, track: &str, cursor: &mut usize) -> Option<usize> {
    let rows = d["responses"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, v)| v["source"] == track)
        .map(|(i, v)| {
            let name = d["emitters"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|e| e["id"] == v["target"])
                .map_or_else(|| v["target"].as_str().unwrap_or("?").to_owned(), label);
            (i, name)
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return None;
    }
    let mut row = rows.iter().position(|v| v.0 == *cursor).unwrap_or(0);
    ComboBox::from_id_salt("response_name")
        .width(221.)
        .show_index(ui, &mut row, rows.len(), |i| {
            format!("响应层   {}", rows[i].1)
        });
    *cursor = rows[row].0;
    Some(*cursor)
}
fn vector(ui: &mut Ui, v: &mut [f64; 3]) -> bool {
    let mut change = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (x, name) in v.iter_mut().zip(["X", "Y", "Z"]) {
            change |= ui
                .add(DragValue::new(x).speed(0.02).prefix(name).max_decimals(3))
                .changed();
        }
    });
    change
}
fn unique(d: &Value, prefix: &str) -> String {
    (1..=200)
        .map(|i| format!("{prefix}{i}"))
        .find(|id| {
            ["rides", "responses", "modulators"].iter().all(|k| {
                !d[k]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|v| v["id"] == *id)
            })
        })
        .unwrap()
}
fn new_uid(keys: &[Key], tick: u32) -> Option<u32> {
    let ids = keys
        .iter()
        .map(|k| k.uid.unwrap_or(k.tick))
        .collect::<std::collections::HashSet<_>>();
    if !ids.contains(&tick) {
        return None;
    }
    (72000..=u32::MAX).find(|x| !ids.contains(x))
}
fn trigger(k: Trigger) -> &'static str {
    match k {
        Trigger::Touch => "触及水面",
        Trigger::Leave => "离开水面",
        Trigger::Enter => "进入范围",
        Trigger::Exit => "离开范围",
        Trigger::Speed => "速度超过",
        Trigger::Arrive => "到达终点",
        Trigger::End => "动作结束",
    }
}
fn ease(e: Easing) -> &'static str {
    match e {
        Easing::Smooth => "平滑",
        Easing::Linear => "线性",
        Easing::EaseIn => "渐入",
        Easing::EaseOut => "渐出",
        Easing::Step => "保持",
    }
}
impl Studio {
    pub(super) fn ride_open(&self) -> bool {
        self.tab == Tab::Life && self.ride.open
    }
    pub(super) fn modulating(&self) -> bool {
        self.ride_open() && self.ride.signal.open
    }
    pub(super) fn focus_modulation(&mut self) {
        self.open_ride();
        self.ride.page = Page::Cue;
        self.ride.events = false;
        self.ride.signal.open = true;
        self.message =
            "调制   ·   拖动青色风源和方向   ·   曲线双击加点   ·   滚轮调整时间轴".into();
    }
    pub(super) fn focus_first_clip(&mut self) -> bool {
        let Some(event) = self.doc["response_clips"][0]["events"][0].as_str() else {
            return false;
        };
        let Some(cue) = self.doc["responses"]
            .as_array()
            .and_then(|r| r.iter().position(|v| v["id"] == event))
        else {
            return false;
        };
        let source = &self.doc["responses"][cue]["source"];
        let Some(index) = self.doc["rides"]
            .as_array()
            .and_then(|r| r.iter().position(|v| v["id"] == *source))
        else {
            return false;
        };
        self.ride.track = index;
        self.ride.cue = cue;
        self.ride.instance = self
            .effect
            .ride_plan
            .instances
            .iter()
            .filter(|h| h.event == event)
            .min_by_key(|h| h.contact.tick.abs_diff(self.tick))
            .map(|h| h.key.clone())
            .unwrap_or_default();
        self.ride.page = Page::Clips;
        self.ride.rack.expanded = true;
        self.ride.signal.open = false;
        self.ride.events = true;
        true
    }
    pub(super) fn open_ride(&mut self) {
        self.choose_tab(Tab::Life);
        self.ride.open = true;
        if let Some(r) = self.current_ride() {
            self.ride.key = r
                .keys
                .iter()
                .enumerate()
                .min_by_key(|(_, k)| k.tick.abs_diff(self.tick))
                .map_or(0, |(i, _)| i);
        } else {
            self.message = "新建轨迹或选中有位移关键帧的图层，提取共同位移".into();
        }
        self.tools.load = false;
        self.running = false;
    }
    // The outer property inspector validates the result and coalesces a whole
    // slider gesture into one history entry using Studio::drag_start.
    fn ride_property(&mut self, op: Edit) {
        match edit::apply(&self.doc, clips::synchronize(&self.doc, vec![op])) {
            Ok(next) => {
                self.doc = next;
                self.running = false;
            }
            Err(e) => self.message = format!("轨迹未修改  {e:#}"),
        }
    }
    pub(super) fn ride_apply(&mut self, ops: Vec<Edit>) -> bool {
        match edit::apply(&self.doc, clips::synchronize(&self.doc, ops)) {
            Err(e) => {
                self.message = format!("轨迹未修改  {e:#}");
                false
            }
            Ok(next) => {
                self.doc = next;
                if let Ok(saved) = self.validate_edit() {
                    if let Some(prev) = saved {
                        self.remember(prev)
                    }
                    self.running = false;
                    let count = self
                        .effect
                        .ride_plan
                        .cues
                        .iter()
                        .filter(|c| c.active)
                        .count();
                    self.message = format!(
                        "轨迹已更新   ·   {count} 个有效响应   ·   峰值 {}   ·   Ctrl+Z 撤销",
                        self.effect.counts.peak
                    );
                    true
                } else {
                    false
                }
            }
        }
    }
    pub(super) fn ride_header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 4.;
            ui.spacing_mut().item_spacing.x = 2.;
            ui.colored_label(MINT, "共享轨迹");
            for (i, title) in ["航线", "成员", "事件", "调制", "组件"].iter().enumerate()
            {
                let active = if self.ride.page == Page::Component {
                    i == 4
                } else if self.ride.signal.open {
                    i == 3
                } else if self.ride.events {
                    i == 2
                } else {
                    usize::from(self.ride.members) == i
                };
                if super::assembly::hit(ui.selectable_label(active, *title), title) {
                    self.ride.members = i == 1;
                    self.ride.events = i == 2;
                    self.ride.signal.open = i == 3;
                    self.ride.signal.cancel();
                    self.ride.component.cancel();
                    if i == 3 {
                        self.message = "调制   ·   拖动青色风源和方向   ·   曲线双击加点".into();
                    }
                    self.ride.page = if i == 4 { Page::Component } else { Page::Cue };
                    self.ride.slide = None;
                    self.ride.drag = None;
                    self.ride.delay = None;
                    self.ride.retime = None;
                }
            }
        });
        if self.ride.events {
            ui.horizontal_wrapped(|ui| {
                // Six event tabs fit on one row in the 960 px layout.
                ui.spacing_mut().button_padding.x = 6.;
                ui.spacing_mut().item_spacing.x = 3.;
                for (page, name) in [
                    (Page::Cue, "触发"),
                    (Page::Socket, "挂点"),
                    (Page::Clips, "片段"),
                    (Page::Score, "实例"),
                    (Page::Audit, "对照"),
                    (Page::Rhythm, "节奏"),
                ] {
                    let response = ui.selectable_value(&mut self.ride.page, page, name);
                    super::assembly::hit(response.clone(), name);
                    if response.changed() {
                        self.ride.slide = None;
                        self.ride.drag = None;
                        self.ride.delay = None;
                        if page == Page::Audit
                            && let Some(i) = self.effect.ride_plan.instances.iter().find(|i| {
                                i.key == self.ride.instance
                                    && self.doc["responses"][self.ride.cue]["id"] == i.event
                            })
                        {
                            self.ride.audit.select(i.occurrence);
                        }
                    }
                }
            });
        }
    }
    pub(super) fn ride_ribbon(&mut self, ui: &mut Ui) {
        if self.ride.page == Page::Component {
            return self.component_ribbon(ui);
        }
        if self.modulating() {
            self.signal_ribbon(ui);
            return;
        }
        super::ribbon::group(ui, "运动与联动", |ui| {
            if button(ui, "新轨迹") {
                self.add_ride(false)
            }
            if button(ui, "提取共同位移") {
                self.add_ride(true)
            }
            if button(ui, "添加响应") {
                self.ride.events = true;
                self.ride.page = Page::Cue;
                self.ride.drag = None;
                self.message = "请在右侧选择响应图层，再点「添加响应」".to_owned();
            }
        });
        super::ribbon::group(ui, "路径帧", |ui| {
            if button(ui, "加帧") {
                self.insert_ride_key(self.tick)
            }
            if button(ui, "上一帧") {
                self.step_ride(false)
            }
            if button(ui, "下一帧") {
                self.step_ride(true)
            }
        });
    }
    fn current_ride(&self) -> Option<Track> {
        serde_json::from_value(self.doc["rides"][self.ride.track].clone()).ok()
    }
    fn add_ride(&mut self, extract: bool) {
        let id = unique(&self.doc, "flight");
        let index = self.doc["rides"].as_array().map_or(0, Vec::len);
        let step = if extract {
            let repeated = edit::repeats(&self.doc);
            let selected = &self.doc["emitters"][self.selected]["id"];
            let layers = repeated
                .iter()
                .find(|g| g.iter().any(|v| v == selected))
                .cloned()
                .unwrap_or_else(|| vec![selected.as_str().unwrap_or_default().into()]);
            Edit::Extract { track: id, layers }
        } else {
            let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
            if last == 0 {
                self.message = "请先把作品延长到两刻以上".into();
                return;
            }
            let keys = vec![
                Key {
                    uid: None,
                    tick: 0,
                    value: [-2., 0., 0.],
                    easing: Easing::Smooth,
                },
                Key {
                    uid: None,
                    tick: last,
                    value: [2., 0., 0.],
                    easing: Easing::Smooth,
                },
            ];
            Edit::SetTrack {
                track: Track {
                    id,
                    label: format!("航线 {}", index + 1),
                    keys,
                    members: vec![],
                    parent: None,
                    orient: false,
                    bank: 0.,
                    uniform: false,
                },
            }
        };
        if self.ride_apply(vec![step]) {
            *self.ride = Desk {
                open: true,
                track: index,
                ..Default::default()
            };
            if !extract {
                self.message = "在视口拖动航线，点「成员」绑定图层".into()
            }
        }
    }
    fn step_ride(&mut self, next: bool) {
        if let Some(r) = self.current_ride() {
            let i = if next {
                r.keys
                    .partition_point(|k| k.tick <= self.tick)
                    .min(r.keys.len() - 1)
            } else {
                r.keys
                    .partition_point(|k| k.tick < self.tick)
                    .saturating_sub(1)
            };
            self.ride.key = i;
            self.jump(r.keys[i].tick);
        }
    }
    fn insert_ride_key(&mut self, tick: u32) {
        let Some(r) = self.current_ride() else {
            self.message = "请先新建或提取轨迹".into();
            return;
        };
        let p = &self.effect.ride_plan;
        let Some(value) = p
            .position(&r.id, tick)
            .and_then(|x| p.parent(&r, tick).local(x))
        else {
            return;
        };
        self.ride.key = r.keys.partition_point(|k| k.tick < tick);
        if r.keys.get(self.ride.key).is_none_or(|k| k.tick != tick) {
            self.ride_apply(vec![Edit::Key {
                track: r.id,
                key: Key {
                    uid: new_uid(&r.keys, tick),
                    tick,
                    value,
                    easing: Easing::Smooth,
                },
            }]);
        }
        self.jump(tick);
    }
    pub(super) fn ride_inspector(&mut self, ui: &mut Ui, n: u32) {
        if self.ride.page == Page::Component {
            return self.component_inspector(ui);
        }
        if self.ride.signal.open {
            return self.modulation_inspector(ui, n);
        }
        let tracks = options(&self.doc, "rides");
        if tracks.is_empty() {
            ui.heading("一次修改，多层同行");
            ui.label("已有位移动画时，提取后保留每层自己的旋转和缩放。也可以先画一条新路线。");
            let layers = options(&self.doc, "emitters");
            ComboBox::from_id_salt("extract_layer")
                .width(233.)
                .show_index(ui, &mut self.selected, layers.len(), |i| {
                    layers[i].1.as_str()
                });
            let dup = edit::repeats(&self.doc);
            if !dup.is_empty() {
                ui.colored_label(MINT, format!("找到 {} 组共同位移", dup.len()));
                for group in dup {
                    ui.label(group.join("  ·  "));
                }
            }
            if ui.button("提取共同位移").clicked() {
                self.add_ride(true)
            }
            if ui.button("新建空轨迹").clicked() {
                self.add_ride(false)
            }
            return;
        }
        self.ride.track = self.ride.track.min(tracks.len() - 1);
        if ComboBox::from_id_salt("path_names")
            .width(234.)
            .show_index(ui, &mut self.ride.track, tracks.len(), |i| {
                tracks[i].1.as_str()
            })
            .changed()
        {
            self.ride.key = 0;
            self.ride.retime = None;
            self.ride.drag = None;
            self.ride.cue = self.doc["responses"]
                .as_array()
                .and_then(|v| {
                    v.iter()
                        .position(|c| c["source"] == tracks[self.ride.track].0)
                })
                .unwrap_or(0);
        }
        let Some(mut r) = self.current_ride() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.colored_label(
                DIM,
                format!("{} 帧  ·  {} 层", r.keys.len(), r.members.len()),
            );
            if let Some(x) = self.effect.ride_plan.position(&r.id, self.tick) {
                let prev = self
                    .effect
                    .ride_plan
                    .position(&r.id, self.tick.saturating_sub(1))
                    .unwrap_or(x);
                let speed = x
                    .into_iter()
                    .zip(prev)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f64>()
                    .sqrt();
                ui.label(format!("{speed:.2} 格/刻"));
            }
        });
        ui.separator();
        if self.ride.events && self.ride.page == Page::Clips {
            let mut rack = std::mem::take(&mut self.ride.rack);
            rack.panel(self, ui, &r);
            self.ride.rack = rack;
            return;
        }
        if self.ride.events && self.ride.page == Page::Rhythm {
            let mut rhythm = std::mem::take(&mut self.ride.rhythm);
            rhythm.show(self, ui, &r.id);
            self.ride.rhythm = rhythm;
            return;
        }
        if self.ride.events && self.ride.page == Page::Audit {
            let mut audit = std::mem::take(&mut self.ride.audit);
            audit.show(self, ui, &r.id);
            self.ride.audit = audit;
            return;
        }
        if self.ride.events && self.ride.page != Page::Cue {
            return self.score_panel(ui, &r, n);
        }
        if self.ride.events {
            return self.cue_panel(ui, n, &r);
        }
        if self.ride.members {
            return self.members_panel(ui, n, r);
        }
        let mut edited = false;
        ui.horizontal(|ui| {
            ui.label("名称");
            edited |= ui
                .add(
                    egui::TextEdit::singleline(&mut r.label)
                        .hint_text(&r.id)
                        .desired_width(155.)
                        .char_limit(128),
                )
                .changed();
        });
        ui.horizontal(|ui| {
            edited |= ui.checkbox(&mut r.orient, "沿线朝向").changed();
            edited |= ui
                .checkbox(&mut r.uniform, "等距")
                .on_hover_text("保持首尾时间，按折线弧长分配沿途进度")
                .changed();
        });
        if r.orient {
            edited |= ui
                .add(egui::Slider::new(&mut r.bank, 0.0..=60.).text("转弯倾角"))
                .changed();
        }
        if r.uniform {
            ui.colored_label(DIM, "沿途按距离重排，关键帧时间仅标示原始控制点。");
        }
        if tracks.len() > 1 {
            let mut parent = r.parent.clone().unwrap_or_default();
            let mut list = vec![(String::new(), "无".to_owned())];
            list.extend(tracks.into_iter().filter(|v| v.0 != r.id));
            ui.horizontal(|ui| {
                ui.label("父级");
                if select(ui, "parent", &mut parent, &list) {
                    r.parent = (!parent.is_empty()).then_some(parent);
                    edited = true
                }
            });
        }
        self.ride.key = self.ride.key.min(r.keys.len() - 1);
        let i = self.ride.key;
        ui.horizontal(|ui| {
            if ui.small_button("上一帧").clicked() {
                self.step_ride(false)
            }
            ui.label(format!("{} / {}", i + 1, r.keys.len()));
            if ui.small_button("下一帧").clicked() {
                self.step_ride(true)
            }
            if ui.small_button("定位").clicked() {
                self.jump(r.keys[i].tick)
            }
        });
        let lo = if i == 0 { 0 } else { r.keys[i - 1].tick + 1 };
        let hi = r.keys.get(i + 1).map_or(n - 1, |v| v.tick - 1);
        let k = &mut r.keys[i];
        if let Some(Edit::Key { track, key }) = self.ride.drag.as_ref().and_then(|d| d.draft())
            && track == &r.id
            && key.tick == k.tick
        {
            *k = *key;
        }
        ui.horizontal(|ui| {
            ui.label("时刻");
            let old_tick = k.tick;
            if ui.add(DragValue::new(&mut k.tick).range(lo..=hi)).changed() {
                k.uid.get_or_insert(old_tick);
                edited = true;
            }
            ComboBox::from_id_salt("ride_ease")
                .selected_text(ease(k.easing))
                .show_ui(ui, |ui| {
                    for v in [
                        Easing::Smooth,
                        Easing::Linear,
                        Easing::EaseIn,
                        Easing::EaseOut,
                        Easing::Step,
                    ] {
                        edited |= ui.selectable_value(&mut k.easing, v, ease(v)).changed()
                    }
                });
        });
        edited |= vector(ui, &mut k.value);
        ui.horizontal(|ui| {
            if ui.button("在当前刻插入").clicked() {
                self.insert_ride_key(self.tick)
            }
            if ui
                .add_enabled(r.keys.len() > 2, egui::Button::new("删帧"))
                .clicked()
            {
                self.ride_apply(vec![Edit::RemoveKey {
                    track: r.id.clone(),
                    tick: r.keys[i].tick,
                }]);
            }
        });
        if ui
            .add_enabled(r.members.is_empty(), egui::Button::new("删除空轨迹"))
            .clicked()
        {
            self.ride_apply(vec![Edit::RemoveTrack {
                track: r.id.clone(),
            }]);
        }
        ui.colored_label(
            DIM,
            "拖动视口控制点调整路线。时间轴青点标记路径帧，金点标记响应。",
        );
        if edited {
            self.ride_property(Edit::SetTrack { track: r });
        }
    }
    fn members_panel(&mut self, ui: &mut Ui, n: u32, r: Track) {
        let layers = options(&self.doc, "emitters");
        for mut m in r.members.clone() {
            let mut edited = false;
            let i = layers.iter().position(|v| v.0 == m.layer).unwrap_or(0);
            ui.push_id(m.layer.clone(), |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(i == self.selected, &layers[i].1)
                        .clicked()
                    {
                        self.selected = i;
                    }
                    if ui
                        .small_button("烘焙解绑")
                        .on_hover_text("逐刻写入本层的位移与旋转，再取消绑定")
                        .clicked()
                    {
                        self.ride_apply(vec![Edit::Detach {
                            layer: m.layer.clone(),
                            bake: true,
                        }]);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("滞后");
                    edited |= ui
                        .add(DragValue::new(&mut m.delay).range(0..=n - 1).suffix(" 刻"))
                        .changed();
                    edited |= ui.checkbox(&mut m.rotate, "继承朝向").changed();
                });
                edited |= vector(ui, &mut m.offset);
                ui.separator();
            });
            if edited {
                self.ride_property(Edit::Bind {
                    track: r.id.clone(),
                    member: m,
                });
            }
        }
        ComboBox::from_id_salt("ride_member")
            .width(234.)
            .show_index(ui, &mut self.selected, layers.len(), |i| {
                layers[i].1.as_str()
            });
        if button(ui, "绑定所选图层") {
            let layer = layers[self.selected].0.clone();
            if r.members.iter().any(|m| m.layer == layer) {
                self.message = "该层已经绑定".into();
                return;
            }
            self.ride_apply(vec![Edit::Bind {
                track: r.id,
                member: Member {
                    layer,
                    delay: 0,
                    offset: [0.; 3],
                    rotate: true,
                },
            }]);
        }
        ui.colored_label(
            DIM,
            "原位移保留作局部动作。多层已有相同位移时，用「提取共同位移」。",
        );
    }
}

impl Desk {
    pub(super) fn dragging_component(&self) -> bool {
        self.component.dragging()
    }
    pub(super) fn sliding_clip(&self) -> bool {
        self.slide.is_some()
    }
    pub(super) fn cancel_slide(&mut self) {
        self.slide = None;
        self.component.cancel();
    }
}
