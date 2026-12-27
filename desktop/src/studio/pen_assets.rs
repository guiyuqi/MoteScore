//! Applied brushes are snapshots, editable without their source project.
use super::{
    Studio,
    assembly::{button, hit},
};
use anyhow::{Context, Result};
use eframe::egui::{self, Ui};
use mcfx::{
    effect::stroke::{self, Style},
    project::Project,
};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Shelf {
    project: Option<PathBuf>,
    query: String,
    id: String,
    name: String,
    loaded: Option<(String, Vec<u8>)>,
    confirm: bool,
    message: String,
}
pub(super) fn presets() -> Vec<(String, Value)> {
    stroke::presets()
        .into_iter()
        .map(|(n, mut s)| {
            s.name = n.into();
            (n.into(), serde_json::json!(s))
        })
        .collect()
}
impl Shelf {
    fn remember(&mut self, id: &str, name: &str, bytes: Vec<u8>) {
        self.id = id.to_owned();
        self.name = name.to_owned();
        self.loaded = Some((id.to_owned(), bytes));
        self.confirm = false;
    }
    fn apply(&mut self, p: &Project, id: &str) -> Result<Value> {
        let (style, bytes) = p.read_pen(id)?;
        self.remember(id, &style.name, bytes);
        self.message = "已复制画笔属性，后续修改仅影响当前笔触。".into();
        Ok(serde_json::to_value(style)?)
    }
    fn store(&mut self, p: &mut Project, style: &Value, update: bool) -> Result<()> {
        let id = self.id.trim().to_owned();
        let mut current: Style = serde_json::from_value(style.clone())?;
        current.name = if self.name.trim().is_empty() {
            id.clone()
        } else {
            self.name.trim().to_owned()
        };
        let original = if update {
            let (name, bytes) = self.loaded.as_ref().context("请先读取画笔")?;
            anyhow::ensure!(name == &id, "画笔 ID 已改变，请另存");
            Some(bytes.as_slice())
        } else {
            None
        };
        let data = p.save_pen(&id, &current, original)?;
        self.remember(&id, &current.name, data);
        self.message = format!("已保存「{}」。已用该画笔的作品保持原样。", current.name);
        Ok(())
    }
}
pub(super) fn library(app: &mut Studio, ui: &mut Ui, shelf: &mut Shelf, style: &mut Value) -> bool {
    let project = app.workspace.project.as_mut();
    let root = project.as_ref().map(|p| p.root.clone());
    if shelf.project != root {
        *shelf = Shelf {
            project: root,
            ..Default::default()
        };
    }
    let mut applied = false;
    ui.label("内置画笔");
    ui.horizontal_wrapped(|ui| {
        for (name, s) in presets() {
            if button(ui, &name) {
                shelf.name = name;
                shelf.confirm = false;
                shelf.message = "已应用内置画笔。".into();
                *style = s;
                applied = true;
            }
        }
    });
    ui.separator();
    ui.label("工程画笔");
    let Some(p) = project else {
        ui.small("从「工程」打开 project.json 后，可以在同一工程的多件作品间共享画笔。");
        return applied;
    };
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut shelf.query)
                .hint_text("按 ID 筛选")
                .desired_width(128.),
        );
        if button(ui, "刷新画笔") {
            match p.fresh() {
                Ok(new) => *p = new,
                Err(e) => shelf.message = e.to_string(),
            }
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("pen_assets")
        .max_height(109.)
        .show(ui, |ui| {
            for id in &p.pens {
                if !id.contains(shelf.query.trim()) {
                    continue;
                }
                let selected = shelf.loaded.as_ref().is_some_and(|(a, _)| a == id);
                if hit(
                    ui.selectable_label(selected, id)
                        .on_hover_text("读取并应用这支画笔"),
                    &format!("应用画笔 {id}"),
                ) {
                    match shelf.apply(p, id) {
                        Ok(value) => {
                            *style = value;
                            applied = true;
                        }
                        Err(e) => shelf.message = format!("无法读取 · {e}"),
                    }
                }
            }
            if p.pens.is_empty() {
                ui.small("本工程还没有画笔");
            }
        });
    let id_edit = ui.add(egui::TextEdit::singleline(&mut shelf.id).hint_text("画笔 ID，如 orchid"));
    if id_edit.changed() {
        shelf.confirm = false;
    }
    hit(id_edit, "画笔 ID");
    let name_edit = ui.add(egui::TextEdit::singleline(&mut shelf.name).hint_text("画笔名称"));
    if name_edit.changed() {
        shelf.confirm = false;
    }
    hit(name_edit, "画笔名称");
    let mut write = None;
    ui.horizontal_wrapped(|ui| {
        if button(ui, "另存新画笔") {
            write = Some(false);
        }
        if shelf
            .loaded
            .as_ref()
            .is_some_and(|(old, _)| shelf.id.trim() == old)
        {
            if shelf.confirm {
                if button(ui, "确认更新") {
                    write = Some(true);
                }
                if button(ui, "取消更新") {
                    shelf.confirm = false;
                }
            } else if button(ui, "更新画笔") {
                shelf.confirm = true;
            }
        }
    });
    if let Some(update) = write {
        shelf.confirm = false;
        if let Err(e) = shelf.store(p, style, update) {
            shelf.message = format!("保存失败 · {e}");
        }
    }
    if !shelf.message.is_empty() {
        ui.small(&shelf.message);
    }
    applied
}
