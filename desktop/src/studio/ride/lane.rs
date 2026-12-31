use super::*;
use egui::{Align2, Color32, FontId, Sense, pos2, vec2};
impl Studio {
    pub(in crate::studio) fn ride_lane(&mut self, ui: &mut Ui, height: f32, n: u32) {
        self.time_tools(ui, n - 1, false);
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
        for (i, cue) in self.effect.ride_plan.cues.iter().enumerate() {
            if self.doc["responses"][i]["source"] != r.id {
                continue;
            }
            let (Some(hit), Some(start)) = (cue.contact, cue.start) else {
                continue;
            };
            let color = if cue.active { gold } else { DIM };
            plot.hline(x(hit.tick)..=x(start), y(0.84), (2., color));
            plot.circle_stroke(pos2(x(hit.tick), y(0.84)), 5., (1.5, color));
            plot.circle_filled(pos2(x(start), y(0.84)), 4., color);
            plot.text(
                pos2(x(start) + 8., y(0.84)),
                Align2::LEFT_CENTER,
                format!("{}t", start),
                FontId::monospace(11.),
                color,
            );
            events.push((i, hit.tick, start));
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
                } else if let Some((i, t)) = events
                    .iter()
                    .flat_map(|&(i, a, b)| [(i, a), (i, b)])
                    .filter(|&(_, j)| p.distance(pos2(x(j), y(0.84))) <= 10.)
                    .min_by_key(|&(i, j)| {
                        (
                            ((p.x - x(j)).abs() * 1000.).round() as u32,
                            self.ride.events && i <= self.ride.cue,
                            i,
                        )
                    })
                {
                    self.ride.cue = i;
                    self.ride.events = true;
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
            r.keys[i].tick = t;
            if self.ride_apply(vec![Edit::SetTrack { track: r.clone() }]) {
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
