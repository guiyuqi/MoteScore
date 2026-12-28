//! Coverage in four fixed projections. The F6 screen-space estimate is separate.
use super::*;
use egui::{Align2, FontId, Mesh, Rect};
use mcfx::effect::cadence::{Contour, ContourFrame, Frame, Transfer, View};

const AXES: [&str; 4] = ["空间", "正面", "侧面", "俯视"];
const BACK: Color32 = Color32::from_rgb(15, 25, 37);
const TRACE: Color32 = Color32::from_rgb(64, 103, 129);
const LEGEND: &str = "柱高为该方向最长的连续缺口占弧长的比例。与原排程相比，薄荷绿表示总缺口缩小，橙色表示扩大，灰蓝表示接近。底部金色标借出，紫色标收到。";

pub(super) fn controls(ui: &mut Ui, c: &mut Settings) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 148.).clamp(62., 175.);
        ui.small("流畅");
        hit(
            ui.add(Slider::new(&mut c.balance, 0.0..=1.).fixed_decimals(2))
                .on_hover_text("靠左抑制相邻刻波动，靠右优先补齐轮廓。保护段和预算始终有效。"),
            "保真偏好",
        );
        ui.small("完整");
    });
    let views = [
        (View::Balanced, "均衡"),
        (View::Worst, "最差优先"),
        (View::Front, "正面"),
        (View::Side, "侧面"),
        (View::Top, "俯视"),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.small("机位");
        let menu = egui::ComboBox::from_id_salt("contour-view")
            .width(91.)
            .selected_text(views.iter().find(|(v, _)| *v == c.view).unwrap().1)
            .show_ui(ui, |ui| {
                for (v, label) in views {
                    hit(
                        ui.selectable_value(&mut c.view, v, label),
                        &format!("保真机位{label}"),
                    );
                }
            });
        hit(
            menu.response
                .on_hover_text("根据空间弧长和固定方向的正交投影估计。旋转当前相机不会改变导出。"),
            "保真机位",
        );
        hit(
            ui.add(
                DragValue::new(&mut c.forecast)
                    .range(1..=12)
                    .prefix("前瞻 ")
                    .suffix(" 刻"),
            )
            .on_hover_text("含出生刻在内，预估一个点能为后续几刻补足多少轮廓。设为 1 只看新发射。"),
            "轮廓前瞻",
        );
    });
}

fn link(ui: &mut Ui, tr: Transfer, tick: u32, seek: &mut Option<u32>) {
    let label = format!("{} → {}  ·  {} 点", tr.from, tr.to, tr.count);
    if hit(
        ui.small_button(&label).on_hover_text(format!(
            "从第 {} 刻借给第 {} 刻。预计收益 {:.3}，预计代价 {:.3}。点击切到另一端。",
            tr.from, tr.to, tr.gain, tr.cost
        )),
        &label,
    ) {
        *seek = Some(if tick == tr.to { tr.from } else { tr.to });
    }
}

// Shared by both graphs. Keep the same tick vertically aligned with its pulse.
pub(super) fn time_axis(mut r: Rect) -> Rect {
    r.min.x += 33.;
    r.max.x -= 4.;
    r
}

fn paint_columns(p: &egui::Painter, area: Rect, frames: &[ContourFrame]) {
    let n = frames.len();
    let bin = n.div_ceil(area.width().max(1.) as usize);
    let x = |i: usize| area.left() + area.width() * i as f32 / n as f32;
    // At most one pair of markers and four bars per screen point, sent to
    // egui as one mesh, independent of the length of the timeline.
    let mut mesh = Mesh::default();
    for (i, part) in frames.chunks(bin).enumerate() {
        let a = x(i * bin);
        let b = x((i * bin + bin).min(n));
        let rect = |top, bottom| Rect::from_min_max(pos2(a, top), pos2(b, bottom));
        for axis in 0..4 {
            let y = area.top() + 14. * axis as f32;
            let f = part
                .iter()
                .max_by(|a, b| a.after.longest[axis].total_cmp(&b.after.longest[axis]))
                .unwrap();
            let d = f.before.gap[axis] - f.after.gap[axis];
            let color = if d > 0.005 {
                MINT
            } else if d < -0.005 {
                SPEED
            } else {
                TRACE
            };
            let h = (f.after.longest[axis] * 11.).ceil() as f32;
            if h > 0. {
                mesh.add_colored_rect(rect(y + 11. - h, y + 11.), color);
            } else if d > 0.005 {
                // A hole closed completely. Keep a thin improvement mark.
                mesh.add_colored_rect(rect(y + 11., y + 12.), MINT);
            }
        }
        if part.iter().any(|f| f.donated > 0) {
            mesh.add_colored_rect(rect(area.bottom() - 5., area.bottom() - 3.), GOLD);
        }
        if part.iter().any(|f| f.received > 0) {
            mesh.add_colored_rect(rect(area.bottom() - 2., area.bottom()), GHOST);
        }
    }
    if !mesh.is_empty() {
        p.add(egui::Shape::mesh(mesh));
    }
}

fn worst_tick(c: &Contour, frames: &[Frame]) -> Option<u32> {
    c.frames
        .iter()
        .zip(frames)
        .enumerate()
        .filter(|(_, (_, f))| f.active)
        .max_by(|(_, (a, _)), (_, (b, _))| a.risk.total_cmp(&b.risk))
        .map(|(i, _)| i as u32)
}

pub(super) fn chart(
    ui: &mut Ui,
    c: &Contour,
    pulses: &[Frame],
    now: u32,
    detail: Option<usize>,
    wide: bool,
) -> Option<u32> {
    let base = detail.unwrap_or_default();
    let frames = c.frames.get(base..)?;
    let frames = if detail.is_some() {
        &frames[..frames.len().min(DETAIL)]
    } else {
        frames
    };
    if frames.is_empty() || pulses.len() != c.frames.len() {
        return None;
    }
    let mut seek = None;
    let (r, response) = ui.allocate_exact_size(
        vec2(ui.available_width().max(73.), 60.),
        Sense::click_and_drag(),
    );
    hit(response.clone(), "轮廓热图");
    let p = ui.painter_at(r);
    let area = time_axis(r);
    let n = frames.len();
    let x = |t: usize| area.left() + area.width() * (t as f32 + 0.5) / n as f32;
    if ui.is_rect_visible(r) {
        p.rect_filled(r, 3., BACK);
        for (axis, name) in AXES.iter().enumerate() {
            let y = r.top() + 14. * axis as f32;
            p.text(
                pos2(r.left() + 3., y + 6.),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(11.),
                DIM,
            );
        }
        paint_columns(&p, area, frames);
        if (base..base + n).contains(&(now as usize)) {
            p.vline(x(now as usize - base), r.y_range(), (1., Color32::WHITE));
        }
    }
    let mut t = (now as usize).min(c.frames.len() - 1);
    if let Some(pos) = response
        .hover_pos()
        .or_else(|| response.interact_pointer_pos())
        && (pos.x >= area.left() || response.dragged())
    {
        t = base + (((pos.x - area.left()) * n as f32 / area.width()) as usize).min(n - 1);
        if response.clicked() || response.dragged() {
            seek = Some(t as u32);
        }
        p.vline(x(t - base), r.y_range(), (1., GOLD));
        let f = c.frames[t];
        let mut text = format!("第 {t} 刻    借出 {} · 收到 {}", f.donated, f.received);
        if pulses[t].active {
            text.push_str("\n预计缺口 / 最长断线（占弧长）");
            for (i, name) in AXES.iter().enumerate() {
                text.push_str(&format!(
                    "\n{name}   {:.0}% → {:.0}%    /    {:.0}% → {:.0}%",
                    100. * f.before.gap[i],
                    100. * f.after.gap[i],
                    100. * f.before.longest[i],
                    100. * f.after.longest[i]
                ));
            }
        } else {
            text.push_str("\n这一刻没有可分析的笔触。");
        }
        response.on_hover_text(text);
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        let summary = if pulses[t].active {
            format!("{t} 刻 · 最长断线 {:.0}%", 100. * c.frames[t].risk)
        } else {
            format!("{t} 刻 · 无轮廓")
        };
        ui.small(summary).on_hover_text(LEGEND);
        if wide {
            ui.colored_label(MINT, "改善");
            ui.colored_label(SPEED, "退化");
        }
        if hit(ui.small_button("最差一刻"), "最差轮廓") {
            seek = worst_tick(c, pulses);
        }
        if !c.transfers.is_empty() && hit(ui.small_button("下次借点"), "下次借点") {
            seek = c
                .transfers
                .iter()
                .map(|tr| tr.to)
                .min_by_key(|&v| (v <= now, v));
        }
        if let Some(here) = c.frames.get(now as usize)
            && (here.received > 0 || here.donated > 0)
        {
            for &tr in c
                .transfers
                .iter()
                .filter(|tr| tr.from == now || tr.to == now)
                .take(2)
            {
                link(ui, tr, now, &mut seek);
            }
        }
        if !wide {
            ui.small(format!("保护拦截 {} 次", c.guarded))
                .on_hover_text("计算时排除的候选或窗口总数，同一刻可触发多次。");
        }
    });
    if !wide {
        ui.collapsing("预算流向与图例", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(MINT, "改善");
                ui.colored_label(SPEED, "退化");
                ui.colored_label(GOLD, "借出");
                ui.colored_label(GHOST, "收到");
            });
            ui.small("柱高表示最长断线。点击记录可在出借和接收刻之间切换。");
            if c.transfers.is_empty() {
                ui.small("当前笔触没有跨拍借点。");
                return;
            }
            egui::ScrollArea::vertical().max_height(128.).show_rows(
                ui,
                21.,
                c.transfers.len(),
                |ui, rows| {
                    for &tr in &c.transfers[rows] {
                        link(ui, tr, now, &mut seek);
                    }
                },
            );
        });
    }
    seek
}
