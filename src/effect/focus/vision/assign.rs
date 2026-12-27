//! Resolve stable event identities before any thinning. Motion, collision
//! and dispatch have already finished when this module runs.
use super::super::{PROTECTED_INDEX, dot, smooth, sub};
use super::{
    Birth, Dot, Effect, Frame, Lane, Mode, Plan, Program, Report, Result, Stats, Vec3, View,
};
use crate::style::Role;
use anyhow::ensure;
use std::collections::HashMap;

pub(super) fn event_lanes(e: &Effect, lanes: &mut Vec<Lane>) -> HashMap<u32, usize> {
    let mut events = HashMap::new();
    let Some(report) = e.simulation_report() else {
        return events;
    };
    for tr in report
        .tracks
        .iter()
        .filter(|tr| tr.samples.iter().any(|s| s.visible))
    {
        let mut keys = vec![tr.birth];
        keys.extend(tr.events.iter().map(|event| event.tick));
        if let Some(last) = tr.samples.last() {
            keys.push(last.tick);
        }
        keys.sort_unstable();
        events.insert(tr.body_index(), lanes.len());
        lanes.push(Lane {
            signature: format!("body.{:016x}", tr.seed),
            priority: 8,
            keys,
            ..Lane::default()
        });
    }
    for inst in report.instances.iter().filter(|i| i.emitted != 0) {
        let tr = &report.tracks[inst.track];
        let Some(binding) = e.event_binding(tr.emitter, inst.binding) else {
            continue;
        };
        for i in 0..inst.layers.len().max(1) {
            let (base, locked, keys) = inst.contour_lane(binding, i);
            let layer = binding.clip.as_ref().and_then(|c| c.layers.get(i));
            events.insert(base, lanes.len());
            lanes.push(Lane {
                signature: layer.map_or_else(
                    || format!("event.{:?}.{}", binding.shape, binding.count),
                    |l| format!("clip.{:?}.{}.{}", l.shape, l.count, l.petals),
                ),
                instance: inst.key.clone(),
                emitter: String::new(),
                binding: Some(inst.binding),
                layer: layer.map(|_| i),
                arc_ids: Vec::new(),
                priority: layer.map_or(5, |l| l.priority),
                locked,
                keys,
            });
        }
    }
    events
}

impl Program {
    pub(in crate::effect::focus) fn plan(
        self,
        e: &Effect,
        views: &[View],
        rows: &mut [Vec<Dot<'_>>],
    ) -> Result<Plan> {
        let mut lanes = vec![];
        let events = event_lanes(e, &mut lanes);
        let signatures: HashMap<_, _> = e.emitters.iter().map(|r| (r.id.as_str(), r)).collect();
        let mut layers = HashMap::new();
        let mut seen = vec![false; self.rules.len()];
        let mut report = Report {
            views: views.to_vec(),
            before: Stats::new(views.len()),
            after: Stats::new(views.len()),
            ..Report::default()
        };
        let mut births = Vec::with_capacity(rows.len());
        for (t, row) in rows.iter().enumerate() {
            let t = t as u32;
            let mut active = Vec::with_capacity(row.len());
            let mut anchors = HashMap::<usize, usize>::new();
            for d in row.iter().filter(|d| !d.edit.skip) {
                let index = d.index & !PROTECTED_INDEX;
                let lane = if let Some(&id) = events.get(&(index & !31)) {
                    if lanes[id].emitter.is_empty() {
                        lanes[id].emitter = d.layer.to_owned();
                    }
                    id
                } else {
                    *layers.entry(d.layer).or_insert_with(|| {
                        lanes.push(Lane {
                            signature: signatures[d.layer].brush_signature.clone(),
                            arc_ids: signatures[d.layer].arc_ids(),
                            emitter: d.layer.to_owned(),
                            priority: 5,
                            ..Lane::default()
                        });
                        lanes.len() - 1
                    })
                };
                let src = &lanes[lane];
                let rule = self.rules.iter().rposition(|r| {
                    t >= r.start
                        && (r.end == 0 || t < r.end)
                        && (r.emitter.is_empty() || r.emitter == src.emitter)
                        && (r.instance.is_empty() || r.instance == src.instance)
                        && (r.binding.is_none() || r.binding == src.binding)
                        && (r.layer.is_none() || r.layer == src.layer)
                });
                if let Some(i) = rule {
                    seen[i] = true;
                }
                let settings = rule.map(|i| &self.rules[i]);
                let pinned = src.locked
                    || src.keys.binary_search(&t).is_ok()
                    || d.index & PROTECTED_INDEX != 0
                    || d.subject()
                    || d.allow()
                    || settings.is_some_and(|r| r.protect);
                let priority = if pinned {
                    10
                } else if src.binding.is_some() || !src.keys.is_empty() {
                    src.priority
                } else {
                    match d.dust.role {
                        Role::Main | Role::Edge => 9,
                        Role::Spark | Role::After => 2,
                        _ => 5,
                    }
                };
                let mut dust = d.dust;
                dust.scale = d.size();
                dust.color = d.color();
                report.truncated |= self.weight(dust.kind, dust.scale, self.history + 1) > 0.;
                active.push(Birth {
                    paint: None,
                    lane,
                    index: d.index,
                    origin: d.pos,
                    dust,
                    after: Some(dust.scale),
                    mode: settings.map_or(self.mode, |r| r.mode),
                    priority,
                    pinned,
                    protected: pinned,
                    rule,
                });
                // An admitted clip layer retains at least its first available
                // material sample even if joint allocation removed point zero.
                if src.binding.is_some() || !src.keys.is_empty() {
                    let anchor = anchors.entry(lane).or_insert(active.len() - 1);
                    if d.index < active[*anchor].index {
                        *anchor = active.len() - 1;
                    }
                }
            }
            for i in anchors.into_values() {
                active[i].protected = true;
            }
            births.push(active);
        }
        report.unmatched = seen
            .iter()
            .enumerate()
            .filter_map(|(i, &yes)| (!yes).then_some(i))
            .collect();
        let n = e.duration + if e.looping { 0 } else { self.history };
        let mut plan = Plan {
            p: self,
            rows: births,
            lanes,
            looping: e.looping,
            report,
        };
        let mut pressure: Vec<Vec<f64>> = plan.rows.iter().map(|r| vec![0.; r.len()]).collect();
        plan.paint(e)?;
        let shifted = plan.p.avoid
            && plan
                .rows
                .iter()
                .flatten()
                .any(|b| b.paint.as_ref().is_some_and(|p| p.offset != [0.; 3]));
        let mut comparisons = 0usize;
        for tick in 0..n {
            let active: usize = plan.window(tick).map(|(t, _)| plan.rows[t].len()).sum();
            let targets = plan.rows.get(tick as usize).map_or(0, Vec::len);
            comparisons = comparisons
                .saturating_add(active.saturating_mul(targets).saturating_mul(views.len()));
            ensure!(
                active <= 65536 && comparisons <= 320_000_000,
                "动态轮廓超出 65536 个回看样点或 3.2 亿次比较，请缩短回看长度或减少采样"
            );
            let before = plan.inspect(tick, true, |_, s, risk, _| {
                if !shifted {
                    let a = &mut pressure[s.tick][s.i];
                    *a = risk.iter().copied().fold(*a, f64::max);
                }
            });
            if shifted {
                plan.inspect(tick, false, |_, s, risk, _| {
                    let a = &mut pressure[s.tick][s.i];
                    *a = risk.iter().copied().fold(*a, f64::max);
                });
            }
            plan.report.before.observe(&before);
            plan.report.frames.push(Frame {
                tick,
                before,
                ..Frame::default()
            });
        }
        plan.grade(&pressure);
        if plan.p.budget > 0 {
            plan.reserve();
        }
        for b in plan.rows.iter().flatten().filter(|b| b.after.is_some()) {
            for i in b.selected() {
                plan.report.brushes[i].emitted += 1;
            }
            plan.report.truncated |=
                plan.p
                    .weight(b.dust.kind, b.after.unwrap(), plan.p.history + 1)
                    > 0.;
        }
        for tick in 0..n {
            let after = plan.inspect(tick, false, |_, _, _, _| {});
            plan.report.after.observe(&after);
            plan.report.frames[tick as usize].after = after;
        }
        // Compose the result with the earlier focus pass. Use the original
        // scale as divisor because focus may already have clamped it.
        for (row, active) in rows.iter_mut().zip(&plan.rows) {
            for (d, b) in row.iter_mut().filter(|d| !d.edit.skip).zip(active) {
                match b.after {
                    None => d.edit.skip = true,
                    Some(scale) if scale != b.dust.scale => d.edit.grain = scale / d.dust.scale,
                    _ => (),
                }
                if b.paint.is_some() {
                    d.pos = b.position(false);
                    d.dust.color = b.tint(false);
                    d.edit.gain = 1.;
                }
                if b.protected
                    && (b.paint.is_some()
                        || b.mode != Mode::Natural
                        || plan.p.avoid
                        || plan.p.budget > 0)
                {
                    d.edit.principal = true;
                }
            }
        }
        Ok(plan)
    }
}

// A stable spatial order avoids flicker caused by re-rolling a random gate.
fn rank(index: u32) -> f64 {
    ((index.wrapping_mul(2654435761) >> 16) as f64 + 0.5) / 65536.
}

impl Plan {
    fn grade(&mut self, pressure: &[Vec<f64>]) {
        let p = &self.p;
        let mut previous = HashMap::new();
        let mut refreshed = HashMap::new();
        let mut anchors: HashMap<(usize, u32), (u32, Vec3, f64)> = HashMap::new();
        let n = self.rows.len() as u32;
        if self.looping {
            for (t, row) in self.rows.iter().enumerate() {
                for b in row {
                    previous.insert((b.lane, b.index), (t as u32, b.position(false)));
                }
            }
        }
        for (t, row) in self.rows.iter_mut().enumerate() {
            for (b, &risk) in row.iter_mut().zip(&pressure[t]) {
                let current = t as u32 + n;
                let at = b.position(false);
                let last = previous.insert((b.lane, b.index), (current, at));
                if b.pinned && b.paint.is_none() {
                    continue;
                }
                let (speed, gap) = last.map_or((0., u32::MAX), |(t, position)| {
                    let gap = (current - t).max(1);
                    let d = sub(at, position);
                    (libm::sqrt(dot(d, d)) / gap as f64, gap)
                });
                let rule = b.rule.map(|i| &p.rules[i]);
                let (start, end) = b
                    .paint
                    .as_ref()
                    .and_then(|q| q.clock)
                    .unwrap_or_else(|| rule.map_or((0, 0), |r| (r.start, r.end)));
                let end = if end == 0 { n } else { end };
                let elapsed = t as u32 - start;
                let motion = smooth(speed / (0.03 + 0.14 * b.dust.scale));
                let linger = if gap <= p.history {
                    p.weight(b.dust.kind, b.dust.scale, gap)
                } else {
                    0.
                };
                let mut grain = 1.;
                let mut thin = 0.;
                let mut skip = false;
                let mode = if b.pinned && b.paint.as_ref().is_none_or(|q| q.mode.is_none()) {
                    Mode::Natural
                } else {
                    b.mode
                };
                match mode {
                    Mode::Natural => (),
                    Mode::Crisp => {
                        grain -= p.strength * (0.12 + 0.34 * motion + 0.1 * linger);
                        thin = p.strength * linger * (1. - motion) * 0.1;
                    }
                    Mode::Trail => {
                        // Keep a fast stroke continuous, coalesce only when
                        // the previous birth still covers the same point.
                        grain -= p.strength * 0.12 * (1. - motion);
                        thin = p.strength * linger * (1. - motion) * 0.4;
                    }
                    Mode::Dissolve => {
                        let fade = smooth(elapsed as f64 / f64::from((end - start - 1).max(1)));
                        grain -= p.strength * fade * 0.78;
                        thin = p.strength * fade * 0.76;
                    }
                    Mode::Custom => {
                        grain = rule.map_or(p.grain, |r| r.grain);
                        let interval = rule.map_or(p.refresh, |r| r.refresh);
                        // Do not require a tick to line up with a global grid.
                        // A schedule starting off-beat must still be visible.
                        skip = refreshed
                            .get(&(b.lane, b.index, b.rule))
                            .is_some_and(|&at| current - at < interval);
                    }
                }
                if p.avoid && !b.pinned {
                    let amount = p.strength * risk * (1. - 0.06 * b.priority as f64);
                    grain *= 1. - 0.62 * amount;
                    thin = thin.max(amount * if b.dust.kind.dust() { 0.24 } else { 0.70 });
                }
                let phase = if b.mode == Mode::Dissolve {
                    0
                } else {
                    elapsed / 3
                };
                let mut scale = (b.dust.scale * grain).max(0.01);
                if let Some(q) = &b.paint {
                    let mut keep = q.density;
                    if b.dust.kind.dust() {
                        scale = q.scale(grain);
                    } else {
                        keep *= q.glow.min(1.);
                    }
                    if q.glow > 1. {
                        thin *= 2. - q.glow;
                    }
                    let material = self.lanes[b.lane].id(b.index);
                    skip |= rank(material.wrapping_add((t as u32).wrapping_mul(97_127))) >= keep;
                    // Reserve another sample only once the last *reserved*
                    // one would die or fall behind the moving contour. An
                    // optional sample may still be dropped by the live cap.
                    if q.locks.continuity {
                        let key = (b.lane, b.index & !PROTECTED_INDEX);
                        let gap = anchors.get(&key).is_none_or(|&(t, pos, size)| {
                            let d = sub(at, pos);
                            let age = current - t;
                            age > p.history
                                || age > 4
                                || dot(d, d) > (size * 0.15).powi(2)
                                || p.weight(b.dust.kind, size, age) < 0.6
                        });
                        b.protected |= gap;
                        if b.protected {
                            anchors.insert(key, (current, at, scale));
                        }
                    }
                }
                if !b.protected && (skip || rank(b.index.wrapping_add(phase)) < thin) {
                    b.after = None;
                } else {
                    if b.mode == Mode::Custom {
                        refreshed.insert((b.lane, b.index, b.rule), current);
                    }
                    if b.dust.kind.dust() {
                        b.after = Some(scale);
                    }
                }
            }
        }
    }

    // Reserve whole lifetimes rather than repeatedly chopping the current
    // frame. Loop copies of a single source must compete for the same slots.
    fn reserve(&mut self) {
        let mut order = vec![];
        for (t, row) in self.rows.iter().enumerate() {
            for (i, b) in row.iter().enumerate().filter(|(_, b)| b.after.is_some()) {
                order.push((!b.protected, 10 - b.priority, b.index.reverse_bits(), t, i));
            }
        }
        order.sort_unstable();
        let n = self.report.frames.len();
        let mut live = vec![0.; n];
        for (optional, _, _, t, i) in order {
            let b = &mut self.rows[t][i];
            let mut costs = [0.; 65];
            let mut over = false;
            for age in 0..=self.p.history as usize {
                let dt = age % n;
                let at = (t + dt) % n;
                let cost = self.p.weight(b.dust.kind, b.after.unwrap(), age as u32)
                    * b.dust.count.max(1) as f64;
                if cost == 0. {
                    break;
                }
                costs[dt] += cost;
                if optional && live[at] + costs[dt] > self.p.budget as f64 {
                    over = true;
                    break;
                }
            }
            if over {
                b.after = None;
            } else {
                for (dt, cost) in costs
                    .iter()
                    .take(n.min(self.p.history as usize + 1))
                    .enumerate()
                {
                    live[(t + dt) % n] += cost;
                }
            }
        }
    }
}
