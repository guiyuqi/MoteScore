use super::*;
impl StudioSkill {
    fn add_track(&mut self, label: &str, action: Cue) {
        let id = (1..)
            .map(|i| format!("cue{i}"))
            .find(|id| !self.doc.tracks.iter().any(|t| t.id == *id))
            .unwrap();
        let t = self.t % self.plan.period;
        self.doc
            .tracks
            .push(Track::new(&id, label, t.min(320), action));
        self.select(self.doc.tracks.len() - 1);
        self.tab = 0;
    }
    pub(super) fn delete(&mut self) {
        let Some(track) = self.doc.tracks.get(self.slot) else {
            return;
        };
        if let Cue::Warning(w) = &track.action {
            let id = w.area.clone();
            match self.doc.remove_warning(&id) {
                Ok(_) => self.select(self.doc.index(&id)),
                Err(e) => self.error = Some(e.to_string()),
            }
            return;
        }
        if self.doc.warning_for(&track.id).is_some()
            || self
                .doc
                .tracks
                .iter()
                .any(|k| k.fit.as_ref() == Some(&track.id))
        {
            self.error = Some("该区域还被预警或装饰引用，请先解除联动。".into());
            return;
        }
        if let Some(k) = self
            .doc
            .tracks
            .iter()
            .find(|k| k.after.as_ref() == Some(&track.id))
        {
            self.error = Some(format!("「{}」依赖此轨道，请先更换它的事件来源。", k.label));
            return;
        }
        self.doc.tracks.remove(self.slot);
        self.select(self.slot);
    }
    fn add_asset(&mut self, b: Binding) {
        let mut key = b.id.clone();
        if self.doc.assets.get(&key).is_some_and(|a| a != &b) {
            key = (1..)
                .map(|i| format!("asset{i}"))
                .find(|k| !self.doc.assets.contains_key(k))
                .unwrap();
        }
        let kind = b.kind;
        let label = b.id.clone();
        self.doc.assets.insert(key.clone(), b);
        self.insert(&label, &key, kind);
    }
    fn insert(&mut self, label: &str, key: &str, kind: Kind) {
        self.add_track(
            label,
            if kind == Kind::Flight {
                Cue::Projectile {
                    asset: key.into(),
                    lane: 1,
                }
            } else {
                Cue::Visual {
                    asset: key.into(),
                    offset: [0.; 3],
                    scale: 1.,
                }
            },
        );
    }
    pub(super) fn import(&mut self, path: &Path) -> Result<()> {
        let file = path.file_name().context("请选择文件")?.to_string_lossy();
        ensure!(fs::metadata(path)?.len() <= 4 << 20, "素材过大");
        let document: Value = serde_json::from_slice(&fs::read(path)?)?;
        let id = document["id"].as_str().context("缺少素材 ID")?.to_owned();
        let kind = if file.ends_with(".flight.json") {
            Kind::Flight
        } else if file.ends_with(".mcfx.json") {
            Kind::Pattern
        } else if file.ends_with(".scene.json") {
            let dir = path.parent().context("缺少场景目录")?;
            let mut patterns = std::collections::BTreeMap::new();
            let scene = Scene::parse(&serde_json::to_vec(&document)?)?;
            let mut size = 0;
            let lib = scene.load(|key| {
                let p = if dir.ends_with("content/mcfx-scenes") {
                    dir.join("../mcfx")
                } else {
                    dir.to_path_buf()
                }
                .join(format!("{key}.mcfx.json"));
                size += fs::metadata(&p)
                    .with_context(|| format!("缺少 {key}"))?
                    .len();
                ensure!(size <= 4 << 20, "场景依赖过大");
                Source::new(key, fs::read(p)?, Default::default())
            })?;
            for (key, s) in lib {
                patterns.insert(key, serde_json::from_slice(&s.bytes)?);
            }
            self.add_asset(Binding::copy(
                Kind::Scene,
                &id,
                Payload { document, patterns },
            ));
            return Ok(());
        } else {
            anyhow::bail!("请拖入 .mcfx.json、.scene.json 或 .flight.json 素材")
        };
        self.add_asset(Binding::copy(kind, &id, Payload::single(document)));
        Ok(())
    }
    pub(super) fn inspector(&mut self, ui: &mut Ui, root: &Path) {
        match self.tab {
            0 => self.track(ui),
            1 => self.library(ui),
            2 => self.debug_panel(ui),
            4 => self.targets(ui),
            _ => self.publish_panel(ui, root),
        }
    }
    fn track(&mut self, ui: &mut Ui) {
        let i = self.slot;
        let Some(current) = self.doc.tracks.get(i) else {
            ui.label("先从素材页添加一个片段。");
            return;
        };
        let linked = self.doc.warning_for(&current.id);
        let zones: Vec<_> = self
            .doc
            .tracks
            .iter()
            .filter(|t| matches!(t.action, Cue::Zone(_)))
            .map(|t| (t.id.clone(), t.label.clone()))
            .collect();
        if matches!(current.action, Cue::Zone(_)) {
            if let Some(j) = linked {
                if ui.link("预警结束时结算 · 编辑预警 ›").clicked() {
                    self.select(j);
                    return;
                }
            } else {
                let lead = if current.delay == 0 {
                    16
                } else {
                    current.delay.min(160)
                };
                if ui
                    .button(format!("生成联动预警 · {lead} t"))
                    .on_hover_text("有延迟时沿用原结算时间，立即结算时增加 16 刻准备时间。")
                    .clicked()
                {
                    let id = current.id.clone();
                    match self.doc.warn(&id, lead) {
                        Ok(key) => self.select(self.doc.index(&key)),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                    return;
                }
            }
        }
        if let Cue::Warning(w) = &current.action {
            if ui.link(format!("编辑作用区域 · {} ›", w.area)).clicked() {
                self.select(self.doc.index(&w.area));
                return;
            }
            if ui.small_button("解除联动并保留结算时间").clicked() {
                self.delete();
                return;
            }
        }
        let parents: Vec<_> = self
            .doc
            .tracks
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, k)| (k.id.clone(), k.label.clone(), k.action.signals()))
            .collect();
        ui.horizontal(|ui| {
            ui.heading(current.action.title());
            ui.colored_label(DIM, &current.id);
            if ui.small_button("＋ 添加轨道").clicked() {
                self.tab = 1;
            }
        });
        let selected = self
            .run
            .occurrences
            .iter()
            .find(|o| o.track == i && o.slot == self.debug.lane);
        let k = &mut self.doc.tracks[i];
        ui.horizontal(|ui| {
            ui.checkbox(&mut k.enabled, "启用");
            ui.add(
                egui::TextEdit::singleline(&mut k.label)
                    .desired_width(160.)
                    .char_limit(48),
            );
        });
        ui.add_space(8.);
        ui.add_enabled_ui(linked.is_none(), |ui| {
            ui.colored_label(DIM, "计时起点");
            let title = k
                .after
                .as_ref()
                .and_then(|id| parents.iter().find(|p| p.0 == *id))
                .map_or("施法开始", |p| p.1.as_str());
            egui::ComboBox::from_id_salt(("time_from", i))
                .selected_text(title)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut k.after, None, "施法开始")
                        .clicked()
                    {
                        k.on = Signal::Start;
                    }
                    for (id, name, signals) in &parents {
                        if ui
                            .selectable_value(
                                &mut k.after,
                                Some(id.clone()),
                                format!("{name}  ·  {id}"),
                            )
                            .changed()
                        {
                            k.on = if signals.contains(&Signal::Hit) {
                                Signal::Hit
                            } else {
                                Signal::End
                            };
                        }
                    }
                });
            if let Some(id) = &k.after
                && let Some(parent) = parents.iter().find(|p| p.0 == *id)
            {
                ui.horizontal_wrapped(|ui| {
                    for &signal in parent.2 {
                        ui.selectable_value(&mut k.on, signal, signal.title());
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label("延时");
                ui.add(DragValue::new(&mut k.delay).range(0..=320).suffix(" t"));
                if let Some(o) = selected {
                    ui.colored_label(MINT, format!("本轮第 {} 刻触发", o.start));
                } else {
                    ui.colored_label(AMBER, "本轮未触发");
                }
            });
        });
        ui.separator();
        if matches!(k.action, Cue::Visual { .. })
            && let Err(e) =
                self.styles
                    .panel(ui, k, self.plan.doc.tracks.get(i), self.project.as_mut())
        {
            self.error = Some(format!("{e:#}"));
        }
        let mut hook = None;
        match &mut k.action {
            Cue::Visual { scale, offset, .. } => {
                use mcfx::skill::temper::Style;
                if !zones.is_empty() {
                    egui::ComboBox::from_label("区域缩放")
                        .selected_text(k.fit.as_deref().unwrap_or("独立"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut k.fit, None, "独立");
                            for (id, label) in &zones {
                                ui.selectable_value(
                                    &mut k.fit,
                                    Some(id.clone()),
                                    format!("{label} · {id}"),
                                );
                            }
                        })
                        .response
                        .on_hover_text("用单位图案，倍率乘以区域半径或长边。位置沿用本轨的事件。");
                }
                ui.label("淬锋预设");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(k.styles.is_empty() && k.looks.is_empty(), "原素材")
                        .clicked()
                    {
                        k.styles.clear();
                        k.looks.clear();
                    }
                    for st in Style::ALL {
                        if ui.selectable_label(k.styles == [st], st.name()).clicked() {
                            k.styles = vec![st];
                            k.looks.clear();
                        }
                    }
                    if ui
                        .selectable_label(k.styles == Style::ALL, "四路轮换")
                        .clicked()
                    {
                        k.styles = Style::ALL.to_vec();
                        k.looks.clear();
                    }
                });
                ui.colored_label(DIM, "仅替换粉尘与碎星。四路轮换按施法槽位分配。");
                slider(ui, "比例", scale, 0.05, 8., "×");
                ui.horizontal(|ui| {
                    for (v, axis) in offset.iter_mut().zip(["X", "Y", "Z"]) {
                        ui.label(axis);
                        ui.add(DragValue::new(v).speed(0.05).range(-64. ..=64.));
                    }
                });
            }
            Cue::Projectile { lane, .. } => {
                ui.horizontal(|ui| {
                    ui.label("素材中的飞行路线");
                    ui.add(DragValue::new(lane).range(1..=16));
                });
                ui.colored_label(DIM, "命中、撞墙、到期与丢失将启动对应分支。");
            }
            Cue::Warning(w) => warning_editor(ui, w, &mut k.contour),
            Cue::Zone(z) => {
                debug::zone_editor(ui, z);
                hook = Some(&mut z.callback);
            }
            Cue::Area { radius, callback } => {
                slider(ui, "半径", radius, 0.1, 24., " 格");
                ui.colored_label(DIM, "每个范围内的受击实体各执行一次，忽略施法者。");
                hook = Some(callback);
            }
            Cue::Callback { function } => {
                ui.colored_label(DIM, "在事件位置执行一次，可读取施法者与命中实体编号。");
                hook = Some(function);
            }
            Cue::Power { value } => slider(ui, "新强度", value, 0, 1000, ""),
        }
        if let Some(field) = hook {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.hook)
                        .hint_text("可选  pack:function")
                        .desired_width(180.),
                );
                if ui.button("应用").clicked() {
                    *field = self.hook.trim().into();
                }
            });
            ui.colored_label(
                DIM,
                if field.is_empty() {
                    "空回调只计数，排练与外部模式均不执行玩法函数。"
                } else {
                    field.as_str()
                },
            );
        }
        if let Cue::Area { radius, callback } = &k.action
            && ui
                .button("改用平面圆形判定…")
                .on_hover_text(
                    "改为脚下偏移 −1 格、上下 1.5 格的圆柱区域，保留现有半径与回调。可撤销。",
                )
                .clicked()
        {
            k.action = Cue::Zone(Zone {
                region: Region::Circle { radius: *radius },
                offset_y: -1.,
                callback: callback.clone(),
                feedback: false,
                ..Zone::default()
            });
        }
        if let Some(asset) = k.action.asset() {
            let b = &self.doc.assets[asset];
            if ui
                .link(format!("{}  ·  {}  ›", b.id, b.mode.title()))
                .clicked()
            {
                self.tab = 1;
            }
        }
        ui.add_enabled_ui(!matches!(k.action, Cue::Warning(_)), |ui| {
            ui.label("最低强度");
            ui.add(DragValue::new(&mut k.min_power).range(0..=1000));
        });
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(i > 0, Button::new("上移")).clicked() {
                self.doc.tracks.swap(i, i - 1);
                self.select(i - 1);
            }
            if ui
                .add_enabled(i + 1 < self.doc.tracks.len(), Button::new("下移"))
                .clicked()
            {
                self.doc.tracks.swap(i, i + 1);
                self.select(i + 1);
            }
            if ui
                .add_enabled(
                    !matches!(self.doc.tracks[i].action, Cue::Warning(_)) && linked.is_none(),
                    Button::new("复制"),
                )
                .clicked()
            {
                let mut c = self.doc.tracks[i].clone();
                self.add_track(&c.label, c.action.clone());
                c.id = self.doc.tracks[self.slot].id.clone();
                self.doc.tracks[self.slot] = c;
            }
            if ui.button("删除").clicked() {
                self.delete();
            }
        });
    }
    fn library(&mut self, ui: &mut Ui) {
        ui.heading("添加片段");
        ui.horizontal_wrapped(|ui| {
            if ui.button("＋ 区域").clicked() {
                self.add_track("判定", Cue::Zone(Zone::default()));
            }
            if ui
                .button("＋ 球形")
                .on_hover_text("0.23 的球形范围")
                .clicked()
            {
                self.add_track(
                    "球形",
                    Cue::Area {
                        radius: 2.,
                        callback: String::new(),
                    },
                );
            }
            if ui.button("＋ 回调").clicked() {
                self.add_track(
                    "回调",
                    Cue::Callback {
                        function: String::new(),
                    },
                );
            }
            if ui.button("＋ 参数").clicked() {
                self.add_track("强度", Cue::Power { value: 100 });
            }
        });
        ui.colored_label(DIM, "拖入图案、场景、飞行文件会创建副本。");
        if let Some(key) = self
            .doc
            .tracks
            .get(self.slot)
            .and_then(|k| k.action.asset())
            .map(str::to_owned)
        {
            let b = self.doc.assets[&key].clone();
            ui.separator();
            pair(ui, "选中素材", &b.id, MINT);
            if let Some(rev) = self.plan.dependencies["assets"][&key]["revision"].as_str() {
                pair(ui, b.mode.title(), &rev[..12], DIM);
            }
            let mut mode = b.mode;
            ui.horizontal_wrapped(|ui| {
                for m in [Mode::Reference, Mode::Pinned, Mode::Copy] {
                    if ui
                        .add_enabled(
                            m == Mode::Copy || self.project.is_some(),
                            Button::new(m.title()).selected(mode == m),
                        )
                        .clicked()
                    {
                        mode = m;
                    }
                }
            });
            let repin = b.mode == Mode::Pinned
                && self.project.is_some()
                && ui.button("从工程重新锁定").clicked();
            if mode != b.mode || repin {
                let change = if mode == Mode::Copy {
                    b.resolve(self.project.as_ref())
                        .map(|p| Binding::copy(b.kind, &b.id, p))
                } else {
                    Binding::from_project(b.kind, &b.id, mode, self.project.as_ref().unwrap())
                };
                match change {
                    Ok(a) => {
                        self.doc.assets.insert(key, a);
                    }
                    Err(e) => self.error = Some(format!("{e:#}")),
                }
            }
        }
        ui.separator();
        if let Some(p) = &self.project {
            let mut item = None;
            ui.horizontal_wrapped(|ui| {
                ui.strong("工程素材");
                if ui.button("刷新引用").clicked() {
                    item = Some(None);
                }
            });
            choice(
                ui,
                &mut self.kind,
                &[
                    (Kind::Pattern, "图案"),
                    (Kind::Scene, "场景"),
                    (Kind::Flight, "飞行"),
                ],
            );
            choice(
                ui,
                &mut self.mode,
                &[
                    (Mode::Reference, "跟随工程"),
                    (Mode::Pinned, "锁定版本"),
                    (Mode::Copy, "独立副本"),
                ],
            );
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("按 ID 搜索"));
            let ids = match self.kind {
                Kind::Pattern => &p.effects,
                Kind::Scene => &p.scenes,
                Kind::Flight => &p.flights,
            };
            for id in ids.iter().filter(|id| id.contains(&self.query)) {
                if ui.button(format!("＋   {id}")).clicked() {
                    item = Some(Some(id.clone()));
                }
            }
            match item {
                Some(None) => {
                    let refreshed = Project::open(&p.root);
                    self.error = refreshed
                        .and_then(|new| {
                            self.project = Some(new);
                            self.rebuild()
                        })
                        .err()
                        .map(|e| format!("{e:#}"));
                }
                Some(Some(key)) => match Binding::from_project(self.kind, &key, self.mode, p) {
                    Ok(b) => self.add_asset(b),
                    Err(e) => self.error = Some(format!("{e:#}")),
                },
                None => {}
            }
        } else {
            ui.colored_label(DIM, "打开工程后可使用跟随引用和版本锁定。");
        }
        ui.separator();
        ui.strong("技能内素材");
        let mut insert = None;
        for (key, b) in &self.doc.assets {
            if ui
                .button(format!("＋   {}   ·   {}", b.id, b.mode.title()))
                .clicked()
            {
                insert = Some((key.clone(), b.clone()));
            }
        }
        if let Some((key, b)) = insert {
            self.insert(&b.id, &key, b.kind);
        }
        if ui.button("移除未使用的素材").clicked() {
            self.doc.assets.retain(|key, _| {
                self.doc
                    .tracks
                    .iter()
                    .any(|t| t.action.asset() == Some(key))
            });
        }
    }

    pub(super) fn events(&mut self, ui: &mut Ui) {
        ui.heading("事件上下文");
        ui.colored_label(DIM, "点击轨道事件定位，编号仅用于本次排练。");
        let t = self.t % self.plan.period;
        let mut jump = None;
        let selected = self
            .debug
            .event
            .filter(|&i| {
                self.run
                    .events
                    .get(i)
                    .is_some_and(|e| e.slot == self.debug.lane && e.tick == t)
            })
            .or_else(|| {
                self.run
                    .events
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.slot == self.debug.lane && e.tick <= t)
                    .max_by_key(|(_, e)| {
                        (
                            e.tick,
                            self.plan.doc.index(&e.track) == self.slot,
                            !matches!(e.signal, Signal::Start | Signal::End),
                        )
                    })
                    .map(|(j, _)| j)
            });
        if let Some(j) = selected {
            let e = &self.run.events[j];
            let mut chain = Vec::new();
            let mut track = Some(self.plan.doc.index(&e.track));
            while let Some(i) = track {
                let k = &self.plan.doc.tracks[i];
                chain.push(format!(
                    "{} · {} +{} t",
                    k.label,
                    if k.after.is_some() {
                        k.on.title()
                    } else {
                        "施法"
                    },
                    k.delay
                ));
                track = k.after.as_ref().map(|id| self.plan.doc.index(id));
            }
            chain.reverse();
            ui.colored_label(MINT, chain.join("  →  "));
            let fmt = |v: V| format!("{:.2}  {:.2}  {:.2}", v[0], v[1], v[2]);
            pair(
                ui,
                "事件",
                format!("{}   ·   {}   {} t", e.track, e.signal.title(), e.tick),
                AMBER,
            );
            pair(
                ui,
                "实例 / 来源",
                format!("{} / {}", e.instance_id, e.parent_id),
                PAPER,
            );
            pair(
                ui,
                "施法 / 目标 / 受击",
                format!("{} / {} / {}", e.caster, e.target, e.victim),
                PAPER,
            );
            pair(ui, "落点", fmt(e.pos), MINT);
            pair(ui, "方向", fmt(e.direction), PAPER);
            pair(ui, "速度", fmt(e.velocity), PAPER);
            pair(ui, "法线", fmt(e.normal), PAPER);
            pair(
                ui,
                "命中序号 / 强度 / 种子",
                format!("{} / {} / {}", e.hit_index, e.power, e.seed),
                PAPER,
            );
        }
        ui.separator();
        for (j, e) in self
            .run
            .events
            .iter()
            .enumerate()
            .filter(|(_, e)| e.slot == self.debug.lane)
        {
            if ui
                .selectable_label(
                    selected == Some(j),
                    format!(
                        "{:03} t    {}    {}",
                        e.tick,
                        self.plan.doc.tracks[self.plan.doc.index(&e.track)].label,
                        e.signal.title()
                    ),
                )
                .clicked()
            {
                jump = Some((j, e.tick, self.plan.doc.index(&e.track)));
            }
        }
        if let Some((j, t, i)) = jump {
            self.seek(self.t - self.t % self.plan.period + t);
            self.select(i);
            self.debug.event = Some(j);
        }
    }
    fn publish_panel(&mut self, ui: &mut Ui, root: &Path) {
        ui.heading("排练与发布");
        if ui.button("进入画质优化工作台  ›").clicked() {
            self.tab = 5;
        }
        if let Some(t) = self.run.quality.iter().position(|l| l.missing > 0) {
            ui.colored_label(Color32::LIGHT_RED, format!("第 {t} 刻超出预算，发布已阻止"));
        }
        self.audit_panel(ui);
        if self.original.is_none() {
            ui.horizontal(|ui| {
                ui.label("技能 ID");
                ui.add(
                    egui::TextEdit::singleline(&mut self.project_id)
                        .desired_width(124.)
                        .char_limit(48),
                );
                if ui.button("应用").clicked() {
                    self.doc.id = self.project_id.trim().into();
                }
            });
        }
        ui.add(egui::TextEdit::singleline(&mut self.doc.label).char_limit(80));
        let tr = &mut self.doc.training;
        ui.horizontal(|ui| {
            ui.label("并发");
            ui.add(DragValue::new(&mut tr.instances).range(1..=16));
            ui.label("轮次");
            ui.add(DragValue::new(&mut tr.rounds).range(1..=32));
        });
        ui.horizontal(|ui| {
            ui.label("间距");
            ui.add(DragValue::new(&mut tr.spacing).speed(0.1).range(0.5..=8.));
            ui.label("轮长下限");
            ui.add(DragValue::new(&mut tr.interval).range(1..=480).suffix(" t"));
        });
        ui.horizontal(|ui| {
            let mut cut = tr.interrupt.is_some();
            if ui.checkbox(&mut cut, "排练打断").changed() {
                tr.interrupt = cut.then_some((self.t % self.plan.period).min(self.plan.period - 1));
            }
            if let Some(v) = &mut tr.interrupt {
                ui.add(
                    DragValue::new(v)
                        .range(0..=self.plan.period - 1)
                        .suffix(" t"),
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label("强度");
            ui.add(DragValue::new(&mut self.doc.power).range(0..=1000));
            ui.label("种子");
            ui.add(DragValue::new(&mut self.doc.seed).range(0..=999999));
        });
        slider(ui, "每刻预算", &mut self.doc.budget, 1, 2048, " 条");
        let s = &self.run.playback.stats;
        crate::studio::palette::breakdown(ui, &s["particles"]);
        if s["area_tests"] != 0 {
            pair(
                ui,
                "判定 / 受击 / 重复保护",
                format!(
                    "{} / {} / {}",
                    s["area_tests"], s["area_hits"], s["area_repeat"]
                ),
                MINT,
            );
            if s["area_tests"].as_u64().is_some_and(|n| n > 4096) {
                ui.colored_label(AMBER, "超过 4096 条实测记录，请分批排练再核对。");
            }
        }
        pair(
            ui,
            "发射 / 命中 / 区域",
            format!("{} / {} / {}", s["shots"], s["hits"], s["zones"]),
            PAPER,
        );
        pair(
            ui,
            "峰值 / 丢弃",
            format!("{} / {}", s["peak_sites"], s["dropped_sites"]),
            if s["dropped_sites"] == 0 { MINT } else { AMBER },
        );
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button("导出数据包").clicked() {
                self.publish(root, false);
            }
            if ui.button("保存独立副本").clicked() {
                self.save(root, true);
            }
        });
        ui.colored_label(DIM, "spawn 排练  ·  live 实战  ·  external 外部驱动");
        ui.add(
            egui::TextEdit::singleline(&mut self.workspace).hint_text("Observer 所在的 WSL 工作区"),
        );
        if ui
            .add_enabled(
                !self.workspace.trim().is_empty(),
                Button::new("导出并用 Observer 测试"),
            )
            .clicked()
        {
            self.publish(root, true);
        }
        ui.label(&self.report);
    }
}
