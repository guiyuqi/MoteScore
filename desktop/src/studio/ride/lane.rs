use super::*;
use egui::{Align2, Color32, FontId, Sense, pos2, vec2};
pub(in crate::studio) struct Delay {
    before: Vec<u8>,
    event: String,
    key: String,
    original: u32,
    start: u32,
    down: u32,
}

impl Studio {
    pub(in crate::studio) fn ride_lane(&mut self, ui: &mut Ui, height: f32, n: u32) {
        self.time_tools(ui, n - 1, false);
        if self.ride.page == Page::Component {
            return self.component_lane(ui, height, n);
        }
        if self.ride.signal.open {
            return self.signal_lane(ui, height, n);
        }
        let Some(mut r) = self.current_ride() else {
            self.ride.retime = None;
            ui.label("提取共同位移，或新建轨迹后在此调整路径帧。");
            return;
        };
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        #[cfg(test)]
        {
            self.ride.lane_rect = Some(rect);
        }
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 6, super::super::INK);
        let left = rect.left() + 71.;
        let w = (rect.right() - left - 16.).max(10.);
        self.tools.wheel(ui, rect);
        let view = self.tools.view;
        let x = |i| view.x(i, left, w);
        let time = |p: egui::Pos2| view.time(p.x, left, w).min(n - 1);
        let y = |f: f32| rect.top() + f * height;
        let gold = Color32::from_rgb(252, 190, 101);
        if let Some(asset) = resp.dnd_release_payload::<super::clips::DropAsset>() {
            self.place_response_asset(&asset);
            return;
        }
        if self.ride.events
            && self.ride.page == Page::Clips
            && let Some(clip) = self.current_clip()
        {
            self.ride.delay = None;
            self.clip_bars(ui, &resp, n, clip);
            return;
        }
        self.ride.slide = None;
        if self.ride.events
            && self.ride.page == Page::Score
            && let Ok(c) =
                serde_json::from_value::<Response>(self.doc["responses"][self.ride.cue].clone())
            && c.source == r.id
            && c.repeat.is_some()
        {
            self.instance_bars(ui, &resp, c, n);
            return;
        }
        self.ride.delay = None;
        for (at, name, col) in [
            (0.24, "速度", DIM),
            (0.57, "路径帧", MINT),
            (0.84, "响应", gold),
        ] {
            paint.text(
                pos2(rect.left() + 10., y(at)),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(12.),
                col,
            );
            if at > 0.5 {
                paint.hline(left..=left + w, y(at), (1., col.gamma_multiply(0.25)));
            }
        }
        let plot = paint.with_clip_rect(egui::Rect::from_x_y_ranges(
            (left - 7.)..=left + w + 7.,
            rect.y_range(),
        ));
        let speed = |t| {
            let path = &self.effect.ride_plan;
            let point = |j| path.position(&r.id, j).unwrap_or_default();
            point(t)
                .into_iter()
                .zip(point(t.saturating_sub(1)))
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                .sqrt() as f32
        };
        let step = (view.len() as f32 / w).ceil().max(1.) as usize;
        let graph: Vec<_> = (view.first..=view.end.min(n - 1))
            .step_by(step)
            .map(|t| (t, speed(t)))
            .collect();
        let peak = graph.iter().map(|p| p.1).fold(0.001, f32::max);
        plot.add(egui::Shape::line(
            graph
                .into_iter()
                .map(|(t, v)| pos2(x(t), y(0.4 - v / peak * 0.29)))
                .collect(),
            (1.2, MINT.gamma_multiply(0.68)),
        ));
        let mut events = Vec::new();
        let mut last_label = f32::NEG_INFINITY;
        for (i, cue) in self.effect.ride_plan.cues.iter().enumerate() {
            if self.doc["responses"][i]["source"] != r.id {
                continue;
            }
            for hit in self
                .effect
                .ride_plan
                .instances
                .iter()
                .filter(|h| h.event == cue.id)
            {
                let color = if hit.active { gold } else { DIM };
                let t = hit.contact.tick;
                let start = hit.start;
                let (a, b) = (x(t), x(start));
                plot.hline(a.min(b)..=a.max(b), y(0.84), (2., color));
                plot.circle_stroke(pos2(a, y(0.84)), 5., (1.5, color));
                plot.circle_filled(pos2(b, y(0.84)), 4., color);
                if b >= last_label + 45. {
                    plot.text(
                        pos2(b + 8., y(0.84)),
                        Align2::LEFT_CENTER,
                        format!("{start}t"),
                        FontId::monospace(11.),
                        color,
                    );
                    last_label = b;
                }
                events.push((i, t, start, hit.key.clone()));
            }
        }
        let nearest = |p: egui::Pos2| {
            r.keys
                .iter()
                .enumerate()
                .map(|(i, k)| (i, p.distance(pos2(x(k.tick), y(0.57)))))
                .filter(|v| v.1 < 10.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|v| v.0)
        };
        if ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape))
            || self.ride.retime.as_ref().is_some_and(|(i, _, id, at)| {
                r.id != *id || r.keys.get(*i).is_none_or(|k| k.tick != *at)
            })
        {
            self.ride.retime = None;
        }
        if resp.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            self.ride.retime =
                nearest(p).map(|i| (i, r.keys[i].tick, r.id.clone(), r.keys[i].tick));
        }
        if let Some(p) = resp.interact_pointer_pos() {
            let t = time(p);
            if resp.secondary_clicked() {
                if let Some(i) = nearest(p)
                    && r.keys.len() > 2
                {
                    self.ride_apply(vec![Edit::RemoveKey {
                        track: r.id.clone(),
                        tick: r.keys[i].tick,
                    }]);
                }
            } else if resp.double_clicked() && (p.y - y(0.57)).abs() < 12. && nearest(p).is_none() {
                self.insert_ride_key(t);
            } else if resp.clicked() {
                if let Some(i) = nearest(p) {
                    self.ride.key = i;
                    self.ride.events = false;
                    self.ride.members = false;
                    self.jump(r.keys[i].tick);
                } else if let Some((i, t, key)) = events
                    .iter()
                    .flat_map(|(i, a, b, key)| [(*i, *a, key), (*i, *b, key)])
                    .filter(|&(_, j, _)| p.distance(pos2(x(j), y(0.84))) <= 10.)
                    .min_by_key(|&(i, j, _)| {
                        (
                            ((p.x - x(j)).abs() * 1000.).round() as u32,
                            self.ride.events && i <= self.ride.cue,
                            i,
                        )
                    })
                {
                    self.ride.cue = i;
                    self.ride.events = true;
                    self.ride.instance = key.clone();
                    self.ride.page = if self.doc["responses"][i]["repeat"].is_object() {
                        Page::Score
                    } else {
                        Page::Cue
                    };
                    self.jump(t.min(n - 1));
                } else {
                    self.jump(t);
                }
            } else if let Some((i, tick, ..)) = &mut self.ride.retime
                && *i < r.keys.len()
            {
                let low = if *i == 0 { 0 } else { r.keys[*i - 1].tick + 1 };
                let high = r.keys.get(*i + 1).map_or(n - 1, |k| k.tick - 1);
                *tick = t.clamp(low, high);
            } else if resp.dragged() {
                self.jump(t);
            }
        }
        if resp.drag_stopped()
            && let Some((i, t, ..)) = self.ride.retime.take()
            && i < r.keys.len()
            && t != r.keys[i].tick
        {
            let old_tick = r.keys[i].tick;
            r.keys[i].uid.get_or_insert(old_tick);
            r.keys[i].tick = t;
            if self.ride_apply(vec![Edit::Retime {
                track: r.id.clone(),
                tick: old_tick,
                to: t,
            }]) {
                self.ride.key = i;
                self.jump(t);
            }
        }
        for (i, k) in r.keys.iter().enumerate() {
            let active = self.ride.key == i;
            let t = self
                .ride
                .retime
                .as_ref()
                .filter(|a| a.0 == i)
                .map_or(k.tick, |a| a.1);
            plot.circle_filled(
                pos2(x(t), y(0.57)),
                if active { 5. } else { 3.5 },
                if active { Color32::WHITE } else { MINT },
            );
            if active {
                plot.text(
                    pos2(x(t) + 8., y(0.57) - 4.),
                    Align2::LEFT_BOTTOM,
                    format!("{t}t"),
                    FontId::monospace(11.),
                    MINT,
                );
            }
        }
        plot.vline(x(self.tick), rect.y_range(), (1., Color32::WHITE));
    }
}
impl Studio {
    fn instance_bars(&mut self, ui: &mut Ui, resp: &egui::Response, mut c: Response, n: u32) {
        let rect = resp.rect;
        let left = rect.left() + 71.;
        let w = (rect.right() - left - 16.).max(10.);
        let view = self.tools.view;
        let x = |i| view.x(i, left, w);
        let time = |p: egui::Pos2| view.time(p.x, left, w).min(n - 1);
        let paint = ui.painter_at(rect);
        let plot = paint.with_clip_rect(egui::Rect::from_x_y_ranges(
            (left - 7.)..=left + w + 7.,
            rect.y_range(),
        ));
        let hits = self
            .effect
            .ride_plan
            .instances
            .iter()
            .filter(|h| h.event == c.id)
            .cloned()
            .collect::<Vec<_>>();
        if hits.is_empty() {
            self.ride.delay = None;
            paint.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "此响应尚未触发",
                FontId::proportional(14.),
                DIM,
            );
            return;
        }
        let current = hits
            .iter()
            .position(|h| h.key == self.ride.instance)
            .unwrap_or_else(|| {
                hits.iter()
                    .enumerate()
                    .min_by_key(|(_, h)| h.contact.tick.abs_diff(self.tick))
                    .unwrap()
                    .0
            });
        let visible = ((rect.height() / 25.).floor() as usize).clamp(1, hits.len());
        let first = current
            .saturating_sub(visible / 2)
            .min(hits.len() - visible);
        let row_height = rect.height() / visible as f32;
        let Some(layer) = self.doc["emitters"]
            .as_array()
            .and_then(|v| v.iter().find(|e| e["id"] == c.target))
        else {
            return;
        };
        let schedule = &layer["schedule"];
        let begin = schedule["start_tick"]
            .as_u64()
            .or_else(|| schedule["at_tick"].as_u64())
            .unwrap_or(0) as u32;
        let end = schedule["end_tick"]
            .as_u64()
            .map_or(begin + 1, |v| v as u32);
        let gold = Color32::from_rgb(255, 197, 105);
        if ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape))
            || self.ride.delay.as_ref().is_some_and(|g| {
                g.before != self.snapshot || g.event != c.id || self.ride.instance != g.key
            })
        {
            self.ride.delay = None;
        }
        if let Some(p) = resp.interact_pointer_pos()
            && let Some(g) = &mut self.ride.delay
        {
            let lo = g.original.saturating_sub(256);
            let hi = (g.original + 256).min(n - 1).max(lo);
            g.start = (g.original as i64 + time(p) as i64 - g.down as i64)
                .clamp(lo as i64, hi as i64) as u32;
        }
        for (row, h) in hits.iter().skip(first).take(visible).enumerate() {
            let y = rect.top() + row_height * (row as f32 + 0.5);
            let color = if !h.active {
                DIM
            } else if first + row == current {
                gold
            } else {
                MINT
            };
            let draft = self.ride.delay.as_ref().filter(|g| g.key == h.key);
            let at = draft.map_or(h.start, |g| g.start);
            let shift = |dt: i32| x((at as i32 + dt).clamp(0, n as i32) as u32);
            let start = shift(h.motion.offset(begin as i32 - c.at as i32, h.span));
            let last = if h.span == 0 {
                end as i32 - c.at as i32
            } else {
                h.motion.offset(h.span as i32, h.span) + 1
            };
            let bar = egui::Rect::from_min_max(
                pos2(start, y - 8.),
                pos2(shift(last).max(start + 5.), y + 8.),
            );
            paint.text(
                pos2(rect.left() + 9., y),
                Align2::LEFT_CENTER,
                format!("第 {} 次", h.occurrence),
                FontId::proportional(12.),
                color,
            );
            plot.rect_filled(bar, 3., color.gamma_multiply(0.32));
            plot.hline(
                x(h.contact.tick).min(x(at))..=x(h.contact.tick).max(x(at)),
                y,
                (1., color),
            );
            plot.circle_stroke(pos2(x(h.contact.tick), y), 6., (1.5, color));
            plot.circle_filled(pos2(x(at), y), 3., color);
            plot.text(
                pos2(x(at) + 10., y),
                Align2::LEFT_CENTER,
                format!("{at}t  ·  {} 点", h.assigned),
                FontId::proportional(12.),
                color,
            );
            let near =
                |p: egui::Pos2| bar.expand(2.).contains(p) || pos2(x(at), y).distance(p) <= 9.;
            if resp.drag_started()
                && let Some(p) = ui.input(|i| i.pointer.press_origin())
                && near(p)
            {
                self.running = false;
                self.ride.instance = h.key.clone();
                self.ride.delay = Some(Delay {
                    before: self.snapshot.clone(),
                    event: c.id.clone(),
                    key: h.key.clone(),
                    original: h.start,
                    start: h.start,
                    down: time(p),
                });
            } else if let Some(p) = resp.interact_pointer_pos()
                && (resp.clicked() || resp.double_clicked())
                && (p.y - y).abs() < row_height * 0.5
            {
                self.ride.instance = h.key.clone();
                if resp.double_clicked() && near(p) {
                    self.open_response_layer(&c);
                    return;
                }
                let dest = if (p.x - x(h.contact.tick)).abs() < 6. {
                    h.contact.tick
                } else if near(p) || p.x < left {
                    at.min(n - 1)
                } else {
                    time(p)
                };
                self.jump(dest);
            }
        }
        if resp.drag_stopped()
            && let Some(g) = self.ride.delay.take()
            && g.start != g.original
            && let Some(batch) = &mut c.repeat
        {
            let e = super::score::edit_for(batch, &g.key);
            e.transform.delay =
                (e.transform.delay + g.start as i32 - g.original as i32).clamp(-256, 256);
            self.ride_apply(vec![Edit::Instance {
                id: c.id,
                edit: e.clone(),
            }]);
        }
        plot.vline(x(self.tick), rect.y_range(), (1., Color32::WHITE));
    }
}
