//! A local attribute layer binds to one material source. The brush never
//! writes world positions or viewport pixels into a project.
use super::{MINT, Program, Studio, hit, json, note};
use eframe::egui::{self, Color32, Pos2, Ui};
use mcfx::effect::vision::{Brush, BrushPoint, Mark};
use serde_json::Value;

mod inspector;
mod stroke;

use stroke::Stroke;
const LIMIT: usize = 64;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Tool {
    #[default]
    Paint,
    Smooth,
    Erase,
    Sample,
}

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Tool::Paint => "绘制",
            Tool::Smooth => "平滑",
            Tool::Erase => "擦除",
            Tool::Sample => "拾取",
        }
    }
}

#[derive(Clone, Copy)]
struct Pen {
    tool: Tool,
    radius: f32,
    hardness: f32,
    strength: f64,
    through: bool,
    depth: f32,
}
impl Default for Pen {
    fn default() -> Self {
        Self {
            tool: Tool::Paint,
            radius: 30.,
            hardness: 0.5,
            strength: 1.,
            through: false,
            depth: 0.6,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Page {
    #[default]
    Brush,
    Properties,
    Protection,
}

pub(super) struct Panel {
    pub open: bool,
    known: Option<usize>,
    selected: Option<usize>,
    template: Brush,
    pen: Pen,
    page: Page,
    mask: bool,
    pressed: bool,
    sample: Option<BrushPoint>,
    pending: Option<BrushPoint>,
    stroke: Option<Stroke>,
    first: u32,
    last: u32,
}
fn template() -> Brush {
    Brush {
        color: Some([1., 0.34, 0.11]),
        ..Default::default()
    }
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            known: None,
            selected: None,
            template: template(),
            pen: Pen::default(),
            page: Page::Brush,
            mask: true,
            pressed: false,
            sample: None,
            pending: None,
            stroke: None,
            first: 0,
            last: 0,
        }
    }
}

pub(super) fn program(app: &Studio) -> Program {
    app.doc
        .get("vision")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}

fn bind(layer: &mut Brush, point: &BrushPoint) {
    let source = Brush::from_point(point);
    layer.emitter = source.emitter;
    layer.instance = source.instance;
    layer.binding = source.binding;
    layer.layer = source.layer;
    layer.signature = source.signature;
}

fn label(layer: &Brush, index: usize) -> String {
    let name = if !layer.name.is_empty() {
        &layer.name
    } else if !layer.instance.is_empty() {
        &layer.instance
    } else {
        &layer.emitter
    };
    format!(
        "{} · {name}{}",
        index + 1,
        if layer.enabled { "" } else { "  已停用" }
    )
}

// Even a full-strength interpolation may differ from its authored target
// by one ULP. Picking the same color must not dirty an otherwise clean file.
// Keep fractional blends and calibrated colors at their original precision.
fn picked_color(doc: &Value, mark: &Mark) -> [f64; 3] {
    for &index in mark.brushes.iter().rev() {
        if let Some(rgb) = doc
            .pointer("/vision/brushes")
            .and_then(|v| v.get(index))
            .and_then(|v| v.get("color"))
            && let Ok(color) = serde_json::from_value::<[f64; 3]>(rgb.clone())
            && color
                .into_iter()
                .zip(mark.color)
                .all(|(a, b)| (a - b).abs() <= f64::EPSILON * 2.)
        {
            return color;
        }
    }
    mark.color
}

fn tint(color: [f64; 3]) -> Color32 {
    let [r, g, b] = color.map(|c| (255. * c.clamp(0., 1.)).round() as u8);
    Color32::from_rgb(r, g, b)
}

fn dot(paint: &egui::Painter, pos: Pos2, weight: f64, color: Color32) {
    if weight > 0. {
        paint.circle_stroke(
            pos,
            3. + 3. * weight as f32,
            (1.8, color.gamma_multiply(0.35 + 0.65 * weight as f32)),
        );
    }
}

impl Panel {
    pub fn reset_drag(&mut self) {
        self.pressed = false;
        self.stroke = None;
        self.pending = None;
    }
    pub fn select_mark(&mut self, mark: &Mark, doc: &Value) {
        self.known = Some(
            doc.pointer("/vision/brushes")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
        );
        self.open = true;
        self.selected = mark.brushes.last().copied();
        self.pen.tool = Tool::Paint;
        self.sample = Some(BrushPoint {
            emitter: mark.emitter.clone(),
            instance: mark.instance.clone(),
            binding: mark.binding,
            layer: mark.layer,
            id: mark.id,
            index: mark.index,
            signature: mark.signature.clone(),
            color: picked_color(doc, mark),
            position: mark.origin,
            scale: mark.scale,
        });
        self.first = mark.id;
        self.last = mark.id;
        self.page = Page::Brush;
    }
    fn pick(&mut self, app: &mut Studio, p: &BrushPoint) {
        let mut sample = p.clone();
        self.selected = None;
        if let Some(mark) = app.effect.vision_frame(app.tick, false).iter().find(|m| {
            m.age == 0
                && m.id == p.id
                && m.emitter == p.emitter
                && m.instance == p.instance
                && m.binding == p.binding
                && m.layer == p.layer
                && m.signature == p.signature
        }) {
            sample.color = picked_color(&app.doc, mark);
            sample.scale = mark.scale;
            self.selected = mark.brushes.last().copied();
        }
        if self.selected.is_none() {
            self.selected = program(app)
                .brushes
                .iter()
                .rposition(|b| b.matches(p) && b.weight(p.id) > 0.);
        }
        self.first = sample.id;
        self.last = sample.id;
        self.sample = Some(sample);
        app.message = format!(
            "已拾取 {} · 点 {}    可用「取色」或「保护此点」",
            p.emitter, p.id
        );
    }

    pub fn navigation(&self, ui: &mut Ui, app: &mut Studio, duration: u32, p: &Program) {
        ui.horizontal_wrapped(|ui| {
            let mut direction = None;
            for (forward, name) in [(false, "上次发射"), (true, "下次发射")] {
                if hit(ui.small_button(name), name) {
                    direction = Some(forward);
                }
            }
            if let Some(forward) = direction {
                // Search only on demand. Use the ungraded plan to keep even
                // points suppressed by a density brush within reach.
                let layer = self
                    .selected
                    .and_then(|i| p.brushes.get(i))
                    .filter(|b| !b.emitter.is_empty() && self.pen.tool != Tool::Sample);
                let report = app.effect.vision_report();
                let target = (1..=duration)
                    .map(|d| {
                        if forward {
                            (app.tick + d) % duration
                        } else {
                            (duration + app.tick - d) % duration
                        }
                    })
                    .find(|&t| {
                        if report.is_some_and(|r| r.frames[t as usize].before.commands == 0) {
                            return false;
                        }
                        if report.is_none()
                            && app
                                .effect
                                .source_profile()
                                .is_some_and(|s| s[t as usize].requested == 0)
                        {
                            return false;
                        }
                        app.effect.brush_points(t).is_ok_and(|points| {
                            points.iter().any(|q| layer.is_none_or(|b| b.matches(q)))
                        })
                    });
                if let Some(t) = target {
                    app.jump(t);
                } else {
                    app.message = "此来源没有可绘制的发射点，可改用拾取选择新来源".into();
                }
            }
            note(ui, format!("当前 {}t", app.tick));
        });
    }
    fn finish(&mut self, app: &mut Studio, stroke: Stroke) {
        let sample = self.pending.take();
        let touched = stroke.touched();
        if touched == 0 {
            return;
        }
        let mut p = program(app);
        let i = self.selected.unwrap_or(p.brushes.len());
        if i == p.brushes.len() {
            if i >= LIMIT {
                app.message = "属性层已达 64 层，请先删除不用的层".into();
                return;
            }
            p.brushes.push(stroke.layer);
        } else {
            p.brushes[i] = stroke.layer;
        }
        app.doc["vision"] = json!(p);
        if let Ok(Some(before)) = app.validate_edit() {
            app.remember(before);
            if let Some(point) = sample {
                self.first = point.id;
                self.last = point.id;
                self.sample = Some(point);
            }
            self.selected = Some(i);
            app.running = false;
            app.message = format!(
                "{} · 已修改 {} 点  ·  Ctrl+Z 撤销整笔",
                stroke.pen.tool.name(),
                touched
            );
        }
    }

    fn overlay(&mut self, app: &mut Studio, ui: &Ui, r: &egui::Response) -> anyhow::Result<()> {
        let rect = r.rect;
        let duration = app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let (down, release, cancel, mods, pointer) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.modifiers,
                i.pointer.interact_pos(),
            )
        });
        if cancel
            || self
                .stroke
                .as_ref()
                .is_some_and(|s| s.tick != app.tick || s.rect != rect)
            || (!down && !release && self.pressed)
        {
            if self.pressed {
                app.message = "已取消本笔".into();
            }
            self.reset_drag();
            return Ok(());
        }
        let pointer = if self.pressed {
            pointer.filter(|p| rect.contains(*p))
        } else {
            r.hover_pos()
        };
        let mut pen = self.pen;
        if mods.shift {
            pen.tool = Tool::Smooth;
        }
        if mods.command {
            pen.tool = Tool::Erase;
        }
        if let Some(s) = &self.stroke {
            pen = s.pen;
        }
        let paint = ui.painter_at(rect);
        let mut tip = None;
        if self.stroke.is_none() {
            if pointer.is_none()
                && (!self.mask || (self.selected.is_none() && self.sample.is_none()))
                && !self.pressed
            {
                return Ok(());
            }
            let points = app.effect.brush_points(app.tick)?;
            if self.mask
                && let Some(anchor) = self.sample.as_ref()
                && let Some(p) = points.iter().find(|p| {
                    p.id == anchor.id
                        && p.emitter == anchor.emitter
                        && p.signature == anchor.signature
                        && p.instance == anchor.instance
                        && p.binding == anchor.binding
                        && p.layer == anchor.layer
                })
            {
                let q = app.camera.project(rect, p.position.map(|v| v as f32)).0;
                if rect.contains(q) {
                    paint.circle_stroke(q, 8., (1.4, Color32::GOLD));
                    paint.text(
                        q + egui::vec2(11., -6.),
                        egui::Align2::LEFT_BOTTOM,
                        format!("点 {}", p.id),
                        egui::FontId::proportional(12.),
                        Color32::GOLD,
                    );
                }
            }
            let layer = self
                .selected
                .and_then(|i| app.doc.get("vision")?.get("brushes")?.get(i))
                .and_then(|v| serde_json::from_value::<Brush>(v.clone()).ok());
            let active = layer.as_ref().filter(|b| !b.emitter.is_empty());
            if self.mask
                && let Some(layer) = active
            {
                for p in points.iter().filter(|p| layer.matches(p)) {
                    let q = app.camera.project(rect, p.position.map(|v| v as f32)).0;
                    dot(
                        &paint,
                        q,
                        layer.weight(p.id) * layer.opacity_at(app.tick, duration),
                        MINT,
                    );
                }
            }
            if let Some(pos) = pointer {
                let picking = pen.tool == Tool::Sample;
                let target = stroke::nearest(
                    app.camera,
                    rect,
                    &points,
                    if picking { None } else { active },
                    pos,
                    if picking { 15. } else { pen.radius },
                );
                if let Some(p) = target {
                    let q = app.camera.project(rect, p.position.map(|v| v as f32)).0;
                    paint.circle_stroke(q, 6., (1., Color32::WHITE));
                    tip = Some(format!(
                        "{}  ·  点 {}  ·  {:.0}%",
                        p.emitter,
                        p.id,
                        active.filter(|b| b.matches(p)).map_or(0., |b| 100.
                            * b.weight(p.id)
                            * b.opacity_at(app.tick, duration))
                    ));
                    if self.pressed {
                        if picking {
                            self.pick(app, p);
                            self.pressed = false;
                        } else if pen.tool != Tool::Paint && active.is_none() {
                            app.message = "先选中要修改的属性层".into();
                            self.pressed = false;
                        } else {
                            let mut next = layer.clone().unwrap_or_else(|| self.template.clone());
                            if !next.enabled
                                || app.tick < next.start
                                || (next.end != 0 && app.tick >= next.end)
                            {
                                app.message = "当前层已停用或不在作用时段，请先打开属性检查".into();
                                self.pressed = false;
                            } else {
                                if next.emitter.is_empty() {
                                    bind(&mut next, p);
                                } else if next.signature.is_empty() {
                                    next.signature.clone_from(&p.signature);
                                }
                                self.pending = Some(p.clone());
                                self.stroke = Some(Stroke::new(
                                    next, &points, app.camera, rect, app.tick, pen,
                                ));
                            }
                        }
                    }
                } else if points.is_empty() {
                    tip = Some("当前刻没有发射点，移动时间轴再试".into());
                } else if active.is_some() && !picking {
                    tip = Some("仅绘制当前来源 · 另选来源请点新建或拾取".into());
                }
            }
        }
        if let Some(mut stroke) = self.stroke.take() {
            stroke.apply(pointer);
            let color = stroke.layer.color.map_or(MINT, tint);
            for s in &stroke.sites {
                let w = stroke.layer.weight(s.id);
                if w != s.old {
                    paint.circle_filled(
                        s.pos,
                        2. + 2. * w as f32,
                        color.gamma_multiply((0.2 + 0.8 * w) as f32),
                    );
                }
                if self.mask {
                    dot(
                        &paint,
                        s.pos,
                        w * stroke.layer.opacity_at(app.tick, duration),
                        MINT,
                    );
                }
            }
            tip = Some(format!(
                "{} · {} 点   松开更新 · Esc 取消",
                pen.tool.name(),
                stroke.touched()
            ));
            if release {
                self.finish(app, stroke);
                ui.ctx().request_repaint();
            } else {
                self.stroke = Some(stroke);
            }
        }
        if !down {
            self.pressed = false;
        }
        if let Some(p) = pointer
            && !mods.alt
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            let color = match pen.tool {
                Tool::Paint => MINT,
                Tool::Smooth => Color32::LIGHT_BLUE,
                Tool::Erase => Color32::LIGHT_RED,
                Tool::Sample => Color32::GOLD,
            };
            if pen.tool != Tool::Sample {
                paint.circle_stroke(p, pen.radius, (1.5, color));
                if pen.hardness > 0. && pen.hardness < 1. {
                    paint.circle_stroke(
                        p,
                        pen.radius * pen.hardness,
                        (1., color.gamma_multiply(0.6)),
                    );
                }
            }
        }
        if let Some(text) = tip {
            paint.text(
                rect.left_bottom() + egui::vec2(14., -12.),
                egui::Align2::LEFT_BOTTOM,
                text,
                egui::FontId::proportional(14.),
                MINT,
            );
        }
        Ok(())
    }
}

impl Studio {
    pub(in crate::studio) fn brush_open(&self) -> bool {
        self.vision_open() && self.focus.vision.brush.open
    }
    pub(in crate::studio) fn brush_dragging(&self) -> bool {
        self.brush_open() && (self.focus.vision.brush.pressed || self.focus.vision.draft.is_some())
    }
    pub(in crate::studio) fn open_brush(&mut self) {
        self.open_vision();
        self.focus.vision.brush.open = true;
        self.message = "左键绘制 · Alt 拖动旋转 · Shift 平滑 · Ctrl 擦除 · F6 检查".into();
    }
    pub(in crate::studio) fn vision_navigate(&mut self, response: &egui::Response) {
        if self.brush_open() {
            let p = &mut self.focus.vision.brush;
            let (press, down, alt) = response.ctx.input(|i| {
                (
                    i.pointer.primary_pressed(),
                    i.pointer.primary_down(),
                    i.modifiers.alt,
                )
            });
            if press && response.contains_pointer() && !alt {
                self.running = false;
                p.pressed = true;
            }
            if p.pressed || (down && !alt) {
                return;
            }
        }
        self.camera.navigate(response, self.invert_x);
    }

    pub(super) fn local_brush_overlay(&mut self, ui: &Ui, response: &egui::Response) {
        let mut panel = std::mem::take(&mut self.focus.vision.brush);
        if let Err(e) = panel.overlay(self, ui, response) {
            panel.reset_drag();
            self.message = format!("无法读取发射点  {e:#}");
        }
        self.focus.vision.brush = panel;
    }
}
