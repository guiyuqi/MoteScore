//! Stable, impact-relative slots for an entire clip. Animation is sampled on
//! the group clock; admission, particle age and collision history stay local.
use super::*;
use crate::effect::array::dot;
use std::borrow::Cow;
mod inspect;
pub use inspect::{SpatialFrame, SpatialSuggestion};

choices!(
    SpatialShape,
    Ring,
    Origin,
    Line,
    Arc,
    Rings,
    Helix,
    Sphere,
    Grid,
    Surface,
    Path,
    Free
);
choices!(Facing, Fixed, Tangent, Target);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct SpatialKey {
    pub tick: u32,
    pub ease: CurveEase,
    pub shape: SpatialShape,
    pub center: Vec3,
    pub radius: f64,
    pub turn: f64,
    pub height: f64,
    pub sweep: f64,
    pub scale: f64,
    pub density: f64,
    pub jitter: f64,
    pub facing: Facing,
    pub target: Vec3,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Vec3>,
}
impl Default for SpatialKey {
    fn default() -> Self {
        Self {
            tick: 0,
            ease: CurveEase::Linear,
            shape: SpatialShape::Ring,
            center: [0.; 3],
            radius: 1.,
            turn: 0.,
            height: 0.,
            sweep: 180.,
            scale: 1.,
            density: 1.,
            jitter: 0.,
            facing: Facing::Fixed,
            target: [0.; 3],
            points: vec![],
        }
    }
}
pub(super) fn validate(keys: &[SpatialKey]) -> Result<()> {
    ensure!(
        keys.len() <= 32 && keys.windows(2).all(|p| p[0].tick < p[1].tick),
        "每个空间编组最多 32 个造型关键帧，时刻必须递增且不能重复"
    );
    for k in keys {
        ensure!(
            k.tick <= 4095
                && bounded(k.center, -32., 32.)
                && bounded(k.target, -32., 32.)
                && (0.01..=16.).contains(&k.radius)
                && (-1080.0..=1080.).contains(&k.turn)
                && (-16.0..=16.).contains(&k.height)
                && (-1440.0..=1440.).contains(&k.sweep)
                && (0.01..=8.).contains(&k.scale)
                && (0.25..=4.).contains(&k.density)
                && (0.0..=2.).contains(&k.jitter)
                && k.points.len() <= 128
                && k.points.iter().all(|&p| bounded(p, -32., 32.)),
            "空间造型关键帧 +{} 的位置、角度、半径、密度或点数越界",
            k.tick
        );
        ensure!(
            match k.shape {
                SpatialShape::Path => k.points.len() >= 2,
                SpatialShape::Free => !k.points.is_empty(),
                _ => true,
            },
            "空间造型关键帧 +{} 需要至少两个路径点或一个自由点",
            k.tick
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Slot {
    pub rank: usize,
    pub count: usize,
    pub anchor: Vec3,
    pub start: u32,
    pub keyed: bool,
}

fn turn([x, y, z]: Vec3, angle: f64) -> Vec3 {
    let (s, c) = libm::sincos(angle.to_radians());
    [x * c - z * s, y, x * s + z * c]
}
fn vector(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|i| blend(a[i], b[i], t))
}
fn line(i: usize, n: usize) -> f64 {
    if n <= 1 {
        0.5
    } else {
        i as f64 / (n - 1) as f64
    }
}
fn along(points: &[Vec3], u: f64) -> Vec3 {
    let length = |p: &[Vec3]| norm(delta(p[1], p[0]));
    let mut distance = points.windows(2).map(length).sum::<f64>() * u;
    for p in points.windows(2) {
        let d = length(p);
        if d > 1e-12 && distance <= d {
            return vector(p[0], p[1], distance / d);
        }
        distance -= d;
    }
    points.last().copied().unwrap_or_default()
}

impl SpatialKey {
    /// Guide handles are offsets in an unscaled, unrotated local path.
    pub fn to_world(&self, origin: Vec3, point: Vec3) -> Vec3 {
        add(
            add(origin, self.center),
            turn(mul(point, self.radius), self.turn),
        )
    }
    pub fn from_world(&self, origin: Vec3, pos: Vec3) -> Vec3 {
        mul(
            turn(delta(pos, add(origin, self.center)), -self.turn),
            1. / self.radius.max(0.01),
        )
    }
    /// The nominal slot before fitting to a physical surface. The anchor is
    /// the first unmuted impact. The final pose also includes manual offsets.
    pub fn slot(&self, rank: usize, count: usize) -> Vec3 {
        self.site(rank.min(count.saturating_sub(1)), count.max(1), [0.; 3])
    }
    fn site(&self, i: usize, n: usize, original: Vec3) -> Vec3 {
        use SpatialShape::*;
        let weight = |x: f64| libm::pow(x, self.density);
        let t = weight(line(i, n));
        let u = weight(i as f64 / n as f64);
        let (r, h) = (self.radius, self.height);
        let circle = |radius: f64, angle: f64, y: f64| {
            let (s, c) = libm::sincos(angle);
            [c * radius, y, s * radius]
        };
        let grid = || {
            let w = libm::ceil(libm::sqrt(n as f64)) as usize;
            let d = n.div_ceil(w);
            let y = i / w;
            let width = w.min(n - y * w);
            let x = weight(line(i % w, width));
            [(2. * x - 1.) * r, 0., (2. * line(y, d) - 1.) * r]
        };
        let p = match self.shape {
            Origin => mul(original, r),
            Line => [(2. * t - 1.) * r, h * (t - 0.5), 0.],
            Ring => circle(r, TAU * u, h * (t - 0.5)),
            Rings => {
                let level = i % 2;
                let row = if level == 0 { n.div_ceil(2) } else { n / 2 };
                let phase = weight((i / 2) as f64 / row as f64);
                circle(
                    if level == 0 { r } else { r * 0.62 },
                    TAU * phase,
                    h * (level as f64 - 0.5),
                )
            }
            Arc => circle(r, self.sweep.to_radians() * (t - 0.5), h * (t - 0.5)),
            Helix => circle(r, self.sweep.to_radians() * t, h * (t - 0.5)),
            Sphere => {
                // Golden angle with neither pole occupied twice.
                let y = 1. - 2. * weight((i as f64 + 0.5) / n as f64);
                circle(
                    r * libm::sqrt((1. - y * y).max(0.)),
                    i as f64 * 2.399963229728653,
                    y * if h == 0. { r } else { h },
                )
            }
            Grid | Surface => grid(),
            Path => mul(along(&self.points, t), r),
            Free => mul(
                self.points
                    .get(i)
                    .or_else(|| self.points.last())
                    .copied()
                    .unwrap_or_default(),
                r,
            ),
        };
        // Stable slot noise, independent of frame, clip sampling and budget.
        let mut a = (i as u32).wrapping_add(1).wrapping_mul(0x9e3779b9);
        let noise = std::array::from_fn(|_| {
            a ^= a << 13;
            a ^= a >> 17;
            a ^= a << 5;
            (a as f64 / u32::MAX as f64 * 2. - 1.) * self.jitter
        });
        add(self.center, turn(add(p, noise), self.turn))
    }
    fn between(&self, b: &Self, u: f64) -> Self {
        let f = |x, y| blend(x, y, u);
        Self {
            center: vector(self.center, b.center, u),
            target: vector(self.target, b.target, u),
            turn: f(self.turn, b.turn),
            radius: f(self.radius, b.radius),
            height: f(self.height, b.height),
            sweep: f(self.sweep, b.sweep),
            jitter: f(self.jitter, b.jitter),
            density: f(self.density, b.density),
            scale: f(self.scale, b.scale),
            points: self
                .points
                .iter()
                .zip(&b.points)
                .map(|(&a, &b)| vector(a, b, u))
                .collect(),
            ..*self
        }
    }
}

struct Tween<'a> {
    from: Cow<'a, SpatialKey>,
    to: Option<(&'a SpatialKey, f64)>,
}
impl<'a> Tween<'a> {
    fn at(keys: &'a [SpatialKey], age: u32) -> Option<Self> {
        let i = keys.partition_point(|k| k.tick <= age);
        let a = keys.get(i.saturating_sub(1))?;
        let mut pose = Self {
            from: Cow::Borrowed(a),
            to: None,
        };
        if age > a.tick
            && let Some(b) = keys.get(i)
        {
            let u = a
                .ease
                .factor((age - a.tick) as f64 / (b.tick - a.tick) as f64);
            if a.shape == b.shape && a.facing == b.facing && a.points.len() == b.points.len() {
                // Interpolate angles and radius directly, so a complete turn
                // is preserved instead of shrinking a ring through its centre.
                pose.from = Cow::Owned(a.between(b, u));
            } else {
                pose.to = Some((b, u));
            }
        }
        Some(pose)
    }
    fn sample(&self, slot: Slot, hit: &Record, p: &Program, e: &Effect) -> Placement {
        let a = slot.sample(&self.from, hit, p, e);
        let Some((end, u)) = self.to else { return a };
        let b = slot.sample(end, hit, p, e);
        Placement {
            displacement: vector(a.displacement, b.displacement, u),
            scale: blend(a.scale, b.scale, u),
            angle: a.angle + ((b.angle - a.angle + 180.).rem_euclid(360.) - 180.) * u,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Placement {
    displacement: Vec3,
    angle: f64,
    scale: f64,
}
impl Slot {
    fn sample(self, k: &SpatialKey, h: &Record, p: &Program, e: &Effect) -> Placement {
        let original = delta(h.position, self.anchor);
        let site = |i| k.site(i, self.count, original);
        let mut pos = site(self.rank);
        if k.shape == SpatialShape::Surface
            && let Some(index) = h.surface
        {
            let s = &p.surfaces[index];
            let at = Motion::new(s, e, h.tick).at(h.fraction);
            let local = at.local(add(self.anchor, pos));
            if let Some((q, n)) = on_surface(s, local) {
                pos = delta(
                    add(at.point(q), mul(at.direction(n), k.height)),
                    self.anchor,
                );
            } else {
                pos = original;
            }
        }
        let tangent = match k.facing {
            Facing::Fixed => [0.; 3],
            Facing::Target => delta(k.target, pos),
            Facing::Tangent if k.shape == SpatialShape::Path => {
                let t = libm::pow(line(self.rank, self.count), k.density);
                let a = along(&k.points, (t - 1e-5).max(0.));
                let b = along(&k.points, (t + 1e-5).min(1.));
                turn(delta(b, a), k.turn)
            }
            Facing::Tangent if k.shape == SpatialShape::Ring => {
                let t = libm::pow(self.rank as f64 / self.count as f64, k.density);
                turn([0., 0., 1.], k.turn + 360. * t)
            }
            Facing::Tangent => {
                let a = self.rank.saturating_sub(1);
                let b = (self.rank + 1).min(self.count - 1);
                delta(site(b), site(a))
            }
        };
        let angle = if tangent[0].abs() + tangent[2].abs() < 1e-9 {
            0.
        } else {
            libm::atan2(tangent[2], tangent[0]).to_degrees()
        };
        Placement {
            displacement: delta(pos, original),
            angle,
            scale: k.scale,
        }
    }
}

/// Fit visual slots in the surface's collision-time rest frame. A terrain
/// hole keeps that member at its actual impact instead of inventing support.
fn on_surface(s: &Surface, p: Vec3) -> Option<(Vec3, Vec3)> {
    let mut q = p;
    match s.shape {
        Shape::Plane | Shape::Panel => {
            let n = unit(s.normal);
            let (x, z) = basis(n);
            let clamp = |v: f64, j: usize| {
                if s.shape == Shape::Panel {
                    v.clamp(-s.half[j], s.half[j])
                } else {
                    v
                }
            };
            q = add(mul(x, clamp(dot(p, x), 0)), mul(z, clamp(dot(p, z), 2)));
        }
        Shape::Sphere => q = mul(unit(p), s.radius),
        Shape::Curve => q[1] = -(p[0] * p[0] + p[2] * p[2]) / (s.radius * s.radius),
        Shape::Box => {
            let n = s.distance(p).1;
            q = std::array::from_fn(|i| {
                if n[i].abs() > 0.5 {
                    n[i].signum() * s.half[i]
                } else {
                    p[i].clamp(-s.half[i], s.half[i])
                }
            });
        }
        Shape::Cylinder => {
            let len = norm([p[0], 0., p[2]]);
            let (d, n) = s.distance(p);
            if len > 1e-9 {
                let radius = if n[1].abs() > 0.5 {
                    len.min(s.radius)
                } else {
                    s.radius
                };
                q[0] *= radius / len;
                q[2] *= radius / len;
            } else if n[1].abs() <= 0.5 {
                q[0] = s.radius;
            }
            q[1] = (p[1] - d * n[1]).clamp(-s.half[1], s.half[1]);
        }
        Shape::Terrain => {
            q[1] = s
                .boxes
                .iter()
                .flat_map(|b| b.parts())
                .filter(|(lo, hi)| [0, 2].iter().all(|&i| lo[i] <= p[i] && p[i] <= hi[i]))
                .map(|(_, hi)| hi[1])
                .max_by(f64::total_cmp)?;
            return Some((q, [0., 1., 0.]));
        }
    }
    Some((q, s.distance(q).1))
}

impl Layout {
    pub(super) fn placement(
        &self,
        b: &Binding,
        e: &Effect,
        p: &Program,
        h: &Record,
        t: u32,
    ) -> Option<(Vec3, f64, f64)> {
        let slot = self.slot?;
        let keys = &b.score.groups[self.group?].keys;
        let pose = Tween::at(keys, t.saturating_sub(slot.start))?.sample(slot, h, p, e);
        Some((pose.displacement, pose.angle, pose.scale))
    }
}
