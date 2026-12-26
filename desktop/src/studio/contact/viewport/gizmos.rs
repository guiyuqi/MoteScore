//! Handle drags are evaluated from their press pose. A dial in screen space
//! stays usable even when the user looks along the edge of a rotating panel.
use super::*;

const ORANGE: Color32 = Color32::from_rgb(255, 145, 69);
const VIOLET: Color32 = Color32::from_rgb(217, 149, 255);
const RADIUS: f32 = 58.;

pub(super) struct Dial {
    pub pivot: Pos2,
    center: Pos2,
    anchor: Pos2,
    scale: Pos2,
}
impl Dial {
    pub fn new(camera: Camera, rect: Rect, pose: Pose) -> Self {
        let pivot = project(camera, rect, pose.pivot);
        let center = project(camera, rect, pose.center);
        let anchor = if pivot.distance(center) < 22. {
            pivot + egui::vec2(-18., -18.)
        } else {
            pivot
        };
        Self {
            pivot,
            center,
            anchor,
            scale: pivot + egui::vec2(58., -58.),
        }
    }
    pub fn hit(&self, pos: Pos2) -> Option<Grip> {
        if pos.distance(self.anchor) < 10. {
            Some(Grip::Pivot)
        } else if pos.distance(self.scale) < 10. {
            Some(Grip::Scale)
        } else if (pos.distance(self.pivot) - RADIUS).abs() < 7. {
            Some(Grip::Rotate)
        } else {
            None
        }
    }
    pub fn paint(&self, p: &Painter, axis: Pos2, angle: f64, scale: f64) {
        let c = self.pivot;
        let v = egui::Vec2::angled(-(angle.to_radians() as f32));
        p.line_segment([self.center, c], (1.6, VIOLET));
        if axis.distance(c) > 3. {
            let dir = (axis - c).normalized();
            p.arrow(c - dir * 36., dir * 72., (1.4, VIOLET));
        }
        p.line_segment([self.anchor, c], (1.2, VIOLET));
        p.circle_filled(self.anchor, 5.5, VIOLET);
        p.circle_stroke(self.anchor, 7., (1., Color32::WHITE));
        p.circle_stroke(c, RADIUS, (1.8, ORANGE.gamma_multiply(0.9)));
        p.line_segment([c + v * (RADIUS - 9.), c + v * (RADIUS + 6.)], (2., ORANGE));
        p.circle_filled(c + v * RADIUS, 5., ORANGE);
        p.line_segment(
            [c + egui::vec2(42., -42.), self.scale],
            (1.2, Color32::WHITE),
        );
        p.rect_filled(
            Rect::from_center_size(self.scale, egui::vec2(10., 10.)),
            1.,
            Color32::WHITE,
        );
        let title = format!("{angle:.1}°  ×{scale:.2}");
        p.text(
            c + egui::vec2(0., RADIUS + 7.),
            egui::Align2::CENTER_TOP,
            title,
            egui::FontId::proportional(13.),
            Color32::WHITE,
        );
    }
}

pub(super) fn corner(s: &Surface) -> Option<V> {
    match s.shape {
        Shape::Panel => Some(panel_corner(s, [0.; 3])),
        Shape::Plane if s.design.is_some() => Some(panel_corner(s, [0.; 3])),
        Shape::Curve if s.design.is_some() => Some([
            s.half[0],
            -(s.half[0].powi(2) + s.half[2].powi(2)) / s.radius,
            s.half[2],
        ]),
        Shape::Cylinder => Some([s.radius, s.half[1], 0.]),
        _ => None,
    }
}
pub(super) fn pick(
    camera: Camera,
    rect: Rect,
    pos: Pos2,
    pose: Pose,
    s: &Surface,
    motion: bool,
) -> Option<Grip> {
    if pos.distance(project(camera, rect, pose.center)) < 10. {
        return Some(Grip::Center);
    }
    if s.shape != Shape::Terrain
        && pos.distance(project(camera, rect, pose.point(tip(s, [0.; 3])))) < 10.
    {
        return Some(Grip::Tip);
    }
    if let Some(at) = corner(s)
        && pos.distance(project(camera, rect, pose.point(at))) < 10.
    {
        return Some(Grip::PanelCorner);
    }
    if motion {
        Dial::new(camera, rect, pose).hit(pos)
    } else {
        None
    }
}

impl Drag {
    pub(super) fn update(&mut self, camera: Camera, r: Rect, pos: Pos2, snap: bool) {
        let s = &mut self.next;
        s.clone_from(&self.original);
        let pose = self.pose;
        let round = |x: f64| (x * 10000.).round() / 10000.;
        let grid = |x: f64| {
            if snap {
                (x * 10.).round() / 10.
            } else {
                round(x)
            }
        };
        let shift = |x: f64| grid(x).clamp(-10000., 10000.);
        let size = |x: f64| grid(x).clamp(0.001, 10000.);
        let origin = match self.handle {
            Grip::Center => pose.center,
            Grip::Tip => pose.point(tip(s, [0.; 3])),
            Grip::PanelCorner => pose.point(corner(s).unwrap()),
            _ => pose.pivot,
        };
        let k = camera.project(r, origin.map(|x| x as f32)).1;
        let movement = camera.plane((pos - self.start) / k).map(f64::from);
        let delta = mul(pose.inverse_direction(movement), 1. / pose.scale);
        let base = self.base.inverse_direction(movement);
        if self.handle == Grip::Rotate {
            let center = project(camera, r, pose.pivot);
            let a = self.last - center;
            let b = pos - center;
            if a.length() > 3. && b.length() > 3. {
                self.angle += (a.y * b.x - a.x * b.y).atan2(a.dot(b)).to_degrees() as f64;
            }
            self.last = pos;
        }
        if pos.distance(self.start) < 1. && self.angle.abs() < 2. {
            return;
        }
        match self.handle {
            Grip::PanelCorner => {
                if s.shape == Shape::Cylinder {
                    s.radius = size(s.radius + delta[0]);
                    s.half[1] = size(s.half[1] + delta[1]);
                } else {
                    let (x, z) = if s.shape == Shape::Curve {
                        ([1., 0., 0.], [0., 0., 1.])
                    } else {
                        axes(s)
                    };
                    for (i, axis) in [(0, x), (2, z)] {
                        let change: f64 = axis.into_iter().zip(delta).map(|(a, b)| a * b).sum();
                        s.half[i] = size(s.half[i] + change);
                    }
                }
            }
            Grip::Tip => {
                let v = add(tip(s, [0.; 3]), delta);
                match s.shape {
                    Shape::Plane | Shape::Panel => {
                        if norm(v) > 1e-5 {
                            s.normal = unit(v).map(shift);
                        }
                    }
                    Shape::Box => s.half = v.map(|x| size(x.abs())),
                    _ => s.radius = size(norm(v)),
                }
            }
            Grip::Center if !self.motion => s.center = add(s.center, base).map(shift),
            handle => {
                let Some(d) = &mut s.design else {
                    return;
                };
                let mut key = d.at(self.tick.into());
                match handle {
                    Grip::Center => key.offset = add(key.offset, movement).map(shift),
                    Grip::Pivot => {
                        d.pivot = add(d.pivot, base).map(shift);
                        return;
                    }
                    Grip::Rotate => {
                        let value = key.angle + self.angle;
                        key.angle = if snap {
                            (value / 5.).round() * 5.
                        } else {
                            round(value)
                        }
                        .clamp(-36000., 36000.);
                    }
                    Grip::Scale => {
                        let c = project(camera, r, pose.pivot);
                        key.scale = grid(
                            key.scale * f64::from(pos.distance(c) / self.start.distance(c).max(1.)),
                        )
                        .clamp(0.05, 20.);
                    }
                    _ => unreachable!(),
                }
                design::put(d, key);
            }
        }
    }
}
