use super::*;
impl Desk {
    pub(in crate::studio::ride::component) fn panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        c: &Definition,
    ) -> Result<()> {
        if self.component != c.id {
            self.begin(app, c)
        }
        let n = duration(&app.doc);
        self.active = self.active.min(c.wakes.len().saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            if button(ui, "返回组件") {
                *self = Self::default()
            }
            ui.colored_label(MINT, "运动事件");
            ui.checkbox(&mut self.aids, "辅助线");
        });
        if !self.open {
            return Ok(());
        }
        let Some(old) = c.wakes.get(self.active) else {
            ui.label("选择触发条件");
            ui.small(
                "事件跟随分合与修正后的挂点。水面和球体由你放置，原版数据包会记录算好的落点。",
            );
            self.create(ui, app, c, n)?;
            return Ok(());
        };
        let previous = self.active;
        let mut enabled = old.enabled;
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("wake_rule").width(154.).show_index(
                ui,
                &mut self.active,
                c.wakes.len(),
                |i| {
                    let q = &c.wakes[i];
                    format!("{} · {}", title(&q.kind), q.id)
                },
            );
            ui.checkbox(&mut enabled, "启用");
        });
        let old = &c.wakes[self.active];
        let mut r = old.clone();
        if previous == self.active {
            r.enabled = enabled
        } else {
            self.cancel();
        }
        self.refresh(app, c)?;
        let pending = self.hits(&r).count();
        let amount = self.hits(&r).map(|v| tick(&v["points"])).sum::<u32>();
        ui.horizontal_wrapped(|ui| {
            if pending > 0
                && button(ui, "定位首响")
                && let Some(h) = self.hits(&r).next()
            {
                app.jump(tick(&h["tick"]))
            }
            ui.colored_label(
                if amount > 0 { MINT } else { GOLD },
                format!("{pending} 次 · {amount} 点"),
            );
        });
        ui.horizontal_wrapped(|ui| {
            for (j, label) in ["触发", "反馈", "预算", "管理"].iter().enumerate() {
                hit(
                    ui.selectable_value(&mut self.page, j, *label),
                    &format!("运动事件{label}"),
                );
            }
        });
        ui.separator();
        match self.page {
            0 => trigger(ui, c, &mut r, n),
            1 => design(ui, &mut r),
            2 => self.analysis(ui, app, &r),
            _ => {
                ui.label("添加独立规则");
                self.create(ui, app, c, n)?;
                if button(ui, "删除此规则") {
                    let mut rules = c.wakes.clone();
                    rules.remove(self.active);
                    self.active = self.active.min(rules.len().saturating_sub(1));
                    self.page = 0;
                    write(&mut app.doc, c, rules)?;
                    app.running = false;
                }
                return Ok(());
            }
        }
        if &r != old {
            let mut rules = c.wakes.clone();
            rules[self.active] = r;
            write(&mut app.doc, c, rules)?;
            app.running = false;
        } else if !r.enabled {
            ui.small("规则已停用。");
        } else if pending == 0 {
            let message = match &*r.kind {
                "plane" => "还没有从上向下穿过水面的挂点。可调整水位或改动轨迹。",
                "near" => "至少需要两名成员从范围外靠近。试着调整半径。",
                "enter" => "挂点需从球外进入。试着移动球心。",
                "arrive" => "需要所有选中挂点同时在球内。",
                "turn" => "转向不足。试着降低角度。",
                _ => "请检查分队或合队时刻是否在触发时窗内。",
            };
            ui.colored_label(GOLD, message);
        } else if amount == 0 {
            ui.colored_label(
                GOLD,
                "已触发，未分到响应点。检查延迟、寿命与该时段可用的 dust 点。",
            );
        }
        Ok(())
    }
    fn create(&mut self, ui: &mut Ui, app: &mut Studio, c: &Definition, n: u32) -> Result<()> {
        let mut choice = None;
        ui.horizontal_wrapped(|ui| {
            for (id, label) in KINDS {
                if button(ui, label) {
                    choice = Some(id)
                }
            }
        });
        ui.small("触水检测下穿水面，靠近检测两两间距。入区和到齐使用球体，急转按转向角触发，分队与合队跟随队形片段。");
        if let Some(kind) = choice {
            let mut rules = c.wakes.clone();
            rules.push(suggested_rule(c, kind, n, app.tick)?);
            write(&mut app.doc, c, rules)?;
            self.active = c.wakes.len();
            self.page = 0;
            app.running = false;
        }
        Ok(())
    }
    fn analysis(&self, ui: &mut Ui, app: &mut Studio, r: &Rule) {
        let requested = self.report["requested"].as_u64().unwrap_or(0);
        let actual = self.report["emitted"].as_u64().unwrap_or(0);
        let ratio = if requested > 0 {
            (actual as f64 / requested as f64) as f32
        } else {
            0.
        };
        ui.label("全部规则 · 实际点数 / 申请点数");
        ui.add(
            egui::ProgressBar::new(ratio)
                .fill(if actual < requested { GOLD } else { MINT })
                .text(format!("{actual} / {requested}")),
        );
        ui.small(format!(
            "合并 {} 次 · 抑制 {} 次 · 峰值 {} 点",
            self.report["merged"], self.report["suppressed"], app.effect.counts.peak
        ));
        ui.small(
            "用本组件可调配的 dust 点等量替换，单刻最多分配三分之一。保留各成员至少一半轮廓。",
        );
        ui.separator();
        ui.label("本规则 · 点时刻查看接触和反馈");
        for h in self.hits(r) {
            let at = tick(&h["tick"]);
            let a = tick(&h["start"]);
            let b = tick(&h["end"]);
            let points = tick(&h["points"]);
            let names = h["members"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("、");
            let [x, y, z] = point(&h["position"]);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button(format!("触发 {at}"))
                    .on_hover_text(format!("{names}  ·  ({x:.2}, {y:.2}, {z:.2})"))
                    .clicked()
                {
                    app.jump(at)
                }
                if ui.small_button(format!("反馈 {a}–{b}")).clicked() {
                    app.jump(a)
                }
                ui.colored_label(if points > 0 { MINT } else { GOLD }, format!("{points} 点"));
            });
        }
    }
}
fn trigger(ui: &mut Ui, c: &Definition, r: &mut Rule, n: u32) {
    ui.horizontal_wrapped(|ui| {
        let mut end = r.end.unwrap_or(n - 1);
        ui.add(DragValue::new(&mut r.start).prefix("起 ").range(0..=end));
        if ui
            .add(
                DragValue::new(&mut end)
                    .prefix("止 ")
                    .range(r.start..=n - 1),
            )
            .changed()
        {
            r.end = Some(end)
        }
        if button(ui, "全程") {
            r.start = 0;
            r.end = None
        }
    });
    match &*r.kind {
        "plane" => {
            ui.add(
                DragValue::new(&mut r.center[1])
                    .range(-64.0..=64.)
                    .speed(0.02)
                    .prefix("水位 Y "),
            );
        }
        "enter" | "arrive" => {
            ui.small("球心");
            vector(ui, &mut r.center);
            r.center = r.center.map(|x| x.clamp(-64., 64.));
        }
        "turn" => {
            ui.add(
                DragValue::new(&mut r.angle)
                    .prefix("转向角 ")
                    .suffix("°")
                    .speed(0.5)
                    .range(0.0..=180.),
            );
        }
        _ => {}
    }
    if matches!(&*r.kind, "near" | "enter" | "arrive") {
        ui.add(
            DragValue::new(&mut r.radius)
                .prefix(if r.kind == "near" {
                    "靠近距离 "
                } else {
                    "半径 "
                })
                .speed(0.02)
                .range(0.01..=64.),
        );
    }
    ui.small("局部挂点 · 拖青点，Ctrl 调高，Shift 吸附");
    vector(ui, &mut r.socket);
    r.socket = r.socket.map(|x| x.clamp(-64., 64.));
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut r.first, "仅首次");
        ui.add(
            DragValue::new(&mut r.cooldown)
                .prefix("冷却 ")
                .suffix(" 刻")
                .range(0..=72000),
        );
        ui.add(
            DragValue::new(&mut r.limit)
                .prefix("最多 ")
                .suffix(" 次")
                .range(1..=128),
        );
    });
    ui.add(
        DragValue::new(&mut r.merge)
            .prefix("合并距离 ")
            .range(0.0..=16.)
            .speed(0.02),
    );
    let head = if r.members.is_empty() {
        "参与 · 全部启用成员".into()
    } else {
        format!("参与 · 选定 {} 份", r.members.len())
    };
    egui::CollapsingHeader::new(head)
        .id_salt("wake_members")
        .show(ui, |ui| {
            if button(ui, "跟随全部成员") {
                r.members.clear()
            }
            let mut selected = if r.members.is_empty() {
                ids(c).map(str::to_owned).collect()
            } else {
                r.members.clone()
            };
            ui.horizontal_wrapped(|ui| {
                for id in ids(c) {
                    let mut on = selected.iter().any(|name| name == id);
                    let min = if r.kind == "near" { 2 } else { 1 };
                    if ui
                        .add_enabled(
                            !on || selected.len() > min,
                            egui::Checkbox::new(&mut on, id),
                        )
                        .changed()
                    {
                        if on {
                            selected.push(id.into())
                        } else {
                            selected.retain(|q| q != id)
                        }
                        r.members.clone_from(&selected);
                    }
                }
            });
        });
}
fn design(ui: &mut Ui, r: &mut Rule) {
    ui.horizontal_wrapped(|ui| {
        for (id, name) in LOOKS {
            hit(
                ui.selectable_value(&mut r.pattern, id.into(), name),
                &format!("反馈{name}"),
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("颜色");
        let mut rgb = r.color.map(|x| x as f32);
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            r.color = rgb.map(f64::from);
        }
        ui.add(
            DragValue::new(&mut r.points)
                .prefix("每刻 ")
                .suffix(" 点")
                .range(1..=32),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut r.size)
                .prefix("半径 ")
                .range(0.01..=16.)
                .speed(0.02),
        );
        ui.add(
            DragValue::new(&mut r.scale)
                .prefix("颗粒 ")
                .range(0.05..=4.)
                .speed(0.01),
        );
        ui.add(
            DragValue::new(&mut r.delay)
                .prefix("延迟 ")
                .suffix(" 刻")
                .range(0..=320),
        );
        ui.add(
            DragValue::new(&mut r.duration)
                .prefix("寿命 ")
                .suffix(" 刻")
                .range(1..=320),
        );
    });
    ui.add(egui::Slider::new(&mut r.inherit, -1.0..=1.).text("继承速度"));
    ui.small("拖时间条金点调延迟和寿命。反馈在原有点数中分配。");
}
