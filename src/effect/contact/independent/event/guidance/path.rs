//! Chord-length lookup is built once per group, reusing the stroke spline.
//! Consecutive duplicate handles carry no distance or additional waiting time.
use super::*;
use crate::effect::trajectory::spline;

pub(super) struct Route {
    vertices: Vec<Vec3>,
    lengths: Vec<f64>,
    length: f64,
}

pub(super) fn ramp(age: u32, blend: u32) -> f64 {
    if age == 0 {
        0.
    } else if age >= blend {
        1.
    } else {
        CurveEase::Smooth.factor(age as f64 / blend as f64)
    }
}

impl Route {
    pub(super) fn new(g: &Guidance) -> Self {
        let mut points = g.points.clone();
        points.dedup_by(|a, b| norm(delta(*a, *b)) < 1e-10);
        let closed = g.mode == TravelMode::Loop;
        if closed && points.len() > 1 && norm(delta(points[0], points[points.len() - 1])) < 1e-10 {
            points.pop();
        }
        let mut vertices = vec![];
        if points.len() > 1 {
            let first = points[0];
            let spans = points.len() - usize::from(!closed);
            if closed {
                points.push(first);
                points.push(points[1]);
                points.insert(0, points[spans - 1]);
            }
            let start = usize::from(closed);
            for i in start..start + spans {
                let n = if points.len() == 2 { 1 } else { 32 };
                for step in 0..n {
                    let t = (i as f64 + step as f64 / n as f64) / (points.len() - 1) as f64;
                    vertices.push(spline(&points, t));
                }
            }
            vertices.push(points[start + spans]);
        }
        vertices.dedup_by(|a, b| norm(delta(*a, *b)) < 1e-12);
        let mut length = 0.;
        let mut lengths = vec![0.];
        for edge in vertices.windows(2) {
            length += norm(delta(edge[1], edge[0]));
            lengths.push(length);
        }
        Self {
            vertices,
            lengths,
            length,
        }
    }
    fn sample(&self, distance: f64) -> Vec3 {
        if self.vertices.len() < 2 {
            return self.vertices.first().copied().unwrap_or_default();
        }
        let i = self
            .lengths
            .partition_point(|&v| v < distance)
            .clamp(1, self.vertices.len() - 1);
        let (a, b) = (self.vertices[i - 1], self.vertices[i]);
        let t = (distance - self.lengths[i - 1]) / (self.lengths[i] - self.lengths[i - 1]);
        std::array::from_fn(|k| blend(a[k], b[k], t))
    }
    pub(super) fn target(&self, g: &Guidance, age: u32, rank: usize) -> Option<(Vec3, f64)> {
        let tick = age.checked_sub(g.start + rank as u32 * g.delay)?;
        if g.weight == 0. || self.length <= 1e-10 {
            return None;
        }
        let duration = g.end - g.start;
        let mut strength = g.weight;
        if g.blend > 0 {
            strength *= ramp(tick, g.blend);
        }
        if g.mode == TravelMode::Return {
            strength *= ramp(duration.saturating_sub(tick), g.blend);
        }
        if strength == 0. {
            return None;
        }
        let f = if tick >= duration {
            1.
        } else {
            g.ease.factor(tick as f64 / duration as f64)
        };
        let lane = if g.alternate { rank / 2 } else { rank };
        let lag = g.spacing * lane as f64;
        let length = self.length;
        let d = f * g.speed * length;
        let pos = match g.mode {
            TravelMode::Loop => (d - lag).rem_euclid(length),
            TravelMode::PingPong if d >= lag => {
                length - ((d - lag).rem_euclid(2. * length) - length).abs()
            }
            TravelMode::PingPong => d - lag,
            TravelMode::Hold | TravelMode::Return => d.min(length) - lag,
        };
        // A queue on an open path extends backward along the initial tangent.
        // Clamping every follower to the same first point causes a pile-up.
        let reverse = g.reverse ^ (g.alternate && rank % 2 == 1);
        Some((
            self.sample(if reverse { length - pos } else { pos }),
            strength,
        ))
    }
}

impl Guidance {
    pub fn curve(&self) -> Vec<Vec3> {
        Route::new(self).vertices
    }
    pub fn length(&self) -> f64 {
        Route::new(self).length
    }
    pub fn path(&self, u: f64) -> Vec3 {
        let route = Route::new(self);
        route.sample(u.clamp(0., 1.) * route.length)
    }
}

impl GuideTrack {
    pub(super) fn orient(&mut self, g: &Guidance) {
        self.bank.resize(self.centers.len(), 0.);
        if g.heading != GuideHeading::Velocity {
            return;
        }
        let mut previous = None;
        for (i, yaw) in self.yaw.iter_mut().enumerate() {
            let lo = i.saturating_sub(g.smooth as usize);
            let hi = (i + g.smooth as usize + 1).min(self.centers.len() - 1);
            let a = if lo == hi { lo.saturating_sub(1) } else { lo };
            let v = delta(self.centers[hi], self.centers[a]);
            let target = if v[0].abs() + v[2].abs() > 1e-8 {
                libm::atan2(v[2], v[0]).to_degrees()
            } else {
                previous.unwrap_or(*yaw)
            };
            let last = previous.unwrap_or(target);
            let turn = ((target - last + 180.).rem_euclid(360.) - 180.).clamp(-g.turn, g.turn);
            *yaw = last + turn;
            previous = Some(*yaw);
            let bank = g.bank * turn / g.turn.max(1.);
            let before = if i == 0 { 0. } else { self.bank[i - 1] };
            self.bank[i] = blend(before, bank, 1. / (1. + g.smooth as f64));
        }
    }
}
