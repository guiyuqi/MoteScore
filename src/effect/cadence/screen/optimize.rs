//! A repair is a transfer of one existing birth. Keep source identity,
//! admission, and the full reference plan until the final replay passes.
use super::{
    Action, Move, Profile, Settings, Stats,
    measure::{Births, Dot, Row, births, footprint, index},
};
use crate::effect::{
    Effect, EmitterIR,
    cadence::projection::Guide,
    cadence::{self, Budget, Plan, Report, motion::Sample},
};
use anyhow::Result;
use std::{collections::BTreeMap, sync::Arc};

mod continuity;
pub(super) mod segments;

struct Track<'a> {
    id: usize,
    e: &'a EmitterIR,
    c: &'a Settings,
    timing: &'a cadence::Settings,
    samples: &'a [Sample],
    marks: Vec<(f64, bool, usize)>,
    rows: Vec<Row>,
    slots: Vec<Vec<usize>>,
    windows: Vec<(usize, usize)>,
    stats: Stats,
    zones: segments::Zones,
    quota: u32,
}
#[derive(Clone, Copy)]
struct Source {
    layer: usize,
    time: usize,
    slot: usize,
    dot: Dot,
    loss: f64,
}
#[derive(Clone, Copy)]
struct Target {
    slot: usize,
    arc: Option<f64>,
    dot: Dot,
    gain: f64,
}
impl Track<'_> {
    fn fixed(&self, t: usize, i: usize) -> bool {
        let sample = &self.samples[t];
        self.windows[t].1 == 0
            || self.c.held(t as u32)
            || self.policy(t, self.marks[i].0).0.locked()
            || sample.order[..sample.locked]
                .iter()
                .any(|&s| index(self.e, s) == i)
    }

    fn policy(&self, time: usize, s: f64) -> (Action, f64) {
        if self.timing.pins.iter().any(|&[a, b]| a <= s && s <= b) {
            return (Action::Protect, 1.);
        }
        let mut choice = (Action::Auto, 0.);
        for r in &self.c.rules {
            if r.strength > 0.
                && r.start <= time as u32
                && (r.end == 0 || r.end > time as u32)
                && r.arc[0] <= s
                && s <= r.arc[1]
            {
                if r.action.locked() {
                    return (r.action, r.strength);
                }
                choice = (r.action, r.strength);
            }
        }
        choice
    }
    fn weight(&self, time: usize, s: f64) -> f64 {
        let (action, a) = self.policy(time, s);
        let priority = f64::from(self.c.priority) / 50.;
        priority
            * match action {
                Action::Protect | Action::Blank => 0.,
                Action::Essential => 1. + 6. * a,
                Action::Density => 1. + 2. * a,
                Action::Thin => 1. - a,
                Action::Retime => 1. + a * (1. + self.samples[time].frame.speed.min(1.) * 5.),
                Action::Auto => 1. + a,
            }
    }
    fn replay(&mut self, fx: &Effect, points: &Births) {
        self.rows.iter_mut().for_each(Row::clear);
        for (t, row) in points.iter().enumerate() {
            for &dot in row.values() {
                footprint(fx, &mut self.rows, self.c, self.timing.forecast, t, dot, 1);
            }
        }
    }
    fn target(&mut self, fx: &Effect, t: usize) -> Option<Target> {
        let sample = &self.samples[t];
        let m = self.rows[t].metrics();
        if !m.active || m.longest_px < self.c.gap_px {
            return None;
        }
        let s = (m.arc[0] + m.arc[1]) * 0.5;
        let pen = self.e.geometry.stroke.as_ref()?;
        let map = Guide::new(fx, self.e, 0, t as u32, false);
        let mut best = None;
        let mut closest = f64::INFINITY;
        for (rank, &slot) in sample.order.iter().enumerate() {
            if self.slots[t].contains(&slot) {
                continue;
            }
            let i = index(self.e, slot);
            if pen.ids[i] >= 8192 {
                continue;
            }
            let arc = self.marks[i].0;
            if self.policy(t, arc).0.locked() {
                continue;
            }
            let dist = (arc - s).abs();
            let interpolate = self.c.profile == Profile::Repair
                && rank >= sample.locked
                && dist < closest
                && !matches!(
                    self.policy(t, s).0,
                    Action::Protect | Action::Blank | Action::Retime
                )
                && pen.connects(s.min(arc), s.max(arc));
            if interpolate {
                closest = dist;
            }
            for remap in [None, Some(s)]
                .into_iter()
                .take(1 + usize::from(interpolate))
            {
                let mut dust = self.e.dust;
                dust.scale = self.e.appearance.scale.at(t as u32);
                pen.appearance_at(t as u32, i, &mut dust, remap);
                let local = remap.map_or_else(
                    || self.e.local_point(t as u32, i),
                    |a| pen.point_at(t as u32, i, &self.e.geometry.samples, a),
                );
                let dot = Dot {
                    position: map.point(local),
                    scale: dust.scale,
                };
                let gain = footprint(fx, &mut self.rows, self.c, self.timing.forecast, t, dot, 2)
                    * self.weight(t, remap.unwrap_or(arc));
                if gain > 0. && best.as_ref().is_none_or(|p: &Target| p.gain < gain) {
                    best = Some(Target {
                        slot,
                        arc: remap,
                        dot,
                        gain,
                    });
                }
            }
        }
        best
    }
    fn donors(
        &mut self,
        fx: &Effect,
        layer: usize,
        b: &Births,
        pool: &mut [Vec<Source>],
        adaptive: bool,
    ) {
        for (t, slots) in self.slots.iter().enumerate() {
            let sample = &self.samples[t];
            if (!adaptive && slots.len() <= sample.floor)
                || self.c.held(t as u32)
                || self.windows[t].1 == 0
                || !self.stats.frames[t].active
            {
                continue;
            }
            for &slot in slots {
                if sample.order[..sample.locked].contains(&slot) {
                    continue;
                }
                let i = index(self.e, slot);
                let Some(&dot) = b[t].get(&i) else { continue };
                let s = self.marks[i].0;
                if self.policy(t, s).0.locked() {
                    continue;
                }
                let loss = footprint(fx, &mut self.rows, self.c, self.timing.forecast, t, dot, -2)
                    * self.weight(t, s);
                pool[t].push(Source {
                    layer,
                    time: t,
                    slot,
                    dot,
                    loss,
                });
            }
        }
    }
}

fn windows(start: u32, cfg: &cadence::Settings, samples: &[Sample]) -> Vec<(usize, usize)> {
    let mut out = vec![(0, 0); samples.len()];
    let limit = cfg.until(samples.len() as u32) as usize;
    let mut t = cfg.start.max(start) as usize;
    while t < limit {
        let mut end = (t + cfg.window as usize).min(limit);
        if let Some(&cut) = cfg.boundaries.iter().find(|&&b| b as usize > t) {
            end = end.min(cut as usize);
        }
        // Do not borrow across a blank interval.
        let mut i = t;
        while i < end {
            if !samples[i].frame.active {
                i += 1;
                continue;
            }
            let a = i;
            while i < end && samples[i].frame.active {
                i += 1;
            }
            out[a..i].fill((a, i));
        }
        t = end;
    }
    out
}
struct Swap {
    d: Source,
    to: usize,
    t: usize,
    target: Target,
}
fn arrange(fx: &Effect, tracks: &mut [Track<'_>], points: &[Births], cap: usize) -> Vec<Swap> {
    let mut swaps = vec![];
    let mut load: Vec<_> = fx
        .source_profile()
        .unwrap()
        .iter()
        .map(|p| p.commands as usize)
        .collect();
    let mut donors = vec![vec![]; load.len()];
    let mut demand = vec![];
    for (i, tr) in tracks.iter_mut().enumerate() {
        tr.donors(fx, i, &points[i], &mut donors, false);
        for (t, m) in tr.stats.frames.iter().enumerate() {
            if m.active
                && !tr.c.held(t as u32)
                && m.longest_px >= tr.c.gap_px
                && tr.windows[t].1 > 0
                && tr.slots[t].len() < tr.samples[t].order.len()
            {
                let score = tr.weight(t, (m.arc[0] + m.arc[1]) / 2.)
                    * (m.longest_px / tr.c.gap_px + m.before * 2.)
                    * (1. + tr.samples[t].frame.speed.min(1.));
                demand.push((score, i, t));
            }
        }
    }
    demand.sort_by(|a, b| b.0.total_cmp(&a.0));
    for d in &mut donors {
        d.sort_by(|a, b| a.loss.total_cmp(&b.loss))
    }
    let mut fuel = 2_000_000usize;
    for _ in 0..2 {
        for &(_, to, t) in &demand {
            let dest = &tracks[to];
            if fuel == 0 || dest.stats.frames[t].removed > 0 {
                continue;
            }
            let (a, b) = dest.windows[t];
            let mut best = None;
            for (src, pool) in donors.iter().enumerate().take(b).skip(a) {
                if src != t && load[t] >= cap {
                    continue;
                }
                for d in pool {
                    if fuel == 0 {
                        break;
                    }
                    fuel -= 1;
                    let tr = &tracks[d.layer];
                    let cross = d.layer != to;
                    if cross {
                        if dest.c.profile != Profile::Repair
                            || tr.c.profile != Profile::Repair
                            || dest.c.group.is_empty()
                            || dest.c.group != tr.c.group
                            || tr.c.priority > dest.c.priority
                            || tr.stats.donated >= tr.quota
                            || tr.windows[src] != tr.windows[t]
                        {
                            continue;
                        }
                    } else if src == t {
                        continue;
                    }
                    if tr.stats.frames[src].added > 0 || tr.stats.frames[src].removed > 0 {
                        continue;
                    }
                    let cost = d.loss * (1. + 0.02 * src.abs_diff(t) as f64)
                        + 0.01 * src.abs_diff(t) as f64;
                    if best.is_none_or(|(c, _): (_, Source)| c > cost) {
                        best = Some((cost, *d))
                    }
                    break;
                }
            }
            let Some((_, d)) = best else { continue };
            let tr = &mut tracks[d.layer];
            let s = d.time;
            let loss = footprint(fx, &mut tr.rows, tr.c, tr.timing.forecast, s, d.dot, -2)
                * tr.weight(s, tr.marks[index(tr.e, d.slot)].0);
            let Some(target) = tracks[to].target(fx, t) else {
                continue;
            };
            if target.gain <= loss * 1.05 {
                continue;
            }
            swaps.push(Swap { d, to, t, target });
            let tr = &mut tracks[d.layer];
            tr.slots[s].retain(|&v| v != d.slot);
            tr.stats.frames[s].removed += 1;
            footprint(fx, &mut tr.rows, tr.c, tr.timing.forecast, s, d.dot, -1);
            if d.layer != to {
                tr.stats.donated += 1;
            }
            let tr = &mut tracks[to];

            tr.slots[t].push(target.slot);
            tr.stats.frames[t].added += 1;
            footprint(fx, &mut tr.rows, tr.c, tr.timing.forecast, t, target.dot, 1);
            load[s] -= 1;
            load[t] += 1;
        }
    }

    swaps
}

// Rebuild every trial from the accepted contour plan. Removing a transfer
// must restore both its debit and its credit, including the original order.
fn bake(fx: &Effect, tracks: &mut [Track<'_>], swaps: &[Swap]) -> Plan {
    let mut plan = Plan::default();
    for e in &fx.emitters {
        if let Some(p) = &e.pulses {
            plan.rows.insert(e.id.clone(), p.clone());
        }
    }
    for tr in tracks.iter_mut() {
        tr.stats = Stats {
            frames: std::mem::take(&mut tr.stats.frames),
            ..Stats::default()
        };
        for (t, f) in tr.stats.frames.iter_mut().enumerate() {
            if f.added + f.removed > 0 {
                tr.slots[t] = if tr.e.paints(t as u32) {
                    tr.e.selection(t as u32).indices(0).collect()
                } else {
                    vec![]
                };
                f.added = 0;
                f.removed = 0;
            }
        }
    }
    for &Swap { d, to, t, target } in swaps {
        let tr = &mut tracks[d.layer];
        let s = d.time;
        tr.slots[s].retain(|&v| v != d.slot);
        tr.stats.frames[s].removed += 1;
        let op = Move {
            from: tr.e.id.clone(),
            to: tracks[to].e.id.clone(),
            source: s as u32,
            target: t as u32,
            count: 1,
        };
        if d.layer != to {
            tracks[d.layer].stats.moves.push(op.clone());
            tracks[d.layer].stats.donated += 1;
            tracks[to].stats.received += 1;
        }
        let tr = &mut tracks[to];
        tr.stats.moves.push(op);
        tr.slots[t].push(target.slot);
        tr.stats.frames[t].added += 1;
        if let Some(arc) = target.arc {
            tr.stats.interpolated += 1;
            Arc::make_mut(plan.repairs.entry(tr.e.id.clone()).or_default())
                .insert((t as u32, index(tr.e, target.slot)), arc);
        }
    }
    for tr in tracks {
        for (t, row) in tr.slots.iter_mut().enumerate() {
            let m = tr.stats.frames[t];
            if m.added + m.removed > 0 {
                row.sort_unstable();
                Arc::make_mut(plan.rows.entry(tr.e.id.clone()).or_default())
                    .insert(t as u32, row.clone());
            }
        }
    }
    plan
}

fn frozen_phases(
    fx: &Effect,
    tracks: &[Track<'_>],
    names: &BTreeMap<&str, usize>,
) -> Result<cadence::Frozen> {
    let mut fixed = cadence::Frozen::default();
    for (time, changes) in fx.temporal.rows.iter().enumerate() {
        if !tracks.iter().any(|tr| {
            tr.windows[time].1 == 0
                || tr.c.held(time as u32)
                || tr.samples[time].locked > 0
                || !tr.c.rules.is_empty()
                || !tr.timing.pins.is_empty()
        }) {
            continue;
        }
        let (sites, direct) = fx.material_frame(time as u32)?;
        for (out, site) in sites.iter().enumerate() {
            let Some(&id) = names.get(site.emitter) else {
                continue;
            };
            let tr = &tracks[id];
            if direct
                .binary_search_by_key(&fx.focus_origin(time as u32, out), |s| s.ordinal)
                .is_err()
            {
                continue;
            }
            let i = (site.index & !crate::effect::PROTECTED_INDEX) as usize;
            if !tr.fixed(time, i) {
                continue;
            }
            let phase = changes
                .binary_search_by_key(&out, |c| c.output)
                .ok()
                .map_or(([0.; 3], None, None), |j| {
                    (changes[j].delta, changes[j].color, Some(changes[j].arc))
                });
            fixed
                .entry(site.emitter.to_owned())
                .or_default()
                .insert((time as u32, i), phase);
        }
    }
    Ok(fixed)
}

pub(in crate::effect::cadence) fn refine(
    bytes: &[u8],
    fx: &Effect,
    analysis: &[Vec<Sample>],
    report: &mut Report,
    cap: usize,
) -> Result<Option<Effect>> {
    let mut tracks = Vec::new();
    let mut names = BTreeMap::new();
    let mut remaining = 1_200_000usize;
    for (id, (layer, samples)) in report.layers.iter_mut().zip(analysis).enumerate() {
        let e = fx.emitters.iter().find(|e| e.id == layer.id).unwrap();
        if fx.sample_locked(&e.id) {
            continue;
        }
        let timing = e.cadence.as_ref().unwrap();
        let Some(c) = timing.screen.as_deref() else {
            continue;
        };
        let cost = samples
            .iter()
            .filter(|s| s.frame.active)
            .map(|s| s.order.len().max(4))
            .sum::<usize>()
            * c.cameras.len()
            * (timing.forecast as usize + 1);
        if samples.is_empty()
            || layer.note.starts_with("轮廓分析量过大")
            || e.placement.copies() != 1
            || e.stream.is_some()
            || fx.contacts.is_some()
            || samples.iter().any(|r| r.order.len() > 128)
            || cost > remaining
            || tracks.len() >= 32
        {
            layer.screen=Some(Stats{warning:"保留原节奏。补笔支持单副本直接笔触，最多 32 层、每笔 128 点，请缩短时长或降低采样".into(),..Default::default()});
            continue;
        }
        remaining -= cost;
        let marks = e.geometry.stroke.as_ref().unwrap().cadence_marks();
        let crate::effect::Schedule::Repeating { start_tick, .. } = e.schedule else {
            unreachable!()
        };
        let windows = windows(start_tick, timing, samples);
        let rows = samples
            .iter()
            .enumerate()
            .map(|(t, s)| {
                if windows[t].1 > 0 {
                    Row::build(fx, e, s, &marks, t as u32, c)
                } else {
                    Row::default()
                }
            })
            .collect();
        let slots: Vec<Vec<_>> = (0..fx.duration)
            .map(|t| {
                if e.paints(t) {
                    e.selection(t).indices(0).collect()
                } else {
                    vec![]
                }
            })
            .collect();
        let quota = (slots
            .iter()
            .enumerate()
            .filter(|(t, _)| windows[*t].1 > 0)
            .map(|(_, v)| v.len())
            .sum::<usize>() as f64
            * c.lend)
            .floor() as u32;
        names.insert(e.id.as_str(), tracks.len());
        tracks.push(Track {
            id,
            e,
            c,
            timing,
            samples,
            marks,
            rows,
            slots,
            windows,
            stats: Stats::default(),
            zones: segments::Zones::default(),
            quota,
        });
    }
    if tracks.is_empty() {
        return Ok(None);
    }
    let before = births(fx, &names)?;
    for (tr, b) in tracks.iter_mut().zip(&before) {
        tr.replay(fx, b);
        tr.stats.frames = Row::timeline(&tr.rows, fx.looping);
        tr.zones = segments::Zones::build(tr);
    }

    let cap = if fx
        .sampling
        .as_ref()
        .is_some_and(|policy| policy.headroom(cap) > 0)
    {
        cap
    } else {
        cap.min(report.after.peak)
    };
    // A stroke-specific cap explicitly reserves headroom. When inheriting
    // a shared scene budget keep the existing peak for neighbouring effects.
    let ceiling = if tracks.iter().all(|tr| tr.timing.alive_limit != 0) {
        report.alive_limit
    } else {
        report.alive_limit.min(report.after.alive)
    };
    let frozen = Arc::new(frozen_phases(fx, &tracks, &names)?);
    let mut swaps = arrange(fx, &mut tracks, &before, cap);
    let mut result = None;
    let mut warning = "";
    for round in 0..4 {
        if swaps.is_empty() {
            break;
        }
        let mut plan = bake(fx, &mut tracks, &swaps);
        plan.frozen = frozen.clone();
        warning = "补笔复算超出原预算或在场上限，保留原排程";
        let Ok(trial) = super::super::candidate_layout(bytes, &plan) else {
            break;
        };
        let Ok(cost) = Budget::measure(&trial) else {
            break;
        };
        if !trial.counts.within_limits() || cost.total != report.after.total || cost.peak > cap {
            swaps.truncate(swaps.len() / 2);
            continue;
        }
        let after = births(&trial, &names)?;
        let mut gain = 0.;
        let mut blocked = vec![false; fx.duration as usize];
        let mut deltas = vec![];
        let mut worse = false;
        let mut timelines = vec![];
        for (tr, (b, a)) in tracks.iter_mut().zip(before.iter().zip(&after)) {
            tr.replay(&trial, a);
            let timeline = Row::timeline(&tr.rows, fx.looping);
            if tr.c.continuity != super::Continuity::Off {
                worse |= continuity::cost(tr.c, &timeline)
                    > continuity::cost(tr.c, &tr.stats.frames) + 1e-7;
            }
            timelines.push(timeline);
            let mut changes = vec![];
            for (t, (m, row)) in tr.stats.frames.iter().zip(&tr.rows).enumerate() {
                let new = row.metrics();
                let delta = (m.before - new.after) * f64::from(tr.c.priority);
                gain += delta;
                changes.push(delta);
                blocked[t] |= b[t]
                    .iter()
                    .any(|(&i, d)| tr.fixed(t, i) && a[t].get(&i) != Some(d));
                blocked[t] |= b[t].len() + m.added as usize != a[t].len() + m.removed as usize;
            }
            deltas.push(changes);
        }
        // An equal-priority donor should not be starved by a longer,
        // more visible neighbour. Discard the costly exchanges and replay.
        let regret: Vec<bool> = deltas
            .iter()
            .map(|d| d.iter().sum::<f64>() < -1e-7)
            .collect();
        let unfair = |op: &Swap| {
            op.d.layer != op.to
                && regret[op.d.layer]
                && tracks[op.d.layer].c.priority == tracks[op.to].c.priority
        };
        if gain > 1e-7
            && !worse
            && !blocked.contains(&true)
            && cost.alive <= ceiling
            && !swaps.iter().any(unfair)
        {
            for (tr, timeline) in tracks.iter_mut().zip(timelines) {
                for (m, row) in tr.stats.frames.iter_mut().zip(timeline) {
                    *m = super::Metrics {
                        before: m.before,
                        added: m.added,
                        removed: m.removed,
                        original_px: m.original_px,
                        ..row
                    };
                }
            }
            report.after = cost;
            result = Some(trial);
            warning = "";
            break;
        }
        if cost.alive <= ceiling {
            warning = "复算后未降低加权缺口，或实际接纳量有变，保留原排程";
        }
        // Do not discard distant windows for one short overload. In the last
        // attempt also remove weak transfers that depend on temporal neighbours.
        let hot: Vec<_> = trial
            .source_profile()
            .unwrap()
            .iter()
            .map(|p| p.alive() > ceiling)
            .collect();
        let n = swaps.len();
        swaps.retain(|op| {
            if blocked[op.d.time] || blocked[op.t] {
                return false;
            }
            if unfair(op) && (round > 0 || op.d.loss > 0. || deltas[op.d.layer][op.d.time] < 0.) {
                return false;
            }
            let window = if round == 0 { 12 } else { 40 };
            if (0..window)
                .any(|u| (fx.looping || op.t + u < hot.len()) && hot[(op.t + u) % hot.len()])
            {
                return false;
            }
            let local = |i: usize, t: usize| deltas[i].iter().skip(t).take(3).sum::<f64>();
            let delta = local(op.to, op.t) + local(op.d.layer, op.d.time);
            delta > 0. || round == 0 && gain > 1e-7
        });
        if n == swaps.len() {
            // Stable demand ordering keeps the most urgent missing arcs.
            swaps.truncate(n / 2);
        }
    }
    // The coverage pass can roll back individual transfers at admission time.
    // Search the accepted plan, not the optimistic pre-admission forecast.
    // Keep the legacy continuity bake as the exact comparator. A rejected
    // adaptive trial must revert to it, including its repaired arc positions.
    for adaptive in [false, true] {
        if !tracks.iter().any(|t| {
            if adaptive {
                !t.c.balance.disabled()
            } else {
                t.c.continuity != super::Continuity::Off
            }
        }) {
            continue;
        }
        if result.is_none() {
            swaps.clear();
            bake(fx, &mut tracks, &swaps);
        }
        let src = result.as_ref().unwrap_or(fx);
        let current = births(src, &names)?;
        let mut donors = vec![vec![]; fx.duration as usize];
        let mut load: Vec<_> = src
            .source_profile()
            .unwrap()
            .iter()
            .map(|p| p.commands as usize)
            .collect();
        for (i, (tr, b)) in tracks.iter_mut().zip(&current).enumerate() {
            tr.replay(src, b);
            if adaptive {
                tr.zones.capture(&tr.stats, &tr.slots);
            }
            tr.donors(src, i, b, &mut donors, adaptive);
        }
        for d in &mut donors {
            d.sort_by(|a, b| a.loss.total_cmp(&b.loss));
        }
        let keep = swaps.len();
        let snapshot: Vec<_> = tracks.iter().map(|tr| tr.stats.clone()).collect();
        if adaptive {
            segments::refine(src, &mut tracks, &donors, &mut load, cap, &mut swaps);
        } else {
            continuity::refine(src, &mut tracks, &donors, &mut load, cap, &mut swaps);
        }
        let mut accepted = false;
        for round in 0..6 {
            if swaps.len() <= keep {
                break;
            }
            let mut plan = bake(fx, &mut tracks, &swaps);
            plan.frozen = frozen.clone();
            let Ok(trial) = super::super::candidate_layout(bytes, &plan) else {
                break;
            };
            let cost = Budget::measure(&trial)?;
            let ok = trial.counts.within_limits()
                && cost.total == report.after.total
                && cost.peak <= cap
                && cost.alive <= ceiling
                && (!adaptive || cost.alive <= report.after.alive);
            if ok {
                let after = births(&trial, &names)?;
                let mut better = false;
                let mut rejected = vec![false; tracks.len()];
                for (i, tr) in tracks.iter_mut().enumerate() {
                    let mut safe = true;
                    tr.replay(&trial, &after[i]);
                    let timeline = Row::timeline(&tr.rows, fx.looping);
                    let prev = &snapshot[i].frames;
                    let delta = continuity::cost(tr.c, prev) - continuity::cost(tr.c, &timeline);
                    let mut mean = 0.;
                    let mut count = 0;
                    if !adaptive || tr.c.balance.disabled() {
                        better |= delta > 1e-7;
                        safe &= delta >= -1e-7;
                    } else {
                        let (guard, gain) = tr.zones.verify(tr, &timeline);
                        safe &= guard;
                        better |= gain;
                    }
                    for (t, (old, new)) in prev.iter().zip(timeline).enumerate() {
                        let m = &tr.stats.frames[t];
                        let b = &before[i][t];
                        let a = &after[i][t];
                        safe &= b.len() + m.added as usize == a.len() + m.removed as usize
                            && !b
                                .iter()
                                .any(|(&j, d)| tr.fixed(t, j) && a.get(&j) != Some(d));
                        if new.active {
                            count += 1;
                            mean += new.after - old.after;
                            safe &= !new.vanished || old.vanished;
                            safe &= new.longest_px <= old.longest_px.max(tr.c.max_break_px) + 1e-6;
                        }
                        tr.stats.frames[t] = super::Metrics {
                            before: old.before,
                            original_px: old.original_px,
                            added: m.added,
                            removed: m.removed,
                            ..new
                        };
                    }
                    safe &= mean <= f64::from(count) * 0.005 + 1e-7;
                    rejected[i] = !safe;
                }
                if !rejected.contains(&true) && better {
                    report.after = cost;
                    result = Some(trial);
                    warning = "";
                    accepted = true;
                    break;
                }
                // Admission and final dust lifetime may invalidate a single
                // layer. Keep the other layers' proposals and replay them.
                if adaptive
                    && rejected.contains(&true)
                    && swaps[keep..].iter().any(|op| !rejected[op.to])
                {
                    let n = swaps.len();
                    let proposals = swaps.split_off(keep);
                    swaps.extend(proposals.into_iter().filter(|op| !rejected[op.to]));
                    if swaps.len() < n {
                        continue;
                    }
                }
            } else if adaptive
                && swaps[keep..].iter().any(|op| op.d.time == op.t)
                && swaps[keep..].iter().any(|op| op.d.time != op.t)
            {
                // At the live cap, prefer conserving each exposure's
                // particle count before dropping unrelated layers.
                let proposals = swaps.split_off(keep);
                swaps.extend(proposals.into_iter().filter(|op| op.d.time == op.t));
                continue;
            }
            // Retry the most severe problems first, retaining both sides of
            // every transfer. Never remove an already accepted 0.74 transfer.
            let n = swaps.len() - keep;
            let count = match n {
                0 | 1 => 0,
                2 | 3 => n - 1,
                _ if round >= 4 => 1,
                _ if round >= 2 => 3,
                _ => n.div_ceil(2),
            };
            swaps.truncate(keep + count);
        }
        if !accepted {
            swaps.truncate(keep);
            bake(fx, &mut tracks, &swaps);
            for (tr, saved) in tracks.iter_mut().zip(snapshot) {
                tr.stats = saved;
            }
        }
    }
    for tr in tracks {
        let mut stats = tr.stats;
        if !warning.is_empty() {
            for m in &mut stats.frames {
                m.added = 0;
                m.removed = 0;
            }
            stats = Stats {
                frames: stats.frames,
                warning: warning.into(),
                ..Default::default()
            };
        } else if !stats.frames.iter().any(|m| m.active) {
            stats.warning = "在所选时段与机位内没有可见线段".into();
        }
        if !stats.moves.is_empty() {
            report.layers[tr.id].note.clear();
        }
        tr.zones.finish(&mut stats);
        report.layers[tr.id].screen = Some(stats);
    }
    Ok(result)
}
