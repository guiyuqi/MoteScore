//! Keep edits local until the user compares the new bake and accepts it.
//! A candidate belongs to a specific document, stroke, policy and distance band.
use super::*;
use anyhow::{Context, Result, ensure};
use mcfx::{
    effect::{
        Effect,
        cadence::{
            Mode as Rhythm,
            screen::{Action, Camera as Lens, Continuity, Metrics, Profile, Rule, Settings, Stats},
        },
    },
    quality::{Band, Policy, totals},
};

mod controls;
mod guard;
mod pane;
mod report;
mod segment;
mod tracks;

pub(super) fn legend(ui: &mut Ui) {
    use guard::Risk;
    // Timeline hints use a right-to-left layout.
    if ui.available_width() >= 153. {
        for kind in [Risk::Vanished, Risk::Long, Risk::Persistent, Risk::Clear] {
            ui.colored_label(kind.color(), kind.label());
        }
    }
    if ui.available_width() >= 93. {
        ui.colored_label(DIM, "点色块定位");
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    Rules,
    Guard,
    Segments,
    Cameras,
    Budget,
    Report,
}

struct Trial {
    effect: Effect,
    policy: Policy,
    band: Band,
    summary: String,
}

#[derive(Default)]
pub(super) struct Desk {
    original: Vec<u8>,
    layer: usize,
    draft: Settings,
    remove: bool,
    alternate: bool,
    tab: Tab,
    part: usize,
    anchor: Option<u32>,
    camera: usize,
    selected: usize,
    tool: Action,
    single_tick: bool,
    heat: bool,
    compare: bool,
    wipe: bool,
    divide: f32,
    drag: Option<pane::Drag>,
    trial: Option<Box<Trial>>,
    note: String,
}

fn stats<'a>(fx: &'a Effect, id: &str) -> Option<&'a Stats> {
    fx.cadence_report()?.layer(id)?.screen.as_ref()
}

impl Desk {
    pub(super) fn segments(&mut self) {
        self.tab = Tab::Segments;
    }
    pub(super) fn guard(&mut self) {
        self.tab = Tab::Guard;
    }
    pub(super) fn in_guard(&self) -> bool {
        matches!(self.tab, Tab::Guard | Tab::Segments) && !self.remove
    }
    #[cfg(test)]
    pub(super) fn inspect_report(&mut self) {
        self.tab = Tab::Report;
    }
    pub(super) fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub(super) fn cancel_drag(&mut self) {
        self.drag = None;
    }

    fn reset(&mut self, app: &Studio) {
        let row = &app.doc["emitters"][app.selected];
        let draft = cadence::read(row).screen.map(|s| *s).unwrap_or_default();
        let camera = if matches!(self.tab, Tab::Guard | Tab::Segments) {
            draft
                .cameras
                .iter()
                .position(|c| c.name == "近景" && c.weight > 0.)
                .unwrap_or(0)
        } else {
            0
        };
        *self = Self {
            original: app.snapshot.clone(),
            layer: app.selected,
            tab: if self.original.is_empty() || matches!(self.tab, Tab::Guard | Tab::Segments) {
                self.tab
            } else {
                Tab::Rules
            },
            draft,
            camera,
            heat: true,
            compare: true,
            divide: 0.5,
            ..Self::default()
        };
    }

    fn bind(&mut self, app: &Studio) {
        if self.layer != app.selected || self.original != app.snapshot {
            self.reset(app);
        }
        if self
            .trial
            .as_ref()
            .is_some_and(|t| t.policy != app.perf.policy || t.band != app.perf.band())
        {
            self.trial = None;
            self.note = "画质或预算已变，请重新试算。".into();
        }
    }

    fn write(&self, row: &mut Value) {
        let mut settings = cadence::read(row);
        if self.alternate && !self.remove {
            row["schedule"]["interval_ticks"] = json!(2);
        }
        settings.mode = Rhythm::Contour;
        settings.screen = (!self.remove).then(|| Box::new(self.draft.clone()));
        cadence::set(row, &settings);
    }

    fn preview(&mut self, app: &Studio) -> Result<()> {
        self.bind(app);
        self.trial = None;
        ensure!(
            self.drag.is_none()
                && app.drag_start.is_none()
                && serde_json::to_vec(&app.doc)? == self.original,
            "请先结束编辑再试算"
        );
        ensure!(app.perf.error.is_none(), "请先处理预算预览告警");
        let row = &app.doc["emitters"][self.layer];
        ensure!(
            self.remove
                || self.alternate
                || cadence::read(row).screen.as_deref() != Some(&self.draft),
            "与原稿相同，调整参数后再试算。"
        );
        ensure!(
            self.remove || self.alternate || row["schedule"]["interval_ticks"] != 1,
            "逐刻发射保持原样。勾选「试算时改为隔刻发射」后可比较。"
        );
        let mut doc = app.doc.clone();
        let row = &mut doc["emitters"][self.layer];
        self.write(row);
        let id = row["id"].as_str().context("无法定位笔触")?.to_owned();
        let source = serde_json::to_vec(&doc)?;
        ensure!(source.len() <= crate::studio::MAX_DOCUMENT, "工程超过 4 MB");
        let mut effect = Effect::parse(&source)?;
        if !self.remove && stats(&effect, &id).is_none() {
            let reason = effect
                .cadence_report()
                .and_then(|r| r.layer(&id))
                .map(|l| l.note.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("当前图层不支持屏幕补笔，请检查发射间隔和粒子类型");
            anyhow::bail!("{reason}");
        }
        if !self.remove
            && let Some(s) = stats(&effect, &id)
            && s.frames.is_empty()
        {
            anyhow::bail!("未找到可分析的笔触。{}", s.warning);
        }
        let before = totals(
            app.effect
                .source_profile()
                .context("原稿超出逐刻分析范围")?,
        );
        let after = totals(effect.source_profile().context("试算超出逐刻分析范围")?);
        for metric in [
            "peak_sites",
            "particle_commands",
            "peak_requested",
            "requested_particles",
        ] {
            ensure!(
                self.remove || after[metric].as_u64() <= before[metric].as_u64(),
                "会增加原稿发射总量或峰值，请收紧参数后试算"
            );
        }
        let summary = format!(
            "总量 {} 至 {} · 峰值 {} 至 {}",
            before["particle_commands"],
            after["particle_commands"],
            before["peak_sites"],
            after["peak_sites"]
        );
        let policy = app.perf.policy.clone();
        let band = app.perf.band();
        effect.set_output(&policy, band)?;
        self.note.clear();
        self.trial = Some(Box::new(Trial {
            effect,
            policy,
            band,
            summary,
        }));
        self.compare = true;
        Ok(())
    }

    fn commit(&mut self, app: &mut Studio) -> Result<()> {
        self.bind(app);
        ensure!(
            self.trial.is_some()
                && self.drag.is_none()
                && app.drag_start.is_none()
                && serde_json::to_vec(&app.doc)? == self.original,
            "请结束编辑并重新试算"
        );
        self.write(&mut app.doc["emitters"][self.layer]);
        let before = app
            .validate_edit()
            .map_err(|()| anyhow::anyhow!(app.message.clone()))?
            .context("与原稿相同")?;
        app.remember(before);
        app.running = false;
        app.message = if self.remove {
            "已关闭屏幕保真，保留轮廓节奏 · Ctrl+Z 撤销".into()
        } else {
            "已应用本层屏幕保真与局部规则 · Ctrl+Z 一次撤销".into()
        };
        let camera = self.camera;
        self.reset(app);
        self.camera = camera.min(self.draft.cameras.len().saturating_sub(1));
        Ok(())
    }

    fn invalidate(&mut self) {
        self.trial = None;
        self.note.clear();
    }

    // A new layer has no screen settings yet. Its untouched defaults should
    // never block navigation to a different stroke on the risk tracks.
    fn pending(&self, original: Option<&Settings>) -> bool {
        self.remove
            || self.alternate
            || self.trial.is_some()
            || original.map_or_else(|| self.draft != Settings::default(), |s| s != &self.draft)
    }

    pub(super) fn block_switch(&mut self, app: &Studio) -> bool {
        self.bind(app);
        let source = cadence::read(&app.doc["emitters"][self.layer]);
        let locked = self.drag.is_some() || self.pending(source.screen.as_deref());
        if locked {
            self.note = "切层前请先应用或还原本层草稿。".into();
        }
        locked
    }

    fn add_rules(&mut self, arcs: Vec<[f64; 2]>, tick: u32) {
        if self.remove {
            self.note = "请先取消关闭，再框选笔触。".into();
            return;
        }
        if arcs.is_empty() {
            self.note = "选框未碰到本层中心线。请换个机位或扩大选框。".into();
            return;
        }
        if self.draft.rules.len() + arcs.len() > 32 {
            self.note = "最多 32 条规则，本次未添加。请缩小选框或先删除旧规则。".into();
            return;
        }
        self.trial = None;
        self.tab = Tab::Rules;
        self.selected = self.draft.rules.len();
        if self.tool != Action::Blank {
            self.draft.profile = Profile::Repair;
        }
        if self.tool == Action::Essential && self.draft.continuity == Continuity::Off {
            self.draft.continuity = Continuity::Contour;
        }
        self.note = format!("新增 {} 段 · 试算后可对照原稿。", arcs.len());
        self.draft.rules.extend(arcs.into_iter().map(|arc| Rule {
            start: if self.single_tick { tick } else { 0 },
            end: if self.single_tick { tick + 1 } else { 0 },
            arc,
            action: self.tool,
            ..Rule::default()
        }));
    }
}

impl Studio {
    pub(in crate::studio) fn screen_viewport(
        &mut self,
        ui: &Ui,
        response: &Response,
    ) -> Result<bool> {
        if self.pen.page != Page::Screen || self.pen.mode != Mode::Edit {
            return Ok(false);
        }
        let Some(stroke) = stroke(&self.doc["emitters"][self.selected]) else {
            return Ok(false);
        };
        let mut desk = std::mem::take(&mut self.pen.screen);
        desk.bind(self);
        let result = desk.view(self, ui, response, &stroke);
        self.pen.screen = desk;
        result.map(|()| true)
    }
}
