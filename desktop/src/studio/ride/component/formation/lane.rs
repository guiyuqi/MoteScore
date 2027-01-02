use super::*;
use egui::{Sense, Shape, Stroke};

#[derive(Clone, Copy)]
enum Handle {
    Start,
    End,
    Body,
    Key(usize),
    Seek,
}
pub(super) struct Slide {
    source: Vec<u8>,
    rect: Rect,
    part: Handle,
    row: usize,
    anchor: u32,
    preview: Option<Clip>,
    tick: u32,
}
fn preview(a: &Clip, h: Handle, dt: i32, n: u32) -> (Clip, u32) {
    let mut p = a.clone();
    let shift = |k: u32| k.saturating_add_signed(dt);
    let min = a.keys.len() as u32 - 1;
    let t = match h {
        Handle::Start => {
            let t = shift(a.start).min(a.end - min);
            stretch(&mut p, t, a.end);
            t
        }
        Handle::End => {
            let t = shift(a.end).clamp(a.start + min, n - 1);
            stretch(&mut p, a.start, t);
            t
        }
        Handle::Body => {
            let t = shift(a.start).min(n - 1 - (a.end - a.start));
            move_clip(&mut p, t);
            t
        }
        Handle::Key(k) => {
            let (lo, hi) = bounds(a, k);
            p.keys[k].tick = shift(a.keys[k].tick).clamp(lo, hi);
            a.start + p.keys[k].tick
        }
        Handle::Seek => unreachable!(),
    };
    (p, t)
}
impl Studio {
    pub(in crate::studio::ride::component) fn swarm_lane(
        &mut self,
        ui: &mut Ui,
        height: f32,
        n: u32,
        c: &Definition,
    ) {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        hit(response.clone(), "群体时间条");
        let left = r.left() + 92.;
        let w = (r.right() - left - 8.).max(1.);
        let top = r.top() + 20.;
        let body = Rect::from_min_max(pos2(left, r.top()), r.max);
        if !self.ride.component.formation.dragging() {
            self.tools.wheel(ui, body);
        }
        let view = self.tools.view;
        let x = |t| view.x(t, left, w);
        let at = |p: Pos2| view.time(p.x, left, w).min(n - 1);
        let clips = c.formation.as_ref().map_or(&[][..], |a| a.clips.as_slice());
        let d = &mut self.ride.component.formation;
        let active = clips
            .iter()
            .position(|a| a.id == d.clip)
            .unwrap_or_default();
        let visible = (((height - 20.) / 20.).floor().max(1.) as usize).min(clips.len().max(1));
        let first = active / visible * visible;
        let row_h = ((height - 20.) / visible as f32).clamp(16., 38.);
        let y = |i: usize| top + (i - first) as f32 * row_h;
        let pos = response.interact_pointer_pos();
        let down = ui.input(|i| i.pointer.primary_down());
        if ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape))
            || d.slide.as_ref().is_some_and(|s| {
                s.source != self.snapshot || s.rect != r || (!down && !response.drag_stopped())
            })
        {
            d.slide = None;
        } else if (response.drag_started() || response.clicked())
            && let Some(p) = pos
        {
            let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
            let row = first + ((start.y - top) / row_h).floor().max(0.) as usize;
            let mut part = Handle::Seek;
            let anchor = at(start);
            let mut seek = anchor;
            if start.y >= top
                && row < first + visible
                && let Some(a) = clips.get(row)
            {
                let xs = x(a.start);
                let xe = x(a.end);
                if start.x < left {
                    d.select(a, a.start);
                    self.jump(a.start);
                    return;
                }
                if (xs - 6. ..=xe + 6.).contains(&start.x) {
                    if !d.group || d.clip != a.id {
                        d.select(a, anchor);
                    }
                    let marker = a
                        .keys
                        .iter()
                        .enumerate()
                        .map(|(j, k)| (j, (x(a.start + k.tick) - start.x).abs()))
                        .filter(|(_, dx)| *dx < 7.)
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    part = if let Some((j, _)) = marker
                        && (!response.drag_started() || start.y < y(row) + row_h * 0.52)
                    {
                        seek = a.start + a.keys[j].tick;
                        d.key = j;
                        if j == 0 {
                            Handle::Start
                        } else {
                            Handle::Key(j)
                        }
                    } else if (xs - start.x).abs() < 6. {
                        Handle::Start
                    } else if (xe - start.x).abs() < 6. {
                        Handle::End
                    } else {
                        Handle::Body
                    };
                    if protected(c, a) {
                        part = Handle::Seek;
                    }
                }
            }
            if response.clicked() {
                self.jump(seek);
                return;
            }
            self.running = false;
            d.slide = Some(Slide {
                source: self.snapshot.clone(),
                rect: r,
                part,
                row,
                anchor,
                tick: seek,
                preview: None,
            });
        }
        let mut seek = None;
        if let Some(s) = &mut d.slide
            && let Some(p) = pos
        {
            if matches!(s.part, Handle::Seek) {
                s.tick = at(p);
                seek = Some(s.tick);
            } else if let Some(a) = clips.get(s.row) {
                let mut dt = at(p) as i32 - s.anchor as i32;
                if ui.input(|i| i.modifiers.shift) {
                    dt = (dt as f32 / 5.).round() as i32 * 5;
                }
                let (next, t) = preview(a, s.part, dt, n);
                s.preview = Some(next);
                s.tick = t;
            }
        }
        if response.drag_stopped()
            && let Some(s) = d.slide.take()
            && let Some(next) = s.preview
            && let Some(mut score) = c.formation.clone()
        {
            if next != score.clips[s.row] {
                score.clips[s.row] = next;
                self.commit_swarm(c, score);
                if self.ride.component.formation.warning.is_empty() {
                    self.jump(s.tick)
                }
            }
            return;
        }
        if let Some(t) = seek {
            self.jump(t)
        }
        let d = &self.ride.component.formation;
        let p = ui.painter_at(r);
        p.rect_filled(r, 5, Color32::from_rgb(18, 26, 38));
        let plot = p.with_clip_rect(body);
        let font = FontId::proportional(12.);
        let count = (view.len() - 1).clamp(1, (w / 55.).clamp(1., 6.) as u32);
        for j in 0..=count {
            let t = view.first + j * (view.len() - 1) / count;
            plot.vline(x(t), r.y_range(), (1., DIM.gamma_multiply(0.20)));
            plot.text(
                pos2(
                    x(t).clamp(left + 12., (left + w - 12.).max(left + 12.)),
                    top - 10.,
                ),
                Align2::CENTER_CENTER,
                t.to_string(),
                font.clone(),
                DIM,
            );
        }
        p.text(
            r.left_top() + vec2(8., 10.),
            Align2::LEFT_CENTER,
            format!("分合 · {} 段", clips.len()),
            font.clone(),
            MINT,
        );
        if clips.is_empty() {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "定位起点后新建片段",
                font.clone(),
                DIM,
            );
        }
        for (i, a) in clips.iter().enumerate().skip(first).take(visible) {
            let a = d
                .slide
                .as_ref()
                .filter(|s| s.row == i)
                .and_then(|s| s.preview.as_ref())
                .unwrap_or(a);
            let color = if protected(c, a) {
                DIM
            } else if a.id == d.clip {
                MINT
            } else {
                BLUE
            };
            let cy = y(i) + row_h * 0.5;
            let label = Rect::from_min_max(pos2(r.left(), y(i)), pos2(left - 4., y(i) + row_h));
            if response.hover_pos().is_some_and(|p| label.contains(p)) {
                response.clone().on_hover_text(format!(
                    "{} · {}–{} 刻\n{}\n点轨名选中整段，拖菱形移动关键帧，拉两端下缘变速",
                    a.id,
                    a.start,
                    a.end,
                    a.members.join("、")
                ));
            }
            let text = if d.solo && a.id == d.clip {
                GOLD
            } else {
                color
            };
            p.with_clip_rect(label).text(
                pos2(label.left() + 7., cy),
                Align2::LEFT_CENTER,
                format!("{} · {}", a.members.len(), a.id),
                font.clone(),
                text,
            );
            plot.hline(
                body.x_range(),
                y(i) + row_h - 1.,
                (1., DIM.gamma_multiply(0.12)),
            );
            let row = Rect::from_min_max(
                pos2(x(a.start), y(i) + 2.),
                pos2(x(a.end).max(x(a.start) + 3.), y(i) + row_h - 3.),
            );
            plot.rect_filled(
                row,
                4,
                color.gamma_multiply(if a.id == d.clip { 0.37 } else { 0.19 }),
            );
            if a.blend > 0 {
                plot.hline(
                    x(a.start + a.blend)..=x(a.end - a.blend),
                    row.bottom(),
                    (2., color),
                );
            }
            for edge in [row.left(), row.right()] {
                plot.vline(edge, row.y_range(), (2., color));
            }
            for (j, k) in a.keys.iter().enumerate() {
                let at = pos2(x(a.start + k.tick), cy - 3.);
                let tint = if a.id == d.clip && j == d.key {
                    GOLD
                } else {
                    color
                };
                plot.add(Shape::convex_polygon(
                    vec![
                        at + vec2(0., -4.),
                        at + vec2(4., 0.),
                        at + vec2(0., 4.),
                        at + vec2(-4., 0.),
                    ],
                    tint,
                    Stroke::NONE,
                ));
                let next = a
                    .keys
                    .get(j + 1)
                    .map_or(row.right(), |q| x(a.start + q.tick));
                if next - at.x > 61. {
                    plot.text(
                        at + vec2(8., 2.),
                        Align2::LEFT_CENTER,
                        form(k),
                        font.clone(),
                        tint,
                    );
                }
            }
        }
        let t = d.slide.as_ref().map_or(self.tick, |s| s.tick);
        plot.vline(x(t), r.y_range(), (1.5, GOLD));
        if d.slide.is_some() {
            p.rect_filled(
                Rect::from_min_size(r.min, vec2(left - r.left(), 19.)),
                3,
                Color32::from_rgb(26, 38, 52),
            );
            p.text(
                r.left_top() + vec2(8., 10.),
                Align2::LEFT_CENTER,
                format!("第 {t} 刻"),
                font,
                GOLD,
            );
        }
    }
}
