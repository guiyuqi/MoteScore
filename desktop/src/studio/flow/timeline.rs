use super::tracks::Track;
use super::*;
use mcfx::effect::LoadTick;
pub(super) struct Drag {
    index: usize,
    clip: Clip,
    origin: f32,
    edge: i8,
}
impl Drag {
    fn apply(&self, now: f32, unit: f32, len: u32, duration: u32) -> Clip {
        let d = ((now - self.origin) / unit).round() as i64;
        let src = &self.clip;
        let mut c = src.clone();
        match self.edge {
            -1 => {
                let d = d.clamp(
                    -i64::from(src.first.min(src.start)),
                    i64::from(src.length) - 1,
                );
                c.first = (i64::from(src.first) + d) as u32;
                c.length = (i64::from(src.length) - d) as u32;
                c.start = (i64::from(src.start) + d) as u32;
            }
            1 => {
                c.length = (i64::from(src.length) + d)
                    .clamp(1, i64::from((len - src.first).min(duration - src.start)))
                    as u32
            }
            _ => {
                c.start =
                    (i64::from(src.start) + d).clamp(0, i64::from(duration - src.span())) as u32
            }
        }
        if &c != src {
            c.window = None;
            let trim = c.first as i32 - src.first as i32;
            c.trim_keys(trim);
            if let Some(l) = &mut c.link {
                l.offset += trim;
            }
        }
        c
    }
}
fn metric(t: &LoadTick, k: usize) -> u64 {
    match k {
        1 => t.requested,
        2 => t.alive(),
        3 => t.upper(),
        _ => t.commands,
    }
}
impl Flow {
    pub(super) fn transport(&mut self, ui: &mut Ui) {
        if accent(ui, if self.running { "暂停" } else { "播放" }) {
            self.play();
        }
        if ui.button("重播").clicked() {
            self.stop(self.interval().map_or(0, |[a, _]| a));
            self.play();
        }
        let mut t = self.tick;
        if ui
            .add(
                egui::DragValue::new(&mut t)
                    .range(0..=self.doc.duration_ticks - 1)
                    .suffix(" t"),
            )
            .changed()
        {
            self.stop(t);
        }
        ui.colored_label(
            DIM,
            format!(
                "/ {} t     {:.2} s",
                self.doc.duration_ticks,
                self.tick as f64 / 20.
            ),
        );
    }
    pub(super) fn timeline(&mut self, ctx: &egui::Context) {
        let review = self.step == Step::Review;
        let h = (ctx.content_rect().height() * if review { 0.41 } else { 0.34 }).clamp(213., 340.);
        egui::TopBottomPanel::bottom("scene-schedule")
            .exact_height(if self.auto_open() {
                h + (ctx.content_rect().height() * 0.065).min(60.)
            } else {
                h
            })
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(16, 24, 36))
                    .inner_margin(egui::Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| self.draw_timeline(ui, review));
    }

    fn draw_timeline(&mut self, ui: &mut Ui, review: bool) {
        let ctx = &ui.ctx().clone();
        ui.spacing_mut().item_spacing.y = 3.;
        ui.horizontal(|ui| {
            let compact = ui.available_width() < 845.;
            if compact {
                ui.spacing_mut().button_padding.x = 6.;
                ui.spacing_mut().item_spacing.x = 4.;
                ui.spacing_mut().slider_width = 60.;
            }
            self.transport(ui);
            if matches!(self.step, Step::Time | Step::Pick | Step::Place) {
                self.range_button(ui);
            }
            ui.separator();
            if review {
                for (k, title) in ["命令", "请求", "存活", "上界"].iter().enumerate() {
                    ui.selectable_value(&mut self.metric, k, *title);
                }
            } else if self.listen.active() {
                if ui
                    .button(RichText::new("恢复全部").color(AMBER))
                    .on_hover_text("Esc 清除静音和独奏")
                    .clicked()
                {
                    self.reset_listening();
                }
                if !compact {
                    ui.colored_label(AMBER, self.listen.status());
                }
            } else if !compact {
                ui.colored_label(
                    DIM,
                    if self.step == Step::Time && self.lab.panel == 4 {
                        "点击阶段定位  ·  双击编辑"
                    } else if self.step == Step::Time {
                        "Shift 拖标尺循环   ·   空白处框选"
                    } else {
                        "场景时间轴    ·    点选轨道，点击标尺定位"
                    },
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("全览").clicked() {
                    self.zoom = 1.;
                    self.pan = 0.;
                }
                ui.add(
                    egui::Slider::new(&mut self.zoom, 1.0..=64.)
                        .logarithmic(true)
                        .show_value(false),
                )
                .on_hover_text("Ctrl + 滚轮在鼠标处缩放，Shift + 滚轮左右移动");
                if !compact {
                    ui.label("缩放");
                }
            });
        });
        let dur = self.doc.duration_ticks;
        let x0 = ui.min_rect().left() + 162.;
        let x1 = (ui.max_rect().right() - 14.).max(x0 + 1.);
        self.wheel(ui, x0, x1);
        let visible = (dur as f32 / self.zoom).max(1.);
        if self.zoom > 1. {
            ui.horizontal(|ui| {
                ui.label("起点");
                ui.spacing_mut().slider_width = ui.available_width() - 66.;
                ui.add(
                    egui::Slider::new(&mut self.pan, 0.0..=(dur as f32 - visible).max(0.))
                        .max_decimals(2),
                );
            });
        }
        self.pan = self.pan.min((dur as f32 - visible).max(0.));
        let pan = self.pan;
        let unit = (x1 - x0) / visible;
        let x = |t: u32| x0 + (t as f32 - pan) * unit;
        let tick_at = |p: f32| (((p - x0) / unit + pan).floor().max(0.) as u32).min(dur - 1);
        let (ruler, seek) =
            ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::click_and_drag());
        let font = FontId::proportional(12.);
        ui.painter().text(
            ruler.left_center(),
            Align2::LEFT_CENTER,
            if egui::DragAndDrop::payload::<String>(ctx).is_some() {
                "＋  拖到标尺新建轨道".into()
            } else {
                format!("{} 个片段", self.doc.clips.len())
            },
            font.clone(),
            DIM,
        );
        let step = [1, 2, 5, 10, 20, 40, 100, 200, 500, 1000, 2000, 5000, 10000]
            .into_iter()
            .find(|&s| s as f32 * unit >= 52.)
            .unwrap_or(10000);
        let ticks = ((pan as u32).div_ceil(step) * step..=dur)
            .step_by(step as usize)
            .take_while(|&t| x(t) <= x1);
        for t in ticks.clone() {
            ui.painter().text(
                pos2(x(t), ruler.center().y),
                Align2::CENTER_CENTER,
                format!("{t}"),
                font.clone(),
                DIM,
            );
        }
        for cue in &self.doc.cues {
            let px = x(cue.tick);
            if (x0..=x1).contains(&px) {
                let p = pos2(px, ruler.bottom() - 3.);
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![p + vec2(-5., -3.), p + vec2(5., -3.), p + vec2(0., 3.)],
                    if cue.window.is_some() { MINT } else { AMBER },
                    egui::Stroke::NONE,
                ));
                if let Some(h) = seek.hover_pos()
                    && (h.x - px).abs() < 6.
                {
                    seek.clone()
                        .on_hover_text(format!("{} · {} t", cue.label, cue.tick));
                }
            }
        }
        if matches!(self.step, Step::Time | Step::Pick | Step::Place) {
            seek.clone()
                .on_hover_text("Shift 拖动设置 A–B 循环，L 暂停循环，右键清除。");
            if seek.secondary_clicked() {
                self.batch.range = None;
                self.batch.looping = false;
            }
            if seek.drag_started() {
                self.batch.marking = ctx.input(|i| i.modifiers.shift);
            }
            if self.batch.marking
                && (seek.dragged() || seek.drag_stopped())
                && let Some(start) = ctx.input(|i| {
                    i.pointer
                        .press_origin()
                        .or_else(|| i.pointer.interact_pos())
                })
                && let Some(end) = seek.interact_pointer_pos()
                && seek.dragged()
            {
                let (a, b) = (tick_at(start.x), tick_at(end.x));
                self.batch.range = Some([a.min(b), a.max(b) + 1]);
                self.batch.looping = true;
                self.stop(a.min(b));
            }
            if seek.drag_stopped() {
                self.batch.marking = false;
            }
            if let Some([a, b]) = self.interval() {
                let left = x(a).max(x0);
                let right = x(b).min(x1);
                if right > left {
                    let band =
                        Rect::from_min_max(pos2(left, ruler.top()), pos2(right, ruler.bottom()));
                    ui.painter().rect_filled(band, 3, MINT.gamma_multiply(0.20));
                    ui.painter().hline(left..=right, ruler.top(), (2., MINT));
                }
            }
        }
        if !self.batch.marking
            && (seek.clicked() || seek.dragged())
            && let Some(p) = seek.interact_pointer_pos()
            && p.x >= x0
        {
            self.stop(tick_at(p.x));
        }
        let line = x(self.tick);
        let mark = |paint: &egui::Painter, r: Rect| {
            if (x0..=x1).contains(&line) {
                paint.line_segment(
                    [pos2(line, r.top()), pos2(line, r.bottom())],
                    (1.8, Color32::WHITE),
                );
            }
        };
        mark(ui.painter(), ruler);
        if self.step == Step::Time && !self.doc.runtime.empty() {
            self.stage_track(ui, x0, x1, x);
        }
        if review && let Some(m) = &self.mix {
            let (r, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 69.), Sense::click_and_drag());
            let label = ["粒子命令", "请求粒子", "预计存活", "存活上界"][self.metric];
            let n = if self.lab.tab == 0 {
                1
            } else {
                self.doc.budget.instances
            };
            let peak = |mix: &Mix| {
                mix.ticks
                    .iter()
                    .map(|t| metric(&t.copies(n), self.metric))
                    .max()
                    .unwrap_or(0)
            };
            let max = peak(m).max(self.suggestion.as_ref().map_or(0, peak)).max(1);
            let graph = Rect::from_min_max(pos2(x0, r.top()), pos2(x1, r.bottom()));
            let paint = ui.painter_at(graph);
            paint.rect_filled(graph, 3, DEEP);
            let draw = |mix: &Mix, col: Color32| {
                let size = (visible / (x1 - x0)).ceil().max(1.) as usize;
                let values = mix.ticks
                    [pan as usize..(pan as usize + visible as usize).min(dur as usize)]
                    .chunks(size);
                let line = values
                    .enumerate()
                    .map(|(i, v)| {
                        let n = v
                            .iter()
                            .map(|t| metric(&t.copies(n), self.metric))
                            .max()
                            .unwrap_or_default();
                        pos2(
                            x(pan as u32 + (i * size) as u32),
                            r.bottom() - 2. - n as f32 / max as f32 * (r.height() - 5.),
                        )
                    })
                    .collect::<Vec<_>>();
                if line.len() > 1 {
                    paint.add(egui::Shape::line(line, (1.75, col)));
                }
            };
            draw(m, AMBER);
            if let Some(s) = &self.suggestion {
                draw(s, MINT);
            }
            mark(&paint, r);
            ui.painter().text(
                r.left_top(),
                Align2::LEFT_TOP,
                format!(
                    "{label}    {}",
                    metric(&m.ticks[self.tick as usize].copies(n), self.metric)
                ),
                font.clone(),
                PAPER,
            );
            ui.painter().text(
                r.left_center(),
                Align2::LEFT_CENTER,
                format!("当前峰值    {}", peak(m)),
                font.clone(),
                AMBER,
            );
            if let Some(s) = &self.suggestion {
                ui.painter().text(
                    r.left_bottom(),
                    Align2::LEFT_BOTTOM,
                    format!("建议峰值    {}", peak(s)),
                    font.clone(),
                    MINT,
                );
            }
            if (response.clicked() || response.dragged())
                && let Some(p) = response.interact_pointer_pos()
                && p.x >= x0
            {
                self.stop(tick_at(p.x));
            }
        }
        if self.auto_open() {
            self.curve(ui, x0, x1, unit, pan);
        }
        let can_edit = matches!(self.step, Step::Pick | Step::Time);
        let lamps = can_edit || self.step == Step::Place;
        let drop_pos = ctx.pointer_interact_pos();
        let mut target = None;
        let mut toggle = None;
        let mut group = None;
        let mut boxes = Vec::new();
        let modifiers = ctx.input(|i| i.modifiers);
        let mut area = ui.available_rect_before_wrap();
        egui::ScrollArea::vertical()
            .id_salt("arranged-rows")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                area=area.intersect(ui.clip_rect());
                ui.spacing_mut().item_spacing.y = 1.;
                let height = ((ui.available_height() - 5.) / 6. - 1.)
                    .clamp(18., if review { 24. } else { 28. });
                for lane in patterns::lanes(&self.doc) {
                    let (row, resp) = ui.allocate_exact_size(
                        vec2(ui.available_width(), height),
                        Sense::click_and_drag(),
                    );
                    if self.lab.reveal_selection && lane.contains(&self.selected) {
                        if !ui.clip_rect().contains_rect(row){ui.scroll_to_rect(row,None);}
                        self.lab.reveal_selection=false;
                    }
                    if !ui.is_rect_visible(row) && !resp.dragged() {
                        continue;
                    }
                    let base =
                        Rect::from_min_max(pos2(x0, row.top()), pos2(x1, row.bottom()));
                    let paint = ui.painter_at(base);
                    let i = lane[0];
                    let track=Track::of(&self.doc,i);
                    let center=row.left_center()+vec2(12.,0.);
                    let lit=self.listen.audible(track);
                    let solo=self.listen.solo==Some(track);
                    let lamp=lamps && resp.hover_pos().is_some_and(|p|p.x<row.left()+24.);
                    if drop_pos.is_some_and(|p|ui.clip_rect().contains(p) && p.y>=row.top() && p.y<row.bottom()+1.){
                        target=Some((i,row));
                    }
                    let c = &self.doc.clips[i];
                    let color = if c.enabled && lit { hue(i) } else { DIM };
                    ui.painter().rect_filled(
                        row,
                        3,
                        if lane.contains(&self.selected) {
                            Color32::from_rgb(39, 56, 75)
                        } else {
                            BG
                        },
                    );
                    if lamps {
                        let col=if solo{AMBER}else if lit{MINT}else{Color32::from_rgb(58,71,87)};
                        if lamp || solo {ui.painter().circle_stroke(center,8.,(1.,if solo{AMBER}else{PAPER}));}
                        ui.painter().circle_filled(center,5.5,col);
                        if solo{ui.painter().circle_filled(center,2.,INK);}
                        if lamp{
                            resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("左键切换整轨静音，右键独奏或恢复，Esc 清除试听。不会改动导出。");
                            if resp.clicked()||resp.secondary_clicked(){toggle=Some((track,resp.secondary_clicked()));}
                        }
                    }
                    ui.painter_at(Rect::from_min_max(row.min, pos2(x0 - 4., row.bottom())))
                        .text(
                            row.left_center() + vec2(if lamps{26.}else{7.}, 0.),
                            Align2::LEFT_CENTER,
                            if c.lane != 0 {
                                format!("主轨 {:02}   ·   {} 段", c.lane, lane.len())
                            } else {
                                format!("{:02}   {}", i + 1, self.name(i))
                            },
                            FontId::proportional(13.),
                            color,
                        );
                    for t in ticks.clone() {
                        paint.vline(x(t), row.y_range(), (1., EDGE));
                    }
                    if resp.drag_started() && can_edit
                        && let Some(p)=ctx.input(|v|v.pointer.press_origin()) && p.x>=x0
                        && (modifiers.ctrl || modifiers.command || !lane.iter().any(|&j|{
                            let c=&self.doc.clips[j];(x(c.start)-3. ..=x(c.end())+3.).contains(&p.x)
                        })) {
                        self.batch.marquee=Some((p,if modifiers.ctrl||modifiers.command {self.selection()}else{Default::default()}));
                    }
                    if resp.clicked() && let Some(p)=resp.interact_pointer_pos() && p.x>=x0
                        && !lane.iter().any(|&j|{let clip=&self.doc.clips[j];(x(clip.start)..x(clip.end())).contains(&p.x)}){
                        self.stop(tick_at(p.x));
                    }
                    let first = lane[0];
                    for i in lane {
                        let c = &self.doc.clips[i];
                        let color = if c.enabled && lit { hue(i) } else { DIM };
                        let bar = Rect::from_min_max(
                            pos2(x(c.start), row.top() + 2.),
                            pos2(x(c.end()), row.bottom() - 2.),
                        );
                        paint.rect_filled(
                            bar,
                            4,
                            color.gamma_multiply(if c.enabled && lit { 0.34 } else { 0.12 }),
                        );
                        paint.rect_stroke(
                            bar,
                            4,
                            (if self.chosen(i) { 1.8 } else { 0.8 }, if self.chosen(i) && self.batch.ids.len()>1 {MINT} else {color}),
                            egui::StrokeKind::Inside,
                        );
                        for n in 1..c.repeats {
                            paint.vline(
                                x(c.start + n * c.length),
                                bar.y_range(),
                                (1., color),
                            );
                        }
                        if !c.quality_keys.is_empty() {
                            for n in 0..c.repeats {
                                let start = c.start + n * c.length;
                                for (k, key) in c.quality_keys.iter().enumerate() {
                                    let px = x(start + key.tick);
                                    let end = x(start
                                        + c.quality_keys
                                            .get(k + 1)
                                            .map_or(c.length, |next| next.tick));
                                    let col = match key.quality {
                                        Some(Quality::High) => MINT,
                                        Some(Quality::Balanced) => hue(1),
                                        Some(Quality::Economy) => AMBER,
                                        None => DIM,
                                    };
                                    paint.hline(px..=end, bar.bottom() - 2., (2., col));
                                    paint.vline(px, bar.y_range(), (1., col));
                                }
                            }
                        }
                        if bar.width() > 77. {
                            paint.with_clip_rect(paint.clip_rect().intersect(bar)).text(
                                pos2(bar.left().max(x0) + 9., bar.center().y),
                                Align2::LEFT_CENTER,
                                if c.lane != 0 {
                                    format!("{}  ·  {} t", c.effect, c.start)
                                } else {
                                    format!("{} – {} t", c.start, c.end())
                                },
                                font.clone(),
                                PAPER,
                            );
                        }
                        if review
                            && let Some(s) = &self.suggestion
                            && let Some(&new) = s.starts.get(i)
                            && new != c.start
                        {
                            paint.line_segment(
                                [
                                    pos2(x(new), bar.bottom()),
                                    pos2(x(new + c.span()), bar.bottom()),
                                ],
                                (3., MINT),
                            );
                        }
                        mark(&paint, row);
                        let clipped=bar.intersect(base);
                        if clipped.is_positive(){boxes.push((i,clipped));}
                        if resp.drag_started()
                            && can_edit && self.batch.marquee.is_none()
                            && let Some(p) = ctx.input(|v| v.pointer.press_origin())
                            && bar.expand(3.).contains(p)
                            && p.x >= x0
                        {
                            let edge = if c.repeats != 1 {
                                0
                            } else if (p.x - bar.left()).abs() <= 6. {
                                -1
                            } else if (p.x - bar.right()).abs() <= 6. {
                                1
                            } else {
                                0
                            };
                            if modifiers.alt || (edge==0 && self.chosen(i) && self.batch.ids.len()>1) {
                                group=Some((i,p.x,modifiers.alt));
                                continue;
                            }
                            let clip=c.clone();
                            self.select(i,Default::default());
                            self.running = false;
                            self.timeline_drag = Some(Drag {
                                index: i,
                                clip,
                                origin: p.x,
                                edge,
                            });
                        }
                        if resp.clicked() && !lamp
                            && let Some(p) = resp.interact_pointer_pos()
                            && (bar.contains(p) || (p.x < x0 && i == first))
                        {
                            self.select(i,modifiers);
                            if p.x >= x0 {
                                let now=ctx.input(|v|v.time);
                                let twice=self.batch.last_click.is_some_and(|(j,at,t)|j==i && at.distance(p)<=6. && now-t<0.4);
                                self.batch.last_click=modifiers.is_none().then_some((i,p,now));
                                if can_edit && twice && modifiers.is_none() {
                                    self.batch.last_click=None;
                                    self.batch.edit_source=true;
                                    self.running=false;
                                }else{
                                    self.stop(tick_at(p.x));
                                }
                            }
                        }
                        if resp.dragged()
                            && let Some(d) = &self.timeline_drag
                            && d.index == i
                            && let Some(p) = resp.interact_pointer_pos()
                        {
                            let len = self.lib[&d.clip.effect].duration();
                            let grid = self.lab.snap.max(1) as f32;
                            let anchor = if d.edge == 1 {
                                d.clip.end()
                            } else {
                                d.clip.start
                            } as f32;
                            let snapped =
                                ((anchor + (p.x - d.origin) / unit) / grid).round() * grid;
                            let next = d.apply(
                                d.origin + (snapped - anchor) * unit,
                                unit,
                                len,
                                dur,
                            );
                            if d.edge == 0
                                && let Some(link) = &next.link
                            {
                                let id = &link.cue;
                                let bounds = self
                                    .doc
                                    .cues
                                    .iter()
                                    .find(|q| &q.id == id)
                                    .and_then(|q| q.window)
                                    .or_else(|| self.doc.cue_bounds(id).ok());
                                if let Some([lo, hi]) = bounds {
                                    let tick = next
                                        .start
                                        .saturating_add_signed(-link.offset)
                                        .clamp(lo, hi);
                                    if let Err(e) = self.doc.move_cue(id, tick) {
                                        self.error = Some(e.to_string());
                                    }
                                }
                            } else {
                                self.doc.clips[i] = next;
                            }
                        }
                        if can_edit
                            && resp.hovered()
                            && let Some(p) = resp.hover_pos()
                            && p.x>=x0 && bar.expand(2.).contains(p)
                        {
                            ui.ctx().set_cursor_icon(
                                if (p.x - bar.left()).abs() < 6.
                                    || (p.x - bar.right()).abs() < 6.
                                {
                                    egui::CursorIcon::ResizeHorizontal
                                } else {
                                    egui::CursorIcon::Grab
                                },
                            );
                        }
                    }
                }
            });
        if let Some((i, x, copy)) = group {
            let result = self.begin_group(i, x, copy);
            self.message(result);
        }
        if let Some(p) = drop_pos {
            self.move_group(p, unit);
            if let Some((origin, mut ids)) = self.batch.marquee.clone() {
                let r = Rect::from_two_pos(origin, p).intersect(area);
                ui.painter().rect_filled(r, 2, MINT.gamma_multiply(0.17));
                ui.painter()
                    .rect_stroke(r, 2, (1., MINT), egui::StrokeKind::Inside);
                for (i, b) in boxes {
                    if r.intersects(b) {
                        ids.insert(i);
                    }
                }
                if let Some(i) = ids.first() {
                    self.selected = *i;
                    self.batch.ids = ids;
                    self.note = format!(
                        "已选 {} 段    Ctrl+D 接续    Alt 拖动复制    Delete 移除",
                        self.batch.ids.len()
                    );
                } else {
                    self.batch.ids.clear();
                }
            }
        }
        if let Some((track, right)) = toggle {
            self.lamp(track, right);
        }
        if can_edit
            && let Some(id) = egui::DragAndDrop::payload::<String>(ctx)
            && let Some(p) = drop_pos
            && ui.max_rect().contains(p)
            && p.y >= ruler.top()
            && p.x <= x1
            && (p.x >= x0 || target.is_some())
        {
            let area = Rect::from_min_max(pos2(x0, ruler.top()), pos2(x1, ui.max_rect().bottom()));
            self.drop_pattern(ctx, &id, target, p, area);
        }
        if can_edit
            && let Some(d) = &self.timeline_drag
            && d.edge == 0
            && let Some(p) = drop_pos
            && (x0..=x1).contains(&p.x)
            && let Some((to, row)) = target
            && Track::of(&self.doc, to) != Track::of(&self.doc, d.index)
        {
            ui.painter()
                .rect_stroke(row, 4, (1.5, MINT), egui::StrokeKind::Inside);
            if ctx.input(|i| i.pointer.primary_released()) {
                let from = d.index;
                let r = self.lane_for(to);
                if let Some(lane) = self.message(r) {
                    self.listen.promote(to, lane);
                    self.doc.clips[to].lane = lane;
                    self.doc.clips[from].lane = lane;
                    self.lab.reveal_selection = true;
                    self.note = format!("已移到主轨 {lane:02}。Ctrl+Z 撤销。");
                }
            }
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.timeline_drag = None;
            self.end_group();
        }
    }
}

impl Flow {
    fn wheel(&mut self, ui: &Ui, x0: f32, x1: f32) {
        if !ui.rect_contains_pointer(ui.max_rect()) || self.timeline_drag.is_some() {
            return;
        }
        let dur = self.doc.duration_ticks as f32;
        ui.input(|i| {
            let Some(pos) = i.pointer.hover_pos() else {
                return;
            };
            for e in &i.events {
                let egui::Event::MouseWheel {
                    delta,
                    modifiers,
                    unit,
                } = e
                else {
                    continue;
                };
                let span = (dur / self.zoom).max(1.);
                let step = match unit {
                    egui::MouseWheelUnit::Point => 1. / 45.,
                    egui::MouseWheelUnit::Line => 1.,
                    egui::MouseWheelUnit::Page => 3.,
                };
                if modifiers.ctrl || modifiers.command {
                    let ratio = ((pos.x - x0) / (x1 - x0)).clamp(0., 1.);
                    let anchor = self.pan + span * ratio;
                    self.zoom = (self.zoom * 1.28_f32.powf((delta.y * step).clamp(-4., 4.)))
                        .clamp(1., 64_f32.min(dur));
                    let next = (dur / self.zoom).max(1.);
                    self.pan = (anchor - next * ratio).clamp(0., (dur - next).max(0.));
                } else if modifiers.shift || delta.x != 0. {
                    self.pan = (self.pan - (delta.x + delta.y) * step * span / 8.)
                        .clamp(0., (dur - span).max(0.));
                }
            }
        });
    }

    fn drop_pattern(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        target: Option<(usize, Rect)>,
        pos: Pos2,
        area: Rect,
    ) {
        let Some(s) = self.lib.get(id) else {
            return;
        };
        let length = s.duration();
        let unit = area.width() / (self.doc.duration_ticks as f32 / self.zoom).max(1.);
        let x = |t: u32| area.left() + (t as f32 - self.pan) * unit;
        let raw = (((pos.x - area.left()) / unit + self.pan).floor().max(0.) as u32)
            .min(self.doc.duration_ticks - 1);
        let snap = self.lab.snap.max(1) as u32;
        let mut at = ((raw + snap / 2) / snap * snap).min(self.doc.duration_ticks);
        let mut kind = "新轨";
        if let Some((i, _)) = target {
            let key = Track::of(&self.doc, i);
            let members = self
                .doc
                .clips
                .iter()
                .enumerate()
                .filter_map(|(j, c)| (Track::of(&self.doc, j) == key).then_some(c));
            kind = "插入";
            if pos.x < area.left() {
                at = members.map(Clip::end).max().unwrap();
                kind = "接续";
            } else {
                if let Some(end) = members
                    .clone()
                    .map(Clip::end)
                    .filter(|&t| (x(t) - pos.x).abs() <= 7.)
                    .min_by_key(|&t| t.abs_diff(raw))
                {
                    at = end;
                    kind = "贴齐";
                }
                if members
                    .into_iter()
                    .any(|c| c.start < at + length && at < c.end())
                {
                    kind = "重叠分行";
                }
            }
        }
        let end = at + length;
        let color = if end > MAX_TIME {
            Color32::LIGHT_RED
        } else if kind == "重叠分行" {
            AMBER
        } else {
            MINT
        };
        let layer = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            "drop-target".into(),
        ));
        if let Some((_, row)) = target {
            layer.rect_filled(row, 3, color.gamma_multiply(0.16));
            let ghost = Rect::from_min_max(pos2(x(at), row.top()), pos2(x(end), row.bottom()))
                .intersect(area);
            if ghost.is_positive() {
                layer.rect_filled(ghost, 2, color.gamma_multiply(0.34));
                layer.rect_stroke(ghost, 2, (1.5, color), egui::StrokeKind::Inside);
            }
        }
        let px = x(at).clamp(area.left(), area.right());
        layer.vline(px, area.y_range(), (1.6, color));
        let info = format!(
            "{kind}   ·   {}   {at} – {end} t",
            s.label.chars().take(16).collect::<String>()
        );
        let galley = layer.layout_no_wrap(info, FontId::proportional(14.), color);
        let width = galley.size().x + 18.;
        let point = pos2(
            (px - width * 0.5).clamp(area.left(), (area.right() - width).max(area.left())),
            area.top() - 28.,
        );
        layer.rect_filled(Rect::from_min_size(point, vec2(width, 27.)), 4, DEEP);
        layer.galley(point + vec2(9., 5.), galley, color);
        if ctx.input(|i| i.pointer.primary_released()) {
            let _ = egui::DragAndDrop::take_payload::<String>(ctx);
            let result = self.insert_pattern(id, at, target.map(|(i, _)| i));
            if self.message(result).is_some() {
                self.stop(at);
                self.reveal(at);
            }
        }
    }
}
