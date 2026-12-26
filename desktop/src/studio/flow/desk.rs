//! Contextual workbench for simple effects. Its single cast is the source of
//! truth. Concurrency settings are applied only to the explicit test copy.
use super::*;
mod anchor;
mod inspector;
pub(super) use anchor::{binding_ui, ground, overlay};
mod preview;
use egui::{Align, DragValue, Frame, Layout, ScrollArea};
use mcfx::{
    battle::{Battle, Roster, Run},
    observer::{Profile, Request},
    practice::Recipe,
};
pub(super) const TASKS: [&str; 4] = ["制作", "编排", "测试", "发布"];
const GROUPS: [&[&str]; 4] = [
    &["形状", "外观", "发射", "运动", "动画"],
    &["片段", "位置", "事件", "锚定"],
    &["负载估算", "并发模拟", "实机报告"],
    &["游戏数据包", "发布清单"],
];
pub(super) const TINT: Color32 = Color32::from_rgb(24, 62, 65);
const TILE: Color32 = Color32::from_rgb(34, 47, 65);

pub(super) fn brand(ui: &mut Ui) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(115., 36.), Sense::click());
    let p = ui.painter();
    let c = rect.left_center();
    for (x, y, d) in [(12., 0., 10.), (21., -8., 4.), (4., 7., 3.)] {
        let at = c + vec2(x, y);
        for a in [1., -1.] {
            for b in [1., -1.] {
                p.add(egui::Shape::convex_polygon(
                    vec![
                        at,
                        at + vec2(a * d, 0.),
                        at + vec2(a * d * 0.28, b * d * 0.28),
                        at + vec2(0., b * d),
                    ],
                    MINT,
                    Stroke::NONE,
                ));
            }
        }
    }
    p.text(
        c + vec2(32., 0.),
        Align2::LEFT_CENTER,
        "星尘谱",
        FontId::proportional(17.),
        PAPER,
    );
    p.text(
        c + vec2(88., 0.),
        Align2::LEFT_CENTER,
        "首页",
        FontId::proportional(13.),
        if r.hovered() { MINT } else { DIM },
    );
    r.on_hover_text("返回首页").clicked()
}
pub(super) fn tab(ui: &mut Ui, label: &str, selected: bool, top: bool) -> bool {
    let text = RichText::new(label)
        .size(if top { 17. } else { 15. })
        .color(if selected { MINT } else { PAPER });
    let r = ui.add(
        Button::new(text)
            .min_size(vec2(if top { 80. } else { 67. }, 34.))
            .fill(if selected && !top {
                TINT
            } else {
                Color32::TRANSPARENT
            })
            .stroke(Stroke::NONE),
    );
    if selected && top {
        let c = r.rect.center_bottom() + vec2(0., 7.);
        ui.painter()
            .line_segment([c - vec2(27., 0.), c + vec2(27., 0.)], (3., MINT));
    }
    r.clicked()
}
fn bar(bg: Color32) -> Frame {
    Frame::NONE
        .fill(bg)
        .inner_margin(egui::Margin::symmetric(18, 0))
}
pub(super) fn pair(ui: &mut Ui, name: &str, value: impl ToString, color: Color32) {
    ui.horizontal(|ui| {
        ui.colored_label(DIM, name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.colored_label(color, RichText::new(value.to_string()).strong());
        });
    });
}
pub(super) fn slider<T: egui::emath::Numeric>(
    ui: &mut Ui,
    name: &str,
    x: &mut T,
    min: T,
    max: T,
    unit: &str,
) {
    ui.add_space(5.);
    ui.horizontal(|ui| {
        ui.colored_label(DIM, name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                DragValue::new(x)
                    .range(min..=max)
                    .speed(if T::INTEGRAL { 1. } else { 0.05 })
                    .suffix(unit),
            );
        });
    });
    ui.spacing_mut().slider_width = ui.available_width();
    let slider = egui::Slider::new(x, min..=max)
        .show_value(false)
        .clamping(egui::SliderClamping::Edits);
    ui.add(if T::INTEGRAL {
        slider
    } else {
        // Round after snapping so the document stores 3.3 even for 0.25 + 305 × 0.01.
        slider.step_by(0.01).max_decimals(2)
    });
}
pub(super) fn choice<T: Copy + PartialEq>(ui: &mut Ui, x: &mut T, items: &[(T, &str)]) {
    ui.horizontal(|ui| {
        let w = (ui.available_width() + 4.) / items.len() as f32 - 4.;
        ui.spacing_mut().item_spacing.x = 4.;
        for &(val, name) in items {
            let selected = *x == val;
            if ui
                .add_sized(
                    [w, 32.],
                    Button::new(RichText::new(name).color(if selected { MINT } else { PAPER }))
                        .fill(if selected { TINT } else { DEEP }),
                )
                .clicked()
            {
                *x = val;
            }
        }
    });
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Leave {
    Home,
    Exit,
    Scene,
    Arena,
}
type Job = mpsc::Receiver<Result<(PathBuf, String)>>;
pub(super) struct Desk {
    pub(super) doc: Recipe,
    pub(super) saved: Recipe,
    handle: Option<usize>,
    hook: String,
    undo: Vec<Recipe>,
    redo: Vec<Recipe>,
    gesture: Option<Recipe>,
    task: usize,
    tools: [usize; 4],
    guide: Option<usize>,
    scene: Battle,
    lib: Roster,
    run: Run,
    test: Battle,
    test_run: Run,
    camera: Camera,
    player: Simulation,
    atlas: Option<Atlas>,
    t: u32,
    playing: bool,
    clock: Instant,
    large: bool,
    confirm: Option<Leave>,
    job: Option<Job>,
    workspace: String,
    last: Option<PathBuf>,
    note: String,
    error: Option<String>,
    report: String,
}

impl Desk {
    pub(super) fn new(doc: Recipe, root: &Path, guide: bool) -> Result<Self> {
        let (scene, lib) = doc.battle(false)?;
        let (test, _) = doc.battle(true)?;
        let run = scene.simulate(&lib, None)?;
        let test_run = test.simulate(&lib, None)?;
        let t = doc.delay + doc.span / 2;
        let camera = lens(&doc, false);
        let anchored = doc.binding.is_some();
        Ok(Self {
            handle: None,
            hook: doc.on_hit.clone(),
            saved: doc.clone(),
            doc,
            undo: vec![],
            redo: vec![],
            gesture: None,
            task: usize::from(anchored),
            tools: [0, if anchored { 3 } else { 0 }, 1, 0],
            guide: guide.then_some(0),
            scene,
            lib,
            run,
            test,
            test_run,
            camera,
            player: Default::default(),
            atlas: None,
            t,
            playing: false,
            clock: Instant::now(),
            large: false,
            confirm: None,
            job: None,
            workspace: observer::workspace(root),
            last: None,
            note: String::new(),
            error: None,
            report: String::new(),
        })
    }
    fn multi(&self) -> bool {
        self.task == 2 && self.tools[2] > 0
    }
    fn change(&mut self, task: usize, tool: usize) {
        let was = self.multi();
        self.task = task;
        self.tools[task] = tool;
        if was != self.multi() {
            self.reset_camera();
        }
    }
    fn reset_camera(&mut self) {
        self.player = Simulation::default();
        self.camera = lens(&self.doc, self.multi());
    }
    fn update(&mut self, before: Recipe) -> Result<()> {
        let (scene, lib) = self.doc.battle(false)?;
        let (test, _) = self.doc.battle(true)?;
        let run = scene.simulate(&lib, None)?;
        let test_run = test.simulate(&lib, None)?;
        self.scene = scene;
        self.lib = lib;
        self.run = run;
        self.test = test;
        self.test_run = test_run;
        self.playing = false;
        self.t = self.t.min(self.doc.end() - 1).max(self.doc.delay);
        self.error = None;
        self.note.clear();
        self.player = Simulation::default();
        if self.doc.on_hit != before.on_hit {
            self.hook = self.doc.on_hit.clone();
        }
        if self.doc.copies != before.copies
            || self.doc.kind != before.kind
            || self.doc.binding.is_some() != before.binding.is_some()
        {
            self.reset_camera();
        } else if self.doc.spacing() != before.spacing() {
            let fit = lens(&self.doc, self.multi());
            let initial = lens(&before, self.multi());
            if self.multi()
                || self.camera.zoom > fit.zoom * 1.12
                || (self.camera.zoom - initial.zoom).abs() < 0.01 && before.radius > 3.
            {
                self.camera.zoom = fit.zoom;
                self.camera.pitch = fit.pitch;
            }
        }
        if !self.report.is_empty() {
            self.report = "作品已变更，请重新采集。".into();
        }
        Ok(())
    }
    fn record(&mut self, before: Recipe) {
        if self.doc != before {
            if let Err(e) = self.update(before.clone()) {
                self.doc = before;
                self.error = Some(format!("{e:#}"));
            } else {
                self.gesture.get_or_insert(before);
                self.redo.clear();
            }
        }
    }
    fn finish_edit(&mut self) {
        if let Some(old) = self.gesture.take()
            && old != self.doc
        {
            if self.undo.len() >= 100 {
                self.undo.remove(0);
            }
            self.undo.push(old);
        }
    }
    fn history(&mut self, back: bool) {
        self.finish_edit();
        let Some(prev) = (if back { &mut self.undo } else { &mut self.redo }).pop() else {
            return;
        };
        let old = std::mem::replace(&mut self.doc, prev);
        if let Err(e) = self.update(old.clone()) {
            self.doc = old;
            self.error = Some(e.to_string());
            return;
        }
        (if back { &mut self.redo } else { &mut self.undo }).push(old);
    }
    fn save(&mut self, root: &Path) -> bool {
        self.finish_edit();
        match snapshot(&self.doc, &self.test, &self.lib, root) {
            Ok(dir) => {
                self.saved = self.doc.clone();
                self.last = Some(dir.join(format!("{}.practice.json", self.doc.id())));
                self.note = "已保存可编辑副本".into();
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                false
            }
        }
    }
    fn publish(&mut self, root: &Path, stress: bool, capture: bool) {
        if let Err(e) = recovery::reserve(root, if capture { 192 } else { 64 }) {
            self.error = Some(e.to_string());
            return;
        }
        if self.job.is_some() {
            return;
        }
        let recipe = self.doc.clone();
        let doc = if stress {
            self.test.clone()
        } else {
            self.scene.clone()
        };
        let lib = self.lib.clone();
        let workspace = self.workspace.clone();
        let root = root.to_owned();
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.playing = false;
        self.error = None;
        self.note = if capture {
            "正在采集，保持 Observer 窗口可见"
        } else {
            "正在构建并校验 ZIP"
        }
        .into();
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                let ns = format!("fx{}", recipe.id());
                let pack = doc.compile(&lib, &ns)?;
                let dir = snapshot(&recipe, &doc, &lib, &root)?;
                let path = dir.join(format!("{}-1.21.8.zip", doc.id));
                pack.write_zip(&path, false)?;
                pack.write_zip(&path, true)?;
                fs::write(
                    dir.join("report.json"),
                    serde_json::to_vec_pretty(&pack.stats)?,
                )?;
                if !capture {
                    return Ok((path, format!("导出成功  ·  {} 个实例", doc.casts.len())));
                }
                let end = recipe.end();
                let mut shots = vec![
                    0,
                    recipe.delay,
                    recipe.delay + recipe.span / 2,
                    recipe.event(),
                    end - 1,
                    end + 99,
                ];
                if let Some(t) = recipe.binding.as_ref().and_then(|b| b.lock) {
                    shots.push(t);
                }
                shots.sort_unstable();
                shots.dedup();
                let req = Request {
                    workspace: workspace.trim().into(),
                    views: vec!["top".into(), "wide".into()],
                    runs: 1,
                    aim: 0.3,
                    shots,
                };
                let out = dir.join("profile.zip");
                let profile = req.capture(&[path], &out)?;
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
                Err(_) => Err(anyhow::anyhow!("后台线程中断")),
            };
            self.job = None;
            self.note.clear();
            match result {
                Ok((path, msg)) => {
                    if path.ends_with("profile.zip") {
                        self.report = msg;
                        self.note = "采集完成".into();
                    } else {
                        self.note = msg;
                    }
                    self.last = Some(path);
                    self.error = None;
                }
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
    }
    fn seek(&mut self, t: u32) {
        self.playing = false;
        self.t = t.min(self.doc.end() - 1);
    }
    fn play(&mut self) {
        if self.t + 1 == self.doc.end() {
            self.t = 0;
        }
        self.playing = !self.playing;
        self.clock = Instant::now();
    }
    fn nav(&mut self, ctx: &egui::Context, root: &Path, leave: &mut Option<Leave>) {
        egui::TopBottomPanel::top("practice-head")
            .exact_height(54.)
            .frame(bar(DEEP))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if brand(ui) {
                        *leave = Some(Leave::Home);
                    }
                    ui.separator();
                    ui.label(RichText::new(self.doc.title()).strong().size(16.));
                    if ctx.content_rect().width() > 900. {
                        if self.doc != self.saved {
                            ui.colored_label(AMBER, "未保存");
                        } else {
                            ui.colored_label(DIM, "工作副本");
                        }
                    }
                    ui.add_space((ui.available_width() / 2. - 260.).max(4.));
                    for (i, name) in TASKS.into_iter().enumerate() {
                        if tab(ui, name, i == self.task, true) {
                            self.change(i, self.tools[i]);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button("保存")
                            .on_hover_text("保存独立副本   Ctrl+S")
                            .clicked()
                        {
                            self.save(root);
                        }
                        if ui
                            .add_enabled(!self.redo.is_empty(), Button::new("重做"))
                            .clicked()
                        {
                            self.history(false);
                        }
                        if ui
                            .add_enabled(!self.undo.is_empty(), Button::new("撤销"))
                            .clicked()
                        {
                            self.history(true);
                        }
                    });
                });
            });
        egui::TopBottomPanel::top("practice-groups")
            .exact_height(50.)
            .frame(bar(BG))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.colored_label(
                        DIM,
                        ["效果工具", "场景工具", "测试工具", "发布范围"][self.task],
                    );
                    ui.separator();
                    for (i, name) in GROUPS[self.task].iter().enumerate() {
                        if tab(ui, name, self.tools[self.task] == i, false) {
                            self.change(self.task, i);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("渲染   F6").clicked() {
                            self.large = true;
                        }
                        if self.guide.is_none()
                            && self.doc.kind == 0
                            && self.doc.binding.is_none()
                            && ui.button("跟做").clicked()
                        {
                            self.guide = Some(0);
                            self.change(0, 0);
                        }
                    });
                });
            });
    }
    fn body(&mut self, ctx: &egui::Context, root: &Path, invert: bool) -> Option<Leave> {
        let mut leave = None;
        if !self.large {
            self.nav(ctx, root, &mut leave);
            let w = (ctx.content_rect().width() * 0.288).clamp(270., 354.);
            egui::SidePanel::right("practice-inspector")
                .exact_width(w)
                .resizable(false)
                .frame(Frame::NONE.fill(BG).inner_margin(17.))
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.;
                    ui.allocate_ui(
                        vec2(ui.available_width(), (ui.available_height() - 62.).max(60.)),
                        |ui| {
                            ScrollArea::vertical()
                                .id_salt(("props", self.task, self.tools[self.task]))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let before = self.doc.clone();
                                    ui.add_enabled_ui(self.job.is_none(), |ui| {
                                        self.inspector(ui, root, &mut leave)
                                    });
                                    self.record(before);
                                    if self.error.is_none() && !self.note.is_empty() {
                                        ui.colored_label(MINT, &self.note);
                                    }
                                    if let Some(e) = &self.error {
                                        ui.colored_label(Color32::LIGHT_RED, e);
                                    }
                                    if let Some(path) = &self.last {
                                        ui.separator();
                                        ui.label(
                                            egui::RichText::new(
                                                path.file_name()
                                                    .unwrap_or_default()
                                                    .to_string_lossy(),
                                            )
                                            .small()
                                            .color(DIM),
                                        )
                                        .on_hover_text(path.display().to_string());
                                        ui.horizontal(|ui| {
                                            if ui.button("复制路径").clicked() {
                                                ui.ctx().copy_text(path.display().to_string());
                                            }
                                            if ui.button("复制目录").clicked() {
                                                ui.ctx().copy_text(
                                                    path.parent()
                                                        .unwrap_or(root)
                                                        .display()
                                                        .to_string(),
                                                );
                                            }
                                        });
                                    }
                                });
                        },
                    );
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            DIM,
                            ["单次效果", "场景与事件", "性能与实机", "可编辑副本"][self.task],
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let more = self.task == 3 && self.tools[3] == 0;
                            let text = if more {
                                "查看清单"
                            } else {
                                ["去编排   ›", "去测试   ›", "去发布   ›", "返回制作"][self.task]
                            };
                            if ui
                                .add_sized(
                                    [105., 38.],
                                    Button::new(RichText::new(text).strong().color(INK)).fill(MINT),
                                )
                                .clicked()
                            {
                                if more {
                                    self.change(3, 1);
                                } else {
                                    let t = (self.task + 1) % 4;
                                    self.change(t, if t == 2 { 1 } else { 0 });
                                }
                            }
                        });
                    });
                });
        }
        egui::TopBottomPanel::bottom("practice-strip")
            .exact_height(124.)
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| self.strip(ui));
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP))
            .show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 44.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add_space(16.);
                        let r = &self.doc;
                        ui.strong(if self.t < r.delay {
                            "等待出场"
                        } else if let Some(b) = &r.binding {
                            if b.lock.is_some_and(|t| self.t >= t) {
                                "已锁定"
                            } else if b.needs_target() {
                                "追踪目标"
                            } else {
                                "跟随施法者"
                            }
                        } else if !r.warning() {
                            r.title()
                        } else if self.t < r.event() {
                            "预警范围"
                        } else {
                            "命中闪光"
                        });
                        if self.multi() {
                            ui.colored_label(DIM, format!("并发 {} 个   ·   标记发射点", r.copies));
                        } else if r.binding.is_some() && !self.large {
                            ui.colored_label(MINT, "施法者");
                            ui.colored_label(AMBER, "目标");
                        } else {
                            ui.colored_label(
                                DIM,
                                if self.large {
                                    "程序材质"
                                } else {
                                    "每格 1 方块"
                                },
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(14.);
                            if self.large && ui.button("返回编辑   Esc").clicked() {
                                self.large = false;
                            }
                            if ui.button("俯视").clicked() {
                                self.reset_camera();
                                self.camera.pitch = 1.57;
                                self.camera.yaw = 0.;
                            }
                            if ui
                                .button("复位")
                                .on_hover_text("左键旋转，右键平移，滚轮缩放")
                                .clicked()
                            {
                                self.reset_camera();
                            }
                        });
                    },
                );
                self.canvas(ui, invert);
            });
        leave
    }
    fn draw(&mut self, ctx: &egui::Context, root: &Path, invert: bool) -> Option<Leave> {
        self.poll(ctx);
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.confirm.is_none() {
            if self.job.is_none()
                && let Some(path) =
                    ctx.input(|i| i.raw.dropped_files.first().and_then(|p| p.path.clone()))
            {
                match Profile::open(&path) {
                    Ok(p) => {
                        self.change(2, 2);
                        self.report = format!("外部报告，未核对当前版本\n{}", arena::metrics(&p));
                        self.last = Some(path);
                        self.error = None;
                    }
                    Err(_) => {
                        self.error = Some(
                            "请拖入 Observer 的 profile.zip。打开其他作品请先返回首页。".into(),
                        )
                    }
                }
            }
            if !ctx.wants_keyboard_input() {
                let key = |k| ctx.input(|i| i.key_pressed(k));
                use egui::Key;
                if key(Key::Space) {
                    self.play();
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
                if ctx.input(|i| i.modifiers.command) && self.job.is_none() {
                    if key(Key::S) {
                        self.save(root);
                    }
                    if key(Key::Z) {
                        self.history(!ctx.input(|i| i.modifiers.shift));
                    }
                    if key(Key::Y) {
                        self.history(false);
                    }
                }
            }
        }
        if self.playing {
            let dt = (self.clock.elapsed().as_millis() / 50) as u32;
            self.clock += Duration::from_millis(dt as u64 * 50);
            self.t = (self.t + dt).min(self.doc.end() - 1);
            self.playing = self.t + 1 < self.doc.end();
            ctx.request_repaint_after(Duration::from_millis(15));
        }
        let action = self.body(ctx, root, invert);
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.finish_edit();
        }
        if let Some(next) = if closing { Some(Leave::Exit) } else { action } {
            self.playing = false;
            self.large = false;
            if self.job.is_some() {
                self.error = Some("请等待导出或采集完成".into());
            } else if matches!(next, Leave::Scene | Leave::Arena) {
                if self.save(root) {
                    return Some(next);
                }
            } else if self.saved != self.doc {
                self.confirm = Some(next);
            } else {
                return Some(next);
            }
        }
        if let Some(next) = self.confirm {
            let mut done = false;
            let response = egui::Modal::new("practice-confirm".into()).show(ctx, |ui| {
                ui.heading("保存作品的修改？");
                ui.label("保存新的工作副本，保留原有版本。");
                if let Some(e) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, e);
                }
                ui.horizontal(|ui| {
                    if accent(ui, "保存") {
                        done = self.save(root);
                    }
                    if ui.button("放弃修改").clicked() {
                        done = true;
                    }
                    if ui.button("取消").clicked() {
                        self.confirm = None;
                    }
                });
            });
            if done {
                return Some(next);
            }
            if response.should_close() {
                self.confirm = None;
            }
        }
        None
    }
}
fn lens(r: &Recipe, multi: bool) -> Camera {
    let cols = if multi { r.copies.min(4) } else { 1 };
    let size = (r.spacing() as f32 * cols as f32).max(2.4);
    if r.binding.is_some() {
        return Camera {
            yaw: 0.,
            pitch: if cols == 1 { 0.87 } else { 1.29 },
            target: [0., 0.3, 0.],
            zoom: if cols == 1 {
                (7.8 / (r.radius as f32 * 2.).max(8.)).clamp(0.2, 0.98)
            } else {
                (6.5 / size).clamp(0.035, 0.6)
            },
        };
    }
    Camera {
        yaw: 0.,
        pitch: if cols > 1 {
            if size > 32. { 1.46 } else { 0.86 }
        } else {
            0.53
        },
        target: [
            0.,
            if r.kind == 4 { 1. } else { 0.2 },
            if r.kind == 1 {
                r.radius as f32 * 0.4
            } else {
                0.
            },
        ],
        zoom: (if cols > 1 { 6.95 } else { 9.5 } / size).clamp(0.08, 3.),
    }
}
fn snapshot(recipe: &Recipe, b: &Battle, lib: &Roster, root: &Path) -> Result<PathBuf> {
    let dir = arena::snapshot(b, lib, root)?;
    recovery::install_new(
        &dir.join(format!("{}.practice.json", recipe.id())),
        &serde_json::to_vec_pretty(recipe)?,
    )?;
    Ok(dir)
}
impl Flow {
    pub(super) fn starter(&mut self, doc: Recipe, guide: bool) -> Result<()> {
        let desk = Desk::new(doc, &self.root, guide)?;
        self.running = false;
        self.desk = Some(desk);
        Ok(())
    }
    pub(super) fn draw_desk(&mut self, ctx: &egui::Context, invert: bool) {
        let mut desk = self.desk.take().unwrap();
        let Some(next) = desk.draw(ctx, &self.root, invert) else {
            self.desk = Some(desk);
            return;
        };
        ctx.request_repaint();
        match next {
            Leave::Exit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Leave::Home => {
                self.do_action(Action::Home);
            }
            Leave::Scene => {
                self.project = None;
                let (doc, lib) = desk.lib.remove(desk.doc.id()).unwrap();
                self.reset(doc, lib, Step::Time);
                self.copies = shelf::scan(&self.root);
                self.camera = lens(&desk.doc, false);
                self.tick = desk.t;
                self.note = "来自独立作品副本。双击片段编辑源效果。".into();
            }
            Leave::Arena => {
                let result = arena::Arena::new(desk.test, desk.lib, &self.root);
                self.arena = self.message(result);
                self.recents();
            }
        }
    }
    #[cfg(test)]
    pub(super) fn practice_demo(&mut self, tab: &str, t: u32) -> Result<()> {
        if tab == "huntall" {
            let (b, lib) = mcfx::practice::hunt()?;
            let mut a = arena::Arena::new(b, lib, &self.root)?;
            a.demo(t, false)?;
            self.arena = Some(a);
            return Ok(());
        }
        if tab.starts_with("hunt") {
            let kind = match tab {
                "huntbolt" => 0,
                "huntlink" => 3,
                "huntlane" => 2,
                "huntaura" => 4,
                _ => 1,
            };
            self.starter(Recipe::hunt(kind), false)?;
            self.desk.as_mut().unwrap().seek(t);
            return Ok(());
        }
        if tab == "training" || tab == "trainingplay" {
            let (b, lib) = mcfx::practice::training()?;
            let mut a = arena::Arena::new(b, lib, &self.root)?;
            a.demo(t, tab.ends_with("play"))?;
            self.arena = Some(a);
            return Ok(());
        }
        let mut r = Recipe::preset(0);
        r.copies = 16;
        if tab == "practiceradius" {
            r.radius = 3.3000000000000003; // 0.23.0 slider output at step 305.
        }
        if tab == "practiceguard" {
            r.minimum = 6;
        }
        self.starter(r, tab == "practiceguide")?;
        let d = self.desk.as_mut().unwrap();
        if tab == "practiceguard" || tab == "practicecheck" {
            d.change(2, 1);
        } else if tab == "practicepublish" {
            d.change(3, 0);
        }
        d.seek(t);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_and_save_keep_pattern_and_scenario_in_sync() -> Result<()> {
        let dir = test_directory("practice")?;
        let mut work = Desk::new(Recipe::preset(0), &dir, false)?;
        let old = work.doc.clone();
        work.doc.copies = 16;
        work.record(old);
        work.finish_edit();
        assert_eq!(work.test_run.summary["missed_frames"], 38);
        let before = work.doc.clone();
        work.doc.minimum = 6;
        work.record(before);
        work.history(true);
        assert_eq!(work.test_run.summary["missed_frames"], 38);
        work.history(false);
        assert_eq!(work.test_run.summary["missed_frames"], 0);
        assert_eq!(work.run.summary["particle_commands"], 296);
        assert!(work.save(&dir));
        let saved = work.last.as_ref().unwrap();
        let mut home = Flow::start(dir.clone(), None)?;
        assert_eq!(home.recent.first(), Some(saved));
        home.open(saved)?;
        assert_eq!(home.desk.as_ref().unwrap().doc, work.doc);
        let id = home
            .copies
            .first()
            .context("作品未加入素材列表")?
            .id
            .clone();
        home.load_pattern(&id)?;
        assert_eq!(home.lib[&id].duration(), 36);
        let path = saved.parent().unwrap().join("circle_test.battle.json");
        let b = Battle::parse(&fs::read(&path)?)?;
        let loaded = b.load(path.parent().unwrap())?;
        assert_eq!(b.simulate(&loaded, None)?.summary, work.test_run.summary);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn invalid_protection_cannot_export_a_test_zip_but_single_is_original() -> Result<()> {
        let dir = test_directory("practice-export")?;
        let mut recipe = Recipe::preset(0);
        recipe.minimum = 7;
        recipe.copies = 16;
        let mut work = Desk::new(recipe, &dir, false)?;
        work.publish(&dir, true, false);
        assert!(
            work.job
                .take()
                .unwrap()
                .recv_timeout(Duration::from_secs(10))?
                .is_err()
        );
        assert!(!dir.join("battles").exists());
        work.publish(&dir, false, false);
        let (out, _) = work
            .job
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(10))??;
        work.scene
            .compile(&work.lib, "fxcircle")?
            .write_zip(&out, true)?;
        let path = out.parent().unwrap();
        let doc = Battle::parse(&fs::read(path.join("circle.battle.json"))?)?;
        assert_eq!(doc.casts.len(), 1);
        assert_eq!(
            Recipe::parse(&fs::read(path.join("circle.practice.json"))?)?.copies,
            16
        );
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    fn pointer_frames(
        dir: &Path,
    ) -> impl Fn(&mut Desk, Pos2, Option<bool>) -> egui::FullOutput + '_ {
        let ctx = egui::Context::default();
        move |d, p, press| {
            let mut raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                ..Default::default()
            };
            raw.events.push(egui::Event::PointerMoved(p));
            if let Some(pressed) = press {
                raw.events.push(egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            ctx.run(raw, |ctx| {
                d.draw(ctx, dir, false);
            })
        }
    }

    #[test]
    fn radius_drag_displays_and_saves_decimal_steps() -> Result<()> {
        let dir = test_directory("radius-drag")?;
        let frame = pointer_frames(&dir);
        let has_label = |out: &egui::FullOutput, label: &str| {
            out.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t) if t.pos.x < 900. && t.galley.text() == label)
            })
        };
        // Viewing a legacy or manually entered value must not change it.
        let mut recipe = Recipe::preset(0);
        recipe.radius = 3.125;
        let mut precise = Desk::new(recipe, &dir, false)?;
        let out = frame(&mut precise, Pos2::ZERO, None);
        assert!(has_label(&out, "3.125 格"));
        assert_eq!(precise.doc, precise.saved);

        let mut flow = Flow::start(dir.clone(), None)?;
        flow.practice_demo("practiceradius", 16)?;
        let mut work = flow.desk.take().unwrap();
        let initial = frame(&mut work, Pos2::ZERO, None);
        assert!(has_label(&initial, "3.3 格"));
        assert_eq!(work.doc, work.saved);

        let handle = pos2(1029., 260.); // Radius 3.3 on the 1280 × 800 workbench.
        frame(&mut work, handle, Some(true));
        frame(&mut work, handle + vec2(60., 0.), None);
        assert!(work.doc.radius > 4.);
        let dragged = frame(&mut work, handle, None);
        frame(&mut work, handle, Some(false));
        assert_eq!(work.doc.radius, 3.3);
        assert!(has_label(&dragged, "3.3 格"));
        assert!(work.save(&dir));
        assert_eq!(
            Recipe::parse(&fs::read(work.last.as_ref().unwrap())?)?.radius,
            3.3
        );
        fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn drag_target_and_reopen_keeps_lock_and_undo() -> Result<()> {
        let dir = test_directory("hunt-gesture")?;
        let mut work = Desk::new(Recipe::hunt(0), &dir, false)?;
        let old = work.doc.clone();
        let camera = work.camera;
        let frame = pointer_frames(&dir);
        let a = pos2(651., 429.);
        let b = pos2(537., 425.);
        frame(&mut work, a, None);
        frame(&mut work, a, Some(true));
        frame(&mut work, b, None);
        frame(&mut work, b, Some(false));
        assert_ne!(old, work.doc);
        assert_eq!(camera.yaw, work.camera.yaw);
        assert_eq!(work.run.rows[30].anchors[0].hit, Some(true));
        assert_eq!(work.undo.len(), 1);
        work.history(true);
        assert_eq!(work.doc, old);
        assert_eq!(work.run.rows[30].anchors[0].hit, Some(false));
        work.history(false);
        assert!(work.save(&dir));
        let recipe = Recipe::parse(&fs::read(work.last.as_ref().unwrap())?)?;
        assert_eq!(recipe, work.doc);
        assert_eq!(recipe.binding.as_ref().unwrap().lock, Some(20));
        fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn starts_from_home_and_guards_changed_documents() -> Result<()> {
        let ctx = egui::Context::default();
        let dir = test_directory("practice-actions")?;
        let mut flow = Flow::start(dir.clone(), None)?;
        let frame = |flow: &mut Flow, pos: Option<Pos2>, pressed: bool, close: bool| {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                ..Default::default()
            };
            if let Some(pos) = pos {
                input.events = vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ];
            }
            if close {
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .events
                    .push(egui::ViewportEvent::Close);
            }
            ctx.run(input, |ctx| flow.draw(ctx, false))
        };
        let click = |flow: &mut Flow, pos| {
            frame(flow, None, false, false);
            for pressed in [true, false] {
                frame(flow, Some(pos), pressed, false);
            }
            frame(flow, None, false, false);
        };
        click(&mut flow, pos2(264., 294.));
        assert!(flow.desk.is_some());
        click(&mut flow, pos2(720., 27.));
        assert!(flow.desk.as_ref().unwrap().multi());
        click(&mut flow, pos2(1230., 197.));
        assert_eq!(flow.desk.as_ref().unwrap().doc.copies, 16);
        let out = frame(&mut flow, None, false, false);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().contains("启用轮廓保障") => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .context("未显示轮廓保障")?;
        click(&mut flow, pos);
        let desk = flow.desk.as_ref().unwrap();
        assert_eq!(desk.doc.minimum, 6);
        assert_eq!(desk.test_run.summary["missed_frames"], 0);
        frame(&mut flow, None, false, true);
        assert!(flow.desk.as_ref().unwrap().confirm == Some(Leave::Exit));
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn all_tabs_fit_small_window_and_guide_is_optional() -> Result<()> {
        let ctx = egui::Context::default();
        let dir = test_directory("practice-compact")?;
        let templates = (0..mcfx::practice::TITLES.len())
            .map(Recipe::preset)
            .chain((0..5).map(Recipe::hunt));
        for (i, r) in templates.enumerate() {
            let mut d = Desk::new(r, &dir, i == 0)?;
            for (task, names) in GROUPS.iter().enumerate() {
                for tool in 0..names.len() {
                    d.change(task, tool);
                    let raw = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(940., 640.))),
                        ..Default::default()
                    };
                    let _ = ctx.run(raw, |ctx| {
                        assert!(d.draw(ctx, &dir, false).is_none());
                    });
                    assert!(d.error.is_none(), "{:?}", d.error);
                    assert_eq!(d.saved, d.doc);
                }
            }
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
