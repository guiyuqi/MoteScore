//! Spatial contacts. The saved rules belong to the artwork. Selection, camera
//! and uncommitted drags are per viewport and never enter the exported pack.
use super::{
    DIM, MINT, Studio, Tab,
    assembly::{button, hit},
};
use eframe::egui::{self, Color32, DragValue, Rect, Ui};
use mcfx::effect::contact::{Program, Report, Response, Rule, Shape, Style, Surface, Trigger};
use serde_json::{Value, json};
mod design;
mod independent;
mod viewport;
type V = [f64; 3];
#[derive(Default)]
pub(super) struct Panel {
    pub open: bool,
    pub page: usize,
    pub hide_surfaces: bool,
    surface: usize,
    rule: usize,
    pick: Option<(String, usize)>,
    draft: Option<Program>,
    cancelled: bool,
    drag: Option<viewport::Drag>,
    physics: independent::Inspector,
    design: design::Editor,
}
fn read(doc: &Value) -> Program {
    doc.get("contacts")
        .and_then(|s| serde_json::from_value(s.clone()).ok())
        .unwrap_or_default()
}
fn menu<T: Clone + PartialEq>(ui: &mut Ui, label: &str, v: &mut T, choices: &[(T, &str)]) {
    ui.horizontal(|ui| {
        ui.label(label);
        let text = choices
            .iter()
            .find(|(k, _)| k == v)
            .map_or("请选择", |x| x.1);
        let menu = egui::ComboBox::from_id_salt(label)
            .width(134.)
            .selected_text(text)
            .show_ui(ui, |ui| {
                for (k, s) in choices {
                    hit(ui.selectable_value(v, k.clone(), *s), s);
                }
            });
        hit(menu.response, label);
    });
}
fn field(ui: &mut Ui, name: &str, value: &mut f64, min: f64, max: f64) {
    ui.horizontal(|ui| {
        ui.label(name);
        hit(
            ui.add(
                DragValue::new(value)
                    .range(min..=max)
                    .speed(0.01)
                    .max_decimals(4),
            ),
            name,
        );
    });
}
fn vector(ui: &mut Ui, name: &str, value: &mut V, min: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        for (i, x) in value.iter_mut().enumerate() {
            hit(
                ui.add(
                    DragValue::new(x)
                        .speed(0.01)
                        .range(min..=10000.)
                        .max_decimals(4),
                ),
                &format!("{name}{i}"),
            );
        }
    });
}
fn fresh(p: &Program, at: V) -> Surface {
    let id = (1..)
        .map(|i| format!("surface{i}"))
        .find(|id| !p.surfaces.iter().any(|s| s.id == *id))
        .unwrap();
    Surface {
        id,
        center: at,
        ..Surface::default()
    }
}
fn labels(doc: &Value) -> Vec<(String, &str)> {
    doc["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["enabled"] != false)
        .map(|l| {
            (
                l["id"].as_str().unwrap().to_string(),
                l["label"]
                    .as_str()
                    .unwrap_or_else(|| l["id"].as_str().unwrap()),
            )
        })
        .collect()
}
fn shape(s: Shape) -> &'static str {
    match s {
        Shape::Plane => "平面",
        Shape::Panel => "有限平面",
        Shape::Sphere => "球体",
        Shape::Box => "长方体",
        Shape::Cylinder => "圆柱",
        Shape::Curve => "弧面",
        Shape::Terrain => "场地",
    }
}
impl Panel {
    fn geometry_panel(
        &mut self,
        ui: &mut Ui,
        doc: &Value,
        p: &mut Program,
        effect: &mcfx::effect::Effect,
        tick: u32,
    ) {
        let Some(s) = p.surfaces.get_mut(self.surface) else {
            ui.small("拖入 .terrain.json 可添加实机场地。");
            return;
        };
        ui.small("金点移动，蓝点调法线或范围。Shift 拖动吸附。");
        let mut shapes = vec![
            Shape::Plane,
            Shape::Panel,
            Shape::Sphere,
            Shape::Box,
            Shape::Cylinder,
            Shape::Curve,
        ];
        if !s.boxes.is_empty() && s.design.is_none() {
            shapes.push(Shape::Terrain)
        }
        menu(
            ui,
            "形状",
            &mut s.shape,
            &shapes
                .into_iter()
                .map(|s| (s, shape(s)))
                .collect::<Vec<_>>(),
        );
        if self.page == independent::SURFACE || p.simulation.is_some() {
            independent::material_menu(ui, s);
        }
        vector(
            ui,
            if s.bind.is_some() { "偏移" } else { "位置" },
            &mut s.center,
            -10000.,
        );
        match s.shape {
            Shape::Plane | Shape::Panel => {
                vector(ui, "法线", &mut s.normal, -10000.);
                ui.horizontal(|ui| {
                    for (axis, title) in ["朝 X", "朝 Y", "朝 Z"].into_iter().enumerate() {
                        if ui.small_button(title).clicked() {
                            s.normal = [0.; 3];
                            s.normal[axis] = 1.;
                        }
                    }
                    if ui.small_button("反转").clicked() {
                        s.normal = s.normal.map(|v| -v);
                    }
                });
                if s.shape == Shape::Panel || s.design.is_some() {
                    field(ui, "半宽", &mut s.half[0], 0.001, 10000.);
                    field(ui, "半长", &mut s.half[2], 0.001, 10000.);
                    ui.small(if s.shape == Shape::Panel {
                        "绿点调半宽与半长，滑出边沿后可继续下落。"
                    } else {
                        "半宽与半长只限制绘制范围。物理判定延伸至整个平面。"
                    });
                } else {
                    ui.small("法线朝外，另一侧视为内部。");
                }
            }
            Shape::Box => vector(ui, "半长", &mut s.half, 0.001),
            Shape::Terrain => {
                ui.label(format!("{} 个实体区域", s.boxes.len()));
            }
            shape => {
                field(
                    ui,
                    if shape == Shape::Curve {
                        "弧面系数半径"
                    } else {
                        "半径"
                    },
                    &mut s.radius,
                    0.001,
                    10000.,
                );
                if shape == Shape::Cylinder {
                    field(ui, "半高", &mut s.half[1], 0.001, 10000.);
                } else if shape == Shape::Curve && s.design.is_some() {
                    field(ui, "绘制半宽", &mut s.half[0], 0.001, 10000.);
                    field(ui, "绘制半长", &mut s.half[2], 0.001, 10000.);
                    ui.small("弧面判定延伸到绘制范围之外。");
                }
            }
        }
        if self.page == independent::SURFACE {
            self.physics.response_panel(ui, &mut p.simulation, s);
        }
        design::binding(ui, doc, s, &p.rules, effect, tick);
        let used = p.rules.iter().filter(|r| r.surface == s.id).count()
            + p.simulation
                .iter()
                .flat_map(|sim| &sim.emitters)
                .flat_map(|e| &e.events)
                .filter(|b| b.surface == s.id)
                .count();
        ui.separator();
        if used > 0 {
            ui.small(format!(
                "有 {used} 条接触或图案规则。先改绑或删除规则，再移除交互面。"
            ));
        }
        if ui
            .add_enabled(used == 0, egui::Button::new("删除交互面"))
            .clicked()
        {
            if let Some(sim) = &mut p.simulation {
                for e in &mut sim.emitters {
                    e.overrides.retain(|o| o.surface != s.id);
                }
            }
            p.surfaces.remove(self.surface);
        }
    }
    fn rule_panel(
        &mut self,
        ui: &mut Ui,
        doc: &Value,
        p: &mut Program,
        tick: u32,
        duration: u32,
        selected: usize,
    ) {
        if p.surfaces.is_empty() {
            if button(ui, "先添加交互面") {
                self.page = 0
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for i in 0..p.rules.len() {
                ui.selectable_value(&mut self.rule, i, format!("{:02}", i + 1));
            }
        });
        let (src, point) = self.pick.as_ref().map_or_else(
            || {
                (
                    doc["emitters"][selected]["id"]
                        .as_str()
                        .unwrap()
                        .to_string(),
                    None,
                )
            },
            |(id, i)| (id.clone(), Some(*i)),
        );
        ui.small(match point {
            Some(i) => format!("已拾取 {src} · 点 {i}"),
            None => "点选视口中的造型点，或直接选用整层。".into(),
        });
        ui.horizontal_wrapped(|ui| {
            if p.rules.len() < 64 && button(ui, "添加规则") {
                self.rule = p.rules.len();
                p.rules.push(Rule {
                    source: src.clone(),
                    point,
                    surface: p.surfaces[self.surface].id.clone(),
                    ..Default::default()
                });
            }
            if self.rule < p.rules.len() && button(ui, "使用拾取点") {
                let r = &mut p.rules[self.rule];
                r.source = src;
                r.point = point;
            }
            if p.rules.len() < 64 && self.rule < p.rules.len() && button(ui, "复制规则") {
                let mut copy = p.rules[self.rule].clone();
                copy.response = Response::Pass;
                p.rules.push(copy);
                self.rule = p.rules.len() - 1;
            }
        });
        let Some(r) = p.rules.get_mut(self.rule) else {
            return;
        };
        let layers = labels(doc);
        let src = r.source.clone();
        ui.separator();
        menu(ui, "检测层", &mut r.source, &layers);
        if src != r.source {
            r.point = None
        }
        ui.horizontal(|ui| {
            let mut all = r.point.is_none();
            if ui.checkbox(&mut all, "首份全部点").changed() {
                r.point = (!all).then_some(0)
            }
            if let Some(i) = &mut r.point {
                ui.add(DragValue::new(i).prefix("点号 ").range(0..=16383));
            }
        });
        let names: Vec<_> = p
            .surfaces
            .iter()
            .enumerate()
            .map(|(i, s)| format!("{} · {}", i + 1, shape(s.shape)))
            .collect();
        menu(
            ui,
            "交互面",
            &mut r.surface,
            &p.surfaces
                .iter()
                .zip(&names)
                .map(|(s, n)| (s.id.clone(), n.as_str()))
                .collect::<Vec<_>>(),
        );
        menu(
            ui,
            "条件",
            &mut r.on,
            &[
                (Trigger::Touch, "进入 / 接触"),
                (Trigger::Stay, "持续接触"),
                (Trigger::Exit, "离开"),
                (Trigger::Cross, "双向穿过"),
                (Trigger::Near, "靠近边界"),
                (Trigger::Closest, "掠过中心"),
            ],
        );
        if matches!(r.on, Trigger::Near | Trigger::Closest) {
            field(ui, "距离", &mut r.near, 0., 100.)
        }
        ui.horizontal_wrapped(|ui| {
            let mut end = r.end.unwrap_or(duration);
            ui.add(
                DragValue::new(&mut r.start)
                    .prefix("起 ")
                    .range(0..=end - 1),
            );
            if ui
                .add(
                    DragValue::new(&mut end)
                        .prefix("止 ")
                        .range(r.start + 1..=duration),
                )
                .changed()
            {
                r.end = Some(end)
            }
            ui.add(
                DragValue::new(&mut r.cooldown)
                    .prefix("冷却 ")
                    .range(0..=72000),
            );
        });
        ui.horizontal(|ui| {
            if ui.small_button("从此刻").clicked() {
                r.start = tick.min(r.end.unwrap_or(duration) - 1)
            }
            if ui.small_button("到此刻").clicked() {
                r.end = Some((tick + 1).max(r.start + 1))
            }
        });
        menu(
            ui,
            "响应",
            &mut r.response,
            &[
                (Response::Pass, "沿原轨迹"),
                (Response::Bounce, "反弹"),
                (Response::Slide, "滑动"),
                (Response::Stick, "吸附"),
                (Response::Vanish, "消散"),
                (Response::Tint, "染色"),
            ],
        );
        if matches!(r.response, Response::Bounce | Response::Slide) {
            field(ui, "重力", &mut r.gravity, 0., 10.);
            field(ui, "摩擦", &mut r.friction, 0., 1.);
            if r.response == Response::Bounce {
                field(ui, "弹性", &mut r.restitution, 0., 1.);
                ui.add(
                    DragValue::new(&mut r.bounces)
                        .prefix("最多反弹 ")
                        .range(0..=16),
                );
            }
        }
        ui.separator();
        let mut options = vec![(None, "内置效果")];
        options.extend(
            layers
                .into_iter()
                .filter(|(id, _)| id != &r.source)
                .map(|(id, n)| (Some(id), n)),
        );
        menu(ui, "复用图层", &mut r.template, &options);
        if r.template.is_none() {
            menu(
                ui,
                "效果",
                &mut r.style,
                &[
                    (Style::Ripple, "涟漪"),
                    (Style::Splash, "水花"),
                    (Style::Spark, "飞溅"),
                    (Style::Flash, "闪光"),
                    (Style::None, "仅响应"),
                ],
            );
            if r.style != Style::None {
                ui.horizontal(|ui| {
                    ui.add(DragValue::new(&mut r.count).prefix("数量 ").range(1..=128));
                    ui.add(DragValue::new(&mut r.life).prefix("寿命 ").range(1..=1200));
                });
                field(ui, "范围", &mut r.radius, 0.001, 256.);
                field(ui, "颗粒", &mut r.scale, 0.01, 4.);
                if r.style == Style::Splash {
                    ui.checkbox(&mut r.secondary, "水珠回落激起二次涟漪");
                }
            }
        } else {
            ui.small("作为模板的图层从首刻开始重放。原来时间轴上的独立输出会隐藏。");
        }
        if r.response == Response::Tint || r.template.is_none() {
            let mut c = r.color.map(|x| x as f32);
            ui.horizontal(|ui| {
                ui.label("颜色");
                if ui.color_edit_button_rgb(&mut c).changed() {
                    r.color = c.map(f64::from)
                }
            });
        }
        if r.template.is_some() || r.style != Style::None {
            ui.add(
                DragValue::new(&mut r.delay)
                    .prefix("延迟 ")
                    .range(0..=72000),
            );
            field(ui, "速度联动", &mut r.gain, 0., 1.);
            field(ui, "速度继承", &mut r.inherit, 0., 1.);
        }
        if button(ui, "删除规则") {
            p.rules.remove(self.rule);
        }
    }
}
fn analysis(ui: &mut Ui, p: &mut Program, report: Option<&Report>, tick: u32) -> Option<u32> {
    ui.heading("接触预算");
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut p.budget)
                .prefix("每刻点数 ")
                .range(0..=16384),
        );
        ui.add(
            DragValue::new(&mut p.per_tick)
                .prefix("每刻事件 ")
                .range(1..=256),
        );
        ui.add(
            DragValue::new(&mut p.max_events)
                .prefix("事件总数 ")
                .range(1..=4096),
        );
    });
    field(ui, "合并距离", &mut p.merge, 0., 64.);
    ui.small("点数为 0 时不额外限制。保留原图层，剩余额度分配给接触特效。");
    ui.separator();
    let r = report?;
    let mut jump = None;
    let first = r.hits.first().map(|h| h.tick);
    ui.colored_label(
        MINT,
        format!("{} 次检测  ·  {} 次接触", r.tests, r.hits.len()),
    );
    ui.label(format!(
        "合并 {}   限流 {}   二次涟漪 {}",
        r.merged, r.limited, r.secondary
    ));
    ui.label(format!("新增 {} 点   省略 {} 点", r.emitted, r.dropped));
    if r.over_budget > 0 || r.clipped > 0 {
        ui.colored_label(
            Color32::GOLD,
            format!("原图层超额 {} 刻，片尾截断 {} 点", r.over_budget, r.clipped),
        );
    }
    if first.is_none() {
        ui.small("没有接触。检查检测层、点号、检测区间和交互面位置。");
    }
    let previous = r.hits.iter().rev().find(|h| h.tick < tick);
    let next = r.hits.iter().find(|h| h.tick > tick);
    ui.horizontal(|ui| {
        for (label, t) in [
            ("首次", first),
            ("上一次", previous.map(|h| h.tick)),
            ("下一次", next.map(|h| h.tick)),
        ] {
            if hit(ui.add_enabled(t.is_some(), egui::Button::new(label)), label) {
                jump = t
            }
        }
    });
    ui.small("点击时间轴的标记查看接触点、法线与速度。");
    let at = r.hits.partition_point(|h| h.tick < tick);
    for h in r.hits.iter().skip(at).take(8) {
        ui.separator();
        let state = if h.accepted {
            "通过"
        } else {
            "合并 / 限流"
        };
        if ui
            .selectable_label(
                h.tick == tick,
                format!(
                    "{}t  ·  规则 {}  ·  点 {}   {state}",
                    h.tick,
                    h.rule + 1,
                    h.point
                ),
            )
            .clicked()
        {
            jump = Some(h.tick)
        }
        if h.tick == tick {
            let [x, y, z] = h.position;
            ui.monospace(format!("({x:.3}, {y:.3}, {z:.3})"));
            ui.small(format!(
                "刻内 {:.1}%   法向速度 {:.4} 格/刻",
                h.fraction * 100.,
                h.strength
            ));
        }
    }
    jump
}
impl Studio {
    pub(super) fn contact_open(&self) -> bool {
        self.tab == Tab::View && self.contact.open
    }
    pub(super) fn toggle_contact(&mut self) {
        self.focus.open = false;
        self.contact = Panel {
            open: !self.contact.open || self.independent_open(),
            surface: self.contact.surface,
            ..Default::default()
        };
        if self.contact.open {
            self.running = false;
            self.tools.load = false;
            self.tools.layers = false;
            self.editor.observe = true;
            self.message =
                "拖动金点移动交互面，蓝点调整方向或范围。点选轨迹后在「规则」绑定。".into();
        }
    }
    pub(super) fn terrain_drop(&mut self, data: &[u8]) {
        let parsed = match mcfx::observer::Terrain::parse(data) {
            Ok(t) if !t.boxes.is_empty() => t,
            Ok(_) => {
                self.message = "场地快照没有实体方块".into();
                return;
            }
            Err(e) => {
                self.message = format!("场地快照无法读取  {e:#}");
                return;
            }
        };
        self.tab = Tab::View;
        if self.independent_open() {
            self.contact.page = independent::SURFACE;
        } else {
            self.contact.open = false;
            self.toggle_contact();
        }
        let mut p = read(&self.doc);
        self.contact.surface = p.surfaces.len();
        let mut s = fresh(&p, [0.; 3]);
        s.shape = Shape::Terrain;
        s.boxes = parsed.boxes;
        p.surfaces.push(s);
        self.doc["contacts"] = json!(p);
        self.finish_edit();
    }
    pub(super) fn contact_header(&mut self, ui: &mut Ui) {
        if self.independent_open() {
            self.physics_header(ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.colored_label(MINT, "空间交互");
            for (i, label) in ["交互面", "规则", "分析"].iter().enumerate() {
                hit(
                    ui.selectable_value(&mut self.contact.page, i, *label),
                    label,
                );
            }
        });
    }
    pub(super) fn contact_inspect(&mut self, ui: &mut Ui, duration: u32) {
        let base = read(&self.doc);
        let mut p = self.contact.draft.take().unwrap_or_else(|| base.clone());
        self.contact.rule = self.contact.rule.min(p.rules.len().saturating_sub(1));
        self.contact.surface = self.contact.surface.min(p.surfaces.len().saturating_sub(1));
        match self.contact.page {
            0 | independent::SURFACE => self.surface_panel(ui, &mut p, duration),
            1 => self
                .contact
                .rule_panel(ui, &self.doc, &mut p, self.tick, duration, self.selected),
            2 => {
                if let Some(t) = analysis(ui, &mut p, self.effect.contact_report(), self.tick) {
                    self.jump(t)
                }
            }
            _ => self.physics_inspect(ui, &mut p, duration),
        }
        if let Some(r) = self.effect.contact_report()
            && self.contact.page < 2
        {
            ui.separator();
            let count = r.hits.iter().filter(|h| h.tick == self.tick).count();
            ui.colored_label(
                if r.over_budget > 0 || r.limited > 0 {
                    Color32::GOLD
                } else {
                    DIM
                },
                format!(
                    "本刻 {count} 次接触   ·   全程 {} 次   ·   超额 {} 刻",
                    r.hits.len(),
                    r.over_budget
                ),
            );
        }
        let down = ui.input(|i| i.pointer.primary_down());
        if ui.input(|i| i.key_pressed(egui::Key::Escape) || !i.focused) {
            self.contact.cancelled = true
        }
        if self.contact.cancelled {
            self.contact.cancelled = down;
            return;
        }
        if p != base {
            if down {
                self.contact.draft = Some(p);
                ui.small("松开计算，Esc 取消");
            } else {
                if p == Program::default() {
                    self.doc.as_object_mut().unwrap().remove("contacts");
                } else if !self.patch_spatial_panel(&p) {
                    self.doc["contacts"] = json!(p);
                }
                self.running = false;
            }
        }
    }
    pub(super) fn contact_timeline(&mut self, ui: &Ui, rect: Rect, response: &egui::Response) {
        if self.design_motion_open() {
            self.design_timeline(ui, rect, response);
            return;
        }
        if self.independent_open() {
            self.physics_timeline(ui, rect, response);
            return;
        }
        let view = self.tools.view;
        let paint = ui.painter_at(rect);
        let x = |t| view.x(t, rect.left(), rect.width());
        let mut events = std::collections::BTreeMap::<u32, (usize, bool)>::new();
        if let Some(report) = self.effect.contact_report() {
            for h in &report.hits {
                if view.contains(h.tick) {
                    let entry = events.entry(h.tick).or_default();
                    entry.0 += 1;
                    entry.1 |= h.accepted;
                }
            }
        }
        let peak = events.values().map(|v| v.0).max().unwrap_or(1) as f32;
        for (&t, &(n, ok)) in &events {
            let base = rect.bottom() - 6.;
            let y = base - 7. - n as f32 / peak * (rect.height() - 36.).max(0.);
            let c = if ok { Color32::GOLD } else { DIM };
            paint.vline(x(t), y..=base, (2., c));
            paint.circle_filled(egui::pos2(x(t), y), 3., c);
        }
        if (response.clicked() || response.dragged())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let t = view.time(pos.x, rect.left(), rect.width());
            let closest = events
                .keys()
                .min_by(|a, b| (x(**a) - pos.x).abs().total_cmp(&(x(**b) - pos.x).abs()))
                .copied();
            let target = closest
                .filter(|&t| response.clicked() && (x(t) - pos.x).abs() < 6.)
                .unwrap_or(t);
            self.jump(target);
            if events.contains_key(&target) && response.clicked() {
                self.contact.page = 2;
            }
        }
        if view.contains(self.tick) {
            paint.vline(x(self.tick), rect.y_range(), (1.4, MINT));
        }
    }
}
pub(super) fn prune(doc: &mut Value) {
    if doc.get("contacts").is_none() {
        return;
    }
    let ids: Vec<_> = labels(doc).into_iter().map(|(id, _)| id).collect();
    let mut p = read(doc);
    p.rules
        .retain(|r| ids.contains(&r.source) && r.template.as_ref().is_none_or(|t| ids.contains(t)));
    if let Some(sim) = &mut p.simulation {
        sim.emitters.retain(|e| ids.contains(&e.source));
        if sim.emitters.is_empty() {
            p.simulation = None;
        }
    }
    for s in &mut p.surfaces {
        if s.bind.as_ref().is_some_and(|n| !ids.contains(n)) {
            s.bind = None;
            s.anchor = None;
            if let Some(d) = &mut s.design {
                d.orient = false;
            }
        }
        if let Some(d) = &mut s.design
            && !ids.contains(&d.source)
        {
            if let Some(source) = ids
                .iter()
                .find(|id| !p.rules.iter().any(|r| r.template.as_ref() == Some(*id)))
            {
                d.source = source.clone();
                d.replace = false;
            } else {
                s.design = None;
            }
        }
    }
    doc["contacts"] = json!(p);
}
