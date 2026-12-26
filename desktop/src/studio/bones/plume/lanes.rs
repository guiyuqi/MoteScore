//! Scrubbing and dragging a release use the same tick-to-screen mapping.
//! Dragging commits once on release so cancelling never rewrites the source.
use super::view::{BLUE, GOLD};
use super::*;
impl Studio {
    pub(in crate::studio) fn plume_lane(&mut self, ui: &mut Ui, height: f32, d: u32) {
        let Some(s) = self.rig_current() else { return };
        let Some(p) = s.plume else {
            ui.label("请从右侧拖放特效，或点击视口中的关节建立挂点。");
            return;
        };
        let width = (ui.available_width() - 14.).max(150.);
        let mut key = None;
        let mut moved = None;
        let (r, head) = ui.allocate_exact_size(vec2(width, 20.), Sense::click_and_drag());
        let x = |t: u32| r.left() + 128. + (width - 128.) * t as f32 / d as f32;
        let painter = ui.painter_at(r);
        painter.text(
            r.left_center(),
            Align2::LEFT_CENTER,
            "随动轨  /  刻",
            FontId::proportional(12.),
            DIM,
        );
        let steps = ((width - 128.) / 80.).max(1.) as u32;
        for i in 0..steps {
            let t = i * d / steps;
            painter.text(
                Pos2::new(x(t), r.center().y),
                Align2::LEFT_CENTER,
                t.to_string(),
                FontId::proportional(12.),
                DIM,
            );
        }
        let to_tick =
            |xpos: f32| (((xpos - x(0)) / (width - 128.) * d as f32).round() as u32).min(d - 1);
        let mut jump = head
            .interact_pointer_pos()
            .filter(|p| p.x >= x(0) && (head.clicked() || head.dragged()))
            .map(|p| to_tick(p.x));
        egui::ScrollArea::vertical()
            .id_salt("follow_lanes")
            .max_height(height)
            .show(ui, |ui| {
                for (i, a) in p.tracks.iter().enumerate() {
                    let (rect, r) =
                        ui.allocate_exact_size(vec2(width, 22.), Sense::click_and_drag());
                    let painter = ui.painter_at(rect);

                    let active = self.rig.glow.selected == i || self.rig.glow.batch.contains(&i);
                    let mut label = rect.left_center();
                    if a.stream().is_some() {
                        let shape = if self.rig.glow.members.expanded == Some(i) {
                            [vec2(2., -3.), vec2(11., -3.), vec2(6.5, 3.)]
                        } else {
                            [vec2(3., -5.), vec2(9., 0.), vec2(3., 5.)]
                        };
                        painter.add(egui::Shape::convex_polygon(
                            shape.map(|p| label + p).to_vec(),
                            if active { GOLD } else { DIM },
                            egui::Stroke::NONE,
                        ));
                        label.x += 15.;
                    }
                    painter.text(
                        label,
                        Align2::LEFT_CENTER,
                        a.name.chars().take(8).collect::<String>(),
                        FontId::proportional(13.),
                        if active { GOLD } else { DIM },
                    );
                    let mut bar = rect;
                    bar.min.x = x(a.start);
                    bar.max.x = x(a.end.unwrap_or(d));
                    painter.rect_filled(
                        bar,
                        3.,
                        if active {
                            Color32::from_rgb(38, 81, 90)
                        } else {
                            Color32::from_rgb(33, 50, 68)
                        },
                    );
                    let n = d.min(width as u32);
                    for k in 0..n {
                        let t = k * d / n;
                        if let Some(signal) = self
                            .effect
                            .accents(self.plume_id(), t)
                            .and_then(|r| r.signals.get(i))
                            && signal.fired
                        {
                            let tip = rect.bottom() - 3.;
                            painter.line_segment(
                                [
                                    Pos2::new(x(t), tip),
                                    Pos2::new(x(t), tip - 3. - signal.emitted.min(12) as f32),
                                ],
                                (1., MINT),
                            );
                        }
                    }
                    if a.stream().is_some() {
                        for t in a.start..a.end.unwrap_or(d) {
                            if let Some(q) = self.effect.accents(self.plume_id(), t) {
                                let mut flag = None;
                                for m in
                                    q.members.iter().filter(|m| m.track == i && m.key.tick == t)
                                {
                                    flag = Some(if !m.grade.active() {
                                        Color32::LIGHT_RED
                                    } else if m.grade != Grade::Full {
                                        GOLD
                                    } else {
                                        flag.unwrap_or(MINT)
                                    });
                                }
                                if let Some(color) = flag {
                                    painter.circle_filled(
                                        Pos2::new(x(t), rect.center().y),
                                        2.8,
                                        color,
                                    );
                                }
                            }
                        }
                    }
                    if let Some(t) = a.instance.as_ref().and_then(|x| x.depart) {
                        let id = r.id.with("release");
                        let marker = Pos2::new(x(t), rect.center().y);
                        #[cfg(test)]
                        ui.data_mut(|m| {
                            m.insert_temp(egui::Id::new(("release-marker", i)), marker)
                        });
                        let near = |p: Pos2| (p.x - marker.x).abs() <= 7.;
                        if r.hovered() && ui.input(|v| v.pointer.hover_pos().is_some_and(near)) {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if r.drag_started() {
                            let held = ui.input(|v| v.pointer.press_origin().is_some_and(near));
                            ui.data_mut(|m| m.insert_temp(id, held));
                        }
                        if ui.input(|v| v.key_pressed(egui::Key::Escape) || !v.focused) {
                            ui.data_mut(|m| m.remove::<bool>(id));
                        }
                        let dragging = (r.dragged() || r.drag_stopped())
                            && ui.data(|m| m.get_temp::<bool>(id).unwrap_or(false));
                        let show = if dragging && let Some(at) = r.interact_pointer_pos() {
                            let tick = to_tick(at.x).clamp(a.start, a.end.unwrap_or(d) - 1);
                            if r.drag_stopped() {
                                key = Some((i, tick, true));
                                ui.data_mut(|m| m.remove::<bool>(id));
                            }
                            tick
                        } else {
                            t
                        };
                        let center = Pos2::new(x(show), marker.y);
                        painter.vline(center.x, rect.y_range(), (1.5, GOLD));
                        painter.add(egui::Shape::convex_polygon(
                            [vec2(0., -6.), vec2(5., 0.), vec2(0., 6.), vec2(-5., 0.)]
                                .map(|v| center + v)
                                .to_vec(),
                            GOLD,
                            egui::Stroke::NONE,
                        ));
                        if dragging {
                            self.rig.glow.selected = i;
                            self.rig.glow.points = a.points;
                            jump = Some(show);
                            continue;
                        }
                    }
                    let marked = a.stream().is_some_and(|v| v.timing == Timing::Marker);
                    let mut moving = false;
                    if marked {
                        let id = r.id.with("stream_marker");
                        let find = |pos: Pos2| {
                            a.markers
                                .iter()
                                .copied()
                                .filter(|&t| {
                                    t >= a.start
                                        && t < a.end.unwrap_or(d)
                                        && (x(t) - pos.x).abs() <= 7.
                                })
                                .min_by(|&a, &b| {
                                    (x(a) - pos.x).abs().total_cmp(&(x(b) - pos.x).abs())
                                })
                        };
                        if r.hovered()
                            && ui.input(|s| s.pointer.hover_pos().and_then(find).is_some())
                        {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if r.drag_started() {
                            let m = ui.input(|s| s.pointer.press_origin().and_then(find));
                            ui.data_mut(|v| v.insert_temp(id, m));
                        }
                        if ui.input(|v| v.key_pressed(egui::Key::Escape) || !v.focused) {
                            ui.data_mut(|v| v.remove::<Option<u32>>(id));
                        }
                        if (r.dragged() || r.drag_stopped())
                            && let Some(old) = ui.data(|v| v.get_temp::<Option<u32>>(id)).flatten()
                            && let Some(pos) = r.interact_pointer_pos()
                        {
                            let tick = to_tick(pos.x).clamp(a.start, a.end.unwrap_or(d) - 1);
                            moving = true;
                            painter.vline(x(tick), rect.y_range(), (2., GOLD));
                            self.rig.glow.selected = i;
                            jump = Some(tick);
                            if r.drag_stopped() {
                                ui.data_mut(|v| v.remove::<Option<u32>>(id));
                                if old != tick {
                                    moved = Some((i, old, tick));
                                }
                            }
                        }
                    }
                    if marked || a.stream().is_none() {
                        for &t in &a.markers {
                            let center = Pos2::new(x(t), rect.center().y);
                            #[cfg(test)]
                            ui.data_mut(|m| {
                                m.insert_temp(egui::Id::new(("stream-marker", i, t)), center)
                            });
                            if marked {
                                painter.circle_stroke(center, 4.6, (1., GOLD));
                            } else {
                                painter.circle_filled(center, 3., GOLD);
                            }
                        }
                    }
                    painter.vline(x(self.tick), rect.y_range(), (1.5, Color32::WHITE));
                    if !moving
                        && (r.clicked() || r.dragged())
                        && let Some(pos) = r.interact_pointer_pos()
                    {
                        if r.clicked()
                            && ui.input(|inp| inp.modifiers.command || inp.modifiers.ctrl)
                        {
                            if !self.rig.glow.batch.insert(i) {
                                self.rig.glow.batch.remove(&i);
                            }
                            continue;
                        }
                        if r.clicked() && pos.x < x(0) && a.stream().is_some() {
                            let pick = &mut self.rig.glow.members;
                            pick.expanded = (pick.expanded != Some(i)).then_some(i);
                        }
                        if r.double_clicked() && pos.x < x(0) && a.instance.is_some() {
                            self.rig.glow.open = Some(i);
                        }
                        self.rig.glow.selected = i;
                        self.rig.glow.points = a.points;
                        if pos.x >= x(0) {
                            let t = to_tick(pos.x);
                            jump = Some(t);
                            if r.double_clicked() {
                                key = Some((i, t, false));
                            }
                        }
                    }
                    if self.rig.glow.members.expanded == Some(i) && a.stream().is_some() {
                        for t in a.start..a.end.unwrap_or(d) {
                            let Some(frame) = self.effect.accents(self.plume_id(), t) else {
                                continue;
                            };
                            for m in frame
                                .members
                                .iter()
                                .filter(|m| m.track == i && m.key.tick == t)
                            {
                                let (row, res) =
                                    ui.allocate_exact_size(vec2(width, 17.), Sense::click());
                                if !ui.is_rect_visible(row) {
                                    continue;
                                }
                                let pick = &mut self.rig.glow.members;
                                let chosen = pick.has(i, m.key);
                                let color = if !m.grade.active() {
                                    Color32::LIGHT_RED
                                } else if chosen {
                                    GOLD
                                } else {
                                    MINT
                                };
                                let paint = ui.painter_at(row);
                                let text = format!(
                                    "   {t} · {}  {}",
                                    m.key.ordinal + 1,
                                    stream::label(m.grade)
                                );
                                paint.text(
                                    row.left_center(),
                                    Align2::LEFT_CENTER,
                                    text,
                                    FontId::proportional(11.),
                                    color,
                                );
                                let span = |a, b, c| {
                                    paint.rect_filled(
                                        egui::Rect::from_x_y_ranges(
                                            x(a)..=x(b),
                                            row.shrink(3.).y_range(),
                                        ),
                                        2.,
                                        c,
                                    );
                                };
                                if m.grade.active() {
                                    if m.start < t {
                                        span(m.start, t, BLUE.gamma_multiply(0.4));
                                    }
                                    span(
                                        t,
                                        m.end,
                                        color.gamma_multiply(if chosen { 0.9 } else { 0.48 }),
                                    );
                                }
                                paint.vline(x(t), row.y_range(), (2., color));
                                paint.vline(x(self.tick), row.y_range(), (1., Color32::WHITE));
                                if res.clicked() {
                                    self.rig.glow.selected = i;
                                    self.rig.glow.points = a.points;
                                    pick.select(
                                        i,
                                        m.key,
                                        ui.input(|v| v.modifiers.command || v.modifiers.ctrl),
                                    );
                                    jump = Some(
                                        res.interact_pointer_pos()
                                            .filter(|v| {
                                                v.x >= x(m.start)
                                                    && v.x < x(m.end)
                                                    && m.grade.active()
                                            })
                                            .map_or(t, |v| to_tick(v.x).min(m.end - 1)),
                                    );
                                }
                                res.on_hover_text(format!(
                                    "副本 {}   蓄能 {} → 发射 {} → 结束 {}   取样 {}/{}   种子 {}",
                                    m.key.copy + 1,
                                    m.start,
                                    t,
                                    m.end,
                                    m.cost,
                                    m.wanted,
                                    m.seed
                                ));
                            }
                        }
                    }
                }
            });
        if let Some((i, old, tick)) = moved {
            let mut next = self.rig_current().unwrap();
            let a = &mut next.plume.as_mut().unwrap().tracks[i];
            let r = a.instance.as_mut().unwrap().stream.as_mut().unwrap();
            if a.markers.contains(&tick) || r.edits.iter().any(|e| e.key.tick == tick) {
                self.message = "该刻已有发射标记或实例覆盖，请选择空刻。".into();
            } else if let Ok(k) = a.markers.binary_search(&old) {
                a.markers[k] = tick;
                a.markers.sort_unstable();
                let retime = |mut key: Key| {
                    if key.tick == old {
                        key.tick = tick;
                    }
                    key
                };
                for edit in &mut r.edits {
                    edit.key = retime(edit.key);
                }
                let pick = &mut self.rig.glow.members;
                if pick.track == i {
                    pick.keys = pick.keys.iter().copied().map(retime).collect();
                }
                self.apply_track(next, true);
            }
        }
        if let Some((i, t, keep_drive)) = key {
            let mut next = self.rig_current().unwrap();
            let a = &mut next.plume.as_mut().unwrap().tracks[i];
            if t >= a.start && t < a.end.unwrap_or(d) {
                if let Some(x) = a.instance.as_mut().and_then(|x| x.stream.as_mut()) {
                    if x.timing != Timing::Marker {
                        self.rig.glow.members.expanded = Some(i);
                        self.message =
                            "已展开实例。若要逐个设置发射时刻，请选择「动作标记」。".into();
                        self.jump(t);
                        return;
                    }
                    match a.markers.binary_search(&t) {
                        Ok(j) => {
                            a.markers.remove(j);
                        }
                        Err(j) => a.markers.insert(j, t),
                    }
                } else if let Some(x) = &mut a.instance {
                    x.depart = Some(t);
                    if !keep_drive {
                        a.drive = Drive::Always;
                        a.interval = 1;
                    }
                } else {
                    a.drive = Drive::Marker;
                    match a.markers.binary_search(&t) {
                        Ok(k) => {
                            a.markers.remove(k);
                        }
                        Err(k) => a.markers.insert(k, t),
                    }
                }
                self.apply_track(next, true);
            } else {
                self.message = "标记需位于轨道的启用区间内".into();
            }
        }
        if let Some(t) = jump {
            self.jump(t)
        }
    }
}
