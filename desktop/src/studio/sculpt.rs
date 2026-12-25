//! Surface tool. The control net is always in layer space. Handles use the
//! same inverse transform as the first copy of the emitter in the viewport.
use super::{DIM, MINT, Studio, Tab, viewport::Editor};
use eframe::egui::{self, Button, DragValue, Ui};
use mcfx::effect::{
    Effect, LayerMap,
    morph::{Easing, Form, Key, Layout, MAX_KEYS, MAX_SITES, Settings},
};
use serde_json::{Value, json};
use std::array::from_fn;
type V = [f64; 3];

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Brush {
    #[default]
    Point,
    Soft,
    Row,
    Column,
    All,
}
#[derive(Default)]
pub(super) struct Tool {
    pub paint: Option<super::brush::Paint>,
    pub onion: bool,
    pub selection: (String, u16),
    pub brush: Brush,
    pub mirror: bool,
    pub pairs: bool,
    pub spatial: bool,
    pub pin: usize,
    clipboard: Option<Key>,
}

pub(super) fn layer(form: Form, duration: u32) -> Value {
    let net = form.net();
    let settings = Settings {
        weights: None,
        paint: vec![],
        count: 96,
        layout: Layout::Mixed,
        reference: net,
        seed: 35,
        keys: vec![Key::new(0, net)],
        tip: Some([1., 0.84, 0.56]),
    };
    json!({"id":"surface","label":form.title(),"source":{"type":"generator","kind":"surface","settings":settings},
        "schedule":{"type":"repeating","start_tick":0,"end_tick":duration,"interval_ticks":1},
        "output":{"particle":"minecraft:dust","config":{"color":{"const":[0.87,0.075,0.26]},"scale":{"const":0.53}}}})
}
pub(super) fn settings(layer: &Value) -> Settings {
    serde_json::from_value(layer["source"]["settings"].clone()).expect("validated surface")
}
impl Studio {
    pub(super) fn sculpting(&self) -> bool {
        self.tab == Tab::Draw
            && !self.motion_tab
            && self.node().is_layer()
            && self.doc["emitters"][self.selected]["source"]["kind"] == "surface"
    }
    pub(super) fn surface_key(&mut self, remove: bool) {
        let layer = &mut self.doc["emitters"][self.selected];
        let mut s = settings(layer);
        if remove {
            if s.keys.len() == 1 {
                return;
            }
            s.keys.retain(|k| k.tick != self.tick);
        } else if !s.keys.iter().any(|k| k.tick == self.tick) {
            s.set(s.pose(self.tick));
        } else {
            return;
        }
        self.running = false;
        layer["source"]["settings"] = json!(s);
        self.finish_edit();
    }
}

#[derive(Clone, Copy)]
pub(super) struct Grip {
    pub mask: u16,
    pub layer: usize,
    pub index: usize,
    pub map: LayerMap,
    pub brush: Brush,
    pub mirror: bool,
}
impl Grip {
    pub fn write(self, doc: &mut Value, value: V, tick: u32) {
        let Some(local) = self.map.local(value) else {
            return;
        };
        let layer = &mut doc["emitters"][self.layer];
        let mut s = settings(layer);
        let mut k = s.pose(tick);
        let w = s.weights.unwrap_or([1.; 16])[self.index];
        if w == 0. {
            return;
        }
        let target = from_fn(|j| {
            s.reference[self.index][j] + (local[j] - s.reference[self.index][j]) / w - k.wind[j]
        });
        let prior = k.net;
        if self.mask.count_ones() > 1 && self.mask & (1 << self.index) != 0 {
            let delta: V = from_fn(|j| (target[j] - k.net[self.index][j]) * w);
            for (i, p) in k.net.iter_mut().enumerate() {
                let a = s.weights.unwrap_or([1.; 16])[i];
                if a > 0. && self.mask & (1 << i) != 0 {
                    *p = from_fn(|j| p[j] + delta[j] / a);
                }
            }
        } else {
            deform(&mut k, self.index, target, self.brush, self.mirror);
        }
        for (i, v) in s.weights.unwrap_or([1.; 16]).iter().enumerate() {
            if *v == 0. {
                k.net[i] = prior[i];
            }
        }
        s.set(k);
        layer["source"]["settings"] = json!(s);
    }
}
fn deform(key: &mut Key, i: usize, target: V, brush: Brush, mirror: bool) {
    let delta: V = from_fn(|j| target[j] - key.net[i][j]);
    let row = i / 4;
    let column = i % 4;
    let weight = |k: usize| -> f64 {
        let (a, b) = (row.abs_diff(k / 4), column.abs_diff(k % 4));
        match brush {
            Brush::Soft => (1. - (a * a + b * b) as f64 / 4.).max(0.).powi(2),
            Brush::Point => f64::from(k == i),
            Brush::Row => f64::from(a == 0),
            Brush::Column => f64::from(b == 0),
            Brush::All => 1.,
        }
    };
    // Reflect the displacement across the local width of the net, even
    // when the artist has already rotated the patch in its own coordinates.
    let width: V = from_fn(|j| {
        (0..4)
            .map(|r| key.net[r * 4 + 3][j] - key.net[r * 4][j])
            .sum()
    });
    let dot = |a: V, b: V| (0..3).map(|j| a[j] * b[j]).sum::<f64>();
    let factor = 2. * dot(delta, width) / dot(width, width).max(1e-12);
    for (k, p) in key.net.iter_mut().enumerate() {
        let w = weight(k);
        let flip = if mirror { weight(k ^ 3) } else { 0. };
        for j in 0..3 {
            p[j] += if flip > w {
                flip * (delta[j] - factor * width[j])
            } else {
                w * delta[j]
            };
        }
    }
}
fn xyz(ui: &mut Ui, p: &mut V, min: f64) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (v, name) in p.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add_sized(
                [81., 24.],
                DragValue::new(v)
                    .prefix(name)
                    .speed(0.015)
                    .max_decimals(4)
                    .range(min..=1e6),
            );
        }
    });
}

fn correspondence(
    ui: &mut Ui,
    tool: &mut Tool,
    effect: &Effect,
    id: &str,
    t: u32,
    s: &Settings,
    k: &mut Key,
) {
    ui.checkbox(&mut tool.pairs, "视口显示到下一帧的对应线");
    tool.pin = tool.pin.min(s.count - 1);
    let mut rank = tool.pin + 1;
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut rank)
                .range(1..=s.count)
                .prefix("追踪点 #"),
        );
        tool.pin = rank - 1;
        if let Some(surface) = effect.surface(id).filter(|f| f.settings.count == s.count) {
            let [u, v] = surface.uv(tool.pin);
            ui.monospace(format!("UV {u:.2}  {v:.2}"));
        }
    });
    ui.label("把另一个图层当前刻的发射点存为目标。仅取位置，源图层可随后隐藏。");
    ui.horizontal(|ui| {
        ui.selectable_value(&mut tool.spatial, false, "按点序");
        ui.selectable_value(&mut tool.spatial, true, "空间配对")
            .on_hover_text("沿跨度最大的轴递归分区，保证每个目标点只用一次");
    });
    ui.menu_button("取样其他图层…", |ui| {
        let (Ok(frame), Some(map), Ok(surface)) = (
            effect.frame(t),
            effect.layer_map(id, t),
            s.clone().lower(72000),
        ) else {
            ui.label("请先启用曲面并检查负载");
            return;
        };
        let mut targets = std::collections::BTreeMap::<&str, Vec<V>>::new();
        for p in frame.iter().filter(|p| p.emitter != id) {
            if let Some(local) = map.local(p.position) {
                targets.entry(p.emitter).or_default().push(local);
            }
        }
        ui.label(format!("当前需要 {} 个点，使用首个阵列副本", s.count));
        if targets.is_empty() {
            ui.label("没有其他可见发射点");
        }
        for (name, points) in targets {
            if ui
                .add_enabled(
                    points.len() == s.count,
                    Button::new(format!("{name}   ·   {} 点", points.len())),
                )
                .clicked()
            {
                match surface.capture(t, &points, tool.spatial) {
                    Ok(pose) => {
                        *k = pose;
                        ui.close();
                    }
                    Err(e) => {
                        ui.colored_label(egui::Color32::GOLD, e.to_string());
                    }
                }
            }
        }
    });
    if !k.offsets.is_empty() && ui.button("解除本帧点云对应").clicked() {
        k.offsets.clear();
    }
}
pub(super) struct Panel<'a> {
    pub editor: &'a mut Editor,
    pub point: &'a mut usize,
    pub effect: &'a Effect,
    pub tick: u32,
    pub running: &'a mut bool,
}
impl Panel<'_> {
    pub fn draw(self, ui: &mut Ui, layer: &mut Value) -> Option<(u32, bool)> {
        let t = self.tick;
        let mut seek = None;
        let mut restart = false;
        let id = layer["id"].as_str().unwrap();
        let mut s = settings(layer);
        let before = s.clone();
        let mut k = s.pose(t);
        let initial = k.clone();
        let index = s.keys.partition_point(|p| p.tick < t);
        let current = s.keys.get(index).is_some_and(|p| p.tick == t);
        let mut put = false;
        let mut remove = false;
        ui.spacing_mut().item_spacing.y = 6.;
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 7.;
            if ui
                .selectable_label(self.editor.is_shaping(), "视口造型")
                .clicked()
            {
                self.editor.select_shape();
                *self.running = false;
            }
            if ui.selectable_label(self.editor.observe, "观察").clicked() {
                self.editor.observe = true;
            }
            if ui.button("从头播放").clicked() {
                seek = Some(0);
                self.editor.observe = true;
                restart = true;
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 6.;
            if ui
                .add_enabled(index > 0, Button::new("‹"))
                .on_hover_text("上一形变帧")
                .clicked()
            {
                seek = Some(s.keys[index - 1].tick);
            }
            ui.colored_label(
                MINT,
                format!("{} t  {}", t, if current { "形变帧" } else { "插值" }),
            );
            let next = index + usize::from(current);
            if ui
                .add_enabled(next < s.keys.len(), Button::new("›"))
                .on_hover_text("下一形变帧")
                .clicked()
            {
                seek = Some(s.keys[next].tick);
            }
            if current {
                remove = ui
                    .add_enabled(s.keys.len() > 1, Button::new("删帧"))
                    .on_hover_text("Delete")
                    .clicked();
            } else {
                put = ui
                    .add_enabled(s.keys.len() < MAX_KEYS, Button::new("+ 写帧"))
                    .on_hover_text("K · 固定当前插值姿态")
                    .clicked();
            }
            ui.menu_button("帧", |ui| {
                if ui.button("复制姿态").clicked() {
                    self.editor.sculpt.clipboard = Some(k.clone());
                    ui.close();
                }
                if let Some(old) = &self.editor.sculpt.clipboard
                    && ui
                        .add_enabled(
                            old.offsets.is_empty() || old.offsets.len() == s.count,
                            Button::new("粘贴到当前刻"),
                        )
                        .clicked()
                {
                    k = old.clone();
                    k.tick = t;
                    put = true;
                    ui.close();
                }
                for form in Form::ALL {
                    if ui
                        .button(format!("替换控制网 · {}", form.title()))
                        .clicked()
                    {
                        k.net = form.net();
                        ui.close();
                    }
                }
            });
        });
        let mut select_shape = false;
        let tool = &mut self.editor.sculpt;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding.x = 6.;
            for (brush, label) in [
                (Brush::Point, "单点"),
                (Brush::Soft, "柔拉"),
                (Brush::Row, "整行"),
                (Brush::Column, "整列"),
                (Brush::All, "整体"),
            ] {
                if ui.selectable_value(&mut tool.brush, brush, label).clicked() {
                    select_shape = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut tool.mirror, "左右联动");
            ui.menu_button("出帧缓动", |ui| {
                for (ease, name) in [
                    (Easing::Smooth, "平滑"),
                    (Easing::Linear, "线性"),
                    (Easing::EaseIn, "渐入"),
                    (Easing::EaseOut, "渐出"),
                    (Easing::Step, "保持"),
                ] {
                    if ui.selectable_value(&mut k.easing, ease, name).clicked() {
                        ui.close();
                    }
                }
            });
            ui.label(match k.easing {
                Easing::Smooth => "平滑",
                Easing::Linear => "线性",
                Easing::EaseIn => "渐入",
                Easing::EaseOut => "渐出",
                Easing::Step => "保持",
            });
        });
        egui::CollapsingHeader::new("曲面采样与渐变")
            .default_open(true)
            .show(ui, |ui| {
                let locked = s.keys.iter().any(|p| !p.offsets.is_empty());
                ui.add_enabled_ui(!locked, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.;
                        ui.spacing_mut().button_padding.x = 5.;
                        for (mode, name) in [
                            (Layout::Area, "面积"),
                            (Layout::Grid, "网格"),
                            (Layout::Border, "边界"),
                            (Layout::Mixed, "混合"),
                        ] {
                            ui.selectable_value(&mut s.layout, mode, name);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add(
                            DragValue::new(&mut s.count)
                                .range(1..=MAX_SITES)
                                .suffix(" 点"),
                        );
                        if ui
                            .button("以此帧重采样")
                            .on_hover_text("重新分布所有帧的 UV，平时拖动控制点不会重排粒子")
                            .clicked()
                        {
                            s.reference = k.net;
                        }
                    });
                });
                if locked {
                    ui.colored_label(DIM, "点云已绑定。解除各帧对应后可重采样。");
                }
                ui.horizontal(|ui| {
                    let mut tint = s.tip.is_some();
                    if ui
                        .checkbox(&mut tint, "尖端渐变")
                        .on_hover_text("仅对支持颜色的粒子有效，根部颜色见材质")
                        .changed()
                    {
                        s.tip = tint.then_some([1., 0.83, 0.66]);
                    }
                    if let Some(c) = &mut s.tip {
                        super::trajectory::tint(ui, c);
                    }
                });
            });
        ui.collapsing("控制点与风", |ui| {
            *self.point = (*self.point).min(15);
            ui.label("选择控制点  ·  从根部到尖端");
            egui::Grid::new("surface-net")
                .spacing([4., 3.])
                .show(ui, |ui| {
                    for i in 0..16 {
                        if ui
                            .add_sized(
                                [54., 21.],
                                Button::selectable(*self.point == i, (i + 1).to_string()),
                            )
                            .clicked()
                        {
                            *self.point = i;
                            select_shape = true;
                        }
                        if i % 4 == 3 {
                            ui.end_row();
                        }
                    }
                });
            let mut p = k.net[*self.point];
            xyz(ui, &mut p, -1e6);
            if p != k.net[*self.point] {
                deform(&mut k, *self.point, p, tool.brush, tool.mirror);
            }
            ui.label("散开半径");
            xyz(ui, &mut k.spread, 0.);
            ui.label("风位移  /  格");
            xyz(ui, &mut k.wind, -1e6);
            ui.add(DragValue::new(&mut s.seed).prefix("本层散点种子 "));
        });
        ui.collapsing("粒子对应与点云目标", |ui| {
            let pairs = tool.pairs;
            correspondence(ui, tool, self.effect, id, t, &s, &mut k);
            select_shape |= !pairs && tool.pairs;
        });
        if select_shape {
            self.editor.select_shape();
            *self.running = false;
        }
        if remove {
            s.keys.remove(index);
        } else if put || k != initial {
            s.set(k);
        }
        if s != before {
            layer["source"]["settings"] = json!(s);
            *self.running = false;
        }
        seek.map(|u| (u, restart))
    }
}
