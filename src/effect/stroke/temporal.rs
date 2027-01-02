//! Temporal sampling is a presentation pass. Admission, particle sizes,
//! physical origins and material IDs belong to the original fixed stroke.
use super::*;
use crate::effect::{Effect, PROTECTED_INDEX, Site, cadence::projection::Guide, focus};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemporalMode {
    #[default]
    Fixed,
    Interleave,
    Progressive,
    Smart,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Temporal {
    pub mode: TemporalMode,
    pub phases: usize,
    pub continuity: f64,
    pub persistence: f64,
    pub compensation: f64,
    pub corners: bool,
    pub preserve_gaps: bool,
    pub stable_color: bool,
    pub gaps: Vec<[f64; 2]>,
}

impl Default for Temporal {
    fn default() -> Self {
        Self {
            mode: TemporalMode::Fixed,
            phases: 3,
            continuity: 0.8,
            persistence: 0.6,
            compensation: 0.8,
            corners: true,
            preserve_gaps: true,
            stable_color: true,
            gaps: Vec::new(),
        }
    }
}
impl Temporal {
    pub(super) fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (2..=6).contains(&self.phases)
                && [self.continuity, self.persistence, self.compensation]
                    .into_iter()
                    .all(|v| (0.0..=1.).contains(&v)),
            "时域采样需要 2 到 6 个相位，连续性、余辉和运动补偿范围为 0 到 1"
        );
        ensure!(
            self.gaps.len() <= 32 && self.gaps.iter().all(|&[a, b]| 0. <= a && a < b && b <= 1.),
            "笔触留白最多 32 段，每段需要 0 ≤ 起点 < 终点 ≤ 1"
        );
        Ok(())
    }
    pub(super) fn blank(&self, s: f64) -> bool {
        self.gaps
            .iter()
            .any(|&[a, b]| a - 1e-9 <= s && s <= b + 1e-9)
    }
}

#[derive(Default)]
pub(in crate::effect) struct Plan {
    pub rows: Vec<Vec<Change>>,
}

pub(in crate::effect) struct Change {
    pub output: usize,
    pub arc: f64,
    source: usize,
    pub delta: Vec3,
    pub color: Option<Vec3>,
    gain: f64,
}

impl Change {
    pub(in crate::effect) fn tint(&self, before: bool) -> Option<Vec3> {
        self.color.map(|rgb| {
            if before {
                rgb
            } else {
                rgb.map(|v| (v * self.gain).clamp(0., 1.))
            }
        })
    }
}

impl Plan {
    pub(in crate::effect) fn apply(&self, tick: u32, sites: &mut [Site<'_>], before: bool) {
        let Some(row) = self.rows.get(tick as usize) else {
            return;
        };
        for c in row {
            let site = &mut sites[if before { c.source } else { c.output }];
            site.position = add(site.position, c.delta);
            if let Some(color) = c.tint(before) {
                site.dust.color = color;
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Cell {
    left: usize,
    right: usize,
    corner: Option<f64>,
}

#[derive(Clone, Copy)]
struct Hit {
    tick: u32,
    center: Vec3,
    position: Vec3,
    size: f64,
    arc: f64,
}

#[derive(Default)]
struct History {
    last: Vec<Hit>,
    count: usize,
}

struct Sampler<'a> {
    emitter: &'a crate::effect::EmitterIR,
    pen: &'a Baked,
    vision: Option<&'a focus::vision::Plan>,
    cells: Vec<Option<Cell>>,
    previous: HashMap<usize, History>,
}

impl<'a> Sampler<'a> {
    fn new(
        emitter: &'a crate::effect::EmitterIR,
        pen: &'a Baked,
        vision: Option<&'a focus::vision::Plan>,
    ) -> Self {
        // Consecutive material anchors bound each cell. Even a disabled
        // anchor delimits a dry brush mark when preserve_gaps is enabled.
        let config = &pen.temporal;
        let mut edge: Vec<_> = (0..pen.samples.len())
            .filter(|&i| {
                pen.ids[i] < 8192
                    && (config.preserve_gaps || pen.samples[i].enabled || pen.samples[i].pin)
            })
            .collect();
        edge.sort_by(|&a, &b| pen.samples[a].s.total_cmp(&pen.samples[b].s));
        let mut cells = vec![None; pen.samples.len()];
        for (k, &i) in edge.iter().enumerate() {
            if pen.samples[i].pin || !pen.samples[i].enabled || k == 0 {
                continue;
            }
            let left = edge[k - 1];
            let right = edge.get(k + 1).copied().unwrap_or(edge[0]);
            cells[i] = Some(Cell {
                left,
                right,
                corner: None,
            });
        }
        if config.corners {
            for s in pen.path.corners() {
                let pos = edge.partition_point(|&i| pen.samples[i].s < s);
                if let Some(i) = [pos.wrapping_sub(1), pos]
                    .into_iter()
                    .filter_map(|k| edge.get(k).copied())
                    .min_by(|&a, &b| {
                        (s - pen.samples[a].s)
                            .abs()
                            .total_cmp(&(s - pen.samples[b].s).abs())
                    })
                    && let Some(cell) = &mut cells[i]
                    && cell.corner.is_none_or(|old| {
                        (old - pen.samples[i].s).abs() > (s - pen.samples[i].s).abs()
                    })
                {
                    cell.corner = Some(s);
                }
            }
        }
        Self {
            emitter,
            pen,
            vision,
            cells,
            previous: HashMap::new(),
        }
    }

    // Sample the original spline, preserving the slot's edge/scatter offset.
    // Interpolate already solved skinning displacement in the current pose.
    // Never solve IK again or feed temporal coordinates into physical emitters.
    fn displacement(&self, t: u32, i: usize, j: usize, u: f64, f: f64) -> Vec3 {
        let pen = self.pen;
        let s = pen.samples[i].s;
        let mut delta = sub(pen.path.at(u), pen.path.at(s));
        if let Some(frame) = pen.frames.get(t as usize) {
            let shift = |k: usize| sub(frame.dots[k], self.emitter.geometry.samples[k].base);
            delta = add(delta, mul(sub(shift(j), shift(i)), f));
        }
        sub(pen.pose(delta, u, t), pen.pose([0.; 3], s, t))
    }

    fn permitted(&self, s: f64, u: f64, tick: u32) -> bool {
        let pen = self.pen;
        let a = s.min(u);
        let b = s.max(u);
        pen.write.direction.phase(u) <= pen.write.progress(tick) + 1e-9
            && !pen
                .temporal
                .gaps
                .iter()
                .any(|&[x, y]| x - 1e-9 <= b && y + 1e-9 >= a)
            && (!pen.temporal.preserve_gaps
                || (scalar(&pen.style.density, u, 1.) > 0.
                    && !pen
                        .style
                        .density
                        .iter()
                        .any(|&(k, d)| d == 0. && a <= k && k <= b)))
    }

    fn choose(
        &self,
        t: u32,
        slot: usize,
        cell: Cell,
        site: &Site<'_>,
        map: Guide,
        center: Vec3,
    ) -> (f64, Vec3) {
        let pen = self.pen;
        let cfg = &pen.temporal;
        let local = self
            .emitter
            .clock
            .as_ref()
            .and_then(|c| c.at(t))
            .unwrap_or(t);
        let n = pen.samples.len();
        let i = slot % n;
        let s = pen.samples[i].s;
        let left = pen.samples[cell.left].s;
        let right = if pen.closed && pen.samples[cell.right].s == 0. {
            1.
        } else {
            pen.samples[cell.right].s
        };
        let fixed = (s, [0.; 3]);
        let sample = |u: f64| {
            let (j, span) = if u < s {
                (cell.left, s - left)
            } else {
                (cell.right, right - s)
            };
            if span <= 1e-10 || (u - s).abs() <= 1e-10 || !self.permitted(s, u, local) {
                return fixed;
            }
            (
                u,
                map.vector(self.displacement(local, i, j, u, (u - s).abs() / span)),
            )
        };
        if let Some(corner) = cell.corner {
            return sample(corner);
        }
        // Preserve the moving front even when the author used glow only.
        let progress = pen.write.progress(local);
        if progress < 1.
            && pen.write.tip == 0
            && [left, right]
                .into_iter()
                .any(|u| pen.write.direction.phase(u) > progress + 1e-9)
        {
            return fixed;
        }
        let Some(history) = self.previous.get(&slot) else {
            return fixed;
        };
        let last = history.last.last().unwrap();
        let phase = history.count % cfg.phases;
        let smart = cfg.mode == TemporalMode::Smart;
        let mut reach = 0.62 + 0.38 * cfg.continuity;
        if smart {
            // Compare two poses of the same material. Measuring the previous
            // *shifted* position would mistake interleaving for motion.
            let motion = distance(last.center, center);
            let scale = (last.size + site.dust.scale) * 0.5;
            let travel = motion / (0.035 + 0.23 * scale);
            reach *= (1. - cfg.compensation * travel).clamp(0., 1.);
        }
        let point = |phase: usize, reach: f64| {
            let f = phase.div_ceil(2) as f64 / cfg.phases as f64;
            let side = if phase.is_multiple_of(2) { left } else { right };
            sample(s + (side - s) * f.min(0.48) * reach)
        };
        if cfg.mode == TemporalMode::Interleave {
            return point(phase, reach);
        }

        // In a sparse schedule, old dots may have died before the next
        // emission. Use native scale and actual age, never a tick modulus.
        let remaining = |hit: &Hit| {
            self.vision.map_or_else(
                || focus::survival(site.dust.kind, hit.size, t - hit.tick),
                |v| v.dust_survival(hit.size, t - hit.tick),
            )
        };
        let trust = remaining(last) * cfg.persistence;
        if trust <= 1e-6 || reach <= 1e-6 {
            return fixed;
        }
        reach *= (trust * 2.).min(1.);
        let span = (right - left) * 0.5;
        if span < 1e-10 {
            return fixed;
        }
        let mut best = fixed;
        let mut score = f64::NEG_INFINITY;
        let mut previous = Vec::with_capacity(cfg.phases * 3);
        for k in [i, cell.left, cell.right] {
            if let Some(neighbor) = self.previous.get(&(slot - i + k)) {
                for &hit in &neighbor.last {
                    if hit.tick == t {
                        continue;
                    }
                    let live = remaining(&hit);
                    if live > 0. {
                        previous.push((hit, live));
                    }
                }
            }
        }
        let world_span = distance(
            sample(s + (right - s) * 0.45).1,
            sample(s + (left - s) * 0.45).1,
        ) / 0.9;
        // Prefer a hole in surviving coverage to another coat on a bright
        // point. One missed sample cannot increase the next tick's quota.
        for p in 0..cfg.phases {
            let (u, delta) = point(p, reach);
            let candidate = add(center, delta);
            let mut overlap = 0.;
            for &(hit, live) in &previous {
                let arc = (u - hit.arc).abs();
                let arc = if pen.closed { arc.min(1. - arc) } else { arc };
                let mut gap = arc / span;
                if smart && world_span > 1e-8 {
                    // Expected dust centroid drift, matching vision/screen.
                    let mut pos = hit.position;
                    pos[1] += 0.25 * (1. - libm::pow(0.96, (t - hit.tick) as f64));
                    let world_gap = distance(pos, candidate) / world_span;
                    gap += (world_gap - gap) * cfg.compensation;
                }
                let width = (0.32 + 0.26 * cfg.continuity) / cfg.phases as f64;
                overlap += live / (1. + (gap / width).powi(2));
            }
            let bias = if p == phase { 0.045 } else { 0. };
            let merit = bias
                - cfg.persistence * overlap
                - (1. - cfg.continuity) * 0.18 * (s - u).abs() / span;
            if merit > score + 1e-10 {
                best = (u, delta);
                score = merit;
            }
        }
        best
    }
}

impl Effect {
    pub(in crate::effect) fn prepare_temporal(
        &mut self,
        frozen: Option<&crate::effect::cadence::Frozen>,
    ) -> Result<()> {
        let vision = self.focus.as_ref().and_then(|p| p.vision.as_ref());
        let mut layers = HashMap::new();
        let mut active = vec![false; self.duration as usize];
        for emitter in &self.emitters {
            if let Some(pen) = &emitter.geometry.stroke
                && pen.temporal.mode != TemporalMode::Fixed
                && emitter.show_source()
            {
                emitter.each_tick(self.duration, |t| active[t as usize] = true);
                if let Some(extra) = &emitter.pulses {
                    for &t in extra.keys() {
                        active[t as usize] = true;
                    }
                }
                layers.insert(emitter.id.as_str(), Sampler::new(emitter, pen, vision));
            }
        }
        if layers.is_empty() {
            return Ok(());
        }
        ensure!(
            self.counts.total <= 1_000_000,
            "时域采样上限为一百万条命令，请减少采样或缩短作品"
        );
        let mut plan = Plan {
            rows: (0..self.duration).map(|_| vec![]).collect(),
        };
        for t in (0..self.duration).filter(|&t| active[t as usize]) {
            let offset = self.offset(t);
            let (sites, direct) = self.material_frame(t)?;
            let mut locks = vision.map(|p| p.temporal_locks(t));
            let mut admitted = Vec::new();
            let mut current = None;
            for (output, site) in sites.iter().enumerate() {
                let (locked, painted) = locks.as_mut().and_then(Iterator::next).unwrap_or_default();
                let source = self.focus_origin(t, output);
                let Ok(slot) = direct.binary_search_by_key(&source, |s| s.ordinal) else {
                    continue;
                };
                if direct[slot].edited {
                    continue;
                }
                let Some(layer) = layers.get(site.emitter) else {
                    continue;
                };
                let pen = layer.pen;
                let slot = (site.index & !PROTECTED_INDEX) as usize;
                let n = pen.samples.len();
                let copy = (slot / n) as u32;
                let i = slot % n;
                if locked || copy >= layer.emitter.placement.copies() {
                    continue;
                }
                let Some(cell) = layer.cells[i] else { continue };
                let key = (site.emitter, copy);
                let map = match current {
                    Some((k, m)) if k == key => m,
                    _ => {
                        let m = Guide::new(self, layer.emitter, copy, t, false);
                        current = Some((key, m));
                        m
                    }
                };
                let center = add(site.position, offset);
                // Moving births changes the phase counter for a material slot.
                // Preserve the reference phase on protected arcs and after
                // the work range, even when its output ordinal has changed.
                let fixed = frozen
                    .and_then(|p| p.get(site.emitter))
                    .and_then(|layer| layer.get(&(t, i)));
                let local = layer
                    .emitter
                    .clock
                    .as_ref()
                    .and_then(|c| c.at(t))
                    .unwrap_or(t);
                let (arc, mut delta) = layer.choose(t, slot, cell, site, map, center);
                if let Some((exact, _, _)) = fixed {
                    delta = *exact;
                }
                let position = add(center, delta);
                admitted.push((
                    site.emitter,
                    slot,
                    Hit {
                        tick: t,
                        center,
                        position,
                        size: site.dust.scale,
                        arc,
                    },
                ));
                if fixed.is_none() && arc == pen.samples[i].s {
                    continue;
                }
                ensure!(
                    position
                        .into_iter()
                        .zip(offset)
                        .all(|(v, d)| v.abs() <= 30_000_000. && (v - d).abs() <= 30_000_000.),
                    "时域采样位置超出世界坐标范围"
                );
                let color = if let Some((_, color, _)) = fixed {
                    *color
                } else if !pen.temporal.stable_color && !painted && !pen.style.colors.is_empty() {
                    let mut dust = site.dust;
                    pen.paint(local, i, arc, &mut dust);
                    dust = layer.emitter.finish.map_or(dust, |f| f.paint(dust));
                    if let Some(m) = layer.emitter.modulation.get(t as usize) {
                        dust = m.paint(dust);
                    }
                    if dust.kind.tint()
                        && let Some(p) = self.placements.get(site.emitter)
                    {
                        dust.color = p.at(t).tint_color(dust.color);
                    }
                    Some(dust.color)
                } else {
                    None
                };
                plan.rows[t as usize].push(Change {
                    output,
                    arc: fixed.map_or(arc, |(_, _, s)| s.unwrap_or(pen.samples[i].s)),
                    source,
                    delta,
                    color,
                    gain: self
                        .focus
                        .as_ref()
                        .map_or(1., |p| p.temporal_gain(t, source)),
                });
            }
            // Publish the complete birth batch together so sample order
            // cannot change the history seen by a neighboring cell.
            for (id, slot, hit) in admitted {
                let layer = layers.get_mut(id).unwrap();
                let history = layer.previous.entry(slot).or_default();
                history.count += 1;
                if history.last.len() >= layer.pen.temporal.phases - 1 {
                    history.last.remove(0);
                }
                history.last.push(hit);
            }
        }
        if let Some(p) = self.focus.as_mut().and_then(|p| p.vision.as_mut()) {
            p.temporal_update(&plan);
        }
        self.temporal = plan;
        Ok(())
    }
}
