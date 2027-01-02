use super::*;
use egui::pos2;
impl Studio {
    pub(in crate::studio::ride::component) fn trail_lane(&mut self, ui: &mut Ui, h: f32, n: u32) {
        let lane = window::Strip::new(
            self,
            ui,
            h,
            n,
            "余辉时间条",
            ["修正时窗", "工程稿", "修正稿"],
        );
        let d = &mut self.ride.component.trail;
        if n >= 3 && d.job.is_none() {
            let span = (d.q.start, d.q.end);
            match lane.interact(ui, &self.snapshot, &mut d.drag, span, 2, &[]) {
                window::Action::Window(a, b) => {
                    d.set_span(a, b, n);
                    self.running = false;
                    if !(a..=b).contains(&self.tick) {
                        self.jump((a + b) / 2);
                    }
                }
                window::Action::Seek(t) => self.jump(t),
                _ => {}
            }
        }
        let d = &self.ride.component.trail;
        if let Some(r) = &d.review {
            for (i, key) in ["before", "after"].iter().enumerate() {
                let row = i + 1;
                if let Some(readings) = r.report[*key]["series"].as_array() {
                    for v in readings {
                        let t = tick(&v["tick"]);
                        let x = lane.x(t);
                        let y = lane.y(row) + lane.h() * 0.36;
                        let width = lane.dx().max(1.);
                        let total = v["total"].as_f64().unwrap_or_default().clamp(0., 1.);
                        let h = if total > 0. {
                            (total.sqrt() as f32 * lane.h() * 0.76).max(2.)
                        } else {
                            0.
                        };
                        if h > 0. {
                            let fill = |high: f32, c: Color32| {
                                let r = Rect::from_min_max(
                                    pos2(x - width / 2., y - high),
                                    pos2(x + width / 2., y),
                                );
                                lane.paint.rect_filled(r, 0, c);
                            };
                            fill(h, GOLD);
                            let fresh = (v["recent"].as_f64().unwrap_or_default() / total)
                                .clamp(0., 1.) as f32;
                            fill(h * fresh, MINT);
                        }
                        if lane.hover() == Some((row, t)) {
                            lane.hint(format!(
                                "第 {t} 刻 · 遮挡 {}\n近三刻 {} · 更早余辉 {}",
                                pct(&v["total"]),
                                pct(&v["recent"]),
                                pct(&v["tail"])
                            ));
                        }
                    }
                    let y = lane.y(row);
                    lane.paint.circle_stroke(
                        pos2(lane.x(d.q.tick), y),
                        4.,
                        (1.3, if d.preview == (i == 1) { MINT } else { DIM }),
                    );
                } else {
                    lane.label(row, "点「试算局部」或「预览手调」比较");
                }
            }
        } else {
            lane.label(1, "拖青条或其两端 · 点「分析此刻」");
        }
        lane.cursor(self.tick);
    }
    pub(in crate::studio::ride::component) fn trail_overlay(&self, ui: &Ui, r: Rect, cam: Camera) {
        let d = &self.ride.component.trail;
        if !d.overlay || self.snapshot != d.source {
            return;
        }
        let Some(report) = d.report() else { return };
        let f = &report["focus"];
        let p = ui.painter_at(r);
        let t = tick(&f["tick"]);
        let exactly = self.tick == t;
        let mut note = if exactly {
            format!(
                "第 {t} 刻    青  {}    蓝  {}    红  重叠",
                d.q.member, d.q.other
            )
        } else {
            format!("回看出生刻 {}    ·    分析刻 {t}", self.tick)
        };
        if d.preview {
            note.push_str("   ·   修正稿")
        }
        p.text(
            r.left_top() + vec2(18., 40.),
            Align2::LEFT_TOP,
            note,
            FontId::proportional(13.),
            MINT,
        );
        for v in f["points"].as_array().into_iter().flatten() {
            let Some(src) = v["at"].as_array().filter(|s| s.len() == 3) else {
                continue;
            };
            let pos = project(
                cam,
                r,
                std::array::from_fn(|i| src[i].as_f64().unwrap_or_default()),
            )
            .0;
            let id = v["member"].as_str().unwrap_or("");
            let birth = tick(&v["tick"]);
            if !exactly && self.tick != birth {
                continue;
            }
            let hovered = ui.input(|i| i.pointer.hover_pos().is_some_and(|q| q.distance(pos) < 5.));
            let chosen = d.origin.as_ref().is_some_and(|q| q.0 == id && q.1 == birth);
            let color = if chosen {
                GOLD
            } else if id == d.q.member {
                MINT
            } else {
                SKY
            };
            let tint = if t.saturating_sub(birth) >= 3 && !chosen {
                color.gamma_multiply(0.58)
            } else {
                color
            };
            p.circle_filled(pos, 2.6, tint);
            if v["overlap"] == true {
                p.circle_stroke(pos, 4.2, (1., RED));
            }
            if chosen || hovered {
                p.circle_stroke(pos, 6., (1., GOLD));
            }
            if hovered {
                p.text(
                    pos + vec2(6., -8.),
                    Align2::LEFT_BOTTOM,
                    format!("{id} · {birth} 刻"),
                    FontId::proportional(12.),
                    GOLD,
                );
            }
        }
    }
}
