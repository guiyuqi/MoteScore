//! Swept checks compare two segments at *the same time*. A shared point
//! reached on different ticks is not a collision. Corrections are accumulated
//! from a frozen pass and applied together, independent of admission order.
use super::*;
use crate::effect::array::dot;

pub(super) const MAX_PAIRS: usize = 1_000_000;
const PASSES: usize = 6;
const EPS: f64 = 1e-7;

// Sum simultaneous pairs over time before allocating any pairwise data.
// All instances of one binding have the same nominal lifespan.
pub(super) fn cost(ids: &[usize], instances: &[Instance], life: u32, duration: u32) -> usize {
    let mut starts = ids.iter().map(|&i| instances[i].start).collect::<Vec<_>>();
    starts.sort_unstable();
    let mut cost = 0;
    for (i, &start) in starts.iter().enumerate() {
        let end = (start + life).min(duration);
        for &next in &starts[i + 1..] {
            if next >= end {
                break;
            }
            cost += (end - next) as usize;
            if cost > MAX_PAIRS {
                return cost;
            }
        }
    }
    cost
}

#[derive(Clone, Copy)]
struct Slice {
    id: usize,
    i: usize,
}
struct Row {
    tick: u32,
    members: Vec<Slice>,
}
impl GuideTrack {
    fn step(&self, i: usize) -> Vec3 {
        self.centers
            .get(i + 1)
            .map(|&p| delta(p, self.centers[i]))
            .unwrap_or_default()
    }
    fn free(&self, i: usize, f: f64) -> bool {
        (f < 1. - EPS && !self.fixed[i]) || (f > EPS && self.fixed.get(i + 1) == Some(&false))
    }
}

#[derive(Clone, Copy, Default)]
struct Push {
    vector: Vec3,
    weight: f64,
}
struct Pass {
    shifts: Vec<Vec<Push>>,
    score: f64,
    nearest: Vec<Encounter>,
}
impl Pass {
    fn new(tracks: &[GuideTrack], correct: bool) -> Self {
        Self {
            shifts: if correct {
                tracks
                    .iter()
                    .map(|t| vec![Push::default(); t.centers.len()])
                    .collect()
            } else {
                vec![]
            },
            score: 0.,
            nearest: vec![],
        }
    }
    // Spread a correction across adjacent frames for a smooth detour. Keep
    // the strongest local request instead of stacking dozens of impulses.
    fn pulse(&mut self, s: Slice, f: f64, v: Vec3) {
        let field = &mut self.shifts[s.id];
        let len = dot(v, v);
        if len == 0. {
            return;
        }
        let end = (s.i + 5).min(field.len());
        for (i, push) in field
            .iter_mut()
            .take(end)
            .enumerate()
            .skip(s.i.saturating_sub(3))
        {
            let u = (i as f64 - s.i as f64 - f).abs() / 4.;
            let w = CurveEase::Smooth.factor((1. - u).max(0.));
            let weight = w * w * len;
            if weight > push.weight {
                *push = Push {
                    vector: mul(v, w),
                    weight,
                };
            }
        }
    }
    fn scan(&mut self, g: &Guidance, tracks: &[GuideTrack], rows: &[Row], inspect: bool) {
        for row in rows {
            let mut best = f64::INFINITY;
            let mut closest = None;
            for (n, &a) in row.members.iter().enumerate() {
                let left = &tracks[a.id];
                for &b in &row.members[..n] {
                    let right = &tracks[b.id];
                    let d = delta(left.centers[a.i], right.centers[b.i]);
                    let va = left.step(a.i);
                    let vb = right.step(b.i);
                    let diff = delta(va, vb);
                    let sq = dot(diff, diff);
                    let f = if sq > 1e-18
                        && a.i + 1 < left.centers.len()
                        && b.i + 1 < right.centers.len()
                    {
                        (-dot(d, diff) / sq).clamp(0., 1.)
                    } else {
                        0.
                    };
                    let p = add(d, mul(diff, f));
                    let d2 = dot(p, p);
                    if d2 >= best && d2 >= g.clearance * g.clearance {
                        continue;
                    }
                    let movable = (left.free(a.i, f), right.free(b.i, f));
                    if inspect && d2 < best {
                        best = d2;
                        closest = Some(Encounter {
                            tick: row.tick,
                            fraction: f,
                            pair: [right.id, left.id],
                            distance: libm::sqrt(d2),
                            locked: !movable.0 && !movable.1,
                        });
                    }
                    if d2 >= g.clearance * g.clearance || movable == (false, false) {
                        continue;
                    }
                    let deficit = g.clearance - libm::sqrt(d2);
                    if deficit <= EPS {
                        continue;
                    }
                    self.score += deficit * deficit;
                    if self.shifts.is_empty() {
                        continue;
                    }
                    if g.avoid == Avoidance::Time {
                        // Try both temporal directions in the plane normal to
                        // relative travel. Purely head-on travel cannot be
                        // fixed by sliding the meeting time a few ticks.
                        let normal = |v| {
                            if sq > 1e-18 {
                                delta(v, mul(diff, dot(v, diff) / sq))
                            } else {
                                v
                            }
                        };
                        let va = normal(va);
                        let vb = normal(vb);
                        let mut v = [0.; 3];
                        if movable.0 {
                            v = add(v, va);
                        }
                        if movable.1 {
                            v = add(v, vb);
                        }
                        let speed = norm(v);
                        if speed < 1e-8 {
                            continue;
                        }
                        let offset = deficit * 1.12 / speed;
                        let shift = (if dot(v, p) < 0. { -offset } else { offset }).clamp(-3., 3.);
                        if movable.0 {
                            self.pulse(a, f, [shift, 0., 0.]);
                        }
                        if movable.1 {
                            self.pulse(b, f, [-shift, 0., 0.]);
                        }
                        continue;
                    }
                    let side = || {
                        if p[0].abs() + p[2].abs() > 1e-7 {
                            unit([p[0], 0., p[2]])
                        } else if diff[0].abs() + diff[2].abs() > 1e-7 {
                            unit([-diff[2], 0., diff[0]])
                        } else {
                            [1., 0., 0.]
                        }
                    };
                    let direction = match g.avoid {
                        Avoidance::Lift => [0., if p[1] < 0. { -1. } else { 1. }, 0.],
                        Avoidance::Auto if d2 > 1e-12 => unit(p),
                        _ => side(),
                    };
                    let parallel = dot(p, direction);
                    // Keep a small buffer for interpolation of the smooth pulse
                    // across two frames. Stop as soon as the authored distance
                    // is satisfied, and still enforce the hard displacement cap.
                    let target = g.clearance * 1.035;
                    let required =
                        libm::sqrt((target * target - d2 + parallel * parallel).max(0.)) - parallel;
                    let push = mul(
                        direction,
                        required * if movable.0 && movable.1 { 0.53 } else { 1.06 },
                    );
                    if movable.0 {
                        self.pulse(a, f, push);
                    }
                    if movable.1 {
                        self.pulse(b, f, mul(push, -1.));
                    }
                }
            }
            if let Some(ev) = closest {
                self.nearest.push(ev);
            }
        }
    }
}

fn apply(g: &Guidance, t: &mut GuideTrack, field: &[Push], clock: &mut [f64]) {
    if g.avoid == Avoidance::Time {
        // Retiming stays on the planned polyline, in order. Respect locks and
        // cap spatial deviation even on a segment with a sudden speed change.
        let n = t.planned.len();
        for (i, dt) in clock.iter_mut().enumerate() {
            if t.fixed[i] {
                *dt = 0.;
                continue;
            }
            let speed = t.planned[i.saturating_sub(3)..(i + 4).min(n)]
                .windows(2)
                .map(|ab| norm(delta(ab[1], ab[0])))
                .fold(1e-9, f64::max);
            let cap = (g.limit / speed).min(3.);
            *dt = (*dt + field[i].vector[0]).clamp(-cap.min(i as f64), cap.min((n - i - 1) as f64));
        }
        for i in 1..n {
            clock[i] = clock[i].max(clock[i - 1].min(0.) - 1.);
        }
        for i in (1..n).rev() {
            clock[i - 1] = clock[i - 1].min(clock[i] + 1.);
        }
        for (i, &dt) in clock.iter().enumerate() {
            let u = i as f64 + dt;
            let a = u as usize;
            let b = (a + 1).min(n - 1);
            t.centers[i] =
                std::array::from_fn(|k| blend(t.planned[a][k], t.planned[b][k], u - a as f64));
        }
        return;
    }
    for (i, push) in field.iter().enumerate() {
        if t.fixed[i] || push.weight == 0. {
            continue;
        }
        let shift = add(delta(t.centers[i], t.planned[i]), push.vector);
        let length = norm(shift);
        let gain = if length > g.limit {
            g.limit / length
        } else {
            1.
        };
        t.centers[i] = add(t.planned[i], mul(shift, gain));
    }
}

pub(super) fn run(g: &Guidance, report: &mut GuidanceReport, inspect: bool) {
    if report.tracks.len() < 2 {
        return;
    }
    let tracks = &mut report.tracks;
    let mut active = BTreeMap::<u32, Vec<Slice>>::new();
    let mut cost = 0;
    for (id, t) in tracks.iter().enumerate() {
        for i in 0..t.centers.len() {
            let row = active.entry(t.start + i as u32).or_default();
            cost += row.len();
            if cost > MAX_PAIRS {
                report.limited = true;
                return;
            }
            row.push(Slice { id, i });
        }
    }
    let rows = active
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(tick, members)| Row { tick, members })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return;
    }
    let enabled = g.avoid != Avoidance::Off && g.limit > 0.;
    let mut pass = Pass::new(tracks, enabled);
    pass.scan(g, tracks, &rows, inspect);
    report.before = std::mem::take(&mut pass.nearest);
    if !enabled || pass.score == 0. {
        report.after = report.before.clone();
        return;
    }
    let mut clock = tracks
        .iter()
        .map(|t| vec![0.; t.centers.len()])
        .collect::<Vec<_>>();
    for k in 0..PASSES {
        let last = tracks.iter().map(|t| t.centers.clone()).collect::<Vec<_>>();
        for ((t, field), dt) in tracks.iter_mut().zip(&pass.shifts).zip(&mut clock) {
            apply(g, t, field, dt);
        }
        let mut next = Pass::new(tracks, k + 1 < PASSES);
        next.scan(g, tracks, &rows, false);
        if next.score >= pass.score {
            for (t, centers) in tracks.iter_mut().zip(last) {
                t.centers = centers;
            }
            break;
        }
        if next.score == 0. {
            break;
        }
        pass = next;
    }
    if inspect {
        let mut result = Pass::new(tracks, false);
        result.scan(g, tracks, &rows, true);
        report.after = result.nearest;
    }
}
