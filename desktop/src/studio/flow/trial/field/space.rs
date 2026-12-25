use super::*;
use mcfx::observer::Terrain;
use mcfx::trial::space::{Check, Ease, Face, Key as Knot, Obstacle, Source, Turn};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    #[default]
    Roles,
    Motion,
    Map,
    Bind,
    Guide,
    Collision,
    Debug,
}
pub(super) struct Spatial {
    pub tool: Tool,
    pub checks: Vec<Check>,
    pub selected: usize,
    pub tile: usize,
    pub moving: Option<(usize, egui::Vec2)>,
    pub time: Option<(usize, usize, u32)>,
    region: [i32; 6],
    local_world: bool,
    scan: Option<mpsc::Receiver<Result<Terrain>>>,
    result: Option<Terrain>,
    message: String,
}
impl Default for Spatial {
    fn default() -> Self {
        Self {
            tool: Tool::Roles,
            checks: vec![],
            selected: 0,
            tile: 0,
            moving: None,
            time: None,
            region: [0, -60, 0, 8, 1, 6],
            local_world: false,
            scan: None,
            result: None,
            message: String::new(),
        }
    }
}
fn vector(ui: &mut Ui, p: &mut [f64; 3], limit: f64) {
    ui.horizontal_wrapped(|ui| {
        for (x, k) in p.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add(
                DragValue::new(x)
                    .speed(0.05)
                    .range(-limit..=limit)
                    .max_decimals(2)
                    .prefix(k),
            );
        }
    });
}
fn xyz(p: [f64; 3]) -> String {
    let p = p.map(|n| if n.abs() < 0.005 { 0. } else { n });
    format!("{:.2}   {:.2}   {:.2}", p[0], p[1], p[2])
}
pub(super) fn add_key(a: &mut Actor, t: u32) {
    if a.keys.len() >= 96 || t > 959 || a.keys.iter().any(|k| k.tick == t) {
        return;
    }
    let p = a.sample(t);
    a.put(Knot {
        tick: t,
        yaw: p.yaw,
        pos: p.pos,
        ease: Ease::Linear,
    });
}
fn heading(v: Face, f: &Field) -> String {
    match v {
        Face::Keys => "关键帧".into(),
        Face::Velocity => "运动方向".into(),
        Face::Look(j) => f
            .actors
            .get(j)
            .map_or("已移除".into(), |t| format!("面向 {}", t.name)),
    }
}
impl Editor {
    pub(super) fn apply_terrain(&mut self) {
        let Some(field) = &mut self.doc.field else {
            return;
        };
        let s = &mut self.arena.space;
        let Some(data) = s.result.take() else { return };
        field.space.obstacles = data.boxes;
        s.tile = 0;
        self.fit_actors();
    }
    pub(in crate::studio::flow::trial) fn terrain_file(&mut self, path: &Path) -> Result<()> {
        ensure!(self.doc.field.is_some(), "请先转为共享战场");
        ensure!(
            fs::metadata(path)?.len() <= 128 * 1024,
            "场地文件超过 128 KiB"
        );
        let data = Terrain::parse(&fs::read(path)?)?;
        self.playing = false;
        self.page = 3;
        let s = &mut self.arena.space;
        s.tool = Tool::Map;
        s.scan = None;
        s.message.clear();
        s.result = Some(data);
        self.note = "场地快照已读入，请在场地页确认替换".into();
        Ok(())
    }
    pub(in crate::studio::flow::trial) fn battlefield(&mut self, ui: &mut Ui) {
        let c = &mut self.arena;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding.x = 5.;
            for (tool, name) in [
                (Tool::Roles, "角色"),
                (Tool::Motion, "走位"),
                (Tool::Map, "场地"),
                (Tool::Bind, "绑定"),
                (Tool::Guide, "预警"),
                (Tool::Collision, "碰撞"),
                (Tool::Debug, "检查"),
            ] {
                ui.selectable_value(&mut c.space.tool, tool, name);
            }
        });
        ui.separator();
        match c.space.tool {
            Tool::Roles => self.characters(ui),
            Tool::Motion => self.motion(ui),
            Tool::Map => self.scenery(ui),
            Tool::Bind => self.attach(ui),
            Tool::Guide => self.guides(ui),
            Tool::Collision => self.collision(ui),
            Tool::Debug => self.checks(ui),
        }
    }
    fn motion(&mut self, ui: &mut Ui) {
        let f = self.doc.field.as_mut().unwrap();
        let c = &mut self.arena;
        ui.horizontal_wrapped(|ui| {
            ui.strong("运动轨道");
            egui::ComboBox::from_id_salt("who_moves")
                .selected_text(&f.actors[c.owner].name)
                .show_ui(ui, |ui| {
                    for (j, a) in f.actors.iter().enumerate() {
                        ui.selectable_value(&mut c.owner, j, &a.name);
                    }
                });
        });
        if c.aim == Some(c.owner) {
            c.aim = None
        }
        let mut face = f.actors[c.owner].face;
        egui::ComboBox::from_label("朝向")
            .selected_text(heading(face, f))
            .show_ui(ui, |ui| {
                for m in [Face::Keys, Face::Velocity].into_iter().chain(
                    (0..f.actors.len())
                        .filter(|&v| v != c.owner)
                        .map(Face::Look),
                ) {
                    ui.selectable_value(&mut face, m, heading(m, f));
                }
            });
        let a = &mut f.actors[c.owner];
        a.face = face;
        let mut cursor = self.t;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(DragValue::new(&mut cursor).range(0..=959).suffix(" t"))
                .changed()
            {
                self.t = cursor;
                self.playing = false;
            }
            if ui
                .add_enabled(
                    a.keys.len() < 96 && self.t < 960,
                    Button::new("+ 关键帧  K"),
                )
                .clicked()
            {
                add_key(a, self.t);
            }
            ui.small(format!("{} / 96", a.keys.len()));
        });
        ui.small("拖动角色在当前刻落帧，拖动时间轴菱形改时间。录制时可边走边施法。");
        let ix = a.keys.iter().position(|v| v.tick == self.t);
        ui.separator();
        if let Some(j) = ix {
            ui.strong(format!("关键帧 {}   ·   {} t", j + 1, self.t));
            let k = &mut a.keys[j];
            vector(ui, &mut k.pos, 30.);
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled(
                    face == Face::Keys,
                    DragValue::new(&mut k.yaw).suffix("°").range(-180.0..=180.),
                );
                let list = [
                    (Ease::Linear, "匀速"),
                    (Ease::Hold, "保持后跳转"),
                    (Ease::In, "加速"),
                    (Ease::Out, "减速"),
                    (Ease::Smooth, "平滑"),
                ];
                egui::ComboBox::from_id_salt("motion_curve")
                    .selected_text(list.iter().find(|x| x.0 == k.ease).unwrap().1)
                    .show_ui(ui, |ui| {
                        for (e, n) in list {
                            ui.selectable_value(&mut k.ease, e, n);
                        }
                    });
            });
            if ui.small_button("删除当前帧   Del").clicked() {
                a.keys.remove(j);
            }
        } else {
            let pose = a.sample(self.t);
            ui.label(format!("采样位置   {}", xyz(pose.pos)));
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button("起点").clicked() {
                self.t = 0;
                self.playing = false
            }
            for k in &a.keys {
                if ui
                    .selectable_label(self.t == k.tick, format!("{} t", k.tick))
                    .clicked()
                {
                    self.t = k.tick;
                    self.playing = false
                }
            }
        });
        if ui.button("清空运动帧，恢复起终点").clicked() {
            a.keys.clear();
            a.face = Face::Keys;
        }
    }
    fn scenery(&mut self, ui: &mut Ui) {
        let s = &mut self.arena.space;
        let list = &mut self.doc.field.as_mut().unwrap().space.obstacles;
        ui.horizontal(|ui| {
            ui.strong("战场地形");
            ui.label(format!("{} / 128", list.len()));
        });
        ui.small("拖动中心手柄平移。排练使用虚拟障碍，正式游戏读取实际方块。");
        ui.add_enabled_ui(list.len() < 128, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, min, max) in [
                    ("+ 墙", [-2, 0, -3], [2, 3, -2]),
                    ("+ 柱", [2, 0, 0], [3, 4, 1]),
                    ("+ 平台", [-3, -1, -3], [3, 0, 3]),
                ] {
                    if ui.button(label).clicked() {
                        s.tile = list.len();
                        list.push(Obstacle {
                            min,
                            max,
                            solid: true,
                            profile: Default::default(),
                        });
                    }
                }
            });
        });
        if !list.is_empty() {
            s.tile = s.tile.min(list.len() - 1);
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("current_box")
                    .selected_text(format!("障碍 {}", s.tile + 1))
                    .show_ui(ui, |ui| {
                        for (i, b) in list.iter().enumerate() {
                            ui.selectable_value(&mut s.tile, i, format!("#{}  {:?}", i + 1, b.min));
                        }
                    });
                if ui
                    .add_enabled(list.len() < 128, Button::new("复制"))
                    .clicked()
                {
                    let mut b = list[s.tile];
                    b.translate([1, 0, 1]);
                    s.tile = list.len();
                    list.push(b);
                }
            });
            let b = &mut list[s.tile];
            egui::ComboBox::from_label("碰撞形状")
                .selected_text(b.profile.title())
                .show_ui(ui, |ui| {
                    for shape in mcfx::trial::space::Profile::ALL {
                        ui.selectable_value(&mut b.profile, shape, shape.title());
                    }
                });
            for (label, size) in [("左下角", false), ("尺寸", true)] {
                ui.label(label);
                ui.horizontal_wrapped(|ui| {
                    for (j, axis) in ["X ", "Y ", "Z "].into_iter().enumerate() {
                        let mut w = b.max[j] - b.min[j];
                        if size {
                            ui.add(DragValue::new(&mut w).prefix(axis).range(1..=64 - b.min[j]));
                        } else {
                            ui.add(
                                DragValue::new(&mut b.min[j])
                                    .prefix(axis)
                                    .range(-64..=64 - w),
                            );
                        }
                        b.max[j] = b.min[j] + w;
                    }
                });
            }
            let delete = ui
                .horizontal_wrapped(|ui| {
                    ui.checkbox(&mut b.solid, "阻挡");
                    ui.button("移除障碍").clicked()
                })
                .inner;
            if delete {
                list.remove(s.tile);
            }
        }
        ui.separator();
        ui.strong("从 Observer 导入场地");
        ui.small("也可将 .terrain.json 拖入战场，确认后替换。");
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut s.local_world, false, "实验服");
            ui.selectable_value(&mut s.local_world, true, "已打开的单人世界");
        });
        ui.label("游戏基准点   X / Y / Z");
        ui.horizontal_wrapped(|ui| {
            for (j, k) in ["X ", "Y ", "Z "].into_iter().enumerate() {
                ui.add(DragValue::new(&mut s.region[j]).prefix(k).range(if j == 1 {
                    -64..=319
                } else {
                    -29999900..=29999900
                }));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut s.region[3])
                    .prefix("半径 ")
                    .range(1..=32),
            );
            ui.add(DragValue::new(&mut s.region[4]).prefix("下 ").range(0..=31));
            let limit = 31 - s.region[4];
            ui.add(
                DragValue::new(&mut s.region[5])
                    .prefix("上 ")
                    .range(0..=limit),
            );
        });
        ui.collapsing("本机工作区", |ui| {
            ui.text_edit_singleline(&mut self.workspace);
        });
        ui.small("读取已加载的 1.21.8 区块。忽略空气和水，其余按整格处理。中心映射到视口原点。");
        if ui
            .add_enabled(s.scan.is_none(), Button::new("采集场地"))
            .clicked()
        {
            let root = self.workspace.trim().to_owned();
            let args = s.region;
            let local = s.local_world;
            let (tx, rx) = mpsc::channel();
            s.scan = Some(rx);
            s.result = None;
            s.message.clear();
            std::thread::spawn(move || {
                let _ = tx.send(Terrain::scan(&root, args, local));
            });
        }
        if let Some(scan) = &s.scan {
            match scan.try_recv() {
                Ok(Ok(data)) => {
                    s.result = Some(data);
                    s.scan = None;
                }
                Ok(Err(e)) => {
                    s.message = format!("{e:#}");
                    s.scan = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx().request_repaint_after(Duration::from_millis(150));
                }
                Err(_) => {
                    s.message = "采集线程退出".into();
                    s.scan = None;
                }
            }
        }
        if !s.message.is_empty() {
            ui.colored_label(AMBER, &s.message);
        }
        if let Some(data) = &s.result {
            ui.label(format!(
                "{}  ·  {} 格 → {} 个长方体",
                data.world,
                data.count,
                data.boxes.len()
            ));
            if ui.button("替换场地并取景   ·   可撤销").clicked() {
                self.apply_terrain();
            }
        }
    }
    fn attach(&mut self, ui: &mut Ui) {
        ui.strong("轨道空间绑定");
        ui.horizontal_wrapped(|ui| {
            for (j, s) in self.doc.slots.iter().enumerate() {
                if s.enabled {
                    ui.selectable_value(&mut self.slot, j, &s.id);
                }
            }
        });
        let id = &self.doc.slots[self.slot].id;
        let field = self.doc.field.as_mut().unwrap();
        conditions(ui, field, id);
        ui.separator();
        let Some(skill) = self.plan.as_ref().and_then(|p| p.score.doc.skills.get(id)) else {
            if ui.button("清除该技能的绑定").clicked() {
                field.space.bindings.remove(id);
            }
            return;
        };
        ui.small("默认继承上游事件位置。需要转身或跟随时，分别绑定外观与判定轨。");
        for k in skill.tracks.iter().filter(|k| k.enabled) {
            if skill.warning_for(&k.id).is_some() {
                ui.small(format!("{}  ·  沿用预警的最终位置和方向", k.label));
                continue;
            }
            let prior = field
                .space
                .bindings
                .get(id)
                .and_then(|v| v.get(&k.id))
                .copied();
            ui.push_id(&k.id, |ui| {
                let mut enabled = prior.is_some();
                ui.checkbox(
                    &mut enabled,
                    format!("{}    ·    {}", k.label, k.action.title()),
                );
                if enabled {
                    let mut b = prior.unwrap_or_default();
                    ui.horizontal_wrapped(|ui| {
                        ui.label("位置");
                        for (v, name) in [
                            (Source::Caster, "施法者"),
                            (Source::Target, "目标"),
                            (Source::Start, "起手点"),
                            (Source::Victim, "受击者"),
                            (Source::Event, "事件点"),
                        ] {
                            ui.selectable_value(&mut b.source, v, name);
                        }
                        if k.on == mcfx::skill::Signal::Start
                            && k.after.as_ref().is_some_and(|id| {
                                skill.tracks.iter().any(|p| {
                                    &p.id == id
                                        && matches!(
                                            p.action,
                                            mcfx::skill::Action::Projectile { .. }
                                        )
                                })
                            })
                        {
                            ui.selectable_value(&mut b.source, Source::Projectile, "父飞行物");
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("朝向");
                        for (v, name) in [
                            (Turn::Caster, "施法者"),
                            (Turn::Target, "目标"),
                            (Turn::World, "世界"),
                            (Turn::Event, "事件"),
                        ] {
                            ui.selectable_value(&mut b.turn, v, name);
                        }
                    });
                    vector(ui, &mut b.offset, 32.);
                    ui.horizontal_wrapped(|ui| {
                        if b.source == Source::Event
                            || matches!(k.action, mcfx::skill::Action::Projectile { .. })
                        {
                            ui.small("起效时取样");
                        } else {
                            let mut locked = b.lock.is_some();
                            if ui.checkbox(&mut locked, "定时锁定").changed() {
                                b.lock = locked.then_some(0);
                            }
                            if let Some(t) = &mut b.lock {
                                ui.add(DragValue::new(t).range(0..=959).suffix(" t 后"));
                            }
                        }
                        ui.checkbox(&mut b.ground, "投到地面");
                    });
                    if prior != Some(b) {
                        field
                            .space
                            .bindings
                            .entry(id.clone())
                            .or_default()
                            .insert(k.id.clone(), b);
                    }
                    ui.separator();
                } else if prior.is_some()
                    && let Some(map) = field.space.bindings.get_mut(id)
                {
                    map.remove(&k.id);
                    if map.is_empty() {
                        field.space.bindings.remove(id);
                    }
                }
            });
        }
    }
    fn checks(&mut self, ui: &mut Ui) {
        ui.strong("空间调试器");
        if let Some(a) = &self.audit {
            ui.label(a.summary());
            if let Some((Some(t), _)) = &a.first
                && ui.button("跳到实机首个差异").clicked()
            {
                self.t = *t;
                self.playing = false;
            }
        }
        let s = &mut self.arena.space;
        if s.checks.is_empty() {
            ui.small("录入施法后可在这里检查飞行物接触与区域判定。");
            return;
        }
        let j = s
            .checks
            .iter()
            .position(|v| v.tick == self.t && v.input == self.focus)
            .unwrap_or_else(|| {
                s.checks
                    .iter()
                    .position(|v| v.tick >= self.t)
                    .unwrap_or(s.checks.len() - 1)
            });
        if s.checks.get(s.selected).is_none_or(|v| v.tick != self.t) {
            s.selected = j
        }
        let a = &s.checks[s.selected];
        let mut pick = None;
        let field = self.doc.field.as_ref().unwrap();
        let dist = a
            .point
            .into_iter()
            .zip(a.from)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f64>()
            .sqrt();
        let who = a
            .target
            .and_then(|j| field.actors.get(j))
            .map_or("无", |a| &a.name);
        ui.horizontal(|ui| {
            ui.colored_label(
                if a.obstacle.is_some() { AMBER } else { MINT },
                format!("{} t   {}", a.tick, a.reason),
            );
            if ui.small_button("定位").clicked() {
                pick = Some(s.selected);
            }
        });
        ui.label(format!("轨道  {}    目标  {who}", a.track));
        if let Some(k) = a.obstacle {
            ui.colored_label(AMBER, format!("障碍 #{}", k + 1));
        }
        ui.label(format!(
            "起点   {}\n落点   {}\n直线距离   {dist:.2} 格",
            xyz(a.from),
            xyz(a.point)
        ));
        if a.vector != [0.; 3] {
            ui.label(format!("方向   {}", xyz(a.vector)));
        }
        if let Some(plan) = &self.plan {
            let rows = plan.score.lanes.iter().flat_map(|l| &l.run.playback.rows);
            let (steps, blocks, targets) = rows.fold((0, 0, 0), |(p, b, n), r| {
                (p + r.probes, b + r.block_tests, n + r.candidates)
            });
            ui.small(format!("弹道分段 {steps}   查块 {blocks}   候选 {targets}"));
        }
        ui.separator();
        for (i, v) in s.checks.iter().enumerate() {
            if ui
                .selectable_label(
                    i == s.selected,
                    format!(
                        "{} t    #{}   {}    {}",
                        v.tick,
                        v.input + 1,
                        v.track,
                        v.reason
                    ),
                )
                .clicked()
            {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            s.selected = i;
            let a = &s.checks[i];
            self.t = a.tick;
            self.focus = a.input;
            self.playing = false;
            if let Some(input) = field.inputs.get(a.input) {
                self.arena.owner = input.actor;
                self.arena.aim = a.target;
                if let Some(j) = self.doc.slots.iter().position(|k| k.id == input.skill) {
                    self.slot = j;
                }
            }
        }
    }
}

impl Editor {
    pub(in crate::studio::flow::trial) fn paint_scenery(&self, p: &egui::Painter, r: Rect) {
        let Some(f) = &self.doc.field else { return };
        let s = &self.arena.space;
        let project = |v: [f64; 3]| self.camera.project(r, v.map(|v| v as f32)).0;
        for (i, o) in f.space.obstacles.iter().enumerate() {
            let chosen = self.page == 3 && s.tool == Tool::Map && s.tile == i;
            let blocked = s.tool == Tool::Debug
                && s.checks
                    .iter()
                    .any(|a| a.tick == self.t && a.obstacle == Some(i));
            let color = if chosen {
                AMBER
            } else if blocked {
                Color32::LIGHT_RED
            } else if !o.solid {
                MINT
            } else {
                Color32::from_rgb(109, 153, 196)
            };
            for (lo, hi) in o.parts() {
                let corners: [Pos2; 8] = std::array::from_fn(|n| {
                    project(std::array::from_fn(|k| {
                        if n & (1 << k) == 0 { lo[k] } else { hi[k] }
                    }))
                });
                for face in [
                    [2, 3, 7, 6],
                    [4, 5, 7, 6],
                    [0, 4, 6, 2],
                    [1, 5, 7, 3],
                    [0, 1, 3, 2],
                ] {
                    p.add(egui::Shape::convex_polygon(
                        face.map(|j| corners[j]).to_vec(),
                        color.gamma_multiply(if chosen { 0.22 } else { 0.11 }),
                        (1., color.gamma_multiply(0.62)),
                    ));
                }
            }
            if s.tool == Tool::Map && self.page == 3 {
                let pos = project(o.center());
                p.circle_filled(pos, 11., BG);
                p.circle_stroke(pos, 11., (1.5, color));
                p.text(
                    pos,
                    Align2::CENTER_CENTER,
                    i + 1,
                    FontId::proportional(12.),
                    color,
                );
            }
        }
    }
    pub(super) fn overlay(&self, p: &egui::Painter, r: Rect) {
        let s = &self.arena.space;
        if self.page != 3 || s.tool != Tool::Debug {
            return;
        }
        let project = |v: [f64; 3]| self.camera.project(r, v.map(|v| v as f32)).0;
        if let Some(plan) = &self.plan {
            for l in &plan.score.lanes {
                for path in &l.run.playback.paths {
                    p.add(egui::Shape::line(
                        path.iter()
                            .map(|&v| project(mcfx::flight::add(l.origin, v)))
                            .collect(),
                        (1.3, AMBER),
                    ));
                }
            }
        }
        for (i, a) in s
            .checks
            .iter()
            .enumerate()
            .filter(|(_, a)| a.tick == self.t)
        {
            let color = if a.obstacle.is_some() {
                Color32::LIGHT_RED
            } else if a.reason.contains("命中") {
                MINT
            } else {
                AMBER
            };
            let (width, color) = if s.selected == i {
                (2.6, color)
            } else {
                (0.75, color.gamma_multiply(0.65))
            };
            if let Some((shape, yaw)) = a.region {
                let pivot = mcfx::anchor::Pose { pos: a.from, yaw };
                let edges = (0..=64)
                    .map(|j| project(pivot.world(shape.edge(j as f64 / 64.))))
                    .collect();
                p.add(egui::Shape::line(
                    edges,
                    (width, color.gamma_multiply(0.75)),
                ));
            }
            let end = project(a.point);
            p.line_segment([project(a.from), end], (width, color));
            p.circle_stroke(end, 7., (width, color));
            if s.selected == i {
                if a.vector != [0.; 3] {
                    p.arrow(
                        end,
                        project(mcfx::flight::add(a.point, a.vector)) - end,
                        (width, color),
                    );
                }
                if r.contains(end) && r.width() > 110. && r.height() > 40. {
                    let dx = if end.x > r.center().x { -124. } else { 124. };
                    let dy = if end.y < r.top() + 128. { 64. } else { -64. };
                    let center = (end + vec2(dx, dy))
                        .clamp(r.shrink2(vec2(54., 18.)).min, r.shrink2(vec2(54., 18.)).max);
                    p.line_segment([end, center], (1.1, color));
                    p.rect_filled(Rect::from_center_size(center, vec2(100., 25.)), 5., BG);
                    p.text(
                        center,
                        Align2::CENTER_CENTER,
                        a.reason,
                        FontId::proportional(14.),
                        color,
                    );
                }
            }
        }
    }
}
