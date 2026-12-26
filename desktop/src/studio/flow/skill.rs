//! A single timeline displays both absolute tracks and rehearsed event times.
//! Moving a relative bar edits its delay, never the observed contact time.
mod debug;
pub(super) use debug::zone_editor;
mod warning;
pub(super) use warning::warning_editor;
mod inspector;
mod styles;
mod workbench;
use debug::DebugView;
mod timeline;
use super::*;
use desk::{choice, pair, slider};
use egui::{DragValue, Frame, Key, ScrollArea};
use mcfx::{
    anchor::Region,
    flight::{V, add},
    observer::{Profile, Request, SkillAudit},
    skill::{
        Action as Cue, Binding, Breakpoint, Kind, Mode, Payload, Plan as SkillPlan, Run, Signal,
        Skill, StopOn, Track, Verdict, Zone,
    },
};
type Job = mpsc::Receiver<Result<(PathBuf, String, Option<SkillAudit>)>>;

pub(super) struct StudioSkill {
    pub(super) embedded: bool,
    pub(super) apply: bool,
    pub(super) doc: Skill,
    pub(super) saved: Skill,
    original: Option<Vec<u8>>,
    pub(super) project: Option<Project>,
    plan: SkillPlan,
    run: Run,
    undo: Vec<Skill>,
    redo: Vec<Skill>,
    gesture: Option<Skill>,
    slot: usize,
    tab: usize,
    pub(super) t: u32,
    playing: bool,
    clock: Instant,
    camera: Camera,
    player: Simulation,
    atlas: Option<Atlas>,
    viewer: Option<Viewer>,
    pub(super) watch: bool,
    overlay: bool,
    zoom: f32,
    pan: f32,
    grab: Option<(usize, u32, f32)>,
    speed: u64,
    mode: Mode,
    kind: Kind,
    hook: String,
    project_id: String,
    query: String,
    error: Option<String>,
    confirm: Option<bool>,
    last: Option<PathBuf>,
    job: Option<Job>,
    workspace: String,
    report: String,
    debug: DebugView,
    styles: styles::Editor,
    bench: workbench::Bench,
}
fn lens(run: &Run) -> Camera {
    let mut lo = [-2., 0., -6.];
    let mut hi = [2., 2., -2.];
    for p in run.playback.paths.iter().flatten().chain(
        run.playback
            .rows
            .iter()
            .flat_map(|r| r.sites.iter().map(|s| &s.position)),
    ) {
        for j in 0..3 {
            lo[j] = p[j].min(lo[j]);
            hi[j] = p[j].max(hi[j]);
        }
    }
    let extent = (hi[0] - lo[0])
        .max(hi[2] - lo[2])
        .max(hi[1] - lo[1])
        .max(5.);
    if hi[0] - lo[0] > (hi[2] - lo[2]) * 1.5 {
        // A row of casters is easiest to compare from the front.
        return Camera {
            yaw: -0.06,
            pitch: 0.64,
            zoom: (12.1 / extent as f32).clamp(0.035, 1.35),
            target: std::array::from_fn(|j| ((lo[j] + hi[j]) * 0.5) as f32),
        };
    }
    Camera {
        yaw: if run.playback.paths.len() > 1 {
            -0.22
        } else {
            -1.04
        },
        pitch: if run.playback.paths.len() > 1 {
            1.04
        } else {
            0.69
        },
        zoom: (9.3 / extent as f32).clamp(0.035, 1.35),
        target: std::array::from_fn(|j| ((lo[j] + hi[j]) * 0.5) as f32),
    }
}
fn snapshot(doc: &Skill, root: &Path) -> Result<PathBuf> {
    let bytes = serde_json::to_vec_pretty(doc)?;
    Skill::parse(&bytes)?.resolve(None)?;
    let path = arena::folder(root, &doc.id)?.join(format!("{}.skill.json", doc.id));
    recovery::install_new(&path, &bytes)?;
    Ok(path)
}
impl StudioSkill {
    pub(super) fn new(doc: Skill, project: Option<Project>, root: &Path) -> Result<Self> {
        let plan = doc.resolve(project.as_ref())?;
        let run = plan.simulate()?;
        let camera = lens(&run);
        let slot = doc
            .tracks
            .iter()
            .position(|k| matches!(k.action, Cue::Area { .. } | Cue::Zone(_)))
            .unwrap_or(0);
        let t = run
            .occurrences
            .iter()
            .find(|o| o.track == slot)
            .map_or_else(
                || run.occurrences.last().map_or(0, |o| o.start),
                |o| o.start,
            );
        let slot = doc
            .tracks
            .iter()
            .position(|k| !k.looks.is_empty())
            .unwrap_or(slot);
        let mut s = Self {
            embedded: false,
            apply: false,
            project_id: doc.id.clone(),
            tab: usize::from(doc.tracks.is_empty()),
            saved: doc.clone(),
            doc,
            project,
            original: None,
            plan,
            run,
            camera,
            t,
            slot,
            undo: vec![],
            redo: vec![],
            gesture: None,
            playing: false,
            clock: Instant::now(),
            player: Default::default(),
            atlas: None,
            viewer: None,
            watch: false,
            overlay: true,
            zoom: 1.,
            pan: 0.,
            grab: None,
            speed: 50,
            mode: Mode::Reference,
            kind: Kind::Pattern,
            query: String::new(),
            hook: String::new(),
            error: None,
            confirm: None,
            last: None,
            job: None,
            workspace: observer::workspace(root),
            report: String::new(),
            debug: DebugView::default(),
            styles: Default::default(),
            bench: Default::default(),
        };
        s.select(slot);
        Ok(s)
    }
    pub(super) fn open(path: &Path, root: &Path) -> Result<Self> {
        ensure!(fs::metadata(path)?.len() <= 4 << 20, "技能文件超过 4 MiB");
        let bytes = fs::read(path)?;
        let doc = Skill::parse(&bytes)?;
        let dir = path.parent().context("找不到技能目录")?;
        let project = if dir.ends_with("content/mcfx-skills") {
            let p = Project::open(&dir.join("../.."))?;
            ensure!(
                path.file_name().unwrap().to_string_lossy() == format!("{}.skill.json", doc.id)
                    && p.read_skill(&doc.id)? == bytes,
                "工程技能路径或 ID 不符"
            );
            Some(p)
        } else {
            None
        };
        let mut s = Self::new(doc, project, root)?;
        if s.project.is_some() {
            s.original = Some(bytes);
        }
        Ok(s)
    }
    pub(super) fn source_error(&mut self, msg: String) {
        self.error = Some(msg);
    }
    pub(super) fn source(&self) -> Skill {
        self.plan.doc.clone()
    }
    fn select(&mut self, i: usize) {
        self.debug.event = None;
        self.slot = i.min(self.doc.tracks.len().saturating_sub(1));
        self.hook = match self.doc.tracks.get(self.slot).map(|k| &k.action) {
            Some(Cue::Zone(z)) => z.callback.clone(),
            Some(Cue::Area { callback, .. }) => callback.clone(),
            Some(Cue::Callback { function }) => function.clone(),
            _ => String::new(),
        };
    }
    fn seek(&mut self, t: u32) {
        self.playing = false;
        self.debug.stopped = false;
        self.debug.event = None;
        self.t = t.min(self.plan.period * self.doc.training.rounds - 1);
    }
    fn rebuild(&mut self) -> Result<()> {
        let plan = self.doc.resolve(self.project.as_ref())?;
        let run = plan.simulate()?;
        if self.plan.lanes.len() != plan.lanes.len()
            || self.plan.doc.training.instances != self.doc.training.instances
            || self.plan.doc.tracks.is_empty()
        {
            self.camera = lens(&run);
        }
        self.plan = plan;
        self.run = run;
        self.debug.lane = self
            .debug
            .lane
            .min(self.doc.training.instances as usize - 1);
        self.debug.target = self
            .debug
            .target
            .min(self.doc.training.targets.len().saturating_sub(1));
        self.debug.audit = None;
        self.player = Default::default();
        self.seek(self.t);
        self.error = None;
        self.last = None;
        self.report.clear();
        Ok(())
    }
    fn update(&mut self, before: Skill) {
        if before == self.doc {
            return;
        }
        if let Err(e) = self.rebuild() {
            self.error = Some(format!("{e:#}"));
            self.doc = before;
            self.select(self.slot);
        } else {
            self.gesture.get_or_insert(before);
            self.redo.clear();
        }
    }
    fn commit(&mut self) {
        if let Some(s) = self.gesture.take()
            && s != self.doc
        {
            self.undo.push(s);
            if self.undo.len() > 32 {
                self.undo.remove(0);
            }
        }
    }
    fn history(&mut self, back: bool) {
        self.commit();
        let Some(doc) = (if back { &mut self.undo } else { &mut self.redo }).pop() else {
            return;
        };
        let prev = std::mem::replace(&mut self.doc, doc);
        if let Err(e) = self.rebuild() {
            self.error = Some(format!("{e:#}"));
            let old = std::mem::replace(&mut self.doc, prev);
            (if back { &mut self.undo } else { &mut self.redo }).push(old);
        } else {
            (if back { &mut self.redo } else { &mut self.undo }).push(prev);
        }
        self.select(self.slot);
    }
    fn save(&mut self, root: &Path, copy: bool) -> bool {
        let result = (|| -> Result<PathBuf> {
            if !copy && let Some(p) = &mut self.project {
                ensure!(
                    self.doc.resolve(Some(p))?.revision == self.plan.revision,
                    "引用已变化，请在素材页刷新后确认预览"
                );
                self.original = Some(p.save_skill(&self.doc, self.original.as_deref())?);
                return Ok(p
                    .root
                    .join(format!("content/mcfx-skills/{}.skill.json", self.doc.id)));
            }
            snapshot(&self.plan.doc, root)
        })();
        match result {
            Ok(path) => {
                if !copy || self.project.is_none() {
                    self.saved = self.doc.clone();
                }
                self.last = Some(path);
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
        let result = self.doc.resolve(self.project.as_ref()).and_then(|p| {
            ensure!(
                p.revision == self.plan.revision,
                "引用已变化，请在素材页刷新后确认预览"
            );
            Ok(p)
        });
        let plan = match result {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                return;
            }
        };
        let root = root.to_owned();
        let workspace = self.workspace.trim().to_string();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.playing = false;
        self.error = None;
        self.last = None;
        self.report.clear();
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                let id = &plan.doc.id;
                let ns = if id.len() <= 7 {
                    format!("fx{id}")
                } else {
                    format!("fx{}", &pack::hash(id.as_bytes())[..7])
                };
                let artifact = plan.compile(&ns)?;
                let path = snapshot(&plan.doc, &root)?;
                let dir = path.parent().unwrap();
                let zip = dir.join(format!("{id}-1.21.8.zip"));
                artifact.write_zip(&zip, false)?;
                artifact.write_zip(&zip, true)?;
                fs::write(
                    dir.join("report.json"),
                    serde_json::to_vec_pretty(&artifact.stats)?,
                )?;
                if !capture {
                    return Ok((zip, format!("/function {ns}:spawn"), None));
                }
                let end = plan.period * plan.doc.training.rounds;
                let mut shots = vec![0, end - 1, end + 99];
                shots.extend(
                    plan.simulate()?
                        .occurrences
                        .iter()
                        .filter(|o| o.slot == 0)
                        .map(|o| o.start)
                        .take(10),
                );
                shots.sort_unstable();
                shots.dedup();
                let out = dir.join("profile.zip");
                let mut profile = Request {
                    workspace,
                    views: vec!["top".into()],
                    runs: 1,
                    aim: 1.,
                    shots,
                }
                .capture(&[zip], &out)?;
                let audit = profile.compare_skill(&plan)?;
                Ok((out, arena::metrics(&profile), Some(audit)))
            })();
            let _ = tx.send(result);
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        match job.try_recv() {
            Ok(Ok((path, r, audit))) => {
                self.debug.audit = audit;
                self.last = Some(path);
                self.report = r;
            }
            Ok(Err(e)) => self.error = Some(format!("{e:#}")),
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(_) => self.error = Some("后台任务中断".into()),
        }
        self.job = None;
    }
}

impl StudioSkill {
    pub(super) fn draw(&mut self, ctx: &egui::Context, root: &Path, invert: bool) -> Option<bool> {
        self.poll(ctx);
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let enabled = self.job.is_none() && self.confirm.is_none();
        let mut home = false;
        let mut history = None;
        let mut save = false;
        let key = |k| ctx.input(|i| i.key_pressed(k));
        let keys = enabled && !ctx.wants_keyboard_input();
        if closing {
            self.watch = false;
            self.viewer = None;
        } else if enabled && (self.watch || (keys && key(Key::F6))) {
            self.watch = false;
            self.render_view(ctx, invert);
            return None;
        }
        if keys {
            if key(Key::Space) {
                self.playing = !self.playing;
                self.clock = Instant::now();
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
                    history = Some(key(Key::Z) && !ctx.input(|i| i.modifiers.shift));
                }
            }
        }
        egui::TopBottomPanel::top("skill-header")
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16, 7)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if self.embedded {
                            if ui.button("应用并返回编排").clicked() {
                                self.apply = true;
                            }
                            home = ui.button("放弃并返回").clicked();
                        } else {
                            home = desk::brand(ui);
                        }
                        for (j, label) in [
                            (0, "轨道"),
                            (1, "素材"),
                            (4, "目标"),
                            (2, "调试"),
                            (5, "画质优化"),
                            (3, "测试发布"),
                        ] {
                            if desk::tab(ui, label, self.tab == j, true) {
                                self.tab = j;
                                if j == 4 {
                                    self.overlay = true;
                                }
                            }
                        }
                        ui.separator();
                        if ui
                            .add_enabled(!self.undo.is_empty(), Button::new("撤销"))
                            .clicked()
                        {
                            history = Some(true);
                        }
                        if ui
                            .add_enabled(!self.redo.is_empty(), Button::new("重做"))
                            .clicked()
                        {
                            history = Some(false);
                        }
                        save |= ui
                            .button(if self.project.is_some() {
                                "保存到工程"
                            } else {
                                "保存副本"
                            })
                            .clicked();
                        if self.saved != self.doc {
                            ui.colored_label(AMBER, "有改动");
                        }
                    })
                });
            });
        if let Some(back) = history {
            self.history(back);
        }
        if save {
            self.save(root, false);
        }
        if enabled && self.playing {
            let frames = (self.clock.elapsed().as_millis() / self.speed as u128) as u32;
            if frames > 0 {
                self.advance(frames);
                self.clock += Duration::from_millis(frames as u64 * self.speed);
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        let before = ctx
            .input(|i| {
                !i.events.is_empty() || i.pointer.any_down() || !i.raw.dropped_files.is_empty()
            })
            .then(|| self.doc.clone());
        if enabled
            && let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
        {
            if path.extension().is_some_and(|x| x == "zip") {
                self.debug.audit = None;
                self.tab = 3;
                match Profile::open(&path).and_then(|mut p| p.compare_skill(&self.plan)) {
                    Ok(audit) => {
                        self.debug.audit = Some(audit);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
            } else {
                self.error = self.import(&path).err().map(|e| format!("{e:#}"));
            }
        }
        if self.tab != 5 && keys && key(Key::Delete) {
            // The viewport and debugger below index tracks from the last simulation.
            // Refresh before painting if a shortcut removed a track this frame.
            let previous = self.doc.clone();
            self.delete();
            self.update(previous);
        }
        if self.tab == 5 {
            if let Some(doc) = before {
                self.update(doc);
            }
            self.quality_ui(ctx, root, invert, enabled);
        } else {
            let max_height = (ctx.content_rect().height() * 0.56).max(170.);
            let fraction = if self.doc.tracks.len() <= 3 {
                0.31
            } else {
                0.42
            };
            let initial_height = (ctx.content_rect().height() * fraction).clamp(165., 336.);
            egui::TopBottomPanel::bottom("skill-time")
                .default_height(initial_height)
                .height_range(150. ..=max_height)
                .resizable(true)
                .frame(
                    Frame::NONE
                        .fill(BG)
                        .inner_margin(egui::Margin::symmetric(16, 8)),
                )
                .show(ctx, |ui| {
                    if let Some(e) = &self.error {
                        ui.colored_label(Color32::LIGHT_RED, e);
                    }
                    if let Some(path) = &self.last {
                        ui.colored_label(MINT, format!("已写入  {}", path.display()));
                    }
                    if self.job.is_some() {
                        ui.colored_label(AMBER, "正在生成作品或采样。请保持 Observer 可见。");
                    }
                    ui.add_enabled_ui(enabled, |ui| self.timeline(ui));
                });
            egui::SidePanel::right("skill-side")
                .default_width(341.)
                .width_range(308. ..=452.)
                .frame(Frame::NONE.fill(BG).inner_margin(16.))
                .show(ctx, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .id_salt(("skill", self.tab))
                            .show(ui, |ui| self.inspector(ui, root))
                    });
                });
            if let Some(doc) = before {
                self.update(doc);
            }
            if !ctx.input(|i| i.pointer.any_down()) {
                self.commit();
                self.grab = None;
            }
            egui::CentralPanel::default()
                .frame(Frame::NONE.fill(DEEP))
                .show(ctx, |ui| {
                    ui.add_enabled_ui(enabled, |ui| self.viewport(ui, invert));
                });
        }
        if self.embedded && enabled && (self.apply || home) {
            return Some(false);
        }
        if enabled && (home || closing) {
            self.playing = false;
            if self.saved == self.doc {
                return Some(closing);
            }
            self.confirm = Some(closing);
        }
        let mut leave = None;
        if let Some(exit) = self.confirm {
            egui::Modal::new("leave-skill".into()).show(ctx, |ui| {
                ui.heading("保存技能的改动？");
                if let Some(e) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, e);
                }
                ui.horizontal(|ui| {
                    if ui.button("保存并离开").clicked() && self.save(root, false) {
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
    fn viewport(&mut self, ui: &mut Ui, invert: bool) {
        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(10.);
            ui.strong(&self.doc.label);
            let tick = self.t % self.plan.period;
            if let Some(event) = self.run.events.iter().find(|e| {
                e.slot == self.debug.lane
                    && matches!(e.signal, Signal::Hit | Signal::Block | Signal::Lost)
            }) {
                let t = event.tick + self.t - tick;
                if ui
                    .button(RichText::new(format!("{}   {t} t", event.signal.title())).color(AMBER))
                    .clicked()
                {
                    self.seek(t);
                }
            }
            if self.debug.stopped {
                ui.colored_label(AMBER, "断点暂停");
            } else if self.debug.armed && ui.small_button("关闭断点").clicked() {
                self.debug.armed = false;
            }
            if ui.button("渲染  F6").clicked() {
                self.watch = true;
            }
            ui.checkbox(&mut self.overlay, "辅助线");
            if ui.button("适应视图").clicked() {
                self.camera = lens(&self.run);
            }
            ui.colored_label(
                DIM,
                format!(
                    "本刻 {} 条粒子命令",
                    self.run.playback.rows[tick as usize].commands
                ),
            );
        });
        let (r, res) = ui.allocate_exact_size(
            ui.available_size().max(vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        if !(self.tab == 4 && self.overlay && self.drag_target(ui, &res)) {
            self.camera.navigate(&res, invert);
        }
        if res.double_clicked() {
            self.camera = lens(&self.run);
        }
        let p = ui.painter_at(r);
        let cam = self.camera;
        let proj = |v: V| cam.project(r, v.map(|x| x as f32)).0;
        let age = self.t % self.plan.period;
        if self.overlay {
            let n = if cam.zoom < 0.4 { 36 } else { 16 };
            for j in -n..=n {
                let x = j as f64;
                let z = n as f64;
                for seg in [[[x, 0., -z], [x, 0., z]], [[-z, 0., x], [z, 0., x]]] {
                    p.line_segment(
                        seg.map(proj),
                        (
                            0.8,
                            if j == 0 {
                                Color32::from_rgb(43, 67, 87)
                            } else {
                                Color32::from_rgb(26, 40, 55)
                            },
                        ),
                    );
                }
            }
            for path in &self.run.playback.paths {
                for w in path.windows(2) {
                    p.line_segment([proj(w[0]), proj(w[1])], (1.3, hue(5).gamma_multiply(0.56)));
                }
            }
            self.draw_zones(&p, r, age);
            for occ in &self.run.occurrences {
                let origin = occ.context.pos;
                if let Some(lane) = self.plan.lanes.get(&occ.track) {
                    let shot = &self.plan.flight.shots[*lane];
                    for target in &shot.targets {
                        let pos = add(origin, target.at(age.clamp(occ.start, occ.end) - occ.start));
                        p.circle_stroke(proj(pos), 6., (1.6, AMBER));
                        p.line_segment([proj(pos), proj(add(pos, [0., -1., 0.]))], (1.4, AMBER));
                    }
                    if let Some(z) = shot.wall {
                        for h in [0., 1., 2.] {
                            p.line_segment(
                                [
                                    proj(add(origin, [-1., h, z])),
                                    proj(add(origin, [1., h, z])),
                                ],
                                (2., hue(4)),
                            );
                        }
                    }
                }
                if let Cue::Area { radius, .. } = self.doc.tracks[occ.track].action
                    && age >= occ.start.saturating_sub(self.doc.tracks[occ.track].delay)
                    && age <= occ.start + 2
                {
                    let points: Vec<_> = (0..=64)
                        .map(|j| {
                            let (x, z) = (j as f64 * std::f64::consts::TAU / 64.).sin_cos();
                            proj(add(origin, [radius * x, -0.98, radius * z]))
                        })
                        .collect();
                    p.add(egui::Shape::line(points, Stroke::new(1.4_f32, AMBER)));
                }
            }
        }
        if let Err(e) = self
            .player
            .flight(&self.run.playback, self.t, self.doc.training.rounds)
        {
            self.error = Some(e.to_string());
        }
        let atlas = self
            .atlas
            .get_or_insert_with(|| Atlas::upload(ui.ctx(), None));
        self.player.paint(ui, r, cam, atlas);
        if self.overlay {
            let text = if self.doc.training.interrupt.is_some_and(|t| t <= age) {
                "已打断 · 后续事件已取消".to_string()
            } else {
                self.run
                    .occurrences
                    .iter()
                    .filter(|o| o.slot == self.debug.lane && o.start <= age && o.end >= age)
                    .map(|o| self.doc.tracks[o.track].label.clone())
                    .collect::<Vec<_>>()
                    .join("   /   ")
            };
            p.text(
                r.left_bottom() + vec2(18., -15.),
                Align2::LEFT_BOTTOM,
                text,
                FontId::proportional(16.),
                MINT,
            );
        }
    }
}

// Keep the editor's playhead, breakpoints, overlays and camera untouched.
struct Viewer {
    textures: crate::studio::render::Materials,
    camera: Camera,
    player: Simulation,
    t: u32,
    clock: Instant,
    playing: bool,
}
impl StudioSkill {
    fn render_view(&mut self, ctx: &egui::Context, invert: bool) {
        let first = self.viewer.is_none();
        let v = self.viewer.get_or_insert_with(|| Viewer {
            textures: crate::studio::render::Materials::new(ctx),
            camera: self.camera,
            player: Simulation::default(),
            t: self.t,
            clock: Instant::now(),
            playing: self.playing,
        });
        let key = |k| ctx.input(|i| i.key_pressed(k));
        let mut exit = key(Key::Escape) || (!first && key(Key::F6));
        let length = self.plan.period * self.doc.training.rounds;
        let mut toggle = key(Key::Space);
        v.textures.material(ctx);
        if v.playing {
            let step = (v.clock.elapsed().as_millis() / u128::from(self.speed)) as u32;
            v.t = (v.t + step) % length;
            v.clock += Duration::from_millis(self.speed * step as u64);
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        egui::TopBottomPanel::top("watch-top")
            .frame(Frame::NONE.fill(BG).inner_margin(12.))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading(&self.doc.label);
                    ui.separator();
                    ui.label("独立渲染");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        exit |= accent(ui, "返回编辑   Esc");
                        if ui.button("复位").clicked() {
                            v.camera = lens(&self.run);
                        }
                        if ui.button("俯视").clicked() {
                            v.camera.yaw = 0.;
                            v.camera.pitch = std::f32::consts::FRAC_PI_2;
                        }
                        v.textures.menu(ui);
                    });
                });
            });
        egui::TopBottomPanel::bottom("watch-bottom")
            .frame(Frame::NONE.fill(BG).inner_margin(12.))
            .show(ctx, |ui| {
                if !v.textures.error.is_empty() {
                    ui.colored_label(AMBER, &v.textures.error);
                }
                ui.horizontal_wrapped(|ui| {
                    toggle |= ui
                        .button(if v.playing {
                            "暂停  Space"
                        } else {
                            "播放  Space"
                        })
                        .clicked();
                    if ui.small_button("上一刻").clicked() || key(Key::ArrowLeft) {
                        v.playing = false;
                        v.t = v.t.saturating_sub(1);
                    }
                    if ui.small_button("下一刻").clicked() || key(Key::ArrowRight) {
                        v.playing = false;
                        v.t = (v.t + 1) % length;
                    }
                    ui.spacing_mut().slider_width = (ui.available_width() - 405.).max(90.);
                    if ui
                        .add(egui::Slider::new(&mut v.t, 0..=length - 1).suffix(" t"))
                        .changed()
                    {
                        v.playing = false;
                    }
                    ui.colored_label(MINT, format!("{} 粒存活", v.player.count()));
                    if v.player.limited {
                        ui.colored_label(AMBER, "预览已抽稀");
                    }
                });
            });
        if toggle {
            v.playing = !v.playing;
            v.clock = Instant::now();
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(9, 15, 25)))
            .show(ctx, |ui| {
                let (r, res) = ui.allocate_exact_size(
                    ui.available_size().max(vec2(1., 1.)),
                    Sense::click_and_drag(),
                );
                v.camera.navigate(&res, invert);
                if res.double_clicked() {
                    v.camera = lens(&self.run);
                }
                match v
                    .player
                    .flight(&self.run.playback, v.t, self.doc.training.rounds)
                {
                    Ok(()) => v.player.paint(ui, r, v.camera, &v.textures.atlas),
                    Err(e) => v.textures.error = e.to_string(),
                }
            });
        self.clock = Instant::now();
        self.watch = !exit;
        if exit {
            self.viewer = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skill_edit_history_and_cycle_recovery() -> Result<()> {
        let mut e = StudioSkill::new(Skill::frost(0), None, Path::new("."))?;
        let original = e.doc.clone();
        let j = e.doc.index("arrow");
        e.doc.tracks[j].delay += 3;
        e.update(original.clone());
        e.commit();
        assert!(
            e.run
                .events
                .iter()
                .any(|v| v.signal == Signal::Hit && v.tick == 23)
        );
        e.history(true);
        assert_eq!(e.doc, original);
        e.history(false);
        assert_eq!(e.doc.tracks[j].delay, 15);
        e.select(j);
        e.delete();
        assert_eq!(e.doc.tracks.len(), original.tracks.len());
        let before = e.doc.clone();
        e.doc.tracks[j].after = Some("zone".into());
        e.update(before.clone());
        assert_eq!(before, e.doc);
        assert!(e.error.is_some());
        Ok(())
    }
    #[test]
    fn skill_blank_import_tabs_and_exit() -> Result<()> {
        let mut e = StudioSkill::new(Skill::empty(), None, Path::new("."))?;
        let before = e.doc.clone();
        e.import(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/chain/frost.flight.json"),
        )?;
        e.update(before);
        e.commit();
        assert_eq!(e.run.playback.stats["hits"], 1);
        let ctx = egui::Context::default();
        for tab in 0..4 {
            e.tab = tab;
            let _ = ctx.run(Default::default(), |ctx| {
                assert_eq!(e.draw(ctx, Path::new("."), false), None);
            });
        }
        e.confirm = Some(true);
        let _ = ctx.run(Default::default(), |ctx| {
            assert_eq!(e.draw(ctx, Path::new("."), false), None);
        });
        assert_eq!(e.confirm, Some(true));
        Ok(())
    }
}
