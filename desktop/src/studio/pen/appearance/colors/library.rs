//! Only deliberate actions reach the project folder. Draft refreshes use
//! the same undo stack as brush edits and compare every admitted sample.
use super::*;
use mcfx::{
    effect::{
        Effect,
        stroke::{palette::Origin, refine::SamplingDelta},
    },
    project::{LibraryLook, LookUse, Project},
    quality::{Band, Policy},
};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

#[derive(Default)]
pub(super) struct Shelf {
    root: Option<PathBuf>,
    chosen: String,
    loaded: Option<(LibraryLook, Vec<u8>)>,
    usage: Uses,
    stage: Option<Stage>,
    replace: Option<String>,
    note: String,
}
// Scanning a large project's snapshots belongs off the UI thread. Replacing
// the receiver prevents stale results from a previous selection resurfacing.
#[derive(Default)]
enum Uses {
    #[default]
    Idle,
    Scanning(Receiver<Result<Vec<LookUse>>>),
    Ready(Vec<LookUse>),
    Failed(String),
}
impl Uses {
    fn scan(project: &Project, file: &LibraryLook, ctx: &egui::Context) -> Self {
        let path = project.root.clone();
        let look = file.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new()
            .name("mcfx-look-uses".into())
            .spawn(move || {
                let _ = tx.send(Project::open(&path).and_then(|p| p.look_users(&look)));
                ctx.request_repaint();
            }) {
            Ok(_) => Self::Scanning(rx),
            Err(e) => Self::Failed(e.to_string()),
        }
    }
    fn poll(&mut self, ui: &mut Ui) {
        if let Self::Scanning(rx) = self {
            *self = match rx.try_recv() {
                Ok(Ok(rows)) => Self::Ready(rows),
                Ok(Err(e)) => Self::Failed(format!("{e:#}")),
                Err(TryRecvError::Disconnected) => Self::Failed("引用读取中断".into()),
                Err(TryRecvError::Empty) => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(180));
                    return;
                }
            }
        }
    }
}
struct Review {
    samples: SamplingDelta,
    before: u64,
    after: u64,
    cap: Option<u64>,
}
fn compare(source: &[u8], next: &[u8], policy: &Policy, band: Band) -> Result<Review> {
    let mut a = Effect::parse(source)?;
    let mut b = Effect::parse(next)?;
    // A reduced quality tier can hide a change to the authored layout.
    let identical = a.sampling_delta(&b)?.identical;
    a.set_output(policy, band)?;
    b.set_output(policy, band)?;
    let mut samples = a.sampling_delta(&b)?;
    samples.identical &= identical;
    Ok(Review {
        samples,
        before: a.lifetime_range().context("原稿寿命超出范围")?.upper,
        after: b.lifetime_range().context("寿命超出范围")?.upper,
        cap: b
            .cadence_report()
            .map(|r| r.alive_limit)
            .filter(|l| *l > 0 && *l != u64::MAX),
    })
}
struct Stage {
    source: Vec<u8>,
    layer: usize,
    draft: Value,
    band: Band,
    policy: Policy,
    pending: Option<Receiver<Result<Review>>>,
    result: Option<Result<Review>>,
}
impl Stage {
    fn begin(app: &Studio, draft: Value, ctx: egui::Context) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let before = app.snapshot.clone();
        let next = serde_json::to_vec(&draft)?;
        let policy = app.perf.policy.clone();
        let band = app.perf.band();
        std::thread::Builder::new()
            .name("mcfx-look-preview".into())
            .spawn(move || {
                let _ = tx.send(compare(&before, &next, &policy, band));
                ctx.request_repaint();
            })?;
        Ok(Self {
            source: app.snapshot.clone(),
            layer: app.selected,
            draft,
            policy: app.perf.policy.clone(),
            band,
            pending: Some(rx),
            result: None,
        })
    }
    fn show(&mut self, ui: &mut Ui) -> Result<bool> {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(v) => {
                    self.pending = None;
                    self.result = Some(v);
                }
                Err(TryRecvError::Empty) => {
                    ui.spinner();
                    ui.label("比较逐刻位置与颗粒…");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(TryRecvError::Disconnected) => anyhow::bail!("预览中断，请重试"),
            }
        }
        if let Some(result) = &self.result {
            match result {
                Err(err) => {
                    ui.colored_label(GOLD, err.to_string());
                }
                Ok(v) => {
                    let d = &v.samples;
                    ui.label(format!(
                        "当前画质 · 导出变色 {}　改粒径 {}",
                        d.output_recolored, d.output_resized
                    ));
                    ui.label(format!("在场 90% 上界 {} → {}", v.before, v.after));
                    if let Some(limit) = v.cap
                        && v.after > limit
                    {
                        ui.colored_label(GOLD, format!("超过在场预算 {limit}，建议先减小粒径"));
                    }
                    if !d.identical {
                        ui.colored_label(GOLD, "点位或时序变化，已取消替换");
                    } else if button(ui, "应用到作品 · 可撤销") {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}
impl Shelf {
    pub(super) fn show(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        m: &Model,
    ) -> Result<Option<Value>> {
        let Some(project) = &mut app.workspace.project else {
            ui.small("从「工程」打开 project.json 后，可以保存和复用共享外观。作品文件本身已含完整配色。");
            return Ok(None);
        };
        if self.root.as_ref() != Some(&project.root) {
            *self = Self {
                root: Some(project.root.clone()),
                ..Default::default()
            };
        }
        ui.small("入库保留当前配色。刷新由你逐件确认，磁盘上的其他作品保持原样。");
        self.usage.poll(ui);
        let style = m.score.asset(&m.track.style);
        if let Some(a) = style {
            let mut file = LibraryLook::capture(&m.score, &a.id)?;
            if let Some(o) = &a.origin {
                file.asset.id.clone_from(&o.id);
            }
            let id = &file.asset.id;
            let revision = file.revision()?;
            let mut save = false;
            if project.looks.contains(id) {
                if let Some((base, _)) = self.loaded.as_ref().filter(|(old, _)| old.asset.id == *id)
                {
                    if base.matches(&m.score, &a.id)? {
                        ui.colored_label(MINT, "当前外观与已读取版本一致");
                    } else {
                        if self.replace.as_ref() == Some(&revision) {
                            ui.colored_label(GOLD, format!("更新工程库 {id}"));
                            ui.horizontal_wrapped(|ui| {
                                if let Uses::Ready(rows) = &self.usage {
                                    ui.small(format!("关联 {} 处", rows.len()));
                                    save = button(ui, "确认更新库");
                                }
                                if button(ui, "取消更新") {
                                    self.replace = None;
                                }
                            });
                        } else if button(ui, "比较并更新库") {
                            self.usage = Uses::scan(project, &file, ui.ctx());
                            self.replace = Some(revision.clone());
                        }
                    }
                } else if button(ui, "读取同名外观") {
                    self.chosen = id.clone();
                    self.loaded = None;
                }
            } else {
                save = button(ui, "保存为工程外观");
            }
            if save {
                let previous = self
                    .loaded
                    .as_ref()
                    .filter(|(old, _)| old.asset.id == *id)
                    .map(|(_, b)| b.as_slice());
                let mut score = m.score.clone();
                score.assets[m.index().unwrap()].origin = Some(Origin {
                    id: id.clone(),
                    revision,
                });
                let mut d = app.doc.clone();
                score.write(&mut d)?;
                let bytes = project.save_look(&file, previous)?;
                self.chosen = id.clone();
                self.usage = Uses::scan(project, &file, ui.ctx());
                self.loaded = Some((file, bytes));
                self.replace = None;
                self.stage = None;
                self.note = "已写入工程库，撤销仅回退当前作品".into();
                return Ok(Some(d));
            }
        }
        ui.separator();
        let last = self.chosen.clone();
        let mut reload = false;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("project_look")
                .width(122.)
                .selected_text(if self.chosen.is_empty() {
                    "工程外观"
                } else {
                    &self.chosen
                })
                .show_ui(ui, |ui| {
                    for key in &project.looks {
                        ui.selectable_value(&mut self.chosen, key.clone(), key);
                    }
                });
            reload = button(ui, "重新读取");
        });
        if reload {
            *project = project.fresh()?;
            if !project.looks.contains(&self.chosen) {
                self.chosen.clear();
            }
        }
        if reload || last != self.chosen {
            self.loaded = None;
            self.stage = None;
            self.usage = Uses::Idle;
            self.replace = None;
            self.note.clear();
        }
        if self.loaded.is_none() && !self.chosen.is_empty() {
            let item = project.read_look(&self.chosen)?;
            self.usage = Uses::scan(project, &item.0, ui.ctx());
            self.loaded = Some(item);
            self.replace = None;
            self.stage = None;
            self.note.clear();
        }
        if !self.note.is_empty() {
            ui.colored_label(MINT, &self.note);
        }
        let Some((file, bytes)) = &self.loaded else {
            return Ok(None);
        };
        ui.label(format!(
            "{} · 版本 {}",
            file.asset.label,
            &file.revision()?[..8]
        ));
        ui.horizontal_wrapped(|ui| {
            for stop in &file.asset.grade.stops {
                if let Pigment::Literal(c) = stop.color {
                    ui.colored_label(color(c), "■");
                }
            }
        });
        match &self.usage {
            Uses::Idle => {}
            Uses::Scanning(_) => {
                ui.spinner();
                ui.small("正在读取工程内引用…");
            }
            Uses::Failed(err) => {
                ui.colored_label(GOLD, format!("引用未核实，请重新读取 · {err}"));
            }
            Uses::Ready(rows) => {
                ui.collapsing(format!("工程内引用 · {} 处", rows.len()), |ui| {
                    for u in rows {
                        ui.label(format!(
                            "{} · {} · {} 笔{}{}",
                            u.effect,
                            u.style,
                            u.layers.len(),
                            if u.outdated { " · 可更新" } else { "" },
                            if u.edited { " · 本地改动" } else { "" }
                        ));
                    }
                });
            }
        }
        self.stage = self.stage.take().filter(|s| {
            s.layer == app.selected
                && s.source == app.snapshot
                && s.policy == app.perf.policy
                && s.band == app.perf.band()
        });
        if self.stage.is_none() {
            let refresh =
                style.is_some_and(|a| a.origin.as_ref().is_some_and(|o| o.id == file.asset.id));
            let mut request = false;
            if refresh {
                let mut a = LibraryLook::capture(&m.score, &m.track.style)?;
                a.asset.id.clone_from(&file.asset.id);
                if a.revision()? != style.unwrap().origin.as_ref().unwrap().revision {
                    ui.colored_label(
                        GOLD,
                        "当前共享外观有本地更改，刷新会替换它。单笔调色继续保留。",
                    );
                }
                request = button(ui, "预览刷新本作");
            }
            let copy = button(ui, "导入新副本并关联本笔");
            if request || copy {
                let id = if request {
                    m.track.style.clone()
                } else if m.score.asset(&file.asset.id).is_some() {
                    new_id("copy", |s| m.score.asset(s).is_some())
                } else {
                    file.asset.id.clone()
                };
                let mut d = file.import(&app.doc, &id, request)?;
                if !request {
                    d = palette::bind(&d, std::slice::from_ref(&m.id), &id)?;
                }
                self.stage = Some(Stage::begin(app, d, ui.ctx().clone())?);
            }
        } else if self.stage.as_mut().unwrap().show(ui)? {
            ensure!(
                project.read_look(&file.asset.id)?.1 == *bytes,
                "工程库在预览期间已更改，请重新读取"
            );
            return Ok(self.stage.take().map(|s| s.draft));
        } else if button(ui, "放弃预览") {
            self.stage = None;
        }
        Ok(None)
    }
}
