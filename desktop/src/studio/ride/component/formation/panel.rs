use super::*;

impl Desk {
    pub(in crate::studio::ride::component) fn panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        c: &Definition,
    ) -> Result<()> {
        self.sync(c, app.tick);
        ui.horizontal_wrapped(|ui| {
            if button(ui, "返回组件") {
                self.open = false
            }
            ui.colored_label(MINT, "分合与转场");
            if !c.instances.is_empty() && button(ui, "检查留白") {
                self.review = true;
                self.open = false
            }
        });
        if !self.open {
            self.cancel();
            app.running = false;
            return Ok(());
        }
        if !self.warning.is_empty() {
            ui.colored_label(GOLD, &self.warning);
        }
        let mut score = c.formation.clone().unwrap_or_default();
        let old = score.clone();
        let mut i = score
            .clips
            .iter()
            .position(|a| a.id == self.clip)
            .unwrap_or_default();
        if !score.clips.is_empty() {
            let before = i;
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("swarm_clip").width(158.).show_index(
                    ui,
                    &mut i,
                    score.clips.len(),
                    |i| {
                        let a = &score.clips[i];
                        format!("{} · {}–{}", a.id, a.start, a.end)
                    },
                );
                ui.checkbox(&mut self.looping, "段循环")
                    .on_hover_text("播放时在所选片段内循环");
            });
            if before != i {
                let a = &score.clips[i];
                self.select(a, a.start);
                app.jump(a.start);
            }
            ui.horizontal_wrapped(|ui| {
                hit(ui.selectable_value(&mut self.group, false, "造型"), "造型");
                hit(ui.selectable_value(&mut self.group, true, "分组"), "分组");
                ui.checkbox(&mut self.paths, "轨迹");
                hit(
                    ui.checkbox(&mut self.solo, "独奏")
                        .on_hover_text("仅在视口显示选中成员，导出保持完整"),
                    "群体独奏",
                );
            });
        }
        self.cache(app, c)?;
        ui.separator();
        let locked = score.clips.get(i).is_some_and(|a| protected(c, a));
        if locked {
            ui.colored_label(GOLD, "片段含锁定或隐藏成员，仅供查看。");
        }
        let edit = if self.group {
            self.members(ui, app, c, &mut score, i)
        } else {
            ui.add_enabled_ui(!locked, |ui| self.shape(ui, app, &mut score, i))
                .inner
        };
        if self.selected.is_empty() {
            self.solo = false;
        }
        if let Err(e) = edit {
            self.warning = format!("{e:#}");
            app.message = self.warning.clone();
            return Ok(());
        }
        if score != old {
            match set(&mut app.doc, c, score) {
                Ok(()) => {
                    self.warning.clear();
                    app.running = false;
                    app.message = "已更新队形 · Ctrl+Z 撤销".into();
                }
                Err(e) => {
                    self.warning = format!("{e:#}");
                    app.message = self.warning.clone();
                }
            }
        }
        if c.encounter.is_some() {
            ui.colored_label(GOLD, "仍使用原交会修正。改队形后建议重新试算。");
        }
        ui.small(format!(
            "峰值 {} 点 · 避让在队形之后执行",
            app.effect.counts.peak
        ));
        Ok(())
    }
    fn members(
        &mut self,
        ui: &mut Ui,
        app: &mut Studio,
        c: &Definition,
        s: &mut Score,
        i: usize,
    ) -> Result<()> {
        ui.small("在视口点选或拉框 · Shift 加选 · Alt 旋转");
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("已选 {} 份", self.selected.len()));
            if button(ui, "全选") {
                self.selected = enabled(c)
            }
            if button(ui, "清空") {
                self.selected.clear()
            }
            if let Some(a) = s.clips.get(i)
                && button(ui, "本队")
            {
                self.select(a, app.tick)
            }
        });
        let op = ui
            .horizontal_wrapped(|ui| {
                if button(ui, "新建片段") {
                    return Some(Action::Create);
                }
                if !s.clips.is_empty() {
                    if button(ui, "此处分队") {
                        return Some(Action::Split);
                    }
                    if button(ui, "此处合队") {
                        return Some(Action::Merge);
                    }
                }
                None
            })
            .inner;
        if let Some(op) = op {
            *s = splice(c, duration(&app.doc), app.tick, &self.selected, i, op)?;
            self.select(
                &s.clips[s.clips.len() - if op == Action::Split { 2 } else { 1 }],
                app.tick,
            );
            self.group = false;
            return Ok(());
        }
        if s.clips.is_empty() {
            ui.small("选好成员，将播放头移到起点，点「新建片段」从当前姿态排成一行。");
        } else {
            ui.small("分队选本队一部分，合队选各整队。分合会替换所涉片段从当前刻起的动作，可能改变上一段的插值。");
        }
        let available = enabled(c);
        ui.horizontal_wrapped(|ui| {
            for (j, id) in names(c).enumerate() {
                let mut on = self.selected.contains(id);
                let label = if j == 0 {
                    format!("{id} · 源")
                } else {
                    id.to_string()
                };
                let response =
                    ui.add_enabled(available.contains(id), egui::Checkbox::new(&mut on, label));
                if hit(
                    response.on_disabled_hover_text("请先开启并解锁副本"),
                    &format!("分组选取 {id}"),
                ) {
                    if on {
                        self.selected.insert(id.to_string());
                    } else {
                        self.selected.remove(id);
                    }
                }
            }
        });
        let Some(a) = s.clips.get_mut(i) else {
            return Ok(());
        };
        ui.separator();
        ui.small("固定槽位 · 从 1 开始，0 自动匹配");
        let locked = protected(c, a);
        let slots = &self.maps[i]["assignments"][self.key]["slots"];
        for (j, id) in a.members.iter().enumerate() {
            let mut slot = a.pins.get(id).map_or(0, |n| n + 1);
            ui.horizontal_wrapped(|ui| {
                let target = slots[j]
                    .as_u64()
                    .map_or("—".into(), |v| (v + 1).to_string());
                if ui
                    .add_enabled(
                        !locked,
                        DragValue::new(&mut slot)
                            .prefix("固定 ")
                            .range(0..=a.members.len()),
                    )
                    .changed()
                {
                    if slot == 0 {
                        a.pins.remove(id);
                    } else {
                        a.pins.insert(id.clone(), slot - 1);
                    }
                }
                ui.label(format!("{id} → {target}"));
            });
        }
        Ok(())
    }

    fn shape(&mut self, ui: &mut Ui, app: &mut Studio, s: &mut Score, i: usize) -> Result<()> {
        let n = duration(&app.doc);
        let a = &mut s.clips[i];
        let mut j = self.key.min(a.keys.len() - 1);
        let before = j;
        let mut locate = false;
        ui.horizontal_wrapped(|ui| {
            if button(ui, "首帧") {
                j = 0;
                locate = true
            }
            if button(ui, "段中") {
                app.jump((a.start + a.end) / 2)
            }
            if button(ui, "末帧") {
                j = a.keys.len() - 1;
                locate = true
            }
            ComboBox::from_id_salt("swarm_key").width(120.).show_index(
                ui,
                &mut j,
                a.keys.len(),
                |l| {
                    let k = &a.keys[l];
                    format!("{} 刻 · {}", a.start + k.tick, form(k))
                },
            );
        });
        if j != before || locate {
            self.key = j;
            self.point = 0;
            app.jump(a.start + a.keys[j].tick)
        }
        let (lo, hi) = bounds(a, j);
        let key = &mut a.keys[j];
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    j > 0,
                    DragValue::new(&mut key.tick)
                        .prefix("段内 ")
                        .suffix(" 刻")
                        .range(lo..=hi),
                )
                .changed()
            {
                app.jump(a.start + key.tick)
            }
            if button(ui, "定位") {
                app.jump(a.start + key.tick)
            }
            if button(ui, "复制到此刻") {
                return Some(true);
            }
            if j > 0 && button(ui, "删帧") {
                return Some(false);
            }
            None
        })
        .inner
        .map(|insert| -> Result<()> {
            if insert {
                ensure!(
                    (a.start..=a.end).contains(&app.tick),
                    "请把播放头移至片段内"
                );
                let mut k = a.keys[j].clone();
                k.tick = app.tick - a.start;
                j = a.keys.partition_point(|p| p.tick < k.tick);
                ensure!(
                    a.keys.get(j).is_none_or(|p| p.tick != k.tick),
                    "已有关键帧，请换一刻"
                );
                a.keys.insert(j, k);
            } else {
                a.keys.remove(j);
                j -= 1;
                app.jump(a.start + a.keys[j].tick);
            }
            self.key = j;
            self.point = 0;
            Ok(())
        })
        .transpose()?;
        let key = &mut a.keys[j];
        ui.horizontal_wrapped(|ui| {
            for (form, label) in FORMS {
                if hit(
                    ui.selectable_label(key.form == form, label),
                    &format!("队形{label}"),
                ) && key.form != form
                {
                    new_form(key, form, a.members.len());
                    app.jump(a.start + key.tick);
                    self.point = 0;
                }
            }
        });
        if app.tick != a.start + key.tick {
            ui.small(format!(
                "正在编辑第 {} 刻 · 点「定位」拖动造型",
                a.start + key.tick
            ));
        } else {
            ui.small("拖金色组心或方点 · Ctrl 调高 · Shift 吸附");
        }
        ui.push_id(("swarm_pose", i, j), |ui| {
            vector(ui, &mut key.offset);
            if key.form == "offset" {
                ui.small("在每位成员原轨迹的基础上加上此偏移。");
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut key.yaw)
                        .prefix("转角 ")
                        .suffix("°")
                        .speed(0.5)
                        .range(-3600.0..=3600.),
                );
                if matches!(&*key.form, "line" | "vee" | "ring") {
                    ui.add(
                        DragValue::new(&mut key.spacing)
                            .prefix(if key.form == "ring" {
                                "半径 "
                            } else {
                                "间隔 "
                            })
                            .speed(0.02)
                            .range(0.01..=64.),
                    );
                }
                if key.form != "custom" {
                    ui.add(
                        DragValue::new(&mut key.density)
                            .prefix("疏密 ")
                            .speed(0.01)
                            .range(0.25..=4.),
                    )
                    .on_hover_text("1 为等距，大于 1 向起点集中");
                }
                if matches!(&*key.form, "guide" | "ring") {
                    ui.add(
                        DragValue::new(&mut key.phase)
                            .prefix("相位 ")
                            .speed(0.01)
                            .range(-8.0..=8.),
                    )
                    .on_hover_text("圆环按圈数旋转，引导线按全长平移，越过端点沿切线延伸");
                }
            });
            if matches!(&*key.form, "guide" | "custom") {
                self.point = self.point.min(key.points.len() - 1);
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("swarm_point").width(98.).show_index(
                        ui,
                        &mut self.point,
                        key.points.len(),
                        |l| format!("局部点 {}", l + 1),
                    );
                    if key.form == "guide" {
                        if key.points.len() < 64 && button(ui, "后插点") {
                            let p = key.points[self.point];
                            let q = key.points.get(self.point + 1).copied().map_or_else(
                                || plus(p, minus(p, key.points[self.point - 1])),
                                |next| plus(next, p).map(|v| v * 0.5),
                            );
                            self.point += 1;
                            key.points.insert(self.point, q);
                        }
                        if key.points.len() > 2 && button(ui, "减点") {
                            key.points.remove(self.point);
                            self.point = self.point.min(key.points.len() - 1);
                        }
                    }
                });
                vector(ui, &mut key.points[self.point]);
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} 份 · 匹配", a.members.len()));
            ComboBox::from_id_salt("swarm_assignment")
                .width(123.)
                .selected_text(
                    MODES
                        .iter()
                        .find(|q| q.0 == a.matching)
                        .map_or("自动", |q| q.1),
                )
                .show_ui(ui, |ui| {
                    for (id, title) in MODES {
                        ui.selectable_value(&mut a.matching, id.into(), title);
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            let span = a.end - a.start;
            let mut start = a.start;
            if ui
                .add(
                    DragValue::new(&mut start)
                        .prefix("起 ")
                        .range(0..=n - 1 - span),
                )
                .changed()
            {
                move_clip(a, start);
            }
            let mut end = a.end;
            if ui
                .add(
                    DragValue::new(&mut end)
                        .prefix("止 ")
                        .range(a.start + a.keys.len() as u32 - 1..=n - 1),
                )
                .changed()
            {
                let anchor = a.start;
                stretch(a, anchor, end);
            }
            ui.add(
                DragValue::new(&mut a.blend)
                    .prefix("淡入出 ")
                    .range(0..=(a.end - a.start) / 2),
            )
            .on_hover_text("首尾各用指定刻数与原轨迹平滑混合");
        });
        ui.horizontal_wrapped(|ui| -> Result<()> {
            if button(ui, "复制片段") {
                let k = duplicate(s, i, n)?;
                let new = &s.clips[k];
                self.select(new, new.start);
                app.jump(new.start);
            } else if button(ui, "删除片段") {
                s.clips.remove(i);
                self.group = s.clips.is_empty();
                self.clip.clear();
                self.selected.clear();
                self.looping = false;
                self.solo = false;
            }
            Ok(())
        })
        .inner
    }
}
