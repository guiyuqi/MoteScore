use super::{DIM, MINT, Studio, accent, source_bytes};
use crate::view::Pose;
use anyhow::{Context, Result};
use eframe::egui::{self, RichText};
use mcfx::project::Project;
use serde_json::json;
use std::path::Path;

#[derive(Default)]
pub(super) struct Workspace {
    pub visible: bool,
    pub pose: Option<Pose>,
    pub location: String,
    pub project: Option<Project>,
    pub id: String,
    pub opened: Option<(String, Vec<u8>)>,
    pub opened_policy: Option<Vec<u8>>,
}
impl Workspace {
    pub fn load_pose(&mut self, id: &str) -> Result<()> {
        let project = self.project.as_ref().context("未关联工程")?;
        let pose = Pose::parse(id, &project.read_pose(id)?)?;
        self.pose = Some(pose);
        Ok(())
    }
}
impl Studio {
    pub(super) fn pose_picker(&mut self, ui: &mut egui::Ui) {
        let w = &mut self.workspace;
        let Some(project) = &w.project else {
            if ui
                .button("关联盔甲架姿势")
                .on_hover_text("打开数据包工程，从 content/poses 选择姿势")
                .clicked()
            {
                w.visible = true;
            }
            return;
        };
        if project.poses.is_empty() {
            ui.colored_label(DIM, "工程中没有姿势");
            return;
        }
        let current = w.pose.as_ref().map(|p| p.id.clone());
        let mut next = current.clone();
        ui.label("盔甲架");
        egui::ComboBox::from_id_salt("stand_pose")
            .width(106.)
            .selected_text(current.as_deref().unwrap_or("隐藏"))
            .truncate()
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut next, None, "隐藏");
                for id in &project.poses {
                    ui.selectable_value(&mut next, Some(id.clone()), id);
                }
            });
        let reload = ui
            .add_enabled(next.is_some(), egui::Button::new("重读"))
            .on_hover_text("重新读取姿势编辑器保存的文件，不改变粒子效果")
            .clicked();
        if next != current || reload {
            if let Some(id) = next {
                match w.load_pose(&id) {
                    Ok(()) => self.message = format!("已读取 {id}   ·   仅在视口预览"),
                    Err(e) => self.message = format!("无法读取 {id}，保留原预览  {e:#}"),
                }
            } else {
                w.pose = None;
            }
        }
    }
    pub(super) fn connect(&mut self, path: &Path) -> Result<()> {
        let project = Project::open(path)?;
        let same = self
            .workspace
            .project
            .as_ref()
            .is_some_and(|p| p.root == project.root);
        let pose_id = if same {
            self.workspace
                .pose
                .as_ref()
                .map(|p| p.id.clone())
                .filter(|id| project.poses.contains(id))
        } else if project.poses.len() == 1 {
            project.poses.first().cloned()
        } else {
            None
        };
        self.workspace = Workspace {
            pose: None,
            visible: true,
            location: path.display().to_string(),
            id: if same {
                self.workspace.id.clone()
            } else {
                self.doc["id"].as_str().unwrap().to_owned()
            },
            project: Some(project),
            opened_policy: if same {
                self.workspace.opened_policy.take()
            } else {
                None
            },
            opened: if same {
                self.workspace.opened.take()
            } else {
                None
            },
        };
        self.message = if self
            .workspace
            .project
            .as_ref()
            .is_some_and(Project::on_demand)
        {
            "示例按需加载。打开作品后选「只构建当前」，保留完整素材库。"
        } else {
            "已关联数据包。保存效果写入真源，构建全部更新已保存的效果。"
        }
        .into();
        if let Some(id) = pose_id
            && let Err(e) = self.workspace.load_pose(&id)
        {
            self.message = format!("工程已打开，无法读取姿势 {id}  {e:#}");
        }
        Ok(())
    }
    pub(super) fn read_effect(&mut self, id: &str) -> Result<()> {
        let project = self.workspace.project.as_ref().unwrap();
        let original = project.raw_effect(id)?;
        let data = project.resolve_behaviors(original.clone())?;
        let config = self.workspace.project.as_ref().unwrap().read_policy(id)?;
        let policy = config
            .as_deref()
            .map(mcfx::quality::Policy::parse)
            .transpose()?
            .unwrap_or_default();
        self.load_configured(&data, policy)?;
        self.workspace.opened_policy = config;
        self.workspace.opened = Some((id.to_string(), original));
        self.workspace.visible = false;
        Ok(())
    }
    pub(super) fn save_effect(&mut self) -> Result<()> {
        let w = &mut self.workspace;
        let mut doc = self.doc.clone();
        doc["id"] = json!(w.id);
        let bytes = source_bytes(&doc)?;
        let old = w
            .opened
            .as_ref()
            .filter(|(id, _)| id == &w.id)
            .map(|(_, b)| b.as_slice());
        let old_config = if old.is_some() {
            w.opened_policy.as_deref()
        } else {
            None
        };
        w.opened_policy = w.project.as_mut().context("未关联工程")?.save_with_policy(
            &w.id,
            &bytes,
            old,
            &self.perf.policy,
            old_config,
        )?;
        self.perf.saved = self.perf.policy.clone();
        w.opened = Some((w.id.clone(), bytes));
        self.doc = doc;
        self.snapshot = serde_json::to_vec(&self.doc)?;
        self.saved.clone_from(&self.snapshot);
        self.message = format!(
            "已保存 content/mcfx/{}.mcfx.json   ·   点击「{}」同步至游戏包",
            w.id,
            if w.project.as_ref().is_some_and(Project::on_demand) {
                "只构建当前"
            } else {
                "构建全部"
            }
        );
        Ok(())
    }
    pub(super) fn build_current(&mut self) {
        let project = self.workspace.project.clone().unwrap();
        let id = self.workspace.id.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.exporting = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> Result<String> {
                super::recovery::reserve(&project.root, 64)?;
                let (before, _, _) = project.cache_stats();
                let stats = project.build_example(Some(&id))?;
                let (hits, _, _) = project.cache_stats();
                project.build(true)?;
                Ok(format!(
                    "已核对 {id}  ·  {} 点/刻  ·  {}  ·  /function {}:mcfx/{id}/spawn",
                    stats[&id]["stats"]["peak_sites"],
                    if hits > before {
                        "复用编译缓存"
                    } else {
                        "首次编译"
                    },
                    project.namespace
                ))
            })();
            let _ = tx.send(result);
        });
    }
    pub(super) fn build_effects(&mut self) {
        let p = self.workspace.project.clone().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        self.exporting = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> Result<String> {
                super::recovery::reserve(&p.root, 128)?;
                if p.on_demand() {
                    p.build_example(None)?;
                } else {
                    p.build(false)?;
                }
                p.build(true)?;
                Ok(format!(
                    "已构建并核对 {} 个效果、{} 个场景   ·   {}:mcfx/",
                    p.effects.len(),
                    p.scenes.len(),
                    p.namespace
                ))
            })();
            let _ = tx.send(result);
        });
    }
    pub(super) fn project_panel(&mut self, ctx: &egui::Context) {
        if !self.workspace.visible {
            return;
        }
        let mut visible = true;
        let mut read = None;
        let mut legacy = None;
        let mut refresh = false;
        let mut leave = false;
        egui::Window::new("数据包工程")
            .open(&mut visible)
            .default_width(520.)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("拖入 project.json 或粘贴项目目录。打开工程只读取文件。");
                if let Some(parent) = self.root.parent() {
                    let demo = parent.join("demo-project/project.json");
                    if demo.is_file() && ui.button("打开示例工程  ·  星图工坊").clicked()
                    {
                        self.workspace.location = demo.display().to_string();
                        refresh = true;
                    }
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.workspace.location)
                            .desired_width(390.)
                            .hint_text("project.json 或目录"),
                    );
                    refresh |= accent(ui, "打开 / 刷新");
                });
                if let Some(p) = &self.workspace.project {
                    ui.separator();
                    ui.heading(format!("{}   ·   {}", p.label, p.namespace));
                    ui.label("Java 1.21.8    /    content/mcfx");
                    if p.on_demand() {
                        let (hits, misses, size) = p.cache_stats();
                        ui.colored_label(
                            MINT,
                            format!(
                                "按需加载  ·  已装入 {}    缓存命中 {hits} / {}  ·  {:.1} MiB",
                                p.preview.as_deref().unwrap_or("全部作品"),
                                hits + misses,
                                size as f64 / 1048576.
                            ),
                        );
                    }
                    ui.label("打开已有条目后可更新，其他效果使用新 ID 保存。");
                    egui::ScrollArea::vertical()
                        .max_height(190.)
                        .show(ui, |ui| {
                            if p.effects.is_empty() {
                                ui.label("还没有粒子效果。关闭此窗口后可将当前效果保存到工程。");
                            }
                            for id in &p.effects {
                                if ui.button(format!("打开   {id}")).clicked() {
                                    read = Some(id.clone());
                                }
                            }
                        });
                    ui.separator();
                    for (name, list) in [
                        ("物品", &p.items),
                        ("盔甲架姿势", &p.poses),
                        ("旧粒子矩阵", &p.legacy),
                    ] {
                        ui.label(
                            RichText::new(format!(
                                "{name}  ·  {}    {}",
                                list.len(),
                                list.join("、")
                            ))
                            .color(DIM),
                        );
                    }
                    for id in &p.legacy {
                        if ui.button(format!("导入旧矩阵   {id}")).clicked() {
                            legacy = Some(id.clone());
                        }
                    }
                    ui.label("上列资源由原编辑器管理。首次构建会为 load / tick 追加入口。");
                    leave = ui.button("断开工程，保留画布").clicked();
                }
            });
        self.workspace.visible = visible;
        if leave {
            self.workspace = Workspace::default();
            self.message = "已断开工程".into();
        }
        if refresh {
            let location = self.workspace.location.trim().trim_matches('"').to_owned();
            if let Err(e) = self.connect(Path::new(&location)) {
                self.message = format!("无法打开工程  {e:#}");
            }
        }
        if let Some(id) = legacy
            && let Some(project) = &self.workspace.project
        {
            match project.read_legacy(&id) {
                Ok(bytes) => self.request(super::guard::Pending::Document(bytes)),
                Err(e) => self.message = format!("旧矩阵无法导入  {e:#}"),
            }
        }
        if let Some(id) = read {
            self.request(super::guard::Pending::Project(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn read_real_boss_when_workspace_available() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../datapacks/white-scroll");
        if !path.join("content/poses/boss_idle.json").is_file() {
            return Ok(());
        }
        let mut app = Studio::start(&egui::Context::default())?;
        app.connect(&path)?;
        app.workspace.load_pose("boss_idle")?;
        let pose = app.workspace.pose.as_ref().unwrap();
        assert_eq!(pose.id, "boss_idle");
        assert!(pose.span(0).1 > 0);
        Ok(())
    }

    #[test]
    fn pose_clock_and_external_reload_are_independent_of_effect() -> Result<()> {
        let dir = crate::studio::test_directory("pose-project")?;
        fs::create_dir_all(dir.join("src/demo"))?;
        fs::create_dir_all(dir.join("content/poses"))?;
        fs::write(
            dir.join("project.json"),
            r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
        )?;
        fs::write(
            dir.join("src/demo/pack.mcmeta"),
            r#"{"pack":{"pack_format":81}}"#,
        )?;
        let src = dir.join("content/poses/watcher.json");
        let data = include_bytes!("../../../examples/watcher.json");
        fs::write(&src, data)?;
        let mut app = Studio::start(&egui::Context::default())?;
        app.connect(&dir)?;
        let before = app.snapshot.clone();
        app.advance(80, 80, true);
        assert_eq!(app.tick, 0);
        let pose = app.workspace.pose.as_ref().unwrap();
        assert_eq!(pose.span(app.elapsed), (1, 8));
        assert_eq!(pose.span(60), (0, 16));
        assert_eq!(pose.frame(59), 3);
        app.seek(0);
        app.advance(100, 80, false);
        assert_eq!((app.tick, app.elapsed, app.running), (79, 79, false));
        assert_eq!(app.snapshot, before);
        assert!(app.workspace.load_pose("../other").is_err());
        assert_eq!(fs::read(&src)?, data);
        fs::write(&src, b"{}")?;
        assert!(app.workspace.load_pose("watcher").is_err());
        assert_eq!(app.workspace.pose.as_ref().unwrap().span(0), (0, 16));
        fs::write(&src, r#"{"id":"watcher","frames":[{"ticks":6}]}"#)?;
        app.workspace.load_pose("watcher")?;
        assert_eq!(app.workspace.pose.as_ref().unwrap().span(0), (0, 6));
        assert_eq!(app.snapshot, before);
        app.save_effect()?;
        app.connect(&dir)?;
        app.save_effect()?;
        assert!(app.undo.is_empty());
        #[cfg(unix)]
        {
            fs::rename(&src, dir.join("moved.json"))?;
            std::os::unix::fs::symlink(dir.join("moved.json"), &src)?;
            assert!(app.workspace.load_pose("watcher").is_err());
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn ui_save_reload_and_build_project() -> Result<()> {
        let dir = crate::studio::test_directory("ui-project")?;
        fs::create_dir_all(dir.join("src/demo"))?;
        fs::write(
            dir.join("project.json"),
            r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
        )?;
        fs::write(
            dir.join("src/demo/pack.mcmeta"),
            r#"{"pack":{"pack_format":81}}"#,
        )?;
        let ctx = egui::Context::default();
        let mut app = Studio::start(&ctx)?;
        app.connect(&dir)?;
        let _ = ctx.run(Default::default(), |ctx| app.draw(ctx));
        app.workspace.id = "my_orbit".into();
        app.save_effect()?;
        app.load(super::super::NOVA)?;
        app.save_effect()?;
        app.read_effect("my_orbit")?;
        assert_eq!(app.effect.path().len(), 80);
        app.build_effects();
        let msg = app.exporting.take().unwrap().recv()??;
        assert!(msg.contains("2 个效果"));
        let src = dir.join("content/mcfx/my_orbit.mcfx.json");
        let old = fs::read(&src)?;
        fs::write(&src, [&old[..], b"\n"].concat())?;
        assert!(app.save_effect().is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
