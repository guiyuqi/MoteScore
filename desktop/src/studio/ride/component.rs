//! Edit source groups and instance overrides without materializing virtual layers.
//! Inspector gestures use Studio's normal edit transaction. Pointer drags stay
//! local until release, so a move triggers just one re-bake of contacts.
use super::*;
use crate::view::Camera;
use anyhow::{Context, Result, ensure};
use egui::{Align2, Color32, FontId, Pos2, Rect, vec2};
use mcfx::effect::component::{self as fx, Definition, Instance};
use std::path::PathBuf;
type Point = [f64; 3];
const GOLD: Color32 = Color32::from_rgb(255, 196, 102);

#[derive(Default)]
pub(super) struct Editor {
    row: usize,
    copy: usize,
    extra: std::collections::BTreeSet<String>,
    grab: Option<Grab>,
    layout: Layout,
    library: Library,
    error: String,
}
struct Grab {
    source: Vec<u8>,
    index: usize,
    rect: Rect,
    camera: Camera,
    start: Pos2,
    origin: Point,
    delta: Point,
    vertical: bool,
}
struct Layout {
    kind: usize,
    count: usize,
    step: Point,
    radius: f64,
    face: bool,
    points: Vec<Point>,
    extent: Point,
    seed: u32,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            kind: 0,
            count: 3,
            step: [1.8, 0., 0.],
            radius: 2.,
            face: true,
            points: vec![[0.; 3], [1.8, 0.9, 0.4], [3.6, 0., 0.8]],
            extent: [3., 1., 2.],
            seed: 1,
        }
    }
}
impl Layout {
    fn inspect(&mut self, ui: &mut Ui) -> Option<Value> {
        ui.horizontal_wrapped(|ui| {
            for (k, title) in ["直线", "环形", "路径", "散布"].iter().enumerate() {
                ui.selectable_value(&mut self.kind, k, *title);
            }
        });
        ui.horizontal(|ui| {
            ui.label("含源份数");
            ui.add(DragValue::new(&mut self.count).range(1..=32));
        });
        let plan = match self.kind {
            0 => {
                ui.small("每份间隔");
                vector(ui, &mut self.step);
                json!({"kind":"line","count":self.count,"step":self.step})
            }
            1 => {
                ui.horizontal(|ui| {
                    ui.add(
                        DragValue::new(&mut self.radius)
                            .range(0.01..=10000.)
                            .speed(0.02)
                            .prefix("半径 "),
                    );
                    ui.checkbox(&mut self.face, "随环转向");
                });
                json!({"kind":"ring","count":self.count,"radius":self.radius,"face":self.face})
            }
            2 => {
                ui.small("首点为源支点，按折线等距排列");
                for (k, v) in self.points.iter_mut().enumerate().skip(1) {
                    ui.push_id(k, |ui| {
                        vector(ui, v);
                    });
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(self.points.len() < 256, egui::Button::new("加路径点"))
                        .clicked()
                    {
                        let mut p = *self.points.last().unwrap();
                        p[0] += 1.;
                        self.points.push(p);
                    }
                    if ui
                        .add_enabled(self.points.len() > 2, egui::Button::new("减路径点"))
                        .clicked()
                    {
                        self.points.pop();
                    }
                });
                json!({"kind":"path","count":self.count,"points":self.points})
            }
            _ => {
                ui.small("各轴半径");
                vector(ui, &mut self.extent);
                ui.add(DragValue::new(&mut self.seed).prefix("随机种子 "));
                json!({"kind":"scatter","count":self.count,"extent":self.extent,"seed":self.seed})
            }
        };
        button(ui, "应用阵列").then_some(plan)
    }
}

#[derive(Default)]
struct Library {
    root: Option<PathBuf>,
    choices: Vec<String>,
    id: String,
    selected: usize,
    message: String,
}
fn next_id(doc: &Value) -> String {
    (1..)
        .map(|k| format!("part{k}"))
        .find(|s| fx::index(doc, s).is_err())
        .unwrap()
}
impl Library {
    fn panel(
        &mut self,
        ui: &mut Ui,
        app: &mut Studio,
        current: Option<&Definition>,
    ) -> Result<Option<usize>> {
        let Some(p) = &app.workspace.project else {
            ui.small("打开含 project.json 的工程，即可保存并在其他作品装入组件。");
            return Ok(None);
        };
        let root = &p.root;
        if self.root.as_ref() != Some(root) {
            *self = Self {
                root: Some(root.clone()),
                ..Default::default()
            };
            self.choices = fx::list(root)?;
        }
        ui.small("保存源层及其依赖。装入后可独立修改。");
        if let Some(c) = current {
            ui.horizontal(|ui| -> Result<()> {
                let input = ui.add(
                    egui::TextEdit::singleline(&mut self.id)
                        .hint_text(&c.id)
                        .desired_width(120.),
                );
                super::super::assembly::hit(input, "组件资产 ID");
                if button(ui, "保存组件") {
                    let mut asset = fx::snapshot(&app.doc, &c.id)?;
                    let id = self.id.trim();
                    if !id.is_empty() {
                        asset["id"] = id.into();
                    }
                    fx::save(root, &asset)?;
                    self.choices = fx::list(root)?;
                    self.selected = self
                        .choices
                        .iter()
                        .position(|v| asset["id"] == *v)
                        .unwrap_or(0);
                    self.message = format!("已保存 {}", asset["id"]);
                }
                Ok(())
            })
            .inner?;
        }
        if button(ui, "刷新组件库") {
            self.choices = fx::list(root)?;
            self.selected = 0;
            self.message.clear();
        }
        if !self.choices.is_empty() {
            ComboBox::from_id_salt("component_shelf")
                .width(200.)
                .show_index(ui, &mut self.selected, self.choices.len(), |j| {
                    &self.choices[j]
                });
            if button(ui, "装入组件") {
                let asset = fx::load(root, &self.choices[self.selected])?;
                let id = next_id(&app.doc);
                let mut next = app.doc.clone();
                fx::install(&mut next, &id, &asset)?;
                let row = fx::index(&next, &id)?;
                app.doc = next;
                app.running = false;
                self.message = format!("独立装入 {id}");
                return Ok(Some(row));
            }
        } else {
            ui.small("工程组件库为空");
        }
        ui.small(&self.message);
        Ok(None)
    }
}

impl Editor {
    pub(super) fn cancel(&mut self) {
        self.grab = None;
    }
    fn choose(&mut self, row: usize, copy: usize) {
        self.row = row;
        self.copy = copy;
        self.error.clear();
        self.cancel();
    }
    fn options(&mut self, app: &mut Studio, ui: &mut Ui) -> Result<()> {
        let defs = fx::definitions(&app.doc)?;
        self.row = self.row.min(defs.len().saturating_sub(1));
        let layers = options(&app.doc, "emitters");
        ui.horizontal(|ui| {
            ui.label("源层");
            ComboBox::from_id_salt("component_layer")
                .width(170.)
                .show_index(ui, &mut app.selected, layers.len(), |j| &layers[j].1);
        });
        if layers.len() > 1 {
            ui.collapsing("创建时一并收录", |ui| {
                for (k, (id, name)) in layers.iter().enumerate() {
                    if k == app.selected {
                        continue;
                    }
                    let mut picked = self.extra.contains(id);
                    if ui
                        .push_id(id, |ui| ui.checkbox(&mut picked, name))
                        .inner
                        .changed()
                    {
                        if picked {
                            self.extra.insert(id.clone());
                        } else {
                            self.extra.remove(id);
                        }
                    }
                }
            });
        }
        if defs.is_empty() {
            ui.label("先选图层，点上方「从本层创建」。有轨迹和事件时会一起收录。");
        } else {
            if ComboBox::from_id_salt("component_id")
                .width(220.)
                .show_index(ui, &mut self.row, defs.len(), |j| {
                    let c = &defs[j];
                    format!(
                        "{}   ·   {} 层",
                        if c.label.is_empty() { &c.id } else { &c.label },
                        c.layers.len()
                    )
                })
                .changed()
            {
                self.choose(self.row, 0);
                self.layout.count = defs[self.row].instances.len() + 1;
            }
            let c = &defs[self.row];
            let n = c.instances.len();
            self.copy = self.copy.min(n);
            if ComboBox::from_id_salt("component_copy")
                .width(220.)
                .show_index(ui, &mut self.copy, n + 1, |j| {
                    if j == 0 {
                        "源 · 旋转和缩放支点".to_owned()
                    } else {
                        format!("副本 {j}   ·   {}", c.instances[j - 1].id)
                    }
                })
                .changed()
            {
                self.cancel();
            }
            if self.copy == 0 {
                let mut label = c.label.clone();
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut label)
                        .hint_text("组件名称")
                        .char_limit(128)
                        .desired_width(220.),
                );
                if edit.changed() {
                    app.doc["components"][self.row]["label"] = label.into();
                }
                ui.small("支点");
                let mut v = c.pivot;
                if vector(ui, &mut v) {
                    app.doc["components"][self.row]["pivot"] = json!(v);
                }
                ui.small(c.layers.join(" · "));
                ui.small("改源层会同步更新副本。点选视口中的圆点可单独调整副本。");
            } else {
                let k = self.copy - 1;
                let mut copy = c.instances[k].clone();
                let original = serde_json::to_value(&copy)?;
                instance(ui, &mut copy);
                if app.doc["response_clips"].is_array() {
                    parameters(ui, &mut copy, &fx::parameters(&app.doc, &c.id)?);
                }
                let after = serde_json::to_value(&copy)?;
                let row = &mut app.doc["components"][self.row]["instances"][k];
                for (key, value) in after.as_object().unwrap() {
                    if original[key] != *value {
                        row[key] = value.clone();
                    }
                }
                if copy.parameters.is_empty() && !c.instances[k].parameters.is_empty() {
                    row.as_object_mut().unwrap().remove("parameters");
                }
                if copy.adopt.is_some() {
                    ui.small("已关联原有图层。解除关联会回到原布局。");
                } else if !copy.locked && button(ui, "移除副本") {
                    app.doc["components"][self.row]["instances"]
                        .as_array_mut()
                        .unwrap()
                        .remove(k);
                    self.copy = self.copy.saturating_sub(1);
                }
            }
            ui.separator();
            let counts = app.effect.counts;
            ui.colored_label(
                if counts.within_limits() { MINT } else { GOLD },
                format!(
                    "含源 {} 份   ·   峰值 {}   ·   共 {} 点",
                    n + 1,
                    counts.peak,
                    counts.total
                ),
            );
            if let Some(r) = app.effect.cadence_report()
                && !r.warning.is_empty()
            {
                ui.colored_label(GOLD, &r.warning);
            }
            if !counts.within_limits() {
                ui.colored_label(GOLD, "已超出导出限制，请减少阵列份数。");
            }
            ui.collapsing("空间阵列", |ui| -> Result<()> {
                if self.layout.count < n + 1 {
                    ui.colored_label(GOLD, "缩减份数会移除尾部副本，可撤销。");
                }
                if let Some(plan) = self.layout.inspect(ui) {
                    let mut d = app.doc.clone();
                    fx::arrange(&mut d, &c.id, &plan)?;
                    app.doc = d;
                    self.choose(self.row, self.copy.min(self.layout.count - 1));
                }
                Ok(())
            })
            .body_returned
            .transpose()?;
        }
        let library = ui.collapsing("工程组件库", |ui| {
            self.library.panel(ui, app, defs.get(self.row))
        });
        super::super::assembly::hit(library.header_response, "工程组件库");
        if let Some(row) = library.body_returned.transpose()?.flatten() {
            self.choose(row, 0);
            self.layout.count = 3;
            if let Some(index) = app.doc["emitters"].as_array().and_then(|a| {
                a.iter()
                    .position(|v| v["id"] == app.doc["components"][row]["layers"][0])
            }) {
                app.selected = index;
            }
        }
        Ok(())
    }
}

fn parameters(ui: &mut Ui, copy: &mut Instance, knobs: &[fx::Knob]) {
    if knobs.is_empty() {
        return;
    }
    ui.separator();
    ui.label("片段参数");
    ui.small("改数值只影响此副本，恢复默认后继续跟随源。");
    ui.add_enabled_ui(!copy.locked, |ui| {
        for k in knobs {
            ui.push_id(&k.key, |ui| {
                ui.horizontal(|ui| {
                    let saved = copy.parameters.get(&k.key).copied();
                    let mut value = saved.unwrap_or(k.value);
                    ui.add_sized([88., 20.], egui::Label::new(&k.label).truncate())
                        .on_hover_text(format!("{}   ·   默认 {}", k.label, k.value));
                    let edit = ui.add(
                        DragValue::new(&mut value)
                            .speed(((k.max - k.min) / 200.).max(0.0001))
                            .range(k.min..=k.max)
                            .clamp_existing_to_range(false),
                    );
                    let title = if saved.is_some() {
                        "恢复默认"
                    } else {
                        "单独设置"
                    };
                    let hit = super::super::assembly::hit(
                        ui.small_button(title),
                        &format!("{title} {}", k.key),
                    );
                    if hit && saved.is_some() {
                        copy.parameters.remove(&k.key);
                    } else if hit || edit.changed() {
                        copy.parameters.insert(k.key.clone(), value);
                    }
                });
            });
        }
    });
}

fn instance(ui: &mut Ui, q: &mut Instance) {
    ui.horizontal(|ui| {
        ui.checkbox(&mut q.locked, "锁定");
        ui.add_enabled_ui(!q.locked, |ui| ui.checkbox(&mut q.enabled, "显示"));
    });
    ui.add_enabled_ui(!q.locked, |ui| {
        vector(ui, &mut q.offset);
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut q.yaw)
                    .speed(0.5)
                    .range(-3600.0..=3600.)
                    .prefix("转角 ")
                    .suffix("°"),
            );
            ui.add(
                DragValue::new(&mut q.scale)
                    .speed(0.01)
                    .range(0.01..=64.)
                    .prefix("缩放 "),
            );
        });
        ui.horizontal(|ui| {
            for (color, tag) in q.tint.iter_mut().zip(["红", "绿", "蓝"]) {
                ui.add(
                    DragValue::new(color)
                        .speed(0.01)
                        .range(0.0..=4.)
                        .prefix(tag),
                );
            }
        });
        if ui.small_button("恢复源色").clicked() {
            q.tint = [1.; 3];
        }
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut q.delay)
                    .range(-72000..=72000)
                    .prefix("延时 ")
                    .suffix(" 刻"),
            );
            ui.add(
                DragValue::new(&mut q.strength)
                    .speed(0.01)
                    .range(0.0..=4.)
                    .prefix("强度 "),
            );
        });
        ui.small("延时和强度只影响共享调制。");
    });
}

impl Studio {
    pub(in crate::studio) fn focus_component(&mut self) {
        self.open_ride();
        self.ride.events = false;
        self.ride.signal.open = false;
        self.ride.page = Page::Component;
        let n = self.doc["components"][0]["instances"]
            .as_array()
            .map_or(0, Vec::len);
        self.ride.component.extra.clear();
        self.ride.component.choose(0, n.min(1));
        self.ride.component.layout.count = if n == 0 { 3 } else { n + 1 };
        self.message = "组件   ·   拖动副本，Ctrl 调高，Shift 吸附，Esc 取消".into();
    }
    pub(super) fn component_inspector(&mut self, ui: &mut Ui) {
        let mut e = std::mem::take(&mut self.ride.component);
        if let Err(err) = e.options(self, ui) {
            e.error = format!("{err:#}");
        }
        if !e.error.is_empty() {
            ui.colored_label(GOLD, &e.error);
        }
        self.ride.component = e;
    }
    pub(super) fn component_ribbon(&mut self, ui: &mut Ui) {
        super::super::ribbon::group(ui, "组件与副本", |ui| {
            let mut action = None;
            for name in ["从本层创建", "关联复制", "单独染色", "解除关联"] {
                if button(ui, name) {
                    action = Some(name);
                }
            }
            if let Some(name) = action {
                match self.component_action(name) {
                    Ok((doc, row, copy)) => {
                        if self.commit_component(doc) {
                            self.ride.component.choose(row, copy);
                            self.ride.component.extra.clear();
                            let n = self.doc["components"][row]["instances"]
                                .as_array()
                                .map_or(0, Vec::len);
                            self.ride.component.layout.count = if n == 0 { 3 } else { n + 1 };
                        }
                    }
                    Err(e) => self.ride.component.error = format!("{e:#}"),
                }
            }
        });
    }
    fn component_action(&self, name: &str) -> Result<(Value, usize, usize)> {
        let mut d = self.doc.clone();
        let all = fx::definitions(&d)?;
        if name == "从本层创建" {
            let layer = d["emitters"][self.selected]["id"]
                .as_str()
                .context("请选择图层")?
                .to_owned();
            ensure!(layer != "empty_canvas", "请先绘制图案");
            let id = next_id(&d);
            let mut selected = vec![layer.clone()];
            selected.extend(
                self.ride
                    .component
                    .extra
                    .iter()
                    .filter(|id| **id != layer)
                    .cloned(),
            );
            let mut pivot = [0.; 3];
            let mut n = 0.;
            for site in self
                .effect
                .frame(self.tick)?
                .into_iter()
                .filter(|p| p.emitter == layer)
            {
                n += 1.;
                for (a, b) in pivot.iter_mut().zip(site.position) {
                    *a += (b - *a) / n;
                }
            }
            fx::capture(&mut d, &id, &selected, pivot)?;
            return Ok((d, all.len(), 0));
        }
        let index = self.ride.component.row;
        let c = all.get(index).context("请先从图层创建组件")?;
        let mut copy = self.ride.component.copy;
        let row = &mut d["components"][index];
        match name {
            "关联复制" => {
                ensure!(c.instances.len() < 31, "每组最多 32 份，含源");
                let id = (1..)
                    .map(|k| format!("{}_{k}", c.id))
                    .find(|id| !c.instances.iter().any(|v| v.id == *id))
                    .unwrap();
                copy = c.instances.len() + 1;
                if row["instances"].is_null() {
                    row["instances"] = json!([]);
                }
                row["instances"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id":id,"offset":[1.6*copy as f64,0.,0.]}));
            }
            "单独染色" => {
                ensure!(copy > 0, "请选择要染色的副本");
                let q = c.instances.get(copy - 1).context("请选择副本")?;
                ensure!(!q.locked, "请先解锁副本");
                row["instances"][copy - 1]["tint"] = if q.tint == [1., 0.48, 0.23] {
                    json!([0.38, 0.9, 1.])
                } else {
                    json!([1., 0.48, 0.23])
                };
            }
            _ => {
                ensure!(
                    c.instances.iter().all(|i| i.adopt.is_some() && !i.locked),
                    "请先移除生成的副本、解锁，再解除关联"
                );
                d["components"].as_array_mut().unwrap().remove(index);
                if all.len() == 1 {
                    d.as_object_mut().unwrap().remove("components");
                }
                return Ok((d, 0, 0));
            }
        }
        Ok((d, index, copy))
    }
    fn commit_component(&mut self, doc: Value) -> bool {
        self.doc = doc;
        match self.validate_edit() {
            Ok(Some(old)) => {
                self.running = false;
                self.remember(old);
                self.message = format!(
                    "已更新组件   ·   峰值 {}   ·   Ctrl+Z 撤销",
                    self.effect.counts.peak
                );
                true
            }
            Ok(None) => false,
            Err(()) => {
                self.ride.component.error = self.message.clone();
                false
            }
        }
    }
}

fn pin(c: &Definition, index: usize) -> Option<Point> {
    if index == 0 {
        return Some(c.pivot);
    }
    let q = c.instances.get(index - 1)?;
    let p = q.pivot.unwrap_or(c.pivot);
    Some(std::array::from_fn(|k| p[k] + q.offset[k]))
}
fn project(c: Camera, r: Rect, p: Point) -> (Pos2, f32) {
    c.project(r, p.map(|x| x as f32))
}
impl Grab {
    fn update(&mut self, pos: Pos2, snap: bool) {
        let (_, scale) = project(self.camera, self.rect, self.origin);
        let movement = (pos - self.start) / scale.max(0.001);
        let (s, c) = self.camera.yaw.sin_cos();
        let (u, v) = self.camera.pitch.sin_cos();
        let (x, y, z) = if self.vertical {
            (0., -movement.y / v.abs().max(0.2), 0.)
        } else {
            // Clamp the inverse at grazing angles, where depth is ill-conditioned.
            let depth = movement.y / u.abs().max(0.22).copysign(u);
            (movement.x * c + depth * s, 0., -movement.x * s + depth * c)
        };
        self.delta = [x, y, z].map(f64::from);
        if snap {
            for (d, p) in self.delta.iter_mut().zip(self.origin) {
                if *d != 0. {
                    *d = ((*d + p) * 16.).round() / 16. - p;
                }
            }
        }
    }
    fn point(&self) -> Point {
        std::array::from_fn(|i| self.origin[i] + self.delta[i])
    }
}
impl Studio {
    pub(super) fn component_input(&mut self, ui: &Ui, r: &egui::Response) {
        let camera = self.physics_camera();
        let (press, down, release, pos, mods, cancel) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.modifiers,
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let e = &mut self.ride.component;
        if cancel
            || e.grab.as_ref().is_some_and(|g| {
                g.rect != r.rect || g.source != self.snapshot || (!down && !release)
            })
        {
            e.cancel();
            return;
        }
        if press
            && r.contains_pointer()
            && !mods.alt
            && let Some(p) = pos
            && let Ok(defs) = fx::definitions(&self.doc)
            && let Some(c) = defs.get(e.row)
            && let Some((index, origin, _)) = (0..=c.instances.len())
                .map(|j| {
                    let a = pin(c, j).unwrap();
                    (j, a, project(camera, r.rect, a).0.distance(p))
                })
                .filter(|(_, _, d)| *d < 13.)
                .min_by(|a, b| a.2.total_cmp(&b.2))
        {
            e.choose(e.row, index);
            if index > 0 && !c.instances[index - 1].locked {
                self.running = false;
                e.grab = Some(Grab {
                    source: self.snapshot.clone(),
                    index,
                    rect: r.rect,
                    camera,
                    start: p,
                    origin,
                    delta: [0.; 3],
                    vertical: mods.ctrl,
                });
            }
        }
        let Some(g) = e.grab.as_mut() else {
            self.camera.navigate(r, self.invert_x);
            return;
        };
        if let Some(p) = pos {
            g.update(p, mods.shift);
        }
        if release
            && let Some(g) = e.grab.take()
            && pos.is_some()
            && g.delta != [0.; 3]
        {
            let mut next = self.doc.clone();
            let row = &mut next["components"][e.row]["instances"][g.index - 1];
            let mut v: Point = serde_json::from_value(row["offset"].clone()).unwrap_or_default();
            for (k, d) in v.iter_mut().zip(g.delta) {
                *k += d;
            }
            row["offset"] = json!(v);
            self.commit_component(next);
        }
    }
    pub(super) fn component_overlay(&self, ui: &Ui, r: &egui::Response, camera: Camera) {
        let e = &self.ride.component;
        let Ok(defs) = fx::definitions(&self.doc) else {
            return;
        };
        let Some(c) = defs.get(e.row) else { return };
        let painter = ui.painter_at(r.rect);
        let anchor = project(camera, r.rect, c.pivot).0;
        for (i, q) in c.instances.iter().enumerate() {
            let p = if let Some(g) = &e.grab
                && g.index == i + 1
            {
                g.point()
            } else {
                pin(c, i + 1).unwrap()
            };
            let center = project(camera, r.rect, p).0;
            let active = e.copy == i + 1;
            let tint = if q.locked || !q.enabled {
                DIM
            } else if active {
                GOLD
            } else {
                MINT
            };
            painter.line_segment([anchor, center], (1., tint.gamma_multiply(0.48)));
            painter.circle_filled(center, 4., tint);
            painter.circle_stroke(center, if active { 9. } else { 7. }, (1.5, tint));
            let label = if q.locked {
                format!("{} · 锁", q.id)
            } else {
                q.id.clone()
            };
            painter.text(
                center + vec2(10., -12.),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.),
                tint,
            );
        }
        painter.rect_filled(
            Rect::from_center_size(anchor, vec2(10., 10.)),
            1.,
            Color32::WHITE,
        );
        painter.text(
            anchor + vec2(-10., -10.),
            Align2::RIGHT_CENTER,
            "源",
            FontId::proportional(13.),
            Color32::WHITE,
        );
        painter.text(
            r.rect.left_top() + vec2(16., 46.),
            Align2::LEFT_TOP,
            "拖动副本  ·  Ctrl 调高  ·  Shift 吸附  ·  Esc 取消",
            FontId::proportional(13.),
            MINT,
        );
    }
}
