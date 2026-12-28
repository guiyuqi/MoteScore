use super::{
    Stroke, Style, Vec3, add, between, cross, distance, dot, lerp, mul, scalar, sub, unit,
};
use anyhow::{Result, ensure};
use std::collections::BinaryHeap;

// Fixed subdivision per control span, independent of point count, LOD and
// playback rate. Adjacent duplicate controls never make a zero denominator.
pub(super) struct Path {
    rows: Vec<(f64, Vec3)>,
    pub length: f64,
    knots: Vec<f64>,
}

#[derive(Clone, Copy)]
pub(super) struct Anchor {
    pub arc: f64,
    pub position: Vec3,
    pub pin: bool,
    pub rank: usize,
    pub fill: bool,
}

impl Path {
    pub fn new(stroke: &Stroke) -> Self {
        let controls = &stroke.points;
        let n = controls.len();
        let control = |i: isize| {
            controls[if stroke.closed {
                i.rem_euclid(n as isize) as usize
            } else {
                i.clamp(0, n as isize - 1) as usize
            }]
        };
        let mut rows = vec![(0., controls[0])];
        let mut knots = Vec::new();
        let mut length = 0.;
        for i in 0..(n - 1 + usize::from(stroke.closed)) as isize {
            let [p, a, b, q] = [i - 1, i, i + 1, i + 2].map(control);
            let len = distance(a, b);
            if len <= 1e-10 {
                continue;
            }
            // Unit tangents limit overshoot when consecutive spans have
            // very different lengths (common for pen input).
            let h = mul(unit(sub(b, p)), len);
            let k = mul(unit(sub(q, a)), len);
            for step in 1..=32 {
                let u = step as f64 / 32.;
                let v = 1. - u;
                let cubic = add(
                    lerp(a, b, u * u * (3. - 2. * u)),
                    mul(sub(mul(h, v), mul(k, u)), u * v),
                );
                let point = if step == 32 {
                    b
                } else {
                    lerp(lerp(a, b, u), cubic, stroke.smooth)
                };
                let l = distance(rows.last().unwrap().1, point);
                if l > 1e-12 {
                    length += l;
                    rows.push((length, point));
                }
            }
            knots.push(length);
        }
        if length > 0. {
            for s in &mut knots {
                *s /= length;
            }
            for (s, _) in &mut rows {
                *s /= length
            }
        }
        Self {
            rows,
            length,
            knots,
        }
    }
    /// Only the discontinuity of the tangent at a control knot indicates a
    /// corner. A smooth, tightly curved line can still benefit from rotation.
    pub(super) fn corners(&self) -> impl Iterator<Item = f64> + '_ {
        self.knots.iter().copied().filter(|&s| {
            let n = self.rows.partition_point(|&(u, _)| u < s);
            if n == 0 || n + 1 >= self.rows.len() {
                return false;
            }
            let p = self.rows[n].1;
            dot(
                unit(sub(p, self.rows[n - 1].1)),
                unit(sub(self.rows[n + 1].1, p)),
            ) < 0.78
        })
    }
    pub fn at(&self, s: f64) -> Vec3 {
        between(&self.rows, s, lerp).unwrap()
    }
    pub fn frame(&self, s: f64, normal: Vec3, closed: bool) -> (Vec3, Vec3) {
        let f = |v: f64| self.at(if closed { v.rem_euclid(1.) } else { v });
        let t = unit(sub(f(s + 0.0002), f(s - 0.0002)));
        let mut u = unit(cross(normal, t));
        if u == [0.; 3] {
            let axis = if t[1].abs() < 0.8 {
                [0., 1., 0.]
            } else {
                [1., 0., 0.]
            };
            u = unit(cross(axis, t));
        }
        (u, unit(cross(t, u)))
    }

    // Priority subdivision always retains the previous prefix when quality
    // increases. Probe profile breaks as well as geometric bends. All ordering
    // keys are integral to keep equal-length ties reproducible across hosts.
    fn next(&self, style: &Style, a: f64, b: f64) -> (u64, u64, u64, u64) {
        let [pa, pb] = [a, b].map(|s| self.at(s));
        let [wa, wb] = [a, b].map(|s| scalar(&style.width, s, 0.));
        let [ga, gb] = [a, b].map(|s| scalar(&style.grain, s, 1.));
        let color = |s| between(&style.colors, s, lerp).unwrap_or_default();
        let [ca, cb] = [a, b].map(color);
        let mut split = 0.5;
        let mut best = 0.;
        let span = b - a;
        let length = self.length * span;
        let mut test = |u: f64| {
            if !(0.14..=0.86).contains(&u) {
                return;
            }
            let s = a + span * u;
            let bend = distance(lerp(pa, pb, u), self.at(s));
            let difference = distance(lerp(ca, cb, u), color(s));
            let width = (scalar(&style.width, s, 0.) - (wa + (wb - wa) * u)).abs();
            let grain = (scalar(&style.grain, s, 1.) - (ga + (gb - ga) * u)).abs();
            let error = 3. * bend + width + length * (difference + 0.25 * grain).min(2.);
            let importance = error * (0.85 + 0.6 * u * (1. - u));
            if importance > best + length * 1e-8 {
                best = importance;
                split = u;
            }
        };
        for i in 1..8 {
            test(i as f64 / 8.)
        }
        let first = self.knots.partition_point(|k| *k <= a);
        for s in self.knots[first..].iter().copied().take_while(|k| *k < b) {
            test((s - a) / span);
        }
        for s in style
            .width
            .iter()
            .chain(&style.grain)
            .map(|k| k.0)
            .chain(style.colors.iter().map(|k| k.0))
        {
            if s > a && s < b {
                test((s - a) / span)
            }
        }
        let priority = ((length + best) / self.length * 1e13).round() as u64;
        (
            priority,
            a.to_bits(),
            b.to_bits(),
            (a + span * split).to_bits(),
        )
    }

    pub fn samples(&self, stroke: &Stroke, budget: usize) -> Result<Vec<Anchor>> {
        let mut pins = vec![0., 1.];
        pins.extend(stroke.protect.iter().copied());
        pins.sort_by(f64::total_cmp);
        pins.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let used = pins.len() - usize::from(stroke.closed);
        ensure!(
            used <= budget,
            "笔触预算不足，至少需 {} 点以保留端点和保护位置",
            used + stroke.write.tip
        );
        let mut arcs: Vec<_> = pins.iter().copied().take(used).map(|s| (s, true)).collect();
        if stroke.write.direction == super::Direction::Center
            && arcs.len() < budget
            && !pins.contains(&0.5)
        {
            arcs.push((0.5, true));
            pins.push(0.5);
            pins.sort_by(f64::total_cmp);
        }
        let boundary = if stroke.fill {
            budget.saturating_sub(budget / 3).max(arcs.len().max(3))
        } else {
            budget
        };
        let mut queue = BinaryHeap::new();
        for pair in pins.windows(2) {
            queue.push(self.next(&stroke.style, pair[0], pair[1]));
        }
        while arcs.len() < boundary {
            let (_, a, b, s) = queue.pop().unwrap();
            let [a, b, s] = [a, b, s].map(f64::from_bits);
            arcs.push((s, false));
            queue.push(self.next(&stroke.style, a, s));
            queue.push(self.next(&stroke.style, s, b));
        }
        let mut result: Vec<_> = arcs
            .into_iter()
            .enumerate()
            .map(|(rank, (arc, pin))| Anchor {
                arc,
                position: self.at(arc),
                pin,
                rank,
                fill: false,
            })
            .collect();
        if result.len() < budget {
            self.interior(stroke.normal, budget, &mut result)?;
        }
        Ok(result)
    }

    // Odd-even scanline intervals allow concave outlines. Keep the original
    // 3D intersections to interpolate a depth for each interior point.
    fn interior(&self, normal: Vec3, budget: usize, points: &mut Vec<Anchor>) -> Result<()> {
        let n = unit(normal);
        let x = unit(cross(
            n,
            if n[1].abs() < 0.8 {
                [0., 1., 0.]
            } else {
                [1., 0., 0.]
            },
        ));
        let y = unit(cross(n, x));
        let rows: Vec<_> = (0..=512)
            .map(|i| {
                let p = self.at(i as f64 / 512.);
                (dot(p, y), p)
            })
            .collect();
        let bounds = rows
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], r| {
                [a.min(r.0), b.max(r.0)]
            });
        let mut spans = Vec::new();
        let mut length = 0.;
        for row in 0..128 {
            let cut = bounds[0] + (bounds[1] - bounds[0]) * (row as f64 + 0.5) / 128.;
            let mut hits = vec![];
            for edge in rows.windows(2) {
                let ((a, p), (b, q)) = (edge[0], edge[1]);
                if (a <= cut) != (b <= cut) {
                    let pt = lerp(p, q, (cut - a) / (b - a));
                    hits.push((dot(x, pt), pt));
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            for pair in hits.as_chunks::<2>().0 {
                let w = pair[1].0 - pair[0].0;
                if w > 1e-9 {
                    length += w;
                    spans.push((length, pair[0].1, pair[1].1));
                }
            }
        }
        ensure!(!spans.is_empty(), "轮廓沿当前法向投影后没有可填充面积");
        for i in 1..=budget - points.len() {
            let arc = (i as f64 * 0.6180339887498949).fract();
            let j = spans
                .partition_point(|(u, _, _)| *u < length * arc)
                .min(spans.len() - 1);
            let (_, a, b) = spans[j];
            let position = lerp(a, b, (i as f64 * 0.41421356237309503).fract());
            points.push(Anchor {
                arc,
                position,
                rank: points.len(),
                pin: false,
                fill: true,
            });
        }
        Ok(())
    }
}
