//! World-space manipulators with a local draft. Mouse motion never recompiles
//! a pattern and cancelling the gesture cannot touch the undo stack.
use super::super::motion::{self, Tool, change, unit};
use super::*;
use egui::{Align2, FontId, vec2};
use mcfx::effect::stroke::{Drive, MotionEdit, StrokeMotion, WindKind, WindZone, motions};
const SKY: Color32 = Color32::from_rgb(117, 193, 250);

#[derive(Clone, Copy, PartialEq)]
enum Handle {
    Tip,
    Local,
    Center,
    Axis,
    Radius,
    Paint,
}

pub(in crate::studio::pen) struct WindDrag {
    handle: Handle,
    tool: Tool,
    layer: String,
    index: usize,
    revision: Vec<u8>,
    rect: Rect,
    from: Pos2,
    tick: u32,
    depth: bool,
    animate: bool,
    base: Point,
    delta: Point,
    original: StrokeMotion,
    field: Option<WindZone>,
    brush: Option<Drive>,
    line: Vec<Pos2>,
    previous: Option<f64>,
    moved: bool,
    last: Option<(Pos2, bool)>,
    lines: Vec<(bool, Vec<Pos2>)>,
    warning: Option<String>,
}

fn handles(z: &WindZone, t: f64, c: Camera, rect: Rect) -> [(Handle, Point, Pos2); 3] {
    let center = z.origin(t);
    let axis = change(center, unit(z.axis), (z.radius * 0.5).clamp(0.8, 3.));
    let right = c.plane(vec2(1., 0.)).map(f64::from);
    // Offset the radius handle away from the axis arrow even with the default +X axis.
    let r = change(center, right, -z.radius);
    [
        (Handle::Center, center),
        (Handle::Axis, axis),
        (Handle::Radius, r),
    ]
    .map(|(h, p)| (h, p, c.project(rect, f32x(p)).0))
}

impl WindDrag {
    fn start(app: &Studio, r: Rect, p: Pos2, mods: egui::Modifiers) -> Option<Self> {
        let desk = &app.pen.motion;
        let s = stroke(&app.doc["emitters"][app.selected])?;
        let list = motions(&app.doc).ok()?;
        let m = desk.selected(&list, &s)?;
        let layer = app.doc["emitters"][app.selected]["id"].as_str()?;
        let d = s.drives.iter().find(|d| d.motion == m.id);
        let t = f64::from(app.tick);
        let mut line = vec![];
        let (h, base) = match desk.tool {
            Tool::Field => {
                let z = m.field.as_ref()?;
                let (h, a, _) = handles(z, t, app.camera, r)
                    .into_iter()
                    .filter(|(h, _, _)| {
                        *h != Handle::Axis || matches!(z.kind, WindKind::Front | WindKind::Vortex)
                    })
                    .filter(|(_, _, at)| at.distance(p) <= 13.)
                    .min_by(|a, b| a.2.distance(p).total_cmp(&b.2.distance(p)))?;
                (h, a)
            }
            Tool::Shared | Tool::Instance => {
                d?;
                let a = app.effect.stroke_anchor(layer, app.tick, 1.)?;
                if app.camera.project(r, f32x(a)).0.distance(p) > 15. {
                    return None;
                }
                (
                    if desk.tool == Tool::Instance {
                        Handle::Local
                    } else {
                        Handle::Tip
                    },
                    a,
                )
            }
            Tool::Paint => {
                d?;
                line = links::project_arc(app, r, layer, app.tick);
                if nearest(&line, p)?.2 > 20. {
                    return None;
                }
                (Handle::Paint, [0.; 3])
            }
            _ => return None,
        };
        Some(Self {
            handle: h,
            tool: desk.tool,
            layer: layer.into(),
            index: app.selected,
            revision: app.snapshot.clone(),
            rect: r,
            from: p,
            tick: app.tick,
            depth: mods.shift,
            animate: desk.animate,
            base,
            delta: [0.; 3],
            original: m.clone(),
            field: m.field.clone(),
            brush: d.cloned(),
            line,
            previous: None,
            moved: false,
            last: None,
            lines: vec![],
            warning: None,
        })
    }
    fn update(&mut self, app: &Studio, p: Pos2, erase: bool) {
        let c = app.camera;
        let r = self.rect;
        let diff = p - self.from;
        let t = f64::from(self.tick);
        if self.handle == Handle::Paint {
            if let Some(d) = &mut self.brush
                && let Some((i, u, dist)) = nearest(&self.line, p)
                && dist < 24.
            {
                let a = (i as f64 + f64::from(u)) / (self.line.len() - 1) as f64;
                let start = self.previous.unwrap_or(a);
                let radius = app.pen.motion.radius;
                let v = if erase { 1. } else { app.pen.motion.strength };
                let n = (((a - start).abs() * 3. / radius).ceil() as usize).clamp(1, 256);
                if self.previous.is_none_or(|x| (x - a).abs() > 0.0001) {
                    for i in 1..=n {
                        d.paint(start + (a - start) * i as f64 / n as f64, radius, v);
                    }
                    self.moved = true;
                }
                self.previous = Some(a);
            } else {
                self.previous = None
            }
            return;
        }
        self.moved = diff.length() > 2.;
        let z = c.depth(f32x(self.base));
        self.delta = if self.depth {
            scale(facing(c), -diff.y / c.base(r))
        } else {
            c.plane(diff * (1. - z / 25.).clamp(0.4, 2.) / c.base(r))
        }
        .map(f64::from);
        if let Some(zone) = &self.original.field {
            let mut draft = zone.clone();
            let anchor = zone.origin(t);
            let moved = change(self.base, self.delta, 1.);
            match self.handle {
                Handle::Center if self.animate => {
                    if draft.path.is_empty() && self.tick > 0 {
                        draft.move_origin(0, anchor);
                    }
                    draft.move_origin(self.tick, moved);
                }
                Handle::Center => draft.center = change(zone.center, self.delta, 1.),
                Handle::Axis => draft.axis = unit(change(moved, anchor, -1.)),
                Handle::Radius => {
                    draft.radius = change(moved, anchor, -1.)
                        .iter()
                        .map(|x| x * x)
                        .sum::<f64>()
                        .sqrt()
                        .clamp(0.01, 2048.)
                }
                _ => {}
            }
            self.field = Some(draft);
        }
    }
    fn operation(&self, app: &Studio) -> anyhow::Result<MotionEdit> {
        use anyhow::{Context, ensure};
        let layer = self.layer.clone();
        let m = self.original.clone();
        let t = f64::from(self.tick);
        let op = match self.handle {
            Handle::Paint => MotionEdit::Bind {
                layer,
                drive: self.brush.clone().context("请先绑定本笔")?,
            },
            Handle::Tip | Handle::Local => {
                let s = stroke(&app.doc["emitters"][self.index]).context("请选择笔触")?;
                let mut flex = s.flex.unwrap_or_default();
                ensure!(flex.weight > 1e-6, "形变权重为零，请先调整「关联」中的权重");
                let local = app
                    .effect
                    .layer_map(&layer, self.tick)
                    .and_then(|a| a.local_vector(self.delta))
                    .context("图层缩放为零")?;
                if self.handle == Handle::Local {
                    if flex.keys.is_empty() && self.tick > 0 {
                        flex.set(0, [0.; 3]);
                    }
                    flex.set(self.tick, change(flex.value(t), local, 1. / flex.weight));
                    MotionEdit::Local {
                        layer,
                        flex: Some(flex),
                    }
                } else {
                    let d = self.brush.clone().context("请先绑定本笔")?;
                    let rest = app
                        .effect
                        .stroke_rest(&layer, self.tick, 1.)
                        .context("缺少梢点")?;
                    ensure!(
                        !m.locked(motions(&app.doc)?.iter().any(|v| v.enabled && v.solo)),
                        "共享动作已静音"
                    );
                    let (key, fade) = d.clock(&m, t, rest).context("当前刻动作未开始或已静音")?;
                    // A forward gesture can extend a clip past its last key.
                    let age = if d.reverse || d.repeat {
                        key
                    } else {
                        (t - f64::from(d.delay) - m.field.as_ref().map_or(0., |z| z.lag(t, rest)))
                            * d.rate
                    };
                    let factor = d.gain
                        * d.weight(1.)
                        * fade
                        * flex.weight
                        * m.field.as_ref().map_or(1., |z| z.coverage(t, rest));
                    ensure!(
                        factor.abs() > 0.0001,
                        "梢点当前不受风，请调整覆盖范围、增益、遮罩或淡入淡出"
                    );
                    let mut v = if m.field.is_some() { self.delta } else { local };
                    if let Some(z) = &m.field
                        && matches!(z.kind, WindKind::Radial | WindKind::Vortex)
                    {
                        let dir = unit(change(rest, z.origin(t), -1.));
                        let [x, y, z0] = unit(z.axis);
                        let [a, b, c] = dir;
                        let axis = if z.kind == WindKind::Radial {
                            dir
                        } else {
                            unit([y * c - z0 * b, z0 * a - x * c, x * b - y * a])
                        };
                        v = [(0..3).map(|i| axis[i] * self.delta[i]).sum(), 0., 0.];
                    }
                    let tick = age.round() as u32;
                    let delta = change(m.value(f64::from(tick)), v, 1. / factor);
                    MotionEdit::Key {
                        motion: m.id,
                        from: None,
                        tick,
                        delta,
                    }
                }
            }
            _ => MotionEdit::Field {
                motion: m.id,
                field: self.field.clone(),
            },
        };
        Ok(op)
    }
    fn commit(self, app: &mut Studio) -> anyhow::Result<()> {
        if self.moved {
            let op = self.operation(app)?;
            motion::submit(app, &[op]);
        }
        Ok(())
    }

    // Reuse the shared solver for this frame only. Never reschedule a parent
    // or a release while the pointer is held. Show the selected stroke and a
    // bounded number of other independent stems.
    fn preview(&mut self, app: &Studio) -> anyhow::Result<()> {
        use anyhow::Context;
        self.lines.clear();
        if !self.moved {
            return Ok(());
        }
        let op = self.operation(app)?;
        let mut list = motions(&app.doc)?;
        let active = list
            .iter_mut()
            .find(|m| m.id == self.original.id)
            .context("动作已移除")?;
        let shared = match &op {
            MotionEdit::Key { tick, delta, .. } => {
                active.key(None, *tick, *delta)?;
                true
            }
            MotionEdit::Field { field, .. } => {
                active.field.clone_from(field);
                true
            }
            _ => false,
        };
        let items = app.doc["emitters"].as_array().context("缺少图层")?;
        let others = (0..items.len())
            .filter(|&i| {
                i != self.index
                    && shared
                    && app.pen.motion.show_all
                    && Node::Layer(i).visible(&app.doc)
                    && !items[i]["source"]["settings"]["bind"].is_object()
                    && items[i]["source"]["settings"]["drives"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v["motion"] == self.original.id))
            })
            .take(15);
        for i in std::iter::once(self.index).chain(others) {
            let chosen = self.index == i;
            let Some(mut pen) = stroke(&items[i]) else {
                continue;
            };
            let Some(binding) = pen.drives.iter_mut().find(|d| d.motion == self.original.id) else {
                continue;
            };
            match &op {
                MotionEdit::Local { flex, .. } => pen.flex.clone_from(flex),
                MotionEdit::Bind { drive, .. } => binding.clone_from(drive),
                _ => {}
            }
            let id = items[i]["id"].as_str().context("缺少笔触 ID")?;
            let world = app
                .effect
                .preview_stroke_motion(id, self.tick, &pen, &list)?;
            self.lines.push((
                chosen,
                world
                    .into_iter()
                    .map(|point| app.camera.project(self.rect, f32x(point)).0)
                    .collect(),
            ));
        }
        Ok(())
    }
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
    if cancel
        || app.pen.motion.drawing.as_ref().is_some_and(|d| {
            d.rect != r.rect
                || d.tick != app.tick
                || d.index != app.selected
                || d.tool != app.pen.motion.tool
                || d.revision != app.snapshot
                || !down && !release
        })
    {
        if app.pen.motion.drawing.take().is_some() {
            app.message = "已取消动作编辑".into();
        }
        return;
    }
    if r.double_clicked()
        && let Some(p) = mouse
    {
        app.pen.motion.drawing = None;
        if select_nearest(app, r.rect, p) {
            app.pen.motions();
        }
        return;
    }
    if start
        && !space
        && !mods.alt
        && r.contains_pointer()
        && !app.pen.motion.dragging()
        && let Some(p) = mouse
    {
        app.running = false;
        app.pen.motion.drawing = WindDrag::start(app, r.rect, p, mods);
    }
    if let Some(mut drag) = app.pen.motion.drawing.take() {
        let erase = mods.ctrl || mods.command;
        if let Some(p) = mouse.filter(|&p| r.rect.contains(p))
            && drag.last != Some((p, erase))
        {
            drag.last = Some((p, erase));
            drag.update(app, p, erase);
            if !release {
                drag.warning = drag.preview(app).err().map(|e| format!("{e:#}"));
            }
        }
        if release {
            if let Err(e) = drag.commit(app) {
                app.message = format!("未更改动作 · {e:#}");
            }
        } else {
            app.pen.motion.drawing = Some(drag);
        }
    } else if space && r.dragged_by(PointerButton::Primary) {
        app.camera.target = add(
            app.camera.target,
            app.camera.plane(-r.drag_delta() / app.camera.base(r.rect)),
        );
    } else if !r.dragged_by(PointerButton::Primary) || mods.alt {
        app.camera.navigate(r, app.invert_x);
    }
}

fn field(
    p: &Painter,
    r: Rect,
    c: Camera,
    t: f64,
    z: &WindZone,
    m: &StrokeMotion,
    d: Option<&Drive>,
) {
    let project = |a| c.project(r, f32x(a)).0;
    let center = z.origin(t);
    let [(_, _, a), (_, _, b), (_, _, h)] = handles(z, t, c, r);
    let right = c.plane(vec2(1., 0.)).map(f64::from);
    let up = c.plane(vec2(0., -1.)).map(f64::from);
    let base = Drive::default();
    let drive = d.unwrap_or(&base);
    let mut actual = m.clone();
    actual.field = Some(z.clone());
    for i in -4..=4i32 {
        for j in -4..=4i32 {
            if i * i + j * j >= 23 {
                continue;
            }
            let from = change(
                change(center, right, f64::from(i) * z.radius / 5.),
                up,
                f64::from(j) * z.radius / 5.,
            );
            let v = drive.sample(&actual, t, from, 1., 0.);
            let mut diff = project(change(from, v, 1.)) - project(from);
            if diff.length() > 1. {
                diff = diff.normalized() * diff.length().min(24.);
                p.arrow(project(from), diff, (1.1, SKY.gamma_multiply(0.65)));
            } else {
                p.circle_filled(project(from), 1., SKY.gamma_multiply(0.3));
            }
        }
    }
    for (rad, k) in [(z.radius, 0.6), (z.radius * (1. - z.falloff), 0.25)] {
        if rad > 0. {
            p.circle_stroke(
                a,
                a.distance(project(change(center, right, rad))),
                (1., Color32::WHITE.gamma_multiply(k)),
            );
        }
    }
    let path: Vec<_> = z
        .path
        .iter()
        .map(|k| project(change(z.center, k.delta, 1.)))
        .collect();
    if path.len() > 1 {
        p.add(Shape::line(path.clone(), (1.7, GOLD.gamma_multiply(0.6))));
    }
    for q in path {
        p.circle_stroke(q, 4., (1., GOLD));
    }
    if matches!(z.kind, WindKind::Front | WindKind::Vortex) {
        p.arrow(a, b - a, (2., SKY));
        p.circle_filled(b, 5., SKY);
    }
    p.rect_filled(
        Rect::from_center_size(h, vec2(10., 10.)),
        1.,
        Color32::WHITE,
    );
    p.circle_filled(a, 6., GOLD);
    p.text(
        a + vec2(10., 14.),
        Align2::LEFT_CENTER,
        format!("半径 {:.2} 格", z.radius),
        FontId::proportional(12.),
        GOLD,
    );
}

pub(super) fn paint(app: &Studio, r: &Response, p: &Painter) {
    let rect = r.rect;
    let desk = &app.pen.motion;
    let Some(s) = stroke(&app.doc["emitters"][app.selected]) else {
        return;
    };
    let list = motions(&app.doc).unwrap_or_default();
    let Some(m) = desk.selected(&list, &s) else {
        return;
    };
    let drag = desk.drawing.as_ref();
    let d = drag
        .and_then(|v| v.brush.as_ref())
        .or_else(|| s.drives.iter().find(|d| d.motion == m.id));
    if desk.tool == Tool::Field
        && let Some(z) = drag.and_then(|g| g.field.as_ref()).or(m.field.as_ref())
    {
        field(p, rect, app.camera, f64::from(app.tick), z, m, d);
    }
    for (i, l) in app.doc["emitters"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let chosen = i == app.selected;
        if !chosen
            && (!desk.show_all
                || !Node::Layer(i).visible(&app.doc)
                || !l["source"]["settings"]["drives"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v["motion"] == m.id)))
        {
            continue;
        }
        let Some(id) = l["id"].as_str() else { continue };
        let line = links::project_arc(app, rect, id, app.tick);
        if line.len() < 2 {
            continue;
        }
        if !chosen {
            p.add(Shape::line(line, (1., SKY.gamma_multiply(0.46))));
            continue;
        }
        if desk.show_ghosts {
            for t in [app.tick.saturating_sub(6), app.tick + 6] {
                if t == app.tick {
                    continue;
                }
                let ghost = links::project_arc(app, rect, id, t);
                if ghost.len() > 1 {
                    p.add(Shape::line(ghost, (1., MINT.gamma_multiply(0.21))));
                }
            }
        }
        let last = *line.last().unwrap();
        if desk.tool == Tool::Paint
            && let Some(d) = d
        {
            let n = line.len() - 1;
            for (j, w) in line.windows(2).enumerate() {
                let k = d.weight((j as f64 + 0.5) / n as f64) as f32;
                p.line_segment([w[0], w[1]], (3., GOLD.lerp_to_gamma(MINT, k)));
            }
            if let Some(pos) = r.hover_pos()
                && let Some((i, _, dist)) = nearest(&line, pos)
                && dist < 24.
            {
                let n = (n as f64 * desk.radius).round() as usize;
                p.add(Shape::line(
                    line[i.saturating_sub(n)..=(i + n).min(line.len() - 1)].to_vec(),
                    (1., Color32::WHITE),
                ));
                p.circle_stroke(line[i], 6., (1., Color32::WHITE));
            }
        } else {
            p.add(Shape::line(
                line,
                (1.6, if d.is_some() { MINT } else { DIM }),
            ));
            if d.is_some() && matches!(desk.tool, Tool::Shared | Tool::Instance) {
                p.circle_filled(last, 6., MINT);
                if let Some(g) = drag {
                    let cursor = app
                        .camera
                        .project(rect, f32x(change(g.base, g.delta, 1.)))
                        .0;
                    p.arrow(last, cursor - last, (1.5, GOLD));
                    p.circle_stroke(cursor, 6., (1., GOLD));
                }
            }
        }
    }
    let hint = if let Some(drag) = drag {
        for (chosen, line) in &drag.lines {
            let style = if *chosen {
                (2.4, GOLD)
            } else {
                (1.6, GOLD.gamma_multiply(0.65))
            };
            p.add(Shape::line(line.clone(), style));
            if let Some(last) = line.last() {
                p.circle_filled(*last, 3.5, style.1);
            }
        }
        drag.warning.as_deref().unwrap_or(if drag.lines.is_empty() {
            "松手提交   ·   Esc 取消"
        } else {
            "金线预演当前弯曲   ·   松手同步挂点与离枝   ·   Esc 取消"
        })
    } else if desk.tool == Tool::Field {
        "金点移动中心   ·   白块调半径   ·   Shift 改纵深"
    } else if d.is_none() {
        "选「绑定本笔」开始编辑   ·   双击选择笔触"
    } else {
        match desk.tool {
            Tool::Paint => "拖动绘制遮罩   ·   Ctrl 恢复",
            Tool::Instance => "梢点修正本笔   ·   Shift 改纵深",
            _ => "拖梢点写共享动作   ·   双击选择笔触   ·   Alt 旋转",
        }
    };
    p.text(
        rect.left_bottom() + vec2(16., -16.),
        Align2::LEFT_BOTTOM,
        hint,
        FontId::proportional(13.),
        DIM,
    );
}
