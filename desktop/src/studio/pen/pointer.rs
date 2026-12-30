//! Collect gestures in local space. Stream line previews, compile only on release.
use super::*;
use eframe::egui::{Key, Painter, PointerButton, Shape};
use mcfx::effect::morph::{self, Net};

mod links;
mod refine;
pub(super) use refine::BrushDrag;
mod marks;
mod wind;
pub(super) use wind::WindDrag;

struct Patch {
    mesh: projection::Mesh,
    map: LayerMap,
    net: Net,
}
struct Path {
    plane: Plane,
    height: f32,
    surfaces: Vec<Patch>,
    samples: Vec<(Pos2, Point, f32)>,
    linear: bool,
    broken: bool,
}

enum Action {
    Curve(Path),
    Socket { copy: bool, cursor: Pos2 },
    Bend { depth: bool, initial: Point },
    Mark(marks::Trace),
    Node { slot: usize, depth: bool },
    Shift { copy: bool },
}

pub(super) struct Gesture {
    target: Option<usize>,
    action: Action,
    stroke: Stroke,
    original: Vec<Point>,
    map: LayerMap,
    camera: Camera,
    mouse: Pos2,
    rect: Rect,
    tick: u32,
    moved: bool,
}

fn f32x(v: Point) -> V {
    v.map(|x| x as f32)
}
fn world(camera: Camera, rect: Rect, p: Pos2, z: f32) -> V {
    let delta = (p - rect.center()) * ((1. - z / 25.).clamp(0.4, 2.) / camera.base(rect));
    add(
        camera.target,
        add(camera.plane(delta), scale(facing(camera), z)),
    )
}
fn facing(c: Camera) -> V {
    [
        c.yaw.sin() * c.pitch.cos(),
        c.pitch.sin(),
        c.yaw.cos() * c.pitch.cos(),
    ]
}
fn project(camera: Camera, rect: Rect, map: LayerMap, p: Point) -> Pos2 {
    camera.project(rect, f32x(map.point(p))).0
}
fn on_segment(p: Pos2, a: Pos2, b: Pos2) -> (f32, f32) {
    let v = b - a;
    let d = ((p - a).dot(v) / v.length_sq().max(1e-9)).clamp(0., 1.);
    (p.distance(a + d * v), d)
}
fn nearest(line: &[Pos2], p: Pos2) -> Option<(usize, f32, f32)> {
    line.windows(2)
        .enumerate()
        .map(|(i, w)| {
            let (distance, t) = on_segment(p, w[0], w[1]);
            (i, t, distance)
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

// Ramer-Douglas-Peucker in logical pixels. Preserve strong corners, then
// progressively simplify long inputs to the engine's 512-control limit.
fn simplify(samples: &[(Pos2, Point, f32)], mut tolerance: f32) -> Vec<Point> {
    if samples.len() < 3 {
        return samples.iter().map(|s| s.1).collect();
    }
    let last = samples.len() - 1;
    loop {
        let mut keep = vec![false; samples.len()];
        keep[0] = true;
        keep[last] = true;
        let mut stack = vec![(0, last)];
        let mut count = 2;
        while let Some((a, b)) = stack.pop() {
            let mut best = None;
            let mut d = tolerance;
            for i in a + 1..b {
                let (lateral, t) = on_segment(samples[i].0, samples[a].0, samples[b].0);
                // A ridge can be invisible in the drawing view. Measure depth
                // in pixels too so that a side view retains that bend.
                let depth = samples[a].2 + t * (samples[b].2 - samples[a].2);
                let v = lateral.max((depth - samples[i].2).abs());
                if v > d {
                    d = v;
                    best = Some(i);
                }
            }
            if let Some(i) = best {
                keep[i] = true;
                count += 1;
                if count > 512 {
                    break;
                }
                stack.extend([(a, i), (i, b)]);
            }
        }
        if count <= 512 {
            return samples
                .iter()
                .zip(keep)
                .filter_map(|(s, k)| k.then_some(s.1))
                .collect();
        }
        tolerance = tolerance.max(0.25) * 1.5;
    }
}

impl Path {
    fn new(app: &Studio, rect: Rect, linear: bool) -> Self {
        let plane = app.pen.plane;
        let mut surfaces = Vec::new();
        if plane == Plane::Surface {
            for (i, layer) in app.doc["emitters"].as_array().unwrap().iter().enumerate() {
                if !Node::Layer(i).visible(&app.doc) {
                    continue;
                }
                let id = layer["id"].as_str().unwrap();
                if let Some(net) = projection::net(app, id)
                    && let Some(map) = app.effect.layer_map(id, app.tick)
                    && let Some(mesh) = projection::mesh(app, id, rect)
                {
                    surfaces.push(Patch { map, net, mesh });
                }
            }
        }
        Self {
            plane,
            height: app.pen.elevation,
            linear,
            surfaces,
            samples: vec![],
            broken: false,
        }
    }
    fn sample(&mut self, camera: Camera, rect: Rect, map: LayerMap, p: Pos2) -> bool {
        if self
            .samples
            .last()
            .is_some_and(|(a, ..)| p.distance(*a) < 1.25)
        {
            return true;
        }
        let local = match self.plane {
            Plane::View => map.local(world(camera, rect, p, self.height).map(f64::from)),
            Plane::Local(axis) => {
                super::super::sketch::Sketch::on_plane(axis, self.height, camera, rect, p, map)
                    .map(|p| p.map(f64::from))
            }
            Plane::Surface => self
                .surfaces
                .iter()
                .filter_map(|s| {
                    let (uv, depth) = s.mesh.pick(p)?;
                    let point = map.local(s.map.point(morph::patch(&s.net, uv)))?;
                    Some((point, depth))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(point, _)| point),
        };
        if let Some(q) = local {
            if self.linear && self.plane != Plane::Surface && self.samples.len() > 1 {
                self.samples.pop();
            }
            if self.samples.len() < 8192 {
                let z = if self.plane == Plane::Surface {
                    camera.depth(f32x(map.point(q))) * camera.base(rect)
                } else {
                    0.
                };
                self.samples.push((p, q, z))
            }
            true
        } else {
            self.broken = true;
            false
        }
    }
}

fn select_nearest(app: &mut Studio, rect: Rect, p: Pos2) -> bool {
    let mut best = None;
    let mut closest = 14.;
    for (i, layer) in app.doc["emitters"].as_array().unwrap().iter().enumerate() {
        if !Node::Layer(i).visible(&app.doc) {
            continue;
        }
        let Some(s) = super::links::effective(&app.doc, i) else {
            continue;
        };
        let Some(map) = app
            .effect
            .layer_map(layer["id"].as_str().unwrap(), app.tick)
        else {
            continue;
        };
        let line = if !s.drives.is_empty() {
            links::project_arc(app, rect, layer["id"].as_str().unwrap(), app.tick)
        } else {
            s.centerline_at(app.tick, 96)
                .into_iter()
                .map(|x| project(app.camera, rect, map, x))
                .collect::<Vec<_>>()
        };
        if let Some((_, _, d)) = nearest(&line, p)
            && d < closest
        {
            best = Some(i);
            closest = d;
        }
    }
    if let Some(index) = best {
        app.edit_pen_layer(index);
        app.pen.page = Page::Shape;
        true
    } else {
        false
    }
}

fn build(app: &mut Studio, rect: Rect, mouse: Pos2, mods: egui::Modifiers) -> Option<Gesture> {
    let camera = app.camera;
    let tick = app.tick;
    let (map, target, action, mut s) = if app.pen.mode == Mode::Draw {
        if mods.alt {
            return None;
        }
        let map = app.effect.parent_map(tick, false, None)?;
        let mut path = Path::new(app, rect, mods.shift);
        if !path.sample(camera, rect, map, mouse) {
            app.message = if path.plane == Plane::Surface {
                "请从可见的形变曲面上起笔"
            } else {
                "绘制面平行于视线，请旋转视图或改选视角平面"
            }
            .into();
            return None;
        }
        (map, None, Action::Curve(path), app.pen.draft.clone())
    } else {
        let layer = &app.doc["emitters"][app.selected];
        let s = super::links::effective(&app.doc, app.selected)?;
        let map = app.effect.layer_map(layer["id"].as_str()?, tick)?;
        let pos = |p| project(camera, rect, map, p);
        let action = if app.pen.page == Page::Link {
            links::start(
                &s,
                tick,
                mods,
                links::project_arc(app, rect, layer["id"].as_str()?, tick),
                mouse,
            )?
        } else if app.pen.marking() {
            if mods.alt {
                return None;
            }
            let line = marks::Line::new(app, &s, rect, map);
            let tool = if mods.ctrl || mods.command {
                temporal::Tool::Erase
            } else {
                app.pen.mark
            };
            let trace = marks::Trace::start(line, mouse, tool, &s)?;
            Action::Mark(if app.pen.page == Page::Cadence {
                trace.rhythm(layer, app.pen.erase_rhythm || mods.ctrl || mods.command)
            } else {
                trace
            })
        } else if s.bind.as_ref().is_some_and(|b| b.master.is_some()) {
            app.message = "请在关联页进入母版，或转为独立笔形".into();
            return None;
        } else if let Some((slot, _)) = s
            .points
            .iter()
            .enumerate()
            .filter_map(|(i, &point)| {
                let distance = pos(point).distance(mouse);
                (distance < 11.).then_some((i, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            && !mods.alt
        {
            app.pen.point = slot;
            Action::Node {
                slot,
                depth: mods.shift,
            }
        } else {
            let line: Vec<_> = s.centerline(96).into_iter().map(pos).collect();
            if nearest(&line, mouse)?.2 > 12. {
                return None;
            }
            Action::Shift { copy: mods.alt }
        };
        (map, Some(app.selected), action, s)
    };
    if target.is_none() {
        s.normal = if let Plane::Local(axis) = app.pen.plane {
            std::array::from_fn(|i| if i == axis { 1. } else { 0. })
        } else {
            // A plane normal is a covector; pull it back by M^T.
            let f = facing(camera).map(f64::from);
            std::array::from_fn(|i| {
                map.vector(std::array::from_fn(|j| if i == j { 1. } else { 0. }))
                    .into_iter()
                    .zip(f)
                    .map(|(a, b)| a * b)
                    .sum()
            })
        };
    }
    app.running = false;
    let original = s.points.clone();
    Some(Gesture {
        target,
        action,
        stroke: s,
        original,
        map,
        camera,
        mouse,
        rect,
        tick,
        moved: false,
    })
}

impl Gesture {
    fn drag(&mut self, p: Pos2) {
        if self.mouse.distance(p) > 2. {
            self.moved = true;
        }
        let delta = p - self.mouse;
        let map = self.map;
        let camera = self.camera;
        let rect = self.rect;
        match &mut self.action {
            Action::Socket { cursor, .. } => *cursor = p,
            Action::Bend { depth, initial } => {
                let z = camera.depth(f32x(map.point(*self.original.last().unwrap())));
                let d = if *depth {
                    scale(facing(camera), -delta.y / camera.base(rect))
                } else {
                    camera.plane(delta * (1. - z / 25.).clamp(0.4, 2.) / camera.base(rect))
                };
                if let Some(v) = map.local_vector(d.map(f64::from)) {
                    links::flex(&mut self.stroke, self.tick, *initial, v);
                }
            }
            Action::Mark(trace) => trace.drag(p, &mut self.stroke),
            Action::Curve(path) => {
                if !path.broken {
                    // Avoid bridging holes when the OS coalesces motion events.
                    if path.plane == Plane::Surface {
                        if path.linear {
                            path.samples.truncate(1);
                        }
                        let from = path.samples.last().unwrap().0;
                        let steps = (from.distance(p) / 4.).ceil() as usize;
                        for j in 1..steps.min(512) {
                            if !path.sample(
                                camera,
                                rect,
                                map,
                                from.lerp(p, j as f32 / steps as f32),
                            ) {
                                break;
                            }
                        }
                    }
                    if !path.broken {
                        path.sample(camera, rect, map, p);
                    }
                }
            }
            Action::Node { slot, depth } => {
                let start = f32x(map.point(self.original[*slot]));
                let to = if *depth {
                    add(start, scale(facing(camera), -delta.y / camera.base(rect)))
                } else {
                    world(
                        camera,
                        rect,
                        camera.project(rect, start).0 + delta,
                        camera.depth(start),
                    )
                };
                if let Some(q) = map.local(to.map(f64::from)) {
                    self.stroke.points[*slot] = q
                }
            }
            Action::Shift { .. } => {
                let depth = camera.depth(f32x(map.point(self.original[0])));
                let q = camera.plane(delta * (1. - depth / 25.).clamp(0.4, 2.) / camera.base(rect));
                if let Some(d) = map.local_vector(q.map(f64::from)) {
                    for (pt, a) in self.stroke.points.iter_mut().zip(&self.original) {
                        *pt = std::array::from_fn(|i| a[i] + d[i]);
                    }
                }
            }
        }
    }
    fn finish(mut self, app: &mut Studio) {
        if let Action::Mark(trace) = self.action {
            trace.commit(app, &self.stroke);
            return;
        }
        if !self.moved {
            return;
        }
        if let Action::Socket { copy, cursor } = self.action {
            links::drop_on(app, self.rect, cursor, self.stroke, copy);
            return;
        }
        if matches!(self.action, Action::Bend { .. }) {
            app.doc["emitters"][app.selected]["source"]["settings"]["flex"] =
                json!(self.stroke.flex);
            app.finish_edit();
            return;
        }
        if let Action::Curve(path) = self.action {
            let mut pts = simplify(&path.samples, app.pen.simplify);
            if self.stroke.closed
                && pts.len() > 3
                && path.samples[0].0.distance(path.samples.last().unwrap().0) < 5.
            {
                pts.pop();
            }
            if pts.len() < minimum(&self.stroke) {
                app.message = "笔触太短或缺少转折，闭合需要三个点".into();
                return;
            }
            self.stroke.points = pts;
            self.stroke.write.start = self.stroke.write.start.min(app.effect_duration() - 1);
            add_new(app, &self.stroke, app.pen.mirror);
            if path.broken && app.message.starts_with("已落笔") {
                app.message = "笔迹已在曲面边缘收笔".into();
            }
            return;
        }
        if let Some(i) = self.target {
            let layers = app.doc["emitters"].as_array_mut().unwrap();
            let target = if matches!(self.action, Action::Shift { copy: true }) {
                if layers.len() >= 128 {
                    app.message = "图层已经用满".into();
                    return;
                }
                let copy = layers[i].clone();
                layers::append(layers, copy)
            } else {
                i
            };
            layers[target]["source"]["settings"]["points"] = json!(self.stroke.points);
            if let Ok(Some(prev)) = app.validate_edit() {
                app.remember(prev);
                app.focus_node(Node::Layer(target));
                app.message = "已修改笔触 · Ctrl+Z 撤销整笔".into();
            }
        }
    }
}

fn control_line(s: &Stroke, map: LayerMap, camera: Camera, rect: Rect) -> Vec<Pos2> {
    let mut pts: Vec<_> = s
        .points
        .iter()
        .map(|&p| project(camera, rect, map, p))
        .collect();
    if s.closed && !pts.is_empty() {
        pts.push(pts[0])
    }
    pts
}

fn draw_curve(
    paint: &Painter,
    camera: Camera,
    map: LayerMap,
    rect: Rect,
    s: &Stroke,
    slot: Option<usize>,
) {
    let line = s
        .centerline(121)
        .into_iter()
        .map(|p| project(camera, rect, map, p))
        .collect::<Vec<_>>();
    if line.len() < 2 {
        return;
    }
    for &u in &s.protect {
        paint.circle_stroke(line[(u * 120.).round() as usize], 5.5, (1.5, GOLD));
    }
    paint.add(Shape::line(line, (1.3, MINT)));
    if let Some(slot) = slot {
        let pts = control_line(s, map, camera, rect);
        paint.add(Shape::line(
            pts.clone(),
            (0.7, Color32::from_white_alpha(90)),
        ));
        for (i, p) in pts.into_iter().take(s.points.len()).enumerate() {
            let (color, r) = if i == slot { (GOLD, 5.) } else { (MINT, 3.6) };
            paint.circle(p, r, color, (1., INK));
        }
    }
}

impl Studio {
    fn effect_duration(&self) -> u32 {
        self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32
    }

    pub(super) fn edit_pen_layer(&mut self, index: usize) {
        self.focus_node(Node::Layer(index));
        self.pen.mode = Mode::Edit;
        self.pen.point = 0;
        self.pen.key = 0;
        self.pen.reset_drag();
        self.running = false;
    }

    fn pen_insert(&mut self, rect: Rect, p: Pos2) -> bool {
        let layer = &self.doc["emitters"][self.selected];
        let Some(s) = stroke(layer) else { return false };
        if s.points.len() >= 512 || s.bind.as_ref().is_some_and(|b| b.master.is_some()) {
            return false;
        }
        let Some(map) = self
            .effect
            .layer_map(layer["id"].as_str().unwrap(), self.tick)
        else {
            return false;
        };
        let control = control_line(&s, map, self.camera, rect);
        let Some((i, t, d)) = nearest(&control, p) else {
            return false;
        };
        if d > 12. || control.iter().any(|q| q.distance(p) < 8.) {
            return false;
        }
        let a = s.points[i];
        let b = s.points[(i + 1) % s.points.len()];
        let v: Point = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f64::from(t));
        self.doc["emitters"][self.selected]["source"]["settings"]["points"]
            .as_array_mut()
            .unwrap()
            .insert(i + 1, json!(v));
        self.finish_edit();
        self.pen.point = i + 1;
        true
    }

    pub(in crate::studio) fn pen_input(&mut self, ui: &Ui, r: &Response) {
        if self.pen.appearance_tracks() {
            return refine::input(self, ui, r);
        }
        if self.pen.mode == Mode::Edit && self.pen.page == Page::Motion {
            return wind::input(self, ui, r);
        }
        let rect = r.rect;
        let (down, release, start, escape, space, mods, mouse) = ui.input(|i| {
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
        if escape
            || self.pen.gesture.as_ref().is_some_and(|g| {
                g.tick != self.tick
                    || g.rect != rect
                    || g.target.is_some_and(|index| index != self.selected)
                    || !down && !release
            })
        {
            if self.pen.gesture.take().is_some() {
                self.message = "已取消本笔".into();
            }
            return;
        }
        if r.double_clicked()
            && !self.pen.marking()
            && let Some(p) = r.interact_pointer_pos()
        {
            self.pen.gesture = None;
            if self.pen.page == Page::Link && self.pen.mode == Mode::Edit {
                if !select_nearest(self, rect, p) {
                    return;
                }
                let master =
                    &self.doc["emitters"][self.selected]["source"]["settings"]["bind"]["master"];
                if let Some(j) = self.doc["emitters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .position(|l| &l["id"] == master)
                {
                    self.edit_pen_layer(j);
                    self.pen.page = Page::Shape;
                } else {
                    self.pen.links()
                }
            } else if self.pen.mode != Mode::Edit || !self.pen_insert(rect, p) {
                select_nearest(self, rect, p);
            }
            return;
        }
        if let Some(p) = mouse
            && start
            && r.contains_pointer()
            && !space
            && self.pen.timing.is_none()
        {
            self.pen.gesture = build(self, rect, p, mods);
        }
        if let Some(mut gesture) = self.pen.gesture.take() {
            if let Some(p) = mouse.filter(|m| rect.contains(*m)) {
                gesture.drag(p);
            }
            if release {
                gesture.finish(self);
            } else {
                self.pen.gesture = Some(gesture);
            }
            return;
        }
        if space && r.dragged_by(PointerButton::Primary) {
            self.camera.target = add(
                self.camera.target,
                self.camera.plane(-r.drag_delta() / self.camera.base(rect)),
            );
        } else if !r.dragged_by(PointerButton::Primary) || mods.alt {
            self.camera.navigate(r, self.invert_x);
        }
        if r.hovered() && !ui.ctx().wants_keyboard_input() {
            if (self.pen.mode == Mode::Draw || self.pen.marking()) && !space && !mods.alt {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if ui.input(|i| i.key_pressed(Key::Delete))
                && self.pen.mode == Mode::Edit
                && !self.pen.marking()
                && self.pen.page != Page::Link
            {
                let layer = &mut self.doc["emitters"][self.selected];
                if let Some(s) = stroke(layer)
                    && s.bind.as_ref().is_none_or(|b| b.master.is_none())
                    && self.pen.point < s.points.len()
                    && s.points.len() > minimum(&s)
                {
                    layer["source"]["settings"]["points"]
                        .as_array_mut()
                        .unwrap()
                        .remove(self.pen.point);
                    self.pen.point = self.pen.point.min(s.points.len() - 2);
                    self.finish_edit();
                }
            }
        }
    }

    pub(in crate::studio) fn pen_overlay(&self, ui: &Ui, r: &Response) {
        if self.running {
            return;
        }
        let paint = ui.painter_at(r.rect);
        if self.pen.appearance_tracks() {
            return refine::paint(self, r, &paint);
        }
        if self.pen.mode == Mode::Edit && self.pen.page == Page::Motion {
            return wind::paint(self, r, &paint);
        }
        let hint = if self.pen.gesture.is_some() {
            "松手提交   ·   Esc 取消"
        } else if self.pen.mode == Mode::Edit && self.pen.page == Page::Link {
            "金点挂接   ·   拖动梢点弯曲   ·   Alt 拖出副本"
        } else if self.pen.marking() && self.pen.page == Page::Cadence {
            if self.pen.erase_rhythm {
                "点击金色保护段擦除"
            } else {
                "沿线拖动保护   ·   红色高速   ·   紫色旧迹"
            }
        } else if self.pen.marking() {
            self.pen.mark.hint()
        } else if r.rect.width() < 510. {
            "Alt 拖空白处旋转   ·   右键平移"
        } else if self.pen.mode == Mode::Draw {
            "拖动落笔   ·   Shift 拉直   ·   Alt 拖空白处旋转   ·   右键平移   ·   滚轮缩放"
        } else {
            "拖点修线   ·   Shift 改纵深   ·   Alt 拖空白处旋转   ·   右键平移   ·   滚轮缩放"
        };
        paint.text(
            r.rect.left_bottom() + egui::vec2(18., -15.),
            egui::Align2::LEFT_BOTTOM,
            hint,
            egui::FontId::proportional(13.),
            DIM,
        );
        if self.pen.mode == Mode::Edit && self.pen.page == Page::Link {
            links::paint(self, r.rect, &paint);
            return;
        }
        let cursor = r.hover_pos();
        if let Some(g) = &self.pen.gesture {
            if let Action::Mark(trace) = &g.action {
                trace.preview(&paint, &g.stroke, cursor);
            } else if let Action::Curve(path) = &g.action {
                let points = path.samples.iter().map(|p| p.0).collect::<Vec<_>>();
                if points.len() > 1 {
                    paint.add(Shape::line(points, (1.3, MINT)));
                }
                if path.samples.len() > 2
                    && let Some(axis) = self.pen.mirror
                {
                    let mut s = g.stroke.clone();
                    s.points = simplify(&path.samples, self.pen.simplify);
                    flip(&mut s, axis);
                    draw_curve(&paint, g.camera, g.map, g.rect, &s, None);
                }
            } else {
                draw_curve(
                    &paint,
                    g.camera,
                    g.map,
                    g.rect,
                    &g.stroke,
                    Some(self.pen.point),
                );
            }
        } else if self.pen.mode == Mode::Edit {
            let layer = &self.doc["emitters"][self.selected];
            if let Some(s) = super::links::effective(&self.doc, self.selected)
                && let Some(map) = self
                    .effect
                    .layer_map(layer["id"].as_str().unwrap(), self.tick)
            {
                if self.pen.marking() {
                    let line = marks::Line::new(self, &s, r.rect, map);
                    if self.pen.page == Page::Cadence {
                        line.motion(self, &paint, &s, r.rect, cursor);
                    } else {
                        line.paint(&paint, &s, cursor);
                    }
                } else {
                    draw_curve(&paint, self.camera, map, r.rect, &s, Some(self.pen.point));
                }
            }
        }
    }
}
