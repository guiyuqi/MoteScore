//! Fixed-point sweep kernel mirrored by pack/flight/ccd. Position units are
//! 1/64 m, the impact clock is in 1/512 ticks. Never read a visual parameter.
use super::*;
pub const Q: i32 = 512;
pub const LIMIT: u32 = 4096;
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detection {
    #[default]
    Sweep,
    Snapshot,
    Endpoint,
}
impl Detection {
    pub fn standard(&self) -> bool {
        *self == Self::Sweep
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Sweep => "相对运动扫掠",
            Self::Snapshot => "定格目标扫掠",
            Self::Endpoint => "仅刻末点测",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Hurt {
    #[default]
    Point,
    Sphere {
        radius: f64,
    },
    Box {
        width: f64,
        height: f64,
    },
}
impl Hurt {
    pub fn valid(self) -> bool {
        match self {
            Self::Point => true,
            Self::Sphere { radius } => (0.05..=2.).contains(&radius),
            Self::Box { width, height } => [width, height].iter().all(|v| (0.1..=4.).contains(v)),
        }
    }
    /// Horizontal radius and half-height, zero height selects a sphere.
    pub fn units(self) -> (i32, i32) {
        match self {
            Self::Point => (0, 0),
            Self::Sphere { radius } => ((64. * radius).round() as i32, 0),
            Self::Box { width, height } => {
                ((32. * width).round() as i32, (32. * height).round() as i32)
            }
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Pair {
    pub target: usize,
    pub actor: Option<usize>,
    pub prior: V,
    pub now: V,
    pub shape: Hurt,
    pub blink: bool,
    pub entry: Option<i32>,
    pub result: &'static str,
}
#[derive(Clone, Debug, Serialize)]
pub struct Sweep {
    pub slot: usize,
    pub from: V,
    pub to: V,
    pub radius: f64,
    pub detection: Detection,
    pub steps: u32,
    pub blocks: u32,
    pub wall: Option<i32>,
    pub stop: i32,
    pub pairs: Vec<Pair>,
}
impl Sweep {
    pub fn work(&self) -> u32 {
        self.steps + self.blocks + self.pairs.len() as u32 * 16
    }
    pub fn shifted(&self, v: V) -> Self {
        let mut r = self.clone();
        r.from = add(r.from, v);
        r.to = add(r.to, v);
        for p in &mut r.pairs {
            p.prior = add(p.prior, v);
            p.now = add(p.now, v);
        }
        r
    }
}
pub fn at(a: V, b: V, q: i32) -> V {
    add(a, mul(sub(b, a), q as f64 / Q as f64))
}
/// First time on the fixed clock, including tangencies and initial overlap.
/// Boxes use an expanded axis-aligned envelope (square projectile corners).
pub fn entry(a: V, b: V, old: V, now: V, shape: Hurt, radius: f64, mode: Detection) -> Option<i32> {
    let (w, h) = shape.units();
    let mut x = [0i64; 3];
    let mut d = x;
    let grid = |f: f64| (f * 64. + 1e-7).floor() as i64;
    for k in 0..3 {
        let prev = if mode == Detection::Sweep {
            old[k]
        } else {
            now[k]
        };
        let center = if k == 1 && h > 0 { h - 64 } else { 0 };
        x[k] = grid(prev) - grid(a[k]) + center as i64;
        d[k] = grid(b[k]) - grid(a[k]) - grid(now[k]) + grid(prev);
    }
    let q = Q as i64;
    let r = (256. * radius).round() as i64;
    if h > 0 {
        let mut lo = if mode == Detection::Endpoint { q } else { 0 };
        let mut hi = q;
        for k in 0..3 {
            let length = (if k == 1 { h } else { w }) as i64 * 4 + r;
            let p = if d[k] < 0 { -x[k] } else { x[k] } * 4;
            let den = d[k].abs() * 4;
            if den == 0 {
                if p.abs() > length {
                    return None;
                }
                continue;
            }
            lo = lo.max(-((length - p) * q).div_euclid(den));
            hi = hi.min(((length + p) * q).div_euclid(den));
        }
        return (lo <= hi).then_some(lo as i32);
    }
    let radius = r + 4 * w as i64;
    let inside = |t: i64| {
        (0..3)
            .map(|k| {
                let delta = (x[k] * q - d[k] * t).abs();
                ((delta + 64) / 128).pow(2)
            })
            .sum::<i64>()
            <= radius.pow(2)
    };
    if mode == Detection::Endpoint {
        return inside(q).then_some(Q);
    }
    if inside(0) {
        return Some(0);
    }
    let dot = (0..3).map(|k| x[k] * d[k]).sum::<i64>();
    let len = d.iter().map(|v| v * v).sum::<i64>();
    if dot <= 0 || len == 0 {
        return None;
    }
    let mut hi = (dot * q / len).min(q);
    if !inside(hi) {
        if hi == q || !inside(hi + 1) {
            return None;
        }
        hi += 1;
    }
    let mut lo = 0;
    while lo + 1 < hi {
        let m = (lo + hi) / 2;
        if inside(m) { hi = m } else { lo = m }
    }
    Some(hi as i32)
}
