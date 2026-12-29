//! The continuity page and the tracks share the same frame classification.
//! A long break and repeated misses can occur on different parts of a stroke.
use super::*;
use egui::DragValue;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Risk {
    Clear,
    Persistent,
    Long,
    Vanished,
}

impl Risk {
    pub(super) fn of(frame: &Metrics, target: &Settings) -> Self {
        if !frame.active {
            Self::Clear
        } else if frame.vanished {
            Self::Vanished
        } else if frame.longest_px > target.max_break_px {
            Self::Long
        } else if frame.missing_ticks > target.max_missing_ticks {
            Self::Persistent
        } else {
            Self::Clear
        }
    }
    pub(super) fn compare(a: &Metrics, b: &Metrics, target: &Settings) -> std::cmp::Ordering {
        let class = Self::of(a, target);
        class.cmp(&Self::of(b, target)).then_with(|| {
            let length = a.longest_px.total_cmp(&b.longest_px);
            let duration = a.missing_ticks.cmp(&b.missing_ticks);
            if class == Self::Persistent {
                duration.then(length)
            } else {
                length.then(duration)
            }
        })
    }
    pub(super) fn color(self) -> Color32 {
        match self {
            Self::Clear => MINT,
            Self::Persistent => GOLD,
            Self::Long => cadence::SPEED,
            Self::Vanished => Color32::from_rgb(255, 84, 132),
        }
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Clear => "达标",
            Self::Persistent => "持续",
            Self::Long => "过长",
            Self::Vanished => "消失",
        }
    }
}

// Scan once. Keep the three most severe ticks and allow sequential stepping
// through every flagged frame, including those outside the horizontal zoom.
#[derive(Default)]
pub(super) struct Summary {
    pub(super) worst: [Option<usize>; 3],
    active: usize,
    flagged: usize,
    next: Option<usize>,
}

impl Summary {
    pub(super) fn scan(s: &Stats, target: &Settings, now: usize) -> Self {
        let mut ret = Self::default();
        for (i, f) in s.frames.iter().enumerate().filter(|(_, f)| f.active) {
            ret.active += 1;
            if Risk::of(f, target) == Risk::Clear {
                continue;
            }
            ret.flagged += 1;
            if ret.next.is_none_or(|t| t <= now && i > now) {
                ret.next = Some(i);
            }
            let mut tick = i;
            for slot in &mut ret.worst {
                let Some(other) = *slot else {
                    *slot = Some(tick);
                    break;
                };
                if Risk::compare(&s.frames[tick], &s.frames[other], target).is_gt() {
                    *slot = Some(tick);
                    tick = other;
                }
            }
        }
        ret
    }
}

impl Desk {
    pub(super) fn locate(&mut self, app: &mut Studio, tick: u32, camera: Option<usize>) {
        if let Some(i) = camera.filter(|&i| i < self.draft.cameras.len()) {
            self.camera = i;
            self.heat = true;
        }
        let view = &mut app.tools.view;
        if !view.contains(tick) {
            let duration = app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
            let width = view.len().min(duration);
            view.first = tick.saturating_sub(width / 2).min(duration - width);
            view.end = view.first + width - 1;
        }
        app.jump(tick);
    }

    fn targets(&mut self, ui: &mut Ui) {
        let draft = &mut self.draft;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.spacing_mut().button_padding.x = 5.;
            for (mode, name, tip) in [
                (
                    Continuity::Off,
                    "关闭",
                    "关闭连续性调配，继续显示根据当前目标估算的风险。",
                ),
                (Continuity::Balanced, "均衡", "兼顾严重断线和总体覆盖。"),
                (
                    Continuity::Contour,
                    "轮廓优先",
                    "优先修补突然消失的轮廓和局部过长的断线。",
                ),
                (
                    Continuity::Expressive,
                    "意境优先",
                    "调配时容许 50% 的额外断线长度，风险提示仍按原目标显示。可在「局部」标记关键段和有意留白。",
                ),
            ] {
                hit(
                    ui.selectable_value(&mut draft.continuity, mode, name)
                        .on_hover_text(tip),
                    &format!("连续{name}"),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            hit(
                ui.add(
                    DragValue::new(&mut draft.max_break_px)
                        .range(4.0..=2048.)
                        .speed(1.)
                        .max_decimals(1)
                        .prefix("最长 ")
                        .suffix(" px"),
                )
                .on_hover_text(
                    "最长断线目标。以 1280 × 720 参考图估计，和「预算」中的补点触发间距独立。",
                ),
                "连续最长",
            );
            hit(
                ui.add(
                    DragValue::new(&mut draft.max_missing_ticks)
                        .range(1..=32)
                        .prefix("持续 ")
                        .suffix(" 刻"),
                )
                .on_hover_text(format!(
                    "同一个镜头、同一段轮廓允许连续缺失的刻数。计入长度至少 {:.1} px 的缺口，可在预算页调整。",
                    draft.gap_px
                )),
                "连续持续",
            );
        });
    }

    pub(super) fn diagnostics(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        original: Option<&Settings>,
    ) -> Option<(Action, [f64; 2])> {
        self.targets(ui);
        if self.trial.is_none() && (original != Some(&self.draft) || self.alternate) {
            ui.small("试算后可检查各层风险，左拖视口可标记局部规则。");
            return None;
        }
        let id = app.doc["emitters"][self.layer]["id"].as_str()?;
        let fx = self.trial.as_ref().map_or(&app.effect, |t| &t.effect);
        let Some(s) = stats(fx, id) else {
            ui.small("本层未生成补笔报告。检查发射间隔和粒子类型后试算。");
            return None;
        };
        let now = app.tick as usize;
        let summary = Summary::scan(s, &self.draft, now);
        if summary.active == 0 {
            ui.small("本层没有可分析的时刻。请检查目标镜头和活动时段。");
            return None;
        }
        let mut jump = None;
        let mut quick = None;
        ui.horizontal_wrapped(|ui| {
            if summary.flagged == 0 {
                ui.colored_label(MINT, format!("本层 {} 个分析刻均达标", summary.active));
            } else {
                ui.colored_label(
                    GOLD,
                    format!("本层 {} / {} 刻有风险", summary.flagged, summary.active),
                );
                if button(ui, "下一处") {
                    jump = summary.next;
                }
            }
        });
        if let Some(f) = s.frames.get(now).filter(|m| m.active) {
            let risk = Risk::of(f, &self.draft);
            ui.colored_label(
                risk.color(),
                format!(
                    "第 {now} 刻 · {:.1} px · 持续 {} 刻",
                    f.longest_px, f.missing_ticks
                ),
            )
            .on_hover_text(format!(
                "同稿调配前最长 {:.1} px。持续缺失和本刻最长断线可能在不同位置。",
                f.original_px
            ));
            if f.longest_px > 0. && f.arc[0] < f.arc[1] {
                ui.horizontal_wrapped(|ui| {
                    if hit(ui.button("定位").on_hover_text("切到本刻最长断线的机位。"), "连续定位") {
                        jump = Some(now);
                    }
                    for (action, label, tip) in [
                        (Action::Essential, "试修", "将本刻最长缺口标为关键并试算。启用智能补笔，连续性关闭时切换至轮廓优先。"),
                        (Action::Blank, "留白", "保留屏幕调配前的落点并试算。该段将不计入缺口，不会擦除粒子。"),
                    ] {
                        if hit(ui.button(label).on_hover_text(tip), &format!("连续{label}")) {
                            jump = Some(now);
                            quick = Some((action, f.arc));
                        }
                    }
                });
            }
        } else {
            ui.small("本刻未分析。点轨道色块或风险项进入分析区间。");
        }
        if summary.flagged > 0 {
            ui.separator();
            for &i in summary.worst.iter().flatten() {
                let f = &s.frames[i];
                let k = Risk::of(f, &self.draft);
                let label = format!(
                    "{}  第 {i} 刻  {:.1} px · {} 刻",
                    k.label(),
                    f.longest_px,
                    f.missing_ticks
                );
                let lens = &self.draft.cameras[f.camera].name;
                let response = ui
                    .selectable_label(i == now, egui::RichText::new(label).color(k.color()))
                    .on_hover_text(format!(
                        "点击定位{lens}最长断线 · {:.1}% 至 {:.1}%",
                        f.arc[0] * 100.,
                        f.arc[1] * 100.
                    ));
                if hit(response, &format!("风险刻{i}")) {
                    jump = Some(i);
                }
            }
            ui.small(if self.draft.continuity == Continuity::Off {
                "仅检测。可试用轮廓优先，或把有意断墨标成留白。"
            } else {
                "仍有未达标时刻。可标记关键段，或在预算页核对同组借点。"
            });
        }
        ui.small("下方轨道按刻显示风险。点击跳转，点层名查看该层最严重的一刻。");
        if let Some(i) = jump {
            let camera = s.frames[i].camera;
            self.locate(app, i as u32, Some(camera));
        }
        quick
    }

    pub(super) fn repair_arc(&mut self, app: &Studio, action: Action, arc: [f64; 2]) {
        let tick = app.tick;
        if self.draft.rules.iter().any(|r| {
            r.arc == arc
                && r.action == action
                && r.start == tick
                && r.end == tick + 1
                && r.strength > 0.
        }) {
            self.note = "该段已有相同规则，请调整局部强度或预算。".into();
            return;
        }
        let (tool, single) = (self.tool, self.single_tick);
        self.single_tick = true;
        self.tool = action;
        let old = self.draft.rules.len();
        self.add_rules(vec![arc], tick);
        self.single_tick = single;
        self.tool = tool;
        self.tab = Tab::Guard;
        if self.draft.rules.len() > old
            && let Err(e) = self.preview(app)
        {
            self.note = format!("{e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screen75_timeline_prioritizes_vanishing_and_wraps_the_problem_list() {
        let frame = |active, vanished, longest_px, missing_ticks| Metrics {
            active,
            vanished,
            longest_px,
            missing_ticks,
            ..Default::default()
        };
        let report = Stats {
            frames: vec![
                frame(false, true, 340., 4),
                frame(true, false, 120., 2),
                frame(true, false, 3., 5),
                frame(true, false, 161., 4),
                frame(true, true, 90., 1),
                frame(true, false, 205., 1),
            ],
            ..Default::default()
        };
        let target = Settings::default();
        let summary = Summary::scan(&report, &target, 2);
        assert_eq!(summary.active, 5);
        assert_eq!(summary.flagged, 4);
        assert_eq!(summary.worst, [Some(4), Some(5), Some(3)]);
        assert_eq!(summary.next, Some(3));
        assert_eq!(Summary::scan(&report, &target, 5).next, Some(2));
    }
}
