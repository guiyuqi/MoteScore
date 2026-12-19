//! Playback, observer positions and budget decisions all use the same saved scene.
use super::*;
use egui::{Button, DragValue, Stroke};
pub(super) struct Proposal {
    pub candidate: Scene,
    shifted: Scene,
    report: Value,
}
impl Proposal {
    #[cfg(test)]
    pub(super) fn new(doc: &Scene, lib: &Library) -> Result<Self> {
        Self::prepare(doc, lib, false)
    }
    fn prepare(doc: &Scene, lib: &Library, segments: bool) -> Result<Self> {
        let p = if segments {
            Plan::segmented(doc, lib)?
        } else {
            Plan::compute(doc, lib)?
        };
        let report = p.report(doc, lib)?;
        Ok(Self {
            candidate: p.result,
            shifted: p.staggered,
            report,
        })
    }
}
#[derive(Default)]
pub(super) struct Lab {
    pub tab: usize,
    pub panel: usize,
    pub segments: bool,
    pub reveal_selection: bool,
    pub layout_scale: Option<f64>,
    pub cue: Option<(usize, String)>,
    pub selected_view: usize,
    pub plan: Option<Proposal>,
    pub job: Option<mpsc::Receiver<Result<Proposal>>>,
    pub compare: bool,
    pub other: Simulation,
    pub solo: Option<Scene>,
    pub stress: bool,
    pub drag: Option<(usize, Pos2, [f64; 3], f32)>,
    pub next: String,
    pub snap: usize,
    mode: usize,
}
pub(super) fn astral_camera() -> Camera {
    Camera {
        yaw: 0.04,
        pitch: 0.45,
        zoom: 0.275,
        target: [0., 3.75, 0.],
    }
}
pub(super) fn twin_camera() -> Camera {
    Camera {
        yaw: 0.08,
        pitch: 0.29,
        zoom: 0.74,
        target: [0., 2.48, 0.],
    }
}
fn quality(c: &Clip) -> &'static str {
    match c.quality {
        None => "沿用",
        Some(Quality::High) => "精细",
        Some(Quality::Balanced) => "均衡",
        Some(Quality::Economy) => "性能",
    }
}
fn num(ui: &mut Ui, v: &mut u32, low: u32, high: u32) {
    ui.add_sized([61., 23.], DragValue::new(v).range(low..=high));
}
fn divider(ui: &mut Ui, label: &str) {
    ui.add_space(3.);
    ui.separator();
    ui.colored_label(DIM, label);
}
impl Flow {
    pub(super) fn default_camera(&self) -> Camera {
        if matches!(self.doc.id.as_str(), "astral" | "verdict") {
            astral_camera()
        } else if self.doc.id == "resonance" {
            Camera {
                zoom: 0.74 / 2.6,
                target: [0., 6.45, 0.],
                ..twin_camera()
            }
        } else if self.doc.id.starts_with("twins") {
            twin_camera()
        } else {
            camera()
        }
    }
    pub(super) fn twins(&mut self, i: usize) -> Result<()> {
        let doc = Scene::parse(TWINS[i])?;
        let lib = doc.load(builtin)?;
        self.project = None;
        self.reset(doc, lib, Step::Review);
        self.note = "双星陨    ·    星核与冲击波受保护。点「预览智能分配」后对照画面。".into();
        Ok(())
    }
    pub(super) fn viewer(&self) -> View {
        match self.lab.selected_view {
            0 => View::Uniform(Some(self.distance as f64)),
            n => self
                .doc
                .budget
                .observers
                .get(n - 1)
                .copied()
                .map_or(View::Together, View::Observer),
        }
    }
    fn select_view(&mut self, i: usize) {
        if self.lab.selected_view != i {
            self.lab.selected_view = i;
            self.reset_view();
            self.error = None;
        }
    }
    fn start_plan(&mut self) {
        if self.lab.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.lab.job = Some(rx);
        self.running = false;
        self.error = None;
        self.note = "正在核对近景预算、观察位置与保护轨道…".into();
        let doc = self.doc.clone();
        let lib = self.lib.clone();
        let segments = self.lab.segments;
        std::thread::spawn(move || {
            let _ = tx.send(Proposal::prepare(&doc, &lib, segments));
        });
    }
    pub(super) fn poll_plan(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.lab.job else { return };
        match rx.try_recv() {
            Ok(r) => {
                self.lab.job = None;
                if let Some(p) = self.message(r) {
                    self.set_plan(p);
                }
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(40)),
            Err(_) => {
                self.lab.job = None;
                self.error = Some("预算计算中断".into());
            }
        }
    }
    pub(super) fn set_plan(&mut self, p: Proposal) {
        self.reset_view();
        self.note = "金线为当前排期，绿线为建议。先对照画面，再决定是否应用。".into();
        self.lab.plan = Some(p);
    }
    pub(super) fn review_tabs(&mut self, ui: &mut Ui) {
        let mut tab = self.lab.tab;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (i, title) in ["错峰", "智能预算", "观察位置"].iter().enumerate() {
                ui.selectable_value(&mut tab, i, *title);
            }
            if ui
                .link("实机")
                .on_hover_text("Observer 采样和报告")
                .clicked()
            {
                self.running = false;
                self.observer.open = true;
            }
            if ui
                .link("战斗模拟")
                .on_hover_text("多实例压力测试")
                .clicked()
            {
                let result = arena::Arena::from_flow(self);
                if let Some(a) = self.message(result) {
                    self.running = false;
                    self.arena = Some(a);
                }
            }
        });
        if self.lab.tab != tab {
            if tab == 0 || self.lab.tab == 0 {
                self.lab.plan = None;
                self.lab.job = None;
                self.lab.selected_view = 0;
                self.reset_view();
            }
            self.lab.tab = tab;
            self.error = None;
        }
    }
    pub(super) fn priority_ui(&mut self, ui: &mut Ui) {
        if self.selected >= self.doc.clips.len() {
            return;
        }
        let i = self.selected;
        if self.step == Step::Review {
            ui.horizontal(|ui| {
                ui.colored_label(hue(i), format!("{:02}", i + 1));
                egui::ComboBox::from_id_salt("priority-source")
                    .width(ui.available_width() - 12.)
                    .selected_text(self.name(i))
                    .show_ui(ui, |ui| {
                        for j in 0..self.doc.clips.len() {
                            if ui.selectable_label(i == j, self.name(j)).clicked() {
                                self.selected = j;
                            }
                        }
                    });
            });
        } else {
            divider(ui, "视觉优先级");
        }
        let c = &mut self.doc.clips[self.selected];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for p in [
                Priority::Core,
                Priority::Important,
                Priority::Normal,
                Priority::Decorative,
            ] {
                ui.selectable_value(&mut c.priority, p, p.label());
            }
        });
        ui.colored_label(
            DIM,
            format!(
                "{}  ·  {}  ·  {}",
                quality(c),
                if c.priority == Priority::Core {
                    "画质保护"
                } else {
                    "可降档"
                },
                if c.link.is_some() {
                    "事件联动"
                } else if c.window.is_some() {
                    "可错峰"
                } else {
                    "时刻锁定"
                }
            ),
        );
    }
    fn plan_button(&mut self, ui: &mut Ui) {
        if self.lab.job.is_none() {
            ui.checkbox(&mut self.lab.segments, "按时段恢复细节")
                .on_hover_text("预算达标后，分段尝试恢复画质。保留已有节点，并复查整段及余辉。");
        }
        if self.lab.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("正在试算不同排期和质量…");
            });
        } else if ui
            .add_enabled(
                !self.doc.clips.is_empty(),
                Button::new(RichText::new("预览智能分配").color(INK).strong())
                    .fill(MINT)
                    .min_size(vec2(ui.available_width(), 34.)),
            )
            .clicked()
        {
            self.start_plan();
        }
    }
    pub(super) fn budget_ui(&mut self, ui: &mut Ui) {
        let b = &mut self.doc.budget;
        ui.colored_label(DIM, "每 tick 目标    ·    按近景同屏实例合计");
        egui::Grid::new("budget-limits")
            .spacing(vec2(6., 5.))
            .show(ui, |ui| {
                ui.label("命令");
                num(ui, &mut b.commands, 1, 1048576);
                ui.label("请求");
                num(ui, &mut b.requested, 1, 64000000);
                ui.end_row();
                ui.label("单类存活");
                num(ui, &mut b.queue, 1, 16384);
                ui.label("实例");
                num(ui, &mut b.instances, 1, 64);
                ui.end_row();
            });
        ui.horizontal(|ui| {
            ui.label("预留");
            ui.add(DragValue::new(&mut b.reserve).range(0..=90).suffix("%"));
            ui.checkbox(&mut b.distance_lod, "距离分档")
                .on_hover_text("缺少原有分档的轨道按 12 / 20 / 28 格分档。导出时同样生效。");
        });
        let caps = b.targets();
        let mut accept = false;
        let mut discard = false;
        let mut compare = false;
        let mut save = false;
        let mut seek = None;
        if let Some(p) = &self.lab.plan {
            let a = &p.report["before"];
            let z = &p.report["after"];
            let fit = z["within_target"] == true;
            ui.colored_label(
                if fit { MINT } else { AMBER },
                if fit {
                    "预计达标    ·    预留已计入"
                } else {
                    "仍有超额    ·    检查保护轨道和实例数"
                },
            );
            egui::Grid::new("proposal-details")
                .spacing(vec2(10., 4.))
                .show(ui, |ui| {
                    for t in ["近景峰值", "当前", "方案", "目标"] {
                        ui.colored_label(DIM, t);
                    }
                    ui.end_row();
                    for (i, (name, k)) in [
                        ("命令", "peak_sites"),
                        ("请求", "peak_requested"),
                        ("单类存活", "peak_per_queue"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.label(*name);
                        ui.label(a[k].to_string());
                        ui.colored_label(
                            if z[k].as_u64().unwrap_or(0) > caps[i] {
                                AMBER
                            } else {
                                MINT
                            },
                            z[k].to_string(),
                        );
                        ui.label(caps[i].to_string());
                        ui.end_row();
                    }
                });
            if z["queue_risk"] == true {
                ui.colored_label(
                    AMBER,
                    format!("单类保守上界 {}，仍有挤出风险", z["queue_upper"]),
                );
            }
            ui.horizontal(|ui| {
                compare = accent(ui, "画面对照");
                accept = ui
                    .add_enabled(p.candidate != self.doc, Button::new("应用方案"))
                    .clicked();
                discard = ui.button("取消").clicked();
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("命令 {} t", a["peak_tick"])).clicked() {
                    seek = a["peak_tick"].as_u64();
                }
                if ui.button(format!("队列 {} t", a["queue_tick"])).clicked() {
                    seek = a["queue_tick"].as_u64();
                }
            });
            save = ui
                .button("另存三版    ·    原稿 / 错峰 / 智能")
                .on_hover_text("在 MCFX/scenes 建立含 Pattern 副本的独立场景，不改动工程")
                .clicked();
            ui.collapsing("哪些片段会变化", |ui| {
                for (i, (c, d)) in self.doc.clips.iter().zip(&p.candidate.clips).enumerate() {
                    if c != d {
                        ui.colored_label(
                            hue(i),
                            format!(
                                "{}  {}到{} t  {}到{}  {}节点",
                                self.name(i),
                                c.start,
                                d.start,
                                quality(c),
                                quality(d),
                                d.quality_keys.len()
                            ),
                        );
                    }
                }
            });
        } else {
            if let Some(m) = &self.mix {
                let [cmd, _, queue] = self.doc.budget.peaks(m);
                ui.label(format!("当前视点    命令 {cmd}   单类存活 {queue}"));
            }
            self.plan_button(ui);
        }
        if let Some(t) = seek {
            self.stop(t as u32);
        }
        if compare {
            self.begin_compare();
        }
        if accept && let Some(p) = self.lab.plan.take() {
            self.doc = p.candidate;
            self.note = "已应用智能分配。Ctrl+Z 恢复原稿。".into();
        }
        if discard {
            self.lab.plan = None;
            self.suggestion = None;
            self.analysis = None;
            self.note = "已取消建议，原稿保留。".into();
        }
        if save {
            let r = self.save_triplet();
            self.message(r);
        }
        divider(ui, "视觉优先级    ·    核心片段保留原画质");
        self.priority_ui(ui);
        if let Some(c) = self.doc.clips.get_mut(self.selected) {
            Self::window_ui(ui, c, self.doc.duration_ticks);
        }
        self.contributions(ui);
    }
    fn contributions(&mut self, ui: &mut Ui) {
        let Some(m) = &self.mix else { return };
        divider(ui, "当前视点    ·    各片段命令 / 预计存活");
        let mut rows = vec![];
        for i in 0..m.tracks.len() {
            let v = m
                .contribution(i, self.tick)
                .copies(self.doc.budget.instances);
            rows.push((v.alive(), v.commands, i));
        }
        rows.sort_by_key(|v| std::cmp::Reverse(*v));
        for (live, cmd, i) in rows {
            if ui
                .selectable_label(
                    i == self.selected,
                    RichText::new(format!("{}    {} / {}", self.name(i), cmd, live)).color(hue(i)),
                )
                .clicked()
            {
                self.selected = i;
            }
        }
    }
    pub(super) fn save_triplet(&mut self) -> Result<()> {
        let p = self.lab.plan.as_ref().context("需要先试算")?;
        let mut copy = Self::start(self.root.clone(), None)?;
        for (s, suffix, title) in [
            (&self.doc, "raw", "原稿"),
            (&p.shifted, "shift", "错峰"),
            (&p.candidate, "smart", "智能"),
        ] {
            let mut d = s.clone();
            d.id = format!("{}_{}", s.id.chars().take(41).collect::<String>(), suffix);
            d.label = format!(
                "{} · {title}",
                s.label.chars().take(108).collect::<String>()
            );
            copy.reset(d, self.lib.clone(), Step::Publish);
            copy.save()?;
        }
        self.note = "三份可编辑场景已保存到 MCFX/scenes，首页「最近保存」可打开。".into();
        Ok(())
    }
}
impl Flow {
    pub(super) fn observers_ui(&mut self, ui: &mut Ui) {
        ui.colored_label(DIM, "单独站位看分档，多人同场按每轨最近者。");
        ui.checkbox(
            &mut self.doc.budget.distance_lod,
            "为未分档片段启用 12 / 20 / 28 格分档",
        );
        let n = self.doc.budget.observers.len();
        let mut pick = self.lab.selected_view;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut pick, 0, "统一距离");
            if ui
                .add(
                    DragValue::new(&mut self.distance)
                        .suffix(" 格")
                        .range(0..=520),
                )
                .changed()
            {
                pick = 0;
                self.reset_view();
            }
            ui.selectable_value(&mut pick, n + 1, "共同在场");
        });
        ui.horizontal(|ui| {
            if ui.button("俯视全部").clicked() {
                let r = self
                    .doc
                    .budget
                    .observers
                    .iter()
                    .flat_map(|p| [p[0].abs(), p[2].abs()])
                    .fold(8_f64, f64::max);
                self.camera = Camera {
                    target: [0., 1., 0.],
                    yaw: 0.,
                    pitch: 1.56,
                    zoom: (3.1 / r as f32).max(0.08),
                };
            }
            if ui.button("回到场景").clicked() {
                self.camera = self.default_camera();
            }
            if ui.add_enabled(n < 8, Button::new("＋ 位置")).clicked() {
                self.doc.budget.observers.push([6., 1.6, 5.]);
                pick = n + 1;
            }
        });
        divider(ui, "选择观察点    ·    命令峰值  当前 到 方案");
        let mut delete = None;
        for (i, p) in self.doc.budget.observers.iter_mut().enumerate() {
            ui.push_id(("observer", i), |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut pick,
                        i + 1,
                        format!(
                            "P{}   {:.1} 格",
                            i + 1,
                            p.iter().map(|x| x * x).sum::<f64>().sqrt()
                        ),
                    );
                    if let Some(plan) = &self.lab.plan {
                        let s = &plan.report["observers"][i];
                        ui.colored_label(
                            MINT,
                            format!(
                                "{} 到 {}",
                                s["before"]["peak_sites"], s["after"]["peak_sites"]
                            ),
                        );
                    }
                    if n > 1 && ui.small_button("×").clicked() {
                        delete = Some(i);
                    }
                });
                if pick == i + 1 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        for (k, x) in p.iter_mut().enumerate() {
                            ui.colored_label(crate::view::COLORS[k], ["X", "Y", "Z"][k]);
                            ui.add_sized(
                                [55., 23.],
                                DragValue::new(x)
                                    .range(-1e5..=1e5)
                                    .speed(0.1)
                                    .max_decimals(2),
                            );
                        }
                    });
                }
            });
        }
        if let Some(i) = delete {
            self.doc.budget.observers.remove(i);
            pick = 0;
            self.lab.drag = None;
        }
        self.select_view(pick);
        if let Some(r) = &self.lab.plan {
            ui.colored_label(
                DIM,
                format!(
                    "同场选档后峰值    {} 条 / t",
                    r.report["together"]["peak_sites"]
                ),
            );
            if accent(ui, "用此视点对照画面") {
                self.begin_compare();
            }
        } else {
            self.plan_button(ui);
        }
        if let Some(m) = &self.mix {
            let [cmd, req, q] = self.doc.budget.peaks(m);
            ui.label(format!("当前   {cmd} 条   {req} 颗   单类预计 {q}"));
        }
        ui.colored_label(
            DIM,
            "拖动视口里的 P 点调整位置。分析采用点到每轨运动原点的距离，与镜头缩放无关。",
        );
        self.contributions(ui);
    }
    pub(super) fn observer_handles(&mut self, ui: &Ui, rect: Rect, resp: &egui::Response) {
        let paint = ui.painter_at(rect);
        let origin = self.camera.project(rect, [0., 0., 0.]).0;
        let press = ui.input(|i| i.pointer.press_origin());
        let mut pick = None;
        for (i, pt) in self.doc.budget.observers.iter().enumerate() {
            let (at, k) = self.camera.project(rect, pt.map(|n| n as f32));
            if !rect.contains(at) {
                continue;
            }
            let color = if self.lab.selected_view == i + 1 {
                MINT
            } else {
                AMBER
            };
            paint.line_segment([origin, at], (1., color.gamma_multiply(0.42)));
            paint.circle_filled(at, 12., INK);
            paint.circle_stroke(at, 12., Stroke::new(1.6_f32, color));
            paint.text(
                at,
                Align2::CENTER_CENTER,
                format!("P{}", i + 1),
                FontId::proportional(12.),
                color,
            );
            if resp.clicked()
                && resp
                    .interact_pointer_pos()
                    .is_some_and(|p| p.distance(at) < 15.)
            {
                pick = Some(i + 1);
            }
            if resp.drag_started_by(egui::PointerButton::Primary)
                && let Some(p) = press
                && p.distance(at) < 15.
            {
                self.lab.drag = Some((i, p, *pt, k));
                pick = Some(i + 1);
            }
        }
        if let Some(i) = pick {
            self.select_view(i);
        }
        if let Some((i, start, pt, k)) = self.lab.drag
            && let Some(p) = resp.interact_pointer_pos()
            && i < self.doc.budget.observers.len()
        {
            let v = self.camera.plane((p - start) / k);
            self.doc.budget.observers[i] =
                std::array::from_fn(|j| (pt[j] + v[j] as f64).clamp(-1e5, 1e5));
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.lab.drag = None;
        }
    }
    pub(super) fn begin_compare(&mut self) {
        if self.lab.plan.is_none() {
            return;
        }
        self.lab.compare = true;
        self.lab.mode = 0;
        self.toggle_render();
    }
    pub(super) fn screen_modes(&mut self, ui: &mut Ui) {
        if self.lab.compare {
            for (i, name) in ["同步分屏", "当前", "建议", "删减点"].iter().enumerate() {
                ui.selectable_value(&mut self.lab.mode, i, *name);
            }
        } else if self.lab.solo.is_some() {
            ui.colored_label(AMBER, "Pattern 独奏");
            ui.label(self.name(self.selected));
        } else if self.listen.active() {
            ui.colored_label(AMBER, format!("{} · 仅试听", self.listen.status()));
        } else {
            ui.strong(&self.doc.label);
            ui.label(format!("{} 个片段", self.doc.clips.len()));
        }
        if self.doc.budget.instances > 1
            && ui
                .checkbox(
                    &mut self.lab.stress,
                    format!("同位叠加 ×{}", self.doc.budget.instances),
                )
                .changed()
        {
            self.simulation = Simulation::default();
            self.lab.other = Simulation::default();
        }
    }
    pub(super) fn paint_pair(&mut self, ui: &Ui, rect: Rect) {
        let view = self.viewer();
        let Some(plan) = &self.lab.plan else {
            return;
        };
        let painter = ui.painter_at(rect);
        let mode = self.lab.mode;
        let copies = if self.lab.stress {
            self.doc.budget.instances
        } else {
            1
        };
        let atlas = self
            .atlas
            .get_or_insert_with(|| Atlas::upload(ui.ctx(), None));
        for (i, (doc, sim, name, col)) in [
            (&self.doc, &mut self.simulation, "A    当前", AMBER),
            (&plan.candidate, &mut self.lab.other, "B    智能预算", MINT),
        ]
        .into_iter()
        .enumerate()
        {
            if (mode == 1 && i == 1) || (mode >= 2 && i == 0) {
                continue;
            }
            let mut area = rect;
            if mode == 0 {
                if i == 0 {
                    area.max.x = rect.center().x - 1.;
                } else {
                    area.min.x = rect.center().x + 1.;
                }
                painter.vline(rect.center().x, rect.y_range(), (1., EDGE));
            }
            let pane = ui.painter_at(area);
            if let Err(e) = sim.scene_at(doc, &self.lib, self.tick, view, copies) {
                pane.text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    e.to_string(),
                    FontId::proportional(14.),
                    AMBER,
                );
                continue;
            }
            let mut camera = self.camera;
            if mode == 0 {
                camera.zoom *= 0.88;
            }
            sim.paint(ui, area, camera, atlas);
            let size = doc
                .frame_at(&self.lib, self.tick, view)
                .map_or(0, |v| v.len())
                * copies as usize;
            let tag = area.left_top() + vec2(18., 16.);
            let label = format!("{name}     {size} 条  /  {} 颗可见", sim.count());
            pane.rect_filled(
                Rect::from_min_size(tag - vec2(7., 5.), vec2(304., 29.)),
                4,
                Color32::from_rgb(15, 25, 38),
            );
            pane.text(tag, Align2::LEFT_TOP, label, FontId::proportional(15.), col);
            if sim.limited {
                pane.text(
                    tag + vec2(0., 30.),
                    Align2::LEFT_TOP,
                    "预览队列已满，部分粒子未显示",
                    FontId::proportional(13.),
                    AMBER,
                );
            }
        }
        if mode == 3 {
            // Compare the same source times so a shifted cue is not mistaken for thinning.
            let mut aligned = self.doc.clone();
            for (a, b) in aligned.clips.iter_mut().zip(&plan.candidate.clips) {
                a.start = b.start;
            }
            let (mut before, mut after) = (vec![], vec![]);
            let orig = aligned.indexed_frame(&self.lib, self.tick, view, Some(&mut before));
            let alt = plan
                .candidate
                .indexed_frame(&self.lib, self.tick, view, Some(&mut after));
            if let (Ok(frame), Ok(_)) = (orig, alt) {
                let ids: std::collections::HashSet<_> = after.into_iter().collect();
                let mut n = 0;
                for (s, id) in frame.iter().zip(before) {
                    if !ids.contains(&id) {
                        n += 1;
                        painter.circle_stroke(
                            self.camera.project(rect, s.position.map(|v| v as f32)).0,
                            2.7,
                            (1., Color32::from_rgb(255, 101, 137)),
                        );
                    }
                }
                painter.text(
                    rect.center_bottom() - vec2(0., 20.),
                    Align2::CENTER_BOTTOM,
                    format!("粉色圈    ·    排期对齐后本帧减少 {n} 个发射点 / 实例"),
                    FontId::proportional(15.),
                    PAPER,
                );
            }
        }
    }
}
