//! Authoring slots survive the end of a trace. Only a paid replacement is
//! emitted. No extension of a guide, change to the birth clock or future debt.
use super::*;
use std::cmp::Reverse;

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RelayMode {
    #[default]
    Natural,
    Outline,
    Full,
    Flow,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stay {
    pub ticks: i32,
    pub exit: Option<Departure>,
    pub mode: RelayMode,
    pub points: usize,
    pub donor: String,
    pub reserve: usize,
    pub limit: usize,
    pub extra: usize,
    pub weights: Vec<[usize; 2]>,
    pub spin: f64,
    pub breath: f64,
    pub bob: f64,
    pub cycles: f64,
    pub spread: f64,
    pub color: Option<Vec3>,
    pub end_color: Option<Vec3>,
    pub size: Option<f64>,
    pub end_size: Option<f64>,
    pub light: f64,
    pub fade: i32,
}
impl Default for Stay {
    fn default() -> Self {
        Self {
            ticks: 6,
            exit: None,
            mode: RelayMode::Natural,
            points: 12,
            donor: String::new(),
            reserve: 0,
            limit: 64,
            extra: 0,
            weights: vec![],
            spin: 0.,
            breath: 0.,
            bob: 0.,
            cycles: 1.,
            spread: 0.,
            color: None,
            end_color: None,
            size: None,
            end_size: None,
            light: 0.,
            fade: 0,
        }
    }
}
impl Stay {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            (1..=80).contains(&self.ticks) && (0..=self.ticks).contains(&self.fade),
            "驻留需 1 到 80 刻，淡出不能长于驻留"
        );
        ensure!(
            self.points >= 1
                && [self.points, self.limit, self.reserve, self.extra]
                    .into_iter()
                    .all(|x| x <= 16384)
                && (self.donor.is_empty() || crate::effect::valid_id(&self.donor)),
            "驻留轮廓或接力预算越界"
        );
        let mut seen = std::collections::BTreeSet::new();
        ensure!(
            self.weights.len() <= 16384
                && self
                    .weights
                    .iter()
                    .all(|&[i, w]| i < 16384 && w <= 100 && seen.insert(i)),
            "驻留权重需为唯一位置编号和 0 至 100 的优先级"
        );
        ensure!(
            self.spin.abs() <= 1440.
                && self.bob.abs() <= 100.
                && self.cycles.abs() <= 16.
                && (0.0..=0.95).contains(&self.breath)
                && [self.light, self.spread]
                    .into_iter()
                    .all(|x| (0.0..=1.).contains(&x))
                && [self.color, self.end_color]
                    .into_iter()
                    .flatten()
                    .flatten()
                    .all(|x| (0.0..=1.).contains(&x))
                && [self.size, self.end_size]
                    .into_iter()
                    .flatten()
                    .all(|x| (0.01..=4.).contains(&x)),
            "驻留外观或动作越界"
        );
        if let Some(x) = &self.exit {
            x.validate()?;
        }
        Ok(())
    }
    pub(super) fn look(&self, age: i32, index: usize, n: usize, base: ParticleIR) -> Look {
        let u = age as f64 / self.ticks as f64;
        let wave = self.light
            * (0.5 + 0.5 * libm::cos(TAU * (index as f64 / n as f64 - u * self.cycles))).powi(6);
        let color =
            (self.color.is_some() || self.end_color.is_some() || self.light > 0.).then(|| {
                let a = self.color.unwrap_or(base.color);
                lerp(
                    lerp(a, self.end_color.unwrap_or(a), smooth(u)),
                    [1., 1., 1.],
                    wave,
                )
            });
        let size = (self.size.is_some() || self.end_size.is_some()).then(|| {
            let a = self.size.unwrap_or(base.scale);
            a + (self.end_size.unwrap_or(a) - a) * u
        });
        let fade = if self.fade > 0 && self.exit.is_none() {
            ((self.ticks - age + 1) as f64 / (self.fade + 1) as f64).min(1.)
        } else {
            1.
        };
        Look {
            color,
            size,
            factor: (1. + wave * 0.35) * fade,
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Look {
    pub(super) color: Option<Vec3>,
    pub(super) size: Option<f64>,
    pub(super) factor: f64,
}
impl Look {
    pub(super) fn scale(self, orig: f64) -> f64 {
        (self.size.unwrap_or(orig) * self.factor).clamp(0.01, 4.)
    }
}
impl Key {
    pub fn end(&self) -> i32 {
        self.at + self.stay.as_ref().map_or(0, |h| h.ticks)
    }
    pub(super) fn ranks(
        &self,
        idx: &[usize],
        rows: &[Member],
        states: &[State],
        n: usize,
    ) -> Vec<Option<usize>> {
        let mut out = vec![None; idx.len()];
        let Some(h) = &self.stay else { return out };
        if h.mode == RelayMode::Natural {
            return out;
        }
        let mut weights = vec![50; n];
        for &[i, w] in &h.weights {
            if i < n {
                weights[i] = w;
            }
        }
        let width = if self.pose.shape == Shape::Petal {
            self.pose.petals as usize
        } else {
            h.points.min(n)
        };
        let open = matches!(self.pose.shape, Shape::Path | Shape::Helix)
            || (self.pose.shape == Shape::Arc && self.pose.span < 360.);
        let mut order: Vec<_> = (0..idx.len())
            .filter(|&i| {
                let row = &rows[i];
                weights[idx[i]] > 0
                    && row.due as i32 + self.at > (row.birth + row.start) as i32
                    && (self.at <= states[i].tail || states[i].incoming)
            })
            .collect();
        order.sort_by_key(|&i| {
            let k = idx[i];
            let dist = if open {
                let span = n.saturating_sub(1).max(1);
                let r = k * (width - 1).max(1) % span;
                (usize::from(k != 0 && k + 1 < n), r.min(span - r))
            } else {
                let r = k * width % n;
                (0, r.min(n - r))
            };
            (Reverse(weights[k]), dist, Reverse(states[i].tail), k)
        });
        if h.mode != RelayMode::Full {
            order.truncate(h.points);
        }
        for (rank, i) in order.into_iter().enumerate() {
            out[i] = Some(rank);
        }
        out
    }
    pub(super) fn held(&self, goal: Vec3, index: usize, n: usize, age: i32) -> Vec3 {
        let Some(h) = &self.stay else { return goal };
        if age == 0 {
            return goal;
        }
        let u = age as f64 / h.ticks as f64;
        let a = TAU * h.cycles * u;
        let mut p = minus(goal, self.offset);
        let mut spin = h.spin.to_radians() * u;
        let flow = h.mode == RelayMode::Flow;
        if matches!(self.pose.shape, Shape::Layer | Shape::Sphere) {
            if flow {
                spin += a;
            }
        } else if flow || (h.spread > 0. && self.pose.shape == Shape::Petal) {
            let open = matches!(self.pose.shape, Shape::Path | Shape::Helix)
                || (self.pose.shape == Shape::Arc && self.pose.span < 360.);
            let mut q = if open && n == 1 {
                0.5
            } else {
                index as f64 / (n - usize::from(open)) as f64
            };
            if self.pose.shape == Shape::Petal {
                let w = self.pose.petals as f64;
                let d = q * w - (q * w).round();
                let f = 0.5 * libm::pow(2. * d.abs(), 0.42) * d.signum();
                q += (f - d) * h.spread * smooth(age as f64 / 4.) / w;
            }
            if flow {
                q = if open {
                    1. - ((q + 2. * u * h.cycles).rem_euclid(2.) - 1.).abs()
                } else {
                    (q + u * h.cycles).rem_euclid(1.)
                };
            }
            p = self.pose.outline(q);
        }
        let v = rotate(p, self.pose.orient([0., 0., 1.]), spin);
        plus(
            self.offset,
            plus(
                scale(v, 1. + h.breath * libm::sin(a)),
                [0., h.bob * libm::sin(a), 0.],
            ),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayStatus {
    Live,
    Borrowed,
    Extra,
    Missing,
    Expired,
}
#[derive(Clone, Copy, Debug)]
pub struct RelayPoint {
    pub birth: u32,
    pub ordinal: usize,
    pub due: u32,
    pub key: usize,
    pub index: usize,
    pub position: Vec3,
    /// Derivatives for dragging the drift and bend controls, then local delay.
    pub control: [f64; 3],
    pub protected: bool,
    pub status: RelayStatus,
    pub color: Option<Vec3>,
    pub(in crate::effect) look_size: Option<f64>,
    pub(in crate::effect) factor: f64,
}
#[derive(Default, Debug)]
pub struct HoldReport {
    pub start: i32,
    pub end: i32,
    pub protected: usize,
    pub borrowed: usize,
    pub extra: usize,
    pub missing: usize,
    pub peak: usize,
    pub first_gap: Option<u32>,
    pub clipped: usize,
    pub alive_end: usize,
}
#[derive(Default)]
struct Frame {
    points: Vec<RelayPoint>,
    live: BTreeMap<(u32, usize), usize>,
    fills: Vec<(usize, ParticleIR)>,
    // Paid replacements continue the same source trajectory after its natural death.
    replacements: std::sync::OnceLock<BTreeMap<(u32, usize), usize>>,
}
#[derive(Default)]
pub struct RelayPlan {
    pub(super) fitted: BTreeMap<(u32, usize), i32>,
    frames: BTreeMap<u32, Frame>,
    pub(in crate::effect) lent: BTreeMap<u32, usize>,
    pub(in crate::effect) floors: BTreeMap<u32, usize>,
}
impl RelayPlan {
    pub(in crate::effect) fn live(
        &self,
        t: u32,
        birth: u32,
        ordinal: usize,
    ) -> Option<&RelayPoint> {
        let f = self.frames.get(&t)?;
        Some(&f.points[*f.live.get(&(birth, ordinal))?])
    }
    pub(in crate::effect) fn replacement(
        &self,
        t: u32,
        birth: u32,
        ordinal: usize,
    ) -> Option<Vec3> {
        let f = self.frames.get(&t)?;
        let map = f.replacements.get_or_init(|| {
            f.fills
                .iter()
                .map(|(i, _)| {
                    let p = &f.points[*i];
                    ((p.birth, p.ordinal), *i)
                })
                .collect()
        });
        Some(f.points[*map.get(&(birth, ordinal))?].position)
    }
    pub(in crate::effect) fn given(&self, t: u32) -> usize {
        self.lent.get(&t).copied().unwrap_or(0)
    }
    // Use a nested, evenly distributed order. Raising the transfer by one
    // leaves all previously suppressed samples suppressed.
    pub(in crate::effect) fn skip(&self, t: u32, n: usize) -> impl FnMut() -> bool {
        let count = self.given(t);
        let mut skipped = Vec::new();
        if count > 0 {
            skipped.resize(n, false);
            let stride = step(n);
            for i in 0..count {
                skipped[(n / 2 + i * stride) % n] = true;
            }
        }
        let mut it = skipped.into_iter();
        move || it.next().unwrap_or(false)
    }
    pub(in crate::effect) fn fills(&self, t: u32) -> impl Iterator<Item = ParticleIR> + '_ {
        self.frames
            .get(&t)
            .into_iter()
            .flat_map(|f| f.fills.iter().map(|x| x.1))
    }
    pub(in crate::effect) fn append<'a>(
        &self,
        id: &'a str,
        t: u32,
        offset: Vec3,
        sites: &mut Vec<Site<'a>>,
        limit: usize,
    ) -> Result<()> {
        if let Some(f) = self.frames.get(&t) {
            ensure!(
                sites.len() + f.fills.len() <= limit,
                "接力后本刻总发射点超过上限"
            );
            for &(i, dust) in &f.fills {
                let p = &f.points[i];
                let position = minus(p.position, offset);
                ensure!(
                    position
                        .iter()
                        .chain(&p.position)
                        .all(|x| x.abs() <= 30_000_000.),
                    "接力位置超出范围"
                );
                sites.push(Site {
                    emitter: id,
                    index: crate::effect::PROTECTED_INDEX | (1 << 29) | i as u32,
                    position,
                    dust,
                });
            }
        }
        Ok(())
    }
}

struct Request<'a> {
    layer: usize,
    key: usize,
    point: usize,
    donor: Option<usize>,
    stay: &'a Stay,
    rank: usize,
    weight: usize,
    dust: ParticleIR,
}
#[derive(Default)]
struct Tick<'a> {
    needs: Vec<Request<'a>>,
    floors: BTreeMap<usize, usize>,
}

impl Effect {
    pub fn stay_points(&self, id: &str, t: u32) -> &[RelayPoint] {
        self.emitters
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.relay.frames.get(&t))
            .map_or(&[], |r| r.points.as_slice())
    }
    pub fn stay_report(&self, id: &str, due: u32, key: usize) -> Option<HoldReport> {
        let e = self.emitters.iter().find(|e| e.id == id)?;
        let k = active(e.stream.as_ref()?)?
            .2
            .track
            .as_ref()?
            .keys
            .get(key)?;
        k.stay.as_ref()?;
        let mut r = HoldReport {
            start: due as i32 + k.at,
            end: due as i32 + k.end(),
            ..Default::default()
        };
        for t in r.start..=r.end {
            if !(0..self.duration as i32).contains(&t) {
                r.clipped += 1;
                continue;
            }
            let mut cost = 0;
            for p in self
                .stay_points(id, t as u32)
                .iter()
                .filter(|p| p.due == due && p.key == key)
            {
                if t == r.start && p.protected {
                    r.protected += 1;
                }
                match p.status {
                    RelayStatus::Borrowed => {
                        cost += 1;
                        r.borrowed += 1;
                    }
                    RelayStatus::Extra => {
                        cost += 1;
                        r.extra += 1;
                    }
                    RelayStatus::Missing => {
                        r.missing += 1;
                        r.first_gap.get_or_insert(t as u32);
                    }
                    RelayStatus::Live if t == r.end => r.alive_end += 1,
                    _ => (),
                }
            }
            r.peak = r.peak.max(cost);
        }
        Some(r)
    }
    /// Transfer from a single decoration, including other keys sharing it.
    pub fn stay_transfer(&self, id: &str, t: u32) -> Option<(usize, usize)> {
        let e = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?;
        let total = if let Some(plan) = &e.accents {
            plan.rows[t as usize].len()
        } else if let Some(clock) = &e.clock {
            clock.at(t).map_or(0, |local| e.selection(local).total)
        } else if e.schedule.hits(t) {
            e.selection(t).total
        } else {
            0
        };
        let lent = e.relay.given(t);
        Some((lent, total - lent))
    }
    pub fn can_lend(&self, id: &str) -> bool {
        self.emitters.iter().any(|e| {
            e.id == id
                // Loans are reserved by world tick. A repeated source tick
                // cannot own a single debit shared by multiple appearances.
                && e.clock.is_none()
                && e.stream.is_none()
                && e.accents.is_none()
                && e.path.is_none()
                && e.show_source()
                && e.dust.kind.dust()
                && e.dust.count == 1
        })
    }
    pub(in crate::effect) fn prepare_stays(&mut self, loads: &mut [usize]) -> Result<()> {
        let original = loads.to_vec();
        let mut plans = self.relay_pass(loads, None)?;
        // The first pass measures contention across ALL layers. Shorten only
        // explicitly fitted free tails, never move an authored target key.
        let mut shorter = false;
        for (e, plan) in self.emitters.iter().zip(&mut plans) {
            let Some(track) = e
                .stream
                .as_ref()
                .and_then(active)
                .and_then(|(_, _, f)| f.track.as_ref())
            else {
                continue;
            };
            let j = track.keys.len() - 1;
            let k = &track.keys[j];
            if !k
                .stay
                .as_ref()
                .and_then(|h| h.exit.as_ref())
                .is_some_and(|x| x.fit)
            {
                continue;
            }
            for (&t, f) in &plan.frames {
                for p in f
                    .points
                    .iter()
                    .filter(|p| p.key == j && p.status == RelayStatus::Missing)
                {
                    let covered = t as i32 - p.due as i32 - k.end() - 1;
                    if covered >= 0 {
                        let before = plan.fitted.entry((p.due, j)).or_insert(covered);
                        shorter |= *before > 0;
                    }
                }
            }
        }
        // A missing first tick cannot be repaired by shortening to zero.
        // Keep the full request and its warning even if no other wave fits.
        for plan in &mut plans {
            plan.fitted.retain(|_, span| *span > 0);
        }
        if shorter {
            loads.copy_from_slice(&original);
            let spans = plans.into_iter().map(|p| p.fitted).collect();
            plans = self.relay_pass(loads, Some(spans))?;
        }
        self.apply_relays(plans, loads)
    }
    fn relay_pass(
        &self,
        loads: &mut [usize],
        fits: Option<Vec<BTreeMap<(u32, usize), i32>>>,
    ) -> Result<Vec<RelayPlan>> {
        let mut plans: Vec<_> = self.emitters.iter().map(|_| RelayPlan::default()).collect();
        if let Some(fits) = fits {
            for (plan, spans) in plans.iter_mut().zip(fits) {
                plan.fitted = spans.into_iter().filter(|(_, len)| *len > 0).collect();
            }
        }
        let mut ticks: BTreeMap<u32, Tick> = BTreeMap::new();
        let mut samples = 0usize;
        for (i, e) in self.emitters.iter().enumerate() {
            let Some(s) = e.stream.as_ref() else { continue };
            let Some(track) = active(s).and_then(|(_, _, f)| f.track.as_ref()) else {
                continue;
            };
            if !track.keys.iter().any(|k| k.stay.is_some()) {
                continue;
            }
            ensure!(s.settings.mode != Mode::Native, "驻留需要轨迹或混合发射");
            let mut sources = Vec::new();
            for k in &track.keys {
                let Some(h) = &k.stay else {
                    sources.push((None, BTreeMap::new(), BTreeMap::new()));
                    continue;
                };
                let donor = if h.donor.is_empty() {
                    None
                } else {
                    ensure!(
                        self.can_lend(&h.donor),
                        "{} 的接力来源 {} 需要启用且未设置组件局部时间的单点彩尘装饰层",
                        e.id,
                        h.donor
                    );
                    self.emitters.iter().position(|a| a.id == h.donor)
                };
                sources.push((
                    donor,
                    h.weights
                        .iter()
                        .map(|&[k, w]| (k, w))
                        .collect::<BTreeMap<_, _>>(),
                    h.exit
                        .iter()
                        .flat_map(|x| x.marks.iter())
                        .map(|&q| (q.index, q))
                        .collect::<BTreeMap<_, _>>(),
                ));
            }
            let cache = s.dynamic.as_ref().context("驻留需要启用运动轨迹")?;
            for (birth, batch) in cache.batches.iter().enumerate() {
                let Some(batch) = batch.get() else { continue };
                for (ordinal, tr) in batch.iter().enumerate() {
                    let Some(slot) = &tr.slot else { continue };
                    for (j, m) in slot.stages.iter().enumerate() {
                        let k = &track.keys[j];
                        let Some(h) = &k.stay else { continue };
                        if !m.ready && !m.incoming {
                            continue;
                        }
                        let (donor, weights, marks) = &sources[j];
                        let path = h.exit.as_ref().map(|x| {
                            let mut r = departure::Route::new(
                                track,
                                j,
                                slot,
                                x,
                                self.duration,
                                marks.get(&m.index).copied(),
                            );
                            if let Some(&len) = plans[i].fitted.get(&(slot.due, j)) {
                                r.len = len;
                            }
                            r
                        });
                        let live_last = birth as i32 + tr.path.len() as i32 - 1 - m.tick;
                        let span = path.as_ref().map_or(h.ticks, |r| {
                            let duration = h.ticks + r.len - i32::from(r.shared_end);
                            // Surviving traces keep the terminal pose and look. A fade
                            // shrinks these scheduled samples rather than reappearing.
                            if r.shared_end {
                                duration
                            } else {
                                duration.max(live_last)
                            }
                        });
                        samples += span as usize + 1;
                        ensure!(samples <= 500000, "驻留及离场超过五十万个采样位置");
                        for age in 0..=span {
                            let t = (m.tick + age) as u32;
                            if t >= self.duration {
                                break;
                            }
                            let f = plans[i].frames.entry(t).or_default();
                            let id = f.points.len();
                            let base = e.output_at(t, false);
                            let elapsed = age - h.ticks;
                            let mut rank = m.rank;
                            let (position, look, control) = if let Some(r) =
                                path.as_ref().filter(|_| elapsed > 0)
                            {
                                if elapsed > r.len
                                    || rank.is_some_and(|v| v >= r.x.kept(m.ranked, elapsed, r.len))
                                {
                                    rank = None
                                }
                                if rank.is_none() && age > live_last {
                                    continue;
                                }
                                let begin = (m.tick + h.ticks) as u32;
                                let base = e.output_at(begin, false);
                                let end = if r.shared_end {
                                    e.output_at(
                                        (begin + r.len as u32).min(self.duration - 1),
                                        false,
                                    )
                                } else {
                                    base
                                };
                                r.sample(elapsed, base, end)
                            } else {
                                (
                                    plus(slot.center, k.held(m.goal, m.index, slot.count, age)),
                                    h.look(age, m.index, slot.count, base),
                                    [0.; 3],
                                )
                            };
                            let protected = rank.is_some();
                            let mut p = RelayPoint {
                                birth: birth as u32,
                                ordinal,
                                key: j,
                                due: slot.due,
                                index: m.index,
                                protected,
                                position,
                                control,
                                status: RelayStatus::Expired,
                                color: look.color,
                                look_size: look.size,
                                factor: look.factor,
                            };
                            if let Some(&pos) = tr.path.get(t as usize - birth) {
                                if elapsed <= 0 {
                                    p.position = pos;
                                }
                                p.status = RelayStatus::Live;
                                f.live.insert((birth as u32, ordinal), id);
                            } else {
                                if let Some(rank) = rank {
                                    let dust = ParticleIR {
                                        color: look.color.unwrap_or(base.color),
                                        scale: look.scale(base.scale),
                                        ..base
                                    };
                                    ticks.entry(t).or_default().needs.push(Request {
                                        layer: i,
                                        key: j,
                                        point: id,
                                        rank,
                                        weight: weights.get(&m.index).copied().unwrap_or(50),
                                        donor: *donor,
                                        stay: h,
                                        dust,
                                    });
                                }
                            }
                            if let Some(d) = donor
                                && protected
                            {
                                let floor =
                                    ticks.entry(t).or_default().floors.entry(*d).or_default();
                                *floor = (*floor).max(h.reserve);
                            }
                            f.points.push(p);
                        }
                    }
                }
            }
        }
        // Compete across all waves at the same tick before paying any request.
        // A shared source respects the highest simultaneous reserve.
        for (t, mut tick) in ticks {
            for (&owner, &n) in &tick.floors {
                plans[owner].floors.insert(t, n);
            }
            tick.needs
                .sort_by_key(|r| (Reverse(r.weight), r.rank, r.layer, r.key, r.point));
            let mut used = BTreeMap::new();
            for r in tick.needs {
                let (spent, extra) = used.entry((r.layer, r.key)).or_insert((0, 0));
                let mut status = RelayStatus::Missing;
                if *spent < r.stay.limit {
                    if let Some(d) = r.donor {
                        let donor = &self.emitters[d];
                        let available = if donor.schedule.hits(t) {
                            donor.selection(t).total
                        } else {
                            0
                        };
                        if plans[d].given(t) + tick.floors[&d] < available {
                            *plans[d].lent.entry(t).or_default() += 1;
                            status = RelayStatus::Borrowed;
                        }
                    }
                    if status == RelayStatus::Missing && *extra < r.stay.extra {
                        *extra += 1;
                        loads[t as usize] += 1;
                        status = RelayStatus::Extra;
                    }
                }
                let f = plans[r.layer].frames.get_mut(&t).unwrap();
                f.points[r.point].status = status;
                if status != RelayStatus::Missing {
                    *spent += 1;
                    f.fills.push((r.point, r.dust));
                }
            }
        }
        Ok(plans)
    }
    fn apply_relays(&mut self, plans: Vec<RelayPlan>, loads: &[usize]) -> Result<()> {
        for (e, plan) in self.emitters.iter_mut().zip(plans) {
            // Keep cost, render lifetime and the exporter on exactly the same
            // scales in the cache's birth/ordinal order.
            if let Some(s) = e.stream.as_mut() {
                for (&t, f) in &plan.frames {
                    if f.live.is_empty() {
                        continue;
                    }
                    let first = s.first(t);
                    let c = s.dynamic.as_mut().unwrap();
                    let mut scales = c.scales[t as usize].iter_mut();
                    for birth in first..=t {
                        let Some(traces) = c.batches[birth as usize].get_mut() else {
                            continue;
                        };
                        for (ord, tr) in traces.iter_mut().enumerate() {
                            if (t - birth) as usize >= tr.path.len() {
                                continue;
                            }
                            let scale = scales.next().context("驻留与轨迹尺寸记录不一致")?;
                            if let Some(p) = plan.live(t, birth, ord) {
                                let age = (t - birth) as usize;
                                let change = minus(p.position, tr.path[age]);
                                if let Some(slot) = tr.slot.as_mut() {
                                    slot.delta[age] = plus(slot.delta[age], change);
                                }
                                tr.path[age] = p.position;
                                *scale = (p.look_size.unwrap_or(*scale) * p.factor).clamp(0.01, 4.);
                            }
                        }
                    }
                    ensure!(scales.next().is_none(), "驻留缺少轨迹记录");
                }
            }
            e.relay = plan;
        }
        self.counts.total = loads.iter().sum();
        self.counts.peak = *loads.iter().max().unwrap();
        self.counts.events = loads.iter().filter(|&&n| n != 0).count();
        Ok(())
    }
}
