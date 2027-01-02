//! Compare a material point to itself in world space. Neither adaptive
//! reordering, nor a moving temporal phase, can create fictitious motion.
use super::{Effect, EmitterIR, Frame, Layer, Settings, projection};
use crate::effect::{
    focus,
    kinematics::{angle, delta, norm},
    stroke, vision,
};

#[derive(Default)]
pub(super) struct Sample {
    pub frame: Frame,
    pub priority: u64,
    pub floor: usize,
    pub locked: usize,
    pub order: Vec<usize>,
    pub scale: f64,
    pub trail: bool,
    pub uniform_copies: bool,
}

fn quantize(x: f64) -> f64 {
    (x * 1e6).round() * 1e-6
}
fn rank90(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.;
    }
    let i = (v.len() * 9).div_ceil(10) - 1;
    quantize(*v.select_nth_unstable_by(i, f64::total_cmp).1)
}

pub(super) fn scan(
    fx: &Effect,
    e: &EmitterIR,
    c: &Settings,
    start: u32,
    end: u32,
    admitted: &[u32],
) -> Vec<Sample> {
    let copies = e.placement.copies() as usize;
    let n = e.geometry.samples.len();
    let vision = fx.focus.as_ref().and_then(|f| f.vision.as_ref());
    let mut samples: Vec<_> = (0..fx.duration).map(|_| Sample::default()).collect();
    for (sample, &count) in samples.iter_mut().zip(admitted) {
        sample.frame.before = count;
    }
    let pen = e.geometry.stroke.as_ref();
    let marks = pen.map(|p| p.cadence_marks());
    let mut protected = vec![false; n];
    if let Some(marks) = &marks {
        for (i, &(arc, pin, _)) in marks.iter().enumerate() {
            protected[i] = pin || c.pins.iter().any(|&[a, b]| a <= arc && arc <= b);
        }
    }
    // A lock in any copy protects the corresponding rank of all copies.
    // Brush envelopes are evaluated on the actual candidate birth tick.
    let brushes: Vec<_> = vision
        .into_iter()
        .flat_map(|v| &v.p.brushes)
        .filter(|b| {
            b.enabled
                && b.emitter == e.id
                && b.binding.is_none()
                && b.instance.is_empty()
                && (b.signature.is_empty() || b.signature == e.brush_signature)
                && (b.locks.emission || b.locks.continuity || b.locks.position)
        })
        .map(|b| {
            let ids: Vec<_> = (0..n)
                .map(|i| {
                    (0..copies as u32).any(|copy| {
                        let address = pen.map_or(copy * n as u32 + i as u32, |s| {
                            copy * stroke::STRIDE + s.ids[i]
                        });
                        b.weight(address) > 0.
                    })
                })
                .collect();
            (b, ids)
        })
        .collect();
    let first = e.schedule.ticks().next().unwrap_or(0);
    let last = e.schedule.ticks().last().unwrap_or(first);
    for t in start..end {
        if e.clock.is_some() && !projection::shown(e, t, fx.duration, first, last) {
            continue;
        }
        let local_t = projection::local(e, t, fx.duration);
        let r = &mut samples[t as usize];
        let selection = e.select_material(local_t, true);
        if selection.total == 0 {
            continue;
        }
        let slots: Vec<_> = selection.indices(0).collect();
        r.uniform_copies = slots.len() * copies == selection.total;
        let mut speeds = Vec::with_capacity(selection.total);
        let mut turns = Vec::with_capacity(selection.total);
        let mut points = Vec::with_capacity(slots.len());
        let mut sharp = 0.0f64;
        let enabled: Vec<_> = brushes
            .iter()
            .filter(|(b, _)| b.opacity_at(t, fx.duration) > 0.)
            .collect();
        let rule = vision.and_then(|v| {
            v.p.rules.iter().rev().find(|r| {
                r.emitter == e.id
                    && r.start <= t
                    && (r.end == 0 || r.end > t)
                    && r.binding.is_none()
                    && r.instance.is_empty()
            })
        });
        r.trail =
            rule.map(|r| r.mode).or_else(|| vision.map(|v| v.p.mode)) == Some(vision::Mode::Trail);
        let maps: Vec<_> = (0..copies as u32)
            .map(|copy| {
                [t, t.saturating_sub(1), t.saturating_sub(2)]
                    .map(|tick| projection::Guide::new(fx, e, copy, tick, e.clock.is_some()))
            })
            .collect();
        let mut slow_grain = f64::INFINITY;
        for (k, &slot) in slots.iter().enumerate() {
            let i = e.geometry.order.get(slot).copied().unwrap_or(slot);
            let pin = protected[i]
                || rule.is_some_and(|r| r.protect)
                || e.geometry
                    .skeleton
                    .as_ref()
                    .is_some_and(|sk| sk.frames[t as usize].keep[i])
                || enabled.iter().any(|(_, ids)| ids[i]);
            let mut dust = e.dust;
            dust.scale = e.appearance.scale.at(local_t);
            if let Some(p) = pen {
                p.appearance(local_t, i, &mut dust);
            }
            slow_grain = slow_grain.min(dust.scale);
            let [here, last, older] = [t, t.saturating_sub(1), t.saturating_sub(2)]
                .map(|v| e.local_point(projection::local(e, v, fx.duration), i));
            let mut local = 0f64;
            for m in &maps {
                let b = m[1].point(last);
                let velocity = delta(m[0].point(here), b);
                let speed = norm(velocity);
                speeds.push(speed);
                let turn = angle(velocity, delta(b, m[2].point(older)));
                turns.push(turn);
                local = local.max(speed);
                if pin {
                    sharp = sharp.max(speed);
                }
            }
            // The subdivision rank keeps the most important bends. Break
            // ties between moving details deterministically.
            let rank = marks.as_ref().map_or(k.reverse_bits(), |v| v[i].2);
            points.push((
                !pin,
                rank,
                std::cmp::Reverse((local * 1e5).round() as u64),
                slot,
            ));
        }
        points.sort_unstable();
        let locked = points.iter().take_while(|a| !a.0).count();
        r.locked = locked;
        let count = points.len();
        // A two-endpoint pulse loses the direction of a bent line. Keep one
        // interior subdivision in smart mode when the contour has room.
        let bend = usize::from(
            matches!(c.mode, super::Mode::Smart | super::Mode::Contour)
                && pen.is_some()
                && c.contour > 0.
                && locked >= 2
                && count >= 5
                && count > locked,
        );
        r.floor = c
            .minimum
            .max(locked + bend)
            .max((c.contour * count as f64).ceil() as usize)
            .min(count);
        if let Some(policy) = &fx.sampling {
            // Protect the authored exposure, not an empty tick that might
            // receive a supplementary birth. A partial admission stays partial.
            let admitted = (r.frame.before as usize / copies).min(count);
            r.floor = r.floor.max(policy.floor(admitted));
        }
        r.order = points.into_iter().map(|p| p.3).collect();
        let speed = rank90(&mut speeds);
        let turn = rank90(&mut turns);
        r.scale = slow_grain;
        let step = match e.schedule {
            super::Schedule::Repeating { interval_ticks, .. } => interval_ticks,
            _ => 1,
        };
        let life = vision.map_or_else(
            || focus::survival(e.dust.kind, r.scale, step.min(160)),
            |v| v.dust_survival(r.scale, step.min(160)),
        );
        let mut priority = speed;
        if matches!(c.mode, super::Mode::Smart | super::Mode::Contour) {
            priority = priority.max(sharp * 0.94) * (1. + 0.6 * (turn / 90.).min(1.));
            // On a short-lived line even small displacements need a new
            // birth. Intentional trails tolerate greater spacing.
            priority += c.afterglow * (1. - life) * 0.18;
            if r.trail {
                priority *= 1. - 0.65 * c.afterglow;
            }
        }
        r.priority = (priority * 1e5).round() as u64;
        r.frame.active = true;
        r.frame.speed = speed;
        r.frame.turn = turn;
    }
    samples
}

pub(super) fn summarize(layer: &mut Layer, metrics: &[Sample], vision: Option<&vision::Plan>) {
    // This is a camera-independent motion warning, not a count of pixels.
    // The F6 image and Observer are responsible for actual occlusion.
    let frames = &mut layer.frames;
    let mut lag = [0.; 2];
    let mut worst = -1.;
    let mut peaks = vec![];
    for (i, m) in metrics.iter().enumerate() {
        if !m.frame.active {
            lag = [0.; 2];
            continue;
        }
        let mut ghost = [0.; 2];
        let mut energy = [0.; 2];
        let mut travel = 0.;
        for j in (i.saturating_sub(32)..i).rev() {
            if !frames[j].active {
                break;
            }
            travel += frames[j + 1].speed;
            let scale = metrics[j].scale;
            let age = (i - j) as u32;
            let surv = vision.map_or_else(
                || focus::survival(crate::particle::Kind::Dust, scale, age),
                |v| v.dust_survival(scale, age),
            );
            for (side, n) in [frames[j].before, frames[j].after].into_iter().enumerate() {
                let w = surv * f64::from(n);
                energy[side] += w;
                if travel > 0.18 + 0.25 * scale {
                    ghost[side] += w;
                }
            }
        }
        let f = &mut frames[i];
        if f.before == 0 {
            layer.empty_before += 1;
        }
        if f.after == 0 {
            layer.empty_after += 1;
        }
        for (side, n) in [f.before, f.after].into_iter().enumerate() {
            lag[side] = if n > 0 { 0. } else { lag[side] + f.speed };
            ghost[side] = quantize(ghost[side] / (energy[side] + f64::from(n)).max(1.));
        }
        [f.lag_before, f.lag_after] = lag;
        [f.ghost_before, f.ghost_after] = ghost;
        let risk = lag[1] + 0.2 * ghost[1] * f.speed;
        if risk > worst {
            worst = risk;
            layer.worst = i as u32;
        }
        peaks.push((std::cmp::Reverse((f.speed * 1e5).round() as u64), i as u32));
    }
    peaks.sort_unstable();
    for (_, t) in peaks {
        if frames[t as usize].speed < 0.0001 {
            break;
        }
        if layer.peaks.iter().all(|&x| x.abs_diff(t) > 10) {
            layer.peaks.push(t);
        }
        if layer.peaks.len() >= 5 {
            break;
        }
    }
}
