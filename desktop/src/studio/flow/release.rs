//! Project publication uses saved sources. Preview retains only the small
//! report. The writer recompiles and checks the approved content fingerprint.
use super::*;
use egui::{Align, Frame, Layout, ScrollArea};
use mcfx::publish::{DEFAULT_HEAP, MAX_SCENES};
use std::collections::BTreeSet;

pub(super) struct Release {
    focus: String,
    chosen: BTreeSet<String>,
    heap: u32,
    compare: bool,
    report: Option<Value>,
    pending: Option<mpsc::Receiver<Result<Value>>>,
}

impl Default for Release {
    fn default() -> Self {
        Self {
            focus: String::new(),
            chosen: Default::default(),
            heap: DEFAULT_HEAP,
            compare: false,
            report: None,
            pending: None,
        }
    }
}
impl Release {
    pub(super) fn invalidate(&mut self) {
        self.report = None;
        self.pending = None;
    }
    fn select(&mut self, id: &str) {
        self.focus = id.to_owned();
        self.chosen = BTreeSet::from([id.to_owned()]);
        self.invalidate();
    }
    fn ids(&self) -> Vec<String> {
        self.chosen.iter().cloned().collect()
    }
}

fn inspect(p: &Project, ids: &[String], heap: u32, compare: bool) -> Result<Value> {
    let plan = p.publication(ids, heap, compare)?;
    let path = p.publication_path(&plan)?;
    let mut report = plan.report;
    report["path"] = json!(path);
    Ok(report)
}

impl Flow {
    fn preflight(&mut self) -> Result<()> {
        ensure!(
            self.job.is_none() && self.release.pending.is_none(),
            "请等待当前任务完成"
        );
        self.release.invalidate();
        if self.release.chosen.contains(&self.doc.id) {
            if self.dirty() || self.original.is_none() {
                self.save()?;
            } else if let Some((id, bytes)) = &self.original {
                ensure!(
                    self.project
                        .as_ref()
                        .context("未连接工程")?
                        .read_scene(id)?
                        == *bytes,
                    "正在编辑的场景已被外部修改，请重新打开"
                );
            }
        }
        let p = self.project.clone().context("未连接工程")?;
        let ids = self.release.ids();
        let heap = self.release.heap;
        let compare = self.release.compare;
        let (tx, rx) = mpsc::channel();
        self.release.pending = Some(rx);
        self.note = "正在从工程源文件收集引用并编译…".into();
        std::thread::spawn(move || {
            let _ = tx.send(inspect(&p, &ids, heap, compare));
        });
        Ok(())
    }

    fn write_publication(&mut self) -> Result<()> {
        ensure!(self.job.is_none(), "正在导出");
        let plan = self.release.report.as_ref().context("请先预检")?;
        let revision = plan["revision"]
            .as_str()
            .context("缺少版本摘要")?
            .to_string();
        let p = self.project.clone().context("未连接工程")?;
        let ids = self.release.ids();
        let heap = self.release.heap;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.note = "正在核对预检版本、写入并逐文件验证 ZIP…".into();
        std::thread::spawn(move || {
            let result = (|| {
                let bundle = p.publication(&ids, heap, false)?;
                bundle.ensure_revision(&revision)?;
                let out = p.publication_path(&bundle)?;
                recovery::reserve(&out, 64)?;
                bundle.write(&out, false)?;
                Ok(format!("已导出并校验   {}", out.display()))
            })();
            let _ = tx.send(result);
        });
        Ok(())
    }

    fn scene_picker(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("发布场景").strong().size(22.));
        ui.colored_label(DIM, "合并成一个独立的游戏数据包。");
        let mut ids = self.project.as_ref().unwrap().scenes.clone();
        let current = self.doc.id.clone();
        if !ids.contains(&current) {
            ids.push(current.clone());
        }
        ui.add_space(5.);
        ui.horizontal(|ui| {
            if ui.button("仅当前").clicked() {
                self.release.select(&current);
            }
            if ui.button("全选").clicked() {
                self.release.chosen = ids.iter().cloned().collect();
                self.release.invalidate();
            }
            if ui.link("刷新列表").clicked() {
                let p = Project::open(&self.project.as_ref().unwrap().root);
                if let Some(p) = self.message(p) {
                    self.release
                        .chosen
                        .retain(|id| p.scenes.contains(id) || id == &self.doc.id);
                    self.project = Some(p);
                    self.release.invalidate();
                }
            }
        });
        ScrollArea::vertical()
            .id_salt("scene-ids")
            .max_height(182.)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for id in ids {
                    let mut active = self.release.chosen.contains(&id);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut active, &id).changed() {
                            if active {
                                self.release.chosen.insert(id.clone());
                            } else {
                                self.release.chosen.remove(&id);
                            }
                            self.release.invalidate();
                        }
                        if id == self.doc.id {
                            ui.colored_label(MINT, "当前");
                        }
                    });
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("参考堆上限");
            if ui
                .add(
                    egui::DragValue::new(&mut self.release.heap)
                        .range(256..=131072)
                        .speed(16.)
                        .suffix(" MiB"),
                )
                .changed()
            {
                self.release.invalidate();
            }
        });
        if ui
            .checkbox(&mut self.release.compare, "对比整个工程的粒子函数")
            .on_hover_text("额外编译全部效果和场景，耗时与内存会增加。不会写入工程包。")
            .changed()
        {
            self.release.invalidate();
        }
        let n = self.release.chosen.len();
        if n > MAX_SCENES {
            ui.colored_label(AMBER, format!("一次最多 {MAX_SCENES} 个场景"));
        }
        let save =
            self.release.chosen.contains(&self.doc.id) && (self.dirty() || self.original.is_none());
        ui.add_enabled_ui(
            (1..=MAX_SCENES).contains(&n) && self.release.pending.is_none(),
            |ui| {
                let title = if save {
                    "保存当前并预检"
                } else {
                    "预检发布内容"
                };
                if panels::large(ui, &format!("{title}    ·    {n}"), true) {
                    let result = self.preflight();
                    self.message(result);
                }
            },
        );
        ui.colored_label(
            DIM,
            if save {
                "仅保存当前场景。其余场景读取磁盘版本。"
            } else {
                "预检读取磁盘上的场景和效果，不修改原包。"
            },
        );
        ui.separator();
        ui.collapsing("场景另存、刷新引用与完整构建", |ui| {
            self.publish(ui)
        });
    }

    pub(super) fn release_page(&mut self, ctx: &egui::Context) {
        if self.release.focus != self.doc.id {
            self.release.select(&self.doc.id);
        }
        if let Some(rx) = &self.release.pending {
            match rx.try_recv() {
                Ok(r) => {
                    self.release.pending = None;
                    if let Some(v) = self.message(r) {
                        self.release.report = Some(v);
                        self.note = "预检完成。请将 ZIP 单独放进世界的 datapacks，避免同命名空间的包同时启用。".into();
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(60))
                }
                Err(_) => {
                    self.release.pending = None;
                    self.error = Some("预检线程中断".into());
                }
            }
        }
        egui::SidePanel::left("release-scenes")
            .exact_width(if ctx.content_rect().width() < 1080. {
                272.
            } else {
                304.
            })
            .resizable(false)
            .frame(Frame::NONE.fill(BG).inner_margin(18.))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.add_enabled_ui(self.job.is_none(), |ui| self.scene_picker(ui));
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP).inner_margin(20.))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.set_min_width(ui.available_width().max(20.));
                    if let Some(report) = &self.release.report {
                        if publication_report(ui, report, self.job.is_none()) {
                            let r = self.write_publication();
                            self.message(r);
                        }
                    } else {
                        ui.add_space(24.);
                        ui.colored_label(MINT, "MCFX    /    JAVA 1.21.8");
                        ui.label(RichText::new("从工程到游戏").size(27.).strong());
                        ui.add_space(12.);
                        for (i, (title, hint)) in [
                            (
                                "选择场景",
                                "勾选正式版本。未启用的片段和未选中的草稿会留在工程里。",
                            ),
                            (
                                "预检发布内容",
                                "自动收集效果与预算配置，复用相同帧，估算加载后的堆用量。",
                            ),
                            (
                                "导出游戏 ZIP",
                                "核对结果后导出到工程的 dist/mcfx，复制播放命令进游戏测试。",
                            ),
                        ]
                        .iter()
                        .enumerate()
                        {
                            card(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.colored_label(MINT, format!("0{}", i + 1));
                                    ui.strong(*title);
                                });
                                ui.colored_label(DIM, *hint);
                            });
                        }
                        if self.release.pending.is_some() {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("正在分析发布内容…");
                            });
                        }
                    }
                    if let Some(e) = &self.error {
                        ui.colored_label(Color32::LIGHT_RED, e);
                    }
                });
            });
    }

    #[cfg(test)]
    pub(super) fn preview_publication(&mut self) -> Result<()> {
        self.release.select(&self.doc.id);
        self.release.compare = true;
        self.release.report = Some(inspect(
            self.project.as_ref().unwrap(),
            &self.release.ids(),
            self.release.heap,
            true,
        )?);
        self.note = "预检完成。部署时仅启用同一命名空间的一份数据包。".into();
        Ok(())
    }
}

fn card(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(BG)
        .corner_radius(8.)
        .inner_margin(14.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().max(20.));
            contents(ui);
        });
}

fn number(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap_or(0)
}

fn heap_bar(ui: &mut Ui, label: &str, cost: &Value, max: u64) {
    let heap = number(cost, "heap_mib");
    let estimate = number(cost, "estimated_heap_mib");
    let color = match cost["risk"].as_str() {
        Some("over") => Color32::from_rgb(253, 131, 111),
        Some("tight") => AMBER,
        _ => MINT,
    };
    ui.horizontal(|ui| {
        ui.add_sized([96., 25.], egui::Label::new(label));
        let (r, _) = ui.allocate_exact_size(
            vec2((ui.available_width() - 118.).max(40.), 12.),
            Sense::hover(),
        );
        let g = ui.painter();
        g.rect_filled(r, 4., EDGE);
        let x = |n: u64| r.left() + r.width() * n as f32 / max as f32;
        g.rect_filled(
            Rect::from_min_max(r.min, pos2(x(estimate), r.bottom())),
            4.,
            color,
        );
        for limit in [heap * 3 / 4, heap] {
            g.line_segment(
                [
                    pos2(x(limit), r.top() - 3.),
                    pos2(x(limit), r.bottom() + 3.),
                ],
                Stroke::new(1.5_f32, PAPER),
            );
        }
        ui.colored_label(color, format!("  {estimate} MiB"));
    });
}

fn publication_report(ui: &mut Ui, plan: &Value, ready: bool) -> bool {
    let mut write = false;
    let load = &plan["load"];
    let full = &plan["full_load"];
    let heap = number(load, "heap_mib");
    let patterns = plan["patterns"].as_object().unwrap();
    let scenes = plan["scenes"].as_array().unwrap();
    let path = Path::new(plan["path"].as_str().unwrap());
    let filename = path.file_name().unwrap().to_string_lossy();
    ui.horizontal(|ui| {
        ui.label(RichText::new("发布预检").size(23.).strong());
        ui.colored_label(
            MINT,
            format!("{}   /   1.21.8", plan["namespace"].as_str().unwrap()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(ready, |ui| {
                write = accent(ui, "导出游戏 ZIP");
            });
            if ui
                .button("复制路径")
                .on_hover_text(path.display().to_string())
                .clicked()
            {
                ui.ctx().copy_text(path.display().to_string());
            }
        });
    });
    ui.add(egui::Label::new(RichText::new(format!("dist/mcfx/{filename}")).color(DIM)).truncate())
        .on_hover_text(path.display().to_string());
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("加载后堆用量预估");
            let (color, risk) = match load["risk"].as_str() {
                Some("over") => (Color32::LIGHT_RED, "达到或超过上限，建议拆包"),
                Some("tight") => (AMBER, "余量不足 25%，建议减量"),
                _ => (MINT, "预留空间充足"),
            };
            ui.colored_label(color, risk);
            if load["extrapolated"] == true {
                ui.colored_label(AMBER, "超出实测范围");
            }
        });
        let max = heap
            .max(number(full, "estimated_heap_mib"))
            .max(number(load, "estimated_heap_mib"));
        if !full.is_null() {
            heap_bar(ui, "全部粒子", full, max);
        }
        heap_bar(ui, "本次发布", load, max);
        ui.colored_label(
            DIM,
            format!(
                "竖线标记 75% 与上限 {heap} MiB。参考原版空服回收后用量，实际启动峰值可能更高。"
            ),
        );
        if let Some(err) = plan["comparison_error"].as_str() {
            ui.colored_label(AMBER, "未选内容有错误，已跳过全量对比。悬停查看原因。")
                .on_hover_text(err);
        }
    });
    card(ui, |ui| {
        let stats = [
            ("静态命令", number(load, "commands").to_string()),
            ("粒子命令", number(load, "particle_commands").to_string()),
            ("函数文件", number(load, "functions").to_string()),
            (
                "解压后",
                format!(
                    "{:.1} MiB",
                    number(plan, "uncompressed_bytes") as f64 / 1048576.
                ),
            ),
        ];
        ui.columns(stats.len(), |cols| {
            for (col, (title, value)) in cols.iter_mut().zip(stats) {
                col.colored_label(DIM, title);
                col.label(RichText::new(value).size(20.).strong());
            }
        });
        if !full.is_null() {
            let all = number(full, "commands");
            let count = number(load, "commands");
            if all >= count && all > 0 {
                ui.colored_label(
                    MINT,
                    format!(
                        "比全部粒子函数少 {} 条命令    ·    减少 {:.1}%",
                        all - count,
                        100. * (all - count) as f64 / all as f64
                    ),
                );
            }
        }
        let shared = number(plan, "shared_particle_commands");
        if shared > 0 {
            ui.colored_label(MINT, format!("跨场景复用省去 {shared} 条粒子命令"));
        }
    });
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "已收集    {} 个场景    /    {} 个效果",
                scenes.len(),
                patterns.len()
            ));
            ui.colored_label(DIM, "包含引用的预算设置");
        });
        for scene in scenes {
            let command = scene["spawn"].as_str().unwrap();
            ui.horizontal(|ui| {
                if ui.button("复制播放命令").clicked() {
                    ui.ctx().copy_text(command.into());
                }
                ui.add(egui::Label::new(RichText::new(command).color(MINT).monospace()).truncate())
                    .on_hover_text(command);
            });
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(DIM, "引用");
                for dep in scene["patterns"].as_array().unwrap() {
                    let name = dep.as_str().unwrap();
                    let count = patterns[name].as_array().unwrap().len();
                    let text = if count > 1 {
                        format!("{name} × {count}")
                    } else {
                        name.to_owned()
                    };
                    ui.colored_label(PALETTE[5], text).on_hover_text(format!(
                        "{} 个场景引用\n{}",
                        count,
                        plan["dependencies"][name]["sha256"].as_str().unwrap_or("")
                    ));
                }
            });
        }
        let skipped = |key: &str| {
            plan[key]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
        };
        let (s, p) = (skipped("omitted_scenes"), skipped("omitted_patterns"));
        ui.collapsing(
            format!("已排除    {} 个场景    /    {} 个效果", s.len(), p.len()),
            |ui| {
                if !s.is_empty() {
                    ui.label(format!("场景    {}", s.join("  ·  ")));
                }
                if !p.is_empty() {
                    ui.label(format!("效果    {}", p.join("  ·  ")));
                }
                ui.colored_label(
                    DIM,
                    "另排除未启用片段、单效果播放入口、物品、姿势和自定义函数。源文件保持不变。",
                );
            },
        );
    });
    write
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_is_read_only_and_changed_dependencies_block_export() -> Result<()> {
        let dir = super::super::super::test_directory("release-revision")?;
        fs::create_dir_all(dir.join("src/demo"))?;
        fs::write(
            dir.join("project.json"),
            r#"{"id":"demo","namespace":"demo","datapack":"src/demo","minecraft_version":"1.21.8"}"#,
        )?;
        fs::write(
            dir.join("src/demo/pack.mcmeta"),
            r#"{"pack":{"pack_format":81}}"#,
        )?;
        let mut p = Project::open(&dir)?;
        p.save("fall", FALL, None)?;
        let mut doc = Scene::empty("impact");
        doc.clips.push(Clip::new("fall", 3));
        let original = p.save_scene(&doc, None)?;
        let mut flow = Flow::start(dir.join("MCFX"), Some(p.clone()))?;
        flow.open(&dir.join("content/mcfx-scenes/impact.scene.json"))?;
        flow.move_to(Step::Publish);
        flow.release.select("impact");
        let check = |f: &mut Flow| -> Result<PathBuf> {
            f.preflight()?;
            let report = f.release.pending.take().unwrap().recv()??;
            let path = PathBuf::from(report["path"].as_str().unwrap());
            f.release.report = Some(report);
            Ok(path)
        };
        let old = check(&mut flow)?;
        assert_eq!(p.read_scene("impact")?, original);
        assert!(!dir.join("dist").exists());
        fs::write(
            dir.join("content/mcfx/fall.mcfx.json"),
            [FALL, b"\n"].concat(),
        )?;
        flow.write_publication()?;
        assert!(
            flow.job
                .take()
                .unwrap()
                .recv()?
                .unwrap_err()
                .to_string()
                .contains("重新预检")
        );
        assert!(!old.exists());
        let new = check(&mut flow)?;
        assert_ne!(new, old);
        flow.write_publication()?;
        flow.job.take().unwrap().recv()??;
        p.publication(&["impact".into()], DEFAULT_HEAP, false)?
            .write(&new, true)?;
        assert!(!dir.join("src/demo/data").exists());
        flow.invalidate();
        assert!(flow.write_publication().is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
