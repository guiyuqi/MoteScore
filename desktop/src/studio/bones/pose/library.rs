use super::*;
pub(super) struct Payload(pub String);
impl Editor {
    pub(super) fn insert(&mut self, s: &mut Skeleton, root: &Path, id: &str, t: u32, d: u32) {
        let result = (|| -> anyhow::Result<()> {
            let asset = PoseAsset::open(root, id)?;
            let mut copy = s.clone();
            let mut c = Instance::new(&asset.label, asset.motion, t, d);
            if self.linked {
                c.source = Some(id.into())
            }
            copy.edit_animation().clips.push(c);
            copy.validate(d)?;
            self.clip = copy.edit_animation().clips.len() - 1;
            self.scroll = self.clip.saturating_sub(2);
            *s = copy;
            Ok(())
        })();
        self.status = result.map_or_else(|e| e.to_string(), |_| format!("已从第 {t} 刻插入 {id}"));
    }
    pub(super) fn library(&mut self, ui: &mut Ui, s: &mut Skeleton, t: u32, d: u32, root: &Path) {
        ui.small("保存基础姿态轨、根变换和动态约束。旧版程序动作保留在动作页。");
        ui.horizontal(|ui| {
            ui.label("ID");
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .hint_text("小写字母、数字、下划线")
                    .desired_width(165.),
            );
        });
        let mut refresh = false;
        ui.horizontal_wrapped(|ui| {
            let save = button(ui, "另存动作片段");
            let replace = self.source.as_ref().is_some_and(|src| src.id == self.name)
                && button(ui, "更新源动作");
            if save || replace {
                let result = (|| -> anyhow::Result<PoseAsset> {
                    let asset = PoseAsset {
                        format: "mcfx-motion-v1".into(),
                        id: self.name.clone(),
                        label: self
                            .source
                            .as_ref()
                            .filter(|v| v.id == self.name)
                            .map_or_else(|| self.name.clone(), |s| s.label.clone()),
                        motion: s.motion(d)?,
                    };
                    asset.save(root, if replace { self.source.as_ref() } else { None })?;
                    Ok(asset)
                })();
                self.status = match result {
                    Ok(a) => {
                        self.source = Some(a);
                        refresh = true;
                        "动作片段已写入工程库".into()
                    }
                    Err(e) => e.to_string(),
                };
            }
            refresh |= button(ui, "刷新");
        });
        if refresh || self.assets.is_empty() {
            match PoseAsset::list(root) {
                Ok(a) => self.assets = a,
                Err(e) => self.status = e.to_string(),
            }
        }
        let link = ui
            .checkbox(&mut self.linked, "插入关联引用")
            .on_hover_text("工程打开与构建时读取最新源。独立工程保留插入时的快照。");
        hit(link, "插入关联引用");
        ui.small("拖到底部时间轴，或单击插入。编辑源会替换当前基础姿态。");
        for id in self.assets.clone() {
            ui.horizontal(|ui| {
                let r = ui.add(egui::Button::new(&id).sense(Sense::click_and_drag()));
                r.dnd_set_drag_payload(Payload(id.clone()));
                if hit(r, &format!("插入动作 {id}")) {
                    self.insert(s, root, &id, t, d)
                }
                if ui.small_button("编辑源").clicked() {
                    let result = (|| -> anyhow::Result<PoseAsset> {
                        let asset = PoseAsset::open(root, &id)?;
                        let mut copy = s.clone();
                        copy.edit_animation();
                        let m = copy.motion(d)?;
                        anyhow::ensure!(
                            asset.motion.ids == m.ids
                                && asset.motion.parents == m.parents
                                && asset.motion.duration <= d,
                            "需要相同的骨架及足够的时长"
                        );
                        copy.edit_animation().take = asset.motion.take.clone();
                        copy.validate(d)?;
                        *s = copy;
                        Ok(asset)
                    })();
                    self.status = match result {
                        Ok(a) => {
                            self.name = id;
                            self.source = Some(a);
                            "编辑基础姿态后点「更新源动作」写回".into()
                        }
                        Err(e) => e.to_string(),
                    };
                }
            });
        }
        let Some(a) = s.animation.as_mut() else {
            return;
        };
        if a.clips.is_empty() {
            return;
        }
        self.clip = self.clip.min(a.clips.len() - 1);
        ui.separator();
        selector(ui, "片段", &mut self.clip, a.clips.len());
        let k = self.clip;
        let c = &mut a.clips[self.clip];
        ui.label(&c.label);
        if let Some(id) = c.source.clone() {
            ui.horizontal(|ui| {
                if button(ui, "同步快照") {
                    match PoseAsset::open(root, &id) {
                        Ok(asset) => {
                            c.motion = asset.motion;
                            self.status = "已从源动作同步".into()
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
                if button(ui, "解除关联") {
                    c.source = None
                }
            });
        }
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut c.start)
                    .range(0..=c.end - 1)
                    .prefix("起 "),
            );
            ui.add(
                DragValue::new(&mut c.end)
                    .range(c.start + 1..=d)
                    .prefix("止前 "),
            );
            ui.checkbox(&mut c.repeat, "循环");
            ui.checkbox(&mut c.reverse, "倒放");
        });
        number(ui, "倍速", &mut c.speed, 0.01, 16.);
        number(ui, "权重", &mut c.weight, 0., 1.);
        ui.horizontal(|ui| {
            ui.add(DragValue::new(&mut c.fade_in).range(0..=d).prefix("淡入 "));
            ui.add(DragValue::new(&mut c.fade_out).range(0..=d).prefix("淡出 "));
        });
        ui.collapsing("局部遮罩 · 留空时应用全身", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (j, b) in a.parts.iter().enumerate() {
                    let on = c.mask.contains(&j);
                    if ui.selectable_label(on, &b.name).clicked() {
                        if on {
                            c.mask.retain(|&p| p != j)
                        } else {
                            c.mask.push(j)
                        }
                    }
                }
            });
        });
        let (auto, remove) = ui
            .horizontal_wrapped(|ui| (button(ui, "自动过渡"), button(ui, "移除片段")))
            .inner;
        if remove {
            a.clips.remove(k);
        } else if auto {
            self.status = match s.suggest_transition(k, d) {
                Ok((enter, exit)) => {
                    let c = &mut s.edit_animation().clips[k];
                    c.fade_in = enter;
                    c.fade_out = exit;
                    format!("已比较接缝位移和转角。淡入 {enter} 刻，淡出 {exit} 刻，可撤销")
                }
                Err(e) => e.to_string(),
            };
        }
    }
    pub(in crate::studio::bones) fn analyze(
        &mut self,
        ui: &mut Ui,
        s: &Skeleton,
        d: u32,
    ) -> Option<u32> {
        let mut seek = None;
        if button(ui, "检查姿态与接缝") {
            match s.analyze_poses(d) {
                Ok(metrics) => {
                    self.metrics = Some((s.clone(), d, metrics));
                    self.status.clear()
                }
                Err(e) => self.status = e.to_string(),
            }
        }
        if let Some((old, len, m)) = &self.metrics
            && old == s
            && *len == d
        {
            for (label, (value, tick, j), unit, limit) in [
                ("最大角速度", m.angular, "°/刻", 30.),
                ("关节步幅", m.jump, "格/刻", 0.6),
                ("最大折角", m.fold, "°", 155.),
                ("目标偏差", m.miss, "格", 0.05),
                ("锁定滑移", m.drift, "格", 0.02),
                ("首尾角差", (m.seam.0, d - 1, m.seam.1), "°", 8.),
            ] {
                let col = if value > limit { Color32::GOLD } else { MINT };
                if ui
                    .link(
                        egui::RichText::new(format!("{label}　{value:.3} {unit} · {tick}t"))
                            .color(col),
                    )
                    .on_hover_text(title(s, j))
                    .clicked()
                {
                    seek = Some(tick)
                }
            }
            ui.small(
                "在骨架空间逐刻测量。锁定滑移取满权重期间与目标的距离。非循环作品可忽略首尾角差。",
            );
        }
        seek
    }
}
