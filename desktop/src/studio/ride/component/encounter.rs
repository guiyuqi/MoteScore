//! Visual diagnosis and group motion proposals. A draft never replaces the
//! editor's document/effect until explicitly adopted. In particular changing
//! any input invalidates its preview, even while a background job is running.
use super::*;
use crate::studio::{MAX_DOCUMENT, assembly::hit};
use fx::encounter::{self as solver, Rule, Settings};
use mcfx::effect::Effect;
use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, TryRecvError},
};

pub(super) mod controls;
mod plot;
mod scene;
#[cfg(test)]
pub(super) mod tests;

const RED: Color32 = Color32::from_rgb(255, 131, 118);
const BLUE: Color32 = Color32::from_rgb(128, 184, 250);
const PURPLE: Color32 = Color32::from_rgb(199, 160, 255);
const VIEWS: [(&str, &str); 4] = [
    ("front", "正面"),
    ("side", "侧面"),
    ("top", "俯视"),
    ("detail", "近景"),
];

#[derive(Default)]
pub(super) struct Desk {
    pub(super) open: bool,
    state: Option<Session>,
    job: Option<Job>,
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Inspect,
    Solve,
    Manual,
}

struct Job {
    id: String,
    snapshot: Vec<u8>,
    options: Settings,
    rx: Receiver<Result<Comparison>>,
}

struct Candidate {
    doc: Value,
    effect: Box<Effect>,
    group: Definition,
}
struct Comparison {
    action: Action,
    report: Value,
    candidate: Option<Candidate>,
}

fn calculate(mut doc: Value, id: &str, options: &Settings, action: Action) -> Result<Comparison> {
    let (report, next) = match action {
        Action::Inspect => {
            let before = solver::diagnose(&doc, id, options)?;
            (json!({"before":before}), None)
        }
        Action::Solve => {
            let (report, candidate) = solver::plan(&doc, id, options)?;
            let changed = report["changed"] == true && candidate != doc;
            (report, changed.then_some(candidate))
        }
        Action::Manual => {
            let before = solver::diagnose(&doc, id, options)?;
            solver::clear(&mut doc, id)?;
            let after = solver::diagnose(&doc, id, options)?;
            (json!({"before":before,"after":after}), Some(doc))
        }
    };
    let candidate = if let Some(doc) = next {
        let data = serde_json::to_vec(&doc)?;
        ensure!(data.len() <= MAX_DOCUMENT, "修正后超过 4 MB，请减少规则");
        let group = fx::definitions(&doc)?
            .into_iter()
            .find(|g| g.id == id)
            .context("组件已移除")?;
        let effect = Box::new(Effect::parse(&data)?);
        Some(Candidate { doc, effect, group })
    } else {
        None
    };
    Ok(Comparison {
        action,
        report,
        candidate,
    })
}

struct Session {
    id: String,
    snapshot: Vec<u8>,
    draft: Settings,
    saved: Settings,
    applied: bool,
    // Resolve source, generated and adopted layer IDs just once per revision.
    layers: HashMap<String, usize>,
    duration: u32,
    active: usize,
    comparison: Option<Comparison>,
    preview: bool,
    show_paths: bool,
    show_shapes: bool,
    edit_frames: bool,
    show_report: bool,
    message: String,
}

impl Session {
    fn from_app(app: &Studio, c: &Definition) -> Result<Self> {
        let id = c.id.clone();
        let row = fx::index(&app.doc, &id)?;
        let mut saved = solver::settings(&app.doc, &id)?;
        // Existing bakes keep their original scoring policy until explicitly changed.
        if c.encounter.is_none() {
            saved.preference = "balanced".into();
        }
        let inventory = fx::inventory(&app.doc)?;
        let mut layers = HashMap::new();
        for (i, part) in std::iter::once(&inventory[row])
            .chain(inventory[row]["instances"].as_array().into_iter().flatten())
            .enumerate()
        {
            for name in part["layers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                layers.insert(name.to_string(), i);
            }
        }
        Ok(Self {
            id,
            snapshot: app.snapshot.clone(),
            draft: saved.clone(),
            saved,
            applied: app.doc["components"][row]["encounter"].is_object(),
            layers,
            duration: app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32,
            active: 0,
            comparison: None,
            preview: false,
            show_paths: true,
            show_shapes: true,
            edit_frames: false,
            show_report: true,
            message: String::new(),
        })
    }
    fn invalidate(&mut self) {
        self.comparison = None;
        self.preview = false;
        self.message = "草稿已更改，点击「试算避让」预览结果。".into();
    }
    fn visible(&self) -> Option<&Candidate> {
        if self.preview {
            self.comparison.as_ref()?.candidate.as_ref()
        } else {
            None
        }
    }
    fn shown_report(&self) -> Option<&Value> {
        let item = self.comparison.as_ref()?;
        Some(
            &item.report[if self.visible().is_some() {
                "after"
            } else {
                "before"
            }],
        )
    }
    fn start(&mut self, ctx: &egui::Context, doc: &Value, action: Action) -> Result<Job> {
        ensure!(
            serde_json::to_vec(doc)? == self.snapshot,
            "请先结束当前编辑"
        );
        let input = doc.clone();
        let target = self.id.clone();
        let options = self.draft.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        let repaint = ctx.clone();
        std::thread::Builder::new()
            .name("mcfx-encounter".into())
            .stack_size(12 * 1024 * 1024)
            .spawn(move || {
                let result = calculate(input, &target, &options, action);
                let _ = tx.send(result);
                repaint.request_repaint();
            })?;
        self.comparison = None;
        self.preview = false;
        self.edit_frames = false;
        self.message.clear();
        Ok(Job {
            id: self.id.clone(),
            snapshot: self.snapshot.clone(),
            options: self.draft.clone(),
            rx,
        })
    }
    fn receive(&mut self, job: Job, result: Result<Comparison>) {
        if self.id != job.id || self.snapshot != job.snapshot || self.draft != job.options {
            self.message = "组件、工程或草稿已变动，旧试算已丢弃。".into();
            return;
        }
        match result {
            Ok(comparison) => {
                self.preview = comparison.candidate.is_some();
                self.show_report = true;
                self.message = match comparison.action {
                    Action::Inspect => "按发射点和历史颗粒估算，实机请复测。",
                    Action::Solve if !self.preview => "无可采用的改进，保留原动画。",
                    _ => "仅切换组件视口，保存与导出仍用工程稿。",
                }
                .into();
                self.comparison = Some(comparison);
            }
            Err(err) => self.message = format!("未修改工程　{err:#}"),
        }
    }
    fn apply(&mut self, app: &mut Studio) -> Result<()> {
        ensure!(
            self.preview
                && self.snapshot == app.snapshot
                && serde_json::to_vec(&app.doc)? == self.snapshot,
            "请先查看与当前工程匹配的候选"
        );
        let trial = self.comparison.take().context("请先试算")?;
        let candidate = trial.candidate.context("无可用的候选")?;
        app.doc = candidate.doc;
        app.running = false;
        self.preview = false;
        app.message = if trial.action == Action::Manual {
            "已恢复手动动画 · Ctrl+Z 撤销"
        } else {
            "采用群体修正 · 可展开「修正轨道」微调，Ctrl+Z 撤销"
        }
        .into();
        Ok(())
    }
}

impl Desk {
    fn current(&self, app: &Studio) -> Option<&Session> {
        self.state.as_ref().filter(|s| {
            self.open
                && s.snapshot == app.snapshot
                && app.doc["components"][app.ride.component.row]["id"] == s.id
        })
    }
    pub(super) fn panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        c: &Definition,
        copy: &mut usize,
    ) -> Result<()> {
        if self
            .state
            .as_ref()
            .is_none_or(|s| s.id != c.id || s.snapshot != app.snapshot)
        {
            let mut session = Session::from_app(app, c)?;
            if let Some(previous) = self.state.as_ref().filter(|p| p.id == c.id) {
                session.show_shapes = previous.show_shapes;
                session.show_paths = previous.show_paths;
                session.active = previous
                    .active
                    .min(session.draft.rules.len().saturating_sub(1));
                session.edit_frames = session.applied && previous.edit_frames;
            }
            self.state = Some(session);
        }
        let s = self.state.as_mut().unwrap();
        if let Some(job) = &self.job {
            match job.rx.try_recv() {
                Ok(result) => s.receive(self.job.take().unwrap(), result),
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    s.message = "试算中断，请重试。".into();
                }
                Err(TryRecvError::Empty) => ui
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(120)),
            }
        }
        let back = ui
            .horizontal(|ui| {
                let back = button(ui, "返回组件");
                ComboBox::from_id_salt("encounter_member")
                    .width(143.)
                    .show_index(ui, copy, c.instances.len() + 1, |i| {
                        if i == 0 {
                            "源 · 固定".to_string()
                        } else {
                            c.instances[i - 1].id.clone()
                        }
                    });
                back
            })
            .inner;
        if back {
            self.open = false;
            s.preview = false;
            app.message = "已返回组件。未采用的试算不影响工程。".into();
            return Ok(());
        }
        if self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("正在检查轮廓与遮挡…");
            });
        } else {
            let action = ui
                .horizontal_wrapped(|ui| {
                    if button(ui, "诊断轮廓") {
                        return Some(Action::Inspect);
                    }
                    if button(ui, "试算避让") {
                        return Some(Action::Solve);
                    }
                    if s.applied && button(ui, "对照手动") {
                        return Some(Action::Manual);
                    }
                    None
                })
                .inner;
            if let Some(action) = action {
                app.running = false;
                self.job = Some(s.start(ui.ctx(), &app.doc, action)?);
            }
        }
        if !s.edit_frames
            && let Some(r) = &s.comparison
            && r.candidate.is_some()
        {
            let apply = ui
                .horizontal_wrapped(|ui| {
                    hit(
                        ui.selectable_value(&mut s.preview, false, "工程稿"),
                        "工程稿",
                    );
                    let manual = r.action == Action::Manual;
                    let label = if manual { "手动稿" } else { "试算稿" };
                    hit(ui.selectable_value(&mut s.preview, true, label), label);
                    s.preview
                        && button(
                            ui,
                            if manual {
                                "恢复手动"
                            } else {
                                "采用修正"
                            },
                        )
                })
                .inner;
            if apply {
                return s.apply(app);
            }
        }
        if !s.message.is_empty() {
            ui.colored_label(
                if s.message.starts_with("未修改") {
                    GOLD
                } else {
                    DIM
                },
                &s.message,
            );
        }
        if s.applied {
            ui.horizontal(|ui| {
                hit(
                    ui.selectable_value(&mut s.edit_frames, false, "编排草稿"),
                    "编排草稿",
                );
                hit(
                    ui.selectable_value(&mut s.edit_frames, true, "修正轨道"),
                    "修正轨道",
                );
            });
            if s.edit_frames {
                s.preview = false;
                return s.tracks(ui, app, c, *copy);
            }
        }
        if s.comparison.is_some() {
            let toggle = if s.show_report {
                "收起诊断"
            } else {
                "展开诊断"
            };
            if hit(ui.small_button(toggle), toggle) {
                s.show_report = !s.show_report;
            }
            if s.show_report
                && let Some(report) = s.shown_report()
            {
                s.summary(ui, app, report);
            }
        }
        let before = s.draft.clone();
        let result = s.controls(ui, app, c, *copy);
        if s.draft != before {
            s.invalidate();
        }
        result
    }
}

impl Studio {
    pub(in crate::studio) fn encounter_effect(&self) -> Option<&Effect> {
        if self.encounter_open() {
            Some(
                self.ride
                    .component
                    .encounter
                    .current(self)?
                    .visible()?
                    .effect
                    .as_ref(),
            )
        } else {
            None
        }
    }
}

#[cfg(test)]
impl Studio {
    pub(in crate::studio) fn focus_encounter_preview(&mut self) -> Result<()> {
        self.focus_component();
        let defs = fx::definitions(&self.doc)?;
        let c = defs.first().context("预览需要一组组件")?;
        ensure!(!c.instances.is_empty(), "请先创建至少一份副本");
        let mut state = Session::from_app(self, c)?;
        state.draft.view = "side".into();
        state.comparison = Some(calculate(
            self.doc.clone(),
            &c.id,
            &state.draft,
            Action::Inspect,
        )?);
        self.ride.component.encounter.open = true;
        self.ride.component.encounter.state = Some(state);
        Ok(())
    }
}
