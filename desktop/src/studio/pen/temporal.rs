//! Settings for a single stroke. Spatial marks stay separate from the preset
//! so a new line can reuse the timing without inheriting another line's holes.
use super::*;
use egui::{DragValue, RichText, Slider};
use mcfx::effect::stroke::{Temporal, TemporalMode::*};

pub(super) const CORAL: Color32 = Color32::from_rgb(255, 142, 137);

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Tool {
    #[default]
    Protect,
    Gap,
    Erase,
}

impl Tool {
    pub(super) fn hint(self) -> &'static str {
        match self {
            Self::Protect => "沿线点击保护一点，拖动保护一段",
            Self::Gap => "沿线拖出留白，点击留一处小空隙",
            Self::Erase => "点击金色保护点或红色留白段擦除",
        }
    }
}

pub(super) fn inspect(panel: &mut Panel, app: &mut Studio, ui: &mut Ui, s: &mut Stroke) {
    let t = &mut s.temporal;
    ui.horizontal(|ui| {
        for (mode, label) in [
            (Fixed, "固定"),
            (Interleave, "交错"),
            (Progressive, "渐进"),
            (Smart, "智能"),
        ] {
            hit(
                ui.selectable_value(&mut t.mode, mode, label),
                &format!("采样{label}"),
            );
        }
    });
    ui.small(match t.mode {
        Fixed => "每次沿用相同位置。手绘留白仍生效。",
        Interleave => "各相位轮换落点，适合静止的细线。",
        Progressive => "逐次补足稀疏处，利用前几次的余辉。",
        Smart => "运动时跟紧轮廓，慢下来再补空隙。",
    });
    ui.add_enabled_ui(t.mode != Fixed, |ui| {
        ui.horizontal(|ui| {
            ui.label("相位数")
                .on_hover_text("改变轮换的相位数。每次发射仍遵守同一个点数上限。");
            for n in 2..=6 {
                hit(
                    ui.selectable_value(&mut t.phases, n, n.to_string()),
                    &format!("采样相位{n}"),
                );
            }
        });
    });
    if panel.mode == Mode::Edit {
        ui.separator();
        ui.horizontal(|ui| {
            for (tool, label, color) in [
                (Tool::Protect, "保护", GOLD),
                (Tool::Gap, "留白", CORAL),
                (Tool::Erase, "擦除", DIM),
            ] {
                if hit(
                    ui.selectable_value(&mut panel.mark, tool, RichText::new(label).color(color))
                        .on_hover_text("在视口沿青色中心线标记。按住 Ctrl 点击可临时擦除。"),
                    &format!("采样{label}"),
                ) {
                    app.running = false;
                }
            }
        });
        ui.small(panel.mark.hint());
        marks(ui, s);
    } else {
        ui.small("画好后选「编辑已有」，沿线标记保护和留白。");
    }
    ui.separator();
    inspector::budget(ui, s);
    if panel.mode == Mode::Edit {
        let id = app.doc["emitters"][app.selected]["id"].as_str().unwrap();
        if let Some(profile) = app.effect.layer_profile(id) {
            let now = profile.get(app.tick as usize).map_or(0, |v| v.commands);
            let peak = profile.iter().map(|v| v.commands).max().unwrap_or(0);
            let total: u64 = profile.iter().map(|v| v.commands).sum();
            ui.colored_label(
                MINT,
                format!("本层命令   本刻 {now}   峰值 {peak}   总计 {total}"),
            )
            .on_hover_text("每刻上限按单份笔触设置。本层命令计入阵列与实际发射间隔。");
        } else {
            ui.small("工程过大，暂无法逐层统计。");
        }
    }
    ui.separator();
    let t = &mut s.temporal;
    ui.add_enabled_ui(t.mode != Fixed, |ui| {
        for (label, field, enabled, hint) in [
            (
                "连续性",
                &mut t.continuity,
                true,
                "优先填补轮廓上较长的断口。",
            ),
            (
                "余辉利用",
                &mut t.persistence,
                matches!(t.mode, Progressive | Smart),
                "渐进和智能可利用先前发射的余辉，为其他位置腾出点数。",
            ),
            (
                "运动补偿",
                &mut t.compensation,
                t.mode == Smart,
                "智能模式下，提高补偿可让快速运动的线条更贴合当前姿态。",
            ),
        ] {
            let response = ui.add_enabled(
                enabled,
                Slider::new(field, 0.0..=1.)
                    .clamping(egui::SliderClamping::Edits)
                    .max_decimals(3)
                    .text(label),
            );
            hit(
                response.on_hover_text(hint).on_disabled_hover_text(hint),
                &format!("采样{label}"),
            );
        }
        ui.horizontal_wrapped(|ui| {
            for (label, field, hint) in [
                (
                    "保护转折",
                    &mut t.corners,
                    "优先保留尖角。也可在视口手工标记。",
                ),
                (
                    "尊重原有疏密",
                    &mut t.preserve_gaps,
                    "避免时域补点填平密度曲线中的飞白。手绘留白始终生效。",
                ),
                (
                    "稳定局部颜色",
                    &mut t.stable_color,
                    "保留原采样点的颜色。关闭后跟随轮换位置取色。",
                ),
            ] {
                hit(
                    ui.checkbox(field, label).on_hover_text(hint),
                    &format!("采样{label}"),
                );
            }
        });
    });
    if hit(
        ui.small_button("复位采样")
            .on_hover_text("恢复固定采样和默认参数，保留保护点和手绘留白。"),
        "复位采样",
    ) {
        s.temporal = Temporal {
            gaps: std::mem::take(&mut s.temporal.gaps),
            ..Default::default()
        };
    }
}

fn percent(ui: &mut Ui, u: &mut f64) {
    let mut pct = *u * 100.;
    if ui
        .add(
            DragValue::new(&mut pct)
                .range(0.0..=100.)
                .speed(0.1)
                .suffix("%"),
        )
        .changed()
    {
        *u = pct / 100.;
    }
}

fn marks(ui: &mut Ui, s: &mut Stroke) {
    let gaps = &mut s.temporal.gaps;
    let (area, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.), egui::Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(area, 4., INK);
    let band = area.shrink(7.);
    let pos = |u: f64| egui::pos2(egui::lerp(band.x_range(), u as f32), band.center().y);
    paint.line_segment([pos(0.), pos(1.)], (1.5, MINT));
    for &[a, b] in gaps.iter() {
        paint.line_segment([pos(a), pos(b)], (5., CORAL));
    }
    for &u in &s.protect {
        paint.circle(pos(u), 3.5, GOLD, (1., INK));
    }
    if s.protect
        .iter()
        .any(|u| gaps.iter().any(|&[a, b]| (a..=b).contains(u)))
    {
        ui.colored_label(CORAL, "留白覆盖了保护点，擦除留白即可恢复。");
    }
    let title = format!(
        "调整弧长  ·  保护 {} 点   留白 {} 段",
        s.protect.len(),
        gaps.len()
    );
    egui::CollapsingHeader::new(title)
        .id_salt("sampling_marks")
        .show(ui, |ui| {
            ui.small("按整笔长度计，起点 0%，终点 100%。");
            s.protect.retain_mut(|u| {
                !ui.horizontal(|ui| {
                    ui.colored_label(GOLD, "保护");
                    percent(ui, u);
                    ui.small_button("删除").clicked()
                })
                .inner
            });
            gaps.retain_mut(|[a, b]| {
                !ui.horizontal(|ui| {
                    ui.colored_label(CORAL, "留白");
                    let old = [*a, *b];
                    percent(ui, a);
                    ui.label("至");
                    percent(ui, b);
                    if *a >= *b {
                        [*a, *b] = old;
                    }
                    ui.small_button("删除").clicked()
                })
                .inner
            });
        });
}
