//! Material-point rules use the same moving frame as free particles. Keep the
//! original translation-only solver for existing work and still decorations.
use super::super::Trigger;
use super::*;

impl Surface {
    pub(in crate::effect::contact) fn moving_frame(&self) -> bool {
        self.design
            .as_ref()
            .is_some_and(|d| !d.keys.is_empty() || d.angle != 0. || d.orient)
    }
}

impl Motion {
    pub(in crate::effect::contact) fn probe(
        self,
        s: &Surface,
        p: Vec3,
        v: Vec3,
        on: Trigger,
        near: f64,
    ) -> Option<(f64, Vec3, Vec3)> {
        if on == Trigger::Touch {
            let (dt, n) = self.cast(s, p, v, 0., 0., 1.)?;
            return (dt > 0.).then(|| (dt, add(p, mul(v, dt)), n));
        }
        let local = |t| self.at(t).local(add(p, mul(v, t)));
        if on == Trigger::Stay {
            let (_, at, n) = s.hit(local(1.), [0.; 3], on, near)?;
            return Some((1., self.b.point(at), self.b.direction(n)));
        }
        for i in 0..self.steps {
            let (a, b) = (
                i as f64 / self.steps as f64,
                (i + 1) as f64 / self.steps as f64,
            );
            let start = local(a);
            let Some((u, _, _)) = s.hit(
                start,
                delta(local(b), start),
                on,
                near / self.at((a + b) * 0.5).scale,
            ) else {
                continue;
            };
            let mut t = a + (b - a) * u;
            if on != Trigger::Closest {
                let distance = |t| {
                    s.distance(local(t)).0 * self.at(t).scale
                        - if on == Trigger::Near { near } else { 0. }
                };
                let (mut lo, mut hi) = (a, b);
                let inside = distance(a) <= 0.;
                if inside != (distance(b) <= 0.) {
                    for _ in 0..26 {
                        let mid = (lo + hi) * 0.5;
                        if (distance(mid) <= 0.) == inside {
                            lo = mid
                        } else {
                            hi = mid
                        }
                    }
                    t = hi;
                }
            }
            let at = local(t);
            if s.shape != Shape::Panel || s.in_panel(at) {
                return Some((t, add(p, mul(v, t)), self.at(t).direction(s.distance(at).1)));
            }
        }
        None
    }
}
