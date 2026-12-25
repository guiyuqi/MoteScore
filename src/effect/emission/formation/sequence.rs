//! Signed, beat-relative formation keys. A wave is assigned once, even when
//! its earliest members disappear half-way through the sequence.
use super::*;
mod departure;
pub use departure::{Departure, DepartureMode, DepartureOrder, DepartureReport, TimingMark};
mod stay;
pub use stay::{HoldReport, RelayMode, RelayPlan, RelayPoint, RelayStatus, Stay};

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mapping {
    #[default]
    Order,
    Shortest,
    Contour,
    Lifetime,
    Manual,
}
#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Line,
    Curve,
    Spiral,
    Outline,
    Radial,
    Wave,
    Random,
}
#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    Linear,
    #[default]
    Smooth,
    In,
    Out,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub start: i32,
    pub keys: Vec<Key>,
}
fn amount() -> f64 {
    1.
}
fn delay() -> f64 {
    0.45
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub at: i32,
    pub pose: Formation,
    #[serde(default)]
    pub offset: Vec3,
    #[serde(default)]
    pub mapping: Mapping,
    #[serde(default)]
    pub motion: Motion,
    #[serde(default)]
    pub ease: Ease,
    #[serde(default = "amount")]
    pub amount: f64,
    #[serde(default = "delay")]
    pub stagger: f64,
    #[serde(default)]
    pub pins: Vec<[usize; 2]>,
    #[serde(default)]
    pub stay: Option<Stay>,
}
pub(super) struct Mark {
    pub tick: i32,
    index: usize,
    from: Vec3,
    goal: Vec3,
    ready: bool,
    incoming: bool,
    ranked: usize,
    radius: f64,
    rank: Option<usize>,
    previous: usize,
}
struct State {
    p: Vec3,
    index: usize,
    tail: i32,
    incoming: bool,
}
// Bound the storage for the correspondence table and the worst-case work
// across the entire effect, including many small overlapping waves.
#[derive(Default)]
pub(super) struct Budget {
    marks: u64,
    samples: u64,
    operations: u64,
}
impl Budget {
    pub(super) fn reserve(&mut self, track: &Track, rows: usize, slots: usize) -> Result<()> {
        let m = rows as u64;
        let n = slots.max(rows) as u64;
        self.marks += m * track.keys.len() as u64;
        ensure!(
            self.marks <= 1_000_000,
            "连续编队超过一百万条对应记录，请减少造型帧或发射量"
        );
        for (j, k) in track.keys.iter().enumerate() {
            if let Some(h) = &k.stay {
                let span = track.departure_span(j);
                self.samples += m * (1 + h.ticks as u64 + span as u64);
                ensure!(
                    self.samples <= 500_000,
                    "驻留超过五十万个采样位置，请缩短时间或降低发射率"
                );
            }
            self.operations += match k.mapping {
                Mapping::Shortest => {
                    ensure!(n <= 96, "最短总路程每组上限 96，较大编队可用轮廓或寿命优先");
                    m * m * n
                }
                Mapping::Contour => m.min(48) * n,
                Mapping::Lifetime => {
                    let width = match k.pose.shape {
                        Shape::Petal => k.pose.petals as u64,
                        Shape::Arc | Shape::Helix | Shape::Path => 2,
                        _ => 6,
                    };
                    m * width.min(m) * width.min(n) + n
                }
                _ => n,
            };
            ensure!(
                self.operations <= 100_000_000,
                "连续编队匹配计算量过大，可改用原序或缩小组数"
            );
        }
        Ok(())
    }
}
impl Track {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            (-80..80).contains(&self.start) && (1..=24).contains(&self.keys.len()),
            "连续编队需要 1 至 24 个造型帧，起点应在 -80 至 79 刻"
        );
        let mut last = self.start;
        for key in &self.keys {
            ensure!(
                key.at > last && key.at <= 80,
                "造型帧必须在起点和上次驻留之后、严格递增且不超过 +80 刻"
            );
            ensure!(key.pose.track.is_none(), "造型帧不能嵌套编队轨道");
            key.pose.validate()?;
            ensure!(
                key.amount.abs() <= 32.
                    && (0.0..=0.95).contains(&key.stagger)
                    && key.offset.iter().all(|n| n.abs() <= 1000.),
                "造型偏移、幅度或错峰越界"
            );
            let mut src = std::collections::BTreeSet::new();
            let mut dst = std::collections::BTreeSet::new();
            ensure!(
                key.pins.len() <= 512
                    && key
                        .pins
                        .iter()
                        .all(|&[a, b]| a < 16384 && b < 16384 && src.insert(a) && dst.insert(b)),
                "手动对应需要一对一的有效位置编号"
            );
            if let Some(h) = &key.stay {
                h.validate()?;
                ensure!(key.end() <= 80, "驻留结束超出 +80 刻");
            }
            last = key.end();
        }
        Ok(())
    }
    pub(super) fn check_targets(&self, effect: &Effect) -> Result<()> {
        for k in &self.keys {
            k.target(effect)?;
        }
        Ok(())
    }
}
impl Key {
    fn target<'a>(&'a self, effect: &'a Effect) -> Result<Target<'a>> {
        let f = &self.pose;
        let layer = if f.shape == Shape::Layer {
            Some(
                effect
                    .emitters
                    .iter()
                    .find(|e| {
                        e.id == f.layer
                            && e.parent_surface.is_none()
                            && e.path.is_none()
                            && !e.geometry.samples.is_empty()
                    })
                    .with_context(|| format!("造型帧 {} 缺少可采样图层 {}", self.at, f.layer))?,
            )
        } else {
            None
        };
        Ok(Target { effect, f, layer })
    }
    fn position(&self, target: &Target<'_>, row: &Member, i: usize, n: usize) -> Vec3 {
        let t = (row.due as i32 + self.at).clamp(0, target.effect.duration as i32 - 1) as u32;
        plus(
            self.offset,
            self.pose.pose(target.vector(i, n, t, row.center), 0),
        )
    }
}

// Minimum total Euclidean distance, rectangular Hungarian assignment. Column
// order is the tie breaker, keeping identical or symmetric inputs reproducible.
fn shortest(cost: impl Fn(usize, usize) -> f64, m: usize, n: usize) -> Vec<usize> {
    let matrix: Vec<Vec<_>> = (0..m)
        .map(|r| (0..n).map(|c| cost(r, c)).collect())
        .collect();
    let mut u = vec![0.; m + 1];
    let mut v = vec![0.; n + 1];
    let mut match_col = vec![0; n + 1];
    let mut via = vec![0; n + 1];
    for r in 1..=m {
        match_col[0] = r;
        let mut slack = vec![f64::INFINITY; n + 1];
        let mut used = vec![false; n + 1];
        let mut c = 0;
        loop {
            used[c] = true;
            let x = match_col[c];
            let (mut advance, mut next) = (f64::INFINITY, 0);
            for y in 1..=n {
                if !used[y] {
                    let d = matrix[x - 1][y - 1] - u[x] - v[y];
                    if d < slack[y] {
                        slack[y] = d;
                        via[y] = c;
                    }
                    if slack[y] < advance {
                        advance = slack[y];
                        next = y;
                    }
                }
            }
            for y in 0..=n {
                if used[y] {
                    u[match_col[y]] += advance;
                    v[y] -= advance;
                } else {
                    slack[y] -= advance;
                }
            }
            c = next;
            if match_col[c] == 0 {
                break;
            }
        }
        while c != 0 {
            let back = via[c];
            match_col[c] = match_col[back];
            c = back;
        }
    }
    let mut out = vec![0; m];
    for (col, &x) in match_col.iter().enumerate().skip(1) {
        if x > 0 {
            out[x - 1] = col - 1
        }
    }
    out
}

impl Key {
    fn assign(&self, target: &Target<'_>, rows: &[Member], s: &[State], n: usize) -> Vec<usize> {
        let mut result: Vec<usize> = s.iter().map(|x| x.index).collect();
        let cost = |i: usize, j| tempo::distance(s[i].p, self.position(target, &rows[i], j, n));
        match self.mapping {
            Mapping::Order => {}
            Mapping::Manual => {
                // Partial beats can be smaller than a different wave in this layer.
                // Ignore absent pairs as a whole. Swap the unused correspondences too.
                let mut slots: Vec<_> = (0..n).collect();
                let mut inverse = slots.clone();
                for &[a, b] in &self.pins {
                    if a >= n || b >= n {
                        continue;
                    }
                    let other = inverse[b];
                    slots.swap(a, other);
                    inverse[slots[other]] = other;
                    inverse[b] = a;
                }
                for j in &mut result {
                    *j = slots[*j];
                }
            }
            Mapping::Shortest => {
                result = shortest(cost, rows.len(), n);
            }
            Mapping::Contour => {
                if matches!(self.pose.shape, Shape::Ring | Shape::Petal)
                    || (self.pose.shape == Shape::Arc && self.pose.span == 360.)
                {
                    let mut best = f64::INFINITY;
                    let mut shift = 0;
                    // Evaluate a bounded sample of members for large closed outlines.
                    let stride = rows.len().div_ceil(48);
                    for off in 0..n {
                        let sum = (0..rows.len())
                            .step_by(stride)
                            .map(|i| cost(i, (s[i].index + off) % n))
                            .sum::<f64>();
                        if sum < best {
                            shift = off;
                            best = sum;
                        }
                    }
                    for x in &mut result {
                        *x = (*x + shift) % n;
                    }
                }
            }
            Mapping::Lifetime => {
                // Longest tails occupy the petal tips (or both ends of an open
                // outline). Allocate symmetric rings of neighbours before filling gaps.
                let mut members: Vec<_> = (0..s.len()).collect();
                members.sort_by_key(|&i| std::cmp::Reverse(s[i].tail));
                let open = matches!(self.pose.shape, Shape::Arc | Shape::Path | Shape::Helix);
                let width = if self.pose.shape == Shape::Petal {
                    self.pose.petals as usize
                } else if open {
                    2
                } else {
                    6
                };
                let mut slots = Vec::with_capacity(n);
                if open {
                    slots.extend((0..n).map(|i| if i % 2 == 0 { i / 2 } else { n - 1 - i / 2 }));
                } else {
                    // Each sector gets floor(n/w) or ceil(n/w) points. The centre
                    // of each sector is exactly the sample nearest the corresponding tip.
                    let w = width.min(n);
                    let mut all: Vec<_> = (0..n).collect();
                    all.sort_by_key(|&i| {
                        let r = (i * w) % n;
                        let side = if r == 0 {
                            0
                        } else if r * 2 <= n {
                            2 * r - 1
                        } else {
                            2 * (n - r)
                        };
                        (side, i)
                    });
                    slots = all;
                }
                for (part, goal) in members.chunks(width).zip(slots.chunks(width)) {
                    let links = shortest(|a, b| cost(part[a], goal[b]), part.len(), goal.len());
                    for (&i, k) in part.iter().zip(links) {
                        result[i] = goal[k];
                    }
                }
            }
        }
        result
    }
}

impl Key {
    fn tween(&self, a: Vec3, b: Vec3, index: usize, count: usize, u: f64, max_radius: f64) -> Vec3 {
        if u <= 0. {
            return a;
        }
        if u >= 1. {
            return b;
        }
        let rank = match self.motion {
            Motion::Wave => index as f64 / count.saturating_sub(1).max(1) as f64,
            Motion::Radial => tempo::distance(b, self.offset) / max_radius.max(1e-8),
            Motion::Random => pattern::random((index as u64 + 1) ^ 0x94ac1df7)(),
            _ => 0.,
        };
        let delay = self.stagger * rank.clamp(0., 1.);
        let v = ((u - delay) / (1. - delay)).clamp(0., 1.);
        let v = match self.ease {
            Ease::Linear => v,
            Ease::Smooth => smooth(v),
            Ease::In => v * v,
            Ease::Out => v * (2. - v),
        };
        let p = lerp(a, b, v);
        let fade = 4. * v * (1. - v);
        match self.motion {
            Motion::Curve => plus(p, [0., fade * self.amount, 0.]),
            Motion::Spiral => rotate(p, [0., 0., 1.], TAU * self.amount * v * fade),
            Motion::Outline => {
                // Slide along a closing outline, landing on exactly the assigned slot.
                let w = if matches!(self.pose.shape, Shape::Path | Shape::Helix)
                    || (self.pose.shape == Shape::Arc && self.pose.span != 360.)
                {
                    count.saturating_sub(1)
                } else {
                    count
                };
                let q = if w == 0 { 0.5 } else { index as f64 / w as f64 };
                let at = if w == count {
                    (q + self.amount * (v - 1.)).rem_euclid(1.)
                } else {
                    (q + self.amount * (v - 1.)).clamp(0., 1.)
                };
                if matches!(self.pose.shape, Shape::Layer | Shape::Sphere) {
                    plus(
                        self.offset,
                        rotate(
                            minus(p, self.offset),
                            [0., 0., 1.],
                            self.amount * TAU * fade,
                        ),
                    )
                } else {
                    lerp(a, plus(self.offset, self.pose.outline(at)), v)
                }
            }
            _ => p,
        }
    }
}

fn coord(tr: &Trace, row: &Member, relative: i32) -> Vec3 {
    let i = (row.due as i32 + relative - row.birth as i32)
        .clamp(row.start as i32, tr.path.len() as i32 - 1) as usize;
    if relative < 0 {
        minus(tr.path[i], row.center)
    } else {
        tr.slot.as_ref().unwrap().shift(i)
    }
}

impl Track {
    pub(super) fn plan(
        &self,
        effect: &Effect,
        rows: &[Member],
        batches: &mut BTreeMap<u32, Vec<Trace>>,
        n: usize,
    ) -> Result<()> {
        let mut states: Vec<_> = rows
            .iter()
            .map(|r| {
                let tr = &batches[&r.birth][r.ordinal];
                State {
                    p: coord(tr, r, self.start),
                    index: tr.slot.as_ref().unwrap().index,
                    incoming: false,
                    tail: (r.birth + tr.path.len() as u32 - 1) as i32 - r.due as i32,
                }
            })
            .collect();

        let mut radii = vec![];
        for key in &self.keys {
            let target = key.target(effect)?;
            let idx = key.assign(&target, rows, &states, n);
            let ranks = key.ranks(&idx, rows, &states, n);
            let ranked = ranks.iter().flatten().count();
            let exit = key.stay.as_ref().and_then(|h| h.exit.as_ref());
            let mut radius = 0f64;
            for (((state, row), index), rank) in states.iter_mut().zip(rows).zip(idx).zip(ranks) {
                let goal = key.position(&target, row, index, n);
                radius = radius.max(tempo::distance(goal, key.offset));
                let tr = &mut batches.get_mut(&row.birth).unwrap()[row.ordinal];
                let slot = tr.slot.as_mut().unwrap();
                let tick = row.due as i32 + key.at;
                slot.stages.push(Mark {
                    tick,
                    index,
                    incoming: state.incoming,
                    rank,
                    ranked,
                    radius: 0.,
                    previous: state.index,
                    from: state.p,
                    goal,
                    ready: tick > (row.birth + row.start) as i32 && key.at <= state.tail,
                });
                if key.stay.is_some() {
                    state.incoming =
                        exit.is_some_and(|x| rank.is_some_and(|r| r < x.kept(ranked, 1, 1)));
                }
                state.p = key.held(goal, index, n, key.end() - key.at);
                state.index = index;
            }

            for r in rows {
                batches.get_mut(&r.birth).unwrap()[r.ordinal]
                    .slot
                    .as_mut()
                    .unwrap()
                    .stages
                    .last_mut()
                    .unwrap()
                    .radius = radius;
            }
            radii.push(radius);
        }
        for row in rows {
            let tr = &mut batches.get_mut(&row.birth).unwrap()[row.ordinal];
            let lo = (row.birth + row.start) as i32 - row.due as i32;
            let start = self.start.max(lo);
            let initial = coord(tr, row, start);
            let slot = tr.slot.as_mut().unwrap();
            slot.first = slot.first.min((row.due as i32 + start) as u32);
            let mut j = self.keys.partition_point(|k| k.at <= start);
            let mut prev = initial;
            let mut prev_at = start;
            if let Some(mark) = slot.stages.get_mut(j) {
                mark.from = initial;
            }
            for i in row.start as usize + 1..tr.path.len() {
                let rel = (row.birth + i as u32) as i32 - row.due as i32;
                if rel <= start {
                    continue;
                }
                while j < self.keys.len() && rel > self.keys[j].end() {
                    let k = &self.keys[j];
                    let m = &slot.stages[j];
                    prev = k.held(m.goal, m.index, n, k.end() - k.at);
                    prev_at = k.end();
                    j += 1;
                }
                let pos = if let Some(k) = self.keys.get(j) {
                    let mark = &slot.stages[j];
                    if rel >= k.at {
                        k.held(mark.goal, mark.index, n, rel - k.at)
                    } else {
                        k.tween(
                            prev,
                            mark.goal,
                            mark.index,
                            n,
                            (rel - prev_at) as f64 / (k.at - prev_at) as f64,
                            radii[j],
                        )
                    }
                } else if prev_at == start {
                    // A short guide can begin after all negative keys.
                    continue;
                } else {
                    prev
                };
                let raw = minus(tr.path[i], slot.delta[i]);
                let delta = if rel < 0
                    || self
                        .keys
                        .get(j)
                        .is_some_and(|k| k.stay.is_some() && rel >= k.at)
                {
                    minus(plus(row.center, pos), raw)
                } else {
                    pos
                };
                tr.path[i] = plus(raw, delta);
                slot.delta[i] = delta;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct Stage {
    pub total: usize,
    pub alive: usize,
    pub relayed: usize,
    pub early: usize,
    pub late: usize,
    pub peak: f64,
    pub fastest: Option<(u32, usize, u32)>,
    pub first_loss: Option<(u32, usize, u32)>,
    pub links: Vec<Link>,
    pub crossings: usize,
    pub tightest: Option<f64>,
    pub limited: bool,
    pub recommended: Option<i32>,
    pub coverage: Vec<(i32, usize)>,
}
#[derive(Debug)]
pub struct Link {
    pub from: Vec3,
    pub to: Vec3,
    pub source: usize,
    pub dest: usize,
    pub count: usize,
    pub alive: bool,
    pub birth: u32,
    pub ordinal: usize,
}

impl Effect {
    /// Compare a chosen beat only. Check true swept segments over each pair
    /// of consecutive ticks, not projected intersections of the endpoint links.
    pub fn formation_stage(&self, id: &str, due: u32, key: usize, spacing: f64) -> Option<Stage> {
        let e = self.emitters.iter().find(|e| e.id == id)?;
        let s = e.stream.as_ref()?;
        let track = active(s)?.2.track.as_ref()?;
        let at = track.keys.get(key)?.at;
        let prev = if key == 0 {
            track.start
        } else {
            track.keys[key - 1].end()
        };
        let next = track.keys.get(key + 1).map_or(81, |k| k.at) - (track.keys[key].end() - at);
        let mut report = Stage {
            coverage: ((prev + 1)..next).map(|x| (x, 0)).collect(),
            ..Stage::default()
        };
        let mut checked: Vec<(i32, i32, i32, &[Vec3])> = Vec::new();
        let c = s.dynamic.as_ref()?;
        if due >= self.duration {
            return None;
        }
        let relayed: std::collections::BTreeSet<_> = self
            .stay_points(id, due.saturating_add_signed(at))
            .iter()
            .filter(|p| {
                p.due == due && matches!(p.status, RelayStatus::Borrowed | RelayStatus::Extra)
            })
            .map(|p| (p.birth, p.ordinal))
            .collect();
        for t in s.first(due)..=due {
            let Some(batch) = c.batches[t as usize].get() else {
                continue;
            };
            for (ordinal, tr) in batch.iter().enumerate() {
                let Some(slot) = &tr.slot else { continue };
                if slot.due != due {
                    continue;
                }
                let mark = slot.stages.get(key)?;
                let end = t + tr.path.len() as u32 - 1;
                let start = slot.guide_start;
                report.total += 1;
                report.alive += usize::from(mark.ready);
                let supplied = !mark.ready && relayed.contains(&(t, ordinal));
                report.relayed += usize::from(supplied);
                if !mark.ready && !supplied {
                    if mark.tick > end as i32 {
                        report.late += 1
                    } else {
                        report.early += 1
                    }
                    report.first_loss.get_or_insert((
                        t,
                        ordinal,
                        mark.tick.clamp(start as i32, end as i32) as u32,
                    ));
                }
                for (rel, n) in &mut report.coverage {
                    let tick = due as i32 + *rel;
                    *n += usize::from(tick > start as i32 && tick <= end as i32);
                }
                let from = (due as i32 + prev).max(start as i32);
                let until = mark.tick.min(end as i32);
                for tick in from + 1..=until {
                    let pos = (tick - t as i32) as usize;
                    let d = tempo::distance(tr.path[pos - 1], tr.path[pos]);
                    if d > report.peak {
                        report.peak = d;
                        report.fastest = Some((t, ordinal, tick as u32));
                    }
                }
                if checked.len() >= 128 {
                    report.limited = true;
                    continue;
                }
                report.links.push(Link {
                    from: plus(slot.center, mark.from),
                    to: plus(slot.center, mark.goal),
                    source: mark.previous,
                    dest: mark.index,
                    count: slot.count,
                    alive: mark.ready || supplied,
                    birth: t,
                    ordinal,
                });
                for &(other, begin, last, path) in &checked {
                    let a = path;
                    let mut hazard = false;
                    for tick in from.max(begin) + 1..=until.min(last) {
                        let i = (tick - t as i32) as usize;
                        let j = (tick - other) as usize;
                        let v = minus(tr.path[i - 1], a[j - 1]);
                        let w = minus(tr.path[i], a[j]);
                        let d = minus(w, v);
                        let denom = dot(d, d);
                        if denom < 1e-12 {
                            continue;
                        }
                        let u = -dot(v, d) / denom;
                        if u <= 0. || u >= 1. {
                            continue;
                        }
                        let dist = tempo::distance(lerp(v, w, u), [0.; 3]);
                        report.tightest = Some(report.tightest.map_or(dist, |p| p.min(dist)));
                        if dist < spacing {
                            hazard = true;
                        }
                    }
                    report.crossings += usize::from(hazard);
                }
                checked.push((t as i32, from, until, &tr.path));
            }
        }
        report.recommended = report
            .coverage
            .iter()
            .max_by_key(|(r, n)| (*n, std::cmp::Reverse(r.abs_diff(at))))
            .map(|x| x.0);
        (report.total > 0).then_some(report)
    }
}
