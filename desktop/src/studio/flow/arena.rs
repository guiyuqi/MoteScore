//! A battle is a separate editable document. The originating scene, its
//! unsaved changes and its undo stack stay in Flow until we return.
use super::*;
use egui::{DragValue, Frame, ScrollArea};
use mcfx::battle::{Battle, Cast, LEVELS, Mode, Roster, Run};
use mcfx::observer::{Profile, Request};
const ECLIPSE: &[u8] = include_bytes!("../../../../examples/eclipse.battle.json");
const SENTINEL: &[u8] = include_bytes!("../../../../examples/sentinel.scene.json");
const LANDING: &[u8] = include_bytes!("../../../../examples/landing.scene.json");
const SIMPLE: &[u8] = include_bytes!("../../../../examples/landing.battle.json");

fn lens(doc: &Battle) -> Camera {
    if doc.id == "hunt" {
        return Camera {
            yaw: 0.,
            pitch: 1.25,
            zoom: 0.27,
            target: [0., 0.2, 0.],
        };
    }
    if doc.id == "training" {
        return Camera {
            yaw: 0.0,
            pitch: 0.87,
            zoom: 0.63,
            target: [0., 0.25, 0.],
        };
    }
    if doc.id.starts_with("field16") || doc.id.ends_with("_test") {
        let distance = doc
            .casts
            .iter()
            .flat_map(|c| [c.offset[0].abs() as f32, c.offset[2].abs() as f32])
            .fold(0., f32::max);
        return Camera {
            yaw: 0.,
            pitch: 1.12,
            zoom: (3.1 / (distance + 3.)).max(0.08),
            target: [0., 0.25, 0.],
        };
    }
    let small = doc.id == "landing"
        || (doc.casts.len() == 1 && mcfx::practice::IDS.contains(&doc.casts[0].scene.as_str()));
    Camera {
        yaw: 0.37,
        pitch: if small { 0.64 } else { 0.63 },
        zoom: if small { 1. } else { 0.226 },
        target: [0., if small { 0.3 } else { 2. }, 0.],
    }
}
pub(super) fn folder(root: &Path, id: &str) -> Result<PathBuf> {
    let parent = root.join("battles");
    fs::create_dir_all(&parent)?;
    for n in 1..=9999 {
        let dir = parent.join(format!("{id}-{n:03}"));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("没有空闲的战斗目录")
}
pub(super) fn snapshot(doc: &Battle, roster: &Roster, root: &Path) -> Result<PathBuf> {
    doc.check()?;
    let mut sources = Library::new();
    let mut scenes = std::collections::BTreeMap::new();
    for c in &doc.casts {
        let (scene, lib) = roster.get(&c.scene).context("缺少场景")?;
        scene.validate(lib)?;
        scenes.insert(&scene.id, scene.document_bytes()?);
        for clip in &scene.clips {
            let source = &lib[&clip.effect];
            if let Some(old) = sources.insert(clip.effect.clone(), source.clone()) {
                ensure!(
                    old.digest == source.digest && old.policy == source.policy,
                    "同名效果 {} 的内容不同，请改名后再保存",
                    clip.effect
                );
            }
        }
    }
    let dir = folder(root, &doc.id)?;
    for (key, source) in sources {
        recovery::install_new(&dir.join(format!("{key}.mcfx.json")), &source.bytes)?;
        if source.policy != Policy::default() {
            recovery::install_new(
                &dir.join(format!("{key}.budget.json")),
                &serde_json::to_vec_pretty(&source.policy)?,
            )?;
        }
    }
    for (key, bytes) in scenes {
        recovery::install_new(&dir.join(format!("{key}.scene.json")), &bytes)?;
    }
    recovery::install_new(
        &dir.join(format!("{}.battle.json", doc.id)),
        &serde_json::to_vec_pretty(doc)?,
    )?;
    Ok(dir)
}
pub(super) struct Arena {
    pub(super) doc: Battle,
    pub(super) saved: Battle,
    compiled: Battle,
    pub(super) roster: Roster,
    run: Run,
    selected: usize,
    t: u32,
    playing: bool,
    clock: Instant,
    simulation: Simulation,
    camera: Camera,
    atlas: Option<Atlas>,
    large: bool,
    tab: u8,
    edit: Option<(Battle, Instant)>,
    undo: Vec<Battle>,
    redo: Vec<Battle>,
    eye: usize,
    last_eye: usize,
    source: String,
    spacing: u32,
    project: Option<Project>,
    workspace: String,
    top: bool,
    runs: u32,
    namespace: String,
    task: Option<mpsc::Receiver<Result<(PathBuf, String)>>>,
    last: Option<PathBuf>,
    confirm: Option<bool>,
    note: String,
    error: Option<String>,
    drag: Option<(usize, u32)>,
}
impl Arena {
    pub(super) fn sample(small: bool, root: &Path) -> Result<Self> {
        let doc = Battle::parse(if small { SIMPLE } else { ECLIPSE })?;
        let mut roster = Roster::new();
        for bytes in if small {
            vec![LANDING]
        } else {
            vec![VERDICT, SENTINEL]
        } {
            let s = Scene::parse(bytes)?;
            let lib = s.load(builtin)?;
            roster.insert(s.id.clone(), (s, lib));
        }
        let mut a = Self::new(doc, roster, root)?;
        a.t = if small { 20 } else { 88 };
        Ok(a)
    }
    pub(super) fn from_flow(flow: &Flow) -> Result<Self> {
        ensure!(
            !flow.observer.busy() && flow.job.is_none(),
            "请等待当前任务完成"
        );
        let mut doc = Battle::default();
        doc.casts.push(Cast {
            scene: flow.doc.id.clone(),
            label: flow.doc.label.clone(),
            ..Default::default()
        });
        let mut roster = Roster::new();
        roster.insert(flow.doc.id.clone(), (flow.doc.clone(), flow.lib.clone()));
        let mut out = Self::new(doc, roster, &flow.root)?;
        out.project = flow.project.clone();
        out.t = flow.tick.min(out.run.duration - 1);
        out.camera = flow.camera;
        Ok(out)
    }
    pub(super) fn open(path: &Path, root: &Path) -> Result<Self> {
        ensure!(fs::metadata(path)?.len() <= 131072, "战斗文档过大");
        let b = Battle::parse(&fs::read(path)?)?;
        let roster = b.load(path.parent().context("缺少战斗目录")?)?;
        let mut out = Self::new(b, roster, root)?;
        if let Some(dir) = path.parent()
            && dir.ends_with("content/mcfx-battles")
        {
            out.project = Some(Project::open(
                dir.parent().and_then(Path::parent).context("缺少工程")?,
            )?);
        }
        Ok(out)
    }
    pub(super) fn new(doc: Battle, roster: Roster, root: &Path) -> Result<Self> {
        let run = doc.simulate(&roster, None)?;
        Ok(Self {
            saved: doc.clone(),
            compiled: doc.clone(),
            source: doc.casts[0].scene.clone(),
            namespace: match doc.id.as_str() {
                "eclipse" => "fxeclipse",
                "landing" => "fxlanding",
                "training" => "fxtrain",
                "hunt" => "fxhunt",
                "field16" | "field16_before" => "fxfield",
                _ => "fxarena",
            }
            .into(),
            camera: lens(&doc),
            doc,
            roster,
            run,
            selected: 0,
            t: 0,
            playing: false,
            clock: Instant::now(),
            simulation: Default::default(),
            atlas: None,
            large: false,
            tab: 0,
            edit: None,
            undo: vec![],
            redo: vec![],
            eye: 0,
            last_eye: 0,
            spacing: 10,
            project: None,
            workspace: observer::workspace(root),
            top: false,
            runs: 1,
            task: None,
            last: None,
            confirm: None,
            note: "拖动实例调整起点，点曲线定位。可把其他 .scene.json 拖进这里。".into(),
            error: None,
            drag: None,
        })
    }
    #[cfg(test)]
    pub(super) fn movie(&mut self, t: Option<u32>) -> u32 {
        if let Some(t) = t {
            self.t = t.min(self.run.duration - 1);
        }
        self.run.duration
    }
    #[cfg(test)]
    pub(super) fn demo(&mut self, t: u32, large: bool) -> Result<()> {
        self.large = large;
        self.doc.mode = match std::env::var("MCFX_DEMO").as_deref() {
            Ok("full") => Mode::Full,
            Ok("static") => Mode::Static,
            _ => Mode::Dynamic,
        };
        self.eye = if self.doc.id == "eclipse" { 1 } else { 0 };
        self.tab = if std::env::var("MCFX_TAB").as_deref() == Ok("budget") {
            1
        } else {
            0
        };
        self.rebuild()?;
        self.t = t.min(self.run.duration - 1);
        Ok(())
    }
    fn rebuild(&mut self) -> Result<()> {
        let eye = match self.eye {
            1 => Some([0., 4., 16.]),
            2 => Some([0., 18., 0.]),
            3 => Some([0., 1.6, 32.]),
            _ => None,
        };
        self.run = self.doc.simulate(&self.roster, eye)?;
        self.compiled = self.doc.clone();
        self.selected = self.selected.min(self.doc.casts.len() - 1);
        self.t = self.t.min(self.run.rows.len() as u32 - 1);
        self.simulation = Simulation::default();
        self.last_eye = self.eye;
        Ok(())
    }
    fn commit(&mut self) {
        if let Some((old, _)) = self.edit.take() {
            match self.rebuild() {
                Ok(()) => {
                    if old != self.doc {
                        self.undo.push(old);
                        if self.undo.len() > 60 {
                            self.undo.remove(0);
                        }
                        self.redo.clear();
                    }
                    self.error = None;
                }
                Err(e) => {
                    self.doc = old;
                    self.eye = self.last_eye;
                    self.error = Some(format!("{e:#}"));
                }
            }
            self.selected = self.selected.min(self.doc.casts.len() - 1);
        }
    }
    fn history(&mut self, back: bool) {
        self.commit();
        if let Some(next) = if back {
            self.undo.pop()
        } else {
            self.redo.pop()
        } {
            let old = std::mem::replace(&mut self.doc, next);
            if let Err(e) = self.rebuild() {
                self.doc = old;
                self.error = Some(e.to_string());
                return;
            }
            if back {
                self.redo.push(old);
            } else {
                self.undo.push(old);
            }
            self.playing = false;
        }
    }
    fn save(&mut self, root: &Path) -> bool {
        self.commit();
        match snapshot(&self.doc, &self.roster, root) {
            Ok(dir) => {
                self.saved = self.doc.clone();
                self.note = format!("已另存战斗及引用副本   {}", dir.display());
                self.last = Some(dir);
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                false
            }
        }
    }
    fn drop_scene(&mut self, path: &Path) -> Result<()> {
        ensure!(
            path.to_string_lossy().ends_with(".scene.json") && fs::metadata(path)?.len() <= 262144,
            "请拖入 .scene.json 添加实例，战斗文档请从首页打开"
        );
        let doc = Scene::parse(&fs::read(path)?)?;
        let dir = path.parent().context("缺少场景目录")?;
        let lib = if dir.ends_with("content/mcfx-scenes") {
            Project::open(dir.parent().and_then(Path::parent).context("缺少工程")?)?
                .scene_library(&doc)?
        } else {
            doc.load(|key| Source::read(dir, key))?
        };
        if let Some((d, l)) = self.roster.get(&doc.id) {
            ensure!(
                *d == doc && d.dependencies(l) == doc.dependencies(&lib),
                "同 ID 场景已在使用，内容不同"
            );
        }
        self.source = doc.id.clone();
        self.roster.insert(doc.id.clone(), (doc, lib));
        self.add()
    }
    fn add(&mut self) -> Result<()> {
        ensure!(self.doc.casts.len() < 32, "最多 32 个实例");
        if !self.roster.contains_key(&self.source) {
            let p = self.project.as_ref().context("请先拖入场景文件")?;
            let doc = Scene::parse(&p.read_scene(&self.source)?)?;
            let lib = p.scene_library(&doc)?;
            self.roster.insert(self.source.clone(), (doc, lib));
        }
        self.selected = self.doc.casts.len();
        self.doc.casts.push(Cast {
            scene: self.source.clone(),
            label: self.roster[&self.source].0.label.clone(),
            start: self.t,
            ..Default::default()
        });
        Ok(())
    }
    fn preset(&mut self, n: usize, random: bool) {
        let source = self.doc.casts[self.selected].clone();
        self.doc.casts = (0..n)
            .map(|i| {
                let mut c = source.clone();
                let phi = i as f64 * std::f64::consts::TAU / n as f64;
                c.start = if random {
                    ((i * 337 + 13) * (i + 29) % 91) as u32
                } else {
                    self.spacing * i as u32
                };
                c.static_delay = 0;
                if n > 1 {
                    c.offset = [8. * phi.cos(), 0., 8. * phi.sin()];
                }
                c
            })
            .collect();
        self.selected = 0;
        self.t = 0;
    }

    fn export(&mut self, root: &Path, capture: bool) {
        if let Err(e) = recovery::reserve(root, if capture { 192 } else { 64 }) {
            self.error = Some(e.to_string());
            return;
        }
        if self.task.is_some() {
            return;
        }
        self.commit();
        let b = self.doc.clone();
        let roster = self.roster.clone();
        let ns = self.namespace.clone();
        let end = self.run.duration;
        let mut shots = vec![
            0,
            end / 4,
            end / 2,
            self.t.min(end - 1),
            end * 3 / 4,
            end - 1,
            end + 99,
        ];
        for c in &b.casts {
            if let Some(a) = &c.anchor {
                for at in [a.bind.lock, a.impact.as_ref().map(|h| h.tick)]
                    .into_iter()
                    .flatten()
                {
                    let t = c.begin(b.mode) + at;
                    if !shots.contains(&t) && shots.len() < 32 {
                        shots.push(t);
                    }
                }
            }
        }
        shots.sort_unstable();
        shots.dedup();
        let req = Request {
            workspace: self.workspace.trim().into(),
            views: if self.top {
                vec!["wide".into(), "top".into()]
            } else {
                vec!["wide".into()]
            },
            runs: self.runs,
            aim: if b.casts.iter().any(|c| c.anchor.is_some()) {
                0.5
            } else if b.id == "eclipse" {
                3.2
            } else if b.id == "training" || b.id.starts_with("field16") || b.id.ends_with("_test") {
                0.3
            } else if b.id == "landing" {
                0.35
            } else {
                3.2
            },
            shots,
        };
        let root = root.to_owned();
        self.playing = false;
        self.error = None;
        self.note = if capture {
            "正在采集所选版本，保持 Observer 窗口可见"
        } else {
            "正在导出三份独立数据包"
        }
        .into();
        let (tx, rx) = mpsc::channel();
        self.task = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                ensure!(!capture || end <= 2300, "实测最多 2300 t，另留 100 t 余辉");
                let dir = snapshot(&b, &roster, &root)?;
                for mode in Mode::ALL {
                    if capture && mode != b.mode {
                        continue;
                    }
                    let mut version = b.clone();
                    version.mode = mode;
                    let path = dir.join(format!("{}-{}-1.21.8.zip", b.id, mode.key()));
                    let pack = version.compile(&roster, &ns)?;
                    pack.write_zip(&path, false)?;
                    pack.write_zip(&path, true)?;
                    fs::write(
                        dir.join(format!("{}.json", mode.key())),
                        serde_json::to_vec_pretty(&pack.stats)?,
                    )?;
                    if capture {
                        let out = dir.join("profile.zip");
                        let profile = req.capture(&[path], &out)?;
                        return Ok((out, metrics(&profile)));
                    }
                }
                Ok((
                    dir,
                    format!("三版已导出并校验。只启用一份，使用 /function {ns}:spawn"),
                ))
            })();
            let _ = tx.send(result);
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.task {
            match rx.try_recv() {
                Ok(Ok((path, msg))) => {
                    self.task = None;
                    self.note = msg;
                    self.last = Some(path);
                    self.error = None;
                }
                Ok(Err(e)) => {
                    self.task = None;
                    self.error = Some(format!("{e:#}"));
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(90))
                }
                Err(_) => {
                    self.task = None;
                    self.error = Some("后台任务中断".into());
                }
            }
        }
    }
    fn controls(&mut self, ui: &mut Ui, root: &Path) {
        let i = self.selected;
        ui.horizontal(|ui| {
            for (j, title) in ["实例", "调度", "实测与导出"].iter().enumerate() {
                ui.selectable_value(&mut self.tab, j as u8, *title);
            }
        });
        ui.separator();
        ui.add_space(5.);
        if self.tab == 2 {
            section(ui, "游戏数据包");
            ui.label("命名空间   ·   最长 9 位");
            ui.text_edit_singleline(&mut self.namespace);
            ui.add_enabled_ui(self.task.is_none(), |ui| {
                if panels::large(ui, "导出三版 ZIP", true) {
                    self.export(root, false);
                }
            });
            let cmd = format!("/function {}:spawn", self.namespace);
            ui.monospace(&cmd);
            if ui.button("复制播放命令").clicked() {
                ui.ctx().copy_text(cmd);
            }
            if let Some(c) = self.doc.casts.get(self.selected)
                && c.anchor.is_some()
            {
                let ns = &self.namespace;
                let live = format!(
                    "/execute as @s at @s run function {ns}:live/{}",
                    self.selected + 1
                );
                if ui
                    .button(format!("复制实战施放 · 实例 {}", self.selected + 1))
                    .on_hover_text(&live)
                    .clicked()
                {
                    ui.ctx().copy_text(live);
                }
                ui.colored_label(DIM, format!("选敌用 {ns}.target，判定用 {ns}.hurt。"));
            }
            ui.colored_label(DIM, "每个世界启用其中一版。导出会附上战斗与源文件副本。");
            ui.separator();
            section(ui, "Observer   ·   并发实测");
            ui.label("可信的 WSL 工作区");
            ui.text_edit_singleline(&mut self.workspace);
            ui.checkbox(&mut self.top, "广角之外再测俯视");
            ui.horizontal(|ui| {
                ui.label("额外实时轮数");
                ui.add(DragValue::new(&mut self.runs).range(0..=5));
            });
            ui.add_enabled_ui(self.task.is_none(), |ui| {
                if panels::large(ui, &format!("采集{}", self.doc.mode.label()), false) {
                    self.export(root, true);
                }
            });
            ui.colored_label(DIM, "零轮只采集逐刻队列。可拖入 profile.zip 查看实测摘要。");
            if let Some(p) = &self.last {
                ui.separator();
                if p.extension().is_some_and(|e| e == "zip") && self.task.is_none() {
                    for line in self.note.lines() {
                        let shade = if line.contains("触及容量") {
                            AMBER
                        } else {
                            PAPER
                        };
                        ui.colored_label(shade, line);
                    }
                    ui.separator();
                }
                ui.label(p.display().to_string());
                if ui.button("复制路径").clicked() {
                    ui.ctx().copy_text(p.display().to_string());
                }
            }
            return;
        }
        if self.tab == 1 {
            if self.doc.mode == Mode::Dynamic {
                ui.label(format!(
                    "预算停发  {} 次   ·   距离剔除  {} 次",
                    self.run.summary["missed_frames"],
                    self.run
                        .rows
                        .iter()
                        .map(|row| row.culled.len())
                        .sum::<usize>()
                ));
                if let Some((t, k)) = self.run.first_failure {
                    ui.colored_label(AMBER, format!("保障不足  ·  第 {k} 区  {t} t"));
                    if ui.button("定位并调整实例").clicked() {
                        self.selected = k - 1;
                        self.t = t as u32;
                        self.tab = 0;
                        self.playing = false;
                    }
                }
            }
            section(ui, "共享预算   ·   动态版生效");
            ui.label("按优先级先分轮廓，余量补细节。");
            for (title, v, max) in [
                ("命令上限 / t", &mut self.doc.commands, 16384),
                ("请求上限 / t", &mut self.doc.requested, 1_000_000),
                ("每刻恢复请求", &mut self.doc.sustain, 1_000_000),
            ] {
                ui.horizontal(|ui| {
                    ui.label(title);
                    ui.add(DragValue::new(v).range(1..=max));
                });
            }
            self.doc.sustain = self.doc.sustain.min(self.doc.requested);
            ui.colored_label(DIM, "连续发射时按恢复量补充额度，最多存一刻请求上限。");
            ui.separator();
            let mut enabled = self.doc.distances.is_some();
            if ui.checkbox(&mut enabled, "按最近玩家距离降档").changed() {
                self.doc.distances = enabled.then_some([20, 28, 40]);
            }
            if let Some(d) = &mut self.doc.distances {
                ui.horizontal(|ui| {
                    for (v, name) in d.iter_mut().zip(["全", "中", "远"]) {
                        ui.label(name);
                        ui.add(DragValue::new(v).range(1..=512));
                    }
                });
                ui.colored_label(DIM, "超过远距停发。回调与时间照常推进。");
            }
            ui.horizontal_wrapped(|ui| {
                for (j, title) in ["近景", "广角", "俯视", "32 格"].iter().enumerate() {
                    ui.selectable_value(&mut self.eye, j, *title);
                }
            });
            ui.separator();
            section(ui, "并发预设   ·   复制所选实例");
            ui.horizontal(|ui| {
                ui.label("启动间隔");
                ui.add(
                    DragValue::new(&mut self.spacing)
                        .range(0..=240)
                        .suffix(" t"),
                );
            });
            ui.horizontal_wrapped(|ui| {
                for n in [1, 2, 4, 8, 16] {
                    if ui.button(format!("{n} 个")).clicked() {
                        self.preset(n, false);
                    }
                }
                if ui
                    .button("随机间隔")
                    .on_hover_text("8 个实例，固定种子以供复测")
                    .clicked()
                {
                    self.preset(8, true);
                }
                if ui.button("同时启动").clicked() {
                    for c in &mut self.doc.casts {
                        c.start = 0;
                        c.static_delay = 0;
                    }
                }
            });
            ui.colored_label(DIM, "预设会替换现有编排，可撤销。");
            ui.separator();
            section(ui, "整场预计峰值");
            let s = &self.run.summary;
            ui.label(format!(
                "同场 {} 个    ·    命令 {} / t",
                s["peak_instances"], s["peak_sites"]
            ));
            ui.label(format!(
                "单层 {}    ·    超线 {} t",
                s["peak_per_queue"], s["over_ticks"]
            ));
            ui.colored_label(DIM, format!("保守上界 {} 颗", s["queue_upper"]));
            return;
        }
        section(
            ui,
            &format!("实例 {:02}   /   {}", i + 1, self.doc.casts.len()),
        );
        let c = &mut self.doc.casts[i];
        ui.text_edit_singleline(&mut c.label);
        let scene = &self.roster[&c.scene].0;
        ui.colored_label(DIM, format!("{}    ·    {}", scene.label, c.scene));
        if !scene.runtime.demos.is_empty() {
            egui::ComboBox::from_id_salt("battle-demo")
                .selected_text(c.demo.as_deref().unwrap_or("默认路线"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut c.demo, None, "默认路线");
                    for d in &scene.runtime.demos {
                        ui.selectable_value(&mut c.demo, Some(d.id.clone()), &d.label);
                    }
                });
        }
        ui.horizontal(|ui| {
            ui.label("起点");
            ui.add(DragValue::new(&mut c.start).range(0..=4095).suffix(" t"));
            ui.label("倍率");
            ui.add(DragValue::new(&mut c.scale).speed(0.02).range(0.05..=10.));
        });
        ui.horizontal(|ui| {
            for (x, k) in c.offset.iter_mut().zip(["X", "Y", "Z"]) {
                ui.label(k);
                ui.add(DragValue::new(x).speed(0.1).range(-512.0..=512.0));
            }
        });
        ui.add_space(5.);
        ui.horizontal(|ui| {
            ui.label("关键轮廓保底");
            ui.add(
                DragValue::new(&mut c.min_points)
                    .range(0..=64)
                    .suffix(" 点"),
            );
            if ui.button("启用 6 点").clicked() {
                c.min_points = 6;
            }
        });
        ui.colored_label(
            DIM,
            "动态版每个发射层优先保留这些点，0 关闭。距离剔除仍生效。",
        );
        let len = self.run.length(i.min(self.run.rows[0].tiers.len() - 1));
        ui.collapsing("空间锚定与目标", |ui| {
            if let Some(a) = &mut c.anchor {
                let end = a.impact.as_ref().map_or(len - 1, |h| h.tick);
                desk::binding_ui(ui, &mut a.bind, end, a.link);
                if let Some(h) = &a.impact {
                    ui.colored_label(DIM, format!("判定 {} t · 尺寸随倍率缩放", h.tick));
                }
                if !a.link && a.impact.is_none() && ui.button("改为固定位置").clicked() {
                    c.anchor = None;
                }
            } else if ui.button("跟随施法者").clicked() {
                c.anchor = Some(mcfx::anchor::Anchor {
                    bind: mcfx::anchor::Binding {
                        lock: None,
                        ..Default::default()
                    },
                    impact: None,
                    link: false,
                });
            }
        });
        ui.label("动态优先级");
        ui.horizontal(|ui| {
            for p in [
                Priority::Decorative,
                Priority::Normal,
                Priority::Important,
                Priority::Core,
            ] {
                ui.selectable_value(&mut c.priority, p, p.label());
            }
        });
        let mut focus = c.focus.is_some();
        if ui.checkbox(&mut focus, "关键时段优先补充细节").changed() {
            c.focus =
                focus.then_some([0, self.run.length(i.min(self.run.rows[0].tiers.len() - 1))]);
        }
        if let Some([a, b]) = &mut c.focus {
            ui.horizontal(|ui| {
                ui.label("实例本地");
                ui.add(DragValue::new(a).range(0..=4095));
                ui.label("至");
                ui.add(DragValue::new(b).range(1..=4096).suffix(" t"));
            });
        }
        ui.horizontal(|ui| {
            ui.label("静态档");
            egui::ComboBox::from_id_salt("fixed-q")
                .width(63.)
                .selected_text(LEVELS[c.static_tier as usize])
                .show_ui(ui, |ui| {
                    for q in 1..=4 {
                        ui.selectable_value(&mut c.static_tier, q, LEVELS[q as usize]);
                    }
                });
            ui.label("延后");
            ui.add(
                DragValue::new(&mut c.static_delay)
                    .range(0..=4095)
                    .suffix(" t"),
            );
        });
        ui.horizontal(|ui| {
            if ui.button("复制").clicked() && self.doc.casts.len() < 32 {
                let mut copy = self.doc.casts[i].clone();
                copy.start += self.spacing;
                self.doc.casts.push(copy);
                self.selected = self.doc.casts.len() - 1;
            }
            if ui
                .add_enabled(self.doc.casts.len() > 1, Button::new("删除"))
                .clicked()
            {
                self.doc.casts.remove(i);
                self.selected = i.min(self.doc.casts.len() - 1);
            }
        });
        ui.separator();
        section(ui, "从场景库添加");
        ui.horizontal(|ui| {
            let mut keys = self
                .roster
                .keys()
                .collect::<std::collections::BTreeSet<_>>();
            if let Some(p) = &self.project {
                keys.extend(&p.scenes);
            }
            egui::ComboBox::from_id_salt("battle-add")
                .width(146.)
                .selected_text(&self.source)
                .show_ui(ui, |ui| {
                    for key in keys {
                        ui.selectable_value(&mut self.source, key.clone(), key);
                    }
                });
            if ui.button("在此添加").clicked()
                && let Err(e) = self.add()
            {
                self.error = Some(e.to_string());
            }
        });
        ui.colored_label(
            DIM,
            "也可拖入 .scene.json。战斗使用场景快照，保存时另存一份。",
        );
    }
    fn timeline(&mut self, ui: &mut Ui) {
        let row = &self.run.rows[self.t as usize];
        let width = ui.available_width();
        let length = self.run.rows.len() as f32;
        let gutter = if width >= 700. { 173. } else { 110. };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, format!("{} 个实例", row.active));
            ui.label(format!("发射 {} / {} 条", row.commands, row.demand));
            ui.colored_label(AMBER, format!("单层预计 {} 颗", row.queue));
            if !row.callbacks.is_empty() {
                let locked = row.anchors.iter().filter(|s| s.sample.locked).count();
                let hits = row.anchors.iter().filter(|s| s.hit == Some(true)).count();
                let dodges = row.anchors.iter().filter(|s| s.hit == Some(false)).count();
                if !row.anchors.is_empty() && row.callbacks.len() > 3 {
                    ui.label(format!("已锁定 {locked}   命中 {hits}   躲开 {dodges}"))
                        .on_hover_text(row.callbacks.join("\n"));
                } else {
                    ui.label(row.callbacks.join("   "));
                }
            }
        });
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 76.), Sense::click_and_drag());
        let plot = Rect::from_min_max(
            pos2(rect.left() + gutter, rect.top() + 5.),
            rect.right_bottom() - vec2(4., 16.),
        );
        let x = |t: u32| plot.left() + plot.width() * t as f32 / length;
        let playhead = x(self.t);
        let top = ui.painter_at(rect);
        let text = |p: Pos2, s: &str, c| {
            top.text(p, Align2::LEFT_CENTER, s, FontId::proportional(12.), c);
        };
        text(rect.left_top() + vec2(6., 16.), "存活需求", AMBER);
        text(
            rect.left_top() + vec2(6., 37.),
            "容量 16,384",
            Color32::LIGHT_RED,
        );
        let peak = self.run.summary["peak_per_queue"]
            .as_u64()
            .unwrap_or(0)
            .max(19000);
        let y = |q: u64| plot.bottom() - q as f32 / peak as f32 * plot.height();
        top.rect_filled(plot, 2., DEEP);
        top.line_segment(
            [pos2(plot.left(), y(16384)), pos2(plot.right(), y(16384))],
            (1., Color32::LIGHT_RED),
        );
        let mut prev = plot.left_bottom();
        for (t, r) in self.run.rows.iter().enumerate() {
            let p = pos2(x(t as u32), y(r.queue));
            top.line_segment(
                [prev, p],
                (
                    1.4,
                    if r.queue > 16384 {
                        Color32::LIGHT_RED
                    } else {
                        AMBER
                    },
                ),
            );
            if !r.callbacks.is_empty() {
                top.circle_filled(pos2(p.x, plot.bottom() - 2.), 2.5, MINT);
            }
            prev = p;
        }
        for i in 0..5 {
            let t = (length as u32 * i / 5).min(length as u32 - 1);
            text(pos2(x(t), rect.bottom() - 7.), &format!("{t} t"), DIM);
        }
        top.line_segment(
            [pos2(playhead, plot.top()), pos2(playhead, plot.bottom())],
            (1.5, PAPER),
        );
        if (resp.dragged() || resp.clicked())
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.t = (((p.x - plot.left()) / plot.width()) * length).clamp(0., length - 1.) as u32;
            self.playing = false;
        }
        ScrollArea::vertical()
            .id_salt("casts")
            .max_height(160.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                for (i, c) in self.doc.casts.iter_mut().enumerate() {
                    let (r, res) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 25.),
                        Sense::click_and_drag(),
                    );
                    let paint = ui.painter_at(r);
                    let tier = self.run.rows[self.t as usize]
                        .tiers
                        .get(i)
                        .copied()
                        .flatten();
                    let color = hue(i);
                    if self.selected == i {
                        paint.rect_filled(r, 3., Color32::from_rgb(35, 54, 72));
                    }
                    let label = if c.label.is_empty() {
                        &c.scene
                    } else {
                        &c.label
                    };
                    paint
                        .with_clip_rect(
                            r.intersect(Rect::from_min_size(r.min, vec2(gutter - 45., 25.))),
                        )
                        .text(
                            r.left_center() + vec2(5., 0.),
                            Align2::LEFT_CENTER,
                            format!("{:02}  {label}", i + 1),
                            FontId::proportional(13.),
                            color,
                        );
                    paint.text(
                        r.left_center() + vec2(gutter - 42., 0.),
                        Align2::LEFT_CENTER,
                        tier.map_or("—", |n| LEVELS[n as usize]),
                        FontId::proportional(12.),
                        PAPER,
                    );
                    let t0 = c.begin(self.doc.mode);
                    if i < self.run.rows[0].tiers.len() {
                        let w = self.run.length(i);
                        let bar = Rect::from_min_max(
                            pos2(x(t0), r.top() + 2.),
                            pos2(x(t0 + w), r.bottom() - 2.),
                        );
                        paint.rect_filled(bar, 3., color.gamma_multiply(0.3));
                        for (k, s) in self.run.rows.iter().enumerate() {
                            if let Some(q) = s.tiers[i] {
                                let bottom = r.bottom() - 2.;
                                let center = x(k as u32);
                                paint.line_segment(
                                    [
                                        pos2(center, bottom),
                                        pos2(center, bottom - 2. - 3.5 * q as f32),
                                    ],
                                    (1., if q == 0 { Color32::LIGHT_RED } else { color }),
                                );
                            }
                        }
                        if let Some([a, b]) = c.focus {
                            paint.line_segment(
                                [pos2(x(t0 + a), r.top() + 2.), pos2(x(t0 + b), r.top() + 2.)],
                                (2., AMBER),
                            );
                        }
                        if res.drag_started()
                            && let Some(p) = res.interact_pointer_pos()
                            && p.x >= plot.left()
                        {
                            self.drag = Some((i, c.start));
                            self.selected = i;
                            self.playing = false;
                        }
                        if res.dragged()
                            && let Some((id, start)) = self.drag
                            && id == i
                        {
                            c.start = (start as f32 + res.drag_delta().x / plot.width() * length)
                                .round()
                                .clamp(0., 4096. - w as f32)
                                as u32;
                        }
                        if res.drag_stopped() {
                            self.drag = None;
                        }
                    }
                    if res.clicked() {
                        self.selected = i;
                    }
                    paint.line_segment(
                        [pos2(playhead, r.top()), pos2(playhead, r.bottom())],
                        (1., PAPER),
                    );
                }
            });
    }
    fn play(&mut self) {
        if !self.playing && self.t + 1 >= self.run.rows.len() as u32 {
            self.t = 0;
        }
        self.playing = !self.playing;
        self.clock = Instant::now();
    }
    fn draw_main(&mut self, ctx: &egui::Context, invert: bool, root: &Path) -> bool {
        let mut leave = false;
        egui::TopBottomPanel::top("battle-head")
            .frame(Frame::NONE.fill(BG).inner_margin(12.))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.large {
                        if accent(ui, "返回编辑   Esc") {
                            self.large = false;
                        }
                    } else if ui.button("‹  返回").clicked() {
                        leave = true;
                    }
                    ui.label(
                        RichText::new(self.doc.label.replace('Ⅱ', "II"))
                            .strong()
                            .size(19.),
                    );
                    ui.separator();
                    for mode in Mode::ALL {
                        ui.selectable_value(&mut self.doc.mode, mode, mode.label());
                    }
                    if !self.large {
                        ui.separator();
                        if ui.button("渲染 F6").clicked() {
                            self.large = true;
                        }
                        if ui.button("复位视角").clicked() {
                            self.camera = lens(&self.doc);
                        }
                        if ui.button("保存副本").clicked() {
                            self.save(root);
                        }
                        if accent(ui, "导出 / 实测") {
                            self.tab = 2;
                        }
                    }
                });
            });
        egui::TopBottomPanel::bottom("battle-info")
            .exact_height(30.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.colored_label(
                        MINT,
                        if self.saved == self.doc {
                            "战斗模拟"
                        } else {
                            "战斗模拟  *"
                        },
                    );
                    ui.separator();
                    if self.task.is_some() || self.edit.is_some() {
                        ui.spinner();
                    }
                    let msg = self.error.as_ref().unwrap_or(&self.note);
                    ui.add(
                        egui::Label::new(RichText::new(msg).color(if self.error.is_some() {
                            Color32::LIGHT_RED
                        } else {
                            DIM
                        }))
                        .truncate(),
                    )
                    .on_hover_text(msg);
                });
            });
        if !self.large {
            egui::SidePanel::right("battle-tools")
                .exact_width(316.)
                .resizable(false)
                .frame(Frame::NONE.fill(BG).inner_margin(14.))
                .show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        ui.set_min_width(ui.available_width().max(1.));
                        self.controls(ui, root);
                    });
                });
        }
        egui::TopBottomPanel::bottom("battle-timeline")
            .frame(Frame::NONE.fill(BG).inner_margin(10.))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if accent(ui, if self.playing { "暂停" } else { "播放" }) {
                        self.play();
                    }
                    if ui.button("重播").clicked() {
                        self.t = 0;
                        self.playing = false;
                        self.play();
                    }
                    ui.add(
                        DragValue::new(&mut self.t)
                            .range(0..=self.run.rows.len() as u32 - 1)
                            .suffix(" t"),
                    );
                    ui.label(format!(
                        "{:.2} 秒  /  {:.2} 秒",
                        self.t as f32 / 20.,
                        self.run.duration as f32 / 20.
                    ));
                    if self.large {
                        ui.spacing_mut().slider_width = (ui.available_width() - 22.).max(100.);
                        if ui
                            .add(
                                egui::Slider::new(&mut self.t, 0..=self.run.rows.len() as u32 - 1)
                                    .show_value(false),
                            )
                            .changed()
                        {
                            self.playing = false;
                        }
                    } else {
                        ui.colored_label(DIM, "柱高表示画质   ·   金线为优先时段");
                    }
                });
                if !self.large {
                    self.timeline(ui);
                }
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP))
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                self.camera.navigate(&response, invert);
                let current = &self.compiled;
                if current.casts.len() == self.run.rows[0].tiers.len()
                    && let Err(e) = self
                        .simulation
                        .battle(current, &self.roster, &self.run, self.t)
                {
                    self.error = Some(e.to_string());
                }
                let atlas = self.atlas.get_or_insert_with(|| Atlas::upload(ctx, None));
                self.simulation.paint(ui, rect, self.camera, atlas);
                if !self.large {
                    for (i, c) in current.casts.iter().enumerate() {
                        if c.anchor.is_some()
                            && let Some(t) = self.t.checked_sub(c.begin(current.mode))
                            && t < self.run.length(i)
                        {
                            desk::overlay(&ui.painter_at(rect), self.camera, rect, c, t, false);
                        }
                    }
                }
                let label = if self.simulation.limited {
                    "预览达到容量"
                } else {
                    "联合预览"
                };
                ui.painter_at(rect).text(
                    rect.left_top() + vec2(12., 12.),
                    Align2::LEFT_TOP,
                    format!("{label}    /    {} 颗", self.simulation.count()),
                    FontId::proportional(14.),
                    MINT,
                );
            });
        leave
    }
    pub(super) fn draw(&mut self, ctx: &egui::Context, invert: bool, root: &Path) -> Option<bool> {
        self.poll(ctx);
        let closing = ctx.input(|i| i.viewport().close_requested());
        if closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.confirm.is_none() && !ctx.wants_keyboard_input() {
            let key = |k| ctx.input(|i| i.key_pressed(k));
            use egui::Key;
            if key(Key::Space) {
                self.play();
            }
            if key(Key::F6) || (self.large && key(Key::Escape)) {
                self.large = !self.large;
            }
            if key(Key::ArrowLeft) {
                self.playing = false;
                self.t = self.t.saturating_sub(1);
            }
            if key(Key::ArrowRight) {
                self.playing = false;
                self.t = (self.t + 1).min(self.run.rows.len() as u32 - 1);
            }
            if ctx.input(|i| i.modifiers.command) {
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
        let before = self.doc.clone();
        if self.confirm.is_none() {
            if ctx.input(|i| i.key_pressed(egui::Key::Delete))
                && !ctx.wants_keyboard_input()
                && self.doc.casts.len() > 1
            {
                self.doc.casts.remove(self.selected);
                self.selected = self.selected.min(self.doc.casts.len() - 1);
            }
            if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                if p.extension().is_some_and(|e| e == "zip") {
                    match Profile::open(&p) {
                        Ok(profile) => {
                            self.note = metrics(&profile);
                            self.tab = 2;
                            self.last = Some(p);
                            self.error = None;
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                } else if let Err(e) = self.drop_scene(&p) {
                    self.error = Some(e.to_string());
                }
            }
        }
        if self.playing {
            let dt = (self.clock.elapsed().as_millis() / 50) as u32;
            self.clock += Duration::from_millis(dt as u64 * 50);
            self.t = (self.t + dt).min(self.run.rows.len() as u32 - 1);
            self.playing = self.t + 1 < self.run.rows.len() as u32;
            ctx.request_repaint_after(Duration::from_millis(12));
        }
        let leave = self.draw_main(ctx, invert, root);
        if before != self.doc || self.eye != self.last_eye {
            self.edit.get_or_insert((before, Instant::now())).1 = Instant::now();
            self.playing = false;
        }
        if let Some((_, time)) = &self.edit {
            if !ctx.input(|i| i.pointer.primary_down()) || time.elapsed().as_secs_f32() > 0.4 {
                self.commit();
            }
            ctx.request_repaint();
        }
        if leave || closing {
            self.playing = false;
            if self.task.is_some() {
                self.error = Some("请等待导出或采集完成".into());
            } else if self.doc != self.saved {
                self.confirm = Some(closing);
            } else {
                return Some(closing);
            }
        }
        if let Some(exit) = self.confirm {
            let mut done = false;
            let response = egui::Modal::new("battle-guard".into()).show(ctx, |ui| {
                ui.heading("保存战斗编排的修改？");
                if let Some(e) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, e);
                }
                ui.horizontal(|ui| {
                    if accent(ui, "保存副本并继续") {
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
                return Some(exit);
            }
            if response.should_close() {
                self.confirm = None;
            }
        }
        None
    }
}

pub(super) fn metrics(profile: &Profile) -> String {
    profile
        .report
        .rows
        .iter()
        .map(row_metrics)
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn row_metrics(r: &mcfx::observer::Row) -> String {
    let view = mcfx::observer::VIEWS
        .iter()
        .find(|(id, _)| *id == r.view)
        .map(|(_, name)| *name)
        .unwrap_or(&r.view);
    let mut lines = vec![format!("{}  ·  {view}", r.id)];
    if let Some(b) = &r.battle {
        let mode = Mode::ALL
            .into_iter()
            .find(|m| m.key() == b.mode)
            .map(|m| m.label())
            .unwrap_or(&b.mode);
        let (mode, counter) = if b.skill {
            ("技能", "接触事件")
        } else if b.flight {
            ("飞行物", "事件")
        } else {
            (mode, "回调")
        };
        lines.push(format!(
            "{mode}  ·  并发 {}  ·  完成 {}  ·  {counter} {}",
            b.max, b.done, b.events
        ));
        if b.skill {
            lines.push(format!(
                "发射 {}  ·  区域 {}  ·  回调节点 {}  ·  打断 {}",
                b.shots.unwrap_or(0),
                b.zones.unwrap_or(0),
                b.hooks.unwrap_or(0),
                b.cut.unwrap_or(0)
            ));
        }
        if b.flight {
            lines.push(format!(
                "命中 {}  ·  撞块 {}  ·  终点 {}  ·  丢失 {}",
                b.hits.unwrap_or(0),
                b.walls.unwrap_or(0),
                b.expired.unwrap_or(0),
                b.lost.unwrap_or(0)
            ));
            lines.push(format!(
                "分段 {}  ·  查块 {}  ·  候选 {}",
                b.probes.unwrap_or(0),
                b.blocktest.unwrap_or(0),
                b.candidates.unwrap_or(0)
            ));
            lines.push(format!(
                "函数行估算 {}  ·  峰值 {}/t",
                b.work.unwrap_or(0),
                b.peakops.unwrap_or(0)
            ));
            lines.push(format!(
                "选择器 {}  ·  标记采样峰值 {}  ·  舍弃 {} 点",
                b.scans.unwrap_or(0),
                b.objects.unwrap_or(0),
                b.dropped.unwrap_or(0)
            ));
        }
        if b.chain {
            lines.push(format!(
                "子效果 {}/{} 完成  ·  在途峰值 {}  ·  新建峰值 {}/t",
                b.ended.unwrap_or(0),
                b.children.unwrap_or(0),
                b.chpeak.unwrap_or(0),
                b.born.unwrap_or(0)
            ));
            lines.push(format!(
                "拦截 {}  ·  概率跳过 {}  ·  子弹碰撞 {}  ·  丢失 {}",
                b.blocked.unwrap_or(0),
                b.skipped.unwrap_or(0),
                b.impacts.unwrap_or(0),
                b.chlost.unwrap_or(0)
            ));
        }
        if let (Some(shown), Some(need), Some(miss), Some(culled)) =
            (b.shown, b.need, b.miss, b.culled)
        {
            lines.push(format!(
                "保障帧  {shown}/{need}  ·  漏发 {miss}  ·  远距剔除 {culled}"
            ));
        }
        if let (Some(l), Some(h), Some(d), Some(m)) = (b.locked, b.hits, b.dodged, b.lost) {
            lines.push(format!("锁定 {l}  ·  命中 {h}  ·  躲开 {d}  ·  丢失 {m}"));
        }
        lines.push(format!("每刻最多 {} 条  ·  累计停发 {} 次", b.peak, b.q0));
    }
    lines.push(format!(
        "逐刻峰值 {}  ·  淘汰 {}",
        r.exact.peak, r.exact.evictions
    ));
    if let Some(p) = &r.perf {
        if let Some(peak) = p.live_peak {
            let warning = if peak >= 16384 && r.exact.layers.len() == 1 {
                "  ·  触及容量"
            } else {
                ""
            };
            lines.push(format!("实时峰值 {peak}{warning}"));
        }
        lines.push(format!("{:.1} FPS  ·  P95 {:.1} ms", p.fps, p.frames.p95));
    }
    if let Some(ms) = r
        .battle_live
        .iter()
        .flat_map(|b| &b.mspt)
        .map(|m| m.mean_ms)
        .reduce(f64::max)
    {
        lines.push(format!("MSPT 采样均值最高 {ms:.1} ms"));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_time_overload_is_not_masked_by_exact_playback() -> Result<()> {
        let row: mcfx::observer::Row = serde_json::from_value(serde_json::json!({
            "view":"wide","key":"A","id":"eclipse",
            "exact":{"peak":9440,"peakTick":88,"packets":177402,"evictions":0,
                "lastAlive":278,"remaining":0,"layers":{"opaque":9440}},
            "perf":{"fps":115.95,"frameMs":{"p95":14.886},"livePeak":16384},
            "battle":{"mode":"dynamic","max":5,"done":5,"events":13,"peak":1636,"q0":0},
            "battleLive":[{"mode":"dynamic","max":5,"done":5,"events":13,"peak":1636,"q0":0,
                "mspt":[{"meanMs":26.6},{"meanMs":3.2}]}]
        }))?;
        let report = row_metrics(&row);
        for text in [
            "动态调度版",
            "逐刻峰值 9440",
            "实时峰值 16384",
            "触及容量",
            "26.6 ms",
        ] {
            assert!(report.contains(text), "{report}");
        }
        if let Some(dir) = std::env::var_os("MCFX_HUNT_STUDY") {
            let report = Profile::open(&PathBuf::from(dir).join("profile.zip"))?;
            let text = metrics(&report);
            assert!(
                text.contains("锁定 6") && text.contains("命中 4") && text.contains("躲开 2"),
                "{text}"
            );
        }
        if let Some(dir) = std::env::var_os("MCFX_PRACTICE_STUDY") {
            for (name, n) in [("field16", 144), ("mixed", 27)] {
                let p = Path::new(&dir).join(name).join("profile.zip");
                let profile = Profile::open(&p)?;
                let text = metrics(&profile);
                assert_eq!(text.matches(&format!("{n}/{n}  ·  漏发 0")).count(), 2);
                if name == "field16" {
                    assert_eq!(text.matches("累计停发 38 次").count(), 2);
                }
            }
        }
        if let Some(dir) = std::env::var_os("MCFX_ECLIPSE_STUDY") {
            for name in ["full", "static", "dynamic", "recheck", "pilot", "landing"] {
                let p = Path::new(&dir).join(name).join("profile.zip");
                let actual = metrics(&Profile::open(&p)?);
                assert!(actual.contains("回调"));
                assert_eq!(actual.contains("实时峰值"), name != "landing");
                assert_eq!(
                    actual.contains("触及容量"),
                    matches!(name, "full" | "dynamic")
                );
            }
        }
        Ok(())
    }
    #[test]
    fn edit_and_snapshot_preserve_current_scene() -> Result<()> {
        let temp = std::env::temp_dir().join(format!(
            "mcfx-arena-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        let mut a = Arena::sample(true, &temp)?;
        let old = a.doc.clone();
        a.spacing = 6;
        a.preset(4, false);
        a.edit = Some((old.clone(), Instant::now()));
        a.commit();
        assert_eq!(a.run.duration, 54);
        a.history(true);
        assert_eq!(a.doc, old);
        a.history(false);
        assert!(a.save(&temp));
        let other = Arena::open(&a.last.unwrap().join("landing.battle.json"), &temp)?;
        assert_eq!(other.run.summary, a.run.summary);
        assert_eq!(other.doc.casts.len(), 4);
        fs::remove_dir_all(temp)?;
        Ok(())
    }
    #[test]
    fn wrong_time_restores_the_previous_compiled_battle() -> Result<()> {
        let mut a = Arena::sample(true, Path::new("."))?;
        let old = a.doc.clone();
        a.doc.casts[0].focus = Some([25, 100]);
        a.edit = Some((old.clone(), Instant::now()));
        a.commit();
        assert_eq!(a.doc, old);
        assert!(a.error.is_some());
        assert_eq!(a.run.duration, 36);
        Ok(())
    }
}
