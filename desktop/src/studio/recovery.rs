//! Recovery lives outside Studio because entering a nested source replaces the
//! editor instance. Preview, command line and test renderers never touch it.
use super::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, thread::JoinHandle};
mod storage;
pub(super) use storage::install_new;
use storage::{Entry, Store};
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub(super) enum Kind {
    Effect,
    Scene,
    Battle,
    Skill,
    Accord,
    Melee,
    Practice,
    Trial,
    Flight,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Page {
    pub title: String,
    pub kind: Kind,
    pub body: String,
    pub sources: BTreeMap<String, (String, Policy)>,
    pub scenes: BTreeMap<String, String>,
    pub tick: u32,
    pub selected: usize,
    pub namespace: String,
    sketch: Option<String>,
    policy: Policy,
}
impl Page {
    pub fn new(kind: Kind, title: &str, doc: &impl Serialize) -> Result<Self> {
        Ok(Self::from_body(kind, title, serde_json::to_string(doc)?))
    }
    fn from_body(kind: Kind, title: &str, body: String) -> Self {
        Self {
            title: title.chars().take(128).collect(),
            kind,
            body,
            sources: BTreeMap::new(),
            scenes: BTreeMap::new(),
            tick: 0,
            selected: 0,
            namespace: String::new(),
            sketch: None,
            policy: Policy::default(),
        }
    }
}
impl Studio {
    fn changed(&self) -> bool {
        self.workflow
            .as_ref()
            .map_or_else(|| self.dirty(), flow::Flow::recoverable_changes)
            || self.parent.as_ref().is_some_and(|p| p.changed())
    }
    fn can_restore(&self) -> bool {
        !self.changed()
            && self.parent.is_none()
            && self.pending.is_none()
            && self.exporting.is_none()
            && !self.editing()
            && !self.confirm_return
            && self.workflow.as_ref().is_none_or(flow::Flow::may_recover)
    }
    fn recovery_pages(&self, pages: &mut Vec<Page>) -> Result<()> {
        if let Some(f) = &self.workflow {
            f.recovery_pages(pages)?;
        } else {
            let title = self.doc["label"]
                .as_str()
                .or_else(|| self.doc["id"].as_str())
                .unwrap_or("图案");
            let mut p = Page::from_body(
                Kind::Effect,
                title,
                String::from_utf8(self.snapshot.clone())?,
            );
            p.policy = self.perf.policy.clone();
            p.tick = self.tick;
            p.selected = self.selected;
            p.namespace = self.namespace.clone();
            if let Some(sketch) = &self.sketch
                && sketch.active()
            {
                p.sketch = Some(serde_json::to_string(sketch)?);
            }
            pages.push(p);
        }
        if let Some(parent) = &self.parent {
            parent.recovery_pages(pages)?;
        }
        Ok(())
    }
    fn recover(&mut self, page: &Page) -> Result<()> {
        ensure!(
            self.can_restore(),
            "请先保存当前作品，结束写入并从子编辑器返回"
        );
        // Validate in an independent editor first. A failed import must not
        // detach the project or clear the open document and its undo stack.
        let mut next = Self::fresh()?;
        next.root.clone_from(&self.root);
        next.invert_x = self.invert_x;
        if page.kind == Kind::Effect {
            next.load_configured(page.body.as_bytes(), page.policy.clone())?;
            if let Some(data) = &page.sketch {
                let draft: sketch::Sketch = serde_json::from_str(data)?;
                ensure!(draft.restorable(), "折线草稿坐标异常");
                next.sketch = Some(draft);
                next.choose_tab(Tab::Draw);
            }
            next.saved.clear();
            next.namespace.clone_from(&page.namespace);
            next.selected = page.selected.min(
                next.doc["emitters"]
                    .as_array()
                    .unwrap()
                    .len()
                    .saturating_sub(1),
            );
            next.seek(
                page.tick
                    .min(next.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
            );
            next.undo.clear();
            next.message = "已恢复独立副本，Ctrl+S 另存。原工程未改动。".into();
        } else {
            next.workflow = Some(flow::Flow::from_recovery(page, &next.root)?);
        }
        next.running = false;
        *self = next;
        Ok(())
    }
}

pub(super) fn reserve(path: &Path, mib: u64) -> Result<()> {
    if let Some(free) = storage::available(path) {
        ensure!(
            free >> 20 >= mib,
            "磁盘空间不足，剩余 {} MiB。请至少预留 {mib} MiB 再试。位置 {}",
            free >> 20,
            path.display()
        );
    }
    Ok(())
}
fn intent() -> egui::Id {
    egui::Id::new("studio.snapshot_history")
}
pub(super) fn button(ui: &mut Ui) {
    if ui
        .button("历史与恢复   F8")
        .on_hover_text("打开本机快照或另存一个恢复点")
        .clicked()
    {
        ui.ctx().data_mut(|d| d.insert_temp(intent(), true));
    }
}

pub(crate) struct Application {
    editor: Studio,
    store: Option<Store>,
    worker: Option<JoinHandle<(Store, Result<()>)>>,
    open: bool,
    entries: Vec<Entry>,
    chosen: Option<(PathBuf, Vec<Page>)>,
    error: Option<String>,
    next: Instant,
    note: String,
}
impl Application {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Result<Self> {
        let editor = Studio::new(cc)?;
        let store = Store::new(storage::home(&editor.root));
        Ok(Self::attach(editor, store))
    }
    fn attach(editor: Studio, store: Store) -> Self {
        let mut app = Self {
            editor,
            store: Some(store),
            worker: None,
            open: false,
            entries: vec![],
            chosen: None,
            error: None,
            next: Instant::now(),
            note: String::new(),
        };
        app.refresh();
        app.open = app.entries.iter().any(|e| e.draft && !e.locked);
        app
    }
    fn refresh(&mut self) {
        if let Some(store) = &self.store {
            match store.list() {
                Ok(rows) => self.entries = rows,
                Err(e) => self.error = Some(format!("无法读取恢复记录  {e:#}")),
            }
        }
    }
    fn poll(&mut self, blocking: bool) {
        if self
            .worker
            .as_ref()
            .is_some_and(|w| blocking || w.is_finished())
        {
            match self.worker.take().unwrap().join() {
                Ok((store, result)) => {
                    self.store = Some(store);
                    match result {
                        Ok(()) => {
                            self.error = None;
                            self.note = "快照已就绪".into();
                        }
                        Err(e) => self.error = Some(format!("快照未写入  {e:#}")),
                    }
                    if self.open {
                        self.refresh();
                    }
                }
                Err(_) => {
                    self.store = Some(Store::new(storage::home(&self.editor.root)));
                    self.error = Some("快照任务中断，原工程未改动".into());
                }
            }
        }
    }
    fn checkpoint(&mut self, manual: bool) -> Result<()> {
        ensure!(self.store.is_some(), "上次写入尚未结束");
        let mut pages = vec![];
        self.editor.recovery_pages(&mut pages)?;
        ensure!(!pages.is_empty(), "请先打开作品");
        let mut store = self.store.take().unwrap();
        self.worker = Some(std::thread::spawn(move || {
            let result = store.write(pages, manual);
            (store, result)
        }));
        self.note = "正在写入…".into();
        Ok(())
    }
    fn maintain(&mut self, ctx: &egui::Context) {
        self.poll(false);
        if self.worker.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
            return;
        }
        if !self.editor.changed() {
            if let Some(store) = &mut self.store
                && store.pending()
                && let Err(e) = store.finish()
            {
                self.error = Some(format!("无法归档恢复记录  {e:#}"));
            }
            self.next = Instant::now() + Duration::from_secs(2);
            return;
        }
        if Instant::now() >= self.next {
            if ctx.input(|i| i.pointer.any_down()) || self.editor.editing() {
                self.next = Instant::now() + Duration::from_millis(500);
            } else {
                if let Err(e) = self.checkpoint(false) {
                    self.error = Some(format!("{e:#}"));
                }
                self.next = Instant::now() + Duration::from_secs(15);
            }
        }
        ctx.request_repaint_after(if self.worker.is_some() {
            Duration::from_millis(120)
        } else {
            self.next.saturating_duration_since(Instant::now())
        });
    }
    fn close(&mut self) {
        self.poll(true);
        if let Some(s) = &mut self.store {
            let _ = s.finish();
        }
    }
    fn show(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.open = false;
        }
        let mut manual = false;
        let mut select = None;
        let mut restore = None;
        let mut archive = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            let room = (ui.available_width() - 818.).max(0.) * 0.5;
            ui.add_space(22.);
            ui.horizontal_top(|ui| {
                ui.add_space(room);
                ui.vertical(|ui| {
                    ui.set_max_width(812.);
                    ui.horizontal(|ui| {
                        ui.heading("历史与恢复");
                        if ui.button("返回   Esc").clicked() {
                            self.open = false;
                        }
                        if ui
                            .add_enabled(self.store.is_some(), Button::new("立即快照"))
                            .clicked()
                        {
                            manual = true;
                        }
                        if ui.button("刷新").clicked() {
                            self.refresh();
                        }
                        ui.colored_label(DIM, &self.note);
                    });
                    ui.add_space(9.);
                    let pending = self.entries.iter().filter(|e| e.draft && !e.locked).count();
                    if pending > 0 {
                        ui.colored_label(
                            Color32::GOLD,
                            format!(
                                "发现 {pending} 份中断的编辑。请选择一份草稿恢复，或将它转为历史。"
                            ),
                        );
                    }
                    ui.label("恢复会打开独立副本，原工程不会被覆盖。快照不替代 Ctrl+S 正式保存。");
                    let total = self.entries.iter().map(|e| e.size).sum::<u64>();
                    ui.colored_label(
                        DIM,
                        format!(
                            "有改动时每 15 秒检查   ·   {} / 16 份   ·   {:.1} / 192 MiB",
                            self.entries.len(),
                            total as f64 / 1048576.
                        ),
                    );
                    if let Some(store) = &self.store {
                        let path = store.dir.display().to_string();
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("复制位置").clicked() {
                                ctx.copy_text(path.clone());
                            }
                            ui.small(path);
                        });
                    }
                    if let Some(err) = &self.error {
                        ui.colored_label(Color32::LIGHT_RED, err);
                    }
                    ui.separator();
                    if let Some((_, pages)) = &self.chosen {
                        let enabled = self.editor.can_restore() && self.store.is_some();
                        if !enabled {
                            ui.colored_label(
                                Color32::GOLD,
                                "请先保存当前作品，待任务完成后返回主编辑器。",
                            );
                        }
                        for (i, page) in pages.iter().enumerate() {
                            if ui
                                .add_enabled(
                                    enabled,
                                    Button::new(format!(
                                        "恢复副本    {}   ·   第 {} 刻",
                                        page.title, page.tick
                                    )),
                                )
                                .clicked()
                            {
                                restore = Some(i);
                            }
                        }
                        ui.separator();
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.entries.is_empty() {
                            ui.label("还没有本机快照。可在编辑作品时按 F8 创建。");
                        }
                        for e in &self.entries {
                            let age = storage::now().saturating_sub(e.created) / 1_000_000_000;
                            let ago = if age < 60 {
                                format!("{age} 秒前")
                            } else if age < 3600 {
                                format!("{} 分钟前", age / 60)
                            } else if age < 86400 {
                                format!("{} 小时前", age / 3600)
                            } else {
                                format!("{} 天前", age / 86400)
                            };
                            ui.push_id(&e.path, |ui| {
                                ui.horizontal(|ui| {
                                    let available = !e.locked && self.store.is_some();
                                    if ui.add_enabled(available, Button::new("查看")).clicked() {
                                        select = Some(e.path.clone());
                                    }
                                    if e.draft && !e.locked {
                                        if ui
                                            .add_enabled(available, Button::new("转历史"))
                                            .on_hover_text("保留这份记录，下次启动不再提示")
                                            .clicked()
                                        {
                                            archive = Some(e.path.clone());
                                        }
                                        ui.colored_label(Color32::GOLD, "中断");
                                    }
                                    ui.colored_label(
                                        DIM,
                                        format!("{ago}    {:.2} MiB", e.size as f64 / 1048576.),
                                    );
                                    ui.add(egui::Label::new(&e.title).truncate())
                                        .on_hover_text(e.path.display().to_string());
                                })
                            });
                        }
                    });
                });
            });
        });
        if manual {
            if let Err(e) = self.checkpoint(true) {
                self.error = Some(format!("{e:#}"));
            }
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if let Some(path) = select
            && let Some(store) = &self.store
        {
            self.chosen = None;
            match store.read(&path) {
                Ok(pages) => {
                    self.chosen = Some((path, pages));
                    self.error = None;
                }
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
        if let Some(i) = restore
            && let Some((path, pages)) = &self.chosen
        {
            match self.editor.recover(&pages[i]) {
                Ok(()) => {
                    if path.extension().is_some_and(|s| s == "draft") {
                        archive = Some(path.clone());
                    }
                    self.open = false;
                    self.next = Instant::now();
                }
                Err(e) => self.error = Some(format!("恢复失败，保留当前作品  {e:#}")),
            }
        }
        if let Some(path) = archive
            && let Some(store) = &self.store
        {
            if let Err(e) = store.archive(&path) {
                self.error = Some(format!("{e:#}"));
            }
            self.chosen = None;
            self.refresh();
        }
    }
}
impl eframe::App for Application {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F8)) {
            self.open = !self.open;
            if self.open {
                self.refresh();
            } else {
                self.chosen = None;
            }
        }
        if self.open {
            self.maintain(ctx);
            self.show(ctx);
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.open = false;
            }
            if !self.open {
                self.chosen = None;
                ctx.request_repaint();
            }
        } else {
            self.editor.draw(ctx);
            self.maintain(ctx);
            if ctx.data_mut(|d| d.remove_temp::<bool>(intent())).is_some() {
                self.open = true;
                self.refresh();
                ctx.request_repaint();
            }
            if let Some(message) = &self.error {
                let mut hide = false;
                egui::Area::new("recovery-error".into())
                    .anchor(egui::Align2::CENTER_BOTTOM, [0., -42.])
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(Color32::LIGHT_RED, message);
                                hide = ui.small_button("知道了").clicked();
                            })
                        });
                    });
                if hide {
                    self.error = None;
                }
            }
        }
    }
    fn on_exit(&mut self) {
        self.close();
    }
}
