use super::super::appearance::{self, Tab};
use super::*;
use egui::{Align2, FontId, vec2};
use mcfx::effect::stroke::Refine;

pub(in crate::studio::pen) struct BrushDrag {
    revision: Vec<u8>,
    tick: u32,
    index: usize,
    rect: Rect,
    line: Vec<Pos2>,
    closed: bool,
    initial: Refine,
    working: Refine,
    last: Option<f64>,
}
fn arc(line: &[Pos2], p: Pos2) -> Option<f64> {
    let (i, u, d) = nearest(line, p)?;
    (d <= 18.).then(|| (i as f64 + f64::from(u)) / (line.len() - 1) as f64)
}
pub(super) fn input(app: &mut Studio, ui: &Ui, r: &Response) {
    let (down, release, start, cancel, space, mods, mouse) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.primary_pressed(),
            !i.focused || i.key_pressed(Key::Escape),
            i.key_down(Key::Space),
            i.modifiers,
            i.pointer.interact_pos(),
        )
    });
    if app.pen.appearance.tab == Tab::Colors && !r.double_clicked() {
        let layer = &app.doc["emitters"][app.selected];
        if let Some(id) = layer["id"].as_str() {
            let line = links::project_arc(app, r.rect, id, app.tick);
            let s = mouse.and_then(|p| arc(&line, p));
            appearance::Desk::color_input(app, ui, r, &line, s);
        }
        return;
    }
    let desk = &mut app.pen.appearance;
    if cancel
        || desk.gesture.as_ref().is_some_and(|d| {
            d.tick != app.tick
                || d.index != app.selected
                || d.rect != r.rect
                || d.revision != app.snapshot
                || !down && !release
        })
    {
        if desk.gesture.take().is_some() {
            app.message = "已取消局部精修".into()
        }
        return;
    }
    if r.double_clicked()
        && let Some(p) = mouse
        && desk.gesture.is_none()
    {
        if select_nearest(app, r.rect, p) {
            app.pen.looks();
        }
        return;
    }
    if desk.tab != Tab::Brush {
        return;
    }
    let erase = desk.erase || mods.ctrl || mods.command;
    if start
        && !space
        && !mods.alt
        && !desk.dragging()
        && r.contains_pointer()
        && let Some(p) = mouse
    {
        let layer = &app.doc["emitters"][app.selected];
        let Ok(initial) = Refine::read(layer) else {
            return;
        };
        let line = links::project_arc(app, r.rect, layer["id"].as_str().unwrap(), app.tick);
        if arc(&line, p).is_none() {
            return;
        }
        app.running = false;
        app.pen.appearance.gesture = Some(BrushDrag {
            revision: app.snapshot.clone(),
            tick: app.tick,
            index: app.selected,
            rect: r.rect,
            line,
            closed: layer["source"]["settings"]["closed"] == true,
            working: initial.clone(),
            initial,
            last: None,
        });
    }
    let Some(mut drag) = app.pen.appearance.gesture.take() else {
        return;
    };
    let at = mouse
        .filter(|p| r.rect.contains(*p))
        .and_then(|p| arc(&drag.line, p));
    if let Some(s) = at {
        let mut dab = app.pen.appearance.brush;
        let prev = drag.last.unwrap_or(s);
        let mut delta = s - prev;
        if drag.closed && delta.abs() > 0.5 {
            delta -= delta.signum();
        }
        let n = (delta.abs() / (dab.radius * 0.48)).ceil().clamp(1., 128.) as usize;
        for i in 1..=n {
            dab.arc = prev + delta * (i as f64 / n as f64);
            if drag.closed {
                dab.arc = dab.arc.rem_euclid(1.)
            }
            dab.arc = (dab.arc.clamp(0., 1.) * 10000.).round() * 0.0001;
            if let Err(e) = drag.working.paint(dab, drag.closed, erase) {
                app.message = format!("已取消这次涂抹 · {e:#}");
                return;
            }
        }
    }
    drag.last = at;
    if release {
        if drag.initial != drag.working {
            appearance::store(app, &drag.working);
        }
    } else {
        app.pen.appearance.gesture = Some(drag);
    }
}
pub(super) fn paint(app: &Studio, r: &Response, p: &Painter) {
    let desk = &app.pen.appearance;
    let layer = &app.doc["emitters"][app.selected];
    let line = links::project_arc(app, r.rect, layer["id"].as_str().unwrap(), app.tick);
    if desk.tab == Tab::Colors {
        appearance::Desk::color_overlay(app, r, p, &line);
        return;
    }
    let Ok(current) = Refine::read(layer) else {
        return;
    };
    let ink = desk.gesture.as_ref().map_or(&current, |d| &d.working);
    let painting = desk.tab == Tab::Brush;
    let closed = layer["source"]["settings"]["closed"] == true;
    let message = if desk.gesture.is_some() {
        "松手提交这一笔   ·   Esc 取消"
    } else if painting && line.is_empty() {
        "当前骨架曲线暂不支持视口落笔，可用整笔和动画"
    } else if painting {
        "沿线涂抹   ·   Ctrl 擦除   ·   双击其他线条切换"
    } else {
        "双击笔触切换图层   ·   双击时间轴添加外观帧"
    };
    p.text(
        r.rect.left_bottom() + vec2(18., -15.),
        Align2::LEFT_BOTTOM,
        message,
        FontId::proportional(13.),
        DIM,
    );
    if line.len() < 2 {
        return;
    }
    if !painting {
        // Keep the art unobstructed. Only mark the two endpoints.
        for &v in [line.first().unwrap(), line.last().unwrap()] {
            p.circle_stroke(v, 4., (1., MINT));
        }
        return;
    }
    let at = r.hover_pos().and_then(|v| arc(&line, v));
    let mut dab = desk.brush;
    dab.arc = at.unwrap_or_default();
    let n = (line.len() - 1) as f64;
    for (i, w) in line.windows(2).enumerate() {
        let s = (i as f64 + 0.5) / n;
        let mark = ink.local_at(app.tick, s, closed);
        let brush = at.is_some() && dab.weight(s, closed) > 0.;
        let color = if brush {
            if desk.erase || r.ctx.input(|i| i.modifiers.command || i.modifiers.ctrl) {
                Color32::LIGHT_RED
            } else {
                GOLD
            }
        } else if mark != Default::default() {
            MINT
        } else {
            Color32::from_white_alpha(90)
        };
        p.line_segment(
            [w[0], w[1]],
            (
                if brush {
                    3.
                } else {
                    mark.size.clamp(0.7, 3.) as f32
                },
                color,
            ),
        );
    }
    for d in &ink.marks {
        p.circle_filled(line[(d.arc * n).round() as usize], 2., MINT);
    }
    if let Some(s) = at {
        let v = line[(s * n).round() as usize];
        p.circle_stroke(v, 6., (1.5, GOLD));
        p.text(
            v + vec2(10., -9.),
            Align2::LEFT_BOTTOM,
            format!("{:.1}%　局部 ×{:.2}", 100. * s, ink.local(s, closed).size),
            FontId::proportional(13.),
            GOLD,
        );
    }
}
