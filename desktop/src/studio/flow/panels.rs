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
        let mut starter = None;
        let mut training = false;
        let mut pursuit = None;
        let mut volley = None;
        let mut fight = None;
        let mut loadout = None;
        let mut joint = None;
        let mut skill_doc = None;
        let mut pattern = None;
        egui::TopBottomPanel::top("home-banner")
            .exact_height(56.)
            .frame(
                Frame::NONE
                    .fill(DEEP)
                    .inner_margin(egui::Margin::symmetric(20, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if desk::brand(ui) {
                        self.shelf_tab = 0;
                    }
                    ui.separator();
                    ui.colored_label(
                        DIM,
                        concat!("MoteScore    /    ", env!("CARGO_PKG_VERSION")),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(p) = &self.project {
                            if ui.button(&p.label).on_hover_text("查看工程").clicked() {
                                self.shelf_tab = 1;
                            }
                        } else {
                            ui.colored_label(DIM, "独立工作区");
                        }
                    });
                });
            });
        egui::CentralPanel::default().frame(Frame::NONE.fill(DEEP).inner_margin(20.)).show(ctx, |ui|{
            let width=ui.available_width();
            let gap=(width*0.056).clamp(18.,72.);
            let w=((width-gap)*0.42).clamp(275.,400.);
            let h=ui.available_height();
            let total=(width-w-gap).min(590.);
            let left=((width-w-gap-total)/2.).max(0.);
            let top=((h-450.)*0.42).max(0.);
            ui.add_space(top);
            ui.horizontal_top(|ui|{
                ui.spacing_mut().item_spacing.x=0.;
                ui.add_space(left);
                ui.allocate_ui_with_layout(vec2(w,h-top), Layout::top_down(Align::Min),|ui|{
                    ScrollArea::vertical().id_salt("start-actions").show(ui, |ui|{
                        ui.set_min_width((w-12.).max(250.));
                        ui.spacing_mut().item_spacing=vec2(8.,10.);
                        ui.add_space(32.);
                        ui.label(RichText::new("开始创作").size(28.).strong());
                        ui.add_space(13.);
                        for (i,title,hint) in [(0,"新建作品","从形状开始"),(1,"打开工程","数据包"),(2,"示例与教程","按用途挑选")]{
                            let active=match i{0=>self.shelf_tab==0,1=>self.shelf_tab==1,_=>self.shelf_tab>=2};
                            let(r,res)=ui.allocate_exact_size(vec2(ui.available_width(),53.),Sense::click());
                            let fg=if active{INK}else{PAPER};
                            let p=ui.painter();
                            p.rect_filled(r,7.,if active{MINT}else if res.hovered(){Color32::from_rgb(42,62,84)}else{BG});
                            let c=r.left_center()+vec2(27.,0.);
                            if i==0 {
                                for d in [vec2(0.,7.),vec2(7.,0.)]{p.line_segment([c-d,c+d],(1.5,fg));}
                            }else{
                                p.rect_stroke(Rect::from_center_size(c,vec2(17.,13.)),2.,(1.4,fg),egui::StrokeKind::Inside);
                                p.line_segment([c+vec2(-7.,-2.),c+vec2(7.,-2.)],(1.,fg));
                                if i==2{p.line_segment([c+vec2(-1.,-2.),c+vec2(-1.,6.)],(1.,fg));}
                            }
                            p.text(c+vec2(22.,0.),Align2::LEFT_CENTER,title,FontId::proportional(17.),fg);
                            p.text(r.right_center()-vec2(17.,0.),Align2::RIGHT_CENTER,hint,FontId::proportional(13.),if active{INK}else{DIM});
                            if res.clicked(){match i{0=>starter=Some((0,false)),1=>self.shelf_tab=1,_=>self.shelf_tab=2}}
                        }
                        ui.add_space(3.);
                        ui.spacing_mut().item_spacing.y=8.;
                        ui.horizontal_wrapped(|ui|{
                            if assembly::button(ui,"空白造型"){self.batch.blank=true;}
                            for (id,name) in [("skim93","墨境 · 剪水"),("touch93","轻沾"),("tap93","触水")] {
                                if assembly::hit(ui.link(name),name){pattern=Some(id);}
                            }
                        });
                        ui.horizontal_wrapped(|ui|{
                            for (id,name) in [("wing92","墨境 · 燕阵"),("split92","分飞"),("arc92","列弧")] {
                                if assembly::hit(ui.link(name),name){pattern=Some(id);}
                            }
                            let menu=ui.menu_button("更多习作…",|ui|{
                                let groups = [
                                    ("运动事件与环境",&["skim93","touch93","tap93","pair93","chime93"][..]),
                                    ("燕阵对照",&["yz93_a","yz93_b","yz93_c"]),
                                    ("群体分合与转场",&["wing92","split92","arc92","fork92","join92"][..]),
                                    ("双燕对照",&["sy92_a","sy92_b","sy92_c"]),
                                    ("交会与避让",&["swal91","pass91","yield91","ring91","meet91"][..]),
                                    ("归雁对照",&["gy91_a","gy91_b","gy91_c"]),
                                    ("群体飞行与阵列",&["flock90","solo90","boat90","line90","gust90"][..]),
                                    ("花潮对照",&["hc90_a","hc90_b","hc90_c"]),
                                    ("群体动画",&["bloom89","bud89","light89","open89","wave89"]),
                                    ("蒲风对照",&["pf89_a","pf89_b","pf89_c"]),
                                    ("组件与阵列",&["puff88","tuft88","ink88","lamp88","bend88"][..]),
                                    ("长廊对照",&["hl88_a","hl88_b","hl88_c"]),
                                    ("共享参数与调制",&["hall87","gust87","air87","fade87","relay87"][..]),
                                    ("风铃对照",&["chm87_a","chm87_b","chm87_c"]),
                                    ("片段参数与节奏",&["bell86","tone86","drive86","tempo86","share86"][..]),
                                    ("听雨对照",&["shw86_a","shw86_b","shw86_c"]),
                                    ("多层事件片段",&["rain85","drop85","chime85","trio85","pace85"][..]),
                                    ("跳珠对照",&["dew85_a","dew85_b","dew85_c"]),
                                    ("挂点与实例",&["pearl84","skip84","tip84","three84","heft84"][..]),
                                    ("蜓戏对照",&["win84_a","win84_b","win84_c"]),
                                    ("共享轨迹",&["skiff83","dip83","join83","flap83","pond83"][..]),
                                    ("渡萤对照",&["fly83_a","fly83_b","fly83_c"]),
                                    ("光色联动",&["ferry82","mote82","glow82","warm82","touch82"][..]),
                                    ("枫灯对照",&["den82_a","den82_b","den82_c"]),
                                    ("动态光色",&["lamp81","wick81","pool81","hues81","gaze81"][..]),
                                    ("染秋对照",&["qiu81_a","qiu81_b","qiu81_c"]),
                                    ("共享外观",&["maple80","red80","link80","vein80","relay80"][..]),
                                    ("霜菊对照",&["ju80_a","ju80_b","ju80_c"]),
                                    ("外观精修",&["frost79","petal79","pin79","touch79","tint79"][..]),
                                    ("芦雪对照",&["lu79_a","lu79_b","lu79_c"]),
                                    ("共享风场",&["snow78","ear78","sync78","wave78","shed78"][..]),
                                    ("风竹对照",&["zhu78_a","zhu78_b","zhu78_c"]),
                                    ("柔性动画",&["reed77","sprig77","bend77","trio77","drift77"][..]),
                                    ("风柳对照",&["liu77_a","liu77_b","liu77_c"]),
                                    ("分段保真",&["willow","twig76","slow76","turn76","lend76"][..]),
                                    ("点睛分段",&["liu_a","liu_b","liu_c"]),
                                    ("关键轮廓",&["kite75","silk75","line75","pair75","blank75"]),
                                    ("点睛守形",&["fin_a","fin_b","fin_c"]),
                                    ("屏幕补笔",&["yue74","yi74","line74","dash74","share74"]),
                                    ("点睛补笔",&["fish_a","fish_b","fish_c"]),
                                    ("轮廓保真",&["hui73","hua73","thin73","tip73","loan73"]),
                                    ("点睛衡锋",&["edge_a","edge_b","edge_c"]),
                                    ("发射节奏",&["yan72","lue72","dash72","flick72","pace72"]),
                                    ("点睛节奏",&["swift_a","swift_b","swift_c"]),
                                    ("时域采样",&["xing71","lv71","join71","gap71","edge71"]),
                                    ("幽兰对照",&["lan_a","lan_b","lan_c"]),
                                    ("点睛快转",&["dian_c","rush_b","rush_c"]),
                                    ("书写练习",&["line70","press70","light70"]),
                                    ("点睛对照",&["dian_a","dian_b","dian_c"]),
                                    ("墨境",&["lan70","ye70","dian69","bai69","koi68","solo68"]),
                                    ("局部笔触",&["red69","tri69","mist69"]),
                                    ("游鱼对照",&["koi_a","koi_b","koi_c"]),
                                    ("视觉寿命练习",&["ember68","trace68","cross68"]),
                                    ("逐流对照",&["flow_a","flow_b","flow_c","moon69"]),
                                    ("逐流与借道",&["flow67","pass67"]),
                                    ("流灯对照",&["deng_a","deng_b","deng_c"]),
                                    ("运动练习",&["line67","queue67","meet67"]),
                                    ("流灯与双灯",&["deng66","dual66"]),
                                    ("并蒂对照",&["bin_a","bin_b","bin_c"]),
                                    ("空间练习",&["bank66","ring66","depth66"]),
                                    ("并蒂与双生",&["bin65","duo65"]),
                                    ("花时对照",&["hua_a","hua_b","hua_c"]),
                                    ("编排练习",&["late65","pair65","space65"]),
                                    ("花时与初绽",&["hua64","chu64"]),
                                    ("生莲对照",&["lot_a","lot_b","lot_c"]),
                                    ("片段练习",&["ripple6","star64","petal64"]),
                                    ("生莲与一瓣",&["slian","yiban"]),
                                    ("一倾对照",&["pour_a","pour_b","pour_c"]),
                                    ("图案练习",&["ring63","mark63","silk63"]),
                                    ("听竹与一倾",&["tingzhu","yiqing"]),
                                    ("水珠滑落对照",&["slip_a","slip_b","slip_c"]),
                                    ("交互面练习",&["edge62","spin62","flow62"]),
                                    ("檐雨与余滴",&["yanyu","yudi"]),
                                    ("雨落池塘对照",&["pond_a","pond_b","pond_c"]),
                                    ("碰撞练习",&["wall61","slip61","leaf61"]),
                                    ("点波与一滴",&["dianbo","yidi"]),
                                    ("衔月对照",&["xy_a","xy_b","xy_c"]),
                                    ("接触练习",&["spark60","rain60","veil60"]),
                                    ("衔月与月白",&["xianyue","yuebai","mingzhu","lamp59"]),
                                ];
                                // The welcome cards have wide touch spacing. Give the
                                // scrollable menu its own compact vertical rhythm.
                                ui.spacing_mut().item_spacing.y = 2.;
                                ui.spacing_mut().button_padding.y = 2.;
                                ui.spacing_mut().interact_size.y = 23.;
                                let h = (ui.ctx().content_rect().height() - 96.).clamp(140., 620.);
                                ScrollArea::vertical().max_height(h).show(ui,|ui|{
                                    for (group,ids) in groups {
                                        let submenu=ui.menu_button(group,|ui|{
                                            for &id in ids {
                                                if let Some(&(_,title,_))=BUILTINS.iter().find(|entry|entry.0==id)
                                                    && assembly::hit(ui.button(title),title) {
                                                    pattern=Some(id);
                                                    ui.close();
                                                }
                                            }
                                        });
                                        assembly::hit(submenu.response,group);
                                    }
                                });
                            });
                            assembly::hit(menu.response,"更多习作…");
                        });
                        for links in [
                            [("swal91","墨境 · 双燕"),("pass91","擦肩"),("yield91","让行")],
                            [("flock90","墨境 · 归雁"),("solo90","孤鸿"),("boat90","行舟")],
                            [("bloom89","墨境 · 花潮"),("bud89","初蕾"),("light89","逐灯")],
                            [("puff88","墨境 · 蒲风"),("tuft88","一絮"),("ink88","一源三色")],
                            [("hall87","墨境 · 风过长廊"),("gust87","一阵风"),("air87","呼吸微光")],
                            [("bell86","墨境 · 风铃"),("tone86","一声"),("drive86","一参多用")],
                            [("rain85","墨境 · 听雨"),("drop85","一响"),("chime85","一触多响")],
                            [("pearl84","墨境 · 跳珠"),("skip84","三涟"),("tip84","尾尖")],
                            [("skiff83","墨境 · 蜓戏"),("dip83","轻点"),("join83","同飞")],
                            [("ferry82","墨境 · 渡萤"),("mote82","一萤"),("glow82","借光")],
                            [("lamp81","墨境 · 枫灯"),("wick81","一盏"),("pool81","灯下")],
                            [("maple80","墨境 · 染秋"),("red80","初红"),("link80","一色多笔")],
                            [("frost79","墨境 · 霜菊"),("petal79","一瓣"),("pin79","锁点调锋")],
                            [("snow78","墨境 · 芦雪"),("ear78","一穗"),("sync78","同起同落")],
                            [("reed77","墨境 · 风竹"),("sprig77","一枝"),("bend77","定根弯梢")],
                            [("willow","墨境 · 风柳"),("twig76","柳梢"),("slow76","徐行")],
                        ] {
                            ui.horizontal_wrapped(|ui|{
                                for (id,name) in links {
                                    if assembly::hit(ui.link(name),name){pattern=Some(id);}
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui|{
                            if assembly::hit(ui.link("折扇 · 游金"),"折扇 · 游金"){pattern=Some("fan");}
                            if assembly::hit(ui.link("灯河 · 长明"),"灯河 · 长明"){pattern=Some("ever");}
                            if assembly::hit(ui.link("灯河 · 星绽"),"灯河 · 星绽"){pattern=Some("aster");}
                        });
                        ui.horizontal_wrapped(|ui|{
                            if assembly::hit(ui.link("灯河 · 星落"),"灯河 · 星落"){pattern=Some("meteor");}
                            if assembly::hit(ui.link("灯河 · 星冕"),"灯河 · 星冕"){pattern=Some("crown");}
                            if assembly::hit(ui.link("灯河 · 合星"),"灯河 · 合星"){pattern=Some("tempo");}
                            ui.menu_button("曲面作品",|ui|{
                                for (id,name) in [("vesper","灯河 · 余芒"),("zephyr","花信 · 风种"),("six","灯河 · 六芒"),("gleam","花信 · 凝光"),("bow","灯河 · 月弦"),("pearl","花信 · 露华"),("lune","灯河 · 月弧"),("dew","花信 · 凝露"),("line","灯河 · 一线"),("even","引星 · 等距版"),("chime","归萤 · 同步版"),("river","灯河 · 引星"),("reed","灯河 · 疏星"),("drift","灯河 · 直升"),("home","花信 · 归萤"),("firefly","花信 · 流萤"),("gilt","折扇 · 飞金"),("ember","花信 · 萤火"),("stars","蝶梦 · 星屑"),("fleck","折扇 · 疏金"),("scales","蝶梦 · 鳞光"),("silk","折扇 · 素金"),("halo","蝶梦 · 回环"),("glow","蝶梦 · 流光"),("glint","蝶梦 · 微光"),("pollen","花信 · 朝露"),("wing","蝶梦 · 振羽"),("airwing","蝶梦 · 轻羽"),("flora","花信 · 重绽"),("petal","花信 · 一瓣春风"),("petal_s","花信 · 留白")]{
                                    if ui.button(name).clicked(){pattern=Some(id);ui.close();}
                                }
                            });
                        });
                        ui.horizontal_wrapped(|ui|{
                            if assembly::hit(ui.link("灯河 · 游鳞"),"灯河 · 游鳞"){pattern=Some("shoal");}
                            if ui.link("穿隙 · 连续碰撞").clicked(){self.shelf_tab=20;}
                            ui.separator();


                            ui.menu_button("往期示例", |ui| {
                                for (i,n) in ["追猎","流矢","连锁","霜印","破阵","淬锋","掠影","藏锋","合击 · 联合编排","乱战 · 自由施法","试剑 · 技能工作台","交刃 · 角色战场","避锋 · 空间交互","示界 · 预警联动"].iter().enumerate().rev(){
                                    if ui.button(*n).clicked(){ self.shelf_tab=6+i; ui.close(); }
                                }
                            });
                        });
                        ui.horizontal_wrapped(|ui|{
                            if ui.link("完整效果编辑器").clicked(){self.action(Action::Editor);}
                            ui.separator();
                            if ui.link(if self.project.is_some(){"新建工程场景"}else{"空白多轨场景"}).clicked(){begin=Some(false);}
                        });
                        if let Some(e)=&self.error{ui.colored_label(Color32::LIGHT_RED,e);}
                        if !self.note.is_empty(){ui.colored_label(DIM,&self.note);}
                        crate::studio::recovery::button(ui);
                        if !self.recent.is_empty(){
                            ui.add_space(12.);ui.colored_label(DIM,"最近保存");
                            for file in &self.recent{
                                let dir=file.parent().unwrap().file_name().unwrap_or_default().to_string_lossy();
                                let kind=if file.to_string_lossy().ends_with(".trial.json"){"技能组"}else if file.to_string_lossy().ends_with(".melee.json"){"实战"}else if file.to_string_lossy().ends_with(".accord.json"){"联合"}else if file.to_string_lossy().ends_with(".skill.json"){"技能"}else if file.to_string_lossy().ends_with(".flight.json"){"飞行物"}else if file.to_string_lossy().ends_with(".practice.json"){"作品"}else if file.to_string_lossy().ends_with(".battle.json"){"战斗"}else{"场景"};
                                if ui.link(format!("{kind}   ·   {dir}")).on_hover_text(file.display().to_string()).clicked(){path=Some(file.clone());}
                            }
                        }
                    });
                });
                ui.add_space(gap);
                ui.allocate_ui_with_layout(vec2(total,h-top),Layout::top_down(Align::Min),|ui|{
                    ui.spacing_mut().item_spacing=vec2(8.,9.);
                    ScrollArea::vertical().id_salt(("shelf",self.shelf_tab)).auto_shrink([false,false]).show(ui,|ui|{
                    if self.shelf_tab==1||self.project.is_some()&&self.shelf_tab==0{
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
                        if accent(ui,"新建技能组   /   素材浏览器"){loadout=Some(trial::blank(Some(p)));}
                        for id in &p.trials{
                            if ui.button(format!("技能工作台   {id}")).clicked(){path=Some(p.root.join(format!("content/mcfx-trials/{id}.trial.json")));}
                        }
                        if ui.button("新建工程技能").clicked(){skill_doc=Some(mcfx::skill::Skill::empty());}
                        for id in &p.skills{
                            if ui.button(format!("技能时间轴    {id}")).clicked(){path=Some(p.root.join(format!("content/mcfx-skills/{id}.skill.json")));}
                        }
                        for id in &p.flights{
                            if ui.button(format!("飞行作品    {id}")).clicked(){path=Some(p.root.join(format!("content/mcfx-flights/{id}.flight.json")));}
                        }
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

                    }else if self.shelf_tab==0{
                        ui.colored_label(DIM,"第一次使用    /    从一个落点开始");
                        ui.add_space(4.);
                        let (rect,res)=ui.allocate_exact_size(vec2(ui.available_width(),(h*0.44).clamp(180.,302.)),Sense::click());
                        let p=ui.painter_at(rect);
                        p.rect_filled(rect,9.,Color32::from_rgb(15,25,37));
                        let c=rect.center();
                        let a=(rect.width()*0.36).min(rect.height()*0.65);
                        for i in -8..=8{
                            let x=c.x+i as f32*a/2.5;
                            let y=c.y+i as f32*a/5.;
                            p.vline(x,rect.y_range(),(1.,Color32::from_rgb(30,50,68)));
                            p.hline(rect.x_range(),y,(1.,Color32::from_rgb(30,50,68)));
                        }
                        for i in 0..32{
                            let theta=i as f32*std::f32::consts::TAU/32.;
                            let offset=vec2(a*theta.cos(),a*0.5*theta.sin());
                            for j in 1..=5{
                                p.circle_filled(c+offset,j as f32*2.2,Color32::from_rgba_unmultiplied(252,148,45,11));
                            }
                            p.rect_filled(Rect::from_center_size(c+offset,Vec2::splat(5.)),1.,AMBER);
                        }
                        for d in [vec2(10.,0.),vec2(0.,10.)]{p.line_segment([c-d,c+d],(2.,MINT));}
                        if res.on_hover_text("跟做 · 落点").clicked(){starter=Some((0,true));}
                        ui.horizontal(|ui|{
                            ui.label(RichText::new("落点").size(21.).strong());
                            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                                if accent(ui,"开始跟做   ›"){starter=Some((0,true));}
                            });
                        });
                        ui.colored_label(DIM,"画出预警圈，设定命中时刻，检查多人战斗中的漏发。");
                    }else{
                        ui.label(RichText::new("示例与教程").size(21.).strong());
                        ui.horizontal_wrapped(|ui|{for (i,name) in ["实战基础","图案与动画","多轨编排","性能测试","追猎","流矢","连锁","霜印","破阵","淬锋","掠影","藏锋","合击","乱战","试剑","交刃","避锋","示界","穿隙"].iter().enumerate(){
                            if desk::tab(ui,name,self.shelf_tab==i+2,false){self.shelf_tab=i+2;}
                        }});
                        ui.add_space(5.);
                        match self.shelf_tab{
                            20=>{
                                use mcfx::{trial::{Trial,slip::SCENARIOS},accord::Policy};
                                ui.strong("实战基础特效合集 XVI   ·   穿隙");
                                ui.label("先试高速横穿。在「战场 › 碰撞」逐刻查看箭体与移动目标的交点。");
                                egui::Grid::new("slip-demos").striped(true).spacing(vec2(10.,8.)).show(ui,|ui|{
                                    for (i,label) in SCENARIOS.iter().enumerate(){
                                        ui.label(*label);
                                        for (m,title) in Policy::ALL.into_iter().zip(["独立原始","顺序共享","公平调度"]){
                                            if ui.button(title).clicked(){loadout=Some(Trial::slip(i,m));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                ui.horizontal_wrapped(|ui|{
                                    if ui.button("凝霜 · 源技能").clicked(){loadout=Some(Trial::slip_reference(false));}
                                    if ui.button("凝霜 · 战场").clicked(){loadout=Some(Trial::slip_reference(true));}
                                });
                                ui.colored_label(DIM,"试着改变拖尾间距，或把目标关键帧改成保持，观察两者对命中的影响。");
                            }
                            19=>{
                                use mcfx::{trial::{Trial,bounds::SCENARIOS},accord::Policy};
                                ui.strong("实战基础特效合集 XV   ·   示界");
                                ui.label("先试追踪锁圈。拖动视口中的白色控制点，再跳到锁定或结算时刻。");
                                egui::Grid::new("bounds-demos").striped(true).spacing(vec2(10.,8.)).show(ui,|ui|{
                                    for (i,label) in SCENARIOS.iter().enumerate(){
                                        ui.label(*label);
                                        for (m,title) in Policy::ALL.into_iter().zip(["独立原始","顺序共享","公平调度"]){
                                            if ui.button(title).clicked(){loadout=Some(Trial::bounds(i,m));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                ui.horizontal_wrapped(|ui|{
                                    if ui.button("凝霜 · 源技能").clicked(){loadout=Some(Trial::bounds_reference(false));}
                                    if ui.button("凝霜 · 战场").clicked(){loadout=Some(Trial::bounds_reference(true));}
                                });
                                ui.colored_label(DIM,"战场 › 预警可生成边界，打开视觉一致性检查查看遮挡与保底。");
                            }
                            18=>{
                                use mcfx::{trial::{Trial,evade::SCENARIOS},accord::Policy};
                                ui.strong("实战基础特效合集 XIV   ·   避锋");
                                ui.label("先试错身。拖动走位菱形调整转身时机，切换到调试查看命中。");
                                egui::Grid::new("evade-demos").striped(true).spacing(vec2(10.,8.)).show(ui,|ui|{
                                    for (i,label) in SCENARIOS.iter().enumerate(){
                                        ui.label(*label);
                                        for (m,title) in Policy::ALL.into_iter().zip(["独立原始","顺序共享","公平调度"]){
                                            if ui.button(title).clicked(){loadout=Some(Trial::evade(i,m));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                ui.horizontal_wrapped(|ui|{
                                    if ui.button("凝霜 · 源技能").clicked(){loadout=Some(Trial::evade_reference(false));}
                                    if ui.button("凝霜 · 战场").clicked(){loadout=Some(Trial::evade_reference(true));}
                                });
                                ui.colored_label(DIM,"真实场地导入在角色战场的「场地」页。");
                            }
                            17=>{
                                use mcfx::{trial::{Trial,clash::SCENARIOS},accord::Policy};
                                ui.strong("实战基础特效合集 XIII   ·   交刃");
                                ui.label("建议先试碎冰。左键选角色，右键锁定，按数字键施法。把碎冰拖到霜印之前，观察失败原因。");
                                egui::Grid::new("clash-demos").striped(true).spacing(vec2(10.,8.)).show(ui,|ui|{
                                    for (i,label) in SCENARIOS.iter().enumerate(){
                                        ui.label(*label);
                                        for (m,title) in Policy::ALL.into_iter().zip(["独立原始","顺序共享","公平调度"]){
                                            if ui.button(title).clicked(){loadout=Some(Trial::clash(i,m));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                ui.horizontal_wrapped(|ui|{
                                    if accent(ui,"新建共享战场"){let mut d=trial::blank(self.project.as_ref());d.casts.clear();d.field=Some(Default::default());d.label="我的战场".into();loadout=Some(d);}
                                    if ui.button("凝霜 · 源技能对照").clicked(){loadout=Some(Trial::frost_control());}
                                });
                                ui.colored_label(DIM,"将 .skill.json 拖入战场即可装备完整技能。把 .replay.json 拖回首页可以复盘。");
                            }
                            16=>{
                                use mcfx::{trial::{Trial,demo::CASES},accord::Policy};
                                ui.strong("实战基础特效合集 XII   ·   试剑");
                                ui.label("选一组示例，拖动施法点，在右侧配置触发器。双击技能可进入时间轴。");
                                egui::Grid::new("trial-demos").striped(true).spacing(vec2(10.,8.)).show(ui,|ui|{
                                    for (i,label) in CASES.iter().enumerate(){
                                        ui.label(*label);
                                        for (m,title) in Policy::ALL.into_iter().zip(["独立原始","顺序共享","公平调度"]){
                                            if ui.button(title).clicked(){loadout=Some(Trial::demo(i,m));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                if accent(ui,"新建技能组"){loadout=Some(trial::blank(self.project.as_ref()));}
                                ui.colored_label(DIM,"打开数据包工程后可以直接跟随工程技能，也可以拖入 .skill.json 文件。");
                            }
                            15=>{
                                use mcfx::melee::{Melee,Policy,demo::{NAMES,VERSIONS}};
                                ui.strong("实战基础特效合集 Ⅺ   ·   乱战");
                                ui.colored_label(DIM,"先看碎冰，再试自由施法。右键选择目标，数字键释放技能。");
                                egui::Grid::new("melee").striped(true).spacing(vec2(10.,8.)).show(ui,|ui|{
                                    for (i,name) in NAMES.iter().enumerate(){
                                        ui.strong(*name);
                                        for (label,mode) in VERSIONS.iter().zip(Policy::ALL){
                                            if ui.button(*label).clicked(){fight=Some(Melee::demo(i,mode));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                ui.add_space(10.);
                                if accent(ui,"自由施法    /    新建录制"){let mut d=Melee::demo(2,Policy::Fair);d.id="arena".into();d.label="自由练习".into();d.commands=104;d.requests=132;d.length=240;d.actors[0].pos=[-1.5,0.];d.actors[1].pos=[1.5,0.];d.actors[2].pos=[0.,-4.];d.actions.clear(); fight=Some(d);}
                            }
                            14=>{
                                use mcfx::accord::{Accord,Policy,demo::NAMES};
                                ui.strong("实战基础特效合集 Ⅹ   ·   合击");
                                ui.colored_label(DIM,"推荐先看围攻。拖动技能片段，观察每一刻的分配。");
                                egui::Grid::new("accord").striped(true).spacing(vec2(10.,8.)).show(ui,|ui|{
                                    for (i,name) in NAMES.iter().enumerate(){
                                        ui.strong(*name);
                                        for mode in Policy::ALL{
                                            if ui.button(mode.title()).clicked(){joint=Some(Accord::demo(i,mode));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                if ui.link("从单个技能开始编排").clicked(){let mut d=Accord::demo(0,Policy::Fair);d.id="joint".into();d.label="我的联合排练".into();d.cues.truncate(1);d.cues[0].locked=false; joint=Some(d);}
                            }
                            13=>{
                                ui.strong("实战基础特效合集 Ⅸ   ·   藏锋");
                                ui.colored_label(DIM,"选一版，进「画质优化」拖动曲线，对照同一刻的原图。");
                                egui::Grid::new("veil").striped(true).spacing(vec2(10.,6.)).show(ui,|ui|{
                                    for (i,name) in mcfx::skill::veil::NAMES.iter().enumerate(){
                                        ui.label(*name);
                                        for (v,label) in mcfx::skill::veil::VERSIONS.iter().enumerate(){
                                            if ui.button(*label).clicked(){skill_doc=Some(mcfx::skill::Skill::veil(i,v));}
                                        }
                                        ui.end_row();
                                    }
                                });
                                if ui.link("与掠影同源对照    /    四人六轮").clicked(){skill_doc=Some(mcfx::skill::veil::proof());}
                            }
                            12=>{
                                ui.strong("实战基础特效合集 Ⅷ   ·   掠影");
                                ui.colored_label(DIM,"先看横斩。拖到第 17 刻，按 F6 看粒子，选视觉轨换整套样式。");
                                ui.columns(2,|col|{
                                    for (i,name) in mcfx::skill::shade::NAMES.iter().enumerate(){
                                        if large(&mut col[i%2],name,i==4){skill_doc=Some(mcfx::skill::Skill::shade(i));}
                                    }
                                    if large(&mut col[1],"编辑横斩图案",false){pattern=Some("sharc");}
                                });
                                ui.colored_label(DIM,"直接造型 · 进入「形状」选轨迹层，拖动视口手柄。上挑的飘带带有控制点动画。");
                                ui.horizontal_wrapped(|ui|{for (i,key) in mcfx::skill::shade::PATTERNS.iter().enumerate().skip(1){
                                    if ui.link(format!("编辑{}",mcfx::skill::shade::NAMES[i])).clicked(){pattern=Some(*key);}
                                }});
                            }
                            11=>{
                                ui.strong("实战基础特效合集 Ⅶ   ·   淬锋");
                                ui.colored_label(DIM,"同一把剑，四种材质。播放到第 17 刻，按 F6 看清碎星与刃光。");
                                ui.columns(2,|col|{
                                    for (i,name) in mcfx::skill::temper::NAMES.iter().enumerate(){
                                        if large(&mut col[i%2],name,i==4){skill_doc=Some(mcfx::skill::Skill::temper(i));}
                                    }
                                    if large(&mut col[1],"编辑剑弧图案",false){pattern=Some("txarc");}
                                });
                                ui.colored_label(DIM,"选视觉轨道可换样式。在「编辑剑弧图案」中打开粒子库，试试自己的配色。");
                            }
                            10=>{
                                ui.strong("实战基础特效合集 Ⅵ   ·   破阵");
                                ui.colored_label(DIM,"从正面群击开始。紫色是训练目标，金色是本次受击。");
                                ui.columns(2,|col|{
                                    for (i,name) in mcfx::skill::breach::NAMES.iter().enumerate(){
                                        if large(&mut col[i%2],name,i==0){skill_doc=Some(mcfx::skill::Skill::breach(i));}
                                    }
                                    if large(&mut col[1],"空白技能",false){skill_doc=Some(mcfx::skill::Skill::empty());}
                                });
                                ui.colored_label(DIM,"在「目标」拖动路线，进「调试」选一路施法，用断点查看结果。");
                            }
                            9=>{
                                ui.strong("实战基础特效合集 V   ·   霜印");
                                ui.colored_label(DIM,"先看正常命中，再换移动目标。比较预警与破印跟随命中的时间。");
                                ui.columns(2,|col|{
                                    for (i,name) in mcfx::skill::demo::NAMES.iter().enumerate(){
                                        if large(&mut col[i%2],name,i==0){skill_doc=Some(mcfx::skill::Skill::frost(i));}
                                    }
                                    if large(&mut col[1],"空白技能",false){skill_doc=Some(mcfx::skill::Skill::empty());}
                                });
                                ui.colored_label(DIM,"从「素材」添加图案、场景或飞行物。拖动下方色条调整延时。");
                            }
                            8=>{
                                ui.strong("实战基础特效合集 IV   ·   连锁");
                                ui.colored_label(DIM,"先试「涟漪」，拖动下方色条，调整命中后的节奏。");
                                ui.columns(2,|col|{
                                    for (i,name) in ["寒矢  ·  冰环","裂火  ·  三向飞溅","跳雷  ·  连跳","回刃  ·  返回施法者","星种  ·  延迟开花","涟漪  ·  三重扩散"].into_iter().enumerate(){
                                        if large(&mut col[i%2],name,i==5){volley=Some(mcfx::flight::Flight::chain_demo(i));}
                                    }
                                    if large(&mut col[0],"六路合练",false){volley=Some(mcfx::flight::Flight::chain_group(6,false));}
                                    if large(&mut col[1],"八路耐久",false){volley=Some(mcfx::flight::Flight::chain_group(8,true));}
                                    if large(&mut col[0],"十六路限流",false){volley=Some(mcfx::flight::Flight::chain_group(16,true));}
                                });
                                ui.colored_label(DIM,"切到「测试」查看连锁预算和实机报告。");
                            }
                            7=>{
                                ui.strong("实战基础特效合集 III   ·   流矢");
                                ui.colored_label(DIM,"选一支箭，拖动靶心。试试在飞行途中放一面墙。");
                                ui.columns(2,|col|{
                                    for (i,name) in ["灵矢  ·  加速","追魂  ·  追踪","炎弹  ·  抛射","贯星  ·  穿透","回风  ·  折返","断光  ·  射线"].into_iter().enumerate(){
                                        if large(&mut col[i%2],name,i==1){volley=Some(mcfx::flight::Flight::preset(i));}
                                    }
                                    if large(&mut col[0],"六路合练",false){volley=Some(mcfx::flight::Flight::group(6,false));}
                                    if large(&mut col[1],"十六路耐久",false){volley=Some(mcfx::flight::Flight::group(16,true));}
                                });
                                ui.colored_label(DIM,"在「测试」查看每刻检测开销。在「发布」接入游戏中的实体。");
                            }
                            6=>{
                                ui.strong("实战基础特效合集 II   ·   追猎");
                                ui.colored_label(DIM,"先选技能，拖动两条路线试试能否躲开。");
                                ui.columns(2,|col|{
                                    for (i,name) in mcfx::practice::HUNT_NAMES.into_iter().enumerate(){
                                        if large(&mut col[i%2],name,i==1){pursuit=Some(i);}
                                    }
                                    if large(&mut col[1],"十实例合练",false){pursuit=Some(5);}
                                });
                                ui.colored_label(DIM,"实战接入在「发布」中。预演不会对实体造成伤害。");
                            }
                            2=>{
                                if large(ui,"跟做    ·    落点",true){starter=Some((0,true));}
                                ui.columns(2,|col|{
                                    for (i,name) in mcfx::practice::TITLES.into_iter().enumerate(){
                                        if large(&mut col[i%2],name,false){starter=Some((i,false));}
                                    }
                                    if large(&mut col[1],"七种混合并发",false){training=true;}
                                });
                                ui.colored_label(DIM,"实战基础特效合集    ·    打开任意效果，修改后另存。");
                            }
                            3=>{
                                if large(ui,"从零跟做    ·    光环",true){self.lesson=true;self.action(Action::Editor);}
                                ui.strong("水镜   /   视觉焦点与动态留白");
                                for &(id,name,_) in BUILTINS.iter().filter(|v|mirror_preview(v.0).is_some()) {
                                    if large(ui,name,false){pattern=Some(id);}
                                }
                                ui.separator();
                                for (id,name) in [("huifeng","云汀 · 回风"),("breeze","云汀 · 轻风"),("orbs","云海 · 环珠"),("orbs_a","云海 · 环珠 · 连珠原版"),("orbs_b","云海 · 环珠 · 引力"),("wind58","风吹余烬"),("leaf58","落叶回旋"),("pull58","灵气归心"),("yuyu","云汀 · 羽雨"),("shuyu","云汀 · 疏羽"),("beads","云海 · 连珠"),("beads_a","云海 · 连珠 · 吐珠原版"),("beads_b","云海 · 连珠 · 固定"),("pop57","白色爆破"),("ember57","篝火余烬"),("edge57","剑锋火星"),("luoyu","云汀 · 落羽"),("yiling","云汀 · 一翎"),("tuzhu","云海 · 吐珠"),("tuzhu_a","云海 · 吐珠 · 衔光"),("tuzhu_b","云海 · 吐珠 · 固定"),("liuyu","云汀 · 流羽"),("yihen","云汀 · 一痕"),("orb","云海 · 衔光"),("orb_a","云海 · 衔光 · 原版"),("orb_b","云海 · 衔光 · 固定"),("luan","云汀 · 青鸾"),("suling","云汀 · 素翎"),("whelp","云海 · 幼龙"),("whelp_a","云海 · 幼龙 · 基础"),("whelp_b","云海 · 幼龙 · 比例"),("crane","云汀 · 惊鸿"),("egret","云汀 · 一羽"),("glance","云海 · 回眸"),("glanceb","云海 · 回眸 · 姿态"),("coil","云海 · 盘龙"),("brush","云海 · 行墨"),("tide","灯河 · 洄游"),("tide_r","灯河 · 洄游 · 整移"),("dragon","云海 · 游龙"),("inkline","云海 · 一笔"),("carp","灯河 · 灵鲤"),("carp_n","灯河 · 灵鲤 · 骨架"),("jin","灯河 · 锦游"),("bai","灯河 · 白描"),("wake","花信 · 蝶醒"),("jin_p","灯河 · 锦游 · 外观"),("bai_p","灯河 · 白描 · 外观"),("wake_p","花信 · 蝶醒 · 外观"),("shoal","灯河 · 游鳞"),("koi","灯河 · 一尾"),("nectar","花信 · 逐香"),("starlet","灯河 · 星漪"),("eddy","灯河 · 微澜"),("aroma","花信 · 香痕"),("rain","灯河 · 星雨"),("twinkle","灯河 · 点星"),("scent","花信 · 留香"),("meteor","灯河 · 星落"),("vesper","灯河 · 余芒"),("zephyr","花信 · 风种"),("ever","灯河 · 长明"),("six","灯河 · 六芒"),("gleam","花信 · 凝光"),("aster","灯河 · 星绽"),("bow","灯河 · 月弦"),("pearl","花信 · 露华"),("crown","灯河 · 星冕"),("lune","灯河 · 月弧"),("dew","花信 · 凝露"),("tempo","灯河 · 合星"),("line","灯河 · 一线"),("even","引星 · 等距版"),("chime","归萤 · 同步版"),("river","灯河 · 引星"),("reed","灯河 · 疏星"),("drift","灯河 · 直升"),("home","花信 · 归萤"),("firefly","花信 · 流萤"),("ember","花信 · 萤火"),("stars","蝶梦 · 星屑"),("gilt","折扇 · 飞金"),("fleck","折扇 · 疏金"),("scales","蝶梦 · 鳞光"),("fan","折扇 · 游金"),("silk","折扇 · 素金"),("halo","蝶梦 · 回环"),("glow","蝶梦 · 流光"),("glint","蝶梦 · 微光"),("pollen","花信 · 朝露"),("wing","蝶梦 · 振羽"),("airwing","蝶梦 · 轻羽"),("flora","花信 · 重绽"),("petal","花信 · 一瓣春风"),("petal_s","花信 · 留白"),("bloom","绽放"),("glyph","符文"),("rise","升华"),("abyss","归墟"),("burst","白昼 · 星爆")]{
                                    if large(ui,name,false){pattern=Some(id);}
                                }
                            }
                            4=>{
                                if large(ui,"跟做示例    ·    天陨",true){begin=Some(true);}
                                for (i,name) in [(4,"万象 · 星律    /    Pattern 与自动化"),(5,"万象 · 星裁    /    交互式场景"),(3,"双星陨 · 共鸣    /    事件与分段画质")]{
                                    if large(ui,name,false){twins=Some(i);}
                                }
                                if ui.button("播放星裁").clicked(){preview=true;}
                            }
                            _=>{
                                for (i,name) in [(6,"万象 · 星劫    /    战斗模拟"),(7,"落点    /    单圈预警"),(0,"双星陨    /    原稿"),(1,"双星陨    /    错峰版"),(2,"双星陨    /    智能版")]{
                                    if large(ui,name,i==6){twins=Some(i);}
                                }
                            }
                        }
                    }
                    });
                });
            });
        });
        if let Some((kind, guide)) = starter {
            let result = self.starter(mcfx::practice::Recipe::preset(kind), guide);
            self.message(result);
        }
        if let Some(doc) = loadout {
            self.trial = self.message(trial::Editor::new(doc, self.project.clone(), &self.root));
        }
        if let Some(doc) = fight {
            self.fight = self.message(melee::Editor::new(doc, &self.root));
        }
        if let Some(doc) = joint {
            self.joint = self.message(accord::Editor::new(doc, self.project.clone(), &self.root));
        }
        if let Some(doc) = skill_doc {
            self.skill = self.message(skill::StudioSkill::new(
                doc,
                self.project.clone(),
                &self.root,
            ));
        }
        if let Some(doc) = volley {
            self.flight = self.message(flight::StudioFlight::new(doc, &self.root));
        }
        if let Some(k) = pursuit {
            if k == 5 {
                let result = mcfx::practice::hunt()
                    .and_then(|(doc, lib)| arena::Arena::new(doc, lib, &self.root));
                self.arena = self.message(result);
            } else {
                let result = self.starter(mcfx::practice::Recipe::hunt(k), false);
                self.message(result);
            }
        }
        if training {
            let result = mcfx::practice::training()
                .and_then(|(doc, lib)| arena::Arena::new(doc, lib, &self.root));
            self.arena = self.message(result);
        }
        if let Some(id) = pattern {
            let result = builtin(id);
            if let Some(src) = self.message(result) {
                self.project = None;
                let len = src.duration();
                let mut doc = Scene::empty(id);
                doc.duration_ticks = len;
                doc.clips.push(Clip::new(id, len));
                self.reset(doc, Library::from([(id.into(), src.into())]), Step::Time);
                if let Some(t) = mirror_preview(id) {
                    self.stop(t.min(len - 1));
                } else if matches!(
                    id,
                    "gilt"
                        | "fleck"
                        | "scales"
                        | "firefly"
                        | "ember"
                        | "stars"
                        | "home"
                        | "rain"
                        | "twinkle"
                        | "scent"
                        | "meteor"
                        | "vesper"
                        | "zephyr"
                        | "ever"
                        | "six"
                        | "gleam"
                        | "aster"
                        | "bow"
                        | "pearl"
                        | "crown"
                        | "lune"
                        | "dew"
                        | "tempo"
                        | "line"
                        | "chime"
                        | "even"
                        | "river"
                        | "reed"
                        | "drift"
                ) {
                    self.stop(
                        (if id == "rain" {
                            109
                        } else if id == "twinkle" {
                            111
                        } else if id == "scent" {
                            116
                        } else if id == "meteor" {
                            103
                        } else if id == "vesper" {
                            106
                        } else if id == "zephyr" {
                            168
                        } else if id == "ever" {
                            97
                        } else if id == "six" {
                            98
                        } else if id == "gleam" {
                            180
                        } else if id == "aster" {
                            90
                        } else if id == "pearl" {
                            183
                        } else if id == "crown" {
                            84
                        } else if matches!(
                            id,
                            "lune" | "tempo" | "even" | "line" | "river" | "reed" | "drift"
                        ) {
                            80
                        } else {
                            105
                        })
                        .min(len - 1),
                    );
                } else if matches!(id, "fan" | "silk" | "halo") {
                    self.stop((if id == "halo" { 80 } else { 76 }).min(len - 1));
                } else if matches!(id, "glow" | "glint" | "pollen") {
                    self.stop((if id == "pollen" { 105 } else { 72 }).min(len - 1));
                } else if matches!(id, "wing" | "airwing" | "flora") {
                    self.stop((if id == "flora" { 105 } else { 62 }).min(len - 1));
                } else if matches!(id, "petal" | "petal_s") {
                    self.stop(89.min(len - 1));
                }
                self.batch.edit_source = true;
            }
        }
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
                    if desk::brand(ui) {
                        action = Some(Action::Home);
                    }
                    ui.separator();
                    ui.add_sized(
                        [if compact { 96. } else { 154. }, 28.],
                        egui::Label::new(RichText::new(&self.doc.label).strong()).truncate(),
                    )
                    .on_hover_text(&self.doc.label);
                    ui.add_space((ui.available_width() / 2. - 255.).max(0.));
                    let current = match self.step {
                        Step::Pick => 0,
                        Step::Time | Step::Place => 1,
                        Step::Review => 2,
                        _ => 3,
                    };
                    for (i, label) in desk::TASKS.into_iter().enumerate() {
                        let r = ui.add_enabled_ui(i == 0 || ready, |ui| {
                            desk::tab(ui, label, i == current, true)
                        });
                        if r.inner {
                            self.move_to([Step::Pick, Step::Time, Step::Review, Step::Publish][i]);
                        }
                        r.response.on_disabled_hover_text("先添加一个效果");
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
                    match self.step {
                        Step::Time | Step::Place => {
                            for (step, title) in [(Step::Time, "排时间"), (Step::Place, "摆位置")]
                            {
                                if desk::tab(ui, title, self.step == step, false) {
                                    self.move_to(step);
                                }
                            }
                        }
                        Step::Review => {
                            if desk::tab(ui, "看负载", !self.observer.open, false) {
                                self.observer.open = false;
                            }
                            if desk::tab(ui, "并发模拟", false, false) {
                                let a = arena::Arena::from_flow(self);
                                if let Some(a) = self.message(a) {
                                    self.running = false;
                                    self.arena = Some(a);
                                }
                            }
                            if desk::tab(ui, "实机报告", self.observer.open, false) {
                                self.running = false;
                                self.observer.open = true;
                            }
                        }
                        Step::Pick => {
                            ui.colored_label(DIM, "选效果");
                            if ui.add_enabled(ready, Button::new("编辑源效果")).clicked() {
                                self.batch.edit_source = true;
                            }
                        }
                        _ => {
                            ui.colored_label(DIM, "游戏数据包");
                        }
                    }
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
                .map(|(id, name, _)| (id.to_string(), (*name).to_owned()))
                .collect();
            for (id, s) in &self.lib {
                if !list.iter().any(|(key, _)| key == id)
                    && !self.copies.iter().any(|copy| copy.id == *id)
                {
                    list.push((id.clone(), s.label.clone()));
                }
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
            self.scene_lights(ui);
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
