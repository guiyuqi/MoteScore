//! Lower local geometry once. Animated radii only multiply the radial component.
use super::{Curve, Fixed, Vec3, pattern};
use anyhow::{Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Map, Value, from_value};
use std::f64::consts::{PI, TAU};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Source {
    Generator {
        kind: String,
        settings: Value,
    },
    Points {
        points: Vec<Point>,
        provenance: Option<Provenance>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Provenance {
    format: String,
    #[serde(rename = "name")]
    _name: Option<String>,
    #[serde(rename = "settings")]
    _settings: Option<Map<String, Value>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Point {
    pub(super) position: Vec3,
    color: Option<[f64; 4]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Round {
    count: Fixed<u32>,
    radius: Curve,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Helix {
    count: Fixed<u32>,
    radius: Curve,
    height: Fixed<f64>,
    turns: Fixed<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    count: Fixed<u32>,
    start: Fixed<Vec3>,
    end: Fixed<Vec3>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bezier {
    count: Fixed<u32>,
    start: Fixed<Vec3>,
    control1: Fixed<Vec3>,
    control2: Fixed<Vec3>,
    end: Fixed<Vec3>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Burst {
    count: Fixed<u32>,
    extent: Fixed<Vec3>,
    region: Fixed<Region>,
    cone_deg: Fixed<f64>,
    speed_min: Fixed<f64>,
    speed_max: Fixed<f64>,
    gravity: Option<Fixed<f64>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Region {
    Ellipsoid,
    Box,
}

pub(super) struct Geometry {
    pub stroke: Option<Box<super::stroke::Baked>>,
    pub skeleton: Option<Box<super::skeleton::Baked>>,
    // Burst samples store a velocity in radial instead of a unit radius.
    pub surface: Option<Box<super::morph::Surface>>,
    pub gravity: Option<f64>,
    pub spray: bool,
    pub radius: Option<Curve>,
    pub samples: Vec<Sample>,
    pub order: Vec<usize>,
}
pub(super) struct Sample {
    pub base: Vec3,
    pub radial: Vec3,
    pub color: Option<Vec3>,
}

fn check_count(n: u32, min: u32) -> Result<u32> {
    ensure!((min..=16384).contains(&n), "count must be {min}..16384");
    Ok(n)
}
pub(super) fn check_pos(p: Vec3) -> Result<()> {
    ensure!(
        p.iter().all(|c| c.abs() <= 1_000_000.),
        "local coordinate out of range"
    );
    Ok(())
}
pub(super) fn lerp(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|i| a[i] * (1. - t) + b[i] * t)
}
pub(super) fn distance(a: Vec3, b: Vec3) -> f64 {
    libm::hypot(libm::hypot(a[0] - b[0], a[1] - b[1]), a[2] - b[2])
}

// Use a cumulative chord-length table so slow parameter ranges do not
// bunch up particles. Endpoints are exact, including repeated control points.
pub(super) fn bezier([a, b, c, d]: [Vec3; 4], n: u32) -> Result<Vec<Vec3>> {
    let steps = (4 * n).clamp(256, 65536);
    let mut table = Vec::with_capacity(steps as usize + 1);
    let mut length = 0.;
    let mut prev = a;
    table.push((0., a));
    for j in 1..=steps {
        let t = f64::from(j) / f64::from(steps);
        let mid = lerp(b, c, t);
        let p = lerp(lerp(lerp(a, b, t), mid, t), lerp(mid, lerp(c, d, t), t), t);
        length += distance(prev, p);
        table.push((length, p));
        prev = p;
    }
    ensure!(length > 0., "bezier has zero length");
    let mut cursor = 1;
    let mut result = vec![a];
    for j in 1..n - 1 {
        let target = length * (f64::from(j) / f64::from(n - 1));
        while table[cursor].0 < target {
            cursor += 1;
        }
        let (l, p) = table[cursor - 1];
        let (r, q) = table[cursor];
        result.push(lerp(p, q, (target - l) / (r - l)));
    }
    result.push(d);
    Ok(result)
}

impl Source {
    pub(super) fn lower(self, seed: u64, duration: u32, replace: bool) -> Result<Geometry> {
        let mut stroke = None;
        let mut skeleton = None;
        let mut gravity = None;
        let mut surface = None;
        let mut spray = false;
        let mut samples = Vec::new();
        let mut order = Vec::new();
        let mut radius = None;
        let mut add = |base, radial, color| {
            samples.push(Sample {
                base,
                radial,
                color,
            })
        };
        let zero = [0.; 3];
        match self {
            Self::Points { points, provenance } => {
                ensure!(
                    (1..=16384).contains(&points.len()),
                    "expected 1..16384 points"
                );
                if let Some(meta) = provenance {
                    ensure!(!meta.format.is_empty(), "empty provenance.format");
                }
                for p in points {
                    check_pos(p.position)?;
                    if let Some(rgba) = p.color {
                        ensure!(
                            rgba.iter().all(|v| (0.0..=1.0).contains(v)),
                            "invalid point RGBA"
                        );
                        ensure!(
                            !replace || rgba[3] == 1.,
                            "dust needs opaque point colors (alpha=1)"
                        );
                    }
                    add(
                        p.position,
                        zero,
                        p.color.filter(|_| replace).map(|[r, g, b, _]| [r, g, b]),
                    );
                }
            }
            Self::Generator { kind, settings } => {
                ensure!(!replace, "point_color=replace requires points");
                match kind.as_str() {
                    "ink_stroke" => {
                        let pen: super::stroke::Stroke = from_value(settings)?;
                        let (plan, sites) = pen.bake(seed, duration)?;
                        samples = sites;
                        stroke = Some(Box::new(plan));
                    }
                    "skeleton" => {
                        let rig: super::skeleton::Skeleton = from_value(settings)?;
                        rig.validate(duration)?;
                        let frames = rig.bake(duration);
                        let mut size = Vec::new();
                        for ((color, grain), &p) in rig.style().into_iter().zip(&frames[0].dots) {
                            add(p, zero, Some(color));
                            size.push(grain);
                        }
                        skeleton = Some(Box::new(super::skeleton::Baked { frames, size }));
                    }
                    "surface_stream" => add(zero, zero, None),
                    "surface" => {
                        let s: super::morph::Settings = from_value(settings)?;
                        let patch = s.lower(duration)?;
                        for i in 0..patch.settings.count {
                            add(patch.point(0, i), zero, None);
                        }
                        surface = Some(Box::new(patch));
                    }
                    "spray" => {
                        ensure!(
                            settings.as_object().is_some_and(Map::is_empty),
                            "spray requires empty settings"
                        );
                        spray = true;
                        add(zero, zero, None);
                    }
                    "burst" => {
                        let s: Burst = from_value(settings)?;
                        let count = check_count(s.count.r#const, 1)?;
                        let extent = s.extent.r#const;
                        let (lo, hi) = (s.speed_min.r#const, s.speed_max.r#const);
                        let cone = s.cone_deg.r#const;
                        let g = s.gravity.map_or(0., |v| v.r#const);
                        ensure!(
                            extent.iter().all(|v| (0.0..=1e6).contains(v))
                                && (0.0..=180.).contains(&cone)
                                && (0.0..=100.).contains(&hi)
                                && (0.0..=hi).contains(&lo)
                                && (-10.0..=10.).contains(&g),
                            "invalid burst bounds"
                        );
                        gravity = Some(g);
                        let mut random = pattern::random(seed);
                        let floor = libm::cos(cone.to_radians());
                        // Uniform solid angle, with independent position and speed draws.
                        for _ in 0..count {
                            let a = random() * 2. - 1.;
                            let b = random() * 2. - 1.;
                            let c = random() * 2. - 1.;
                            let unit = match s.region.r#const {
                                Region::Box => [a, b, c],
                                Region::Ellipsoid => {
                                    let radius = libm::cbrt((b + 1.) * 0.5);
                                    let h = radius * (1. - a * a).sqrt();
                                    let (sin, cos) = libm::sincos(c * PI);
                                    [cos * h, a * radius, sin * h]
                                }
                            };
                            let base = std::array::from_fn(|i| extent[i] * unit[i]);
                            let y = 1. - random() * (1. - floor);
                            let (sin, cos) = libm::sincos(random() * TAU);
                            let speed = lo + random() * (hi - lo);
                            let h = speed * (1. - y * y).max(0.).sqrt();
                            add(base, [h * cos, y * speed, h * sin], None);
                        }
                    }
                    "polygon" => {
                        let s: pattern::Polygon = from_value(settings)?;
                        let wire = pattern::polygon(&s)?;
                        order = wire.order;
                        for p in wire.points {
                            add(zero, p, None);
                        }
                        radius = Some(s.radius);
                    }
                    "prism" => {
                        let s: pattern::Prism = from_value(settings)?;
                        let wire = pattern::prism(&s)?;
                        order = wire.order;
                        for p in wire.points {
                            add(zero, p, None);
                        }
                        radius = Some(s.radius);
                    }
                    "stroke" => {
                        let wire = pattern::stroke(from_value(settings)?)?;
                        order = wire.order;
                        for p in wire.points {
                            add(p, zero, None);
                        }
                    }
                    "box" | "octahedron" | "random_cloud" => {
                        let s: Round = from_value(settings)?;
                        let count = check_count(s.count.r#const, 1)?;
                        let points = if kind == "random_cloud" {
                            pattern::cloud(count, seed)
                        } else {
                            let wire = pattern::solid(&kind, count)?;
                            order = wire.order;
                            wire.points
                        };
                        for p in points {
                            add(zero, p, None);
                        }
                        radius = Some(s.radius);
                    }
                    "ring" | "sphere" | "disc" => {
                        let s: Round = from_value(settings)?;
                        let n = check_count(s.count.r#const, 3)?;
                        radius = Some(s.radius);
                        for j in 0..n {
                            let (angle, h, r) = if kind == "ring" {
                                (TAU * f64::from(j) / f64::from(n), 0., 1.)
                            } else if kind == "disc" {
                                (
                                    PI * (3. - 5_f64.sqrt()) * f64::from(j),
                                    0.,
                                    ((f64::from(j) + 0.5) / f64::from(n)).sqrt(),
                                )
                            } else {
                                let h = 1. - (2. * f64::from(j) + 1.) / f64::from(n);
                                (
                                    PI * (3. - 5_f64.sqrt()) * f64::from(j),
                                    h,
                                    (1. - h * h).sqrt(),
                                )
                            };
                            let (sin, cos) = libm::sincos(angle);
                            add(zero, [r * cos, h, r * sin], None);
                        }
                    }
                    "helix" | "wave" => {
                        let s: Helix = from_value(settings)?;
                        let n = check_count(s.count.r#const, 2)?;
                        let height = s.height.r#const;
                        let turns = s.turns.r#const;
                        ensure!(
                            height.abs() <= 1_000_000. && height != 0.,
                            "高度或振幅不能为零或超限"
                        );
                        ensure!(turns.abs() <= 16384. && turns != 0., "圈数不能为零或超限");
                        radius = Some(s.radius);
                        for j in 0..n {
                            let t = f64::from(j) / f64::from(n - 1);
                            let (sin, cos) = libm::sincos(TAU * turns * t);
                            if kind == "wave" {
                                add([0., 0., height * sin], [2. * t - 1., 0., 0.], None);
                            } else {
                                add([0., height * (t - 0.5), 0.], [cos, 0., sin], None);
                            }
                        }
                    }
                    "line" => {
                        let s: Line = from_value(settings)?;
                        let n = check_count(s.count.r#const, 2)?;
                        let (a, b) = (s.start.r#const, s.end.r#const);
                        check_pos(a)?;
                        check_pos(b)?;
                        ensure!(a != b, "line has zero length");
                        for j in 0..n {
                            add(lerp(a, b, f64::from(j) / f64::from(n - 1)), zero, None);
                        }
                    }
                    "bezier" => {
                        let s: Bezier = from_value(settings)?;
                        let n = check_count(s.count.r#const, 2)?;
                        let control = [
                            s.start.r#const,
                            s.control1.r#const,
                            s.control2.r#const,
                            s.end.r#const,
                        ];
                        for p in control {
                            check_pos(p)?;
                        }
                        for p in bezier(control, n)? {
                            add(p, zero, None);
                        }
                    }
                    _ => bail!("unsupported_source: {kind}"),
                }
            }
        }
        if let Some(r) = &radius {
            r.validate(duration, "radius", |v| v > 0. && v <= 1_000_000.)?;
        }
        Ok(Geometry {
            stroke,
            skeleton,
            surface,
            gravity,
            spray,
            radius,
            samples,
            order,
        })
    }
}
