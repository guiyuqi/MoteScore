//! Paint lives in normalized patch coordinates. Only pointer gestures and
//! the current palette are transient. New layers use the document undo stack.
mod checking;
pub(super) mod projection;
mod routes;
use mcfx::effect::{
    ink::Travel,
    weave::{Branch, Link, Route, Section},
};
mod timeline;
use super::{
    DIM, MINT, Node, Studio,
    assembly::{button, hit},
    ribbon::group,
    sculpt,
};
use eframe::egui::{self, Color32, DragValue, Ui};
use mcfx::effect::ink::{Flow, Key, Kind, Layer, Mask, Motion, Uv};
use serde_json::json;
type Rgb = [f64; 3];

#[derive(Clone, Copy, PartialEq)]
enum Pen {
    Brush,
    Gradient,
    Line,
    Adjust,
    Erase,
    Hide,
    Restore,
    Thin,
    Recover,
    Pick,
    Orbit,
}
pub(super) struct Tools {
    pub(super) gesture: Option<routes::Gesture>,
    cross: bool,
    route: usize,
    route_samples: usize,
    checks: Option<checking::Scan>,
    tail: u32,
    contrast: f64,
    pen: Pen,
    slot: usize,
    editor: usize,
    palette: [Rgb; 2],
    radius: f64,
    hardness: f64,
    opacity: f64,
    samples: usize,
    add: bool,
    guides: bool,
    pub(super) stroke: Option<projection::Stroke>,
    pub(super) moving: Option<(usize, Vec<u8>)>,
}
impl Tools {
    pub(super) fn open_routes(&mut self) {
        self.cross = true;
        self.guides = true;
        self.pen = Pen::Line;
        self.editor = 0;
    }
    pub(super) fn show_routes(&mut self) {
        self.cross = true;
        self.pen = Pen::Orbit;
        self.editor = 2;
        self.guides = false;
    }
    pub(super) fn show_ring(&mut self) {
        self.slot = 3;
        self.editor = 2;
        self.pen = Pen::Orbit;
        self.guides = false;
    }
    pub(super) fn show_animation(&mut self) {
        self.editor = 2;
        self.guides = false;
    }
}
const SEA: [Rgb; 2] = [[0.038, 0.017, 0.32], [0.028, 0.92, 0.96]];
const GOLD: [Rgb; 2] = [[1., 0.19, 0.026], [1., 0.88, 0.32]];
const PLUM: [Rgb; 2] = [[0.055, 0.034, 0.46], [0.82, 0.075, 0.97]];
const BLOOM: [Rgb; 2] = [[0.81, 0.045, 0.18], [1., 0.66, 0.43]];
impl Default for Tools {
    fn default() -> Self {
        Self {
            cross: false,
            route: 0,
            gesture: None,
            checks: None,
            tail: 5,
            contrast: 0.015,
            route_samples: 48,
            pen: Pen::Brush,
            slot: 0,
            editor: 0,
            palette: SEA,
            radius: 0.14,
            hardness: 0.52,
            opacity: 1.,
            samples: 17,
            add: false,
            guides: true,
            stroke: None,
            moving: None,
        }
    }
}
fn rgb(ui: &mut Ui, c: &mut Rgb) {
    let mut v = c.map(|x| x as f32);
    if ui.color_edit_button_rgb(&mut v).changed() {
        *c = v.map(f64::from);
    }
}
fn swatch(c: Rgb) -> Color32 {
    let [r, g, b] = c.map(|x| (x.sqrt() * 255.) as u8);
    Color32::from_rgb(r, g, b)
}
const MODES: [(Motion, &str); 9] = [
    (Motion::Sweep, "扫光"),
    (Motion::Along, "沿线"),
    (Motion::Radial, "扩散"),
    (Motion::Across, "横扫"),
    (Motion::Ripple, "波纹"),
    (Motion::Breathe, "呼吸"),
    (Motion::Reveal, "渐显"),
    (Motion::Fade, "淡入"),
    (Motion::Spark, "闪烁"),
];
fn preset(motion: Motion, duration: u32) -> Flow {
    let t = |a: u32| ((duration - 1) * a + 91) / 183;
    let (a, b, n, c, w) = match motion {
        Motion::Along => (58, 146, 4, [1., 1., 0.79], 0.40),
        Motion::Radial => (49, 132, 2, [1., 0.95, 0.32], 0.44),
        Motion::Breathe => (37, 147, 4, [1., 0.97, 0.6], 0.45),
        Motion::Reveal | Motion::Fade => (30, 68, 1, [1.; 3], 0.16),
        Motion::Spark => (45, 153, 6, [1., 0.85, 0.46], 0.17),
        _ => (54, 142, 4, [0.7, 1., 1.], 0.37),
    };
    Flow {
        motion,
        keys: vec![
            Key::at(t(a).min(duration - 2), 0.),
            Key::at(t(b).max(t(a).min(duration - 2) + 1), 1.),
        ],
        color: c,
        width: w,
        cycles: n,
        draw: (motion == Motion::Along && t(31) < t(60)).then_some([t(31), t(60)]),
        ..Default::default()
    }
}
impl Studio {
    pub(super) fn density_brush(&mut self) {
        self.choose_tab(super::Tab::Ink);
        self.ink.cross = false;
        self.ink.pen = Pen::Thin;
        self.ink.editor = 0;
        self.ink.guides = true;
    }
    fn ink_ready(&self) -> bool {
        let e = &self.doc["emitters"][self.selected];
        e["source"]["kind"] == "surface" && e.pointer("/output/config/color").is_some()
    }
    pub(super) fn ink_ribbon(&mut self, ui: &mut Ui) {
        group(ui, "造型", |ui| {
            if hit(ui.selectable_label(self.ink.cross, "跨面"), "跨面") {
                if self.ink.cross {
                    self.ink.cross = false;
                    self.ink.editor = 0;
                } else {
                    if matches!(self.ink.pen, Pen::Thin | Pen::Recover) {
                        self.ink.pen = Pen::Line;
                    }
                    self.ink.open_routes();
                }
            }
            if button(ui, "回到组合") {
                self.assemble();
                self.assembly.page = 0;
            }
        });
        group(ui, "在所选曲面绘制", |ui| {
            for (mode, label) in [
                (Pen::Brush, "画笔"),
                (Pen::Gradient, "渐变"),
                (Pen::Line, "描线"),
                (Pen::Adjust, "修线"),
                (Pen::Erase, "橡皮"),
                (Pen::Pick, "吸管"),
                (Pen::Orbit, "观察"),
            ] {
                if hit(ui.selectable_label(self.ink.pen == mode, label), label) {
                    self.ink.pen = mode;
                    self.ink.editor = 0;
                    self.running = false;
                }
            }
        });
        group(ui, "局部遮罩", |ui| {
            for (mode, label) in [(Pen::Hide, "遮挡"), (Pen::Restore, "恢复")] {
                if hit(ui.selectable_label(self.ink.pen == mode, label), label) {
                    self.ink.pen = mode;
                    self.ink.editor = 0;
                    self.running = false;
                }
            }
        });
        group(ui, "当前曲面", |ui| {
            for (i, text) in ["调色", "色层", "流光", "检查"].into_iter().enumerate() {
                if hit(ui.selectable_label(self.ink.editor == i, text), text) {
                    self.ink.editor = i;
                }
            }
        });
        group(ui, "发射", |ui| {
            if button(ui, "用作发射源") {
                self.bind_surface(
                    self.ink.cross.then_some(self.ink.route),
                    (!self.ink.cross).then_some(self.ink.slot),
                );
            }
        });
        group(ui, "检视", |ui| {
            ui.checkbox(&mut self.ink.guides, "辅助线");
            if button(ui, "从头播放") {
                self.seek(0);
                self.running = true;
            }
        });
    }
    fn ink_store(&mut self, s: &mcfx::effect::morph::Settings) {
        let settings = &mut self.doc["emitters"][self.selected]["source"]["settings"];
        settings["count"] = json!(s.count);
        if s.paint.is_empty() {
            settings.as_object_mut().unwrap().remove("paint");
        } else {
            settings["paint"] = json!(s.paint);
        }
    }
    fn ink_commit(&mut self, kind: Kind, path: Vec<Uv>) {
        if !self.ink_ready() {
            return;
        }
        if matches!(self.ink.pen, Pen::Thin | Pen::Recover) {
            if !self.doc["emitters"][self.selected]["emission"]["surface"].is_object() {
                self.message = "请先选择局部发射源".into();
                return;
            }
            let src = &mut self.doc["emitters"][self.selected]["emission"]["surface"];
            let mask = Mask {
                path,
                radius: self.ink.radius,
                hardness: self.ink.hardness,
                strength: self.ink.opacity,
                restore: self.ink.pen == Pen::Recover,
            };
            if !src["density"].is_array() {
                src["density"] = json!([]);
            }
            src["density"].as_array_mut().unwrap().push(json!(mask));
            self.finish_edit();
            return;
        }
        let mut s = sculpt::settings(&self.doc["emitters"][self.selected]);
        let pen = &mut self.ink;
        if matches!(pen.pen, Pen::Hide | Pen::Restore) && kind != Kind::Fill {
            let Some(l) = s.paint.get_mut(pen.slot) else {
                self.message = "请先选择要遮挡的颜色图层".into();
                return;
            };
            l.masks.push(Mask {
                path: path
                    .into_iter()
                    .map(|q| l.domain.unwrap_or_default().map(q))
                    .collect(),
                radius: pen.radius,
                hardness: pen.hardness,
                strength: pen.opacity,
                restore: pen.pen == Pen::Restore,
            });
        } else {
            let label = match kind {
                Kind::Fill => "填充",
                Kind::Gradient => "渐变",
                Kind::Line => "描线",
                Kind::Brush => "笔触",
                Kind::Erase => "擦除",
            };
            let samples = if kind == Kind::Line { pen.samples } else { 0 };
            if pen.add {
                s.count += samples;
            }
            pen.slot = s.paint.len();
            s.paint.push(Layer {
                name: format!("{label} {}", pen.slot + 1),
                kind,
                color: pen.palette[0],
                end: if kind == Kind::Brush || kind == Kind::Fill {
                    pen.palette[0]
                } else {
                    pen.palette[1]
                },
                radius: pen.radius,
                hardness: pen.hardness,
                opacity: pen.opacity,
                path,
                samples,
                ..Default::default()
            });
        }
        self.ink_store(&s);
        self.finish_edit();
    }
    fn ink_palette(&mut self, ui: &mut Ui, base: usize, copies: usize) {
        if matches!(self.ink.pen, Pen::Thin | Pen::Recover) {
            ui.colored_label(MINT, "发射密度  ·  不改变底色");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.ink.pen, Pen::Thin, "减弱");
                ui.selectable_value(&mut self.ink.pen, Pen::Recover, "恢复密度");
                if button(ui, "清空密度")
                    && self.doc["emitters"][self.selected]["emission"]["surface"].is_object()
                {
                    self.doc["emitters"][self.selected]["emission"]["surface"]["density"] =
                        json!([]);
                }
            });
            ui.add(egui::Slider::new(&mut self.ink.opacity, 0.01..=1.).text("强度"));
            ui.add(egui::Slider::new(&mut self.ink.radius, 0.01..=0.75).text("半径 UV"));
            ui.add(egui::Slider::new(&mut self.ink.hardness, 0.0..=1.).text("硬度"));
            ui.label("红圈代表密度较低。跨面纹路按各面相同位置应用，单段修改可使用跨面遮挡。");
            if button(ui, "查看发射") {
                self.open_source(self.selected);
            }
            return;
        }
        let p = &mut self.ink;
        ui.horizontal(|ui| {
            ui.label("起色");
            rgb(ui, &mut p.palette[0]);
            ui.label("末色");
            rgb(ui, &mut p.palette[1]);
            if button(ui, "交换") {
                p.palette.swap(0, 1)
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, palette) in [
                ("深海", SEA),
                ("暮紫", PLUM),
                ("晨金", GOLD),
                ("丹霞", BLOOM),
                ("霜白", [[0.76, 1., 1.], [1., 1., 1.]]),
            ] {
                if hit(
                    ui.button(egui::RichText::new(label).color(swatch(palette[1]))),
                    label,
                ) {
                    p.palette = palette;
                }
            }
        });
        ui.add(egui::Slider::new(&mut p.opacity, 0.01..=1.).text("强度"));
        match p.pen {
            Pen::Line => {
                ui.horizontal(|ui| {
                    ui.add(
                        DragValue::new(&mut p.samples)
                            .range(2..=4095)
                            .prefix("描线点数 "),
                    );
                    hit(ui.checkbox(&mut p.add, "额外加点"), "额外加点");
                });
                if p.add {
                    ui.colored_label(
                        Color32::GOLD,
                        format!("全量每次多 {} 点（含副本）", p.samples * copies),
                    );
                } else if base <= p.samples {
                    ui.colored_label(Color32::GOLD, "剩余点数不足，请减少描线点或额外加点");
                } else {
                    ui.label(format!(
                        "从底面借 {} 点，保留 {} 点",
                        p.samples,
                        base - p.samples
                    ));
                }
                ui.label("按住左键描线。首尾靠近自动闭合。");
            }
            Pen::Adjust => {
                ui.add(egui::Slider::new(&mut p.radius, 0.01..=0.75).text("影响半径 UV"));
                ui.label("在色层中选择一条路径，拖动路径上的任意位置。渐变可拖动两个端点。");
            }
            Pen::Gradient => {
                ui.label("从起色位置拖到末色位置，其余部分延续端点颜色。");
            }
            Pen::Pick => {
                ui.label("点选粒子吸取当前颜色。");
            }
            Pen::Orbit => {
                ui.label("左键旋转，右键平移，滚轮缩放。");
            }
            _ => {
                ui.add(egui::Slider::new(&mut p.radius, 0.01..=0.75).text("半径 UV"));
                ui.add(egui::Slider::new(&mut p.hardness, 0.0..=1.).text("硬度"));
                ui.label(match p.pen {
                    Pen::Hide | Pen::Restore => "只修改选中色层的局部遮罩。",
                    Pen::Erase => "擦除下方颜色，露出曲面原色。",
                    _ => "拖动画笔着色，每一笔单独成层。",
                });
            }
        }
        if button(ui, "整面填充") {
            self.ink_commit(Kind::Fill, vec![]);
        }
    }
    pub(super) fn ink_panel(&mut self, ui: &mut Ui, duration: u32) {
        if self.ink.cross {
            self.route_panel(ui, duration);
            return;
        }
        ui.spacing_mut().item_spacing = egui::vec2(4., 5.);
        ui.spacing_mut().button_padding.x = 6.;
        let mut next = self.selected;
        let layers = self.doc["emitters"].as_array().unwrap();
        if layers.get(next).is_none() {
            ui.label("先在组合造型中添加曲面。");
            if button(ui, "添加曲面") {
                self.assemble();
                self.assembly.page = 0;
            }
            return;
        }
        egui::ComboBox::from_id_salt("ink-source")
            .width(ui.available_width() - 8.)
            .selected_text(format!(
                "源面 {}    {}",
                next + 1,
                layers[next]["label"].as_str().unwrap_or("")
            ))
            .show_ui(ui, |ui| {
                for (i, l) in layers
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| l["source"]["kind"] == "surface")
                {
                    ui.selectable_value(
                        &mut next,
                        i,
                        format!("{}   {}", i + 1, l["label"].as_str().unwrap_or("曲面")),
                    );
                }
            });
        if next != self.selected {
            self.focus_node(Node::Layer(next));
            self.ink.slot = 0;
            self.running = false;
        }
        if !self.ink_ready() {
            ui.label("请在组合造型添加曲面，选用支持颜色的粒子。");
            if button(ui, "添加曲面") {
                self.assemble();
                self.assembly.page = 0;
            }
            return;
        }
        let l = &self.doc["emitters"][self.selected];
        let mut s = sculpt::settings(l);
        let before = s.clone();
        let copies = 1 + l["copies"].as_array().map_or(0, Vec::len);
        let reserved = self
            .effect
            .surface(l["id"].as_str().unwrap())
            .map(|q| q.settings.paint.iter().map(Layer::reserved).sum::<usize>())
            .unwrap_or_else(|| s.paint.iter().map(Layer::reserved).sum());
        let base = s.count - reserved;
        let edge = match s.layout {
            mcfx::effect::morph::Layout::Mixed => base * 7 / 10,
            mcfx::effect::morph::Layout::Border => base,
            _ => 0,
        };
        let mut bindings: Vec<_> = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(i, item)| {
                *i == self.selected
                    || (item["source"]["kind"] == "surface_stream"
                        && item["source"]["settings"]["parent"] == l["id"])
            })
            .filter_map(|(i, item)| {
                let src = &item["emission"]["surface"];
                (src["source"] == "paint").then(|| (i, src["slot"].as_u64().unwrap_or(0) as usize))
            })
            .collect();
        let original = bindings.clone();
        let n = &mut self.ink.slot;
        *n = (*n).min(s.paint.len().saturating_sub(1));
        let coverage = self
            .effect
            .surface(l["id"].as_str().unwrap())
            .and_then(|p| p.coverage(*n));
        ui.colored_label(
            MINT,
            format!(
                "轮廓 {edge}    面内 {}    描线 {reserved}    × {copies}",
                base - edge
            ),
        );
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut s.count)
                    .range(reserved + 1..=4096)
                    .prefix("每面 "),
            );
            ui.colored_label(DIM, format!("全图峰值 {} 条 / t", self.effect.counts.peak));
        });
        if edge == base {
            ui.colored_label(Color32::GOLD, "底面仅有边缘点。内侧纹路可用描线。");
        }
        ui.separator();
        if !s.paint.is_empty() {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("paint-stack")
                    .width(170.)
                    .selected_text(format!("{}  ·  {}", *n + 1, s.paint[*n].name))
                    .show_ui(ui, |ui| {
                        for (i, l) in s.paint.iter().enumerate().rev() {
                            ui.selectable_value(
                                n,
                                i,
                                format!(
                                    "{}  {} {} {}",
                                    i + 1,
                                    l.name,
                                    if l.flow.is_some() { "流光" } else { "" },
                                    if l.visible { "" } else { "已隐藏" }
                                ),
                            );
                        }
                    });
                if hit(ui.selectable_label(self.ink.editor == 1, "图层"), "图层") {
                    self.ink.editor = 1;
                }
                if hit(ui.selectable_label(self.ink.editor == 2, "动画"), "流光页") {
                    self.ink.editor = 2;
                }
            });
            let l = &mut s.paint[*n];
            if let Some(c) = coverage {
                if c.touched == 0 && l.visible {
                    ui.colored_label(Color32::GOLD, "没有覆盖采样点，试试描线或放大笔径。");
                } else if c.gaps > 0 {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            Color32::GOLD,
                            format!("覆盖 {} 点 · {}/33 处缺口", c.touched, c.gaps),
                        );
                        if let Some(f) = &mut l.flow
                            && c.touched > 0
                            && c.suggested <= 2.
                            && button(ui, "加宽")
                        {
                            f.width = c.suggested;
                        }
                    });
                } else {
                    ui.colored_label(
                        DIM,
                        format!("覆盖 {} 点   ·   遮罩 {} 笔", c.touched, l.masks.len()),
                    );
                }
            }
        }
        match self.ink.editor {
            0 => self.ink_palette(ui, base, copies),
            _ if s.paint.is_empty() => {
                ui.label("选择画笔、渐变或描线，在曲面上画一笔。");
                if button(ui, "添加底色") {
                    self.ink_commit(Kind::Fill, vec![])
                }
            }
            1 => {
                let i = *n;
                let len = s.paint.len();
                let l = &mut s.paint[i];
                ui.horizontal(|ui| {
                    hit(ui.checkbox(&mut l.visible, "显示"), "显示色层");
                    ui.add(
                        egui::TextEdit::singleline(&mut l.name)
                            .desired_width(145.)
                            .char_limit(36),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("起色");
                    rgb(ui, &mut l.color);
                    ui.label("末色");
                    rgb(ui, &mut l.end);
                });
                ui.add(egui::Slider::new(&mut l.opacity, 0.0..=1.).text("混合强度"));
                if l.kind == Kind::Line {
                    ui.add(
                        DragValue::new(&mut l.samples)
                            .range(2..=4095)
                            .prefix("描线点数 "),
                    );
                }
                if matches!(l.kind, Kind::Brush | Kind::Erase) {
                    ui.add(egui::Slider::new(&mut l.radius, 0.001..=2.).text("半径 UV"));
                    ui.add(egui::Slider::new(&mut l.hardness, 0.0..=1.).text("硬度"));
                }
                if l.path.len() >= 2 {
                    ui.horizontal_wrapped(|ui| {
                        if button(ui, "反转笔顺") {
                            l.path.reverse();
                        }
                        if l.path.len() > 2 && button(ui, "平滑笔触") {
                            let old = l.path.clone();
                            for (c, p) in l.path[1..].iter_mut().zip(old.windows(3)) {
                                *c = std::array::from_fn(|j| {
                                    (p[0][j] + 2. * p[1][j] + p[2][j]) / 4.
                                });
                            }
                        }
                        if l.kind == Kind::Brush && base >= 3 && button(ui, "转描线") {
                            l.kind = Kind::Line;
                            l.samples = self.ink.samples.min(base - 1);
                            l.name = format!("描线 {}", i + 1);
                        }
                        if l.kind == Kind::Line && button(ui, "转笔触") {
                            l.kind = Kind::Brush;
                            l.samples = 0;
                            l.tracking = false;
                            l.name = format!("笔触 {}", i + 1);
                        }
                    });
                }
                if !l.masks.is_empty() && button(ui, "清空遮罩") {
                    l.masks.clear();
                }
                ui.horizontal(|ui| {
                    if button(ui, "上移") && i + 1 < len {
                        for (_, slot) in &mut bindings {
                            if *slot == i {
                                *slot = i + 1;
                            } else if *slot == i + 1 {
                                *slot = i;
                            }
                        }
                        s.paint.swap(i, i + 1);
                        *n += 1;
                    }
                    if button(ui, "下移") && i > 0 {
                        for (_, slot) in &mut bindings {
                            if *slot == i {
                                *slot = i - 1;
                            } else if *slot == i - 1 {
                                *slot = i;
                            }
                        }
                        s.paint.swap(i, i - 1);
                        *n -= 1;
                    }
                    if button(ui, "复制色层") {
                        for (_, slot) in &mut bindings {
                            *slot += usize::from(*slot > i);
                        }
                        s.paint.insert(i + 1, s.paint[i].clone());
                        *n = i + 1;
                    }
                    if button(ui, "删除色层") {
                        if bindings.iter().any(|(_, slot)| *slot == i) {
                            self.message = "该层用作发射源，请先在发射页解除绑定".into();
                            return;
                        }
                        for (_, slot) in &mut bindings {
                            *slot -= usize::from(*slot > i);
                        }
                        s.paint.remove(i);
                        *n = i.saturating_sub(1);
                    }
                });
                ui.colored_label(DIM, "从下至上叠加。隐藏描线会将点数还给底面。");
            }
            3 => {
                let i = *n;
                self.checking_panel(ui, &mut s.paint[i], None);
            }
            _ => {
                Self::flow_panel(ui, &mut s.paint[*n], duration, self.tick);
            }
        }
        for ((index, slot), (_, old)) in bindings.into_iter().zip(original) {
            if slot != old {
                self.doc["emitters"][index]["emission"]["surface"]["slot"] = json!(slot);
            }
        }
        if before != s {
            self.ink_store(&s);
        }
        ui.separator();
        ui.colored_label(DIM, "Alt 点粒子切换源面   ·   Esc 取消笔触");
    }
    fn flow_panel(ui: &mut Ui, l: &mut Layer, duration: u32, tick: u32) {
        if duration < 2 {
            ui.label("请先将总时长增加到两刻以上");
            return;
        }
        if duration < 2 {
            ui.label("请先将作品时长设为至少 2 刻。");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (m, label) in MODES {
                if hit(
                    ui.selectable_label(l.flow.as_ref().is_some_and(|f| f.motion == m), label),
                    label,
                ) {
                    if let Some(f) = &mut l.flow {
                        f.motion = m;
                        if m != Motion::Along {
                            l.tracking = false;
                        }
                    } else {
                        l.flow = Some(preset(m, duration));
                    }
                }
            }
        });
        if l.flow.is_none() {
            ui.label("选择运动，双击下方时间轴加帧。");
            return;
        }
        ui.horizontal(|ui| {
            if button(ui, "移除流光") {
                l.flow = None;
                l.tracking = false;
            } else if button(ui, "重置参数") {
                l.flow = Some(preset(l.flow.as_ref().unwrap().motion, duration));
            }
        });
        let Some(f) = &mut l.flow else { return };
        if matches!(
            f.motion,
            Motion::Along | Motion::Sweep | Motion::Across | Motion::Radial | Motion::Spark
        ) {
            ui.horizontal_wrapped(|ui| {
                for (mode, label) in [
                    (Travel::Pass, "单程"),
                    (Travel::Loop, "连续环行"),
                    (Travel::Bounce, "往返"),
                ] {
                    if hit(ui.selectable_label(f.travel == mode, label), label) {
                        f.travel = mode;
                    }
                }
                ui.add(DragValue::new(&mut f.bands).range(1..=12).suffix(" 束"));
            });
        }
        if f.motion == Motion::Along && l.kind == Kind::Line && l.samples >= 3 {
            hit(ui.checkbox(&mut l.tracking, "跟光采样"), "跟光采样");
            if l.tracking {
                ui.colored_label(DIM, "每段用 1 个描线点跟随光带");
            }
        }
        ui.horizontal(|ui| {
            rgb(ui, &mut f.color);
            ui.add(DragValue::new(&mut f.cycles).range(1..=64).prefix("次数 "));
            ui.checkbox(&mut f.reverse, "倒放");
            ui.checkbox(&mut f.local, "跟随副本");
        });
        ui.add(egui::Slider::new(&mut f.width, 0.01..=2.).text("光带宽度"));
        if matches!(f.motion, Motion::Ripple | Motion::Radial) {
            ui.horizontal(|ui| {
                for (i, c) in f.center.iter_mut().enumerate() {
                    ui.add(
                        DragValue::new(c)
                            .range(0.0..=1.)
                            .speed(0.01)
                            .prefix(if i == 0 { "中心 U " } else { "V " }),
                    );
                }
            });
        }
        ui.horizontal(|ui| {
            let mut draw = f.draw.is_some();
            if ui.checkbox(&mut draw, "先绘制").changed() {
                f.draw = draw.then_some([0, (duration / 3).max(1)]);
            }
            if let Some([a, b]) = &mut f.draw {
                ui.add(DragValue::new(a).range(0..=*b - 1).suffix(" t"));
                ui.label("至");
                ui.add(DragValue::new(b).range(*a + 1..=duration - 1).suffix(" t"));
            }
        });
        Self::flow_keys(ui, f, tick, duration);
    }
}
