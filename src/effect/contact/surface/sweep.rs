use super::*;
/// Shortest axis-angle displacement between consecutive evaluated poses.
#[derive(Clone, Copy)]
pub(in crate::effect::contact) struct Motion {
    pub a: Pose,
    pub b: Pose,
    spin: Vec3,
    angle: f64,
    arm: Vec3,
    pub steps: usize,
}
impl Motion {
    pub fn new(s: &Surface, e: &Effect, t: u32) -> Self {
        let a = s.pose(e, t.saturating_sub(1));
        let b = s.pose(e, t);
        let mut angle = 0.;
        let mut spin = XYZ[2];
        let mut arm = [0.; 3];
        if let Some(d) = &s.design {
            arm = d.pivot;
            if !d.orient || s.bind.is_none() {
                angle =
                    (d.at(t as f64).angle - d.at(t.saturating_sub(1) as f64).angle).to_radians();
                spin = unit(d.axis);
            } else {
                let skew = (0..3).fold([0.; 3], |u, i| add(u, cross(a.axes[i], b.axes[i])));
                let trace = (0..3).map(|i| dot(a.axes[i], b.axes[i])).sum::<f64>();
                angle = libm::atan2(norm(skew), trace - 1.);
                if norm(skew) > 1e-10 {
                    spin = unit(skew)
                } else if trace < 0. {
                    // At a half-turn the skew vanishes. R+I projects onto the axis.
                    spin = unit(
                        (0..3)
                            .map(|i| add(a.axes[i], b.axes[i]))
                            .max_by(|p, q| norm(*p).total_cmp(&norm(*q)))
                            .unwrap(),
                    );
                }
            }
        }
        let steps = ((angle.to_degrees().abs() / 3.)
            .max(libm::log(b.scale / a.scale).abs() * 8.)
            .ceil() as usize)
            .clamp(1, 64);
        Self {
            a,
            b,
            arm,
            angle,
            spin,
            steps,
        }
    }
    pub fn at(self, u: f64) -> Pose {
        if u <= 0. {
            return self.a;
        }
        if u >= 1. {
            return self.b;
        }
        let mut p = self.a;
        p.pivot = lerp(self.a.pivot, self.b.pivot, u);
        p.axes = p.axes.map(|v| rotate(v, self.spin, self.angle * u));
        p.scale = self.a.scale + (self.b.scale - self.a.scale) * u;
        p.center = delta(p.pivot, p.vector(self.arm));
        p
    }
    pub fn velocity(self, p: Vec3, u: f64) -> Vec3 {
        let radius = delta(p, lerp(self.a.pivot, self.b.pivot, u));
        let rate =
            (self.b.scale - self.a.scale) / (self.a.scale + (self.b.scale - self.a.scale) * u);
        add(
            delta(self.b.pivot, self.a.pivot),
            add(mul(cross(self.spin, radius), self.angle), mul(radius, rate)),
        )
    }
    pub fn carry(self, p: Vec3, n: Vec3, r: f64, u: f64) -> (Vec3, Vec3) {
        let at = self.at(u);
        let foot = at.local(delta(p, mul(n, r)));
        let normal = self.b.direction(at.inverse_direction(n));
        (add(self.b.point(foot), mul(normal, r)), normal)
    }
}

impl Motion {
    /// Test the swept centre in the moving surface's local frame. Small arcs are
    /// bracketed separately. Refine in world time so a spinning plane can hit
    /// even if the particle itself does not move at all.
    pub fn cast(
        self,
        s: &Surface,
        p: Vec3,
        v: Vec3,
        r: f64,
        start: f64,
        len: f64,
    ) -> Option<(f64, Vec3)> {
        let local = |u: f64| self.at(start + u).local(add(p, mul(v, u)));
        let gap = |u: f64| s.distance(local(u)).0 * self.at(start + u).scale - r;
        for j in 0..self.steps {
            let a = len * j as f64 / self.steps as f64;
            let b = len * (j + 1) as f64 / self.steps as f64;
            let x = local(a);
            let y = local(b);
            let ra = r / self.at(start + a).scale;
            let rb = r / self.at(start + b).scale;
            let flat = matches!(s.shape, Shape::Plane | Shape::Panel);
            let (mut dt, upper) = if flat {
                let ga = s.distance(x).0 - ra;
                let gb = s.distance(y).0 - rb;
                if ga < -1e-9 || gb > 1e-9 || ga - gb <= 1e-12 {
                    continue;
                }
                (a + (b - a) * (ga / (ga - gb)).clamp(0., 1.), b)
            } else {
                let Some(span) = s.span(x, delta(y, x), ra.max(rb), false) else {
                    continue;
                };
                if *span.start() > 1.
                    || *span.end() < 0.
                    || (*span.start() < -1e-9 && gap(a) < -1e-9)
                {
                    continue;
                }
                let u = span.start().clamp(0., 1.);
                (
                    a + (b - a) * u,
                    a + (b - a) * (u + span.end().min(1.)) * 0.5,
                )
            };
            if self.angle != 0. || self.a.scale != self.b.scale {
                let (mut lo, mut hi) = (a, upper);
                if gap(hi) > 1e-8 {
                    if gap(dt).abs() > 1e-8 {
                        continue;
                    }
                } else {
                    for _ in 0..26 {
                        let mid = (lo + hi) * 0.5;
                        if gap(mid) > 0. { lo = mid } else { hi = mid }
                    }
                    dt = hi;
                }
            }
            let at = local(dt);
            if s.shape == Shape::Panel && !s.in_panel(at) {
                continue;
            }
            let n = self.at(start + dt).direction(s.distance(at).1);
            let contact = delta(add(p, mul(v, dt)), mul(n, r));
            if dot(delta(v, self.velocity(contact, start + dt)), n) < -1e-10 {
                return Some((dt, n));
            }
        }
        None
    }
}
