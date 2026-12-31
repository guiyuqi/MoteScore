//! One master clock for Pattern instances. The source Pattern is never edited.
use super::*;
use mcfx::effect::stroke::palette::light::{Light, Lighting, Link, Shape};

impl Flow {
    pub(super) fn scene_lights(&mut self, ui: &mut Ui) {
        let Some(selected) = self.doc.clips.get(self.selected) else {
            return;
        };
        let target = selected.effect.clone();
        let tick = self.tick.min(self.doc.duration_ticks.saturating_sub(1));
        ui.collapsing("主轨光色 · 跨 Pattern", |ui| {
            ui.weak("同一来源 Pattern 的活跃片段按强度平均位置和色调。选中受光 Pattern 的所有片段一起变化。");
            let choices: std::collections::BTreeSet<_> = self
                .doc
                .clips
                .iter()
                .filter(|c| {
                    self.doc
                        .clips
                        .iter()
                        .all(|k| k.effect != c.effect || k.when.is_none())
                })
                .map(|c| c.effect.clone())
                .collect();
            if ui.button(format!("为 {target} 添加光区")).clicked() {
                let score = self.doc.color_score.get_or_insert_with(Default::default);
                let stack = score.lighting.get_or_insert_with(|| {
                    Box::new(Lighting {
                        unified: true,
                        ..Default::default()
                    })
                });
                if stack.layers.len() < 24 {
                    let index = (1..=25)
                        .find(|i| stack.layers.iter().all(|l| l.id != format!("master_{i}")))
                        .unwrap();
                    stack.layers.push(Light {
                        id: format!("master_{index}"),
                        label: format!("映光 {index}"),
                        layers: vec![target.clone()],
                        link: Some(Link {
                            mix: 0.45,
                            tail: 8,
                            ..Default::default()
                        }),
                        ..Default::default()
                    });
                } else {
                    self.note = "主轨最多 24 个光区".into()
                }
            }
            let origins: Vec<_> = self.doc.color_score.iter()
                .filter_map(|s| s.lighting.as_ref())
                .flat_map(|s| &s.layers)
                .map(|light| self.doc.light_origin(&self.lib, tick, light))
                .collect();
            let Some(stack) = self
                .doc
                .color_score
                .as_mut()
                .and_then(|s| s.lighting.as_mut())
            else {
                return;
            };
            let mut remove = None;
            for (i, l) in stack.layers.iter_mut().enumerate() {
                ui.push_id(l.id.clone(), |ui| {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut l.enabled, &l.label);
                        ui.checkbox(&mut l.solo, "独奏");
                        if ui.small_button("移除").clicked() {
                            remove = Some(i)
                        }
                    });
                    ui.weak(if l.layers.is_empty() {
                        "照亮全部".to_owned()
                    } else {
                        format!("照亮 {}", l.layers.join("、"))
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("只照选中").clicked() {
                            l.layers = vec![target.clone()]
                        }
                        if ui.small_button("加入选中").clicked() && !l.layers.contains(&target)
                        {
                            l.layers.push(target.clone())
                        }
                        if ui.small_button("全部").clicked() {
                            l.layers.clear()
                        }
                    });
                    let mut link = l.link.clone().unwrap_or_default();
                    let fixed = link.source.is_empty();
                    egui::ComboBox::from_id_salt("driver")
                        .selected_text(if fixed { "固定光区" } else { &link.source })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut link.source, String::new(), "固定光区");
                            for id in &choices {
                                ui.selectable_value(
                                    &mut link.source,
                                    id.clone(),
                                    format!("跟随 {id}"),
                                );
                            }
                        });
                    if fixed != link.source.is_empty() {
                        // Attaching centres the current pose. Detaching freezes the
                        // current world position. Preserve the offsets between keys.
                        let delta = if fixed {
                            l.at(tick).center.map(|x| -x)
                        } else {
                            origins[i].unwrap_or_default()
                        };
                        let shifted = |p: [f64; 3]| std::array::from_fn::<_, 3, _>(|j| p[j] + delta[j]);
                        if std::iter::once(&l.pose).chain(l.keys.iter().map(|k| &k.pose))
                            .all(|p| shifted(p.center).iter().all(|x| x.abs() <= 4096.)) {
                            l.pose.center = shifted(l.pose.center);
                            for key in &mut l.keys {
                                key.pose.center = shifted(key.pose.center);
                            }
                        } else {
                            self.note = "切换来源会使光区超出范围，请先缩小偏移".into();
                            link = l.link.clone().unwrap_or_default();
                        }
                    }
                    if !link.source.is_empty() {
                        if origins[i].is_none() {
                            ui.weak("当前刻没有来源信号，移动播放头到来源片段或检查延迟。");
                        }
                        ui.add(egui::Slider::new(&mut link.mix, 0.0..=1.).text("借色"));
                        ui.add(egui::Slider::new(&mut link.delay, 0..=160).text("延迟"));
                        ui.add(egui::Slider::new(&mut link.tail, 0..=160).text("余韵"));
                    }
                    if l.link.as_ref() != Some(&link)
                        && (l.link.is_some() || link != Link::default())
                    {
                        l.link = Some(link);
                    }
                    ui.add(egui::Slider::new(&mut l.grade.tone.lightness, -1.0..=1.).text("明度"));
                    ui.add(egui::Slider::new(&mut l.grade.tone.warmth, -1.0..=1.).text("冷暖"));
                    let mut pose = l.at(tick);
                    let prior = pose;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(if l.driven() { "偏移" } else { "中心" });
                        for (label, x) in ["X", "Y", "Z"].into_iter().zip(&mut pose.center) {
                            ui.add(
                                egui::DragValue::new(x)
                                    .prefix(label)
                                    .speed(0.03)
                                    .range(-4096.0..=4096.),
                            );
                        }
                    });
                    if l.shape != Shape::All {
                        ui.add(
                            egui::Slider::new(&mut pose.radius, 0.01..=1024.)
                                .logarithmic(true)
                                .text("半径"),
                        );
                    }
                    ui.add(egui::Slider::new(&mut pose.amount, 0.0..=1.).text("强度"));
                    if pose != prior {
                        if l.keys.is_empty() {
                            l.pose = pose
                        } else if l.keys.len() < 128 || l.keys.iter().any(|k| k.tick == tick) {
                            l.key(tick, pose)
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                l.keys.len() < 128,
                                Button::new(format!("记主轨 {tick} t")),
                            )
                            .clicked()
                        {
                            l.key(tick, pose)
                        }
                        if ui.small_button("删此帧").clicked() {
                            l.keys.retain(|k| k.tick != tick);
                        }
                        for k in &l.keys {
                            if ui.small_button(format!("{}", k.tick)).clicked() {
                                self.tick = k.tick;
                            }
                        }
                    });
                });
            }
            if let Some(i) = remove {
                stack.layers.remove(i);
            }
        });
    }
}
