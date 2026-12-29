//! Drag on the ruler to mark a half-open interval. Editing remains local
//! until the same preview and undo transaction used by the other pen tools.
use super::*;
use egui::{DragValue, Sense, pos2, vec2};
use mcfx::effect::cadence::screen::{Balance, Policy as Kind, Segment};

fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Auto => "自动",
        Kind::Detail => "细节",
        Kind::Motion => "运动",
        Kind::Hold => "锁定",
    }
}
pub(super) fn color(kind: Kind) -> Color32 {
    match kind {
        Kind::Auto => DIM,
        Kind::Detail => MINT,
        Kind::Motion => GOLD,
        Kind::Hold => Color32::from_rgb(162, 166, 255),
    }
}

impl Desk {
    fn add_part(&mut self, from: u32, to: u32) {
        let start = from.min(to);
        let end = from.max(to) + 1;
        if let Some(i) = self
            .draft
            .segments
            .iter()
            .position(|s| s.start < end && s.end > start)
        {
            self.part = i;
            self.note = "选区与已有分段重叠，已选中该段。".into();
        } else if self.draft.segments.len() < 32 {
            self.draft.segments.push(Segment {
                start,
                end,
                policy: Kind::Auto,
                floor: 0.9,
            });
            self.part = self.draft.segments.len() - 1;
            if self.draft.balance == Balance::Off {
                self.draft.balance = Balance::Even;
            }
        } else {
            self.note = "手动分段已满 32 个。".into();
        }
    }
    fn ruler(&mut self, app: &mut Studio, ui: &mut Ui, duration: u32) {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click_and_drag());
        hit(response.clone(), "分段选区");
        let x = |t: u32| r.left() + r.width() * t as f32 / duration as f32;
        let time = |p: Pos2| {
            (((p.x - r.left()) / r.width()).clamp(0., 1.) * duration as f32).floor() as u32
        };
        let paint = ui.painter_at(r);
        paint.rect_filled(r, 3., INK);
        let block = |start, end, y, h, c| {
            let a = pos2(x(start), r.top() + y);
            let b = pos2(x(end).max(a.x + 1.), a.y + h);
            paint.rect_filled(Rect::from_min_max(a, b), 1., c);
        };
        let fx = self.trial.as_ref().map_or(&app.effect, |t| &t.effect);
        let id = app.doc["emitters"][self.layer]["id"].as_str().unwrap_or("");
        if let Some(s) = stats(fx, id) {
            for p in &s.phases {
                block(p.start, p.end, 4., 10., color(p.policy));
            }
        }
        for (i, s) in self.draft.segments.iter().enumerate() {
            block(
                s.start,
                s.end,
                19.,
                12.,
                color(s.policy).gamma_multiply(if i == self.part { 1. } else { 0.5 }),
            );
        }
        paint.vline(x(app.tick), r.y_range(), (1.5, Color32::WHITE));
        if response.drag_started() {
            self.anchor = ui
                .input(|i| i.pointer.press_origin())
                .map(|p| time(p).min(duration - 1));
        }
        if let Some(pos) = response.interact_pointer_pos() {
            let t = time(pos).min(duration - 1);
            if response.clicked() {
                if let Some(i) = self
                    .draft
                    .segments
                    .iter()
                    .position(|p| p.start <= t && t < p.end)
                {
                    self.part = i;
                }
                self.locate(app, t, None);
            } else if let Some(a) = self.anchor {
                block(
                    a.min(t),
                    a.max(t) + 1,
                    16.,
                    18.,
                    Color32::from_white_alpha(108),
                );
                if response.drag_stopped() {
                    self.add_part(a, t);
                }
            }
        }
        if !response.dragged() {
            self.anchor = None;
        }
    }
    pub(super) fn segment_panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        duration: u32,
        original: Option<&Settings>,
    ) {
        ui.horizontal_wrapped(|ui| {
            for (mode, label, desc) in [
                (Balance::Off, "关闭", "保留连续性排程，不进行分段调配。"),
                (Balance::Even, "匀锋", "只在同一段内调整，优先补断口中点。"),
                (
                    Balance::Joint,
                    "行笔",
                    "在同一预算窗口内允许跨段出借，同时比较多个落点。",
                ),
            ] {
                hit(
                    ui.selectable_value(&mut self.draft.balance, mode, label)
                        .on_hover_text(desc),
                    &format!("分段{label}"),
                );
            }
            hit(
                ui.add(
                    DragValue::new(&mut self.draft.max_loss_px)
                        .speed(0.5)
                        .range(0.0..=256.)
                        .prefix("容差 ")
                        .suffix(" px"),
                )
                .on_hover_text("相对分段前的排程，每刻最长断口最多允许增加的像素。"),
                "分段容差",
            );
        });
        ui.horizontal_wrapped(|ui| {
            for kind in [Kind::Detail, Kind::Motion, Kind::Hold] {
                ui.colored_label(color(kind), name(kind));
            }
            ui.small("上排为试算结果，下排为手动区间");
        });
        self.ruler(app, ui, duration);
        ui.horizontal_wrapped(|ui| {
            if button(ui, "添加分段") {
                let start = app.tick.min(duration - 1);
                let end = self
                    .draft
                    .segments
                    .iter()
                    .filter(|p| p.start > start)
                    .map(|p| p.start)
                    .min()
                    .unwrap_or(duration);
                self.add_part(start, (start + 19).min(end - 1));
            }
            ui.small("点按定位，拖选新段");
        });
        let parts = &mut self.draft.segments;
        if !parts.is_empty() {
            self.part = self.part.min(parts.len() - 1);
            ui.horizontal_wrapped(|ui| {
                for (i, p) in parts.iter().enumerate() {
                    hit(
                        ui.selectable_value(
                            &mut self.part,
                            i,
                            format!("{}–{}", p.start, p.end - 1),
                        ),
                        &format!("选分段{i}"),
                    );
                }
            });
            let p = parts[self.part];
            let a = parts
                .iter()
                .filter(|s| s.end <= p.start)
                .map(|s| s.end)
                .max()
                .unwrap_or(0);
            let b = parts
                .iter()
                .filter(|s| s.start >= p.end)
                .map(|s| s.start)
                .min()
                .unwrap_or(duration);
            let p = &mut parts[self.part];
            ui.horizontal_wrapped(|ui| {
                let mut last = p.end - 1;
                hit(
                    ui.add(DragValue::new(&mut p.start).range(a..=last).prefix("起 ")),
                    "分段起",
                );
                hit(
                    ui.add(
                        DragValue::new(&mut last)
                            .range(p.start..=b - 1)
                            .prefix("止 "),
                    ),
                    "分段止",
                );
                p.end = last + 1;
                if p.policy != Kind::Hold {
                    hit(
                        ui.add(
                            DragValue::new(&mut p.floor)
                                .speed(0.01)
                                .range(0.0..=1.)
                                .max_decimals(2)
                                .prefix("保留 "),
                        )
                        .on_hover_text("本段最少保留分段调配前的粒子比例，1 表示不允许净流出。"),
                        "分段保留",
                    );
                }
            });
            let mut delete = false;
            ui.horizontal_wrapped(|ui| {
                for k in [Kind::Auto, Kind::Detail, Kind::Motion, Kind::Hold] {
                    hit(
                        ui.selectable_value(&mut p.policy, k, name(k))
                            .on_hover_text(match k {
                                Kind::Hold => "按原时钟保留整轮发射，不出借，也不接收。",
                                Kind::Auto => "按参考机位的移动速度自动分段。",
                                Kind::Motion => "更重视局部最长断口。",
                                Kind::Detail => "更重视整体覆盖。",
                            }),
                        &format!("分段{}", name(k)),
                    );
                }
                delete = button(ui, "删段");
            });
            if delete {
                parts.remove(self.part);
                self.part = self.part.saturating_sub(1);
            }
        }
        if self.draft.balance == Balance::Off {
            ui.small("开启匀锋或行笔后，手动区间才会生效。");
            return;
        }
        if self.trial.is_none() && self.pending(original) {
            ui.small("试算后查看分段前后的缺口。");
            return;
        }
        let fx = self.trial.as_ref().map_or(&app.effect, |t| &t.effect);
        let id = app.doc["emitters"][self.layer]["id"].as_str().unwrap_or("");
        if let Some(s) = stats(fx, id) {
            let mut seek = None;
            if let Some(p) = s
                .phases
                .iter()
                .find(|p| p.start <= app.tick && app.tick < p.end)
            {
                ui.colored_label(
                    color(p.policy),
                    format!(
                        "{} · {}–{} 刻 · {:.1} px/刻",
                        name(p.policy),
                        p.start,
                        p.end - 1,
                        p.speed_px
                    ),
                );
                ui.label(format!(
                    "缺口 {:.2}% → {:.2}%  ·  最长 {:.1} → {:.1} px",
                    p.mean_before * 100.,
                    p.mean_after * 100.,
                    p.worst_before,
                    p.worst_after
                ));
                ui.small(format!(
                    "分段 {} → {} · 调入 {} · 调出 {} · 最大退步 {:.1} px",
                    p.initial, p.retained, p.received, p.donated, p.loss_px
                ));
            } else {
                ui.small("当前刻无可见笔触。");
            }
            if s.donated + s.received > 0 {
                ui.small(format!(
                    "全程跨层 · 收到 {} · 出借 {}",
                    s.received, s.donated
                ));
            }
            if !s.phases.is_empty() && button(ui, "下一段") {
                seek = s
                    .phases
                    .iter()
                    .find(|p| p.start > app.tick)
                    .or(s.phases.first())
                    .map(|p| p.start);
            }
            if let Some(t) = seek {
                self.locate(app, t, None);
            }
        }
    }
}
