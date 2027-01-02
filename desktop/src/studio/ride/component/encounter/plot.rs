//! Compact strip in place of the component clock while inspecting a meeting.
//! Filtering to a peak never changes the studio's working time range.
use super::*;
use controls::{describe, percent};
use egui::{Sense, pos2};

fn paint_risk(plot: &egui::Painter, frame: &Value, r: Rect) {
    let risks = [("space", RED), ("overlap", GOLD), ("trail", BLUE)];
    let mut strongest = 0.;
    let mut tint = DIM;
    for (key, color) in risks {
        if let Some(v) = frame[key].as_f64()
            && v > strongest
        {
            strongest = v;
            tint = color;
        }
    }
    if strongest > 0. {
        if frame["allowed"] == true {
            tint = PURPLE;
        }
        let size = strongest.sqrt() as f32;
        let height = (r.height() * size).clamp(2., r.height().max(2.));
        let band = Rect::from_min_max(pos2(r.left(), r.bottom() - height), r.max);
        plot.rect_filled(band, 0, tint.gamma_multiply(0.6 + size * 0.4));
    }
}

impl Studio {
    pub(in crate::studio) fn encounter_open(&self) -> bool {
        self.ride_open() && self.ride.page == Page::Component && self.ride.component.encounter.open
    }
    pub(in crate::studio::ride::component) fn encounter_lane(
        &mut self,
        ui: &mut Ui,
        height: f32,
        n: u32,
    ) {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        hit(response.clone(), "交会时间条");
        let left = r.left() + 80.;
        let w = (r.right() - left - 8.).max(1.);
        self.tools.wheel(
            ui,
            Rect::from_min_max(pos2(left, r.top()), pos2(left + w, r.bottom())),
        );
        let view = self.tools.view;
        let x = |t| view.x(t, left, w);
        let at = |p: Pos2| view.time(p.x, left, w).min(n - 1);
        let p = ui.painter_at(r);
        p.rect_filled(r, 5, Color32::from_rgb(18, 26, 38));
        let plot = p.with_clip_rect(Rect::from_min_max(pos2(left, r.top()), r.max));
        let font = FontId::proportional(12.);
        let top = r.top() + 17.;
        let count = (view.len() - 1).clamp(1, 6);
        for k in 0..=count {
            let t = view.first + k * (view.len() - 1) / count;
            plot.vline(x(t), r.y_range(), (1., DIM.gamma_multiply(0.18)));
            let last = k == count;
            plot.text(
                pos2(x(t) + if last { -3. } else { 3. }, r.top() + 9.),
                if last {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                },
                t.to_string(),
                font.clone(),
                DIM,
            );
        }
        let Some(s) = self.ride.component.encounter.current(self) else {
            return;
        };
        let band = ((height - 19.) / 3.).max(3.);
        let row = |i: usize| top + band * (i as f32 + 0.5);
        let caption = |i: usize, name: &str, c| {
            p.text(
                pos2(r.left() + 7., row(i)),
                Align2::LEFT_CENTER,
                name,
                font.clone(),
                c,
            );
            plot.hline(
                left..=left + w,
                row(i) + band * 0.44,
                (0.6, DIM.gamma_multiply(0.35)),
            );
        };
        let sample_w = (w / view.len().saturating_sub(1).max(1) as f32).max(1.0);
        let pointer = response.hover_pos().filter(|q| q.x >= left);
        let mut hover = None;
        if s.edit_frames {
            caption(0, "关键帧", MINT);
            caption(1, "偏移", GOLD);
            caption(2, "侧倾", BLUE);
            let doc = &self.doc["components"][self.ride.component.row];
            if let Some(i) = self.ride.component.copy.checked_sub(1)
                && let Some(id) = doc["instances"][i]["id"].as_str()
                && let Ok(keys) = serde_json::from_value::<Vec<solver::Key>>(
                    doc["encounter"]["tracks"][id].clone(),
                )
            {
                for k in &keys {
                    plot.circle_filled(pos2(x(k.tick), row(0)), 3., MINT);
                }
                let step = view.len().div_ceil(1024) as usize;
                let mut offsets = Vec::new();
                let mut bank = Vec::new();
                for t in (view.first..=view.end).step_by(step) {
                    let (v, b) = solver::sample(&keys, t);
                    let f = v.iter().map(|a| a * a).sum::<f64>().sqrt() / s.saved.limit.max(0.001);
                    offsets.push(pos2(x(t), row(1) + band * (0.4 - 0.8 * f as f32)));
                    bank.push(pos2(x(t), row(2) - band * 0.4 * b as f32 / 60.));
                }
                plot.add(egui::Shape::line(offsets, (1.5, GOLD)));
                plot.add(egui::Shape::line(bank, (1.5, BLUE)));
            }
        } else {
            caption(0, "规则", MINT);
            for (i, rule) in s.draft.rules.iter().enumerate() {
                let color = if rule.kind == "allow" { PURPLE } else { MINT };
                plot.rect_filled(
                    Rect::from_min_max(
                        pos2(x(rule.start) - sample_w * 0.5, row(0) - band * 0.34),
                        pos2(x(rule.end) + sample_w * 0.5, row(0) + band * 0.34),
                    ),
                    2,
                    color.gamma_multiply(if i == s.active { 0.72 } else { 0.25 }),
                );
            }
            let manual = s
                .comparison
                .as_ref()
                .is_some_and(|r| r.action == Action::Manual);
            caption(1, "工程稿", if s.preview { DIM } else { Color32::WHITE });
            caption(
                2,
                if manual { "手动稿" } else { "试算稿" },
                if s.preview { Color32::WHITE } else { DIM },
            );
            if let Some(review) = &s.comparison {
                for (j, key) in ["before", "after"].into_iter().enumerate() {
                    let Some(frames) = review.report[key]["frames"].as_array() else {
                        continue;
                    };
                    for t in view.first..=view.end.min(n - 1) {
                        let Some(frame) = frames.get(t as usize) else {
                            continue;
                        };
                        let area = Rect::from_center_size(
                            pos2(x(t), row(j + 1)),
                            vec2(sample_w, band * 0.85),
                        );
                        paint_risk(&plot, frame, area);
                    }
                    if let Some(q) = pointer.filter(|q| (q.y - row(j + 1)).abs() <= band * 0.5)
                        && let Some(f) = frames.get(at(q) as usize)
                    {
                        hover = Some(format!(
                            "第 {} 刻　{}\n空间 {}　投影 {}　余辉 {}",
                            at(q),
                            describe(f),
                            percent(&f["space"]),
                            percent(&f["overlap"]),
                            percent(&f["trail"])
                        ));
                    }
                }
            } else {
                plot.text(
                    pos2(left + 5., row(1)),
                    Align2::LEFT_CENTER,
                    "点「诊断轮廓」查看拥挤时段",
                    font,
                    DIM,
                );
            }
        }
        plot.vline(x(self.tick), r.y_range(), (1., Color32::WHITE));
        if (response.clicked() || response.dragged())
            && let Some(q) = response.interact_pointer_pos()
            && q.x >= left
        {
            let t = at(q);
            let rule = if !s.edit_frames && (q.y - row(0)).abs() < band * 0.5 {
                s.draft
                    .rules
                    .iter()
                    .position(|v| (v.start..=v.end).contains(&t))
            } else {
                None
            };
            if let Some(i) = rule
                && let Some(state) = &mut self.ride.component.encounter.state
            {
                state.active = i;
            }
            self.jump(t);
        }
        if let Some(text) = hover {
            response.on_hover_text(text);
        }
    }
}
