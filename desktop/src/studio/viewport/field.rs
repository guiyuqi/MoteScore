//! Instance-space force controls. A field stays independent of the transforms
//! of each layer using it. Handles use the camera frozen at mouse-down.
use super::*;
use crate::studio::dynamics::{fields, put, sample};
use egui::{Shape, vec2};

#[derive(Clone, Copy)]
pub(super) enum Control {
    Center,
    Radius,
    Power,
    Axis,
    Point(usize),
}
#[derive(Clone, Copy)]
pub(super) struct Grip {
    index: usize,
    origin: V,
    control: Control,
}
const SIZE_DIR: Vec2 = vec2(0.96, 0.28);
fn power_pixels(v: f32) -> f32 {
    v.signum() * (v.abs() * 100.).ln_1p() * 38.
}
impl Grip {
    pub fn track(self) -> Option<usize> {
        match self.control {
            Control::Power => Some(0),
            Control::Center => Some(1),
            Control::Radius => Some(2),
            Control::Axis | Control::Point(_) => None,
        }
    }
    pub fn label(self) -> String {
        match self.control {
            Control::Center => "力场中心".into(),
            Control::Radius => "范围".into(),
            Control::Power => "强度".into(),
            Control::Axis => "方向轴".into(),
            Control::Point(j) => format!("引导点 {}", j + 1),
        }
    }
    pub fn write(self, doc: &mut Value, value: Triple, t: u32) {
        let f = &mut doc["fields"][self.index];
        match self.control {
            Control::Center => put(&mut f["center"], t, json!(value), false),
            Control::Radius => put(&mut f["radius"], t, json!(value[0]), false),
            Control::Power => put(&mut f["strength"], t, json!(value[0]), false),
            Control::Axis => f["axis"] = json!(value),
            Control::Point(i) => f["points"][i] = json!(value),
        }
    }
    pub fn update(self, drag: &Drag, d: Vec2, snap: bool) -> Option<Triple> {
        let h = drag.handle;
        let round = |v: f32, k: f32| if snap { (v / k).round() * k } else { v };
        let k = drag.camera.project(drag.rect, h.world).1;
        let old = h.value[0] as f32;
        let x = match self.control {
            Control::Center | Control::Point(_) => return None,
            Control::Radius => round(old + d.dot(SIZE_DIR) / k, 0.0625).clamp(0.01, 1e6),
            Control::Power => {
                let v = power_pixels(old) + d.x;
                round(v.signum() * (v.abs() / 38.).exp_m1() / 100., 0.001).clamp(-10., 10.)
            }
            Control::Axis => {
                let u = add(
                    add(h.world, scale(self.origin, -1.)),
                    drag.camera.plane(d / k),
                );
                let len = u.iter().map(|v| v * v).sum::<f32>().sqrt();
                if len < 1e-6 {
                    return Some(h.value);
                }
                let mut a = scale(u, 1. / len);
                if snap {
                    let yaw = round(a[2].atan2(a[0]), TAU / 24.);
                    let pitch = round(a[1].clamp(-1., 1.).asin(), TAU / 24.);
                    a = [
                        pitch.cos() * yaw.cos(),
                        pitch.sin(),
                        pitch.cos() * yaw.sin(),
                    ];
                }
                return Some(a.map(f64::from));
            }
        };
        Some([f64::from(x), 0., 0.])
    }
}
pub(super) fn handles(app: &Studio, rect: Rect) -> Vec<Handle> {
    let mut out = vec![];
    if app.editor.observe {
        return out;
    }
    let index = app.dynamics.field;
    let Some(f) = fields(&app.doc).get(index) else {
        return out;
    };
    let center = triple(&sample(&f["center"], app.tick));
    let o = v(center);
    let camera = app.camera;
    let k = camera.project(rect, o).1;
    let mut push = |control, world, value| {
        out.push(Handle {
            target: Target::Field(Grip {
                index,
                origin: o,
                control,
            }),
            world,
            value,
        })
    };
    push(Control::Center, o, center);
    let radius = sample(&f["radius"], app.tick).as_f64().unwrap();
    let power = sample(&f["strength"], app.tick).as_f64().unwrap();
    push(
        Control::Radius,
        add(o, camera.plane(SIZE_DIR * (radius as f32 + 13. / k))),
        [radius, 0., 0.],
    );
    push(
        Control::Power,
        add(o, camera.plane(vec2(power_pixels(power as f32), 98.) / k)),
        [power, 0., 0.],
    );
    if f["kind"] == "wind" || f["kind"] == "vortex" {
        let axis = triple(&f["axis"]);
        let len = axis.iter().map(|x| x * x).sum::<f64>().sqrt() as f32;
        push(
            Control::Axis,
            add(o, scale(v(axis), 134. / (k * len))),
            axis,
        );
    }
    if f["kind"] == "guide" {
        for (j, pt) in f["points"].as_array().unwrap().iter().enumerate() {
            let p = triple(pt);
            push(Control::Point(j), add(o, v(p)), p);
        }
    }
    out
}

pub(super) fn guides(app: &Studio, painter: &Painter, rect: Rect) {
    if !app.dynamics.guides {
        return;
    }
    let id = app.doc["emitters"][app.selected]["id"].as_str().unwrap();
    let project = |p| app.camera.project(rect, p).0;
    for (lifetime, path) in app.effect.trail_guides(id, app.tick) {
        if path.is_empty() {
            continue;
        }
        let points: Vec<_> = path.iter().map(|&p| project(v(p))).collect();
        painter.circle_stroke(points[0], 3., (1.3, GOLD));
        let at = ((lifetime - 1) * app.dynamics.age + 50) / 100;
        if app.tab == Tab::Life
            && app.life_active()
            && let Some(pos) = points.get(at as usize)
        {
            painter.circle(*pos, 5., GOLD, (1.5, Color32::WHITE));
        }
        if points.len() >= 2 {
            painter.add(Shape::line(points, (1.35, GOLD.gamma_multiply(0.86))));
        }
    }
}
pub(super) fn paint(app: &Studio, painter: &Painter, rect: Rect, h: &Handles) {
    if app.editor.observe {
        return;
    }
    let Some(first) = h.points.first() else {
        return;
    };
    let f = &app.doc["fields"][app.dynamics.field];
    let project = |p| app.camera.project(rect, p).0;
    let o = first.world;
    let origin = project(o);
    let radius = h.points[1].value[0] as f32;
    let strength = h.points[2].value[0] as f32;
    let tint = if f["enabled"] == true {
        Color32::from_rgb(99, 204, 247)
    } else {
        Color32::GRAY
    };
    let ring = |c: V, r: f32, a: V, b: V, opacity: f32| {
        painter.add(Shape::line(
            (0..=96)
                .map(|i| {
                    let (sin, cos) = (TAU * i as f32 / 96.).sin_cos();
                    project(add(c, add(scale(a, r * sin), scale(b, r * cos))))
                })
                .collect(),
            (1.25, tint.gamma_multiply(opacity)),
        ));
    };
    let id = f["id"].as_str().unwrap();
    let guide = f["kind"] == "guide";
    if guide {
        for pair in h.screen[3..].windows(2) {
            painter.arrow(pair[0], pair[1] - pair[0], (2., GOLD));
        }
        for h in &h.points[3..] {
            ring(
                h.world,
                radius,
                app.camera.plane(vec2(1., 0.)),
                app.camera.plane(vec2(0., 1.)),
                0.32,
            );
        }
    } else {
        for i in 0..3 {
            ring(
                o,
                radius,
                AXES[i],
                AXES[(i + 1) % 3],
                if i == 2 { 0.72 } else { 0.36 },
            );
        }
    }
    if app.dynamics.vectors && strength != 0. {
        for i in 0..24 {
            let (sin, cos) = (TAU * i as f32 / 24.).sin_cos();
            let pos = if guide {
                let world = h.points[3 + i % (h.points.len() - 3)].world;
                add(world, scale([sin, cos, 0.], radius * 0.48))
            } else {
                add(
                    o,
                    scale(
                        [sin, 0., cos],
                        radius * if i % 2 == 0 { 0.46 } else { 0.78 },
                    ),
                )
            };
            if let Some(force) = app.effect.field_force(id, app.tick, pos.map(f64::from)) {
                let dir = app.camera.view(v(force)).0;
                if dir.length() > 1e-8 {
                    let len = (23. * dir.length() / strength.abs()).clamp(7., 26.);
                    painter.arrow(project(pos), dir.normalized() * len, (1.45, tint));
                }
            }
        }
    }
    painter.line_segment([origin, h.screen[1]], (1.5, tint));
    let bar = origin + vec2(0., 98.);
    painter.line_segment(
        [bar - vec2(74., 0.), bar + vec2(74., 0.)],
        (3., Color32::from_black_alpha(190)),
    );
    painter.line_segment([bar, h.screen[2]], (2., GOLD));
    painter.vline(bar.x, bar.y - 5. ..=bar.y + 5., (1., DIM));
    if !guide && h.screen.len() == 4 {
        painter.arrow(origin, h.screen[3] - origin, (2.3, MINT));
    }
    guides(app, painter, rect);
}
