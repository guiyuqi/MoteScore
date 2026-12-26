//! Swept contacts in coordinates relative to the translating surface.
//! The input is the solved material motion at consecutive game ticks.
use super::*;
use std::ops::RangeInclusive;

pub(super) fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
pub(super) fn mul(a: Vec3, k: f64) -> Vec3 {
    a.map(|x| x * k)
}
pub(super) fn unit(a: Vec3) -> Vec3 {
    let n = norm(a);
    if n > 1e-12 {
        mul(a, 1. / n)
    } else {
        [0., 1., 0.]
    }
}
pub(super) fn basis(n: Vec3) -> (Vec3, Vec3) {
    let x = unit(cross(
        n,
        if n[2].abs() > 0.95 {
            [1., 0., 0.]
        } else {
            [0., 0., 1.]
        },
    ));
    (x, cross(x, n))
}
const FULL: RangeInclusive<f64> = f64::NEG_INFINITY..=f64::INFINITY;
fn slab(p: f64, v: f64, lo: f64, hi: f64) -> Option<RangeInclusive<f64>> {
    if v.abs() < 1e-12 {
        return (lo <= p && p <= hi).then_some(FULL);
    }
    let (l, r) = ((lo - p) / v, (hi - p) / v);
    Some(l.min(r)..=l.max(r))
}
fn clip(a: &RangeInclusive<f64>, b: RangeInclusive<f64>) -> Option<RangeInclusive<f64>> {
    let x = a.start().max(*b.start())..=a.end().min(*b.end());
    (!x.is_empty()).then_some(x)
}
fn quadratic(a: f64, b: f64, c: f64) -> Option<RangeInclusive<f64>> {
    if a < 1e-18 {
        return slab(c, b, f64::NEG_INFINITY, 0.);
    }
    let det = b * b - 4. * a * c;
    if det < 0. {
        return None;
    }
    let q = -0.5 * (b + libm::sqrt(det).copysign(b));
    if q == 0. {
        return Some(0.0..=0.);
    }
    let (x, y) = (q / a, c / q);
    Some(x.min(y)..=x.max(y))
}
fn cuboid(p: Vec3, v: Vec3, lo: Vec3, hi: Vec3) -> Option<RangeInclusive<f64>> {
    (0..3).try_fold(FULL, |t, i| clip(&t, slab(p[i], v[i], lo[i], hi[i])?))
}
fn box_normal(p: Vec3, lo: Vec3, hi: Vec3) -> (f64, Vec3) {
    let mut nearest = f64::NEG_INFINITY;
    let mut n = [0.; 3];
    for i in 0..3 {
        for (d, s) in [(lo[i] - p[i], -1.), (p[i] - hi[i], 1.)] {
            if d > nearest {
                nearest = d;
                n = [0.; 3];
                n[i] = s;
            }
        }
    }
    (nearest, n)
}

impl Surface {
    pub(super) fn in_panel(&self, at: Vec3) -> bool {
        let (x, z) = basis(unit(self.normal));
        dot(at, x).abs() <= self.half[0] + 1e-9 && dot(at, z).abs() <= self.half[2] + 1e-9
    }
    // Signed distance or implicit boundary value and outward unit normal.
    pub fn distance(&self, p: Vec3) -> (f64, Vec3) {
        match self.shape {
            Shape::Plane | Shape::Panel => {
                let n = unit(self.normal);
                (dot(p, n), n)
            }
            Shape::Sphere => (norm(p) - self.radius, unit(p)),
            Shape::Box => box_normal(p, mul(self.half, -1.), self.half),
            Shape::Cylinder => {
                let radial = [p[0], 0., p[2]];
                let (side, cap) = (norm(radial) - self.radius, p[1].abs() - self.half[1]);
                if cap >= side {
                    (cap, [0., p[1].signum(), 0.])
                } else {
                    (side, unit(radial))
                }
            }
            Shape::Curve => {
                let (x, z) = (p[0] / self.radius, p[2] / self.radius);
                // Water below a downward-facing paraboloid.
                (x * p[0] + z * p[2] + p[1], unit([2. * x, 1., 2. * z]))
            }
            Shape::Terrain => self
                .boxes
                .iter()
                .flat_map(|b| b.parts())
                .map(|(lo, hi)| box_normal(p, lo, hi))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((f64::INFINITY, [0., 1., 0.])),
        }
    }
    pub(super) fn span(
        &self,
        p: Vec3,
        v: Vec3,
        extra: f64,
        exit: bool,
    ) -> Option<RangeInclusive<f64>> {
        match self.shape {
            Shape::Plane | Shape::Panel => {
                let (d, n) = self.distance(p);
                slab(d, dot(n, v), f64::NEG_INFINITY, extra)
            }
            Shape::Sphere => quadratic(
                dot(v, v),
                2. * dot(p, v),
                dot(p, p) - (self.radius + extra).powi(2),
            ),
            Shape::Cylinder => {
                let (a, b) = ([p[0], 0., p[2]], [v[0], 0., v[2]]);
                let h = self.half[1] + extra;
                clip(
                    &slab(p[1], v[1], -h, h)?,
                    quadratic(
                        dot(b, b),
                        2. * dot(a, b),
                        dot(a, a) - (self.radius + extra).powi(2),
                    )?,
                )
            }
            Shape::Curve => {
                let (a, b) = ([p[0], 0., p[2]], [v[0], 0., v[2]]);
                quadratic(
                    dot(b, b),
                    2. * dot(a, b) + v[1] * self.radius,
                    dot(a, a) + (p[1] - extra) * self.radius,
                )
            }
            Shape::Box => {
                let h = add(self.half, [extra; 3]);
                cuboid(p, v, mul(h, -1.), h)
            }
            Shape::Terrain => {
                // Merge touching pieces so a stair seam is not another enter/exit.
                let mut spans: Vec<_> = self
                    .boxes
                    .iter()
                    .flat_map(|b| b.parts())
                    .filter_map(|(lo, hi)| cuboid(p, v, delta(lo, [extra; 3]), add(hi, [extra; 3])))
                    .filter(|s| *s.end() >= 0. && *s.start() <= 1.)
                    .collect();
                spans.sort_by(|a, b| a.start().total_cmp(b.start()));
                let mut union: Option<RangeInclusive<f64>> = None;
                for s in spans {
                    if let Some(t) = &union {
                        if *s.start() <= *t.end() + 1e-10 {
                            union = Some(*t.start()..=s.end().max(*t.end()));
                            continue;
                        }
                        if exit || *t.start() > 0. {
                            break;
                        }
                    }
                    union = Some(s);
                }
                union
            }
        }
    }
    pub(super) fn hit(
        &self,
        p: Vec3,
        v: Vec3,
        on: Trigger,
        near: f64,
    ) -> Option<(f64, Vec3, Vec3)> {
        let t = match on {
            Trigger::Stay => {
                if self.distance(add(p, v)).0 > 0. {
                    return None;
                }
                1.
            }
            Trigger::Closest => {
                let speed = dot(v, v);
                if speed <= 1e-16 {
                    return None;
                }
                let t = -dot(p, v) / speed;
                if norm(add(p, mul(v, t))) > near {
                    return None;
                }
                t
            }
            _ => {
                let span = self.span(
                    p,
                    v,
                    if on == Trigger::Near { near } else { 0. },
                    matches!(on, Trigger::Exit | Trigger::Cross),
                )?;
                if on == Trigger::Exit || (on == Trigger::Cross && *span.start() <= 0.) {
                    *span.end()
                } else {
                    *span.start()
                }
            }
        };
        if !(t > 0. && t <= 1. + 1e-10) {
            return None;
        }
        let t = t.min(1.);
        let mut at = add(p, mul(v, t));
        let (d, n) = self.distance(at);
        if on == Trigger::Stay {
            at = delta(at, mul(n, d))
        }
        if self.shape == Shape::Panel && !self.in_panel(at) {
            return None;
        }
        Some((t, at, n))
    }
}
