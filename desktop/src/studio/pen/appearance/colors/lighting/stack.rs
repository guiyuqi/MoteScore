use super::*;

fn list(ui: &mut Ui, doc: &Value, ids: &mut Vec<String>, tag: &str, unified: bool) {
    ui.push_id(tag, |ui| {
        ui.horizontal_wrapped(|ui| {
            for layer in doc["emitters"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| unified || v["source"]["kind"] == KIND)
            {
                let Some(key) = layer["id"].as_str() else {
                    continue;
                };
                let active = ids.iter().any(|s| s == key);
                if hit(
                    ui.selectable_label(active, layer_name(layer))
                        .on_hover_text(key),
                    &format!("{tag}{key}"),
                ) {
                    if active {
                        ids.retain(|s| s != key)
                    } else {
                        ids.push(key.into());
                    }
                }
            }
        })
    });
}
pub(super) fn receivers(ui: &mut Ui, app: &Studio, l: &mut Light, id: &str, unified: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label(if l.layers.is_empty() {
            if unified {
                "全作图层".into()
            } else {
                "全作笔触".into()
            }
        } else {
            format!("指定 {} 层", l.layers.len())
        });
        if button(
            ui,
            if unified {
                "只照选中层"
            } else {
                "只照选中笔"
            },
        ) {
            l.layers = vec![id.into()];
        }
        if button(
            ui,
            if unified {
                "全部图层"
            } else {
                "全部笔触"
            },
        ) {
            l.layers.clear();
        }
    });
    list(ui, &app.doc, &mut l.layers, "照明", unified);
}
pub(super) fn targets(ui: &mut Ui, app: &Studio, l: &mut Light, id: &str, unified: bool) {
    receivers(ui, app, l, id, unified);
    ui.small("下列角色与上方选区取交集，需有视觉焦点标记。");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut l.role, None, "不限");
        for (r, n) in [
            (Role::Subject, "主体"),
            (Role::Contour, "轮廓"),
            (Role::Secondary, "陪衬"),
            (Role::Decoration, "装饰"),
            (Role::Ambient, "环境"),
            (Role::Glow, "辉光"),
        ] {
            ui.selectable_value(&mut l.role, Some(r), n);
        }
    });
    curve::arc_mask(ui, &mut l.mask);
}
fn append(stack: &mut Lighting, mut light: Light) -> usize {
    light.id = new_id("light", |key| stack.layers.iter().any(|l| l.id == key));
    stack.layers.push(light);
    stack.layers.len() - 1
}
impl Board {
    pub(super) fn header(
        &mut self,
        app: &Studio,
        ui: &mut Ui,
        m: &Model,
        stack: &mut Lighting,
        t: u32,
    ) {
        self.index = self.index.min(stack.layers.len().saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            if !stack.layers.is_empty() {
                egui::ComboBox::from_id_salt("light_choice")
                    .width(ui.available_width().clamp(102., 154.))
                    .selected_text(format!(
                        "{} · {}",
                        self.index + 1,
                        stack.layers[self.index].label
                    ))
                    .show_ui(ui, |ui| {
                        for (i, l) in stack.layers.iter().enumerate() {
                            let state = if !l.enabled {
                                "关"
                            } else if l.solo {
                                "独"
                            } else {
                                "开"
                            };
                            ui.selectable_value(
                                &mut self.index,
                                i,
                                format!("{} · {state} · {}", i + 1, l.label),
                            );
                        }
                    });
            }
            if stack.layers.len() < 24 && button(ui, "新建光区") {
                let mut light = Light {
                    label: format!("暖光 {}", stack.layers.len() + 1),
                    ..Default::default()
                };
                stack.unified |= self.page == Page::Bridge
                    || app.doc["emitters"][app.selected]["source"]["kind"] != KIND;
                if let Some(p) = app
                    .effect
                    .stroke_anchor(&m.id, t, 0.5)
                    .or_else(|| super::bridge::center(app, &m.id, t))
                {
                    light.pose.center = p;
                }
                self.index = append(stack, light);
                if self.page != Page::Bridge {
                    self.page = Page::Space;
                }
            }
        });
        let solo = stack.solo();
        if let Some(l) = stack.layers.get_mut(self.index) {
            ui.horizontal_wrapped(|ui| {
                hit(ui.checkbox(&mut l.enabled, "启用"), "光区启用");
                hit(ui.checkbox(&mut l.solo, "独奏"), "光区独奏");
                if !l.enabled || solo && !l.solo {
                    ui.colored_label(GOLD, "当前静音");
                } else {
                    ui.small(if l.layers.is_empty() {
                        "全作".into()
                    } else {
                        format!("{} 层", l.layers.len())
                    });
                }
                if stack.protect.contains(&m.id) {
                    ui.colored_label(GOLD, "本层受保护");
                }
            });
        } else {
            ui.small("新建光区后，可在视口拖动中心和半径。通过「联动」让其他图层带动它。");
        }
    }
    pub(super) fn layers(&mut self, ui: &mut Ui, app: &Studio, m: &Model, stack: &mut Lighting) {
        let i = self.index;
        if i < stack.layers.len() {
            ui.small("按序从上到下叠加，后面的光区会继续处理前面的颜色。");
            ui.add(
                egui::TextEdit::singleline(&mut stack.layers[i].label)
                    .desired_width(158.)
                    .char_limit(64),
            );
            ui.horizontal_wrapped(|ui| {
                if i > 0 && button(ui, "提前") {
                    stack.layers.swap(i, i - 1);
                    self.index -= 1;
                }
                if i + 1 < stack.layers.len() && button(ui, "推后") {
                    stack.layers.swap(i, i + 1);
                    self.index += 1;
                }
                if stack.layers.len() < 24 && button(ui, "复制光区") {
                    let mut l = stack.layers[i].clone();
                    l.label = format!("{} 副本", l.label.chars().take(56).collect::<String>());
                    self.index = append(stack, l);
                }
                if button(ui, "移除光区") {
                    stack.layers.remove(i);
                    self.index = i.saturating_sub(1);
                }
            });
            for (idx, l) in stack.layers.iter().enumerate() {
                let status = if !l.enabled {
                    "关"
                } else if l.solo {
                    "独奏"
                } else {
                    l.shape.title()
                };
                if ui
                    .selectable_label(
                        self.index == idx,
                        format!("{}　{}　{}", idx + 1, l.label, status),
                    )
                    .clicked()
                {
                    self.index = idx;
                }
            }
            if let Some(l) = stack.layers.get_mut(self.index) {
                ui.separator();
                targets(ui, app, l, &m.id, stack.unified);
            }
        }
        ui.separator();
        ui.strong("跨层保护");
        ui.checkbox(&mut stack.respect_roles, "保留轮廓与豁免标记");
        ui.small("选中的图层跳过全部光色层和焦点调色。");
        list(ui, &app.doc, &mut stack.protect, "保护", stack.unified);
    }
    pub(super) fn focus(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        m: &Model,
        stack: &mut Lighting,
        t: u32,
    ) {
        let a = &mut stack.attention;
        hit(ui.checkbox(&mut a.enabled, "启用焦点调色"), "启用焦点调色");
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{t} 刻"));
            if button(
                ui,
                if stack.unified {
                    "聚焦选中层"
                } else {
                    "聚焦选中笔"
                },
            ) {
                a.enabled = true;
                a.put(FocusKey {
                    tick: t,
                    subjects: vec![m.id.clone()],
                    amount: 1.,
                    smooth: true,
                });
            }
            if button(ui, "淡回原色") {
                let subjects = a
                    .keys
                    .iter()
                    .rev()
                    .find(|k| k.tick <= t)
                    .map(|k| k.subjects.clone())
                    .unwrap_or_default();
                a.put(FocusKey {
                    tick: t,
                    subjects,
                    amount: 0.,
                    smooth: true,
                });
            }
        });
        if let Some(i) = a.keys.iter().position(|k| k.tick == t) {
            let key = &mut a.keys[i];
            slider(ui, "焦点强度", &mut key.amount, 0., 1.);
            ui.checkbox(&mut key.smooth, "平滑移交到下一帧");
            ui.label(if key.subjects.is_empty() {
                "沿用视觉焦点角色".into()
            } else {
                format!("当前主体 {} 层", key.subjects.len())
            });
            list(ui, &app.doc, &mut key.subjects, "主体", stack.unified);
            ui.horizontal_wrapped(|ui| {
                if button(ui, "随角色") {
                    a.keys[i].subjects.clear();
                }
                if button(ui, "删焦点帧") {
                    a.keys.remove(i);
                }
            });
        } else if a.keys.is_empty() {
            ui.small(
                "选一层聚焦，再移到下一刻换一层。无帧时沿用已有焦点角色，无标记的层保持原色。",
            );
        } else {
            ui.small("双击底部焦点轨添加新主体，两个主体之间平滑交接。");
        }
        ui.horizontal_wrapped(|ui| {
            for k in &a.keys {
                if ui
                    .selectable_label(k.tick == t, k.tick.to_string())
                    .clicked()
                {
                    app.jump(k.tick);
                }
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.behind, false, "主体色调");
            ui.selectable_value(&mut self.behind, true, "背景色调");
        });
        curve::tone(
            ui,
            if self.behind {
                &mut a.background
            } else {
                &mut a.subject
            },
        );
    }
}
