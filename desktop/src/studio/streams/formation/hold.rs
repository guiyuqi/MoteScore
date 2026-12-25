//! The delay, visual envelope and budget all live on the selected arrival key.
//! A weight stroke is staged until release, so Escape never needs a re-bake.
use super::*;
use crate::studio::assembly::hit;
use egui::{Pos2, Rect, vec2};
use mcfx::effect::formation::RelayStatus;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
struct Stroke {
    start: Pos2,
    end: Pos2,
    slots: BTreeSet<usize>,
}
pub(in crate::studio) struct Panel {
    pub open: bool,
    pub show: bool,
    pub departure: bool,
    pub part: usize,
    pub paths: bool,
    pub delay: f64,
    pub drift: [f64; 3],
    pub(super) tool: usize,
    weight: u64,
    pub(super) radius: f32,
    stroke: Option<Stroke>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            show: true,
            departure: false,
            part: 0,
            paths: true,
            delay: 0.45,
            drift: [0.; 3],
            tool: 0,
            weight: 100,
            radius: 18.,
            stroke: None,
        }
    }
}
impl Panel {
    pub(super) fn reset_pointer(&mut self) {
        self.stroke = None;
        self.tool = 0;
    }
}
fn length(k: &Value) -> i32 {
    if k["stay"].is_object() {
        k["stay"]["ticks"].as_i64().unwrap_or(6) as i32
    } else {
        0
    }
}
pub(super) fn palette(ui: &mut Ui, h: &mut Value, field: &str, label: &str, default: [f32; 3]) {
    let mut rgb = serde_json::from_value(h[field].clone()).unwrap_or(default);
    ui.push_id(field, |ui| {
        ui.label(label);
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            h[field] = json!(rgb.map(|v| (v * 1000.).round() / 1000.));
        }
    });
}
fn edit_length(k: &mut Value, span: i32) {
    k["stay"]["ticks"] = json!(span);
    if k["stay"]["fade"].as_i64().unwrap_or(0) > span as i64 {
        k["stay"]["fade"] = json!(span);
    }
}
impl Studio {
    pub(in crate::studio) fn resize_stay(&mut self, i: usize, span: i32) {
        let key = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"]
            [self.channels.behavior]["formation"]["track"]["keys"][i];
        edit_length(key, span);
        self.channels.formation.sequence.hold.open = true;
        self.channels.formation.sequence.ghosts = false;
    }
    pub(super) fn hold_inspector(&mut self, ui: &mut Ui, i: usize) -> bool {
        ui.spacing_mut().item_spacing = vec2(5., 5.);
        ui.spacing_mut().button_padding.x = 5.;
        let row = &self.doc["emitters"][self.selected];
        let id = row["id"].as_str().unwrap().to_owned();
        let op = self.channels.behavior;
        let keys = &row["emission"]["behaviors"][op]["formation"]["track"]["keys"];
        let k = &keys[i];
        let at = k["at"].as_i64().unwrap() as i32;
        let max = (keys[i + 1]["at"].as_i64().unwrap_or(81) as i32 - at - 1).min(80);
        let due = self.sequence_beat().unwrap_or(self.tick);
        let len = length(k);
        let ed = &mut self.channels.formation.sequence;
        let mut create = false;
        if len == 0 {
            ed.hold.reset_pointer();
            ed.hold.open = false;
            ed.hold.departure = false;
            if max > 0 {
                create = button(ui, "＋ 造型驻留");
            } else {
                ui.label("向后移下一帧，为驻留留出时间。");
            }
            if create {
                self.resize_stay(i, 6.min(max));
                self.finish_edit();
                return true;
            }
            return false;
        }
        let has_exit = k["stay"]["exit"].is_object();
        let departure = self.effect.departure_report(&id, due, i);
        ui.horizontal_wrapped(|ui| {
            for (v, label) in ["过渡与对应", "驻留与接力", "离场"].into_iter().enumerate()
            {
                let current = if ed.hold.departure {
                    2
                } else {
                    usize::from(ed.hold.open)
                };
                if hit(ui.selectable_label(current == v, label), label) {
                    ed.hold.open = v != 0;
                    ed.hold.departure = v == 2;
                    ed.hold.reset_pointer();
                    self.channels.grip = 0;
                    ed.ghosts = v == 0;
                }
            }
        });
        if !has_exit
            && let Some(report) = &departure
            && report.reached == 0
        {
            ui.colored_label(
                Color32::GOLD,
                if report.emitted == 0 {
                    "下一段没有发射 · 可启用离场接力"
                } else {
                    "下一段未到终点 · 可提前目标或启用离场"
                },
            );
        }
        let Some(r) = self.effect.stay_report(&id, due, i) else {
            return ed.hold.open;
        };
        if r.clipped > 0 {
            ui.colored_label(
                Color32::LIGHT_RED,
                format!("驻留有 {} 刻超出作品，请前移或延长时间轴", r.clipped),
            );
        }
        if let Some(t) = r.first_gap {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::LIGHT_RED, format!("累计缺 {} 点", r.missing));
                if button(ui, &format!("定位第 {t} 刻")) {
                    self.jump(t);
                }
            });
        }
        if !self.channels.formation.sequence.hold.open {
            return false;
        }
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let mut seek = None;
        ui.horizontal_wrapped(|ui| {
            if let Some(report) = self.effect.formation_report(&id) {
                egui::ComboBox::from_id_salt("hold-beat")
                    .width(85.)
                    .selected_text(format!("第 {due} 刻"))
                    .show_ui(ui, |ui| {
                        for (&t, &n) in &report.beats {
                            if ui
                                .selectable_label(t == due, format!("第 {t} 刻 · {n} 点"))
                                .clicked()
                            {
                                self.channels.formation.sequence.beat = Some(t);
                                seek = Some(t.saturating_add_signed(at));
                            }
                        }
                    });
            }
            if button(ui, "入场") {
                seek = Some(r.start.max(0) as u32);
            }
            if button(ui, "末刻") {
                seek = Some(r.end.max(0) as u32);
            }
        });
        if let Some(t) = seek {
            self.jump(t.min(last));
        }
        if self.channels.formation.sequence.hold.departure {
            self.departure_panel(ui, i, &r, departure.as_ref());
            return true;
        }
        ui.colored_label(
            MINT,
            format!(
                "第 {}–{} 刻   保护 {} 点   末刻原粒子 {}",
                r.start, r.end, r.protected, r.alive_end
            ),
        );
        let mut n = [0usize; 4];
        for p in self
            .effect
            .stay_points(&id, self.tick)
            .iter()
            .filter(|p| p.key == i && p.due == due)
        {
            match p.status {
                RelayStatus::Live => n[0] += 1,
                RelayStatus::Borrowed => n[1] += 1,
                RelayStatus::Extra => n[2] += 1,
                RelayStatus::Missing => n[3] += 1,
                RelayStatus::Expired => (),
            }
        }
        if (r.start..=r.end).contains(&(self.tick as i32)) {
            ui.label(format!(
                "当前   原有 {}   接力 {}   新增 {}   缺 {} ",
                n[0], n[1], n[2], n[3]
            ));
        }
        let sources: Vec<_> = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| {
                let id = v["id"].as_str()?;
                self.effect
                    .can_lend(id)
                    .then(|| (id.to_owned(), v["label"].as_str().unwrap_or(id).to_string()))
            })
            .collect();
        let k = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"][op]["formation"]
            ["track"]["keys"][i];
        ui.horizontal_wrapped(|ui| {
            let mut span = len;
            if ui
                .add(
                    egui::DragValue::new(&mut span)
                        .range(1..=max)
                        .prefix("驻留 ")
                        .suffix(" t"),
                )
                .changed()
            {
                edit_length(k, span);
            }
            if has_exit {
                ui.small("淡出由离场控制");
            } else {
                integer(ui, &mut k["stay"], "fade", "淡出 ", 0, 0, span as u64);
            }
        });
        let h = &mut k["stay"];
        ui.separator();
        pick(
            ui,
            h,
            "mode",
            "natural",
            &[
                ("natural", "自然"),
                ("outline", "轮廓"),
                ("full", "全形"),
                ("flow", "流动"),
            ],
        );
        let mode = h["mode"].as_str().unwrap_or("natural");
        let panel = &mut self.channels.formation.sequence.hold;
        if mode != "natural" {
            let full = mode == "full";
            ui.horizontal_wrapped(|ui| {
                if !full {
                    integer(ui, h, "points", "保护点 ", 12, 1, 16384);
                }
                integer(ui, h, "limit", "每刻上限 ", 64, 0, 16384);
            });
            let donor = h["donor"].as_str().unwrap_or("").to_owned();
            let name = sources
                .iter()
                .find(|v| v.0 == donor)
                .map_or("不调配", |v| &v.1);
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("hold-source")
                    .width(108.)
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(donor.is_empty(), "不调配").clicked() {
                            h.as_object_mut().unwrap().remove("donor");
                        }
                        for (id, label) in &sources {
                            if ui
                                .selectable_label(id == &donor, format!("{label} · {id}"))
                                .clicked()
                            {
                                h["donor"] = json!(id);
                            }
                        }
                    })
                    .response
                    .on_hover_text("只从所选彩尘装饰层当刻的份额调配，其他层不动");
                if !donor.is_empty() {
                    integer(ui, h, "reserve", "保留 ", 0, 0, 16384);
                }
            });
            if let Some((lent, left)) = self.effect.stay_transfer(&donor, self.tick) {
                ui.label(format!("装饰层本刻共让出 {lent} 点，剩余 {left} 点"));
            }
            ui.horizontal_wrapped(|ui| {
                integer(ui, h, "extra", "允许新增 / 刻 ", 0, 0, 16384);
                ui.colored_label(
                    if r.extra == 0 { MINT } else { Color32::GOLD },
                    format!("新增 {}", r.extra),
                );
            });
            ui.label(format!(
                "本批累计调配 {} 次   接力峰值 {} / 刻",
                r.borrowed, r.peak
            ));
            if donor.is_empty() && h["extra"].as_u64().unwrap_or(0) == 0 {
                ui.colored_label(
                    Color32::GOLD,
                    "请选择装饰层或允许新增。未补足的位置会标红。",
                );
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                for (tool, label) in ["拖动", "框选", "笔刷"].iter().enumerate() {
                    if hit(ui.selectable_label(panel.tool == tool, *label), label) {
                        panel.tool = tool;
                        panel.stroke = None;
                        panel.show = true;
                        if tool > 0 {
                            self.running = false;
                            self.editor.observe = false;
                            if !(r.start..=r.end).contains(&(self.tick as i32)) {
                                seek = Some(r.start.max(0) as u32);
                            }
                        }
                    }
                }
                ui.checkbox(&mut panel.show, "标记");
            });
            if panel.tool != 0 {
                panel.show = true;
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut panel.weight)
                            .range(0..=100)
                            .prefix("权重 "),
                    );
                    if panel.tool == 2 {
                        ui.add(
                            egui::DragValue::new(&mut panel.radius)
                                .range(3.0..=100.)
                                .prefix("半径 "),
                        );
                    }
                    if button(ui, "重置权重") {
                        h.as_object_mut().unwrap().remove("weights");
                    }
                });
                ui.label("0 排除 · 50 自动 · 100 优先。松开写入所有批次同编号，Esc 取消。");
            }
        } else {
            panel.reset_pointer();
            ui.label("沿用原寿命，未抵达或已消散的位置不补点。");
        }
        ui.separator();
        ui.colored_label(MINT, "驻留动作与外观");
        ui.horizontal_wrapped(|ui| {
            scalar(ui, h, "spin", "旋转 ° ", 0., -1440.0..=1440., 1.);
            scalar(ui, h, "cycles", "周期 ", 1., -16.0..=16., 0.02);
            scalar(ui, h, "bob", "浮动 ", 0., -100.0..=100., 0.01);
        });
        ui.horizontal_wrapped(|ui| {
            scalar(ui, h, "breath", "呼吸 ", 0., 0.0..=0.95, 0.01);
            scalar(ui, h, "spread", "展瓣 ", 0., 0.0..=1., 0.01);
            scalar(ui, h, "light", "扫光 ", 0., 0.0..=1., 0.01);
        });
        ui.horizontal_wrapped(|ui| {
            palette(ui, h, "color", "起始色", [1., 0.6, 0.15]);
            palette(ui, h, "end_color", "结束色", [1., 0.95, 0.65]);
            if button(ui, "原色") {
                for k in ["color", "end_color"] {
                    h.as_object_mut().unwrap().remove(k);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            scalar(ui, h, "size", "初始大小 ", 0.5, 0.01..=4., 0.01);
            scalar(ui, h, "end_size", "末值 ", 0.5, 0.01..=4., 0.01);
            if button(ui, "原尺寸") {
                for k in ["size", "end_size"] {
                    h.as_object_mut().unwrap().remove(k);
                }
            }
        });
        if button(ui, "移除驻留") {
            k.as_object_mut().unwrap().remove("stay");
            panel.reset_pointer();
            panel.open = false;
        }
        if let Some(t) = seek {
            self.jump(t.min(last));
        }
        true
    }
}

impl Studio {
    fn projected_stay(&self, rect: Rect) -> Vec<(Pos2, usize, RelayStatus, bool)> {
        let Some(i) = self.sequence_index() else {
            return vec![];
        };
        let Some(due) = self.sequence_beat() else {
            return vec![];
        };
        let id = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
        self.effect
            .stay_points(id, self.tick)
            .iter()
            .filter(|p| p.key == i && p.due == due)
            .map(|p| {
                (
                    self.camera.project(rect, p.position.map(|x| x as f32)).0,
                    p.index,
                    p.status,
                    p.protected,
                )
            })
            .filter(|(p, ..)| rect.contains(*p))
            .collect()
    }
    pub(in crate::studio) fn stay_tool(&self) -> bool {
        let panel = &self.channels.formation.sequence.hold;
        self.formation_open()
            && panel.open
            && !self.editor.observe
            && panel.tool > 0
            && self.sequence_index().is_some_and(|i| {
                self.doc["emitters"][self.selected]["emission"]["behaviors"][self.channels.behavior]
                    ["formation"]["track"]["keys"][i]["stay"]
                    .is_object()
            })
    }
    pub(in crate::studio) fn stay_input(&mut self, ui: &Ui, r: &egui::Response) -> bool {
        if !self.stay_tool() {
            self.channels.formation.sequence.hold.stroke = None;
            return false;
        }
        let (down, press, cancel, pos) = ui.input(|s| {
            (
                s.pointer.primary_down(),
                s.pointer.primary_pressed(),
                s.key_pressed(egui::Key::Escape) || !s.focused,
                s.pointer.interact_pos(),
            )
        });
        let panel = &mut self.channels.formation.sequence.hold;
        if cancel {
            panel.stroke = None;
            return true;
        }
        if press
            && r.contains_pointer()
            && let Some(p) = pos
        {
            panel.stroke = Some(Stroke {
                start: p,
                end: p,
                ..Default::default()
            });
            self.running = false;
        }
        if panel.stroke.is_none() {
            if !down {
                self.camera.navigate(r, self.invert_x);
            }
            return true;
        }
        let points = self.projected_stay(r.rect);
        let i = self.sequence_index().unwrap();
        let panel = &mut self.channels.formation.sequence.hold;
        let stroke = panel.stroke.as_mut().unwrap();
        let prev = stroke.end;
        let end = pos.unwrap_or(prev);
        stroke.end = end;
        if panel.tool == 1 {
            stroke.slots.clear();
        }
        let area = Rect::from_two_pos(stroke.start, end).expand(3.);
        for (p, n, ..) in points {
            let line = end - prev;
            let u = ((p - prev).dot(line) / line.length_sq().max(0.001)).clamp(0., 1.);
            let inside = if panel.tool == 1 {
                area.contains(p)
            } else {
                p.distance(prev + u * line) <= panel.radius
            };
            if inside {
                stroke.slots.insert(n);
            }
        }
        if !down {
            let slots = panel.stroke.take().unwrap().slots;
            if slots.is_empty() {
                self.message = "未选中驻留点，请定位到驻留区间再绘制。".into();
                return true;
            }
            let h = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"]
                [self.channels.behavior]["formation"]["track"]["keys"][i]["stay"];
            if panel.departure {
                if h["exit"].is_object() {
                    departure::paint(&mut h["exit"], &slots, panel.delay, panel.drift);
                    self.finish_edit();
                    self.message = format!("已绘制 {} 个离场位置 · Ctrl+Z 撤销本笔", slots.len());
                }
                return true;
            }
            let mut entries: BTreeMap<u64, u64> = h["weights"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| Some((row[0].as_u64()?, row[1].as_u64()?)))
                .collect();
            for &n in &slots {
                if panel.weight == 50 {
                    entries.remove(&(n as u64));
                } else {
                    entries.insert(n as u64, panel.weight);
                }
            }
            if entries.is_empty() {
                h.as_object_mut().unwrap().remove("weights");
            } else {
                h["weights"] = json!(entries.into_iter().collect::<Vec<_>>());
            }
            self.finish_edit();
            self.message = format!("已调整 {} 个位置的优先级 · Ctrl+Z 撤销本笔", slots.len());
        }
        true
    }
    pub(in crate::studio) fn stay_overlay(&self, ui: &Ui, r: &egui::Response) {
        let panel = &self.channels.formation.sequence.hold;
        if !panel.open || !panel.show || self.editor.observe {
            return;
        }
        let rect = r.rect;
        let painter = ui.painter_at(rect);
        let pts = self.projected_stay(rect);
        #[cfg(test)]
        ui.ctx().data_mut(|d| {
            d.insert_temp(
                egui::Id::new("hold45-slots"),
                pts.iter().map(|q| q.0).collect::<Vec<_>>(),
            )
        });
        if pts.is_empty() {
            return;
        }
        let tool = self.stay_tool();
        for (p, index, status, protected) in pts {
            let c = match status {
                RelayStatus::Live if protected => MINT,
                RelayStatus::Borrowed => Color32::GOLD,
                RelayStatus::Extra => Color32::from_rgb(208, 160, 255),
                RelayStatus::Missing => Color32::LIGHT_RED,
                _ if tool => Color32::LIGHT_GRAY,
                _ => continue,
            };
            if panel
                .stroke
                .as_ref()
                .is_some_and(|s| s.slots.contains(&index))
            {
                painter.circle_filled(p, 7., Color32::WHITE);
            }
            painter.circle_stroke(p, 5.2, (1.55, c));
            if tool && r.hover_pos().is_some_and(|q| q.distance(p) < 9.) {
                painter.text(
                    p + vec2(7., -4.),
                    egui::Align2::LEFT_BOTTOM,
                    format!("#{}", index + 1),
                    egui::FontId::proportional(13.),
                    Color32::WHITE,
                );
            }
        }
        if tool {
            if let Some(p) = r.hover_pos() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                if panel.tool == 2 {
                    painter.circle_stroke(p, panel.radius, (1., Color32::WHITE));
                }
            }
            if panel.tool == 1
                && let Some(s) = &panel.stroke
            {
                let area = Rect::from_two_pos(s.start, s.end);
                painter.rect_filled(area, 2, MINT.gamma_multiply(0.13));
                painter.rect_stroke(area, 2, (1., MINT), egui::StrokeKind::Inside);
            }
        }
        let mut x = rect.left() + 17.;
        for (text, color) in [
            ("原有", MINT),
            ("接力", Color32::GOLD),
            ("新增", Color32::from_rgb(208, 160, 255)),
            ("缺口", Color32::LIGHT_RED),
        ] {
            let p = egui::pos2(x, rect.top() + 64.);
            painter.circle_stroke(p + vec2(4., 0.), 4., (1.5, color));
            painter.text(
                p + vec2(13., 0.),
                egui::Align2::LEFT_CENTER,
                text,
                egui::FontId::proportional(13.),
                color,
            );
            x += 57.;
        }
    }
}
