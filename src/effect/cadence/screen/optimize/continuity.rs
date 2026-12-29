//! A second, bounded local search. Work on the actual 0.74 ledger, preserving
//! its debits and credits. No point can be borrowed twice.
use super::super::{Continuity, Metrics};
use super::*;

fn limit(c: &Settings) -> f64 {
    c.max_break_px
        * match c.continuity {
            Continuity::Expressive => 1.5,
            _ => 1.,
        }
}

fn risk(c: &Settings, m: Metrics) -> f64 {
    if !m.active || c.continuity == Continuity::Off {
        return 0.;
    }
    let over = (m.longest_px / limit(c) - 1.).max(0.);
    let lost = if m.vanished { 1. } else { 0. };
    let held = m.missing_ticks.saturating_sub(c.max_missing_ticks) as f64;
    let severity = match c.continuity {
        Continuity::Contour => 1.,
        Continuity::Balanced => 0.45,
        Continuity::Expressive => 0.15,
        Continuity::Off => 0.,
    };
    severity
        * (lost * 8. + over * (2. + over) + held.min(8.) * 0.05 * (m.longest_px / limit(c)).min(1.))
}

fn merit(tr: &Track, t: usize, m: Metrics) -> f64 {
    let arc = tr.rows[t].split(&m, 0.5);
    let (action, weight) = tr.policy(t, arc);
    if action.locked() || m.longest_px < tr.c.gap_px.min(tr.c.max_break_px) {
        return 0.;
    }
    let boost = if action == Action::Essential {
        weight * m.longest_px / limit(tr.c)
    } else {
        0.
    };
    tr.weight(t, arc) * (risk(tr.c, m) + boost)
}

pub(super) fn candidates(tr: &Track, fx: &Effect, t: usize, m: Metrics) -> Vec<Target> {
    let pen = tr.e.geometry.stroke.as_ref().unwrap();
    let map = kinematics::world(tr.e, &fx.parents, &fx.offsets, 0, t as u32).0;
    let sample = &tr.samples[t];
    let mut result = vec![];
    for fraction in [0.5, 1. / 3., 2. / 3.] {
        let split = tr.rows[t].split(&m, fraction);
        let action = tr.policy(t, split).0;
        if action.locked() {
            continue;
        }
        let best = sample
            .order
            .iter()
            .enumerate()
            .filter_map(|(rank, &slot)| {
                let i = index(tr.e, slot);
                let s = tr.marks[i].0;
                if pen.ids[i] >= 8192
                    || tr.slots[t].contains(&slot)
                    || tr.policy(t, s).0.locked()
                    || !pen.connects(s.min(split), s.max(split))
                {
                    return None;
                }
                Some(((s - split).abs(), rank, slot, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, rank, slot, i)) = best else {
            continue;
        };
        let arc =
            (tr.c.profile == Profile::Repair && rank >= sample.locked && action != Action::Retime)
                .then_some(split);
        let mut dust = tr.e.dust;
        dust.scale = tr.e.appearance.scale.at(t as u32);
        pen.appearance_at(t as u32, i, &mut dust, arc);
        let local = arc.map_or_else(
            || tr.e.local_point(t as u32, i),
            |s| pen.point_at(t as u32, i, &tr.e.geometry.samples, s),
        );
        let dot = Dot {
            position: map.point(local),
            scale: dust.scale,
        };
        result.push(Target {
            slot,
            arc,
            dot,
            gain: 0.,
        });
    }
    result
}

// Re-evaluate every exposure touched by either side of a transfer. In
// particular, overlapping afterglows must not be counted twice.
fn best_swap(
    fx: &Effect,
    tr: &mut Track,
    layer: usize,
    t: usize,
    sources: &[Vec<Source>],
    at_capacity: bool,
    fuel: &mut usize,
) -> Option<(Source, Target)> {
    let current = tr.rows[t].metrics();
    let options = candidates(tr, fx, t, current);
    if options.is_empty() {
        return None;
    }
    let horizon = tr.timing.forecast as usize;
    let (a, b) = tr.windows[t];
    let mut best = None;
    let mut score = 0.;
    let n = tr.rows.len();
    for s in a..b {
        if (s != t && at_capacity)
            || tr.slots[s].len() <= tr.samples[s].floor
            || tr.stats.frames[s].added > 0
        {
            continue;
        }
        let mut ticks = Vec::with_capacity(2 * (horizon + 1));
        for j in [s, t] {
            for k in j..=j + horizon.min(n - 1) {
                if !fx.looping && k >= n {
                    break;
                }
                if !ticks.contains(&(k % n)) {
                    ticks.push(k % n);
                }
            }
        }
        let was: Vec<_> = ticks.iter().map(|&k| tr.rows[k].metrics()).collect();
        let mut seen = 0;
        for &d in &sources[s] {
            if d.layer != layer
                || !tr.slots[s].contains(&d.slot)
                || tr.policy(s, tr.marks[index(tr.e, d.slot)].0).0 == Action::Essential
            {
                continue;
            }
            if *fuel == 0 {
                return best;
            }
            seen += 1;
            if seen > 5 {
                break;
            }
            let touch = |tr: &mut Track, u, dot, delta| {
                footprint(fx, &mut tr.rows, tr.c, tr.timing.forecast, u, dot, delta);
            };
            touch(tr, s, d.dot, -1);
            for target in &options {
                if *fuel == 0 {
                    break;
                }
                *fuel -= 1;
                touch(tr, t, target.dot, 1);
                let mut delta = 0.;
                let mut ok = true;
                for (&k, old) in ticks.iter().zip(&was) {
                    let new = tr.rows[k].metrics();
                    if (new.vanished && !old.vanished)
                        || new.longest_px > old.longest_px.max(limit(tr.c)) + 1e-6
                        || (k == t
                            && new.longest_px >= old.longest_px - 1e-6
                            && (new.vanished || !old.vanished))
                    {
                        ok = false;
                        break;
                    }
                    delta += (risk(tr.c, *old) - risk(tr.c, new)) + (old.after - new.after) * 0.5;
                    if k == t {
                        delta += (old.longest_px - new.longest_px) / limit(tr.c) * 0.25;
                    }
                }
                touch(tr, t, target.dot, -1);
                if ok && delta > score {
                    score = delta;
                    best = Some((d, *target));
                }
            }
            touch(tr, s, d.dot, 1);
        }
    }
    best
}

pub(super) fn refine(
    fx: &Effect,
    tracks: &mut [Track],
    pool: &[Vec<Source>],
    load: &mut [usize],
    cap: usize,
    swaps: &mut Vec<Swap>,
) {
    let mut tasks = Vec::new();
    let mut covered = vec![false; tracks.len()];
    for (i, tr) in tracks.iter().enumerate() {
        if tr.c.continuity == Continuity::Off {
            continue;
        }
        for (t, m) in Row::timeline(&tr.rows, fx.looping).into_iter().enumerate() {
            let score = merit(tr, t, m);
            if score > 0. && !tr.zones.hold(t) && tr.stats.frames[t].removed == 0 {
                tasks.push((score, i, t));
            }
        }
    }
    tasks.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut fuel = 6000;
    for (_, i, t) in tasks {
        if fuel == 0 {
            break;
        }
        let tr = &mut tracks[i];
        if tr.c.continuity == Continuity::Balanced && covered[i] && tr.rows[t].metrics().vanished {
            continue;
        }
        if tr.c.continuity == Continuity::Balanced
            && !tr.rows[t].metrics().vanished
            && tr.rows[t].metrics().longest_px <= tr.c.max_break_px
        {
            continue;
        }
        if tr.stats.frames[t].removed > 0 {
            continue;
        }
        let Some((d, target)) = best_swap(fx, tr, i, t, pool, load[t] >= cap, &mut fuel) else {
            continue;
        };
        covered[i] = true;
        let s = d.time;
        tr.slots[s].retain(|&v| v != d.slot);
        tr.stats.frames[s].removed += 1;
        tr.slots[t].push(target.slot);
        tr.stats.frames[t].added += 1;
        footprint(fx, &mut tr.rows, tr.c, tr.timing.forecast, s, d.dot, -1);
        footprint(fx, &mut tr.rows, tr.c, tr.timing.forecast, t, target.dot, 1);
        load[s] -= 1;
        load[t] += 1;
        swaps.push(Swap {
            d,
            to: i,
            t,
            target,
        });
    }
}

pub(super) fn cost(c: &Settings, frames: &[Metrics]) -> f64 {
    frames.iter().map(|m| risk(c, *m)).sum()
}
