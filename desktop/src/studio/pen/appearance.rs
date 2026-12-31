//! Locked dust finishing. Tool preferences never enter the document until
//! an actual dab, slider edit or key placement.
use super::*;
use egui::{RichText, Slider};
use mcfx::effect::stroke::{Dab, Look, LookKey, Refine};
mod colors;
mod inspect;
mod tracks;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Tab {
    #[default]
    Base,
    Brush,
    Keys,
    Colors,
    Check,
}
pub(super) struct Desk {
    pub(super) window: u32,
    pub(super) tab: Tab,
    pub(super) brush: Dab,
    pub(super) erase: bool,
    pub(super) gesture: Option<pointer::BrushDrag>,
    timing: Option<tracks::Move>,
    check: inspect::Check,
    colors: colors::Editor,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            window: 3,
            tab: Tab::Base,
            brush: Dab {
                arc: 0.5,
                radius: 0.12,
                hardness: 0.25,
                look: Look {
                    size: 1.25,
                    tint: [0.85, 0.97, 1.],
                    mix: 0.65,
                    ..Default::default()
                },
            },
            erase: false,
            gesture: None,
            timing: None,
            check: Default::default(),
            colors: Default::default(),
        }
    }
}
pub(super) fn store(app: &mut Studio, r: &Refine) {
    let duration = app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(0) as u32;
    if let Err(e) = r.validate(duration) {
        app.message = format!("无法精修 · {e:#}");
        return;
    }
    app.doc["emitters"][app.selected]["refine"] = json!(r);
    app.running = false;
    app.finish_edit();
}
fn slider(ui: &mut Ui, label: &str, value: &mut f64, min: f64, max: f64) {
    hit(
        ui.add(
            Slider::new(value, min..=max)
                .text(label)
                .max_decimals(3)
                .clamping(egui::SliderClamping::Edits),
        ),
        &format!("精修{label}"),
    );
}
fn controls(ui: &mut Ui, look: &mut Look) {
    slider(ui, "颗粒倍率", &mut look.size, 0.1, 4.);
    slider(ui, "亮度", &mut look.gain, 0., 4.);
    ui.horizontal(|ui| {
        let mut c = look.tint.map(|v| v as f32);
        if ui.color_edit_button_rgb(&mut c).changed() {
            look.tint = c.map(f64::from);
            if look.mix == 0. {
                look.mix = 1.;
            }
        }
        ui.label("染色");
        if button(ui, "墨青") {
            look.tint = [0.04, 0.36, 0.42];
            look.mix = 0.9;
        }
        if button(ui, "霜白") {
            look.tint = [0.88, 0.98, 1.];
            look.mix = 0.95;
        }
        if button(ui, "原色") {
            look.mix = 0.;
        }
    });
    slider(ui, "混色", &mut look.mix, 0., 1.);
    slider(ui, "淡出", &mut look.fade, 0., 1.);
}
fn budget(app: &Studio, ui: &mut Ui) {
    let Some(life) = app.effect.lifetime_range() else {
        return;
    };
    let cap = app
        .effect
        .cadence_report()
        .map(|r| r.alive_limit)
        .filter(|&n| n != 0 && n != u64::MAX);
    let risk = cap.is_some_and(|c| life.upper > c);
    let color = if risk { GOLD } else { MINT };
    let target = cap.map(|v| format!(" / {v}")).unwrap_or_default();
    ui.colored_label(
        color,
        format!("在场 {}　90% 上界 {}{target}", life.expected, life.upper),
    )
    .on_hover_text(format!(
        "全作原始发射，未扣距离抽稀。预计峰值范围 {}–{}，建议预留 {}。额外到达一批时约 {}。",
        life.lower, life.upper, life.reserve, life.stress
    ));
    if let Some(limit) = cap
        && risk
    {
        ui.colored_label(
            GOLD,
            format!("上界超出 {} 颗，试着减小颗粒", life.upper - limit),
        );
    }
}

impl Desk {
    pub(super) fn dragging(&self) -> bool {
        self.gesture.is_some() || self.timing.is_some() || self.colors.dragging()
    }
    pub(super) fn reset_drag(&mut self) {
        self.gesture = None;
        self.timing = None;
        self.colors.cancel();
    }
    fn preview_controls(&mut self, app: &Studio, ui: &mut Ui) {
        budget(app, ui);
        ui.horizontal_wrapped(|ui| {
            ui.label("各层取最近一批");
            hit(
                ui.add(
                    egui::DragValue::new(&mut self.window)
                        .range(1..=10)
                        .suffix(" 刻"),
                )
                .on_hover_text(
                    "几何预览专用。1 刻只显示本刻，交替发射时可设为间隔刻数。F6 查看余辉。",
                ),
                "精修合看",
            );
            if self.window > 1 && button(ui, "只看本刻") {
                self.window = 1;
            }
        });
        ui.separator();
    }
    pub(super) fn inspect(&mut self, app: &mut Studio, ui: &mut Ui, duration: u32) {
        let layer = &app.doc["emitters"][app.selected];
        let active = layer.get("refine").is_some();
        let Ok(mut r) = Refine::read(layer) else {
            return;
        };
        let original = r.clone();
        let mut locked = r.locked;
        ui.spacing_mut().item_spacing.y = 5.;
        ui.spacing_mut().slider_width = (ui.available_width() - 124.).clamp(75., 146.);
        ui.horizontal_wrapped(|ui| {
            let lock=ui.checkbox(&mut locked,RichText::new("锁定采样").strong()).on_hover_text(
                "只锁外观编辑。点位、落笔时刻和次序保持不变。修改造型、动作、部署画质仍会重算。");
            hit(lock, "锁定采样");
            ui.colored_label(
                if locked { MINT } else { GOLD },
                if !locked {
                    "跟随尺寸重采样"
                } else if r.reference.is_some() {
                    "保持已选排布"
                } else {
                    "保持原排布"
                },
            );
        });
        r.set_locked(locked);
        self.preview_controls(app, ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (tab, label) in [
                (Tab::Base, "整笔"),
                (Tab::Brush, "局部"),
                (Tab::Keys, "动画"),
                (Tab::Colors, "色彩"),
                (Tab::Check, "对照"),
            ] {
                if hit(
                    ui.selectable_value(&mut self.tab, tab, label),
                    &format!("精修{label}"),
                ) {
                    self.reset_drag();
                }
            }
        });
        match self.tab {
            Tab::Base => {
                ui.small("颗粒独立于线宽，增大颗粒也会延长余辉。");
                controls(ui, &mut r.base);
                ui.horizontal_wrapped(|ui| {
                    if button(ui, "细一档") {
                        r.base.size = (r.base.size * 0.95).max(0.1);
                    }
                    if button(ui, "粗一档") {
                        r.base.size = (r.base.size * 1.05).min(4.);
                    }
                    if button(ui, "整笔复原") {
                        r.base = Look::default();
                    }
                });
                ui.small(format!(
                    "局部 {} 处　外观帧 {} 个",
                    r.marks.len(),
                    r.keys.len()
                ));
                if active && button(ui, "移除本层精修") {
                    if let Some(color) = r.color.take() {
                        store(
                            app,
                            &Refine {
                                color: Some(color),
                                ..Default::default()
                            },
                        );
                    } else {
                        app.doc["emitters"][app.selected]
                            .as_object_mut()
                            .unwrap()
                            .remove("refine");
                        app.finish_edit();
                    }
                    return;
                }
            }
            Tab::Brush => {
                ui.horizontal_wrapped(|ui| {
                    hit(
                        ui.selectable_value(&mut self.erase, false, "涂抹"),
                        "精修涂抹",
                    );
                    hit(
                        ui.selectable_value(&mut self.erase, true, "橡皮"),
                        "精修橡皮",
                    );
                    if button(ui, "清除局部") {
                        r.marks.clear();
                    }
                });
                ui.small(format!("沿线拖动 · Ctrl 擦除 · {} / 128", r.marks.len()));
                slider(ui, "笔刷半径", &mut self.brush.radius, 0.002, 1.);
                if !self.erase {
                    slider(ui, "笔刷硬度", &mut self.brush.hardness, 0., 1.);
                    controls(ui, &mut self.brush.look);
                }
            }
            Tab::Keys => {
                let t = app.tick.min(duration - 1);
                if duration > 1 {
                    ui.collapsing("沿线高光", |ui| {
                        if let Some(mut h) = r.sweep {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("起止刻");
                                ui.add(egui::DragValue::new(&mut h.start).range(0..=h.end - 1));
                                ui.add(
                                    egui::DragValue::new(&mut h.end)
                                        .range(h.start + 1..=duration - 1),
                                );
                            });
                            slider(ui, "起点", &mut h.from, 0., 1.);
                            slider(ui, "终点", &mut h.to, 0., 1.);
                            slider(ui, "光带半径", &mut h.radius, 0.002, 1.);
                            ui.push_id("sweep", |ui| controls(ui, &mut h.look));
                            r.sweep = if button(ui, "移除高光") {
                                None
                            } else {
                                Some(h)
                            };
                        } else if button(ui, "从当前刻扫向笔尖") {
                            r.sweep = Some(mcfx::effect::stroke::refine::Sweep {
                                start: t.min(duration - 2),
                                end: (t + 32).min(duration - 1),
                                from: 0.,
                                to: 1.,
                                radius: self.brush.radius,
                                look: self.brush.look,
                            });
                        }
                    });
                }
                let i = r.keys.partition_point(|k| k.tick < t);
                let at = r.keys.get(i).is_some_and(|k| k.tick == t);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("第 {t} 刻"));
                    if at {
                        if button(ui, "删外观帧") {
                            r.keys.remove(i);
                        }
                    } else if button(ui, "加外观帧") {
                        r.put_key(LookKey {
                            tick: t,
                            look: r.at(t),
                            smooth: true,
                        });
                    }
                    if let Some(k) = r.keys.iter().rev().find(|k| k.tick < t)
                        && button(ui, "前帧")
                    {
                        app.jump(k.tick);
                    }
                    if let Some(k) = r.keys.iter().find(|k| k.tick > t)
                        && button(ui, "后帧")
                    {
                        app.jump(k.tick);
                    }
                });
                if let Some(key) = r.keys.iter_mut().find(|k| k.tick == t) {
                    controls(ui, &mut key.look);
                    ui.checkbox(&mut key.smooth, "缓入缓出到下一帧");
                    ui.small("淡出会缩小并压暗新生彩尘，已发出的颗粒自然消散。");
                } else {
                    let k = r.at(t);
                    ui.label(format!(
                        "当前插值　尺寸 ×{:.2}　亮度 ×{:.2}",
                        k.size, k.gain
                    ));
                    ui.small("双击下方时间轴添加外观帧。首帧之前、末帧之后保持端点值。");
                }
            }
            Tab::Colors => self.colors.show(app, ui, duration),
            Tab::Check => self.check.show(app, ui),
        }
        if original != r {
            if let Err(e) = r.validate(duration) {
                app.message = e.to_string();
                return;
            }
            app.doc["emitters"][app.selected]["refine"] = json!(r);
            app.running = false;
        }
    }
}
