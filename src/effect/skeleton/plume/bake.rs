use super::*;
use std::collections::HashMap;

fn mul(v: Vec3, k: f64) -> Vec3 {
    v.map(|x| x * k)
}
fn tint(c: Vec3, p: Vec3) -> Vec3 {
    std::array::from_fn(|i| c[i] * p[i])
}

// Record projected occupancy of the last N emitted rows, never of rejected
// candidates. Independent projections keep a front-view overlap from making a
// point disappear in every view. The estimate does not predict exact dust life.
type Cells = [(i64, i64); 3];
#[derive(Default)]
struct History {
    grid: [HashMap<(i64, i64), usize>; 3],
    rows: VecDeque<Vec<Cells>>,
}
impl History {
    fn cells(pos: Vec3, gap: f64) -> Cells {
        let [x, y, z] = pos.map(|x| (x / gap).round() as i64);
        [(x, y), (y, z), (x, z)]
    }
    fn coverage(&self, c: Cells) -> [u8; 3] {
        std::array::from_fn(|i| self.grid[i].get(&c[i]).copied().unwrap_or(0).min(255) as u8)
    }
    fn push(&mut self, cells: Vec<Cells>, window: usize) {
        for c in &cells {
            for (m, k) in self.grid.iter_mut().zip(c) {
                *m.entry(*k).or_default() += 1;
            }
        }
        self.rows.push_back(cells);
        if self.rows.len() > window {
            for c in self.rows.pop_front().unwrap() {
                for (m, k) in self.grid.iter_mut().zip(c) {
                    let n = m.get_mut(&k).unwrap();
                    *n -= 1;
                    if *n == 0 {
                        m.remove(&k);
                    }
                }
            }
        }
    }
}
struct Choice {
    dot: Dot,
    track: Option<usize>,
    score: i32,
    mandatory: bool,
}
impl Track {
    // Compute material coordinates once. Preserve a continuous phase across
    // adjoining edges even when the artist changes subdivision counts.
    fn paint_coordinates(&self, s: &Skeleton) -> Vec<Option<f64>> {
        let lengths = self.lengths(s);
        let mut out: Vec<_> = s
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                self.route
                    .iter()
                    .position(|&j| j == if self.points { i } else { p.joint })
                    .map(|j| lengths[j])
            })
            .collect();
        for e in &s.edges {
            let [a, b] = e.ends.map(|i| out[i]);
            for j in 1..=e.samples {
                out.push(
                    a.zip(b)
                        .map(|(x, y)| x + (y - x) * j as f64 / (1 + e.samples) as f64),
                );
            }
        }
        out
    }
    fn paint(&self, t: u32, u: f64, d: &mut ParticleIR) {
        let phase = ((t - self.start) % self.period) as f64 / self.period as f64;
        let peak =
            1. - ((u - phase * (1. + 2. * self.width) + self.width).abs() / self.width).min(1.);
        let base = mix(self.fade, self.color, 0.22 * u);
        d.color = mix(base, self.color, smooth(peak));
        d.scale = (d.scale * self.grain * (0.84 + 0.44 * peak)).clamp(0.01, 4.);
    }
    /// Sample one unthinned release path. The viewport and compiler use
    /// the same birth frame and the same deterministic spread.
    pub fn project_release(&self, at: &MotionSample, birth: u32, ordinal: usize, age: u32) -> Vec3 {
        let time = age as f64;
        let (sn, cs) = libm::sincos((birth as f64 + 13. * ordinal as f64) * 2.399963229728653);
        let local = add(self.vector, mul([cs, 0., sn], self.spread));
        let v = add(at.basis.vector(local), mul(at.velocity, self.inherit));
        add(
            add(at.position, mul(v, time)),
            [0., -0.5 * self.gravity * time * time, 0.],
        )
    }
    fn generate(
        &self,
        t: u32,
        idx: usize,
        trace: &[Signal],
        base: ParticleIR,
        out: &mut Vec<Choice>,
    ) {
        if self.mode == Follow::Paint || !self.enabled {
            return;
        }
        let now = &trace[t as usize];
        let mut points = 0usize;
        let mut emit = |position: Vec3, color: Vec3, k: f64, age: f64| {
            let protected = self.priority == 3 && points == 0;
            let mut index = (1 << 25) | ((idx as u32) << 10) | points as u32;
            if protected {
                index |= PROTECTED_INDEX;
            }
            let dust = ParticleIR {
                color,
                scale: (base.scale * self.grain * k * (1. - 0.66 * age)).clamp(0.01, 4.),
                ..base
            };
            out.push(Choice {
                dot: Dot {
                    position,
                    dust,
                    index,
                },
                mandatory: protected,
                track: Some(idx),
                score: 60 + 22 * self.priority as i32 - 3 * points as i32 - (age * 18.) as i32,
            });
            points += 1;
        };
        let motif = self.motif.as_ref();
        if self.mode == Follow::Release {
            // Interleave births by age first so a continuous emitter cannot
            // replace all of its previous particles with newborns.
            let mut n = 0;
            let mut births = [0u32; 128];
            let mut live = 0;
            for age in 0..self.life.min(t + 1) {
                if trace[(t - age) as usize].fired {
                    births[live] = age;
                    live += 1;
                }
            }
            if live == 0 {
                return;
            }
            for k in 0..self.quota {
                for &age in &births[..live] {
                    let b = t - age;
                    let at = &trace[b as usize].sample;
                    let f = age as f64 / self.life as f64;
                    let pos = self.project_release(at, b, k, age);
                    let mut color = mix(self.color, self.fade, f);
                    if let Some(m) = motif {
                        let row = &m.frames[age as usize % m.frames.len()];
                        let Some(&(p, c, size)) = row.get(k) else {
                            continue;
                        };
                        color = tint(color, c);
                        emit(add(pos, at.basis.vector(p)), color, size, f);
                    } else {
                        emit(pos, color, 1., f)
                    }
                    n += 1;
                    if n >= self.quota {
                        return;
                    }
                }
            }
            return;
        }
        if !now.fired {
            return;
        }
        let age = t - self.start;
        let at = now.sample;
        if let Some(m) = motif {
            for &(p, c, k) in m.frames[age as usize % m.frames.len()]
                .iter()
                .take(self.quota)
            {
                emit(
                    add(at.position, at.basis.vector(p)),
                    tint(c, self.color),
                    k,
                    0.,
                );
            }
            return;
        }
        if self.mode == Follow::Trail {
            let n = self.quota.min(1 + (at.speed() * 14.) as usize);
            for j in 0..n {
                let f = (j + 1) as f64 / (n + 1) as f64;
                let delay = (f * self.life as f64).min(age as f64);
                let i = (t - delay.floor() as u32) as usize;
                let p = mix(
                    trace[i].sample.position,
                    trace[i.saturating_sub(1)].sample.position,
                    delay.fract(),
                );
                let drift = at.basis.vector(mul(self.vector, delay));
                emit(add(p, drift), mix(self.color, self.fade, f), 1., f);
            }
        } else {
            for j in 0..self.quota {
                let f = j as f64 / self.quota as f64;
                let (sn, cs) = libm::sincos(TAU * (f + age as f64 / self.period as f64));
                let p = if j == 0 {
                    [0.; 3]
                } else {
                    mul([0., sn, cs], self.spread)
                };
                emit(
                    add(at.position, at.basis.vector(add(p, mul(self.vector, f)))),
                    mix(self.color, self.fade, f),
                    1.,
                    0.,
                );
            }
        }
    }
}

pub(in crate::effect) fn plan(
    s: &Skeleton,
    patterns: &[Option<Motif>],
    e: &EmitterIR,
    parents: &Parents,
    offsets: &[Vec3],
    duration: u32,
    remaining: &mut usize,
) -> Result<Plan> {
    let p = s.plume.as_ref().unwrap();
    let copies = e.placement.copies();
    let rig = e.geometry.skeleton.as_ref().unwrap();
    let n = s.count();
    let limit = if p.budget == 0 { n } else { p.budget };
    ensure!(
        p.work(n, duration).saturating_mul(copies as usize) <= 80_000_000
            && limit * copies as usize <= 16384,
        "随动阵列计算量过大"
    );
    *remaining = remaining
        .checked_sub(duration as usize * copies as usize * (limit + p.tracks.len()))
        .context("随动采样超过一百万")?;
    let coords: Vec<_> = p
        .tracks
        .iter()
        .map(|a| (a.mode == Follow::Paint).then(|| a.paint_coordinates(s)))
        .collect();

    let style = s.style();
    let mut result = Plan {
        rows: (0..duration).map(|_| Vec::new()).collect(),
        reports: (0..duration).map(|_| Report::default()).collect(),
    };
    let gap = s.gap * 1.6;
    for copy in 0..copies {
        let mut history = History::default();
        let mut traces: Vec<Vec<Signal>> = p.tracks.iter().map(|_| vec![]).collect();
        let mut previous = vec![[0.; 3]; n];
        let mut last = vec![None; n];
        for t in 0..duration {
            let f = &rig.frames[t as usize];
            let map = kinematics::world(e, parents, offsets, copy, t).0;
            let report = &mut result.reports[t as usize];
            let mut candidates = Vec::new();
            let dust = ParticleIR {
                scale: e.appearance.scale.at(t),
                ..e.dust
            };
            let visible = e.schedule.hits(t) && e.show_source();
            // Even inactive ticks advance kinematics and the trigger clock.
            for (i, (a, trace)) in p.tracks.iter().zip(&mut traces).enumerate() {
                let before = trace.last().map(|b| &b.sample);
                let sample = MotionSample::at(map.compose(f.sockets[i]), a.offset, before);
                let pose = a.instance.as_ref().map(|x| {
                    x.pose(
                        a,
                        t,
                        &sample,
                        trace,
                        Instance::bend(a, s, f),
                        patterns[i].as_ref().unwrap().frames.len(),
                    )
                });
                let fired = pose.map_or_else(|| a.fires(t, &sample, before), |u| u.visible);
                let sig = Signal {
                    pose,
                    sample,
                    fired,
                    emitted: 0,
                };
                if copy == 0 {
                    report.signals.push(sig.clone());
                }
                trace.push(sig);
                if visible {
                    if let Some(m) = &patterns[i] {
                        draw_instance(a, m, trace, i, dust, &mut candidates);
                    } else {
                        a.generate(t, i, trace, dust, &mut candidates);
                    }
                }
            }
            let selection = e.selection(t);
            let count = selection.indices(copy as usize).count();
            let cap = if visible {
                (count * limit).div_ceil(n)
            } else {
                0
            };
            let mut body = vec![false; n];
            if visible {
                for slot in selection.indices(copy as usize) {
                    body[e.geometry.order.get(slot).copied().unwrap_or(slot)] = true;
                }
            }
            for (j, &pos) in f.dots.iter().enumerate() {
                let position = map.point(pos);
                let speed = if t > 0 {
                    length(sub(position, previous[j]))
                } else {
                    0.
                };
                previous[j] = position;
                if !body[j] {
                    continue;
                }
                let (color, grain) = style[j];
                let mut dust = ParticleIR {
                    color,
                    scale: (dust.scale * grain).clamp(0.01, 4.),
                    ..dust
                };
                for (i, coord) in coords.iter().enumerate() {
                    if let Some(u) = coord.as_ref().and_then(|a| a[j])
                        && traces[i][t as usize].fired
                    {
                        p.tracks[i].paint(t, u, &mut dust)
                    }
                }
                let pin = s.points.get(j).is_some_and(|pt| pt.pin);
                let gap_ticks = last[j].map_or(6, |old: u32| (t - old).min(6));
                let mut score = if pin {
                    900
                } else if f.keep[j] {
                    130
                } else if j < s.points.len() {
                    63
                } else {
                    50
                };
                if p.smart {
                    score += (speed * 98.).min(35.) as i32 + gap_ticks as i32 * 7;
                }
                let index = j as u32 | if f.keep[j] { PROTECTED_INDEX } else { 0 };
                candidates.push(Choice {
                    dot: Dot {
                        position,
                        dust,
                        index,
                    },
                    score,
                    track: None,
                    mandatory: pin,
                });
            }
            let original = candidates.len();
            for c in &mut candidates {
                ensure!(
                    c.dot.position.iter().all(|v| v.abs() <= 30_000_000.),
                    "挂点超出坐标范围"
                );
                if !p.smart || c.mandatory || p.memory == 0 {
                    continue;
                }
                let heat = history.coverage(History::cells(c.dot.position, gap));
                let density = heat.into_iter().map(|x| i32::from(x.min(12))).sum::<i32>();
                // Repaint after a rest; reduce persistent overdraw without
                // dropping moving silhouettes or authored pins.
                if c.track.is_none()
                    && last[c.dot.index as usize & !(PROTECTED_INDEX as usize)]
                        .is_none_or(|v| t - v >= 4)
                {
                    continue;
                }
                c.score -= density * 5;
            }
            if p.smart && p.memory > 0 {
                candidates.retain(|c| c.mandatory || c.score > 0);
            }
            candidates.sort_by_key(|c| std::cmp::Reverse((c.mandatory, c.score)));
            candidates.truncate(cap);
            report.rejected += original - candidates.len();
            candidates.sort_by_key(|c| c.dot.index & !PROTECTED_INDEX);
            let mut cells = Vec::new();
            for mut c in candidates {
                let key = History::cells(c.dot.position, gap);
                let heat = history.coverage(key);
                for (v, h) in report.overlaps.iter_mut().zip(heat) {
                    *v += usize::from(h > 0)
                }
                if copy == 0 && heat != [0; 3] {
                    report.hot.push((c.dot.position, heat));
                }
                cells.push(key);
                if let Some(i) = c.track {
                    report.accents += 1;
                    if copy == 0 {
                        report.signals[i].emitted += 1;
                    }
                } else {
                    report.body += 1;
                    last[(c.dot.index & !PROTECTED_INDEX) as usize] = Some(t);
                }
                c.dot.index |= copy << 16;
                result.rows[t as usize].push(c.dot);
            }
            history.push(cells, p.memory as usize);
        }
    }
    Ok(result)
}

// Extra points use the same cap and priority queue as the rig. A sparse
// instance keeps its first (pivot) site. Tail and sparks are expendable.
fn draw_instance(
    track: &Track,
    m: &Motif,
    trace: &[Signal],
    index: usize,
    base: ParticleIR,
    out: &mut Vec<Choice>,
) {
    let x = track.instance.as_ref().unwrap();
    let pose = trace.last().unwrap().pose.unwrap();
    if !pose.visible
        || pose.size <= 1e-6
        || pose.grain <= 1e-6
        || pose.density <= 1e-6
        || pose.light <= 1e-6
    {
        return;
    }
    let now = trace.len() - 1;
    let elapsed = pose.released.map_or(0, |r| now - r as usize);
    let row = &m.frames[pose.source_tick as usize];
    let n = ((row.len() as f64 * pose.density).ceil() as usize).min(row.len());
    let mut push = |ordinal: usize, pos: Vec3, color: Vec3, grain: f64, score: i32| {
        let pin = track.priority == 3 && ordinal == 0;
        let idx = (1 << 25) | ((index as u32) << 10) | ordinal as u32;
        out.push(Choice {
            dot: Dot {
                position: pos,
                index: idx | if pin { PROTECTED_INDEX } else { 0 },
                dust: ParticleIR {
                    color: color.map(|v| (v * pose.light).clamp(0., 1.)),
                    scale: (base.scale * track.grain * grain * pose.grain).clamp(0.01, 4.),
                    ..base
                },
            },
            mandatory: pin,
            track: Some(index),
            score: score + 22 * track.priority as i32,
        });
    };
    let tinting = mix(
        track.color,
        track.fade,
        (elapsed as f64 / track.life as f64).powi(2),
    );
    for j in 0..n {
        let k = j * row.len() / n;
        let (p, c, g) = row[k];
        push(
            k,
            add(pose.center, pose.axes.vector(p)),
            tint(c, tinting),
            g,
            if j == 0 { 150 } else { 94 - (j as i32).min(24) },
        );
    }
    for age in 1..=pose.trail.min(elapsed) {
        let old = trace[now - age].pose.unwrap();
        let f = age as f64 / (pose.trail + 1) as f64;
        push(
            32 + age,
            old.center,
            mix(tinting, track.fade, f),
            0.8 - 0.56 * f,
            60 - age as i32,
        );
    }
    if pose.released.is_some() && x.burst > 0 {
        let span = track.life.min(x.fade_ticks.max(2)) as usize;
        let age = (elapsed + span).saturating_sub(track.life as usize);
        if age > 0 {
            let old = trace[now - age].pose.unwrap();
            let t = age as f64;
            for j in 0..x.burst as usize {
                let (sn, cs) = libm::sincos(j as f64 * 2.399963229728653);
                let v = [
                    cs * track.spread,
                    (j as f64 / x.burst as f64 - 0.25) * track.spread,
                    sn * track.spread,
                ];
                let center = mix(old.center, pose.center, 0.55);
                push(
                    64 + j,
                    add(
                        center,
                        add(mul(v, t), [0., -track.gravity * t * t * 0.5, 0.]),
                    ),
                    track.fade,
                    0.79,
                    78 - j as i32,
                );
            }
        }
    }
}
