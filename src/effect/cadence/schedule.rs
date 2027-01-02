//! Whole cycles stay inside a window. A cut, a zero-density interval or
//! a partial reveal cannot donate to the next passage.
use super::{
    Block, Effect, Mode, Schedule, Settings,
    contour::Model,
    motion::{self, Sample},
};
use anyhow::{Context, Result};
use std::collections::BTreeMap;

pub(super) struct Cycle {
    pub(super) t: u32,
    pub(super) priority: u64,
    pub(super) count: usize,
    pub(super) floor: usize,
    pub(super) targets: Vec<usize>,
}

pub(super) struct Window<'a> {
    pub(super) samples: &'a [Sample],
    pub(super) cfg: &'a Settings,
    pub(super) step: u32,
    pub(super) copies: usize,
    pub(super) cap: usize,
}

impl Window<'_> {
    // Allocate a whole cycle in one transaction. This prevents spending a
    // donor twice or hollowing out a slow section for an infeasible burst.
    fn arrange(&self, cycles: &mut [Cycle], loads: &mut [usize]) -> usize {
        let mut order: Vec<_> = (0..cycles.len()).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(cycles[i].priority), i));
        let mut borrowed = 0;
        let mut transfers = 0;
        let threshold = ((0.40 - 0.36 * self.cfg.sensitivity) * 1e5).round() as u64;
        for (ordinal, &i) in order.iter().enumerate() {
            let cycle = &cycles[i];
            if self.cfg.mode != Mode::Uniform && cycle.priority < threshold {
                break;
            }
            if cycle.targets[0] != cycle.count {
                continue;
            }
            let t = cycle.t as usize;
            let n = cycle.count;
            let step = self.step as usize;
            let wanted = if self.cfg.mode == Mode::Uniform {
                step
            } else {
                (1 + cycle.priority / threshold).min(u64::from(self.step)) as usize
            };
            for parts in (2..=wanted).rev() {
                let mut ticks = vec![0];
                for k in 1..parts {
                    // Pick the fastest point within each subinterval. Uniform
                    // uses the left edge, independent of motion or brush size.
                    let a = k * step / parts;
                    let b = (k + 1) * step / parts;
                    ticks.push(if self.cfg.mode == Mode::Uniform {
                        a
                    } else {
                        (a..b)
                            .max_by_key(|&j| (self.samples[t + j].priority, std::cmp::Reverse(j)))
                            .unwrap()
                    });
                }
                let floor = ticks
                    .iter()
                    .map(|&k| self.samples[t + k].floor)
                    .max()
                    .unwrap();
                let needed = (parts * floor).saturating_sub(n);
                if needed > 0
                    && self.cfg.lock_total
                    && (self.cfg.mode == Mode::Uniform
                        || transfers >= cycles.len().div_ceil(4)
                        || needed > n.div_ceil(2))
                {
                    continue;
                }
                let amount = n + needed;
                let mut target = vec![0; step];
                let mut feasible = true;
                for (k, &j) in ticks.iter().enumerate() {
                    // Rotate the uneven remainder. Over time neither side of
                    // a two-tick cadence gets the denser half permanently.
                    let q = amount / parts + usize::from((k + i) % parts < amount % parts);
                    if q > self.samples[t + j].order.len()
                        || (j > 0 && loads[t + j] + q * self.copies > self.cap)
                    {
                        feasible = false;
                        break;
                    }
                    target[j] = q;
                }
                if !feasible {
                    continue;
                }
                let mut donors = vec![];
                if self.cfg.lock_total && needed > 0 {
                    let mut owe = needed;
                    for &d in order[ordinal + 1..].iter().rev() {
                        let donor = &cycles[d];
                        if donor.priority + 5500 > cycles[i].priority {
                            break;
                        }
                        if donor.targets.iter().skip(1).any(|&q| q > 0) {
                            continue;
                        }
                        let keep = donor.floor.max(donor.count - donor.count.div_ceil(5));
                        let give = owe.min(donor.targets[0].saturating_sub(keep));
                        if give > 0 {
                            donors.push((d, give));
                            owe -= give;
                        }
                        if owe == 0 {
                            break;
                        }
                    }
                    if owe > 0 {
                        continue;
                    }
                    transfers += 1;
                }
                for (d, give) in donors {
                    cycles[d].targets[0] -= give;
                    loads[cycles[d].t as usize] -= give * self.copies;
                    borrowed += give * self.copies;
                }
                loads[t] -= n * self.copies;
                for (j, &q) in target.iter().enumerate() {
                    loads[t + j] += q * self.copies;
                }
                cycles[i].targets = target;
                break;
            }
        }
        borrowed
    }
    fn finish(
        &self,
        id: &str,
        cycles: &mut Vec<Cycle>,
        loads: &mut [usize],
        blocks: &mut Vec<Block>,
        contour: &mut Option<Model>,
    ) {
        if cycles.is_empty() {
            return;
        }
        if let Some(model) = contour {
            model.arrange(self, cycles, loads, blocks);
            cycles.clear();
            return;
        }
        let borrowed = self.arrange(cycles, loads);
        let mut rows = BTreeMap::new();
        let start = cycles[0].t;
        let end = cycles.last().unwrap().t + self.step;
        for cycle in cycles.drain(..) {
            if cycle.targets[0] == cycle.count && cycle.targets[1..].iter().all(|&n| n == 0) {
                continue;
            }
            for (j, q) in cycle.targets.into_iter().enumerate() {
                if q == 0 {
                    continue;
                }
                let t = cycle.t + j as u32;
                let r = &self.samples[t as usize];
                let mut selected = r.order[..q].to_vec();
                selected.sort_unstable();
                rows.insert(t, selected);
            }
        }
        if !rows.is_empty() {
            blocks.push(Block {
                id: id.to_owned(),
                start,
                end,
                borrowed,
                transfers: vec![],
                rows,
            });
        }
    }
}
pub(super) struct Work {
    pub scan: usize,
    pub contour: usize,
}
pub(super) struct Built {
    pub metrics: Vec<Sample>,
    pub planned: Vec<Block>,
    pub model: Option<Model>,
}

pub(super) fn build(
    fx: &Effect,
    layer: usize,
    cfg: &Settings,
    admitted: &[u32],
    loads: &mut [usize],
    cap: usize,
    work: &mut Work,
) -> Result<Built> {
    let e = &fx.emitters[layer];
    let Schedule::Repeating {
        start_tick,
        end_tick,
        interval_ticks: step,
    } = e.schedule
    else {
        unreachable!()
    };
    let copies = e.placement.copies() as usize;
    work.scan = work
        .scan
        .checked_sub((end_tick - start_tick) as usize * copies * e.geometry.samples.len())
        .context("运动评估最多四百万点刻，请减少副本、采样或时长")?;
    let samples = motion::scan(fx, e, cfg, start_tick, end_tick, admitted);
    let mut contour = if cfg.mode == Mode::Contour {
        let Some(model) = Model::new(fx, layer, &samples, &mut work.contour, false)? else {
            return Ok(Built {
                metrics: samples,
                planned: vec![],
                model: None,
            });
        };
        Some(model)
    } else {
        None
    };
    let w = Window {
        samples: &samples,
        cfg,
        step,
        copies,
        cap,
    };
    let start = cfg.start.max(start_tick);
    let end = cfg.until(fx.duration).min(end_tick);
    let mut blocks = vec![];
    let mut cycles = vec![];
    let mut boundary = start;
    for t in e.schedule.ticks().filter(|&t| t >= start && t < end) {
        while boundary <= t {
            w.finish(&e.id, &mut cycles, loads, &mut blocks, &mut contour);
            let cut = cfg
                .boundaries
                .iter()
                .copied()
                .find(|&v| v > boundary)
                .unwrap_or(end);
            boundary = (boundary + cfg.window).min(end).min(cut);
        }
        // Keep the entire cycle, including quiet ticks, on the authored
        // clock if physics has taken ownership of any material sample.
        if step > boundary - t
            || cfg
                .screen
                .as_ref()
                .is_some_and(|c| (t..t + step).any(|k| c.held(k)))
            || fx.contacts.as_ref().is_some_and(|plan| {
                (t..t + step).any(|tick| plan.cadence_locks.contains(&(layer, tick)))
            })
        {
            w.finish(&e.id, &mut cycles, loads, &mut blocks, &mut contour);
            continue;
        }
        let slice = &samples[t as usize..(t + step) as usize];
        if slice
            .iter()
            .any(|r| r.order.is_empty() || !r.uniform_copies)
        {
            w.finish(&e.id, &mut cycles, loads, &mut blocks, &mut contour);
            continue;
        }
        // A visual or focus budget may already have rejected candidates.
        // Only admitted sites may pay for a redistribution. An uneven array
        // cannot be split into identical per-copy pulses without borrowing.
        let raw = slice[0].order.len();
        let admitted = slice[0].frame.before as usize;
        if admitted < raw * copies
            && (admitted < slice[0].floor * copies || !admitted.is_multiple_of(copies))
        {
            w.finish(&e.id, &mut cycles, loads, &mut blocks, &mut contour);
            continue;
        }
        if contour.is_some() && raw * copies != admitted {
            w.finish(&e.id, &mut cycles, loads, &mut blocks, &mut contour);
            continue;
        }
        let count = raw.min(admitted / copies);
        let mut targets = vec![0; step as usize];
        targets[0] = count;
        let priority = slice[1..].iter().map(|r| r.priority).max().unwrap_or(0);
        cycles.push(Cycle {
            t,
            count,
            targets,
            priority,
            floor: slice[0].floor,
        });
    }
    w.finish(&e.id, &mut cycles, loads, &mut blocks, &mut contour);
    Ok(Built {
        metrics: samples,
        planned: blocks,
        model: contour,
    })
}
