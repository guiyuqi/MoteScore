//! Relative event lanes. The main time ruler below is always absolute.
use super::desk::TINT;
use super::*;
use mcfx::flight::chain::{Anchor, Asset, Content, Facing, Link, Seek};
use serde_json::Value;
#[derive(Default)]
pub(super) struct Editor {
    parent: String,
    selected: usize,
    event: Option<Event>,
    drag: Option<(usize, u32, f32)>,
    back: Vec<(String, usize)>,
}
impl Editor {
    fn links<'a>(&self, d: &'a Flight, slot: usize) -> &'a [Link] {
        d.chain
            .assets
            .get(&self.parent)
            .map_or(&d.shots[slot].links, |a| &a.links)
    }
    fn edit<'a>(&self, d: &'a mut Flight, slot: usize) -> &'a mut Vec<Link> {
        if let Some(a) = d.chain.assets.get_mut(&self.parent) {
            &mut a.links
        } else {
            &mut d.shots[slot].links
        }
    }
    fn events(&self, d: &Flight) -> &'static [Event] {
        d.chain.assets.get(&self.parent).map_or(
            &[
                Event::Launch,
                Event::Hit,
                Event::Block,
                Event::End,
                Event::Lost,
            ],
            Asset::events,
        )
    }
    pub(super) fn sync(&mut self, d: &Flight, slot: usize) {
        if !self.parent.is_empty() && !d.chain.assets.contains_key(&self.parent) {
            *self = Self::default();
        }
        let links = self.links(d, slot);
        self.selected = self.selected.min(links.len().saturating_sub(1));
        let events = self.events(d);
        if self.event.is_none_or(|x| !events.contains(&x)) {
            self.event = Some(links.get(self.selected).map_or_else(
                || {
                    if events.contains(&Event::Hit) {
                        Event::Hit
                    } else {
                        events[0]
                    }
                },
                |l| l.on,
            ));
        }
    }
    fn attach(&mut self, d: &mut Flight, slot: usize, id: &str, on: Event) {
        let links = self.edit(d, slot);
        self.selected = links.len();
        self.event = Some(on);
        links.push(Link::new(on, id));
    }
}

fn import(path: &Path) -> Result<Asset> {
    ensure!(fs::metadata(path)?.len() <= 2 << 20, "素材超过 2 MiB");
    let bytes = fs::read(path)?;
    let document: Value = serde_json::from_slice(&bytes)?;
    let label = document["label"]
        .as_str()
        .or_else(|| document["id"].as_str())
        .unwrap_or("子效果")
        .chars()
        .take(48)
        .collect();
    let source = if path.to_string_lossy().ends_with(".scene.json") {
        let scene = Scene::parse(&bytes)?;
        let folder = path.parent().context("找不到场景目录")?;
        let base = if folder.ends_with("mcfx-scenes") {
            folder.with_file_name("mcfx")
        } else {
            folder.to_owned()
        };
        let mut patterns = std::collections::BTreeMap::new();
        let mut total = bytes.len();
        scene.load(|id| {
            let s =
                Source::read(&base, id).with_context(|| format!("缺少场景依赖 {id}.mcfx.json"))?;
            total += s.bytes.len();
            ensure!(total <= 2 << 20, "场景依赖超过 2 MiB");
            patterns.insert(id.into(), serde_json::from_slice(&s.bytes)?);
            Ok(s)
        })?;
        Content::Scene { document, patterns }
    } else {
        ensure!(
            path.to_string_lossy().ends_with(".mcfx.json"),
            "请拖入 .mcfx.json 或 .scene.json"
        );
        Content::Pattern { document }
    };
    Ok(Asset {
        label,
        source,
        links: vec![],
    })
}
impl StudioFlight {
    pub(super) fn draw_branches(&self, p: &egui::Painter, age: usize, project: impl Fn(V) -> Pos2) {
        for row in &self.run.rows[age.saturating_sub(18)..=age] {
            for trace in row.chain.traces.iter().filter(|t| t.bolt) {
                let color = if trace.slot == self.slot + 1 {
                    MINT
                } else {
                    BLUE.gamma_multiply(0.72)
                };
                p.line_segment([project(trace.from), project(trace.pos)], (1.65, color));
            }
        }
        let mut labels = Vec::<Rect>::new();
        let owner = self
            .route
            .links(&self.doc, self.slot)
            .get(self.route.selected);
        for t in &self.run.rows[age].chain.traces {
            let center = project(t.pos);
            let active = t.slot == self.slot + 1;
            let color = if active { MINT } else { BLUE };
            if t.bolt {
                p.circle_filled(center, 3., color);
            }
            if !active || owner.is_some_and(|edge| edge.asset != t.asset) {
                continue;
            }
            p.circle_stroke(center, 10., (1.6, color));
            let name: String = self.doc.chain.assets[&t.asset]
                .label
                .chars()
                .take(8)
                .collect();
            let label = format!("{name}   +{} t", t.age);
            let galley = p.layout_no_wrap(label, FontId::proportional(14.), MINT);
            let pos = center + vec2(14., 15.);
            let r = Rect::from_min_size(pos, galley.size()).expand(5.);
            if labels.iter().any(|x| x.intersects(r)) {
                continue;
            }
            labels.push(r);
            p.rect_filled(r, 4., TINT);
            p.galley(pos, galley, MINT);
        }
    }
    pub(super) fn import_asset(&mut self, path: &Path) -> Result<()> {
        let asset = import(path)?;
        self.add_asset(asset);
        Ok(())
    }
    fn add_asset(&mut self, a: Asset) {
        let id = (1..)
            .map(|i| format!("asset{i}"))
            .find(|k| !self.doc.chain.assets.contains_key(k))
            .unwrap();
        self.doc.chain.assets.insert(id.clone(), a);
        self.route.attach(
            &mut self.doc,
            self.slot,
            &id,
            self.route.event.unwrap_or(Event::Hit),
        );
    }
    pub(super) fn limits(&mut self, ui: &mut Ui) {
        let v = &self.run.stats["chain"];
        ui.strong("连锁保护");
        if !v.is_null() {
            pair(
                ui,
                "完成 / 预订",
                format!("{} / {}", v["finished"], v["spawned"]),
                MINT,
            );
            pair(
                ui,
                "在途峰值 / 每刻新建",
                format!("{} / {}", v["peak_pending"], v["peak_spawned"]),
                BLUE,
            );
            pair(
                ui,
                "每轮最多尝试",
                format!("{} 次", v["worst_attempts_per_wave"]),
                PAPER,
            );
            pair(
                ui,
                "拦截 / 概率跳过",
                format!("{} / {}", v["blocked"], v["skipped"]),
                AMBER,
            );
        }
        let c = &mut self.doc.chain;
        ui.collapsing("调整限额与种子",|ui|{
            slider(ui,"最大层数",&mut c.depth,1,5," 层");
            slider(ui,"每次施法",&mut c.per_cast,1,64," 个");
            slider(ui,"每刻新建",&mut c.per_tick,1,64," 个");
            slider(ui,"在途总数",&mut c.pending,1,96," 个");
            slider(ui,"概率种子",&mut c.seed,0,9999,"");
            ui.label("延迟和重复项在事件发生时占用名额。同一数据包共享每刻和在途限制，主弹道先使用粒子预算。");
        });
    }
    pub(super) fn bars(&mut self, ui: &mut Ui) {
        let links = self.route.links(&self.doc, self.slot);
        if links.is_empty() {
            return;
        }
        let horizon = links
            .iter()
            .map(|l| l.delay + (l.repeat - 1) * l.gap + self.doc.chain.assets[&l.asset].duration())
            .max()
            .unwrap_or(0)
            .max(40);
        let start = self
            .route
            .selected
            .saturating_sub(1)
            .min(links.len().saturating_sub(3));
        let shown = links.len().min(3);
        let (r, res) = ui.allocate_exact_size(
            vec2(ui.available_width(), 22. + shown as f32 * 23.),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(r);
        let x = r.left() + 158.;
        let width = self
            .route
            .drag
            .filter(|_| res.dragged())
            .map_or((r.right() - x - 15.).max(10.) / horizon as f32, |v| v.2);
        let font = FontId::proportional(13.);
        p.rect_filled(r, 5., DEEP);
        p.text(
            r.left_top() + vec2(9., 10.),
            Align2::LEFT_CENTER,
            "事件后  ·  拖动调延迟",
            font.clone(),
            DIM,
        );
        for i in 0..=4 {
            let t = i * horizon / 4;
            let x = x + width * t as f32;
            p.line_segment([pos2(x, r.top() + 20.), pos2(x, r.bottom())], (1., TINT));
            p.text(
                pos2(x, r.top() + 10.),
                Align2::CENTER_CENTER,
                format!("+{t}"),
                font.clone(),
                DIM,
            );
        }
        for (j, l) in links.iter().enumerate().skip(start).take(shown) {
            let a = &self.doc.chain.assets[&l.asset];
            let y = r.top() + 32. + (j - start) as f32 * 23.;
            let color = if !l.enabled {
                DIM
            } else if j == self.route.selected {
                MINT
            } else {
                BLUE
            };
            let title: String = a.label.chars().take(5).collect();
            p.text(
                pos2(r.left() + 9., y),
                Align2::LEFT_CENTER,
                format!("{}  ›  {title}", l.on.title()),
                font.clone(),
                color,
            );
            for k in 0..l.repeat {
                let left = x + width * (l.delay + k * l.gap) as f32;
                let bar = Rect::from_min_size(
                    pos2(left, y - 8.),
                    vec2((a.duration() as f32 * width - 2.).max(3.), 16.),
                );
                p.rect_filled(
                    bar,
                    3.,
                    color.gamma_multiply(if k == 0 { 1. } else { 0.66 }),
                );
                if bar.width() > 46. {
                    p.text(
                        bar.center(),
                        Align2::CENTER_CENTER,
                        format!("+{} t", l.delay + k * l.gap),
                        font.clone(),
                        INK,
                    );
                }
            }
        }
        if (res.clicked() || res.drag_started())
            && let Some(point) = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| res.interact_pointer_pos())
            && point.y >= r.top() + 21.
        {
            let j = (start + ((point.y - r.top() - 21.) / 23.) as usize).min(links.len() - 1);
            self.route.selected = j;
            self.route.event = Some(links[j].on);
            self.route.drag = res.drag_started().then_some((j, links[j].delay, width));
        }
        if res.dragged()
            && let Some((i, offset, _)) = self.route.drag
            && let Some(l) = self.route.edit(&mut self.doc, self.slot).get_mut(i)
        {
            l.delay = (offset as f32 + res.total_drag_delta().unwrap_or_default().x / width)
                .round()
                .clamp(0., 100.) as u32;
        }
        if res.drag_stopped() {
            self.route.drag = None;
        }
        res.on_hover_text("按住左键水平拖动，改变这条连接的延迟。重复项会一起移动。");
        ui.add_space(4.);
    }
    pub(super) fn arrange(&mut self, ui: &mut Ui) {
        let d = &mut self.doc;
        let ed = &mut self.route;
        ed.sync(d, self.slot);
        if !ed.parent.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui.button("‹ 返回上级").clicked() {
                    let (id, k) = ed.back.pop().unwrap_or_default();
                    ed.parent = id;
                    ed.selected = k;
                    ed.event = None;
                }
                if ui.link("主弹道").clicked() {
                    *ed = Default::default();
                }
            });
            ed.sync(d, self.slot);
        }
        let mut jump = None;
        let name = d
            .chain
            .assets
            .get(&ed.parent)
            .map_or("主弹道", |a| a.label.as_str());
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("来源  ·  {name}"));
            if ed.parent.is_empty()
                && let Some((t, _)) = self.run.rows.iter().enumerate().find(|(_, r)| {
                    r.contacts
                        .iter()
                        .any(|c| c.slot == self.slot + 1 && Some(c.event) == ed.event)
                })
                && ui.link(format!("定位到 {t} t")).clicked()
            {
                jump = Some(t);
            }
        });
        ui.add_space(3.);
        let mut attach = None;
        ui.horizontal_wrapped(|ui| {
            for &event in ed.events(d) {
                let res = ui.selectable_label(ed.event == Some(event), event.title());
                if res.clicked() {
                    ed.event = Some(event);
                    if let Some(i) = ed.links(d, self.slot).iter().position(|l| l.on == event) {
                        ed.selected = i;
                    }
                }
                if res.dnd_hover_payload::<String>().is_some() {
                    ui.painter()
                        .rect_stroke(res.rect, 4., (1.5, MINT), egui::StrokeKind::Outside);
                }
                if let Some(id) = res.dnd_release_payload::<String>() {
                    attach = Some((event, (*id).clone()));
                }
            }
        });
        ui.add_space(5.);
        let mut open = None;
        for (i, l) in ed.links(d, self.slot).iter().enumerate() {
            let a = &d.chain.assets[&l.asset];
            let color = if !l.enabled {
                DIM
            } else if i == ed.selected {
                MINT
            } else {
                PAPER
            };
            let title = format!(
                "{}   ›   {}    +{} t   ×{}",
                l.on.title(),
                a.label,
                l.delay,
                l.repeat
            );
            let row = ui.add_sized(
                [ui.available_width(), 27.],
                Button::new(RichText::new(title).color(color)).fill(if i == ed.selected {
                    TINT
                } else {
                    DEEP
                }),
            );
            if row.clicked() {
                ed.selected = i;
                ed.event = Some(l.on);
            }
            if row.double_clicked() {
                open = Some(l.asset.clone());
            }
        }
        ui.add_space(6.);
        ui.collapsing("素材库  ·  单击添加或拖到事件", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (key, a) in &d.chain.assets {
                    if *key == ed.parent {
                        continue;
                    }
                    let r = ui.add(Button::new(&a.label).sense(Sense::click_and_drag()));
                    r.dnd_set_drag_payload(key.clone());
                    if r.clicked() {
                        attach = Some((ed.event.unwrap(), key.clone()));
                    }
                }
            });
        });
        let mut new = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ 扩散环").clicked() {
                new = Some(Asset::starter());
            }
            if ui.button("+ 子弹").clicked() {
                new = Some(Asset::bolt(Seek::Forward));
            }
            ui.colored_label(DIM, format!("添加至「{}」", ed.event.unwrap().title()));
        });
        ui.colored_label(DIM, "拖入 .mcfx.json 或 .scene.json 可嵌入整段动画。");
        if let Some((on, id)) = attach
            && d.chain.assets.contains_key(&id)
        {
            ed.attach(d, self.slot, &id, on);
        }
        if let Some(a) = new {
            self.add_asset(a);
            return;
        }
        if ed.links(d, self.slot).is_empty() {
            ui.label("这个来源还没有连接。先选择上方事件，再添加子效果。");
        } else {
            let k = ed.selected;
            let id = ed.links(d, self.slot)[k].asset.clone();
            let events = ed.events(d);
            let asset = &d.chain.assets[&id];
            let kind = match asset.source {
                Content::Scene { .. } => "场景",
                Content::Pattern { .. } => "Pattern",
                Content::Bolt { .. } => "子弹",
            };
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{kind}    {} t", asset.duration()));
                if ui
                    .button(format!("后续事件  ›  {}", asset.links.len()))
                    .clicked()
                {
                    open = Some(id.clone());
                }
            });
            let mut remove = false;
            let links = ed.edit(d, self.slot);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut links[k].enabled, "启用");
                if ui.add_enabled(k > 0, Button::new("上移")).clicked() {
                    links.swap(k, k - 1);
                    ed.selected = k - 1;
                }
                if ui
                    .add_enabled(k + 1 < links.len(), Button::new("下移"))
                    .clicked()
                {
                    links.swap(k, k + 1);
                    ed.selected = k + 1;
                }
                if ui.button("复制").clicked() {
                    links.insert(k + 1, links[k].clone());
                    ed.selected = k + 1;
                }
                remove = ui.button("移除").clicked();
            });
            if remove {
                links.remove(k);
                ed.sync(d, self.slot);
                return;
            }
            let l = &mut links[ed.selected];
            ui.horizontal(|ui| {
                ui.label("触发");
                let old = l.on;
                egui::ComboBox::from_id_salt("chain-trigger")
                    .selected_text(old.title())
                    .show_ui(ui, |ui| {
                        for &event in events {
                            ui.selectable_value(&mut l.on, event, event.title());
                        }
                    });
                if old != l.on {
                    ed.event = Some(l.on);
                    if l.facing == Facing::Normal {
                        l.facing = Facing::Incoming;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("延迟");
                ui.add(DragValue::new(&mut l.delay).range(0..=100).suffix(" t"));
                ui.label("重复");
                ui.add(DragValue::new(&mut l.repeat).range(1..=8).suffix(" 次"));
                if l.repeat > 1 {
                    ui.label("间隔");
                    ui.add(DragValue::new(&mut l.gap).range(1..=60).suffix(" t"));
                }
            });
            slider(ui, "触发概率", &mut l.chance, 0, 100, "%");
            ui.add_space(5.);
            choice(
                ui,
                &mut l.anchor,
                &[
                    (Anchor::Contact, "事件点"),
                    (Anchor::Target, "跟随目标"),
                    (Anchor::Caster, "跟随施法者"),
                ],
            );
            ui.add_space(4.);
            if l.on == Event::Block {
                choice(
                    ui,
                    &mut l.facing,
                    &[
                        (Facing::World, "世界轴"),
                        (Facing::Incoming, "入射方向"),
                        (Facing::Normal, "表面法线"),
                    ],
                );
            } else {
                choice(
                    ui,
                    &mut l.facing,
                    &[(Facing::World, "世界轴"), (Facing::Incoming, "入射方向")],
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut l.inherit_color, "继承颜色");
                ui.checkbox(&mut l.inherit_speed, "继承速度");
            });
            ui.collapsing("方向与缩放", |ui| {
                slider(ui, "偏航", &mut l.yaw, -180., 180., "°");
                slider(ui, "俯仰", &mut l.pitch, -90., 90., "°");
                slider(ui, "相对缩放", &mut l.scale, 0.1, 4., "×");
            });
            let a = d.chain.assets.get_mut(&id).unwrap();
            ui.collapsing("共享素材属性", |ui| {
                ui.label("修改此处会影响所有引用该素材的连接。");
                ui.text_edit_singleline(&mut a.label);
                if let Content::Bolt { ticks, speed, seek } = &mut a.source {
                    choice(
                        ui,
                        seek,
                        &[
                            (Seek::Forward, "直行"),
                            (Seek::Next, "跳转"),
                            (Seek::Target, "追击"),
                            (Seek::Caster, "折返"),
                        ],
                    );
                    slider(ui, "飞行上限", ticks, 1, 160, " t");
                    slider(ui, "基础速度", speed, 0.05, 1., " 格/t");
                }
            });
            if let Some(id) = open {
                ed.back
                    .push((std::mem::replace(&mut ed.parent, id), ed.selected));
                ed.selected = 0;
                ed.event = None;
                ed.sync(d, self.slot);
            }
        }
        let v = &self.run.stats["chain"];
        if !v.is_null() {
            ui.separator();
            pair(
                ui,
                "子效果 / 峰值在途",
                format!("{} / {}", v["spawned"], v["peak_pending"]),
                MINT,
            );
            if v["blocked"] != 0 {
                ui.colored_label(
                    AMBER,
                    format!("已拦截 {} 次，前往「测试」调整保护上限。", v["blocked"]),
                );
            }
        }
        if let Some(t) = jump {
            self.seek(t as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_scene_collects_sibling_patterns_and_can_be_undone() -> Result<()> {
        let root = test_directory("linked-scene")?;
        let scenes = root.join("content/mcfx-scenes");
        let patterns = root.join("content/mcfx");
        fs::create_dir_all(&scenes)?;
        fs::create_dir_all(&patterns)?;
        let scene = scenes.join("ice.scene.json");
        fs::write(
            &scene,
            r#"{"format":"mc-particle-scene","schema_version":1,"minecraft_version":"1.21.8","id":"ice","label":"冰环","duration_ticks":7,"loop":false,"clips":[{"effect":"wave","label":"波纹","lane":1,"start":0,"length":7}]}"#,
        )?;
        let first = Flight::preset(0);
        let mut editor = StudioFlight::new(first.clone(), &root)?;
        editor.tab = 6;
        assert!(editor.import(&scene).is_err());
        assert_eq!(editor.doc, first);
        let Content::Pattern { document } = Asset::starter().source else {
            unreachable!()
        };
        let path = patterns.join("wave.mcfx.json");
        fs::write(&path, serde_json::to_vec(&document)?)?;
        editor.import(&scene)?;
        editor.update(first.clone());
        editor.commit();
        assert_eq!(editor.run.stats["chain"]["finished"], 1);
        fs::remove_file(&path)?;
        let stored = snapshot(&editor.doc, &root)?;
        assert_eq!(Flight::parse(&fs::read(stored)?)?, editor.doc);
        editor.history(true);
        assert_eq!(editor.doc, first);
        editor.history(false);
        assert_eq!(editor.doc.shots[0].links.len(), 1);
        fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn invalid_branch_rolls_back_and_selection_recovers() -> Result<()> {
        let root = test_directory("linked-cycle")?;
        let first = Flight::chain_demo(2);
        let mut d = StudioFlight::new(first.clone(), &root)?;
        d.route.parent = "echo".into();
        d.route.attach(&mut d.doc, 0, "jump", Event::Hit);
        d.update(first.clone());
        assert_eq!(d.doc, first);
        assert!(d.error.as_deref().is_some_and(|e| e.contains("循环")));
        d.route.parent = "missing".into();
        d.sync();
        assert_eq!(d.route.parent, "");
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
