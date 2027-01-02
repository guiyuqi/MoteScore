mod emitter;
mod events;
mod field;
mod formation;
mod motion;
mod trajectory;
use super::{DIM, MINT, Node, Studio, Tab, animation::Track, sculpt};
use crate::view::{AXES, COLORS, Camera, Scene, V, add, rotate, scale};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Vec2};
use mcfx::effect::LayerMap;
use serde_json::{Value, json};
use std::f32::consts::TAU;

const KEYS: [&str; 4] = ["start", "control1", "control2", "end"];
const LABELS: [&str; 4] = ["起点", "控制点 1", "控制点 2", "终点"];
const GOLD: Color32 = Color32::from_rgb(255, 197, 105);
type Triple = [f64; 3];

#[derive(Default, Clone, Copy, PartialEq)]
enum LayerTool {
    #[default]
    Move,
    Rotate,
    Shape,
}
#[derive(Default)]
pub(super) struct Editor {
    pub point: usize,
    pub sculpt: sculpt::Tool,
    tool: LayerTool,
    pub observe: bool,
    pub area: bool,
    cancelled: bool,
    drag: Option<Drag>,
    #[cfg(test)]
    pub(super) rect: Option<Rect>,
}

impl Editor {
    pub(super) fn is_shaping(&self) -> bool {
        self.tool == LayerTool::Shape && !self.observe
    }
    pub(super) fn select_shape(&mut self) {
        self.tool = LayerTool::Shape;
        self.observe = false;
    }
}
#[derive(Clone, Copy)]
enum Target {
    Patch(sculpt::Grip),
    Emitter(emitter::Grip),
    Guide(motion::Grip),
    Formation(formation::Grip),
    Event(events::Grip),
    Field(field::Grip),
    Stroke(trajectory::Grip),
    Bezier(usize),
    Polyline(usize),
    Orbit,
    Move(Node, LayerMap),
    Rotate(Node, LayerMap),
    Shape {
        layer: usize,
        key: usize,
        map: mcfx::effect::LayerMap,
        stroke: bool,
    },
}
impl Target {
    fn label(self) -> String {
        match self {
            Self::Shape {
                key, stroke: true, ..
            } => format!("顶点 {}", key + 1),
            Self::Bezier(i) | Self::Shape { key: i, .. } => LABELS[i].into(),
            Self::Polyline(i) => format!("路径点 {}", i + 1),
            Self::Orbit => "起始点".into(),
            Self::Emitter(g) => g.label(),
            Self::Formation(g) => g.label(),
            Self::Event(g) => g.label().into(),
            Self::Guide(g) => g.label(),
            Self::Field(g) => g.label(),
            Self::Patch(g) => format!("控制点 {}", g.index + 1),
            Self::Stroke(g) => g.label(),
            Self::Move(..) => "位置".into(),
            Self::Rotate(..) => "旋转".into(),
        }
    }
    fn write(self, doc: &mut Value, value: Triple, tick: u32) {
        match self {
            Self::Emitter(g) => g.write(doc, value, tick),
            Self::Formation(g) => g.write(doc, value),
            Self::Event(g) => g.write(doc, value),
            Self::Guide(g) => g.write(doc, value),
            Self::Field(g) => g.write(doc, value, tick),
            Self::Patch(g) => g.write(doc, value, tick),
            Self::Stroke(g) => g.write(doc, value, tick),
            Self::Bezier(i) => doc["motion"][KEYS[i]] = json!(value),
            Self::Polyline(i) => doc["motion"]["points"][i] = json!(value),
            Self::Move(n, map) => {
                if let Some(local) = map.local(value) {
                    Track::Translation.put(n.edit(doc), tick, json!(local), false)
                }
            }
            Self::Rotate(n, _) => Track::Rotation.put(n.edit(doc), tick, json!(value), false),
            Self::Shape {
                layer,
                key,
                map,
                stroke,
            } => {
                let Some(local) = map.local(value) else {
                    return;
                };
                let s = &mut doc["emitters"][layer]["source"]["settings"];
                if stroke {
                    s["vertices"]["const"][key] = json!(local);
                } else {
                    s[KEYS[key]]["const"] = json!(local);
                }
            }
            Self::Orbit => {
                let [x, y, z] = value;
                let m = &mut doc["motion"];
                m["radius"] = json!(x.hypot(z));
                m["height"] = json!(y);
                m["phase_deg"] = json!(z.atan2(x).to_degrees());
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Handle {
    target: Target,
    value: Triple,
    world: V,
}
fn triple(value: &Value) -> Triple {
    std::array::from_fn(|i| value[i].as_f64().unwrap_or(0.))
}
fn v(t: Triple) -> V {
    t.map(|x| x as f32)
}
impl Handle {
    fn list(app: &Studio) -> Vec<Self> {
        if app.editor.observe {
            return vec![];
        }
        let path = app.effect.path();
        if app.motion_tab {
            let m = &app.doc["motion"];
            let handle = |target, value| Self {
                target,
                value,
                world: v(value),
            };
            return match m["kind"].as_str() {
                Some("bezier") => KEYS
                    .iter()
                    .enumerate()
                    .map(|(i, k)| handle(Target::Bezier(i), triple(&m[k])))
                    .collect(),
                Some("polyline") => m["points"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| handle(Target::Polyline(i), triple(p)))
                    .collect(),
                Some("orbit") => vec![handle(Target::Orbit, path[0])],
                _ => vec![],
            };
        }
        let i = app.selected;
        let n = app.node();
        let layer = n.get(&app.doc);
        let translation = triple(&Track::Translation.value(layer, app.tick));
        let pivot = triple(&layer["pivot"]);
        let Some(parent) =
            app.effect
                .parent_map(app.tick, n == Node::Whole, layer["group"].as_str())
        else {
            return vec![];
        };
        if parent.local([0.; 3]).is_none() {
            return vec![];
        }
        let world = parent.point(std::array::from_fn(|i| pivot[i] + translation[i]));
        if app.editor.tool == LayerTool::Shape && app.has_shape_handles() {
            let settings = &app.doc["emitters"][i]["source"]["settings"];
            let layer = &app.doc["emitters"][i];
            let Some(map) = app
                .effect
                .layer_map(layer["id"].as_str().unwrap(), app.tick)
            else {
                return vec![];
            };
            if map.local([0.; 3]).is_none()
                || Track::Scale
                    .value(layer, app.tick)
                    .as_array()
                    .is_some_and(|s| s.iter().any(|k| k.as_f64() == Some(0.)))
            {
                return vec![];
            }
            if layer["source"]["kind"] == "surface" {
                let Some(surface) = app.effect.surface(layer["id"].as_str().unwrap()) else {
                    return vec![];
                };
                let pose = surface.settings.pose(app.tick);
                return surface
                    .controls(app.tick)
                    .iter()
                    .enumerate()
                    .map(|(index, p)| {
                        let value = map.point(std::array::from_fn(|j| {
                            p[j] + pose.wind[j]
                                * surface.settings.weights.unwrap_or([1.; 16])[index]
                        }));
                        Self {
                            target: Target::Patch(sculpt::Grip {
                                mask: if layer["id"] == app.editor.sculpt.selection.0 {
                                    app.editor.sculpt.selection.1
                                } else {
                                    0
                                },
                                layer: i,
                                index,
                                map,
                                brush: app.editor.sculpt.brush,
                                mirror: app.editor.sculpt.mirror,
                            }),
                            value,
                            world: v(value),
                        }
                    })
                    .collect();
            }
            if layer["source"]["kind"] == "trajectory" {
                return trajectory::handles(app, map);
            }
            let stroke = layer["source"]["kind"] == "stroke";
            let handle = |key, p: &Value| {
                let value = map.point(triple(p));
                Self {
                    target: Target::Shape {
                        layer: i,
                        key,
                        map,
                        stroke,
                    },
                    value,
                    world: v(value),
                }
            };
            if stroke {
                return settings["vertices"]["const"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| handle(i, p))
                    .collect();
            }
            return KEYS
                .iter()
                .enumerate()
                .filter_map(|(key, k)| Some(handle(key, &settings.get(k)?["const"])))
                .collect();
        }
        let (target, value) = if app.editor.tool == LayerTool::Rotate {
            (
                Target::Rotate(n, parent),
                triple(&Track::Rotation.value(layer, app.tick)),
            )
        } else {
            (Target::Move(n, parent.shift(parent.vector(pivot))), world)
        };
        vec![Self {
            target,
            value,
            world: v(world),
        }]
    }
}

// Derivative of the projected point along a world-space axis, in pixels per block.
fn direction(camera: Camera, rect: Rect, pos: V, axis: V) -> (Vec2, f32) {
    let (center, k) = camera.project(rect, pos);
    let (d, depth) = camera.view(axis);
    let w = 1. - camera.depth(pos) / 25.;
    let q = if (0.4..2.).contains(&w) {
        depth / (25. * w)
    } else {
        0.
    };
    (d * k + (center - rect.center()) * q, q)
}
fn ring_basis(handle: Handle, axis: usize) -> [V; 2] {
    // The compiler applies X, then Y, then Z. Only the later axes affect this ring.
    let mut angles = v(handle.value);
    angles[..=axis].fill(0.);
    let Target::Rotate(_, parent) = handle.target else {
        unreachable!()
    };
    let basis =
        [1, 2].map(|i| v(parent.vector(rotate(AXES[(axis + i) % 3], angles).map(f64::from))));
    let norm = basis
        .iter()
        .map(|a| a.iter().map(|x| x * x).sum::<f32>())
        .fold(0., f32::max)
        .sqrt()
        .max(1e-12);
    basis.map(|v| scale(v, 1. / norm))
}
fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Point(usize),
    Axis(usize),
}

struct Handles {
    points: Vec<Handle>,
    screen: Vec<Pos2>,
    active: usize,
    arms: [Vec<Pos2>; 3],
    rotate: bool,
}
impl Handles {
    fn new(app: &Studio, rect: Rect) -> Self {
        let camera = app.camera;
        let points = if app.tab == Tab::Field {
            field::handles(app, rect)
        } else if app.tab == Tab::Life {
            vec![]
        } else if app.tab == Tab::Emit {
            if app.events_open() {
                events::handles(app, rect)
            } else if app.formation_open() {
                formation::handles(app, rect)
            } else if app.motion_open() {
                motion::handles(app)
            } else {
                emitter::handles(app, rect)
            }
        } else {
            Handle::list(app)
        };
        let index = if app.motion_open() {
            app.channels.grip
        } else if app.tab == Tab::Field {
            0
        } else if app.motion_tab {
            app.editor.point
        } else {
            app.point
        };
        let active = index.min(points.len().saturating_sub(1));
        let screen: Vec<_> = points
            .iter()
            .map(|p| camera.project(rect, p.world).0)
            .collect();
        let mut rotate = false;
        let mut arms = Default::default();
        if let Some(&h) = points.get(active)
            && (app.tab != Tab::Emit || app.motion_open())
            && !matches!(h.target,Target::Event(g) if !g.axes())
            && !matches!(h.target,Target::Formation(g) if !g.axes())
        {
            let (center, k) = camera.project(rect, h.world);
            rotate = matches!(h.target, Target::Rotate(..));
            arms = std::array::from_fn(|i| {
                if rotate {
                    let [a, b] = ring_basis(h, i);
                    let [x, y] = [a, b].map(|d| direction(camera, rect, h.world, d).0);
                    if cross(x, y).abs() < 0.075 * k * k {
                        return vec![];
                    }
                    (0..=96)
                        .map(|n| {
                            let (s, c) = (TAU * n as f32 / 96.).sin_cos();
                            let delta = scale(add(scale(a, c), scale(b, s)), 70. / k);
                            camera.project(rect, add(h.world, delta)).0
                        })
                        .collect()
                } else {
                    let (dir, _) = direction(camera, rect, h.world, AXES[i]);
                    if dir.length() < k * 0.12 {
                        return vec![];
                    }
                    let d = dir.normalized();
                    vec![center + d * 12., center + d * 68.]
                }
            });
        }
        Self {
            points,
            screen,
            active,
            arms,
            rotate,
        }
    }

    fn pick(&self, mouse: Pos2) -> Option<Hit> {
        if !self.rotate
            && let Some((i, _)) = self
                .screen
                .iter()
                .enumerate()
                .map(|(i, p)| (i, p.distance(mouse)))
                .filter(|(_, d)| *d <= 11.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
        {
            return Some(Hit::Point(i));
        }
        let mut nearest = 8.;
        let mut hit = None;
        for (i, arm) in self.arms.iter().enumerate() {
            for pair in arm.windows(2) {
                let d = pair[1] - pair[0];
                let t = ((mouse - pair[0]).dot(d) / d.length_sq().max(0.0001)).clamp(0., 1.);
                let dist = mouse.distance(pair[0] + d * t);
                if dist < nearest {
                    nearest = dist;
                    hit = Some(Hit::Axis(i));
                }
            }
        }
        hit
    }

    fn surface_guides(&self, app: &Studio, painter: &Painter, rect: Rect) {
        let Some(Target::Patch(g)) = self.points.first().map(|h| h.target) else {
            return;
        };
        let id = app.doc["emitters"][g.layer]["id"].as_str().unwrap();
        let Some(surface) = app.effect.surface(id) else {
            return;
        };
        if g.mask > 0 {
            for (i, p) in self.screen.iter().enumerate() {
                if g.mask & (1 << i) != 0 {
                    painter.circle_stroke(*p, 10., (1.8, GOLD));
                }
            }
        }
        let pose = surface.settings.pose(app.tick);
        let controls = surface.controls(app.tick);
        let w = surface.settings.weights.unwrap_or([1.; 16]);
        let controls: mcfx::effect::morph::Net =
            std::array::from_fn(|i| std::array::from_fn(|j| controls[i][j] + pose.wind[j] * w[i]));
        let project = |map: LayerMap, p: Triple| app.camera.project(rect, v(map.point(p))).0;
        for (i, &p) in self.screen.iter().enumerate() {
            for (j, enabled) in [(i + 1, i % 4 < 3), (i + 4, i < 12)] {
                if enabled {
                    painter.line_segment(
                        [p, self.screen[j]],
                        (1., Color32::from_rgba_unmultiplied(129, 217, 231, 110)),
                    );
                }
            }
        }
        // Iso-parametric lines expose folds even at low particle counts.
        for flip in [false, true] {
            for i in 0..=4 {
                let u = i as f64 / 4.;
                let pts = (0..=24)
                    .map(|j| {
                        let t = j as f64 / 24.;
                        let p = mcfx::effect::morph::patch(
                            &controls,
                            if flip { [t, u] } else { [u, t] },
                        );
                        project(g.map, p)
                    })
                    .collect();
                let edge = i == 0 || i == 4;
                painter.add(egui::Shape::line(
                    pts,
                    if edge {
                        (1.55, MINT)
                    } else {
                        (0.8, MINT.gamma_multiply(0.42))
                    },
                ));
            }
        }
        let tool = &app.editor.sculpt;
        if !tool.pairs {
            return;
        }
        let pin = tool.pin.min(surface.settings.count - 1);
        let now = |i| project(g.map, surface.point(app.tick, i));
        if let Some(next) = surface.settings.keys.iter().find(|k| k.tick > app.tick)
            && let Some(dest) = app.effect.layer_map(id, next.tick)
        {
            for i in (0..surface.settings.count)
                .step_by(surface.settings.count.div_ceil(48))
                .chain([pin])
            {
                let q = project(dest, surface.point(next.tick, i));
                let color = if i == pin {
                    GOLD
                } else {
                    Color32::from_rgba_unmultiplied(176, 182, 247, 128)
                };
                painter.line_segment([now(i), q], (if i == pin { 2. } else { 0.8 }, color));
                painter.circle_filled(q, if i == pin { 4. } else { 2. }, color);
            }
        }
        painter.circle_stroke(now(pin), 6., (2., GOLD));
        painter.text(
            now(pin) + Vec2::new(8., -9.),
            egui::Align2::LEFT_BOTTOM,
            format!("#{}", pin + 1),
            egui::FontId::monospace(13.),
            GOLD,
        );
    }
    fn paint(&self, painter: &Painter, hot: Option<Hit>) {
        let Some(handle) = self.points.get(self.active) else {
            return;
        };
        let center = self.screen[self.active];
        if self.screen.len() == 4
            && matches!(
                handle.target,
                Target::Bezier(_) | Target::Shape { stroke: false, .. }
            )
        {
            for i in [0, 2] {
                if self.screen[i].distance(self.screen[i + 1]) > 10_000. {
                    painter.line_segment([self.screen[i], self.screen[i + 1]], (1., DIM));
                    continue;
                }
                painter.extend(egui::Shape::dashed_line(
                    &self.screen[i..=i + 1],
                    (1.3, DIM),
                    6.,
                    5.,
                ));
            }
        }
        for (i, arm) in self.arms.iter().enumerate() {
            if arm.is_empty() {
                continue;
            }
            let hover = hot == Some(Hit::Axis(i));
            let color = if hover { Color32::WHITE } else { COLORS[i] };
            let thick = if hover { 3.5 } else { 2.3 };
            if self.rotate {
                painter.add(egui::Shape::line(arm.clone(), (thick, color)));
            } else {
                painter.arrow(arm[0], arm[1] - arm[0], (thick, color));
            }
            let tip = if self.rotate {
                arm[12 + 24 * i]
            } else {
                arm[1]
            };
            let pos = tip + (tip - center).normalized() * 12.;
            painter.text(
                pos,
                egui::Align2::CENTER_CENTER,
                ["X", "Y", "Z"][i],
                egui::FontId::monospace(14.),
                color,
            );
        }
        for (i, &p) in self.screen.iter().enumerate() {
            let hover = hot == Some(Hit::Point(i));
            let chosen = i == self.active;
            let col = if hover {
                Color32::WHITE
            } else if chosen {
                GOLD
            } else {
                MINT
            };
            painter.circle(
                p,
                if chosen { 7. } else { 5. },
                Color32::from_rgb(11, 23, 34),
                (2., col),
            );
            if chosen || hover || self.screen.len() <= 4 {
                if chosen {
                    painter.circle_filled(p, 3., col);
                }
                let text =
                    if matches!(self.points[i].target, Target::Field(_)) && (i == 1 || i == 2) {
                        format!(
                            "{} {:.4}",
                            self.points[i].target.label(),
                            self.points[i].value[0]
                        )
                    } else {
                        self.points[i].target.label()
                    };
                let pos = p + Vec2::new(-12., -12.);
                let align = egui::Align2::RIGHT_BOTTOM;
                let font = egui::FontId::proportional(13.);
                painter.text(
                    pos + Vec2::splat(1.),
                    align,
                    &text,
                    font.clone(),
                    Color32::BLACK,
                );
                painter.text(pos, align, text, font, col);
            }
        }
    }
}

struct Drag {
    before: Vec<u8>,
    initial_motion: Option<Value>,
    handle: Handle,
    hit: Hit,
    start: Pos2,
    camera: Camera,
    rect: Rect,
    last_angle: Option<f32>,
    degrees: f32,
    moved: bool,
}
impl Drag {
    fn angle(&self, mouse: Pos2, i: usize) -> Option<f32> {
        let p = self.handle.world;
        let [a, b] = ring_basis(self.handle, i).map(|d| direction(self.camera, self.rect, p, d).0);
        let m = mouse - self.camera.project(self.rect, p).0;
        (m.length() > 5.).then(|| cross(a, m).atan2(cross(m, b)))
    }
    fn update(&mut self, mouse: Pos2, snap: bool) -> Triple {
        let delta = mouse - self.start;
        if let Target::Event(g) = self.handle.target
            && let Some(value) = g.update(self, delta, snap)
        {
            return value;
        }
        if let Target::Formation(g) = self.handle.target
            && let Some(value) = g.update(self, delta, snap)
        {
            return value;
        }
        if let Target::Emitter(g) = self.handle.target {
            return g.update(self, delta, snap);
        }
        if let Target::Field(g) = self.handle.target
            && let Some(value) = g.update(self, delta, snap)
        {
            return value;
        }
        let mut value = self.handle.value;
        let p = self.handle.world;
        let change = match self.hit {
            Hit::Point(_) => self
                .camera
                .plane(delta / self.camera.project(self.rect, p).1),
            Hit::Axis(i) if matches!(self.handle.target, Target::Rotate(..)) => {
                if let Some(now) = self.angle(mouse, i) {
                    if let Some(old) = self.last_angle {
                        let (s, c) = (now - old).sin_cos();
                        self.degrees += s.atan2(c).to_degrees();
                    }
                    self.last_angle = Some(now);
                }
                value[i] += self.degrees as f64;
                if snap {
                    value[i] = (value[i] / 15.).round() * 15.;
                }
                return value;
            }
            Hit::Axis(i) => {
                let (dir, q) = direction(self.camera, self.rect, p, AXES[i]);
                let t = delta.dot(dir) / dir.length_sq();
                scale(AXES[i], t / (1. + q * t).max(0.1))
            }
        };
        for i in 0..3 {
            if change[i] != 0. {
                value[i] += change[i] as f64;
                if snap {
                    value[i] = (value[i] * 16.).round() / 16.;
                }
            }
        }
        value
    }
}

impl Studio {
    pub(super) fn editing(&self) -> bool {
        self.editor.drag.is_some()
            || self.ride.drag.is_some()
            || self.ride.retime.is_some()
            || self.ride.delay.is_some()
            || self.ride.sliding_clip()
            || self.ride.dragging_component()
            || self.contact_dragging()
            || self.brush_dragging()
            || self.pen_dragging()
            || self.dragging_bone()
            || self.motion_dragging()
            || self.mark_dragging()
            || self.ink.stroke.is_some()
            || self.ink.gesture.is_some()
            || self.ink.moving.is_some()
            || super::brush::tool(&self.editor.sculpt)
    }
    pub(super) fn has_shape_handles(&self) -> bool {
        self.node().is_layer()
            && matches!(
                self.doc["emitters"][self.selected]["source"]["kind"].as_str(),
                Some("line" | "bezier" | "stroke" | "trajectory" | "surface")
            )
    }
    pub(super) fn tools(&mut self, ui: &mut egui::Ui) {
        let shape = self.has_shape_handles();
        let kind = match self.node() {
            Node::Whole => "整体",
            Node::Group(_) => "分组",
            Node::Layer(_) => "图层",
        };
        let e = &mut self.editor;
        if !shape && e.tool == LayerTool::Shape {
            e.tool = LayerTool::Move;
        }
        if ui.selectable_label(e.observe, "观察").clicked() {
            e.observe = true;
        }
        if ui
            .selectable_label(!e.observe && self.motion_tab, "路径点")
            .clicked()
        {
            e.observe = false;
            self.motion_tab = true;
            self.guide = true;
        }
        for (tool, title) in [
            (LayerTool::Move, format!("移动{kind}")),
            (LayerTool::Rotate, format!("旋转{kind}")),
            (LayerTool::Shape, "形状点".into()),
        ] {
            if tool == LayerTool::Shape && !shape {
                continue;
            }
            if ui
                .selectable_label(!e.observe && !self.motion_tab && e.tool == tool, title)
                .clicked()
            {
                e.observe = false;
                e.tool = tool;
                self.motion_tab = false;
            }
        }
        if ui
            .button("绘制折线")
            .on_hover_text("在 XZ、XY 或 YZ 平面手绘图层")
            .clicked()
        {
            self.start_sketch();
        }
    }

    pub(super) fn pick_surface(&mut self, p: Pos2, rect: Rect) {
        let Ok(sites) = self.effect.frame(self.tick) else {
            return;
        };
        let closest = sites
            .iter()
            .filter(|q| self.effect.surface(q.emitter).is_some())
            .map(|q| {
                (
                    self.camera.project(rect, v(q.position)).0.distance(p),
                    q.emitter,
                )
            })
            .filter(|q| q.0 < 18.)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id)) = closest {
            let pick = self.doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .find_map(|(i, l)| {
                    if l["id"] == id {
                        return Some((i, None));
                    }
                    l["copies"]
                        .as_array()?
                        .iter()
                        .position(|c| c["id"] == id)
                        .map(|k| (i, Some(k)))
                });
            if let Some((i, copy)) = pick {
                self.focus_node(Node::Layer(i));
                self.running = false;
                self.editor.select_shape();
                self.assembly.page = if copy.is_some() { 2 } else { 0 };
                self.assembly.copy = copy.unwrap_or(0);
                self.message = if copy.is_some() {
                    "已选关联副本，控制网显示在源面上"
                } else {
                    "已选源面"
                }
                .into();
            }
        }
    }
    fn manipulate(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let rect = response.rect;
        let (down, press, mouse, esc, snap) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                i.pointer.interact_pos(),
                i.key_pressed(egui::Key::Escape) || !i.focused,
                i.modifiers.shift,
            )
        });
        if self.editor.cancelled {
            self.editor.cancelled = down && !press;
            if !press {
                return;
            }
        }
        if !self.editing()
            && press
            && response.hovered()
            && let Some(start) = mouse
        {
            if self.tab == Tab::Draw && self.assembly.open && ui.input(|i| i.modifiers.alt) {
                self.pick_surface(start, rect);
                return;
            }
            let handles = Handles::new(self, rect);
            if let Some(hit) = handles.pick(start) {
                let index = match hit {
                    Hit::Point(i) => {
                        if self.motion_open() {
                            self.channels.grip = i;
                        }
                        if !matches!(self.tab, Tab::Emit | Tab::Field) && self.motion_tab {
                            self.editor.point = i;
                        } else if !matches!(self.tab, Tab::Emit | Tab::Field)
                            && self.editor.tool == LayerTool::Shape
                        {
                            self.point = i;
                        }
                        i
                    }
                    Hit::Axis(_) => handles.active,
                };
                let handle = handles.points[index];
                if let Target::Patch(g) = handle.target {
                    if ui.input(|i| i.modifiers.ctrl || i.modifiers.command) {
                        self.editor.sculpt.selection = (
                            self.doc["emitters"][g.layer]["id"].as_str().unwrap().into(),
                            g.mask ^ (1 << index),
                        );
                        self.message = "Ctrl 点选多个控制点，拖动任一选中点一起移动".into();
                        return;
                    }
                    if g.mask & (1 << index) == 0 {
                        self.editor.sculpt.selection = Default::default();
                    }
                    let l = &self.doc["emitters"][g.layer];
                    if let Ok(s) =
                        serde_json::from_value::<mcfx::effect::rig::Seam>(l["seam"].clone())
                        && (0..4).any(|j| {
                            s.to.index(j, 0) == index || (s.smooth && s.to.index(j, 1) == index)
                        })
                    {
                        self.message = format!("此控制点由 {} 的共边驱动，请编辑源面", s.master);
                        return;
                    }
                    if l["source"]["settings"]["weights"][index] == 0. {
                        self.message = "固定点   ·   在笔刷页解锁后移动".into();
                        return;
                    }
                }
                if let Target::Field(grip) = handle.target
                    && let Some(track) = grip.track()
                {
                    self.dynamics.field_track = track;
                }
                self.running = false;
                let mut drag = Drag {
                    initial_motion: if matches!(handle.target, Target::Event(_)) {
                        Some(
                            self.doc["emitters"][self.selected]["emission"]["events"]["rules"]
                                [self.channels.events.rule]["pattern"]["motion"]
                                .clone(),
                        )
                    } else {
                        None
                    },
                    before: self.snapshot.clone(),
                    handle,
                    hit,
                    start,
                    camera: self.camera,
                    rect,
                    last_angle: None,
                    degrees: 0.,
                    moved: false,
                };
                if let Hit::Axis(i) = hit
                    && handles.rotate
                {
                    drag.last_angle = drag.angle(start, i);
                }
                self.editor.drag = Some(drag);
                self.message = format!(
                    "已选择 {}   ·   Shift 吸附   ·   Esc 取消拖动",
                    handle.target.label()
                );
            }
        }
        let Some(mut drag) = self.editor.drag.take() else {
            self.camera.navigate(response, self.invert_x);
            return;
        };
        if esc {
            self.editor.cancelled = down;
            self.snapshot = drag.before;
            self.doc = serde_json::from_slice(&self.snapshot).unwrap();
            self.effect = mcfx::effect::Effect::parse(&self.snapshot).unwrap();
            self.refresh_output();
            self.message = "已取消拖动".into();
            return;
        }
        if let Some(p) = mouse
            && (drag.moved || p.distance(drag.start) > 1.)
        {
            drag.moved = true;
            let value = drag.update(p, snap);
            if let Target::Event(grip) = drag.handle.target
                && let Some(motion) = &drag.initial_motion
            {
                grip.write_selection(
                    &mut self.doc,
                    value,
                    &self.channels.events.selected,
                    Some(motion),
                );
            } else {
                drag.handle.target.write(&mut self.doc, value, self.tick);
            }
            if self.validate_edit().is_ok() {
                self.message = if let Target::Field(g) = drag.handle.target {
                    format!("{}   ·   Shift 吸附   ·   Esc 取消", g.label())
                } else if let Target::Formation(g) = drag.handle.target
                    && !g.axes()
                {
                    format!("{}  {:.3}   ·   Esc 取消", g.label(), value[0])
                } else if let Target::Emitter(g) = drag.handle.target {
                    format!("{}   ·   Shift 吸附   ·   Esc 取消", g.label())
                } else {
                    format!(
                        "{}    X {:.3}    Y {:.3}    Z {:.3}    ·    Shift 吸附    Esc 取消",
                        drag.handle.target.label(),
                        value[0],
                        value[1],
                        value[2]
                    )
                };
            }
        }
        if down {
            self.editor.drag = Some(drag);
        } else if drag.before != self.snapshot {
            self.remember(drag.before);
            self.message = "已修改   ·   可一次撤销整段拖动".into();
        }
    }

    pub(super) fn viewport(&mut self, ui: &mut egui::Ui) -> anyhow::Result<()> {
        if self.sketch.is_some() {
            self.sketch_tools(ui);
        }
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        if rect.width() < 1. || rect.height() < 1. {
            return Ok(());
        }
        #[cfg(test)]
        {
            self.editor.rect = Some(rect);
        }
        if !self.ride_open() {
            self.ride.drag = None;
        }
        if self.ride_open() {
            self.ride_input(ui, &response);
        } else if self.pen_open() {
            if self.screen_viewport(ui, &response)? {
                return Ok(());
            }
            self.pen_input(ui, &response);
        } else if self.contact_open() && self.sketch.is_none() {
            self.contact_input(ui, &response);
        } else if self.focus_open() && self.sketch.is_none() {
            self.vision_navigate(&response);
        } else if self.tab == Tab::Bones {
            self.rig_input(ui, &response);
        } else if self.tab == Tab::Emit
            && (if self.events_open() {
                events::pick(self, ui, &response)
            } else {
                self.stay_input(ui, &response) || self.stream_input(ui, &response)
            })
        {
        } else if self.snapping() && self.sketch.is_none() {
            self.seam_gesture(ui, &response, false);
        } else if self.tab == Tab::Ink && self.sketch.is_none() {
            self.ink_input(ui, &response);
        } else if self.sketch.is_some() {
            self.camera.navigate(&response, self.invert_x);
        } else {
            if !self.paint_stroke(ui, &response) {
                self.manipulate(ui, &response);
            }
            if response.double_clicked()
                && let Some(p) = response.interact_pointer_pos()
            {
                if self.motion_open() {
                    if !self.formation_open() && !self.events_open() {
                        motion::insert(self, rect, p)
                    }
                } else {
                    trajectory::insert(self, rect, p);
                }
            }
        }
        let camera = self.physics_camera();
        camera.show(
            ui,
            rect,
            Scene {
                painting: self.brush_open() || self.pen_open(),
                finishing_window: self.finishing_window(),
                layers: self.swarm_layers(),
                effect: self
                    .trail_effect()
                    .or_else(|| self.encounter_effect())
                    .unwrap_or(&self.effect),
                tick: self.tick,
                trail: self.ghost,
                child: if self.events_open() && self.channels.events.solo > 0 {
                    self.active_batch().map(|(batch, b)| {
                        (
                            self.doc["emitters"][self.selected]["id"].as_str().unwrap(),
                            batch,
                            (self.channels.events.solo == 2)
                                .then(|| self.channels.events.anchor.min(b.anchors.len() - 1)),
                        )
                    })
                } else {
                    None
                },
                cohort: self.isolated_batch(),
                isolated: self.physics_solo(),
                guide: self.guide,
                pose: self.workspace.pose.as_ref(),
                elapsed: self.elapsed,
            },
        )?;
        if self.ride_open() {
            self.ride_overlay(ui, &response, camera);
            return Ok(());
        }
        if self.pen_open() {
            self.pen_overlay(ui, &response);
            return Ok(());
        }
        if self.contact_open() && self.sketch.is_none() {
            self.contact_overlay(ui, rect, camera);
            return Ok(());
        }
        if self.focus_open() && self.sketch.is_none() {
            self.focus_overlay(ui, &response);
            return Ok(());
        }
        if self.tab == Tab::Bones {
            self.rig_overlay(ui, &response);
            return Ok(());
        }
        if self.sketch.is_some() {
            self.paint_sketch(ui, &response);
            return Ok(());
        }
        if self.mark_overlay(ui, &response) {
            return Ok(());
        }
        if self.snapping() {
            self.seam_gesture(ui, &response, true);
            return Ok(());
        }
        if self.tab == Tab::Ink {
            self.ink_overlay(ui, &response);
            return Ok(());
        }
        let handles = Handles::new(self, rect);
        let hot = self
            .editor
            .drag
            .as_ref()
            .map(|d| d.hit)
            .or_else(|| response.hover_pos().and_then(|p| handles.pick(p)));
        if hot.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if self.editing() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let painter = ui.painter_at(rect);
        if self.tab == Tab::Emit {
            if self.events_open() {
                #[cfg(test)]
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new("event47-grips"), handles.screen.clone())
                });
                events::paint(self, &painter, rect, &handles);
                handles.paint(&painter, hot);
            } else if self.formation_open() {
                #[cfg(test)]
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new("formation43-grips"), handles.screen.clone())
                });
                if !self.stay_tool() {
                    formation::paint(self, &painter, rect, &handles);
                    handles.paint(&painter, hot);
                }
                self.stay_overlay(ui, &response);
            } else if self.motion_open() {
                motion::paint(self, &painter, rect, &handles);
                handles.paint(&painter, hot);
            } else {
                emitter::paint(self, &painter, rect, &handles, hot);
            }
        } else if self.tab == Tab::Field {
            field::paint(self, &painter, rect, &handles);
            handles.paint(&painter, hot);
        } else if self.tab == Tab::Life {
            field::guides(self, &painter, rect);
        } else {
            trajectory::guides(self, &painter, rect);
            handles.surface_guides(self, &painter, rect);
            if !(self.sculpting()
                && self.assembly.open
                && self.assembly.page == 1
                && self.editor.sculpt.paint.is_some())
            {
                handles.paint(&painter, hot);
            }
            self.brush_overlay(ui, &response);
        }
        let hint = if self.editor.observe {
            ""
        } else if self.tab == Tab::Field {
            if handles.points.is_empty() {
                "在上方添加空间力场"
            } else {
                "拖动中心或轴移动   ·   横拖强度   ·   Shift 吸附"
            }
        } else if self.tab == Tab::Life {
            if self.dynamics.guides && self.life_active() {
                "金点标记所选年龄"
            } else {
                ""
            }
        } else if self.events_open() {
            if rect.width() < 460. {
                ""
            } else {
                "Alt 点金圈选起点 · 拖手柄塑形 · Esc 取消"
            }
        } else if self.formation_open() {
            if rect.width() < 555. {
                ""
            } else if self.stay_tool() {
                "按住左键标记轮廓 · 松开应用 · Esc 取消"
            } else {
                "拖动半径 · 上下调倾角 · 左右调时间"
            }
        } else if self.tempo_open() {
            "拖动节拍 · 双击加拍 · Alt 选粒子"
        } else if self.motion_open() {
            "Alt 点粒子 · 拖动路径 · 双击加点 · Shift 吸附"
        } else if self.tab == Tab::Emit {
            if !self.emitter_active() {
                "选择图案后启用发射"
            } else if self.editor.area && handles.points.is_empty() {
                "在右侧选择椭球、方盒或圆锥区域"
            } else if self.editor.area {
                "拖动边界手柄调范围   ·   Shift 吸附"
            } else {
                "拖动方向、锥半角或速度   ·   Shift 吸附"
            }
        } else if handles
            .points
            .first()
            .is_some_and(|h| matches!(h.target, Target::Patch(_)))
        {
            if self.assembly.open && self.assembly.page == 1 && self.editor.sculpt.paint.is_some() {
                "左键涂抹   ·   Esc 取消   ·   右键平移"
            } else if self.assembly.open {
                "Alt 选曲面   ·   Ctrl 多选点   ·   K 写帧   ·   Delete 删帧"
            } else {
                "拖动写帧   ·   Ctrl 多选点   ·   K 写帧   ·   Delete 删帧"
            }
        } else if handles.rotate {
            "拖动圆环   ·   Shift 15°"
        } else if handles.points.is_empty() && !self.motion_tab {
            "请启用图层并确保三轴缩放均非零"
        } else if handles.points.is_empty() {
            "选择运动路径以编辑控制点"
        } else {
            "拖动圆点或轴   ·   Shift 1/16 格"
        };
        painter.text(
            rect.right_top() + Vec2::new(-18., 18.),
            egui::Align2::RIGHT_TOP,
            hint,
            egui::FontId::proportional(14.),
            DIM,
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{ARC, WISP};
    use anyhow::Result;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput};

    fn run(ctx: &Context, app: &mut Studio, events: Vec<Event>) {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 800.))),
                events,
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
    }
    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }
    fn start(ctx: &Context, app: &mut Studio, p: Pos2) {
        run(ctx, app, vec![Event::PointerMoved(p), button(p, true)]);
        assert!(app.editing(), "missed handle at {p:?}");
    }
    fn stop(ctx: &Context, app: &mut Studio, p: Pos2) {
        run(ctx, app, vec![Event::PointerMoved(p), button(p, false)]);
        assert!(!app.editing());
    }
    fn setup(ctx: &Context, bytes: &[u8]) -> Result<Studio> {
        let mut app = Studio::start(ctx)?;
        app.load(bytes)?;
        app.running = false;
        app.seek(14);
        for _ in 0..3 {
            run(ctx, &mut app, vec![]);
        }
        Ok(app)
    }
    #[test]
    fn petal_sculpt_and_drag_key_are_two_undoable_steps() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, crate::studio::PETAL)?;
        assert!(app.sculpting());
        app.jump(89);
        app.editor.sculpt.pairs = true;
        app.editor.sculpt.brush = sculpt::Brush::Soft;
        app.editor.sculpt.mirror = true;
        run(&ctx, &mut app, vec![]);
        let rect = app.editor.rect.unwrap();
        let before = app.snapshot.clone();
        let old = app.effect.surface("silk_0").unwrap().settings.pose(89);
        let h = Handles::new(&app, rect);
        assert_eq!(h.screen.len(), 16);
        let p = h.screen[8];
        let end = p + Vec2::new(-20., -18.);
        start(&ctx, &mut app, p);
        run(&ctx, &mut app, vec![Event::PointerMoved(end)]);
        stop(&ctx, &mut app, end);
        let now = Handles::new(&app, rect);
        assert!(now.screen[8].distance(end) < 0.05);
        let s = &app.effect.surface("silk_0").unwrap().settings;
        assert_eq!(s.keys.len(), 8);
        assert_eq!(s.keys[4].tick, 89);
        let changed = s.pose(89);
        for i in [8, 9, 10, 11] {
            assert_ne!(old.net[i], changed.net[i]);
        }
        assert_eq!(old.net[0], changed.net[0]);
        let mid = app.snapshot.clone();
        run(&ctx, &mut app, vec![]);
        let from = app.anim.markers[4];
        let to = from + Vec2::new(32., 0.);
        run(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(from), button(from, true)],
        );
        run(&ctx, &mut app, vec![Event::PointerMoved(to)]);
        run(&ctx, &mut app, vec![button(to, false)]);
        let key = &app.effect.surface("silk_0").unwrap().settings.keys[4];
        assert!(key.tick > 89 && key.tick < 98);
        assert_eq!(key.net, changed.net);
        app.history(true);
        assert_eq!(app.snapshot, mid);
        app.history(true);
        assert_eq!(app.snapshot, before);
        app.history(false);
        assert_eq!(app.snapshot, mid);
        Ok(())
    }
    #[test]
    fn surface_template_sculpt_in_transformed_coordinates_and_retime() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, crate::studio::RING)?;
        app.choose_tab(Tab::Draw);
        assert!(app.add_art(sculpt::layer(mcfx::effect::morph::Form::Wave, 40)));
        app.doc["emitters"][1]["transform"] =
            json!({"rotation_deg":{"const":[12,33,45]},"scale":{"const":[0.5,0.7,1.1]}});
        app.finish_edit();
        app.jump(17);
        app.surface_key(true);
        assert_eq!(
            app.effect.surface("surface_1").unwrap().settings.keys.len(),
            1
        );
        app.surface_key(false);
        app.surface_key(false);
        assert_eq!(
            app.effect.surface("surface_1").unwrap().settings.keys.len(),
            2
        );
        app.surface_key(true);
        let h = Handles::new(&app, app.editor.rect.unwrap());
        let p = h.points[7];
        let goal = [0.75, 1., 2.25];
        p.target.write(&mut app.doc, goal, 17);
        app.finish_edit();
        let h = Handles::new(&app, app.editor.rect.unwrap());
        for (x, y) in h.points[7].value.into_iter().zip(goal) {
            assert!((x - y).abs() < 1e-9);
        }
        app.density(true);
        assert_eq!(app.effect.surface("surface_1").unwrap().settings.count, 192);
        Ok(())
    }
    #[test]
    fn drag_stroke_and_insert_across_keyframes() -> Result<()> {
        let ctx = Context::default();
        let mut app = Studio::start(&ctx)?;
        app.load(include_bytes!("../../../examples/shade/shlift.mcfx.json"))?;
        app.seek(3);
        for _ in 0..3 {
            run(&ctx, &mut app, vec![]);
        }
        let rect = app.editor.rect.unwrap();
        let handles = Handles::new(&app, rect);
        let point = handles.screen[1];
        let before = app.snapshot.clone();
        start(&ctx, &mut app, point);
        let end = point + Vec2::new(-24., -15.);
        run(&ctx, &mut app, vec![Event::PointerMoved(end)]);
        stop(&ctx, &mut app, end);
        let moved = Handles::new(&app, rect);
        assert!(moved.screen[1].distance(end) < 0.01);
        let key = "/emitters/0/source/settings/keys";
        assert_eq!(app.doc.pointer(key).unwrap()[0]["tick"], 3);
        let s: mcfx::effect::trajectory::Settings =
            serde_json::from_value(app.doc["emitters"][0]["source"]["settings"].clone())?;
        let map = app.effect.layer_map("stroke", 3).unwrap();
        let pos = app
            .camera
            .project(rect, v(map.point(s.sections(3)[16].center)))
            .0;
        trajectory::insert(&mut app, rect, pos);
        for k in app.doc.pointer(key).unwrap().as_array().unwrap() {
            assert_eq!(k["points"].as_array().unwrap().len(), 6);
        }
        mcfx::pack::compile(&app.snapshot, "test")?;
        app.history(true);
        app.history(true);
        assert_eq!(app.snapshot, before);
        Ok(())
    }
    #[test]
    fn egui_drag_plane_undo_redo_cancel_and_export() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, ARC)?;
        let rect = app.editor.rect.unwrap();
        let handle = Handles::new(&app, rect);
        let p = handle.screen[1];
        let before = app.snapshot.clone();
        let yaw = app.camera.yaw;
        let undo = app.undo.len();
        let original = app.effect.path()[14];
        app.running = true;
        app.time = std::time::Instant::now();
        start(&ctx, &mut app, p);
        assert!(!app.running);
        for i in 1..5 {
            run(
                &ctx,
                &mut app,
                vec![Event::PointerMoved(p + Vec2::new(9., 11.) * i as f32)],
            );
        }
        let to = p + Vec2::new(52., 65.);
        stop(&ctx, &mut app, to);
        let after = app.snapshot.clone();
        let final_handles = Handles::new(&app, rect);
        assert!(final_handles.screen[1].distance(to) < 0.001);
        assert!(
            (app.camera.depth(handle.points[1].world)
                - app.camera.depth(final_handles.points[1].world))
            .abs()
                < 1e-5
        );
        assert_eq!(app.camera.yaw, yaw);
        assert_eq!(app.undo.len(), undo + 1);
        assert_ne!(app.effect.path()[14], original);
        assert_eq!(app.effect.path()[0], triple(&app.doc["motion"]["start"]));
        assert_eq!(
            mcfx::effect::Effect::parse(&after)?.frame(14)?[0].position,
            app.effect.frame(14)?[0].position
        );
        mcfx::pack::compile(&after, "arc")?;
        app.history(true);
        assert_eq!(app.tick, 14);
        assert_eq!(app.snapshot, before);
        app.history(false);
        assert_eq!(app.snapshot, after);
        start(&ctx, &mut app, to);
        run(&ctx, &mut app, vec![Event::PointerMoved(p)]);
        assert_ne!(app.snapshot, after);
        run(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        stop(&ctx, &mut app, p);
        assert_eq!(app.snapshot, after);
        assert_eq!(app.undo.len(), undo + 1);
        Ok(())
    }

    #[test]
    fn axis_drag_moves_only_one_coordinate_and_rotates_at_path_offset() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, ARC)?;
        let rect = app.editor.rect.unwrap();
        for i in 0..3 {
            let handles = Handles::new(&app, rect);
            let h = handles.points[0];
            let from = handles.arms[i][0].lerp(handles.arms[i][1], 0.55);
            let shift = app
                .camera
                .project(rect, add(h.world, scale(AXES[i], 0.5)))
                .0
                - handles.screen[0];
            start(&ctx, &mut app, from);
            stop(&ctx, &mut app, from + shift);
            let next = Handles::new(&app, rect).points[0];
            for j in 0..3 {
                assert!((next.value[j] - h.value[j] - if j == i { 0.5 } else { 0. }).abs() < 1e-5);
            }
        }
        app.motion_tab = false;
        app.selected = 1;
        let old_path = app.effect.path().to_vec();
        run(&ctx, &mut app, vec![]);
        let h = Handles::new(&app, rect);
        assert_eq!(h.points[0].world, v(old_path[14]));
        let from = h.screen[0];
        start(&ctx, &mut app, from);
        stop(&ctx, &mut app, from + Vec2::new(12., -6.));
        assert!(app.doc["emitters"][1]["transform"]["translation"]["const"].is_array());
        app.editor.tool = LayerTool::Rotate;
        for i in 0..3 {
            let h = Handles::new(&app, rect);
            if h.arms[i].is_empty() {
                continue;
            }
            let pre = h.points[0].value;
            let n = (0..80)
                .find(|&n| h.pick(h.arms[i][n]) == Some(Hit::Axis(i)))
                .unwrap();
            let (from, to) = (h.arms[i][n], h.arms[i][n + 8]);
            start(&ctx, &mut app, from);
            stop(&ctx, &mut app, to);
            let new = Handles::new(&app, rect).points[0].value;
            for j in 0..3 {
                assert!(
                    (new[j] - pre[j] - if i == j { 30. } else { 0. }).abs() < 0.002,
                    "axis {i} {pre:?} -> {new:?}"
                );
            }
        }
        assert_eq!(app.effect.path(), old_path);
        Ok(())
    }

    #[test]
    fn parent_maps_keep_handles_under_pointer_with_whole_group_and_radial_layer() -> Result<()> {
        let ctx = Context::default();
        let mut doc: Value = serde_json::from_slice(super::super::ORRERY)?;
        doc["pivot"] = json!([0.2, 0.3, -0.2]);
        doc["groups"][0]["pivot"] = json!([0.12, 0.2, 0.1]);
        doc["groups"][0]["transform"]["scale"] = json!({"const":[1.2,0.8,0.9]});
        let mut app = setup(&ctx, &serde_json::to_vec(&doc)?)?;
        app.choose_tab(super::super::Tab::Home);
        app.editor.observe = false;
        for n in [Node::Whole, Node::Group(0), Node::Layer(1)] {
            app.focus_node(n);
            app.editor.tool = LayerTool::Move;
            run(&ctx, &mut app, vec![]);
            let rect = app.editor.rect.unwrap();
            let start_pos = Handles::new(&app, rect).screen[0];
            let dest = start_pos + Vec2::new(14., -10.);
            start(&ctx, &mut app, start_pos);
            stop(&ctx, &mut app, dest);
            assert!(Handles::new(&app, rect).screen[0].distance(dest) < 0.002);
        }
        app.editor.tool = LayerTool::Shape;
        run(&ctx, &mut app, vec![]);
        let rect = app.editor.rect.unwrap();
        let p = Handles::new(&app, rect).screen[0];
        let dest = p + Vec2::new(-13., 5.);
        start(&ctx, &mut app, p);
        stop(&ctx, &mut app, dest);
        let q = app
            .effect
            .frame(14)?
            .into_iter()
            .find(|s| s.emitter == "sun_marks" && s.index == 0)
            .unwrap()
            .position;
        assert!(app.camera.project(rect, v(q)).0.distance(dest) < 0.002);
        for _ in 0..4 {
            app.history(true);
        }
        assert!(!app.dirty());
        Ok(())
    }
    #[test]
    fn local_curve_drag_matches_scaled_rotated_emission() -> Result<()> {
        let ctx = Context::default();
        for kind in ["line", "bezier"] {
            let mut doc: Value = serde_json::from_slice(ARC)?;
            let mut layer = super::super::layers::layer(kind, 80);
            layer["schedule"]["interval_ticks"] = json!(1);
            layer["transform"] = json!({"translation":{"const":[0.25,-0.6,0.1]},"rotation_deg":{"const":[19,11,35]},"scale":{"const":[0.7,0.25,-0.8]}});
            doc["emitters"] = json!([layer]);
            let mut app = setup(&ctx, &serde_json::to_vec(&doc)?)?;
            app.motion_tab = false;
            app.editor.tool = LayerTool::Shape;
            run(&ctx, &mut app, vec![]);
            let rect = app.editor.rect.unwrap();
            let h = Handles::new(&app, rect);
            let p = h.screen[0];
            let to = p + Vec2::new(26., 14.);
            start(&ctx, &mut app, p);
            stop(&ctx, &mut app, to);
            let site = app.effect.frame(14)?[0].position;
            assert!(app.camera.project(rect, v(site)).0.distance(to) < 0.002);
            assert_eq!(app.doc["motion"], doc["motion"]);
            assert_eq!(
                app.doc["emitters"][0]["transform"],
                doc["emitters"][0]["transform"]
            );
            if kind == "bezier" {
                let p = h.screen[1];
                let to = p + Vec2::new(-31., -24.);
                start(&ctx, &mut app, p);
                stop(&ctx, &mut app, to);
                assert!(Handles::new(&app, rect).screen[1].distance(to) < 0.002);
            }
            app.doc["emitters"][0]["transform"]["scale"]["const"][0] = json!(0);
            assert!(Handle::list(&app).is_empty());
        }
        Ok(())
    }
    #[test]
    fn draw_stroke_clicks_close_and_drag_first_rotated_copy() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, &super::super::new_project())?;
        app.start_sketch();
        app.seek(0);
        for _ in 0..2 {
            run(&ctx, &mut app, vec![]);
        }
        let rect = app.editor.rect.unwrap();
        let old = app.snapshot.clone();
        for pt in [[-1., 0., 0.], [0., 0., -1.], [1., 0., 0.], [-1., 0., 0.]] {
            let p = app.camera.project(rect, pt).0;
            run(
                &ctx,
                &mut app,
                vec![Event::PointerMoved(p), button(p, true)],
            );
            run(&ctx, &mut app, vec![button(p, false)]);
        }
        run(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(app.sketch.is_none(), "{}", app.message);
        assert_eq!(app.selected, 1);
        let layer = &mut app.doc["emitters"][1];
        assert_eq!(layer["source"]["settings"]["closed"]["const"], true);
        assert_eq!(
            layer["source"]["settings"]["vertices"]["const"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        layer["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":6},"phase_deg":{"const":30},"turns":{"const":1},"distance":{"const":2}}}]);
        layer["transform"] =
            json!({"rotation_deg":{"const":[5,18,0]},"scale":{"const":[0.85,1.5,0.75]}});
        let before = app.validate_edit().unwrap().unwrap();
        app.remember(before);
        run(&ctx, &mut app, vec![]);
        let rect = app.editor.rect.unwrap();
        let start_p = Handles::new(&app, rect).screen[0];
        let to = start_p + Vec2::new(28., 12.);
        start(&ctx, &mut app, start_p);
        stop(&ctx, &mut app, to);
        let p = app.effect.frame(0)?[64].position;
        assert!(app.camera.project(rect, v(p)).0.distance(to) < 0.002);
        for _ in 0..3 {
            app.history(true);
        }
        assert_eq!(app.snapshot, old);
        Ok(())
    }

    #[test]
    fn orbit_polyline_snap_and_degenerate_points() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, WISP)?;
        let rect = app.editor.rect.unwrap();
        let p = Handles::new(&app, rect).screen[0];
        start(&ctx, &mut app, p);
        let to = p + Vec2::new(-42., -33.);
        stop(&ctx, &mut app, to);
        assert!(Handles::new(&app, rect).screen[0].distance(to) < 0.001);
        app.doc["motion"] =
            json!({"kind":"polyline","points":[[-1,0,0],[1,0,0],[2,1,0]],"ping_pong":true});
        app.validate_edit().unwrap();
        let h = Handles::new(&app, rect);
        let from = h.screen[1];
        start(&ctx, &mut app, from);
        let snap = app
            .editor
            .drag
            .as_mut()
            .unwrap()
            .update(from + Vec2::new(18., 46.), true);
        for x in snap {
            assert_eq!(x * 16., (x * 16.).round());
        }
        stop(&ctx, &mut app, from + Vec2::new(64., 20.));
        assert_ne!(app.doc["motion"]["points"][1], json!([1, 0, 0]));
        let before = app.snapshot.clone();
        Target::Polyline(1).write(&mut app.doc, [-1., 0., 0.], 0);
        assert!(app.validate_edit().is_err());
        assert_eq!(app.snapshot, before);
        assert_eq!(app.doc, serde_json::from_slice::<Value>(&before)?);
        Ok(())
    }

    #[test]
    fn cross_patch_aim_follows_the_actual_release_and_can_be_cancelled() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, crate::studio::GILT)?;
        app.open_source(0);
        app.seek(105);
        run(&ctx, &mut app, vec![]);
        run(&ctx, &mut app, vec![]);
        let before = app.snapshot.clone();
        let rect = app.editor.rect.unwrap();
        let (pos, _) = app.effect.surface_handle("surface_1", 105).unwrap();
        assert_eq!(pos, app.effect.emission_region("surface_1", 105).unwrap().0);
        let p = Handles::new(&app, rect).screen[0];
        assert!(rect.contains(p));
        for cancel in [true, false] {
            start(&ctx, &mut app, p);
            let end = p + Vec2::new(27., 16.);
            run(&ctx, &mut app, vec![Event::PointerMoved(end)]);
            assert_eq!(app.doc["emitters"][0]["emission"]["direction"], "axis");
            if cancel {
                run(
                    &ctx,
                    &mut app,
                    vec![Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            stop(&ctx, &mut app, end);
            if !cancel {
                assert!(before != app.snapshot);
                app.history(true);
            }
            assert!(before == app.snapshot);
        }
        Ok(())
    }

    #[test]
    fn launch_grips_edit_the_curve_at_the_playhead_and_cancel_atomically() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, crate::studio::RISE)?;
        app.jump(66);
        run(&ctx, &mut app, vec![]);
        let rect = app.editor.rect.unwrap();
        let before = app.snapshot.clone();
        let yaw = app.camera.yaw;
        let old = app.undo.len();
        let dir = app.effect.emission_guides("halo", 66);
        assert!(!dir.is_empty());
        for (i, delta) in [Vec2::new(42., 8.), Vec2::new(-32., 0.), Vec2::new(34., 14.)]
            .into_iter()
            .enumerate()
        {
            let h = Handles::new(&app, rect);
            assert_eq!(h.points.len(), 3);
            let a = h.screen[i];
            start(&ctx, &mut app, a);
            run(&ctx, &mut app, vec![Event::PointerMoved(a + delta * 0.5)]);
            stop(&ctx, &mut app, a + delta);
            let l = &app.doc["emitters"][0];
            match i {
                0 => assert_ne!(l["emission"]["axis"], json!([0, 1, 0])),
                1 => {
                    assert!(Track::LaunchSpeed.key(l, 66).is_ok());
                    assert!(
                        Track::LaunchSpeed.value(l, 66).as_f64().unwrap() > h.points[i].value[0]
                    );
                }
                _ => assert!(l["emission"]["cone_deg"]["const"].as_f64().unwrap() > 9.),
            }
            assert_ne!(app.effect.emission_guides("halo", 66), dir);
            assert_eq!(app.undo.len(), old + 1);
            assert_eq!(app.camera.yaw, yaw);
            app.history(true);
            assert_eq!(app.snapshot, before);
        }
        let p = Handles::new(&app, rect).screen[0];
        start(&ctx, &mut app, p);
        run(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(p + Vec2::new(40., 0.))],
        );
        assert_ne!(app.snapshot, before);
        run(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        stop(&ctx, &mut app, p);
        assert_eq!(app.snapshot, before);
        assert_eq!(app.undo.len(), old);
        Ok(())
    }

    #[test]
    fn launch_region_uses_first_array_copy_and_nonuniform_parent_axes() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, crate::studio::RING)?;
        app.choose_tab(Tab::Emit);
        let before = app.snapshot.clone();
        app.emission_switch();
        assert!(app.emitter_active());
        app.history(true);
        run(&ctx, &mut app, vec![]);
        assert_eq!(app.snapshot, before);
        app.history(false);
        let l = &mut app.doc["emitters"][0];
        l["source"]["settings"]["radius"] = json!({"const":0.88});
        l["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":2},"distance":{"const":0.22},"turns":{"const":0.15},"phase_deg":{"const":25}}}]);
        l["emission"]["region"] = json!("box");
        l["group"] = json!("g");
        app.doc["groups"] = json!([{"id":"g","transform":{"rotation_deg":{"const":[15,20,5]},"scale":{"const":[1.25,0.8,1.5]}}}]);
        app.finish_edit();
        app.editor.area = true;
        run(&ctx, &mut app, vec![]);
        let rect = app.editor.rect.unwrap();
        let before = app.snapshot.clone();
        for i in 0..4 {
            let h = Handles::new(&app, rect);
            assert_eq!(h.points.len(), 4);
            let from = h.screen[i];
            let Target::Emitter(grip) = h.points[i].target else {
                panic!()
            };
            let axis = match grip.control {
                emitter::Control::Radius(a) | emitter::Control::Extent(_, a) => a,
                _ => panic!(),
            };
            let to = app
                .camera
                .project(rect, add(h.points[i].world, scale(axis, 0.375)))
                .0;
            assert!(rect.contains(from));
            start(&ctx, &mut app, from);
            stop(&ctx, &mut app, to);
            let latest = Handles::new(&app, rect);
            assert!(
                (latest.points[i].value[0] - h.points[i].value[0] - 0.375).abs() < 1e-4,
                "{i}"
            );
            assert!(latest.screen[i].distance(to) < 0.01);
            app.history(true);
            assert_eq!(app.snapshot, before);
        }
        app.emission_switch();
        assert_eq!(app.doc["emitters"][0]["emission"]["region"], "box");
        assert!(Handles::new(&app, rect).points.is_empty());
        app.emission_switch();
        assert_eq!(app.snapshot, before);
        Ok(())
    }

    #[test]
    fn field_gizmos_change_center_radius_force_axis_and_guide_with_undo() -> Result<()> {
        let ctx = Context::default();
        let mut app = setup(&ctx, crate::studio::ABYSS)?;
        app.jump(62);
        app.choose_tab(Tab::Field);
        app.dynamics.field = 1;
        run(&ctx, &mut app, vec![]);
        let rect = app.editor.rect.unwrap();
        let before = app.snapshot.clone();
        let yaw = app.camera.yaw;
        let old = app.undo.len();
        let initial = app.effect.emission_guides("spiral", 62);
        assert!(!initial.is_empty());
        for (i, delta) in [
            Vec2::new(24., -12.),
            Vec2::new(-50., -15.),
            Vec2::new(31., 0.),
            Vec2::new(49., 16.),
        ]
        .into_iter()
        .enumerate()
        {
            let h = Handles::new(&app, rect);
            assert_eq!(h.points.len(), 4);
            let p = h.screen[i];
            start(&ctx, &mut app, p);
            run(&ctx, &mut app, vec![Event::PointerMoved(p + delta * 0.55)]);
            stop(&ctx, &mut app, p + delta);
            let r = Handles::new(&app, rect);
            assert_ne!(h.points[i].value, r.points[i].value);
            if i == 0 || i == 2 {
                assert!(r.screen[i].distance(p + delta) < 0.002);
            }
            if i == 2 {
                let keys = app.doc["fields"][1]["strength"]["keyframes"]
                    .as_array()
                    .unwrap();
                assert!(keys.iter().any(|k| k["tick"] == 62));
            }
            assert_ne!(app.effect.emission_guides("spiral", 62), initial);
            assert_eq!(app.undo.len(), old + 1);
            assert_eq!(app.camera.yaw, yaw);
            app.history(true);
            assert_eq!(app.snapshot, before);
        }
        let h = Handles::new(&app, rect);
        let p = h.screen[0];
        start(&ctx, &mut app, p);
        run(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(p + Vec2::new(20., 35.))],
        );
        assert_ne!(app.snapshot, before);
        run(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        stop(&ctx, &mut app, p);
        assert_eq!(app.snapshot, before);
        app.add_field("guide", "轨迹");
        let id = app.doc["fields"][4]["id"].clone();
        assert!(
            app.doc["emitters"][0]["emission"]["fields"]
                .as_array()
                .unwrap()
                .contains(&id)
        );
        run(&ctx, &mut app, vec![]);
        let h = Handles::new(&app, rect);
        assert_eq!(h.points.len(), 6);
        let a = h.screen[3];
        let b = a + Vec2::new(20., -24.);
        start(&ctx, &mut app, a);
        stop(&ctx, &mut app, b);
        assert!(Handles::new(&app, rect).screen[3].distance(b) < 0.002);
        app.delete_field();
        assert_eq!(app.snapshot, before);
        app.history(true);
        assert_eq!(app.doc["fields"][4]["id"], id);
        Ok(())
    }
}
