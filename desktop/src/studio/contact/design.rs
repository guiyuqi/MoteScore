//! Surface editing uses the same rest shape, pose and baked contacts as export.
use super::*;
use mcfx::effect::contact::surface::{Design, Key, Mode, Stats};

mod timeline;
pub(super) use timeline::put;
#[derive(Default, PartialEq, Eq, Clone, Copy, Hash)]
pub(super) enum Page {
    #[default]
    Geometry,
    Look,
    Motion,
    Check,
}
#[derive(Default)]
pub(super) struct Editor {
    pub page: Page,
    pub retime: Option<u32>,
}
pub(super) fn binding(
    ui: &mut Ui,
    doc: &Value,
    s: &mut Surface,
    rules: &[Rule],
    effect: &mcfx::effect::Effect,
    tick: u32,
) {
    let mut options = vec![(None, "固定")];
    options.extend(
        labels(doc)
            .into_iter()
            .filter(|(id, _)| !rules.iter().any(|r| r.template.as_ref() == Some(id)))
            .map(|(id, title)| (Some(id), title)),
    );
    let prev = s.bind.clone();
    let initial = effect.surface_pose_for(s, tick);
    if s.design.is_some() {
        ui.small("Shift 点击造型点可绑定，并保留此刻的中心位置。");
    }
    menu(ui, "跟随", &mut s.bind, &options);
    if s.bind.is_some() && button(ui, "解除跟随") {
        s.bind = None;
    }
    if prev != s.bind {
        if s.bind.is_none()
            && let Some(d) = &mut s.design
        {
            d.orient = false;
        }
        s.anchor = None;
        if s.bind.is_none()
            && let Some(before) = initial
            && let Some(after) = effect.surface_pose_for(s, tick)
        {
            s.center = std::array::from_fn(|i| s.center[i] + (before.center[i] - after.center[i]));
        }
    }
    if s.bind.is_some() {
        let mut point = s.anchor.is_some();
        if hit(ui.checkbox(&mut point, "跟随单个造型点"), "跟随单个造型点") {
            s.anchor = point.then_some(0)
        }
        if let Some(i) = &mut s.anchor {
            ui.add(DragValue::new(i).prefix("点号 ").range(0..=16383));
        }
    }

    if s.bind.is_some()
        && let Some(d) = &mut s.design
    {
        hit(ui.checkbox(&mut d.orient, "跟随图层朝向"), "跟随图层朝向");
    }
}

fn duplicate(p: &mut Program, slot: usize) -> Option<usize> {
    if p.surfaces.len() >= 32 {
        return None;
    }
    let original = p.surfaces.get(slot)?;
    let mut copy = original.clone();
    copy.id = fresh(p, [0.; 3]).id;
    copy.center[0] = (copy.center[0] + 0.5).min(10000.);
    if let Some(sim) = &mut p.simulation {
        for e in &mut sim.emitters {
            if let Some(o) = e.overrides.iter().find(|o| o.surface == original.id) {
                let mut response = o.clone();
                response.surface = copy.id.clone();
                e.overrides.push(response);
            }
        }
    }
    p.surfaces.push(copy);
    Some(p.surfaces.len() - 1)
}

fn colors(ui: &mut Ui, d: &mut Design) {
    ui.horizontal_wrapped(|ui| {
        for (title, v) in [
            ("主色", &mut d.color),
            ("副色", &mut d.back),
            ("高光", &mut d.accent),
        ] {
            ui.label(title);
            let mut c = v.map(|x| x as f32);
            if ui.color_edit_button_rgb(&mut c).changed() {
                *v = c.map(f64::from)
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (title, palette) in [
            (
                "竹青",
                [[0.4, 0.94, 0.72], [0.08, 0.43, 0.41], [0.96, 1., 0.64]],
            ),
            (
                "霜金",
                [[1., 0.78, 0.34], [0.74, 0.34, 0.13], [1., 1., 0.85]],
            ),
            (
                "月白",
                [[0.68, 0.86, 1.], [0.35, 0.48, 0.76], [1., 0.98, 0.92]],
            ),
        ] {
            if button(ui, title) {
                [d.color, d.back, d.accent] = palette;
            }
        }
    });
}

fn sampling(ui: &mut Ui, d: &mut Design) {
    ui.horizontal_wrapped(|ui| {
        independent::control(ui, "细分", &mut d.divisions, 1, 128);
        independent::control(ui, "间隔", &mut d.interval, 1, 60);
    });
    hit(
        ui.checkbox(&mut d.adaptive, "运动时加密刷新"),
        "运动时加密刷新",
    );
}

fn summary(ui: &mut Ui, stats: Option<&Stats>) {
    let Some(r) = stats else { return };
    ui.colored_label(
        MINT,
        format!("绘制 {} 点   ·   峰值 {} 点 / 刻", r.emitted, r.peak),
    );
    ui.small(format!(
        "刷新 {} 刻   保护 {} 点   省略 {} 点",
        r.refresh, r.protected, r.dropped
    ));
    if r.missed > 0 {
        ui.colored_label(
            Color32::GOLD,
            format!("缺少 {} 个保护点。降低细分或增加每刻预算。", r.missed),
        );
    }
}

fn appearance(
    ui: &mut Ui,
    d: &mut Design,
    layers: &[(String, &str)],
    stats: Option<&Stats>,
) -> bool {
    menu(ui, "输出层", &mut d.source, layers);
    menu(
        ui,
        "面样式",
        &mut d.mode,
        &[
            (Mode::Hidden, "仅判定"),
            (Mode::Rails, "双边"),
            (Mode::Outline, "描边"),
            (Mode::Grid, "网格"),
            (Mode::Fill, "铺满"),
        ],
    );
    hit(
        ui.checkbox(&mut d.replace, "隐藏输出层原造型")
            .on_hover_text("影响整个来源层，保留其发射器和绑定关系"),
        "隐藏输出层原造型",
    );
    if d.mode == Mode::Hidden {
        ui.small("继续计算面的位置和碰撞，暂停粒子绘制。");
        return false;
    }
    ui.separator();
    colors(ui, d);
    field(ui, "颗粒尺寸", &mut d.size, 0.01, 4.);
    independent::control(ui, "流光周期", &mut d.glow, 0, 240);
    ui.small("设为 0 关闭。单位为游戏刻。");
    sampling(ui, d);
    summary(ui, stats);
    ui.separator();
    let bake = button(ui, "将此刻外观转为点集");
    ui.small("静止副本保留此刻颜色和基础尺寸。原面继续运动与判定，自动切到仅判定。");
    bake
}

impl Studio {
    pub(in crate::studio) fn design_page(&self) -> Option<impl std::hash::Hash> {
        self.surface_editing().then_some(self.contact.design.page)
    }
    pub(in crate::studio) fn surface_editing(&self) -> bool {
        self.contact_open() && matches!(self.contact.page, 0 | independent::SURFACE)
    }
    pub(in crate::studio) fn design_active(&self) -> bool {
        self.surface_editing() && self.contact.design.page != Page::Geometry
    }
    pub(in crate::studio) fn design_motion_open(&self) -> bool {
        self.surface_editing()
            && self.contact.design.page == Page::Motion
            && self
                .effect
                .contact_surface(self.contact.surface, self.tick)
                .is_some_and(|(s, _)| s.design.is_some())
    }
    pub(in crate::studio) fn toggle_design(&mut self) {
        if self.design_active() {
            self.contact.design.page = Page::Geometry;
            return;
        }
        if !self.independent_open() {
            self.toggle_independent();
        }
        self.contact.page = independent::SURFACE;
        self.contact.design.page = Page::Look;
        self.running = false;
        self.message = "选择或新建交互面，设置轮廓。在「动画」拖动手柄可直接记录姿态。".into();
    }
    #[cfg(test)]
    pub(in crate::studio) fn surface_preview(&mut self) {
        self.toggle_design();
        let program = read(&self.doc);
        if let Some(i) = program
            .surfaces
            .iter()
            .position(|s| s.design.as_ref().is_some_and(|d| !d.keys.is_empty()))
        {
            self.contact.surface = i;
            self.contact.design.page = Page::Motion;
        }
    }
    pub(super) fn surface_panel(&mut self, ui: &mut Ui, p: &mut Program, duration: u32) {
        let editor = &mut self.contact;
        ui.horizontal_wrapped(|ui| {
            if p.surfaces.len() < 32 {
                if button(ui, "添加交互面") {
                    editor.surface = p.surfaces.len();
                    let mut s = fresh(p, [0., 1., 0.]);
                    if editor.design.page != Page::Geometry {
                        s.shape = Shape::Panel;
                    }
                    p.surfaces.push(s);
                }
                if !p.surfaces.is_empty()
                    && hit(
                        ui.button("复制面")
                            .on_hover_text("Ctrl+D   复制动画与材质覆盖，接触规则仍关联原面"),
                        "复制面",
                    )
                    && let Some(i) = duplicate(p, editor.surface)
                {
                    editor.surface = i;
                }
            }
        });
        if p.surfaces.is_empty() {
            ui.small("先添加交互面。拖入 .terrain.json 可导入场地。");
            return;
        }
        let names: Vec<_> = p
            .surfaces
            .iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "{} · {}{}",
                    i + 1,
                    shape(s.shape),
                    if s.design.is_some() { " *" } else { "" }
                )
            })
            .collect();
        if names.len() <= 3 {
            ui.horizontal_wrapped(|ui| {
                for (i, title) in names.iter().enumerate() {
                    hit(ui.selectable_value(&mut editor.surface, i, title), title);
                }
            });
        } else {
            menu(
                ui,
                "当前面",
                &mut editor.surface,
                &names
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i, v.as_str()))
                    .collect::<Vec<_>>(),
            );
        }
        if p.surfaces[editor.surface].shape == Shape::Terrain {
            editor.design.page = Page::Geometry;
        } else {
            ui.horizontal_wrapped(|ui| {
                for (page, title) in [
                    (Page::Geometry, "几何"),
                    (Page::Look, "外观"),
                    (Page::Motion, "动画"),
                    (Page::Check, "检查"),
                ] {
                    hit(
                        ui.selectable_value(&mut editor.design.page, page, title),
                        &format!("交互面{title}"),
                    );
                }
            });
        }
        ui.separator();
        if editor.design.page == Page::Geometry {
            editor.geometry_panel(ui, &self.doc, p, &self.effect, self.tick);
            return;
        }
        let slot = editor.surface;
        let s = &mut p.surfaces[slot];
        let layers: Vec<_> = labels(&self.doc)
            .into_iter()
            .filter(|(id, _)| !p.rules.iter().any(|r| r.template.as_ref() == Some(id)))
            .collect();
        let Some((source, _)) = layers
            .iter()
            .find(|(id, _)| self.doc["emitters"][self.selected]["id"] == *id)
            .or(layers.first())
        else {
            ui.label("请先启用一个普通图层承载造型。");
            return;
        };
        if s.design.is_none() {
            ui.label("启用后，同一个面控制可见轮廓和物理判定。");
            ui.small("在「几何」选择形状和材质。原有交互面可继续只做判定。");
            if button(ui, "启用造型") {
                s.design = Some(Design {
                    source: source.clone(),
                    ..Default::default()
                });
            }
            return;
        }
        let stats = self.effect.surface_stats(slot);
        match editor.design.page {
            Page::Look => {
                if appearance(ui, s.design.as_mut().unwrap(), &layers, stats) {
                    self.bake_appearance(s, duration);
                }
            }
            Page::Motion => {
                if let Some(t) =
                    timeline::motion(ui, &self.doc, s, &p.rules, &self.effect, self.tick)
                {
                    self.jump(t);
                }
            }
            Page::Check => self.surface_analysis(ui, s, &mut p.budget),
            Page::Geometry => unreachable!(),
        }
    }

    fn bake_appearance(&mut self, s: &mut Surface, duration: u32) {
        use crate::studio::layers;
        let Some(pose) = self.effect.surface_pose_for(s, self.tick) else {
            return;
        };
        let Some(map) = self.effect.parent_map(self.tick, false, None) else {
            return;
        };
        let points = s.outline(pose, self.tick);
        if points.is_empty() || points.len() > 16384 {
            self.message = "点集需要 1 至 16384 点，请先调整细分。".into();
            return;
        }
        let mut data = Vec::with_capacity(points.len());
        for mark in points {
            let Some(pos) = map.local(mark.position) else {
                self.message = "无法逆变换到点集，请检查整体缩放。".into();
                return;
            };
            let [r, g, b] = mark.color;
            data.push(json!({"position":pos,"color":[r,g,b,1.]}));
        }
        let d = s.design.as_mut().unwrap();
        let mut layer = layers::layer("points", duration);
        layer["label"] = json!(format!("{} · {}t", shape(s.shape), self.tick));
        layer["source"]["points"] = json!(data);
        layer["output"]["point_color"] = json!("replace");
        layer["output"]["config"]["scale"]["const"] = json!(d.size);
        layer["schedule"]["interval_ticks"] = json!(d.interval);
        layers::append(self.doc["emitters"].as_array_mut().unwrap(), layer);
        d.mode = Mode::Hidden;
        self.message = "已生成独立点集，原面保留判定与动画。Ctrl+Z 可撤销。".into();
    }
}
impl Studio {
    fn surface_analysis(&mut self, ui: &mut Ui, s: &mut Surface, budget: &mut u32) {
        use mcfx::effect::contact::independent::Event;
        let slot = self.contact.surface;
        let mut jump = None;
        let stats = self.effect.surface_stats(slot);
        summary(ui, stats);
        if let Some(r) = stats
            && r.peak > 0
            && button(ui, "定位轮廓峰值")
        {
            jump = Some(r.peak_tick as u32);
        }
        independent::control(ui, "共享每刻点数", budget, 0, 16384);
        ui.small("含原图层、粒子和接触特效。0 使用引擎上限。");
        let d = s.design.as_mut().unwrap();
        sampling(ui, d);
        if button(ui, "减半细分") {
            d.divisions = d.divisions.div_ceil(2);
        }
        ui.separator();
        if let Some(pose) = self.effect.surface_pose(slot, self.tick) {
            let [x, y, z] = pose.center;
            ui.label(format!("中心  {x:.2}   {y:.2}   {z:.2}"));
            let key = d.at(f64::from(self.tick));
            ui.small(format!(
                "总转角 {:.1}°   缩放 {:.2} 倍",
                d.angle + key.angle,
                key.scale
            ));
        }
        if let Some(report) = self.effect.simulation_report() {
            let mut count = 0;
            let mut current = 0;
            let mut prev = None;
            let mut next = None;
            let mut closest = None;
            for tr in &report.tracks {
                for (idx, r) in tr.events.iter().enumerate() {
                    if r.event != Event::Contact || r.surface != Some(slot) {
                        continue;
                    }
                    count += 1;
                    let t = r.tick;
                    if t < self.tick {
                        prev = Some(t.max(prev.unwrap_or(0)));
                    } else if t > self.tick {
                        next = Some(t.min(next.unwrap_or(u32::MAX)));
                    } else {
                        current += 1;
                    }
                    if closest.is_none_or(|(dist, _, _, _)| t.abs_diff(self.tick) < dist) {
                        closest = Some((t.abs_diff(self.tick), t, tr, idx));
                    }
                }
            }
            ui.label(format!(
                "当前面   ·   本刻碰撞 {current} 次 / 共 {count} 次"
            ));
            ui.horizontal_wrapped(|ui| {
                for (title, t) in [("上次命中", prev), ("下次命中", next)] {
                    if hit(ui.add_enabled(t.is_some(), egui::Button::new(title)), title) {
                        jump = t;
                    }
                }
            });
            if let Some((_, t, tr, i)) = closest {
                ui.small(format!("最近一次   ·   {} t   粒子 #{}", t, tr.id));
                if button(ui, "检查命中粒子") {
                    self.contact.physics.select(tr, Some(i));
                    self.contact.page = independent::DEBUG;
                    jump = Some(t);
                }
            }
        }
        if let Some(t) = jump {
            self.jump(t);
        }
    }
    pub(in crate::studio) fn design_shortcuts(&mut self, ctx: &egui::Context) {
        if !self.surface_editing() || self.contact.draft.is_some() {
            return;
        }
        let copy = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D));
        let add = self.design_motion_open()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::K));
        let remove = self.design_motion_open()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete));
        if copy {
            let mut p = read(&self.doc);
            if let Some(i) = duplicate(&mut p, self.contact.surface) {
                self.contact.surface = i;
                self.doc["contacts"] = json!(p);
                self.running = false;
                self.finish_edit();
            }
        } else if add || remove {
            self.set_design_key(self.tick, remove);
        }
    }
}
