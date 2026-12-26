//! Live input and replay share one editable list of actions. The preview and
//! the pack resolve hits themselves. No outcomes are authored in the timeline.
use super::*;
use egui::{DragValue, Frame, Key, ScrollArea};
use mcfx::{
    melee::{self as game, Actor, Input, Kind, Melee, Plan as Fight, Policy as Mode, Run},
    observer::{Profile, Request, SkillAudit},
};
type Job = mpsc::Receiver<Result<(PathBuf, String, Option<SkillAudit>)>>;
pub(super) struct Editor {
    pub(super) saved: Melee,
    pub(super) doc: Melee,
    plan: Fight,
    run: Run,
    player: Simulation,
    atlas: Option<Atlas>,
    camera: Camera,
    pub(super) t: u32,
    playing: bool,
    clock: Instant,
    from: usize,
    to: usize,
    selected: usize,
    tab: usize,
    interval: u32,
    repeat: u32,
    record: bool,
    prior: usize,
    drag: Option<(usize, egui::Vec2)>,
    gesture: Option<Melee>,
    undo: Vec<Melee>,
    redo: Vec<Melee>,
    requests: bool,
    guides: bool,
    confirm: Option<bool>,
    error: Option<String>,
    note: String,
    workspace: String,
    job: Option<Job>,
    audit: Option<SkillAudit>,
}
fn save_copy(doc: &Melee, root: &Path) -> Result<PathBuf> {
    let data = serde_json::to_vec_pretty(doc)?;
    let p = Melee::parse(&data)?.resolve()?;
    let tape = serde_json::to_vec(&p.tape(&p.simulate()?))?;
    Melee::read(&tape)?;
    let folder = arena::folder(root, &doc.id)?;
    let path = folder.join(format!("{}.melee.json", doc.id));
    recovery::install_new(&folder.join(format!("{}.replay.json", doc.id)), &tape)?;
    recovery::install_new(&path, &data)?;
    Ok(path)
}
fn fit(d: &Melee) -> Camera {
    let mut lo = d.actors[0].pos;
    let mut hi = lo;
    for pos in d
        .actors
        .iter()
        .map(|a| a.pos)
        .chain(d.obstacles.iter().copied())
        .chain(d.actions.iter().filter_map(|a| match a.input {
            Input::Move { pos, .. } => Some(pos),
            _ => None,
        }))
    {
        for i in 0..2 {
            lo[i] = lo[i].min(pos[i]);
            hi[i] = hi[i].max(pos[i]);
        }
    }
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]) as f32;
    Camera {
        target: [
            ((lo[0] + hi[0]) * 0.5) as f32,
            0.6,
            ((lo[1] + hi[1]) * 0.5) as f32,
        ],
        yaw: -0.34,
        pitch: 0.87,
        zoom: 6.8 / (span + 3.).max(7.),
    }
}
impl Editor {
    pub(super) fn new(doc: Melee, root: &Path) -> Result<Self> {
        let plan = doc.resolve()?;
        let run = plan.simulate()?;
        let (from, to, selected) = doc
            .actions
            .iter()
            .find_map(|a| match a.input {
                Input::Cast {
                    from, to, skill, ..
                } => Some((from, to, skill)),
                _ => None,
            })
            .unwrap_or((0, 1, 0));
        Ok(Self {
            saved: doc.clone(),
            camera: fit(&doc),
            doc,
            plan,
            run,
            from,
            to,
            selected,
            t: 0,
            playing: false,
            clock: Instant::now(),
            player: Default::default(),
            atlas: None,
            tab: 0,
            interval: 10,
            repeat: 4,
            record: false,
            prior: from,
            drag: None,
            gesture: None,
            undo: vec![],
            redo: vec![],
            requests: false,
            guides: true,
            confirm: None,
            error: None,
            note: String::new(),
            workspace: observer::workspace(root),
            job: None,
            audit: None,
        })
    }
    fn refresh(&mut self) {
        match self.plan.update(&self.doc) {
            Ok(r) => {
                self.run = r;
                self.player = Default::default();
                self.error = None;
                self.audit = None;
                self.note.clear();
            }
            Err(e) => {
                self.doc = self.plan.doc.clone();
                self.error = Some(format!("{e:#}"));
                self.playing = false;
            }
        }
        self.selected = self.selected.min(self.doc.skills.len() - 1);
        self.from = self.from.min(self.doc.actors.len() - 1);
        self.to = self.to.min(self.doc.actors.len() - 1);
        if self.from == self.to {
            self.to = usize::from(self.from == 0);
        }
        self.t = self.t.min(self.run.ticks.len() as u32 - 1);
    }
    fn commit(&mut self) {
        if let Some(old) = self.gesture.take()
            && old != self.doc
        {
            self.redo.clear();
            self.undo.push(old);
            if self.undo.len() > 36 {
                self.undo.remove(0);
            }
        }
    }
    fn history(&mut self, back: bool) {
        self.commit();
        let (a, b) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(d) = a.pop() {
            b.push(std::mem::replace(&mut self.doc, d));
            self.refresh();
            self.playing = false;
        }
    }
    fn cast(&mut self, count: u32) {
        for i in 0..count {
            self.doc.cast(
                self.t + i * self.interval,
                self.selected,
                self.from,
                self.to,
            );
        }
    }
    fn choose(&mut self, i: usize, target: bool) {
        if target {
            if i == self.from {
                self.from = self.to;
            }
            self.to = i;
        } else {
            if i == self.to {
                self.to = self.from;
            }
            self.from = i;
        }
    }
    fn move_actor(&mut self, i: usize, pos: game::Xz) {
        let t = self.t;
        let pos = pos.map(|v| (v.clamp(-28., 28.) * 100.).round() / 100.);
        if let Some(a) = self
            .doc
            .actions
            .iter_mut()
            .rev()
            .find(|a| a.tick == t && matches!(a.input,Input::Move{who,..}if who==i))
        {
            a.input = Input::Move { who: i, pos };
        } else {
            self.doc.insert(t, Input::Move { who: i, pos });
        }
    }
    fn delete(&mut self, i: usize) {
        if let Input::Cast { id, .. } = self.doc.actions.remove(i).input {
            self.doc.actions.retain(|a|!matches!(a.input,Input::Pause{id:n}|Input::Resume{id:n}|Input::Cancel{id:n} if id==n));
        }
    }
    fn seek(&mut self, t: u32) {
        self.record = false;
        self.playing = false;
        self.t = t.min(self.run.ticks.len() as u32 - 1);
    }
    fn toggle(&mut self) {
        if !self.playing && self.t + 1 >= self.run.ticks.len() as u32 {
            self.t = 0;
        }
        self.playing = !self.playing;
        self.record &= self.playing;
        self.clock = Instant::now();
    }
    fn save(&mut self, root: &Path) -> bool {
        match save_copy(&self.doc, root) {
            Ok(path) => {
                self.saved = self.doc.clone();
                self.note = format!("已保存  {}", path.display());
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                false
            }
        }
    }
    fn publish(&mut self, root: &Path, capture: bool, profile: Option<PathBuf>) {
        if profile.is_none()
            && let Err(e) = recovery::reserve(root, if capture { 192 } else { 64 })
        {
            self.error = Some(e.to_string());
            return;
        }
        let d = self.doc.clone();
        let root = root.to_owned();
        let workspace = self.workspace.trim().to_owned();
        let t = self.t;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.audit = None;
        self.error = None;
        self.playing = false;
        self.note.clear();
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                let p = d.resolve()?;
                if let Some(file) = profile {
                    let mut data = Profile::open(&file)?;
                    return Ok((file, arena::metrics(&data), Some(data.compare_melee(&p)?)));
                }
                let ns = if d.id.len() <= 8 {
                    format!("j{}", d.id)
                } else {
                    format!("j{}", &pack::hash(d.id.as_bytes())[..8])
                };
                let art = p.compile(&ns)?;
                let base = save_copy(&d, &root)?;
                let dir = base.parent().unwrap();
                let zip = dir.join(format!("{}-1.21.8.zip", d.id));
                art.write_zip(&zip, false)?;
                art.write_zip(&zip, true)?;
                fs::write(
                    dir.join("report.json"),
                    serde_json::to_vec_pretty(&art.stats)?,
                )?;
                if !capture {
                    return Ok((
                        zip,
                        format!(
                            "回放 /function {ns}:spawn    施法 /function {ns}:cast/{}",
                            d.skills[0].id
                        ),
                        None,
                    ));
                }
                let end = p.simulate()?.ticks.len() as u32;
                let mut shots = vec![0, t, end - 1, end + 99];

                shots.sort_unstable();
                shots.dedup();
                let out = dir.join("profile.zip");
                let mut data = Request {
                    workspace,
                    views: vec!["front".into()],
                    runs: 1,
                    aim: 1.,
                    shots,
                }
                .capture(&[zip], &out)?;
                Ok((out, arena::metrics(&data), Some(data.compare_melee(&p)?)))
            })();
            let _ = tx.send(result);
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.job else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok((path, text, a))) => {
                self.job = None;
                self.note = format!("{text}   {}", path.display());
                self.audit = a;
            }
            Ok(Err(e)) => {
                self.job = None;
                self.error = Some(format!("{e:#}"));
            }
            Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(120)),
            Err(_) => {
                self.job = None;
                self.error = Some("战斗采集任务中断".into());
            }
        }
    }

    fn viewport(&mut self, ui: &mut Ui, invert: bool) {
        let (r, res) = ui.allocate_exact_size(
            ui.available_size().max(vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        let cam = self.camera;
        let proj = |[x, z]: game::Xz, h: f32| cam.project(r, [x as f32, h, z as f32]).0;
        let actors = &self.run.ticks[self.t as usize].actors;
        let pick = |pt: Pos2| {
            actors
                .iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    let pos = (*v)?;
                    let foot = proj(pos, 0.);
                    let head = proj(pos, 1.38);
                    let v = head - foot;
                    let d = (foot
                        + v * ((pt - foot).dot(v) / v.length_sq().max(0.01)).clamp(0., 1.))
                    .distance(pt);
                    (d < 19.).then_some((i, d, pt - foot))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        if res.drag_started_by(egui::PointerButton::Primary)
            && let Some((i, _, offset)) = ui.input(|i| i.pointer.press_origin()).and_then(pick)
        {
            self.drag = Some((i, offset));
        }
        let picked = res.interact_pointer_pos().and_then(pick);
        if let Some((i, offset)) = self.drag {
            if let Some(m) = res
                .interact_pointer_pos()
                .and_then(|p| desk::ground(cam, r, p - offset))
            {
                if !self.record {
                    self.playing = false;
                }
                self.move_actor(i, m);
            }
        } else {
            self.camera.navigate(&res, invert);
            if res.clicked()
                && ui.input(|i| i.modifiers.shift)
                && let Some(pos) = res
                    .interact_pointer_pos()
                    .and_then(|p| desk::ground(cam, r, p))
            {
                let pos = pos.map(|v| (v * 100.).round() / 100.);
                if let Some(j) = self
                    .doc
                    .obstacles
                    .iter()
                    .position(|&q| game::distance(pos, q) <= 0.55)
                {
                    self.doc.obstacles.remove(j);
                } else {
                    self.doc.obstacles.push(pos);
                }
            } else if let Some((i, _, _)) = picked
                && (res.clicked() || res.secondary_clicked() || res.double_clicked())
            {
                let double = res.double_clicked();
                if !double {
                    self.prior = self.from;
                    self.choose(i, res.secondary_clicked());
                }
                if double && i != self.prior && self.prior < self.doc.actors.len() {
                    self.from = self.prior;
                    self.to = i;
                    self.cast(1);
                }
            }
        }
        let p = ui.painter_at(r);
        let row = &self.run.ticks[self.t as usize];
        for i in -32..=32 {
            let x = f64::from(i);
            let color = if i == 0 {
                Color32::from_rgb(45, 72, 92)
            } else {
                Color32::from_rgb(25, 40, 55)
            };
            for seg in [[[x, -32.], [x, 32.]], [[-32., x], [32., x]]] {
                p.line_segment(seg.map(|v| proj(v, 0.)), (0.8, color));
            }
        }
        for &[x, z] in &self.doc.obstacles {
            let mut last = [Pos2::ZERO; 2];
            for n in 0..=16 {
                let a = std::f64::consts::TAU * n as f64 / 16.;
                let v = [x + 0.55 * a.cos(), z + 0.55 * a.sin()];
                let ends = [proj(v, 0.), proj(v, 1.8)];
                if n > 0 {
                    for j in 0..2 {
                        p.line_segment([last[j], ends[j]], (1.3, AMBER));
                    }
                }
                if n % 4 == 0 {
                    p.line_segment(ends, (1., AMBER));
                }
                last = ends;
            }
        }
        if self.guides
            && let (Some(&Some(a)), Some(&Some(b))) =
                (row.actors.get(self.from), row.actors.get(self.to))
        {
            let k = &self.doc.skills[self.selected];
            if !self.playing
                && !k.kind.moving()
                && (self.tab == 1 || self.drag.is_some() || row.casts.is_empty())
            {
                let circle = |i: usize| {
                    let angle = std::f64::consts::TAU * i as f64 / 128.;
                    proj(
                        [a[0] + angle.cos() * k.radius, a[1] + angle.sin() * k.radius],
                        0.02,
                    )
                };
                let color = if game::distance(a, b) > k.radius {
                    AMBER
                } else {
                    MINT
                };
                for i in (0..128).step_by(2) {
                    p.line_segment(
                        [circle(i), circle(i + 1)],
                        (1.1, color.gamma_multiply(0.58)),
                    );
                }
                p.text(
                    r.right_top() + vec2(-16., 16.),
                    Align2::RIGHT_TOP,
                    format!(
                        "目标 {:.2} 格   /   半径 {} 格",
                        game::distance(a, b),
                        k.radius
                    ),
                    FontId::proportional(14.),
                    color,
                );
            }
            let (a, b) = (proj(a, 0.04), proj(b, 0.04));
            let dir = (b - a).normalized();
            for j in (0..((b - a).length() as usize).min(6000)).step_by(13) {
                let pt = a + dir * j as f32;
                p.line_segment([pt, pt + dir * 6.], (1.25, MINT.gamma_multiply(0.65)));
            }
        }
        if let Err(e) = self.player.flight(&self.run.playback, self.t, 1) {
            self.error = Some(e.to_string());
        }
        let atlas = self
            .atlas
            .get_or_insert_with(|| Atlas::upload(ui.ctx(), None));
        self.player.paint(ui, r, cam, atlas);
        if self.guides {
            for (i, pos) in row.actors.iter().enumerate() {
                let Some(pos) = pos else { continue };
                let a = proj(*pos, 0.);
                let b = proj(*pos, 1.38);
                let color = if self.from == i {
                    MINT
                } else if self.to == i {
                    AMBER
                } else {
                    Color32::from_rgb(148, 192, 227)
                };
                let active = self.from == i || self.to == i;
                p.circle_stroke(a, if active { 13. } else { 9. }, (1.6, color));
                p.line_segment([a, b], (3., color.gamma_multiply(0.7)));
                p.circle_filled(b, 5., color);
                let marks: String = row.marks[i]
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| **n > self.t)
                    .map(|(j, _)| format!("  印{}", j + 1))
                    .collect();
                let s = format!("{}{}", self.doc.actors[i].name, marks);
                let text = p.layout_no_wrap(s, FontId::proportional(14.), color);
                let left = b - vec2(text.size().x * 0.5, text.size().y + 12.);
                p.rect_filled(
                    Rect::from_min_size(left, text.size()).expand2(vec2(6., 2.)),
                    4.,
                    Color32::from_rgb(15, 27, 40),
                );
                p.galley(left, text, color);
            }
        }
        let stats = &self.run.playback.rows[self.t as usize];
        let origin = r.min + vec2(17., 15.);
        p.text(
            origin,
            Align2::LEFT_TOP,
            format!("{}   /   {:03} t", self.doc.label, self.t),
            FontId::proportional(19.),
            Color32::WHITE,
        );
        p.text(
            origin + vec2(0., 30.),
            Align2::LEFT_TOP,
            format!(
                "{} / 12 实例     {} 条命令     {} 颗粒子",
                row.casts.len(),
                stats.commands,
                stats.requested
            ),
            FontId::proportional(14.),
            MINT,
        );
        if self.guides {
            p.text(
                r.left_bottom() + vec2(17., -14.),
                Align2::LEFT_BOTTOM,
                "左键选角色   ·   右键选目标   ·   拖动走位   ·   双击目标施法",
                FontId::proportional(14.),
                DIM,
            );
        }
    }
    fn timeline(&mut self, ui: &mut Ui) {
        let end = self.run.ticks.len() as u32;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.playing { "暂停" } else { "播放" })
                .clicked()
            {
                self.toggle();
            }
            if ui.button("归零").clicked() {
                self.seek(0);
            }
            if ui.button("上一刻").clicked() {
                self.seek(self.t.saturating_sub(1));
            }
            if ui.button("下一刻").clicked() {
                self.seek(self.t + 1);
            }
            ui.strong(format!("{:03} / {} t", self.t, end));
            ui.separator();
            if ui
                .selectable_label(
                    self.record,
                    if self.record {
                        "录制中"
                    } else {
                        "开始录制"
                    },
                )
                .on_hover_text("播放并记录走位与释放，暂停时也可逐刻插入")
                .clicked()
            {
                self.record = !self.record;
                if self.record != self.playing {
                    self.toggle();
                }
            }
            ui.checkbox(&mut self.guides, "角色标记");
            if ui.button("视角复位").clicked() {
                self.camera = fit(&self.doc);
            }
            ui.separator();
            ui.selectable_value(&mut self.requests, false, "命令");
            ui.selectable_value(&mut self.requests, true, "请求");
            ui.colored_label(DIM, "灰色为需求");
            ui.colored_label(MINT, "绿色为输出");
            ui.colored_label(AMBER, "橙线为预算");
        });
        let (r, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), 86.), Sense::click_and_drag());
        let left = r.left() + 78.;
        let px = (r.width() - 85.).max(1.) / end as f32;
        if (res.clicked() || res.dragged())
            && let Some(pos) = res.interact_pointer_pos()
        {
            self.seek(((pos.x - left) / px) as u32);
        }
        let p = ui.painter_at(r);
        let x = |i: u32| left + (i as f32 + 0.5) * px;
        let cap = if self.requests {
            self.doc.requests
        } else {
            self.doc.commands
        };
        let peak = self.run.playback.stats[if self.requests {
            "peak_wanted"
        } else {
            "peak_demand"
        }]
        .as_u64()
        .unwrap() as u32;
        let base = r.bottom() - 6.;
        let y = |v: u32| base - 42. * v as f32 / peak.max(cap) as f32;
        p.text(
            r.min + vec2(0., 14.),
            Align2::LEFT_CENTER,
            "输入",
            FontId::proportional(14.),
            DIM,
        );
        p.text(
            pos2(r.left(), base - 24.),
            Align2::LEFT_CENTER,
            format!("峰值 {peak}"),
            FontId::proportional(14.),
            DIM,
        );
        p.line_segment(
            [pos2(left, r.top() + 14.), pos2(r.right(), r.top() + 14.)],
            (1., DIM.gamma_multiply(0.35)),
        );
        for a in &self.doc.actions {
            p.circle_filled(
                pos2(x(a.tick), r.top() + 14.),
                if matches!(a.input, Input::Cast { .. }) {
                    4.
                } else {
                    2.5
                },
                if matches!(a.input, Input::Cast { .. }) {
                    MINT
                } else {
                    AMBER
                },
            );
        }
        for (i, row) in self.run.ticks.iter().enumerate() {
            let f = &self.run.playback.rows[i];
            let (raw, cost) = if self.requests {
                (row.wanted, f.requested)
            } else {
                (row.demand, f.commands)
            };
            let x = x(i as u32);
            for (v, c) in [
                (raw, Color32::from_rgb(69, 90, 111)),
                (cost, if cost > cap { AMBER } else { MINT }),
            ] {
                if v > 0 {
                    p.line_segment([pos2(x, base), pos2(x, y(v))], ((px - 1.).max(1.), c));
                }
            }
        }
        p.line_segment([pos2(left, y(cap)), pos2(r.right(), y(cap))], (1., AMBER));
        p.line_segment(
            [pos2(x(self.t), r.top()), pos2(x(self.t), r.bottom())],
            (2., Color32::WHITE),
        );
        ui.horizontal(|ui| {
            ui.strong("事件");
            let ev = &self.run.ticks[self.t as usize].events;
            if ev.is_empty() {
                ui.colored_label(DIM, "本刻无事件   ·   点击时间轴定位，方向键逐刻回看");
            }
            ScrollArea::horizontal().id_salt("events").show(ui, |ui| {
                for e in ev {
                    let who = if e.target > 0 {
                        &self.plan.doc.actors[e.target - 1].name
                    } else {
                        ""
                    };
                    ui.colored_label(
                        if matches!(e.kind, 3 | 7 | 10) {
                            AMBER
                        } else {
                            MINT
                        },
                        format!("#{}  {}  {}    ", e.id, game::EVENTS[e.kind], who),
                    );
                }
            });
        });
    }

    fn actors(&mut self, ui: &mut Ui) {
        ui.strong("选择施法者与目标");
        for target in [false, true] {
            ui.horizontal(|ui| {
                let i = if target { self.to } else { self.from };
                ui.colored_label(
                    if target { AMBER } else { MINT },
                    if target { "目标  " } else { "施法  " },
                );
                egui::ComboBox::from_id_salt(("actor", target))
                    .width(171.)
                    .selected_text(&self.doc.actors[i].name)
                    .show_ui(ui, |ui| {
                        for j in 0..self.plan.doc.actors.len() {
                            if self.run.ticks[self.t as usize].actors[j].is_some()
                                && ui
                                    .selectable_label(j == i, &self.doc.actors[j].name)
                                    .clicked()
                            {
                                self.choose(j, target);
                            }
                        }
                    });
                if !target && ui.button("互换").clicked() {
                    std::mem::swap(&mut self.from, &mut self.to);
                }
                if target && ui.button("离场").clicked() {
                    self.doc.insert(self.t, Input::Leave { who: i });
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.button("添加角色").clicked() {
                let i = self.doc.actors.len();
                self.doc.actors.push(Actor {
                    name: format!("角色 {}", i + 1),
                    pos: [(i % 4) as f64 * 2. - 3., 2. + (i / 4) as f64 * 2.],
                });
                self.from = i;
            }
            if ui
                .button("目标附印")
                .on_hover_text("附加一号印记，持续 22 刻")
                .clicked()
            {
                self.doc.insert(
                    self.t,
                    Input::Mark {
                        who: self.to,
                        channel: 1,
                        ttl: 22,
                    },
                );
            }
            if ui
                .button("清空输入")
                .on_hover_text("保留角色、技能与障碍，可撤销")
                .clicked()
            {
                self.doc.actions.clear();
                self.seek(0);
            }
        });
        ui.separator();
        ui.strong("选择技能");
        self.skills(ui);
        let k = &self.doc.skills[self.selected];
        ui.colored_label(
            DIM,
            format!(
                "{}   ·   前摇 {} t   ·   半径 {} 格",
                k.kind.title(),
                k.windup,
                k.radius
            ),
        );
        if ui
            .add_sized(
                [ui.available_width(), 34.],
                egui::Button::new(format!("释放   {}    [ {} ]", k.name, self.selected + 1))
                    .fill(Color32::from_rgb(22, 98, 93)),
            )
            .clicked()
        {
            self.cast(1);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("每");
            ui.add(
                DragValue::new(&mut self.interval)
                    .range(1..=90)
                    .suffix(" t"),
            );
            ui.add(DragValue::new(&mut self.repeat).range(2..=48).suffix(" 次"));
            if ui.button("插入连发").clicked() {
                self.cast(self.repeat);
            }
        });
        ui.separator();
        ui.strong("场上实例");
        let row = &self.run.ticks[self.t as usize];
        if row.casts.is_empty() {
            ui.colored_label(DIM, "释放后可在这里暂停或打断单次施法。");
        }
        for c in &row.casts {
            let id = c.id;
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "#{id}  {}   {} t",
                    self.plan.doc.skills[c.skill].name, c.age
                ))
                .on_hover_text(format!(
                    "{} → {}    分配 {} / {} 条",
                    self.doc.actors[c.from].name, self.doc.actors[c.to].name, c.commands, c.demand
                ));
                if ui
                    .small_button(if c.paused { "继续" } else { "暂停" })
                    .clicked()
                {
                    self.doc.insert(
                        self.t,
                        if c.paused {
                            Input::Resume { id }
                        } else {
                            Input::Pause { id }
                        },
                    );
                }
                if ui.small_button("打断").clicked() {
                    self.doc.insert(self.t, Input::Cancel { id });
                }
            });
        }
    }
    fn skills(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, k) in self.doc.skills.iter().enumerate() {
                ui.selectable_value(&mut self.selected, i, format!("{}  {}", i + 1, k.name));
            }
        });
    }
    fn ability(&mut self, ui: &mut Ui) {
        self.skills(ui);
        ui.separator();
        if ui
            .add_enabled(self.doc.skills.len() < 8, egui::Button::new("复制为新技能"))
            .clicked()
        {
            let mut copy = self.doc.skills[self.selected].clone();
            copy.id = (1..=9)
                .map(|n| format!("custom{n}"))
                .find(|id| self.doc.skills.iter().all(|k| k.id != *id))
                .unwrap();
            self.selected = self.doc.skills.len();
            copy.name = format!("招式 {}", self.selected + 1);
            self.doc.skills.push(copy);
        }
        let k = &mut self.doc.skills[self.selected];
        ui.horizontal(|ui| {
            ui.label(&k.id);
            ui.text_edit_singleline(&mut k.name);
        });
        ui.horizontal_wrapped(|ui| {
            for kind in [Kind::Blade, Kind::Bolt, Kind::Dash, Kind::Nova] {
                ui.selectable_value(&mut k.kind, kind, kind.title());
            }
        });
        egui::Grid::new("skill-config")
            .spacing(vec2(16., 8.))
            .show(ui, |ui| {
                ui.label("前摇");
                ui.add(DragValue::new(&mut k.windup).range(0..=60).suffix(" t"));
                ui.end_row();
                ui.label("持续");
                ui.add(DragValue::new(&mut k.life).range(1..=64).suffix(" t"));
                ui.end_row();
                ui.label("判定半径");
                ui.add(
                    DragValue::new(&mut k.radius)
                        .range(0.25..=16.)
                        .speed(0.05)
                        .max_decimals(3)
                        .suffix(" 格"),
                );
                ui.end_row();
                if k.kind.moving() {
                    ui.label("速度");
                    ui.add(
                        DragValue::new(&mut k.speed)
                            .range(0.1..=1.5)
                            .speed(0.01)
                            .max_decimals(3)
                            .suffix(" 格/t"),
                    );
                    ui.end_row();
                }
                ui.label("消耗印记");
                ui.add(DragValue::new(&mut k.consume).range(0..=4));
                ui.end_row();
                ui.label("附加印记");
                ui.add(DragValue::new(&mut k.give).range(0..=4));
                ui.end_row();
                ui.label("印记有效期");
                ui.add(DragValue::new(&mut k.ttl).range(1..=600).suffix(" t"));
                ui.end_row();
            });
        ui.colored_label(
            DIM,
            "0 关闭，1–4 为所有技能共享的目标印记。命中时先消耗，再附加。",
        );
        ui.checkbox(&mut k.urgent, "优先保护预警轮廓");
        ui.separator();
        ui.strong("自定义外观");
        ui.label("拖入 .mcfx.json，将当前技能的主体换成自己的粒子图案。");
        if let Some(v) = &k.pattern {
            ui.colored_label(MINT, format!("已内嵌   {}", v["id"]));
            if ui.button("恢复基础造型").clicked() {
                k.pattern = None;
            }
        }
    }
    fn actions(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("作品名");
            ui.text_edit_singleline(&mut self.doc.label);
        });
        ui.collapsing("布置场地与初始位置", |ui| {
            ui.colored_label(
                DIM,
                "Shift + 单击地面添加或移除障碍。角色位置为输入开始前的初始值。",
            );
            for a in &mut self.doc.actors {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut a.name).desired_width(84.));
                    for (key, x) in ["X ", "Z "].into_iter().zip(&mut a.pos) {
                        ui.add(
                            DragValue::new(x)
                                .prefix(key)
                                .range(-28. ..=28.)
                                .speed(0.1)
                                .max_decimals(3),
                        );
                    }
                });
            }
            if !self.doc.obstacles.is_empty() && ui.button("清空障碍").clicked() {
                self.doc.obstacles.clear();
            }
        });
        ui.horizontal(|ui| {
            ui.label("录制长度");
            ui.add(
                DragValue::new(&mut self.doc.length)
                    .range(1..=game::MAX_TIME)
                    .suffix(" t"),
            );
        });
        ui.add(
            DragValue::new(&mut self.doc.seed)
                .prefix("轮换种子   ")
                .range(0..=1_000_000),
        );
        ui.label(format!(
            "{} 条输入    ·    摘要 {}",
            self.doc.actions.len(),
            &self.run.digest[..12]
        ));
        ui.colored_label(
            DIM,
            "拖动刻数调整时机，点击操作定位。保存会同时生成可复核录像。",
        );
        ui.separator();
        let mut remove = None;
        let mut seek = None;
        let mut sort = false;
        for (i, a) in self.doc.actions.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        DragValue::new(&mut a.tick)
                            .range(0..=game::MAX_TIME - 1)
                            .suffix("t"),
                    )
                    .changed()
                {
                    sort = true;
                    self.doc.length = self.doc.length.max(a.tick + 1);
                }
                if ui
                    .selectable_label(a.tick == self.t, a.input.title())
                    .clicked()
                {
                    seek = Some(a.tick);
                }
                if ui.small_button("删").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.delete(i);
        }
        if sort {
            self.doc.actions.sort_by_key(|a| a.tick);
        }
        if let Some(t) = seek {
            self.seek(t);
        }
    }
    fn budget(&mut self, ui: &mut Ui) {
        ui.strong("同一战场的共享预算");
        for (m, s) in Mode::ALL.into_iter().zip(game::demo::VERSIONS) {
            ui.radio_value(&mut self.doc.policy, m, s);
        }
        ui.colored_label(
            DIM,
            match self.doc.policy {
                Mode::Independent => "每个实例完整绘制，预算线仅作参考。",
                Mode::Ordered => "按槽位顺序使用共享预算，后加入者可能缺失。",
                Mode::Fair => "先保预警和碎印，再轮流补足轮廓与细节。",
            },
        );
        ui.add(
            DragValue::new(&mut self.doc.commands)
                .range(1..=4096)
                .prefix("每刻命令   "),
        );
        ui.add(
            DragValue::new(&mut self.doc.requests)
                .range(1..=16384)
                .prefix("每刻请求   "),
        );
        ui.add(
            DragValue::new(&mut self.doc.hold)
                .range(1..=8)
                .prefix("轮换间隔   ")
                .suffix(" t"),
        );
        ui.separator();
        let stats = &self.run.playback.stats;
        ui.label(format!(
            "峰值   {} 条   /   {} 颗",
            stats["peak_sites"], stats["peak_requested"]
        ));
        ui.label(format!(
            "轮廓缺口 {}   ·   拒绝 {} 次",
            stats["missing"], stats["rejected"]
        ));
        if let Some(i) = self
            .run
            .ticks
            .iter()
            .position(|f| f.missing > 0 || f.events.iter().any(|e| e.kind == 10))
            && ui.button("定位首次缺口或拒绝").clicked()
        {
            self.seek(i as u32);
        }
        ui.strong("本刻分配顺序");
        let row = &self.run.ticks[self.t as usize];
        for id in &row.order {
            if let Some(c) = row.casts.iter().find(|c| c.id == *id) {
                ui.label(format!(
                    "#{}  {}    {}/{} 条    {}/{} 颗",
                    id, self.doc.skills[c.skill].name, c.commands, c.demand, c.requests, c.wanted
                ));
            }
        }
    }
    fn inspector(&mut self, ui: &mut Ui, root: &Path) {
        ui.spacing_mut().item_spacing.y = 8.;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["施法", "技能", "预算", "录制", "实机"]
                .into_iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.tab, i, name);
            }
        });
        ui.separator();
        match self.tab {
            0 => self.actors(ui),
            1 => self.ability(ui),
            2 => self.budget(ui),
            3 => self.actions(ui),
            _ => {
                ui.strong("Observer    /    1.21.8");
                ui.label("指定实验工作区，或拖入 profile.zip，核对输入回放中的逐刻收包、事件及实例分配。");
                ui.text_edit_singleline(&mut self.workspace);
                if ui.button("导出并实测 · 正面").clicked() {
                    self.publish(root, true, None);
                }
                if let Some(a) = &self.audit {
                    ui.colored_label(if a.differences == 0 { MINT } else { AMBER }, a.summary());
                    if let Some((Some(t), _)) = a.first
                        && ui.button("定位首个差异").clicked()
                    {
                        self.seek(t);
                    }
                }
                ui.label(&self.note);
            }
        }
    }

    pub(super) fn draw(&mut self, ctx: &egui::Context, root: &Path, invert: bool) -> Option<bool> {
        self.poll(ctx);
        self.record &= self.playing;
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let enabled = self.job.is_none() && self.confirm.is_none();
        let keys = enabled && !ctx.wants_keyboard_input();
        let key = |k| keys && ctx.input(|i| i.key_pressed(k));
        let ctrl = ctx.input(|i| i.modifiers.command);
        let mut home = false;
        let mut save = ctrl && key(Key::S);
        let mut export = false;
        let mut history = if ctrl && key(Key::Z) {
            Some(!ctx.input(|i| i.modifiers.shift))
        } else if ctrl && key(Key::Y) {
            Some(false)
        } else {
            None
        };
        if enabled && self.playing {
            let n = (self.clock.elapsed().as_millis() / 50) as u32;
            if n > 0 {
                self.clock += Duration::from_millis(n as u64 * 50);
                self.t += n;
                if self.t >= self.run.ticks.len() as u32 {
                    self.t = self.run.ticks.len() as u32 - 1;
                    self.playing = false;
                    self.record = false;
                }
            }
            ctx.request_repaint_after(Duration::from_millis(15));
        }
        if key(Key::Space) {
            self.toggle();
        }
        if key(Key::ArrowRight) {
            self.seek(self.t + 1);
        }
        if key(Key::ArrowLeft) {
            self.seek(self.t.saturating_sub(1));
        }
        let old = self.doc.clone();
        if !ctrl {
            for (i, k) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
            ]
            .into_iter()
            .enumerate()
            {
                if i < self.doc.skills.len() && key(k) {
                    self.selected = i;
                    self.cast(1);
                }
            }
        }
        if enabled
            && let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|d| d.path.clone()))
        {
            if path.to_string_lossy().ends_with(".mcfx.json") {
                self.tab = 1;
                match fs::metadata(&path)
                    .map_err(anyhow::Error::from)
                    .and_then(|v| {
                        ensure!(v.len() <= 4 << 20, "图案文件过大");
                        Ok(serde_json::from_slice(&fs::read(&path)?)?)
                    }) {
                    Ok(v) => self.doc.skills[self.selected].pattern = Some(v),
                    Err(e) => self.error = Some(e.to_string()),
                }
            } else {
                self.tab = 4;
                self.publish(root, false, Some(path));
            }
        }
        egui::TopBottomPanel::top("melee-head")
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16, 9)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("返回作品库").clicked() {
                            home = true;
                        }
                        ui.heading(if self.doc == self.saved {
                            "自由施法"
                        } else {
                            "自由施法 *"
                        });
                        ui.separator();
                        if ui
                            .add_enabled(!self.undo.is_empty(), egui::Button::new("撤销"))
                            .clicked()
                        {
                            history = Some(true);
                        }
                        if ui
                            .add_enabled(!self.redo.is_empty(), egui::Button::new("重做"))
                            .clicked()
                        {
                            history = Some(false);
                        }
                        save |= ui.button("保存工程与录像").clicked();
                        export |= ui.button("导出数据包").clicked();
                        ui.separator();
                        let st = &self.run.playback.stats;
                        ui.colored_label(
                            MINT,
                            format!(
                                "{} 次施法   ·   {} 命中   ·   {} 碎印",
                                st["casts"], st["hits"], st["combos"]
                            ),
                        );
                        if st["rejected"] != 0 || st["missing"] != 0 {
                            ui.colored_label(
                                AMBER,
                                format!("满载拒绝 {}   轮廓缺口 {}", st["rejected"], st["missing"]),
                            );
                        }
                    });
                });
                if self.job.is_some() {
                    ui.colored_label(AMBER, "正在导出或核验，请保持 Observer 可见。");
                } else if let Some(e) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, e);
                } else if !self.note.is_empty() && self.tab != 4 {
                    ui.colored_label(MINT, &self.note);
                }
            });
        egui::TopBottomPanel::bottom("melee-time")
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16, 9)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.timeline(ui));
            });
        egui::SidePanel::right("melee-side")
            .default_width(326.)
            .width_range(298. ..=445.)
            .frame(Frame::NONE.fill(BG).inner_margin(14.))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("battle", self.tab))
                        .show(ui, |ui| self.inspector(ui, root));
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.viewport(ui, invert));
            });
        if self.doc != old {
            self.refresh();
            if self.doc != old {
                self.gesture.get_or_insert(old);
            }
        }
        if !ctx.input(|i| i.pointer.any_down()) {
            self.commit();
            self.drag = None;
        }
        if let Some(back) = history {
            self.history(back);
        }
        if save {
            self.save(root);
        }
        if export {
            self.publish(root, false, None);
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
            egui::Modal::new("leave-battle".into()).show(ctx, |ui| {
                ui.heading("保存战斗录制与技能改动？");
                if let Some(e) = &self.error {
                    ui.colored_label(AMBER, e);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorded_move_cast_undo_and_reopen() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "mcfx-melee-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let mut d = Melee::demo(0, Mode::Fair);
        d.actions.clear();
        let mut e = Editor::new(d.clone(), &root)?;
        e.gesture = Some(d.clone());
        e.move_actor(0, [0.25, -3.6]);
        e.move_actor(0, [0.11999999999, -3.7]);
        e.cast(2);
        e.refresh();
        e.commit();
        assert_eq!(e.doc.actions.len(), 3);
        assert_eq!(e.run.ticks[0].actors[0], Some([0.12, -3.7]));
        let digest = e.run.digest.clone();
        e.history(true);
        assert_eq!(e.doc, d);
        e.history(false);
        assert_eq!(e.run.digest, digest);
        let path = save_copy(&e.doc, &root)?;
        let mut flow = Flow::start(root.clone(), None)?;
        flow.open(&path.with_file_name("mchainf.replay.json"))?;
        assert_eq!(flow.fight.unwrap().run.digest, digest);
        fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn remove_linked_controls_and_reject_invalid_timing() -> Result<()> {
        let d = Melee::demo(3, Mode::Fair);
        let mut e = Editor::new(d.clone(), Path::new("."))?;
        let id = e
            .doc
            .actions
            .iter()
            .find_map(|a| match a.input {
                Input::Pause { id } => Some(id),
                _ => None,
            })
            .unwrap();
        let i = e
            .doc
            .actions
            .iter()
            .position(|a| matches!(a.input,Input::Cast{id:n,..}if n==id))
            .unwrap();
        e.delete(i);
        e.refresh();
        assert_eq!(e.doc.actions.len() + 3, d.actions.len());
        let before = e.doc.clone();
        e.doc.length = 1;
        e.refresh();
        assert!(e.error.is_some());
        assert_eq!(e.doc, before);
        Ok(())
    }
    #[test]
    fn keyboard_cast_all_tabs_and_unsaved_prompt() -> Result<()> {
        let ctx = egui::Context::default();
        let root = Path::new(".");
        let mut e = Editor::new(Melee::demo(2, Mode::Fair), root)?;
        let draw = |e: &mut Editor, events: Vec<egui::Event>, exit: bool| {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 640.))),
                events,
                ..Default::default()
            };
            if exit {
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .events
                    .push(egui::ViewportEvent::Close);
            }
            let _ = ctx.run(input, |ctx| {
                e.draw(ctx, root, false);
            });
        };
        let old = e.doc.actions.len();
        for tab in 0..5 {
            e.tab = tab;
            draw(&mut e, vec![], false);
        }
        draw(
            &mut e,
            vec![egui::Event::Key {
                key: Key::Num3,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            false,
        );
        assert_eq!(old + 1, e.doc.actions.len());
        draw(&mut e, vec![], true);
        assert_eq!(e.confirm, Some(true));
        Ok(())
    }
}
