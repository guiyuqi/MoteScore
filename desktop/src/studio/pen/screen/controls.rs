use super::*;
use egui::{DragValue, Slider};
use mcfx::effect::cadence::screen::standard_cameras;

const TOOLS: [(Action, &str); 7] = [
    (Action::Essential, "关键"),
    (Action::Blank, "留白"),
    (Action::Auto, "自动"),
    (Action::Protect, "保护"),
    (Action::Density, "加密"),
    (Action::Thin, "疏开"),
    (Action::Retime, "调时"),
];

fn tool_picker(ui: &mut Ui, tool: &mut Action, prefix: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        ui.spacing_mut().button_padding.x = 4.;
        for (action, label) in TOOLS {
            hit(
                ui.selectable_value(tool, action, label)
                    .on_hover_text(match action {
                        Action::Essential => "优先维持这段轮廓。未开启连续性时将选用轮廓优先。",
                        Action::Blank => "保留原排程，不往这里补点，也不计入缺口风险。",
                        Action::Protect => "锁住原排程，继续检查这段的缺口。",
                        Action::Density => "提高局部的补点优先级。",
                        Action::Thin => "降低局部的补点优先级。",
                        Action::Retime => "只调配出现时刻，不在弧段内插值。",
                        Action::Auto => "按本层的默认策略调配。",
                    }),
                &format!("{prefix}{label}"),
            );
        }
    });
}

fn interval(ui: &mut Ui, rule: &mut Rule, duration: u32) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut rule.start)
                .range(0..=duration - 1)
                .prefix("起 "),
        );
        let mut end = if rule.end == 0 {
            duration
        } else {
            rule.end.max(rule.start + 1)
        };
        ui.add(
            DragValue::new(&mut end)
                .range(rule.start + 1..=duration)
                .prefix("止 "),
        );
        if rule.end != 0 || end != duration {
            rule.end = end;
        }
        if button(ui, "跟随全程") {
            rule.start = 0;
            rule.end = 0;
        }
    })
    .response
    .on_hover_text("从起刻生效，止刻起停用。跟随全程会随作品长度自动延伸。");
    ui.horizontal_wrapped(|ui| {
        let [a, b] = &mut rule.arc;
        ui.small("弧长");
        ui.add(
            DragValue::new(a)
                .speed(0.002)
                .range(0.0..=(*b - 0.001).max(0.))
                .clamp_existing_to_range(false)
                .max_decimals(4),
        );
        ui.label("至");
        ui.add(
            DragValue::new(b)
                .speed(0.002)
                .range((*a + 0.001).min(1.)..=1.0)
                .clamp_existing_to_range(false)
                .max_decimals(4),
        );
    });
    ui.add(
        Slider::new(&mut rule.strength, 0.0..=1.)
            .text("强度")
            .fixed_decimals(2),
    );
}

fn xyz(ui: &mut Ui, title: &str, p: &mut Point) {
    ui.horizontal_wrapped(|ui| {
        ui.label(title);
        for (coord, axis) in p.iter_mut().zip(["X", "Y", "Z"]) {
            ui.add(
                DragValue::new(coord)
                    .prefix(axis)
                    .speed(0.03)
                    .max_decimals(3),
            );
        }
    });
}

impl Desk {
    pub(in crate::studio::pen) fn camera_buttons(&mut self, app: &Studio, ui: &mut Ui) {
        self.bind(app);
        let n = self.draft.cameras.len();
        ui.add_enabled_ui(n > 1, |ui| {
            if button(ui, "上一镜头") {
                self.camera = (self.camera + n - 1) % n;
            }
            if button(ui, "下一镜头") {
                self.camera = (self.camera + 1) % n;
            }
        });
    }

    fn choose_camera(&mut self, ui: &mut Ui) {
        self.camera = self.camera.min(self.draft.cameras.len() - 1);
        let menu = egui::ComboBox::from_id_salt("screen_camera")
            .width(102.)
            .selected_text(&self.draft.cameras[self.camera].name)
            .show_ui(ui, |ui| {
                for (i, c) in self.draft.cameras.iter().enumerate() {
                    hit(
                        ui.selectable_value(&mut self.camera, i, &c.name),
                        &format!("补笔机位{}", i + 1),
                    );
                }
            });
        hit(menu.response, "补笔机位");
        hit(ui.checkbox(&mut self.heat, "热区"), "补笔热区");
        ui.add_enabled_ui(self.trial.is_some(), |ui| {
            hit(ui.checkbox(&mut self.compare, "对照"), "补笔对照");
        });
        if self.compare && self.trial.is_some() {
            hit(
                ui.checkbox(&mut self.wipe, "划屏")
                    .on_hover_text("按住左键移动分界线。左侧原稿，右侧试算。取消划屏可继续框选。"),
                "补笔划屏",
            );
        }
    }

    fn rules(&mut self, ui: &mut Ui, tick: u32, duration: u32) {
        ui.small("选择工具，左拖框选。穿过多段时分别添加规则。");
        tool_picker(ui, &mut self.tool, "框选");
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut self.single_tick, "仅本刻"), "补笔仅本刻");
            if button(ui, "选整笔") {
                self.add_rules(vec![[0., 1.]], tick);
            }
        });
        ui.separator();
        let list = &mut self.draft.rules;
        if list.is_empty() {
            ui.small("未设规则。试算时将按所选机位检查整笔。");
            return;
        }
        self.selected = self.selected.min(list.len() - 1);
        let label = |i: usize| {
            let r = &list[i];
            let tool = TOOLS
                .iter()
                .find(|(action, _)| *action == r.action)
                .unwrap()
                .1;
            format!(
                "{} · {}  {:.1}至{:.1}%",
                i + 1,
                tool,
                r.arc[0] * 100.,
                r.arc[1] * 100.
            )
        };
        let mut delete = false;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("screen_rule")
                .width(164.)
                .selected_text(label(self.selected))
                .show_ui(ui, |ui| {
                    for i in 0..list.len() {
                        ui.selectable_value(&mut self.selected, i, label(i));
                    }
                });
            delete = button(ui, "删本段");
        });
        if delete {
            list.remove(self.selected);
            self.selected = self.selected.saturating_sub(1);
            return;
        }
        let rule = &mut list[self.selected];
        tool_picker(ui, &mut rule.action, "改为");
        interval(ui, rule, duration);
    }

    fn edit_camera(&mut self, ui: &mut Ui) {
        let list = &mut self.draft.cameras;
        ui.horizontal_wrapped(|ui| {
            if list.len() < 6 && button(ui, "复制机位") {
                let mut lens = list[self.camera].clone();
                lens.name = (1..)
                    .map(|n| format!("自定{n}"))
                    .find(|name| list.iter().all(|c| c.name.trim() != name))
                    .unwrap();
                self.camera = list.len();
                list.push(lens);
            }
            if list.len() > 1 && button(ui, "删机位") {
                list.remove(self.camera);
                self.camera = self.camera.min(list.len() - 1);
            }
            if button(ui, "标准四机位") {
                *list = standard_cameras();
                self.camera = 0;
            }
        });
        let c = &mut list[self.camera];
        ui.push_id(("camera", self.camera), |ui| {
            ui.horizontal(|ui| {
                ui.label("名称");
                ui.add(egui::TextEdit::singleline(&mut c.name).char_limit(48));
            });
            ui.horizontal_wrapped(|ui| {
                hit(
                    ui.add(
                        DragValue::new(&mut c.fov)
                            .range(20.0..=120.)
                            .speed(0.2)
                            .prefix("视角 ")
                            .suffix("°")
                            .max_decimals(2),
                    ),
                    "补笔视角",
                );
                hit(
                    ui.add(
                        DragValue::new(&mut c.weight)
                            .range(0.0..=10.)
                            .speed(0.02)
                            .prefix("权重 ")
                            .max_decimals(2),
                    )
                    .on_hover_text("0 只预览，不参与评估。"),
                    "补笔权重",
                );
            });
            xyz(ui, "机位", &mut c.eye);
            xyz(ui, "目标", &mut c.target);
            let mut moving = c.end_eye.is_some() || c.end_target.is_some();
            let r = ui.checkbox(&mut moving, "移动到末刻");
            if hit(r, "补笔运镜") {
                c.end_eye = moving.then_some(c.eye);
                c.end_target = moving.then_some(c.target);
            }
            if moving {
                // Imported tracks may animate just one channel. Opening the tab
                // alone must not add keys to the other channel.
                let mut eye = c.end_eye.unwrap_or(c.eye);
                let mut target = c.end_target.unwrap_or(c.target);
                let old = (eye, target);
                xyz(ui, "终点", &mut eye);
                xyz(ui, "看向", &mut target);
                if eye != old.0 {
                    c.end_eye = Some(eye);
                }
                if target != old.1 {
                    c.end_target = Some(target);
                }
                ui.small("机位和目标在全程线性移动。拖动时间轴检查取景。");
            }
            ui.small("坐标相对于作品原点，单位为格。右拖环绕起始目标，滚轮调整视角。");
        });
    }

    fn budget(&mut self, ui: &mut Ui) {
        let d = &mut self.draft;
        ui.horizontal_wrapped(|ui| {
            for (v, label, min, max) in [
                (&mut d.spacing_px, "间距 ", 1., 128.),
                (&mut d.gap_px, "缺口 ", 1., 160.),
                (&mut d.radius_px, "半径 ", 0., 32.),
                (&mut d.min_px, "最小 ", 0., 8.),
            ] {
                hit(
                    ui.add(
                        DragValue::new(v)
                            .speed(0.1)
                            .range(min..=max)
                            .max_decimals(2)
                            .prefix(label)
                            .suffix(" px"),
                    ),
                    &format!("补笔{}", label.trim()),
                );
            }
        });
        ui.small("按 1280 × 720 参考图计算，缩放窗口不会改变结果。");
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("共享组");
            ui.add(
                egui::TextEdit::singleline(&mut d.group)
                    .hint_text("空白表示独立")
                    .char_limit(48),
            );
        });
        ui.add(Slider::new(&mut d.priority, 1..=100).text("优先级"));
        ui.add(
            Slider::new(&mut d.lend, 0.0..=1.)
                .text("出借比例")
                .fixed_decimals(2),
        );
        ui.small("为同组笔触填写相同的小写 ID。把主轮廓的优先级调高，在「检查」中核对借点记录。");
    }

    pub(in crate::studio::pen) fn panel(&mut self, app: &mut Studio, ui: &mut Ui, duration: u32) {
        self.bind(app);
        let mut apply = false;
        ui.spacing_mut().item_spacing.y = 5.;
        ui.horizontal_wrapped(|ui| {
            if hit(
                ui.button("试算")
                    .on_hover_text("只生成对照，作品保持原样。"),
                "试算补笔",
            ) {
                app.running = false;
                if let Err(e) = self.preview(app) {
                    self.note = format!("{e:#}");
                }
            }
            apply = hit(
                ui.add_enabled(self.trial.is_some(), egui::Button::new("应用"))
                    .on_hover_text("写入当前层，Ctrl+Z 一次撤销。"),
                "应用补笔",
            );
            if hit(ui.button("还原草稿"), "还原补笔") {
                self.reset(app);
            }
        });
        if apply {
            if let Err(e) = self.commit(app) {
                self.note = format!("{e:#}");
            }
            return;
        }
        let row = &app.doc["emitters"][self.layer];
        let original = cadence::read(row);
        if !self.note.is_empty() {
            ui.colored_label(GOLD, &self.note);
        } else if let Some(t) = &self.trial {
            ui.colored_label(MINT, &t.summary);
        } else if self.pending(original.screen.as_deref()) {
            ui.colored_label(
                GOLD,
                if self.in_guard() {
                    "草稿待试算 · 应用或还原后可切层"
                } else {
                    "草稿待试算 · 切换图层将丢弃"
                },
            );
        } else if original.screen.is_none() {
            ui.small("选择机位和补笔方式后试算。");
        } else {
            ui.colored_label(MINT, "已应用 · 修改后可试算对照");
        }
        let current = stats(
            self.trial.as_ref().map_or(&app.effect, |t| &t.effect),
            row["id"].as_str().unwrap(),
        );
        if (self.trial.is_some() || !self.pending(original.screen.as_deref()))
            && let Some(warning) = current.map(|s| &s.warning).filter(|s| !s.is_empty())
        {
            ui.colored_label(GOLD, warning);
        }
        if !self.remove
            && self.tab == Tab::Rules
            && (self.trial.is_some() || !self.pending(original.screen.as_deref()))
            && let Some(metric) = current.and_then(|s| s.frames.get(app.tick as usize))
            && metric.active
            && metric.longest_px > 0.
            && let Some(lens) = self.draft.cameras.get(metric.camera)
        {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("{} · 缺口 {:.1} px", lens.name, metric.longest_px));
                if hit(ui.small_button("定位"), "定位本刻缺口") {
                    self.camera = metric.camera;
                    self.heat = true;
                    app.running = false;
                }
            });
        }
        let before = (self.draft.clone(), self.alternate, self.remove);
        let mut quick = None;
        ui.horizontal_wrapped(|ui| self.choose_camera(ui));
        ui.horizontal_wrapped(|ui| {
            if original.screen.is_some() {
                hit(ui.checkbox(&mut self.remove, "关闭补笔"), "关闭补笔");
            }
            ui.add_enabled_ui(!self.remove, |ui| {
                for (p, label) in [(Profile::Screen, "屏幕保真"), (Profile::Repair, "智能补笔")]
                {
                    hit(
                        ui.selectable_value(&mut self.draft.profile, p, label),
                        label,
                    );
                }
            });
        });
        if self.remove {
            ui.small("应用后恢复「节奏的保真设置」，移除本层机位和规则。");
        } else {
            if row["schedule"]["interval_ticks"] == 1 {
                hit(
                    ui.checkbox(&mut self.alternate, "试算时改为隔刻发射"),
                    "补笔隔刻",
                );
                ui.small("本层逐刻发射。启用隔刻会减少发射总量，可先试算。");
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                ui.spacing_mut().button_padding.x = 6.;
                for (tab, label) in [
                    (Tab::Rules, "局部"),
                    (Tab::Guard, "连续"),
                    (Tab::Segments, "分段"),
                    (Tab::Cameras, "镜头"),
                    (Tab::Budget, "预算"),
                    (Tab::Report, "检查"),
                ] {
                    hit(
                        ui.selectable_value(&mut self.tab, tab, label),
                        &format!("补笔{label}"),
                    );
                }
            });
            match self.tab {
                Tab::Rules => self.rules(ui, app.tick, duration),
                Tab::Guard => {
                    quick = self.diagnostics(app, ui, original.screen.as_deref());
                }
                Tab::Cameras => self.edit_camera(ui),
                Tab::Segments => self.segment_panel(app, ui, duration, original.screen.as_deref()),
                Tab::Budget => self.budget(ui),
                Tab::Report => self.report(app, ui, original.screen.as_deref()),
            }
        }
        if before.0 != self.draft || before.1 != self.alternate || before.2 != self.remove {
            self.invalidate();
        } else if let Some((action, arc)) = quick {
            self.repair_arc(app, action, arc);
        }
    }
}
