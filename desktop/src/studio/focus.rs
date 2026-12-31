//! Focus assignments live in the document, while picking, lenses and unsaved
//! handle positions remain local to the viewport.
use super::{
    DIM, MINT, Studio, Tab,
    assembly::{button, hit},
};
use eframe::egui::{self, Color32, DragValue, Rect, Ui};
use mcfx::effect::{
    Site,
    focus::{self, Cue, Program, Role, View},
};
use serde_json::{Value, json};

mod lenses;
pub(super) mod review;
pub(super) mod vision;

#[derive(Default)]
pub(super) struct Panel {
    pub open: bool,
    vision: vision::Editor,
    tab: usize,
    active: Option<usize>,
    pick: Option<Cue>,
    pub view: usize,
    drag: Option<Program>,
    cancelled: bool,
}
const ROLES: [(Role, &str); 6] = [
    (Role::Subject, "核心主体"),
    (Role::Contour, "关键轮廓"),
    (Role::Secondary, "次要主体"),
    (Role::Decoration, "装饰粒子"),
    (Role::Ambient, "环境粒子"),
    (Role::Glow, "余辉"),
];
fn role_name(role: Role) -> &'static str {
    ROLES.iter().find(|(r, _)| *r == role).unwrap().1
}
fn tint(role: Role) -> Color32 {
    match role {
        Role::Subject => MINT,
        Role::Contour => Color32::from_rgb(87, 177, 255),
        Role::Secondary => Color32::from_rgb(216, 164, 255),
        Role::Decoration => Color32::from_rgb(253, 190, 111),
        Role::Ambient => DIM,
        Role::Glow => Color32::from_rgb(251, 129, 148),
    }
}
pub(super) fn read(doc: &Value) -> Option<Program> {
    serde_json::from_value(doc.get("focus")?.clone()).ok()
}
fn layer<'a>(doc: &'a Value, id: &str) -> Option<&'a Value> {
    doc["emitters"].as_array()?.iter().find(|e| e["id"] == id)
}
fn tracks(e: &Value) -> &[Value] {
    e.pointer("/source/settings/plume/tracks")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
fn caption(e: &Value) -> &str {
    e["label"]
        .as_str()
        .unwrap_or_else(|| e["id"].as_str().unwrap_or("图层"))
}
fn name(doc: &Value, c: &Cue) -> String {
    let Some(e) = layer(doc, &c.emitter) else {
        return c.emitter.clone();
    };
    let part = if let Some(t) = c.track {
        tracks(e)
            .get(t)
            .and_then(|t| t["name"].as_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("轨道 {}", t + 1))
    } else if let Some(i) = c.point {
        format!("点 {}", i + 1)
    } else if c.body {
        "本体".to_owned()
    } else {
        "全层".to_owned()
    };
    format!("{} · {part}", caption(e))
}
fn new_cue(e: &Value, duration: u32) -> Cue {
    Cue {
        emitter: e["id"].as_str().unwrap().into(),
        start: 0,
        end: duration,
        gain: 1.,
        grain: 1.,
        role: Role::Subject,
        ..Default::default()
    }
}
fn choose(ui: &mut Ui, doc: &Value, c: &mut Cue, duration: u32) {
    let e = layer(doc, &c.emitter).unwrap_or(&doc["emitters"][0]);
    egui::ComboBox::from_id_salt("cue_layer")
        .width(ui.available_width() - 6.)
        .truncate()
        .selected_text(caption(e))
        .show_ui(ui, |ui| {
            for e in doc["emitters"].as_array().unwrap() {
                if ui
                    .selectable_label(e["id"] == c.emitter, caption(e))
                    .clicked()
                    && e["id"] != c.emitter
                {
                    let next = new_cue(e, duration);
                    c.emitter = next.emitter;
                    c.point = None;
                    c.track = None;
                    c.body = false;
                }
            }
        });
    let e = layer(doc, &c.emitter).unwrap_or(&doc["emitters"][0]);
    let selected = (c.body, c.track, c.point);
    let mut part = selected;
    egui::ComboBox::from_id_salt("cue_part")
        .width(ui.available_width() - 6.)
        .truncate()
        .selected_text(name(doc, c))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut part, (false, None, None), "整个图层");
            if e["source"]["kind"] == "skeleton" {
                ui.selectable_value(&mut part, (true, None, None), "仅骨架本体");
            }
            for (i, t) in tracks(e).iter().enumerate() {
                ui.selectable_value(
                    &mut part,
                    (false, Some(i), None),
                    format!("轨道 {} · {}", i + 1, t["name"].as_str().unwrap_or("随动")),
                );
            }
            if let Some(i) = c.point {
                ui.selectable_value(&mut part, selected, format!("点 {}", i + 1));
            }
        });
    (c.body, c.track, c.point) = part;
}
fn editor(ui: &mut Ui, c: &mut Cue, doc: &Value, tick: u32, duration: u32) {
    choose(ui, doc, c, duration);
    egui::Grid::new("focus_roles")
        .spacing([5., 4.])
        .show(ui, |ui| {
            for (i, (role, label)) in ROLES.iter().copied().enumerate() {
                if hit(
                    ui.selectable_label(
                        c.role == role,
                        egui::RichText::new(label).color(tint(role)),
                    ),
                    label,
                ) {
                    c.role = role;
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut c.start)
                .prefix("起 ")
                .range(0..=c.end - 1),
        );
        if ui.small_button("从此刻").clicked() {
            c.start = tick.min(duration - 1);
            c.end = c.end.max(c.start + 1);
        }
        ui.add(
            DragValue::new(&mut c.end)
                .prefix("止 ")
                .range(c.start + 1..=duration),
        )
        .on_hover_text("结束刻不计入");
        if ui.small_button("到此刻").clicked() {
            c.end = (tick + 1).min(duration);
            c.start = c.start.min(c.end - 1);
        }
    });
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut c.fade)
                .range(0..=72000)
                .prefix("渐变 ")
                .suffix(" 刻"),
        );
        ui.checkbox(&mut c.allow, "允许遮挡")
            .on_hover_text("保留剪影、穿月等有意设计的遮挡");
    });
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut c.gain)
                .prefix("亮度 × ")
                .range(0.05..=2.)
                .speed(0.01),
        );
        ui.add(
            DragValue::new(&mut c.grain)
                .prefix("颗粒 × ")
                .range(0.05..=2.)
                .speed(0.01),
        );
    });
}
impl Panel {
    fn roles(
        &mut self,
        ui: &mut Ui,
        doc: &Value,
        p: &mut Program,
        tick: u32,
        selected: usize,
        duration: u32,
    ) -> Option<u32> {
        let mut seek = None;
        let cues = &mut p.cues;
        let can_add = cues.len() < 128;
        let default = || new_cue(&doc["emitters"][selected], duration);
        ui.horizontal(|ui| {
            if hit(
                ui.add_enabled(can_add, egui::Button::new("添加角色")),
                "添加角色",
            ) {
                self.active = Some(cues.len());
                cues.push(self.pick.take().unwrap_or_else(default));
            }
            if !can_add {
                ui.colored_label(Color32::GOLD, "最多 128 段");
            } else if let Some(c) = &self.pick {
                ui.add(egui::Label::new(name(doc, c)).truncate());
            } else {
                ui.small("点选粒子，Shift 选单点");
            }
        });
        if cues.is_empty() {
            ui.colored_label(
                DIM,
                "先标记主体，再为背景添加装饰角色。在「留白」控制周围颗粒的退让。",
            );
            return seek;
        }
        self.active = self.active.filter(|i| *i < cues.len());
        if self.pick.is_none() && self.active.is_none() {
            self.active = Some(
                cues.iter()
                    .rposition(|c| (c.start..c.end).contains(&tick) && c.role == Role::Subject)
                    .unwrap_or(0),
            );
        }
        let labels: Vec<_> = cues
            .iter()
            .map(|c| {
                format!(
                    "{}  {}  {}–{}",
                    role_name(c.role),
                    name(doc, c),
                    c.start,
                    c.end
                )
            })
            .collect();
        let mut chosen = self.active;
        egui::ComboBox::from_id_salt("cue")
            .width(ui.available_width() - 6.)
            .selected_text(
                chosen
                    .map(|i| labels[i].as_str())
                    .unwrap_or("已选新目标 · 添加角色后编辑"),
            )
            .truncate()
            .show_ui(ui, |ui| {
                for (i, label) in labels.iter().enumerate() {
                    ui.selectable_value(&mut chosen, Some(i), label);
                }
            });
        // The bars are ordered back to front. Clicking one both selects
        // the cue and scrubs that same interval.
        egui::ScrollArea::vertical()
            .id_salt("cue_bars")
            .max_height(86.)
            .show(ui, |ui| {
                for (i, c) in cues.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 13.),
                        egui::Sense::click_and_drag(),
                    );
                    let x = |t: u32| r.left() + r.width() * t as f32 / duration as f32;
                    let bar = Rect::from_x_y_ranges(
                        x(c.start)..=x(c.end).max(x(c.start) + 1.),
                        r.y_range(),
                    );
                    let paint = ui.painter_at(r);
                    paint.rect_filled(r, 2., Color32::from_rgb(26, 38, 52));
                    paint.rect_filled(
                        bar,
                        2.,
                        tint(c.role).gamma_multiply(if Some(i) == chosen { 1. } else { 0.55 }),
                    );
                    paint.vline(x(tick), r.y_range(), (1.5, Color32::WHITE));
                    if (resp.clicked() || resp.dragged())
                        && let Some(pos) = resp.interact_pointer_pos()
                    {
                        chosen = Some(i);
                        seek = Some(
                            (((pos.x - r.left()) / r.width() * duration as f32) as u32)
                                .clamp(c.start, c.end - 1),
                        );
                    }
                    resp.on_hover_text(&labels[i]);
                }
            });
        if self.active != chosen {
            self.active = chosen;
            self.pick = None;
        }
        let i = self.active?;
        editor(ui, &mut cues[i], doc, tick, duration);
        ui.horizontal(|ui| {
            if ui.add_enabled(i > 0, egui::Button::new("上移")).clicked() {
                cues.swap(i, i - 1);
                self.active = Some(i - 1);
            }
            if ui
                .add_enabled(i + 1 < cues.len(), egui::Button::new("下移"))
                .clicked()
            {
                cues.swap(i, i + 1);
                self.active = Some(i + 1);
            }
            if ui.add_enabled(can_add, egui::Button::new("复制")).clicked() {
                self.active = Some(cues.len());
                cues.push(cues[i].clone());
            }
            if button(ui, "删除段") {
                cues.remove(i);
                self.active = i.checked_sub(1);
            }
        });
        ui.small("同一目标的时段重叠时，下方优先。");
        seek
    }
}
fn clearance(ui: &mut Ui, p: &mut Program) {
    if p.cues.is_empty() {
        ui.colored_label(Color32::GOLD, "尚未添加主体，请先在「角色」中标记。");
    }
    hit(ui.checkbox(&mut p.smart, "智能动态留白"), "智能动态留白");
    ui.small("手动分层可独立使用。智能模式综合所有机位，一次生成相同的动画。");
    ui.add_enabled_ui(p.smart, |ui| {
        ui.add(
            egui::Slider::new(&mut p.strength, 0.0..=1.0)
                .step_by(0.01)
                .text("强度"),
        );
        ui.horizontal(|ui| {
            hit(
                ui.add(
                    DragValue::new(&mut p.clearance)
                        .prefix("净空 ")
                        .range(0.01..=5.)
                        .speed(0.01)
                        .suffix(" 格"),
                ),
                "净空",
            );
            ui.add(
                DragValue::new(&mut p.softness)
                    .prefix("过渡 ")
                    .range(0.01..=5.)
                    .speed(0.01)
                    .suffix(" 格"),
            );
        });
        ui.add(
            DragValue::new(&mut p.recovery)
                .prefix("恢复 ")
                .range(0..=40)
                .suffix(" 刻"),
        );
        ui.add(
            DragValue::new(&mut p.budget)
                .range(0..=16384)
                .prefix("每刻预算 "),
        )
        .on_hover_text("填 0 关闭额外限额，单位为发射点。");
        ui.small("预算填 0 不额外限量。优先保留主体与轮廓。");
    });
    ui.add(
        DragValue::new(&mut p.history)
            .range(0..=40)
            .prefix("预测余辉 ")
            .suffix(" 刻"),
    );
    ui.small("根据已发出的颗粒估计残影。真实寿命有随机性，请到游戏复核。");
}

impl Studio {
    pub(super) fn focus_open(&self) -> bool {
        self.tab == Tab::View && self.focus.open
    }
    pub(super) fn focus_page(&self) -> Option<usize> {
        self.focus_open().then_some(self.focus.tab)
    }
    pub(super) fn toggle_focus(&mut self) {
        if self.focus.tab == vision::PAGE {
            self.focus.tab = 0;
            self.focus.open = false;
        }
        self.focus.open = !self.focus.open;
        self.focus.drag = None;
        self.focus.pick = None;
        self.running = false;
        if self.focus.open {
            self.focus.active = None;
            self.tools.load = false;
            self.tools.layers = false;
            self.editor.observe = true;
            self.message = "点选发射层或随动轨道，Shift 点选独立采样点。F6 进入构图检查。".into();
        }
    }
    pub(super) fn focus_header(&mut self, ui: &mut Ui) {
        if self.vision_open() {
            self.vision_header(ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.colored_label(MINT, "视觉焦点");
            for (i, label) in ["角色", "留白", "机位"].iter().enumerate() {
                hit(ui.selectable_value(&mut self.focus.tab, i, *label), label);
            }
        });
    }
    pub(super) fn focus_inspect(&mut self, ui: &mut Ui, duration: u32) {
        if self.vision_open() {
            self.vision_inspect(ui, duration);
            return;
        }
        let saved = self.doc.get("focus").is_some();
        let base = read(&self.doc).unwrap_or_default();
        let mut p = self.focus.drag.take().unwrap_or_else(|| base.clone());
        self.focus.view = self.focus.view.min(p.views.len() - 1);
        let jump = match self.focus.tab {
            0 => self
                .focus
                .roles(ui, &self.doc, &mut p, self.tick, self.selected, duration),
            1 => {
                clearance(ui, &mut p);
                None
            }
            _ => self.focus.lenses(
                ui,
                &mut p,
                self.camera,
                self.effect.focus_report(),
                self.tick,
            ),
        };
        if let Some(t) = jump {
            self.jump(t.min(duration - 1));
        }
        ui.separator();
        if let Some(r) = self.effect.focus_report() {
            if r.over_budget > 0 {
                ui.colored_label(
                    Color32::GOLD,
                    format!("{} 刻超过预算，保留受保护点", r.over_budget),
                );
            }
            if self.focus.tab == 1 {
                ui.colored_label(
                    MINT,
                    format!("全程调整 {} 点 · 节省 {} 点", r.adjusted, r.removed),
                );
            }
        }
        let down = ui.input(|i| i.pointer.primary_down());
        if ui.input(|i| i.key_pressed(egui::Key::Escape) || !i.focused) {
            self.focus.cancelled = true;
        }
        if self.focus.cancelled {
            self.focus.cancelled = down;
            return;
        }
        if p != base {
            if down {
                // Keep the valid baked clip untouched until pointer release.
                self.focus.drag = Some(p);
                ui.small("松开更新，Esc 取消");
            } else {
                self.doc["focus"] = json!(p);
                self.running = false;
            }
        } else if saved {
            ui.horizontal(|ui| {
                if hit(
                    ui.add_enabled(self.can_render(), egui::Button::new("构图检查 · F6")),
                    "构图检查 · F6",
                ) {
                    self.start_render(ui.ctx());
                    self.running = false;
                    if let Some(r) = self.render.as_mut() {
                        r.review.open = true;
                    }
                }
                ui.menu_button("更多", |ui| {
                    if button(ui, "移除视觉焦点") {
                        self.doc.as_object_mut().unwrap().remove("focus");
                        self.focus.active = None;
                        ui.close();
                    }
                });
            });
        } else if self.focus.tab != 0 {
            ui.small("添加角色或调整参数后即可检查。");
        }
    }
    pub(super) fn focus_overlay(&mut self, ui: &Ui, response: &egui::Response) {
        if self.vision_open() {
            self.vision_overlay(ui, response);
            return;
        }
        let Ok(sites) = self.effect.frame(self.tick) else {
            return;
        };
        let rect = response.rect;
        let paint = ui.painter_at(rect);
        let project =
            |site: &Site<'_>| self.camera.project(rect, site.position.map(|x| x as f32)).0;
        let program = read(&self.doc).unwrap_or_default();
        if let Some(pos) = response.hover_pos() {
            let closest = sites
                .iter()
                .map(|site| (project(site), site))
                .filter(|(p, _)| p.distance(pos) < 14.)
                .min_by(|(a, _), (b, _)| a.distance_sq(pos).total_cmp(&b.distance_sq(pos)));
            if let Some((p, s)) = closest
                && let Some(e) = layer(&self.doc, s.emitter)
            {
                let mut c = new_cue(
                    e,
                    self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32,
                );
                let rig = e["source"]["kind"] == "skeleton";
                c.track = focus::track(s.index);
                if c.track.is_none() && s.index & mcfx::effect::RELEASE_INDEX == 0 {
                    if ui.input(|i| i.modifiers.shift) {
                        c.point = Some(
                            s.index
                                & if rig {
                                    65535
                                } else {
                                    !mcfx::effect::PROTECTED_INDEX
                                },
                        );
                    } else {
                        c.body = rig;
                    }
                }
                paint.circle_stroke(p, 7., (1.5, Color32::WHITE));
                paint.text(
                    p + egui::vec2(10., -12.),
                    egui::Align2::LEFT_BOTTOM,
                    name(&self.doc, &c),
                    egui::FontId::proportional(13.),
                    Color32::WHITE,
                );
                if response.clicked() {
                    self.focus.tab = 0;
                    self.focus.active = program.cues.iter().rposition(|q| {
                        q.emitter == c.emitter
                            && q.track == c.track
                            && q.point == c.point
                            && q.body == c.body
                            && (q.start..q.end).contains(&self.tick)
                    });
                    self.focus.pick = Some(c);
                    self.running = false;
                    self.message =
                        "已选目标。点「添加角色」编排新段，或从右侧选择已有时段。".into();
                }
            }
        }
        let active = self
            .focus
            .active
            .and_then(|i| program.cues.get(i))
            .or(self.focus.pick.as_ref());
        if let Some(c) = active {
            let rig =
                layer(&self.doc, &c.emitter).is_some_and(|e| e["source"]["kind"] == "skeleton");
            for s in sites
                .iter()
                .filter(|s| c.matches(s, self.tick, rig))
                .take(2048)
            {
                paint.circle_stroke(project(s), 4.5, (1., tint(c.role)));
            }
        }
    }
}

// Keep undo atomic when deleting a layer or track from its own editor.
pub(super) fn prune_layers(doc: &mut Value) {
    if let Some(track) = doc.pointer("/color_score/lighting")
        && let Ok(mut light) =
            serde_json::from_value::<mcfx::effect::stroke::palette::light::Lighting>(track.clone())
    {
        let remaining: Vec<_> = doc["emitters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| light.unified || row["source"]["kind"] == "ink_stroke")
            .filter_map(|e| e["id"].as_str())
            .collect();
        let old = light.clone();
        light.retain_targets(&remaining);
        if remaining.is_empty() {
            if let Some(m) = doc["color_score"].as_object_mut() {
                m.remove("lighting");
            }
        } else if light != old {
            doc["color_score"]["lighting"] = json!(light);
        }
    }
    if doc.get("focus").is_none() {
        return;
    }
    let ids: Vec<_> = doc["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|e| std::iter::once(e).chain(e["copies"].as_array().into_iter().flatten()))
        .map(|e| e["id"].clone())
        .collect();
    if let Some(cues) = doc.pointer_mut("/focus/cues").and_then(Value::as_array_mut) {
        cues.retain(|c| ids.contains(&c["emitter"]));
    }
}
pub(super) fn remove_track(doc: &mut Value, emitter: &str, index: usize) {
    if let Some(cues) = doc.pointer_mut("/focus/cues").and_then(Value::as_array_mut) {
        cues.retain_mut(|c| {
            if c["emitter"] == emitter
                && let Some(t) = c["track"].as_u64()
            {
                if t == index as u64 {
                    return false;
                }
                if t > index as u64 {
                    c["track"] = json!(t - 1);
                }
            }
            true
        });
    }
}
