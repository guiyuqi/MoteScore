//! Shared keys live on the source clock. Per-stroke rows show the *resolved*
//! global release time, not a copy of the named event's source time.
use super::*;
use egui::{Align2, FontId, Shape, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Shared,
    Field,
    Instance(usize),
}
pub(in crate::studio::pen) struct Move {
    row: Row,
    motion: String,
    old: u32,
    dest: u32,
    revision: Vec<u8>,
    rect: Rect,
    start: f32,
}
impl Move {
    fn finish(self, app: &mut Studio, m: &StrokeMotion) -> Result<()> {
        if self.old == self.dest {
            return Ok(());
        }
        let mut next = m.clone();
        let retime = |keys: &mut [Bend]| -> Result<()> {
            anyhow::ensure!(!keys.iter().any(|k| k.tick == self.dest), "该刻已有关键帧");
            keys.iter_mut()
                .find(|k| k.tick == self.old)
                .context("帧不存在")?
                .tick = self.dest;
            keys.sort_by_key(|k| k.tick);
            Ok(())
        };
        let op = match self.row {
            Row::Shared => MotionEdit::Key {
                motion: self.motion,
                from: Some(self.old),
                tick: self.dest,
                delta: m
                    .keys
                    .iter()
                    .find(|k| k.tick == self.old)
                    .context("共享帧不存在")?
                    .delta,
            },
            Row::Field => {
                retime(&mut next.field.as_mut().context("没有风场")?.path)?;
                MotionEdit::Field {
                    motion: self.motion,
                    field: next.field,
                }
            }
            Row::Instance(i) => {
                let layer = &app.doc["emitters"][i];
                let mut flex = stroke(layer).and_then(|s| s.flex).context("缺少本笔修正")?;
                retime(&mut flex.keys)?;
                MotionEdit::Local {
                    layer: layer["id"].as_str().context("笔触无 ID")?.into(),
                    flex: Some(flex),
                }
            }
        };
        edit(app, &[op])?;
        app.finish_edit();
        app.jump(self.dest);
        Ok(())
    }
}

struct Track {
    kind: Row,
    label: String,
    keys: Vec<u32>,
    release: Option<u32>,
    color: Color32,
    curve: Vec<mcfx::effect::stroke::StrokePose>,
}
const BLUE: Color32 = Color32::from_rgb(117, 189, 248);
impl Desk {
    pub(in crate::studio::pen) fn tracks(
        &mut self,
        app: &mut Studio,
        ui: &Ui,
        response: &Response,
        bar: Rect,
        duration: u32,
    ) {
        let r = response.rect;
        let paint = ui.painter_at(r);
        let font = FontId::proportional(12.);
        let list = motions(&app.doc).unwrap_or_default();
        let Some(m) = list
            .iter()
            .find(|m| m.id == self.active)
            .or_else(|| list.first())
        else {
            paint.text(
                bar.center(),
                Align2::CENTER_CENTER,
                "新建或提取一个动作后，可以在这里移动共享帧和离枝标记",
                font,
                DIM,
            );
            return;
        };
        let view = app.tools.view;
        let x = |t| view.x(t, bar.left(), bar.width());
        let time = |p: Pos2| view.time(p.x, bar.left(), bar.width()).min(duration - 1);
        let mut rows = vec![Track {
            kind: Row::Shared,
            label: "共享帧".into(),
            keys: m.keys.iter().map(|k| k.tick).collect(),
            release: None,
            color: MINT,
            curve: vec![],
        }];
        if let Some(z) = &m.field {
            rows.push(Track {
                kind: Row::Field,
                label: "风场路径".into(),
                keys: z.path.iter().map(|k| k.tick).collect(),
                release: None,
                color: BLUE,
                curve: vec![],
            });
        }
        let pinned = rows.len();
        let layers = app.doc["emitters"].as_array().unwrap();
        let linked: Vec<_> = layers
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l["source"]["settings"]["drives"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|d| d["motion"] == m.id))
            })
            .collect();
        let n = ((r.height() - 20.) / 20.) as usize;
        let visible = n.saturating_sub(pinned);
        if self
            .reveal
            .as_ref()
            .is_none_or(|(id, i)| id != &m.id || *i != app.selected)
        {
            self.reveal = Some((m.id.clone(), app.selected));
            if let Some(row) = linked.iter().position(|&(i, _)| i == app.selected) {
                self.top = self.top.min(row).max((row + 1).saturating_sub(visible));
            }
        }
        let dy = ui.input(|i| i.raw_scroll_delta.y);
        if response.hovered() && ui.input(|i| i.modifiers.is_none()) && dy.abs() > 0.01 {
            self.top = self.top.saturating_add_signed(if dy > 0. { -1 } else { 1 });
        }
        self.top = self.top.min(linked.len().saturating_sub(visible));
        // Same scale across visible rows. A two-pixel step bounds preview cost
        // even on projects with very long source clocks.
        let n = (view.len() - 1).min((bar.width() / 2.).clamp(1., 512.) as u32);
        let ticks: Vec<_> = (0..=n)
            .map(|i| view.first + i * (view.len() - 1) / n.max(1))
            .collect();
        for &(i, l) in linked.iter().skip(self.top).take(visible) {
            let release = l["id"]
                .as_str()
                .and_then(|id| app.effect.stroke_release(id));
            rows.push(Track {
                kind: Row::Instance(i),
                label: layer_name(l).chars().take(8).collect(),
                keys: l["source"]["settings"]["flex"]["keys"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|k| k["tick"].as_u64().map(|n| n as u32))
                    .collect(),
                release,
                color: if i == app.selected { MINT } else { DIM },
                curve: l["id"]
                    .as_str()
                    .and_then(|key| app.effect.stroke_trace(key, &ticks))
                    .unwrap_or_default(),
            });
        }
        let count = linked.len();
        let p = response.interact_pointer_pos();
        let (start, release, down, cancel) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.primary_down(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        if cancel
            || self.key_drag.as_ref().is_some_and(|mv| {
                mv.rect != r
                    || mv.motion != m.id
                    || mv.revision != app.snapshot
                    || !down && !release
            })
        {
            self.key_drag = None;
        } else if self.drawing.is_none() {
            if start
                && response.contains_pointer()
                && let Some(p) = p
            {
                let row = (p.y >= r.top() + 20.)
                    .then(|| rows.get(((p.y - r.top() - 20.) / 20.) as usize))
                    .flatten();
                if let Some(row) = row {
                    match row.kind {
                        Row::Instance(i) => {
                            app.edit_pen_layer(i);
                            self.tool = Tool::Instance;
                        }
                        Row::Field => self.tool = Tool::Field,
                        Row::Shared => self.tool = Tool::Shared,
                    }
                }
                if p.x >= bar.left() - 5. {
                    if let Some(row) = row
                        && let Some(&t) = row
                            .keys
                            .iter()
                            .filter(|&&t| view.contains(t) && (x(t) - p.x).abs() < 7.)
                            .min_by(|&&a, &&b| (x(a) - p.x).abs().total_cmp(&(x(b) - p.x).abs()))
                    {
                        app.jump(t);
                        self.key_drag = Some(Move {
                            row: row.kind,
                            motion: m.id.clone(),
                            old: t,
                            dest: t,
                            rect: r,
                            revision: app.snapshot.clone(),
                            start: p.x,
                        });
                    } else if let Some(at) = row
                        .and_then(|v| v.release)
                        .filter(|&t| (x(t) - p.x).abs() < 7.)
                    {
                        app.jump(at)
                    } else {
                        app.jump(time(p))
                    }
                }
            }
            if let Some(mv) = &mut self.key_drag {
                if let Some(p) = p
                    && ((p.x - mv.start).abs() > 2. || mv.dest != mv.old)
                {
                    mv.dest = time(pos2(x(mv.old) + p.x - mv.start, p.y));
                }
                if release
                    && let Some(mv) = self.key_drag.take()
                    && let Err(e) = mv.finish(app, m)
                {
                    app.message = format!("移帧失败 · {e:#}");
                }
            } else if response.dragged()
                && let Some(p) = p.filter(|p| bar.contains(*p))
            {
                app.jump(time(p));
            }
        }
        paint.text(
            r.left_top() + vec2(6., 10.),
            Align2::LEFT_CENTER,
            if count > 0 && visible > 0 {
                format!(
                    "笔触 {}-{} / {}",
                    self.top + 1,
                    (visible + self.top).min(count),
                    count
                )
            } else {
                format!("笔触 {count}")
            },
            font.clone(),
            DIM,
        );
        let step = view
            .len()
            .div_ceil(((bar.width() / 65.) as u32).max(1))
            .max(1);
        for t in (view.first..=view.end).step_by(step as usize) {
            paint.vline(x(t), r.y_range(), (1., Color32::from_white_alpha(25)));
            paint.text(
                pos2(x(t), r.top() + 10.),
                Align2::CENTER_CENTER,
                t,
                font.clone(),
                DIM,
            );
        }
        let clip = paint.with_clip_rect(bar.expand(5.));
        let scale = rows
            .iter()
            .flat_map(|r| &r.curve)
            .map(|p| p.bend)
            .fold(0.01_f64, f64::max);
        if let Some(pos) = response.hover_pos().filter(|p| bar.contains(*p)) {
            let at = time(pos);
            if pos.y >= r.top() + 20.
                && let Some(item) = rows.get(((pos.y - r.top() - 20.) / 20.) as usize)
                && let Row::Instance(i) = item.kind
                && let Some(id) = app.doc["emitters"][i]["id"].as_str()
                && let Some(trace) = app.effect.stroke_trace(id, &[at])
            {
                response.clone().on_hover_text(format!(
                    "{}  t{} · 梢点弯曲 {:.3} 格，已扣除整体运动",
                    item.label, at, trace[0].bend
                ));
            }
        }
        for (i, row) in rows.iter().enumerate() {
            let y = r.top() + 30. + i as f32 * 20.;
            if row.kind == Row::Instance(app.selected) {
                paint.rect_filled(
                    Rect::from_min_max(pos2(r.left(), y - 9.), pos2(r.right(), y + 9.)),
                    0.,
                    MINT.gamma_multiply(0.1),
                );
            }
            paint.text(
                pos2(r.left() + 6., y),
                Align2::LEFT_CENTER,
                &row.label,
                font.clone(),
                row.color,
            );
            clip.hline(bar.x_range(), y, (1., row.color.gamma_multiply(0.25)));
            if row.curve.len() > 1 {
                let points = row
                    .curve
                    .iter()
                    .map(|p| pos2(x(p.tick), y + 6. - 12. * (p.bend / scale) as f32))
                    .collect();
                clip.add(Shape::line(points, (1.4, row.color.gamma_multiply(0.85))));
            }
            if row.kind == Row::Shared {
                let max = m
                    .keys
                    .iter()
                    .map(|k| k.delta[0].abs())
                    .fold(0.001f64, f64::max);
                let n = (bar.width() / 3.).clamp(2., 550.) as usize;
                clip.add(Shape::line(
                    (0..=n)
                        .map(|i| {
                            let u = i as f32 / n as f32;
                            let t = f64::from(view.first)
                                + f64::from(view.end - view.first) * f64::from(u);
                            pos2(
                                bar.left() + u * bar.width(),
                                y - 7. * (m.value(t)[0] / max) as f32,
                            )
                        })
                        .collect(),
                    (1.5, MINT.gamma_multiply(0.65)),
                ));
            }
            for &from in &row.keys {
                let moving = self
                    .key_drag
                    .as_ref()
                    .filter(|mv| mv.row == row.kind && mv.old == from);
                let t = moving.map_or(from, |d| d.dest);
                if !view.contains(t) {
                    continue;
                }
                let p = pos2(x(t), y);
                let mark = row.kind == Row::Shared && m.markers.values().any(|&t| t == from);
                clip.add(Shape::convex_polygon(
                    vec![
                        p + vec2(0., -6.),
                        p + vec2(5., 0.),
                        p + vec2(0., 6.),
                        p - vec2(5., 0.),
                    ],
                    if moving.is_some() {
                        Color32::WHITE
                    } else if mark {
                        GOLD
                    } else {
                        row.color
                    },
                    (1., INK),
                ));
                if let Some((label, _)) = m.markers.iter().find(|&(_, v)| mark && *v == from) {
                    clip.text(
                        p + vec2(8., -2.),
                        Align2::LEFT_CENTER,
                        label,
                        font.clone(),
                        GOLD,
                    );
                }
                if moving.is_some() {
                    clip.text(
                        p - vec2(5., 6.),
                        Align2::RIGHT_BOTTOM,
                        t,
                        font.clone(),
                        Color32::WHITE,
                    );
                }
            }
            if let Some(t) = row.release.filter(|&n| view.contains(n)) {
                clip.circle_filled(pos2(x(t), y), 4., GOLD);
            }
        }
        if view.contains(app.tick) {
            clip.vline(x(app.tick), bar.y_range(), (1.4, Color32::WHITE));
        }
    }
}
