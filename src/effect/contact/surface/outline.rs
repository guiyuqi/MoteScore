use super::*;
use crate::effect::contact::geometry::basis;
use std::f64::consts::{PI, TAU};
#[derive(Debug, Clone, Copy)]
pub struct Mark {
    pub position: Vec3,
    pub color: Vec3,
    pub size: f64,
    pub corner: bool,
}

impl Surface {
    /// World coordinates at the evaluated pose, independent of point admission.
    pub fn outline(&self, pose: Pose, t: u32) -> Vec<Mark> {
        let Some(d) = &self.design else { return vec![] };
        if d.mode == Mode::Hidden || self.shape == Shape::Terrain {
            return vec![];
        }
        let mut points = vec![];
        let n = d.divisions.clamp(1, 128);
        let mut put = |at: Vec3, color: Vec3, weight: f64, corner: bool, u: f64| {
            let glow = if d.glow > 0 {
                let x = (u - t as f64 / d.glow as f64).rem_euclid(1.);
                (1. - x.min(1. - x) * 6.).max(0.).powi(2)
            } else {
                0.
            };
            points.push(Mark {
                position: pose.point(at),
                color: lerp(color, d.accent, glow),
                size: (d.size * weight * (1. + glow * 0.42)).clamp(0.01, 4.),
                corner,
            });
        };
        let f = |i: u32| i as f64 / n as f64;
        let v = |i: u32| 2. * f(i) - 1.;
        match self.shape {
            Shape::Plane | Shape::Panel | Shape::Curve => {
                let (x, z) = if self.shape == Shape::Curve {
                    (XYZ[0], XYZ[2])
                } else {
                    basis(unit(self.normal))
                };
                let at = |u: f64, w: f64| {
                    let mut p = add(mul(x, u * self.half[0]), mul(z, w * self.half[2]));
                    if self.shape == Shape::Curve {
                        p[1] = -dot(p, p) / self.radius
                    }
                    p
                };
                if d.mode == Mode::Rails {
                    for sign in [-1., 1.] {
                        for j in 0..=n {
                            let (color, size) = if j == n {
                                (d.accent, 0.71 / 0.52)
                            } else if sign > 0. {
                                (d.color, 1.)
                            } else {
                                (d.back, 0.46 / 0.52)
                            };
                            put(at(v(j), sign), color, size, j == 0 || j == n, f(j))
                        }
                    }
                } else {
                    for j in 0..n {
                        for (k, (u, w)) in [(v(j), -1.), (1., v(j)), (-v(j), 1.), (-1., -v(j))]
                            .into_iter()
                            .enumerate()
                        {
                            put(
                                at(u, w),
                                if j == 0 {
                                    d.accent
                                } else if k < 2 {
                                    d.color
                                } else {
                                    d.back
                                },
                                if j == 0 { 1.3 } else { 1. },
                                j == 0,
                                (k as f64 + f(j)) / 4.,
                            )
                        }
                    }
                    if matches!(d.mode, Mode::Fill | Mode::Grid) {
                        for j in 1..n {
                            for k in 1..n {
                                let step = (n / 3).max(1);
                                if d.mode == Mode::Grid
                                    && !k.is_multiple_of(step)
                                    && !j.is_multiple_of(step)
                                {
                                    continue;
                                }
                                put(
                                    at(v(j), v(k)),
                                    lerp(d.back, d.color, f(j)),
                                    0.78,
                                    false,
                                    f(j),
                                );
                            }
                        }
                    }
                }
            }
            Shape::Box => {
                for a in [-1., 1.] {
                    for b in [-1., 1.] {
                        for c in [-1., 1.] {
                            let p = [a * self.half[0], b * self.half[1], c * self.half[2]];
                            put(p, d.accent, 1.3, true, (a + 1.) * 0.5)
                        }
                    }
                }
                for axis in 0..3 {
                    let other = (axis + 1) % 3;
                    let last = (axis + 2) % 3;
                    for side in [-1., 1.] {
                        for j in 1..n {
                            for k in 0..=n {
                                if k != 0
                                    && k != n
                                    && !(matches!(d.mode, Mode::Fill | Mode::Grid)
                                        && (d.mode == Mode::Fill
                                            || k.is_multiple_of((n / 3).max(1))))
                                {
                                    continue;
                                }
                                let mut p = [0.; 3];
                                p[axis] = v(j) * self.half[axis];
                                p[other] = side * self.half[other];
                                p[last] = v(k) * self.half[last];
                                put(
                                    p,
                                    if side > 0. { d.color } else { d.back },
                                    if k == 0 || k == n { 1. } else { 0.72 },
                                    false,
                                    f(j),
                                )
                            }
                        }
                    }
                }
            }
            Shape::Sphere | Shape::Cylinder => {
                let sphere = self.shape == Shape::Sphere;
                let h = if sphere { self.radius } else { self.half[1] };
                let bands = n.max(2);
                for k in 0..=bands {
                    let end = k == 0 || k == bands;
                    let a = k as f64 / bands as f64;
                    let (r, y) = if sphere {
                        (libm::sin(PI * a), -libm::cos(PI * a))
                    } else {
                        (1., 2. * a - 1.)
                    };
                    for i in 0..4 * n {
                        let cardinal = i.is_multiple_of(n);
                        if sphere && end && i != 0 {
                            continue;
                        }
                        let rim = if sphere { k == bands / 2 } else { end };
                        if !rim
                            && !cardinal
                            && (d.mode == Mode::Rails
                                || d.mode == Mode::Outline
                                || (d.mode == Mode::Grid && !k.is_multiple_of((n / 3).max(1))))
                        {
                            continue;
                        }
                        let u = f(i) * 0.25;
                        let (s, c) = libm::sincos(TAU * u);
                        let key = cardinal && (end || rim);
                        put(
                            [r * c * self.radius, y * h, r * s * self.radius],
                            if key {
                                d.accent
                            } else {
                                lerp(d.back, d.color, a)
                            },
                            if key { 1.3 } else { 1. },
                            key,
                            u,
                        );
                    }
                }
            }
            Shape::Terrain => (),
        }
        points
    }
}
