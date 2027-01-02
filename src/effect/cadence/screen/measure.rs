//! Reference polylines stay in world space. At each exposure we project both
//! the line and previous grains through *that tick's* camera.
use super::{Metrics, Settings, camera::Projection, survival};
use crate::effect::{
    Effect, EmitterIR, PROTECTED_INDEX, Vec3,
    cadence::{
        motion::Sample,
        projection::{self, Guide},
    },
};
use anyhow::Result;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Dot {
    pub position: Vec3,
    pub scale: f64,
}
pub(super) type Births = Vec<BTreeMap<usize, Dot>>;
pub(super) fn births(fx: &Effect, layers: &BTreeMap<&str, usize>) -> Result<Vec<Births>> {
    let mut result = vec![vec![BTreeMap::new(); fx.duration as usize]; layers.len()];
    for t in 0..fx.duration {
        let (mut sites, slots) = fx.material_frame(t)?;
        if fx.contacts.is_none() {
            fx.temporal.apply(t, &mut sites, false);
        }
        let offset = fx.offset(t);
        for (out, site) in sites.iter().enumerate() {
            let Some(&layer) = layers.get(site.emitter) else {
                continue;
            };
            if slots
                .binary_search_by_key(&fx.focus_origin(t, out), |s| s.ordinal)
                .is_err()
            {
                continue;
            }
            result[layer][t as usize].insert(
                (site.index & !PROTECTED_INDEX) as usize,
                Dot {
                    position: std::array::from_fn(|i| site.position[i] + offset[i]),
                    scale: site.dust.scale,
                },
            );
        }
    }
    Ok(result)
}

struct Probe {
    p: Vec3,
    arc: [f64; 2],
    length: f64,
    hits: u32,
    key: u32,
}
struct View {
    camera: usize,
    map: Projection,
    weight: f64,
    probes: Vec<Probe>,
}
#[derive(Default)]
pub(super) struct Row {
    views: Vec<View>,
    total: f64,
    threshold: f64,
}
pub(super) fn index(e: &EmitterIR, slot: usize) -> usize {
    e.geometry.order.get(slot).copied().unwrap_or(slot)
}
impl Row {
    pub fn build(
        fx: &Effect,
        e: &EmitterIR,
        sample: &Sample,
        marks: &[(f64, bool, usize)],
        t: u32,
        c: &Settings,
    ) -> Self {
        Self::build_copy(fx, e, sample, marks, t, c, None)
    }
    pub(super) fn build_copy(
        fx: &Effect,
        e: &EmitterIR,
        sample: &Sample,
        marks: &[(f64, bool, usize)],
        t: u32,
        c: &Settings,
        copy: Option<u32>,
    ) -> Self {
        let pen = e.geometry.stroke.as_ref().unwrap();
        let map = Guide::new(fx, e, copy.unwrap_or(0), t, copy.is_some());
        let local = projection::local(e, t, fx.duration);
        let mut nodes: Vec<_> = sample
            .order
            .iter()
            .map(|&slot| index(e, slot))
            .filter(|&i| pen.ids[i] < 8192)
            .map(|i| (marks[i].0, map.point(e.local_point(local, i))))
            .collect();
        nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
        if nodes.len() >= 3
            && pen.cadence_closed(
                local,
                e.sampling.reveal.at(local),
                nodes[0].0,
                nodes.last().unwrap().0,
            )
        {
            nodes.push((1., nodes[0].1))
        }
        let edges: Vec<_> = nodes
            .windows(2)
            .filter(|pair| pen.connects(pair[0].0, pair[1].0))
            .collect();
        let mut row = Self {
            threshold: c.gap_px,
            ..Self::default()
        };
        for (camera, cam) in c.cameras.iter().enumerate().filter(|(_, c)| c.weight > 0.) {
            let map = cam.at(t, fx.duration);
            let mut probes = vec![];
            for pair in &edges {
                let (a, x) = pair[0];
                let (b, y) = pair[1];
                let (Some(p), Some(q)) = (map.project(x), map.project(y)) else {
                    continue;
                };
                let length = (p[0] - q[0]).hypot(p[1] - q[1]);
                if length < c.min_px {
                    continue;
                }
                // Bounded quadrature; use perspective-correct arc coordinates.
                let n = ((length / (c.spacing_px * 0.4)).ceil() as usize)
                    .clamp(1, (96 / edges.len()).max(2));
                let arc = |h: f64| a + (b - a) * h * p[2] / ((1. - h) * q[2] + h * p[2]);
                for j in 0..n {
                    let u = (j as f64 + 0.5) / n as f64;
                    let xy = std::array::from_fn(|k| p[k] + u * (q[k] - p[k]));
                    if !(0.0..1280.).contains(&xy[0]) || !(0.0..720.).contains(&xy[1]) {
                        continue;
                    }
                    let s = arc(u);
                    let mut key = 0;
                    let mut blank = false;
                    for (i, r) in c.rules.iter().enumerate() {
                        if r.strength > 0.
                            && r.start <= t
                            && (r.end == 0 || t < r.end)
                            && r.arc[0] <= s
                            && s <= r.arc[1]
                        {
                            if r.action == super::Action::Blank {
                                blank = true;
                                break;
                            }
                            if r.action == super::Action::Essential {
                                key |= 1 << i;
                            }
                        }
                    }
                    if blank {
                        continue;
                    }
                    let len = length / n as f64;
                    probes.push(Probe {
                        p: xy,
                        arc: [arc(j as f64 / n as f64), arc((j + 1) as f64 / n as f64)],
                        length: len,
                        hits: 0,
                        key,
                    });
                    row.total += len * cam.weight;
                }
            }
            if !probes.is_empty() {
                row.views.push(View {
                    camera,
                    map,
                    weight: cam.weight,
                    probes,
                });
            }
        }
        row
    }
    // Sample matching material coordinates in each reference view. Screen
    // travel includes a moving camera, but ignores points clipped in either frame.
    pub fn travel(&self, prev: &Self) -> f64 {
        let mut distance = 0.;
        let mut weight = 0.;
        for v in &self.views {
            let Some(old) = prev.views.iter().find(|a| a.camera == v.camera) else {
                continue;
            };
            let mut cursor = 0;
            for p in &v.probes {
                let s = (p.arc[0] + p.arc[1]) * 0.5;
                while cursor < old.probes.len() && old.probes[cursor].arc[1] < s {
                    cursor += 1;
                }
                let Some(q) = old.probes.get(cursor) else {
                    break;
                };
                if q.arc[0] > s {
                    continue;
                }
                let w = v.weight * p.length;
                distance += w * (p.p[0] - q.p[0]).hypot(p.p[1] - q.p[1]);
                weight += w;
            }
        }
        distance / weight.max(1e-9)
    }
    fn cover(&mut self, mut dot: Dot, c: &Settings, age: u32, life: f64, change: i32) -> f64 {
        if life <= 0. {
            return 0.;
        }
        dot.position[1] += 0.003 * age as f64;
        let mut gain = 0.;
        for view in &mut self.views {
            let Some([x, y, z]) = view.map.project(dot.position) else {
                continue;
            };
            let grain = dot.scale * 0.05 * view.map.focal / z;
            if grain < c.min_px {
                continue;
            }
            let radius2 = ((c.radius_px.max(grain) + c.spacing_px * 0.25) * life.sqrt()).powi(2);
            for p in &mut view.probes {
                if (p.p[0] - x).powi(2) + (p.p[1] - y).powi(2) > radius2 {
                    continue;
                }
                if p.hits == u32::from(change < 0) {
                    gain += p.length * view.weight;
                }
                if change.abs() == 1 {
                    p.hits = p.hits.saturating_add_signed(change);
                }
            }
        }
        gain
    }
    pub fn metrics(&self) -> Metrics {
        if self.total <= 0. {
            return Metrics::default();
        }
        let mut m = Metrics {
            active: true,
            ..Metrics::default()
        };
        for v in &self.views {
            let (mut keys, mut covered, mut any) = (0u32, 0u32, false);
            let (mut start, mut end, mut size) = (0., -1., 0.);
            for p in &v.probes {
                keys |= p.key;
                if p.hits > 0 {
                    any = true;
                    covered |= p.key;
                    size = 0.;
                    continue;
                }
                if size == 0. || f64::abs(p.arc[0] - end) > 1e-7 {
                    start = p.arc[0];
                    size = 0.;
                }
                end = p.arc[1];
                size += p.length;
                m.after += p.length * v.weight;
                if size > m.longest_px {
                    m.camera = v.camera;
                    m.arc = [start, end];
                    m.longest_px = size;
                }
            }
            m.vanished |= !any || keys & !covered != 0;
        }
        m.after = (m.after / self.total).min(1.);
        m.before = m.after;
        m
    }
    // Measure missing material, not absolute pixels, across successive
    // exposures. Clipping, lifted ink and cuts reset the corresponding bins.
    fn step(&self, age: &mut [[u32; 64]; 6]) -> u32 {
        let mut visible = [0u64; 6];
        for v in &self.views {
            let (mut pending, mut size, mut end) = (0u64, 0., -1.);
            for p in &v.probes {
                if p.hits > 0 || f64::abs(p.arc[0] - end) > 1e-7 {
                    pending = 0;
                    size = 0.;
                }
                if p.hits > 0 {
                    continue;
                }
                end = p.arc[1];
                size += p.length;
                let a = ((p.arc[0] * 64.).ceil() as u32).min(63);
                let b = ((p.arc[1] * 64.).floor() as u32).clamp(a + 1, 64);
                pending |= (u64::MAX << a) & (u64::MAX >> (64 - b));
                if size >= self.threshold {
                    visible[v.camera] |= pending;
                }
            }
        }
        let mut oldest = 0;
        for (i, row) in age.iter_mut().enumerate() {
            let mut mask = visible[i];
            if mask == 0 {
                row.fill(0);
                continue;
            }
            for count in row {
                *count = if mask & 1 == 1 { *count + 1 } else { 0 };
                oldest = oldest.max(*count);
                mask >>= 1;
            }
        }
        oldest
    }
    pub fn timeline(rows: &[Self], looping: bool) -> Vec<Metrics> {
        let mut age = [[0; 64]; 6];
        if looping {
            for row in rows {
                row.step(&mut age);
            }
        }
        rows.iter()
            .map(|row| {
                let mut m = row.metrics();
                m.missing_ticks = row.step(&mut age).min(rows.len() as u32);
                m.original_px = m.longest_px;
                m
            })
            .collect()
    }

    // Find a material coordinate at a fraction of the projected arc length.
    // In perspective this differs from averaging the two material indices.
    pub fn split(&self, m: &Metrics, fraction: f64) -> f64 {
        if let Some(view) = self.views.iter().find(|v| v.camera == m.camera) {
            let mut remaining = m.longest_px * fraction;
            for p in &view.probes {
                if p.arc[0] + 1e-7 < m.arc[0] || p.arc[1] > m.arc[1] + 1e-7 {
                    continue;
                }
                if remaining <= p.length {
                    return p.arc[0] + (p.arc[1] - p.arc[0]) * remaining / p.length;
                }
                remaining -= p.length;
            }
        }
        (m.arc[0] + m.arc[1]) * 0.5
    }
    pub fn clear(&mut self) {
        for v in &mut self.views {
            for p in &mut v.probes {
                p.hits = 0;
            }
        }
    }
}
// ±1 commits/removes a projected footprint, ±2 measures marginal gain/loss.
pub(super) fn footprint(
    fx: &Effect,
    rows: &mut [Row],
    c: &Settings,
    forecast: u32,
    t: usize,
    dot: Dot,
    change: i32,
) -> f64 {
    let mut gain = 0.;
    for age in 0..=forecast.min(fx.duration - 1) {
        let time = t + age as usize;
        if !fx.looping && time >= rows.len() {
            break;
        }
        let life = survival(fx, dot.scale, age);
        gain += rows[time % rows.len()].cover(dot, c, age, life, change) / (1. + f64::from(age));
    }
    gain
}
