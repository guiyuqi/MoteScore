use super::*;

fn crowded(r: &GuidanceReport, events: &[Encounter]) -> usize {
    events
        .iter()
        .filter(|x| x.distance + 1e-6 < r.clearance)
        .count()
}
fn tightest(events: &[Encounter]) -> Option<&Encounter> {
    events
        .iter()
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}
fn distances(ui: &mut Ui, title: &str, r: &GuidanceReport) {
    let count = crowded(r, &r.after);
    let closest = tightest(&r.after).map_or("—".to_owned(), |x| format!("{:.2} 格", x.distance));
    ui.colored_label(
        if count > 0 || r.limited { WARN } else { MINT },
        format!(
            "{title}   {} → {count} 刻   ·   最近 {closest}",
            crowded(r, &r.before)
        ),
    );
}

impl InspectorView<'_> {
    pub(super) fn review(
        &self,
        ui: &mut Ui,
        desk: &mut Desk,
        group: &mut EventGroup,
    ) -> Option<u32> {
        let (e, b) = self.slot;
        let a = desk.analysis.as_mut()?;
        let saved = a.saved.as_ref()?;
        ui.horizontal_wrapped(|ui| {
            ui.label("试算");
            for (mode, label) in controls::MODES {
                let chosen = a.trial.as_ref().is_some_and(|t| t.settings.avoid == mode);
                if hit(ui.selectable_label(chosen, label), &format!("试算{label}")) {
                    let settings = Guidance {
                        avoid: mode,
                        ..a.trial
                            .as_ref()
                            .map(|t| t.settings.clone())
                            .or_else(|| group.guide.clone())
                            .unwrap_or_default()
                    };
                    if let Some(report) = self.effect.preview_guidance(e, b, self.group, &settings)
                    {
                        a.trial = Some(Trial {
                            settings,
                            report,
                            show: true,
                        });
                    }
                    break;
                }
            }
        });
        let mut apply = false;
        if let Some(trial) = &mut a.trial {
            ui.horizontal_wrapped(|ui| {
                hit(
                    ui.selectable_value(&mut trial.show, false, "当前"),
                    "当前轨迹",
                );
                hit(
                    ui.selectable_value(&mut trial.show, true, "试算"),
                    "试算轨迹",
                );
                let ok = trial.show
                    && group.guide.as_ref() != Some(&trial.settings)
                    && (!trial.report.limited || trial.settings.avoid == Avoidance::Off);
                apply = hit(
                    ui.add_enabled(ok, egui::Button::new("应用方案")),
                    "应用引导方案",
                );
                ui.small("仅预览轨迹");
            });
        }
        if apply {
            group.guide = a.trial.take().map(|t| t.settings);
            desk.pane = Pane::Route;
            return None;
        }
        distances(ui, "当前", saved);
        let mut report = saved;
        if let Some(trial) = &a.trial {
            distances(ui, "试算", &trial.report);
            if trial.show {
                report = &trial.report;
            }
        }
        if report.limited {
            ui.colored_label(
                WARN,
                "分析超出上限，不能据此断定全程安全。请拆分大簇或缩短片段。",
            );
        }
        if report.after.is_empty() {
            ui.small("没有同时在场的两个成员。检查错拍和片段时长。");
            return None;
        }
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            for (events, label) in [
                (&report.before, "避让前最紧"),
                (&report.after, "避让后最紧"),
            ] {
                if button(ui, label) {
                    jump = tightest(events).map(|x| x.tick);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let mut risks = report
                .after
                .iter()
                .filter(|x| x.distance + 1e-6 < report.clearance);
            let prev = risks.clone().rfind(|x| x.tick < self.tick);
            let next = risks.find(|x| x.tick > self.tick);
            for (at, label) in [(prev, "上处拥挤"), (next, "下处拥挤")] {
                if hit(
                    ui.add_enabled(at.is_some(), egui::Button::new(label)),
                    label,
                ) {
                    jump = at.map(|x| x.tick);
                }
            }
        });
        if let Some(x) = report.after.iter().find(|x| x.tick == self.tick) {
            let r = self.effect.simulation_report()?;
            let [u, v] = x.pair.map(|id| r.instances[id].track);
            ui.colored_label(
                if x.distance + 1e-6 < report.clearance {
                    WARN
                } else {
                    MINT
                },
                format!(
                    "#{u} × #{v}   {:.2}t   {:.2} 格{}",
                    f64::from(x.tick) + x.fraction,
                    x.distance,
                    if x.locked { " · 锁定" } else { "" }
                ),
            );
        }
        ui.small(format!(
            "主轨上排为避让前，下排为避让后。橙色低于 {:.2} 格，紫色受保护。",
            report.clearance
        ));
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut desk.rings, "间距圈"), "间距圈");
            hit(ui.checkbox(&mut desk.history, "轨迹"), "运动轨迹");
            control(ui, "前后刻", &mut desk.range, 1, 256);
        });
        ui.small("灰线为原运动，金线为避让前，蓝线为结果。计数按每刻最近的一对中心估算，包含未绘出的成员。");
        jump
    }
}

impl Studio {
    // Keep the member bars and physical pins intact. This strip is scrubbed
    // with the lane's normal time mapping and never retimes a member.
    pub(in crate::studio::contact::independent::ensemble) fn guidance_band(
        &self,
        ui: &Ui,
        rect: Rect,
        response: &egui::Response,
    ) -> Rect {
        let ed = &self.contact.physics;
        if !ed.art.ensemble.guided() {
            return rect;
        }
        let Some(g) = self
            .effect
            .simulation_report()
            .and_then(|r| ed.selected_glyph(r))
            .and_then(|(_, x)| x.group)
        else {
            return rect;
        };
        let Some((r, _)) = ed
            .art
            .ensemble
            .guide
            .frame((ed.emitter, ed.art.binding, g), &self.snapshot)
        else {
            return rect;
        };
        let band = Rect::from_min_size(
            rect.min + egui::vec2(0., 20.),
            egui::vec2(rect.width(), 16.),
        );
        let p = ui.painter_at(band);
        p.rect_filled(band, 2., Color32::from_rgb(27, 44, 57));
        let span = self.tools.view;
        let px = |t| span.x(t, rect.left(), rect.width());
        let w = (px(1) - px(0)).max(1.);
        for (events, y) in [(&r.before, band.top() + 4.), (&r.after, band.top() + 12.)] {
            for x in events.iter().filter(|x| span.contains(x.tick)) {
                let color = if x.locked {
                    Color32::from_rgb(198, 145, 247)
                } else if x.distance + 1e-6 < r.clearance {
                    WARN
                } else {
                    MINT.gamma_multiply(0.55)
                };
                p.rect_filled(
                    Rect::from_center_size(egui::pos2(px(x.tick), y), egui::vec2(w, 6.)),
                    0.,
                    color,
                );
                if x.locked && x.distance + 1e-6 < r.clearance {
                    p.rect_filled(
                        Rect::from_center_size(egui::pos2(px(x.tick), y + 2.), egui::vec2(w, 2.)),
                        0.,
                        WARN,
                    );
                }
            }
        }
        if let Some(pos) = response.hover_pos().filter(|p| band.contains(*p)) {
            let tick = span.time(pos.x, rect.left(), rect.width());
            let text = |events: &[Encounter]| {
                events
                    .iter()
                    .find(|x| x.tick == tick)
                    .map_or("—".into(), |x| format!("{:.2} 格", x.distance))
            };
            response.clone().on_hover_text(format!(
                "{tick}t   避让前 {}   避让后 {}",
                text(&r.before),
                text(&r.after)
            ));
        }
        if span.contains(self.tick) {
            p.vline(px(self.tick), band.y_range(), (1.5, Color32::WHITE));
        }
        Rect::from_min_max(rect.min + egui::vec2(0., 16.), rect.max)
    }
}
