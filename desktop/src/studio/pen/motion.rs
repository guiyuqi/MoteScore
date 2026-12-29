//! Shared gesture / per-stroke correction / wind volume in one context.
use super::*;
use anyhow::{Context, Result};
use egui::DragValue;
use mcfx::effect::stroke::{
    Bend, Drive, MotionEdit, ReleaseCue, StrokeMotion, WindKind, WindZone, edit_motions, motions,
};

mod library;
mod tracks;
#[derive(Default, PartialEq, Eq, Copy, Clone)]
pub(super) enum Tool {
    #[default]
    Shared,
    Instance,
    Field,
    Paint,
    Library,
}
pub(super) struct Desk {
    pub(super) active: String,
    pub(super) tool: Tool,
    pub(super) radius: f64,
    pub(super) strength: f64,
    pub(super) animate: bool,
    pub(super) show_all: bool,
    pub(super) show_ghosts: bool,
    marker: String,
    error: String,
    library: library::Shelf,
    pub(super) drawing: Option<pointer::WindDrag>,
    key_drag: Option<tracks::Move>,
    top: usize,
    reveal: Option<(String, usize)>,
    before_focus: Option<Camera>,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            active: String::new(),
            tool: Tool::Shared,
            radius: 0.18,
            strength: 0.,
            animate: false,
            show_all: true,
            show_ghosts: true,
            marker: "crest".into(),
            error: String::new(),
            library: Default::default(),
            drawing: None,
            key_drag: None,
            top: 0,
            reveal: None,
            before_focus: None,
        }
    }
}

pub(super) fn edit(app: &mut Studio, edits: &[MotionEdit]) -> Result<()> {
    if edits.is_empty() {
        return Ok(());
    }
    app.doc = edit_motions(&app.doc, edits)?;
    app.running = false;
    Ok(())
}

pub(super) fn submit(app: &mut Studio, edits: &[MotionEdit]) {
    match edit(app, edits) {
        Ok(()) => app.finish_edit(),
        Err(e) => app.message = format!("无法调整动作 · {e:#}"),
    }
}

fn next_id(list: &[StrokeMotion]) -> String {
    (1..=65)
        .map(|n| format!("gust{n}"))
        .find(|id| !list.iter().any(|m| m.id == *id))
        .unwrap()
}

fn binding(layer: &str, motion: &str) -> MotionEdit {
    MotionEdit::Bind {
        layer: layer.into(),
        drive: Drive {
            motion: motion.into(),
            ..Default::default()
        },
    }
}
pub(super) fn unit(v: Point) -> Point {
    let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    if n < 1e-9 {
        [1., 0., 0.]
    } else {
        v.map(|x| x / n)
    }
}
pub(super) fn change(a: Point, b: Point, k: f64) -> Point {
    std::array::from_fn(|i| a[i] + b[i] * k)
}

impl Desk {
    pub(super) fn reset_drag(&mut self) {
        self.drawing = None;
        self.key_drag = None;
    }
    pub(super) fn dragging(&self) -> bool {
        self.drawing.is_some() || self.key_drag.is_some()
    }
    pub(super) fn selected<'a>(
        &self,
        list: &'a [StrokeMotion],
        stroke: &Stroke,
    ) -> Option<&'a StrokeMotion> {
        list.iter()
            .find(|m| m.id == self.active)
            .or_else(|| {
                list.iter()
                    .find(|m| stroke.drives.iter().any(|d| d.motion == m.id))
            })
            .or_else(|| list.first())
    }
    pub(super) fn inspect(&mut self, app: &mut Studio, ui: &mut Ui, s: &Stroke, d: u32) {
        if let Err(e) = self.controls(app, ui, s, d) {
            self.error = format!("{e:#}");
        }
        if !self.error.is_empty() {
            ui.colored_label(GOLD, &self.error);
        }
    }
    fn apply(&mut self, app: &mut Studio, edits: &[MotionEdit]) -> Result<()> {
        if !edits.is_empty() {
            self.error.clear();
            edit(app, edits)?;
        }
        Ok(())
    }
    fn controls(&mut self, app: &mut Studio, ui: &mut Ui, s: &Stroke, d: u32) -> Result<()> {
        let list = motions(&app.doc)?;
        let layer = app.doc["emitters"][app.selected]["id"]
            .as_str()
            .context("缺少笔触 ID")?
            .to_owned();
        let available = !s.closed && s.rig.is_none();
        let flex = s.flex.as_ref().is_some_and(|f| !f.keys.is_empty()) && s.drives.is_empty();
        let mut edits = vec![];
        if !available {
            ui.colored_label(GOLD, "需要开放的非骨架笔触，请从上方选一笔。");
        }
        let id = next_id(&list);
        let mut create = false;
        let mut extract = false;
        ui.horizontal_wrapped(|ui| {
            create = hit(
                ui.add_enabled(available && list.len() < 64, egui::Button::new("新建动作")),
                "新建动作",
            );
            if flex {
                extract = hit(
                    ui.add_enabled(
                        available && list.len() < 64,
                        egui::Button::new("提取同形动作"),
                    )
                    .on_hover_text(
                        "把完全成比例的局部曲线提取为共享动作，固定离枝刻改为相对于峰值的偏移。",
                    ),
                    "提取同形动作",
                );
            }
            if button(ui, "工程动作库") {
                self.tool = Tool::Library
            }
        });
        if create || extract {
            if extract {
                edits.push(MotionEdit::Extract {
                    layer: layer.clone(),
                    motion: id.clone(),
                    matching: true,
                    link_releases: true,
                });
            } else {
                edits.push(MotionEdit::Put {
                    clip: StrokeMotion {
                        id: id.clone(),
                        label: format!("动作 {}", list.len() + 1),
                        keys: vec![Bend {
                            tick: 0,
                            delta: [0.; 3],
                        }],
                        ..Default::default()
                    },
                });
                edits.push(binding(&layer, &id));
            }
            self.apply(app, &edits)?;
            self.active = id;
            self.tool = Tool::Shared;
            return Ok(());
        }
        let Some(m) = self.selected(&list, s) else {
            if self.tool == Tool::Library {
                if button(ui, "回到共享动作") {
                    self.tool = Tool::Shared;
                }
                if let Some(m) = self.library.show(app, ui, None, &list)? {
                    self.active = m.id.clone();
                    self.tool = Tool::Shared;
                    edits.push(MotionEdit::Put { clip: m });
                    self.apply(app, &edits)?;
                }
                return Ok(());
            }
            ui.small(
                "新建动作后，移动播放头并拖动梢点。选另一笔，点「绑定本笔」就能共享这段动作。",
            );
            if flex {
                ui.small("也可以提取已有柔性动画。只合并能完整还原原始数值的笔触。");
            }
            return Ok(());
        };
        self.active = m.id.clone();
        egui::ComboBox::from_id_salt("gesture78")
            .width(ui.available_width() - 6.)
            .selected_text(format!("{} · {}", m.id, m.label))
            .show_ui(ui, |ui| {
                for m in &list {
                    ui.selectable_value(
                        &mut self.active,
                        m.id.clone(),
                        format!("{} · {}", m.id, m.label),
                    );
                }
            });
        if self.active != m.id {
            self.reset_drag();
            self.error.clear();
            return Ok(());
        }
        let mut clip = m.clone();
        let layers = app.doc["emitters"].as_array().unwrap();
        let bound: Vec<_> = layers
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                l["source"]["settings"]["drives"]
                    .as_array()?
                    .iter()
                    .any(|a| a["motion"] == m.id)
                    .then_some(i)
            })
            .collect();
        let mut drive = s.drives.iter().find(|v| v.motion == m.id).cloned();
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut clip.enabled, "启用"), "启用共享动作");
            hit(ui.checkbox(&mut clip.solo, "独奏"), "独奏共享动作");
            ui.colored_label(MINT, format!("共用 {} 笔", bound.len()));
        });
        let muted = clip.locked(list.iter().any(|a| a.enabled && a.solo));
        if muted {
            ui.colored_label(GOLD, "动作已静音或被其他独奏排除。");
        }
        if self.tool != Tool::Library
            && let Some(drive) = &drive
            && let Some(rest) = app.effect.stroke_rest(&layer, app.tick, 1.)
        {
            let tip = drive.probe(
                &clip,
                app.tick,
                rest,
                muted,
                s.flex.as_ref().map_or(0., |f| f.rebound),
            );
            if !muted {
                if tip.muted {
                    ui.colored_label(GOLD, "本笔已暂停参与。");
                } else if tip.source_tick.is_none() {
                    ui.small(format!("t{} · 风还未到梢点", app.tick));
                } else if tip.coverage <= 0. {
                    ui.colored_label(GOLD, "梢点在风场外，移近中心或增大半径。");
                } else if let Some(t) = tip.source_tick {
                    let info = if clip.field.is_some() {
                        format!(
                            " · 传播 {:+.1} 刻 · 覆盖 {:.0}%",
                            tip.lag_ticks,
                            tip.coverage * 100.
                        )
                    } else {
                        String::new()
                    };
                    ui.label(
                        egui::RichText::new(format!("梢点 t{} · 动作 {:.1}{}", app.tick, t, info))
                            .size(12.),
                    );
                    if tip.tip_mask * tip.envelope * drive.gain.abs() < 1e-5 {
                        ui.colored_label(GOLD, "梢点权重、增益或淡变为零。");
                    }
                }
            }
        }
        if available && drive.is_none() && self.tool != Tool::Library && button(ui, "绑定本笔")
        {
            edits.push(binding(&layer, &m.id));
        }
        if self.tool != Tool::Library {
            ui.horizontal_wrapped(|ui| {
                for (t, label) in [
                    (Tool::Shared, "共享"),
                    (Tool::Instance, "本笔"),
                    (Tool::Field, "风场"),
                    (Tool::Paint, "遮罩"),
                ] {
                    hit(
                        ui.selectable_value(&mut self.tool, t, label),
                        &format!("动作{label}"),
                    );
                }
            });
        }
        ui.separator();
        match self.tool {
            Tool::Shared => {
                self.keys(app, ui, &mut clip, d, &mut edits)?;
                let layers = app.doc["emitters"].as_array().unwrap();
                let mut jump = None;
                ui.collapsing("参与笔触与副本", |ui| {
                    ui.small("勾选参与笔触。解绑同时取消本笔依赖此动作的离枝事件。");
                    let all = button(ui, "绑定全部开放笔触");
                    for (i, l) in layers.iter().enumerate() {
                        let Some(p) = stroke(l) else { continue };
                        if p.closed || p.rig.is_some() {
                            continue;
                        }
                        let id = l["id"].as_str().unwrap();
                        let mut on = bound.contains(&i);
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut on, layer_name(l)).changed() {
                                    if on {
                                        edits.push(binding(id, &m.id))
                                    } else {
                                        edits.push(MotionEdit::Unbind {
                                            layer: id.into(),
                                            motion: m.id.clone(),
                                        });
                                    }
                                } else if all && !on {
                                    edits.push(binding(id, &m.id));
                                }
                                if ui.small_button("选中").clicked() {
                                    jump = Some(i);
                                }
                            })
                        });
                    }
                    if let Some(original) = &drive
                        && button(ui, "本笔另存为独立动作")
                    {
                        let mut new = m.clone();
                        new.id = id.clone();
                        new.label =
                            format!("{} · 副本", m.label.chars().take(70).collect::<String>());
                        new.solo = false;
                        edits.push(MotionEdit::Put { clip: new });
                        let mut d = original.clone();
                        d.motion = id.clone();
                        edits.push(MotionEdit::Unbind {
                            layer: layer.clone(),
                            motion: m.id.clone(),
                        });
                        edits.push(MotionEdit::Bind {
                            layer: layer.clone(),
                            drive: d,
                        });
                        if let Some(mut c) = s
                            .bind
                            .as_ref()
                            .and_then(|b| b.cue.clone())
                            .filter(|c| c.motion == m.id)
                        {
                            c.motion = id.clone();
                            edits.push(MotionEdit::Release {
                                layer: layer.clone(),
                                cue: Some(c),
                                tick: None,
                            });
                        }
                        self.active = id.clone();
                    }
                    if bound.is_empty() && button(ui, "移除未使用的动作") {
                        edits.push(MotionEdit::Remove {
                            motion: m.id.clone(),
                        });
                    }
                });
                if let Some(i) = jump {
                    app.focus_node(Node::Layer(i));
                    app.running = false;
                }
            }
            Tool::Field => self.field(app, ui, &mut clip, &layer, d),
            Tool::Instance => {
                if let Some(drive) = &mut drive {
                    instance(ui, drive);
                    self.release(app, ui, s, &clip, &layer, &mut edits);
                    if button(ui, "解绑本笔") {
                        edits.push(MotionEdit::Unbind {
                            layer: layer.clone(),
                            motion: m.id.clone(),
                        });
                    }
                } else {
                    ui.small("绑定本笔后可调整增益、延迟、播放方向和离枝事件。");
                }
            }
            Tool::Paint => {
                if let Some(drive) = &mut drive {
                    ui.small("沿笔触拖动绘制。金色表示减弱，薄荷色表示保留。按 Ctrl 拖动可恢复。");
                    inspector::scalar(ui, "笔刷半径", &mut self.radius, 0.02..=1.);
                    inspector::scalar(ui, "目标权重", &mut self.strength, 0.0..=1.);
                    if button(ui, "清空遮罩") {
                        drive.mask.clear();
                    }
                } else {
                    ui.small("先把动作绑定到当前笔触。");
                }
            }
            Tool::Library => {
                if button(ui, "回到共享动作") {
                    self.tool = Tool::Shared;
                }
                if let Some(m) = self.library.show(app, ui, Some(m), &list)? {
                    self.active = m.id.clone();
                    self.tool = Tool::Shared;
                    edits.push(MotionEdit::Put { clip: m });
                }
            }
        }
        if clip != *m {
            edits.insert(0, MotionEdit::Put { clip });
        }
        if let Some(next) = drive
            && !s.drives.contains(&next)
        {
            edits.push(MotionEdit::Bind {
                layer: layer.clone(),
                drive: next,
            });
        }
        if self.tool != Tool::Library {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.show_all, "其余笔触");
                ui.checkbox(&mut self.show_ghosts, "前后姿态");
            });
            let c = app.effect.counts;
            ui.small(format!(
                "全作峰值 {} · 总计 {} · 动作不增加发射点",
                c.peak, c.total
            ));
            if let Some(r) = app.effect.cadence_report()
                && !r.warning.is_empty()
            {
                ui.colored_label(GOLD, &r.warning);
            }
        }
        self.apply(app, &edits)
    }

    fn keys(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        m: &mut StrokeMotion,
        d: u32,
        edits: &mut Vec<MotionEdit>,
    ) -> Result<()> {
        let t = app.tick;
        ui.small("沿时间轴拖动共享帧，标记随帧移动。拖薄荷色梢点写动作，Shift 改纵深。");
        ui.horizontal(|ui| {
            ui.label("名称");
            ui.add(
                egui::TextEdit::singleline(&mut m.label)
                    .char_limit(80)
                    .desired_width(138.),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if button(ui, "记录此帧") {
                edits.push(MotionEdit::Key {
                    motion: m.id.clone(),
                    from: None,
                    tick: t,
                    delta: m.value(t as f64),
                });
            }
            if button(ui, "回到零位") {
                edits.push(MotionEdit::Key {
                    motion: m.id.clone(),
                    from: None,
                    tick: t,
                    delta: [0.; 3],
                });
            }
        });
        if let Some(k) = m.keys.iter_mut().find(|k| k.tick == t) {
            links::xyz(ui, "共享位移 · 格", &mut k.delta, 0.01, 128.);
            ui.horizontal_wrapped(|ui| {
                if button(ui, "删共享帧") {
                    edits.push(MotionEdit::DeleteKey {
                        motion: m.id.clone(),
                        tick: t,
                    });
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.marker)
                        .desired_width(74.)
                        .char_limit(48),
                );
                if button(ui, "设为标记") {
                    edits.push(MotionEdit::Marker {
                        motion: m.id.clone(),
                        name: self.marker.trim().into(),
                        tick: Some(t),
                    });
                }
            });
        } else {
            ui.small(format!("t{t} · 在此刻记录新帧或选择下方关键帧。"));
        }
        ui.horizontal_wrapped(|ui| {
            for k in &m.keys {
                if k.tick < d
                    && ui
                        .selectable_label(t == k.tick, k.tick.to_string())
                        .clicked()
                {
                    app.jump(k.tick)
                }
            }
        });
        for (name, &at) in &m.markers {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(t == at, format!("标记 {name}  t{at}"))
                    .clicked()
                {
                    app.jump(at.min(d - 1));
                    self.marker = name.clone();
                }
                if ui.small_button("移除标记").clicked() {
                    edits.push(MotionEdit::Marker {
                        motion: m.id.clone(),
                        name: name.clone(),
                        tick: None,
                    });
                }
            });
        }
        if m.end() >= d {
            ui.colored_label(
                GOLD,
                "部分动作帧在作品时长之外，可调本笔速率、延迟或延长时间轴。",
            );
        }
        Ok(())
    }
    fn field(&mut self, app: &mut Studio, ui: &mut Ui, m: &mut StrokeMotion, layer: &str, d: u32) {
        let mut active = m.field.is_some();
        if hit(ui.checkbox(&mut active, "启用空间风场"), "启用空间风场") {
            m.field = active.then(|| WindZone {
                center: app
                    .effect
                    .stroke_anchor(layer, app.tick, 0.55)
                    .unwrap_or([0., 3., 0.]),
                ..Default::default()
            });
        }
        let Some(z) = &mut m.field else {
            ui.small("启用后按实际空间位置采样，缓存和抽稀不会改变风的传播。");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in [
                (WindKind::Directional, "定向"),
                (WindKind::Front, "过境"),
                (WindKind::Radial, "放射"),
                (WindKind::Vortex, "旋涡"),
                (WindKind::Turbulence, "紊流"),
            ] {
                hit(
                    ui.selectable_value(&mut z.kind, kind, name),
                    &format!("风场{name}"),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            if button(ui, "取景风场") {
                self.before_focus.get_or_insert(app.camera);
                app.running = false;
                app.camera.target = z.origin(f64::from(app.tick)).map(|v| v as f32);
                app.camera.zoom = (3.1 / z.radius as f32).clamp(0.08, 12.);
            }
            if self.before_focus.is_some() && button(ui, "还原镜头") {
                app.camera = self.before_focus.take().unwrap();
            }
            if z.radius as f32 * app.camera.zoom > 3.9 {
                ui.colored_label(GOLD, "外圈超出视口");
            }
        });
        ui.small("拖金点移动中心，拖白环上的方块改半径。");
        if matches!(z.kind, WindKind::Front | WindKind::Vortex) {
            ui.small("拖蓝色箭头调整传播方向或旋转轴。");
        }
        match z.kind {
            WindKind::Front => {
                ui.small("风沿蓝色轴向传播。中心上游会提前响应。");
            }
            WindKind::Radial | WindKind::Vortex => {
                ui.small("共享帧的 X 值控制强度与正反向。");
            }
            WindKind::Turbulence => {
                ui.add(DragValue::new(&mut z.seed).prefix("纹理种子 "));
            }
            _ => {
                ui.small("风向取自共享帧的三轴位移。");
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut z.radius)
                    .speed(0.03)
                    .prefix("半径 ")
                    .range(0.01..=2048.)
                    .suffix(" 格"),
            );
            if matches!(z.kind, WindKind::Front | WindKind::Turbulence) {
                ui.add(
                    DragValue::new(&mut z.speed)
                        .speed(0.002)
                        .range(0.001..=128.)
                        .prefix("速度 "),
                );
            }
        });
        inspector::scalar(ui, "边缘衰减", &mut z.falloff, 0.0..=1.);
        links::xyz(ui, "中心基准", &mut z.center, 0.02, 4096.);
        if matches!(z.kind, WindKind::Front | WindKind::Vortex) {
            links::xyz(ui, "传播方向或旋转轴", &mut z.axis, 0.01, 4096.);
        }
        hit(
            ui.checkbox(&mut self.animate, "移动时记录路径"),
            "移动时记录路径",
        );
        let t = app.tick;
        ui.horizontal_wrapped(|ui| {
            if button(ui, "记录风场位置") {
                z.move_origin(t, z.origin(f64::from(t)));
                self.animate = true;
            }
            if z.path.iter().any(|p| p.tick == t) && button(ui, "删除路径帧") {
                z.path.retain(|p| p.tick != t);
            }
        });
        if let Some(k) = z.path.iter_mut().find(|p| p.tick == t) {
            links::xyz(ui, "本帧中心偏移", &mut k.delta, 0.02, 4096.);
        }
        ui.horizontal_wrapped(|ui| {
            for k in &z.path {
                if k.tick < d
                    && ui
                        .selectable_label(k.tick == t, k.tick.to_string())
                        .clicked()
                {
                    app.jump(k.tick)
                }
            }
        });
    }
    fn release(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        s: &Stroke,
        m: &StrokeMotion,
        layer: &str,
        edits: &mut Vec<MotionEdit>,
    ) {
        let Some(b) = &s.bind else {
            ui.small("在「关联」页挂接后，可以按标记或风力离枝。");
            return;
        };
        let old = b.cue.as_ref();
        ui.separator();
        ui.label("离枝触发");
        let mut cue = old.cloned();
        ui.horizontal_wrapped(|ui| {
            if button(ui, "按风力离枝") {
                cue = Some(ReleaseCue {
                    motion: m.id.clone(),
                    threshold: Some(0.2),
                    ..Default::default()
                });
            }
            for name in m.markers.keys() {
                if button(ui, &format!("跟随 {name}")) {
                    cue = Some(ReleaseCue {
                        motion: m.id.clone(),
                        marker: Some(name.clone()),
                        ..Default::default()
                    });
                }
            }
        });
        if let Some(c) = cue.as_mut() {
            if c.motion == m.id {
                if let Some(marker) = &c.marker {
                    ui.label(format!("事件标记 {marker}"));
                }
                if let Some(v) = &mut c.threshold {
                    ui.add(
                        DragValue::new(v)
                            .range(0.001..=1024.)
                            .speed(0.01)
                            .prefix("风力阈值 "),
                    );
                }
                ui.add(
                    DragValue::new(&mut c.offset)
                        .range(-72000..=72000)
                        .prefix("触发偏移 ")
                        .suffix(" 刻"),
                );
                if m.field.is_some() {
                    ui.add(
                        DragValue::new(&mut c.drift)
                            .range(0.0..=0.05)
                            .speed(0.00001)
                            .max_decimals(6)
                            .prefix("离枝后受风 "),
                    );
                }
            } else {
                ui.label(format!("当前由 {} 控制", c.motion));
            }
            if let Some(t) = app.effect.stroke_release(layer) {
                if button(ui, &format!("定位离枝 t{t}")) {
                    app.jump(t);
                }
            } else {
                ui.colored_label(GOLD, "本轮未触发，请检查静音、阈值、风场与时长。");
            }
            if button(ui, "解除离枝事件") {
                cue = None;
            }
        }
        if cue.as_ref() != old {
            edits.push(MotionEdit::Release {
                layer: layer.into(),
                cue,
                tick: None,
            });
        }
    }
}

fn instance(ui: &mut Ui, d: &mut Drive) {
    ui.small("拖梢点只写本笔修正。共享曲线继续生效。固定、保长和回摆可在「关联」调整。");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut d.enabled, "参与");
        ui.checkbox(&mut d.reverse, "反向");
        ui.checkbox(&mut d.repeat, "循环");
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut d.gain)
                .speed(0.01)
                .range(-8.0..=8.)
                .prefix("增益 "),
        );
        ui.add(
            DragValue::new(&mut d.rate)
                .speed(0.01)
                .range(0.05..=16.)
                .prefix("速率 "),
        );
        ui.add(
            DragValue::new(&mut d.delay)
                .range(-72000..=72000)
                .prefix("延迟 ")
                .suffix(" 刻"),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut d.fade_in)
                .range(0..=72000)
                .prefix("淡入 "),
        );
        ui.add(
            DragValue::new(&mut d.fade_out)
                .range(0..=72000)
                .prefix("淡出 "),
        );
    });
}
