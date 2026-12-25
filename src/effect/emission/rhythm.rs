//! Motion diagnostics inspect the actual cached trail (including any later
//! operations) against the same centre line and clock used by the baker.
use super::{
    behavior::Behavior,
    tempo::{Clock, distance},
    *,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    OnTime,
    MissedBeat,
    CutShort,
    OffTarget,
}
#[derive(Debug)]
pub struct GuideMotion {
    pub start: u32,
    pub due: u32,
    pub last: u32,
    pub length: f64,
    pub traveled: f64,
    pub max_error: f64,
    pub end_error: f64,
    pub mean_speed: f64,
    pub peak_speed: f64,
    pub peak_tick: u32,
    pub pauses: usize,
    pub jumps: usize,
    pub arrival: Arrival,
    /// 101 samples at equal distances for snapping the viewport.
    pub route: Vec<Vec3>,
    /// Ideal guide points and actual per-step distances, up to arrival or cut.
    pub reference: Vec<Vec3>,
    pub speeds: Vec<f64>,
}
#[derive(Debug, Default, Clone)]
pub struct GuideSummary {
    pub total: usize,
    pub missed: usize,
    pub cut: usize,
    pub off: usize,
    pub jumps: usize,
    pub pauses: usize,
    pub max_error: f64,
    pub peak: f64,
    pub fastest: Option<(u32, usize)>,
    pub peak_tick: u32,
    pub first_issue: Option<(u32, usize)>,
    pub beats: std::collections::BTreeMap<u32, usize>,
    pub limited: bool,
}
fn inspect(
    b: &Behavior,
    path: &[Vec3],
    released: u32,
    life: u32,
    details: bool,
    slot: Option<&formation::Slot>,
) -> Option<GuideMotion> {
    let (start, end) = b.window_at(life, released);
    let anchor = *path.get(start as usize)?;
    let c = Clock::new(b, anchor, released, life);
    let limit = (end + 1).min(path.len() as u32 - 1);
    let count = c.steps.min(limit.saturating_sub(start));
    let mut reference = vec![];
    let mut speeds = vec![];
    let mut peak_speed = 0.;
    let mut peak_tick = released + start;
    let mut max_error: f64 = 0.;
    let mut traveled = 0.;
    let mut pauses = 0;
    let mut jumps = 0;
    let mean_speed = c.arc.length / c.steps.max(1) as f64;
    for k in 0..=count {
        let j = (start + k) as usize;
        let u = if b.tempo.is_some() {
            c.arc.parameter(c.fraction(b, k))
        } else {
            let last = if b.percent {
                end.min(life.saturating_sub(2))
            } else {
                end
            };
            k as f64 / (last + 1 - start).max(1) as f64
        };
        let ideal = plus(b.guide(anchor, u), slot.map_or([0.; 3], |s| s.shift(j)));
        if details {
            reference.push(ideal)
        }
        max_error = max_error.max(distance(path[j], ideal));
        if k == 0 {
            continue;
        }
        let speed = distance(path[j - 1], path[j]);
        traveled += speed;
        if speed > peak_speed {
            peak_speed = speed;
            peak_tick = released + start + k;
        }
        if speed > 0.05 && speed > 3. * mean_speed {
            jumps += 1
        }
        if speed < 0.001 {
            pauses += 1
        }
        if details {
            speeds.push(speed);
        }
    }
    let j = (start + count) as usize;
    let end_error = distance(
        path[j],
        plus(b.guide(anchor, 1.), slot.map_or([0.; 3], |s| s.shift(j))),
    );
    let arrival = if c.steps == 0 {
        Arrival::MissedBeat
    } else if count < c.steps {
        Arrival::CutShort
    } else if end_error > 0.001 {
        Arrival::OffTarget
    } else {
        Arrival::OnTime
    };
    let route = if details {
        (0..=100)
            .map(|i| b.guide(anchor, c.arc.parameter(i as f64 / 100.)))
            .collect()
    } else {
        vec![]
    };
    Some(GuideMotion {
        start: released + start,
        due: c.due,
        last: released + limit,
        length: c.arc.length,
        traveled,
        max_error,
        end_error,
        mean_speed,
        peak_speed,
        peak_tick,
        pauses,
        jumps,
        arrival,
        route,
        reference,
        speeds,
    })
}
impl Effect {
    pub fn guide_motion(
        &self,
        id: &str,
        index: usize,
        trace: &ParticleTrace,
    ) -> Option<GuideMotion> {
        let b = self
            .emitters
            .iter()
            .find(|e| e.id == id)?
            .stream
            .as_ref()?
            .settings
            .behaviors
            .get(index)?;
        if !b.is_guide() || !b.enabled {
            return None;
        }
        let e = self.emitters.iter().find(|e| e.id == id)?;
        let slot = self
            .cached_traces(e, e.stream.as_ref()?, trace.released)?
            .get(trace.ordinal)?
            .slot
            .as_deref()
            .filter(|s| s.op == index);
        inspect(b, &trace.path, trace.released, trace.life, true, slot)
    }
    /// Explicit scan, never part of drawing a frame or building a project index.
    pub fn guide_summary(&self, id: &str, index: usize, limit: usize) -> Option<GuideSummary> {
        let e = self.emitters.iter().find(|e| e.id == id)?;
        let s = e.stream.as_ref()?;
        let b = s.settings.behaviors.get(index)?;
        if !b.is_guide() || !b.enabled {
            return None;
        }
        let mut out = GuideSummary::default();
        for t in 0..self.duration {
            if s.amount(t) == 0 {
                continue;
            }
            for (i, tr) in self.cached_traces(e, s, t)?.iter().enumerate() {
                if out.total == limit {
                    out.limited = true;
                    return Some(out);
                }
                out.total += 1;
                let Some(m) = inspect(
                    b,
                    &tr.path,
                    t,
                    tr.shot.traits.ticks,
                    false,
                    tr.slot.as_deref().filter(|s| s.op == index),
                ) else {
                    out.cut += 1;
                    out.first_issue.get_or_insert((t, i));
                    continue;
                };
                if m.peak_speed > out.peak {
                    out.peak = m.peak_speed;
                    out.fastest = Some((t, i));
                    out.peak_tick = m.peak_tick;
                }
                out.jumps += m.jumps;
                out.pauses += m.pauses;
                out.max_error = out.max_error.max(m.end_error);
                if m.arrival != Arrival::OnTime {
                    out.first_issue.get_or_insert((t, i));
                }
                match m.arrival {
                    Arrival::OnTime => *out.beats.entry(m.due).or_default() += 1,
                    Arrival::MissedBeat => out.missed += 1,
                    Arrival::CutShort => out.cut += 1,
                    Arrival::OffTarget => out.off += 1,
                }
            }
        }
        Some(out)
    }
}
