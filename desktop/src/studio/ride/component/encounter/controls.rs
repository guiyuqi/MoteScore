use super::*;
const MODES: [(&str, &str); 7] = [
    ("auto", "多视角智能避让"),
    ("space", "仅空间避让"),
    ("lift", "抬升"),
    ("side", "侧移"),
    ("pace", "调速"),
    ("bank", "侧倾"),
    ("rules", "仅执行规则"),
];
const PREFERENCES: [(&str, &str); 6] = [
    ("balanced", "均衡"),
    ("outline", "轮廓优先"),
    ("frame", "留白优先"),
    ("motion", "运动优先"),
    ("original", "原轨迹优先"),
    ("legacy", "旧版评分"),
];
const KINDS: [(&str, &str); 6] = [
    ("meet", "定点交会"),
    ("follow", "跟随"),
    ("distance", "保持距离"),
    ("separate", "分离"),
    ("orbit", "环绕"),
    ("allow", "允许交叠"),
];

fn title<'a>(choices: &'a [(&str, &str)], value: &str) -> &'a str {
    choices
        .iter()
        .find(|(k, _)| *k == value)
        .map_or("未指定", |(_, v)| v)
}
fn choose(ui: &mut Ui, label: &str, choices: &[(&str, &str)], value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ComboBox::from_id_salt(label)
            .width(150.)
            .selected_text(title(choices, value))
            .show_ui(ui, |ui| {
                for (id, name) in choices {
                    ui.selectable_value(value, (*id).into(), *name);
                }
            });
    });
}
fn method(value: &Value) -> &'static str {
    match value.as_str().unwrap_or("") {
        "none" => "无位移修正",
        "diagonal" => "斜移",
        mode => title(&MODES, mode),
    }
}
fn span(r: &Rule) -> String {
    format!("{}　{}–{} 刻", title(&KINDS, &r.kind), r.start, r.end)
}
pub(in crate::studio::ride::component) fn camera(view: &str) -> Camera {
    let (yaw, pitch, distance): (f32, f32, f32) = match view {
        "side" => (-90., 0.286, 14.),
        "top" => (0., 90., 16.47),
        "detail" => (0., 4.479, 6.),
        _ => (0., 0.501, 8.),
    };
    Camera {
        yaw: yaw.to_radians(),
        pitch: pitch.to_radians(),
        target: [0., 3.15, 0.],
        zoom: 4. / (distance * (38.5_f32).to_radians().tan()),
    }
}
fn jump(app: &mut Studio, t: &Value) {
    if let Some(k) = t.as_f64() {
        app.jump(k.round() as u32);
    }
}

fn pair(v: &Value) -> String {
    let label = |name: &str| v[name].as_str().unwrap_or("");
    if label("a").is_empty() || label("b").is_empty() {
        return "无成员交叠".into();
    }
    format!("{} ↔ {}", label("a"), label("b"))
}
pub(super) fn describe(v: &Value) -> String {
    let a = v["layer_a"].as_str().unwrap_or("");
    let b = v["layer_b"].as_str().unwrap_or("");
    let mut text = pair(v);
    if !a.is_empty() && !b.is_empty() {
        text += &format!("\n{a} · {b}");
    }
    if v["allowed"] == true {
        text += "\n允许交叠";
    }
    text
}
pub(super) fn percent(v: &Value) -> String {
    v.as_f64()
        .map_or("—".into(), |p| format!("{:.1}%", p * 100.))
}
impl Session {
    pub(super) fn summary(&self, ui: &mut Ui, app: &mut Studio, r: &Value) {
        let Some(item) = &self.comparison else { return };
        let report = &item.report;
        if item.action != Action::Inspect {
            let before = report["before"]["score"].as_f64().unwrap_or_default();
            let after = report["after"]["score"].as_f64().unwrap_or(before);
            ui.label(format!("风险 {before:.3} → {after:.3}"));
            if let Some(k) = report["keys"].as_u64() {
                ui.small(format!("{}　 ·　{k} 个修正帧", method(&report["method"])));
            }
        }
        if let Some(n) = report["constrained_ticks"].as_u64().filter(|n| *n > 0) {
            ui.colored_label(GOLD, format!("偏移受限 {n} 次，可能无法到达目标"))
                .on_hover_text("同一刻多个副本限幅时分别计数。可提高最大偏移或把目标移近。");
        }
        if let Some(views) = report["review_views"].as_array().filter(|v| !v.is_empty()) {
            let names = views
                .iter()
                .filter_map(Value::as_str)
                .map(|name| title(&VIEWS, name))
                .collect::<Vec<_>>()
                .join("、");
            ui.colored_label(GOLD, format!("请复看{names}"))
                .on_hover_text("这些机位的遮挡、余辉残留、留白损失或裁切数有上升。");
        }
        if let Some(reason) = report["blocked"].as_str() {
            ui.colored_label(GOLD, reason);
        }
        ui.small(format!(
            "发射峰值 {} · 共 {} 点 · 存活上界 {}",
            r["peak"], r["total"], r["upper"]
        ));
        let near = &r["closest"];
        let worst = &r["worst"];
        ui.horizontal_wrapped(|ui| {
            if let Some(d) = near["distance"].as_f64()
                && hit(
                    ui.button(format!("最近 {d:.3} 格"))
                        .on_hover_text(describe(near)),
                    "定位最近轮廓",
                )
            {
                jump(app, &near["tick"]);
            }
            if let Some(t) = worst["tick"].as_u64()
                && hit(
                    ui.button(format!("风险峰值 {t} 刻"))
                        .on_hover_text(describe(worst)),
                    "定位风险峰值",
                )
            {
                jump(app, &worst["tick"]);
            }
        });
        if let Some(frame) = r["frames"].get(app.tick as usize) {
            ui.small(format!("第 {} 刻　{}", app.tick, describe(frame)));
            ui.horizontal_wrapped(|ui| {
                for (key, name, color) in [
                    ("space", "空间", RED),
                    ("overlap", "遮挡", GOLD),
                    ("trail", "余辉", BLUE),
                ] {
                    ui.colored_label(color, format!("{name} {}", percent(&frame[key])));
                }
            });
        }
        if r["sampled"] == true || r["outside"].as_u64().is_some_and(|n| n > 0) {
            ui.colored_label(
                GOLD,
                format!(
                    "{}画外采样 {} · 建议实拍核对",
                    if r["sampled"] == true {
                        "已抽样 · "
                    } else {
                        ""
                    },
                    r["outside"]
                ),
            );
        }
        for row in r["views"].as_array().into_iter().flatten() {
            if row["edge"]["watch"] == true {
                let name = title(&VIEWS, row["view"].as_str().unwrap_or(""));
                let n = row["cut_births"].as_u64().unwrap_or(0);
                let margin = row["edge"]["margin_px"].as_f64().unwrap_or_default();
                let warning = if n > 0 {
                    format!("{name} · {n} 点可能出画")
                } else {
                    format!("{name} · 距画框约 {margin:.1} 像素")
                };
                if ui
                    .button(egui::RichText::new(warning).color(GOLD))
                    .on_hover_text("点此查看最贴近画框或已出画的时刻")
                    .clicked()
                {
                    app.camera = camera(row["view"].as_str().unwrap_or(""));
                    jump(app, &row["edge"]["tick"]);
                }
            }
        }
        ui.collapsing("留白、余辉与运动", |ui| {
            ui.small("点机位看最小留白 · 点平均风险看峰值");
            for row in r["views"].as_array().into_iter().flatten() {
                let view = row["view"].as_str().unwrap_or("");
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button(title(&VIEWS, view)).clicked() {
                        app.camera = camera(view);
                        jump(app, &row["edge"]["tick"]);
                    }
                    ui.label(format!("留白损失 {}", percent(&row["margin_loss"])))
                        .on_hover_text("边缘最差时刻占八成，发射点的平均损失占两成");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    for (i, (field, name)) in
                        [("fresh", "新生"), ("redraw", "重绘"), ("tail", "残留")]
                            .iter()
                            .enumerate()
                    {
                        let peak = &row["peak_risks"][i];
                        let tick = &row["peak_ticks"][i];
                        let label = format!("{name} {}", percent(&row[*field]));
                        let enabled = peak.as_f64().is_some_and(|v| v > 0.);
                        if hit(
                            ui.add_enabled(enabled, egui::Button::new(label).small())
                                .on_hover_text(format!("第 {tick} 刻 · 峰值 {}", percent(peak))),
                            &format!("定位{view}{name}"),
                        ) {
                            app.camera = camera(view);
                            jump(app, tick)
                        }
                    }
                });
            }
            if let Some(v) = r["deviation"].as_f64() {
                let metric = |k: &str| r[k].as_f64().unwrap_or_default();
                ui.small(format!(
                    "平均偏移 {v:.2} 格 · 紧凑度 {:.2} 格",
                    metric("compactness")
                ));
                ui.small(format!(
                    "峰速 {:.2} 格/刻 · 加速度 {:.2} 格/刻²",
                    metric("speed"),
                    metric("acceleration")
                ));
            }
        });
        ui.small("点机位看遮挡峰值 · 视口近似角度");
        ui.horizontal_wrapped(|ui| {
            for row in r["views"].as_array().into_iter().flatten() {
                let view = row["view"].as_str().unwrap_or("");
                let name = title(&VIEWS, view);
                let label = format!("{name} {}", percent(&row["peak"]));
                if hit(
                    ui.selectable_label(view == self.draft.view, label)
                        .on_hover_text(format!(
                            "第 {} 刻 · 平均 {}\n{}",
                            row["tick"],
                            percent(&row["mean"]),
                            describe(row)
                        )),
                    name,
                ) {
                    app.camera = camera(view);
                    if row["peak"].as_f64().is_some_and(|x| x > 0.) {
                        jump(app, &row["tick"]);
                    }
                }
            }
        });
        if let Some(retest) = r["retest"].as_array().filter(|x| !x.is_empty()) {
            ui.collapsing("建议复测时段", |ui| {
                for item in retest {
                    let view = item["view"].as_str().unwrap_or("");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(title(&VIEWS, view));
                        for (field, name) in [("from", "起"), ("tick", "峰"), ("to", "止")] {
                            if ui
                                .small_button(format!("{name} {}", item[field]))
                                .on_hover_text(describe(item))
                                .clicked()
                            {
                                app.camera = camera(view);
                                jump(app, &item[field]);
                            }
                        }
                    });
                }
            });
        }
        if let Some(trials) = report["trials"].as_array().filter(|x| !x.is_empty()) {
            ui.collapsing("各方案风险", |ui| {
                for trial in trials {
                    let name = method(&trial["mode"]);
                    let direction = if name == "仅执行规则" {
                        ""
                    } else if trial["sign"].as_f64().is_some_and(|x| x < 0.) {
                        "反向"
                    } else {
                        "正向"
                    };
                    if let Some(v) = trial["score"].as_f64() {
                        ui.small(format!("{name} {direction}　{v:.4}"));
                    }
                }
            });
        }
    }

    fn sampling_locked(&self, doc: &Value, copy: usize) -> bool {
        self.layers
            .iter()
            .any(|(id, &owner)| owner == copy && doc["sampling"]["locks"].get(id).is_some())
    }
    pub(super) fn controls(
        &mut self,
        ui: &mut Ui,
        app: &mut Studio,
        c: &Definition,
        copy: usize,
    ) -> Result<()> {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.show_paths, "轨迹");
            ui.checkbox(&mut self.show_shapes, "轮廓");
            if self.draft != self.saved && ui.small_button("重置草稿").clicked() {
                self.draft = self.saved.clone();
            }
        });
        choose(ui, "策略", &MODES, &mut self.draft.mode);
        ui.horizontal_wrapped(|ui| {
            ui.label("偏好");
            ui.add_enabled_ui(self.draft.mode == "auto", |ui| {
                ComboBox::from_id_salt("meeting_policy")
                    .width(94.)
                    .selected_text(title(&PREFERENCES, &self.draft.preference))
                    .show_ui(ui, |ui| {
                        for (id, name) in PREFERENCES {
                            hit(
                                ui.selectable_value(&mut self.draft.preference, id.into(), name),
                                name,
                            );
                        }
                    })
                    .response
                    .on_hover_text("多视角智能避让会按所选偏好排序，旧版评分用于对照旧稿");
            });
            ui.add(
                DragValue::new(&mut self.draft.margin)
                    .range(0.0..=180.0)
                    .prefix("留白 ")
                    .suffix(" px"),
            )
            .on_hover_text("画框内希望保留的安全距离，参考 Observer 机位");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("主机位");
            for (key, name) in VIEWS {
                hit(
                    ui.selectable_value(&mut self.draft.view, key.into(), name),
                    &format!("主机位{name}"),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.draft.gap)
                    .prefix("间距 ")
                    .suffix(" 格")
                    .speed(0.02)
                    .range(0.0..=8.0),
            );
            ui.add(
                DragValue::new(&mut self.draft.limit)
                    .prefix("最大偏移 ")
                    .suffix(" 格")
                    .speed(0.05)
                    .range(0.0..=32.0),
            );
        });
        ui.small("源固定 · 其他三机位辅助检查");
        ui.collapsing("固定副本", |ui| {
            for (i, q) in c.instances.iter().enumerate() {
                if !q.enabled {
                    continue;
                }
                let frozen = q.locked || self.sampling_locked(&app.doc, i + 1);
                let mut fixed = frozen || self.draft.locked.contains(&q.id);
                let label = if q.locked {
                    format!("{} · 组件锁", q.id)
                } else if frozen {
                    format!("{} · 采样锁", q.id)
                } else {
                    q.id.clone()
                };
                if ui
                    .add_enabled(!frozen, egui::Checkbox::new(&mut fixed, label))
                    .changed()
                {
                    if fixed {
                        self.draft.locked.push(q.id.clone())
                    } else {
                        self.draft.locked.retain(|x| x != &q.id)
                    }
                }
            }
        });
        let new = ui
            .horizontal_wrapped(|ui| {
                if button(ui, "添加交会") {
                    Some("meet")
                } else if button(ui, "添加环绕") {
                    Some("orbit")
                } else if button(ui, "允许交叠") {
                    Some("allow")
                } else {
                    None
                }
            })
            .inner;
        if let Some(kind) = new {
            let member = copy
                .checked_sub(1)
                .and_then(|i| c.instances.get(i))
                .filter(|q| q.enabled)
                .or_else(|| c.instances.iter().find(|q| q.enabled))
                .context("请先开启至少一个副本")?;
            ensure!(self.draft.rules.len() < 32, "每组最多 32 条规则");
            let dt = if kind == "allow" { 4 } else { 30 };
            let mut rule = Rule {
                kind: kind.into(),
                member: member.id.clone(),
                target: self.id.clone(),
                start: app.tick.saturating_sub(dt),
                end: (app.tick + dt).min(self.duration - 1),
                ..Rule::default()
            };
            if kind == "orbit" {
                rule.offset = [rule.radius, 0., 0.];
                self.draft.mode = "rules".into();
                self.draft.limit = self.draft.limit.max(6.);
            }
            self.active = self.draft.rules.len();
            self.draft.rules.push(rule);
        }
        if !self.draft.rules.is_empty() {
            self.active = self.active.min(self.draft.rules.len() - 1);
            let remove = ui
                .horizontal(|ui| {
                    ComboBox::from_id_salt("encounter_rule")
                        .width(182.)
                        .show_index(ui, &mut self.active, self.draft.rules.len(), |i| {
                            format!("{}. {}", i + 1, span(&self.draft.rules[i]))
                        });
                    button(ui, "删除")
                })
                .inner;
            if remove {
                self.draft.rules.remove(self.active);
                self.active = self.active.min(self.draft.rules.len().saturating_sub(1));
                return Ok(());
            }
            let rule = &mut self.draft.rules[self.active];
            edit_rule(ui, app, c, rule, self.duration);
        }
        Ok(())
    }
}

fn edit_rule(ui: &mut Ui, app: &mut Studio, c: &Definition, r: &mut Rule, n: u32) {
    choose(ui, "约束", &KINDS, &mut r.kind);
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("encounter_from")
            .width(94.)
            .selected_text(&r.member)
            .show_ui(ui, |ui| {
                for q in c.instances.iter().filter(|q| q.enabled) {
                    ui.selectable_value(&mut r.member, q.id.clone(), &q.id);
                }
            });
        ui.label("→");
        if r.member == r.target {
            r.target.clone_from(&c.id);
        }
        ComboBox::from_id_salt("encounter_to")
            .width(94.)
            .selected_text(if r.target == c.id { "源" } else { &r.target })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut r.target, c.id.clone(), "源");
                for q in c.instances.iter().filter(|q| q.id != r.member && q.enabled) {
                    ui.selectable_value(&mut r.target, q.id.clone(), &q.id);
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut r.start)
                .prefix("起 ")
                .suffix(" 刻")
                .range(0..=r.end),
        );
        ui.add(
            DragValue::new(&mut r.end)
                .prefix("止 ")
                .suffix(" 刻")
                .range(r.start..=n - 1),
        );
        if ui.small_button("居中").clicked() {
            app.jump((r.start + r.end) / 2);
        }
    });
    if matches!(r.kind.as_str(), "orbit" | "distance" | "separate") {
        ui.add(
            DragValue::new(&mut r.radius)
                .prefix("距离 ")
                .suffix(" 格")
                .speed(0.02)
                .range(0.0..=64.0),
        );
    }
    if r.kind == "orbit" {
        ui.add(
            DragValue::new(&mut r.turns)
                .prefix("圈数 ")
                .speed(0.02)
                .range(-8.0..=8.0),
        );
    }
    if matches!(r.kind.as_str(), "meet" | "follow" | "orbit") {
        ui.small(match r.kind.as_str() {
            "meet" => "区间中点 · 相对目标位置",
            "follow" => "相对目标的跟随偏移",
            _ => "起始方向 X / Z 和相对高度 Y",
        });
        if vector(ui, &mut r.offset) {
            r.offset = r.offset.map(|v| v.clamp(-64., 64.));
        }
    } else if r.kind == "allow" {
        ui.small("仅允许这两份在指定时段交叠。");
    }
}

impl Session {
    pub(super) fn tracks(
        &mut self,
        ui: &mut Ui,
        app: &mut Studio,
        c: &Definition,
        copy: usize,
    ) -> Result<()> {
        let Some(member) = copy.checked_sub(1).and_then(|i| c.instances.get(i)) else {
            ui.label("源保持不动。请在上方选择副本。");
            return Ok(());
        };
        let Some(bake) = &c.encounter else {
            return Ok(());
        };
        if member.locked
            || self.sampling_locked(&app.doc, copy)
            || bake.settings.locked.contains(&member.id)
        {
            ui.label("此成员已固定。");
            return Ok(());
        }
        let t = app.tick;
        let empty = Vec::new();
        let keys = bake.tracks.get(&member.id).unwrap_or(&empty);
        let i = keys.partition_point(|k| k.tick < t);
        let exists = keys.get(i).is_some_and(|k| k.tick == t);
        ui.small(format!("已采用 · {} 帧 · 直接修改工程", keys.len()));
        ui.small("帧间线性插值，边界外保持首尾帧。");
        ui.horizontal(|ui| {
            if ui.add_enabled(i > 0, egui::Button::new("上一帧")).clicked() {
                app.jump(keys[i - 1].tick);
            }
            let next = keys.get(i + usize::from(exists));
            if ui
                .add_enabled(next.is_some(), egui::Button::new("下一帧"))
                .clicked()
                && let Some(k) = next
            {
                app.jump(k.tick);
            }
        });
        if app.tick != t {
            return Ok(());
        }
        let (offset, bank) = solver::sample(keys, t);
        let mut k = solver::Key {
            tick: t,
            offset,
            bank,
        };
        let mut change = false;
        if exists {
            change |= ui
                .add(
                    DragValue::new(&mut k.tick)
                        .prefix("关键帧 ")
                        .suffix(" 刻")
                        .range(
                            if i == 0 { 0 } else { keys[i - 1].tick + 1 }
                                ..=keys
                                    .get(i + 1)
                                    .map_or(self.duration - 1, |key| key.tick - 1),
                        ),
                )
                .changed();
        } else {
            ui.label(format!("当前第 {t} 刻"));
        }
        ui.small(format!("作品偏移 · 最长 {:.2} 格", bake.settings.limit));
        if vector(ui, &mut k.offset) {
            let length = k.offset.iter().map(|x| x * x).sum::<f64>().sqrt();
            if length > bake.settings.limit {
                k.offset = k.offset.map(|x| x * bake.settings.limit / length);
            }
            change = true;
        }
        change |= ui
            .add(
                DragValue::new(&mut k.bank)
                    .prefix("局部侧倾 ")
                    .suffix("°")
                    .range(-60.0..=60.0)
                    .speed(0.2),
            )
            .changed();
        let remove = exists && button(ui, "删除修正帧");
        let add = !exists && button(ui, "记录修正帧");
        if remove || change || add {
            ensure!(exists || keys.len() < 4096, "每条修正轨道最多 4096 帧");
            let mut values = keys.clone();
            let at = k.tick;
            if remove {
                values.remove(i);
            } else if exists {
                values[i] = k;
            } else {
                values.insert(i, k);
            }
            let row = fx::index(&app.doc, &c.id)?;
            let tracks = app.doc["components"][row]["encounter"]["tracks"]
                .as_object_mut()
                .context("没有修正轨道")?;
            if values.is_empty() {
                tracks.remove(&member.id);
            } else {
                tracks.insert(member.id.clone(), serde_json::to_value(values)?);
            }
            app.jump(at);
            self.comparison = None;
            self.message.clear();
        }
        Ok(())
    }
}
