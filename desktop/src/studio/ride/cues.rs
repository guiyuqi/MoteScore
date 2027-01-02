use super::*;

fn free_layers(d: &Value) -> Vec<(String, String)> {
    options(d, "emitters")
        .into_iter()
        .filter(|(id, _)| {
            !d["responses"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|c| c["target"] == *id)
                && !d["rides"].as_array().into_iter().flatten().any(|p| {
                    p["members"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|m| m["layer"] == *id)
                })
        })
        .collect()
}
impl Studio {
    pub(super) fn add_cue(&mut self) {
        self.ride.events = true;
        self.ride.page = Page::Cue;
        let Some(r) = self.current_ride() else {
            self.message = "请先新建或提取轨迹".into();
            return;
        };
        let layers = free_layers(&self.doc);
        let Some((id, _)) = layers.get(self.ride.target).or(layers.first()) else {
            self.message = "没有可用的独立图层。请新建水纹等图层，或先解绑一个成员。".into();
            return;
        };
        let e = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == *id)
            .unwrap();
        let at = e["schedule"]["at_tick"]
            .as_u64()
            .or_else(|| e["schedule"]["start_tick"].as_u64())
            .unwrap_or(0);
        let Ok(anchor) = edit::translation_at(
            e,
            at as u32,
            self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32,
        ) else {
            self.message = "请先检查目标图层的位移曲线".into();
            return;
        };
        let response = serde_json::from_value(
            json!({"id":unique(&self.doc,"cue"),"source":r.id,"target":id,"at":at,"anchor":anchor}),
        )
        .unwrap();
        // Virtual copies are present only in the plan. A new editable row
        // goes after the authored responses, before any virtual copies.
        let i = self.doc["responses"].as_array().map_or(0, Vec::len);
        if self.ride_apply(vec![Edit::Link { response }]) {
            self.ride.cue = i;
            self.ride.target = 0;
        }
    }
    pub(super) fn cue_panel(&mut self, ui: &mut Ui, n: u32, r: &Track) {
        let free = free_layers(&self.doc);
        if !free.is_empty() {
            self.ride.target = self.ride.target.min(free.len() - 1);
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("response_layer")
                    .width(138.)
                    .show_index(ui, &mut self.ride.target, free.len(), |i| {
                        free[i].1.as_str()
                    });
                if ui.button("添加响应").clicked() {
                    self.add_cue()
                }
            });
        }
        let Some(idx) = response_picker(ui, &self.doc, &r.id, &mut self.ride.cue) else {
            ui.label("此轨迹尚未关联响应。选择独立的水纹、落点或尾迹图层作为目标。");
            return;
        };
        let mut c: Response = serde_json::from_value(self.doc["responses"][idx].clone()).unwrap();
        if let Some(Edit::Link { response }) = self.ride.drag.as_ref().and_then(|d| d.draft())
            && response.id == c.id
        {
            c = (**response).clone();
        }
        let info = self.effect.ride_plan.cues[idx].clone();
        if self.doc["components"].is_array() {
            ui.small("数值按组件局部空间编辑，视口和交点显示世界坐标。");
        }
        if let Some(clip) = self.current_clip() {
            ui.colored_label(MINT, format!("片段「{}」 · 触发条件影响整组", clip.label));
        }
        let mut edited = false;
        ui.horizontal(|ui| {
            edited |= ui
                .checkbox(&mut c.enabled, "联动")
                .on_hover_text("关掉后按原始图层播放")
                .changed();
            ComboBox::from_id_salt("cue_kind")
                .selected_text(trigger(c.kind))
                .show_ui(ui, |ui| {
                    for k in [
                        Trigger::Touch,
                        Trigger::Leave,
                        Trigger::Enter,
                        Trigger::Exit,
                        Trigger::Speed,
                        Trigger::Arrive,
                        Trigger::End,
                    ] {
                        if ui.selectable_value(&mut c.kind, k, trigger(k)).changed() {
                            c.other = None;
                            if k == Trigger::Speed && c.level <= 0. {
                                c.level = 0.1
                            }
                            edited = true;
                        }
                    }
                });
        });
        match c.kind {
            Trigger::Touch | Trigger::Leave => {
                edited |= ui
                    .add(DragValue::new(&mut c.level).prefix("水面 Y  ").speed(0.01))
                    .changed()
            }
            Trigger::Speed => {
                edited |= ui
                    .add(
                        DragValue::new(&mut c.level)
                            .prefix("阈值  ")
                            .suffix(" 格/刻")
                            .speed(0.01)
                            .range(0.00001..=1e6),
                    )
                    .changed();
            }
            Trigger::Enter | Trigger::Exit => {
                let mut list = vec![(String::new(), "固定中心".to_owned())];
                list.extend(
                    options(&self.doc, "rides")
                        .into_iter()
                        .filter(|v| v.0 != r.id),
                );
                let mut id = c.other.clone().unwrap_or_default();
                if select(ui, "near", &mut id, &list) {
                    c.other = (!id.is_empty()).then_some(id);
                    edited = true
                }
                if c.other.is_none() {
                    edited |= vector(ui, &mut c.center)
                }
                edited |= ui
                    .add(
                        DragValue::new(&mut c.radius)
                            .prefix("半径  ")
                            .speed(0.01)
                            .range(0.00001..=1e6),
                    )
                    .changed();
            }
            _ => {}
        }
        ui.horizontal(|ui| {
            let mut number = c.occurrence + 1;
            if ui
                .add(
                    DragValue::new(&mut number)
                        .prefix("第 ")
                        .suffix(" 次")
                        .range(1..=128),
                )
                .changed()
            {
                c.occurrence = number - 1;
                edited = true
            }
            edited |= ui
                .add(
                    DragValue::new(&mut c.delay)
                        .prefix("延迟 ")
                        .suffix(" 刻")
                        .range(0..=n - 1),
                )
                .changed();
        });
        if let Some(ref batch) = c.repeat {
            ui.colored_label(
                MINT,
                format!(
                    "每 {} 次 · 上限 {} · 「实例」可单独调整",
                    batch.every, batch.max
                ),
            );
        } else if ui.small_button("改为每次触发").clicked() {
            c.repeat = Some(Default::default());
            edited = true;
            self.ride.page = Page::Score;
        }
        if let Some(hit) = info.contact {
            ui.horizontal(|ui| {
                if ui.link(format!("触发 {}t", hit.tick)).clicked() {
                    self.jump(hit.tick)
                }
                ui.colored_label(
                    if info.active { MINT } else { DIM },
                    format!("共 {} 次  ·  响应 {}t", info.detected, info.start.unwrap()),
                );
            });
            ui.label(format!(
                "交点  {:.2} / {:.2} / {:.2}",
                hit.position[0], hit.position[1], hit.position[2]
            ));
        } else {
            ui.colored_label(
                egui::Color32::GOLD,
                format!("检测到 {} 次，指定事件未发生", info.detected),
            );
        }
        if !c.enabled {
            ui.label("联动关闭，沿用原动画。");
        } else if info.clipped {
            ui.colored_label(egui::Color32::GOLD, "响应超出作品时间，超出部分已裁剪。");
        } else if !info.active {
            ui.label("目标层不发射粒子。");
        }
        ui.separator();
        ui.label("原图层的参照刻与落点");
        edited |= ui
            .add(DragValue::new(&mut c.at).suffix(" 刻").range(0..=n - 1))
            .changed();
        edited |= vector(ui, &mut c.anchor);
        if let Some(hit) = info.contact
            && ui.small_button("把当前交点设为原落点").clicked()
            && let Some(anchor) = self
                .effect
                .ride_plan
                .report_map_at(&c.id, hit.tick)
                .local(hit.position)
        {
            c.anchor = anchor;
            edited = true;
        }
        edited |= ui
            .add(egui::Slider::new(&mut c.velocity, 0.0..=4.).text("继承速度"))
            .changed();
        ui.collapsing("检测区间与防抖", |ui| {
            let mut end = c.until.unwrap_or(n);
            ui.horizontal(|ui| {
                edited |= ui
                    .add(DragValue::new(&mut c.from).prefix("从 ").range(0..=end - 1))
                    .changed();
                if ui
                    .add(
                        DragValue::new(&mut end)
                            .prefix("至 ")
                            .suffix(" 前")
                            .range(c.from + 1..=n),
                    )
                    .changed()
                {
                    c.until = (end < n).then_some(end);
                    edited = true;
                }
            });
            ui.horizontal(|ui| {
                edited |= ui
                    .add(DragValue::new(&mut c.cooldown).prefix("冷却 ").range(0..=n))
                    .changed();
                edited |= ui
                    .add(
                        DragValue::new(&mut c.margin)
                            .prefix("回差 ")
                            .speed(0.01)
                            .range(0.0..=1e5),
                    )
                    .changed();
            });
        });
        if (c.kind == Trigger::Speed && c.margin >= c.level)
            || (c.kind == Trigger::Exit && c.margin >= c.radius)
        {
            ui.colored_label(egui::Color32::GOLD, "回差过大，首次触发后无法再次触发。");
        }
        if ui.button("解除响应，恢复图层").clicked() {
            self.ride_apply(vec![Edit::Unlink { id: c.id }]);
        } else if edited {
            self.ride_property(Edit::Link {
                response: Box::new(c),
            });
        }
    }
}
