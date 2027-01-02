//! The property panel and the isolated renderer read the very same schedule.
use super::*;
mod contour;
use egui::{DragValue, RichText, Sense, Slider, pos2, vec2};
use mcfx::effect::{
    Effect,
    cadence::{Layer, Mode as Rhythm, Settings},
};

pub(in crate::studio) const SPEED: Color32 = Color32::from_rgb(255, 134, 118);
pub(in crate::studio) const GHOST: Color32 = Color32::from_rgb(186, 156, 255);

pub(super) fn read(row: &Value) -> Settings {
    row.get("cadence")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default()
}
pub(super) fn set(row: &mut Value, c: &Settings) {
    if *c == Settings::default() {
        row.as_object_mut().unwrap().remove("cadence");
    } else {
        row["cadence"] = json!(c);
    }
}

const DETAIL: usize = 48;

fn graph(ui: &mut Ui, l: &Layer, now: u32, wide: bool, detail: Option<usize>) -> Option<u32> {
    if l.frames.is_empty() {
        return None;
    }
    let (r, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), if wide { 72. } else { 64. }),
        Sense::click_and_drag(),
    );
    hit(resp.clone(), "发射节奏图");
    let p = ui.painter_at(r);
    p.rect_filled(r, 4., Color32::from_rgb(12, 20, 31));
    let r = if l.contour.is_some() {
        contour::time_axis(r).shrink2(vec2(0., 4.))
    } else {
        r.shrink(4.)
    };
    let base = detail.unwrap_or_default();
    let frames = if detail.is_some() {
        &l.frames[base..base + DETAIL]
    } else {
        &l.frames[..]
    };
    let n = frames.len();
    if !ui.is_rect_visible(r) {
        return None;
    }
    let peak = frames
        .iter()
        .map(|f| f.after.max(f.before))
        .max()
        .unwrap()
        .max(1) as f32;
    let speed = frames.iter().map(|f| f.speed as f32).fold(0.015, f32::max);
    let at = |i: usize| r.left() + r.width() * (i as f32 + 0.5) / n as f32;
    let mid = r.top() + r.height() * 0.53;
    let scale = r.height() * 0.42 / peak;
    let stride = r.width() / n as f32;
    // Only stack bars in a dense overview. In detail even the smaller of
    // two nonzero emissions should remain visible.
    let offset = if stride >= 4. {
        (stride * 0.22).min(3.)
    } else {
        0.
    };
    let width = if offset > 0. {
        1.8 * offset
    } else {
        stride.clamp(1., 4.)
    };
    let mut curve = vec![];
    // Keep isolated spikes visible when there are several ticks per pixel.
    let bin = n.div_ceil(r.width().max(1.) as usize).max(1);
    for (i, part) in frames.chunks(bin).enumerate() {
        let x = at(i * bin);
        let mut before = 0;
        let mut after = 0;
        let mut high = 0f32;
        let mut risk = 0f64;
        let mut ghost = 0f64;
        for f in part {
            before = before.max(f.before);
            after = after.max(f.after);
            high = high.max(f.speed as f32);
            risk = risk.max(f.lag_after);
            ghost = ghost.max(f.ghost_after);
        }
        let v = |y, z, c| {
            p.line_segment([pos2(x, y), pos2(x, z)], (width, c));
        };
        if before > 0 {
            p.vline(
                x - offset,
                (r.bottom() - scale * before as f32)..=r.bottom(),
                (width, Color32::from_rgb(93, 117, 144)),
            );
        }
        if after > 0 {
            p.vline(
                x + offset,
                (r.bottom() - scale * after as f32)..=r.bottom(),
                (width, MINT),
            );
        }
        if risk > 0.07 {
            v(mid - 2., mid + 1., GOLD);
        }
        if ghost > 0.6 {
            v(r.top(), r.top() + 2., GHOST);
        }
        curve.push(pos2(x, mid - 3. - high / speed * (mid - r.top() - 6.)));
    }
    if curve.len() >= 2 {
        p.add(egui::Shape::line(curve, (1.25, SPEED)));
    }
    p.vline(
        at((now as usize).saturating_sub(base).min(n - 1)),
        r.y_range(),
        (1., Color32::WHITE),
    );
    let tick = |x: f32| (((x - r.left()) / r.width().max(1.) * n as f32) as usize).min(n - 1);
    if let Some(pos) = resp.hover_pos() {
        let i = base + tick(pos.x);
        let f = l.frames[i];
        p.vline(at(i - base), r.y_range(), (1., GOLD));
        resp.clone().on_hover_text(format!(
            "第 {i} 刻   {:.3} 格/刻   转向 {:.1}°\n发射 {} 至 {}  ·  滞后 {:.2} 至 {:.2} 格\n预计余辉偏离 {:.0}% 至 {:.0}%   点击定位",
            f.speed,f.turn,f.before,f.after,f.lag_before,f.lag_after,100.*f.ghost_before,100.*f.ghost_after));
    }
    if resp.clicked() || resp.dragged() {
        resp.interact_pointer_pos()
            .map(|p| (base + tick(p.x)) as u32)
    } else {
        None
    }
}

// A speed peak may have no lag. The risk marker in the engine also weighs
// afterglow, so use it only to break ties when seeking the longest delay.
fn jumps(ui: &mut Ui, l: &Layer, tick: u32, wide: bool, seek: &mut Option<u32>) {
    if button(ui, "最大滞后") {
        let mut best = l.worst as usize;
        for (i, f) in l.frames.iter().enumerate() {
            if f.active && f.lag_after > l.frames[best].lag_after {
                best = i;
            }
        }
        *seek = Some(best as u32);
    }
    if let Some(&p) = l.peaks.first()
        && button(ui, "最快一刻")
    {
        *seek = Some(p);
    }
    if wide && l.peaks.len() > 1 && button(ui, "下一速度峰") {
        *seek = l
            .peaks
            .iter()
            .copied()
            .filter(|&p| p > tick)
            .min()
            .or_else(|| l.peaks.iter().copied().min());
    }
}

pub(in crate::studio) fn plot(ui: &mut Ui, l: &Layer, tick: u32, wide: bool) -> Option<u32> {
    if !l.note.is_empty() {
        ui.colored_label(GOLD, &l.note);
    }
    if l.frames.is_empty() {
        return None;
    }
    let n = l.frames.len();
    let scope = ui.make_persistent_id(("cadence-detail", &l.id, n, wide));
    let center = (tick as usize)
        .saturating_sub(DETAIL / 2)
        .min(n.saturating_sub(DETAIL));
    let mut detail = ui.data(|d| d.get_temp::<usize>(scope));
    // The axis stays still while scrubbing. Reframe only after playback or
    // a jump has left the current section.
    if let Some(left) = detail
        && !(left..left + DETAIL).contains(&(tick as usize))
    {
        detail = Some(center);
    }
    let mut seek = None;
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(SPEED, "速度");
        ui.colored_label(GOLD, "滞后");
        ui.colored_label(GHOST, "旧迹");
        ui.colored_label(DIM, "原发射");
        ui.colored_label(MINT, "当前");
        if n > DETAIL {
            let (caption, hint) = if detail.is_some() {
                ("全段", "返回整段节奏图")
            } else {
                ("放大", "围绕播放头看 48 刻。左栏为原发射，右栏为当前发射。")
            };
            if hit(ui.small_button(caption).on_hover_text(hint), "节奏图缩放") {
                detail = if detail.is_some() { None } else { Some(center) };
            }
            if let Some(left) = detail {
                ui.data_mut(|d| d.insert_temp(scope, left));
                if wide {
                    ui.small(format!("第 {left} 至 {} 刻", left + DETAIL - 1));
                }
            } else {
                ui.data_mut(|d| d.remove::<usize>(scope));
            }
        }
        if wide {
            ui.separator();
            ui.label(format!(
                "空刻 {} 至 {}   跨拍调配 {} 条",
                l.empty_before, l.empty_after, l.borrowed
            ));
            if let Some(f) = l.frames.get(tick as usize) {
                ui.label(format!(
                    "第 {tick} 刻   {:.3} 格/刻   {} 至 {} 条   滞后 {:.2} 至 {:.2} 格",
                    f.speed, f.before, f.after, f.lag_before, f.lag_after
                ));
            }
            jumps(ui, l, tick, wide, &mut seek);
        }
    });
    seek = graph(ui, l, tick, wide, detail).or(seek);
    if let Some(ct) = &l.contour {
        seek = contour::chart(ui, ct, &l.frames, tick, detail, wide).or(seek);
    }
    if !wide {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 3.;
            ui.spacing_mut().item_spacing.x = 4.;
            ui.small(format!("空刻 {} 至 {}", l.empty_before, l.empty_after))
                .on_hover_text("统计可见区间内没有新发射的刻数，尚存的余辉仍然可见。");
            jumps(ui, l, tick, wide, &mut seek);
        });
        if let Some(f) = l.frames.get(tick as usize) {
            ui.small(format!(
                "第 {tick} 刻 · {:.3} 格/刻 · {} 至 {} 条",
                f.speed, f.before, f.after
            ));
        }
    }
    seek
}

// Ignore intentional tapers and layers that only draw a point or two to
// begin with. Only compare a split to the same beat's admitted original.
fn sparse_pulses(l: &Layer, start: usize, step: usize) -> Option<(usize, u32)> {
    if step < 2 {
        return None;
    }
    let mut count = 0;
    let mut fastest = None;
    for (i, f) in l.frames.iter().enumerate().skip(start) {
        if !(1..=2).contains(&f.after) || !f.active || f.before == f.after {
            continue;
        }
        let beat = i - (i - start) % step;
        if l.frames[beat].before < 3 {
            continue;
        }
        count += 1;
        if fastest.is_none_or(|(_, speed)| f.speed > speed) {
            fastest = Some((i as u32, f.speed));
        }
    }
    fastest.map(|(t, _)| (count, t))
}

pub(in crate::studio) fn panel(
    ui: &mut Ui,
    row: &mut Value,
    fx: &Effect,
    tick: u32,
    duration: u32,
    brush: Option<&mut bool>,
) -> Option<u32> {
    let mut seek = None;
    let mut c = read(row);
    let old = c.clone();
    let id = row["id"].as_str().unwrap_or_default();
    if row["schedule"]["type"] == "once" {
        ui.colored_label(GOLD, "单次发射保留原刻。需要补刻时请改为重复发射。");
        return None;
    }
    ui.horizontal_wrapped(|ui| {
        for (mode, name) in [
            (Rhythm::Fixed, "固定"),
            (Rhythm::Uniform, "匀时"),
            (Rhythm::Motion, "随动"),
            (Rhythm::Smart, "智能"),
            (Rhythm::Contour, "保真"),
        ] {
            if mode != Rhythm::Contour && c.screen.is_some() {
                ui.add_enabled(false, egui::Button::selectable(false, name))
                    .on_disabled_hover_text("在「补笔」页先关闭屏幕保真，可保留原来的节奏参数。");
            } else {
                hit(
                    ui.selectable_value(&mut c.mode, mode, name),
                    &format!("节奏{name}"),
                );
            }
        }
    });
    ui.small(match c.mode {
        Rhythm::Fixed => "照原间隔发射。切换模式会保留手绘保护段。",
        Rhythm::Uniform => "把一拍的点均匀分到相邻几刻。",
        Rhythm::Motion => "速度升高时，优先补上移动最远的刻。",
        Rhythm::Smart => "按速度、转弯和余辉，为急转留出点数。",
        Rhythm::Contour => "预看下一段轮廓，比较补点与出借的代价。",
    });
    if c.mode == Rhythm::Contour {
        if c.component_projection || fx.has_component_layout() {
            hit(
                ui.checkbox(&mut c.component_projection, "按组件位置补笔")
                    .on_hover_text("用摆放后的轮廓重算采样，旧作品默认保留原排程。已有独立时间的组件只评估断口，出场与发射时刻保持不变。"),
                "按组件位置补笔",
            );
        }
        contour::controls(ui, &mut c);
        if c.screen.is_some() {
            ui.colored_label(MINT, "已启用屏幕保真 · 在「补笔」页管理");
        }
    }
    let mut step = row["schedule"]["interval_ticks"].as_u64().unwrap_or(1) as u32;
    let old_step = step;
    ui.horizontal_wrapped(|ui| {
        ui.label("原间隔");
        ui.add(DragValue::new(&mut step).range(1..=72000).suffix(" 刻"));
        if step == 1 && button(ui, "改为隔刻") {
            step = 2;
        }
        if c.mode != Rhythm::Fixed && c.screen.is_none() && button(ui, "还原节奏") {
            c = Settings {
                pins: std::mem::take(&mut c.pins),
                ..Settings::default()
            };
        }
    });
    if step == 1 && c.mode != Rhythm::Fixed {
        ui.colored_label(GOLD, "已经逐刻发射。拉开原间隔才能重新分配。");
    }
    if let Some(erase) = brush {
        ui.horizontal_wrapped(|ui| {
            hit(
                ui.selectable_value(erase, false, RichText::new("保护段").color(GOLD)),
                "节奏保护",
            );
            hit(ui.selectable_value(erase, true, "擦除"), "节奏擦除");
            if !c.pins.is_empty() && button(ui, "清空保护段") {
                c.pins.clear();
            }
        });
        ui.small(format!("沿线拖动 · Ctrl 擦除 · 已保护 {} 段", c.pins.len()));
    }
    if c.mode != Rhythm::Fixed {
        if let Some(report) = fx.cadence_report()
            && let Some(l) = report.layer(id)
        {
            if !report.warning.is_empty() {
                ui.colored_label(GOLD, &report.warning);
            }
            seek = plot(ui, l, tick, false);
            let (a, b) = (report.before, report.after);
            ui.label(format!(
                "总量 {} 至 {}  ·  峰值 {} 至 {}",
                a.total, b.total, a.peak, b.peak
            ));
            ui.small(format!(
                "预计在场 {} 至 {} / {}  ·  调配 {} 条",
                a.alive, b.alive, report.alive_limit, l.borrowed
            ))
            .on_hover_text(
                "按整件作品的原版寿命估计，统计在发布画质抽稀之前。实际存活可能超过估计，请用 Observer 复核。调配只统计本层跨拍移动的命令。",
            );
            if let Some(range) = fx.lifetime_range() {
                let color = if range.upper > report.alive_limit {
                    GOLD
                } else {
                    DIM
                };
                ui.colored_label(color,format!("90% 峰值区间 {}–{} · 预留 {} 颗",range.lower,range.upper,range.reserve))
                    .on_hover_text(format!("按独立寿命模型估计整段原稿。风险峰在第 {} 刻，合并下一刻收包的压力估计 {} 颗。概率范围不覆盖网络和客户端停顿。",range.risk_tick,range.stress));
            }
            let start = row["schedule"]["start_tick"].as_u64().unwrap_or_default() as usize;
            if row["source"]["kind"] == KIND
                && let Some((n, t)) = sparse_pulses(l, start, old_step as usize)
            {
                ui.colored_label(GOLD, format!("拆分后有 {n} 刻只画一两个点，弯处可能断开。"));
                ui.horizontal_wrapped(|ui| {
                    if button(ui, "定位稀疏处") {
                        seek = Some(t);
                    }
                    if c.minimum < 3 && hit(ui.button("保底 3 点")
                        .on_hover_text("按可用点数提高每批保底。点数不足时可能保留原间隔，可用 Ctrl+Z 撤销。"), "保底 3 点") {
                        c.minimum = 3;
                    }
                });
            }
        }
        ui.separator();
        if c.mode != Rhythm::Uniform {
            ui.add(
                Slider::new(&mut c.sensitivity, 0.0..=1.)
                    .max_decimals(2)
                    .text("速度灵敏度"),
            );
        }
        ui.add(
            Slider::new(&mut c.contour, 0.0..=1.)
                .max_decimals(2)
                .text("轮廓保留"),
        )
        .on_hover_text("每次发射至少保留的比例。比例越高，越难拆成多次发射。");
        if matches!(c.mode, Rhythm::Smart | Rhythm::Contour) {
            ui.add(
                Slider::new(&mut c.afterglow, 0.0..=1.)
                    .max_decimals(2)
                    .text("余辉权重"),
            );
        }
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut c.lock_total, "锁总量"), "锁总量");
            hit(ui.checkbox(&mut c.lock_peak, "锁峰值"), "锁峰值");
        })
        .response
        .on_hover_text("所有启用节奏的图层共享作品上限，任一图层锁定即生效。");
        ui.collapsing("区间、隔断与预算", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut c.window)
                        .range(2..=256)
                        .prefix("窗口 ")
                        .suffix(" 刻"),
                );
                ui.add(
                    DragValue::new(&mut c.minimum)
                        .range(1..=2048)
                        .prefix("保底 ")
                        .suffix(" 点"),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut c.start)
                        .range(0..=duration - 1)
                        .prefix("起 "),
                );
                if c.end != 0 && c.end <= c.start {
                    c.end = c.start + 1;
                }
                let mut end = if c.end == 0 { duration } else { c.end };
                if ui
                    .add(
                        DragValue::new(&mut end)
                            .range(c.start + 1..=duration)
                            .prefix("止 "),
                    )
                    .changed()
                {
                    c.end = if end == duration { 0 } else { end };
                }
                if button(ui, "全程") {
                    c.start = 0;
                    c.end = 0;
                }
            });
            ui.small("止刻不含在内。每个隔断重新计算窗口。");
            if let Ok(i) = c.boundaries.binary_search(&tick) {
                if button(ui, "删除本刻隔断") {
                    c.boundaries.remove(i);
                }
            } else if c.boundaries.len() < 128 && tick < duration && button(ui, "本刻加隔断") {
                c.boundaries.push(tick);
                c.boundaries.sort_unstable();
            }
            ui.horizontal_wrapped(|ui| {
                for &t in &c.boundaries {
                    if ui.small_button(t.to_string()).clicked() {
                        seek = Some(t);
                    }
                }
            });
            ui.add(
                DragValue::new(&mut c.alive_limit)
                    .range(0..=16384)
                    .prefix("预计在场上限 "),
            );
            ui.small(
                "0 继承视觉预算，未启用时沿用原排程的预计峰值。实机寿命会波动，请给峰值留出余量。",
            );
            if c.window < step {
                ui.colored_label(GOLD, "窗口短于原间隔，放不下一整拍。请增大窗口。");
            }
        });
        if row["source"]["kind"] == KIND {
            ui.small("F6 > 笔迹检查 > 原排程对照");
        }
    }
    if old != c {
        set(row, &c);
    }
    if old_step != step {
        row["schedule"]["interval_ticks"] = json!(step);
    }
    seek
}
