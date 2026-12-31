//! One freehand gesture creates editable geometry. Camera navigation, the
//! not-yet-committed path and the next pen preset never dirty a document.
use super::{
    DIM, INK, MINT, Node, Studio, Tab,
    assembly::{button, hit},
    ink_ui::projection,
    layers, pen_assets,
    ribbon::group,
};
use crate::view::{Camera, V, add, scale};
use eframe::egui::{self, Color32, Pos2, Rect, Response, Ui};
use mcfx::effect::{
    LayerMap,
    stroke::{Direction, Stroke, Style},
};
use serde_json::{Value, json};

mod agent;
mod appearance;
pub(super) mod cadence;
mod inspector;
mod lane;
mod links;
mod motion;
mod pointer;
mod screen;
mod temporal;

const GOLD: Color32 = Color32::from_rgb(252, 199, 108);
const KIND: &str = "ink_stroke";
type Point = [f64; 3];

#[derive(PartialEq, Clone, Copy, Default)]
enum Plane {
    #[default]
    View,
    Local(usize),
    Surface,
}

#[derive(PartialEq, Clone, Copy, Default)]
enum Mode {
    #[default]
    Draw,
    Edit,
}

#[derive(PartialEq, Clone, Copy, Default)]
enum Page {
    #[default]
    Shape,
    Style,
    Appearance,
    Write,
    Temporal,
    Cadence,
    Screen,
    Asset,
    Link,
    Motion,
}

const PAGES: [(Page, &str); 10] = [
    (Page::Shape, "造型"),
    (Page::Style, "笔形"),
    (Page::Appearance, "外观"),
    (Page::Write, "书写"),
    (Page::Temporal, "采样"),
    (Page::Cadence, "节奏"),
    (Page::Screen, "补笔"),
    (Page::Link, "关联"),
    (Page::Motion, "动作"),
    (Page::Asset, "画笔库"),
];

#[derive(Default)]
pub(super) struct Panel {
    agent: agent::Exchange,
    appearance: appearance::Desk,
    screen: screen::Desk,
    motion: motion::Desk,
    pub open: bool,
    mode: Mode,
    page: Page,
    plane: Plane,
    space_tap: bool,
    elevation: f32,
    mirror: Option<usize>,
    simplify: f32,
    draft: Stroke,
    point: usize,
    curve: usize,
    key: usize,
    protect: f64,
    mark: temporal::Tool,
    erase_rhythm: bool,
    stagger: u32,
    copies: usize,
    gesture: Option<pointer::Gesture>,
    timing: Option<lane::Drag>,
    scroll: lane::Scroll,
    shelf: pen_assets::Shelf,
}

impl Panel {
    pub(super) fn new() -> Self {
        let mut draft = Stroke::default();
        if let Some((_, style)) = mcfx::effect::stroke::presets().into_iter().next() {
            draft.style = style;
        }
        draft.write.duration = 32;
        Self {
            simplify: 2.5,
            draft,
            protect: 0.5,
            stagger: 8,
            ..Self::default()
        }
    }
}

fn layer_name(item: &Value) -> &str {
    item["label"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| item["id"].as_str())
        .unwrap_or("笔触")
}

fn stroke(layer: &Value) -> Option<Stroke> {
    let source = &layer["source"];
    if source["kind"] != KIND {
        return None;
    }
    serde_json::from_value(source["settings"].clone()).ok()
}

fn minimum(s: &Stroke) -> usize {
    if s.closed { 3 } else { 2 }
}
// Pins reserve slots even when masked by a gap. The closed seam consumes
// just one slot and a zero-duration stroke has no active nib.
fn reserved(s: &Stroke) -> usize {
    let mut pins = s.protect.clone();
    pins.extend([0., 1.]);
    pins.sort_by(f64::total_cmp);
    pins.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let active_tip = if s.write.duration > 0 { s.write.tip } else { 0 };
    (minimum(s) + s.write.tip).max(pins.len() - usize::from(s.closed) + active_tip)
}
fn limit(s: &Stroke) -> usize {
    if s.rig.is_some() { 256 } else { 2048 }
}
fn clamp_count(s: &mut Stroke) {
    s.count = s.count.clamp(minimum(s), limit(s));
    s.write.tip = s.write.tip.min(s.count - minimum(s));
}

pub(super) fn density(layer: &mut Value, finer: bool) {
    if let Some(mut s) = stroke(layer) {
        let minimum = reserved(&s);
        let cap = limit(&s);
        s.count = if finer {
            (2 * s.count).min(cap)
        } else {
            s.count.div_ceil(2).max(minimum)
        };
        layer["source"]["settings"]["count"] = json!(s.count);
    }
}

fn flip(s: &mut Stroke, axis: usize) {
    for p in &mut s.points {
        p[axis] = -p[axis];
    }
    s.normal[axis] = -s.normal[axis];
    s.wind.vector[axis] = -s.wind.vector[axis];
    s.style.twist = -s.style.twist;
}

fn add_new(app: &mut Studio, s: &Stroke, mirror: Option<usize>) {
    let duration = app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
    let layers = app.doc["emitters"].as_array_mut().unwrap();
    if layers.len() == 1 && layers[0]["id"] == "empty_canvas" && layers[0]["density"]["const"] == 0.
    {
        layers.clear();
    }
    if layers.len() + 1 + usize::from(mirror.is_some()) > 128 {
        app.message = "图层已经用满，请先合并或删除图层".into();
        return;
    }
    let create = |s: &Stroke, name: &str| {
        json!({"id":KIND,"label":name,"source":{"type":"generator","kind":KIND,"settings":s},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":duration,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"scale":{"const":0.72},"color":{"const":[0.8,0.98,1.]}}}})
    };
    let index = layers::append(layers, create(s, "笔触"));
    if let Some(axis) = mirror {
        let mut reflected = s.clone();
        flip(&mut reflected, axis);
        layers::append(layers, create(&reflected, "镜像"));
    }
    if let Ok(Some(prev)) = app.validate_edit() {
        app.remember(prev);
        app.focus_node(Node::Layer(index));
        app.jump((s.write.start + s.write.duration).min(duration - 1));
        app.message = "已落笔 · 继续拖动可新绘一层，双击笔迹进入修线".into();
    }
}

impl Panel {
    fn select(&mut self, app: &mut Studio, index: usize) {
        app.focus_node(Node::Layer(index));
        self.mode = Mode::Edit;
        self.point = 0;
        self.key = 0;
        self.gesture = None;
        self.timing = None;
        app.running = false;
    }
    fn start_draw(&mut self) {
        self.mode = Mode::Draw;
        self.page = Page::Shape;
        self.point = 0;
        self.key = 0;
    }
    pub(super) fn motions(&mut self) {
        self.reset_drag();
        self.mode = Mode::Edit;
        self.page = Page::Motion;
    }
    pub(super) fn looks(&mut self) {
        self.reset_drag();
        self.mode = Mode::Edit;
        self.page = Page::Appearance;
    }
    pub(super) fn lights(&mut self, doc: &Value) {
        self.looks();
        self.appearance.open_lights(doc);
    }
    pub(super) fn colors(&mut self) {
        self.looks();
        self.appearance.open_colors();
    }
    pub(super) fn appearance_tracks(&self) -> bool {
        self.mode == Mode::Edit && self.page == Page::Appearance
    }
    pub(super) fn links(&mut self) {
        self.mode = Mode::Edit;
        self.page = Page::Link;
    }
    pub(super) fn sampling(&mut self) {
        self.page = Page::Temporal;
    }
    pub(super) fn rhythm(&mut self) {
        self.page = Page::Cadence;
    }
    pub(super) fn screen(&mut self) {
        self.mode = Mode::Edit;
        self.page = Page::Screen;
        self.reset_drag();
    }
    pub(super) fn segments(&mut self) {
        self.screen();
        self.screen.segments();
    }
    pub(super) fn continuity(&mut self) {
        self.screen();
        self.screen.guard();
    }
    pub(super) fn motion_tracks(&self) -> bool {
        self.mode == Mode::Edit && self.page == Page::Motion
    }
    pub(super) fn risk_tracks(&self) -> bool {
        self.mode == Mode::Edit && self.page == Page::Screen && self.screen.in_guard()
    }
    pub(super) fn risk_legend(&self, ui: &mut Ui) {
        screen::legend(ui);
    }
    fn marking(&self) -> bool {
        self.mode == Mode::Edit && matches!(self.page, Page::Temporal | Page::Cadence)
    }
    #[cfg(test)]
    pub(super) fn preview(&mut self, page: &str) {
        self.page = match page {
            "style" => Page::Style,
            "appearance" => Page::Appearance,
            "appearance-colors" => {
                self.colors();
                Page::Appearance
            }
            "appearance-brush" => {
                self.appearance.tab = appearance::Tab::Brush;
                Page::Appearance
            }
            "appearance-keys" => {
                self.appearance.tab = appearance::Tab::Keys;
                Page::Appearance
            }
            "write" => Page::Write,
            "temporal" => Page::Temporal,
            "cadence" => Page::Cadence,
            "screen" => Page::Screen,
            "screen-segment" => {
                self.screen.segments();
                Page::Screen
            }
            "screen-continuity" => {
                self.screen.guard();
                Page::Screen
            }
            "screen-report" => {
                self.screen.inspect_report();
                Page::Screen
            }
            "link" => Page::Link,
            "motion" => Page::Motion,
            "motion-wind" => {
                self.motion.tool = motion::Tool::Field;
                Page::Motion
            }
            "asset" => Page::Asset,
            _ => Page::Shape,
        };
    }
    pub(super) fn reset_drag(&mut self) {
        self.screen.cancel_drag();
        self.motion.reset_drag();
        self.appearance.reset_drag();
        self.gesture = None;
        self.timing = None;
        self.space_tap = false;
    }
}

impl Studio {
    pub(super) fn pen_space(&mut self, ctx: &egui::Context, duration: u32, looping: bool) {
        let key = egui::Key::Space;
        if ctx.input(|i| i.key_pressed(key) && !i.pointer.any_down()) {
            self.pen.space_tap = true;
        }
        if ctx.input(|i| i.pointer.any_down() || !i.focused) {
            self.pen.space_tap = false;
        }
        if ctx.input(|i| i.key_released(key)) && std::mem::take(&mut self.pen.space_tap) {
            self.toggle(duration, looping);
        }
    }
    pub(super) fn pen_open(&self) -> bool {
        self.pen.open
            && self.tab == Tab::Draw
            && !self.assembly.open
            && self.sketch.is_none()
            && !self.contact_open()
            && !self.focus_open()
    }
    pub(super) fn pen_dragging(&self) -> bool {
        self.pen_open()
            && (self.pen.gesture.is_some()
                || self.pen.timing.is_some()
                || self.pen.motion.dragging()
                || self.pen.appearance.dragging()
                || (self.pen.page == Page::Screen && self.pen.screen.dragging()))
    }
    pub(super) fn finishing_window(&self) -> Option<u32> {
        (self.pen_open() && self.pen.appearance_tracks()).then_some(self.pen.appearance.window)
    }
    // Pick a stroke that actually emits at this tick. Adjacent strokes can
    // use different cadences, or already have faded by the opening frame.
    pub(super) fn preview_pen(&mut self, authored: Option<u32>) -> bool {
        let rows = self.doc["emitters"].as_array().unwrap();
        let first = rows.iter().position(|l| l["source"]["kind"] == KIND);
        let unified = self.doc["color_score"]["lighting"]["unified"] == true;
        if first.is_none() && authored.is_none() && !unified {
            return false;
        }
        let write = lane::read(&rows[first.unwrap_or(0)]);
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let preview = if first.is_none() && unified {
            self.effect
                .load_profile()
                .and_then(|a| {
                    a.iter()
                        .enumerate()
                        .max_by_key(|(i, k)| (k.commands, std::cmp::Reverse(*i)))
                        .map(|(i, _)| i as u32)
                })
                .unwrap_or_default()
        } else {
            write.start + write.duration
        };
        let mut tick = authored.unwrap_or(preview).min(last);
        if let Some(index) = first {
            let frame = self.effect.frame(tick).unwrap_or_default();
            let mut emitted = std::collections::BTreeMap::new();
            for site in &frame {
                *emitted.entry(site.emitter).or_insert(0usize) += 1;
            }
            let active = rows
                .iter()
                .enumerate()
                .filter(|(_, l)| l["source"]["kind"] == KIND)
                .filter_map(|(i, l)| {
                    let count = *emitted.get(l["id"].as_str()?)?;
                    let w = lane::read(l);
                    let writing = tick >= w.start && tick < w.start + w.duration;
                    Some((writing, count, std::cmp::Reverse(i)))
                })
                .max();
            if let Some((_, _, std::cmp::Reverse(i))) = active {
                self.selected = i;
            } else {
                self.selected = index;
                // On a user drawing the last mark may fall between emissions.
                // Never move an explicitly requested screenshot or lesson tick.
                if authored.is_none()
                    && let Some(profile) = self
                        .effect
                        .layer_profile(rows[index]["id"].as_str().unwrap())
                    && let Some((t, _)) = profile
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.commands > 0)
                        .min_by_key(|(t, _)| t.abs_diff(tick as usize))
                {
                    tick = t as u32;
                }
            }
        }
        if let Some(report) = self.effect.cadence_report()
            && let Some((_, i)) = rows
                .iter()
                .enumerate()
                .filter_map(|(i, l)| {
                    if l["source"]["kind"] != KIND {
                        return None;
                    }
                    let k = report.layer(l["id"].as_str()?)?;
                    let row = k.frames.get(tick as usize)?;
                    row.active.then_some((
                        (
                            // Start shared-motion examples on a participating
                            // stem instead of whichever child saved most sites.
                            l["source"]["settings"]["drives"]
                                .as_array()
                                .is_some_and(|d| !d.is_empty())
                                && !l["source"]["settings"]["bind"].is_object(),
                            row.after > 0,
                            k.screen.is_some(),
                            k.empty_before.saturating_sub(k.empty_after),
                            std::cmp::Reverse(i),
                        ),
                        i,
                    ))
                })
                .max()
        {
            self.selected = i;
        }
        self.open_pen();
        let settings = &self.doc["emitters"][self.selected]["cadence"]["screen"];
        // The first study deliberately keeps the 0.74 schedule. Open all
        // three fish on the same inspection page even when the pass is off.
        if self.doc["color_score"]["lighting"].is_object() {
            self.pen.lights(&self.doc);
            self.message =
                "光色 · 在画面拖动光区，双击时间轴添加空间、光调或焦点帧，F6 同帧比较".into();
        } else if self.doc["color_score"].is_object() {
            self.pen.colors();
            self.message = "色彩 · 点选共享外观联动多笔，拖动色标调渐变，双击时间轴加调色帧".into();
        } else if self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["refine"].is_object())
            || self.doc["id"] == "lu79_a"
        {
            self.pen.looks();
            self.message = "外观 · 可锁定落点再改粗细，用局部笔刷勾边，拖菱形调整变色时刻".into();
        } else if self.doc["stroke_motions"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        {
            self.pen.motions();
            self.message = "动作 · 拖梢点调整共享曲线，点时间轴上的笔触行可单独修正".into();
        } else if self.doc["emitters"].as_array().unwrap().iter().any(|l| {
            let s = &l["source"]["settings"];
            l["source"]["kind"] == KIND && (s["flex"].is_object() || s["bind"].is_object())
        }) || self.doc["id"] == "liu77_a"
        {
            self.pen.links();
        } else if settings["balance"].is_string()
            || (self.doc["id"] == "liu_a" && settings.is_object())
        {
            self.pen.segments();
        } else if settings["continuity"].is_string()
            || (self.doc["id"] == "fin_a" && settings.is_object())
        {
            self.pen.continuity();
        } else if settings.is_object() {
            self.pen.screen();
        } else if self.effect.cadence_report().is_some() {
            self.pen.rhythm();
        } else if self.doc["emitters"][self.selected]["source"]["settings"]["temporal"].is_object()
        {
            self.pen.sampling();
        }
        self.jump(tick);
        true
    }
    pub(super) fn open_unified_lights(&mut self) {
        self.open_pen();
        if self.pen_open() {
            self.pen.lights(&self.doc);
            self.pen.appearance.open_bridge();
            self.message =
                "统一光色 · 新建光区，拾取发光图层，再选要照亮的图层。F6 可比较原稿。".into();
        }
    }
    pub(super) fn open_pen(&mut self) {
        if self.sketch.as_ref().is_some_and(|sketch| sketch.active()) {
            self.message = "请先完成或取消手绘折线".into();
            return;
        }
        self.sketch = None;
        self.choose_tab(Tab::Draw);
        self.focus_node(Node::Layer(self.selected));
        self.editor = Default::default();
        self.tools.load = false;
        self.assembly.open = false;
        self.motion_tab = false;
        self.running = false;
        self.pen.open = true;
        self.pen.start_draw();
        if self.doc["emitters"][self.selected]["source"]["kind"] == KIND {
            self.pen.mode = Mode::Edit;
        }
        self.message = "书写笔 · 采样控制落点，节奏分配发射时刻 · 按住空格拖动平移".into();
    }

    pub(super) fn pen_ribbon(&mut self, ui: &mut Ui) {
        group(ui, "工具", |ui| {
            if hit(
                ui.selectable_label(self.pen.mode == Mode::Draw, "画笔"),
                "笔触画笔",
            ) {
                self.pen.start_draw();
            }
            if hit(
                ui.selectable_label(self.pen.mode == Mode::Edit, "修线"),
                "笔触修线",
            ) {
                self.pen.mode = Mode::Edit;
                self.pen.page = Page::Shape;
                self.running = false;
            }
            if button(ui, "统一光色") {
                self.open_unified_lights();
            }
            if button(ui, "收笔") {
                self.pen.open = false;
                self.pen.reset_drag();
            }
        });
        group(ui, "练习和作品", |ui| {
            // The list shrinks to a small hint after the first stroke. Keep
            // the group caption on a single line so the camera never jumps.
            ui.set_min_width(96.);
            self.pen_examples(ui);
        });
        group(ui, "笔触属性", |ui| {
            // Keep the export group reachable alongside the camera controls.
            ui.spacing_mut().item_spacing.x = 3.;
            ui.spacing_mut().button_padding.x = 3.;
            let selected = self.pen.page;
            let narrow = ui.ctx().content_rect().width() < 1110.;
            let mut pages = |ui: &mut Ui| {
                for (page, title) in PAGES {
                    if hit(
                        ui.selectable_value(&mut self.pen.page, page, title),
                        &format!("笔触{title}"),
                    ) {
                        self.pen.reset_drag();
                        if page == Page::Appearance {
                            self.pen.looks()
                        }
                        if page == Page::Motion {
                            self.pen.motions()
                        }
                        if page == Page::Screen {
                            self.pen.screen();
                        }
                        self.running = false;
                        if narrow {
                            ui.close();
                        }
                    }
                }
            };
            if narrow {
                let title = PAGES
                    .iter()
                    .find(|(page, _)| *page == selected)
                    .map_or("属性", |v| v.1);
                ui.menu_button(format!("{title} · 切换"), pages);
            } else {
                pages(ui);
            }
        });
        group(ui, "视口", |ui| {
            if self.pen.page == Page::Screen && self.pen.mode == Mode::Edit {
                let mut desk = std::mem::take(&mut self.pen.screen);
                desk.camera_buttons(self, ui);
                self.pen.screen = desk;
                return;
            }
            if button(ui, "正面") {
                self.camera.pitch = 0.;
                self.camera.yaw = 0.;
            }
            if button(ui, "侧面") {
                self.camera.pitch = 0.;
                self.camera.yaw = std::f32::consts::FRAC_PI_2;
            }
        });
        group(ui, "文件", |ui| self.export_tools(ui));
    }

    pub(super) fn pen_header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.colored_label(MINT, "书写笔");
            let drawing = self.pen.mode == Mode::Draw;
            if hit(ui.selectable_label(drawing, "新笔触"), "新笔触") {
                self.pen.start_draw();
            }
            if hit(ui.selectable_label(!drawing, "编辑已有"), "编辑已有") {
                self.pen.mode = Mode::Edit;
                self.running = false;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.spacing_mut().button_padding.x = 3.;
            for (page, title) in PAGES {
                if hit(
                    ui.selectable_value(&mut self.pen.page, page, title),
                    &format!("书写笔{title}"),
                ) {
                    self.pen.reset_drag();
                    if page == Page::Appearance {
                        self.pen.looks()
                    }
                    if page == Page::Motion {
                        self.pen.motions()
                    }
                    if page == Page::Screen {
                        self.pen.screen();
                    }
                    self.running = false;
                }
            }
        });
    }

    pub(super) fn pen_inspect(&mut self, ui: &mut Ui, duration: u32) {
        let mut pen = std::mem::take(&mut self.pen);
        pen.inspect(self, ui, duration);
        self.pen = pen;
        if matches!(
            self.pen.page,
            Page::Cadence | Page::Screen | Page::Motion | Page::Appearance
        ) && self.pen.mode == Mode::Edit
        {
            self.agent_cadence_panel(ui);
        }
    }
}
