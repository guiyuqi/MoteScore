//! Timeline navigation and key selections are transient. Document edits still pass
//! through the same validation and undo transaction as a single key.
use super::{DIM, MINT, Node, Studio, Track, animation::EASING};
use eframe::egui::{self, Color32, Pos2, Rect, Ui};
use serde_json::json;
use std::collections::HashSet;

type Key = (Node, Track, u32);
#[derive(Default, Clone, Copy)]
pub(super) struct Span {
    pub first: u32,
    pub end: u32,
    last: u32,
}
impl Span {
    pub fn len(self) -> u32 {
        self.end - self.first + 1
    }
    pub fn contains(self, t: u32) -> bool {
        (self.first..=self.end).contains(&t)
    }
    pub fn x(self, t: u32, left: f32, width: f32) -> f32 {
        left + (t as f32 - self.first as f32) * width / (self.len() - 1).max(1) as f32
    }
    pub fn time(self, px: f32, left: f32, width: f32) -> u32 {
        self.first
            + (((px - left) / width.max(1.)).clamp(0., 1.) * (self.len() - 1) as f32).round() as u32
    }
    pub fn reset(&mut self, last: u32) {
        *self = Self {
            first: 0,
            end: last,
            last,
        };
    }
    pub fn zoom(&mut self, anchor: u32, factor: f32) {
        let old = self.end - self.first;
        if old == 0 {
            return;
        }
        let at = anchor.clamp(self.first, self.end);
        let w = ((old as f32 / factor).round() as u32).clamp(1, self.last);
        let offset = ((at - self.first) as f32 / old as f32 * w as f32).round() as u32;
        self.first = at.saturating_sub(offset).min(self.last - w);
        self.end = self.first + w;
    }
    fn pan(&mut self, by: i32) {
        let width = self.end - self.first;
        self.first = self.first.saturating_add_signed(by).min(self.last - width);
        self.end = self.first + width;
    }
}
#[derive(Default)]
pub(super) struct Tools {
    pub view: Span,
    pub boxing: bool,
    pub load: bool,
    pub layers: bool,
    pub solo: bool,
    pub metric: usize,
    #[cfg(test)]
    pub chart: Option<(Rect, Rect)>,
    pub selected: HashSet<Key>,
    drag: Option<Marquee>,
    pub hits: Vec<(Key, Pos2)>,
    only_active: bool,
    edit: Batch,
}
struct Marquee {
    origin: Pos2,
    prev: HashSet<Key>,
    add: bool,
    subtract: bool,
}
#[derive(Clone, Copy)]
struct Batch {
    factor: f64,
    shift: i32,
    gain: f64,
    offset: f64,
    component: usize,
}
impl Default for Batch {
    fn default() -> Self {
        Self {
            factor: 1.,
            shift: 0,
            gain: 1.,
            offset: 0.,
            component: 0,
        }
    }
}
impl Tools {
    pub fn clear(&mut self) {
        self.selected.clear();
        self.drag = None;
        self.edit = Batch::default();
    }
    pub fn row_point(&mut self, node: Node, track: Track, active: Track, t: u32, pt: Pos2) {
        if self.boxing && (!self.only_active || track == active) {
            self.hits.push(((node, track, t), pt));
        }
    }
    pub fn navigating(&self) -> bool {
        self.drag.is_some()
    }
    pub fn wheel(&mut self, ui: &Ui, area: Rect) {
        if self.drag.is_some() || !ui.rect_contains_pointer(area) {
            return;
        }
        ui.input(|i| {
            if let Some(pos) = i.pointer.hover_pos() {
                for ev in &i.events {
                    if let egui::Event::MouseWheel {
                        modifiers, delta, ..
                    } = ev
                    {
                        if modifiers.ctrl || modifiers.command {
                            let anchor = self.view.time(pos.x, area.left(), area.width());
                            self.view
                                .zoom(anchor, if delta.y > 0. { 1.4 } else { 1. / 1.4 });
                        } else if modifiers.shift || delta.x != 0. {
                            let step = self.view.len().div_ceil(8) as i32;
                            self.view
                                .pan(if delta.x + delta.y > 0. { -step } else { step });
                        }
                    }
                }
            }
        });
    }
    pub fn marquee(&mut self, ui: &Ui, area: Rect) -> bool {
        let (mouse, down, press, cancel, mods) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.modifiers,
            )
        });
        if !self.boxing {
            self.drag = None;
            return false;
        }
        let over = ui.rect_contains_pointer(area);
        if over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if press
            && over
            && let Some(origin) = mouse
        {
            self.drag = Some(Marquee {
                origin,
                prev: self.selected.clone(),
                add: mods.ctrl || mods.command || mods.shift,
                subtract: mods.alt,
            });
        }
        let Some(drag) = self.drag.as_ref() else {
            return false;
        };
        if cancel {
            self.selected = drag.prev.clone();
            self.drag = None;
            return false;
        }
        if let Some(p) = mouse {
            let sel = Rect::from_two_pos(drag.origin, area.clamp(p));
            let hit = sel.expand(if sel.size().length() < 4. { 6. } else { 0.5 });
            if drag.add || drag.subtract {
                self.selected.clone_from(&drag.prev)
            } else {
                self.selected.clear()
            }
            for &(key, pt) in &self.hits {
                if area.contains(pt) && hit.contains(pt) {
                    if drag.subtract {
                        self.selected.remove(&key);
                    } else {
                        self.selected.insert(key);
                    }
                }
            }
            let painter = ui.painter_at(area);
            painter.rect_filled(sel, 2, Color32::from_rgba_unmultiplied(69, 216, 207, 41));
            painter.rect_stroke(sel, 2, (1., MINT), egui::StrokeKind::Inside);
        }
        if !down {
            self.drag = None;
        }
        ui.ctx().request_repaint();
        true
    }
}
impl Studio {
    fn batch_keys(&mut self, easing: Option<&str>) {
        let Some(anchor) = self.tools.selected.iter().map(|k| k.2).min() else {
            return;
        };
        let targets: HashSet<_> = self.tools.selected.iter().map(|k| (k.0, k.1)).collect();
        let opts = if easing.is_some() {
            Batch::default()
        } else {
            self.tools.edit
        };
        let mut next = HashSet::new();
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as i64;
        for (node, tr) in targets {
            let l = node.edit(&mut self.doc);
            let mut binding = tr.editable(l);
            let mut prev = -1;
            for key in binding["keyframes"].as_array_mut().unwrap() {
                let mut t = key["tick"].as_i64().unwrap();
                if self.tools.selected.contains(&(node, tr, t as u32)) {
                    t = anchor as i64
                        + ((t - anchor as i64) as f64 * opts.factor).round() as i64
                        + opts.shift as i64;
                    key["tick"] = json!(t);
                    if let Some(e) = easing {
                        key["easing"] = json!(e);
                    }
                    if tr == Track::Morph && (opts.gain != 1. || opts.offset != 0.) {
                        for p in key["net"].as_array_mut().unwrap() {
                            for (j, v) in p.as_array_mut().unwrap().iter_mut().enumerate() {
                                if opts.component == 0 || opts.component == j + 1 {
                                    *v = json!(v.as_f64().unwrap() * opts.gain + opts.offset);
                                }
                            }
                        }
                    } else if opts.gain != 1. || opts.offset != 0. {
                        let v = &mut key["value"];
                        let apply = |v: &mut serde_json::Value| {
                            *v = json!(v.as_f64().unwrap() * opts.gain + opts.offset)
                        };
                        if let Some(vs) = v.as_array_mut() {
                            for (i, v) in vs.iter_mut().enumerate() {
                                if opts.component == 0 || opts.component == i + 1 {
                                    apply(v);
                                }
                            }
                        } else if opts.component == 0 {
                            apply(v);
                        }
                    }
                    next.insert((node, tr, t as u32));
                }
                if t <= prev || t >= duration {
                    self.doc = serde_json::from_slice(&self.snapshot).unwrap();
                    self.message = "批量调整已取消，关键帧会越界、重叠或越过未选帧".into();
                    return;
                }
                prev = t;
            }
            tr.replace(l, binding);
        }
        if let Ok(Some(before)) = self.validate_edit() {
            self.remember(before);
            self.running = false;
            self.tools.selected = next;
            self.message = format!(
                "已调整 {} 个关键帧   ·   Ctrl+Z 整批撤销",
                self.tools.selected.len()
            );
        }
    }
    fn batch_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(240.);
        ui.label("插值作用于选中帧到下一帧");
        ui.horizontal(|ui| {
            for (id, name) in EASING {
                if ui.button(name).clicked() {
                    self.batch_keys(Some(id));
                    ui.close();
                }
            }
        });
        ui.separator();
        let edit = &mut self.tools.edit;
        ui.label("以最早的选中帧为原点");
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut edit.factor)
                    .range(0.001..=100.)
                    .speed(0.01)
                    .prefix("时长 × "),
            );
            ui.add(
                egui::DragValue::new(&mut edit.shift)
                    .range(-72000..=72000)
                    .prefix("平移 ")
                    .suffix(" t"),
            );
        });
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(&mut edit.gain)
                    .range(-1000.0..=1000.)
                    .speed(0.01)
                    .prefix("数值 × "),
            );
            ui.add(
                egui::DragValue::new(&mut edit.offset)
                    .range(-1e6..=1e6)
                    .speed(0.01)
                    .prefix("偏移 "),
            );
        });
        ui.horizontal(|ui| {
            for (i, label) in ["全部", "X / R", "Y / G", "Z / B"].iter().enumerate() {
                ui.selectable_value(&mut edit.component, i, *label);
            }
        });
        ui.colored_label(DIM, "指定分量时，单值轨道仅调整时间。");
        ui.horizontal(|ui| {
            if super::accent(ui, "应用时间与数值") {
                self.batch_keys(None);
                ui.close();
            }
            if ui.button("重置参数").clicked() {
                self.tools.edit = Batch::default();
            }
        });
    }
    pub(super) fn time_tools(&mut self, ui: &mut Ui, last: u32, animate: bool) {
        let tools = &mut self.tools;
        if last != tools.view.last {
            tools.view.reset(last);
            tools.clear();
        }
        tools.hits.clear();
        if !animate || tools.load {
            tools.drag = None;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding.x = 6.;
            let view = &mut self.tools.view;
            if ui.button("−").on_hover_text("缩小   Ctrl + 滚轮").clicked() {
                view.zoom(self.tick, 0.5);
            }
            if ui
                .button("＋")
                .on_hover_text("放大   Ctrl + 滚轮")
                .clicked()
            {
                view.zoom(self.tick, 2.);
            }
            if ui.button("全览").clicked() {
                view.reset(last);
            }
            if view.len() <= last {
                let step = view.len().div_ceil(2) as i32;
                if ui.small_button("<").clicked() {
                    view.pan(-step);
                }
                ui.monospace(format!("{}–{}", view.first, view.end))
                    .on_hover_text("Shift + 滚轮平移");
                if ui.small_button(">").clicked() {
                    view.pan(step);
                }
            }
            if animate && !self.tools.load {
                ui.separator();
                ui.toggle_value(&mut self.tools.boxing, "框选")
                    .on_hover_text("拖框或点选，Ctrl 追加，Alt 减选，Esc 取消拖框");
                if self.tools.boxing && self.arrange.sheet {
                    ui.checkbox(&mut self.tools.only_active, "仅本轨")
                        .on_hover_text("只选各行的菱形，忽略其余轨道");
                }
                let n = self.tools.selected.len();
                ui.add_enabled_ui(n > 0, |ui| {
                    ui.menu_button(format!("批量调整 · {n}"), |ui| self.batch_menu(ui));
                    if ui
                        .small_button("清空")
                        .on_hover_text("取消关键帧选择")
                        .clicked()
                    {
                        self.tools.clear();
                    }
                });
                if ui.available_width() > 213. {
                    ui.colored_label(
                        DIM,
                        if self.tools.boxing {
                            "Ctrl 追加   ·   Alt 减选"
                        } else {
                            "Ctrl 滚轮缩放   ·   Shift 平移"
                        },
                    );
                }
            } else if self.tools.load {
                ui.separator();
                for (i, label) in ["命令", "新生", "存活", "上界"].into_iter().enumerate() {
                    ui.selectable_value(&mut self.tools.metric, i, label);
                }
                ui.toggle_value(&mut self.tools.layers, "逐层分析");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::ORRERY;
    #[test]
    fn span_keeps_mouse_anchor_and_handles_single_tick() {
        let mut s = Span::default();
        s.zoom(0, 2.);
        assert_eq!(s.time(300., 3., 10.), 0);
        s.reset(71999);
        s.zoom(36000, 18.);
        assert!(s.time(500., 0., 1000.).abs_diff(36000) <= 1);
        s.pan(72000);
        assert_eq!(s.end, 71999);
        s.pan(-72000);
        assert_eq!(s.first, 0);
        s.zoom(0, 1e6);
        assert_eq!(s.len(), 2);
        assert_eq!(s.time(s.x(1, 23., 530.), 23., 530.), 1);
    }
    #[test]
    fn batch_transforms_are_atomic_across_tracks_and_reject_crossing() -> anyhow::Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load(ORRERY)?;
        let original = app.snapshot.clone();
        let n = app.undo.len();
        let g = Node::Group(0);
        let h = Node::Group(1);
        app.tools.selected.extend([
            (g, Track::Rotation, 28),
            (h, Track::Rotation, 34),
            (g, Track::Scale, 24),
        ]);
        app.tools.edit = Batch {
            factor: 1.5,
            shift: 2,
            component: 1,
            gain: 2.,
            offset: 4.,
        };
        app.batch_keys(None);
        assert_eq!(app.undo.len(), n + 1);
        assert_eq!(
            Track::Rotation.value(g.get(&app.doc), 32),
            json!([110., 14., 5.])
        );
        assert!(app.tools.selected.contains(&(h, Track::Rotation, 41)));
        assert!(app.tools.selected.contains(&(g, Track::Scale, 26)));
        let moved = app.snapshot.clone();
        app.tools.edit.shift = 26;
        app.batch_keys(None);
        assert_eq!(app.snapshot, moved);
        assert_eq!(app.undo.len(), n + 1);
        app.batch_keys(Some("ease_out"));
        for &(node, tr, t) in &app.tools.selected {
            let l = node.get(&app.doc);
            assert_eq!(tr.keys(l)[tr.key(l, t).unwrap()]["easing"], "ease_out");
        }
        app.history(true);
        assert_eq!(app.snapshot, moved);
        assert!(app.tools.selected.is_empty());
        app.history(true);
        assert_eq!(app.snapshot, original);
        Ok(())
    }
}
