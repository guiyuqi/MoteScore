use super::*;

fn color(a: &Cue) -> Color32 {
    match a {
        Cue::Projectile { .. } => hue(5),
        Cue::Visual { .. } => MINT,
        Cue::Warning(_) => Color32::from_rgb(255, 130, 61),
        Cue::Power { .. } => hue(3),
        Cue::Area { .. } | Cue::Zone(_) => AMBER,
        Cue::Callback { .. } => hue(4),
    }
}
impl StudioSkill {
    pub(super) fn timeline(&mut self, ui: &mut Ui) {
        let period = self.plan.period;
        let age = self.t % period;
        let base = self.t - age;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.playing { "暂停" } else { "播放" })
                .clicked()
            {
                self.playing = !self.playing;
                self.clock = Instant::now();
            }
            if ui.button("回到开头").clicked() {
                self.seek(0);
            }
            if ui
                .button(match self.speed {
                    50 => "1×",
                    100 => "0.5×",
                    _ => "0.25×",
                })
                .clicked()
            {
                self.speed = match self.speed {
                    50 => 100,
                    100 => 200,
                    _ => 50,
                };
                self.clock = Instant::now();
            }
            ui.label(
                RichText::new(format!("{age:03} / {period} t"))
                    .color(MINT)
                    .monospace(),
            );
            if self.doc.training.rounds > 1 {
                ui.label(format!("第 {} 轮", 1 + base / period));
            }
            ui.separator();
            ui.colored_label(DIM, "技能时间轴");
            if ui.small_button("−").clicked() {
                self.zoom = (self.zoom / 1.4).max(1.);
            }
            if ui.small_button("＋").clicked() {
                self.zoom = (self.zoom * 1.4).min(12.);
            }
            if ui.small_button("全长").clicked() {
                self.zoom = 1.;
            }
            if self.zoom > 1. {
                ui.add(
                    egui::Slider::new(&mut self.pan, 0. ..=1.)
                        .show_value(false)
                        .text("平移"),
                );
            } else {
                ui.colored_label(DIM, "拖色条改延时    Ctrl + 滚轮缩放    空格播放");
            }
        });
        let width = ui.available_width();
        let head = if width >= 980. { 298. } else { 235. };
        let (r, res) = ui.allocate_exact_size(vec2(width, 24.), Sense::click_and_drag());
        let left = r.left() + head;
        let span = (width - head - 8.).max(30.);
        let mut visible = period as f32 / self.zoom;
        let mut start = self.pan * (period as f32 - visible);
        let h = ui.available_height().max(44.);
        if let Some(pt) = ui.ctx().pointer_hover_pos()
            && pt.x >= left
            && pt.y >= r.top()
            && pt.y <= r.bottom() + h
        {
            let wheel = ui.input(|i| {
                if i.modifiers.command {
                    i.raw_scroll_delta.y
                } else {
                    0.
                }
            });
            if wheel != 0. {
                let at = ((pt.x - left) / span).clamp(0., 1.);
                let focus = start + at * visible;
                self.zoom = (self.zoom * (wheel * 0.004).exp()).clamp(1., 12.);
                visible = period as f32 / self.zoom;
                let range = period as f32 - visible;
                start = (focus - at * visible).clamp(0., range);
                self.pan = if range > 0. { start / range } else { 0. };
            }
        }
        let step = span / visible;
        let x = |t: u32| left + (t as f32 - start) * step;
        let tick = |px: f32| {
            (start + (px - left) / step)
                .floor()
                .clamp(0., (period - 1) as f32) as u32
        };
        if (res.clicked() || res.dragged())
            && let Some(pt) = res.interact_pointer_pos()
            && pt.x >= left
        {
            self.seek(base + tick(pt.x));
        }
        let p = ui.painter_at(r);
        p.text(
            r.left_center() + vec2(7., 0.),
            Align2::LEFT_CENTER,
            "启用    轨道名称",
            FontId::proportional(13.),
            DIM,
        );
        p.text(
            pos2(left - 8., r.center().y),
            Align2::RIGHT_CENTER,
            "时间来源  +  延时",
            FontId::proportional(13.),
            DIM,
        );
        let interval = [1, 2, 5, 10, 20, 40, 80, 120]
            .into_iter()
            .find(|&v| v as f32 * step > 38.)
            .unwrap_or(120);
        for t in (0..period).step_by(interval) {
            if x(t) >= left {
                p.text(
                    pos2(x(t) + 3., r.center().y),
                    Align2::LEFT_CENTER,
                    t,
                    FontId::monospace(12.),
                    DIM,
                );
            }
        }
        if self.doc.tracks.is_empty() {
            ui.colored_label(AMBER, "在右侧「素材」选一个图案或飞行物，开始第一条轨道。");
            return;
        }
        let mut selected = None;
        let mut jump = None;
        ui.spacing_mut().item_spacing.y = 0.;
        ScrollArea::vertical()
            .id_salt("skill-lanes")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, k) in self.doc.tracks.iter_mut().enumerate() {
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
                    let y = r.center().y;
                    let p = ui.painter_at(r);
                    let c = color(&k.action);
                    let active = i == self.slot;
                    p.rect_filled(
                        r,
                        2.,
                        if active {
                            desk::TINT
                        } else if i % 2 == 0 {
                            DEEP
                        } else {
                            BG
                        },
                    );
                    let dot = Rect::from_min_size(r.min, vec2(26., 22.));
                    let toggle = ui
                        .interact(dot, ui.id().with(("on", i)), Sense::click())
                        .on_hover_text("关闭时也会停用依赖此事件的轨道");
                    if toggle.clicked() {
                        k.enabled = !k.enabled;
                    }
                    p.circle_filled(
                        dot.center(),
                        4.5,
                        if k.enabled {
                            c
                        } else {
                            DIM.gamma_multiply(0.45)
                        },
                    );
                    let name = Rect::from_min_max(
                        pos2(r.left() + 26., r.top()),
                        pos2(left - 2., r.bottom()),
                    );
                    let label = ui
                        .interact(name, ui.id().with(("name", i)), Sense::click())
                        .on_hover_text(format!("{} · {}   双击跳到触发点", k.id, k.action.title()));
                    if label.clicked() {
                        selected = Some(i);
                    }
                    let font = FontId::proportional(13.);
                    let split = name.left() + if head >= 290. { 116. } else { 86. };
                    let clip = Rect::from_min_max(name.min, pos2(split, name.bottom()));
                    p.with_clip_rect(clip.intersect(p.clip_rect())).text(
                        name.left_center(),
                        Align2::LEFT_CENTER,
                        &k.label,
                        font.clone(),
                        if active { MINT } else { PAPER },
                    );
                    let origin = if let Some(id) = &k.after {
                        format!("{id}·{}  +{}", k.on.title(), k.delay)
                    } else {
                        format!("施法  +{}", k.delay)
                    };
                    p.with_clip_rect(
                        Rect::from_min_max(pos2(split, name.top()), name.max)
                            .intersect(p.clip_rect()),
                    )
                    .text(
                        name.right_center() - vec2(6., 0.),
                        Align2::RIGHT_CENTER,
                        origin,
                        font.clone(),
                        if k.after.is_some() { c } else { DIM },
                    );
                    let grid = Rect::from_min_max(pos2(left, r.top()), r.max);
                    let painter = ui.painter_at(grid);
                    for t in (0..period).step_by(interval) {
                        painter.vline(
                            x(t),
                            r.y_range(),
                            Stroke::new(1_f32, Color32::from_rgb(32, 49, 64)),
                        );
                    }
                    let mut fired = false;
                    for (j, occ) in self
                        .run
                        .occurrences
                        .iter()
                        .filter(|o| o.slot == self.debug.lane && o.track == i)
                        .enumerate()
                    {
                        fired = true;
                        let a = x(occ.start);
                        let b = x(occ.end + 1).max(a + 7.);
                        if label.double_clicked() {
                            jump = Some(occ.start);
                        }
                        if k.after.is_some() && k.delay > 0 {
                            let u = x(occ.start.saturating_sub(k.delay));
                            painter.line_segment(
                                [pos2(u, y), pos2(a, y)],
                                (1.6, c.gamma_multiply(0.7)),
                            );
                            painter.circle_filled(pos2(u, y), 3., c);
                        }
                        let bar = Rect::from_min_max(pos2(a, y - 8.), pos2(b - 1., y + 8.))
                            .intersect(grid);
                        if !bar.is_positive() {
                            continue;
                        }
                        painter.rect_filled(
                            bar,
                            3.,
                            if active { c } else { c.gamma_multiply(0.78) },
                        );
                        if bar.width() > 50. {
                            painter.text(
                                bar.center(),
                                Align2::CENTER_CENTER,
                                format!("{} – {}", occ.start, occ.end),
                                FontId::monospace(12.),
                                DEEP,
                            );
                        }
                        let drag = ui
                            .interact(bar, ui.id().with(("bar", i, j)), Sense::click_and_drag())
                            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                            .on_hover_text(format!(
                                "{}  ·  {} 至 {} t   拖动调整延时",
                                k.label, occ.start, occ.end
                            ));
                        if drag.clicked() || drag.drag_started() {
                            selected = Some(i);
                            jump = Some(occ.start);
                        }
                        if drag.drag_started()
                            && self.plan.doc.warning_for(&k.id).is_none()
                            && let Some(p) = ui.input(|v| v.pointer.press_origin())
                        {
                            self.grab = Some((i, k.delay, p.x));
                        }
                        if drag.dragged()
                            && let Some((idx, old, px)) = self.grab
                            && idx == i
                            && let Some(pt) = drag.interact_pointer_pos()
                        {
                            let delay =
                                (old as f32 + (pt.x - px) / step).round().clamp(0., 320.) as u32;
                            jump = Some(occ.start.saturating_sub(k.delay) + delay);
                            k.delay = delay;
                        }
                    }
                    if !fired {
                        painter.text(
                            pos2(left + 8., y),
                            Align2::LEFT_CENTER,
                            if k.enabled {
                                "本轮未触发"
                            } else {
                                "已停用"
                            },
                            font,
                            DIM,
                        );
                    }
                    painter.vline(x(age), grid.y_range(), Stroke::new(1.6_f32, Color32::WHITE));
                    if let Some(t) = self.doc.training.interrupt {
                        painter.vline(x(t), grid.y_range(), Stroke::new(2_f32, hue(4)));
                    }
                }
                if self.tab == 2 && !self.run.decisions.is_empty() {
                    let font = FontId::proportional(13.);
                    ui.add_space(6.);
                    for j in 0..self.doc.training.targets.len() {
                        let (r, res) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::click());
                        let y = r.center().y;
                        let p = ui.painter_at(r);
                        p.rect_filled(
                            r,
                            2.,
                            if j == self.debug.target {
                                desk::TINT
                            } else if j % 2 == 0 {
                                DEEP
                            } else {
                                BG
                            },
                        );
                        let results = self
                            .run
                            .decisions
                            .iter()
                            .filter(|d| d.slot == self.debug.lane && d.target == j);
                        let current = results.clone().find(|d| d.tick == age);
                        p.text(
                            pos2(r.left() + 12., y),
                            Align2::LEFT_CENTER,
                            format!("T{}   ·   第 {} 路", j + 1, self.debug.lane + 1),
                            font.clone(),
                            PAPER,
                        );
                        if let Some(d) = current {
                            p.text(
                                pos2(left - 12., y),
                                Align2::RIGHT_CENTER,
                                d.verdict.title(),
                                font.clone(),
                                debug::color(d.verdict),
                            );
                        }
                        let strip = ui.painter_at(Rect::from_min_max(pos2(left, r.top()), r.max));
                        let mut closest = None;
                        let mut distance = 10_f32;
                        for d in results {
                            let pt = pos2(x(d.tick) + step.min(10.) * 0.5, y);
                            let c = debug::color(d.verdict);
                            strip.circle_filled(pt, 4., c);
                            if d.verdict != Verdict::Hit {
                                strip.circle_filled(pt, 2., DEEP);
                            }
                            if let Some(mouse) = res.hover_pos().filter(|m| m.x >= left) {
                                let dx = (pt.x - mouse.x).abs();
                                if dx < distance {
                                    distance = dx;
                                    closest = Some(d);
                                }
                            }
                        }
                        strip.vline(x(age), r.y_range(), Stroke::new(1.4_f32, Color32::WHITE));
                        if res.clicked() {
                            self.debug.target = j;
                            if let Some(d) = closest {
                                jump = Some(d.tick);
                                selected = Some(d.track);
                            }
                        }
                        if let Some(d) = closest {
                            res.on_hover_text(format!(
                                "{} t · {} · T{} {}",
                                d.tick,
                                self.doc.tracks[d.track].label,
                                j + 1,
                                d.verdict.title()
                            ));
                        }
                    }
                }
            });
        if let Some(i) = selected {
            self.select(i);
            if self.tab != 2 {
                self.tab = 0;
            }
        }
        if let Some(t) = jump {
            self.seek(base + t.min(period - 1));
        }
    }
}
