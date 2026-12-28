use super::super::schedule::{Cycle, Window};
use super::{Block, Coverage, Model, Pulse, Transfer};
use std::collections::BTreeMap;

// At most one removed site per donor. Keep the slot list in authored order
// at publication; a different choice of detail must never permute the dots.
#[derive(Clone)]
struct Donor {
    t: usize,
    spare: usize,
    cost: f64,
}
#[derive(Clone)]
struct Batch {
    t: usize,
    ranks: Vec<usize>,
}
struct Bid {
    rows: Vec<Batch>,
    donors: Vec<Donor>,
    gain: f64,
    value: i64,
}
fn score(v: f64) -> i64 {
    (v * 1e6).round() as i64
}
fn excess(old: Coverage, new: Coverage) -> f64 {
    (0..4)
        .map(|k| (new.longest[k] - old.longest[k]).max(new.gap[k] - old.gap[k]))
        .fold(0., f64::max)
}

fn spacing(a: usize, b: usize, length: usize, looping: bool) -> usize {
    let d = a.abs_diff(b);
    if looping { d.min(length - d) } else { d }
}

fn affected(t: usize, span: usize, length: usize, looping: bool) -> impl Iterator<Item = usize> {
    let remaining = if looping { length } else { length - t };
    (0..span.min(remaining)).map(move |i| (t + i) % length)
}

impl Model {
    fn put(&mut self, t: usize, row: Pulse) -> Pulse {
        let old = std::mem::replace(&mut self.stage[t], row);
        for age in 0..self.horizon {
            let k = t + age;
            if k >= self.stage.len() && !self.looping {
                break;
            }
            let k = k % self.stage.len();
            self.actual[k] = self.read(k);
        }
        old
    }
    fn pulse(&self, t: usize, ranks: &[usize]) -> Pulse {
        let mut mask = self.blank();
        for &r in ranks {
            for (m, &dot) in mask.iter_mut().zip(&self.choices[t][r].mask) {
                m.add(dot);
            }
        }
        mask
    }
    fn penalty(&self, t: usize, len: usize) -> f64 {
        let mut loss = 0.;
        for i in 0..len.min(self.stage.len()) {
            if !self.looping && t + i >= self.stage.len() {
                break;
            }
            let j = (t + i) % self.stage.len();
            if self.lines[j].is_empty() {
                continue;
            }
            let value = self.actual[j].loss(&self.cfg);
            let previous = (j + self.stage.len() - 1) % self.stage.len();
            let change = if (j > 0 || self.looping) && !self.lines[previous].is_empty() {
                (value - self.actual[previous].loss(&self.cfg)).abs()
            } else {
                0.
            };
            let weight = if i == 0 {
                1.
            } else {
                0.25 + 0.75 * self.cfg.afterglow
            };
            loss += weight * (value + change * (1. - self.cfg.balance) * 0.8);
        }
        loss
    }
    // Pick one site at a time with the largest marginal coverage over the
    // horizon. Union with all other births means overlaps receive no credit.
    fn extend(&mut self, batch: &mut Batch) -> f64 {
        let t = batch.t;
        let original = self.penalty(t, self.horizon + 1);
        let mut best = None;
        for rank in 0..self.choices[t].len() {
            if batch.ranks.contains(&rank) {
                continue;
            }
            let mut next = self.stage[t].clone();
            for (m, &dot) in next.iter_mut().zip(&self.choices[t][rank].mask) {
                m.add(dot);
            }
            let previous = self.put(t, next);
            let gain = original - self.penalty(t, self.horizon + 1);
            if best.is_none_or(|(_, v)| score(gain) > score(v)) {
                best = Some((rank, gain));
            }
            self.put(t, previous);
        }
        let Some((rank, gain)) = best else {
            return f64::NEG_INFINITY;
        };
        batch.ranks.push(rank);
        self.put(t, self.pulse(t, &batch.ranks));
        gain
    }
    fn donor(&mut self, w: &Window<'_>, c: &Cycle) -> Option<Donor> {
        let t = c.t as usize;
        if c.count <= c.floor {
            return None;
        }
        let before = self.penalty(t, self.horizon + 1);
        let mut best: Option<Donor> = None;
        for spare in w.samples[t].locked..c.count {
            let chosen: Vec<_> = (0..c.count).filter(|&r| r != spare).collect();
            let prev = self.put(t, self.pulse(t, &chosen));
            let cost = (self.penalty(t, self.horizon + 1) - before).max(0.);
            let risk = affected(
                t,
                self.horizon.min(w.step as usize),
                self.stage.len(),
                self.looping,
            )
            .map(|i| excess(self.baseline[i], self.actual[i]))
            .fold(0., f64::max);
            self.put(t, prev);
            if risk > 0.15625 {
                self.guarded += 1;
                continue;
            }
            if best.as_ref().is_none_or(|b| score(cost) < score(b.cost)) {
                best = Some(Donor { t, spare, cost });
            }
        }
        best
    }
    fn split(
        &mut self,
        w: &Window<'_>,
        c: &Cycle,
        loads: &[usize],
        donors: &[Donor],
    ) -> Option<Bid> {
        let step = w.step as usize;
        let t = c.t as usize;
        let threshold = 0.9 * (0.40 - 0.36 * w.cfg.sensitivity);
        let speed = c.priority as f64 / 1e5;
        let parts = step.min(1 + (speed / threshold) as usize).min(6);
        let mut best: Option<Bid> = None;
        for n in 2..=parts {
            let mut rows = vec![];
            for k in 0..n {
                let left = t + k * step / n;
                let right = t + (k + 1) * step / n;
                let time = if k == 0 {
                    t
                } else {
                    (left..right)
                        .max_by_key(|&j| {
                            let urgency =
                                w.samples[j].priority as f64 / 1e5 + self.actual[j].loss(&self.cfg);
                            (score(urgency), std::cmp::Reverse(j))
                        })
                        .unwrap()
                };
                rows.push(Batch {
                    t: time,
                    ranks: (0..w.samples[time].locked).collect(),
                });
            }
            let capacity = |j: usize| {
                if j == t {
                    c.count
                } else {
                    w.samples[j]
                        .order
                        .len()
                        .min(w.cap.saturating_sub(loads[j]) / w.copies)
                }
            };
            let minimum: usize = rows.iter().map(|r| w.samples[r.t].floor).sum();
            let extra = donors.len().min(c.count.div_ceil(2)).min(4);
            if minimum > c.count + extra
                || rows.iter().any(|r| capacity(r.t) < w.samples[r.t].floor)
            {
                continue;
            }
            let before = self.penalty(t, step + self.horizon);
            let old: Vec<_> = rows
                .iter()
                .map(|r| self.put(r.t, self.pulse(r.t, &r.ranks)))
                .collect();
            for r in &mut rows {
                while r.ranks.len() < w.samples[r.t].floor {
                    self.extend(r);
                }
            }
            for amount in minimum..=c.count + extra {
                if amount >= c.count {
                    let needed = amount - c.count;
                    let cost: f64 = donors[..needed].iter().map(|d| d.cost).sum();
                    let gain = before - self.penalty(t, step + self.horizon);
                    // Prefer a sharp turn over a marginally cleaner idle
                    // stroke; always charge a positive price per transfer.
                    let importance = 1. + (speed / threshold).min(2.) * 0.45;
                    let value = score(gain * importance - cost - 0.055 * needed as f64);
                    if value > 0 && best.as_ref().is_none_or(|b| value > b.value) {
                        best = Some(Bid {
                            rows: rows.clone(),
                            donors: donors[..needed].to_vec(),
                            gain: gain * importance,
                            value,
                        });
                    }
                }
                if amount == c.count + extra {
                    break;
                }
                let mut choice = None;
                for (i, r) in rows.iter().enumerate() {
                    if r.ranks.len() >= capacity(r.t) {
                        continue;
                    }
                    let prev = self.stage[r.t].clone();
                    let mut batch = r.clone();
                    let gain = self.extend(&mut batch);
                    self.put(r.t, prev);
                    if choice
                        .as_ref()
                        .is_none_or(|(_, _, v)| score(gain) > score(*v))
                    {
                        choice = Some((i, batch, gain));
                    }
                }
                let Some((i, batch, _)) = choice else {
                    break;
                };
                self.put(batch.t, self.pulse(batch.t, &batch.ranks));
                rows[i] = batch;
            }
            for (r, mask) in rows.iter().zip(old) {
                self.put(r.t, mask);
            }
        }
        best
    }
    pub(in crate::effect::cadence) fn arrange(
        &mut self,
        w: &Window<'_>,
        cycles: &[Cycle],
        loads: &mut [usize],
        blocks: &mut Vec<Block>,
    ) {
        let threshold = ((0.40 - 0.36 * w.cfg.sensitivity) * 0.9e5).round() as u64;
        let mut order: Vec<_> = cycles.iter().filter(|c| c.priority >= threshold).collect();
        if order.is_empty() {
            return;
        }
        let work = cycles
            .iter()
            .map(|c| {
                w.samples[c.t as usize..(c.t + w.step) as usize]
                    .iter()
                    .map(|r| r.order.len())
                    .max()
                    .unwrap_or(0)
                    .pow(2)
            })
            .sum::<usize>()
            .saturating_mul(self.horizon * self.horizon * self.copies * w.step as usize);
        if self.operations.saturating_add(work) > 2_500_000 {
            self.guarded += 1;
            return;
        }
        self.operations += work;
        order.sort_by_key(|c| (std::cmp::Reverse(c.priority), c.t));
        let mut donors: Vec<_> = cycles
            .iter()
            .filter(|c| c.priority < threshold)
            .filter_map(|c| self.donor(w, c))
            .collect();
        donors.sort_by_key(|d| (score(d.cost), d.t));
        for c in order {
            // Two removals inside one lifetime can both appear free when
            // each relies on the other birth. Reserve non-overlapping
            // horizons inside a bid and recheck the joint schedule at bake.
            let mut pool: Vec<Donor> = vec![];
            for d in &donors {
                if pool.iter().all(|prev| {
                    spacing(prev.t, d.t, self.stage.len(), self.looping) >= self.horizon
                }) {
                    pool.push(d.clone());
                    if pool.len() == 4 {
                        break;
                    }
                }
            }
            let Some(bid) = self.split(w, c, loads, &pool) else {
                continue;
            };
            let mut rows = BTreeMap::new();
            let mut transfers = vec![];
            let target = bid
                .rows
                .iter()
                .skip(1)
                .max_by_key(|r| r.ranks.len())
                .unwrap()
                .t;
            let mut updated = bid.rows;
            for d in &bid.donors {
                let ranks = (0..self.choices[d.t].len())
                    .filter(|&r| r != d.spare)
                    .collect();
                updated.push(Batch { t: d.t, ranks });
                transfers.push(Transfer {
                    from: d.t as u32,
                    to: target as u32,
                    count: w.copies as u32,
                    gain: bid.gain / bid.donors.len() as f64,
                    cost: d.cost,
                });
                loads[d.t] -= w.copies;
            }
            donors.retain(|d| !bid.donors.iter().any(|used| used.t == d.t));
            loads[c.t as usize] -= c.count * w.copies;
            for r in updated {
                self.put(r.t, self.pulse(r.t, &r.ranks));
                let mut selected: Vec<_> =
                    r.ranks.iter().map(|&k| self.choices[r.t][k].slot).collect();
                selected.sort_unstable();
                if r.t >= c.t as usize && r.t < (c.t + w.step) as usize {
                    loads[r.t] += selected.len() * w.copies;
                }
                rows.insert(r.t as u32, selected);
            }
            // Keep each funded split atomic, even if a later measured
            // contact or temporal shift vetoes another split in this window.
            let start = transfers.iter().map(|d| d.from).fold(c.t, u32::min);
            let end = transfers.iter().map(|d| d.from).fold(c.t, u32::max) + w.step;
            blocks.push(Block {
                id: self.id.clone(),
                start,
                end,
                borrowed: transfers.len() * w.copies,
                transfers,
                rows,
            });
        }
    }
    pub(in crate::effect::cadence) fn safe(&mut self, b: &Block) -> bool {
        let mut delta = 0.;
        for &tick in b.rows.keys() {
            // A fully covered donor tick (zero gaps) may still leave
            // the following tick exposed once both removals take effect.
            let donor = b.transfers.iter().any(|d| d.from == tick);
            let span = if donor { self.horizon.min(2) } else { 1 };
            for i in affected(tick as usize, span, self.stage.len(), self.looping) {
                let old = self.baseline[i];
                let new = self.actual[i];
                if donor && excess(old, new) > 0.21875 {
                    self.guarded += 1;
                    return false;
                }
                let d = new.loss(&self.cfg) - old.loss(&self.cfg);
                delta += if donor { d } else { d * 1.8 };
            }
        }
        if delta > 0.05 {
            self.guarded += 1;
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donor_spacing_and_afterglow_use_the_same_loop_boundary() {
        assert_eq!(spacing(0, 18, 20, true), 2);
        assert_eq!(spacing(0, 18, 20, false), 18);
        assert_eq!(
            affected(18, 4, 20, true).collect::<Vec<_>>(),
            [18, 19, 0, 1]
        );
        assert_eq!(affected(18, 4, 20, false).collect::<Vec<_>>(), [18, 19]);
    }

    #[test]
    fn perfect_donor_must_preserve_the_next_tick_even_across_a_loop() {
        let mut model = Model {
            id: "test".into(),
            layer: 0,
            copies: 1,
            cfg: Default::default(),
            horizon: 2,
            looping: false,
            lines: vec![],
            choices: vec![],
            stage: vec![vec![]; 3],
            actual: vec![Coverage::default(); 3],
            baseline: vec![Coverage::default(); 3],
            guarded: 0,
            operations: 0,
        };
        let bid = |from| Block {
            id: "test".into(),
            start: 0,
            end: 3,
            borrowed: 1,
            transfers: vec![Transfer {
                from,
                ..Default::default()
            }],
            rows: BTreeMap::from([(from, vec![0])]),
        };
        model.actual[1].longest[1] = 8. / 32.;
        assert!(!model.safe(&bid(0)));
        model.actual.rotate_left(1);
        assert!(model.safe(&bid(2)));
        model.looping = true;
        assert!(!model.safe(&bid(2)));
    }
}
