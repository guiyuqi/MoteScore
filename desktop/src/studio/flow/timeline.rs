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
            self.stop(0);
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
            .exact_height(h)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(16, 24, 36))
                    .inner_margin(egui::Margin::symmetric(14, 6)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                ui.horizontal(|ui| {
                    let compact = ui.available_width() < 845.;
                    if compact {
                        ui.spacing_mut().button_padding.x = 6.;
                        ui.spacing_mut().item_spacing.x = 4.;
                        ui.spacing_mut().slider_width = 60.;
                    }
                    self.transport(ui);
                    ui.separator();
                    if review {
                        for (k, title) in ["命令", "请求", "存活", "上界"].iter().enumerate()
                        {
                            ui.selectable_value(&mut self.metric, k, *title);
                        }
                    } else if !compact {
                        ui.colored_label(
                            DIM,
                            if self.step == Step::Time {
                                "主轨    ·    拖动、裁剪、切分与接续"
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
                        .on_hover_text("缩放时间轴");
                        if !compact {
                            ui.label("缩放");
                        }
                    });
                });
                let dur = self.doc.duration_ticks;
                let visible = (dur as f32 / self.zoom).ceil().max(1.);
                if self.zoom > 1. {
                    ui.horizontal(|ui| {
                        ui.label("起点");
                        ui.spacing_mut().slider_width = ui.available_width() - 66.;
                        ui.add(
                            egui::Slider::new(&mut self.pan, 0.0..=(dur as f32 - visible).max(0.))
                                .integer(),
                        );
                    });
                }
                self.pan = self.pan.min((dur as f32 - visible).max(0.));
                let pan = self.pan;
                let left = ui.min_rect().left();
                let x0 = left + 162.;
                let x1 = ui.max_rect().right() - 14.;
                let unit = (x1 - x0) / visible;
                let x = |t: u32| x0 + (t as f32 - pan) * unit;
                let tick_at =
                    |p: f32| (((p - x0) / unit + pan).floor().max(0.) as u32).min(dur - 1);
                let (ruler, seek) = ui
                    .allocate_exact_size(vec2(ui.available_width(), 23.), Sense::click_and_drag());
                let font = FontId::proportional(12.);
                ui.painter().text(
                    ruler.left_center(),
                    Align2::LEFT_CENTER,
                    format!("{} 个片段", self.doc.clips.len()),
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
                if (seek.clicked() || seek.dragged())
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
                if review && let Some(m) = &self.mix {
                    let (r, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 69.),
                        Sense::click_and_drag(),
                    );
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
                let can_edit = self.step == Step::Time;
                egui::ScrollArea::vertical()
                    .id_salt("arranged-rows")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.;
                        let height = ((ui.available_height() - 5.) / 6. - 1.)
                            .clamp(18., if review { 24. } else { 28. });
                        for lane in patterns::lanes(&self.doc) {
                            let (row, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), height),
                                Sense::click_and_drag(),
                            );
                            if !ui.is_rect_visible(row) && !resp.dragged() {
                                continue;
                            }
                            let base =
                                Rect::from_min_max(pos2(x0, row.top()), pos2(x1, row.bottom()));
                            let paint = ui.painter_at(base);
                            let i = lane[0];
                            let c = &self.doc.clips[i];
                            let color = if c.enabled { hue(i) } else { DIM };
                            ui.painter().rect_filled(
                                row,
                                3,
                                if lane.contains(&self.selected) {
                                    Color32::from_rgb(39, 56, 75)
                                } else {
                                    BG
                                },
                            );
                            ui.painter_at(Rect::from_min_max(row.min, pos2(x0 - 4., row.bottom())))
                                .text(
                                    row.left_center() + vec2(7., 0.),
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
                            let first = lane[0];
                            for i in lane {
                                let c = &self.doc.clips[i];
                                let color = if c.enabled { hue(i) } else { DIM };
                                let bar = Rect::from_min_max(
                                    pos2(x(c.start), row.top() + 2.),
                                    pos2(x(c.end()), row.bottom() - 2.),
                                );
                                paint.rect_filled(
                                    bar,
                                    4,
                                    color.gamma_multiply(if c.enabled { 0.34 } else { 0.12 }),
                                );
                                paint.rect_stroke(
                                    bar,
                                    4,
                                    (if i == self.selected { 1.8 } else { 0.8 }, color),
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
                                if resp.drag_started()
                                    && can_edit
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
                                    self.selected = i;
                                    self.running = false;
                                    self.timeline_drag = Some(Drag {
                                        index: i,
                                        clip: c.clone(),
                                        origin: p.x,
                                        edge,
                                    });
                                }
                                if resp.clicked()
                                    && let Some(p) = resp.interact_pointer_pos()
                                    && (bar.contains(p) || (p.x < x0 && i == first))
                                {
                                    self.selected = i;
                                    if p.x >= x0 {
                                        self.stop(tick_at(p.x));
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
                                    && bar.expand(2.).contains(p)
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
                if let Some(id) = egui::DragAndDrop::payload::<String>(ctx)
                    && let Some(p) = ctx.pointer_interact_pos()
                    && p.x >= x0
                    && p.x <= x1
                    && p.y >= ruler.top()
                    && p.y <= ui.max_rect().bottom()
                {
                    let snap = self.lab.snap.max(1) as u32;
                    let at = ((tick_at(p.x) + snap / 2) / snap * snap).min(dur - 1);
                    let layer = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        "drop-target".into(),
                    ));
                    layer.vline(x(at), ruler.top()..=ui.max_rect().bottom(), (2., MINT));
                    layer.text(
                        pos2(x(at), ruler.top() - 4.),
                        Align2::CENTER_BOTTOM,
                        format!("{id}   {at} t"),
                        FontId::proportional(15.),
                        MINT,
                    );
                    if ctx.input(|i| i.pointer.any_released()) {
                        let _ = egui::DragAndDrop::take_payload::<String>(ctx);
                        self.stop(at);
                        let result = self.add(&id);
                        self.message(result);
                    }
                }
                if !ctx.input(|i| i.pointer.primary_down()) {
                    self.timeline_drag = None;
                }
            });
    }
}
