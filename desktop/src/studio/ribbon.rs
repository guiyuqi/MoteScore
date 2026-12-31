use super::{
    animation::{Preset, Track},
    *,
};
use eframe::egui::{Align, Frame, Layout, pos2};

#[derive(Default, PartialEq, Eq, Clone, Copy, Hash, Debug)]
pub(super) enum Tab {
    #[default]
    Home,
    Draw,
    Bones,
    Ink,
    Emit,
    Life,
    Field,
    Budget,
    Animate,
    View,
    Project,
}

pub(super) fn group(ui: &mut Ui, label: &str, tools: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.;
        let row = ui.horizontal(|ui| {
            ui.set_min_height(29.);
            tools(ui);
        });
        ui.add_sized(
            [row.response.rect.width(), 15.],
            egui::Label::new(RichText::new(label).size(12.).color(DIM)).halign(Align::Center),
        );
    });
    ui.separator();
}

impl Studio {
    pub(super) fn choose_tab(&mut self, tab: Tab) {
        if matches!(tab, Tab::Draw | Tab::Ink)
            && self.tab == Tab::Emit
            && let Some(root) = self.material_index(self.selected)
            && root != self.selected
        {
            self.focus_node(Node::Layer(root));
        }
        self.pen.open = false;
        self.pen.reset_drag();
        self.focus.open = false;
        self.contact = Default::default();
        self.tab = tab;
        self.ride.open =
            tab == Tab::Life && self.doc["rides"].as_array().is_some_and(|a| !a.is_empty());
        self.ride.drag = None;
        self.ride.retime = None;
        self.ride.delay = None;
        self.ride.cancel_slide();
        if self.ride.open {
            self.tools.load = false;
            self.message =
                "共享轨迹   ·   点选航线或事件   ·   Ctrl 拖动调整纵深   ·   Shift 吸附".into();
        }
        if tab == Tab::Bones {
            self.rig_open();
        }
        if tab == Tab::Ink {
            self.focus_node(Node::Layer(self.selected));
            self.editor.select_shape();
            self.tools.load = false;
            self.running = false;
            self.ink.stroke = None;
            self.ink.gesture = None;
        }
        self.tools.layers = false;
        if tab == Tab::Animate {
            self.show_animation(self.current_track());
        }
        if matches!(tab, Tab::Emit | Tab::Field | Tab::Life) {
            self.focus_node(Node::Layer(self.selected));
            self.editor.observe = false;
            self.editor.area = false;
            self.running = false;
            if self.emitter_active() {
                self.anim.track = Track::LaunchSpeed;
            }
        }
        if tab == Tab::Budget {
            self.running = false;
            self.editor.observe = true;
            self.tools.load = true;
            self.tools.metric = 0;
            self.tools
                .view
                .reset(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1);
        }
        if tab == Tab::Draw {
            self.motion_tab = false;
            if matches!(
                self.doc["emitters"][self.selected]["source"]["kind"].as_str(),
                Some("trajectory" | "surface")
            ) {
                self.editor.select_shape();
            }
        }
    }
    pub(super) fn example_menu(ui: &mut Ui, open: &mut Option<Vec<u8>>) {
        ui.menu_button("示例", |ui| {
            for (name, source) in [
                ("云海 · 盘龙", COIL),
                ("云海 · 行墨", BRUSH),
                ("灯河 · 洄游", TIDE),
                ("灯河 · 洄游 · 整移", TIDE_R),
                ("云海 · 游龙", DRAGON),
                ("云海 · 一笔", INKLINE),
                ("灯河 · 灵鲤", CARP),
                ("灯河 · 灵鲤 · 骨架", CARP_N),
                ("花信 · 流萤", FIREFLY),
                ("花信 · 萤火", EMBER),
                ("蝶梦 · 星屑", STARS),
                ("折扇 · 飞金", GILT),
                ("折扇 · 疏金", FLECK),
                ("蝶梦 · 鳞光", SCALES),
                ("折扇 · 游金", FAN),
                ("折扇 · 素金", SILK),
                ("蝶梦 · 回环", HALO),
                ("蝶梦  ·  流光", GLOW),
                ("蝶梦  ·  微光", GLINT),
                ("花信  ·  朝露", POLLEN),
                ("蝶梦  ·  振羽", WING),
                ("蝶梦  ·  轻羽", AIRWING),
                ("花信  ·  重绽", FLORA),
                ("花信  ·  一瓣春风", PETAL),
                ("花信  ·  留白", PETAL_S),
                ("坠星  ·  破空", flow::FALL),
                ("归墟  ·  星海坍缩", ABYSS),
                ("升华  ·  天穹之印", RISE),
                ("白昼  ·  星爆", BURST),
                ("星仪  ·  双环共振", ORRERY),
                ("绽星  ·  法阵展开", BLOOM),
                ("羽书  ·  符文逐绘", GLYPH),
                ("星晷  ·  六芒法阵", SIGIL),
                ("星棱  ·  浮空晶体", CRYSTAL),
                ("星弧  ·  贝塞尔路径", ARC),
                ("巡星  ·  实体环绕", WISP),
                ("星涌", NOVA),
                ("星轨", ORBIT),
                ("单环", RING),
            ] {
                if source == SIGIL || source == ARC {
                    ui.separator();
                }
                if ui.button(name).clicked() {
                    *open = Some(source.to_vec());
                    ui.close();
                }
            }
        });
    }
    fn shapes(&mut self, ui: &mut Ui, choices: &[(&str, &str)]) {
        for &(kind, label) in choices {
            if ui.button(label).clicked() {
                let n = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
                if self.add_art(layers::layer(kind, n)) {
                    self.editor.observe = !self.has_shape_handles();
                    if matches!(kind, "burst" | "spray" | "trails") {
                        self.jump(0);
                        self.message = "进入渲染查看实际运动趋势   ·   在动画中修改触发时刻".into();
                    }
                    self.anim.track = if self.has_shape_handles() {
                        Track::Reveal
                    } else {
                        Track::Radius
                    };
                }
            }
        }
    }
    fn project_tools(&mut self, ui: &mut Ui) {
        group(ui, "数据包", |ui| {
            super::recovery::button(ui);
            if ui.button("数据包工程").clicked() {
                self.workspace.visible = true;
            }
            if self.workspace.project.is_some() {
                ui.label("效果 ID");
                ui.add(
                    egui::TextEdit::singleline(&mut self.workspace.id)
                        .desired_width(102.)
                        .char_limit(48),
                );
            }
        });
        if let Some(p) = &self.workspace.project {
            let has = !p.effects.is_empty();
            let on_demand = p.on_demand();
            let current = p.effects.contains(&self.workspace.id);
            let cmd = format!(
                "/function {}:mcfx/{}/attach",
                p.namespace, self.workspace.id
            );
            group(ui, "工程真源与构建", |ui| {
                ui.add_enabled_ui(self.exporting.is_none(), |ui| {
                    if ui.button("保存效果").clicked() {
                        self.save_button(false);
                    }
                    if on_demand
                        && ui
                            .add_enabled(current && !self.dirty(), Button::new("只构建当前"))
                            .on_hover_text(
                                "只装入已保存的当前效果，替换示例包内的粒子函数。保留全部源文件。",
                            )
                            .on_disabled_hover_text("请先打开并保存工程效果")
                            .clicked()
                    {
                        self.build_current();
                    }
                    if ui
                        .add_enabled(has, Button::new("构建全部"))
                        .on_hover_text(if on_demand {
                            "装入全部效果与场景，启动耗时较长，仅用于压力测试"
                        } else {
                            "构建磁盘上已保存的效果"
                        })
                        .clicked()
                    {
                        self.build_effects();
                    }
                    if ui.button("复制绑定命令").on_hover_text(&cmd).clicked() {
                        ui.ctx().copy_text(cmd);
                    }
                });
            });
        }
        group(ui, "独立数据包", |ui| {
            ui.label("命名空间");
            ui.add(
                egui::TextEdit::singleline(&mut self.namespace)
                    .desired_width(80.)
                    .char_limit(9),
            );
            self.export_tools(ui);
        });
    }
    pub(super) fn export_tools(&mut self, ui: &mut Ui) {
        ui.add_enabled_ui(self.exporting.is_none(), |ui| {
            if assembly::button(ui, "保存副本") {
                self.save_button(true);
            }
            if assembly::hit(
                ui.add(Button::new(RichText::new("独立导出").color(INK).strong()).fill(MINT)),
                "独立导出",
            ) {
                self.export();
            }
        });
    }
    pub(super) fn ribbon(
        &mut self,
        ctx: &egui::Context,
        open: &mut Option<Vec<u8>>,
        history: &mut Option<bool>,
    ) {
        egui::TopBottomPanel::top("tabs")
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(13, 20, 31))
                    .inner_margin(egui::Margin::symmetric(14, 0)),
            )
            .exact_height(43.)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    if ui
                        .add_enabled(
                            self.exporting.is_none(),
                            Button::new(
                                RichText::new(if self.parent.is_some() {
                                    "返回"
                                } else {
                                    "开始"
                                })
                                .strong()
                                .color(MINT),
                            ),
                        )
                        .on_hover_text("创作流程和场景编排")
                        .clicked()
                    {
                        self.request(Pending::Flow(None));
                    }
                    ui.label(
                        RichText::new(env!("CARGO_PKG_VERSION"))
                            .size(12.)
                            .color(DIM),
                    );
                    ui.add_space(14.);
                    for (tab, title) in [
                        (Tab::Home, "主页"),
                        (Tab::Draw, "形状"),
                        (Tab::Bones, "骨架"),
                        (Tab::Ink, "绘色"),
                        (Tab::Emit, "发射"),
                        (Tab::Life, "运动"),
                        (Tab::Animate, "动画"),
                        (Tab::View, "视图"),
                        (Tab::Budget, "测试"),
                        (Tab::Project, "工程"),
                    ] {
                        if tab == Tab::Project && self.parent.is_some() {
                            continue;
                        }
                        let selected =
                            tab == self.tab || (tab == Tab::Life && self.tab == Tab::Field);
                        let response = ui.add_sized(
                            [
                                if tab == Tab::Life {
                                    80.
                                } else if ui.max_rect().width() < 1030. {
                                    54.
                                } else {
                                    63.
                                },
                                35.,
                            ],
                            Button::new(
                                RichText::new(title)
                                    .color(if selected {
                                        MINT
                                    } else {
                                        Color32::from_rgb(208, 222, 237)
                                    })
                                    .size(15.),
                            )
                            .frame(false),
                        );
                        if assembly::hit(response.clone(), title) {
                            self.choose_tab(tab);
                        }
                        if selected {
                            let x = response.rect.center().x;
                            let y = ui.max_rect().bottom() - 2.;
                            ui.painter()
                                .line_segment([pos2(x - 23., y), pos2(x + 23., y)], (3., MINT));
                        }
                    }
                    if ui
                        .add_enabled(
                            self.can_render(),
                            Button::new(RichText::new("渲染   F6").color(MINT)),
                        )
                        .on_hover_text("单独播放当前效果，预览运动和本地材质")
                        .clicked()
                    {
                        self.start_render(ctx);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.exporting.is_none(),
                                Button::new(if self.parent.is_some() {
                                    "完成"
                                } else {
                                    "保存"
                                }),
                            )
                            .on_hover_text(if self.parent.is_some() {
                                "Ctrl+S   应用到引用它的片段并返回主轨"
                            } else {
                                "Ctrl+S   保存到当前工程，未关联工程时保存为副本"
                            })
                            .clicked()
                        {
                            self.save_button(false);
                        }
                        if ui
                            .add_enabled(!self.redo.is_empty(), Button::new("重做").frame(false))
                            .clicked()
                        {
                            *history = Some(false);
                        }
                        if ui
                            .add_enabled(!self.undo.is_empty(), Button::new("撤销").frame(false))
                            .clicked()
                        {
                            *history = Some(true);
                        }
                        if self.exporting.is_some() {
                            ui.spinner();
                        }
                        if self.tab != Tab::Life
                            && self.ride.return_tick.is_some()
                            && ui.button("返回事件").clicked()
                        {
                            let tick = self.ride.return_tick.take().unwrap();
                            self.open_ride();
                            self.jump(tick.min(
                                self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1,
                            ));
                        }
                        if self.dirty() {
                            ui.label(
                                RichText::new("未保存")
                                    .color(Color32::from_rgb(255, 198, 104))
                                    .size(13.),
                            );
                        }
                        if let Some(p) = &self.workspace.project {
                            ui.add(
                                egui::Label::new(RichText::new(&p.label).size(13.).color(DIM))
                                    .truncate(),
                            );
                        }
                    });
                });
            });
        egui::TopBottomPanel::top("ribbon")
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(26, 36, 50))
                    .inner_margin(egui::Margin::symmetric(12, 7)),
            )
            .exact_height(69.)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.x = 7.;
                ui.spacing_mut().button_padding.x = if ui.available_width() < 1010. {
                    7.
                } else {
                    10.
                };
                egui::ScrollArea::horizontal()
                    .id_salt(self.tab)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| match self.tab {
                            Tab::Home => {
                                group(ui, "工作流", |ui| {
                                    if ui.button("Pattern 参数").clicked() {
                                        self.macro_panel = true;
                                    }
                                    if self.parent.is_none()
                                        && ui
                                            .add_enabled(
                                                self.can_render() && self.exporting.is_none(),
                                                Button::new(
                                                    RichText::new("保存并放入场景").color(MINT),
                                                ),
                                            )
                                            .clicked()
                                    {
                                        self.start_composition();
                                    }
                                });
                                if self.parent.is_none() {
                                    group(ui, "文件", |ui| {
                                        if ui.button("新建").clicked() {
                                            *open = Some(new_project());
                                        }
                                        Self::example_menu(ui, open);
                                        if ui.button("数据包工程").clicked() {
                                            self.workspace.visible = true;
                                        }
                                    });
                                }
                                group(ui, "三维编辑", |ui| self.tools(ui));
                                if self.parent.is_none() {
                                    group(ui, "保存与导出", |ui| self.export_tools(ui));
                                }
                            }
                            Tab::Bones=>self.rig_ribbon(ui),
                            Tab::Ink=>self.ink_ribbon(ui),
                            Tab::Draw if self.pen_open()=>self.pen_ribbon(ui),
                            Tab::Draw => {
                                group(ui, "空间造型", |ui| {
                                    if assembly::button(ui, "书写笔"){ self.open_pen(); }
                                    if assembly::button(ui, "统一光色"){ self.open_unified_lights(); }
                                    if ui.button("组合造型").clicked(){self.assemble();}
                                    ui.menu_button("形变曲面",|ui|{
                                        for form in mcfx::effect::morph::Form::ALL {
                                            if ui.button(form.title()).clicked() {
                                                let duration=self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
                                                if self.add_art(sculpt::layer(form,duration)) {
                                                    self.anim.track=Track::Reveal;
                                                    self.jump(0);
                                                    self.message="先调整初始形态，移动播放头后拖动控制点写入下一帧".into();
                                                }
                                                ui.close();
                                            }
                                        }
                                    });
                                    ui.menu_button("参数轨迹",|ui|{
                                        for f in mcfx::effect::trajectory::Form::ALL {
                                            if ui.button(f.title()).clicked(){
                                                let n=self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
                                                if self.add_art(trajectory::layer(f,n)){
                                                    self.editor.select_shape();self.point=0;self.path_view=1;self.jump(0);
                                                    self.message="拖动金色手柄造型   ·   右侧调节渐变与拖尾   ·   F6 渲染".into();
                                                }
                                                ui.close();
                                            }
                                        }
                                    });
                                });
                                group(ui, "轮廓", |ui| {
                                    if accent(ui, "绘制折线") {
                                        self.start_sketch();
                                    }
                                    self.shapes(ui, &[("line", "直线"), ("bezier", "贝塞尔")]);
                                });
                                group(ui, "区域散射", |ui| {
                                    self.shapes(
                                        ui,
                                        &[
                                            ("burst", "白色爆发"),
                                            ("spray", "随机扩散"),
                                            ("trails", "彩色尾迹"),
                                        ],
                                    )
                                });
                                group(ui, "平面", |ui| {
                                    self.shapes(
                                        ui,
                                        &[
                                            ("ring", "圆环"),
                                            ("polygon", "多边形 / 星形"),
                                            ("disc", "圆盘"),
                                            ("wave", "波形"),
                                        ],
                                    )
                                });
                                group(ui, "立体", |ui| {
                                    self.shapes(
                                        ui,
                                        &[
                                            ("sphere", "球面"),
                                            ("box", "长方体"),
                                            ("prism", "棱柱 / 锥"),
                                            ("octahedron", "八面体"),
                                            ("helix", "螺旋"),
                                        ],
                                    )
                                });
                                group(ui, "散点", |ui| {
                                    self.shapes(ui, &[("random_cloud", "点云"), ("points", "点集")])
                                });
                            }
                            Tab::Life | Tab::Field => {
                                group(ui, "运动工具", |ui| {
                                    if ui
                                        .selectable_label(self.tab == Tab::Life && !self.ride_open(), "生命周期")
                                        .clicked()
                                    {
                                        self.choose_tab(Tab::Life); self.ride.open=false;
                                    }
                                    if assembly::hit(ui.selectable_label(self.ride_open(),"共享轨迹"),"共享轨迹"){self.open_ride();}
                                    if ui
                                        .selectable_label(self.tab == Tab::Field, "力场")
                                        .clicked()
                                    {
                                        self.choose_tab(Tab::Field);
                                    }
                                });
                                if self.ride_open(){self.ride_ribbon(ui);}
                                else if self.tab == Tab::Life {
                                    group(ui, "粉尘轨迹", |ui| {
                                        if accent(
                                            ui,
                                            if self.life_active() {
                                                "停用曲线"
                                            } else {
                                                "启用生命周期"
                                            },
                                        ) {
                                            self.toggle_life();
                                        }
                                        if ui.button("定位发射").clicked() {
                                            self.locate_emission();
                                        }
                                    });
                                    group(ui, "生命周期轨道", |ui| {
                                        for (i, (_, label)) in dynamics::LIFE.iter().enumerate() {
                                            ui.selectable_value(
                                                &mut self.dynamics.life_track,
                                                i,
                                                *label,
                                            );
                                        }
                                    });
                                    group(ui, "检查", |ui| {
                                        ui.toggle_value(&mut self.dynamics.guides, "预测线");
                                        if ui.button("逐层负载").clicked() {
                                            self.tools.load = true;
                                            self.tools.layers = true;
                                        }
                                        Self::example_menu(ui, open);
                                    });
                                } else {
                                    group(ui, "添加空间力场", |ui| {
                                        for (kind, title) in dynamics::KINDS {
                                            if ui
                                                .add_enabled(
                                                    dynamics::fields(&self.doc).len() < 32,
                                                    Button::new(title),
                                                )
                                                .clicked()
                                            {
                                                self.add_field(kind, title);
                                            }
                                        }
                                    });
                                    group(ui, "三维编辑", |ui| {
                                        if ui
                                            .selectable_label(!self.editor.observe, "手柄")
                                            .clicked()
                                        {
                                            self.editor.observe = !self.editor.observe;
                                        }
                                        ui.toggle_value(&mut self.dynamics.vectors, "方向图");
                                        ui.toggle_value(&mut self.dynamics.guides, "预测线");
                                        if ui
                                            .add_enabled(
                                                !dynamics::fields(&self.doc).is_empty(),
                                                Button::new("删除场"),
                                            )
                                            .clicked()
                                        {
                                            self.delete_field();
                                        }
                                    });
                                    group(ui, "检查", |ui| {
                                        if ui.button("逐层负载").clicked() {
                                            self.tools.load = true;
                                            self.tools.layers = true;
                                        }
                                        Self::example_menu(ui, open);
                                    });
                                }
                            }
                            Tab::Emit => {
                                group(ui, "图案发射", |ui| {
                                    if accent(
                                        ui,
                                        if self.emitter_active() {
                                            "停用发射"
                                        } else {
                                            "启用发射"
                                        },
                                    ) {
                                        self.emission_switch();
                                    }
                                    if ui.button("时间设置").clicked() {
                                        self.open_timing();
                                    }
                                });
                                if self.emitter_active() {
                                    group(ui, "输出方式", |ui| {
                                        let p =
                                            &mut self.doc["emitters"][self.selected]["emission"];
                                        emission_ui::pick(
                                            ui,
                                            &mut p["mode"],
                                            &[
                                                ("native", "原版"),
                                                ("trail", "轨迹"),
                                                ("hybrid", "混合"),
                                            ],
                                        );
                                    });
                                    group(ui, "三维编辑", |ui| {
                                        for (area, title) in [(false, "喷射"), (true, "范围")] {
                                            if ui
                                                .selectable_label(
                                                    !self.editor.observe
                                                        && self.editor.area == area,
                                                    title,
                                                )
                                                .clicked()
                                            {
                                                self.editor.observe = false;
                                                self.editor.area = area;
                                            }
                                        }
                                        if ui
                                            .selectable_label(self.editor.observe, "观察")
                                            .clicked()
                                        {
                                            self.editor.observe = true;
                                        }
                                        if ui.button("定位发射").clicked() {
                                            self.locate_emission();
                                        }
                                    });
                                    group(ui, "关键帧", |ui| {
                                        for (tr, title) in [
                                            (Track::Rate, "发射量"),
                                            (Track::LaunchSpeed, "初速度"),
                                            (Track::Cone, "锥半角"),
                                        ] {
                                            if ui.button(title).clicked() {
                                                self.show_animation(tr);
                                            }
                                        }
                                    });
                                    group(ui, "播放", |ui| {
                                        ui.toggle_value(&mut self.tools.load, "负载");
                                        Self::example_menu(ui, open);
                                    });
                                } else {
                                    group(ui, "从图案添加发射器", |ui| {
                                        ui.colored_label(
                                            DIM,
                                            "选择右侧的图层后启用发射，可保留原图案。",
                                        );
                                        Self::example_menu(ui, open);
                                    });
                                }
                            }
                            Tab::Animate => {
                                group(ui, "编排", |ui| {
                                    if ui
                                        .selectable_label(
                                            self.arrange.sheet && !self.tools.load,
                                            "多图层",
                                        )
                                        .on_hover_text("切换多图层时间轴和单轨曲线")
                                        .clicked()
                                    {
                                        self.arrange.sheet = self.tools.load || !self.arrange.sheet;
                                        self.tools.load = false;
                                    }
                                    if ui.button("分组").clicked() {
                                        self.open_groups();
                                    }
                                    if ui.button("整体").clicked() {
                                        self.focus_node(Node::Whole);
                                        self.tools.load = false;
                                        self.arrange.sheet = true;
                                    }
                                    if ui.button("片段库").clicked() {
                                        self.open_clips();
                                    }
                                });
                                group(ui, "关键帧", |ui| self.keys_bar(ui));
                                group(ui, "动画预设", |ui| {
                                    if ui.button("法阵展开").clicked() {
                                        self.prepare_preset(Preset::Bloom);
                                    }
                                    if ui
                                        .add_enabled(
                                            self.node().is_layer(),
                                            Button::new("符文逐绘"),
                                        )
                                        .on_disabled_hover_text("请先选择图层")
                                        .clicked()
                                    {
                                        self.prepare_preset(Preset::Draw);
                                    }
                                });
                                group(ui, "时长与发射", |ui| {
                                    if ui.button("时间设置").clicked() {
                                        self.open_timing();
                                    }
                                });
                                group(ui, "预览", |ui| {
                                    Self::example_menu(ui, open);
                                    ui.checkbox(&mut self.ghost, "近似残影");
                                });
                            }
                            Tab::View => {
                                group(ui, "视图工具", |ui| {
                                    if assembly::hit(
                                        ui.selectable_label(self.focus_open() && !self.vision_open(), "视觉焦点")
                                        .on_hover_text("选中角色，编排留白，从多个机位检查余辉与出画"),
                                        "视觉焦点",
                                    ) {
                                        self.contact = Default::default();
                                        self.toggle_focus();
                                    }
                                    if assembly::hit(
                                        ui.selectable_label(self.vision_open() && !self.brush_open(), "动态轮廓")
                                            .on_hover_text("调整视觉寿命和在场预算，按 F6 检查新旧颗粒的重叠"),
                                        "动态轮廓",
                                    ) {
                                        if self.vision_open() && !self.brush_open() {
                                            self.focus.open = false;
                                        } else {
                                            self.open_vision();
                                        }
                                    }
                                    if assembly::hit(
                                        ui.selectable_label(self.brush_open(), "局部绘制")
                                            .on_hover_text("给运动中的采样点绘制颜色、密度、粒径与余辉，分层保护轮廓"),
                                        "局部绘制",
                                    ) {
                                        if self.brush_open() {self.focus.open=false;}else{self.open_brush();}
                                    }
                                    if assembly::hit(ui.selectable_label(self.contact_open() && !self.independent_open(), "空间交互").on_hover_text("编辑接触面、关联响应和触发时刻"),"空间交互"){self.toggle_contact();}
                                    if assembly::hit(ui.selectable_label(self.independent_open() && !self.design_active(), "粒子物理").on_hover_text("编辑本体和拖尾，在碰撞、脱离等事件上放置图案"), "粒子物理"){self.toggle_independent();}
                                    if self.can_open_spatial()
                                        && assembly::hit(ui.button("运动引导").on_hover_text("沿路径行进、分流归队、预览交会并试算避让"),"运动引导") {
                                        self.guidance_preview();
                                    }
                                    if self.can_open_spatial()
                                        && assembly::hit(ui.button("空间编排").on_hover_text("定位当前刻附近的一簇事件，在视口编辑群体造型与路径"),"空间编排") {
                                        self.spatial_preview();
                                    }
                                    if assembly::hit(ui.selectable_label(self.design_active(), "交互造型").on_hover_text("绘制交互面、绑定图层与编辑转动动画"),"交互造型"){self.toggle_design();}
                                });
                                group(ui, "镜头", |ui| {
                                    if ui.button("复位").clicked() {
                                        self.reset_camera();
                                    }
                                    if ui.button("俯视").clicked() {
                                        self.camera.pitch = std::f32::consts::FRAC_PI_2;
                                        self.camera.yaw = 0.;
                                    }
                                    if ui.checkbox(&mut self.invert_x, "水平反转").changed() {
                                        let saved = fs::create_dir_all(&self.root).and_then(|_| {
                                            fs::write(
                                                self.root.join("invert-x.txt"),
                                                if self.invert_x { "1" } else { "0" },
                                            )
                                        });
                                        if let Err(e) = saved {
                                            self.message = format!("偏好未写入  {e}");
                                        }
                                    }
                                });
                                group(ui, "辅助显示", |ui| {
                                    ui.checkbox(&mut self.ghost, "近似残影");
                                    ui.checkbox(&mut self.guide, "轨迹");
                                    if self.glyph_open() {
                                        self.glyph_visibility(ui);
                                    } else if self.surface_editing() {
                                        assembly::hit(ui.checkbox(&mut self.contact.hide_surfaces,"隐藏手柄").on_hover_text("临时隐藏交互面和编辑辅助线"),"隐藏交互面手柄");
                                    } else {
                                        ui.checkbox(&mut self.editor.observe, "隐藏手柄");
                                    }
                                });
                                group(ui, "姿势参照", |ui| self.pose_picker(ui));
                            }
                            Tab::Budget => self.budget_tools(ui, open),
                            Tab::Project => self.project_tools(ui),
                        });
                    });
            });
    }
}
