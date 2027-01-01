//! Each touch has an independent row. Expanding the active one reserves child
//! lanes underneath it so overlapping tails never steal the next touch.
use super::*;
use eframe::egui::{Align2, Color32, FontId, pos2};
pub(in crate::studio::ride) struct Slide {
    before: Vec<u8>,
    clip: String,
    key: String,
    layer: Option<String>,
    down: u32,
    delta: i32,
    stretch: Option<(f64, i32)>,
}
struct Bar {
    title: String,
    key: String,
    layer: Option<usize>,
    contact: u32,
    start: i32,
    end: i32,
    points: u32,
    trimmed: bool,
}
impl Studio {
    fn bars(&self, clip: &Clip, focus: &str, capacity: usize) -> Vec<Bar> {
        let rules: Vec<_> = clip
            .events
            .iter()
            .filter_map(|e| {
                let rows = self.doc["responses"].as_array()?;
                let j = rows.iter().position(|v| v["id"] == *e)?;
                let rule = &rows[j];
                let layer = self.doc["emitters"]
                    .as_array()?
                    .iter()
                    .find(|v| v["id"] == rule["target"])?;
                let s = &layer["schedule"];
                let at = rule["at"].as_i64()? as i32;
                let start = s["start_tick"]
                    .as_i64()
                    .or_else(|| s["at_tick"].as_i64())
                    .unwrap_or(0) as i32;
                let end = s["end_tick"].as_i64().map_or(start + 1, |x| x as i32);
                let text = label(layer);
                let title = text
                    .split('·')
                    .next()
                    .unwrap_or(&text)
                    .trim()
                    .chars()
                    .take(4)
                    .collect::<String>();
                Some((j, e, start - at, end - at, title))
            })
            .collect();
        let plan = &self.effect.ride_plan.instances;
        let hits = plan
            .iter()
            .filter(|h| h.event == clip.events[0] && !clip.detached.contains(&h.key))
            .collect::<Vec<_>>();
        if hits.is_empty() {
            return vec![];
        }
        let index = hits.iter().position(|i| i.key == focus).unwrap_or_else(|| {
            hits.iter()
                .enumerate()
                .min_by_key(|(_, h)| h.contact.tick.abs_diff(self.tick))
                .unwrap()
                .0
        });
        let mut children = if self.ride.rack.expanded {
            rules.len().min(capacity - 1)
        } else {
            0
        };
        if hits.len() > 1 {
            children = children.min(capacity.saturating_sub(2));
        }
        let groups = (capacity - children).min(hits.len());
        let skip = index.saturating_sub(groups / 2).min(hits.len() - groups);
        let mut visible = vec![];
        for h in hits.iter().skip(skip).take(groups) {
            let mut parts = vec![];
            for (j, e, start, end, title) in &rules {
                if let Some(child) = plan.iter().find(|c| c.event == **e && c.key == h.key) {
                    parts.push(Bar {
                        title: title.clone(),
                        key: h.key.clone(),
                        layer: Some(*j),
                        contact: h.contact.tick,
                        start: child.start as i32 + child.motion.offset(*start, child.span),
                        end: child.start as i32
                            + if child.span == 0 {
                                *end
                            } else {
                                child.motion.offset(child.span as i32, child.span) + 1
                            },
                        points: child.assigned,
                        trimmed: !child.active || child.clipped || child.assigned < child.limit,
                    });
                }
            }
            if parts.is_empty() {
                continue;
            }
            visible.push(Bar {
                title: format!("第 {} 次", h.occurrence),
                key: h.key.clone(),
                layer: None,
                contact: h.contact.tick,
                start: parts.iter().map(|p| p.start).min().unwrap(),
                end: parts.iter().map(|p| p.end).max().unwrap(),
                points: parts.iter().map(|p| p.points).sum(),
                trimmed: parts.iter().any(|p| p.trimmed),
            });
            if h.key == hits[index].key && children > 0 {
                let center = parts
                    .iter()
                    .position(|p| p.layer == Some(self.ride.cue))
                    .unwrap_or(0);
                let skip = center
                    .saturating_sub(children / 2)
                    .min(parts.len().saturating_sub(children));
                visible.extend(parts.into_iter().skip(skip).take(children));
            }
        }
        visible
    }
    pub(in crate::studio::ride) fn clip_bars(
        &mut self,
        ui: &mut Ui,
        resp: &egui::Response,
        n: u32,
        clip: Clip,
    ) {
        let rect = resp.rect;
        let left = rect.left() + 71.;
        let width = (rect.right() - left - 16.).max(1.);
        let view = self.tools.view;
        let x = |t| view.x(t, left, width);
        let time = |p: egui::Pos2| view.time(p.x, left, width).min(n - 1);
        let draw = ui.painter_at(rect);
        let plot = draw.with_clip_rect(egui::Rect::from_x_y_ranges(
            (left - 5.)..=rect.right(),
            rect.y_range(),
        ));
        let bars = self.bars(
            &clip,
            &self.ride.instance,
            (rect.height() / 16.5).floor().max(1.) as usize,
        );
        if bars.is_empty() {
            draw.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "片段尚未触发 · 请检查轨迹与挂点",
                FontId::proportional(13.),
                DIM,
            );
            self.ride.slide = None;
            return;
        }
        let height = rect.height() / bars.len() as f32;
        if ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape))
            || self.ride.slide.as_ref().is_some_and(|g| {
                g.before != self.snapshot || g.clip != clip.id || g.key != self.ride.instance
            })
        {
            self.ride.slide = None;
        }
        let mouse = resp.interact_pointer_pos();
        if let (Some(g), Some(p)) = (&mut self.ride.slide, mouse) {
            g.delta = (time(p) as i32 - g.down as i32).clamp(-512, 512);
        }
        for (j, b) in bars.iter().enumerate() {
            let y = rect.top() + height * (j as f32 + 0.5);
            let active = b.key == self.ride.instance;
            let color = if b.trimmed {
                Color32::from_rgb(252, 173, 110)
            } else if b.layer.is_some() {
                Color32::from_rgb(130, 188, 247)
            } else {
                MINT
            };
            let color = if active {
                color
            } else {
                color.gamma_multiply(0.76)
            };
            let event = b
                .layer
                .and_then(|i| self.doc["responses"][i]["id"].as_str())
                .map(str::to_owned);
            let delta = self
                .ride
                .slide
                .as_ref()
                .filter(|g| g.key == b.key && (g.layer.is_none() || g.layer == event))
                .map_or(0, |g| g.delta);
            let stretching = self
                .ride
                .slide
                .as_ref()
                .is_some_and(|g| g.key == b.key && g.stretch.is_some());
            let pos = |tick: i32| x(tick.clamp(0, n as i32) as u32);
            let begin = pos(if stretching { b.start } else { b.start + delta });
            let end = pos(b.end + delta).max(begin + 6.);
            let can_stretch = b.layer.is_none() && b.end - b.start > 1 && end - begin >= 18.;
            if can_stretch {
                plot.vline(end - 3., y - 5.0..=y + 5., (2., color));
                if let Some(pt) = resp.hover_pos()
                    && (pt.y - y).abs() < 7.
                    && (pt.x - end + 3.).abs() < 5.
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
            }
            let half = (height * 0.5 - 1.).clamp(5., 8.);
            let bar = egui::Rect::from_min_max(pos2(begin, y - half), pos2(end, y + half));
            draw.text(
                pos2(rect.left() + 6., y),
                Align2::LEFT_CENTER,
                &b.title,
                FontId::proportional(12.),
                color,
            );
            plot.rect_filled(
                bar,
                3.,
                color.gamma_multiply(if b.layer.is_some() { 0.19 } else { 0.30 }),
            );
            let t = x(b.contact);
            plot.hline(t.min(begin)..=t.max(begin), y, (1., color));
            plot.circle_stroke(pos2(t, y), 4., (1., color));
            plot.text(
                pos2(begin + 7., y),
                Align2::LEFT_CENTER,
                if stretching {
                    format!("{} 刻 · {} 点", (b.end - b.start + delta).max(1), b.points)
                } else {
                    format!("{}t · {} 点", b.start + delta, b.points)
                },
                FontId::proportional(12.),
                color,
            );
            if resp.drag_started()
                && let Some(p) = ui.input(|i| i.pointer.press_origin())
                && bar.contains(p)
            {
                self.running = false;
                self.ride.instance = b.key.clone();
                self.ride.slide = Some(Slide {
                    before: self.snapshot.clone(),
                    clip: clip.id.clone(),
                    key: b.key.clone(),
                    layer: event,
                    down: time(p),
                    delta: 0,
                    stretch: (can_stretch && p.x >= end - 7.).then(|| {
                        (
                            clip.time_overrides
                                .get(&b.key)
                                .copied()
                                .or(clip.duration)
                                .unwrap_or(1.),
                            b.end - b.start - 1,
                        )
                    }),
                });
            }
            if let Some(p) = mouse
                && (resp.clicked() || resp.double_clicked())
                && (p.y - y).abs() < height * 0.5
            {
                self.ride.instance = b.key.clone();
                let on = p.x < left || bar.expand(2.).contains(p);
                if let Some(i) = b.layer {
                    self.ride.cue = i;
                    if on
                        && resp.double_clicked()
                        && let Ok(rule) =
                            serde_json::from_value::<Response>(self.doc["responses"][i].clone())
                    {
                        self.open_response_layer(&rule);
                        return;
                    }
                } else if on && resp.double_clicked() {
                    self.ride.rack.scope = Scope::Source;
                } else if p.x < left {
                    self.ride.rack.expanded = !self.ride.rack.expanded;
                }
                self.jump(if on {
                    b.start.clamp(0, n as i32 - 1) as u32
                } else {
                    time(p)
                });
            }
        }
        if resp.drag_stopped()
            && let Some(g) = self.ride.slide.take()
            && g.delta != 0
        {
            if let Some((value, span)) = g.stretch {
                let mut c = clip;
                let ratio =
                    (value * f64::from((span + g.delta).max(1)) / f64::from(span)).clamp(0.25, 4.);
                c.time_overrides.insert(g.key, ratio);
                self.ride_apply(vec![Edit::Clip { clip: c }]);
            } else if let Some(id) = g.layer {
                if let Some(mut r) = self.doc["responses"]
                    .as_array()
                    .and_then(|a| a.iter().find(|r| r["id"] == id))
                    .and_then(|v| serde_json::from_value::<Repeat>(v["repeat"].clone()).ok())
                {
                    let edit = super::super::score::edit_for(&mut r, &g.key);
                    edit.transform.delay = (edit.transform.delay + g.delta).clamp(-256, 256);
                    self.ride_apply(vec![Edit::Instance {
                        id,
                        edit: edit.clone(),
                    }]);
                }
            } else {
                let mut edit = entry(&clip, &g.key);
                edit.transform.delay = (edit.transform.delay + g.delta).clamp(-256, 256);
                self.ride_apply(vec![Edit::ClipInstance { id: clip.id, edit }]);
            }
        }
        plot.vline(x(self.tick), rect.y_range(), (1., Color32::WHITE));
    }
}
