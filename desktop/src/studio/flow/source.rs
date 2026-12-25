//! Suspend the entire authoring workspace while editing one shared Pattern.
use super::*;
pub(super) struct Revision {
    pub doc: Scene,
    pub source: Option<(String, Arc<Source>)>,
}

impl Flow {
    fn replace_pattern(&mut self, bytes: Vec<u8>, policy: Policy) -> Result<()> {
        let id = self.doc.clips[self.selected].effect.clone();
        let old = self.lib[&id].clone();
        let bytes = match &self.project {
            Some(p) => p.resolve_behaviors(bytes)?,
            None => bytes,
        };
        let src = Arc::new(Source::new(&id, bytes, policy)?);
        let mut proposed = self.lib.clone();
        proposed.insert(id.clone(), src.clone());
        self.doc.validate(&proposed)?;
        let count = self.doc.clips.iter().filter(|c| c.effect == id).count();
        if let Some(p) = &mut self.project {
            // Writing a project source affects all scenes on disk. Validate
            // against this proposal before asking the revision-checked writer.
            let mut current = Project::open(&p.root)?;
            let original = current.raw_effect(&id)?;
            ensure!(
                current.resolve_behaviors(original.clone())? == old.bytes,
                "源文件或共享行为已修改，请返回主轨刷新引用"
            );
            let budget = current.read_policy(&id)?;
            ensure!(
                budget
                    .as_deref()
                    .map(Policy::parse)
                    .transpose()?
                    .unwrap_or_default()
                    == old.policy,
                "外部预算已修改，请返回主轨刷新引用"
            );
            for name in &current.scenes {
                let scene = Scene::parse(&current.read_scene(name)?)?;
                if scene.clips.iter().any(|c| c.effect == id) {
                    let mut lib = current.scene_library(&scene)?;
                    lib.insert(id.clone(), src.clone());
                    scene
                        .validate(&lib)
                        .with_context(|| format!("场景 {name} 也引用这个 Pattern"))?;
                }
            }
            current.save_with_policy(
                &id,
                &src.bytes,
                Some(&original),
                &src.policy,
                budget.as_deref(),
            )?;
            *p = current;
            self.undo.retain(|r| r.doc.validate(&proposed).is_ok());
            self.note = format!("已写回工程源 {id}，更新本场景 {count} 个引用。请重新构建。");
        } else {
            if self.undo.len() >= 60 {
                self.undo.remove(0);
            }
            self.undo.push(Revision {
                doc: self.doc.clone(),
                source: Some((id.clone(), old)),
            });
            self.note =
                format!("已更新 {id} 的 {count} 个引用。Ctrl+Z 撤销，Ctrl+S 保存独立场景。");
        }
        self.redo.clear();
        self.lib = proposed;
        self.invalidate();
        Ok(())
    }
}

impl Studio {
    pub(super) fn enter_pattern(&mut self) -> Result<()> {
        let flow = self.workflow.as_ref().context("没有主轨")?;
        ensure!(
            flow.job.is_none() && !flow.observer.busy(),
            "等待当前任务完成后再编辑源"
        );
        let c = flow.doc.clips.get(flow.selected).context("请先选中片段")?;
        let src = &flow.lib[&c.effect];
        let mut editor = Self::fresh()?;
        editor.root = self.root.clone();
        editor.invert_x = self.invert_x;
        editor.load_configured(&src.bytes, src.policy.clone())?;
        editor.workspace.project = flow.project.clone();
        editor.undo.clear();
        editor.redo.clear();
        editor.running = false;
        let local = c.first + (flow.tick.saturating_sub(c.start).min(c.span() - 1) % c.length);
        editor.seek(local);
        editor.message = "正在编辑共享源，场景里的片段变换和自动化会在返回后叠加。".into();
        let parent = std::mem::replace(self, editor);
        self.parent = Some(Box::new(parent));
        Ok(())
    }
    pub(in crate::studio) fn leave_pattern(&mut self, apply: bool) -> Result<()> {
        ensure!(self.exporting.is_none(), "请等待导出结束");
        if apply && self.dirty() {
            ensure!(
                self.can_render() && self.sketch.as_ref().is_none_or(|s| !s.active()),
                "请先完成当前绘制或编辑"
            );
            if let Some(i) = self.mount_source {
                self.write_mount(i)?;
            } else if self.parent.as_ref().is_some_and(|p| p.workflow.is_none()) {
                self.apply_child()?;
            } else {
                let bytes = source_bytes(&self.doc)?;
                let f = self
                    .parent
                    .as_mut()
                    .and_then(|p| p.workflow.as_mut())
                    .context("主轨会话已失效")?;
                f.replace_pattern(bytes, self.perf.policy.clone())?;
            }
        }
        let mut parent = self.parent.take().context("找不到原场景")?;
        parent.invert_x = self.invert_x;
        if let Some(f) = parent.workflow.as_mut() {
            f.clock = Instant::now();
            f.running = false;
        }
        *self = *parent;
        Ok(())
    }
    pub(in crate::studio) fn return_bar(&mut self, ctx: &egui::Context) {
        let parent = self.parent.as_ref().unwrap();
        let Some(f) = parent
            .workflow
            .as_ref()
            .filter(|_| self.mount_source.is_none())
        else {
            let linked = self.workspace.opened.is_some();
            egui::TopBottomPanel::top("child-return")
                .exact_height(42.)
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        if accent(
                            ui,
                            if linked {
                                "写回工程并返回"
                            } else {
                                "应用并返回作品"
                            },
                        ) {
                            self.return_choice = Some(true);
                        }
                        if linked
                            && let Some(p) = &parent.workspace.project
                            && ui.button("预估影响").clicked()
                        {
                            self.message = match p
                                .pattern_impact(self.doc["id"].as_str().unwrap_or(""), &self.doc)
                            {
                                Ok(v) => format!(
                                    "已保存引用 {} 份 · 每刻峰值 / 总量  {}",
                                    v.len(),
                                    v.iter()
                                        .map(|r| format!(
                                            "{}  {}→{} / {}→{}",
                                            r.id, r.peak[0], r.peak[1], r.total[0], r.total[1]
                                        ))
                                        .collect::<Vec<_>>()
                                        .join("   ")
                                ),
                                Err(e) => format!("无法更新 {e:#}"),
                            };
                        }
                        if ui.button("放弃并返回").clicked() {
                            self.confirm_return = true;
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "{}  /  第 {} 刻  /  {}  ·  {}",
                                    parent.doc["label"].as_str().unwrap_or("原作品"),
                                    parent.tick,
                                    self.doc["label"].as_str().unwrap_or("子图案"),
                                    if linked {
                                        "写回将更新所有工程引用"
                                    } else {
                                        "仅当前实例"
                                    }
                                ))
                                .color(MINT),
                            )
                            .truncate(),
                        );
                    });
                });
            return;
        };
        let id = &f.doc.clips[f.selected].effect;
        let count = f.doc.clips.iter().filter(|c| c.effect == *id).count();
        let title = format!(
            "主轨   /   {}   ·   {} t     /     源 Pattern    {}   × {}",
            f.doc.label, f.tick, id, count
        );
        let project = f.project.is_some();
        egui::TopBottomPanel::top("pattern-return")
            .exact_height(42.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if accent(
                        ui,
                        if project {
                            "写回工程并返回"
                        } else {
                            "应用并返回主轨"
                        },
                    ) {
                        self.return_choice = Some(true);
                    }
                    if ui.button("放弃并返回").clicked() {
                        self.confirm_return = true;
                    }
                    if ui.button("Pattern 参数").clicked() {
                        self.macro_panel = true;
                    }
                    ui.add(egui::Label::new(RichText::new(title).color(MINT)).truncate());
                });
            });
    }
    pub(in crate::studio) fn finish_return(&mut self, ctx: &egui::Context) {
        if self.confirm_return && !self.dirty() {
            self.return_choice = Some(false);
        } else if self.confirm_return {
            let r = egui::Modal::new("pattern-confirm".into()).show(ctx, |ui| {
                ui.heading("返回前应用源图案的修改？");
                let f = self.parent.as_ref().unwrap().workflow.as_ref();
                ui.label(if f.is_none() && self.workspace.opened.is_none() {
                    "只更新这份独立图案。"
                } else if f.is_none_or(|f| f.project.is_some()) {
                    "写回工程会影响其他场景对该源的引用。"
                } else {
                    "只更新当前场景的所有同源片段。"
                });
                ui.horizontal(|ui| {
                    if accent(ui, "应用并返回") {
                        self.return_choice = Some(true);
                    }
                    if ui.button("放弃修改").clicked() {
                        self.return_choice = Some(false);
                    }
                    if ui.button("继续编辑").clicked() {
                        self.confirm_return = false;
                    }
                });
            });
            if r.should_close() {
                self.confirm_return = false;
            }
        }
        if let Some(apply) = self.return_choice.take() {
            self.confirm_return = false;
            if let Err(e) = self.leave_pattern(apply) {
                self.message = format!("仍在编辑源  ·  {e:#}");
            }
            ctx.request_repaint();
        }
    }
}
