use super::*;
use egui::{Align, Button, DragValue, Frame, Layout, ScrollArea};

pub(super) fn large(ui: &mut Ui, title: &str, highlight: bool) -> bool {
    let fill = if highlight {
        MINT
    } else {
        Color32::from_rgb(37, 50, 69)
    };
    let color = if highlight { INK } else { PAPER };
    ui.add_sized(
        [ui.available_width(), 40.],
        Button::new(RichText::new(title).size(16.).strong().color(color)).fill(fill),
    )
    .clicked()
}
impl Flow {
    pub(super) fn welcome(&mut self, ctx: &egui::Context) {
        let mut path = None;
        let mut begin = None;
        let mut twins = None;
        let mut preview = false;
        let mut publish = false;
        egui::SidePanel::left("start-left")
            .resizable(false)
            .exact_width((ctx.content_rect().width() * 0.355).clamp(348., 464.))
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(30, 23)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("MCFX").color(MINT).strong().size(24.));
                        ui.label(RichText::new("STUDIO    0.18.0").color(DIM).size(14.));
                    });
                    ui.add_space(23.);
                    ui.label(RichText::new("开始创作").size(27.).strong());
                    ui.colored_label(DIM, "用效果搭建场景，再导出到 Minecraft。");
                    ui.add_space(12.);
                    if large(ui,"万象 · 星劫    /    战斗模拟",true){twins=Some(6);}
                    if large(ui,"落点    /    单圈预警",false){twins=Some(7);}
                    if large(ui,"万象 · 星裁    /    交互式场景",false){twins=Some(5);}
                    if large(ui,"万象 · 星律    /    Pattern 与自动化",false){twins=Some(4);}
                    if large(ui,"双星陨 · 共鸣    /    事件与分段画质",false){twins=Some(3);}
                    if large(ui,"双星陨    ·    从原稿开始",false){twins=Some(0);}
                    ui.horizontal(|ui|{
                        let w=(ui.available_width()-ui.spacing().item_spacing.x)/2.;
                        for (i,label) in ["打开错峰版","打开智能版"].iter().enumerate(){
                            if ui.add_sized([w,29.],Button::new(*label)).clicked(){twins=Some(i+1);}
                        }
                    });
                    if large(ui, "跟做示例    ·    天陨", false) {
                        begin = Some(true);
                    }
                    if large(
                        ui,
                        if self.project.is_some() {
                            "新建工程场景"
                        } else {
                            "新建空白场景"
                        },
                        false,
                    ) {
                        begin = Some(false);
                    }
                    if large(ui, "从零跟做    ·    光环", false) {
                        self.lesson = true;
                        self.action(Action::Editor);
                    }
                    if large(ui, "单效果编辑器", false) {
                        self.action(Action::Editor);
                    }
                    ui.add_space(12.);
                    ui.separator();
                    section(ui, "打开数据包工程");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.location)
                                .hint_text("粘贴目录或 project.json 路径")
                                .desired_width((ui.available_width() - 74.).max(100.)),
                        );
                        if ui.button("打开").clicked() {
                            path = Some(PathBuf::from(self.location.trim().trim_matches('"')));
                        }
                    });
                    if let Some(p) = &self.project {
                        ui.colored_label(
                            MINT,
                            format!("{}    {} 个效果", p.label, p.effects.len()),
                        );
                        for id in &p.battles {
                            if ui.button(format!("战斗模拟    {id}")).clicked(){path=Some(p.root.join(format!("content/mcfx-battles/{id}.battle.json")));}
                        }
                        for id in &p.scenes {
                            ui.horizontal(|ui| {
                                let open = ui.button(format!("打开场景    {id}")).clicked();
                                let export = ui.link("发布").clicked();
                                if open || export {
                                    path = Some(p.root.join(format!("content/mcfx-scenes/{id}.scene.json")));
                                    publish = export;
                                }
                            });
                        }
                        if ui.button("刷新工程列表").on_hover_text("读取其他编辑器或 Agent 保存的新效果和场景").clicked(){
                            path = Some(p.root.clone());
                        }
                        if ui.button("复制 Agent 配置  ·  MCP 只读").clicked(){
                            let mut exe=std::env::current_exe().unwrap_or_default();
                            exe.set_file_name(if cfg!(windows){"mcfx.exe"}else{"mcfx"});
                            ui.ctx().copy_text(json!({"mcpServers":{"mcfx":{"command":exe,"args":["mcp","--project",p.root]}}}).to_string());
                            self.note="已复制只读配置。Agent 访问已保存的文件，写入需加 --write。".into();
                        }
                        if ui.button("断开工程").clicked() {
                            self.project = None;
                            self.location.clear();
                            self.note.clear();
                        }
                    } else {
                        ui.colored_label(DIM, "也可拖入场景文件、效果文件或工程目录。");
                    }
                    let demo = self
                        .root
                        .parent()
                        .unwrap_or(&self.root)
                        .join("demo-project");
                    if demo.join("project.json").is_file()
                        && self.project.is_none()
                        && ui.link("打开随附的星图工坊工程").clicked()
                    {
                        path = Some(demo);
                    }
                    if let Some(e) = &self.error {
                        ui.colored_label(Color32::LIGHT_RED, e);
                    }
                    if !self.note.is_empty() {
                        ui.colored_label(DIM, &self.note);
                    }
                    ui.add_space(9.);
                    if !self.recent.is_empty() {
                        section(ui, "最近保存的独立场景");
                        for file in &self.recent {
                            let name = file
                                .parent()
                                .unwrap()
                                .file_name()
                                .unwrap()
                                .to_string_lossy();
                            if ui
                                .link(name)
                                .on_hover_text(file.display().to_string())
                                .clicked()
                            {
                                path = Some(file.clone());
                            }
                        }
                    }
                    ui.separator();
                    section(ui, "第一次使用");
                    ui.label("用「天陨」练习移动一条轨道，再查看错峰前后的负载。原稿会保留。");
                    ui.colored_label(
                        DIM,
                        "从「光环」学习画单个效果。用「单效果编辑器」可直接访问全部工具。",
                    );
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(DEEP).inner_margin(28.))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(MINT, "示例场景    /    05");
                    ui.separator();
                    ui.colored_label(DIM, "7 个阶段    ·    3 条演示路径");
                });
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("万象 · 星裁").size(32.).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if accent(ui, "播放星裁") {
                            preview = true;
                        }
                    });
                });
                let (rect, _) = ui.allocate_exact_size(
                    vec2(
                        ui.available_width(),
                        (ui.available_height() - 85.).max(110.),
                    ),
                    Sense::hover(),
                );
                self.paint_particles(ui, rect);
                ui.separator();
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui| {
                    for (i, (_, title, _)) in STEPS.iter().enumerate() {
                        ui.colored_label(MINT, format!("0{}", i + 1));
                        ui.label(*title);
                        ui.add_space(7.);
                    }
                });
                ui.colored_label(DIM, "按顺序跟着提示完成第一份作品，也可以随时跳到任一步。");
            });
        if let Some(p) = path {
            self.action(Action::Open(p));
            if publish && self.step != Step::Welcome {
                self.move_to(Step::Publish);
            }
        }
        if twins.is_some() || preview {
            let r = if matches!(twins, Some(6 | 7)) {
                arena::Arena::sample(twins == Some(7), &self.root).map(|a| self.arena = Some(a))
            } else if twins == Some(5) || preview {
                self.verdict()
            } else if twins == Some(4) {
                self.astral()
            } else if twins == Some(3) {
                self.resonance()
            } else {
                self.twins(twins.unwrap_or(2))
            };
            self.message(r);
            if preview {
                self.toggle_render();
                self.tick = 0;
                self.play();
            }
        } else if begin == Some(true) {
            self.project = None;
            if let Ok(doc) = Scene::parse(SKY)
                && let Ok(lib) = doc.load(builtin)
            {
                self.reset(doc, lib, Step::Pick);
            }
            self.move_to(Step::Pick);
            self.note = "天陨已就绪。先按空格预览，或进入下一步拖动「羽书」。".into();
        } else if begin == Some(false) {
            self.reset(Scene::empty("my_scene"), Library::new(), Step::Pick);
            self.note = "点击右侧效果加入第一条轨道。".into();
        }
    }

    pub(super) fn astral(&mut self) -> Result<()> {
        let doc = Scene::parse(ASTRAL)?;
        let lib = doc.load(builtin)?;
        self.project = None;
        self.reset(doc, lib, Step::Time);
        self.note =
            "星律   ·   双击曲线插键，拖动金色节点。双击片段编辑共享源。L 循环选区。".into();
        Ok(())
    }
    pub(super) fn navigation(&mut self, ctx: &egui::Context) {
        let idx = STEPS.iter().position(|x| x.0 == self.step).unwrap_or(0);
        let compact = ctx.content_rect().width() < 1120.;
        let ready = !self.doc.clips.is_empty();
        let hint = if self.observer.open && self.step == Step::Review {
            "可拖入 profile.zip。点击曲线对照真实画面，定位到时间轴继续修改。"
        } else if self.step == Step::Time && self.lab.panel == 4 {
            "拖动分界调整阶段，双击编辑。右侧可以试播或手动释放。"
        } else if self.step == Step::Publish && self.project.is_some() {
            "勾选场景，预检依赖与加载成本，导出独立 ZIP。"
        } else {
            STEPS[idx].2
        };
        let mut action = None;
        egui::TopBottomPanel::top("workflow-header")
            .exact_height(53.)
            .frame(
                Frame::NONE
                    .fill(DEEP)
                    .inner_margin(egui::Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = if compact { 4. } else { 9. };
                    if ui
                        .button(RichText::new("开始").color(MINT))
                        .on_hover_text("打开场景或进入单效果编辑器")
                        .clicked()
                    {
                        action = Some(Action::Home);
                    }
                    ui.separator();
                    for (i, (step, label, hint)) in STEPS.iter().enumerate() {
                        let selected = self.step == *step;
                        let color = if selected { MINT } else { PAPER };
                        if ui
                            .add_enabled(
                                i == 0 || ready,
                                Button::new(
                                    RichText::new(format!("{}  {label}", i + 1))
                                        .size(if compact { 14. } else { 15. })
                                        .color(color),
                                )
                                .min_size(vec2(if compact { 87. } else { 105. }, 34.))
                                .fill(if selected {
                                    Color32::from_rgb(30, 66, 72)
                                } else {
                                    DEEP
                                }),
                            )
                            .on_hover_text(*hint)
                            .on_disabled_hover_text("先添加至少一个效果")
                            .clicked()
                        {
                            self.move_to(*step);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(self.job.is_none(), Button::new("保存"))
                            .on_hover_text("Ctrl+S")
                            .clicked()
                        {
                            let r = self.save();
                            self.message(r);
                        }
                        if ui
                            .add_enabled(!self.redo.is_empty(), Button::new("重做"))
                            .clicked()
                        {
                            self.history(false);
                        }
                        if ui
                            .add_enabled(!self.undo.is_empty(), Button::new("撤销"))
                            .clicked()
                        {
                            self.history(true);
                        }
                        if self.dirty() {
                            ui.colored_label(AMBER, "未保存");
                        }
                    });
                });
            });
        egui::TopBottomPanel::top("workflow-hint")
            .exact_height(47.)
            .frame(
                Frame::NONE
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(18, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_sized(
                        [100., 26.],
                        egui::Label::new(RichText::new(&self.doc.label).strong().size(17.))
                            .truncate(),
                    )
                    .on_hover_text(&self.doc.label);
                    ui.separator();
                    ui.add_sized(
                        [(ui.available_width() - 277.).max(100.), 26.],
                        egui::Label::new(RichText::new(hint).color(DIM)).truncate(),
                    )
                    .on_hover_text(hint);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if idx + 1 < STEPS.len() {
                            if ui
                                .add_enabled(
                                    ready,
                                    Button::new(
                                        RichText::new(format!("下一步  ·  {}", STEPS[idx + 1].1))
                                            .color(INK),
                                    )
                                    .fill(MINT),
                                )
                                .clicked()
                            {
                                self.move_to(STEPS[idx + 1].0);
                            }
                        } else if ui.button("返回负载").clicked() {
                            self.move_to(Step::Review);
                        }
                        if ui.add_enabled(ready, Button::new("渲染   F6")).clicked() {
                            self.toggle_render();
                        }
                    });
                });
            });
        if let Some(a) = action {
            self.action(a);
        }
    }
    fn pick(&mut self, ui: &mut Ui) {
        ui.heading("Pattern  /  效果库");
        ui.colored_label(
            DIM,
            if self.project.is_some() {
                "从工程引用，原稿修改后可刷新。"
            } else {
                "点选或拖至时间轴。可拖入 .mcfx.json。"
            },
        );
        self.shelf_filter(ui);
        self.pattern_list(ui);
    }
    fn shelf_filter(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("搜索名称或 ID")
                    .desired_width((ui.available_width() - 58.).max(50.)),
            );
            if ui.small_button("清空").clicked() {
                self.filter.clear();
            }
        });
    }
    fn pattern_list(&mut self, ui: &mut Ui) {
        let entries: Vec<_> = if let Some(p) = &self.project {
            p.effects
                .iter()
                .map(|id| {
                    (
                        id.to_owned(),
                        self.lib
                            .get(id)
                            .map(|s| s.label.clone())
                            .unwrap_or_else(|| id.clone()),
                    )
                })
                .collect()
        } else {
            let mut list: Vec<_> = BUILTINS
                .iter()
                .map(|(id, _)| (id.to_string(), (*id).to_owned()))
                .collect();
            for (id, s) in &self.lib {
                if !list.iter().any(|(key, _)| key == id)
                    && !self.copies.iter().any(|copy| copy.id == *id)
                {
                    list.push((id.clone(), s.label.clone()));
                }
            }
            for (entry, title) in list.iter_mut().zip([
                "绽星 · 法阵展开",
                "羽书 · 符文逐绘",
                "升华 · 天穹之印",
                "归墟 · 星海坍缩",
                "坠星 · 破空",
                "白昼 · 星爆",
                "星仪 · 双环共振",
                "巡星",
                "星棱",
                "星晷",
                "星弧",
                "星轨",
                "星涌",
                "单环",
                "星律 · 八方星盘",
                "星律 · 流光瓣",
                "星律 · 星核",
            ]) {
                entry.1 = title.into();
            }
            let copies = self
                .copies
                .iter()
                .map(|copy| (copy.id.clone(), format!("本机   {}", copy.label)));
            if matches!(self.doc.id.as_str(), "astral" | "verdict") {
                list.sort_by_key(|(id, _)| !self.lib.contains_key(id));
            }
            copies.chain(list).collect()
        };
        if entries.is_empty() {
            ui.label("此工程还没有效果。进入单效果编辑器，保存到工程后再来。");
        }
        let filter = self.filter.trim().to_lowercase();
        let mut matches = 0;
        for (id, label) in entries {
            if !label.to_lowercase().contains(&filter) && !id.contains(&filter) {
                continue;
            }
            matches += 1;
            let n = self.doc.clips.iter().filter(|c| c.effect == id).count();
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click_and_drag());
            let response = response
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text(format!(
                    "{label}  ·  点击在 {} t 新建轨道。拖到轨道名接续，拖到轨内插入。",
                    self.tick
                ));
            if ui.is_rect_visible(rect) {
                let paint = ui.painter_at(rect);
                let y = rect.center().y;
                let active = response.hovered() || response.dragged();
                paint.rect_filled(
                    rect,
                    5,
                    if active {
                        Color32::from_rgb(47, 76, 92)
                    } else {
                        Color32::from_rgb(35, 50, 70)
                    },
                );
                for dx in [10., 14.] {
                    for dy in [-4., 0., 4.] {
                        paint.circle_filled(
                            pos2(rect.left() + dx, y + dy),
                            1.2,
                            if active { MINT } else { DIM },
                        );
                    }
                }
                let tag = if n > 0 {
                    format!("× {n}")
                } else {
                    "＋".into()
                };
                paint.text(
                    pos2(rect.right() - 11., y),
                    Align2::RIGHT_CENTER,
                    tag,
                    FontId::proportional(13.),
                    if n > 0 { MINT } else { DIM },
                );
                paint
                    .with_clip_rect(paint.clip_rect().intersect(Rect::from_min_max(
                        rect.min,
                        pos2(rect.right() - 46., rect.bottom()),
                    )))
                    .text(
                        pos2(rect.left() + 25., y),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(14.),
                        PAPER,
                    );
            }
            if response.drag_started() {
                let r = self.load_pattern(&id);
                if self.message(r).is_some() {
                    response.dnd_set_drag_payload(id.clone());
                }
            }
            if response.clicked() {
                let r = self.add(&id);
                self.message(r);
            }
        }
        if matches == 0 && !filter.is_empty() {
            ui.colored_label(DIM, "没有匹配的 Pattern");
        }
    }
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 7.;
        match self.step {
            Step::Pick => self.pick(ui),
            Step::Time | Step::Place => {
                if self.step == Step::Time && self.lab.panel != 4 {
                    egui::CollapsingHeader::new(
                        RichText::new("Pattern  /  拖入轨道").color(MINT).strong(),
                    )
                    .id_salt("pattern-shelf")
                    .default_open(true)
                    .show_unindented(ui, |ui| {
                        self.shelf_filter(ui);
                        ScrollArea::vertical()
                            .id_salt("pattern-list")
                            .max_height(101.)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.;
                                self.pattern_list(ui);
                            });
                    });
                    ui.separator();
                }
                self.properties(ui)
            }
            Step::Review => {
                self.review_tabs(ui);
                match self.lab.tab {
                    1 => self.budget_ui(ui),
                    2 => self.observers_ui(ui),
                    _ => self.review(ui),
                }
            }
            Step::Publish => self.publish(ui),
            _ => {}
        }
    }
}
fn int(ui: &mut Ui, name: &str, n: &mut u32, min: u32, max: u32) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([106., 23.], egui::Label::new(name));
        ui.add_sized([104., 23.], DragValue::new(n).range(min..=max))
            .changed()
    })
    .inner
}
fn vector(ui: &mut Ui, v: &mut [f64; 3], speed: f64) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (i, k) in v.iter_mut().enumerate() {
            ui.colored_label(crate::view::COLORS[i], ["X", "Y", "Z"][i]);
            ui.add_sized(
                [58., 25.],
                DragValue::new(k)
                    .speed(speed)
                    .range(-1e5..=1e5)
                    .max_decimals(2),
            );
        }
    });
}
impl Flow {
    pub(super) fn name(&self, i: usize) -> &str {
        let c = &self.doc.clips[i];
        if c.label.is_empty() {
            &c.effect
        } else {
            &c.label
        }
    }
    fn properties(&mut self, ui: &mut Ui) {
        if self.doc.clips.is_empty() {
            ui.label(if self.step == Step::Time {
                "拖一个 Pattern 到时间轴，或点击它在播放头添加。"
            } else {
                "从「选效果」添加第一条轨道。"
            });
            return;
        }
        self.group_tools(ui);
        if self.doc.clips.is_empty() {
            return;
        }
        let i = self.selected;
        ui.horizontal(|ui| {
            ui.colored_label(hue(i), format!("{:02}", i + 1));
            egui::ComboBox::from_id_salt("clip-picker")
                .selected_text(self.name(i))
                .width(ui.available_width() - 10.)
                .show_ui(ui, |ui| {
                    for j in 0..self.doc.clips.len() {
                        if ui.selectable_label(j == i, self.name(j)).clicked() {
                            self.select(j, Default::default());
                        }
                    }
                });
        });
        if self.step == Step::Time {
            if self.time_tabs(ui) {
                return;
            }
            self.pattern_ui(ui);
            ui.separator();
        }
        let i = self.selected;
        let reset_camera = self.default_camera();
        let c = &mut self.doc.clips[i];
        let len = self.lib[&c.effect].duration();
        ui.label(RichText::new(format!("来源    {}    /    {} t", c.effect, len)).color(DIM));
        ui.horizontal(|ui| {
            ui.checkbox(&mut c.enabled, "启用");
            ui.add(
                egui::TextEdit::singleline(&mut c.label)
                    .char_limit(50)
                    .hint_text("轨道名称")
                    .desired_width(159.),
            );
        });
        if self.step == Step::Time {
            section(ui, "出场与裁剪    ·    每秒 20 t");
            let mut start = c.start;
            if let Some(l) = &c.link {
                ui.colored_label(
                    MINT,
                    format!("事件 {}  {:+} t  ·  拖动整组", l.cue, l.offset),
                );
            } else if int(ui, "开始时刻", &mut start, 0, MAX_TIME - c.span()) {
                c.start = start;
                c.window = None;
            }
            if int(ui, "源起点", &mut c.first, 0, len - c.length) {
                c.window = None;
            }
            let max = (len - c.first).min((MAX_TIME - c.start) / c.repeats);
            if int(ui, "每次长度", &mut c.length, 1, max) {
                c.trim_keys(0);
                c.window = None;
            }
            let n = 64.min((MAX_TIME - c.start) / c.length);
            if int(ui, "重复次数", &mut c.repeats, 1, n) {
                c.window = None;
            }
            self.doc.duration_ticks = self.doc.duration_ticks.max(c.end());
            ui.label(format!(
                "从 {} t 到 {} t 前   ·   {:.2} 秒",
                c.start,
                c.end(),
                c.span() as f32 / 20.
            ));
            Self::window_ui(ui, c, self.doc.duration_ticks);
        } else {
            section(ui, "位置    ·    方块");
            vector(ui, &mut c.offset, 0.02);
            section(ui, "旋转    ·    度");
            vector(ui, &mut c.rotation_deg, 0.8);
            ui.horizontal(|ui| {
                ui.label("片段缩放");
                ui.add(
                    DragValue::new(&mut c.scale)
                        .speed(0.01)
                        .range(0.01..=100.)
                        .max_decimals(3),
                );
                if ui.button("重置变换").clicked() {
                    c.offset = [0.; 3];
                    c.rotation_deg = [0.; 3];
                    c.scale = 1.;
                }
            });
            ui.horizontal(|ui| {
                ui.label("粉尘着色");
                let mut rgb = c.tint.map(|v| v as f32);
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    c.tint = rgb.map(f64::from);
                }
                if ui.button("原色").clicked() {
                    c.tint = [1.; 3];
                }
            });
            ui.horizontal(|ui| {
                if ui.button("聚焦轨道").clicked() {
                    self.camera.target = c.offset.map(|x| x as f32);
                }
                if ui.button("俯视").clicked() {
                    self.camera.pitch = 1.56;
                    self.camera.yaw = 0.;
                }
                if ui.button("复位镜头").clicked() {
                    self.camera = reset_camera;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (q, name) in [
                (None, "沿用"),
                (Some(Quality::High), "精细"),
                (Some(Quality::Balanced), "均衡"),
                (Some(Quality::Economy), "性能"),
            ] {
                ui.selectable_value(&mut c.quality, q, name)
                    .on_hover_text("覆盖本轨近景质量，仍遵守已启用的原稿预算");
            }
        });
        if self.step == Step::Place {
            section(ui, "场地适配    ·    全部片段");
            let scale = self.lab.layout_scale.get_or_insert(1.);
            let mut apply = false;
            ui.horizontal(|ui| {
                ui.add(
                    DragValue::new(scale)
                        .range(0.01..=100.)
                        .speed(0.02)
                        .suffix(" 倍"),
                );
                if ui.button("× 2.6").clicked() {
                    *scale = 2.6;
                }
                apply = ui.button("应用到全场").clicked();
            });
            if apply {
                let factor = *scale;
                if let Err(e) = self.doc.scale_layout(factor) {
                    self.error = Some(e.to_string());
                } else {
                    self.camera.target = self.camera.target.map(|x| x * factor as f32);
                    self.camera.zoom = (self.camera.zoom / factor as f32).clamp(0.01, 100.);
                    self.note =
                        format!("全场布局已乘 {factor}，Ctrl+Z 可撤销。请重新检查距离分档。");
                    *scale = 1.;
                }
            }
            ui.colored_label(
                DIM,
                "以场景原点为中心调整间距和轨迹。保持发射点数及单颗粉尘大小。",
            );
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("定位").clicked() {
                let c = &self.doc.clips[i];
                self.stop(c.start + c.length / 2);
            }
            if ui
                .add_enabled(self.doc.clips.len() < MAX_CLIPS, Button::new("复制"))
                .clicked()
            {
                let mut copy = self.doc.clips[i].clone();
                copy.label = format!(
                    "{}  副本",
                    self.name(i).chars().take(40).collect::<String>()
                );
                copy.window = None;
                self.listen.inserting(i + 1);
                self.doc.clips.insert(i + 1, copy);
                self.clear_batch();
                self.selected = i + 1;
            }
            if ui.button("删除").clicked() {
                self.remove_selection();
            }
        });
        if !self.doc.clips.is_empty() {
            if self.step != Step::Time {
                ui.checkbox(
                    &mut self.doc.clips[self.selected].swap_rb,
                    "交换粉尘红蓝通道",
                );
            }
            self.priority_ui(ui);
        }
        if self.step == Step::Time {
            section(ui, "整个场景");
            let min = self
                .doc
                .clips
                .iter()
                .map(|c| c.window.map(|w| w[1] + c.span()).unwrap_or(c.end()))
                .max()
                .unwrap_or(1);
            let min = self.doc.cues.iter().fold(min, |min, q| {
                let end = q.window.map_or(q.tick, |w| w[1]);
                self.doc
                    .members(&q.id)
                    .iter()
                    .fold(min.max(end + 1), |n, &i| {
                        n.max(self.doc.clips[i].end() + end - q.tick)
                    })
            });
            int(ui, "总时长", &mut self.doc.duration_ticks, min, MAX_TIME);
            ui.checkbox(&mut self.doc.looping, "循环播放整个场景");
        }
    }
    pub(super) fn window_ui(ui: &mut Ui, c: &mut Clip, duration: u32) {
        if let Some(link) = &c.link {
            ui.colored_label(
                DIM,
                format!("错峰跟随 {}，在「排时间」的事件页调整。", link.cue),
            );
            return;
        }
        let mut mov = c.window.is_some();
        if ui.checkbox(&mut mov, "允许自动错峰").changed() {
            c.window = mov.then_some([
                c.start.saturating_sub(4),
                (c.start + 4).min(duration - c.span()),
            ]);
        }
        let last = duration - c.span();
        if let Some(w) = &mut c.window {
            ui.horizontal(|ui| {
                ui.label("最早");
                ui.add(DragValue::new(&mut w[0]).range(0..=c.start));
                ui.label("最晚");
                ui.add(DragValue::new(&mut w[1]).range(c.start..=last));
            });
        } else {
            ui.colored_label(DIM, "锁定出场时刻，错峰不会移动此轨。");
        }
    }
    pub(super) fn recommend(&mut self) -> Result<()> {
        let mut m = self.mix.as_ref().context("请等待分析完成")?.clone();
        m.stagger(&self.doc);
        self.suggestion = Some(m);
        Ok(())
    }
    fn review(&mut self, ui: &mut Ui) {
        ui.colored_label(DIM, "单观察者估算 · 轨道共享模拟距离");
        ui.horizontal(|ui| {
            ui.label("预览距离");
            if ui
                .add(
                    DragValue::new(&mut self.distance)
                        .range(0..=520)
                        .suffix(" 格"),
                )
                .changed()
            {
                self.invalidate();
                self.error = None;
            }
        });
        let Some(m) = &self.mix else {
            if self.analysis.is_some() {
                ui.spinner();
                ui.label("正在分析所有轨道和尾迹…");
            } else if self.error.is_some() && ui.button("重新分析").clicked() {
                self.error = None;
            }
            return;
        };
        let peak = m.ticks.iter().map(|v| v.commands).max().unwrap_or(0);
        let peak_t = m.ticks.iter().position(|v| v.commands == peak).unwrap_or(0);
        let queue = m.ticks.iter().map(|v| v.queue_upper()).max().unwrap_or(0);
        let cols = [
            ("峰值命令", peak),
            (
                "峰值请求",
                m.ticks.iter().map(|v| v.requested).max().unwrap_or(0),
            ),
            (
                "预计存活峰值",
                m.ticks.iter().map(|v| v.alive()).max().unwrap_or(0),
            ),
            ("整段命令", m.ticks.iter().map(|v| v.commands).sum()),
        ];
        egui::Grid::new("mixed-stats")
            .num_columns(3)
            .spacing([13., 6.])
            .show(ui, |ui| {
                for (i, (title, val)) in cols.iter().enumerate() {
                    ui.label(*title);
                    ui.strong(val.to_string());
                    if let Some(alt) = &self.suggestion {
                        let v = match i {
                            0 => alt.ticks.iter().map(|v| v.commands).max().unwrap(),
                            1 => alt.ticks.iter().map(|v| v.requested).max().unwrap(),
                            2 => alt.ticks.iter().map(|v| v.alive()).max().unwrap(),
                            _ => *val,
                        };
                        ui.colored_label(if v <= *val { MINT } else { AMBER }, format!("建议 {v}"));
                    }
                    ui.end_row();
                }
            });
        if ui.button(format!("定位命令峰值    {peak_t} t")).clicked() {
            self.stop(peak_t as u32);
        }
        if queue > 16384 {
            ui.colored_label(AMBER, format!("单类队列上界 {queue}，有挤出风险。"));
        }
        ui.separator();
        let mut apply = false;
        if let Some(next) = &self.suggestion {
            let mut count = 0;
            for (i, &new) in next.starts.iter().enumerate() {
                let old = self.doc.clips[i].start;
                if new != old {
                    ui.colored_label(hue(i), format!("{}    {old} 到 {new} t", self.name(i)));
                    count += 1;
                }
            }
            if count > 0 {
                ui.horizontal(|ui| {
                    apply = accent(ui, "应用排布");
                    if ui.button("取消建议").clicked() {
                        self.suggestion = None;
                    }
                });
            } else {
                ui.label("当前允许范围内未找到更好的排布。");
            }
        } else if large(ui, "预览自动错峰", true) {
            let r = self.recommend();
            self.message(r);
        }
        if apply {
            let s = self.suggestion.take().unwrap();
            if let Err(e) = self.doc.apply_starts(&s.starts) {
                self.error = Some(e.to_string());
                return;
            }
            self.note = "已应用错峰，Ctrl+Z 可整体撤销。".into();
        }
        section(ui, "各轨贡献    ·    当前时刻的命令");
        for i in 0..self.doc.clips.len() {
            ui.push_id(i, |ui| {
                let c = &self.doc.clips[i];
                let value = self
                    .mix
                    .as_ref()
                    .and_then(|m| {
                        self.tick
                            .checked_sub(c.start)
                            .and_then(|t| m.tracks[i].get(t as usize))
                    })
                    .map_or(0, |v| v.commands);
                let state = if !c.enabled {
                    "关"
                } else if c.link.is_some() {
                    "联动"
                } else if c.window.is_some() {
                    "可移"
                } else {
                    "锁定"
                };
                if ui
                    .selectable_label(
                        i == self.selected,
                        RichText::new(format!("{}   {value}   ·   {state}", self.name(i)))
                            .color(hue(i)),
                    )
                    .clicked()
                {
                    self.selected = i;
                }
                if i == self.selected {
                    Self::window_ui(ui, &mut self.doc.clips[i], self.doc.duration_ticks);
                }
            });
        }
    }
    pub(super) fn publish(&mut self, ui: &mut Ui) {
        ui.heading("保存与发布");
        let last = self.doc.clips.iter().filter(|c| c.enabled).count();
        ui.label(format!(
            "{last} 个启用片段    ·    {:.2} 秒",
            self.doc.duration_ticks as f64 / 20.
        ));
        if let Some(m) = &self.mix {
            ui.colored_label(
                DIM,
                format!(
                    "当前视点单实例峰值   {} / t",
                    m.ticks.iter().map(|v| v.commands).max().unwrap_or(0)
                ),
            );
        }
        section(ui, "1   保存场景");
        ui.horizontal(|ui| {
            ui.label("名称");
            ui.add(
                egui::TextEdit::singleline(&mut self.doc.label)
                    .char_limit(60)
                    .desired_width(174.),
            );
        });
        ui.horizontal(|ui| {
            ui.label("ID");
            ui.add(
                egui::TextEdit::singleline(&mut self.doc.id)
                    .char_limit(48)
                    .desired_width(174.),
            );
        });
        ui.colored_label(
            DIM,
            if self.project.is_some() {
                "保存引用到 content/mcfx-scenes。修改 ID 可另存。"
            } else {
                "场景和引用副本保存在 MCFX/scenes 下的新目录。"
            },
        );
        if ui.button("保存可编辑文件").clicked() {
            let r = self.save();
            self.message(r);
        }
        ui.separator();
        self.entry_ui(ui);
        section(ui, "2   生成游戏数据包");
        let command;
        if let Some(p) = &self.project {
            command = format!(
                "/function {}:mcfx/scenes/{}/spawn",
                p.namespace, self.doc.id
            );
            if ui.button("刷新引用").clicked() {
                let res = p.scene_library(&self.doc);
                if let Some(lib) = self.message(res) {
                    self.lib = lib;
                    self.invalidate();
                    self.undo.clear();
                    self.redo.clear();
                    self.note = "已刷新项目引用，历史已清空。".into();
                }
            }
            if large(ui, "保存并构建整个工程", true) {
                let r = self.export(true);
                self.message(r);
            }
        } else {
            ui.horizontal(|ui| {
                ui.label("命名空间");
                ui.add(
                    egui::TextEdit::singleline(&mut self.namespace)
                        .char_limit(9)
                        .desired_width(132.),
                );
            });
            command = format!("/function {}:spawn", self.namespace);
            if large(ui, "保存并导出独立包", true) {
                let r = self.export(false);
                self.message(r);
            }
            ui.label(
                "复制 MCFX/packs 下对应的目录到测试世界的 datapacks。同名导出会更新已有生成目录。",
            );
        }
        section(ui, "3   在 Java 1.21.8 中播放");
        ui.label("安装后执行 /reload，再在空旷位置运行");
        ui.monospace(&command);
        if ui.button("复制启动命令").clicked() {
            ui.ctx().copy_text(command);
        }
    }
}
