//! Visual lifetime is authored in the effect document. Picks and trial drags
//! stay local so moving the pointer never rebakes the entire timeline.
use super::{DIM, MINT, Studio, Tab, button, hit};
use eframe::egui::{self, Color32, DragValue, Ui};
use mcfx::{
    effect::vision::{Calibration, Mark, Mode, Program, Rule},
    particle::{self, Kind},
};
use serde_json::json;

mod brush;
mod review;
pub(in crate::studio) use review::Review;

pub(super) const PAGE: usize = 3;
pub(in crate::studio) fn preview_tick(id: &str) -> Option<u32> {
    Some(match id {
        "koi68" => 132,
        "solo68" => 114,
        "flow_a" | "flow_b" | "flow_c" => 211,
        "ember68" => 55,
        "trace68" => 127,
        "cross68" => 122,
        _ => return None,
    })
}

#[derive(Default)]
pub(super) struct Editor {
    brush: brush::Panel,
    draft: Option<Program>,
    cancel: bool,
    pick: Option<Mark>,
    selected: usize,
}

fn note(ui: &mut Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).size(12.).color(DIM));
}

fn title(mode: Mode) -> &'static str {
    match mode {
        Mode::Natural => "自然",
        Mode::Crisp => "清晰",
        Mode::Trail => "拖尾",
        Mode::Dissolve => "渐散",
        Mode::Custom => "自定义",
    }
}

fn dust_curve(profile: &particle::Calibration) -> Option<Calibration> {
    let rows = &profile.ages;
    let radius = rows.first()?[3];
    if profile.sampled == 0
        || rows.len() > 160
        || !(0.0001..=2.).contains(&radius)
        || rows[0][0] != 1.
        || rows.iter().any(|r| !(0.0..=1.).contains(&r[0]))
        || rows.windows(2).any(|p| p[0][0] < p[1][0])
    {
        return None;
    }
    // Observer stores five decimal places. Undo the f32 transport rounding
    // before serializing the historical observations back into a document.
    let decimal = |v: f32| (f64::from(v) * 100_000.).round() / 100_000.;
    let mut survival: Vec<_> = rows.iter().map(|r| decimal(r[0])).collect();
    survival.push(0.);
    Some(Calibration {
        scale: 1.,
        radius: decimal(radius),
        survival,
    })
}

fn calibration(ui: &mut Ui, p: &mut Program) {
    let profile = Kind::Dust.profile();
    let measured = dust_curve(profile);
    let active = measured.is_some() && p.calibration == measured;
    ui.horizontal(|ui| {
        ui.label("尘粒");
        if hit(
            ui.add_enabled(
                measured.is_some(),
                egui::Button::selectable(active, "实测 1.21.8"),
            )
            .on_hover_text(format!(
                "Observer 的 {} 个校准样本。仅尺寸 1 的普通尘粒直接采用实测曲线。",
                profile.sampled
            )),
            "实测 1.21.8",
        ) {
            p.calibration = measured.clone();
        }
        if hit(
            ui.add_enabled(p.calibration.is_some(), egui::Button::new("恢复内置"))
                .on_hover_text("清除当前校准，恢复解析模型"),
            "恢复内置",
        ) {
            p.calibration = None;
        }
    });
    if measured.is_none() {
        ui.colored_label(Color32::GOLD, "校准样本不完整，保留现有设置");
    } else if p.calibration.is_some() && p.calibration != measured {
        note(ui, "当前使用工程内保存的校准曲线");
    }
}

fn modes(ui: &mut Ui, mode: &mut Mode, grain: &mut f64, refresh: &mut u32, local: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        for m in [
            Mode::Natural,
            Mode::Crisp,
            Mode::Trail,
            Mode::Dissolve,
            Mode::Custom,
        ] {
            let label = title(m);
            let key = if local {
                format!("规则{label}")
            } else {
                label.into()
            };
            hit(ui.selectable_value(mode, m, label), &key);
        }
    });
    if !local {
        note(
            ui,
            match mode {
                Mode::Natural => "保留原始颗粒。可单独启用避让或在场预算。",
                Mode::Crisp => "移动越快，尘粒越小，减少旧轮廓的残留。",
                Mode::Trail => "保留快段的连续笔触，减少慢段重复发射。",
                Mode::Dissolve => "越接近时段末尾，颗粒越小、发射越疏。",
                Mode::Custom => "倍率只影响尘粒。间隔作用于同一采样点。",
            },
        );
    }
    if *mode == Mode::Custom {
        ui.horizontal_wrapped(|ui| {
            for (label, response) in [
                (
                    "颗粒倍率",
                    ui.add(
                        DragValue::new(grain)
                            .prefix("倍率 ")
                            .range(0.1..=1.)
                            .speed(0.01),
                    ),
                ),
                (
                    "最小间隔",
                    ui.add(
                        DragValue::new(refresh)
                            .prefix("最小间隔 ")
                            .suffix(" 刻")
                            .range(1..=24),
                    ),
                ),
            ] {
                let key = if local {
                    format!("规则{label}")
                } else {
                    label.into()
                };
                hit(response, &key);
            }
        });
    }
}

fn target(app: &Studio, rule: &Rule) -> String {
    let name: &str = if !rule.instance.is_empty() {
        &rule.instance
    } else if !rule.emitter.is_empty() {
        super::layer(&app.doc, &rule.emitter).map_or(rule.emitter.as_str(), super::caption)
    } else {
        "全部来源"
    };
    format!(
        "{name}{}",
        rule.layer
            .map_or(String::new(), |i| format!(" · 层 {}", i + 1))
    )
}

fn rule_for(mark: &Mark, protect: bool) -> Rule {
    Rule {
        emitter: mark.emitter.clone(),
        instance: mark.instance.clone(),
        binding: mark.binding,
        layer: mark.layer,
        mode: mark.mode,
        protect,
        ..Default::default()
    }
}

fn ordinal(ui: &mut Ui, name: &str, number: &mut Option<usize>, max: usize) {
    let mut v = number.map_or(0, |n| n + 1);
    if ui
        .add(DragValue::new(&mut v).prefix(name).range(0..=max))
        .changed()
    {
        *number = v.checked_sub(1);
    }
}

fn rule_editor(ui: &mut Ui, app: &Studio, r: &mut Rule, duration: u32) {
    let picker = egui::ComboBox::from_id_salt("vision_source")
        .width(ui.available_width() - 6.)
        .selected_text(target(app, r))
        .truncate();
    picker.show_ui(ui, |ui| {
        if ui
            .selectable_label(r.emitter.is_empty() && r.instance.is_empty(), "全部来源")
            .clicked()
        {
            r.emitter.clear();
            r.instance.clear();
            r.binding = None;
            r.layer = None;
        }
        for e in app.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|e| std::iter::once(e).chain(e["copies"].as_array().into_iter().flatten()))
        {
            if let Some(id) = e["id"].as_str()
                && ui
                    .selectable_label(r.emitter == id && r.instance.is_empty(), super::caption(e))
                    .clicked()
            {
                r.emitter = id.into();
                r.instance.clear();
                r.binding = None;
                r.layer = None;
            }
        }
        if let Some(sim) = app.effect.simulation_report() {
            for inst in sim.instances.iter().filter(|x| x.emitted > 0) {
                let label = format!("{}t · {}", inst.start, inst.key);
                if ui
                    .selectable_label(
                        r.instance == inst.key && r.binding == Some(inst.binding),
                        label,
                    )
                    .clicked()
                {
                    r.emitter.clear();
                    r.instance.clone_from(&inst.key);
                    r.binding = Some(inst.binding);
                    r.layer = None;
                }
            }
        }
    });
    if app.effect.simulation_report().is_some() || r.binding.is_some() || r.layer.is_some() {
        ui.horizontal(|ui| {
            ordinal(ui, "事件 ", &mut r.binding, 16);
            ordinal(ui, "图层 ", &mut r.layer, 8);
            note(ui, "0 表示全部");
        });
    }
    ui.horizontal_wrapped(|ui| {
        hit(
            ui.add(
                DragValue::new(&mut r.start)
                    .prefix("从 ")
                    .range(0..=duration - 1),
            ),
            "规则开始",
        );
        if r.end != 0 {
            r.end = r.end.max(r.start + 1);
            hit(
                ui.add(
                    DragValue::new(&mut r.end)
                        .prefix("至 ")
                        .range(r.start + 1..=duration),
                )
                .on_hover_text("不含结束刻"),
                "规则结束",
            );
        }
        let mut follow = r.end == 0;
        if ui.checkbox(&mut follow, "随片尾").changed() {
            r.end = if follow { 0 } else { duration };
        }
    });
    hit(
        ui.checkbox(&mut r.protect, "锁定轮廓")
            .on_hover_text("保留此来源的原始发射，允许超过在场预算"),
        "锁定轮廓",
    );
    ui.add_enabled_ui(!r.protect, |ui| {
        modes(ui, &mut r.mode, &mut r.grain, &mut r.refresh, true)
    });
}

fn rules(ui: &mut Ui, app: &Studio, editor: &mut Editor, p: &mut Program, duration: u32) {
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        ui.colored_label(MINT, format!("局部规则 · {}", p.rules.len()))
            .on_hover_text("下方优先");
        if !p.rules.is_empty() {
            let index = &mut editor.selected;
            *index = (*index).min(p.rules.len() - 1);
            if ui
                .add_enabled(*index > 0, egui::Button::new("上移").small())
                .clicked()
            {
                p.rules.swap(*index, *index - 1);
                *index -= 1;
            }
            if ui
                .add_enabled(
                    *index + 1 < p.rules.len(),
                    egui::Button::new("下移").small(),
                )
                .clicked()
            {
                p.rules.swap(*index, *index + 1);
                *index += 1;
            }
            if hit(ui.small_button("删除规则"), "删除规则") {
                p.rules.remove(*index);
            }
        }
    });
    if let Some(pick) = &editor.pick {
        ui.add(
            egui::Label::new(format!(
                "{}t · {}",
                pick.birth,
                target(app, &rule_for(pick, false))
            ))
            .truncate(),
        )
        .on_hover_text(review::description(pick));
    } else {
        note(ui, "点视口选来源，在 F6 可追溯历史颗粒。");
    }
    ui.horizontal(|ui| {
        let room = p.rules.len() < 128;
        let add = hit(
            ui.add_enabled(room, egui::Button::new("新增规则")),
            "新增规则",
        );
        let protect = hit(
            ui.add_enabled(room && editor.pick.is_some(), egui::Button::new("保护所选")),
            "保护所选",
        );
        if add || protect {
            let mut r = editor.pick.as_ref().map_or_else(
                || Rule {
                    mode: p.mode,
                    ..Default::default()
                },
                |m| rule_for(m, protect),
            );
            r.grain = p.grain;
            r.refresh = p.refresh;
            editor.selected = p.rules.len();
            p.rules.push(r);
        }
        if editor.pick.is_some() && ui.small_button("清除选择").clicked() {
            editor.pick = None;
        }
    });
    if p.rules.is_empty() {
        return;
    }
    let index = &mut editor.selected;
    *index = (*index).min(p.rules.len() - 1);
    let label = |i: usize| {
        let r = &p.rules[i];
        format!(
            "{} · {} · {}",
            i + 1,
            if r.protect { "保护" } else { title(r.mode) },
            target(app, r)
        )
    };
    egui::ComboBox::from_id_salt("vision_rule")
        .width(ui.available_width() - 6.)
        .selected_text(label(*index))
        .truncate()
        .show_ui(ui, |ui| {
            for i in 0..p.rules.len() {
                ui.selectable_value(index, i, label(i));
            }
        });
    rule_editor(ui, app, &mut p.rules[*index], duration);
}

impl Studio {
    pub(in crate::studio) fn clear_vision_selection(&mut self) {
        self.focus.vision = Editor::default();
    }

    pub(in crate::studio) fn vision_open(&self) -> bool {
        self.focus_open() && self.focus.tab == PAGE
    }
    pub(in crate::studio) fn open_vision(&mut self) {
        self.choose_tab(Tab::View);
        self.toggle_focus();
        self.focus.tab = PAGE;
        self.focus.vision.brush.open = false;
        self.focus.vision.brush.reset_drag();
        self.focus.vision.draft = None;
        self.message = "点选当刻颗粒设定保护规则   ·   F6 查看历史与优化对照".into();
    }
    pub(super) fn vision_header(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, "动态轮廓");
            let brush = &mut self.focus.vision.brush;
            if hit(ui.selectable_label(!brush.open, "整体"), "整体轮廓") {
                brush.open = false;
                self.focus.vision.draft = None;
            }
            if hit(ui.selectable_label(brush.open, "局部绘制"), "笔刷页") {
                brush.open = true;
                self.focus.vision.draft = None;
                self.running = false;
            }
        });
    }

    fn brush_inspect(&mut self, ui: &mut Ui, duration: u32) {
        let base = brush::program(self);
        let preview = self.can_render() && self.effect.vision_report().is_some();
        let mut editor = std::mem::take(&mut self.focus.vision);
        let mut p = editor.draft.take().unwrap_or_else(|| base.clone());
        let mut inspect = false;
        ui.horizontal(|ui| {
            note(ui, format!("属性层 {} / 64", p.brushes.len()));
            inspect = hit(
                ui.add_enabled(preview, egui::Button::new("检查轮廓 · F6")),
                "检查轮廓 · F6",
            );
        });
        editor.brush.navigation(ui, self, duration, &p);
        editor.brush.controls(ui, self, &mut p, duration);
        let down = ui.input(|i| i.pointer.primary_down());
        editor.cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape) || !i.focused);
        if editor.cancel {
            editor.cancel = down;
        } else if p != base {
            if down {
                editor.draft = Some(p);
                note(ui, "松开更新 · Esc 取消");
            } else {
                self.doc["vision"] = json!(p);
                self.running = false;
            }
        }
        self.focus.vision = editor;
        if inspect {
            self.start_render(ui.ctx());
            self.running = false;
        }
    }

    pub(super) fn vision_inspect(&mut self, ui: &mut Ui, duration: u32) {
        if self.brush_open() {
            self.brush_inspect(ui, duration);
            return;
        }
        let Some(value) = self.doc.get("vision") else {
            ui.label("检查新发射和历史颗粒的重叠，按来源保留关键轮廓。");
            if button(ui, "启用视觉寿命") {
                self.doc["vision"] = json!(Program::default());
                self.running = false;
            }
            note(ui, "启用后默认只分析。可随时移除，恢复原始发射。");
            return;
        };
        let base: Program = serde_json::from_value(value.clone()).unwrap_or_default();
        let mut editor = std::mem::take(&mut self.focus.vision);
        let mut p = editor.draft.take().unwrap_or_else(|| base.clone());
        modes(ui, &mut p.mode, &mut p.grain, &mut p.refresh, false);
        if !matches!(p.mode, Mode::Natural | Mode::Custom) || p.avoid || !p.rules.is_empty() {
            hit(
                ui.add(
                    egui::Slider::new(&mut p.strength, 0.0..=1.)
                        .step_by(0.01)
                        .clamping(egui::SliderClamping::Edits)
                        .max_decimals(2)
                        .text("强度"),
                ),
                "轮廓强度",
            );
        }
        ui.horizontal_wrapped(|ui| {
            hit(
                ui.add(
                    DragValue::new(&mut p.history)
                        .prefix("回看 ")
                        .suffix(" 刻")
                        .range(1..=64),
                ),
                "回看长度",
            );
            hit(
                ui.add(
                    DragValue::new(&mut p.budget)
                        .prefix("在场预算 ")
                        .range(0..=16384),
                )
                .on_hover_text("0 表示不限。按每刻预计仍在场的颗粒数分配。"),
                "在场预算",
            );
        });
        hit(
            ui.checkbox(&mut p.avoid, "多机位避让")
                .on_hover_text("使用视觉焦点中的机位，降低遮挡来源的发射密度与尘粒大小"),
            "多机位避让",
        );
        calibration(ui, &mut p);
        if let Some(report) = self.effect.vision_report() {
            ui.horizontal(|ui| {
                ui.colored_label(
                    MINT,
                    format!(
                        "指令 {} 改为 {}",
                        report.before.commands, report.after.commands
                    ),
                );
                note(ui, format!("保护 {}", report.after.protected));
            });
            if report.after.over > 0. {
                ui.colored_label(
                    Color32::GOLD,
                    format!("受保护颗粒超预算，峰值 +{:.1}", report.after.over),
                );
            }
            if report.truncated {
                ui.colored_label(Color32::GOLD, "余辉可能超出回看窗口");
            }
            if !report.unmatched.is_empty() {
                ui.colored_label(
                    Color32::GOLD,
                    format!(
                        "未命中规则 {:?}",
                        report.unmatched.iter().map(|i| i + 1).collect::<Vec<_>>()
                    ),
                );
            }
            if let Some(t) = review::chart(ui, report, self.focus.view, self.tick, 42.) {
                self.jump(t.min(duration - 1));
            }
        }
        if hit(
            ui.add_enabled(self.can_render(), egui::Button::new("检查轮廓 · F6")),
            "检查轮廓 · F6",
        ) {
            self.start_render(ui.ctx());
            self.running = false;
        }
        rules(ui, self, &mut editor, &mut p, duration);
        ui.separator();
        if button(ui, "移除视觉寿命") {
            self.doc.as_object_mut().unwrap().remove("vision");
            self.running = false;
            return;
        }
        let down = ui.input(|i| i.pointer.primary_down());
        editor.cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape) || !i.focused);
        if editor.cancel {
            editor.cancel = down;
        } else if p != base {
            if down {
                editor.draft = Some(p);
                note(ui, "松开更新 · Esc 取消");
            } else {
                self.doc["vision"] = json!(p);
                self.running = false;
            }
        }
        self.focus.vision = editor;
    }

    pub(super) fn vision_overlay(&mut self, ui: &Ui, response: &egui::Response) {
        if self.brush_open() {
            self.local_brush_overlay(ui, response);
            return;
        }
        if self.effect.vision_report().is_none() {
            return;
        }
        let Some(pos) = response.hover_pos() else {
            return;
        };
        let Ok(sites) = self.effect.frame(self.tick) else {
            return;
        };
        let rect = response.rect;
        let Some((p, site)) = sites
            .iter()
            .map(|s| (self.camera.project(rect, s.position.map(|v| v as f32)).0, s))
            .filter(|(p, _)| p.distance(pos) < 13.)
            .min_by(|(a, _), (b, _)| a.distance_sq(pos).total_cmp(&b.distance_sq(pos)))
        else {
            return;
        };
        let painter = ui.painter_at(rect);
        painter.circle_stroke(p, 7., (1.5, MINT));
        painter.text(
            p + egui::vec2(10., -10.),
            egui::Align2::LEFT_BOTTOM,
            format!(
                "{} · 第 {} 刻",
                super::layer(&self.doc, site.emitter).map_or(site.emitter, super::caption),
                self.tick
            ),
            egui::FontId::proportional(14.),
            Color32::WHITE,
        );
        if response.clicked() {
            self.running = false;
            self.focus.vision.pick =
                self.effect
                    .vision_frame(self.tick, false)
                    .into_iter()
                    .find(|m| {
                        m.age == 0
                            && m.emitter == site.emitter
                            && (m.index ^ site.index) & !mcfx::effect::PROTECTED_INDEX == 0
                    });
        }
    }
}

#[test]
fn vision68_invalid_calibration_keeps_previous_curve_available() {
    let mut profile = particle::Calibration {
        queue: 0,
        sampled: 10,
        ages: Vec::new(),
    };
    assert!(dust_curve(&profile).is_none());
    profile.ages = vec![[1., 0., 0., 0.2, 1., 0., 0., 0.]; 3];
    profile.ages[1][0] = 0.5;
    assert!(dust_curve(&profile).is_none());
    profile.ages[2][0] = f32::NAN;
    assert!(dust_curve(&profile).is_none());
    profile.ages[2][0] = 0.2;
    assert_eq!(dust_curve(&profile).unwrap().survival, [1., 0.5, 0.2, 0.]);
    profile.ages[0][3] = 0.;
    assert!(dust_curve(&profile).is_none());
}
