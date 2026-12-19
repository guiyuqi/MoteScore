//! Protect the current effect when closing or loading another document.
use super::{DIM, Studio, accent, save_copy};
use anyhow::{Result, ensure};
use eframe::egui;

pub(super) enum Pending {
    Exit,
    Lesson,
    Flow(Option<std::path::PathBuf>),
    Document(Vec<u8>),
    Configured(Vec<u8>, mcfx::quality::Policy),
    Svg(Vec<u8>),
    Project(String),
}

impl Studio {
    pub(super) fn dirty(&self) -> bool {
        self.snapshot != self.saved
            || self.perf.policy != self.perf.saved
            || self.sketch.as_ref().is_some_and(|s| s.active())
            || (self.workspace.project.is_some()
                && self.workspace.id != self.doc["id"].as_str().unwrap())
    }
    pub(super) fn save_current(&mut self, copy: bool) -> Result<()> {
        ensure!(self.exporting.is_none(), "请等待写入完成");
        if let Some(draft) = self.sketch.as_ref().filter(|s| s.active()) {
            ensure!(draft.ready(), "请先完成或取消正在绘制的折线");
            let layer =
                draft.layer(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32);
            ensure!(
                self.add_art(layer),
                "无法保存绘制中的图层，请先完成或取消绘制"
            );
            self.sketch = None;
        }
        if self.parent.is_some() && !copy {
            self.return_choice = Some(true);
            return Ok(());
        }
        if self.workspace.project.is_some() && !copy {
            self.save_effect()?;
        } else {
            let path = save_copy(&self.root.join("projects"), &self.doc, &self.perf.policy)?;
            self.message = format!("已保存 {}", path.display());
            if self.workspace.project.is_none() {
                self.saved.clone_from(&self.snapshot);
                self.perf.saved = self.perf.policy.clone();
            }
        }
        Ok(())
    }
    pub(super) fn save_button(&mut self, copy: bool) {
        if let Err(e) = self.save_current(copy) {
            self.message = format!("保存失败  {e:#}");
        }
    }
    pub(super) fn request(&mut self, action: Pending) {
        if self.parent.is_some() {
            self.confirm_return = true;
            return;
        }
        if self.pending.is_some() {
            return;
        }
        if self.dirty() || matches!(action, Pending::Exit) {
            self.pending = Some(action);
            self.running = false;
            self.save_error = None;
        } else {
            self.open_requested(action);
        }
    }
    fn open_requested(&mut self, action: Pending) {
        let result = match action {
            Pending::Lesson => self.begin_lesson(),
            Pending::Flow(path) => self.workflow(path),
            Pending::Project(id) => self.read_effect(&id),
            Pending::Configured(bytes, policy) => self.load_configured(&bytes, policy),
            Pending::Document(bytes) => self.load_source(&bytes),
            Pending::Svg(bytes) => self.load(&bytes).map(|_| {
                self.saved.clear();
                self.editor.observe = true;
                self.message = "已导入 SVG 轮廓，保存效果后即可独立使用".into();
            }),
            Pending::Exit => unreachable!(),
        };
        match result {
            Ok(()) => self.workspace.visible = false,
            Err(e) => self.message = format!("无法打开  {e:#}"),
        }
    }
    pub(super) fn resolve(&mut self, ctx: &egui::Context, save: bool) {
        if save && let Err(e) = self.save_current(false) {
            self.save_error = Some(format!("保存失败  {e:#}"));
            return;
        }
        match self.pending.take() {
            Some(Pending::Exit) => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(action) => self.open_requested(action),
            None => {}
        }
    }
    pub(super) fn protect(&mut self, ctx: &egui::Context) {
        if self.allow_close {
            return;
        }
        if ctx.input(|i| i.viewport().close_requested())
            && (self.dirty() || self.exporting.is_some() || self.pending.is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.anim.preset = None;
            self.anim.timing = None;
            self.pending = Some(Pending::Exit);
            self.running = false;
        }
        let Some(action) = self.pending.as_ref() else {
            return;
        };
        let exit = matches!(action, Pending::Exit);
        if self.exporting.is_some() {
            egui::Modal::new("busy".into()).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("正在写入文件，完成后继续");
                });
                if ui.button("取消").clicked() {
                    self.pending = None;
                }
            });
            return;
        }
        if !self.dirty() {
            self.resolve(ctx, false);
            return;
        }
        let mut choice = None;
        let mut cancel = false;
        let result = egui::Modal::new("save-changes".into()).show(ctx, |ui| {
            ui.set_width(410.);
            ui.heading(if exit {
                "退出前保存更改？"
            } else {
                "打开其他效果前保存更改？"
            });
            ui.add_space(6.);
            let name = self.doc["label"]
                .as_str()
                .unwrap_or(self.doc["id"].as_str().unwrap());
            ui.label(format!("「{name}」有未保存的改动。"));
            if let Some(p) = &self.workspace.project {
                ui.colored_label(
                    DIM,
                    format!(
                        "{}   ·   content/mcfx/{}.mcfx.json",
                        p.label, self.workspace.id
                    ),
                );
            } else {
                ui.colored_label(DIM, "在程序旁的 MCFX/projects 中新建带编号的副本。");
            }
            if self.sketch.as_ref().is_some_and(|s| s.active()) {
                ui.label("保存时将完成当前折线。顶点不足时请先取消或继续绘制。");
            }
            if let Some(err) = &self.save_error {
                ui.colored_label(egui::Color32::LIGHT_RED, err);
            }
            ui.add_space(9.);
            ui.horizontal(|ui| {
                if accent(
                    ui,
                    if exit {
                        "保存并退出"
                    } else {
                        "保存并打开"
                    },
                ) {
                    choice = Some(true);
                }
                if ui
                    .button(if exit {
                        "不保存退出"
                    } else {
                        "放弃更改"
                    })
                    .clicked()
                {
                    choice = Some(false);
                }
                cancel = ui.button("取消").clicked();
            });
        });
        if cancel || result.should_close() {
            self.pending = None;
        } else if let Some(save) = choice {
            self.resolve(ctx, save);
        }
    }
}
