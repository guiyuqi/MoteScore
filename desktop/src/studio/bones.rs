//! Rig authoring edits the same source that a standalone export consumes.
use super::{
    DIM, MINT, Node, Studio,
    assembly::{button, hit},
    layers,
    ribbon::group,
};
use eframe::egui::{self, DragValue, Pos2, Ui};
use mcfx::{
    effect::skeleton::{
        Action, Aim, Clip, Edge, Goal, Joint, Knot, Mode, Performance, Point, Pose, Skeleton,
        Travel,
    },
    project::ActionClip,
};
use serde_json::{Value, json};
type V = [f64; 3];
pub(super) fn starter(duration: u32) -> Value {
    forms::layer(forms::empty(), duration, "点线骨架")
}
mod adapt;
mod bird;
pub(in crate::studio) mod forms;
mod handles;
mod mirror;
mod plume;
pub(super) use plume::inline_physics;
mod pose;
mod score;

#[derive(Default)]
pub(super) struct Tools {
    pub page: usize,
    joint: usize,
    score: score::Editor,
    bench: adapt::Bench,
    pose: pose::Editor,
    glow: plume::Editor,
    dot: usize,
    edge: usize,
    action: usize,
    plane: usize,
    pub rest: bool,
    ink: bool,
    add: bool,
    link: bool,
    drag: Option<Drag>,
    angle: V,
    asset: String,
    library: Vec<String>,
    status: String,
}
struct Drag {
    start: Pos2,
    original: V,
    saved: Vec<u8>,
    index: usize,
    bone: bool,
    target: usize,
    layer: usize,
}
fn axes(ui: &mut Ui, title: &str, v: &mut V, speed: f64) {
    ui.label(title);
    ui.horizontal_wrapped(|ui| {
        for (x, s) in v.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add(DragValue::new(x).speed(speed).prefix(s).max_decimals(3));
        }
    });
}
fn number(ui: &mut Ui, title: &str, v: &mut f64, lo: f64, hi: f64) {
    ui.add(
        egui::Slider::new(v, lo..=hi)
            .clamping(egui::SliderClamping::Edits)
            .text(title)
            .max_decimals(3),
    );
}
fn selector(ui: &mut Ui, id: &str, cur: &mut usize, n: usize) {
    ui.horizontal(|ui| {
        ui.label(id);
        let mut val = *cur + 1;
        ui.add(DragValue::new(&mut val).range(1..=n).speed(0.2));
        *cur = val - 1;
        ui.small(format!("/ {n}"));
    });
}
fn edge(s: &mut Skeleton, a: usize, b: usize) {
    if a != b
        && !s
            .edges
            .iter()
            .any(|e| e.ends.contains(&a) && e.ends.contains(&b))
    {
        s.edges.push(Edge {
            ends: [a, b],
            samples: 0,
            bend: [0.; 3],
        });
    }
}
impl Tools {
    #[cfg(test)]
    pub(super) fn pose_board(&self) -> egui::Rect {
        self.pose.board.unwrap()
    }
    #[cfg(test)]
    pub(super) fn lane_rect(&self) -> egui::Rect {
        self.score.rect.unwrap()
    }
    fn limit(&mut self, s: &Skeleton) {
        self.dot = self.dot.min(s.points.len() - 1);
        self.joint = self.joint.min(s.joints.len() - 1);
        self.edge = self.edge.min(s.edges.len().saturating_sub(1));
        self.action = self.action.min(s.actions.len().saturating_sub(1));
    }
    fn points(&mut self, ui: &mut Ui, s: &mut Skeleton) {
        ui.horizontal_wrapped(|ui| {
            hit(
                ui.toggle_value(&mut self.add, "落点")
                    .on_hover_text("单击空白处添加，沿用选中点的深度。Shift 吸附到 0.1 格"),
                "落点",
            );
            hit(
                ui.toggle_value(&mut self.link, "连线")
                    .on_hover_text("依次点选两点，或连续落点"),
                "连线",
            );
            if button(ui, "镜像点") {
                let mut p = s.points[self.dot].clone();
                p.at[0] = -p.at[0];
                s.points.push(p);
                self.dot = s.points.len() - 1;
            }
        });
        ui.small("拖点改形，拖空白转动视角。按 Esc 取消拖动。");
        selector(ui, "造型点", &mut self.dot, s.points.len());
        let p = &mut s.points[self.dot];
        axes(ui, "局部坐标", &mut p.at, 0.01);
        ui.horizontal(|ui| {
            let mut color = p.color.map(|v| v as f32);
            if ui.color_edit_button_rgb(&mut color).changed() {
                p.color = color.map(f64::from);
            }
            ui.checkbox(&mut p.pin, "保护此点");
        });
        number(ui, "颗粒", &mut p.grain, 0.05, 4.);
        if s.points.len() > 1 && button(ui, "删除点和关联线") {
            s.remove_point(self.dot);
            self.limit(s);
        }
        if !s.edges.is_empty() {
            ui.separator();
            selector(ui, "线段", &mut self.edge, s.edges.len());
            let e = &mut s.edges[self.edge];
            ui.label(format!("点 {} → {}", e.ends[0] + 1, e.ends[1] + 1));
            ui.add(egui::Slider::new(&mut e.samples, 0..=64).text("内部补点"));
            axes(ui, "弯曲控制偏移", &mut e.bend, 0.01);
            if button(ui, "删除连线") {
                s.edges.remove(self.edge);
                self.limit(s);
            }
        }
    }
    fn bones(&mut self, ui: &mut Ui, s: &mut Skeleton, t: u32) -> Option<u32> {
        let mut seek = None;
        selector(ui, "关节", &mut self.joint, s.joints.len());
        ui.horizontal_wrapped(|ui| {
            if s.animation.as_ref().is_some_and(|a| !a.clips.is_empty()) {
                ui.small("移除姿态片段后可改层级");
                return;
            }
            if s.joints.len() < 64 && button(ui, "接子骨") {
                if let Some(a) = s.animation.as_mut() {
                    a.append();
                }
                s.joints
                    .push(forms::joint(s.points[self.dot].at, Some(self.joint), 1.));
                self.joint = s.joints.len() - 1;
            }
            if self.joint != 0 && button(ui, "删除关节") {
                s.remove_joint(self.joint);
                self.limit(s);
            }
            if button(ui, "自动绑定") {
                s.bind_nearest();
            }
        });
        let j = &mut s.joints[self.joint];
        if let Some(parent) = j.parent.as_mut() {
            selector(ui, "父级", parent, self.joint);
        }
        axes(ui, "旋转中心", &mut j.pivot, 0.01);
        number(ui, "动作强度", &mut j.gain, -2., 2.);
        ui.separator();
        if hit(
            ui.toggle_value(&mut self.ink, "刷绑定")
                .on_hover_text("在视口涂过的点会绑定到选中骨骼，使用下方权重"),
            "刷绑定",
        ) && self.ink
        {
            self.rest = true;
        }
        selector(ui, "造型点", &mut self.dot, s.points.len());
        let p = &mut s.points[self.dot];
        if button(ui, "绑定到此关节") {
            p.weights.clear();
            p.joint = self.joint;
        }
        if !p.weights.is_empty() {
            ui.small(format!(
                "混合绑定 {} 个关节 · 请在适配 → 绘制权重中修改",
                p.weights.len()
            ));
        } else {
            ui.small(format!(
                "已绑定关节 {}，剩余权重归{}",
                p.joint + 1,
                if p.joint == 0 {
                    "绑定姿势"
                } else {
                    "父级"
                }
            ));
            number(ui, "跟随权重", &mut p.weight, 0., 1.);
        }
        axes(ui, "静态转角 °", &mut j.bias, 0.5);
        ui.horizontal_wrapped(|ui| {
            if button(ui, "读取姿态") {
                self.angle = std::array::from_fn(|i| j.angles(t)[i] - j.bias[i]);
            }
            if button(ui, "记录姿态") {
                j.poses.retain(|v| v.tick != t);
                j.poses.push(Pose {
                    tick: t,
                    angle: self.angle,
                });
                j.poses.sort_by_key(|v| v.tick);
                self.rest = false;
            }
            if button(ui, "删此帧") {
                j.poses.retain(|k| k.tick != t);
            }
        });
        axes(ui, "姿态偏移 °", &mut self.angle, 0.5);
        ui.horizontal_wrapped(|ui| {
            for k in &j.poses {
                if ui
                    .selectable_label(k.tick == t, format!("{} t", k.tick))
                    .clicked()
                {
                    seek = Some(k.tick);
                    self.angle = k.angle;
                }
            }
        });
        seek
    }
    fn actions(&mut self, ui: &mut Ui, s: &mut Skeleton, root: &std::path::Path, dur: u32) {
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (Mode::Wave, "游动波"),
                (Mode::Follow, "惯性摆动"),
                (Mode::Flap, "振翼"),
                (Mode::Open, "展开"),
                (Mode::Breath, "呼吸"),
            ] {
                if button(ui, label) && s.actions.len() < 8 {
                    s.actions.push(forms::action(mode));
                    self.action = s.actions.len() - 1;
                    self.rest = false;
                }
            }
        });
        if !s.actions.is_empty() {
            selector(ui, "动作层", &mut self.action, s.actions.len());
            let a = &mut s.actions[self.action];
            ui.colored_label(
                MINT,
                match a.mode {
                    Mode::Wave => "波动",
                    Mode::Flap => "左右反相振动",
                    Mode::Open => "展开后保持",
                    Mode::Follow => "沿骨链延迟衰减",
                    Mode::Breath => "整体呼吸",
                },
            );
            if a.mode == Mode::Breath {
                number(ui, "呼吸幅度 %", &mut a.amplitude[0], -80., 150.);
            } else {
                axes(ui, "各轴摆幅 °", &mut a.amplitude, 0.25);
            }
            ui.add(
                egui::Slider::new(&mut a.period, 2..=72000)
                    .logarithmic(true)
                    .text("周期 t"),
            );
            number(ui, "逐节延迟", &mut a.delay, -1., 1.);
            number(ui, "相位", &mut a.phase, -1., 1.);
            ui.horizontal(|ui| {
                ui.label("起止刻");
                if ui
                    .add(
                        DragValue::new(&mut a.start)
                            .range(0..=dur - 1)
                            .clamp_existing_to_range(false),
                    )
                    .changed()
                    && a.end.is_some_and(|end| end <= a.start)
                {
                    a.end = None;
                }
                let mut last = a.end.unwrap_or(dur);
                if ui
                    .add(DragValue::new(&mut last).range(a.start + 1..=dur))
                    .changed()
                {
                    a.end = (last != dur).then_some(last);
                }
            });
            if button(ui, "移除动作") {
                s.actions.remove(self.action);
                self.limit(s);
            }
        }
        ui.separator();
        ui.label("动作资产库 · 应用为独立副本");
        hit(
            ui.add(
                egui::TextEdit::singleline(&mut self.asset).hint_text("动作 ID · 小写英文或数字"),
            ),
            "动作 ID",
        );
        ui.horizontal(|ui| {
            let save = button(ui, "另存动作");
            if save {
                let clip = ActionClip {
                    format: "mcfx-action-v1".into(),
                    id: self.asset.clone(),
                    label: self.asset.clone(),
                    actions: s.actions.clone(),
                };
                self.status = match clip.save_new(root) {
                    Ok(()) => "已保存".into(),
                    Err(e) => e.to_string(),
                };
            }
            if button(ui, "刷新动作库") || save {
                match ActionClip::list(root) {
                    Ok(ids) => self.library = ids,
                    Err(e) => self.status = e.to_string(),
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for id in &self.library {
                if button(ui, id) {
                    match ActionClip::open(root, id) {
                        Ok(clip) => {
                            s.actions = clip.actions;
                            self.action = 0;
                            self.status = format!("已应用 {}", clip.label);
                            self.rest = false;
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
        });
        ui.label(&self.status);
    }
}

impl Studio {
    fn rig_current(&self) -> Option<Skeleton> {
        let src = &self.doc["emitters"][self.selected]["source"];
        if src["kind"] != "skeleton" {
            return None;
        }
        let r: Skeleton = serde_json::from_value(src["settings"].clone()).ok()?;
        r.validate(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32)
            .ok()?;
        Some(r)
    }
    pub(super) fn rig_open(&mut self) {
        self.running = false;
        self.motion_tab = false;
        self.focus_node(Node::Layer(self.selected));
        let clip = self.rig.glow.clip.take();
        self.rig = Tools {
            rest: true,
            ..Default::default()
        };
        self.rig.glow.clip = clip;
        self.rig.library = ActionClip::list(&self.action_root()).unwrap_or_default();
    }
    fn action_root(&self) -> std::path::PathBuf {
        self.workspace
            .project
            .as_ref()
            .map_or_else(|| self.root.clone(), |p| p.root.clone())
    }
    fn rig_add(&mut self, name: &str, s: Skeleton) {
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let duration = if (matches!(s.joints.len(), 17 | 21) || name == "幼龙")
            && duration == 184
            && self.parent.is_none()
            && self.doc["emitters"][0]["id"] == "empty_canvas"
        {
            let end = if name == "幼龙" { 260 } else { 240 };
            self.doc["timeline"]["duration_ticks"] = json!(end);
            end
        } else {
            duration
        };
        let layer = forms::layer(s, duration, name);
        let layers = self.doc["emitters"].as_array_mut().unwrap();
        if layers.len() >= 128 {
            self.message = "已达到图层上限".into();
            return;
        }
        if layers.len() == 1
            && layers[0]["id"] == "empty_canvas"
            && layers[0]["density"]["const"] == 0.
        {
            layers.clear();
        }
        let i = layers::append(layers, layer);
        let Ok(Some(before)) = self.validate_edit() else {
            return;
        };
        self.remember(before);
        self.focus_node(Node::Layer(i));
        self.rig_open();
        self.camera.target = [0., 3.15, 0.];
        self.camera.pitch = 0.13;
        self.camera.yaw = 0.12;
        self.camera.zoom = 0.96;
        self.rig.rest = true;
        self.message = "在视口拖动造型点，或进入关节页绑定。".into();
    }
    pub(super) fn rig_ribbon(&mut self, ui: &mut Ui) {
        let width = ui.ctx().content_rect().width();
        let mut add = |ui: &mut Ui, range: std::ops::Range<usize>, menu: bool| {
            for i in range {
                let label = ["单点起稿", "游龙骨架", "一笔骨架", "仙鹤骨架", "一羽骨架"][i];
                if button(ui, label) {
                    let (name, skeleton) = match i {
                        0 => ("起稿", forms::empty()),
                        1 => ("游龙", forms::dragon(true)),
                        2 => ("一笔", forms::dragon(false)),
                        3 => ("白金仙鹤", bird::body(true)),
                        _ => ("一羽", bird::body(false)),
                    };
                    self.rig_add(name, skeleton);
                    if menu {
                        ui.close();
                    }
                }
            }
        };
        if width < 1510. {
            group(ui, "新建图层", |ui| {
                ui.menu_button("骨架起稿…", |ui| add(ui, 0..5, true));
            });
        } else {
            group(ui, "新建点线图层", |ui| add(ui, 0..3, false));
            group(ui, "云汀", |ui| add(ui, 3..5, false));
        }
        if self.doc["emitters"][0]["id"] == "empty_canvas" {
            group(ui, "发射练习", |ui| {
                for (i, title) in ["白色爆破", "篝火余烬", "剑锋火星", "连续发射器"]
                    .iter()
                    .enumerate()
                {
                    if button(ui, title) {
                        self.rig_add(title, plume::exercise(i));
                        self.rig.page = 12;
                        self.rig.rest = false;
                        self.select_accent();
                        self.jump([10, 36, 10, 28][i].min(
                            self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1,
                        ));
                    }
                }
            });
        }
        group(ui, "局部编辑", |ui| {
            for (n, label) in [
                "点线",
                "关节",
                "动作",
                "多视角",
                "路径",
                "约束",
                "动作轨",
                "运动分析",
                "姿态",
                "动态 IK",
                "动作库",
                "适配",
                "随动特效",
            ]
            .into_iter()
            .enumerate()
            {
                if super::assembly::hit(ui.selectable_label(self.rig.page == n, label), label) {
                    self.rig.bench.cancel();
                    self.rig.pose.select_tab();
                    self.rig.page = n;
                    self.rig.rest = n < 2;
                    self.running = false;
                }
            }
        });
        let mut plane = |ui: &mut Ui, compact: bool| {
            for (n, label) in ["XY", "YZ", "XZ"].into_iter().enumerate() {
                if ui.selectable_label(self.rig.plane == n, label).clicked() {
                    if compact {
                        ui.close();
                    }
                    self.rig.plane = n;
                    self.camera.pitch = if n == 2 {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        0.
                    };
                    self.camera.yaw = if n == 1 {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        0.
                    };
                }
            }
            if self.rig.page < 11 {
                ui.toggle_value(&mut self.rig.rest, "绑定姿势");
            }
        };
        group(ui, "工作平面", |ui| {
            if width < 1130. {
                ui.menu_button("平面…", |ui| plane(ui, true));
            } else {
                plane(ui, false);
            }
        });
    }
    pub(super) fn rig_inspect(&mut self, ui: &mut Ui) {
        if self.mirror_guide(ui) {
            return;
        }
        if self.rig.page == 11 {
            self.target_shapes(ui);
        }
        let Some(mut s) = self.rig_current() else {
            if self.rig.page != 11 && self.doc["emitters"][0]["id"] == "empty_canvas" {
                ui.heading("动力学练习");
                let mut picked = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, (label, tip)) in [
                        ("风吹余烬", "拖动风向，观察火星转弯"),
                        ("落叶回旋", "移动旋眼，观察落叶随风翻转"),
                        ("灵气归心", "改变阻力，看光点如何停在中心"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if hit(ui.button(label).on_hover_text(tip), label) {
                            picked = Some((i, label));
                        }
                    }
                });
                if let Some((i, label)) = picked {
                    self.rig_add(label, plume::weather::exercise(i));
                    self.rig.page = 12;
                    self.rig.rest = false;
                    self.select_accent();
                    self.jump(
                        [38, 49, 14][i].min(
                            self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1,
                        ),
                    );
                    return;
                }
            }
            ui.label("选择骨架图层，或用上方「单点起稿」开始。");
            for (n, l) in self.doc["emitters"].as_array().unwrap().iter().enumerate() {
                if l["source"]["kind"] == "skeleton"
                    && ui.button(l["label"].as_str().unwrap_or("骨架层")).clicked()
                {
                    self.focus_node(Node::Layer(n));
                    self.rig_open();
                    break;
                }
            }
            return;
        };
        if self.parent.is_none() {
            ui.separator();
            ui.horizontal(|ui| {
                if button(ui, "保存副本") {
                    self.save_button(true);
                }
                if super::assembly::hit(
                    ui.add_enabled(self.exporting.is_none(), egui::Button::new("导出数据包")),
                    "导出数据包",
                ) {
                    self.export();
                }
                ui.small("F6 渲染");
            });
        }
        self.rig.limit(&s);
        ui.small(format!(
            "{} 点 · {} 线 · {} 关节 · 造型 {} 点",
            s.points.len(),
            s.edges.len(),
            s.joints.len(),
            s.count()
        ));
        ui.separator();
        let before = s.clone();
        let root = self.action_root();
        match self.rig.page {
            12 => self.plume_panel(ui, &mut s),
            0 => self.rig.points(ui, &mut s),
            1 => {
                if let Some(t) = self.rig.bones(ui, &mut s, self.tick) {
                    self.jump(t);
                }
            }
            2 => self.rig.actions(
                ui,
                &mut s,
                &root,
                self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32,
            ),
            11 => {
                let d = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
                if let Some(t) = self.rig.bench.panel(ui, &mut s, self.tick, d, &root) {
                    self.jump(t)
                }
                let end = self.rig.bench.duration();
                if end > d
                    && self.parent.is_none()
                    && ui.button(format!("延长时间轴至 {end} 刻")).clicked()
                {
                    self.doc["timeline"]["duration_ticks"] = json!(end);
                    let schedule = &mut self.doc["emitters"][self.selected]["schedule"];
                    if schedule["end_tick"] == d {
                        schedule["end_tick"] = json!(end);
                    }
                }
            }
            8..=10 => {
                let d = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
                if let Some(t) = self.rig.pose.panel(
                    ui,
                    &mut s,
                    (self.rig.page, self.tick, d),
                    &root,
                    &mut self.rig.joint,
                ) {
                    self.jump(t);
                }
                if self.rig.page == 9
                    && let Some(g) = s
                        .animation
                        .as_mut()
                        .and_then(|a| a.take.targets.get_mut(self.rig.pose.target))
                    && g.kind == mcfx::effect::skeleton::animation::Kind::Lock
                    && button(ui, "按当前世界坐标锁定")
                {
                    use mcfx::effect::skeleton::animation::{Key, sample};
                    let id = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
                    let world = self.effect.layer_map(id, self.tick).unwrap().point(sample(
                        &g.keys,
                        self.tick.into(),
                        false,
                    ));
                    let keys = (g.start..g.end)
                        .take(2049)
                        .map(|t| Some(Key::new(t, self.effect.layer_map(id, t)?.local(world)?)))
                        .collect::<Option<Vec<_>>>();
                    self.rig.pose.status = match keys {
                        Some(k) if k.len() <= 2048 => {
                            g.keys = k;
                            "已补偿图层运动。修改外层变换后请重新锁定".into()
                        }
                        _ => "请缩短到 2048 刻内并检查图层是否有零缩放".into(),
                    };
                }
            }
            4..=7 => {
                let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
                if self.rig.page == 4
                    && duration < 260
                    && self.parent.is_none()
                    && button(ui, "延展到 260 刻")
                {
                    self.doc["timeline"]["duration_ticks"] = json!(260);
                    let schedule = &mut self.doc["emitters"][self.selected]["schedule"];
                    if schedule["end_tick"] == duration {
                        schedule["end_tick"] = json!(260);
                    }
                }
                if self.rig.page == 7
                    && let Some(t) = self.rig.pose.analyze(ui, &s, duration)
                {
                    self.jump(t)
                }
                if let Some(t) =
                    self.rig
                        .score
                        .panel(ui, &mut s, self.rig.page, self.tick, duration, &root)
                {
                    self.jump(t);
                }
            }
            _ => {
                if button(ui, "三面保护") {
                    s.views = [true; 3];
                }
                number(ui, "目标间距", &mut s.gap, 0.01, 0.8);
                let frame = s.frame(self.tick);
                let counts = frame.remaining(s.gap);
                for (i, label) in ["正面 XY", "侧面 YZ", "俯视 XZ"].into_iter().enumerate() {
                    ui.checkbox(&mut s.views[i], label);
                    ui.small(format!("过近点对　{} → {}", frame.overlaps[i], counts[i]));
                }
                ui.colored_label(
                    MINT,
                    format!(
                        "重点保留 {} / {}",
                        frame.keep.iter().filter(|&&v| v).count(),
                        frame.keep.len()
                    ),
                );
                ui.colored_label(DIM,"按局部投影估算。小幅分开挤在一起的点，金圈优先保留。实际机位请用 Observer 复核。");
            }
        }
        if before != s {
            self.doc["emitters"][self.selected]["source"]["settings"] = json!(s);
        }
        if self.rig.rest {
            ui.colored_label(DIM, "亮点为实际输出，编辑手柄显示绑定姿势。");
        }
    }
}
