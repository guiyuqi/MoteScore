//! One drag samples a frozen frame. A swept capsule avoids holes between
//! pointer events. Each point receives the strongest dab only, so the result
//! is independent of the cursor event rate and the monitor refresh rate.
use super::{Brush, BrushPoint, Pen, Tool};
use crate::view::Camera;
use eframe::egui::{Pos2, Rect};
use std::collections::HashMap;

pub(super) struct Site {
    pub id: u32,
    pub pos: Pos2,
    pub depth: f32,
    pub old: f64,
    target: f64,
}

pub(super) fn nearest<'a>(
    camera: Camera,
    rect: Rect,
    points: &'a [BrushPoint],
    layer: Option<&Brush>,
    pos: Pos2,
    radius: f32,
) -> Option<&'a BrushPoint> {
    let mut nearest = None;
    let mut best = (radius * radius, f32::INFINITY);
    for p in points {
        if layer.is_some_and(|b| !b.matches(p)) {
            continue;
        }
        let v = p.position.map(|n| n as f32);
        let q = camera.project(rect, v).0;
        let score = (pos.distance_sq(q), -camera.depth(v));
        if rect.contains(q) && score < best {
            best = score;
            nearest = Some(p);
        }
    }
    nearest
}

fn closest(a: Pos2, b: Pos2, point: Pos2) -> (f32, f32) {
    let v = b - a;
    let t = ((point - a).dot(v) / v.length_sq().max(f32::EPSILON)).clamp(0., 1.);
    (point.distance(a + t * v), t)
}

fn falloff(dist: f32, radius: f32, hardness: f32) -> f64 {
    let d = dist / radius;
    if d >= 1. {
        return 0.;
    }
    if d <= hardness {
        return 1.;
    }
    let t = f64::from((1. - d) / (1. - hardness));
    t * t * (3. - 2. * t)
}

// Blur the original weights on a coarse, depth-aware grid. The bounded
// neighbourhood avoids a quadratic pass over very dense silhouettes.
fn blur(sites: &mut [Site], pen: Pen) {
    let step = (pen.radius * 0.42).max(3.);
    let cell = |s: &Site| {
        let z = if pen.through {
            0
        } else {
            (s.depth / pen.depth).floor() as i32
        };
        (
            (s.pos.x / step).floor() as i32,
            (s.pos.y / step).floor() as i32,
            z,
        )
    };
    let mut grid = HashMap::new();
    for s in &*sites {
        let bin = grid.entry(cell(s)).or_insert((0., 0.));
        bin.0 += s.old;
        bin.1 += 1.;
    }
    for s in sites {
        let (x, y, z) = cell(s);
        let (mut sum, mut n) = (0., 0.);
        for i in -1..=1 {
            for j in -1..=1 {
                for k in -1..=1 {
                    if let Some(&(weights, count)) = grid.get(&(x + i, y + j, z.saturating_add(k)))
                    {
                        let influence = 1. / (1. + f64::from(i * i + j * j + k * k));
                        sum += weights * influence;
                        n += count * influence;
                    }
                }
            }
        }
        s.target = sum / n;
    }
}

pub(super) struct Stroke {
    pub layer: Brush,
    pub sites: Vec<Site>,
    pub tick: u32,
    pub rect: Rect,
    pub pen: Pen,
    last: Option<(Pos2, f32)>,
    coverage: HashMap<u32, f64>,
}

impl Stroke {
    pub fn new(
        layer: Brush,
        points: &[BrushPoint],
        camera: Camera,
        rect: Rect,
        tick: u32,
        pen: Pen,
    ) -> Self {
        let mut sites: Vec<_> = points
            .iter()
            .filter(|p| layer.matches(p))
            .filter_map(|p| {
                let world = p.position.map(|n| n as f32);
                let pos = camera.project(rect, world).0;
                rect.contains(pos).then(|| Site {
                    id: p.id,
                    pos,
                    depth: camera.depth(world),
                    old: layer.weight(p.id),
                    target: if pen.tool == Tool::Paint { 1. } else { 0. },
                })
            })
            .collect();
        if pen.tool == Tool::Smooth {
            blur(&mut sites, pen);
        }
        Self {
            layer,
            sites,
            tick,
            rect,
            pen,
            last: None,
            coverage: HashMap::new(),
        }
    }

    pub fn touched(&self) -> usize {
        self.coverage.len()
    }

    pub fn apply(&mut self, pointer: Option<Pos2>) {
        let Some(pos) = pointer.filter(|p| self.rect.contains(*p)) else {
            self.last = None;
            return;
        };
        if self.last.is_some_and(|(previous, _)| previous == pos) {
            return;
        }
        let z = self
            .sites
            .iter()
            .min_by(|a, b| {
                a.pos
                    .distance_sq(pos)
                    .total_cmp(&b.pos.distance_sq(pos))
                    .then_with(|| b.depth.total_cmp(&a.depth))
            })
            .map_or(0., |p| p.depth);
        let (from, depth) = self.last.replace((pos, z)).unwrap_or((pos, z));
        let pen = self.pen;
        for s in &self.sites {
            let (distance, t) = closest(from, pos, s.pos);
            if !pen.through && (s.depth - (depth + t * (z - depth))).abs() > pen.depth {
                continue;
            }
            let amount = falloff(distance, pen.radius, pen.hardness) * pen.strength;
            if amount <= 0. || amount <= self.coverage.get(&s.id).copied().unwrap_or_default() {
                continue;
            }
            let value = s.old + (s.target - s.old) * amount;
            if (value - s.old).abs() < 1e-7 {
                continue;
            }
            // A wildcard source may project the same address multiple times.
            self.coverage.insert(s.id, amount);
            if value < 1e-7
                && !self
                    .layer
                    .spans
                    .iter()
                    .any(|range| (range.first..=range.last).contains(&s.id))
            {
                self.layer.weights.remove(&s.id);
            } else {
                // An explicit zero is needed to erase part of a range.
                self.layer
                    .weights
                    .insert(s.id, (value * 1_000_000.).round() / 1_000_000.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    fn stroke(tool: Tool) -> Stroke {
        let points: Vec<_> = (0..10)
            .map(|i| BrushPoint {
                emitter: "lane".into(),
                id: i,
                position: [(f64::from(i) - 4.5) * 0.1, 0., 0.],
                ..Default::default()
            })
            .collect();
        let mut layer = Brush::from_point(&points[0]);
        layer.weights.insert(3, 1.);
        Stroke::new(
            layer,
            &points,
            Camera {
                pitch: 0.,
                yaw: 0.,
                ..Default::default()
            },
            Rect::from_min_size(Pos2::ZERO, vec2(800., 800.)),
            0,
            Pen {
                tool,
                radius: 25.,
                strength: 0.5,
                ..Default::default()
            },
        )
    }
    #[test]
    fn brush69_fast_and_slow_strokes_are_identical() {
        let mut quick = stroke(Tool::Paint);
        let mut slow = stroke(Tool::Paint);
        for i in [355., 445.] {
            quick.apply(Some(pos2(i, 400.)));
        }
        for i in 355..=445 {
            slow.apply(Some(pos2(i as f32, 400.)));
        }
        assert_eq!(quick.layer.weights, slow.layer.weights);
        assert_eq!(quick.touched(), 9);
        assert_eq!(quick.layer.weight(3), 1.);
        assert_eq!(quick.layer.weight(5), 0.5);
    }
    #[test]
    fn brush69_blur_and_boundary_falloff() {
        let mut s = stroke(Tool::Smooth);
        s.apply(Some(pos2(385., 400.)));
        assert!(s.layer.weight(3) < 1.);
        assert!(s.layer.weight(2) > 0.);
        assert_eq!(falloff(25., 25., 1.), 0.);
        assert_eq!(falloff(0., 25., 0.), 1.);
        assert_eq!(falloff(12.5, 25., 0.), 0.5);
    }

    #[test]
    fn brush69_behind_and_other_sources_are_untouched() {
        let front = BrushPoint {
            emitter: "fish".into(),
            id: 1,
            position: [0., 0., 1.],
            ..Default::default()
        };
        let mut rear = front.clone();
        rear.id = 2;
        rear.position[2] = -1.;
        let points = [
            rear,
            BrushPoint {
                emitter: "other".into(),
                id: 3,
                ..front.clone()
            },
            front.clone(),
        ];
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Default::default()
        };
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800., 800.));
        let source = Brush::from_point(&front);
        let hit = nearest(camera, rect, &points, Some(&source), rect.center(), 4.).unwrap();
        assert_eq!(hit.id, 1);
        for through in [false, true] {
            let mut s = Stroke::new(
                source.clone(),
                &points,
                camera,
                rect,
                0,
                Pen {
                    through,
                    ..Default::default()
                },
            );
            s.apply(Some(rect.center()));
            assert_eq!(s.layer.weight(1), 1.);
            assert_eq!(s.layer.weight(2), if through { 1. } else { 0. });
            assert_eq!(s.layer.weight(3), 0.);
        }
    }

    #[test]
    fn brush69_shared_material_copies_take_the_strongest_weight_once() {
        let point = BrushPoint {
            emitter: "fish".into(),
            id: 1,
            position: [0., 0., 0.],
            ..Default::default()
        };
        let points = [
            point.clone(),
            BrushPoint {
                position: [0.22, 0., 0.],
                ..point.clone()
            },
        ];
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ..Default::default()
        };
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800., 800.));
        let mut s = Stroke::new(
            Brush::from_point(&point),
            &points,
            camera,
            rect,
            0,
            Pen::default(),
        );
        s.apply(Some(rect.center()));
        assert_eq!(s.layer.weight(1), 1.);
        assert_eq!(s.touched(), 1);
    }
}
