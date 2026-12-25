//! Continue the same assigned slot through a run of keys. The next stay owns
//! its entry tick. No guide, clock or client particle is restarted here.
use super::*;
use stay::Look;

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DepartureMode {
    #[default]
    Target,
    Fade,
    Radial,
    Gravity,
    Tangent,
    Spiral,
    Wind,
    Path,
}
#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DepartureOrder {
    #[default]
    Slot,
    Petal,
    Random,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub struct TimingMark {
    pub index: usize,
    pub delay: f64,
    pub delta: Vec3,
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Departure {
    pub ticks: i32,
    pub fit: bool,
    pub mode: DepartureMode,
    pub order: DepartureOrder,
    pub stagger: f64,
    pub inherit: f64,
    pub travel: f64,
    pub spin: f64,
    pub drift: Vec3,
    pub bend: Vec3,
    pub end_points: Option<usize>,
    pub steps: usize,
    pub middle_color: Option<Vec3>,
    pub end_color: Option<Vec3>,
    pub middle_size: Option<f64>,
    pub end_size: Option<f64>,
    pub fade: i32,
    pub marks: Vec<TimingMark>,
}
impl Default for Departure {
    fn default() -> Self {
        Self {
            ticks: 8,
            fit: true,
            mode: DepartureMode::Target,
            order: DepartureOrder::Slot,
            stagger: 0.,
            inherit: 0.,
            travel: 1.,
            spin: 0.,
            drift: [0.; 3],
            bend: [0.; 3],
            end_points: None,
            steps: 3,
            middle_color: None,
            end_color: None,
            middle_size: None,
            end_size: None,
            fade: 0,
            marks: vec![],
        }
    }
}
impl Departure {
    pub(super) fn validate(&self) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        ensure!(
            (1..=80).contains(&self.ticks)
                && (0..=80).contains(&self.fade)
                && (2..=32).contains(&self.steps)
                && self.end_points.is_none_or(|v| v <= 16384)
                && (0.0..=0.95).contains(&self.stagger)
                && self.inherit.abs() <= 4.
                && self.spin.abs() <= 1440.
                && self.travel.abs() <= 100.
                && self.drift.iter().chain(&self.bend).all(|v| v.abs() <= 100.),
            "离场时间、保留点数或运动参数越界"
        );
        ensure!(
            [self.end_color, self.middle_color]
                .into_iter()
                .flatten()
                .flatten()
                .all(|v| (0.0..=1.).contains(&v))
                && [self.end_size, self.middle_size]
                    .into_iter()
                    .flatten()
                    .all(|v| (0.01..=4.).contains(&v)),
            "离场颜色或尺寸越界"
        );
        ensure!(
            self.marks.len() <= 16384
                && self.marks.iter().all(|m| m.index < 16384
                    && seen.insert(m.index)
                    && (0.0..=0.95).contains(&m.delay)
                    && m.delta.iter().all(|v| v.abs() <= 100.)),
            "离场位置需唯一，检查延迟和偏移"
        );
        Ok(())
    }
    // A shrinking prefix keeps hand-painted priorities and the actual tips.
    pub(super) fn kept(&self, n: usize, age: i32, len: i32) -> usize {
        let Some(end) = self.end_points else { return n };
        if age <= 0 || len <= 0 {
            return n;
        }
        let level = (age.min(len) as usize * self.steps - 1) / len as usize;
        n - n.saturating_sub(end) * level / (self.steps - 1)
    }
}
impl Track {
    pub(super) fn destination(&self, j: usize) -> Option<usize> {
        let tail = self.keys.get(j + 1..)?;
        (!tail.is_empty()).then(|| {
            j + 1
                + tail
                    .iter()
                    .position(|k| k.stay.is_some())
                    .unwrap_or(tail.len() - 1)
        })
    }
    pub(super) fn departure_span(&self, j: usize) -> i32 {
        let k = &self.keys[j];
        let Some(x) = k.stay.as_ref().and_then(|h| h.exit.as_ref()) else {
            return 0;
        };
        self.destination(j)
            .map_or(x.ticks, |d| self.keys[d].at - k.end())
    }
    fn fitted_span(&self, j: usize, due: u32, duration: u32) -> i32 {
        let len = self.departure_span(j);
        let k = &self.keys[j];
        if j + 1 == self.keys.len()
            && k.stay
                .as_ref()
                .and_then(|h| h.exit.as_ref())
                .is_some_and(|x| x.fit)
        {
            len.min((duration as i32 - 1 - due as i32 - k.end()).max(0))
        } else {
            len
        }
    }
}

pub(super) struct Route<'a> {
    pub track: &'a Track,
    pub j: usize,
    pub slot: &'a Slot,
    pub x: &'a Departure,
    pub len: i32,
    pub shared_end: bool,
    pub ink: Option<TimingMark>,
}
impl<'a> Route<'a> {
    pub fn new(
        track: &'a Track,
        j: usize,
        slot: &'a Slot,
        x: &'a Departure,
        duration: u32,
        ink: Option<TimingMark>,
    ) -> Self {
        let shared_end = track
            .destination(j)
            .is_some_and(|d| track.keys[d].stay.is_some());
        Self {
            track,
            j,
            slot,
            x,
            len: track.fitted_span(j, slot.due, duration),
            shared_end,
            ink,
        }
    }
    fn delay(&self) -> f64 {
        let m = &self.slot.stages[self.j];
        let p = &self.track.keys[self.j].pose;
        let x = self.x;
        let n = self.slot.count;
        let rank = match x.order {
            DepartureOrder::Petal if p.shape == Shape::Petal => {
                let petals = p.petals as usize;
                ((m.index * petals + n / 2) / n % petals) as f64 / (petals - 1) as f64
            }
            DepartureOrder::Random => pattern::random((m.index as u64 + 1) ^ 0x74e9d3)(),
            _ => m.index as f64 / n.saturating_sub(1).max(1) as f64,
        };
        self.ink.map_or(rank * x.stagger, |m| m.delay)
    }
    fn progress(&self, age: i32) -> f64 {
        let delay = self.delay();
        ((age as f64 / self.len.max(1) as f64 - delay) / (1. - delay)).clamp(0., 1.)
    }
    pub fn sample(&self, age: i32, base: ParticleIR, end: ParticleIR) -> (Vec3, Look, [f64; 3]) {
        let j = self.j;
        let k = &self.track.keys[j];
        let h = k.stay.as_ref().unwrap();
        let slot = self.slot;
        let m = &slot.stages[j];
        let n = slot.count;
        let x = self.x;
        let last = k.held(m.goal, m.index, n, h.ticks);
        let velocity = minus(last, k.held(m.goal, m.index, n, h.ticks - 1));
        let u = self.progress(age);
        let relative = age.min(self.len) + k.end();
        let mut v = u;
        let target = self.track.destination(j);
        // Hit every intermediate assignment exactly, including manually pinned
        // ones. Shape-specific easing applies inside each interval.
        let mut point = last;
        if let Some(d) = target {
            let next = (j + 1..=d)
                .find(|&i| self.track.keys[i].at >= relative)
                .unwrap_or(d);
            let key = &self.track.keys[next];
            let mark = &slot.stages[next];
            let prev = self.track.keys[next - 1].end();
            let length = key.at - prev;
            v = if next == j + 1 {
                self.progress_segment(relative - prev, length)
            } else {
                (relative - prev) as f64 / length as f64
            };
            point = key.tween(mark.from, mark.goal, mark.index, n, v, mark.radius);
        }
        let arc = 4. * v * (1. - v);
        let normal = k.pose.orient([0., 0., 1.]);
        let outward = unit(minus(last, k.offset), [0., 1., 0.]);
        let tangent = cross(normal, outward);
        let seed = TAU * pattern::random((m.index as u64 + 1) ^ 0x3571)();
        let force = match x.mode {
            DepartureMode::Radial => scale(outward, x.travel * v),
            DepartureMode::Tangent => scale(tangent, x.travel * v),
            DepartureMode::Gravity => [0., -x.travel * v * v, 0.],
            DepartureMode::Spiral => scale(minus(k.offset, last), x.travel * v),
            DepartureMode::Wind => scale(
                [
                    libm::sin(seed + v * 3.),
                    libm::cos(seed - v * 4.),
                    libm::sin(seed * 2. + v * 3.),
                ],
                x.travel * v,
            ),
            _ => [0.; 3],
        };
        let bias = plus(x.drift, self.ink.map_or([0.; 3], |q| q.delta));
        let free = plus(
            plus(force, scale(bias, v)),
            scale(velocity, x.inherit * self.len as f64 * v * (1. - v)),
        );
        // Shorter final waves should travel proportionally less, rather
        // than crossing the entire scene in one remaining tick.
        let fraction = if target.is_some() {
            1.
        } else {
            self.len as f64 / x.ticks as f64
        };
        let weight = if target.is_some() { arc } else { fraction };
        let tilted = rotate(
            minus(point, k.offset),
            normal,
            x.spin.to_radians() * v * weight,
        );
        let p = plus(
            plus(k.offset, tilted),
            plus(scale(x.bend, arc * fraction), scale(free, weight)),
        );
        let start = h.look(h.ticks, m.index, n, base);
        let dest = target.and_then(|i| {
            self.track.keys[i]
                .stay
                .as_ref()
                .map(|s| s.look(0, slot.stages[i].index, n, end))
        });
        let a = start.color.unwrap_or(base.color);
        let b = dest
            .map(|b| b.color.unwrap_or(end.color))
            .or(x.end_color)
            .unwrap_or(a);
        let c = start.scale(base.scale);
        let d = dest.map(|e| e.scale(end.scale)).or(x.end_size).unwrap_or(c);
        let color = match x.middle_color {
            Some(mid) if u <= 0.5 => lerp(a, mid, smooth(2. * u)),
            Some(mid) => lerp(mid, b, smooth(2. * u - 1.)),
            None => lerp(a, b, smooth(u)),
        };
        let size = match x.middle_size {
            Some(mid) if u <= 0.5 => c + (mid - c) * smooth(u * 2.),
            Some(mid) => mid + (d - mid) * smooth(u * 2. - 1.),
            None => c + (d - c) * smooth(u),
        };
        let fade = if self.shared_end {
            0
        } else {
            x.fade.min(self.len)
        };
        let factor = if fade > 0 {
            ((self.len - age + 1) as f64 / (fade + 1) as f64).clamp(0., 1.)
        } else {
            1.
        };
        (
            plus(slot.center, p),
            Look {
                color: Some(color),
                size: Some(size),
                factor,
            },
            [v * weight, arc * fraction, self.delay()],
        )
    }
    fn progress_segment(&self, age: i32, len: i32) -> f64 {
        if len == self.len {
            return self.progress(age);
        }
        let segment = Self { len, ..*self };
        segment.progress(age)
    }
}

#[derive(Default, Debug)]
pub struct DepartureReport {
    pub start: i32,
    pub end: i32,
    pub compressed: usize,
    pub budget_cut: usize,
    pub clipped: usize,
    pub borrowed: usize,
    pub extra: usize,
    pub missing: usize,
    pub peak: usize,
    pub first_gap: Option<u32>,
    pub last_full: Option<u32>,
    pub emitted: usize,
    pub reached: usize,
    pub silent: usize,
    pub first_silent: Option<u32>,
    /// Per-tick active positions and uncovered requests, before distance LOD.
    pub coverage: Vec<(u32, usize, usize)>,
}
impl Effect {
    /// Also inspect legacy stays without exit. A silent endpoint alone does
    /// not imply that the entire transition is invisible.
    pub fn departure_report(&self, id: &str, due: u32, j: usize) -> Option<DepartureReport> {
        let e = self.emitters.iter().find(|e| e.id == id)?;
        let s = e.stream.as_ref()?;
        let track = active(s)?.2.track.as_ref()?;
        let k = track.keys.get(j)?;
        let h = k.stay.as_ref()?;
        if due >= self.duration {
            return None;
        }
        let start = due as i32 + k.end() + 1;
        let mut r = DepartureReport {
            start,
            ..Default::default()
        };
        let native = h.exit.is_none();
        let span = if native {
            track.keys.get(j + 1)?.at - k.end()
        } else {
            track.fitted_span(j, due, self.duration)
        };
        let requested = span;
        let span = e.relay.fitted.get(&(due, j)).copied().unwrap_or(span);
        r.budget_cut = (requested - span) as usize;
        r.compressed = (track.departure_span(j) - span).max(0) as usize;
        r.end = start + span - 1;
        let mut live = vec![0usize; span as usize];
        if native {
            let c = s.dynamic.as_ref()?;
            for t in s.first(due)..=due {
                let Some(batch) = c.batches[t as usize].get() else {
                    continue;
                };
                for tr in batch {
                    if let Some(m) = &tr.slot
                        && m.due == due
                    {
                        for (i, n) in live.iter_mut().enumerate() {
                            let tick = start + i as i32;
                            if tick > m.guide_start as i32 && tick < t as i32 + tr.path.len() as i32
                            {
                                *n += 1;
                            }
                        }
                    }
                }
            }
        }
        for (i, mut n) in live.into_iter().enumerate() {
            let t = start + i as i32;
            if !(0..self.duration as i32).contains(&t) {
                r.clipped += 1;
                continue;
            }
            let tick = t as u32;
            let mut missing = 0;
            let mut cost = 0;
            {
                for p in self.stay_points(id, tick) {
                    if p.due != due
                        || !(p.key == j || t == r.end && Some(p.key) == track.destination(j))
                    {
                        continue;
                    }
                    match p.status {
                        RelayStatus::Borrowed => {
                            r.borrowed += 1;
                            cost += 1;
                        }
                        RelayStatus::Extra => {
                            r.extra += 1;
                            cost += 1;
                        }
                        RelayStatus::Missing => {
                            missing += 1;
                            r.first_gap.get_or_insert(tick);
                        }
                        RelayStatus::Live if !native => n += 1,
                        _ => (),
                    }
                }
            }
            n += cost;
            r.coverage.push((tick, n, missing));
            r.emitted += n;
            if t == r.end {
                r.reached = n
            }
            if n == 0 {
                r.silent += 1;
                r.first_silent.get_or_insert(tick);
            }
            if r.first_silent.is_none() && r.first_gap.is_none() && r.clipped == 0 {
                r.last_full = Some(tick);
            }
            r.missing += missing;
            r.peak = r.peak.max(cost);
        }
        Some(r)
    }
}
