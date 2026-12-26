use super::super::{CHILD_INDEX, Dot, Params, ParticleIR, geometry::basis, validate_point};
use super::*;
use crate::effect::{kinematics::delta, physics::Op};
use std::f64::consts::TAU;
struct Candidate {
    priority: u8,
    body: Option<usize>,
    surface: Option<usize>,
    dot: Dot,
}
fn grain(color: Vec3, scale: f64) -> ParticleIR {
    ParticleIR {
        role: crate::style::Role::Impact,
        kind: crate::effect::Kind::Dust,
        params: Params::Plain,
        color,
        scale: scale.clamp(0.01, 4.),
        count: 1,
        delta: [0.; 3],
        speed: 0.,
        force: false,
    }
}
pub(super) fn render(
    e: &Effect,
    p: &Program,
    sim: &Simulation,
    layers: &[usize],
    responses: &[Vec<Override>],
    r: &mut Report,
    rows: &mut [Vec<Dot>],
) -> Result<()> {
    let mut pending: Vec<Vec<Candidate>> = (0..e.duration).map(|_| vec![]).collect();
    let mut events = vec![];
    let mut candidates = 0;
    for track in &mut r.tracks {
        let cfg = &sim.emitters[track.emitter];
        let mut color = cfg.color;
        let mut history = track.events.iter().peekable();
        let size = cfg.scale * libm::pow(0.72, track.depth as f64);
        let layer = layers[track.emitter];
        let index = CHILD_INDEX | (1 << 26) | ((track.id as u32) << 5);
        for j in 0..track.samples.len() {
            let sample = track.samples[j];
            let t = sample.tick;
            let mut key = j == 0 || j + 1 == track.samples.len();
            while let Some(h) = history.next_if(|h| h.tick == t) {
                key = true;
                if h.event == Event::Contact {
                    events.push((track.emitter, *h));
                    if h.action == Some(Action::Tint) {
                        color = responses[track.emitter][h.surface.unwrap()].color
                    }
                }
            }
            if !sample.visible {
                continue;
            }
            track.samples[j].visible = false;
            if !key && !(j as u32).is_multiple_of(sim.visual_interval) {
                r.interval_dropped += 1;
                continue;
            }
            let light = cfg.physics.appearance(Op::Light, j as u32, track.life);
            let scale = size * cfg.physics.appearance(Op::Size, j as u32, track.life);
            if light <= 0. || scale <= 0. {
                continue;
            }
            for k in 0..=cfg.trail.min(j as u32) {
                if k > 0 && sample.sleeping {
                    break;
                }
                let fade = 1. - (k as f64) / (cfg.trail + 1) as f64;
                let pos = track.samples[j - k as usize].position;
                let dust = grain(color.map(|v| (v * light).min(1.)), scale * fade);
                pending[t as usize].push(Candidate {
                    priority: if k > 0 {
                        5
                    } else if key {
                        0
                    } else {
                        2
                    },
                    surface: None,
                    body: (k == 0).then_some(track.id),
                    dot: Dot {
                        layer,
                        index: index + k,
                        position: pos,
                        dust,
                    },
                });
                candidates += 1;
                ensure!(candidates <= 1_000_000, "物理视觉候选过多");
            }
        }
    }
    events.sort_by(|(_, a), (_, b)| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| kinematics::norm(b.velocity).total_cmp(&kinematics::norm(a.velocity)))
    });
    let mut total = 0u32;
    let mut accepted = vec![];
    let mut prev = None;
    for (emitter, h) in events {
        let surface = h.surface.unwrap();
        let style = &responses[emitter][surface];
        if style.style == Style::None {
            continue;
        }
        if prev != Some(h.tick) {
            accepted.clear();
            prev = Some(h.tick)
        }
        if total >= p.max_events || accepted.len() >= p.per_tick as usize {
            r.event_limited += 1;
            continue;
        }
        if p.merge > 0.
            && accepted.iter().any(|&(s, kind, pos)| {
                s == surface
                    && kind == style.style
                    && kinematics::norm(delta(pos, h.position)) <= p.merge
            })
        {
            r.merged += 1;
            continue;
        }
        accepted.push((surface, style.style, h.position));
        let index = CHILD_INDEX | (1 << 25) | (total << 7);
        total += 1;
        let (x, z) = basis(h.normal);
        candidates += (style.count * style.life) as usize;
        ensure!(candidates <= 1_000_000, "物理视觉候选过多");
        for age in 0..style.life {
            let u = age as f64 / style.life.saturating_sub(1).max(1) as f64;
            let Some(frame) = pending.get_mut((h.tick + age) as usize) else {
                r.clipped += style.count as usize;
                continue;
            };
            for j in 0..style.count {
                let angle = if style.style == Style::Ripple {
                    TAU * (j as f64 + u) / style.count as f64
                } else {
                    j as f64 * 2.399963229728653
                };
                let radial = add(mul(x, libm::cos(angle)), mul(z, libm::sin(angle)));
                let diff = match style.style {
                    Style::Ripple => mul(radial, 0.09 + u * (1.7 - 0.79 * u)),
                    Style::Splash | Style::Spark => add(
                        mul(radial, u * (0.6 + 0.4 * libm::cos(3. * angle).abs())),
                        mul(h.normal, (1.5 + libm::sin(angle)) * u * (1. - u)),
                    ),
                    Style::Flash => mul(radial, 0.28 * u),
                    Style::None => unreachable!(),
                };
                let position = add(h.position, mul(diff, style.radius));
                frame.push(Candidate {
                    priority: if age == 0 && j == 0 { 1 } else { 3 },
                    surface: None,
                    body: None,
                    dot: Dot {
                        layer: layers[emitter],
                        index: index + j,
                        position,
                        dust: grain(
                            style.color,
                            sim.emitters[emitter].scale * (1. - 0.8 * u * u),
                        ),
                    },
                });
            }
        }
    }
    r.surfaces.resize_with(p.surfaces.len(), Default::default);
    for (i, s) in p.surfaces.iter().enumerate() {
        let Some(d) = &s.design else { continue };
        if d.mode == super::super::surface::Mode::Hidden {
            continue;
        }
        let layer = idx(e, &d.source)?;
        let mut last = s.pose(e, 0);
        let mut previous = 0;
        for (t, frame) in pending.iter_mut().enumerate() {
            let pose = s.pose(e, t as u32);
            let moved = last.motion(&pose, kinematics::norm(s.half).max(s.radius));
            if t > 0
                && t - previous < d.interval as usize
                && !(d.adaptive && (moved >= 0.14 || d.keys.iter().any(|k| k.tick == t as u32)))
            {
                continue;
            }
            previous = t;
            last = pose;
            let marks = s.outline(pose, t as u32);
            candidates += marks.len();
            ensure!(
                candidates <= 1_000_000,
                "表面造型与物理视觉候选超过百万，请降低分段或缩短时间轴"
            );
            for (j, mark) in marks.into_iter().enumerate() {
                let protect = if mark.corner {
                    crate::effect::PROTECTED_INDEX
                } else {
                    0
                };
                frame.push(Candidate {
                    priority: if mark.corner { 1 } else { 3 },
                    body: None,
                    surface: Some(i),
                    dot: Dot {
                        layer,
                        index: CHILD_INDEX | (1 << 24) | ((i as u32) << 18) | j as u32 | protect,
                        position: mark.position,
                        dust: grain(mark.color, mark.size),
                    },
                });
            }
        }
    }
    for (t, (row, mut frame)) in rows.iter_mut().zip(pending).enumerate() {
        let budget = if p.budget == 0 {
            16384
        } else {
            p.budget as usize
        };
        r.over_budget += usize::from(row.len() > budget);
        if frame.len() + row.len() > budget {
            frame.sort_by_key(|v| {
                (
                    v.priority,
                    v.dot.index.wrapping_mul(2654435761).rotate_left(11),
                )
            })
        }
        let mut counts = [0usize; 32];
        for mut item in frame {
            if row.len() >= budget {
                if let Some(i) = item.surface {
                    r.surfaces[i].dropped += 1;
                    r.surfaces[i].missed += usize::from(item.priority == 1);
                    continue;
                }
                r.budget_dropped += 1;
                r.trail_dropped += usize::from(item.priority == 5);
                r.key_dropped += usize::from(item.priority <= 1);
                continue;
            }
            if let Some(i) = item.surface {
                counts[i] += 1;
                r.surfaces[i].protected += usize::from(item.priority == 1);
            } else {
                ensure!(r.emitted < 500_000, "独立物理视觉输出超过 50 万");
                r.emitted += 1;
            }
            if let Some(id) = item.body {
                let tr = &mut r.tracks[id];
                tr.samples[t - tr.birth as usize].visible = true;
            }
            let offset = e.offset(t as u32);
            item.dot.position = delta(item.dot.position, offset);
            validate_point(item.dot.position, offset)?;
            row.push(item.dot);
        }
        for (n, stat) in counts.into_iter().zip(&mut r.surfaces) {
            if n > stat.peak {
                stat.peak = n;
                stat.peak_tick = t;
            }
            stat.refresh += usize::from(n > 0);
            stat.emitted += n;
        }
    }
    Ok(())
}
