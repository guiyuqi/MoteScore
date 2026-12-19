//! Non-destructive instance rehearsal and editable authoring track.
use super::*;
use egui::{Button, DragValue, ScrollArea, TextEdit};
use mcfx::scene::runtime::*;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Trial {
    pub history: VecDeque<Cursor>,
    demo: Option<String>,
    pub(super) ended: bool,
    signals: VecDeque<String>,
    pub draft: Option<Draft>,
}
pub(super) struct Draft {
    rt: Runtime,
    gate: Option<Gate>,
    index: usize,
    tab: usize,
    error: String,
}

impl Flow {
    pub(super) fn verdict(&mut self) -> Result<()> {
        let doc = Scene::parse(VERDICT)?;
        let lib = doc.load(builtin)?;
        self.project = None;
        self.reset(doc, lib, Step::Time);
        self.launch(Some("normal".into()), 0);
        self.advance_trial(72);
        self.running = false;
        self.note =
            "星裁   ·   选择右侧演示，或手动蓄力后点「释放」「打断」。双击阶段进入设置。".into();
        Ok(())
    }
    pub(super) fn stage_mode(&self) -> bool {
        !self.doc.runtime.empty()
            && self.interval().is_none()
            && self.lab.solo.is_none()
            && !self.lab.compare
            && matches!(self.step, Step::Time | Step::Pick | Step::Place)
    }
    pub(super) fn reset_trial(&mut self) {
        if !self.stage.history.is_empty() {
            self.simulation = Simulation::default();
        }
        self.stage.history.clear();
        self.stage.demo = None;
        self.stage.signals.clear();
        self.stage.ended = false;
    }
    fn arrive(&mut self, mut c: Cursor) {
        let rt = &self.doc.runtime;
        let demo = rt
            .demos
            .iter()
            .find(|d| Some(&d.id) == self.stage.demo.as_ref());
        c.prepare(rt, demo);
        self.tick = c.pos;
        for hook in &rt.hooks {
            if hook.at(&self.doc) == Some(c.pos) {
                self.stage
                    .signals
                    .push_front(format!("{} t   ·   {}", c.elapsed, hook.id));
                self.stage.signals.truncate(6);
            }
        }
        self.stage.history.push_front(c);
        self.stage.history.truncate(161);
    }
    pub(super) fn launch(&mut self, demo: Option<String>, pos: u32) {
        self.batch.looping = false;
        self.reset_trial();
        self.simulation = Simulation::default();
        self.stage.demo = demo;
        let mut c = self.doc.runtime.cursor();
        c.pos = pos;
        self.arrive(c);
        self.running = true;
        self.clock = Instant::now();
    }
    pub(in crate::studio) fn advance_trial(&mut self, n: u32) {
        for _ in 0..n.min(MAX_TIME) {
            let Some(mut c) = self.stage.history.front().cloned() else {
                return;
            };
            c.advance(&self.doc);
            if c.pos >= self.doc.duration_ticks {
                self.running = false;
                self.stage.ended = true;
                break;
            }
            self.arrive(c);
        }
    }
    pub(super) fn jump(&mut self, t: u32) {
        self.batch.looping = false;
        if let Some(mut c) = self.stage.history.front().cloned()
            && !self.stage.ended
        {
            c.elapsed += 1;
            c.pos = t;
            self.stage.demo = None;
            self.arrive(c);
            self.running = true;
            self.clock = Instant::now();
        } else {
            self.launch(None, t);
        }
    }
    pub(super) fn live_buttons(&mut self, ui: &mut Ui) {
        if ui
            .button("手动启动")
            .on_hover_text("从头开始，循环阶段等待指令")
            .clicked()
        {
            self.launch(None, 0);
        }
        let rt = &self.doc.runtime;
        let limit = rt.start("release").unwrap_or(self.doc.duration_ticks);
        let enable = !self.stage.history.is_empty() && !self.stage.ended && self.tick < limit;
        for (name, title) in [("release", "释放"), ("interrupt", "打断")] {
            if let Some(t) = self.doc.runtime.start(name)
                && ui
                    .add_enabled(enable && self.tick < t, Button::new(title))
                    .clicked()
            {
                self.jump(t);
            }
        }
    }
    pub(super) fn configure(&mut self, tab: usize) {
        self.running = false;
        self.stage.draft = Some(Draft {
            rt: self.doc.runtime.clone(),
            gate: self
                .doc
                .clips
                .get(self.selected)
                .and_then(|c| c.when.clone()),
            index: self.selected,
            tab,
            error: String::new(),
        });
    }
    pub(super) fn stage_ui(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.horizontal(|ui| {
            ui.colored_label(MINT, "阶段与实例");
            if ui.button("编辑阶段与回调").clicked() {
                self.configure(0);
            }
        });
        if self.doc.runtime.empty() {
            ui.label("将播放头放到分界点，打开设置添加阶段。循环等待可用于蓄力、待机和持续施法。");
            return;
        }
        let rt = &self.doc.runtime;
        let current = rt
            .index(self.tick)
            .map(|i| rt.stages[i].label.as_str())
            .unwrap_or("时间轴");
        let clock = self
            .stage
            .history
            .front()
            .map_or("定位".into(), |c| format!("实播 {} t", c.elapsed));
        ui.colored_label(
            AMBER,
            format!(
                "{current}   /   主轨 {} t   ·   {clock} {}",
                self.tick,
                if self.stage.ended { "已结束" } else { "" }
            ),
        );
        let mut play = None;
        ui.horizontal_wrapped(|ui| {
            for d in &rt.demos {
                if ui
                    .selectable_label(self.stage.demo.as_ref() == Some(&d.id), &d.label)
                    .on_hover_text(format!("{} t 转入 {}", d.at, d.section))
                    .clicked()
                {
                    play = Some(d.id.clone());
                }
            }
        });
        if let Some(id) = play {
            self.launch(Some(id), 0);
        }
        ui.horizontal(|ui| self.live_buttons(ui));
        ui.horizontal_wrapped(|ui| {
            let mut go = None;
            for (i, s) in self.doc.runtime.stages.iter().enumerate() {
                if ui
                    .selectable_label(self.doc.runtime.index(self.tick) == Some(i), &s.label)
                    .on_hover_text("直接切换到此阶段，接管演示")
                    .clicked()
                {
                    go = Some(s.start);
                }
            }
            if let Some(t) = go {
                self.jump(t);
            }
        });
        section(ui, "实例参数    /    仅试听");
        for i in 0..self.doc.runtime.params.len() {
            let p = &self.doc.runtime.params[i];
            let mut value = self
                .stage
                .history
                .front()
                .map_or(p.default, |c| c.values[i]);
            let changed = ui
                .horizontal(|ui| {
                    ui.label(&p.label);
                    ui.spacing_mut().slider_width = 95.;
                    ui.add(egui::Slider::new(&mut value, p.min..=p.max))
                        .changed()
                })
                .inner;
            if changed {
                if self.stage.history.is_empty() {
                    self.launch(None, self.tick);
                    self.running = false;
                }
                self.stage.history.front_mut().unwrap().values[i] = value;
                self.simulation = Simulation::default();
            }
        }
        if ui.button("设置参数与当前片段条件").clicked() {
            self.configure(2);
        }
        section(ui, "回调记录    /    不执行游戏函数");
        if self.stage.signals.is_empty() {
            ui.label("试播时在这里查看触发顺序。");
        }
        for v in &self.stage.signals {
            ui.colored_label(MINT, v);
        }
        self.entry_ui(ui);
    }
    pub(super) fn entry_ui(&mut self, ui: &mut Ui) {
        if self.doc.runtime.empty() {
            return;
        }
        let rt = &mut self.doc.runtime;
        section(ui, "游戏接入    /    spawn 默认入口");
        egui::ComboBox::from_id_salt("spawn-default")
            .selected_text(rt.selected().map_or("手动控制", |d| d.label.as_str()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut rt.autoplay, None, "手动控制");
                for d in &rt.demos {
                    ui.selectable_value(&mut rt.autoplay, Some(d.id.clone()), &d.label);
                }
            });
        let prefix = self.project.as_ref().map_or_else(
            || format!("{}:", self.namespace),
            |p| format!("{}:mcfx/scenes/{}/", p.namespace, self.doc.id),
        );
        ui.label("先运行 manual，用返回的实例编号替换 1。");
        let mut items = vec![("手动启动".to_string(), "manual".to_string())];
        for k in ["release", "interrupt"] {
            if rt.start(k).is_some() {
                items.push((k.to_owned(), format!("{k} {{id:1}}")));
            }
        }
        for k in ["pause", "resume", "kill", "get/pos", "get/hits"] {
            items.push((k.to_owned(), format!("{k} {{id:1}}")));
        }
        for d in &rt.demos {
            items.push((d.label.clone(), format!("demo/{}", d.id)));
        }
        for p in &rt.params {
            items.push((
                p.label.clone(),
                format!("param/{} {{id:1,value:{}}}", p.id, p.default),
            ));
        }
        for s in &rt.stages {
            items.push((
                format!("跳至{}", s.label),
                format!("section/{} {{id:1}}", s.id),
            ));
        }
        ui.horizontal_wrapped(|ui| {
            for (title, cmd) in items {
                let command = format!("/function {prefix}{cmd}");
                if ui
                    .small_button(title)
                    .on_hover_text(format!("点按复制  {command}"))
                    .clicked()
                {
                    ui.ctx().copy_text(command.clone());
                    self.note = format!("已复制  {command}");
                }
            }
        });
    }
    pub(super) fn stage_track(&mut self, ui: &mut Ui, x0: f32, x1: f32, x: impl Fn(u32) -> f32) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
        if ui
            .place(
                Rect::from_min_size(r.min, vec2(138., 27.)),
                Button::new("阶段   /   回调"),
            )
            .clicked()
        {
            self.lab.panel = 4;
            self.configure(0);
        }
        let paint = ui.painter_at(Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom())));
        let rt = &self.doc.runtime;
        let mut seek = None;
        let mut edit = None;
        for (i, s) in rt.stages.iter().enumerate() {
            let end = rt.end(i, self.doc.duration_ticks);
            let a = x(s.start).max(x0);
            let b = x(end).min(x1) - 2.;
            if b <= a {
                continue;
            }
            let rect = Rect::from_min_max(pos2(a, r.top()), pos2(b, r.top() + 24.));
            let active = (s.start..end).contains(&self.tick);
            let color = if s.exit == Exit::Hold {
                AMBER
            } else if s.id == "interrupt" {
                hue(4)
            } else {
                MINT
            };
            paint.rect_filled(
                rect,
                3.,
                color.gamma_multiply(if active { 0.8 } else { 0.21 }),
            );
            let label = if s.exit == Exit::Hold {
                format!("{} · 循环", s.label)
            } else {
                s.label.clone()
            };
            paint.with_clip_rect(rect).text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(12.),
                if active { DEEP } else { PAPER },
            );
            let b = ui
                .interact(rect, ui.id().with(("stage", i)), Sense::click())
                .on_hover_text(format!("{}   {}–{} t   双击编辑", s.id, s.start, end));
            if b.clicked() {
                seek = Some(s.start);
            }
            if b.double_clicked() {
                edit = Some(0);
            }
        }
        let mut moved = None;
        for (i, s) in rt.stages.iter().enumerate().skip(1) {
            let px = x(s.start);
            if !(x0..=x1).contains(&px) {
                continue;
            }
            let grip = Rect::from_center_size(pos2(px, r.top() + 12.), vec2(9., 24.));
            let g = ui
                .interact(grip, ui.id().with(("stage-edge", i)), Sense::drag())
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                .on_hover_text("拖动修改分界，片段和回调保留原时刻");
            if g.hovered() || g.dragged() {
                paint.vline(px, grip.y_range(), (2., PAPER));
            }
            if g.dragged()
                && let Some(p) = g.interact_pointer_pos()
            {
                let at = ((p.x - x(0)) / (x(1) - x(0))).round().max(0.) as u32;
                moved = Some((
                    i,
                    at.clamp(
                        rt.stages[i - 1].start + 1,
                        rt.end(i, self.doc.duration_ticks) - 1,
                    ),
                ));
            }
        }
        let mut prev = x0 - 5.;
        let mut hooks = rt
            .hooks
            .iter()
            .enumerate()
            .filter_map(|(i, h)| Some((h.at(&self.doc)?, i, h)))
            .collect::<Vec<_>>();
        hooks.sort_by_key(|x| x.0);
        for (n, &(t, i, h)) in hooks.iter().enumerate() {
            let p = pos2(x(t), r.bottom() - 8.);
            if p.x < x0 || p.x > x1 {
                continue;
            }
            paint.circle_filled(p, 4., AMBER);
            let width = h.id.len() as f32 * 6. + 11.;
            let next = hooks.get(n + 1).map_or(x1, |&(t, _, _)| x(t).min(x1));
            let side = if p.x + width < next {
                1.
            } else if p.x - width > prev {
                -1.
            } else {
                0.
            };
            if side != 0. {
                paint.text(
                    p + vec2(side * 7., 0.),
                    if side > 0. {
                        Align2::LEFT_CENTER
                    } else {
                        Align2::RIGHT_CENTER
                    },
                    &h.id,
                    FontId::proportional(10.),
                    DIM,
                );
            }
            prev = p.x + side.max(0.) * width;
            let hit = ui
                .interact(
                    Rect::from_center_size(p, vec2(13., 13.)),
                    ui.id().with(("hook", i)),
                    Sense::click(),
                )
                .on_hover_text(format!("{} t   {}  {}", t, h.id, h.function));
            if hit.clicked() {
                seek = Some(t);
            }
            if hit.double_clicked() {
                edit = Some(1);
            }
        }
        if let Some((i, t)) = moved {
            self.doc.runtime.stages[i].start = t;
            self.note = format!(
                "{} 从 {t} t 开始  ·  片段和回调时刻不变",
                self.doc.runtime.stages[i].label
            );
        }
        paint.vline(x(self.tick), r.y_range(), (1.5, PAPER));
        if let Some(t) = seek {
            self.stop(t);
            self.lab.panel = 4;
        }
        if let Some(tab) = edit {
            self.configure(tab);
        }
    }
}

fn field(ui: &mut Ui, value: &mut String, w: f32) {
    ui.add(TextEdit::singleline(value).desired_width(w));
}
fn key(ui: &mut Ui, k: &mut String, choices: &[String]) {
    egui::ComboBox::from_id_salt(ui.next_auto_id())
        .selected_text(k.as_str())
        .width(105.)
        .show_ui(ui, |ui| {
            for c in choices {
                ui.selectable_value(k, c.clone(), c);
            }
        });
}
fn rows<T>(ui: &mut Ui, items: &mut Vec<T>, mut draw: impl FnMut(&mut Ui, usize, &mut T)) {
    let mut delete = None;
    for (i, item) in items.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                if ui.small_button("移除").clicked() {
                    delete = Some(i);
                }
                draw(ui, i, item);
            });
        });
    }
    if let Some(i) = delete {
        items.remove(i);
    }
}
impl Flow {
    pub(super) fn stage_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.stage.draft.take() else {
            return;
        };
        let mut ok = false;
        let mut cancel = false;
        let rt = &mut draft.rt;
        let now = self.tick;
        let end = self.doc.duration_ticks - 1;
        egui::Modal::new("stage-editor".into()).show(ctx,|ui|{
            ui.set_width((ctx.content_rect().width()-80.).clamp(530.,706.));
            ui.heading("交互式场景");
            ui.horizontal(|ui|{
                for (i,l) in ["阶段轨道","事件回调","参数与片段","演示指令"].iter().enumerate(){
                    ui.selectable_value(&mut draft.tab,i,*l);
                }
                ui.separator();
                ui.colored_label(AMBER,format!("播放头 {now} t"));
            });
            ui.separator();
            let params=rt.params.iter().map(|p|p.id.clone()).collect::<Vec<_>>();
            let stages=rt.stages.iter().map(|p|p.id.clone()).collect::<Vec<_>>();
            ScrollArea::vertical().max_height((ctx.content_rect().height()-246.).max(180.)).show(ui,|ui|{
                match draft.tab {
                    0=>{
                        ui.label("起点包含在阶段内，结束由下一个起点决定。ID 用小写字母、数字和下划线。");
                        ui.label("阶段名 release 和 interrupt 对应游戏里的释放和打断指令。");
                        ui.horizontal(|ui|{
                            if ui.button("在播放头分段").clicked(){
                                if rt.stages.is_empty(){rt.stages.push(Stage{id:"intro".into(),label:"开场".into(),start:0,exit:Exit::Next});}
                                if !rt.stages.iter().any(|s|s.start==now){
                                    rt.stages.push(Stage{id:format!("stage{now}"),label:"新阶段".into(),start:now,exit:Exit::Next});
                                    rt.stages.sort_by_key(|s|s.start);
                                }
                            }
                            if rt.stages.is_empty()&&end>=3&&ui.button("套用蓄力模板").clicked(){
                                for (i,(id,label,exit)) in [("intro","启阵",Exit::Next),("charge","蓄力",Exit::Hold),("release","释放",Exit::End),("interrupt","打断",Exit::End)].into_iter().enumerate(){
                                    rt.stages.push(Stage{id:id.into(),label:label.into(),start:i as u32*(end+1)/4,exit});
                                }
                            }
                        });
                        rows(ui,&mut rt.stages,|ui,i,s|{
                            ui.add_enabled(i!=0,DragValue::new(&mut s.start).range(0..=end).suffix(" t"));
                            field(ui,&mut s.id,110.);field(ui,&mut s.label,108.);
                            ui.selectable_value(&mut s.exit,Exit::Next,"继续");
                            ui.selectable_value(&mut s.exit,Exit::Hold,"循环等待");
                            ui.selectable_value(&mut s.exit,Exit::End,"结束");
                        });
                    }
                    1=>{
                        ui.label("回调由主轨时钟触发，循环经过时会再次执行。留空仅记录触发次数。");
                        ui.label("可填写已有数据包的函数 ID，如 boss:skill/impact。导出包不包含外部函数。");
                        if ui.button("在播放头添加回调").clicked(){rt.hooks.push(Hook{id:format!("event{now}"),tick:Some(now),cue:None,function:String::new()});}
                        rows(ui,&mut rt.hooks,|ui,_,h|{
                            field(ui,&mut h.id,85.);
                            egui::ComboBox::from_id_salt("hook-cue").selected_text(h.cue.as_deref().unwrap_or("固定时刻")).width(97.).show_ui(ui,|ui|{
                                ui.selectable_value(&mut h.cue,None,"固定时刻");
                                for c in &self.doc.cues{ui.selectable_value(&mut h.cue,Some(c.id.clone()),&c.label);}
                            });
                            if h.cue.is_some(){h.tick=None;}else{ui.add(DragValue::new(h.tick.get_or_insert(now)).range(0..=end).suffix(" t"));}
                            ui.add(TextEdit::singleline(&mut h.function).hint_text("可选  namespace:path").desired_width(218.));
                        });
                    }
                    2=>{
                        ui.label("每个实例独立保存的整数。用不同范围切换对应的片段。");
                        if ui.button("添加参数").clicked(){rt.params.push(Parameter{id:format!("level{}",rt.params.len()+1),label:"等级".into(),min:1,max:3,default:1});}
                        rows(ui,&mut rt.params,|ui,_,p|{
                            field(ui,&mut p.id,80.);field(ui,&mut p.label,82.);
                            for (label,v) in [("最小",&mut p.min),("最大",&mut p.max),("默认",&mut p.default)]{
                                ui.label(label);ui.add(DragValue::new(v).range(-1000000..=1000000));
                            }
                        });
                        if let Some(clip)=self.doc.clips.get(draft.index) {
                            ui.separator();
                            ui.strong(format!("当前片段 · {}   {}",clip.effect,clip.label));
                            ui.horizontal(|ui|{
                                if ui.selectable_label(draft.gate.is_none(),"始终可见").clicked(){draft.gate=None;}
                                if !params.is_empty()&&ui.selectable_label(draft.gate.is_some(),"按条件发射").clicked()&&let Some(p)=rt.params.first(){
                                    draft.gate=Some(Gate{param:p.id.clone(),min:p.default,max:p.max});
                                }
                                if let Some(g)=&mut draft.gate{
                                    key(ui,&mut g.param,&params);
                                    ui.add(DragValue::new(&mut g.min));ui.label("至");ui.add(DragValue::new(&mut g.max));
                                }
                            });
                        }
                    }
                    _=>{
                        ui.label("演示按实播时间自动设置参数，再在指定时刻切换一次阶段。手动跳转会接管演示。");
                        if ui.button("添加演示").clicked(){rt.demos.push(Demo{id:format!("demo{}",rt.demos.len()+1),label:"新演示".into(),at:now,section:stages.last().cloned().unwrap_or_default(),changes:vec![]});}
                        rows(ui,&mut rt.demos,|ui,_,d|{
                            ui.vertical(|ui|{
                                ui.horizontal(|ui|{
                                    field(ui,&mut d.id,78.);field(ui,&mut d.label,96.);
                                    ui.add(DragValue::new(&mut d.at).range(0..=MAX_TIME-1).suffix(" t"));
                                    ui.label("切换到");key(ui,&mut d.section,&stages);
                                    if let Some(p)=rt.params.first()&&ui.small_button("加参数").clicked(){
                                        d.changes.push(Change{param:p.id.clone(),tick:0,value:p.default});
                                    }
                                });
                                rows(ui,&mut d.changes,|ui,_,k|{
                                    ui.add(DragValue::new(&mut k.tick).range(0..=MAX_TIME-1).suffix(" t"));
                                    key(ui,&mut k.param,&params);ui.label("设为");ui.add(DragValue::new(&mut k.value));
                                });
                                ui.separator();
                            });
                        });
                        if rt.selected().is_none(){rt.autoplay=None;}
                    }
                }
            });
            ui.separator();
            if !draft.error.is_empty(){ui.colored_label(Color32::LIGHT_RED,&draft.error);}
            if self.doc.looping && !rt.empty(){ui.colored_label(AMBER,"应用后停用全场循环，改用阶段控制。");}
            ui.horizontal(|ui|{
                ok=accent(ui,"应用到主轨");
                cancel=ui.button("取消").clicked();
            });
        });
        if ok {
            let mut doc = self.doc.clone();
            rt.stages.sort_by_key(|s| s.start);
            if !rt.empty() {
                doc.looping = false;
            }
            doc.runtime = rt.clone();
            if let Some(c) = doc.clips.get_mut(draft.index) {
                c.when = draft.gate.clone();
            }
            match doc.validate(&self.lib).and_then(|_| doc.document_bytes()) {
                Ok(_) => {
                    let old = std::mem::replace(&mut self.doc, doc);
                    self.record(old, false);
                    self.lab.panel = 4;
                    self.note = "阶段设置已应用。可试播后保存或按 Ctrl+Z 撤销。".into();
                    return;
                }
                Err(e) => draft.error = format!("{e:#}"),
            }
        }
        if !cancel {
            self.stage.draft = Some(draft);
        }
    }
}
