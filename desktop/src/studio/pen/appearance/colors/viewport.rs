//! Stops follow the projected material arc, including reversed shared looks.
//! An in-progress drag has no effect on saved bytes or undo until release.
use super::*;
pub(super) struct Move {
    row: usize,
    tick: u32,
    rect: Rect,
    source: Vec<u8>,
    scope: Scope,
    index: usize,
    dest: f64,
}
pub(super) fn pos(line: &[Pos2], arc: f64) -> Pos2 {
    let s = arc.clamp(0., 1.) * (line.len() - 1) as f64;
    let i = (s.floor() as usize).min(line.len() - 2);
    line[i].lerp(line[i + 1], (s - i as f64) as f32)
}
impl Desk {
    pub(in crate::studio::pen) fn color_input(
        app: &mut Studio,
        ui: &Ui,
        r: &Response,
        line: &[Pos2],
        s: Option<f64>,
    ) {
        let Ok(mut m) = Model::load(app) else { return };
        if app.pen.appearance.colors.tool == Tool::Light {
            let mut board = std::mem::take(&mut app.pen.appearance.colors.lighting);
            let handled = board.mark(app, ui, r, &mut m, s);
            app.pen.appearance.colors.lighting = board;
            if !handled {
                lighting::Board::input(app, ui, r, &mut m);
            }
            return;
        }
        let (down, release, start, cancel, space, mods, pointer) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.primary_pressed(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.key_down(egui::Key::Space),
                i.modifiers,
                i.pointer.interact_pos(),
            )
        });
        let e = &mut app.pen.appearance.colors;
        let scope = m.scope(e.scope);
        if cancel
            || line.len() < 2
            || e.pointer.as_ref().is_some_and(|g| {
                g.source != app.snapshot
                    || g.tick != app.tick
                    || g.row != app.selected
                    || g.rect != r.rect
                    || g.scope != scope
                    || !down && !release
            })
        {
            if e.pointer.take().is_some() {
                app.message = "已取消色标拖动".into();
            }
            return;
        }
        if e.tool == Tool::Flow {
            if let Some(s) = s.filter(|_| start && r.contains_pointer() && !space && !mods.alt) {
                e.probe = s;
            }
            return;
        }
        if e.tool != Tool::Grade {
            return;
        }
        let mut grade = m.grade(scope).clone();
        if start
            && !space
            && !mods.alt
            && r.contains_pointer()
            && !e.dragging()
            && let Some(p) = pointer
        {
            let near = grade
                .stops
                .iter()
                .enumerate()
                .map(|(i, k)| (i, pos(line, m.material(scope, k.at)).distance(p)))
                .filter(|(_, d)| *d <= 11.)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((index, _)) = near {
                e.stop = index;
                app.running = false;
                e.pointer = Some(Move {
                    row: app.selected,
                    tick: app.tick,
                    rect: r.rect,
                    source: app.snapshot.clone(),
                    scope,
                    index,
                    dest: grade.stops[index].at,
                });
            } else if mods.shift
                && let Some(a) = s
            {
                if grade.stops.len() >= 32 {
                    app.message = "渐变最多 32 个色标".into();
                    return;
                }
                e.stop = curve::add(&mut grade, &m.score, m.material(scope, a));
                m.put(scope, grade);
                m.commit(app);
                return;
            }
        }
        if let Some(moving) = &mut e.pointer
            && let Some(a) = s
            && (r.dragged() || r.drag_stopped())
        {
            moving.dest = m.material(scope, a);
        }
        if release && let Some(moving) = e.pointer.take() {
            e.stop = curve::reposition(&mut grade, moving.index, moving.dest);
            m.put(scope, grade);
            m.commit(app);
        }
    }
    pub(in crate::studio::pen) fn color_overlay(
        app: &Studio,
        r: &Response,
        p: &egui::Painter,
        line: &[Pos2],
    ) {
        let e = &app.pen.appearance.colors;
        let Ok(m) = Model::load(app) else { return };
        if e.tool == Tool::Light {
            if !e.lighting.marks(app, r, p, &m, line) {
                e.lighting.draw(app, r, p, &m);
            }
            return;
        }
        let flow = e.tool == Tool::Flow;
        let msg = if line.len() < 2 {
            "此类笔触可在右侧色带编辑"
        } else if e.pointer.is_some() {
            "松手提交色标 · Esc 取消"
        } else if flow {
            "单击笔触移动传播探针 · 右侧查看触达时刻"
        } else if e.tool == Tool::Grade {
            "Shift 点线添加色标 · 沿线拖色标 · 双击换笔"
        } else {
            "双击笔触切换图层"
        };
        p.text(
            r.rect.left_bottom() + vec2(17., -16.),
            Align2::LEFT_BOTTOM,
            msg,
            FontId::proportional(13.),
            DIM,
        );
        if line.len() < 2 {
            return;
        }
        if flow {
            let a = pos(line, e.probe);
            let label = app
                .effect
                .color_passage(&m.id, app.tick, e.probe)
                .map(|v| format!("触达 {:.1} 刻 · {:.0}%", v.begin, v.weight * 100.))
                .unwrap_or_else(|| "未启用传播".into());
            p.circle_stroke(a, 7., (2., MINT));
            p.text(
                a + vec2(10., -8.),
                Align2::LEFT_BOTTOM,
                label,
                FontId::proportional(14.),
                MINT,
            );
            return;
        }
        if e.tool != Tool::Grade {
            return;
        }
        let scope = m.scope(e.scope);
        let mut g = m.grade(scope).clone();
        let choice = e
            .pointer
            .as_ref()
            .map_or(e.stop, |d| curve::reposition(&mut g, d.index, d.dest));
        if g.stops.is_empty()
            || (e.pointer.is_none()
                && !r.ctx.input(|i| i.modifiers.shift)
                && !r
                    .hover_pos()
                    .is_some_and(|p| line.iter().any(|v| v.distance(p) < 32.)))
        {
            return;
        }
        if e.pointer.is_some() || r.ctx.input(|i| i.modifiers.shift) {
            for (i, segment) in line.windows(2).enumerate() {
                let u = (i as f64 + 0.5) / (line.len() - 1) as f64;
                if let Some(rgb) = g.gradient(&m.score, m.material(scope, u)) {
                    p.line_segment([segment[0], segment[1]], (2., color(rgb)));
                }
            }
        }
        for (i, k) in g.stops.iter().enumerate() {
            let a = pos(line, m.material(scope, k.at));
            let radius = if i == choice { 6. } else { 4.2 };
            p.circle_filled(
                a,
                radius,
                color(k.color.resolve(&m.score).unwrap_or_default()),
            );
            p.circle_stroke(a, radius, (1.35, INK));
            p.circle_stroke(
                a,
                radius + 1.,
                (1., if i == choice { MINT } else { Color32::WHITE }),
            );
            if i == choice && e.pointer.is_some() {
                p.text(
                    a - vec2(0., 12.),
                    Align2::CENTER_BOTTOM,
                    format!("{} · {:.1}%", scope.label(), k.at * 100.),
                    FontId::proportional(14.),
                    MINT,
                );
            }
        }
    }
}
