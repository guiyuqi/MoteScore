use super::{
    Camera, DIM, MINT, Studio, accent,
    material::{self, Atlas},
    particles::{Filter, Simulation},
};
use anyhow::Result;
use eframe::egui::{self, Align, Color32, Frame, Layout, RichText};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

struct Chase {
    start: u32,
    path: Vec<crate::view::V>,
    zoom: f32,
}
impl Chase {
    fn for_editor(app: &Studio) -> Option<Self> {
        if !app.events_open() {
            return None;
        }
        let (batch, b) = app.active_batch()?;
        let origin = app
            .channels
            .events
            .anchor
            .min(b.instances.len().saturating_sub(1));
        let u = b.instances.get(origin).filter(|u| !u.poses.is_empty())?;
        let id = app.doc["emitters"][app.selected]["id"].as_str()?;
        // Bound the complete shot instead of resizing the lens on every
        // wing beat. Camera::project uses a 25-unit perspective distance.
        let mut radius = 0.1_f64;
        for (age, pose) in u.poses.iter().enumerate() {
            for p in app.effect.child_samples(id, u.start + age as u32) {
                if (p.batch, p.origin) != (batch, origin) {
                    continue;
                }
                let d = p
                    .position
                    .iter()
                    .zip(pose.position)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f64>()
                    .sqrt();
                radius = radius.max(d + 0.12 * p.dust.scale);
            }
        }
        let r = radius as f32;
        let zoom = (3.4 * (1. - r / 25.).max(0.4) / r).min(8.);
        Some(Self {
            start: u.start,
            path: u
                .poses
                .iter()
                .map(|p| p.position.map(|v| v as f32))
                .collect(),
            zoom,
        })
    }
}
impl Render {
    pub(super) fn preview_camera(&self, mut camera: Camera, tick: u32) -> Camera {
        if self.following
            && let Some(chase) = &self.chase
        {
            let i = (tick.saturating_sub(chase.start) as usize).min(chase.path.len() - 1);
            camera.target = chase.path[i];
            camera.zoom *= chase.zoom / self.edit_camera.zoom.max(0.001);
        }
        camera
    }
}
pub(super) struct Render {
    pub(super) continuity: super::continuity::Review,
    pub(super) review: super::focus::review::Review,
    pub(super) vision: super::focus::vision::Review,
    edit_tick: u32,
    edit_elapsed: u64,
    edit_camera: Camera,
    span: u32,
    millis: u64,
    simulation: Simulation,
    filter: Filter,
    chase: Option<Chase>,
    following: bool,
    original: Option<(mcfx::effect::Effect, Simulation)>,
    grade_pair: bool,
    heat: bool,
    textures: Materials,
}
#[cfg(test)]
impl Render {
    pub(super) fn grade_state(&self) -> (bool, usize, Option<mcfx::color::Backdrop>) {
        (
            self.grade_pair && self.original.is_some(),
            self.filter.grade,
            self.filter.background,
        )
    }
    pub(super) fn inspect(&mut self, mode: &str) {
        self.following = self.chase.is_some();
        self.filter.child = true;
        self.filter.debug = mode == "debug";
        self.filter.mode = match mode {
            "now" => 1,
            "after" => 2,
            "outline" => 3,
            _ => 0,
        };
    }
}
pub(super) struct Materials {
    pub(super) atlas: Atlas,
    pending: Option<mpsc::Receiver<Result<material::Source>>>,
    pub(super) error: String,
}
impl Materials {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        Self {
            atlas: Atlas::upload(ctx, None),
            pending: None,
            error: String::new(),
        }
    }
    pub(super) fn menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("材质", |ui| {
            ui.label("拖入 PNG，或同时拖入最多 4 份 JAR / ZIP。后面的包优先。");
            ui.label("仅在本次预览读取，不写入工程和数据包。");
            if ui.button("恢复程序材质").clicked() {
                *self = Self::new(ui.ctx());
                ui.close();
            }
        });
        if self.pending.is_some() {
            ui.spinner();
        }
        ui.add(egui::Label::new(RichText::new(&self.atlas.name).color(MINT)).truncate());
    }

    pub(super) fn material(&mut self, ctx: &egui::Context) {
        if let Some(tx) = &self.pending {
            match tx.try_recv() {
                Ok(Ok(data)) => {
                    self.atlas = Atlas::upload(ctx, Some(data));
                    self.error.clear();
                }
                Ok(Err(e)) => self.error = format!("材质未切换   {e:#}"),
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(25));
                    return;
                }
                Err(_) => self.error = "读取材质时线程中断".into(),
            }
            self.pending = None;
        }
        let paths: Vec<_> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !paths.is_empty() {
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(material::load(&paths));
            });
            ctx.request_repaint();
        }
    }
}
impl Studio {
    pub(super) fn can_render(&self) -> bool {
        self.pending.is_none()
            && !self.library.open
            && self.anim.drag.is_none()
            && self.arrange.slide.is_none()
            && self.sketch.is_none()
            && !self.editing()
            && !self.tools.navigating()
            && self.anim.preset.is_none()
            && self.anim.timing.is_none()
            && self.arrange.clips.is_none()
            && self.arrange.grouping.is_none()
            && !self.import.active()
    }
    pub(super) fn start_render(&mut self, ctx: &egui::Context) {
        if !self.can_render() {
            return;
        }
        self.render = Some(Box::new(Render {
            continuity: super::continuity::Review::new(self),
            review: super::focus::review::Review::new(self),
            vision: super::focus::vision::Review::new(self),
            edit_tick: self.tick,
            edit_elapsed: self.elapsed,
            edit_camera: self.camera,
            simulation: Simulation::default(),
            filter: Filter::default(),
            following: false,
            chase: Chase::for_editor(self),
            original: None,
            grade_pair: false,
            heat: false,
            span: self.effect.preview_duration(),
            millis: 50,
            textures: Materials::new(ctx),
        }));
        self.running = true;
        self.time = Instant::now();
        ctx.request_repaint();
    }
    pub(super) fn start_comparison(&mut self, ctx: &egui::Context) {
        if !self.can_render() || !self.perf.policy.active() || self.perf.error.is_some() {
            return;
        }
        if self.effect.counts.peak > 16384 {
            self.message = "原始画面超过单帧 16384 点，按 F6 可单独查看优化结果".into();
            return;
        }
        let Ok(original) = mcfx::effect::Effect::parse(&self.snapshot) else {
            return;
        };
        self.start_render(ctx);
        if let Some(r) = &mut self.render {
            r.original = Some((original, Simulation::default()));
        }
        self.running = false;
    }
    // Preserve both the admitted slots and size/ink pass. Only suppress
    // the three colour grades, using the very same deployment quality.
    fn grade_original(&self, light_only: bool) -> anyhow::Result<mcfx::effect::Effect> {
        let mut doc = self.doc.clone();
        let remove = |obj: &mut serde_json::Value, key: &str| {
            if let Some(o) = obj.as_object_mut() {
                o.remove(key);
            }
        };
        if let Some(score) = doc.get_mut("color_score") {
            remove(score, "lighting");
            if !light_only {
                remove(score, "master");
            }
        }
        if !light_only {
            if let Some(assets) = doc
                .pointer_mut("/color_score/assets")
                .and_then(|v| v.as_array_mut())
            {
                for a in assets {
                    remove(a, "grade");
                }
            }
            for e in doc["emitters"]
                .as_array_mut()
                .ok_or_else(|| anyhow::anyhow!("作品缺少笔触"))?
            {
                if let Some(v) = e.pointer_mut("/refine/color") {
                    remove(v, "grade");
                }
            }
        }
        let mut fx = mcfx::effect::Effect::parse(&serde_json::to_vec(&doc)?)?;
        fx.set_output(&self.perf.policy, self.perf.band())?;
        let delta = fx.sampling_delta(&self.effect)?;
        anyhow::ensure!(
            delta.identical && delta.resized == 0,
            "调色前后采样或粒径变化，请先核对画质设置"
        );
        Ok(fx)
    }
    pub(super) fn show_render(&mut self, ctx: &egui::Context, duration: u32, looping: bool) {
        let mut render = self.render.take().unwrap();
        let mut exit = false;
        let mut to_rules = false;
        let mut to_brush = false;
        let mut heat_target = None;
        let span = if render.vision.open && render.original.is_none() {
            self.effect
                .vision_report()
                .map_or(render.span, |r| r.frames.len() as u32)
        } else {
            render.span
        };
        // Switching from material preview to a shorter history while the
        // non-looping tail plays must clamp before advance subtracts the tick.
        if self.tick >= span {
            self.jump(span - 1);
        }
        if self.pending.is_none() {
            render.textures.material(ctx);
            if !ctx.wants_keyboard_input() {
                exit =
                    ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::F6));
                if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                    self.toggle(span, looping);
                }
                if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                    self.jump(self.tick.saturating_sub(1));
                }
                if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                    self.jump((self.tick + 1).min(span - 1));
                }
            }
            if self.running {
                let elapsed = self.time.elapsed().as_millis() as u64 / render.millis;
                if elapsed > 0 {
                    self.time += Duration::from_millis(elapsed * render.millis);
                    if render.following
                        && let Some(Chase { start, path, .. }) = &render.chase
                    {
                        self.seek(
                            start
                                + (self.tick.saturating_sub(*start) + elapsed as u32)
                                    % path.len() as u32,
                        );
                    } else {
                        self.advance(elapsed as u32, span, looping);
                    }
                }
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }
        let edge = Frame::NONE
            .fill(Color32::from_rgb(14, 23, 35))
            .inner_margin(egui::Margin::symmetric(18, 6));
        egui::TopBottomPanel::top("render_header")
            .frame(edge)
            .exact_height(52.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("MCFX").size(20.).strong().color(MINT));
                    ui.label(
                        RichText::new(if render.original.is_some() {
                            "同帧对照"
                        } else {
                            "渲染预览"
                        })
                        .color(DIM),
                    );
                    ui.separator();
                    let title = self.doc["label"]
                        .as_str()
                        .unwrap_or(self.doc["id"].as_str().unwrap());
                    ui.add_sized(
                        [165., 24.],
                        egui::Label::new(RichText::new(title).strong()).truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        exit |= accent(ui, "返回编辑   Esc");
                        if render.vision.open && render.original.is_none() {
                            to_rules = super::assembly::button(ui, "返回规则");
                            to_brush = super::assembly::button(ui, "返回笔刷");
                            exit |= to_rules || to_brush;
                            ui.label("投影估算");
                            return;
                        }
                        if render.grade_pair && super::assembly::button(ui, "结束调色对照") {
                            render.grade_pair = false;
                            render.heat = false;
                            render.original = None;
                        }
                        if render.grade_pair {
                            super::assembly::hit(
                                ui.toggle_value(&mut render.heat, "差异热图"),
                                "差异热图",
                            );
                        }
                        if !render.review.open && ui.button("复位视角").clicked() {
                            self.reset_camera();
                        }
                        if !render.review.open && ui.button("俯视").clicked() {
                            self.camera.pitch = std::f32::consts::FRAC_PI_2;
                            self.camera.yaw = 0.;
                        }
                        ui.separator();
                        render.textures.menu(ui);
                    });
                });
            });
        if render.original.is_none()
            && !render.vision.open
            && !render.review.open
            && render.continuity.available()
        {
            egui::TopBottomPanel::top("stroke_review")
                .frame(edge)
                .show(ctx, |ui| {
                    render.continuity.controls(ui, self);
                    if render.continuity.open {
                        render.following = false;
                    }
                });
        }
        if !render.continuity.open
            && render.original.is_none()
            && !render.review.open
            && self.effect.vision_report().is_some()
        {
            egui::TopBottomPanel::top("vision_review")
                .frame(edge)
                .show(ctx, |ui| {
                    render.vision.controls(ui, self);
                    if render.vision.open {
                        render.following = false;
                    }
                });
        }
        if !render.continuity.open
            && render.original.is_none()
            && !render.vision.open
            && render.review.available()
        {
            egui::TopBottomPanel::top("review")
                .frame(edge)
                .show(ctx, |ui| {
                    render.review.controls(ui, self);
                    if render.review.open {
                        render.following = false;
                    }
                });
        }
        if !render.continuity.open
            && render.original.is_none()
            && !render.review.open
            && !render.vision.open
        {
            egui::TopBottomPanel::top("readability")
                .frame(edge)
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("可读性").color(MINT));
                        for (i, label) in ["完整", "当刻", "余辉", "轮廓"].iter().enumerate()
                        {
                            ui.selectable_value(&mut render.filter.mode, i, *label);
                        }
                        ui.separator();
                        let (menu, _) = egui::containers::menu::MenuButton::new("背景与调色")
                            .config(
                                egui::containers::menu::MenuConfig::default()
                                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                            )
                            .ui(ui, |ui| {
                                ui.label("参照背景");
                                ui.selectable_value(&mut render.filter.background, None, "默认");
                                for b in mcfx::color::Backdrop::ALL {
                                    super::assembly::hit(
                                        ui.selectable_value(
                                            &mut render.filter.background,
                                            Some(b),
                                            b.label(),
                                        ),
                                        b.label(),
                                    );
                                }
                                ui.separator();
                                for (k, name) in
                                    ["彩色", "灰度", "弱对比提示"].into_iter().enumerate()
                                {
                                    super::assembly::hit(
                                        ui.selectable_value(&mut render.filter.grade, k, name),
                                        name,
                                    );
                                }
                                let light_only =
                                    self.doc.pointer("/color_score/lighting").is_some()
                                        && super::assembly::button(ui, "只对照动态光色");
                                if light_only
                                    || (self.doc.get("color_score").is_some()
                                        || self.doc["emitters"].as_array().is_some_and(|rows| {
                                            rows.iter()
                                                .any(|e| e.pointer("/refine/color").is_some())
                                        }))
                                        && super::assembly::button(ui, "调色前后同帧对照")
                                {
                                    self.running = false;
                                    match self.grade_original(light_only) {
                                        Ok(fx) => {
                                            render.original = Some((fx, Simulation::default()));
                                            render.grade_pair = true;
                                        }
                                        Err(e) => {
                                            render.textures.error = format!("无法比较 · {e:#}")
                                        }
                                    }
                                    ui.close();
                                }
                            });
                        super::assembly::hit(menu, "背景与调色");
                        ui.checkbox(&mut render.filter.child, "只看二次发射");
                        if let Some(Chase { start, path, .. }) = &render.chase
                            && super::assembly::hit(
                                ui.toggle_value(&mut render.following, "跟拍循环")
                                    .on_hover_text(
                                        "放大并跟随进入 F6 时选择的实例，只循环这段运动",
                                    ),
                                "跟拍循环",
                            )
                            && render.following
                        {
                            if self.tick < *start || self.tick >= *start + path.len() as u32 {
                                self.seek(*start);
                            }
                            render.filter.child = true;
                        }
                        ui.checkbox(&mut render.filter.debug, "重叠提示")
                            .on_hover_text(
                                "按 4 × 4 屏幕网格估算新旧颗粒的重合。红圈标出叠在余辉上的当刻点。",
                            );
                        ui.separator();
                        for (factor, label) in [(1.7, "近景"), (1., "中景"), (0.55, "远景")] {
                            if ui.button(label).clicked() {
                                self.camera.zoom = render.edit_camera.zoom * factor;
                            }
                        }
                    });
                });
        }
        let (lo, hi) = render
            .chase
            .as_ref()
            .filter(|_| render.following)
            .map_or((0, span - 1), |Chase { start, path, .. }| {
                (*start, *start + path.len() as u32 - 1)
            });
        if self.tick < lo || self.tick > hi {
            self.seek(self.tick.clamp(lo, hi));
        }
        egui::TopBottomPanel::bottom("render_controls")
            .frame(edge)
            .exact_height(64.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if accent(ui, if self.running { "暂停" } else { "播放" }) {
                        self.toggle(span, looping);
                    }
                    if ui.button("重播").clicked() {
                        self.seek(
                            render
                                .chase
                                .as_ref()
                                .filter(|_| render.following)
                                .map_or(0, |x| x.start),
                        );
                        self.running = true;
                    }
                    for (name, speed) in [("¼×", 200), ("½×", 100), ("1×", 50)] {
                        if ui
                            .selectable_value(&mut render.millis, speed, name)
                            .clicked()
                        {
                            self.time = Instant::now();
                        }
                    }
                    ui.separator();
                    let mut t = self.tick;
                    ui.spacing_mut().slider_width = (ui.available_width() - 204.).max(100.);
                    if ui
                        .add(egui::Slider::new(&mut t, lo..=hi).show_value(false))
                        .changed()
                    {
                        self.jump(t);
                    }
                    ui.monospace(format!("{:>4} / {} t", self.tick, hi));
                    ui.colored_label(
                        DIM,
                        if render.following {
                            "跟拍"
                        } else if looping {
                            "循环"
                        } else if self.tick >= duration {
                            "消散"
                        } else {
                            "单次"
                        },
                    );
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(5, 10, 20)))
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                if render.vision.open && render.original.is_none() {
                    render.vision.draw(ui, &response, self);
                    return;
                }
                if render.review.open {
                    if let Err(e) = render.review.draw(
                        ui,
                        rect,
                        self,
                        &mut render.simulation,
                        &render.textures.atlas,
                    ) {
                        self.running = false;
                        ui.painter_at(rect).text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            e.to_string(),
                            egui::FontId::proportional(16.),
                            Color32::GOLD,
                        );
                    }
                    return;
                }
                self.camera.navigate(&response, self.invert_x);
                let painter = ui.painter_at(rect);
                if render.continuity.open && render.original.is_none() {
                    if let Err(err) = render.continuity.draw(
                        ui,
                        rect,
                        self,
                        &mut render.simulation,
                        &render.textures.atlas,
                    ) {
                        self.running = false;
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            err.to_string(),
                            egui::FontId::proportional(16.),
                            Color32::GOLD,
                        );
                    }
                    return;
                }
                let light = render.filter.background == Some(mcfx::color::Backdrop::Paper);
                let text_tint = if light {
                    Color32::from_rgb(40, 55, 67)
                } else {
                    DIM
                };
                let paper = render.filter.paper();
                painter.rect_filled(
                    rect,
                    0.,
                    if render.filter.grade == 1 {
                        render.filter.tint(paper)
                    } else {
                        paper
                    },
                );
                if let Some((raw, sim)) = &mut render.original {
                    let mut left = rect;
                    left.max.x = rect.center().x;
                    let mut right = rect;
                    right.min.x = rect.center().x;
                    painter.vline(
                        rect.center().x,
                        rect.y_range(),
                        (1., Color32::from_rgb(40, 59, 76)),
                    );
                    let caption = if self.perf.policy.distance_enabled() {
                        format!("{} · {} 格", self.perf.band().name(), self.perf.distance)
                    } else {
                        "固定质量".to_owned()
                    };
                    for (area, e, s, title, tint) in [
                        (
                            left,
                            &*raw,
                            &mut *sim,
                            if render.grade_pair {
                                "调色前"
                            } else {
                                "原始"
                            }
                            .to_owned(),
                            Color32::from_rgb(251, 193, 105),
                        ),
                        (
                            right,
                            &self.effect,
                            &mut render.simulation,
                            if render.grade_pair {
                                "调色后".to_owned()
                            } else {
                                format!("优化 · {caption}")
                            },
                            MINT,
                        ),
                    ] {
                        let pos = area.min + egui::vec2(23., 21.);
                        let text = if let Err(err) = s.seek(e, self.tick, duration, looping) {
                            self.running = false;
                            err.to_string()
                        } else {
                            let mut camera = self.camera;
                            camera.zoom *= 0.88;
                            s.filtered(ui, area, camera, &render.textures.atlas, render.filter);
                            format!(
                                "{title}   ·   {} 颗{}",
                                s.count(),
                                if s.limited {
                                    " (达到预览上限)"
                                } else {
                                    ""
                                }
                            )
                        };
                        painter.text(
                            pos,
                            egui::Align2::LEFT_TOP,
                            text,
                            egui::FontId::proportional(17.),
                            if light { text_tint } else { tint },
                        );
                        if let Some(profile) = e.load_profile() {
                            let total: u64 = profile.iter().map(|t| t.commands).sum();
                            let peak = profile.iter().map(|t| t.commands).max().unwrap();
                            let current = profile.get(self.tick as usize).map_or(0, |t| t.commands);
                            let base = area.left_bottom() + egui::vec2(23., -22.);
                            painter.text(
                                base,
                                egui::Align2::LEFT_BOTTOM,
                                format!(
                                    "当前 {current} 条   /   峰值 {peak}   /   周期 {total} 条"
                                ),
                                egui::FontId::proportional(15.),
                                text_tint,
                            );
                        }
                    }
                    if render.grade_pair && render.heat {
                        let mut camera = self.camera;
                        camera.zoom *= 0.88;
                        let point = response.hover_pos().filter(|x| right.contains(*x));
                        if let Some((key, age)) = sim.difference(
                            &render.simulation,
                            &painter,
                            right,
                            camera,
                            render.filter,
                            point,
                        ) && let Some(row) = self.doc["emitters"].as_array().and_then(|v| {
                            v.iter().position(|e| {
                                e["id"]
                                    .as_str()
                                    .is_some_and(|id| super::particles::delta::key(id) == key)
                            })
                        }) {
                            let birth = if looping {
                                (self.tick + duration - (age as u32 % duration)) % duration
                            } else {
                                self.tick.saturating_sub(age as u32)
                            };
                            painter.text(
                                right.center_top() + egui::vec2(0., 52.),
                                egui::Align2::CENTER_TOP,
                                format!(
                                    "{}   ·   发射 t{birth}",
                                    self.doc["emitters"][row]["id"].as_str().unwrap_or_default()
                                ),
                                egui::FontId::proportional(15.),
                                text_tint,
                            );
                            if response.clicked() {
                                heat_target = Some((row, birth));
                                exit = true;
                            }
                        }
                    }
                    if !render.textures.error.is_empty() {
                        painter.text(
                            rect.center_top(),
                            egui::Align2::CENTER_TOP,
                            &render.textures.error,
                            egui::FontId::proportional(14.),
                            Color32::GOLD,
                        );
                    }
                    return;
                }
                let result = render
                    .simulation
                    .seek(&self.effect, self.tick, duration, looping);
                let (msg, color) = if let Err(e) = result {
                    self.running = false;
                    (e.to_string(), Color32::GOLD)
                } else {
                    let camera = render.preview_camera(self.camera, self.tick);
                    render.simulation.filtered(
                        ui,
                        rect,
                        camera,
                        &render.textures.atlas,
                        render.filter,
                    );
                    if render.filter.debug
                        || render.filter.child
                        || render.filter.mode != 0
                        || render.filter.grade == 2
                    {
                        render.simulation.diagnose(ui, rect, camera, render.filter);
                    }
                    if !render.textures.error.is_empty() {
                        (render.textures.error.clone(), Color32::GOLD)
                    } else if render.simulation.limited {
                        (
                            format!(
                                "显示 {} 颗   ·   预览达到采样上限",
                                render.simulation.count()
                            ),
                            Color32::GOLD,
                        )
                    } else {
                        (
                            format!(
                                "{} 颗   ·   运动估算{}",
                                render.simulation.count(),
                                if self.perf.policy.active() {
                                    format!("   /   {}", self.preview_caption())
                                } else {
                                    String::new()
                                }
                            ),
                            DIM,
                        )
                    }
                };
                painter.text(
                    rect.min + egui::vec2(20., 16.),
                    egui::Align2::LEFT_TOP,
                    msg,
                    egui::FontId::proportional(14.),
                    if light { text_tint } else { color },
                );
                painter.text(
                    rect.right_bottom() - egui::vec2(18., 14.),
                    egui::Align2::RIGHT_BOTTOM,
                    "拖入 PNG / ZIP / JAR 预览本地材质",
                    egui::FontId::proportional(13.),
                    text_tint,
                );
            });
        if exit {
            self.seek(render.edit_tick);
            self.elapsed = render.edit_elapsed;
            self.camera = render.edit_camera;
            self.running = false;
            if let Some((row, birth)) = heat_target {
                self.selected = row;
                if self.doc["color_score"]["lighting"]["unified"] == true
                    || self.doc["emitters"][row]["source"]["kind"] == "ink_stroke"
                {
                    self.open_pen();
                    self.pen.lights(&self.doc);
                } else {
                    self.focus_node(super::Node::Layer(row));
                }
                self.jump(birth.min(duration - 1));
                self.message = format!("已定位差异图层与发射刻 t{birth} · 结合调色轨检查附近的键");
            } else if to_brush {
                self.return_to_brush();
            } else if to_rules {
                self.return_to_vision();
            }
            ctx.request_repaint();
        } else {
            self.render = Some(render);
        }
    }
}
