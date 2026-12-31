//! One colour workspace for a selection, its shared definition and the master.
//! Working state is kept out of the source until the user actually edits it.
use super::*;
use anyhow::{Context, Result, ensure};
use egui::{Align2, FontId, Sense, StrokeKind, pos2, vec2};
use mcfx::effect::stroke::palette::{
    self, Asset, Flow, Grade, Mode, Pigment, Scheme, Score, Space, Stop, Swatch, Tone, ToneKey,
    Track,
};
use std::collections::BTreeSet;

mod curve;
mod library;
mod lighting;
mod links;
mod timing;
mod viewport;

#[derive(Default, PartialEq, Clone, Copy)]
enum Tool {
    #[default]
    Grade,
    Link,
    Flow,
    Swatches,
    Library,
    Light,
}
#[derive(Default, PartialEq, Clone, Copy)]
enum Scope {
    Local,
    #[default]
    Shared,
    Master,
}
impl Scope {
    fn label(self) -> &'static str {
        match self {
            Self::Local => "本笔",
            Self::Shared => "共享",
            Self::Master => "全作",
        }
    }
}
#[derive(Default)]
pub(super) struct Editor {
    tool: Tool,
    scope: Scope,
    selection: BTreeSet<String>,
    doc_key: String,
    target: String,
    label: String,
    swatch: String,
    stop: usize,
    mark: usize,
    shelf: library::Shelf,
    drag: Option<timing::Drag>,
    pointer: Option<viewport::Move>,
    slider: Option<curve::Slide>,
    probe: f64,
    lighting: Box<lighting::Board>,
}

struct Model {
    score: Score,
    track: Track,
    id: String,
    row: usize,
}
impl Model {
    fn load(app: &Studio) -> Result<Self> {
        let layer = &app.doc["emitters"][app.selected];
        let track = if layer["source"]["kind"] == KIND {
            Refine::read(layer)?.color.map(|b| *b).unwrap_or_default()
        } else {
            Track::default()
        };
        Ok(Self {
            score: Score::read(&app.doc)?,
            track,
            id: layer["id"].as_str().context("请选择图层")?.into(),
            row: app.selected,
        })
    }
    fn index(&self) -> Option<usize> {
        self.score
            .assets
            .iter()
            .position(|a| a.id == self.track.style)
    }
    fn scope(&self, scope: Scope) -> Scope {
        if scope == Scope::Shared && self.index().is_none() {
            Scope::Local
        } else {
            scope
        }
    }
    fn grade(&self, scope: Scope) -> &Grade {
        match self.scope(scope) {
            Scope::Local => &self.track.grade,
            Scope::Shared => &self.score.assets[self.index().unwrap()].grade,
            Scope::Master => &self.score.master,
        }
    }
    fn put(&mut self, scope: Scope, grade: Grade) {
        match self.scope(scope) {
            Scope::Local => self.track.grade = grade,
            Scope::Shared => {
                let i = self.index().unwrap();
                self.score.assets[i].grade = grade;
            }
            Scope::Master => self.score.master = grade,
        }
    }
    fn draft(&self, doc: &Value) -> Result<Value> {
        let mut next = doc.clone();
        let l = &mut next["emitters"][self.row];
        ensure!(l["id"] == self.id, "选中的图层已变更");
        if l["source"]["kind"] == KIND {
            let mut r = Refine::read(l)?;
            if r.color.as_deref().unwrap_or(&Track::default()) != &self.track {
                r.color = Some(Box::new(self.track.clone()));
                l["refine"] = json!(r);
            }
        } else {
            ensure!(self.track == Track::default(), "此图层仅支持统一光色");
        }
        if self.score != Score::read(doc)? {
            self.score.write(&mut next)?;
        }
        Ok(next)
    }
    fn commit(&self, app: &mut Studio) {
        match self.draft(&app.doc) {
            Ok(d) => {
                app.running = false;
                app.doc = d;
                if let Ok(Some(before)) = app.validate_edit() {
                    app.remember(before);
                    app.message = "已更新调色 · Ctrl+Z 可撤销".into();
                }
            }
            Err(e) => app.message = format!("色彩 · {e:#}"),
        }
    }
    fn material(&self, scope: Scope, s: f64) -> f64 {
        if self.scope(scope) == Scope::Shared && self.track.reverse {
            1. - s
        } else {
            s
        }
    }
}
fn new_id(prefix: &str, mut used: impl FnMut(&str) -> bool) -> String {
    (1..)
        .map(|i| format!("{prefix}_{i}"))
        .find(|key| !used(key))
        .unwrap()
}
fn bytes(c: Point) -> [u8; 3] {
    c.map(|x| (x.clamp(0., 1.) * 255.).round() as u8)
}
fn color(c: Point) -> Color32 {
    let [r, g, b] = bytes(c);
    Color32::from_rgb(r, g, b)
}
fn edit_rgb(ui: &mut Ui, rgb: &mut Point) {
    let mut b = bytes(*rgb);
    if ui.color_edit_button_srgb(&mut b).changed() {
        *rgb = b.map(|v| f64::from(v) / 255.);
    }
}
fn chip(ui: &mut Ui, c: Point, text: &str, active: bool) -> bool {
    let label = RichText::new(text)
        .size(12.)
        .color(if mcfx::color::oklab(c)[0] > 0.7 {
            Color32::BLACK
        } else {
            Color32::WHITE
        });
    let b = egui::Button::new(label).fill(color(c)).stroke((
        if active { 2. } else { 1. },
        if active { MINT } else { DIM },
    ));
    ui.add(b).clicked()
}
impl Desk {
    pub(in crate::studio::pen) fn open_lights(&mut self, doc: &Value) {
        self.tab = Tab::Colors;
        let mut colors = Editor {
            doc_key: doc["id"].as_str().unwrap_or_default().to_owned(),
            tool: Tool::Light,
            ..Default::default()
        };
        let lights = &doc["color_score"]["lighting"];
        if let Some(rows) = lights["layers"].as_array().filter(|v| !v.is_empty()) {
            // Prefer a visible handle over a full-work grade. Also works
            // for imported projects whose light IDs are arbitrary.
            let solo = rows
                .iter()
                .any(|l| l["enabled"] != false && l["solo"] == true);
            colors.lighting.index = rows
                .iter()
                .position(|l| {
                    l["shape"] != "all" && l["enabled"] != false && (!solo || l["solo"] == true)
                })
                .unwrap_or(0);
        } else if lights["attention"]["enabled"] == true {
            colors.lighting.page = lighting::Page::Focus;
        }
        if lights["unified"] == true && colors.lighting.page == lighting::Page::Space {
            colors.lighting.page = lighting::Page::Bridge;
        }
        self.colors = colors;
    }
    pub(in crate::studio::pen) fn open_bridge(&mut self) {
        self.colors.lighting.page = lighting::Page::Bridge;
    }
    pub(in crate::studio::pen) fn editing_lights(&self) -> bool {
        self.tab == Tab::Colors && self.colors.tool == Tool::Light
    }
    pub(in crate::studio::pen) fn inspect_lights(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        duration: u32,
    ) {
        ui.spacing_mut().item_spacing.y = 5.;
        ui.spacing_mut().slider_width = (ui.available_width() - 124.).clamp(75., 146.);
        self.preview_controls(app, ui);
        self.colors.show(app, ui, duration);
    }
    pub(in crate::studio::pen) fn open_colors(&mut self) {
        self.tab = Tab::Colors;
        self.colors.tool = Tool::Grade;
        self.colors.scope = Scope::Shared;
        self.colors.stop = 0;
    }
}
impl Editor {
    pub(super) fn dragging(&self) -> bool {
        self.drag.is_some()
            || self.pointer.is_some()
            || self.slider.is_some()
            || self.lighting.moving.is_some()
            || self.lighting.timing.is_some()
    }
    pub(super) fn cancel(&mut self) {
        self.drag = None;
        self.pointer = None;
        self.slider = None;
        self.lighting.moving = None;
        self.lighting.timing = None;
        self.lighting.picking = false;
    }
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui, duration: u32) {
        if let Err(e) = self.inspect(app, ui, duration) {
            app.message = format!("无法调色 · {e:#}");
            ui.colored_label(GOLD, e.to_string());
        }
    }
    fn inspect(&mut self, app: &mut Studio, ui: &mut Ui, duration: u32) -> Result<()> {
        let mut m = Model::load(app)?;
        let id = app.doc["id"].as_str().unwrap_or_default();
        if id != self.doc_key {
            self.selection.clear();
            self.doc_key = id.into();
            self.target.clear();
            *self.lighting = Default::default();
            self.cancel();
        }
        let initial = (m.score.clone(), m.track.clone());
        let prev = self.tool;
        let stroke = app.doc["emitters"][app.selected]["source"]["kind"] == KIND;
        if !stroke {
            self.tool = Tool::Light;
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for (t, n) in [
                    (Tool::Grade, "调色"),
                    (Tool::Light, "光色"),
                    (Tool::Link, "关联"),
                    (Tool::Flow, "流动"),
                    (Tool::Swatches, "色板"),
                    (Tool::Library, "工程库"),
                ] {
                    hit(
                        ui.selectable_value(&mut self.tool, t, n),
                        &format!("色彩{n}"),
                    );
                }
            });
        }
        if prev != self.tool {
            self.cancel();
        }
        let uses = m.score.users(&app.doc, &m.track.style).len();
        if self.tool == Tool::Light {
            ui.small(
                if !stroke || m.score.lighting.as_ref().is_some_and(|s| s.unified) {
                    "统一光色 · 仅改变新发射的可调色粒子"
                } else {
                    "笔触光色 · 到「联动」照亮其他类型的图层"
                },
            )
            .on_hover_text("先计算本层外观，按顺序应用光区，最后调整焦点。");
        } else if let Some(a) = m.score.asset(&m.track.style) {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(MINT, format!("{} · 共 {uses} 笔", a.label))
                    .on_hover_text(&a.id);
                if let Some(f) = a.flow {
                    ui.small(f.mode.label());
                }
            });
        } else if self.tool != Tool::Link && self.tool != Tool::Library {
            ui.small("本笔尚未关联。可直接调色或到「关联」提取共享外观。");
        }
        let next = match self.tool {
            Tool::Grade => {
                self.grade_panel(app, ui, &mut m, duration);
                None
            }
            Tool::Light => {
                self.light_panel(app, ui, &mut m, duration)?;
                None
            }
            Tool::Link => self.links(app, ui, &mut m, duration)?,
            Tool::Flow => {
                self.flow(app, ui, &mut m, duration);
                None
            }
            Tool::Swatches => {
                self.swatches(ui, &mut m.score);
                None
            }
            Tool::Library => self.shelf.show(app, ui, &m)?,
        };
        if let Some(d) = next {
            app.doc = d;
            app.running = false;
            self.cancel();
        } else if initial.0 != m.score || initial.1 != m.track {
            app.doc = m.draft(&app.doc)?;
            app.running = false;
        }
        Ok(())
    }
    fn swatches(&mut self, ui: &mut Ui, score: &mut Score) {
        ui.small("色标引用同一个颜色 ID 时，改动会同步到所有笔触。");
        let mut scheme = score.active.clone();
        ui.horizontal_wrapped(|ui| {
            hit(
                ui.selectable_value(&mut scheme, String::new(), "原色板"),
                "原色板",
            );
            for s in &score.schemes {
                hit(
                    ui.selectable_value(&mut scheme, s.id.clone(), &s.label),
                    &format!("配色{}", s.label),
                );
            }
        });
        score.active = scheme;
        if score.schemes.len() < 16 && button(ui, "复制为新配色") {
            let id = new_id("scheme", |s| score.schemes.iter().any(|a| a.id == s));
            let swatches = score
                .swatches
                .iter()
                .map(|s| Swatch {
                    id: s.id.clone(),
                    rgb: score.color(&s.id).unwrap(),
                })
                .collect();
            score.schemes.push(Scheme {
                id: id.clone(),
                label: format!("配色 {}", score.schemes.len() + 1),
                swatches,
            });
            score.active = id;
        }
        let active = score.schemes.iter().position(|s| s.id == score.active);
        if let Some(i) = active {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut score.schemes[i].label)
                        .desired_width(104.)
                        .char_limit(64),
                );
                if button(ui, "删除配色") {
                    score.schemes.remove(i);
                    score.active.clear();
                }
            });
        }
        let mut remove = None;
        let mut change = None;
        for c in &score.swatches {
            let mut rgb = score.color(&c.id).unwrap();
            ui.push_id(&c.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let old = rgb;
                    edit_rgb(ui, &mut rgb);
                    if rgb != old {
                        change = Some((c.id.clone(), rgb));
                    }
                    let [r, g, b] = bytes(rgb);
                    ui.label(&c.id)
                        .on_hover_text(format!("#{r:02X}{g:02X}{b:02X}"));
                    if score.active.is_empty() {
                        if ui
                            .small_button("移除")
                            .on_hover_text("使用中的颜色会保留，请先替换所有引用")
                            .clicked()
                        {
                            remove = Some(c.id.clone());
                        }
                    } else if ui.small_button("跟随原色").clicked() {
                        score
                            .schemes
                            .iter_mut()
                            .find(|s| s.id == score.active)
                            .unwrap()
                            .swatches
                            .retain(|v| v.id != c.id);
                    }
                })
            });
        }
        if let Some((id, rgb)) = change {
            let list = if let Some(s) = score.schemes.iter_mut().find(|s| s.id == score.active) {
                &mut s.swatches
            } else {
                &mut score.swatches
            };
            if let Some(s) = list.iter_mut().find(|s| s.id == id) {
                s.rgb = rgb;
            } else {
                list.push(Swatch { id, rgb });
            }
        }
        if let Some(id) = remove {
            for p in &mut score.schemes {
                p.swatches.retain(|s| s.id != id);
            }
            score.swatches.retain(|s| s.id != id);
        }
        if score.swatches.len() < 128 {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.swatch)
                        .desired_width(105.)
                        .hint_text("英文颜色 ID")
                        .char_limit(48),
                );
                if button(ui, "新增颜色") {
                    let id = if self.swatch.is_empty() {
                        new_id("ink", |v| score.swatches.iter().any(|s| s.id == v))
                    } else {
                        std::mem::take(&mut self.swatch)
                    };
                    score.swatches.push(Swatch {
                        id,
                        rgb: [1., 0.65, 0.19],
                    });
                }
            });
        }
    }
}
