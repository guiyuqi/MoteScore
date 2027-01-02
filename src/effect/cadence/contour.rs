//! Contour mode keeps a common material reference for both schedules. Candidate
//! masks are cached per birth and future tick; edits only revisit that horizon.
use super::projection::{self, Guide};
use super::{Block, Effect, Settings, View, motion::Sample};
use crate::effect::{PROTECTED_INDEX, Vec3, focus};
use anyhow::Result;
use serde::Serialize;
mod exchange;
mod geometry;
use geometry::{Mask, Ribbon, Trace};

/// Fractions of the world, front (XY), side (ZY), and top (XZ) arc.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq)]
pub struct Coverage {
    pub gap: [f64; 4],
    pub longest: [f64; 4],
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ContourFrame {
    pub before: Coverage,
    pub after: Coverage,
    pub donated: u32,
    pub received: u32,
    pub risk: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Transfer {
    pub from: u32,
    pub to: u32,
    pub count: u32,
    pub gain: f64,
    pub cost: f64,
}

#[derive(Debug, Default, Serialize)]
pub struct Contour {
    pub frames: Vec<ContourFrame>,
    pub transfers: Vec<Transfer>,
    pub guarded: usize,
}

type Pulse = Vec<Mask>;
struct Spot {
    slot: usize,
    mask: Pulse,
}

pub(super) struct Model {
    id: String,
    layer: usize,
    copies: usize,
    cfg: Settings,
    horizon: usize,
    looping: bool,
    lines: Vec<Vec<Ribbon>>,
    choices: Vec<Vec<Spot>>,
    stage: Vec<Pulse>,
    actual: Vec<Coverage>,
    baseline: Vec<Coverage>,
    guarded: usize,
    operations: usize,
}

impl Coverage {
    fn worst(self) -> f64 {
        self.longest.iter().copied().fold(0., f64::max)
    }
    fn loss(self, cfg: &Settings) -> f64 {
        let aspect = |i: usize| 0.65 * self.gap[i] + 0.35 * self.longest[i];
        let world = aspect(0);
        match cfg.view {
            View::Balanced => 0.4 * world + 0.2 * (aspect(1) + aspect(2) + aspect(3)),
            View::Worst => (1..4).map(aspect).fold(world, f64::max),
            View::Front => 0.25 * world + 0.75 * aspect(1),
            View::Side => 0.25 * world + 0.75 * aspect(2),
            View::Top => 0.25 * world + 0.75 * aspect(3),
        }
    }
}

impl Model {
    pub(super) fn new(
        fx: &Effect,
        layer: usize,
        samples: &[Sample],
        work: &mut usize,
        inspect: bool,
    ) -> Result<Option<Self>> {
        let e = &fx.emitters[layer];
        let cfg = e.cadence.as_deref().unwrap().clone();
        let pen = e.geometry.stroke.as_ref().unwrap();
        let copies = e.placement.copies() as usize;
        let horizon = (cfg.forecast as usize).min(samples.len());
        let n_sites: usize = samples.iter().map(|r| r.order.len()).sum();
        // Include the real frame walks for both passes and reserve room for
        // the four independently sampled projections of each active copy.
        let frames = samples.iter().filter(|s| s.frame.active).count() * copies;
        let cost = frames * 24 + n_sites * copies * horizon + fx.counts.total / 2 + samples.len();
        if cost > *work || samples.iter().any(|s| s.order.len() > 128) {
            return Ok(None);
        }
        *work -= cost;
        let mut model = Self {
            id: e.id.clone(),
            layer,
            copies,
            cfg,
            horizon,
            looping: fx.looping,
            lines: Vec::with_capacity(samples.len()),
            choices: (0..samples.len()).map(|_| vec![]).collect(),
            stage: vec![vec![]; samples.len()],
            actual: vec![Coverage::default(); samples.len()],
            baseline: vec![],
            guarded: 0,
            operations: 0,
        };
        let marks = pen.cadence_marks();
        let mut nominal = Vec::with_capacity(samples.len());
        for (t, r) in samples.iter().enumerate() {
            let mut dots = vec![];
            let mut lines = vec![];
            if r.frame.active {
                let time = projection::local(e, t as u32, fx.duration);
                let mut arc = vec![];
                for &slot in &r.order {
                    let i = e.geometry.order.get(slot).copied().unwrap_or(slot);
                    let mut dust = e.dust;
                    dust.scale = e.appearance.scale.at(time);
                    pen.appearance(time, i, &mut dust);
                    if pen.ids[i] < 8192 {
                        arc.push((marks[i].0, dots.len()));
                    }
                    dots.push((slot, e.local_point(time, i), dust.scale));
                }
                arc.sort_by(|a, b| a.0.total_cmp(&b.0));
                let closed = arc.len() >= 3
                    && pen.cadence_closed(
                        time,
                        e.sampling.reveal.at(time),
                        arc[0].0,
                        arc[arc.len() - 1].0,
                    );
                for copy in 0..copies {
                    let map = Guide::new(fx, e, copy as u32, t as u32, inspect);
                    let vertices: Vec<_> = arc.iter().map(|&(_, j)| map.point(dots[j].1)).collect();
                    lines.push(Ribbon::new(vertices, closed));
                }
            }
            nominal.push(dots);
            model.lines.push(lines);
        }
        for (t, dots) in nominal.into_iter().enumerate() {
            if dots.is_empty() {
                continue;
            }
            let maps: Vec<_> = (0..copies)
                .map(|copy| Guide::new(fx, e, copy as u32, t as u32, inspect))
                .collect();
            for (slot, local, scale) in dots {
                let mut mask = model.blank();
                for (copy, map) in maps.iter().enumerate() {
                    model.imprint(&mut mask, t, copy, map.point(local), scale, fx);
                }
                model.choices[t].push(Spot { slot, mask });
            }
        }
        model.replay(fx)?;
        model.baseline = model.actual.clone();
        Ok(Some(model))
    }

    fn blank(&self) -> Pulse {
        vec![Mask::default(); self.horizon * self.copies]
    }
    fn imprint(&self, pulse: &mut [Mask], t: usize, copy: usize, p: Vec3, scale: f64, fx: &Effect) {
        let vision = fx.focus.as_ref().and_then(|f| f.vision.as_ref());
        let trace = Trace::new(vision, scale, p);
        for age in 0..self.horizon {
            let next = t + age;
            if !self.looping && next >= self.lines.len() {
                break;
            }
            let Some(line) = self.lines[next % self.lines.len()].get(copy) else {
                continue;
            };
            let survival = vision.map_or_else(
                || focus::survival(fx.emitters[self.layer].dust.kind, scale, age as u32),
                |v| v.dust_survival(scale, age as u32),
            );
            if survival <= 0. {
                break;
            }
            let mask = line.project(&trace, age, survival);
            pulse[age * self.copies + copy].add(mask);
        }
    }

    // Repeat the measurement using the actual post-vision, post-temporal
    // output. Source ordinals exclude particles admitted from other systems.
    pub(super) fn replay(&mut self, fx: &Effect) -> Result<()> {
        let e = &fx.emitters[self.layer];
        for t in 0..self.stage.len() {
            self.stage[t].clear();
            if self.lines[t].is_empty()
                || !e
                    .clock
                    .as_ref()
                    .map_or_else(|| e.paints(t as u32), |c| c.at(t as u32).is_some())
            {
                continue;
            }
            let tick = t as u32;
            let (mut sites, slots) = fx.material_frame(tick)?;
            if fx.contacts.is_none() {
                fx.temporal.apply(tick, &mut sites, false);
            }
            let offset = fx.offset(tick);
            let mut pulse = self.blank();
            for (output, s) in sites.iter().enumerate() {
                if s.emitter != self.id
                    || slots
                        .binary_search_by_key(&fx.focus_origin(tick, output), |s| s.ordinal)
                        .is_err()
                {
                    continue;
                }
                let index = (s.index & !PROTECTED_INDEX) as usize;
                let copy = index / e.geometry.samples.len();
                if copy >= self.copies {
                    continue;
                }
                let at = std::array::from_fn(|j| s.position[j] + offset[j]);
                if self.baseline.is_empty() {
                    let mut measured = self.blank();
                    self.imprint(&mut measured, t, copy, at, s.dust.scale, fx);
                    let i = index % e.geometry.samples.len();
                    let spot = self.choices[t]
                        .iter_mut()
                        .find(|s| e.geometry.order.get(s.slot).copied().unwrap_or(s.slot) == i);
                    for j in (copy..measured.len()).step_by(self.copies) {
                        pulse[j].add(measured[j]);
                    }
                    if let Some(spot) = spot {
                        for j in (copy..measured.len()).step_by(self.copies) {
                            spot.mask[j] = measured[j];
                        }
                    }
                } else {
                    self.imprint(&mut pulse, t, copy, at, s.dust.scale, fx);
                }
            }
            self.stage[t] = pulse;
        }
        for t in 0..self.stage.len() {
            self.actual[t] = self.read(t);
        }
        Ok(())
    }

    fn read(&self, t: usize) -> Coverage {
        if self.lines[t].is_empty() {
            return Coverage::default();
        }
        let mut c = Coverage::default();
        let duration = self.stage.len();
        for copy in 0..self.copies {
            let mut mask = Mask::default();
            for age in 0..self.horizon {
                if !self.looping && age > t {
                    break;
                }
                let row = &self.stage[(t + duration - age) % duration];
                if !row.is_empty() {
                    mask.add(row[age * self.copies + copy]);
                }
            }
            mask.accumulate(&mut c, self.copies, self.lines[t][copy].closed);
        }
        c
    }

    pub(super) fn report(mut self, blocks: &[Block], accepted: bool) -> Contour {
        let mut data = Contour {
            guarded: self.guarded,
            ..Default::default()
        };
        if !accepted {
            self.actual.clone_from(&self.baseline);
        }
        data.frames = self
            .baseline
            .into_iter()
            .zip(self.actual)
            .map(|(before, after)| ContourFrame {
                before,
                after,
                risk: after.worst(),
                ..Default::default()
            })
            .collect();
        for block in blocks.iter().filter(|b| b.id == self.id) {
            for &tr in &block.transfers {
                data.frames[tr.from as usize].donated += tr.count;
                data.frames[tr.to as usize].received += tr.count;
                data.transfers.push(tr);
            }
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use crate::effect::stroke::{Direction, Stroke};

    #[test]
    fn seam_waits_for_both_reveals_and_respects_authored_gaps() -> anyhow::Result<()> {
        let mut stroke = Stroke {
            points: vec![[0., 0., 0.], [3., 0., 0.], [3., 4., 0.]],
            count: 8,
            ..Stroke::default()
        };
        let (open, _) = stroke.clone().bake(1, 20)?;
        assert!(!open.cadence_closed(10, 1., 0., 0.8));
        stroke.closed = true;
        stroke.write.duration = 10;
        for direction in [Direction::Forward, Direction::Reverse, Direction::Center] {
            stroke.write.direction = direction;
            let (pen, _) = stroke.clone().bake(1, 20)?;
            assert!(!pen.cadence_closed(9, 1., 0., 0.8));
            assert!(!pen.cadence_closed(10, 0.9, 0., 0.8));
            assert!(!pen.cadence_closed(10, 1., 0.1, 0.8));
            assert!(pen.cadence_closed(10, 1., 0., 0.8));
        }
        for gap in [[0., 0.05], [0.9, 1.], [0.85, 0.95]] {
            stroke.temporal.gaps = vec![gap];
            let (pen, _) = stroke.clone().bake(1, 20)?;
            assert!(!pen.cadence_closed(10, 1., 0., 0.8));
        }
        Ok(())
    }
}
