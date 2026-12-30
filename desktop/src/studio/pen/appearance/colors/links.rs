use super::*;
use mcfx::effect::stroke::refine::Sweep;

impl Editor {
    fn selection(&mut self, app: &Studio, ui: &mut Ui, m: &Model) -> Vec<String> {
        let list = app.doc["emitters"].as_array().unwrap();
        let all = list
            .iter()
            .filter(|e| e["source"]["kind"] == KIND)
            .collect::<Vec<_>>();
        self.selection.retain(|s| all.iter().any(|e| e["id"] == *s));
        ui.collapsing(
            format!(
                "批量选择 · 当前笔及另 {} 笔",
                self.selection.iter().filter(|s| s.as_str() != m.id).count()
            ),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    if button(ui, "选全部笔触") {
                        self.selection = all
                            .iter()
                            .filter_map(|e| e["id"].as_str().map(str::to_owned))
                            .collect();
                    }
                    if button(ui, "只选当前") {
                        self.selection.clear();
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("binding_rows")
                    .max_height(134.)
                    .show(ui, |ui| {
                        for e in &all {
                            let id = e["id"].as_str().unwrap();
                            if id == m.id {
                                ui.colored_label(
                                    MINT,
                                    format!("✓  {} · 当前", e["label"].as_str().unwrap_or(id)),
                                );
                                continue;
                            }
                            let mut check = self.selection.contains(id);
                            if ui
                                .checkbox(&mut check, e["label"].as_str().unwrap_or(id))
                                .changed()
                            {
                                if check {
                                    self.selection.insert(id.into());
                                } else {
                                    self.selection.remove(id);
                                }
                            }
                        }
                    });
            },
        );
        all.into_iter()
            .filter_map(|e| e["id"].as_str())
            .filter(|&s| self.selection.contains(s) || s == m.id)
            .map(str::to_owned)
            .collect()
    }
    pub(super) fn links(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        m: &mut Model,
        duration: u32,
    ) -> Result<Option<Value>> {
        let ids = self.selection(app, ui, m);
        let score = &m.score;
        let n = ids.len();
        if !m.track.style.is_empty() && score.asset(&self.target).is_none() {
            self.target.clone_from(&m.track.style);
        }
        if !score.assets.is_empty() {
            let selected = score
                .asset(&self.target)
                .map_or("选择外观", |a| a.label.as_str());
            egui::ComboBox::from_id_salt("link_target")
                .selected_text(selected)
                .width(ui.available_width() - 10.)
                .show_ui(ui, |ui| {
                    for a in &score.assets {
                        ui.selectable_value(
                            &mut self.target,
                            a.id.clone(),
                            format!("{} · {}", a.label, a.id),
                        );
                    }
                });
            let mut apply = false;
            let mut detach = false;
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(score.asset(&self.target).is_some(), |ui| {
                    apply = button(ui, &format!("关联 {n} 笔"));
                });
                if ids.iter().any(|s| {
                    app.doc["emitters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|e| e["id"] == *s && e["refine"]["color"]["style"].is_string())
                }) {
                    detach = button(ui, "解除关联");
                }
            });
            if apply || detach {
                self.scope = if apply { Scope::Shared } else { Scope::Local };
                return Ok(Some(palette::bind(
                    &app.doc,
                    &ids,
                    if detach { "" } else { &self.target },
                )?));
            }
            if !self.target.is_empty()
                && score.users(&app.doc, &self.target).is_empty()
                && score.asset(&self.target).is_some()
                && button(ui, "删除未用外观")
            {
                m.score.assets.retain(|a| a.id != self.target);
                self.target.clear();
                return Ok(None);
            }
        }
        let score = &m.score;
        let key = new_id("look", |id| score.asset(id).is_some());
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.label)
                    .hint_text("新外观名称")
                    .desired_width(156.)
                    .char_limit(64),
            );
        });
        let name = if self.label.trim().is_empty() {
            format!("共享外观 {}", score.assets.len() + 1)
        } else {
            self.label.trim().into()
        };
        let (mut extract, mut create) = (false, false);
        ui.horizontal_wrapped(|ui| {
            extract = button(ui, "提取共同精修");
            create = button(ui, "新建并叠加");
        });
        ui.small("提取保留每笔扫光的时差。叠加保留各笔已有的局部精修。");
        if extract || create {
            let next = if extract {
                palette::extract(&app.doc, &ids, &key, &name)?
            } else {
                let mut d = app.doc.clone();
                let mut score = score.clone();
                score.assets.push(Asset {
                    id: key.clone(),
                    label: name,
                    ..Default::default()
                });
                score.write(&mut d)?;
                palette::bind(&d, &ids, &key)?
            };
            self.label.clear();
            self.target = key;
            self.scope = Scope::Shared;
            return Ok(Some(next));
        }
        let Some(i) = m.index() else { return Ok(None) };
        if button(ui, "当前笔转为独立副本") {
            let d = palette::isolate(&app.doc, &m.id, &key)?;
            self.target = key;
            return Ok(Some(d));
        }
        ui.separator();
        let asset = &mut m.score.assets[i];
        ui.colored_label(MINT, format!("正在编辑 · {}", asset.id));
        ui.add(egui::TextEdit::singleline(&mut asset.label).char_limit(64));
        ui.collapsing("共享颗粒与亮度", |ui| {
            controls(ui, &mut asset.ink.base)
        });
        ui.collapsing("共享笔印与动画", |ui| {
            let ink = &mut asset.ink;
            let t = app.tick.min(duration - 1);
            ui.horizontal_wrapped(|ui| {
                if button(ui, "添加共享笔印") && ink.marks.len() < 128 {
                    self.mark = ink.marks.len();
                    ink.marks.push(Dab {
                        arc: 0.5,
                        radius: 0.15,
                        hardness: 0.12,
                        look: Look {
                            size: 1.2,
                            ..Default::default()
                        },
                    });
                }
                if !ink.marks.is_empty() {
                    self.mark = self.mark.min(ink.marks.len() - 1);
                    let mut index = self.mark + 1;
                    ui.add(
                        egui::DragValue::new(&mut index)
                            .range(1..=ink.marks.len())
                            .prefix("第 ")
                            .suffix(" 处"),
                    );
                    self.mark = index - 1;
                    if button(ui, "删笔印") {
                        ink.marks.remove(self.mark);
                    }
                }
            });
            if let Some(k) = ink.marks.get_mut(self.mark) {
                slider(ui, "位置", &mut k.arc, 0., 1.);
                slider(ui, "半径", &mut k.radius, 0.002, 1.);
                slider(ui, "硬度", &mut k.hardness, 0., 1.);
                ui.push_id("mark", |ui| controls(ui, &mut k.look));
            }
            if let Ok(index) = ink.keys.binary_search_by_key(&t, |k| k.tick) {
                let k = &mut ink.keys[index];
                ui.checkbox(&mut k.smooth, "平滑过渡");
                ui.push_id("shared_key", |ui| controls(ui, &mut k.look));
                if button(ui, "删共享外观帧") {
                    ink.keys.remove(index);
                }
            } else if button(ui, "加共享外观帧") {
                ink.put_key(LookKey {
                    tick: t,
                    look: ink.at(t),
                    smooth: true,
                });
            }
            ui.horizontal_wrapped(|ui| {
                for k in &ink.keys {
                    if ui.small_button(format!("{} 刻", k.tick)).clicked() {
                        app.jump(k.tick);
                    }
                }
            });
            if duration > 1 {
                if let Some(h) = &mut ink.sweep {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("扫光");
                        ui.add(egui::DragValue::new(&mut h.start).range(0..=h.end - 1));
                        ui.add(egui::DragValue::new(&mut h.end).range(h.start + 1..=duration - 1));
                    });
                    slider(ui, "起点", &mut h.from, 0., 1.);
                    slider(ui, "终点", &mut h.to, 0., 1.);
                    slider(ui, "光带半径", &mut h.radius, 0.002, 1.);
                    ui.push_id("shared_light", |ui| controls(ui, &mut h.look));
                    if button(ui, "移除共享扫光") {
                        ink.sweep = None;
                    }
                } else if button(ui, "添加共享扫光") {
                    ink.sweep = Some(Sweep {
                        start: t.min(duration - 2),
                        end: (t + 30).min(duration - 1),
                        from: 0.,
                        to: 1.,
                        radius: 0.15,
                        look: Look {
                            mix: 0.88,
                            tint: [1., 0.97, 0.68],
                            size: 1.18,
                            ..Default::default()
                        },
                    });
                }
            }
        });
        Ok(None)
    }
    pub(super) fn flow(&mut self, app: &mut Studio, ui: &mut Ui, m: &mut Model, duration: u32) {
        let Some(i) = m.index() else {
            if button(ui, "先关联共享外观") {
                self.tool = Tool::Link;
            }
            return;
        };
        let asset = &mut m.score.assets[i];
        if asset.grade.idle() {
            ui.colored_label(GOLD, "请先设置共享渐变或色调，才能看见颜色传播。");
            if button(ui, "加入暖色渐变") {
                asset.grade.stops = vec![
                    Stop {
                        at: 0.,
                        color: Pigment::Literal([0.85, 0.08, 0.03]),
                    },
                    Stop {
                        at: 1.,
                        color: Pigment::Literal([1., 0.86, 0.32]),
                    },
                ];
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("本笔");
            ui.checkbox(&mut m.track.reverse, "反向");
            ui.add(
                egui::DragValue::new(&mut m.track.rank)
                    .range(0..=4095)
                    .prefix("序号 "),
            );
        });
        // Imported looks may start before this work or outlive it. Opening
        // the inspector must not clamp their timing to a shorter document.
        let limit = 72_000_i32;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut m.track.delay)
                    .range(-limit..=limit)
                    .prefix("染色延迟 "),
            );
            if asset.ink.sweep.is_some() {
                ui.add(
                    egui::DragValue::new(&mut m.track.sweep_delay)
                        .range(-limit..=limit)
                        .prefix("扫光延迟 "),
                );
            }
        });
        ui.separator();
        let Some(f) = asset.flow.as_mut() else {
            if button(ui, "启用共享传播") {
                asset.flow = Some(Flow {
                    start: app.tick.min(duration - 1),
                    ..Default::default()
                });
            }
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for mode in Mode::ALL {
                hit(
                    ui.selectable_value(&mut f.mode, mode, mode.label()),
                    &format!("传播{}", mode.label()),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(if f.mode == Mode::Arrival {
                "抵达刻"
            } else {
                "起始刻"
            });
            ui.add(egui::DragValue::new(&mut f.start).range(0..=duration - 1));
            if button(ui, "设为当前刻") {
                f.start = app.tick.min(duration - 1);
            }
        });
        match f.mode {
            Mode::Sequence => {
                slider(ui, "笔间隔", &mut f.step, 0., 90.);
                slider(ui, "每笔用时", &mut f.span, 0., 180.);
            }
            Mode::Ring => {
                slider(ui, "一圈用时", &mut f.span, 0., 240.);
                slider(ui, "起始角", &mut f.angle, -360., 360.);
                ui.checkbox(&mut f.clockwise, "顺时针");
            }
            _ => slider(ui, "刻 / 格", &mut f.pace, 0.01, 64.),
        }
        let field = matches!(f.mode, Mode::Ring | Mode::Wave | Mode::Radial);
        if field {
            vector(ui, "中心", &mut f.center);
            if f.mode != Mode::Radial {
                vector(ui, "方向", &mut f.axis);
            }
            if button(ui, "以当前笔尖为中心")
                && let Some(v) = app.effect.stroke_anchor(&m.id, app.tick, 1.)
            {
                f.center = v;
            }
        }
        slider(ui, "过渡刻数", &mut f.edge, 0., 90.);
        let mut wave = f.hold.is_some();
        if ui.checkbox(&mut wave, "经过后恢复底色").changed() {
            f.hold = wave.then_some(18);
        }
        if let Some(h) = &mut f.hold {
            ui.add(egui::DragValue::new(h).range(0..=72_000).suffix(" 刻驻留"));
        }
        if button(ui, "关闭共享传播") {
            asset.flow = None;
        }
        ui.separator();
        slider(ui, "探针弧长", &mut self.probe, 0., 1.);
        if let Some(p) = app.effect.color_passage(&m.id, app.tick, self.probe) {
            ui.label(format!(
                "触达 {:.1}　染满 {:.1}　强度 {:.0}%",
                p.begin,
                p.full,
                p.weight * 100.
            ));
            if p.begin >= duration as f64 || p.end.is_some_and(|x| x < 0.) {
                ui.colored_label(GOLD, "该点的染色窗口在作品时长之外");
            } else if button(ui, "跳到染满时刻") {
                app.jump((p.full.round() as u32).min(duration - 1));
            }
        }
    }
}
fn vector(ui: &mut Ui, label: &str, p: &mut Point) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        for (v, axis) in p.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add(
                egui::DragValue::new(v)
                    .speed(0.03)
                    .prefix(axis)
                    .max_decimals(2),
            );
        }
    });
}
