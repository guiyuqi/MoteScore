use super::*;

impl Desk {
    pub(in crate::studio::ride::component) fn panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        c: &Definition,
    ) -> Result<()> {
        let n = duration(&app.doc);
        if self.source != app.snapshot || self.id != c.id {
            let keep = self.id == c.id
                && members(c).any(|id| id == self.q.member)
                && members(c).any(|id| id == self.q.other);
            let previous = self.q.clone();
            self.begin(app, c, 1);
            if keep && previous.end < n && previous.tick < n {
                self.q = previous
            }
        }
        self.poll(ui);
        ui.horizontal_wrapped(|ui| {
            if button(ui, "返回组件") {
                *self = Self::default()
            }
            ui.colored_label(MINT, "余辉检查");
            ui.checkbox(&mut self.overlay, "叠图");
        });
        if !self.open {
            return Ok(());
        }
        if n < 3 || members(c).count() < 2 {
            ui.small("请启用至少两位成员，并保留三刻以上的时间轴。");
            return Ok(());
        }
        let busy = self.job.is_some();
        let old = self.q.clone();
        let mut op = None;
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (title, id, other) in [
                    ("修正", &mut self.q.member, &old.other),
                    ("参照", &mut self.q.other, &old.member),
                ] {
                    ui.label(title);
                    ComboBox::from_id_salt(title)
                        .width(76.)
                        .selected_text(id.as_str())
                        .show_ui(ui, |ui| {
                            for name in members(c) {
                                ui.add_enabled_ui(name != other, |ui| {
                                    ui.selectable_value(id, name.to_owned(), name)
                                });
                            }
                        });
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding.x = 5.;
                ui.spacing_mut().item_spacing.x = 4.;
                if button(ui, "互换") {
                    std::mem::swap(&mut self.q.member, &mut self.q.other);
                }
                for (id, label) in VIEWS {
                    if hit(
                        ui.selectable_value(&mut self.q.view, id.into(), label),
                        &format!("余辉{label}"),
                    ) {
                        app.camera = camera(id)
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut self.q.start)
                        .prefix("起 ")
                        .range(self.q.end.saturating_sub(120)..=self.q.end - 2),
                );
                ui.add(
                    DragValue::new(&mut self.q.end)
                        .prefix("止 ")
                        .range(self.q.start + 2..=(self.q.start + 120).min(n - 1)),
                );
                if button(ui, "当前附近") {
                    (self.q.start, self.q.end) = span(n, app.tick);
                }
            });
            if self.q != old {
                self.invalidate()
            }
            ui.horizontal_wrapped(|ui| {
                if button(ui, "分析此刻") {
                    op = Some(Run::Inspect)
                }
                if button(ui, "试算局部") {
                    op = Some(Run::Auto)
                }
                if hit(ui.selectable_label(self.manual, "手调"), "局部手调") {
                    self.manual = !self.manual;
                }
            });
            if self.manual {
                op = self.manual_controls(ui, c).or(op.take());
            } else {
                ui.collapsing("试算范围", |ui| {
                    ui.add(egui::Slider::new(&mut self.q.limit, 0.0..=2.).text("偏移上限"));
                    ui.checkbox(&mut self.q.retime, "允许局部调速");
                });
            }
        });
        if old.limit != self.q.limit || old.retime != self.q.retime {
            self.invalidate()
        }
        if let Some(op) = op {
            if matches!(&op, Run::Manual { .. }) {
                self.q.tick = app.tick.clamp(self.q.start, (self.q.end + 11).min(n - 1));
            } else {
                self.locate(app.tick, n);
            }
            self.request(app, ui.ctx(), op)?;
        }
        if self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("正在按出生刻核对轮廓…");
            });
            return Ok(());
        }
        if !self.status.is_empty() {
            ui.colored_label(GOLD, &self.status);
        }
        if self.review.as_ref().is_some_and(|r| r.candidate.is_some()) {
            let prev = self.preview;
            let apply = ui
                .horizontal_wrapped(|ui| {
                    hit(
                        ui.selectable_value(&mut self.preview, false, "工程稿"),
                        "余辉工程稿",
                    );
                    hit(
                        ui.selectable_value(&mut self.preview, true, "修正稿"),
                        "余辉修正稿",
                    );
                    self.preview && button(ui, "采用局部修正")
                })
                .inner;
            if self.preview != prev {
                self.origin = None
            }
            if apply {
                return self.apply(app);
            }
            let r = &self.review.as_ref().unwrap().report;
            let risk = |k: &str| pct(&r[k]["focus"]["total"]);
            ui.label(format!("当前遮挡 {} → {}", risk("before"), risk("after")));
            if let Ok(nudge) = serde_json::from_value::<Nudge>(r["proposal"].clone()) {
                let [x, y, z] = nudge.offset;
                ui.small(format!(
                    "位移 {x:.2} / {y:.2} / {z:.2} · 调速 {:+.2} 刻",
                    nudge.pace
                ));
            }
            if r["manual"] == true {
                ui.colored_label(GOLD, "手调结果请核对各机位后再采用。");
            }
        }
        if self.report().is_some() {
            self.summary(ui, app)?;
        } else if !self.manual {
            ui.small("拖青条选修正时段。分析对比当刻、近三刻与更早的残留，试算后可切换原稿。");
        }
        Ok(())
    }

    fn manual_controls(&mut self, ui: &mut Ui, c: &Definition) -> Option<Run> {
        let old = self.value.clone();
        let mut op = None;
        let mut row = self.edit.min(c.nudges.len());
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("trail_editor")
                .width(145.)
                .show_index(ui, &mut row, c.nudges.len() + 1, |k| {
                    if k == 0 {
                        "新建修正".into()
                    } else {
                        let v = &c.nudges[k - 1];
                        format!("{} · {}–{}", v.member, v.start, v.end)
                    }
                });
            ui.checkbox(&mut self.value.enabled, "启用");
        });
        if self.edit != row {
            self.edit = row;
            self.invalidate();
            if row > 0 {
                self.value = c.nudges[row - 1].clone();
                self.q.member.clone_from(&self.value.member);
                if self.q.other == self.q.member {
                    self.q.other = members(c)
                        .find(|id| *id != self.q.member)
                        .unwrap_or(&c.id)
                        .into();
                }
                self.q.start = self.value.start;
                self.q.end = self.value.end;
            }
        }
        vector(ui, &mut self.value.offset);
        self.value.offset = self.value.offset.map(|v| v.clamp(-4., 4.));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.value.pace)
                    .speed(0.1)
                    .prefix("提前 ")
                    .suffix(" 刻")
                    .range(-6.0..=6.),
            );
            if button(ui, "预览手调") {
                let mut v = self.value.clone();
                v.start = self.q.start;
                v.end = self.q.end;
                v.member = self.q.member.clone();
                op = Some(Run::Manual {
                    row: row.checked_sub(1),
                    value: Some(v),
                });
            }
            if row > 0 && button(ui, "预览移除") {
                op = Some(Run::Manual {
                    row: Some(row - 1),
                    value: None,
                })
            }
        });
        if self.value != old {
            self.invalidate()
        }
        op
    }
    fn summary(&mut self, ui: &mut Ui, app: &mut Studio) -> Result<()> {
        let report = self.report().unwrap();
        let f = &report["focus"];
        let t = tick(&f["tick"]);
        let mut jump = None;
        let mut origin = None;
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if button(ui, &format!("分析刻 {t}")) {
                jump = Some(t);
            }
            ui.label(format!("遮挡 {} · {} px²", pct(&f["total"]), f["area"]))
                .on_hover_text("两位成员在参考画幅中的覆盖面积，按近 12 刻估计");
        });
        egui::Grid::new("trail-contributions")
            .num_columns(2)
            .show(ui, |ui| {
                for (name, k, color) in [
                    ("近三刻", "recent", MINT),
                    ("本方残影", "mine_old", GOLD),
                    ("参照残影", "other_old", SKY),
                    ("双方残影", "both_old", RED),
                ] {
                    ui.colored_label(color, format!("{name} {}", pct(&f[k])));
                    if matches!(k, "mine_old" | "both_old") {
                        ui.end_row();
                    }
                }
            });
        ui.small("点出生刻回看，选中的一批有金色标记");
        let rows = f["origins"].as_array().into_iter().flatten();
        ui.horizontal_wrapped(|ui| {
            for row in rows {
                let id = row["member"].as_str().unwrap_or("");
                let at = tick(&row["tick"]);
                let active = self.origin.as_ref().is_some_and(|q| q.0 == id && q.1 == at);
                let c = if id == self.q.member { MINT } else { SKY };
                if ui
                    .selectable_label(active, egui::RichText::new(format!("{id} {at}")).color(c))
                    .on_hover_text(format!("遮挡 {} 像素", row["pixels"]))
                    .clicked()
                {
                    jump = Some(if active { t } else { at });
                    origin = Some((id.to_string(), at));
                }
            }
        });
        ui.small(format!(
            "独立三刻 {} · 峰速 {:.3} · 加速度 {:.3}",
            pct(&f["short"]),
            report["speed"].as_f64().unwrap_or_default(),
            report["acceleration"].as_f64().unwrap_or_default()
        ));
        let mut examine = None;
        ui.small("四机位 · 时窗均值 / 峰值 · 点击复查");
        for row in report["views"].as_array().into_iter().flatten() {
            let Some(&(view, name)) = VIEWS.iter().find(|p| row["view"] == p.0) else {
                continue;
            };
            let at = tick(&row["peak_tick"]);
            let label = format!(
                "{name}  {} / {} · {at} 刻",
                pct(&row["mean"]),
                pct(&row["peak"])
            );
            let margin = row["margin_px"]
                .as_f64()
                .map_or("—".into(), |m| format!("{m:.1} px"));
            if ui
                .small_button(label)
                .on_hover_text(format!(
                    "短窗均值 {} · 峰值 {} · 留白 {margin}\n切换到该机位峰值，重新分析工程稿",
                    pct(&row["short_mean"]),
                    pct(&row["short_peak"])
                ))
                .clicked()
            {
                examine = Some((view, at));
            }
        }
        if let Some(t) = jump {
            app.jump(t);
            self.origin = origin;
        }
        if let Some((view, t)) = examine {
            self.q.view = view.into();
            app.camera = camera(view);
            self.locate(t, duration(&app.doc));
            self.request(app, ui.ctx(), Run::Inspect)?;
        }
        Ok(())
    }
}
