//! An adaptive pass on the *admitted* screen-coverage plan. Compare every
//! exposure with that fixed reference, even after several accepted exchanges.
use super::super::{Balance, Metrics, Phase, Policy};
use super::*;

#[derive(Default)]
pub(super) struct Zones {
    pub ranges: Vec<Phase>,
    index: Vec<usize>,
    // Per-exposure comparison baked before any adaptive move.
    base: Vec<Metrics>,
}

impl Zones {
    pub fn build(tr: &Track) -> Self {
        Self::layout(tr.c, tr.timing, tr.samples, &tr.rows, &tr.stats)
    }
    fn layout(
        c: &Settings,
        timing: &cadence::Settings,
        samples: &[Sample],
        rows: &[Row],
        stats: &Stats,
    ) -> Self {
        if c.balance.disabled() {
            return Self::default();
        }
        let mut index = vec![usize::MAX; rows.len()];
        let mut ranges: Vec<Phase> = vec![];
        let mut previous = None;
        let mut fast = false;
        for (t, row) in rows.iter().enumerate() {
            let frame = stats.frames[t];
            if !frame.active {
                previous = None;
                fast = false;
                continue;
            }
            let reset = previous.is_none() || timing.boundaries.contains(&(t as u32));
            let speed = if reset { 0. } else { row.travel(&rows[t - 1]) };
            // A dead band keeps a small speed oscillation from cutting a
            // stroke into alternating single-tick loans.
            fast = (!reset && speed > c.spacing_px * if fast { 0.58 } else { 1.05 })
                || samples[t].frame.turn > 35. && speed > c.spacing_px * 0.4;
            let rule = c
                .segments
                .iter()
                .find(|r| r.start <= t as u32 && r.end > t as u32);
            let policy = match rule.map(|r| r.policy).unwrap_or_default() {
                Policy::Auto if fast => Policy::Motion,
                Policy::Auto => Policy::Detail,
                other => other,
            };
            let key = (rule.map(|r| r.start), policy);
            if reset || previous != Some(key) {
                ranges.push(Phase {
                    start: t as u32,
                    policy,
                    manual: rule.is_some(),
                    floor: if policy == Policy::Hold {
                        1.
                    } else {
                        rule.map_or(if policy == Policy::Detail { 0.97 } else { 0.9 }, |r| {
                            r.floor
                        })
                    },
                    ..Default::default()
                });
            }
            let i = ranges.len() - 1;
            index[t] = i;
            let p = &mut ranges[i];
            p.end = t as u32 + 1;
            p.speed_px += speed;
            previous = Some(key);
        }
        for p in &mut ranges {
            p.speed_px /= f64::from(p.end - p.start);
        }
        Self {
            ranges,
            index,
            base: vec![],
        }
    }
    pub fn hold(&self, t: usize) -> bool {
        self.index
            .get(t)
            .and_then(|i| self.ranges.get(*i))
            .is_some_and(|p| p.policy == Policy::Hold)
    }
    pub fn capture(&mut self, stats: &Stats, slots: &[Vec<usize>]) {
        if self.index.is_empty() {
            return;
        }
        self.base = stats.frames.clone();
        for p in &mut self.ranges {
            let ticks = p.start as usize..p.end as usize;
            p.initial = ticks.clone().map(|t| slots[t].len()).sum();
            p.retained = p.initial;
            for t in ticks {
                let f = &self.base[t];
                p.mean_before += f.after;
                p.worst_before = p.worst_before.max(f.longest_px);
            }
            p.mean_before /= f64::from(p.end - p.start);
        }
    }
    fn valid(&self, tr: &Track, t: usize, m: Metrics) -> bool {
        let b = self.base[t];
        (!m.vanished || b.vanished)
            && m.longest_px
                <= b.longest_px
                    .max(tr.c.max_break_px)
                    .min(b.longest_px + tr.c.max_loss_px)
                    + 1e-6
            && (!self.hold(t) || (m.after <= b.after + 1e-7 && m.longest_px <= b.longest_px + 1e-6))
    }
    pub fn verify(&self, tr: &Track, timeline: &[Metrics]) -> (bool, bool) {
        let mut gain = 0.;
        for p in &self.ranges {
            let mut sum = 0.;
            let mut n = 0;
            for t in p.start as usize..p.end as usize {
                let m = timeline[t];
                if !self.valid(tr, t, m) {
                    return (false, false);
                }
                n += tr.slots[t].len();
                sum += m.after;
                gain += value(tr, p.policy, self.base[t]) - value(tr, p.policy, m);
            }
            if n < floor(p) || sum > p.mean_before * f64::from(p.end - p.start) + 1e-7 {
                return (false, false);
            }
        }
        (gain >= -1e-7, gain > 1e-7)
    }
    pub fn finish(mut self, stats: &mut Stats) {
        for p in &mut self.ranges {
            for t in p.start as usize..p.end as usize {
                let f = stats.frames[t];
                let b = self.base[t];
                p.mean_after += f.after;
                p.worst_after = p.worst_after.max(f.longest_px);
                p.loss_px = p.loss_px.max(f.longest_px - b.longest_px);
                p.donated += f.removed.saturating_sub(b.removed);
                p.received += f.added.saturating_sub(b.added);
            }
            p.retained = p.initial + p.received as usize - p.donated as usize;
            p.mean_after /= f64::from(p.end - p.start);
        }
        stats.phases = self.ranges;
    }
}
fn floor(p: &Phase) -> usize {
    (p.initial as f64 * p.floor - 1e-9).ceil() as usize
}

fn value(tr: &Track, kind: Policy, m: Metrics) -> f64 {
    let r = m.longest_px / tr.c.max_break_px;
    let local = if kind == Policy::Motion { 1.6 } else { 0.5 };
    let cover = if kind == Policy::Detail { 4. } else { 2. };
    let style = match tr.c.continuity {
        super::super::Continuity::Expressive => 0.45,
        super::super::Continuity::Contour => 1.4,
        _ => 1.,
    };
    cover * m.after
        + local * style * (r * r + 4. * (r - 1.).max(0.))
        + if m.vanished { 8. } else { 0. }
}

fn touch(tr: &mut Track, fx: &Effect, t: usize, dot: Dot, delta: i32) {
    footprint(fx, &mut tr.rows, tr.c, tr.timing.forecast, t, dot, delta);
}

// The accumulated balances include the afterglow in neighbouring phases.
// A candidate must pay back all the affected phases in the same transaction.
struct Search<'a> {
    fx: &'a Effect,
    layer: usize,
    pool: &'a [Vec<Source>],
    load: &'a mut [usize],
    cap: usize,
    fuel: &'a mut usize,
    balance: Vec<f64>,
}

impl Search<'_> {
    fn pick(&mut self, tr: &mut Track, t: usize) -> Option<Swap> {
        let joint = tr.c.balance == Balance::Joint;
        let (a, b) = tr.windows[t];
        let n = tr.rows.len();
        let z = tr.zones.index[t];
        let current = tr.rows[t].metrics();
        let mut best = None;
        let mut high = 1e-7;
        let options = continuity::candidates(tr, self.fx, t, current);
        let mut times: Vec<_> = (a..b)
            .filter(|&s| {
                let i = tr.zones.index[s];
                if i == usize::MAX || tr.zones.hold(s) {
                    return false;
                }
                if s == t {
                    return tr.c.profile == Profile::Repair;
                }
                let p = &tr.zones.ranges[i];
                self.load[t] < self.cap
                    && tr.stats.frames[s].added == 0
                    && tr.stats.frames[t].removed == 0
                    && tr.slots[s].len() > tr.samples[s].floor
                    && (i == z || joint && p.retained > floor(p))
            })
            .collect();
        times.sort_by_key(|&s| (s != t, tr.zones.index[s] != z, s.abs_diff(t)));
        for s in times {
            if *self.fuel == 0 {
                break;
            }
            let mut ticks = vec![];
            for j in [t, s] {
                for u in j..=j + (tr.timing.forecast as usize).min(n - 1) {
                    if u >= n && !self.fx.looping {
                        break;
                    }
                    let k = u % n;
                    if tr.zones.index[k] != usize::MAX && !ticks.contains(&k) {
                        ticks.push(k);
                    }
                }
            }
            let old: Vec<_> = ticks.iter().map(|&k| tr.rows[k].metrics()).collect();
            let mut seen = 0;
            for &d in &self.pool[s] {
                if d.layer != self.layer
                    || !tr.slots[s].contains(&d.slot)
                    || tr.policy(s, tr.marks[index(tr.e, d.slot)].0).0 == Action::Essential
                {
                    continue;
                }
                if *self.fuel == 0 || seen >= if joint { 10 } else { 5 } {
                    break;
                }
                seen += 1;
                // At peak load, shifting a removable particle within its
                // own frame can be cheaper than reducing a nearby exposure.
                let local;
                let choices = if s == t {
                    let pos = tr.slots[s].iter().position(|&v| v == d.slot).unwrap();
                    tr.slots[s].remove(pos);
                    local = continuity::candidates(tr, self.fx, t, current);
                    tr.slots[s].insert(pos, d.slot);
                    &local
                } else {
                    &options
                };
                touch(tr, self.fx, s, d.dot, -1);
                for &target in choices.iter().take(if joint { 3 } else { 1 }) {
                    if *self.fuel == 0 {
                        break;
                    }
                    *self.fuel -= 1;
                    touch(tr, self.fx, t, target.dot, 1);
                    let mut score = 0.;
                    let mut ok = true;
                    let mut change = Vec::<(usize, f64)>::new();
                    for (&k, &m) in ticks.iter().zip(&old) {
                        let new = tr.rows[k].metrics();
                        if !tr.zones.valid(tr, k, new)
                            || (k == t
                                && new.longest_px >= m.longest_px - 1e-6
                                && new.after >= m.after - 1e-7
                                && (!m.vanished || new.vanished))
                        {
                            ok = false;
                            break;
                        }
                        let i = tr.zones.index[k];
                        let kind = tr.zones.ranges[i].policy;
                        score += value(tr, kind, m) - value(tr, kind, new);
                        if let Some((_, v)) = change.iter_mut().find(|q| q.0 == i) {
                            *v += new.after - m.after;
                        } else {
                            change.push((i, new.after - m.after));
                        }
                    }
                    touch(tr, self.fx, t, target.dot, -1);
                    if ok
                        && score > high
                        && change
                            .iter()
                            .all(|&(i, delta)| self.balance[i] + delta <= 1e-7)
                    {
                        best = Some((
                            Swap {
                                d,
                                to: self.layer,
                                t,
                                target,
                            },
                            change,
                        ));
                        high = score;
                    }
                }
                touch(tr, self.fx, s, d.dot, 1);
            }
        }
        let (op, change) = best?;
        for (i, v) in change {
            self.balance[i] += v;
        }
        Some(op)
    }
}
pub(super) fn refine(
    fx: &Effect,
    tracks: &mut [Track],
    pool: &[Vec<Source>],
    load: &mut [usize],
    cap: usize,
    swaps: &mut Vec<Swap>,
) {
    let mut remaining = 30000usize;
    let mut layers = tracks
        .iter()
        .filter(|tr| !tr.zones.ranges.is_empty())
        .count();
    for (layer, tr) in tracks.iter_mut().enumerate() {
        if tr.zones.ranges.is_empty() {
            continue;
        }
        let share = remaining / layers;
        let mut fuel = share;
        layers -= 1;
        let mut demand = vec![];
        for (t, &m) in tr.zones.base.iter().enumerate() {
            if !m.active || tr.zones.hold(t) || (!m.vanished && m.longest_px < tr.c.gap_px) {
                continue;
            }
            let s = tr.rows[t].split(&m, 0.5);
            let kind = tr.zones.ranges[tr.zones.index[t]].policy;
            let score = tr.weight(t, s)
                * (value(tr, kind, m)
                    + m.missing_ticks
                        .saturating_sub(tr.c.max_missing_ticks)
                        .min(8) as f64
                        * 0.08);
            if score > 0. {
                demand.push((score, t));
            }
        }
        demand.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut search = Search {
            layer,
            fx,
            pool,
            load,
            cap,
            fuel: &mut fuel,
            balance: vec![0.; tr.zones.ranges.len()],
        };
        for (_, t) in demand {
            if *search.fuel == 0 {
                break;
            }
            let Some(op) = search.pick(tr, t) else {
                continue;
            };
            let s = op.d.time;
            tr.slots[s].retain(|&v| v != op.d.slot);
            tr.slots[t].push(op.target.slot);
            tr.stats.frames[s].removed += 1;
            tr.stats.frames[t].added += 1;
            tr.zones.ranges[tr.zones.index[s]].retained -= 1;
            tr.zones.ranges[tr.zones.index[t]].retained += 1;
            touch(tr, fx, s, op.d.dot, -1);
            touch(tr, fx, t, op.target.dot, 1);
            search.load[s] -= 1;
            search.load[t] += 1;
            swaps.push(op);
        }
        remaining -= share - fuel;
    }
}

/// Reconstruct the phase table against the locked final schedule. This
/// compares the same births twice, without running the loan solver.
pub(in crate::effect::cadence::screen) fn inspect(
    c: &Settings,
    timing: &cadence::Settings,
    samples: &[Sample],
    rows: &[Row],
    stats: &mut Stats,
    births: &Births,
) {
    let mut zones = Zones::layout(c, timing, samples, rows, stats);
    let slots = births
        .iter()
        .map(|row| row.keys().copied().collect())
        .collect::<Vec<_>>();
    zones.capture(stats, &slots);
    zones.finish(stats);
}
