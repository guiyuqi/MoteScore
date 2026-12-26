//! A clip references a local skill snapshot. Solo and loop belong to the
//! monitor only. Always export the full enabled score.
use super::*;
use egui::{DragValue, Frame, Key, ScrollArea};
use mcfx::{
    accord::{Accord, Cue, Link, Plan as Joint, Policy, Run},
    observer::{Profile, Request, SkillAudit},
    skill::{Signal, Skill},
};
use std::collections::BTreeSet;

type Job = mpsc::Receiver<Result<(PathBuf, String, Option<SkillAudit>)>>;
type Drag = (usize, f32, Vec<u32>);
pub(super) struct Editor {
    pub(super) doc: Accord,
    pub(super) saved: Accord,
    project: Option<Project>,
    plan: Joint,
    run: Run,
    player: Simulation,
    atlas: Option<Atlas>,
    camera: Camera,
    pub(super) t: u32,
    playing: bool,
    clock: Instant,
    cycle: bool,
    selected: BTreeSet<usize>,
    focus: usize,
    solo: Option<usize>,
    drag: Option<Drag>,
    zoom: f32,
    pan: f32,
    undo: Vec<Accord>,
    redo: Vec<Accord>,
    gesture: Option<Accord>,
    nested: Option<(String, skill::StudioSkill)>,
    open_source: bool,
    tab: usize,
    shift: u32,
    requests: bool,
    confirm: Option<bool>,
    error: Option<String>,
    note: String,
    workspace: String,
    job: Option<Job>,
    audit: Option<SkillAudit>,
}
fn view(doc: &Accord, solo: Option<usize>) -> Result<(Joint, Run)> {
    let mut d = doc.clone();
    if let Some(i) = solo {
        let mut ids = vec![doc.cues[i].id.clone()];
        while let Some(k) = doc
            .cues
            .iter()
            .find(|k| Some(&k.id) == ids.last())
            .and_then(|k| k.after.as_ref())
        {
            ensure!(ids.len() <= doc.cues.len(), "事件循环");
            ids.push(k.cue.clone());
        }
        for c in &mut d.cues {
            c.enabled = ids.contains(&c.id);
        }
    }
    let p = d.resolve(None)?;
    let r = p.simulate();
    Ok((p, r))
}
fn save_copy(doc: &Accord, root: &Path) -> Result<PathBuf> {
    let data = serde_json::to_vec_pretty(doc)?;
    Accord::parse(&data)?.resolve(None)?;
    let path = arena::folder(root, &doc.id)?.join(format!("{}.accord.json", doc.id));
    recovery::install_new(&path, &data)?;
    Ok(path)
}
pub(super) fn fit(run: &Run) -> Camera {
    let mut a = [-1., 0., -4.];
    let mut b = [1., 2., -3.];
    for s in run.playback.rows.iter().flat_map(|f| &f.sites) {
        for j in 0..3 {
            a[j] = s.position[j].min(a[j]);
            b[j] = s.position[j].max(b[j]);
        }
    }
    let wide = b[0] - a[0] > (b[2] - a[2]) * 1.4;
    let span = (b[0] - a[0]).max(b[1] - a[1]).max(b[2] - a[2]).max(5.) as f32;
    Camera {
        yaw: if wide { -0.05 } else { -0.66 },
        pitch: if wide { 0.6 } else { 0.94 },
        zoom: ((if wide { 11.8 } else { 7.4 }) / span).clamp(0.04, 1.45),
        target: std::array::from_fn(|j| ((a[j] + b[j]) * 0.5) as f32),
    }
}
impl Editor {
    pub(super) fn new(mut doc: Accord, project: Option<Project>, root: &Path) -> Result<Self> {
        for skill in doc.skills.values_mut() {
            *skill = skill.resolve(project.as_ref())?.doc;
        }
        let (plan, run) = view(&doc, None)?;
        let t = run
            .ticks
            .iter()
            .enumerate()
            .max_by_key(|(i, r)| (r.demand, std::cmp::Reverse(*i)))
            .unwrap()
            .0 as u32;
        Ok(Self {
            camera: fit(&run),
            t,
            project,
            saved: doc.clone(),
            doc,
            plan,
            run,
            player: Default::default(),
            atlas: None,
            playing: false,
            clock: Instant::now(),
            cycle: false,
            selected: BTreeSet::from([0]),
            focus: 0,
            solo: None,
            drag: None,
            zoom: 1.,
            pan: 0.,
            undo: vec![],
            redo: vec![],
            gesture: None,
            nested: None,
            open_source: false,
            tab: 0,
            shift: 8,
            requests: false,
            confirm: None,
            error: None,
            note: String::new(),
            workspace: observer::workspace(root),
            job: None,
            audit: None,
        })
    }
    fn focus(&mut self, i: usize, more: bool) {
        if !more {
            self.selected.clear();
        }
        if more && self.selected.contains(&i) && self.selected.len() > 1 {
            self.selected.remove(&i);
            self.focus = *self.selected.first().unwrap();
        } else {
            self.selected.insert(i);
            self.focus = i;
        }
    }
    fn refresh(&mut self) -> Result<()> {
        if self.solo.is_some() {
            self.doc.resolve(None)?;
        }
        let (plan, run) = view(&self.doc, self.solo)?;
        self.plan = plan;
        self.run = run;
        self.player = Default::default();
        self.t = self.t.min(self.plan.duration - 1);
        self.playing = false;
        self.error = None;
        self.audit = None;
        self.note.clear();
        Ok(())
    }
    fn change(&mut self, old: Accord, solo: Option<usize>) {
        if self.doc == old && self.solo == solo {
            return;
        }
        if let Err(e) = self.refresh() {
            self.doc = old;
            self.solo = solo;
            self.error = Some(format!("{e:#}"));
            self.focus(self.focus.min(self.doc.cues.len() - 1), false);
        } else if self.doc != old {
            self.gesture.get_or_insert(old);
            self.redo.clear();
        }
    }
    fn commit(&mut self) {
        if let Some(d) = self.gesture.take()
            && d != self.doc
        {
            self.undo.push(d);
            if self.undo.len() > 24 {
                self.undo.remove(0);
            }
        }
    }
    fn history(&mut self, back: bool) {
        self.commit();
        if let Some(d) = (if back { &mut self.undo } else { &mut self.redo }).pop() {
            (if back { &mut self.redo } else { &mut self.undo })
                .push(std::mem::replace(&mut self.doc, d));
            self.focus(self.focus.min(self.doc.cues.len() - 1), false);
            self.solo = None;
            self.drag = None;
            if let Err(e) = self.refresh() {
                self.error = Some(e.to_string());
            }
        }
    }
    fn unique(&self) -> String {
        (1..=33)
            .map(|i| format!("c{i}"))
            .find(|id| self.doc.cues.iter().all(|c| &c.id != id))
            .unwrap()
    }
    fn add(&mut self, key: String, t: u32) {
        let mut c = Cue::new(&self.unique(), &key, t, 0.);
        c.locked = false;
        self.doc.cues.push(c);
        self.focus(self.doc.cues.len() - 1, false);
        self.solo = None;
    }
    fn copy(&mut self) {
        let mut mapping = std::collections::BTreeMap::new();
        let start = self.doc.cues.len();
        for &i in &self.selected {
            let mut c = self.doc.cues[i].clone();
            let id = self.unique();
            mapping.insert(c.id, id.clone());
            c.id = id;
            self.doc.cues.push(c);
        }
        for c in &mut self.doc.cues[start..] {
            if let Some(a) = &mut c.after
                && let Some(parent) = mapping.get(&a.cue)
            {
                a.cue = parent.clone();
            } else {
                c.start += 4;
            }
        }
        self.solo = None;
        self.selected = (start..self.doc.cues.len()).collect();
        self.focus = start;
    }
    fn delete(&mut self) {
        if self.selected.len() == self.doc.cues.len() {
            self.error = Some("至少保留一个片段".into());
            return;
        }
        for &i in self.selected.iter().rev() {
            self.doc.cues.remove(i);
        }
        self.focus(self.focus.min(self.doc.cues.len() - 1), false);
        self.solo = None;
    }
    fn source(&mut self, root: &Path) {
        let key = self.doc.cues[self.focus].skill.clone();
        match skill::StudioSkill::new(self.doc.skills[&key].clone(), None, root) {
            Ok(mut e) => {
                e.embedded = true;
                e.t = self
                    .lane(self.focus)
                    .and_then(|i| self.plan.lanes[i].age(self.t))
                    .unwrap_or(0) as u32;
                self.nested = Some((key, e));
                self.playing = false;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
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
                let p = d.resolve(None)?;
                if let Some(file) = profile {
                    let mut data = Profile::open(&file)?;
                    return Ok((file, arena::metrics(&data), Some(data.compare_accord(&p)?)));
                }
                let ns = if d.id.len() <= 7 {
                    format!("g{}", d.id)
                } else {
                    format!("g{}", &pack::hash(d.id.as_bytes())[..7])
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
                    return Ok((zip, format!("/function {ns}:spawn"), None));
                }
                let end = p.duration;
                let mut shots = vec![0, t, end - 1, end + 99];
                shots.extend(p.lanes.iter().map(|l| l.start));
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
                Ok((out, arena::metrics(&data), Some(data.compare_accord(&p)?)))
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
                self.error = Some("联合采集任务中断".into());
            }
        }
    }
    fn lane(&self, i: usize) -> Option<usize> {
        self.plan
            .lanes
            .iter()
            .position(|l| l.cue.id == self.doc.cues[i].id)
    }
    fn cycle_range(&self) -> (u32, u32) {
        if self.cycle {
            let mut a = self.plan.duration;
            let mut b = 0;
            for &i in &self.selected {
                if let Some(n) = self.lane(i) {
                    let l = &self.plan.lanes[n];
                    a = a.min(l.start);
                    b = b.max(l.end);
                }
            }
            if b > a {
                return (a, b);
            }
        }
        (0, self.plan.duration)
    }

    fn timeline(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.playing { "暂停" } else { "播放" })
                .clicked()
            {
                self.playing = !self.playing;
                self.clock = Instant::now();
            }
            if ui.button("归零").clicked() {
                self.t = 0;
                self.playing = false;
            }
            ui.checkbox(&mut self.cycle, "选区循环");
            ui.strong(format!("{:03} / {} t", self.t, self.plan.duration));
            ui.separator();
            if ui.button("复制").clicked() {
                self.copy();
            }
            if ui.button("删除").clicked() {
                self.delete();
            }
            if ui.button("适应").clicked() {
                self.zoom = 1.;
                self.pan = 0.;
            }
            ui.add(
                egui::Slider::new(&mut self.zoom, 1. ..=16.)
                    .logarithmic(true)
                    .show_value(false)
                    .text("缩放"),
            );
            ui.colored_label(DIM, "左键静音 · 右键独奏 · 双击编辑源技能");
        });
        let width = ui.available_width();
        let (r, res) = ui.allocate_exact_size(vec2(width, 74.), Sense::click_and_drag());
        let left = r.left() + 158.;
        let w = (r.right() - left - 9.).max(1.);
        let duration = self.plan.duration as f32;
        if ui.rect_contains_pointer(ui.max_rect()) {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if ui.input(|i| i.modifiers.command) && scroll != 0. {
                let old = self.zoom;
                self.zoom = (self.zoom * (scroll.signum() * 0.23).exp()).clamp(1., 16.);
                let at = ui
                    .input(|i| i.pointer.hover_pos())
                    .map_or(0.5, |p| ((p.x - left) / w).clamp(0., 1.));
                self.pan += duration * at * (1. / old - 1. / self.zoom);
            }
        }
        let span = duration / self.zoom;
        self.pan = self.pan.clamp(0., duration - span);
        let px = w / span;
        let pan = self.pan;
        let x = |t: f32| left + (t - pan) * px;
        let tick = |pos: f32| ((pos - left) / px + pan).floor().clamp(0., duration - 1.) as u32;
        if (res.clicked() || res.dragged())
            && let Some(pos) = res.interact_pointer_pos()
            && pos.x >= left
        {
            self.t = tick(pos.x);
            self.playing = false;
        }
        let cursor = x(self.t as f32 + 0.5);
        let bounds = |r: Rect| Rect::from_min_max(pos2(left, r.top()), pos2(left + w, r.bottom()));
        let stats = &self.run.playback.stats;
        let (cap, high) = if self.requests {
            (self.doc.requests, "peak_wanted")
        } else {
            (self.doc.commands, "peak_demand")
        };
        let scale = cap.max(stats[high].as_u64().unwrap() as u32) as f32;
        let text = |p: &egui::Painter, x: f32, y: f32, s: &str, c: Color32| {
            p.text(
                pos2(x, y),
                Align2::LEFT_CENTER,
                s,
                FontId::proportional(13.),
                c,
            );
        };
        let p = ui.painter();
        text(p, r.left(), r.top() + 15., "联合负载", Color32::WHITE);
        text(p, r.left(), r.top() + 36., "需求", AMBER);
        text(p, r.left() + 44., r.top() + 36., "实发", MINT);
        text(p, r.left() + 88., r.top() + 36., "上限", DIM);
        text(p, r.left(), r.top() + 58., "技能  /  开始刻", DIM);
        let p = p.with_clip_rect(bounds(r));
        p.rect_filled(bounds(r), 3., DEEP);
        let base = r.bottom() - 19.;
        let y = |n: u32| base - 49. * n as f32 / scale;
        let line = |a, b, c| {
            p.line_segment([a, b], Stroke::new(1_f32, c));
        };
        let step = (60. / px).ceil().max(1.) as usize;
        for i in (0..self.plan.duration).step_by(step) {
            let a = x(i as f32);
            line(pos2(a, r.top()), pos2(a, base), EDGE);
            text(&p, a + 3., base + 9., &format!("{i}"), DIM);
        }
        for i in pan.floor() as usize..((pan + span).ceil() as usize).min(self.run.ticks.len()) {
            let t = &self.run.ticks[i];
            let f = &self.run.playback.rows[i];
            let (d, s) = if self.requests {
                (t.wanted, f.requested)
            } else {
                (t.demand, f.commands)
            };
            let a = x(i as f32);
            let b = a + px.max(1.);
            let bar = |v, c| {
                p.rect_filled(Rect::from_min_max(pos2(a, y(v)), pos2(b, base)), 0., c);
            };
            bar(d, AMBER.gamma_multiply(0.81));
            bar(
                s,
                if t.missing > 0 {
                    Color32::LIGHT_RED
                } else {
                    MINT.gamma_multiply(0.83)
                },
            );
        }
        line(pos2(left, y(cap)), pos2(left + w, y(cap)), DIM);
        line(
            pos2(cursor, r.top()),
            pos2(cursor, r.bottom()),
            Color32::WHITE,
        );
        if let Some(pos) = res.hover_pos()
            && pos.x >= left
        {
            let i = tick(pos.x) as usize;
            let f = &self.run.playback.rows[i];
            let t = &self.run.ticks[i];
            res.on_hover_text(format!(
                "{i} t   命令 {} 至 {}   请求 {} 至 {}   保底 {} / {}",
                t.demand, f.commands, t.wanted, f.requested, t.minimum, t.min_requests
            ));
        }
        if self.zoom > 1. {
            ui.add(egui::Slider::new(&mut self.pan, 0. ..=duration - span).text("平移"));
        }
        let mut drop = None;
        ScrollArea::vertical()
            .id_salt("joint-lanes")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for i in 0..self.doc.cues.len() {
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::hover());
                    let led = Rect::from_center_size(
                        pos2(row.left() + 11., row.center().y),
                        vec2(22., 23.),
                    );
                    let btn = ui
                        .interact(led, ui.id().with(("enable", i)), Sense::click())
                        .on_hover_text("左键开关 · 右键独奏（含触发源）");
                    if btn.secondary_clicked() {
                        self.solo = if self.solo == Some(i) { None } else { Some(i) };
                    }
                    if btn.clicked() {
                        self.solo = None;
                        self.doc.cues[i].enabled ^= true;
                    }
                    let k = &self.doc.cues[i];
                    let lane = self.lane(i).map(|j| &self.plan.lanes[j]);
                    let start = lane.map_or(k.start, |l| l.start);
                    let end = lane.map_or(start + 1, |l| l.end);
                    let c = if self.solo == Some(i) {
                        AMBER
                    } else if lane.is_some() {
                        hue(i)
                    } else {
                        DIM
                    };
                    let painter = ui.painter();
                    painter.circle_filled(led.center(), 5., if lane.is_some() { c } else { EDGE });
                    let label = &self.doc.skills[&k.skill].label;
                    let name = format!("{}  {}", k.id, label.chars().take(7).collect::<String>());
                    text(painter, led.right() + 3., row.center().y, &name, c);
                    let bg = bounds(row);
                    let paint = painter.with_clip_rect(bg);
                    paint.rect_filled(bg, 3., DEEP);
                    let bar = Rect::from_min_max(
                        pos2(x(start as f32), row.top() + 1.),
                        pos2(x(end as f32), row.bottom() - 1.),
                    );
                    let selected = self.selected.contains(&i);
                    paint.rect_filled(
                        bar,
                        4.,
                        c.gamma_multiply(if selected { 0.44 } else { 0.21 }),
                    );
                    if selected {
                        paint.rect_stroke(
                            bar,
                            4.,
                            Stroke::new(1.3_f32, c),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if let Some(l) = lane {
                        for j in 1..l.plan.doc.training.rounds {
                            let xx = x((start + l.plan.period * j) as f32);
                            paint.line_segment(
                                [pos2(xx, row.top()), pos2(xx, row.bottom())],
                                Stroke::new(1.3_f32, DEEP),
                            );
                        }
                    }
                    let help = if let Some(a) = &k.after {
                        format!("{} {} + {} t", a.cue, a.signal.title(), k.start)
                    } else if lane.is_none() {
                        "未启用 / 未触发".into()
                    } else {
                        format!(
                            "{start} t  ·  P{}  {}",
                            k.priority,
                            if k.locked { "固定" } else { "可错峰" }
                        )
                    };
                    text(
                        &paint,
                        bar.left().max(left) + 8.,
                        row.center().y,
                        &help,
                        Color32::WHITE,
                    );
                    paint.line_segment(
                        [pos2(cursor, row.top()), pos2(cursor, row.bottom())],
                        Stroke::new(1_f32, Color32::WHITE),
                    );
                    let region = Rect::from_min_max(pos2(led.right(), row.top()), row.max);
                    let res = ui
                        .interact(region, ui.id().with(("joint", i)), Sense::click_and_drag())
                        .on_hover_text(format!("{}   {start}–{end} t", label));
                    if let Some(key) = res.dnd_release_payload::<String>()
                        && let Some(p) = ui.input(|a| a.pointer.latest_pos())
                    {
                        drop = Some(((*key).clone(), tick(p.x)));
                    }
                    if res.double_clicked() {
                        self.focus(i, false);
                        self.open_source = true;
                    } else if res.clicked() {
                        self.focus(i, ui.input(|a| a.modifiers.command || a.modifiers.shift));
                    }
                    if res.drag_started() {
                        if !self.selected.contains(&i) {
                            self.focus(i, false);
                        }
                        self.drag = Some((i, px, self.doc.cues.iter().map(|c| c.start).collect()));
                    }
                    if res.dragged()
                        && let Some((n, scale, starts)) = &self.drag
                        && *n == i
                        && starts.len() == self.doc.cues.len()
                    {
                        let delta =
                            (res.total_drag_delta().unwrap_or_default().x / scale).round() as i32;
                        let least = self.selected.iter().map(|&j| starts[j]).min().unwrap();
                        for &j in &self.selected {
                            self.doc.cues[j].start =
                                (starts[j] as i32 + delta.max(-(least as i32))).max(0) as u32;
                        }
                    }
                }
                let response = ui.allocate_response(
                    vec2(ui.available_width(), ui.available_height().max(24.)),
                    Sense::hover(),
                );
                text(
                    ui.painter(),
                    response.rect.left() + 5.,
                    response.rect.top() + 11.,
                    "从右侧拖入技能，松开放到对应时刻",
                    DIM,
                );
                if let Some(k) = response.dnd_release_payload::<String>()
                    && let Some(p) = ui.input(|a| a.pointer.latest_pos())
                {
                    drop = Some(((*k).clone(), tick(p.x)));
                }
            });
        if let Some((k, t)) = drop {
            self.add(k, t);
        }
    }

    fn inspector(&mut self, ui: &mut Ui, root: &Path) {
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ["编排", "片段", "预算", "实机"].iter().enumerate() {
                if ui.selectable_label(self.tab == i, *n).clicked() {
                    self.tab = i;
                }
            }
        });
        ui.add_space(10.);
        let mut insert = None;
        match self.tab {
            0 => {
                ui.strong("技能库");
                ui.colored_label(DIM, "拖到时间轴，或点 + 插入播放头位置。");
                for (key, s) in &self.doc.skills {
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::Label::new(RichText::new(format!("•  {}", s.label)).color(MINT))
                                .sense(Sense::drag()),
                        );
                        r.dnd_set_drag_payload(key.clone());
                        r.on_hover_text(key);
                        if ui.button("+").clicked() {
                            insert = Some(key.clone());
                        }
                    });
                }
                ui.separator();
                let mut load = None;
                if let Some(p) = &self.project {
                    ui.menu_button("从数据包复制技能", |ui| {
                        ScrollArea::vertical().max_height(260.).show(ui, |ui| {
                            for id in &p.skills {
                                if ui.button(id).clicked() {
                                    load = Some(p.read_skill(id));
                                    ui.close();
                                }
                            }
                        });
                    });
                }
                ui.colored_label(DIM, "也可将 .skill.json 拖进窗口导入。");
                if let Some(bytes) = load {
                    self.import(bytes);
                }
                ui.add_space(9.);
                let c = &self.doc.cues[self.focus];
                ui.strong(format!("{}    {}", c.id, self.doc.skills[&c.skill].label));
                ui.horizontal(|ui| {
                    if ui.button("设置片段").clicked() {
                        self.tab = 1;
                    }
                    if ui.button("编辑源技能").clicked() {
                        self.open_source = true;
                    }
                });
                ui.separator();
                ui.strong("本刻分配     命令 / 请求");
                self.breakdown(ui);
            }
            1 => {
                let i = self.focus;
                let mut links = vec![];
                for (j, k) in self.doc.cues.iter().enumerate() {
                    if j == i {
                        continue;
                    }
                    for tr in &self.doc.skills[&k.skill].tracks {
                        if matches!(tr.action, mcfx::skill::Action::Projectile { .. }) {
                            for signal in [Signal::Hit, Signal::Block, Signal::End, Signal::Lost] {
                                links.push(Link {
                                    cue: k.id.clone(),
                                    track: tr.id.clone(),
                                    signal,
                                });
                            }
                        }
                    }
                }
                let c = &mut self.doc.cues[i];
                ui.strong(format!("{}    {}", c.id, self.doc.skills[&c.skill].label));
                if ui.button("编辑源技能 · 更新全部引用").clicked() {
                    self.open_source = true;
                }
                egui::ComboBox::from_label("触发")
                    .selected_text(c.after.as_ref().map_or("时间轴", |a| a.signal.title()))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut c.after, None, "时间轴");
                        for a in links {
                            let label = format!("{} · {} · {}", a.cue, a.track, a.signal.title());
                            ui.selectable_value(&mut c.after, Some(a), label);
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label(if c.after.is_some() {
                        "延迟"
                    } else {
                        "开始"
                    });
                    ui.add(DragValue::new(&mut c.start).range(0..=2199).suffix(" t"));
                    ui.checkbox(&mut c.locked, "禁止自动错峰");
                });
                ui.horizontal_wrapped(|ui| {
                    for (j, v) in c.offset.iter_mut().enumerate() {
                        ui.add(
                            DragValue::new(v)
                                .speed(0.05)
                                .range(-64. ..=64.)
                                .prefix(["X ", "Y ", "Z "][j]),
                        );
                    }
                });
                ui.add(egui::Slider::new(&mut c.yaw, -180..=180).text("朝向 °"));
                let mut power = c.power.is_some();
                if ui.checkbox(&mut power, "覆盖威力").changed() {
                    c.power = power.then_some(self.doc.skills[&c.skill].power);
                }
                if let Some(x) = &mut c.power {
                    ui.add(egui::Slider::new(x, 0..=1000));
                }
                let mut priority = c.priority;
                let batch = ui
                    .add(egui::Slider::new(&mut priority, 0..=4).text("选中片段优先级"))
                    .changed();
                let mut boost = c.boost.is_some();
                if ui.checkbox(&mut boost, "关键窗口升至 P4（每轮）").changed() {
                    c.boost = boost.then_some([8, 17]);
                }
                if let Some([a, b]) = &mut c.boost {
                    ui.horizontal(|ui| {
                        ui.add(DragValue::new(a).range(0..=*b).suffix(" t"));
                        ui.label("至");
                        ui.add(DragValue::new(b).range(*a..=479).suffix(" t"));
                    });
                }
                if batch {
                    for &j in &self.selected {
                        self.doc.cues[j].priority = priority;
                    }
                }
                ui.colored_label(
                    DIM,
                    "事件只响应第一次匹配，位置取自接触点。旋转适用于单实例非飞行技能。",
                );
            }
            2 => {
                ui.strong("联合预算 · 每刻共享上限");
                ui.horizontal(|ui| {
                    ui.add(
                        DragValue::new(&mut self.doc.commands)
                            .range(1..=16384)
                            .prefix("命令 "),
                    );
                    ui.add(
                        DragValue::new(&mut self.doc.requests)
                            .range(1..=2097152)
                            .prefix("请求 "),
                    );
                });
                ui.add(egui::Slider::new(&mut self.doc.hold, 1..=8).text("同级轮换间隔"));
                ui.checkbox(&mut self.doc.auto, "自动预计算固定视觉");
                ui.horizontal(|ui| {
                    ui.add(DragValue::new(&mut self.shift).range(1..=64).suffix(" t"));
                    if ui
                        .button("自动错峰")
                        .on_hover_text("只后移允许调整的独立片段，保留事件链")
                        .clicked()
                        && let Err(e) = self.doc.stagger(self.shift, None)
                    {
                        self.error = Some(e.to_string());
                    }
                });
                let s = &self.run.playback.stats;
                ui.separator();
                ui.label(format!(
                    "全程峰值    {} 至 {} 条   {} 至 {} 颗",
                    s["peak_demand"], s["peak_sites"], s["peak_wanted"], s["peak_requested"]
                ));
                ui.label(format!(
                    "保底至少    {} 条   {} 颗",
                    s["minimum_commands"], s["minimum_requests"]
                ));
                ui.label(format!(
                    "超出参考预算   {} 刻   ·   区域命中 {} / {}",
                    s["conflicts"], s["area_hits"], s["area_tests"]
                ));
                if ui.button("定位最大需求").clicked() {
                    self.t = self
                        .run
                        .ticks
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, t)| if self.requests { t.wanted } else { t.demand })
                        .unwrap()
                        .0 as u32;
                    self.playing = false;
                }
                ui.strong("本刻分配    命令 / 请求");
                self.breakdown(ui);
            }
            _ => {
                ui.strong("Minecraft Java 1.21.8");
                ui.colored_label(DIM, "导出包含所有启用片段。独奏只影响监听。");
                ui.label("Observer 工作区（WSL）");
                ui.text_edit_singleline(&mut self.workspace);
                if ui.button("导出并实测 · 正面").clicked() {
                    self.publish(root, true, None);
                }
                ui.label("也可拖入 profile.zip，逐技能核对启动、判定和每刻发包。");
                if let Some(a) = &self.audit {
                    ui.colored_label(if a.differences == 0 { MINT } else { AMBER }, a.summary());
                    if let Some((Some(t), _)) = a.first
                        && ui.button("定位首个差异").clicked()
                    {
                        self.t = t.min(self.plan.duration - 1);
                    }
                }
                ui.label(&self.note);
            }
        }
        if let Some(key) = insert {
            self.add(key, self.t);
        }
    }
    fn breakdown(&self, ui: &mut Ui) {
        for (j, l) in self.plan.lanes.iter().enumerate() {
            let i = self.doc.cues.iter().position(|k| k.id == l.cue.id).unwrap();
            let v = &self.run.ticks[self.t as usize].lanes[j];
            ui.colored_label(
                hue(i),
                format!(
                    "{}    {} 至 {}   /   {} 至 {}",
                    l.cue.id, v.demand, v.commands, v.wanted, v.requests
                ),
            )
            .on_hover_text(format!(
                "保底 {} / {}   分档 {:?}   细节裁减 {} 组\n{:?}",
                v.minimum, v.min_requests, v.levels, v.detail_cuts, v.tracks
            ));
        }
    }
    fn import(&mut self, bytes: Result<Vec<u8>>) {
        let result = (|| -> Result<_> {
            let mut doc = Skill::parse(&bytes?)?.resolve(self.project.as_ref())?.doc;
            if self.doc.skills.get(&doc.id).is_some_and(|a| a != &doc) {
                doc.id = (1..=33)
                    .map(|i| format!("skill{i}"))
                    .find(|id| !self.doc.skills.contains_key(id))
                    .unwrap();
            }
            Ok(doc)
        })();
        match result {
            Ok(doc) => {
                self.doc.skills.insert(doc.id.clone(), doc);
                self.tab = 0;
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    fn viewport(&mut self, ui: &mut Ui, invert: bool) {
        let (r, res) = ui.allocate_exact_size(
            ui.available_size().max(vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        self.camera.navigate(&res, invert);
        let p = ui.painter_at(r);
        let cam = self.camera;
        let proj = |v: [f64; 3]| cam.project(r, v.map(|x| x as f32)).0;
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

        if let Err(e) = self.player.flight(&self.run.playback, self.t, 1) {
            self.error = Some(e.to_string());
        }
        let atlas = self
            .atlas
            .get_or_insert_with(|| Atlas::upload(ui.ctx(), None));
        self.player.paint(ui, r, cam, atlas);
        let t = &self.run.ticks[self.t as usize];
        let f = &self.run.playback.rows[self.t as usize];
        let origin = r.min + vec2(18., 17.);
        p.text(
            origin,
            Align2::LEFT_TOP,
            &self.doc.label,
            FontId::proportional(19.),
            Color32::WHITE,
        );
        p.text(
            origin + vec2(0., 29.),
            Align2::LEFT_TOP,
            format!(
                "{} t     命令 {} 至 {}     请求 {} 至 {}",
                self.t, t.demand, f.commands, t.wanted, f.requested
            ),
            FontId::proportional(14.),
            MINT,
        );
        let status = if self.solo.is_some() {
            "独奏监听"
        } else {
            match self.plan.strategy() {
                "baked" => "固定视觉已预计算",
                "rotating" => "实时调度 · 同级轮换",
                "ordered" => "顺序共享",
                _ => "独立预算",
            }
        };
        p.text(
            r.right_bottom() - vec2(15., 14.),
            Align2::RIGHT_BOTTOM,
            status,
            FontId::proportional(13.),
            DIM,
        );
    }
    pub(super) fn draw(&mut self, ctx: &egui::Context, root: &Path, invert: bool) -> Option<bool> {
        if let Some((key, mut src)) = self.nested.take() {
            let Some(exit) = src.draw(ctx, root, invert) else {
                self.nested = Some((key, src));
                return None;
            };
            if src.apply {
                let old = self.doc.clone();
                let mut d = src.source();
                d.id = key.clone();
                self.doc.skills.insert(key.clone(), d);
                self.change(old, self.solo);
                if self.error.is_some() {
                    src.apply = false;
                    src.source_error(self.error.take().unwrap());
                    self.nested = Some((key, src));
                }
                self.commit();
            }
            ctx.request_repaint();
            if !exit {
                return None;
            }
            if self.doc == self.saved {
                return Some(true);
            }
            self.confirm = Some(true);
        }
        self.poll(ctx);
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
        let old = self.doc.clone();
        let solo = self.solo;
        if enabled
            && let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|d| d.path.clone()))
        {
            if path.to_string_lossy().ends_with(".skill.json") {
                self.import((|| -> Result<_> {
                    ensure!(fs::metadata(&path)?.len() <= 4 << 20, "技能文件过大");
                    Ok(fs::read(path)?)
                })());
            } else if path.extension().is_some_and(|x| x == "zip") {
                self.tab = 3;
                self.publish(root, false, Some(path));
            }
        }
        if key(Key::Space) {
            self.playing = !self.playing;
            self.clock = Instant::now();
        }
        if key(Key::ArrowLeft) || key(Key::ArrowRight) {
            self.t = if key(Key::ArrowLeft) {
                self.t.saturating_sub(1)
            } else {
                (self.t + 1).min(self.plan.duration - 1)
            };
            self.playing = false;
        }
        if key(Key::Delete) {
            self.delete();
        }
        if ctrl && key(Key::D) {
            self.copy();
        }
        if self.playing && enabled {
            let n = (self.clock.elapsed().as_millis() / 50) as u32;
            if n > 0 {
                let (a, b) = self.cycle_range();
                self.t = a + (self.t.saturating_sub(a) + n) % (b - a);
                self.clock += Duration::from_millis(n as u64 * 50);
            }
            ctx.request_repaint_after(Duration::from_millis(15));
        }
        egui::TopBottomPanel::top("joint-head")
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16, 7)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        home = desk::brand(ui);
                        ui.strong("联合编排");
                        ui.separator();
                        for mode in Policy::ALL {
                            ui.selectable_value(&mut self.doc.policy, mode, mode.title());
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
                        save |= ui.button("保存副本").clicked();
                        export = ui.button("导出 ZIP").clicked();
                        if self.doc != self.saved {
                            ui.colored_label(AMBER, "有改动");
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("适应视图").clicked() {
                            self.camera = fit(&self.run);
                        }
                        ui.selectable_value(&mut self.requests, false, "命令");
                        ui.selectable_value(&mut self.requests, true, "粒子请求");
                        ui.separator();
                        let s = &self.run.playback.stats;
                        ui.colored_label(
                            DIM,
                            format!(
                                "{} 路   {} 次施放   ·   峰值 {} 至 {} 条   ·   {} 刻需求超限",
                                self.plan.lanes.len(),
                                s["casts"],
                                s["peak_demand"],
                                s["peak_sites"],
                                s["conflicts"]
                            ),
                        );
                        if let Some(t) = s["first_missing"].as_u64() {
                            if ui
                                .button(
                                    RichText::new(format!("{t} t 保底不足 · 定位"))
                                        .color(Color32::LIGHT_RED),
                                )
                                .clicked()
                            {
                                self.t = t as u32;
                                self.tab = 2;
                            }
                        } else {
                            ui.colored_label(MINT, "轮廓完整");
                        }
                    });
                });
                if self.job.is_some() {
                    ui.colored_label(AMBER, "正在导出或采集，实测期间请保持 Observer 可见。");
                }
                if let Some(e) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, e);
                } else if !self.note.is_empty() && self.tab != 3 {
                    ui.colored_label(MINT, &self.note);
                }
            });
        let h = ctx.content_rect().height();
        egui::TopBottomPanel::bottom("joint-time")
            .resizable(true)
            .default_height((h * 0.39).clamp(182., 306.))
            .height_range(160. ..=(h * 0.6).max(182.))
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.timeline(ui));
            });
        egui::SidePanel::right("joint-tools")
            .default_width(334.)
            .width_range(302. ..=438.)
            .frame(Frame::NONE.fill(BG).inner_margin(14.))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("inspector", self.tab))
                        .show(ui, |ui| self.inspector(ui, root));
                });
            });
        self.change(old, solo);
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
        if self.open_source {
            self.open_source = false;
            self.source(root);
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP))
            .show(ctx, |ui| {
                self.viewport(ui, invert);
            });
        if enabled && (home || closing) {
            self.playing = false;
            if self.saved == self.doc {
                return Some(closing);
            }
            self.confirm = Some(closing);
        }
        let mut leave = None;
        if let Some(exit) = self.confirm {
            egui::Modal::new("leave-accord".into()).show(ctx, |ui| {
                ui.heading("保存联合编排的改动？");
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
    fn opening_a_demo_keeps_observer_identity() -> Result<()> {
        for i in 0..5 {
            let d = Accord::demo(i, Policy::Fair);
            let expected = d.resolve(None)?.revision;
            let e = Editor::new(d, None, Path::new("."))?;
            assert_eq!(e.plan.revision, expected);
        }
        Ok(())
    }
    #[test]
    fn linked_copy_undo_solo_and_source_round_trip() -> Result<()> {
        let root = std::env::temp_dir();
        let mut e = Editor::new(Accord::demo(2, Policy::Fair), None, &root)?;
        let old = e.doc.clone();
        e.focus(1, true);
        e.copy();
        e.change(old.clone(), None);
        e.commit();
        assert_eq!(e.doc.cues[4].after.as_ref().unwrap().cue, e.doc.cues[3].id);
        e.history(true);
        assert_eq!(e.doc, old);
        e.history(false);
        assert_eq!(e.doc.cues.len(), 5);
        e.focus(3, false);
        e.focus(4, true);
        e.delete();
        e.change(e.plan.doc.clone(), None);
        e.commit();
        assert_eq!(e.doc.cues.len(), 3);
        e.solo = Some(1);
        e.refresh()?;
        assert_eq!(e.plan.lanes.len(), 2);
        assert_eq!(e.doc, old);
        e.focus(1, false);
        e.source(&root);
        let (k, src) = e.nested.unwrap();
        assert_eq!(src.source(), e.doc.skills[&k]);
        Ok(())
    }
}
