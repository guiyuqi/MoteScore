//! Time edits are staged on the board and committed once, on mouse release.
use super::*;
use egui::{Key as Hot, Modifiers, StrokeKind, pos2};
pub(in crate::studio::bones) fn track(s: &Skeleton, i: usize) -> Option<&[Key]> {
    let a = s.animation.as_ref()?;
    let n = s.joints.len();
    if i < n {
        Some(&a.take.tracks[i])
    } else if i == n {
        Some(&a.take.offset)
    } else {
        a.take.targets.get(i - n - 1).map(|g| g.keys.as_slice())
    }
}
pub(in crate::studio::bones) fn track_mut(s: &mut Skeleton, i: usize) -> Option<&mut Vec<Key>> {
    let n = s.joints.len();
    let a = s.animation.as_mut()?;
    if i < n {
        Some(&mut a.take.tracks[i])
    } else if i == n {
        Some(&mut a.take.offset)
    } else {
        a.take.targets.get_mut(i - n - 1).map(|g| &mut g.keys)
    }
}
pub(super) enum Drag {
    Move(Pos2, Vec<(usize, Key)>),
    Select(Pos2, bool),
    Clip(Pos2, usize, u32, u32),
}
impl Editor {
    fn collect(&self, s: &Skeleton) -> Vec<(usize, Key)> {
        self.keys
            .iter()
            .filter_map(|&(i, t)| {
                track(s, i)?
                    .iter()
                    .find(|k| k.tick == t)
                    .map(|k| (i, k.clone()))
            })
            .collect()
    }
    fn apply(
        &mut self,
        s: &mut Skeleton,
        mut group: Vec<(usize, Key)>,
        delta: i32,
        copy: bool,
        d: u32,
        dy: f64,
    ) {
        if group.is_empty() {
            return;
        }
        let mut next = s.clone();
        next.edit_animation();
        if !copy {
            for (r, k) in &group {
                if let Some(v) = track_mut(&mut next, *r) {
                    v.retain(|p| p.tick != k.tick)
                }
            }
        }
        let mut keys = BTreeSet::new();
        for (i, k) in &mut group {
            let Some(t) = k.tick.checked_add_signed(delta).filter(|&t| t < d) else {
                self.status = "已取消，关键帧超出作品".into();
                return;
            };
            let Some(tr) = track_mut(&mut next, *i) else {
                self.status = "目标轨已变化".into();
                return;
            };
            if tr.iter().any(|v| v.tick == t) {
                self.status = "目标时刻已有关键帧，保留原帧".into();
                return;
            }
            k.tick = t;
            k.value[self.axis] += dy;
            Key::put(tr, k.clone());
            keys.insert((*i, t));
        }
        match next.validate(d) {
            Ok(()) => {
                *s = next;
                self.keys = keys;
                self.status.clear()
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn delete(&mut self, s: &mut Skeleton, d: u32) {
        let mut next = s.clone();
        for &(i, t) in &self.keys {
            if let Some(v) = track_mut(&mut next, i) {
                v.retain(|k| k.tick != t)
            }
        }
        if next.validate(d).is_ok() {
            *s = next;
            self.keys.clear()
        } else {
            self.status = "动态目标至少保留一帧".into()
        }
    }
}
impl Studio {
    pub(in crate::studio) fn pose_lane(&mut self, ui: &mut Ui, height: f32, d: u32) {
        let Some(mut s) = self.rig_current() else {
            return;
        };
        let old = s.clone();
        let root = self.action_root();
        let page = self.rig.page;
        self.rig.limit(&s);
        let editor = &mut self.rig.pose;
        editor.reconcile(&s);
        let n = s.joints.len();
        let mut joint = self.rig.joint;
        let tick = self.tick;
        let mut seek = None;
        let mut zoom = editor.zoom.max(1.);
        let mut curve = editor.curve && page == 8;
        let focus = !ui.ctx().wants_keyboard_input();
        let (copy, paste, del) = ui.input_mut(|i| {
            (
                focus
                    && (i.consume_key(Modifiers::COMMAND, Hot::C)
                        || i.events.iter().any(|e| matches!(e, egui::Event::Copy))),
                focus
                    && (i.consume_key(Modifiers::COMMAND, Hot::V)
                        || i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))),
                focus && i.consume_key(Modifiers::NONE, Hot::Delete),
            )
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            if page == 10 {
                ui.label("动作片段　从右侧拖入，横拖移动");
            } else {
                if page == 8 {
                    ui.selectable_value(&mut curve, false, "姿态轨");
                    ui.selectable_value(&mut curve, true, "旋转曲线");
                    editor.curve = curve;
                } else {
                    ui.label("目标轨");
                }
                if button(ui, "复制帧") || copy {
                    editor.clipboard = editor.collect(&s)
                }
                if (button(ui, "粘贴帧") || paste)
                    && let Some(first) = editor.clipboard.iter().map(|(_, k)| k.tick).min()
                {
                    editor.apply(
                        &mut s,
                        editor.clipboard.clone(),
                        tick as i32 - first as i32,
                        true,
                        d,
                        0.,
                    );
                }
                if button(ui, "删帧") || del {
                    editor.delete(&mut s, d)
                }
                ui.menu_button("缓动", |ui| {
                    for (mode, name) in [
                        (Ease::Step, "保持"),
                        (Ease::Linear, "线性"),
                        (Ease::In, "缓入"),
                        (Ease::Out, "缓出"),
                        (Ease::Smooth, "平滑"),
                    ] {
                        if ui.button(name).clicked() {
                            editor.ease(&mut s, mode);
                            ui.close();
                        }
                    }
                });
                ui.small(format!("选中 {} 帧", editor.keys.len()));
            }
            if ui.small_button("−").clicked() {
                zoom *= 0.5
            }
            if ui.small_button("＋").clicked() {
                zoom *= 2.
            }
            if ui.small_button("全段").clicked() {
                zoom = 1.;
                editor.pan = 0
            }
            if ui.available_width() > 250. {
                ui.colored_label(DIM, "Ctrl 滚轮缩放 · 滚轮换行 · Esc 取消");
            }
        });
        let (panel, res) = ui.allocate_exact_size(
            vec2(ui.available_width(), height - 3.),
            Sense::click_and_drag(),
        );
        #[cfg(test)]
        {
            editor.board = Some(panel);
        }
        let paint = ui.painter_at(panel);
        let time = Rect::from_min_max(panel.min + vec2(114., 21.), panel.max - vec2(10., 2.));
        if time.width() < 50. {
            return;
        }
        let (mouse, click, down, ctrl, esc, scroll) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.modifiers.command,
                i.key_pressed(Hot::Escape) || !i.focused,
                i.raw_scroll_delta.y,
            )
        });
        if res.hovered() && ctrl && scroll != 0. {
            zoom *= if scroll > 0. { 1.35 } else { 0.74 }
        }
        zoom = zoom.clamp(1., 32.);
        let span = ((d as f32 / zoom).ceil() as u32).max(2).min(d);
        if zoom != editor.zoom {
            editor.pan = tick.saturating_sub(span / 2)
        }
        editor.zoom = zoom;
        editor.pan = editor.pan.min(d - span);
        if res.hovered() && ui.input(|i| i.modifiers.shift) && scroll != 0. {
            editor.pan = editor
                .pan
                .saturating_add_signed(
                    if scroll < 0. { 1 } else { -1 } * ((span / 6).max(1) as i32),
                )
                .min(d - span);
        }
        let start = editor.pan;
        let unit = time.width() / span.saturating_sub(1).max(1) as f32;
        let x = |t: u32| time.left() + (t as f32 - start as f32) * unit;
        let at = |px: f32| {
            (((px - time.left()) / unit + start as f32).round() as i32).clamp(0, d as i32 - 1)
                as u32
        };
        let delta = |p: Pos2, q: Pos2| ((q.x - p.x) / unit).round() as i32;
        let lines = if page == 9 {
            s.animation.as_ref().map_or(0, |a| a.take.targets.len())
        } else if page == 10 {
            s.animation.as_ref().map_or(0, |a| a.clips.len())
        } else {
            n + 1
        };
        let rows = (time.height() / 20.).floor().max(1.) as usize;
        if res.hovered() && !ctrl && !ui.input(|i| i.modifiers.shift) && scroll != 0. {
            editor.scroll = editor
                .scroll
                .saturating_add_signed(if scroll < 0. { 1 } else { -1 })
        }
        editor.scroll = editor.scroll.min(lines.saturating_sub(rows));
        let first = editor.scroll;
        let y = |i: usize| time.top() + (i as f32 - first as f32 + 0.5) * 20.;
        let text = |p, txt: String, col| {
            paint.text(p, Align2::LEFT_CENTER, txt, FontId::proportional(13.), col)
        };
        paint.rect_filled(panel, 5, Color32::from_rgb(10, 17, 26));
        let amber = Color32::from_rgb(252, 196, 89);
        let line = Color32::from_rgb(38, 55, 71);
        if lines > rows && !curve {
            text(
                panel.min + vec2(6., 10.),
                format!("{}–{} / {}", first + 1, first + rows, lines),
                DIM,
            );
        }
        for j in 0..=10 {
            let t = start + (span - 1) * j / 10;
            if j > 0 && t == start + (span - 1) * (j - 1) / 10 {
                continue;
            }
            paint.vline(x(t), time.y_range(), (1., line));
            paint.text(
                pos2(x(t), panel.top() + 10.),
                if x(t) > panel.right() - 24. {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                t.to_string(),
                FontId::proportional(13.),
                DIM,
            );
        }
        let clipped = ui.painter_at(time.expand(3.));
        let mut spots = vec![];
        let mut bands = vec![];
        let axis = editor.axis;
        let mut degrees = 0.;
        if curve {
            let tr = track(&s, joint).unwrap_or_default();
            let mut max = 45.;
            for t in start..start + span {
                max = f64::max(max, sample(tr, t.into(), true)[axis].abs())
            }
            degrees = 2.3 * max / f64::from(time.height());
            let map = |v: f64| time.center().y - (v / degrees) as f32;
            text(
                pos2(panel.left() + 8., time.top() + 10.),
                format!("{} · {}°", title(&s, joint), ["X", "Y", "Z"][axis]),
                MINT,
            );
            text(
                pos2(panel.left() + 8., time.center().y),
                format!("±{max:.0}°"),
                DIM,
            );
            let count = span.min(1200);
            let points = (0..count)
                .map(|i| {
                    let t = start + (span - 1) * i / (count - 1).max(1);
                    pos2(x(t), map(sample(tr, t.into(), true)[axis]))
                })
                .collect();
            clipped.add(egui::Shape::line(points, (1.5, MINT)));
            for k in tr {
                spots.push((joint, k.tick, pos2(x(k.tick), map(k.value[axis]))))
            }
        } else {
            for row in first..lines.min(first + rows) {
                let i = if page == 9 { n + 1 + row } else { row };
                let active = if page == 9 {
                    row == editor.target
                } else if page == 10 {
                    row == editor.clip
                } else {
                    row == joint || editor.selected.contains(&row)
                };
                let name = if page == 10 {
                    let c = &s.animation.as_ref().unwrap().clips[row];
                    let rect = Rect::from_min_max(
                        pos2(x(c.start), y(row) - 7.),
                        pos2(x(c.end - 1) + unit.max(3.), y(row) + 7.),
                    );
                    clipped.rect_filled(
                        rect,
                        3,
                        if active {
                            MINT
                        } else {
                            Color32::from_rgb(71, 126, 148)
                        },
                    );
                    bands.push((rect, row, c.start, c.end));
                    c.label.clone()
                } else if page == 9 {
                    let g = &s.animation.as_ref().unwrap().take.targets[row];
                    clipped.line_segment(
                        [pos2(x(g.start), y(row)), pos2(x(g.end - 1), y(row))],
                        (3., line.gamma_multiply(1.8)),
                    );
                    format!("{} · {}", row + 1, title(&s, g.tip))
                } else if row == n {
                    "根位移".into()
                } else {
                    title(&s, row)
                };
                text(
                    pos2(panel.left() + 7., y(row)),
                    name.chars().take(8).collect(),
                    if active { MINT } else { DIM },
                );
                paint.hline(panel.x_range(), y(row) + 10., (1., line));
                if page != 10
                    && let Some(keys) = track(&s, i)
                {
                    for k in keys {
                        spots.push((i, k.tick, pos2(x(k.tick), y(row))))
                    }
                }
            }
        }
        let diamond = |p: Pos2, color| {
            clipped.add(egui::Shape::convex_polygon(
                vec![
                    p - vec2(0., 5.),
                    p + vec2(5., 0.),
                    p + vec2(0., 5.),
                    p - vec2(5., 0.),
                ],
                color,
                egui::Stroke::NONE,
            ));
        };
        for &(r, t, p) in &spots {
            diamond(
                p,
                if editor.keys.contains(&(r, t)) {
                    amber
                } else {
                    MINT
                },
            );
        }
        clipped.vline(x(tick), time.y_range(), (1.5, amber));
        if focus && page == 8 && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Hot::K)) {
            let v = s.posed_angle(joint, tick);
            stamp(&mut s, joint, tick, v, editor.mirror);
            editor.keys = BTreeSet::from([(joint, tick)]);
        }
        if page == 10
            && let Some(asset) = res.dnd_release_payload::<library::Payload>()
        {
            let t = at(mouse.unwrap_or(time.min).x);
            editor.insert(&mut s, &root, &asset.0, t, d);
            seek = Some(t);
        }
        if esc {
            editor.drag = None
        } else if let Some(pos) = mouse {
            if res.hovered() && click {
                let row = first + ((pos.y - time.top()) / 20.).max(0.) as usize;
                let near = spots
                    .iter()
                    .filter(|(_, _, p)| time.expand(4.).contains(*p) && p.distance(pos) < 8.)
                    .min_by(|a, b| a.2.distance(pos).total_cmp(&b.2.distance(pos)));
                if pos.y < time.top() {
                    seek = Some(at(pos.x))
                } else if pos.x < time.left() && !curve {
                    if row < lines {
                        match page {
                            9 => editor.target = row,
                            10 => editor.clip = row,
                            _ if row < n => {
                                joint = row;
                                editor.set_joint(row, ctrl);
                                editor.scroll = first
                            }
                            _ => {}
                        }
                    }
                } else if let Some(&(i, t, _)) = near {
                    if i < n {
                        joint = i
                    } else if i > n {
                        editor.target = i - n - 1
                    }
                    if !ctrl && !editor.keys.contains(&(i, t)) {
                        editor.keys.clear()
                    }
                    if !editor.keys.insert((i, t)) && ctrl {
                        editor.keys.remove(&(i, t));
                    }
                    editor.drag = Some(Drag::Move(pos, editor.collect(&s)));
                    seek = Some(t);
                } else if let Some(&(_, i, a, b)) = bands.iter().find(|(r, ..)| r.contains(pos)) {
                    editor.clip = i;
                    editor.drag = Some(Drag::Clip(pos, i, a, b));
                    seek = Some(at(pos.x))
                } else {
                    editor.drag = Some(Drag::Select(pos, ctrl));
                }
            }
            if let Some(drag) = editor.drag.take() {
                match &drag {
                    Drag::Move(origin, batch) => {
                        let dt = delta(*origin, pos);
                        let dy = if curve {
                            f64::from(origin.y - pos.y) * degrees
                        } else {
                            0.
                        };
                        if !down && (dt != 0 || dy.abs() > 0.001) {
                            editor.apply(&mut s, batch.clone(), dt, false, d, dy)
                        } else {
                            for &(r, t, p) in &spots {
                                if editor.keys.contains(&(r, t)) {
                                    diamond(
                                        p + vec2(
                                            dt as f32 * unit,
                                            if curve { pos.y - origin.y } else { 0. },
                                        ),
                                        amber,
                                    )
                                }
                            }
                        }
                    }
                    Drag::Select(origin, add) => {
                        let rect = Rect::from_two_pos(*origin, pos);
                        if down {
                            paint.rect_stroke(rect, 1, (1., MINT), StrokeKind::Inside);
                        } else {
                            if !add {
                                editor.keys.clear()
                            }
                            if pos.distance(*origin) < 4. {
                                seek = Some(at(pos.x))
                            } else {
                                for &(r, t, p) in &spots {
                                    if rect.contains(p) && time.expand(3.).contains(p) {
                                        editor.keys.insert((r, t));
                                    }
                                }
                            }
                        }
                    }
                    Drag::Clip(origin, i, a, b) => {
                        let dt = delta(*origin, pos).clamp(-(*a as i32), (d - *b) as i32);
                        if let Some((r, ..)) = bands.iter().find(|(_, k, ..)| k == i) {
                            clipped.rect_stroke(
                                r.translate(vec2(dt as f32 * unit, 0.)),
                                2.,
                                (1., amber),
                                StrokeKind::Inside,
                            );
                        }
                        if !down
                            && let Some(c) = s.animation.as_mut().and_then(|a| a.clips.get_mut(*i))
                        {
                            c.start = a.saturating_add_signed(dt);
                            c.end = b.saturating_add_signed(dt)
                        }
                    }
                }
                if down {
                    editor.drag = Some(drag)
                }
            }
        }
        self.rig.joint = joint;
        if let Some(t) = seek {
            self.jump(t)
        }
        if old != s {
            self.doc["emitters"][self.selected]["source"]["settings"] = json!(s);
            self.finish_edit();
        }
    }
}
