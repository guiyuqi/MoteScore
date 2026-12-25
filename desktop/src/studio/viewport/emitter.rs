//! Camera-scaled launch controls share picking, capture, commit and undo with
//! the path editor. Only region dimensions inherit the source's scale.
use super::*;
use egui::{Align2, FontId, Shape, vec2};

#[derive(Clone, Copy)]
pub(super) enum Control {
    Aim(LayerMap),
    Speed,
    Cone { axis: V, side: V },
    Extent(usize, V),
    Radius(V),
}
#[derive(Clone, Copy)]
pub(super) struct Grip {
    layer: usize,
    base: V,
    pub control: Control,
}
fn unit(x: V) -> V {
    scale(
        x,
        1. / x.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9),
    )
}
fn normal(a: V, b: V) -> V {
    unit(std::array::from_fn(|i| {
        a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3]
    }))
}
fn speed_len(speed: f32) -> f32 {
    36. + 48. * (speed * 10.).ln_1p()
}
fn cone_point(center: V, axis: V, side: V, angle: f32) -> V {
    let (s, c) = angle.to_radians().sin_cos();
    add(center, add(scale(axis, c), scale(side, s)))
}
impl Grip {
    pub fn label(self) -> String {
        match self.control {
            Control::Aim(_) => "方向轴",
            Control::Speed => "初速度",
            Control::Cone { .. } => "锥半角",
            Control::Radius(_) => "图案半径",
            Control::Extent(i, _) => ["半宽", "高度", "半深"][i],
        }
        .into()
    }
    pub fn write(self, doc: &mut Value, value: Triple, t: u32) {
        let l = &mut doc["emitters"][self.layer];
        match self.control {
            Control::Aim(_) => {
                if l["emission"]["surface"].is_object() {
                    l["emission"]["direction"] = json!("axis");
                    l["emission"]["surface"]["flip"] = json!(false);
                }
                l["emission"]["axis"] = json!(value);
            }
            Control::Speed => Track::LaunchSpeed.put(l, t, json!(value[0]), false),
            Control::Cone { .. } => Track::Cone.put(l, t, json!(value[0]), false),
            Control::Radius(_) => Track::Radius.put(l, t, json!(value[0]), false),
            Control::Extent(i, _) => l["emission"]["extent"][i] = json!(value[0]),
        }
    }
    pub fn update(self, drag: &Drag, delta: Vec2, snap: bool) -> Triple {
        let camera = drag.camera;
        let screen = |p| camera.project(drag.rect, p);
        let h = drag.handle;
        if delta.length_sq() < 0.01 {
            return h.value;
        }
        let quantize = |v: f32, step: f32| if snap { (v / step).round() * step } else { v };
        let initial = h.value[0] as f32;
        let v = match self.control {
            Control::Aim(orient) => {
                let world = add(
                    add(h.world, scale(self.base, -1.)),
                    camera.plane(delta / screen(h.world).1),
                );
                if world.iter().all(|x| x.abs() < 1e-6) {
                    return h.value;
                }
                let mut axis = unit(world);
                if snap {
                    let yaw = quantize(axis[2].atan2(axis[0]), TAU / 24.);
                    let pitch = quantize(axis[1].clamp(-1., 1.).asin(), TAU / 24.);
                    axis = [
                        yaw.cos() * pitch.cos(),
                        pitch.sin(),
                        yaw.sin() * pitch.cos(),
                    ];
                }
                return orient.local_vector(axis.map(f64::from)).unwrap_or(h.value);
            }
            Control::Speed => {
                let len = speed_len(initial) - delta.x;
                quantize(((len - 36.) / 48.).exp_m1() / 10., 0.01).clamp(0., 100.)
            }
            Control::Cone { axis, side } => {
                // Project the handle's actual meridian. A screen angle alone
                // would disagree with the cone when looking down its axis.
                let mouse = screen(h.world).0 + delta;
                let dist = |a| {
                    screen(cone_point(self.base, axis, side, a))
                        .0
                        .distance_sq(mouse)
                };
                let angle = (0..=720)
                    .map(|i| i as f32 / 4.)
                    .min_by(|&a, &b| dist(a).total_cmp(&dist(b)))
                    .unwrap();
                quantize(angle, 5.).clamp(0., 180.)
            }
            Control::Radius(a) | Control::Extent(_, a) => {
                let (dir, q) = direction(camera, drag.rect, h.world, a);
                let t = delta.dot(dir) / dir.length_sq().max(1e-6);
                let lo = if matches!(self.control, Control::Radius(_)) {
                    0.000001
                } else {
                    0.
                };
                quantize(initial + t / (1. + q * t).max(0.1), 1. / 16.).clamp(lo, 1e6)
            }
        };
        [v as f64, 0., 0.]
    }
}

pub(super) fn handles(app: &Studio, rect: Rect) -> Vec<Handle> {
    let mut out = vec![];
    if app.editor.observe || !app.emitter_active() {
        return out;
    }
    let layer = app.selected;
    let l = &app.doc["emitters"][layer];
    let id = l["id"].as_str().unwrap();
    let p = &l["emission"];
    let t = app.tick;
    let camera = app.camera;
    let Some((map, orientation)) = app.effect.emission_maps(id, t) else {
        return out;
    };
    let sample = app.effect.surface_handle(id, t);
    let center = v(sample.map_or_else(|| map.point([0.; 3]), |s| s.0));
    let mut push = |control, base, world, value| {
        out.push(Handle {
            target: Target::Emitter(Grip {
                control,
                base,
                layer,
            }),
            value,
            world,
        })
    };
    if app.editor.area {
        let mut extent_handle = |which: Option<usize>, origin: V, a: V, value: f64| {
            let k = direction(camera, rect, origin, a).0.length();
            if k < 0.05 {
                return;
            }
            let control = match which {
                Some(i) => Control::Extent(i, a),
                None => Control::Radius(a),
            };
            let bias = if which.is_some() { 13. / k } else { 0. };
            push(
                control,
                origin,
                add(origin, scale(a, value as f32 + bias)),
                [value, 0., 0.],
            );
        };
        if let Some(radius) = app.effect.radius_at(id, t) {
            extent_handle(None, center, v(map.vector([-1., 0., 0.])), radius);
        }
        if p["region"] != "point"
            && let Some((base, axes)) = app.effect.emission_region(id, t)
        {
            for (i, a) in axes.into_iter().enumerate() {
                extent_handle(Some(i), v(base), v(a), p["extent"][i].as_f64().unwrap());
            }
        }
    } else {
        let k = camera.project(rect, center).1;
        let dir = unit(v(
            sample.map_or_else(|| orientation.vector(triple(&p["axis"])), |s| s.1)
        ));
        let projected = camera.view(dir).0;
        let perp = if projected.length() > 0.02 {
            vec2(-projected.y, projected.x).normalized()
        } else {
            vec2(1., 0.)
        };
        let side = camera.plane(if perp.x < 0. { -perp } else { perp });
        let cone = Track::Cone.value(l, t).as_f64().unwrap();
        let speed = Track::LaunchSpeed.value(l, t).as_f64().unwrap();
        let axis = scale(dir, 80. / k);
        let side = scale(side, 80. / k);
        push(
            Control::Aim(orientation),
            center,
            add(center, scale(dir, 121. / k)),
            triple(&p["axis"]),
        );
        let start = add(center, camera.plane(vec2(0., 27.) / k));
        let tip = add(start, camera.plane(vec2(-speed_len(speed as f32), 0.) / k));
        push(Control::Speed, start, tip, [speed, 0., 0.]);
        push(
            Control::Cone { axis, side },
            center,
            cone_point(center, axis, side, cone as f32),
            [cone, 0., 0.],
        );
    }
    out
}

fn region(app: &Studio, rect: Rect, painter: &Painter) {
    let l = &app.doc["emitters"][app.selected];
    let id = l["id"].as_str().unwrap();
    let p = &l["emission"];
    let Some((base, axes)) = app.effect.emission_region(id, app.tick) else {
        return;
    };
    let project = |point| app.camera.project(rect, point).0;
    let o = v(base);
    let [x, y, z] =
        std::array::from_fn(|i| scale(v(axes[i]), p["extent"][i].as_f64().unwrap() as f32));
    let edge = (1.4, Color32::from_rgb(92, 199, 211));
    let line = |a, b| {
        painter.line_segment([project(a), project(b)], edge);
    };
    let circle = |center, a, b| {
        painter.add(Shape::line(
            (0..=64)
                .map(|i| {
                    let (s, c) = (TAU * i as f32 / 64.).sin_cos();
                    project(add(center, add(scale(a, c), scale(b, s))))
                })
                .collect(),
            edge,
        ));
    };
    match p["region"].as_str() {
        Some("box") => {
            for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
                for s in [-1., 1.] {
                    for t in [-1., 1.] {
                        let q = add(o, add(scale(a, s), scale(b, t)));
                        line(add(q, c), add(q, scale(c, -1.)));
                    }
                }
            }
        }
        Some("ellipsoid") => {
            circle(o, x, y);
            circle(o, x, z);
            circle(o, y, z);
        }
        Some("cone") => {
            let top = add(o, y);
            circle(top, x, z);
            for r in [x, z] {
                for sign in [-1., 1.] {
                    line(o, add(top, scale(r, sign)));
                }
            }
        }
        _ => {}
    }
}
pub(super) fn paint(
    app: &Studio,
    painter: &Painter,
    rect: Rect,
    handles: &Handles,
    hot: Option<Hit>,
) {
    if app.editor.observe || !app.emitter_active() {
        return;
    }
    let project = |point| app.camera.project(rect, point).0;
    let l = &app.doc["emitters"][app.selected];
    let id = l["id"].as_str().unwrap();
    if app.editor.area {
        region(app, rect, painter);
    } else {
        for (native, guide) in app.effect.emission_guides(id, app.tick) {
            let pts: Vec<_> = guide.into_iter().map(|p| project(v(p))).collect();
            if let Some(&first) = pts.first() {
                let col = if native {
                    Color32::from_rgb(167, 213, 252)
                } else {
                    GOLD
                };
                painter.circle_stroke(first, 3., (1.4, col));
                if pts.len() > 1 {
                    painter.add(Shape::line(pts, (1.2, col.gamma_multiply(0.85))));
                }
            }
        }
    }
    for (i, h) in handles.points.iter().enumerate() {
        let Target::Emitter(grip) = h.target else {
            continue;
        };
        let from = project(grip.base);
        let to = project(h.world);
        let over = hot == Some(Hit::Point(i));
        let (color, text) = match grip.control {
            Control::Aim(_) => (
                MINT,
                if l["emission"]["surface"].is_object() {
                    "拖动定向".into()
                } else if l["emission"]["direction"] == "axis" {
                    "方向".into()
                } else {
                    "参考轴".into()
                },
            ),
            Control::Speed => (GOLD, format!("速度 {:.2}", h.value[0])),
            Control::Cone { axis, side } => {
                let angle = h.value[0] as f32;
                let rim = normal(axis, side);
                let (s, c) = angle.to_radians().sin_cos();
                let center = add(grip.base, scale(axis, c));
                let point = |a: f32| {
                    let (u, v) = a.sin_cos();
                    project(add(
                        center,
                        add(
                            scale(side, s * v),
                            scale(rim, s * u * side.iter().map(|a| a * a).sum::<f32>().sqrt()),
                        ),
                    ))
                };
                let col = Color32::from_rgb(137, 173, 255);
                painter.add(Shape::line(
                    (0..=48).map(|k| point(TAU * k as f32 / 48.)).collect(),
                    (1.6, col),
                ));
                for k in 1..4 {
                    painter.line_segment(
                        [from, point(TAU * k as f32 / 4.)],
                        (1., col.gamma_multiply(0.7)),
                    );
                }
                (col, format!("锥半角 {angle:.1}°"))
            }
            Control::Radius(_) => (GOLD, format!("半径 {:.2}", h.value[0])),
            Control::Extent(j, _) => (
                COLORS[j],
                format!("{} {:.2}", ["X", "Y", "Z"][j], h.value[0]),
            ),
        };
        let color = if over { Color32::WHITE } else { color };
        painter.line_segment([from, to], (4., Color32::from_black_alpha(185)));
        if matches!(grip.control, Control::Aim(_)) {
            painter.arrow(from, to - from, (2.6, color));
        } else {
            painter.line_segment([from, to], (1.8, color));
        }
        painter.circle(
            to,
            if over { 8.5 } else { 6.5 },
            super::super::INK,
            (2., color),
        );
        painter.circle_filled(to, 2.5, color);
        let label = if matches!(grip.control, Control::Speed | Control::Radius(_)) {
            to + vec2(-13., 11.)
        } else {
            to + vec2(13., -10.)
        };
        let align = if label.x < to.x {
            Align2::RIGHT_TOP
        } else {
            Align2::LEFT_BOTTOM
        };
        let galley = painter.layout_no_wrap(text, FontId::proportional(13.), color);
        let r = align.anchor_size(label, galley.size());
        painter.rect_filled(
            r.expand2(vec2(5., 3.)),
            4,
            Color32::from_rgba_unmultiplied(7, 16, 29, 220),
        );
        painter.galley(r.min, galley, color);
    }
}
