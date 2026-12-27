//! Compare both passes to the same authored, on-screen contour. Dropping a
//! dot cannot improve the score by making a competing target disappear.
use super::super::{Camera, Projection, View, dot, smooth, survival};
use super::{Birth, Confidence, Plan, Program, Stats, Vec3};
use crate::particle::{Kind, Params};

pub(super) struct Sample {
    pub tick: usize,
    pub i: usize,
    pub age: u32,
    pub position: Vec3,
    pub color: Vec3,
    pub radius: f64,
    pub scale: f64,
    pub weight: f64,
    pub confidence: Confidence,
    pub opacity: f64,
}

impl Program {
    pub(super) fn weight(&self, kind: Kind, scale: f64, age: u32) -> f64 {
        if kind == Kind::Dust
            && let Some(c) = &self.calibration
        {
            let x = age as f64 * c.scale / scale;
            let i = x as usize;
            let a = c.survival.get(i).copied().unwrap_or(0.);
            let b = c.survival.get(i + 1).copied().unwrap_or(0.);
            return a + (b - a) * x.fract();
        }
        survival(kind, scale, age)
    }

    fn sample(&self, b: &Birth, tick: usize, i: usize, age: u32, before: bool) -> Option<Sample> {
        let d = b.dust;
        let scale = if before { d.scale } else { b.after? };
        let weight = self.weight(d.kind, scale, age);
        if weight <= 0. {
            return None;
        }
        let mut position = b.position(before);
        let mut color = b.tint(before);
        let mut velocity = if d.count == 0 {
            d.delta.map(|v| v * d.speed)
        } else {
            [0.; 3]
        };
        let mut opacity = if let Params::Alpha(a) = d.params {
            a
        } else {
            1.
        };
        let (radius, mut confidence) = if d.kind.dust() || d.kind == Kind::EndRod {
            // Same friction, expected vertical drift and billboard scale as F6.
            // The dust velocity is normalized after random perturbation. The
            // centroid of a cloud is a proxy, never a deterministic trajectory.
            let dust = d.kind.dust();
            let f = if dust { 0.96 } else { 0.91 };
            let travel = (1. - libm::pow(f, age as f64)) / (1. - f);
            // F6 fades billboards in the latter half of their life. For
            // surviving particles use a conditional lifetime estimate instead
            // of forcing the entire cohort to vanish at its average lifetime.
            let life = if dust {
                (16. * scale).max(1.3 * age as f64).min(40. * scale).max(1.)
            } else {
                (age.max(60) + 71) as f64 * 0.5
            };
            let progress = (age as f64 / life).min(1.);
            let fade = (2. * progress - 1.).max(0.);
            let calibrated = d.kind == Kind::Dust && self.calibration.is_some();
            if !calibrated {
                opacity *= 1. - fade;
            }
            if dust {
                let magnitude = libm::sqrt(dot(velocity, velocity)).max(0.4);
                velocity = velocity.map(|v| v * 0.012 / magnitude);
                velocity[1] += 0.01;
                if let Params::Transition(target) = d.params {
                    color = std::array::from_fn(|j| color[j] + (target[j] - color[j]) * progress);
                }
            } else {
                position[1] -= 0.0005 * (age as f64 - f * travel) / (1. - f);
                for (v, end) in color.iter_mut().zip([0.95, 0.87, 0.79]) {
                    *v += (end - *v) * fade;
                }
            }
            position = std::array::from_fn(|j| position[j] + velocity[j] * travel);
            if d.kind == Kind::Dust
                && let Some(c) = &self.calibration
            {
                (
                    c.radius * scale / c.scale,
                    if (scale - c.scale).abs() < 1e-6 {
                        Confidence::Measured
                    } else {
                        Confidence::Approximate
                    },
                )
            } else {
                (
                    0.1125 * (1. - 0.46 * progress) * if dust { scale } else { 1. },
                    Confidence::Analytic,
                )
            }
        } else {
            let [_, dy, travel, radius, alpha, ..] = *d.kind.profile().ages.get(age as usize)?;
            position = std::array::from_fn(|j| position[j] + velocity[j] * f64::from(travel));
            position[1] += f64::from(dy);
            opacity *= f64::from(alpha);
            (
                f64::from(radius),
                if d.kind.profile().sampled < 16 {
                    Confidence::Approximate
                } else {
                    Confidence::Measured
                },
            )
        };
        if (d.count > 0 && (d.speed > 0. || d.delta != [0.; 3])) || (d.kind.dust() && d.speed > 0.)
        {
            confidence = Confidence::Approximate;
        }
        Some(Sample {
            tick,
            i,
            age,
            position,
            color,
            radius,
            scale,
            weight,
            confidence,
            opacity,
        })
    }
}

struct Target {
    mask: u64,
    covered: bool,
    pos: Projection,
    radius: f64,
    lane: usize,
    priority: u32,
}

fn visible(camera: &Camera, world: Vec3, radius: f64) -> Option<(Projection, f64)> {
    let pos = camera.project(world)?;
    let r = radius * pos.k;
    (pos.x.abs() <= camera.aspect + r && pos.y.abs() <= 1. + r && r > 0.).then_some((pos, r))
}

struct Contour {
    camera: Camera,
    local: bool,
    points: Vec<Target>,
    widest: f64,
}
impl Contour {
    fn new(v: &View, row: &[Birth], p: &Program, before: bool) -> Self {
        let camera = v.camera();
        let mut widest = 0.0_f64;
        let mut points = Vec::with_capacity(row.len());
        for b in row {
            let Some(s) = p.sample(b, 0, 0, 0, true) else {
                continue;
            };
            let Some((pos, radius)) = visible(&camera, b.position(before), s.radius) else {
                continue;
            };
            widest = widest.max(radius);
            points.push(Target {
                mask: b.mask(),
                covered: false,
                pos,
                radius,
                lane: b.lane,
                priority: b.priority,
            });
        }
        points.sort_unstable_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
        Self {
            camera,
            local: !p.brushes.is_empty(),
            points,
            widest,
        }
    }

    // Projected disk overlap, graded by depth and the target's visual role.
    // Points sharing an address and a mask are one stroke. Another stroke
    // on the same shape can cover it, even if both use the same emitter.
    fn measure(&mut self, b: &Birth, s: &Sample) -> (f64, f64, f64) {
        let Some((q, r)) = visible(&self.camera, s.position, s.radius) else {
            return (0., 0., 0.);
        };
        let area = std::f64::consts::PI * r * r / (4. * self.camera.aspect);
        let span = (self.widest + r) * 1.5;
        let start = self.points.partition_point(|t| t.pos.x < q.x - span);
        let mut risk = 0.0_f64;
        let mut local = 0.0_f64;
        let mask = b.mask();
        for t in &mut self.points[start..] {
            if t.pos.x > q.x + span {
                break;
            }
            if !self.local && b.lane == t.lane {
                continue;
            }
            let x = t.pos.x - q.x;
            let y = t.pos.y - q.y;
            let size = t.radius + r;
            let d2 = x * x + y * y;
            if d2 > 2.25 * size * size {
                continue;
            }
            if b.lane == t.lane && mask == t.mask {
                t.covered |= d2 <= size * size && s.weight * s.opacity >= 0.25;
                continue;
            }
            let overlap = smooth(1. - d2 / (2.25 * size * size));
            let depth = if q.k >= t.pos.k { 1. } else { 0.65 };
            let priority = 0.25 + 0.075 * f64::from(t.priority);
            let score = depth * priority * overlap * (r / t.radius).min(1.);
            risk = risk.max(score);
            if b.lane == t.lane {
                local = local.max(score);
            }
        }
        let weight = s.weight * s.opacity * b.dust.count.max(1) as f64;
        (
            area * weight,
            (risk * weight).min(1.),
            (local * weight).min(1.),
        )
    }
}

impl Plan {
    pub(super) fn window(&self, t: u32) -> impl Iterator<Item = (usize, u32)> {
        let duration = self.rows.len() as u32;
        let looping = self.looping;
        (0..=self.p.history).filter_map(move |age| {
            if looping {
                Some((((t + duration - age % duration) % duration) as usize, age))
            } else {
                t.checked_sub(age)
                    .filter(|&at| at < duration)
                    .map(|at| (at as usize, age))
            }
        })
    }
    pub(super) fn inspect(
        &self,
        tick: u32,
        before: bool,
        mut visit: impl FnMut(&Birth, &Sample, &[f64], &[f64]),
    ) -> Stats {
        let views = &self.report.views;
        let mut stats = Stats::new(views.len());
        let local = !self.p.brushes.is_empty();
        if local {
            stats.intensity = vec![0.; views.len()];
            stats.local_risk = vec![0.; views.len()];
            stats.continuity = vec![1.; views.len()];
        }
        let row = self.rows.get(tick as usize).map_or(&[][..], Vec::as_slice);
        let mut cameras: Vec<_> = views
            .iter()
            .map(|v| Contour::new(v, row, &self.p, before))
            .collect();
        let mut risk = [0.; 8];
        let mut local_risk = [0.; 8];
        for (t, age) in self.window(tick) {
            for (i, b) in self.rows[t].iter().enumerate() {
                let Some(s) = self.p.sample(b, t, i, age, before) else {
                    continue;
                };
                let live = b.dust.count.max(1) as f64 * s.weight;
                stats.live += live;
                if age > 0 {
                    stats.glow += live;
                } else {
                    stats.commands += 1;
                    stats.protected += usize::from(b.protected);
                }
                for (v, c) in cameras.iter_mut().enumerate() {
                    let (coverage, score, same) = c.measure(b, &s);
                    stats.coverage[v] += coverage;
                    stats.risk[v] += score;
                    risk[v] = score;
                    if local {
                        local_risk[v] = same;
                        stats.local_risk[v] += same;
                        stats.intensity[v] += coverage * super::brush::luminance(s.color);
                    }
                }
                visit(
                    b,
                    &s,
                    &risk[..views.len()],
                    &local_risk[..stats.local_risk.len()],
                );
            }
        }
        for (v, c) in cameras.iter().enumerate() {
            if local {
                stats.intensity[v] = stats.intensity[v].min(1.);
                stats.local_risk[v] =
                    1. - libm::exp(-stats.local_risk[v] / c.points.len().max(1) as f64);
                if !c.points.is_empty() {
                    stats.continuity[v] = c.points.iter().filter(|t| t.covered).count() as f64
                        / c.points.len() as f64;
                }
            }
            stats.coverage[v] = stats.coverage[v].min(1.);
            stats.risk[v] = 1. - libm::exp(-stats.risk[v] / c.points.len().max(1) as f64);
        }
        if self.p.budget > 0 {
            stats.over = (stats.live - self.p.budget as f64).max(0.);
        }
        stats
    }
}
