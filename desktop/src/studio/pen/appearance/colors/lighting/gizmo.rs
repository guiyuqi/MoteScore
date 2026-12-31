//! Fixed-depth drags operate in world space. The local animation key is
//! computed from the same frozen anchor, once, on release.
use super::*;
#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Move,
    Axis,
    Radius,
    Node(usize),
}
pub(in crate::studio::pen::appearance::colors) struct Motion {
    before: Vec<u8>,
    row: usize,
    rect: Rect,
    tick: u32,
    index: usize,
    camera: Camera,
    key: Grip,
    mouse: Pos2,
    start: Point,
    depth: bool,
    preview: Light,
}
fn dot(a: Point, b: Point) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn len(a: Point) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: Point) -> Point {
    times(a, 1. / len(a).max(1e-12))
}
fn cross([x, y, z]: Point, [a, b, c]: Point) -> Point {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}
fn facing(c: Camera) -> Point {
    [
        c.yaw.sin() * c.pitch.cos(),
        c.pitch.sin(),
        c.yaw.cos() * c.pitch.cos(),
    ]
    .map(f64::from)
}
fn edge(c: Camera, p: Pose) -> Point {
    let [x, _, z] = facing(c);
    let right = [c.yaw.cos() as f64, 0., -f64::from(c.yaw.sin())];
    let r = cross(unit(p.axis), [x, facing(c)[1], z]);
    if len(r) < 0.0001 {
        right
    } else {
        times(unit(r), if dot(r, right) < 0. { -1. } else { 1. })
    }
}
fn handle_scale(s: Volume, p: Pose) -> f64 {
    match s {
        Volume::Cylinder => p.length / 2.,
        Volume::Plane => p.radius + 0.72,
        _ => p.length,
    }
}
fn nodes(c: Camera, l: &Light, p: Pose) -> Vec<(Grip, Point)> {
    let mut result = vec![(Grip::Move, p.center)];
    let axis = unit(p.axis);
    let mut offset = p.center;
    if l.shape.directional() {
        let to = plus(p.center, times(axis, handle_scale(l.shape, p)));
        result.push((Grip::Axis, to));
        if l.shape == Volume::Cone {
            offset = to;
        }
    }
    if l.shape == Volume::Path {
        for (i, &v) in l.route.iter().enumerate() {
            result.push((Grip::Node(i), plus(p.center, v)));
        }
    }
    let dir = match l.shape {
        // Looking down the normal, a thickness handle on the axis is both
        // invisible and orthogonal to the mouse delta. Use a lateral ruler.
        Volume::Plane if dot(axis, facing(c)).abs() < 0.95 => axis,
        Volume::Cylinder | Volume::Cone => edge(c, p),
        _ => [f64::from(c.yaw.cos()), 0., -f64::from(c.yaw.sin())],
    };
    result.push((Grip::Radius, plus(offset, times(dir, p.radius))));
    result
}
fn screen(c: Camera, r: Rect, p: Point) -> (Pos2, f32) {
    c.project(r, p.map(|x| x as f32))
}

/// Keep handles individually selectable when a node or axis projects onto
/// the centre. Only the display position moves. Dragging uses the original
/// world point and the displacement from the press.
fn handles(c: Camera, rect: Rect, l: &Light, p: Pose) -> Vec<(Grip, Point, Pos2)> {
    let mut out = Vec::new();
    for (grip, world) in nodes(c, l, p) {
        let base = screen(c, rect, world).0;
        let free = |pt: Pos2| out.iter().all(|&(_, _, other)| pt.distance(other) >= 14.);
        let mut pt = base;
        if !free(pt) && rect.expand(6.).contains(base) {
            'rings: for ring in 1..=5 {
                let steps = 6 * ring;
                for n in 0..steps {
                    let angle = std::f32::consts::TAU * n as f32 / steps as f32;
                    let q = base + vec2(angle.sin(), -angle.cos()) * (18. * ring as f32);
                    if rect.shrink(7.).contains(q) && free(q) {
                        pt = q;
                        break 'rings;
                    }
                }
            }
        }
        out.push((grip, world, pt));
    }
    out
}
fn equal(a: Camera, b: Camera) -> bool {
    (a.yaw, a.pitch, a.zoom, a.target) == (b.yaw, b.pitch, b.zoom, b.target)
}
impl Motion {
    fn preview(&mut self, mouse: Pos2, l: &Light, offset: Point) {
        let v = (mouse - self.mouse) / screen(self.camera, self.rect, self.start).1;
        let d = if self.depth {
            times(facing(self.camera), -f64::from(v.y))
        } else {
            self.camera.plane(v).map(f64::from)
        };
        self.preview = l.clone();
        if len(d) < 0.000001 {
            return;
        }
        let mut p = l.at(self.tick);
        let center = plus(p.center, offset);
        let dst = plus(self.start, d);
        match self.key {
            Grip::Move => p.center = plus(p.center, d),
            Grip::Node(i) => {
                self.preview.route[i] = plus(l.route[i], d);
                return;
            }
            Grip::Axis => {
                let axis = minus(dst, center);
                if len(axis) > 0.01 {
                    p.axis = unit(axis);
                    if l.shape != Volume::Plane {
                        p.length = (len(axis) * if l.shape == Volume::Cylinder { 2. } else { 1. })
                            .clamp(0.01, 1024.);
                    }
                }
            }
            Grip::Radius => {
                let base = if l.shape == Volume::Cone {
                    plus(center, times(unit(p.axis), p.length))
                } else {
                    center
                };
                p.radius = (p.radius + dot(d, unit(minus(self.start, base)))).clamp(0.01, 1024.);
            }
        }
        store_pose(&mut self.preview, self.tick, p);
    }
}
impl Board {
    pub(in crate::studio::pen::appearance::colors) fn input(
        app: &mut Studio,
        ui: &Ui,
        r: &Response,
        m: &mut Model,
    ) {
        let board = &mut app.pen.appearance.colors.lighting;
        if board.picking
            && board.page == Page::Bridge
            && m.score
                .lighting
                .as_ref()
                .is_some_and(|s| s.unified && board.index < s.layers.len())
        {
            Self::pick(app, ui, r, m);
            return;
        }
        board.picking = false;
        let Some(stack) = &mut m.score.lighting else {
            board.moving = None;
            return;
        };
        let (pressed, down, released, cancel, mouse, depth) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                !i.focused
                    || i.key_pressed(egui::Key::Escape)
                    || i.key_down(egui::Key::Space)
                    || i.modifiers.alt,
                i.pointer.interact_pos(),
                i.modifiers.shift,
            )
        });
        let board = &mut app.pen.appearance.colors.lighting;
        if cancel
            || !(board.page == Page::Space || board.page == Page::Bridge && stack.unified)
            || board.moving.as_ref().is_some_and(|g| {
                g.before != app.snapshot
                    || g.rect != r.rect
                    || g.row != app.selected
                    || g.tick != app.tick
                    || g.index != board.index
                    || !equal(g.camera, app.camera)
                    || (!down && !released)
            })
        {
            if board.moving.take().is_some() {
                app.message = "已取消光区拖动".into();
            }
            return;
        }
        let Some(l) = stack.layers.get_mut(board.index) else {
            return;
        };
        if l.shape == Volume::All {
            return;
        }
        let Some(p) = l.world(&app.effect, app.tick) else {
            return;
        };
        if pressed
            && r.contains_pointer()
            && board.moving.is_none()
            && let Some(mouse) = mouse
        {
            let best = handles(app.camera, r.rect, l, p)
                .into_iter()
                .map(|(g, x, pt)| (g, x, pt.distance(mouse)))
                .filter(|x| x.2 <= 11.)
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((key, start, _)) = best {
                app.running = false;
                board.moving = Some(Motion {
                    before: app.snapshot.clone(),
                    row: app.selected,
                    tick: app.tick,
                    index: board.index,
                    rect: r.rect,
                    key,
                    mouse,
                    start,
                    camera: app.camera,
                    depth,
                    preview: l.clone(),
                });
            }
        }
        if let Some(g) = &mut board.moving
            && let Some(mouse) = mouse
            && (r.dragged() || r.drag_stopped())
        {
            g.preview(mouse, l, minus(p.center, l.at(app.tick).center));
        }
        if released
            && let Some(g) = board.moving.take()
            && g.preview != *l
        {
            *l = g.preview;
            m.commit(app);
        }
    }
    pub(in crate::studio::pen::appearance::colors) fn draw(
        &self,
        app: &Studio,
        r: &Response,
        draw: &egui::Painter,
        m: &Model,
    ) {
        if self.page != Page::Space
            && !(self.page == Page::Bridge && m.score.lighting.as_ref().is_some_and(|s| s.unified))
        {
            return;
        }
        if self.picking {
            Self::hint(app, r, draw);
            return;
        }
        let Some(l) = self
            .moving
            .as_ref()
            .map(|g| &g.preview)
            .or_else(|| m.score.lighting.as_ref()?.layers.get(self.index))
        else {
            return;
        };
        if l.shape == Volume::All {
            return;
        }
        let Some(p) = l.world(&app.effect, app.tick) else {
            if l.driven() {
                draw.text(
                    r.rect.left_bottom() + vec2(15., -15.),
                    Align2::LEFT_BOTTOM,
                    "光源尚未发射或余韵已结束 · 可在联动页切换来源",
                    FontId::proportional(13.),
                    GOLD,
                );
            }
            return;
        };
        let c = app.camera;
        let pos = |p| screen(c, r.rect, p).0;
        let illuminated =
            l.enabled && (l.solo || !m.score.lighting.as_ref().is_some_and(|s| s.solo()));
        let col = if illuminated { GOLD } else { DIM };
        let wire = |a, b| {
            draw.line_segment([pos(a), pos(b)], (1., col.gamma_multiply(0.74)));
        };
        let axis = unit(p.axis);
        let a = edge(c, p);
        let b = unit(cross(a, axis));
        let ring = |center, u, v, radius: f64, fade: f32| {
            let line = (0..=48)
                .map(|i| {
                    let (s, z) = (std::f64::consts::TAU * f64::from(i) / 48.).sin_cos();
                    pos(plus(
                        center,
                        plus(times(u, z * radius), times(v, s * radius)),
                    ))
                })
                .collect();
            draw.add(egui::Shape::line(line, (1.1, col.gamma_multiply(fade))));
        };
        if (l.follow.is_some() || l.driven())
            && let Some(anchor) = l.origin(&app.effect, app.tick)
        {
            draw.circle_stroke(pos(anchor), 4., (1., MINT));
            if pos(anchor).distance(pos(p.center)) > 1. {
                draw.add(egui::Shape::dashed_line(
                    &[pos(anchor), pos(p.center)],
                    (1., MINT),
                    5.,
                    4.,
                ));
            }
        }
        let world = l
            .keys
            .iter()
            .filter_map(|k| l.world(&app.effect, k.tick).map(|p| pos(p.center)))
            .collect::<Vec<_>>();
        for &q in &world {
            draw.circle_stroke(q, 3., (1., DIM));
        }
        if world.len() > 1 {
            draw.add(egui::Shape::dashed_line(&world, (1., DIM), 5., 4.));
        }
        match l.shape {
            Volume::Cylinder | Volume::Cone => {
                let end = plus(p.center, times(axis, handle_scale(l.shape, p)));
                let start = if l.shape == Volume::Cylinder {
                    minus(p.center, times(axis, p.length / 2.))
                } else {
                    p.center
                };
                wire(start, end);
                ring(end, a, b, p.radius, 0.85);
                if l.shape == Volume::Cylinder {
                    ring(start, a, b, p.radius, 0.75);
                }
                for v in [a, b, times(a, -1.), times(b, -1.)] {
                    let d = times(v, p.radius);
                    wire(
                        if l.shape == Volume::Cone {
                            start
                        } else {
                            plus(start, d)
                        },
                        plus(end, d),
                    );
                }
            }
            Volume::Plane => {
                wire(
                    p.center,
                    plus(p.center, times(axis, handle_scale(l.shape, p))),
                );
                for side in [-1., 1.] {
                    let o = plus(p.center, times(axis, side * p.radius));
                    for u in [-1., 1.] {
                        let r = plus(o, times(a, u * 2.));
                        let s = plus(o, times(b, u * 2.));
                        wire(plus(r, times(b, 2.)), minus(r, times(b, 2.)));
                        wire(plus(s, times(a, 2.)), minus(s, times(a, 2.)));
                    }
                }
            }
            Volume::Path => {
                for e in l.route.windows(2) {
                    wire(plus(p.center, e[0]), plus(p.center, e[1]));
                }
                for &pt in &l.route {
                    let q = plus(p.center, pt);
                    let (x, z) = screen(c, r.rect, q);
                    draw.circle_stroke(x, z * p.radius as f32, (1., col.gamma_multiply(0.38)));
                }
            }
            Volume::Sphere => {
                for (x, y) in [(a, b), (axis, b), (axis, a)] {
                    ring(p.center, x, y, p.radius, 0.78);
                }
                if p.feather > 0. && p.feather < 1. {
                    ring(p.center, a, b, p.radius * (1. - p.feather), 0.44);
                }
            }
            Volume::All => {}
        }
        let points = handles(c, r.rect, l, p);
        let highlighted = self.moving.as_ref().map(|g| g.key).or_else(|| {
            let mouse = r.hover_pos()?;
            points
                .iter()
                .filter(|x| x.2.distance(mouse) <= 11.)
                .min_by(|a, b| a.2.distance(mouse).total_cmp(&b.2.distance(mouse)))
                .map(|x| x.0)
        });
        for (grip, v, pt) in points {
            let base = pos(v);
            if pt.distance(base) > 1. {
                draw.line_segment([base, pt], (1., DIM));
            }
            if grip == Grip::Radius
                && l.shape == Volume::Plane
                && dot(axis, facing(c)).abs() >= 0.95
            {
                draw.add(egui::Shape::dashed_line(
                    &[pos(p.center), base],
                    (1., col),
                    4.,
                    4.,
                ));
            }
            let (radius, color) = match grip {
                Grip::Move => (6., MINT),
                Grip::Axis => (5., Color32::WHITE),
                Grip::Node(_) => (4., col),
                Grip::Radius => (5., GOLD),
            };
            draw.circle_filled(pt, radius, color);
            draw.circle_stroke(pt, radius + 0.7, (1.2, INK));
            if highlighted == Some(grip) {
                let title = match grip {
                    Grip::Move => format!("{}　{:.2} / {:.2} / {:.2}", l.label, v[0], v[1], v[2]),
                    Grip::Axis if l.shape == Volume::Plane => "方向".into(),
                    Grip::Axis => format!("方向 · 长度 {:.2}", p.length),
                    Grip::Radius => format!(
                        "{} {:.2}",
                        if l.shape == Volume::Plane {
                            "半厚"
                        } else {
                            "半径"
                        },
                        p.radius
                    ),
                    Grip::Node(i) => format!("路径点 {}", i + 1),
                };
                draw.text(
                    pt + vec2(9., -10.),
                    Align2::LEFT_BOTTOM,
                    title,
                    FontId::proportional(13.),
                    color,
                );
            }
        }
        draw.text(
            r.rect.left_bottom() + vec2(15., -15.),
            Align2::LEFT_BOTTOM,
            if self.moving.is_some() {
                "松手更新调色 · Esc 取消"
            } else if !illuminated {
                "此光区已静音 · 可以调整范围，启用并检查独奏后可见"
            } else if l.shape == Volume::Path {
                "青点移动 · 金点改半径 · 拖动小点编辑路径 · Shift 调深度"
            } else if l.shape == Volume::Plane {
                "青点移动 · 金点调半厚 · 白点转向 · Shift 调深度"
            } else if l.shape == Volume::Sphere {
                "青点移动 · 金点改半径 · Shift 沿视线拖动"
            } else {
                "青点移动 · 金点缩放 · 白点转向 · Shift 沿视线拖动"
            },
            FontId::proportional(13.),
            DIM,
        );
    }
}

#[test]
fn face_on_plane_thickness_and_overlapping_waypoints_remain_draggable() {
    let c = Camera {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(600., 400.));
    let l = Light {
        shape: Volume::Plane,
        pose: Pose {
            center: [0.; 3],
            axis: [0., 0., 1.],
            radius: 1.,
            ..Default::default()
        },
        ..Default::default()
    };
    let pts = handles(c, rect, &l, l.pose);
    assert_eq!(pts.len(), 3);
    assert!(pts[0].2.distance(pts[1].2) >= 14.);
    let (key, start, mouse) = pts[2];
    let mut drag = Motion {
        before: vec![],
        row: 0,
        rect,
        tick: 0,
        index: 0,
        camera: c,
        key,
        mouse,
        start,
        depth: false,
        preview: l.clone(),
    };
    drag.preview(mouse + vec2(25., 0.), &l, [0.; 3]);
    assert!((drag.preview.pose.radius - 1.5).abs() < 1e-6);
    assert_eq!(drag.preview.pose.axis, l.pose.axis);
    let path = Light {
        shape: Volume::Path,
        route: vec![[0.; 3], [0., 0., 1.], [1., 0., 0.]],
        ..l
    };
    let pts = handles(c, rect, &path, path.pose);
    assert_eq!(pts.len(), 5);
    for (i, p) in pts.iter().enumerate() {
        assert!(pts[..i].iter().all(|q| p.2.distance(q.2) >= 14.));
    }
    // A displaced screen handle must not bake its decorative offset into the source.
    let (key, start, mouse) = pts[2];
    assert!(key == Grip::Node(1));
    let mut node = Motion {
        key,
        start,
        mouse,
        preview: path.clone(),
        ..drag
    };
    node.preview(mouse, &path, [0.; 3]);
    assert_eq!(node.preview.route, path.route);
    node.preview(
        mouse + vec2(screen(c, rect, start).1 * 0.5, 0.),
        &path,
        [0.; 3],
    );
    assert_eq!(node.preview.route[0], path.route[0]);
    assert!((node.preview.route[1][0] - 0.5).abs() < 1e-6);
    assert_eq!(node.preview.route[1][2], 1.);
    assert_eq!(node.preview.route[2], path.route[2]);
}
