//! Independent projectile document. A snapshot includes its event Patterns.
mod chain;
use super::*;
use desk::{choice, pair, slider};
use egui::{DragValue, Frame, Key, ScrollArea};
use mcfx::{
    flight::{Event, Flight, Motion, Playback, Stamp, Target, Trail, V, add},
    observer::{Profile, Request},
};

const TABS: [&str; 7] = ["弹道", "拖尾", "碰撞", "事件", "测试", "发布", "编排"];
const BLUE: Color32 = Color32::from_rgb(109, 177, 255);
type Job = mpsc::Receiver<Result<(PathBuf, String)>>;

pub(super) struct StudioFlight {
    pub(super) doc: Flight,
    pub(super) saved: Flight,
    run: Playback,
    undo: Vec<Flight>,
    redo: Vec<Flight>,
    gesture: Option<Flight>,
    slot: usize,
    tab: usize,
    event: Event,
    hook: String,
    route: chain::Editor,
    target: usize,
    held: Option<usize>,
    camera: Camera,
    player: Simulation,
    atlas: Option<Atlas>,
    large: bool,
    marks: bool,
    t: u32,
    playing: bool,
    tick_ms: u64,
    clock: Instant,
    confirm: Option<bool>,
    error: Option<String>,
    job: Option<Job>,
    workspace: String,
    last: Option<PathBuf>,
    report: String,
}

fn lens(doc: &Flight, run: &Playback) -> Camera {
    let mut lo = [-2., 0., -3.];
    let mut hi = [2., 1., 3.];
    let mut handles = Vec::new();
    for shot in &doc.shots {
        if let Some(z) = shot.wall.filter(|_| shot.blocks) {
            handles.extend([
                add(shot.offset, [-1.5, 0., z]),
                add(shot.offset, [1.5, 2.5, z]),
            ]);
        }
        for target in &shot.targets {
            handles.extend([add(shot.offset, target.from), add(shot.offset, target.to)]);
        }
        if shot.motion == Motion::Bezier {
            handles.extend(shot.curve.map(|p| add(shot.origin(), shot.control(p))));
        }
    }
    for p in run.paths.iter().flatten().chain(&handles) {
        for j in 0..3 {
            lo[j] = p[j].min(lo[j]);
            hi[j] = p[j].max(hi[j]);
        }
    }
    let extent = (hi[0] - lo[0])
        .max(hi[2] - lo[2])
        .max(hi[1] - lo[1])
        .max(7.);
    Camera {
        yaw: -0.32,
        pitch: if run.paths.len() > 1 { 1.22 } else { 0.79 },
        zoom: (if run.paths.len() == 1 { 5.6 } else { 6.4 } / extent as f32).clamp(0.035, 1.),
        target: std::array::from_fn(|j| ((lo[j] + hi[j]) * 0.5) as f32),
    }
}
fn snapshot(doc: &Flight, root: &Path) -> Result<PathBuf> {
    let data = serde_json::to_vec_pretty(doc)?;
    Flight::parse(&data)?;
    let dir = arena::folder(root, &doc.id)?;
    let path = dir.join(format!("{}.flight.json", doc.id));
    recovery::install_new(&path, &data)?;
    Ok(path)
}
fn namespace(doc: &Flight) -> String {
    if doc.id.len() <= 7 {
        format!("fx{}", doc.id)
    } else {
        format!("fx{}", &pack::hash(doc.id.as_bytes())[..7])
    }
}
impl StudioFlight {
    pub(super) fn new(doc: Flight, root: &Path) -> Result<Self> {
        let run = doc.simulate()?;
        let camera = lens(&doc, &run);
        let linked = !doc.chain.assets.is_empty();
        let t = if linked {
            run.rows
                .iter()
                .position(|r| r.chain.spawned > 0)
                .map_or(0, |t| (t + 4).min(run.rows.len() - 1) as u32)
        } else {
            run.rows.iter().rposition(|r| r.active > 0).unwrap_or(0) as u32 / 2
        };
        let mut s = Self {
            saved: doc.clone(),
            doc,
            run,
            undo: vec![],
            redo: vec![],
            gesture: None,
            slot: 0,
            tab: if linked { 6 } else { 0 },
            route: Default::default(),
            event: Event::Hit,
            hook: String::new(),
            target: 0,
            held: None,
            camera,
            player: Default::default(),
            atlas: None,
            large: false,
            marks: true,
            t,
            playing: false,
            tick_ms: 50,
            clock: Instant::now(),
            confirm: None,
            error: None,
            job: None,
            workspace: observer::workspace(root),
            last: None,
            report: String::new(),
        };
        s.sync();
        Ok(s)
    }
    #[cfg(test)]
    pub(super) fn demo(tab: &str, t: u32, root: &Path) -> Result<Self> {
        let mut editor = Self::new(
            if tab == "flightchain" {
                Flight::chain_group(6, false)
            } else if tab == "flightcost" {
                Flight::group(6, false)
            } else {
                Flight::preset(1)
            },
            root,
        )?;
        editor.tab = match tab {
            "flightcost" => 4,
            "flightchain" => 6,
            _ => 2,
        };
        if tab == "flightchain" {
            editor.slot = 5;
            editor.route = Default::default();
            editor.sync();
        }
        editor.t = t.min(editor.doc.period() - 1);
        Ok(editor)
    }
    fn sync(&mut self) {
        self.slot = self.slot.min(self.doc.shots.len() - 1);
        let s = &self.doc.shots[self.slot];
        self.route.sync(&self.doc, self.slot);
        self.target = self.target.min(s.targets.len().saturating_sub(1));
        self.hook = s.callbacks.get(&self.event).cloned().unwrap_or_default();
    }
    fn update(&mut self, old: Flight) {
        if old == self.doc {
            return;
        }
        self.doc.patterns.retain(|name, _| {
            self.doc
                .shots
                .iter()
                .any(|s| s.stamps.values().any(|p| &p.pattern == name))
        });
        match self.doc.simulate() {
            Ok(run) => {
                let refit = self.doc.shots.len() != old.shots.len();
                if self.gesture.is_none() {
                    self.gesture = Some(old);
                }
                self.redo.clear();
                self.run = run;
                self.player = Default::default();
                self.t = self.t.min(self.doc.period() * self.doc.rounds - 1);
                self.playing = false;
                self.last = None;
                self.report.clear();
                self.error = None;
                if refit {
                    self.camera = lens(&self.doc, &self.run);
                }
            }
            Err(e) => {
                self.doc = old;
                self.error = Some(format!("{e:#}"));
            }
        }
        self.sync();
    }
    fn commit(&mut self) {
        if let Some(old) = self.gesture.take()
            && old != self.doc
        {
            if self.undo.len() >= 48 {
                self.undo.remove(0);
            }
            self.undo.push(old);
        }
    }
    fn history(&mut self, back: bool) {
        self.commit();
        let (src, dst) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(prev) = src.pop() {
            dst.push(std::mem::replace(&mut self.doc, prev));
            self.run = self.doc.simulate().expect("validated history");
            self.player = Default::default();
            self.camera = lens(&self.doc, &self.run);
            self.playing = false;
            self.t = self.t.min(self.doc.period() * self.doc.rounds - 1);
            self.report.clear();
            self.last = None;
            self.error = None;
            self.route = Default::default();
            self.sync();
        }
    }
    fn save(&mut self, root: &Path) -> bool {
        match snapshot(&self.doc, root) {
            Ok(p) => {
                self.saved = self.doc.clone();
                self.last = Some(p);
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                false
            }
        }
    }
    fn publish(&mut self, root: &Path, capture: bool) {
        if let Err(e) = recovery::reserve(root, if capture { 192 } else { 64 }) {
            self.error = Some(e.to_string());
            return;
        }
        if self.job.is_some() {
            return;
        }
        let doc = self.doc.clone();
        let root = root.to_owned();
        let workspace = self.workspace.trim().to_owned();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.playing = false;
        self.error = None;
        self.last = None;
        self.report.clear();
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                let pack = doc.compile(&namespace(&doc))?;
                let path = snapshot(&doc, &root)?;
                let dir = path.parent().unwrap();
                let zip = dir.join(format!("{}-1.21.8.zip", doc.id));
                pack.write_zip(&zip, false)?;
                pack.write_zip(&zip, true)?;
                fs::write(
                    dir.join("report.json"),
                    serde_json::to_vec_pretty(&pack.stats)?,
                )?;
                if !capture {
                    return Ok((zip, String::new()));
                }
                let end = doc.period() * doc.rounds;
                let mut shots = vec![0, end - 1, end + 99, doc.period() / 3];
                shots.extend(
                    doc.simulate()?
                        .rows
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| r.contacts.iter().any(|c| c.event != Event::Launch))
                        .map(|(i, _)| i as u32)
                        .take(8),
                );
                shots.sort_unstable();
                shots.dedup();
                let req = Request {
                    workspace,
                    views: vec!["top".into()],
                    runs: 1,
                    aim: 1.,
                    shots,
                };
                let out = dir.join("profile.zip");
                let profile = req.capture(&[zip], &out)?;
                Ok((out, arena::metrics(&profile)))
            })();
            let _ = tx.send(result);
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.job {
            let result = match job.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(_) => Err(anyhow::anyhow!("后台任务中断")),
            };
            self.job = None;
            match result {
                Ok((path, report)) => {
                    self.last = Some(path);
                    self.saved = self.doc.clone();
                    self.report = report;
                    self.error = None;
                }
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
    }
    fn import(&mut self, path: &Path) -> Result<()> {
        if path.extension().is_some_and(|v| v == "zip") {
            let profile = Profile::open(path)?;
            self.report = format!("外部采样，未核对当前版本\n{}", arena::metrics(&profile));
            self.tab = 4;
            return Ok(());
        }
        if self.tab == 6 {
            return self.import_asset(path);
        }
        ensure!(
            self.tab == 3 && path.to_string_lossy().ends_with(".mcfx.json"),
            "请在「事件」选中槽位再拖入 .mcfx.json，或拖入 profile.zip"
        );
        ensure!(fs::metadata(path)?.len() <= 2 << 20, "Pattern 过大");
        let data = fs::read(path)?;
        let fx = Effect::parse(&data)?;
        let max = if self.event == Event::Trail { 8 } else { 128 };
        let mut tick = None;
        for t in 0..fx.lifetimes().len() as u32 {
            let n = fx.frame(t)?.len();
            if (1..=max).contains(&n) {
                tick = Some(t);
                break;
            }
        }
        let tick = tick.with_context(|| format!("没有 1 到 {max} 点的有效帧"))?;
        let pattern = format!("p{}", &pack::hash(&data)[..12]);
        self.doc
            .patterns
            .insert(pattern.clone(), serde_json::from_slice(&data)?);
        self.doc.shots[self.slot]
            .stamps
            .insert(self.event, Stamp { pattern, tick });
        Ok(())
    }
    fn seek(&mut self, t: u32) {
        self.playing = false;
        self.t = t.min(self.doc.period() * self.doc.rounds - 1);
    }
    pub(super) fn draw(&mut self, ctx: &egui::Context, root: &Path, invert: bool) -> Option<bool> {
        self.poll(ctx);
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let enabled = self.job.is_none() && self.confirm.is_none();
        let key = |k| ctx.input(|i| i.key_pressed(k));
        let mut home = false;
        let mut undo = None;
        let mut save = false;
        if enabled && !ctx.wants_keyboard_input() {
            if key(Key::Space) {
                self.playing = !self.playing;
                self.clock = Instant::now();
            }
            if key(Key::F6) || self.large && key(Key::Escape) {
                self.large = !self.large;
            }
            if key(Key::ArrowLeft) {
                self.seek(self.t.saturating_sub(1));
            }
            if key(Key::ArrowRight) {
                self.seek(self.t + 1);
            }
            if ctx.input(|i| i.modifiers.command) {
                save = key(Key::S);
                if key(Key::Z) || key(Key::Y) {
                    undo = Some(key(Key::Z) && !ctx.input(|i| i.modifiers.shift));
                }
            }
        }
        if !self.large {
            egui::TopBottomPanel::top("flight_head")
                .frame(
                    Frame::NONE
                        .fill(BG)
                        .inner_margin(egui::Margin::symmetric(16, 7)),
                )
                .show(ctx, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            home = desk::brand(ui);
                            for i in [0, 1, 2, 3, 6, 4, 5] {
                                let name = TABS[i];
                                if desk::tab(ui, name, i == self.tab, true) {
                                    self.tab = i;
                                }
                            }
                            ui.separator();
                            if ui
                                .add_enabled(!self.undo.is_empty(), Button::new("撤销"))
                                .clicked()
                            {
                                undo = Some(true);
                            }
                            if ui
                                .add_enabled(!self.redo.is_empty(), Button::new("重做"))
                                .clicked()
                            {
                                undo = Some(false);
                            }
                            save |= ui
                                .button(if self.doc == self.saved {
                                    "保存副本"
                                } else {
                                    "保存 *"
                                })
                                .clicked();
                        })
                    });
                });
        }
        if let Some(back) = undo {
            self.history(back);
        }
        if save {
            self.save(root);
        }
        if self.playing && enabled {
            let n = (self.clock.elapsed().as_millis() / self.tick_ms as u128) as u32;
            if n > 0 {
                self.t = (self.t + n) % (self.doc.period() * self.doc.rounds);
                self.clock += Duration::from_millis(n as u64 * self.tick_ms);
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        // Idle playback should not copy embedded Pattern documents every frame.
        let before = ctx
            .input(|i| {
                !i.events.is_empty() || i.pointer.any_down() || !i.raw.dropped_files.is_empty()
            })
            .then(|| self.doc.clone());
        if enabled
            && let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            self.error = self.import(&p).err().map(|e| format!("{e:#}"));
        }
        egui::TopBottomPanel::bottom("flight_load")
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(18, 9)),
            )
            .show(ctx, |ui| {
                if let Some(err) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, err);
                }
                if self.job.is_some() {
                    ui.colored_label(AMBER, "后台任务进行中，采样时请保持 Observer 窗口可见。");
                }
                if let Some(p) = &self.last {
                    ui.colored_label(MINT, format!("已保存  ·  {}", p.display()));
                }
                ui.add_enabled_ui(enabled, |ui| self.timeline(ui));
            });
        if !self.large {
            egui::SidePanel::right("flight_inspector")
                .default_width(332.)
                .width_range(302. ..=450.)
                .frame(Frame::NONE.fill(BG).inner_margin(18.))
                .show(ctx, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        ScrollArea::vertical()
                            .id_salt(("flight", self.tab))
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.inspector(ui, root))
                    });
                });
        }
        // Validate the complete edit before a new lane or target is drawn.
        if let Some(before) = before {
            self.update(before);
        }
        let before = ctx
            .input(|i| i.pointer.primary_down())
            .then(|| self.doc.clone());
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.viewport(ui, invert, enabled));
            });
        if let Some(before) = before {
            self.update(before);
        }
        if !ctx.input(|i| i.pointer.any_down()) {
            self.commit();
        }
        if enabled && (home || closing) {
            self.playing = false;
            if self.doc == self.saved {
                return Some(closing);
            }
            self.confirm = Some(closing);
        }
        let mut leave = None;
        if let Some(exit) = self.confirm {
            egui::Modal::new("leave-flight".into()).show(ctx, |ui| {
                ui.heading("保存飞行作品的改动？");
                ui.label("将写入新的作品目录，保留上一次保存。");
                if let Some(e) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, e);
                }
                ui.horizontal(|ui| {
                    if ui.button("保存并离开").clicked() && self.save(root) {
                        leave = Some(exit);
                    }
                    if ui.button("放弃改动").clicked() {
                        leave = Some(exit);
                    }
                    if ui.button("继续编辑").clicked() {
                        self.confirm = None;
                    }
                });
            });
        }
        leave
    }

    fn inspector(&mut self, ui: &mut Ui, root: &Path) {
        ui.heading(self.doc.label.replace("Ⅲ", "III").replace("Ⅳ", "IV"));
        ui.add_space(8.);
        if self.doc.shots.len() > 1 {
            let old = self.slot;
            egui::ComboBox::from_id_salt("lane")
                .width(ui.available_width())
                .selected_text(format!(
                    "第 {} 路   ·   {}",
                    self.slot + 1,
                    self.doc.shots[self.slot].label
                ))
                .show_ui(ui, |ui| {
                    for (i, s) in self.doc.shots.iter().enumerate() {
                        ui.selectable_value(&mut self.slot, i, format!("{}   {}", i + 1, s.label));
                    }
                });
            if self.slot != old {
                self.route = Default::default();
                self.target = 0;
                self.sync();
            }
        }
        ui.add_space(8.);
        ui.separator();
        ui.add_space(6.);
        match self.tab {
            0 => {
                let s = &mut self.doc.shots[self.slot];
                ui.collapsing("单路名称与预设", |ui| {
                    ui.text_edit_singleline(&mut s.label);
                    ui.colored_label(DIM, "替换当前路的参数与事件，保留训练场位置。");
                    ui.horizontal_wrapped(|ui| {
                        for (i, title) in mcfx::flight::NAMES.into_iter().enumerate() {
                            if ui.button(title).clicked() {
                                let offset = s.offset;
                                *s = mcfx::flight::Shot::preset(i);
                                s.offset = offset;
                            }
                        }
                    });
                });
                ui.strong("运动方式");
                ui.horizontal_wrapped(|ui| {
                    for m in Motion::ALL {
                        ui.selectable_value(&mut s.motion, m, m.title());
                    }
                });
                slider(ui, "发射高度", &mut s.height, 0.1, 8., " 格");
                slider(ui, "水平偏角", &mut s.yaw, -180., 180., "°");
                slider(ui, "仰俯角", &mut s.pitch, -89., 89., "°");
                if s.motion != Motion::Ray {
                    slider(ui, "持续上限", &mut s.ticks, 1, 160, " t");
                }
                if s.motion != Motion::Orbit {
                    slider(
                        ui,
                        match s.motion {
                            Motion::Return => "折返点",
                            Motion::Bezier => "终点距离",
                            _ => "最大射程",
                        },
                        &mut s.range,
                        0.5,
                        48.,
                        " 格",
                    );
                }
                if !matches!(s.motion, Motion::Ray | Motion::Return | Motion::Bezier) {
                    slider(ui, "初速", &mut s.speed, 0.05, 12., " 格/t");
                    slider(ui, "加速度", &mut s.accel, -1., 1., " 格/t²");
                }
                match s.motion {
                    Motion::Arc => slider(ui, "重力", &mut s.gravity, 0., 2., " 格/t²"),
                    Motion::Homing => {
                        slider(ui, "每刻转角上限", &mut s.turn, 0.1, 180., "°");
                        ui.colored_label(
                            if s.targets.is_empty() { AMBER } else { DIM },
                            "预演追踪第一靶。实战发射时锁定目标，丢失后结束。",
                        );
                    }
                    Motion::Bezier => {
                        ui.label("拖动视口的 A、B 调整曲线");
                        for (i, p) in s.curve.iter_mut().enumerate() {
                            xyz(ui, ["A", "B"][i], p, 48.);
                        }
                    }
                    Motion::Orbit => {
                        ui.colored_label(DIM, "前半程绕固定圆心一圈，后半程沿初始方向飞出。");
                    }
                    Motion::Return => {
                        ui.colored_label(DIM, "回到发射点。可在「碰撞」设置再次命中的冷却。");
                    }
                    Motion::Ray => {
                        ui.colored_label(DIM, "单刻扫完整段，先接触的遮挡会截断后续检测。");
                    }
                    _ => {}
                }
                ui.collapsing("训练场位置", |ui| xyz(ui, "偏移", &mut s.offset, 96.));
            }
            1 => {
                let s = &mut self.doc.shots[self.slot];
                ui.strong("拖尾坐标");
                choice(
                    ui,
                    &mut s.trail,
                    &[
                        (Trail::World, "世界空间"),
                        (Trail::Local, "局部尾迹"),
                        (Trail::Off, "关闭"),
                    ],
                );
                if s.trail != Trail::Off {
                    slider(ui, "间距", &mut s.spacing, 0.12, 3., " 格");
                    ui.colored_label(
                        DIM,
                        if s.trail == Trail::World {
                            "沿实际路程等距落点，跨刻保留剩余距离。加速时仍然连续。"
                        } else {
                            "每刻沿当前切线向后发出最多 6 点。已发出的粒子按游戏自身寿命消散。"
                        },
                    );
                }
                ui.add_space(18.);
                let mut rgb = s.color.map(|v| v as f32);
                ui.horizontal(|ui| {
                    ui.strong("默认色");
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        s.color = rgb.map(f64::from);
                    }
                });
                ui.colored_label(DIM, "在「事件」可以单独替换弹体、拖尾及命中反馈。");
            }
            2 => {
                let s = &mut self.doc.shots[self.slot];
                ui.strong("实体接触");
                use mcfx::flight::ccd::Detection;
                egui::ComboBox::from_label("时间采样")
                    .selected_text(s.detection.title())
                    .show_ui(ui, |ui| {
                        for d in [Detection::Sweep, Detection::Snapshot, Detection::Endpoint] {
                            ui.selectable_value(&mut s.detection, d, d.title());
                        }
                    });
                ui.small(match s.detection {
                    Detection::Sweep => "连续检测箭与目标的相对运动，保持帧断开瞬移。",
                    Detection::Snapshot => "固定目标在本刻末的位置，沿箭的整段轨迹检测。",
                    Detection::Endpoint => "只在刻末检测实体，适合点名。高速交错可能漏判。",
                });
                slider(ui, "检测半径", &mut s.radius, 0.15, 2., " 格");
                slider(ui, "最多命中", &mut s.max_hits, 1, 8, " 次");
                if s.max_hits > 1 {
                    slider(ui, "同一目标冷却", &mut s.cooldown, 0, 160, " t");
                    ui.colored_label(DIM, "0 表示每支箭对同一实体只触发一次。");
                }
                ui.checkbox(&mut s.blocks, "检测方块，遮挡优先");
                ui.separator();
                ui.strong("训练场");
                ui.colored_label(DIM, "拖动起点和靶心。训练地面与挡墙只影响预演。");
                if s.blocks {
                    let mut wall = s.wall.is_some();
                    if ui.checkbox(&mut wall, "放置挡墙").changed() {
                        s.wall = wall.then_some(7.);
                    }
                    if let Some(z) = &mut s.wall {
                        slider(ui, "挡墙距离", z, 0.25, 64., " 格");
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    for i in 0..s.targets.len() {
                        ui.selectable_value(&mut self.target, i, format!("靶 {}", i + 1));
                    }
                    if ui
                        .add_enabled(s.targets.len() < 8, Button::new("+ 靶标"))
                        .clicked()
                    {
                        self.target = s.targets.len();
                        let p = [0., 1., 4. + self.target as f64 * 1.5];
                        s.targets.push(Target {
                            from: p,
                            to: p,
                            travel: 12,
                        });
                    }
                });
                if let Some(d) = s.targets.get_mut(self.target) {
                    xyz(ui, "起点", &mut d.from, 64.);
                    xyz(ui, "终点", &mut d.to, 64.);
                    slider(ui, "移动时间", &mut d.travel, 1, 160, " t");
                    if ui.button("移除选中靶标").clicked() {
                        s.targets.remove(self.target);
                    }
                }
            }
            3 => {
                ui.strong("事件槽");
                let old = self.event;
                ui.horizontal_wrapped(|ui| {
                    for e in Event::ALL {
                        ui.selectable_value(&mut self.event, e, e.title());
                    }
                });
                if old != self.event {
                    self.sync();
                }
                if !matches!(self.event, Event::Body | Event::Trail) {
                    let mut jump = None;
                    ui.add_space(6.);
                    for (t, row) in self.run.rows.iter().enumerate() {
                        for c in row
                            .contacts
                            .iter()
                            .filter(|c| c.slot == self.slot + 1 && c.event == self.event)
                        {
                            let who = c.victim.map(|n| format!("靶 {n}  ")).unwrap_or_default();
                            let [x, y, z] = c.pos;
                            if ui
                                .link(format!("{t} t   {who}({x:.2}, {y:.2}, {z:.2})"))
                                .on_hover_text("跳到本轮预演的接触点")
                                .clicked()
                            {
                                jump = Some(t as u32);
                            }
                        }
                    }
                    if let Some(t) = jump {
                        let period = self.doc.period();
                        self.seek(self.t / period * period + t);
                    }
                }
                let s = &mut self.doc.shots[self.slot];
                ui.add_space(12.);
                ui.colored_label(MINT, format!("{}  ·  粒子反馈", self.event.title()));
                if let Some(p) = s.stamps.get_mut(&self.event) {
                    let raw = &self.doc.patterns[&p.pattern];
                    ui.label(raw["label"].as_str().unwrap_or(&p.pattern));
                    ui.horizontal(|ui| {
                        ui.label("采样刻");
                        ui.add(
                            DragValue::new(&mut p.tick).range(
                                0..=raw["timeline"]["duration_ticks"]
                                    .as_u64()
                                    .unwrap_or(1)
                                    .saturating_sub(1) as u32,
                            ),
                        );
                    });
                    if ui.button("恢复默认").clicked() {
                        s.stamps.remove(&self.event);
                    }
                }
                ui.label("把 .mcfx.json 拖到窗口，嵌入一帧 Pattern。");
                ui.colored_label(
                    DIM,
                    "自动选首个合适的非空帧。拖尾限 8 点，其他槽位限 128 点。",
                );
                if !matches!(self.event, Event::Body | Event::Trail) {
                    ui.add_space(16.);
                    ui.separator();
                    ui.strong("游戏回调");
                    ui.label(if self.event == Event::Hit {
                        "@s 为命中的实体，执行位置为接触点。"
                    } else {
                        "@s 为飞行标记，执行位置为事件发生处。"
                    });
                    ui.add(egui::TextEdit::singleline(&mut self.hook).hint_text("my_pack:on_hit"));
                    ui.horizontal(|ui| {
                        if ui.button("应用回调").clicked() {
                            if self.hook.trim().is_empty() {
                                s.callbacks.remove(&self.event);
                            } else {
                                s.callbacks.insert(self.event, self.hook.trim().to_owned());
                            }
                        }
                        if ui.button("清空").clicked() {
                            s.callbacks.remove(&self.event);
                            self.hook.clear();
                        }
                    });
                    ui.colored_label(
                        DIM,
                        format!(
                            "当前  ·  {}",
                            s.callbacks
                                .get(&self.event)
                                .map_or("未绑定", String::as_str)
                        ),
                    );
                    ui.colored_label(
                        AMBER,
                        "仅 live 入口调用。函数由你的数据包提供，请避免重入本引擎。",
                    );
                }
            }
            4 => self.testing(ui, root),
            6 => self.arrange(ui),
            _ => {
                let ns = namespace(&self.doc);
                ui.strong("Java 1.21.8   ·   独立数据包");
                ui.horizontal(|ui| {
                    ui.label("作品名称");
                    ui.text_edit_singleline(&mut self.doc.label);
                });
                ui.horizontal(|ui| {
                    ui.label("作品 ID");
                    ui.text_edit_singleline(&mut self.doc.id);
                });
                ui.colored_label(DIM, "支持小写字母、数字和下划线。更换 ID 可单独安装。");
                ui.label("导出后将 ZIP 放入世界的 datapacks 目录，重载数据包。");
                if ui
                    .add_sized(
                        [ui.available_width(), 40.],
                        Button::new(RichText::new("构建并校验 ZIP").color(INK)).fill(MINT),
                    )
                    .clicked()
                {
                    self.publish(root, false);
                }
                ui.add_space(14.);
                ui.label("训练场   ·   使用模拟靶，不调用外部函数");
                ui.code(format!("/function {ns}:spawn"));
                ui.label("真实实体   ·   在游戏中选择施法者");
                ui.code(format!(
                    "/execute as @s at @s run function {ns}:live/{}",
                    self.slot + 1
                ));
                ui.label(format!("可命中实体加 {ns}.hurt 标签，追踪目标加 {ns}.target。起点采用实体位置，系统默认不造成伤害。"));
                ui.colored_label(DIM, "不同版本使用相同命名空间时，请只安装其中一个。");
                ui.add_space(10.);
                for (i, s) in self.doc.shots.iter().enumerate() {
                    for (e, f) in &s.callbacks {
                        ui.colored_label(AMBER, format!("第 {} 路 · {} → {f}", i + 1, e.title()));
                    }
                }
            }
        }
    }
    fn testing(&mut self, ui: &mut Ui, root: &Path) {
        if !self.doc.chain.assets.is_empty() {
            self.limits(ui);
            ui.separator();
        }
        ui.strong("并发预演");
        ui.colored_label(DIM, "扩展时循环复制当前各路并横向排开。可撤销。");
        ui.horizontal(|ui| {
            for n in [1, 4, 8, 16] {
                if ui
                    .selectable_label(self.doc.shots.len() == n, format!("{n} 路"))
                    .clicked()
                    && n != self.doc.shots.len()
                {
                    let lanes = self.doc.shots.len();
                    self.doc.shots = (0..n)
                        .map(|i| {
                            let mut s =
                                self.doc.shots[if n == 1 { self.slot } else { i % lanes }].clone();
                            s.offset[0] =
                                (i as f64 - (n - 1) as f64 * 0.5) * if n > 8 { 2.2 } else { 4.6 };
                            s
                        })
                        .collect();
                }
            }
        });
        slider(ui, "每轮间隔", &mut self.doc.interval, 1, 200, " t");
        let limit = (2300 / self.doc.period()).min(80);
        slider(ui, "轮次", &mut self.doc.rounds, 1, limit, " 轮");
        slider(ui, "共享粒子预算", &mut self.doc.budget, 1, 2048, " 条/t");
        let v = &self.run.stats;
        pair(
            ui,
            "时长 / 总发射",
            format!("{} t  /  {}", v["duration_ticks"], v["launches"]),
            PAPER,
        );
        pair(
            ui,
            "峰值粒子指令 / 请求",
            format!("{}  /  {}", v["peak_sites"], v["peak_requested"]),
            MINT,
        );
        pair(
            ui,
            "分段检测 / 峰值",
            format!("{}  /  {} 每刻", v["probes"], v["peak_probes"]),
            BLUE,
        );
        pair(
            ui,
            "查块 / 候选实体",
            format!("{}  /  {}", v["block_tests"], v["candidates"]),
            PAPER,
        );
        if v["dropped_sites"] != 0 {
            ui.colored_label(
                AMBER,
                format!(
                    "超出预算，舍弃 {} 点。碰撞事件继续执行。",
                    v["dropped_sites"]
                ),
            );
        }
        ui.separator();
        ui.strong("Observer 实机");
        ui.text_edit_singleline(&mut self.workspace);
        if ui.button("导出并采集俯视机位").clicked() {
            self.publish(root, true);
        }
        ui.colored_label(
            DIM,
            "需要本地实验服和 Observer。也可拖入 profile.zip，查看函数行估算、选择器和帧时间。",
        );
        if !self.report.is_empty() {
            ui.label(&self.report);
        }
    }

    fn timeline(&mut self, ui: &mut Ui) {
        let period = self.doc.period();
        let end = period * self.doc.rounds;
        let index = (self.t % period) as usize;
        if self.tab == 6 && !self.large {
            self.bars(ui);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.playing { "暂停" } else { "播放" })
                .clicked()
            {
                self.playing = !self.playing;
                self.clock = Instant::now();
            }
            if ui.button("回到开头").clicked() {
                self.seek(0);
            }
            let rate = match self.tick_ms {
                50 => "1×",
                100 => "0.5×",
                _ => "0.25×",
            };
            if ui
                .button(rate)
                .on_hover_text("切换预演速度，导出仍为 20 t/s")
                .clicked()
            {
                self.tick_ms = match self.tick_ms {
                    50 => 100,
                    100 => 200,
                    _ => 50,
                };
                self.clock = Instant::now();
            }
            ui.label(format!("{:>4} / {} t", self.t, end));
            if self.doc.rounds > 1 {
                let mut r = self.t / period + 1;
                if ui
                    .add(
                        DragValue::new(&mut r)
                            .range(1..=self.doc.rounds)
                            .suffix(" 轮"),
                    )
                    .changed()
                {
                    self.seek((r - 1) * period + index as u32);
                }
            }
            ui.separator();
            let row = &self.run.rows[index];
            ui.colored_label(MINT, format!("粒子 {} 条", row.commands));
            ui.colored_label(BLUE, format!("分段 {} 次", row.probes));
            ui.colored_label(AMBER, format!("事件 {} 次", row.contacts.len()));
            if row.chain.active > 0 {
                ui.colored_label(
                    MINT,
                    format!("处理 {}  ·  新建 {}", row.chain.active, row.chain.spawned),
                );
            }
            if row.chain.blocked > 0 {
                ui.colored_label(AMBER, format!("已拦截 {}", row.chain.blocked));
            }
            if row.dropped > 0 {
                ui.colored_label(Color32::LIGHT_RED, format!("舍弃 {} 点", row.dropped));
            }
            if ui
                .button(if self.large {
                    "返回编辑  F6"
                } else {
                    "纯净预览  F6"
                })
                .clicked()
            {
                self.large = !self.large;
            }
        });
        ui.add_space(6.);
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 57.), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4., DEEP);
        let w = rect.width() / period as f32;
        let peak = self
            .run
            .rows
            .iter()
            .map(|r| r.commands.max(r.probes))
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        for (i, r) in self.run.rows.iter().enumerate() {
            let x = rect.left() + (i as f32 + 0.5) * w;
            for (j, (a, c)) in [(r.commands, MINT), (r.probes, BLUE)]
                .into_iter()
                .enumerate()
            {
                if a == 0 {
                    continue;
                }
                let a = pos2(x + (j as f32 - 0.5) * w * 0.36, rect.bottom() - 4.);
                p.line_segment(
                    [
                        a,
                        a - vec2(
                            0.,
                            (if j == 0 { r.commands } else { r.probes }) as f32 / peak * 39.,
                        ),
                    ],
                    ((w * 0.31).clamp(1., 18.), c),
                );
            }
            if r.chain.spawned + r.chain.blocked > 0 {
                p.circle_filled(
                    pos2(x, rect.top() + 12.),
                    2.5,
                    if r.chain.blocked > 0 {
                        Color32::LIGHT_RED
                    } else {
                        MINT
                    },
                );
            }
            if !r.contacts.is_empty() {
                p.circle_filled(pos2(x, rect.top() + 6.), 3., AMBER);
            }
            if i == index {
                p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], (1.6, PAPER));
            }
        }
        let tick = |pt: Pos2| (((pt.x - rect.left()) / w).max(0.) as u32).min(period - 1);
        if let Some(pt) = response.interact_pointer_pos() {
            self.seek(self.t / period * period + tick(pt));
        }
        if let Some(pt) = response.hover_pos() {
            let t = tick(pt);
            let row = &self.run.rows[t as usize];
            response.on_hover_ui(|ui| {
                ui.strong(format!(
                    "{} t   ·   活跃 {}",
                    self.t / period * period + t,
                    row.active
                ));
                ui.label(format!(
                    "粒子 {}  /  分段 {}  /  查块 {}  /  候选 {}",
                    row.commands, row.probes, row.block_tests, row.candidates
                ));
                if !row.chain.starts.is_empty() {
                    ui.colored_label(MINT, format!("新建  ·  {}", row.chain.starts.join("  ")));
                }
                if row.chain.blocked > 0 {
                    ui.colored_label(AMBER, format!("上限拦截 {} 次", row.chain.blocked));
                }
                for trace in &row.chain.traces {
                    if let Some(outcome) = trace.outcome {
                        ui.colored_label(
                            BLUE,
                            format!(
                                "第 {} 路  ·  {}  ·  {}",
                                trace.slot,
                                self.doc.chain.assets[&trace.asset].label,
                                outcome.title()
                            ),
                        );
                    }
                }
                for c in &row.contacts {
                    ui.colored_label(AMBER, format!("第 {} 路  ·  {}", c.slot, c.event.title()));
                }
            });
        }
    }
    fn knobs(&self) -> Vec<(usize, V, &'static str)> {
        let s = &self.doc.shots[self.slot];
        let mut pts = vec![(0, s.origin(), "起点")];
        if let Some(d) = s.targets.get(self.target) {
            pts.push((1, add(s.offset, d.from), "靶心"));
            if d.to != d.from {
                pts.push((2, add(s.offset, d.to), "终点"));
            }
        }
        if let Some(z) = s.wall.filter(|_| s.blocks) {
            pts.push((3, add(s.offset, [0., 0., z]), "墙"));
        }
        if s.motion == Motion::Bezier {
            for (i, v) in s.curve.iter().enumerate() {
                pts.push((4 + i, add(s.origin(), s.control(*v)), ["A", "B"][i]));
            }
        }
        pts
    }
    fn drag(&mut self, key: usize, [x, z]: [f64; 2]) {
        let s = &mut self.doc.shots[self.slot];
        let rel = [x - s.offset[0], z - s.offset[2]];
        match key {
            0 => {
                s.offset[0] = x.clamp(-96., 96.);
                s.offset[2] = z.clamp(-96., 96.);
            }
            1 | 2 => {
                let Some(d) = s.targets.get_mut(self.target) else {
                    return;
                };
                let both = d.from == d.to;
                let a = if key == 1 { &mut d.from } else { &mut d.to };
                a[0] = rel[0].clamp(-64., 64.);
                a[2] = rel[1].clamp(-64., 64.);
                if both && key == 1 {
                    d.to = d.from;
                }
            }
            3 => s.wall = Some(rel[1].clamp(0.25, 64.)),
            4 | 5 => {
                let y = s.control(s.curve[key - 4])[1];
                s.curve[key - 4] = s
                    .inverse_control([rel[0], y, rel[1]])
                    .map(|v| v.clamp(-48., 48.));
            }
            _ => {}
        }
    }
    fn viewport(&mut self, ui: &mut Ui, invert: bool, enabled: bool) {
        if !self.large {
            ui.add_space(10.);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(10.);
                let s = &self.doc.shots[self.slot];
                ui.strong(format!("{}   ·   {}", s.label, s.motion.title()));
                let evt = self.run.rows.iter().enumerate().find_map(|(i, r)| {
                    r.contacts
                        .iter()
                        .find(|c| c.slot == self.slot + 1 && c.event != Event::Launch)
                        .map(|c| (i, c.event))
                });
                if let Some((t, e)) = evt
                    && ui
                        .button(RichText::new(format!("{} t  ·  {}", t, e.title())).color(AMBER))
                        .clicked()
                {
                    self.seek(self.t / self.doc.period() * self.doc.period() + t as u32);
                }
                ui.checkbox(&mut self.marks, "辅助线");
                if ui.button("适应视图").clicked() {
                    self.camera = lens(&self.doc, &self.run);
                }
            });
            ui.add_space(6.);
        }
        let (rect, res) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let overlay = !self.large && self.marks;
        let cam = self.camera;
        let knobs = self.knobs();
        if enabled
            && overlay
            && res.drag_started_by(egui::PointerButton::Primary)
            && let Some(start) = ui.input(|i| i.pointer.press_origin())
        {
            self.held = knobs
                .iter()
                .map(|(k, v, _)| (*k, cam.project(rect, v.map(|x| x as f32)).0.distance(start)))
                .filter(|(_, d)| *d <= 16.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|v| v.0);
        }
        if !ui.input(|i| i.pointer.primary_down()) || !overlay {
            self.held = None;
        }
        if enabled && let Some(k) = self.held {
            if let Some(mouse) = res.interact_pointer_pos()
                && let Some((_, v, _)) = knobs.iter().find(|(i, _, _)| *i == k)
            {
                let mut plane = cam;
                plane.target[1] -= v[1] as f32;
                if let Some(xz) = desk::ground(plane, rect, mouse) {
                    self.drag(k, xz);
                }
            }
        } else if enabled {
            self.camera.navigate(&res, invert);
            if res.double_clicked() {
                self.camera = lens(&self.doc, &self.run);
            }
        }
        let p = ui.painter_at(rect);
        let proj = |x: V| cam.project(rect, x.map(|v| v as f32)).0;
        let age = self.t % self.doc.period();
        if overlay {
            let limit = if cam.zoom < 0.4 { 32 } else { 16 };
            for i in -limit..=limit {
                let a = i as f64;
                let b = limit as f64;
                for ends in [[[a, 0., -b], [a, 0., b]], [[-b, 0., a], [b, 0., a]]] {
                    p.line_segment(
                        ends.map(proj),
                        (
                            0.9,
                            if i == 0 {
                                Color32::from_rgb(41, 66, 87)
                            } else {
                                Color32::from_rgb(25, 40, 56)
                            },
                        ),
                    );
                }
            }
            for (idx, (s, path)) in self.doc.shots.iter().zip(&self.run.paths).enumerate() {
                let selected = idx == self.slot;
                let line = if selected {
                    BLUE
                } else {
                    Color32::from_rgb(63, 91, 118)
                };
                p.add(egui::Shape::line(
                    path.iter().copied().map(proj).collect(),
                    (1.25, line),
                ));
                for d in &s.targets {
                    let at = add(s.offset, d.at(age));
                    p.line_segment(
                        [proj(add(s.offset, d.from)), proj(add(s.offset, d.to))],
                        (1.2, AMBER),
                    );
                    let center = proj(at);
                    p.circle_stroke(
                        center,
                        center.distance(proj(add(at, [s.radius, 0., 0.]))).max(4.),
                        (1.5, AMBER),
                    );
                    p.circle_filled(center, 2.5, AMBER);
                }
                if let Some(z) = s.wall.filter(|_| s.blocks) {
                    let corners = [[-1.5, 0., z], [1.5, 0., z], [1.5, 2.5, z], [-1.5, 2.5, z]]
                        .map(|v| proj(add(s.offset, v)));
                    p.add(egui::Shape::convex_polygon(
                        corners.to_vec(),
                        Color32::from_rgba_unmultiplied(233, 117, 94, 28),
                        (1., Color32::from_rgb(163, 94, 86)),
                    ));
                }
                if selected && s.motion == Motion::Bezier {
                    for (point, v) in [s.origin(), add(s.origin(), s.control([0., 0., s.range]))]
                        .into_iter()
                        .zip(s.curve)
                    {
                        p.line_segment(
                            [proj(point), proj(add(s.origin(), s.control(v)))],
                            (1., DIM),
                        );
                    }
                }
            }
        }
        if let Err(e) = self.player.flight(&self.run, self.t, self.doc.rounds) {
            self.error = Some(e.to_string());
        }
        let atlas = self
            .atlas
            .get_or_insert_with(|| Atlas::upload(ui.ctx(), None));
        self.player.paint(ui, rect, cam, atlas);
        if overlay {
            if self.tab == 6 {
                self.draw_branches(&p, age as usize, proj);
            }
            for c in &self.run.rows[age as usize].contacts {
                p.circle_stroke(proj(c.pos), 14., (2., AMBER));
            }
            for (k, v, name) in knobs {
                let pt = proj(v);
                let color = match k {
                    0 => MINT,
                    1 | 2 => AMBER,
                    3 => Color32::LIGHT_RED,
                    _ => BLUE,
                };
                p.circle_filled(pt, 5., color);
                p.circle_stroke(pt, 9., (1.5, color));
                p.text(
                    pt + vec2(12., -12.),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(14.),
                    color,
                );
            }
            p.text(
                rect.left_bottom() + vec2(18., -15.),
                Align2::LEFT_BOTTOM,
                "拖动手柄调整位置    ·    空白处旋转    ·    滚轮缩放    ·    空格播放",
                FontId::proportional(13.),
                DIM,
            );
        }
    }
}
fn xyz(ui: &mut Ui, title: &str, p: &mut V, limit: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(title);
        for (value, k) in p.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add(
                DragValue::new(value)
                    .prefix(k)
                    .range(-limit..=limit)
                    .speed(0.05),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flight_snapshot_and_gestures() -> Result<()> {
        let root = test_directory("flight-edit")?;
        let mut d = StudioFlight::new(Flight::preset(0), &root)?;
        let first = d.doc.clone();
        for x in [1., 2., 3.] {
            let old = d.doc.clone();
            d.drag(1, [x, 5.]);
            d.update(old);
        }
        d.commit();
        assert_eq!(d.undo.len(), 1);
        assert_eq!(d.doc.shots[0].targets[0].from, [3., 1., 11.]);
        assert_eq!(d.doc.shots[0].targets[0].to, [3., 1., 11.]);
        d.history(true);
        assert_eq!(d.doc, first);
        d.history(false);
        assert_ne!(d.doc, first);
        let before = d.doc.clone();
        d.tab = 3;
        d.import(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/wisp.mcfx.json"))?;
        d.update(before);
        assert_eq!(d.doc.patterns.len(), 1);
        assert!(d.save(&root));
        let path = d.last.clone().unwrap();
        let mut flow = Flow::start(root.clone(), None)?;
        flow.open(&path)?;
        assert_eq!(flow.flight.unwrap().doc, d.doc);
        assert!(d.save(&root));
        assert_ne!(d.last.as_ref(), Some(&path));
        let old = d.doc.clone();
        d.doc.shots[0].ticks = 0;
        d.update(old);
        assert_eq!(d.doc, d.saved);
        assert!(d.error.is_some());
        fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn flight_tabs_and_exit_guard() -> Result<()> {
        let root = test_directory("flight-tabs")?;
        let ctx = egui::Context::default();
        for doc in [
            Flight::preset(1),
            Flight::group(16, true),
            Flight::chain_group(6, false),
        ] {
            let mut d = StudioFlight::new(doc, &root)?;
            for i in 0..TABS.len() + 1 {
                d.tab = i.min(TABS.len() - 1);
                let mut raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(940., 640.))),
                    ..Default::default()
                };
                if i == TABS.len() {
                    d.doc.budget = 150;
                    raw.viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .events
                        .push(egui::ViewportEvent::Close);
                }
                let _ = ctx.run(raw, |ctx| assert!(d.draw(ctx, &root, false).is_none()));
                assert!(d.error.is_none(), "{:?}", d.error);
                assert_eq!(d.confirm, (i == TABS.len()).then_some(true));
            }
        }
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
