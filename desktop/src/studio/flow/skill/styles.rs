use super::*;
use crate::studio::trajectory::tint;
use mcfx::{
    particle::Kind as Particle,
    skill::shade,
    style::{Look, Role, Style},
};

#[derive(Default)]
pub(super) struct Editor {
    ink: usize,
    old: std::collections::BTreeMap<String, (String, Vec<u8>)>,
    targets: std::collections::BTreeMap<String, String>,
}
impl Editor {
    pub(super) fn panel(
        &mut self,
        ui: &mut Ui,
        k: &mut Track,
        frozen: Option<&Track>,
        mut project: Option<&mut Project>,
    ) -> Result<()> {
        let mut lane = k.paint_slot.unwrap_or(0);
        ui.horizontal(|ui| {
            ui.strong("工程样式");
            ui.label("施法槽");
            egui::ComboBox::from_id_salt("paint_slot")
                .width(65.)
                .selected_text(if lane == 0 {
                    "全部".into()
                } else {
                    format!("{lane}")
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut lane, 0, "全部");
                    for a in 1..=16 {
                        ui.selectable_value(&mut lane, a, a.to_string());
                    }
                });
        });
        k.paint_slot = (lane != 0).then_some(lane);
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for i in 0..4 {
                let s = shade::theme(i);
                if ui.button(&s.label).clicked() {
                    chosen = Some(vec![Look::Copy(Box::new(s))]);
                }
            }
            if ui.button("轮换").clicked() {
                chosen = Some(
                    (0..4)
                        .map(|i| Look::Copy(Box::new(shade::theme(i))))
                        .collect(),
                );
            }
            if let Some(p) = project.as_ref() {
                ui.menu_button("关联工程", |ui| {
                    if p.styles.is_empty() {
                        ui.label("选一个预设，再存入工程。");
                    }
                    for id in &p.styles {
                        if ui.button(id).clicked() {
                            chosen = Some(vec![Look::Reference(id.clone())]);
                            ui.close();
                        }
                    }
                });
            }
        });
        if let Some(looks) = chosen {
            k.styles.clear();
            k.looks = looks;
            for n in 0..4 {
                let key = format!("{}_{n}", k.id);
                self.old.remove(&key);
                self.targets.remove(&key);
            }
        }
        if k.looks.is_empty() {
            return Ok(());
        }
        if k.looks.len() > 1 {
            ui.small("按施法槽依次使用以下样式");
        }
        for (i, look) in k.looks.iter_mut().enumerate() {
            let key = format!("{}_{i}", k.id);
            match look {
                Look::Reference(id) => {
                    ui.colored_label(MINT, format!("跟随工程  ·  {id}"));
                    if ui.button("转为副本编辑").clicked() {
                        let p = project.as_ref().context("请关联工程")?;
                        let bytes = p.style_bytes(id)?;
                        let s = Style::parse(&bytes)?;
                        ensure!(
                            frozen.and_then(|f| f.looks.get(i))
                                == Some(&Look::Copy(Box::new(s.clone()))),
                            "样式已经变化，请先在素材页刷新引用"
                        );
                        self.targets.remove(&key);
                        self.old.insert(key, (id.clone(), bytes));
                        *look = Look::Copy(Box::new(s));
                    }
                }
                Look::Copy(s) => {
                    let mut saved = None;
                    ui.push_id(&key, |ui| -> Result<()> {
                        let result =
                            egui::CollapsingHeader::new(format!("编辑 {} · 副本", s.label))
                                .id_salt("edit")
                                .show(ui, |ui| -> Result<()> {
                                    ui.horizontal_wrapped(|ui| {
                                        for (n, r) in Role::ALL.iter().enumerate() {
                                            ui.selectable_value(&mut self.ink, n, r.title());
                                        }
                                    });
                                    let ink = &mut s.inks[self.ink];
                                    ui.checkbox(&mut ink.active, "替换此槽 · 关闭保留源粒子");
                                    ui.add_enabled_ui(ink.active, |ui| {
                                        let mut kind = Particle::find(&ink.particle).unwrap();
                                        egui::ComboBox::from_id_salt("ink")
                                            .selected_text(kind.name())
                                            .show_ui(ui, |ui| {
                                                for &n in Particle::ALL {
                                                    ui.selectable_value(&mut kind, n, n.name());
                                                }
                                            });
                                        if kind.id() != ink.particle {
                                            ink.particle = kind.id().into();
                                            ink.resource = kind
                                                .resources()
                                                .first()
                                                .copied()
                                                .unwrap_or("")
                                                .into();
                                        }
                                        if !kind.resources().is_empty() {
                                            egui::ComboBox::from_id_salt("resource")
                                                .selected_text(&ink.resource)
                                                .show_ui(ui, |ui| {
                                                    for &a in kind.resources() {
                                                        ui.selectable_value(
                                                            &mut ink.resource,
                                                            a.into(),
                                                            a,
                                                        );
                                                    }
                                                });
                                        }
                                        ui.horizontal_wrapped(|ui| {
                                            if kind.tint() {
                                                ui.label("颜色");
                                                tint(ui, &mut ink.color);
                                            }
                                            if kind == Particle::Transition {
                                                ui.label("末色");
                                                tint(ui, &mut ink.end);
                                            }
                                            if kind.dust() {
                                                ui.add(
                                                    DragValue::new(&mut ink.scale)
                                                        .prefix("尺寸 ×")
                                                        .speed(0.01)
                                                        .range(0.01..=4.),
                                                );
                                            }
                                            if matches!(kind, Particle::Entity | Particle::Flash) {
                                                ui.add(
                                                    DragValue::new(&mut ink.alpha)
                                                        .prefix("透明度 ")
                                                        .speed(0.01)
                                                        .range(0.0..=1.),
                                                );
                                            }
                                            ui.add(
                                                DragValue::new(&mut ink.speed)
                                                    .prefix("速度 ×")
                                                    .speed(0.01)
                                                    .range(0.0..=8.),
                                            );
                                        });
                                    });
                                    if let Some(p) = project.as_deref_mut() {
                                        let new_id = self
                                            .targets
                                            .entry(key.clone())
                                            .or_insert_with(|| s.id.clone());
                                        ui.horizontal(|ui| {
                                            ui.label("名称");
                                            ui.add(
                                                egui::TextEdit::singleline(&mut s.label)
                                                    .desired_width(135.)
                                                    .char_limit(48),
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("样式 ID");
                                            ui.add(
                                                egui::TextEdit::singleline(new_id)
                                                    .desired_width(130.),
                                            );
                                        });
                                        let old = self.old.get(&key).filter(|(id, _)| id == new_id);
                                        let button = if old.is_some() {
                                            "更新共享样式并关联"
                                        } else {
                                            "新存到工程并关联"
                                        };
                                        if old.is_some() {
                                            ui.colored_label(
                                                AMBER,
                                                "更新会影响引用这个样式的所有技能",
                                            );
                                        }
                                        if ui.button(button).clicked() {
                                            let mut save = (**s).clone();
                                            save.id = new_id.clone();
                                            p.save_style(&save, old.map(|(_, b)| b.as_slice()))?;
                                            saved = Some(save.id);
                                            self.old.remove(&key);
                                        }
                                    } else {
                                        ui.small("关联数据包工程后可另存为共享样式。");
                                    }
                                    Ok(())
                                });
                        result.body_returned.transpose()?;
                        Ok(())
                    })
                    .inner?;
                    if let Some(id) = saved {
                        *look = Look::Reference(id);
                    }
                }
            }
        }
        ui.separator();
        Ok(())
    }
}
