//! An asset shelf and a rehearsal of full skill releases. This editor never
//! writes to a followed skill when the user edits an embedded copy.
use super::*;
use egui::{DragValue, Frame, Key, ScrollArea};
use mcfx::{
    accord::{Policy, Run},
    observer::{Profile, Request, SkillAudit},
    skill::{Mode, Skill},
    trial::{Cast, Output, Plan as Loadout, Slot, Trial, Trigger, catalog},
};
use std::collections::BTreeSet;
mod field;
type Job = mpsc::Receiver<Result<(PathBuf, String, Option<SkillAudit>)>>;

pub(super) fn blank(p: Option<&Project>) -> Trial {
    let mut d = Trial::demo(0, Policy::Fair);
    d.id = "loadout".into();
    d.label = "我的技能组".into();
    d.commands = 384;
    d.requests = 768;
    if let Some(id) = p.and_then(|p| p.skills.first()) {
        d.slots = vec![Slot::follow(id)];
        d.casts[0].skill = id.clone();
    }
    d
}
pub(super) struct Editor {
    pub(super) doc: Trial,
    pub(super) saved: Trial,
    original: Option<Vec<u8>>,
    pub(super) project: Option<Project>,
    index: catalog::Catalog,
    search: String,
    kind: usize,
    favs: BTreeSet<String>,
    starred: bool,
    plan: Option<Loadout>,
    run: Option<Run>,
    player: Simulation,
    atlas: Option<Atlas>,
    camera: Camera,
    pub(super) t: u32,
    pub(super) page: usize,
    slot: usize,
    focus: usize,
    arena: field::Controls,
    playing: bool,
    clock: Instant,
    cycle: bool,
    drag: Option<(usize, egui::Vec2)>,
    nested: Option<skill::StudioSkill>,
    edit: bool,
    undo: Vec<Trial>,
    redo: Vec<Trial>,
    gesture: Option<Trial>,
    confirm: Option<bool>,
    error: Option<String>,
    note: String,
    workspace: String,
    job: Option<Job>,
    audit: Option<SkillAudit>,
    export: Option<(Output, bool)>,
    regression: bool,
    mode: Output,
}
impl Editor {
    pub(super) fn open(path: &Path, mut project: Option<Project>, root: &Path) -> Result<Self> {
        ensure!(fs::metadata(path)?.len() <= 32 << 20, "技能组超过 32 MiB");
        let data = fs::read(path)?;
        let doc = if path.to_string_lossy().ends_with(".replay.json") {
            Trial::replay(&data)?
        } else {
            Trial::parse(&data)?
        };
        let managed = path
            .parent()
            .is_some_and(|d| d.ends_with("content/mcfx-trials"));
        if managed {
            let p = Project::open(&path.parent().unwrap().join("../.."))?;
            ensure!(
                p.read_trial(&doc.id)? == data
                    && path.file_name().unwrap() == format!("{}.trial.json", doc.id).as_str(),
                "技能组路径不符"
            );
            project = Some(p);
        }
        let mut e = Self::new(doc, project, root)?;
        if managed {
            e.original = Some(data);
        }
        Ok(e)
    }
    pub(super) fn new(doc: Trial, project: Option<Project>, root: &Path) -> Result<Self> {
        doc.validate()?;
        let index = project.as_ref().map(catalog::scan).unwrap_or_default();
        let mut e = Self {
            camera: Camera::default(),
            t: 0,
            page: 0,
            slot: 0,
            focus: 0,
            arena: Default::default(),
            plan: None,
            run: None,
            player: Default::default(),
            atlas: None,
            project,
            index,
            saved: doc.clone(),
            doc,
            original: None,
            playing: false,
            clock: Instant::now(),
            cycle: false,
            search: String::new(),
            kind: 0,
            starred: false,
            favs: fs::read(root.join("trial-stars.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            drag: None,
            nested: None,
            edit: false,
            undo: vec![],
            redo: vec![],
            gesture: None,
            confirm: None,
            error: None,
            note: String::new(),
            workspace: observer::workspace(root),
            job: None,
            audit: None,
            export: None,
            regression: false,
            mode: Output::Practice,
        };
        e.refresh();
        if let Some(r) = &e.run {
            e.camera = accord::fit(r);
            e.t = r
                .ticks
                .iter()
                .enumerate()
                .max_by_key(|(_, row)| row.demand)
                .map_or(0, |(i, _)| i as u32);
        }
        if e.doc.field.is_some() {
            e.page = 3;
            let t = e.t;
            e.select_input(0);
            e.fit_actors();
            if e.doc.label.contains("避锋")
                || e.doc.label.contains("示界")
                || e.doc.label.contains("穿隙")
            {
                e.space_demo();
            }
            e.t = if e.doc.label.contains("穿隙") {
                e.run
                    .as_ref()
                    .and_then(|r| {
                        r.playback.rows.iter().position(|v| {
                            v.sweeps
                                .iter()
                                .any(|s| s.pairs.iter().any(|p| p.result == "hit"))
                        })
                    })
                    .map_or(t, |u| u as u32)
            } else if e.doc.field.as_ref().is_some_and(|f| f.inputs.is_empty()) {
                0
            } else {
                t
            };
        }
        Ok(e)
    }
    fn refresh(&mut self) {
        self.slot = self.slot.min(self.doc.slots.len() - 1);
        if let Some(f) = &self.doc.field {
            self.focus = self.focus.min(f.inputs.len().saturating_sub(1));
            self.arena.owner = self.arena.owner.min(f.actors.len() - 1);
            self.arena.aim = self
                .arena
                .aim
                .filter(|&j| j < f.actors.len() && j != self.arena.owner);
            self.mode = Output::Practice;
        } else {
            self.focus = self.focus.min(self.doc.casts.len().saturating_sub(1));
            if self.page == 3 {
                self.page = 0;
            }
        }
        self.player = Default::default();
        self.audit = None;
        self.note.clear();
        match self.doc.resolve(self.project.as_ref()) {
            Ok(p) => {
                if !self.arena.recording {
                    self.t = self.t.min(p.score.duration - 1);
                }
                self.run = Some(p.score.simulate());
                self.plan = Some(p);
                self.error = None;
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                self.plan = None;
                self.run = None;
                self.playing = false;
            }
        }
        self.arena.collision_tick = None;
        self.update_space();
    }
    fn commit(&mut self) {
        if let Some(before) = self.gesture.take()
            && before != self.doc
        {
            self.undo.push(before);
            if self.undo.len() > 40 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }
    fn history(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(d) = from.pop() {
            to.push(std::mem::replace(&mut self.doc, d));
            self.playing = false;
            self.refresh();
        }
    }
    fn equip(&mut self, slot: Slot) {
        if let Some(j) = self.doc.slots.iter().position(|a| a.id == slot.id) {
            self.slot = j;
            return;
        }
        if self.doc.slots.len() >= 12 {
            self.error = Some("技能栏已满，可先移除一个技能".into());
            return;
        }
        self.slot = self.doc.slots.len();
        self.doc.slots.push(slot);
    }
    fn select(&mut self, i: usize) {
        self.focus = i;
        if let Some(c) = self.doc.casts.get(i) {
            self.slot = self
                .doc
                .slots
                .iter()
                .position(|s| s.id == c.skill)
                .unwrap_or(0);
        }
    }
    fn cast(&mut self, pos: [f64; 3]) {
        if self.doc.casts.len() >= 16 || self.t >= 2100 {
            self.error = Some("排练最多记录 16 次施法，起点应早于 2100 刻".into());
            return;
        }
        let a = &self.doc.slots[self.slot];
        if !a.enabled {
            self.error = Some("请先启用技能".into());
            return;
        }
        self.focus = self.doc.casts.len();
        self.doc.casts.push(Cast {
            skill: a.id.clone(),
            tick: self.t,
            pos,
            yaw: 0,
        });
    }
    fn source(&mut self, root: &Path) -> Result<()> {
        let a = &self.doc.slots[self.slot];
        let resolved = a.resolve(self.project.as_ref())?;
        let doc = resolved.doc;
        let mut ed = skill::StudioSkill::new(doc, None, root)?;
        ed.embedded = true;
        ed.t = self
            .doc
            .casts
            .get(self.focus)
            .filter(|c| c.skill == a.id)
            .map_or(0, |c| self.t.saturating_sub(c.tick))
            .min(resolved.period - 1);
        if let Some(f) = &self.doc.field
            && let Some(i) = f.inputs.get(self.focus)
            && i.skill == a.id
        {
            ed.t = self.t.saturating_sub(i.tick).min(resolved.period - 1);
        }
        self.nested = Some(ed);
        self.playing = false;
        Ok(())
    }
    fn save(&mut self, root: &Path) -> bool {
        let result = (|| -> Result<PathBuf> {
            let current = self.project.as_ref().map(Project::fresh).transpose()?;
            let p = self.doc.resolve(current.as_ref())?;
            ensure!(
                self.plan.as_ref().is_some_and(|v| v.revision == p.revision),
                "工程引用已改变，请刷新后再保存"
            );
            if let Some(project) = &mut self.project {
                let old = if self.doc.id == self.saved.id {
                    self.original.as_deref()
                } else {
                    None
                };
                self.original = Some(project.save_trial(&self.doc, old)?);
                self.index = catalog::scan(project);
                Ok(project
                    .root
                    .join(format!("content/mcfx-trials/{}.trial.json", self.doc.id)))
            } else {
                let file =
                    arena::folder(root, &self.doc.id)?.join(format!("{}.trial.json", self.doc.id));
                let bytes = serde_json::to_vec_pretty(&self.doc)?;
                Trial::parse(&bytes)?.resolve(None)?;
                recovery::install_new(&file, &bytes)?;
                Ok(file)
            }
        })();
        match result {
            Ok(file) => {
                self.saved = self.doc.clone();
                self.note = format!("已保存   {}", file.display());
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                false
            }
        }
    }
    fn publish(&mut self, root: &Path, out: Output, capture: bool, profile: Option<PathBuf>) {
        if profile.is_none()
            && let Err(e) = recovery::reserve(root, if capture { 192 } else { 64 })
        {
            self.error = Some(e.to_string());
            return;
        }
        let regression = std::mem::take(&mut self.regression);
        let Some(revision) = self.plan.as_ref().map(|p| p.revision.clone()) else {
            return;
        };
        let d = self.doc.clone();
        let project = self.project.clone();
        let workspace = self.workspace.trim().to_owned();
        let root = root.to_owned();
        let t = self.t;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.playing = false;
        self.error = None;
        self.audit = None;
        self.note.clear();
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                let current = project.as_ref().map(Project::fresh).transpose()?;
                let p = d.resolve(current.as_ref())?;
                ensure!(p.revision == revision, "工程素材已经改变，请先刷新预览");
                if regression {
                    let result = p.visual_check()?;
                    let count = result["variants"].as_array().map_or(0, Vec::len);
                    let path = arena::folder(&root, &d.id)?.join("visual-check.json");
                    fs::write(&path, serde_json::to_vec_pretty(&result)?)?;
                    return Ok((
                        path,
                        format!("{count} 组视觉回归通过，命中与事件一致。"),
                        None,
                    ));
                }
                if let Some(file) = profile {
                    let mut data = Profile::open(&file)?;
                    return Ok((
                        file,
                        arena::metrics(&data),
                        Some(data.compare_trial(&p, out)?),
                    ));
                }
                let ns = namespace(&d);
                let art = p.compile(&ns, out)?;
                let dir = arena::folder(&root, &d.id)?;
                let zip = dir.join(format!(
                    "{}-{}-1.21.8.zip",
                    d.id,
                    art.stats["environment"].as_str().unwrap()
                ));
                art.write_zip(&zip, false)?;
                art.write_zip(&zip, true)?;
                fs::write(
                    dir.join("report.json"),
                    serde_json::to_vec_pretty(&art.stats)?,
                )?;
                fs::write(
                    dir.join(format!("{}.trial.json", d.id)),
                    if d.resolve(None).is_ok() {
                        serde_json::to_vec_pretty(&d)?
                    } else {
                        serde_json::to_vec_pretty(&p.frozen()?)?
                    },
                )?;
                if !capture {
                    let entry = if out == Output::Game {
                        format!(
                            "以施法者身份调用 /function {ns}:cast/{}",
                            p.doc.slots.iter().find(|a| a.enabled).unwrap().id
                        )
                    } else {
                        format!("/function {ns}:spawn")
                    };
                    return Ok((zip, entry, None));
                }
                let mut shots = vec![
                    0,
                    t.min(p.score.duration - 1),
                    p.score.duration - 1,
                    p.score.duration + 99,
                ];
                shots.extend(p.score.lanes.iter().map(|l| l.start));
                shots.sort_unstable();
                shots.dedup();
                let file = dir.join("profile.zip");
                let mut data = Request {
                    workspace,
                    views: vec!["front".into()],
                    runs: 1,
                    aim: 1.,
                    shots,
                }
                .capture(&[zip], &file)?;
                Ok((
                    file,
                    arena::metrics(&data),
                    Some(data.compare_trial(&p, out)?),
                ))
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
                self.error = Some("技能验证任务中断".into());
            }
        }
    }

    fn shelf(&mut self, ui: &mut Ui, root: &Path) {
        ui.horizontal(|ui| {
            ui.strong("技能栏");
            ui.colored_label(DIM, format!("{} / 12", self.doc.slots.len()));
            if ui.button("刷新工程").clicked() {
                match self.project.as_ref().map(Project::fresh).transpose() {
                    Ok(p) => {
                        self.index = p.as_ref().map(catalog::scan).unwrap_or_default();
                        self.project = p;
                        self.refresh();
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        });
        let mut remove = None;
        for (i, a) in self.doc.slots.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut a.enabled, "")
                        .on_hover_text("参与发布与排练");
                    let label = a
                        .snapshot
                        .as_ref()
                        .map(|s| s.label.as_str())
                        .or_else(|| {
                            self.index
                                .get(&format!("技能/{}", a.id))
                                .map(|v| v.label.as_str())
                        })
                        .unwrap_or(&a.id);
                    let r = ui
                        .add(
                            egui::Button::selectable(
                                i == self.slot,
                                format!("{}   {}", i + 1, label),
                            )
                            .sense(Sense::click_and_drag()),
                        )
                        .on_hover_text(format!("{}   ·   {}   ·   双击编辑", a.id, a.mode.title()));
                    r.dnd_set_drag_payload(a.id.clone());
                    if r.clicked() || r.double_clicked() {
                        self.slot = i;
                        self.edit = r.double_clicked();
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("移除技能与对应施法，可撤销")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                })
            });
        }
        if let Some(i) = remove {
            if self.doc.slots.len() > 1 {
                let a = self.doc.slots.remove(i);
                self.doc.casts.retain(|c| c.skill != a.id);
                if let Some(f) = &mut self.doc.field {
                    f.rules.remove(&a.id);
                    f.space.bindings.remove(&a.id);
                    f.inputs.retain(|v| v.skill != a.id);
                    for actor in &mut f.actors {
                        actor.gear.retain(|id| *id != a.id);
                    }
                }
                self.slot = self.slot.min(self.doc.slots.len() - 1);
            } else {
                self.error = Some("至少保留一项技能".into());
            }
        }
        let (_, drop) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
        ui.painter().rect_filled(
            drop.rect,
            5.,
            if drop.dnd_hover_payload::<String>().is_some() {
                Color32::from_rgb(41, 91, 98)
            } else {
                DEEP
            },
        );
        ui.painter().text(
            drop.rect.center(),
            Align2::CENTER_CENTER,
            "+  拖入工程技能或 .skill.json",
            FontId::proportional(13.),
            MINT,
        );
        if let Some(id) = drop.dnd_release_payload::<String>() {
            self.equip(Slot::follow(&id));
        }
        ui.add_space(5.);
        let mut a = self.doc.slots[self.slot].clone();
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, &a.id);
            self.edit |= ui
                .button("编辑时间轴")
                .on_hover_text("应用后作为独立副本使用，源技能保持原样")
                .clicked();
            if ui.button("触发器 ›").clicked() {
                self.page = 1;
            }
        });
        ui.horizontal_wrapped(|ui| {
            for mode in [Mode::Reference, Mode::Copy, Mode::Pinned] {
                let exists = self
                    .project
                    .as_ref()
                    .is_some_and(|p| p.skills.contains(&a.id));
                if ui
                    .add_enabled(
                        exists || mode != Mode::Reference,
                        Button::selectable(a.mode == mode, mode.title()),
                    )
                    .clicked()
                    && mode != a.mode
                {
                    if mode == Mode::Reference {
                        a.link();
                    } else {
                        match a.resolve(self.project.as_ref()) {
                            Ok(p) => {
                                if mode == Mode::Pinned {
                                    if let Err(e) = a.pin(&p.doc) {
                                        self.error = Some(e.to_string());
                                    }
                                } else {
                                    a.mode = Mode::Copy;
                                    a.snapshot = Some(p.doc);
                                    a.revision = None;
                                }
                            }
                            Err(e) => self.error = Some(format!("{e:#}")),
                        }
                    }
                }
            }
        });
        if let Some(rev) = &a.revision {
            ui.small(format!("锁定版本   {:.12}", rev));
        }
        self.doc.slots[self.slot] = a;
        ui.separator();
        ui.strong("素材浏览器");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("名称、ID 或引用")
                    .desired_width(168.),
            );
            ui.toggle_value(&mut self.starred, "★ 收藏");
        });
        let kinds = [
            "技能",
            "图案",
            "场景",
            "飞行物",
            "样式",
            "物品",
            "姿势",
            "技能组",
            "行为",
            "全部",
        ];
        ui.horizontal_wrapped(|ui| {
            for (j, label) in kinds.iter().enumerate() {
                ui.selectable_value(&mut self.kind, j, *label);
            }
        });
        let mut add = None;
        let search = self.search.to_lowercase();
        let mut found = false;
        for (key, e) in &self.index {
            if (self.kind != kinds.len() - 1 && e.kind != kinds[self.kind])
                || (self.starred && !self.favs.contains(key))
                || (!format!("{key} {} {:?} {:?}", e.label, e.uses, e.used_by)
                    .to_lowercase()
                    .contains(&search))
            {
                continue;
            }
            found = true;
            ui.push_id(key, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let star = self.favs.contains(key);
                    if ui.selectable_label(star, "★").clicked() {
                        if star {
                            self.favs.remove(key);
                        } else {
                            self.favs.insert(key.clone());
                        }
                        if let Err(e) = fs::write(
                            root.join("trial-stars.json"),
                            serde_json::to_vec(&self.favs).unwrap(),
                        ) {
                            self.error = Some(e.to_string());
                        }
                    }
                    let title = if e.label.is_empty() {
                        key.clone()
                    } else {
                        format!("{}  ·  {}", e.label, e.id)
                    };
                    if e.kind == "技能" && e.problem.is_none() {
                        let r = ui
                            .add(Button::new(title).sense(Sense::click_and_drag()))
                            .on_hover_text("点击装备，或拖入视口直接施放");
                        r.dnd_set_drag_payload(e.id.clone());
                        if r.clicked() {
                            add = Some(e.id.clone());
                        }
                    } else {
                        ui.label(title);
                    }
                });
                if let Some(msg) = &e.problem {
                    ui.colored_label(AMBER, msg);
                }
                if !e.used_by.is_empty() {
                    ui.small(format!(
                        "被引用   {}",
                        e.used_by.iter().cloned().collect::<Vec<_>>().join("、")
                    ));
                }
                if !e.uses.is_empty() {
                    ui.small(format!(
                        "依赖   {}",
                        e.uses.iter().cloned().collect::<Vec<_>>().join("、")
                    ));
                }
            });
        }
        if let Some(id) = add {
            self.equip(Slot::follow(&id));
        }
        if self.project.is_none() {
            ui.colored_label(
                DIM,
                "当前使用独立文档。打开数据包工程后可浏览工程素材及引用。",
            );
        } else if !found {
            ui.colored_label(DIM, "此分类没有匹配的素材");
        }
    }
    fn trigger(&mut self, ui: &mut Ui) {
        let ns = namespace(&self.doc);
        ui.horizontal_wrapped(|ui| {
            for (i, a) in self.doc.slots.iter().enumerate() {
                ui.selectable_value(&mut self.slot, i, &a.id);
            }
        });
        let a = &mut self.doc.slots[self.slot];
        ui.separator();
        ui.strong("1    触发方式");
        ui.horizontal_wrapped(|ui| {
            for k in [Trigger::Item, Trigger::Timer, Trigger::External] {
                ui.selectable_value(&mut a.trigger, k, k.title());
            }
        });
        match a.trigger {
            Trigger::Item => {
                let old_item = a.item.clone();
                egui::ComboBox::from_id_salt("item")
                    .selected_text(a.item.as_deref().unwrap_or("生成专用萝卜钓竿"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut a.item, None, "生成专用萝卜钓竿");
                        if let Some(p) = &self.project {
                            for id in &p.items {
                                ui.selectable_value(&mut a.item, Some(id.clone()), id);
                            }
                        }
                    });
                if old_item != a.item {
                    a.item_snapshot = None;
                }
                if a.item_snapshot.is_some() && ui.button("已锁定物品 · 恢复跟随工程").clicked()
                {
                    a.item_snapshot = None;
                }
                ui.small("监听主手使用统计。工程物品需为两种钓竿之一，且有唯一的 custom_data。");
                if a.item.is_none() {
                    ui.code(format!("/function {ns}:give/{}", a.id));
                }
            }
            Trigger::Timer => {
                ui.add(egui::Slider::new(&mut a.interval, 1..=1200).text("间隔 / 刻"));
                ui.small("指定实体加入全局定时器，移出后停止。");
                ui.code(format!(
                    "/function {ns}:start/{}\n/function {ns}:stop/{}",
                    a.id, a.id
                ));
            }
            Trigger::External => {
                ui.label("从地图逻辑或其他数据包以施法者身份调用。");
            }
        }
        ui.separator();
        ui.strong("2    施法条件");
        ui.add(egui::Slider::new(&mut a.cooldown, 0..=1200).text("冷却 / 刻"));
        ui.checkbox(&mut a.require_target, "缺少目标时阻止施法");
        ui.add(egui::Slider::new(&mut a.range, 1..=64).text("锁定范围 / 格"));
        if let Some(f) = &mut self.doc.field {
            field::conditions(ui, f, &a.id);
        }
        ui.label("在范围内选最近的已标记实体，排除自身。");
        ui.code(format!("/tag @s add {ns}.target"));
        ui.separator();
        ui.strong("3    释放完整技能");
        ui.add(egui::Slider::new(&mut a.priority, 0..=4).text("画质优先级"));
        ui.code(format!("/function {ns}:cast/{}", a.id));
        if let Some(d) = self
            .plan
            .as_ref()
            .and_then(|p| p.score.doc.skills.get(&a.id))
        {
            for t in d.tracks.iter().filter(|k| k.enabled) {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(MINT, format!("+{} t", t.delay));
                    ui.label(t.action.title());
                    ui.label(&t.id);
                    if let Some(after) = &t.after {
                        ui.small(format!("来自 {after} {}", t.on.title()));
                    }
                });
            }
        }
        ui.colored_label(
            DIM,
            if self.doc.field.is_some() {
                "战场会检查队伍、距离、冷却和共享状态。物品使用与定时触发由正式游戏接收。"
            } else {
                "触发条件由正式包执行。排练直接注入施法，便于对照事件。"
            },
        );
    }
    fn release(&mut self, ui: &mut Ui) {
        ui.strong("发布设置");
        ui.horizontal(|ui| {
            ui.label("标识");
            ui.text_edit_singleline(&mut self.doc.id);
        });
        ui.horizontal(|ui| {
            ui.label("名称");
            ui.text_edit_singleline(&mut self.doc.label);
        });
        ui.horizontal_wrapped(|ui| {
            for (p, title) in Policy::ALL
                .into_iter()
                .zip(["独立原始", "顺序共享", "公平调度"])
            {
                ui.selectable_value(&mut self.doc.policy, p, title);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.doc.commands)
                    .range(1..=16384)
                    .suffix(" 条"),
            );
            ui.add(
                DragValue::new(&mut self.doc.requests)
                    .range(1..=2097152)
                    .suffix(" 颗"),
            );
            ui.add(
                DragValue::new(&mut self.doc.hold)
                    .range(1..=8)
                    .suffix(" 刻轮换"),
            );
        });
        if let Some(p) = &self.plan {
            ui.separator();
            ui.strong("依赖清单");
            for (id, d) in p.dependencies["skills"].as_object().unwrap() {
                ui.collapsing(
                    format!("{}    {} 份素材", id, d["assets"]["unique_sources"]),
                    |ui| {
                        ui.small(format!("版本   {:.12}", d["revision"].as_str().unwrap()));
                        for key in ["assets", "styles"] {
                            if let Some(items) = d["assets"][key].as_object() {
                                for dep in items.values() {
                                    ui.label(format!(
                                        "{}    {}",
                                        dep["kind"].as_str().unwrap_or("样式"),
                                        dep["id"].as_str().unwrap()
                                    ));
                                }
                            }
                        }
                        if let Some(item) = d["item"].as_str() {
                            ui.label(format!("物品   {item}"));
                        }
                    },
                );
            }
            for cb in p.dependencies["external_functions"].as_array().unwrap() {
                ui.colored_label(AMBER, format!("需要外部回调   {cb}"));
            }
            if p.dependencies["excluded"] != serde_json::json!([]) {
                ui.small(format!("已排除   {}", p.dependencies["excluded"]));
            }
            ui.separator();
            if accent(ui, "导出正式数据包    /    ZIP") {
                self.export = Some((Output::Game, false));
            }
            ui.small("每个技能编译一次。保留触发器，移除测试入口。");
            ui.separator();
            if ui.button("运行视觉参数回归").clicked() {
                self.regression = true;
                self.export = Some((self.mode, false));
            }
            ui.small("在副本上更换拖尾、颜色与预算，检查命中位置和事件顺序。");
            ui.separator();
            ui.strong("Observer 验证");
            ui.horizontal_wrapped(|ui| {
                for (m, k) in [
                    (Output::Solo, "单技能"),
                    (Output::Score, "联合编排"),
                    (Output::Practice, "自由施法"),
                ] {
                    if self.doc.field.is_none() || m == Output::Practice {
                        ui.selectable_value(
                            &mut self.mode,
                            m,
                            if self.doc.field.is_some() {
                                "战场 · 正式施法入口"
                            } else {
                                k
                            },
                        );
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("导出排练包").clicked() {
                    self.export = Some((self.mode, false));
                }
                if ui.button("采集并比对").clicked() {
                    self.export = Some((self.mode, true));
                }
            });
            ui.text_edit_singleline(&mut self.workspace);
            ui.small("选择对应环境后，可拖入 profile.zip 复核。");
            if let Some(a) = &self.audit {
                ui.colored_label(
                    if a.differences == 0 { MINT } else { AMBER },
                    format!(
                        "{} 轮   {} 判定   {} 事件   {} 差异",
                        a.runs, a.decisions, a.notifications, a.differences
                    ),
                );
                if let Some((t, s)) = &a.first {
                    ui.label(s);
                    if let Some(t) = t
                        && ui.button("定位首个差异").clicked()
                    {
                        self.t = (*t).min(p.score.duration - 1);
                    }
                }
            }
        }
    }

    fn viewport(&mut self, ui: &mut Ui, invert: bool) {
        let (r, res) = ui.allocate_exact_size(
            ui.available_size().max(vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        let cam = self.camera;
        let proj = |v: [f64; 3]| cam.project(r, v.map(|x| x as f32)).0;
        let has_field = self.doc.field.is_some();
        let mut hit = None;
        if has_field {
            self.actor_input(ui, r, &res, invert);
        } else {
            let pick = |pt: Pos2| {
                self.doc
                    .casts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, c)| {
                        let delta = pt - proj(c.pos);
                        (delta.length() < 15.).then_some((i, delta))
                    })
                    .min_by(|a, b| a.1.length_sq().total_cmp(&b.1.length_sq()))
            };
            if res.drag_started_by(egui::PointerButton::Primary) {
                self.drag = ui.input(|i| i.pointer.press_origin()).and_then(pick);
            }
            let pos = res
                .interact_pointer_pos()
                .or_else(|| ui.input(|i| i.pointer.hover_pos()));
            hit = pos.and_then(pick);
            if let Some((i, offset)) = self.drag {
                if let Some([x, z]) = pos.and_then(|p| desk::ground(cam, r, p - offset))
                    && i < self.doc.casts.len()
                {
                    self.select(i);
                    self.playing = false;
                    let c = &mut self.doc.casts[i];
                    c.pos = [snap(x), c.pos[1], snap(z)];
                }
            } else {
                self.camera.navigate(&res, invert);
                let incoming = res.dnd_release_payload::<String>();
                if incoming.is_some() || (res.clicked() && ui.input(|i| i.modifiers.shift)) {
                    if let Some([x, z]) = pos.and_then(|p| desk::ground(cam, r, p)) {
                        if let Some(id) = incoming {
                            self.equip(Slot::follow(&id));
                            if self.doc.slots[self.slot].id != *id {
                                return;
                            }
                        }
                        self.cast([snap(x), 0., snap(z)]);
                    }
                } else if let Some((i, _)) = hit
                    && res.clicked()
                {
                    self.select(i);
                    self.edit = res.double_clicked();
                }
            }
        }
        let paint = ui.painter_at(r);
        for j in -32..=32 {
            let x = j as f64;
            for seg in [[[x, 0., -32.], [x, 0., 32.]], [[-32., 0., x], [32., 0., x]]] {
                paint.line_segment(
                    seg.map(proj),
                    (
                        0.85,
                        if j == 0 {
                            Color32::from_rgb(44, 72, 96)
                        } else {
                            Color32::from_rgb(25, 40, 55)
                        },
                    ),
                );
            }
        }
        if has_field {
            self.paint_scenery(&paint, r);
        }
        if let Some(run) = &self.run
            && (self.t as usize) < run.playback.rows.len()
        {
            if let Err(e) = self.player.flight(&run.playback, self.t, 1) {
                self.error = Some(e.to_string());
            }
            let atlas = self
                .atlas
                .get_or_insert_with(|| Atlas::upload(ui.ctx(), None));
            self.player.paint(ui, r, cam, atlas);
        }
        if has_field {
            self.paint_actors(&paint, r);
        }
        for (j, c) in self.doc.casts.iter().enumerate() {
            let pt = proj(c.pos);
            let color = if j == self.focus { MINT } else { DIM };
            paint.circle_filled(pt, 11., BG);
            paint.circle_stroke(pt, 11., (1.4, color));
            paint.text(
                pt,
                Align2::CENTER_CENTER,
                j + 1,
                FontId::proportional(13.),
                color,
            );
            if j == self.focus || hit.is_some_and(|x| x.0 == j) {
                paint.text(
                    pt + vec2(0., 15.),
                    Align2::CENTER_TOP,
                    format!("{}   {} t", c.skill, c.tick),
                    FontId::proportional(14.),
                    color,
                );
            }
        }
        let at = r.min + vec2(16., 15.);
        paint.text(
            at,
            Align2::LEFT_TOP,
            self.doc
                .label
                .replace("ⅩⅥ", " XVI")
                .replace("ⅩⅤ", " XV")
                .replace("ⅩⅣ", " XIV")
                .replace("ⅩⅢ", " XIII")
                .replace("Ⅻ", " XII"),
            FontId::proportional(18.),
            PAPER,
        );
        if let Some(run) = &self.run {
            let row = run.playback.rows.get(self.t as usize);
            paint.text(
                at + vec2(0., 26.),
                Align2::LEFT_TOP,
                format!(
                    "{} t     {} 条命令    {} 颗请求",
                    self.t,
                    row.map_or(0, |r| r.commands),
                    row.map_or(0, |r| r.requested)
                ),
                FontId::proportional(14.),
                MINT,
            );
        }
        if has_field && !self.arena.physics.exceeded.is_empty() {
            let m = &self.arena.physics;
            paint.text(
                at + vec2(0., 49.),
                Align2::LEFT_TOP,
                format!(
                    "物理检查超预算   {} / {}  ·  {} t  峰值",
                    m.peak, m.limit, m.peak_tick
                ),
                FontId::proportional(14.),
                AMBER,
            );
        }
        paint.text(
            r.right_bottom() - vec2(14., 14.),
            Align2::RIGHT_BOTTOM,
            if has_field {
                self.field_hint()
            } else {
                "Shift + 点击施法    ·    拖动编号移位    ·    滚轮缩放"
            },
            FontId::proportional(13.),
            DIM,
        );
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
            if ui.button("回到起点").clicked() {
                self.playing = false;
                self.t = 0;
            }
            ui.checkbox(&mut self.cycle, "循环");
            if let Some(plan) = &self.plan
                && ui
                    .add(egui::Slider::new(&mut self.t, 0..=plan.score.duration - 1).suffix(" t"))
                    .changed()
            {
                self.playing = false;
            }
            ui.separator();
            if accent(ui, &format!("施放   {}", self.doc.slots[self.slot].id)) {
                self.cast(
                    self.doc
                        .casts
                        .get(self.focus)
                        .map_or([0., 0., -6.], |c| c.pos),
                );
            }
            if ui.button("清空排练").clicked() {
                self.doc.casts.clear();
                self.t = 0;
            }
            ui.small(format!("{} / 16", self.doc.casts.len()));
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(c) = self.doc.casts.get_mut(self.focus) {
                ui.strong(format!("施法 {}    {}", self.focus + 1, c.skill));
                ui.add(DragValue::new(&mut c.tick).range(0..=2099).suffix(" t"));
                for (v, key) in c.pos.iter_mut().zip(["X ", "Y ", "Z "]) {
                    ui.add(
                        DragValue::new(v)
                            .speed(0.05)
                            .prefix(key)
                            .range(-48.0..=48.)
                            .max_decimals(2),
                    );
                }
                ui.add(DragValue::new(&mut c.yaw).range(-180..=180).suffix("°"))
                    .on_hover_text("飞行技能需在源轨道中调整方向");
                if ui.button("删除").clicked() {
                    self.doc.casts.remove(self.focus);
                }
            } else {
                ui.label("拖入技能开始排练。空轨时视口展示第一个启用技能。");
            }
        });
        let len = self.plan.as_ref().map_or(60, |p| p.score.duration).max(1);
        ScrollArea::vertical()
            .id_salt("trial-tracks")
            .show(ui, |ui| {
                for i in 0..self.doc.casts.len() {
                    let c = &self.doc.casts[i];
                    let (rect, r) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 24.),
                        Sense::click_and_drag(),
                    );
                    let paint = ui.painter();
                    let x = |t: u32| {
                        rect.left() + 127. + (rect.width() - 129.) * (t as f32 / len as f32).min(1.)
                    };
                    paint.rect_filled(rect, 4., DEEP);
                    paint.text(
                        rect.left_center() + vec2(6., 0.),
                        Align2::LEFT_CENTER,
                        format!("{:02}   {}", i + 1, c.skill),
                        FontId::proportional(14.),
                        if i == self.focus { MINT } else { PAPER },
                    );
                    if let Some(l) = self.plan.as_ref().and_then(|p| {
                        p.score
                            .lanes
                            .iter()
                            .find(|l| l.cue.id == format!("c{i:02}"))
                    }) {
                        let bar = Rect::from_min_max(
                            pos2(x(l.start), rect.top() + 2.),
                            pos2(x(l.end), rect.bottom() - 2.),
                        );
                        paint.rect_filled(
                            bar,
                            4.,
                            if i == self.focus {
                                Color32::from_rgb(32, 117, 111)
                            } else {
                                Color32::from_rgb(34, 65, 93)
                            },
                        );
                        for evt in &l.run.events {
                            let t = x(evt.tick + l.start);
                            paint.line_segment(
                                [pos2(t, bar.top() + 3.), pos2(t, bar.bottom() - 3.)],
                                (
                                    1.5,
                                    if evt.signal == mcfx::skill::Signal::Hit {
                                        AMBER
                                    } else {
                                        MINT
                                    },
                                ),
                            );
                        }
                    }
                    paint.line_segment(
                        [pos2(x(self.t), rect.top()), pos2(x(self.t), rect.bottom())],
                        (1.5, PAPER),
                    );
                    if r.clicked() || r.dragged() {
                        let tick = c.tick;
                        self.select(i);
                        self.playing = false;
                        self.edit = r.double_clicked();
                        if r.clicked() {
                            self.t = tick.min(len - 1);
                        }
                        if r.dragged()
                            && let Some(pt) = r.interact_pointer_pos()
                        {
                            self.doc.casts[i].tick =
                                (((pt.x - x(0)) / (rect.width() - 129.).max(1.) * len as f32)
                                    .round() as u32)
                                    .min(2099);
                        }
                    }
                }
            });
    }
    pub(super) fn draw(&mut self, ctx: &egui::Context, root: &Path, invert: bool) -> Option<bool> {
        if let Some(mut ed) = self.nested.take() {
            let Some(exit) = ed.draw(ctx, root, invert) else {
                self.nested = Some(ed);
                return None;
            };
            if ed.apply {
                let before = self.doc.clone();
                let a = &mut self.doc.slots[self.slot];
                let mut d = ed.source();
                d.id = a.id.clone();
                if let Some(old) = self
                    .plan
                    .as_ref()
                    .and_then(|p| p.score.doc.skills.get(&a.id))
                    && let Some(map) = self
                        .doc
                        .field
                        .as_mut()
                        .and_then(|f| f.space.bindings.get_mut(&a.id))
                {
                    for k in &d.tracks {
                        if !matches!(k.action, mcfx::skill::Action::Zone(_)) {
                            continue;
                        }
                        let from = old.warning_for(&k.id).map_or(&k.id, |i| &old.tracks[i].id);
                        let to = d.warning_for(&k.id).map_or(&k.id, |i| &d.tracks[i].id);
                        if from != to
                            && let Some(bind) = map.remove(from)
                        {
                            map.insert(to.clone(), bind);
                        }
                    }
                }
                a.mode = Mode::Copy;
                a.snapshot = Some(d);
                a.revision = None;
                self.refresh();
                if let Some(e) = self.error.take() {
                    self.doc = before;
                    self.refresh();
                    ed.apply = false;
                    ed.source_error(e);
                    self.nested = Some(ed);
                } else {
                    self.gesture = Some(before);
                    self.commit();
                }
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
        let enabled = self.confirm.is_none() && self.job.is_none();
        let keys = enabled && !ctx.wants_keyboard_input();
        let key = |k| keys && ctx.input(|i| i.key_pressed(k));
        let ctrl = ctx.input(|i| i.modifiers.command);
        let old = self.doc.clone();
        let mut home = false;
        let mut save = ctrl && key(Key::S);
        let mut history = if ctrl && key(Key::Z) {
            Some(!ctx.input(|i| i.modifiers.shift))
        } else if ctrl && key(Key::Y) {
            Some(false)
        } else {
            None
        };
        if key(Key::Space) {
            self.playing = !self.playing;
            self.clock = Instant::now();
            if self.doc.field.is_some()
                && self.playing
                && self
                    .plan
                    .as_ref()
                    .is_some_and(|p| self.t + 1 >= p.score.duration)
            {
                self.t = 0;
            }
        }
        if self.doc.field.is_some()
            && keys
            && !self.playing
            && (key(Key::ArrowLeft) || key(Key::ArrowRight))
        {
            self.t = if key(Key::ArrowLeft) {
                self.t.saturating_sub(1)
            } else {
                (self.t + 1).min(959)
            };
        }
        if self.doc.field.is_some() && keys && !ctrl {
            self.field_keys(ctx);
        }
        if key(Key::Delete) && self.focus < self.doc.casts.len() {
            self.doc.casts.remove(self.focus);
        }
        if enabled
            && let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().and_then(|d| d.path.clone()))
        {
            if path.to_string_lossy().ends_with(".terrain.json") {
                if let Err(e) = self.terrain_file(&path) {
                    self.error = Some(format!("{e:#}"));
                }
            } else if path.to_string_lossy().ends_with(".skill.json") {
                let result = (|| -> Result<Slot> {
                    ensure!(fs::metadata(&path)?.len() <= 4 << 20, "技能超过 4 MiB");
                    let s = Skill::parse(&fs::read(path)?)?.resolve(self.project.as_ref())?;
                    Ok(Slot::copy(s.doc))
                })();
                match result {
                    Ok(a) => {
                        self.equip(a);
                        self.page = 0;
                    }
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
            } else if path.extension().is_some_and(|e| e == "zip") {
                self.page = 2;
                self.publish(root, self.mode, false, Some(path));
            }
        }
        if !self.playing || self.doc.field.is_none() {
            self.arena.recording = false;
        }
        if self.playing
            && let Some(p) = &self.plan
        {
            let n = (self.clock.elapsed().as_millis() / 50) as u32;
            if n > 0 {
                self.clock += Duration::from_millis(50 * n as u64);
                self.t += n;
                if self.arena.recording {
                    if self.t >= 959 {
                        self.t = 959;
                        self.playing = false;
                        self.arena.recording = false;
                    }
                } else if self.t >= p.score.duration {
                    if self.cycle {
                        self.t %= p.score.duration;
                    } else {
                        self.t = p.score.duration - 1;
                        self.playing = false;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(15));
        }
        egui::TopBottomPanel::top("loadout")
            .frame(Frame::NONE.fill(BG).inner_margin(10.))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        home = desk::brand(ui);
                        ui.strong("技能工作台");
                        ui.separator();
                        ui.selectable_value(&mut self.page, 0, "01   装备技能");
                        if self.doc.field.is_some() {
                            for (n, label) in [
                                (3, "02   角色战场"),
                                (1, "03   施法条件"),
                                (2, "04   验证与发布"),
                            ] {
                                ui.selectable_value(&mut self.page, n, label);
                            }
                        } else {
                            ui.selectable_value(&mut self.page, 1, "02   触发条件");
                            ui.selectable_value(&mut self.page, 2, "03   验证与发布");
                            if ui
                                .button("转为共享战场")
                                .on_hover_text("按已有位置建立角色，替换独立训练靶。支持撤销")
                                .clicked()
                            {
                                self.convert_field();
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
                        if self.doc != self.saved {
                            ui.colored_label(AMBER, "有改动");
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if let Some(run) = &self.run
                            && ui.button("适应视图").clicked()
                        {
                            self.camera = accord::fit(run);
                            self.fit_actors();
                        }
                        if let Some(run) = &self.run {
                            let v = &run.playback.stats;
                            ui.label(format!(
                                "峰值 {} 至 {} 条    ·    {} / {} 命中    ·    {}",
                                v["peak_demand"],
                                v["peak_sites"],
                                v["area_hits"],
                                v["area_tests"],
                                self.doc.policy.title()
                            ));
                            if let Some(t) = v["first_missing"].as_u64() {
                                if ui
                                    .button(
                                        RichText::new(format!("第 {t} 刻轮廓不足")).color(AMBER),
                                    )
                                    .clicked()
                                {
                                    self.t = t as u32;
                                    self.page = 2;
                                }
                            } else {
                                ui.colored_label(MINT, "轮廓完整");
                            }
                        }
                    });
                });
                if self.job.is_some() {
                    ui.colored_label(AMBER, "正在打包或验证。实测期间请保持 Observer 可见。");
                }
                if let Some(e) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, e);
                } else if !self.note.is_empty() {
                    ui.colored_label(MINT, &self.note);
                }
            });
        let h = ctx.content_rect().height();
        egui::TopBottomPanel::bottom("trial-timeline")
            .resizable(true)
            .default_height((h * 0.3).clamp(158., 274.))
            .height_range(120. ..=(h * 0.55).max(160.))
            .frame(Frame::NONE.fill(BG).inner_margin(12.))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    if self.doc.field.is_some() {
                        self.combat_timeline(ui, root)
                    } else {
                        self.timeline(ui)
                    }
                });
            });
        egui::SidePanel::right("trial-tools")
            .default_width(328.)
            .width_range(292. ..=464.)
            .frame(Frame::NONE.fill(BG).inner_margin(14.))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("tools", self.page))
                        .show(ui, |ui| match self.page {
                            0 => self.shelf(ui, root),
                            1 => self.trigger(ui),
                            3 if self.doc.field.is_some() => self.battlefield(ui),
                            _ => self.release(ui),
                        });
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP))
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| self.viewport(ui, invert));
            });
        if self.doc != old {
            self.gesture.get_or_insert(old);
            self.refresh();
            ctx.request_repaint();
        }
        if !ctx.input(|i| i.pointer.any_down()) {
            self.commit();
            self.drag = None;
        }
        if let Some(back) = history {
            self.history(back);
        }
        if self.edit {
            self.edit = false;
            if let Err(e) = self.source(root) {
                self.error = Some(format!("{e:#}"));
            }
        }
        if save {
            self.save(root);
        }
        if let Some((mode, capture)) = self.export.take() {
            self.publish(root, mode, capture, None);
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
            egui::Modal::new("trial-exit".into()).show(ctx, |ui| {
                ui.heading("保存技能组的改动？");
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
fn snap(x: f64) -> f64 {
    (x.clamp(-48., 48.) * 64.).round() / 64.
}
fn namespace(d: &Trial) -> String {
    if d.id.len() <= 7 {
        format!("z{}", d.id)
    } else {
        format!("z{}", &pack::hash(d.id.as_bytes())[..7])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_cast_editor_history_and_nested_skill() -> Result<()> {
        let root = std::env::temp_dir();
        let d = Trial::demo(1, Policy::Fair);
        let mut e = Editor::new(d.clone(), None, &root)?;
        assert_eq!(e.plan.as_ref().unwrap().revision, d.resolve(None)?.revision);
        e.t = 5;
        e.cast([2., 0., -6.]);
        e.gesture = Some(d.clone());
        e.refresh();
        e.commit();
        let p = e.plan.as_ref().unwrap();
        assert_eq!(p.score.lanes.len(), 2);
        assert_eq!(p.score.lanes[1].start, 5);
        e.source(&root)?;
        let src = e.nested.take().unwrap();
        assert!(src.embedded);
        assert_eq!(src.source().tracks.len(), 11);
        e.history(true);
        assert_eq!(e.doc, d);
        e.history(false);
        assert_eq!(e.doc.casts.len(), 2);
        Ok(())
    }
    #[test]
    fn missing_project_link_can_be_repaired_without_discarding_other_slots() -> Result<()> {
        let mut doc = Trial::demo(4, Policy::Ordered);
        doc.slots[1].link();
        let mut e = Editor::new(doc, None, Path::new("."))?;
        assert!(e.plan.is_none() && e.error.is_some());
        e.doc.slots[1].enabled = false;
        e.refresh();
        assert_eq!(e.plan.as_ref().unwrap().score.lanes.len(), 6);
        Ok(())
    }
}
