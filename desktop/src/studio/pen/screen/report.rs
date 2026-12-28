//! The report compares two compiler passes for the same input. The viewport
//! compares two actual documents, which need not use the same first pass.
use super::*;
use egui::{Sense, pos2, vec2};

fn heatmap(ui: &mut Ui, stats: &Stats, now: u32) -> Option<u32> {
    let n = stats.frames.len();
    if n == 0 {
        return None;
    }
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width().max(64.), 53.),
        Sense::click_and_drag(),
    );
    hit(response.clone(), "补笔热图");
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3., Color32::from_rgb(12, 21, 34));
    let area = rect.shrink2(vec2(2., 4.));
    let x = |idx: usize| area.left() + idx as f32 / n as f32 * area.width();
    let step = n.div_ceil(area.width() as usize);
    for (i, part) in stats.frames.chunks(step).enumerate() {
        let Some(f) = part
            .iter()
            .filter(|f| f.active)
            .max_by(|a, b| a.longest_px.total_cmp(&b.longest_px))
        else {
            continue;
        };
        let color = if f.after < f.before {
            MINT
        } else if f.after > f.before {
            cadence::SPEED
        } else {
            DIM
        };
        let col = x(i * step);
        let width = (x((i * step + step).min(n)) - col).max(1.);
        let bar = |level: f32, height: f32, c: Color32| {
            p.rect_filled(
                Rect::from_min_size(
                    pos2(col, area.bottom() - level - height),
                    vec2(width, height),
                ),
                0.,
                c,
            );
        };
        if f.after > 0. || f.before > 0. {
            bar(6., (f.after as f32 * (area.height() - 6.)).max(1.), color);
        }
        if part.iter().any(|f| f.added > 0) {
            bar(3., 2., cadence::GHOST);
        }
        if part.iter().any(|f| f.removed > 0) {
            bar(0., 2., GOLD);
        }
    }
    p.vline(x(now as usize), rect.y_range(), (1., Color32::WHITE));
    let pos = response
        .hover_pos()
        .or_else(|| response.interact_pointer_pos())?;
    let i = (((pos.x - area.left()) / area.width() * n as f32) as usize).min(n - 1);
    let f = stats.frames[i];
    p.vline(x(i), rect.y_range(), (1., GOLD));
    let seek = (response.clicked() || response.dragged()).then_some(i as u32);
    response.on_hover_text(if f.active {
        format!(
            "第 {i} 刻 · 缺口 {:.1}% 至 {:.1}%\n最长 {:.1} px · 收 {} / 出 {}",
            f.before * 100.,
            f.after * 100.,
            f.longest_px,
            f.added,
            f.removed
        )
    } else {
        format!("第 {i} 刻 · 未分析")
    });
    seek
}

impl Desk {
    pub(super) fn report(&mut self, app: &mut Studio, ui: &mut Ui, original: Option<&Settings>) {
        if self.trial.is_none() && original != Some(&self.draft) {
            ui.small("点击「试算」生成热图和借点记录。");
            return;
        }
        let fx = self.trial.as_ref().map_or(&app.effect, |t| &t.effect);
        let id = app.doc["emitters"][self.layer]["id"].as_str().unwrap();
        let Some(s) = stats(fx, id) else {
            ui.small("本层无屏幕报告，请检查节奏和发射类型。");
            return;
        };
        let now = app.tick;
        let mut seek = heatmap(ui, s, now);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, "改善");
            ui.colored_label(cadence::SPEED, "扩大");
            ui.colored_label(cadence::GHOST, "收到");
            ui.colored_label(GOLD, "借出");
        });
        let mut focus = None;
        if let Some(f) = s.frames.get(now as usize).filter(|f| f.active) {
            ui.label(format!(
                "第 {now} 刻 · 缺口 {:.1}% 至 {:.1}%",
                100. * f.before,
                100. * f.after
            ))
            .on_hover_text("同一份源稿通过屏幕调配前后的加权缺口率，按发布抽稀前估计。");
            if let Some(c) = self
                .draft
                .cameras
                .get(f.camera)
                .filter(|_| f.longest_px > 0.)
            {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} · {:.1} px", c.name, f.longest_px));
                    if button(ui, "看这一段") {
                        focus = Some(f.camera);
                    }
                });
            }
        } else {
            ui.small("本刻未分析。");
        }
        ui.horizontal_wrapped(|ui| {
            if button(ui, "最长缺口")
                && let Some((t, f)) = s
                    .frames
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.active && f.longest_px > 0.)
                    .max_by(|(_, a), (_, b)| a.longest_px.total_cmp(&b.longest_px))
            {
                seek = Some(t as u32);
                focus = Some(f.camera);
            }
            if !s.moves.is_empty() && button(ui, "下次调配") {
                seek = s
                    .moves
                    .iter()
                    .map(|m| if m.to == id { m.target } else { m.source })
                    .min_by_key(|&t| (t <= now, t));
            }
        });
        ui.small(format!(
            "全程 · 弧内插值 {} · 收 {} · 出 {}",
            s.interpolated, s.received, s.donated
        ));
        if !s.moves.is_empty() {
            egui::ScrollArea::vertical()
                .id_salt("transfer_list")
                .max_height(100.)
                .show_rows(ui, 21., s.moves.len(), |ui, rows| {
                    for i in rows {
                        let m = &s.moves[i];
                        ui.horizontal(|ui| {
                            if ui
                                .small_button(m.source.to_string())
                                .on_hover_text(&m.from)
                                .clicked()
                            {
                                seek = Some(m.source);
                            }
                            ui.label("至");
                            if ui
                                .small_button(m.target.to_string())
                                .on_hover_text(&m.to)
                                .clicked()
                            {
                                seek = Some(m.target);
                            }
                            let other = if m.from != id {
                                &m.from[..]
                            } else if m.to != id {
                                &m.to[..]
                            } else {
                                "本层"
                            };
                            ui.add(
                                egui::Label::new(format!("{} 点 · {other}", m.count)).truncate(),
                            );
                        });
                    }
                });
        }
        ui.small(
            "机位权重决定统计结果。图中对比同一份源稿在屏幕调配前后的缺口，视口对比原稿和试算。",
        );
        if let Some(i) = focus.filter(|&i| i < self.draft.cameras.len()) {
            self.camera = i;
            self.heat = true;
        }
        if let Some(t) = seek {
            app.jump(t);
        }
    }
}
