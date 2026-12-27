//! A clip is a set of visual tracks. Ticks are local to the admitted instance.
//! Layers cannot contain event bindings, emitters or nested references.
use super::*;
pub use crate::effect::morph::Easing as CurveEase;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PoseKey {
    pub tick: u32,
    pub ease: CurveEase,
    pub offset: Vec3,
    pub angle: f64,
    pub scale: f64,
    pub size: f64,
    pub color: Vec3,
    pub light: f64,
    pub open: f64,
    pub height: f64,
    pub width: f64,
    pub reveal: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Vec3>,
}
impl Default for PoseKey {
    fn default() -> Self {
        Self {
            tick: 0,
            ease: CurveEase::Linear,
            offset: [0.; 3],
            angle: 0.,
            scale: 1.,
            size: 1.,
            color: [1.; 3],
            light: 1.,
            open: 1.,
            height: 0.,
            width: 1.,
            reveal: 1.,
            points: vec![],
        }
    }
}
impl PoseKey {
    fn between(&self, end: &Self, tick: u32) -> Self {
        let u = self
            .ease
            .factor((tick - self.tick) as f64 / (end.tick - self.tick) as f64);
        let f = |x, y| blend(x, y, u);
        let v = |a: Vec3, b: Vec3| std::array::from_fn(|i| f(a[i], b[i]));
        Self {
            tick,
            ease: self.ease,
            offset: v(self.offset, end.offset),
            angle: f(self.angle, end.angle),
            scale: f(self.scale, end.scale),
            size: f(self.size, end.size),
            color: v(self.color, end.color),
            light: f(self.light, end.light),
            open: f(self.open, end.open),
            height: f(self.height, end.height),
            width: f(self.width, end.width),
            reveal: f(self.reveal, end.reveal),
            points: self
                .points
                .iter()
                .zip(&end.points)
                .map(|(&a, &b)| v(a, b))
                .collect(),
        }
    }
    // A dimensionless estimate of visible change over one sampling interval.
    fn distance(&self, b: &Self) -> f64 {
        let mut d = norm(delta(self.offset, b.offset)).max(norm(delta(self.color, b.color)));
        for (a, b) in self.points.iter().zip(&b.points) {
            d = d.max(norm(delta(*a, *b)));
        }
        for x in [
            (self.angle - b.angle) / 90.,
            self.scale - b.scale,
            self.size - b.size,
            self.light - b.light,
            self.open - b.open,
            self.height - b.height,
            self.width - b.width,
            self.reveal - b.reveal,
        ] {
            d = d.max(x.abs())
        }
        d
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipLayer {
    pub name: String,
    pub enabled: bool,
    pub priority: u32,
    pub start: u32,
    pub duration: u32,
    pub interval: u32,
    pub shape: Glyph,
    pub petals: u32,
    pub count: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attach: Option<Attach>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inherit_color: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inherit_size: Option<f64>,
    pub keys: Vec<PoseKey>,
}
impl Default for ClipLayer {
    fn default() -> Self {
        Self {
            name: "轮廓".into(),
            enabled: true,
            priority: 5,
            start: 0,
            duration: 21,
            interval: 5,
            shape: Glyph::Ring,
            petals: 6,
            count: 12,
            attach: None,
            inherit_color: None,
            inherit_size: None,
            keys: vec![PoseKey::default()],
        }
    }
}
impl ClipLayer {
    pub fn new(shape: Glyph, life: u32) -> Self {
        let mut layer = Self {
            shape,
            duration: life.clamp(1, 256),
            ..Self::default()
        };
        if shape == Glyph::Draw {
            layer.keys[0].points = vec![[-0.5, 0., 0.], [0., 0.4, 0.5], [0.5, 0., 0.]];
        }
        layer
    }
    pub fn pose(&self, tick: u32) -> PoseKey {
        let i = self.keys.partition_point(|a| a.tick <= tick);
        if let (Some(a), Some(b)) = (
            i.checked_sub(1).and_then(|j| self.keys.get(j)),
            self.keys.get(i),
        ) && a.tick != tick
        {
            return a.between(b, tick);
        }
        let mut k = self
            .keys
            .get(i.saturating_sub(1))
            .cloned()
            .unwrap_or_default();
        k.tick = tick;
        k
    }
    pub(super) fn span(&self, life: u32) -> std::ops::Range<u32> {
        self.start..self.start.saturating_add(self.duration).min(life)
    }
    pub fn schedule(&self, life: u32, smart: bool) -> Vec<u32> {
        self.sample_times(life, smart, false)
    }
    fn sample_times(&self, life: u32, smart: bool, parent_moves: bool) -> Vec<u32> {
        let span = self.span(life.min(256));
        if !self.enabled || span.is_empty() {
            return vec![];
        }
        let step = self.interval.clamp(1, 64);
        let grid = span.clone().step_by(step as usize);
        if !smart {
            return grid.collect();
        }
        // Preserve authored beats first. Move a nearby regular sample rather than
        // doubling up just before or after a key. Never displace another key.
        let mut times = BTreeSet::from([span.start, span.end - 1]);
        for k in &self.keys {
            if span.contains(&k.tick) {
                times.insert(k.tick);
            }
        }
        for t in grid {
            if times.iter().any(|&k| k.abs_diff(t) * 2 < step) {
                continue;
            }
            let prev = *times.range(..t).next_back().unwrap_or(&span.start);
            if !parent_moves && t - prev < 5 && self.pose(t).distance(&self.pose(prev)) < 0.00001 {
                continue;
            }
            times.insert(t);
        }
        // On long gaps add motion samples only where the authored pose changes.
        let mut out = Vec::<u32>::new();
        for t in times {
            if let Some(&a) = out.last()
                && t - a > 5
            {
                let d = self.pose(a).distance(&self.pose(t));
                let n = ((d * 2.).ceil() as u32).clamp(1, (t - a).div_ceil(5));
                for i in 1..n {
                    out.push(a + (t - a) * i / n);
                }
            }
            out.push(t);
        }
        out
    }
    fn point_count(&self, k: &PoseKey) -> usize {
        let n = self.count.min(32) as usize;
        if self.shape == Glyph::Draw {
            n.min(k.points.len())
        } else {
            n
        }
    }
    pub fn points(&self, tick: u32) -> Vec<Vec3> {
        let k = self.pose(tick);
        let n = self.point_count(&k);
        let shown = (n as f64 * k.reveal).ceil() as usize;
        (0..shown.min(n)).map(|i| self.mark(&k, i, n)).collect()
    }
    fn mark(&self, k: &PoseKey, i: usize, n: usize) -> Vec3 {
        let f = i as f64 / n as f64;
        let along = i as f64 / (n - 1).max(1) as f64;
        if self.shape == Glyph::Draw {
            return k.points[(along * (k.points.len() - 1) as f64).round() as usize];
        }
        if self.shape == Glyph::Thread {
            return [0., -along, 0.];
        }
        let mut a = TAU * f;
        let mut r = 1.;
        let mut y = k.height;
        if matches!(self.shape, Glyph::Lotus | Glyph::Star) {
            // Place tips and valleys before spending spare points on the flanks.
            // The number of petals is a geometric parameter, never a sampling rate.
            let p = self.petals.clamp(3, 12) as usize;
            let tip = if n < p {
                (i * p / n) as f64
            } else if n < 2 * p {
                let sector = (i * p).div_ceil(n);
                if sector * n / p == i {
                    sector as f64
                } else {
                    sector as f64 - 0.5
                }
            } else {
                let m = 2 * p;
                let slot = ((i + 1) * m - 1) / n;
                let a = slot * n / m;
                let b = (slot + 1) * n / m;
                (slot as f64 + (i - a) as f64 / (b - a) as f64) * 0.5
            };
            a = TAU * tip / p as f64;
            let wave = libm::cos(TAU * tip);
            r = if self.shape == Glyph::Lotus {
                0.64 + 0.36 * wave
            } else {
                0.71 + 0.29 * wave
            };
            y = k.height * r * r;
            if self.shape == Glyph::Lotus {
                y += (1. - k.open) * r;
                r *= 0.15 + 0.85 * k.open;
            }
        }
        [r * libm::cos(a), y, r * libm::sin(a) * k.width]
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Clip {
    pub name: String,
    pub smart: bool,
    pub layers: Vec<ClipLayer>,
}
impl Default for Clip {
    fn default() -> Self {
        Self {
            name: "事件片段".into(),
            smart: true,
            layers: vec![ClipLayer::default()],
        }
    }
}
impl Clip {
    pub fn from_binding(b: &Binding) -> Self {
        let mut l = ClipLayer::new(b.shape, b.life);
        l.count = b.count;
        l.petals = (b.count / 3).clamp(3, 8);
        l.interval = b.interval;
        l.keys[0].points.clone_from(&b.points);
        if b.shape == Glyph::Lotus {
            l.keys[0].height = 0.22
        }
        Self {
            layers: vec![l],
            smart: false,
            ..Self::default()
        }
    }
    pub fn validate(&self) -> Result<()> {
        let text = |s: &str| s.chars().count() <= 48 && !s.chars().any(char::is_control);
        ensure!(
            text(&self.name) && (1..=8).contains(&self.layers.len()),
            "片段名称过长或图层数超出 1–8"
        );
        for l in &self.layers {
            ensure!(
                text(&l.name)
                    && l.shape != Glyph::Pattern
                    && l.priority <= 9
                    && l.start <= 255
                    && (1..=256).contains(&l.duration)
                    && (1..=64).contains(&l.interval)
                    && (1..=32).contains(&l.count)
                    && (3..=12).contains(&l.petals)
                    && [l.inherit_color, l.inherit_size]
                        .into_iter()
                        .flatten()
                        .all(|v| (0.0..=1.).contains(&v)),
                "片段图层的名称、采样、继承或形状参数无效"
            );
            ensure!(
                (1..=32).contains(&l.keys.len())
                    && l.keys.windows(2).all(|p| p[0].tick < p[1].tick),
                "每层须有 1–32 帧，时间递增且不得重合"
            );
            for k in &l.keys {
                ensure!(
                    k.tick < 256
                        && bounded(k.offset, -16., 16.)
                        && bounded(k.color, 0., 1.)
                        && (-1080.0..=1080.).contains(&k.angle)
                        && (0.01..=16.).contains(&k.scale)
                        && (0.01..=4.).contains(&k.size)
                        && (0.0..=2.).contains(&k.light)
                        && (0.0..=1.).contains(&k.open)
                        && (-4.0..=4.).contains(&k.height)
                        && (0.05..=4.).contains(&k.width)
                        && (0.0..=1.).contains(&k.reveal)
                        && k.points.len() <= 32
                        && k.points.iter().all(|&v| bounded(v, -16., 16.))
                        && (l.shape != Glyph::Draw
                            || (!k.points.is_empty() && k.points.len() == l.keys[0].points.len())),
                    "造型关键帧无效，检查范围和自绘点对应关系"
                );
            }
        }
        Ok(())
    }
}
impl Binding {
    /// Proposed local ticks before the lifetime and shared budget pass.
    pub fn clip_schedule(&self, layer: usize) -> Vec<u32> {
        let Some(c) = &self.clip else { return vec![] };
        let Some(l) = c.layers.get(layer) else {
            return vec![];
        };
        // An unchanged local key can still move every tick in world space.
        let parent_moves = l.attach.unwrap_or(self.attach) != Attach::World
            || self.inherit_velocity != 0.
            || self.spin != 0.
            || self.grow != 1.
            || self.fade != 1.;
        l.sample_times(self.life, c.smart, parent_moves)
    }
    pub fn ensure_clip(&mut self) -> &mut Clip {
        if self.clip.is_none() {
            self.clip = Some(Clip::from_binding(self));
        }
        self.clip.as_mut().unwrap()
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct LayerStats {
    pub requested: usize,
    pub emitted: usize,
    pub ticks: Vec<u32>,
    pub missed: Vec<u32>,
}
fn compose(mut p: EventPose, k: &PoseKey, inst: &Instance, layer: usize, age: u32) -> EventPose {
    // A shared accent stays rooted at the leader rather than following
    // its outward sweep. Preserve the author’s manual transform.
    if inst.layout.shared & (1 << layer) != 0 {
        let movement = delta(inst.layout.at(age), inst.layout.transform.offset);
        for (v, a) in movement.into_iter().zip([p.u, p.n, p.v]) {
            p.center = add(p.center, mul(a, -v * p.offset_scale));
        }
    }

    let (s, c) = libm::sincos(p.angle.to_radians());
    EventPose {
        origin: p.center,
        offset_scale: p.scale,
        center: p.point(k.offset),
        u: add(mul(p.u, c), mul(p.v, s)),
        n: p.n,
        v: add(mul(p.u, -s), mul(p.v, c)),
        scale: p.scale * k.scale,
        angle: k.angle,
    }
}
impl Effect {
    pub fn clip_pose(
        &self,
        track: usize,
        event: usize,
        binding: usize,
        layer: usize,
        tick: u32,
    ) -> Option<EventPose> {
        let p = &self.contacts.as_ref()?.program;
        let tr = self.simulation_report()?.tracks.get(track)?;
        let h = tr.events.get(event)?;
        let b = self.event_binding(tr.emitter, binding)?;
        if !b.matches(p, h) {
            return None;
        }
        let l = b.clip.as_ref()?.layers.get(layer)?;
        let attach = l.attach.unwrap_or(b.attach);
        if attach == Attach::Surface && h.surface.is_none() {
            return None;
        }
        let inst = self.event_instance(track, event, binding)?;
        let age = tick.saturating_sub(inst.start).min(b.life - 1);
        Some(compose(
            b.pose_at(
                self,
                p,
                tr,
                inst,
                tick,
                (attach, inst.layout.shared & (1 << layer) != 0),
            ),
            &l.pose(age),
            inst,
            layer,
            age,
        ))
    }
}
impl Layout {
    fn group_ticks(&self, b: &Binding, start: u32, i: usize) -> Vec<u32> {
        let (Some(slot), Some(group)) = (self.slot, self.group) else {
            return vec![];
        };
        if self.shared & (1 << i) != 0 {
            return vec![];
        }
        b.score.groups[group]
            .keys
            .iter()
            .filter_map(|k| (slot.start + k.tick).checked_sub(start))
            .collect()
    }
}
impl Instance {
    // Only the event sampler owns the index layout and the conversion from
    // group-local keys to the admitted instance's clock.
    pub(in crate::effect) fn contour_lane(&self, b: &Binding, i: usize) -> (u32, bool, Vec<u32>) {
        let mut ticks = vec![self.start, self.end];
        if let Some(l) = b.clip.as_ref().and_then(|c| c.layers.get(i)) {
            let group = self.layout.group_ticks(b, self.start, i);
            ticks.extend(
                l.keys
                    .iter()
                    .map(|k| k.tick)
                    .chain(group)
                    .map(|t| self.start + t),
            );
        }
        ticks.sort_unstable();
        ticks.dedup();
        (self.base | ((i as u32) << 5), self.layout.locked, ticks)
    }
}
impl LayerStats {
    pub(super) fn check_keys(
        &mut self,
        l: &ClipLayer,
        b: &Binding,
        layout: &Layout,
        start: u32,
        i: usize,
    ) {
        self.missed = l
            .keys
            .iter()
            .filter(|k| k.reveal > 0.)
            .map(|k| k.tick)
            .chain(
                layout
                    .group_ticks(b, start, i)
                    .into_iter()
                    .filter(|&t| l.pose(t).reveal > 0.),
            )
            .filter(|t| l.span(b.life).contains(t) && self.ticks.binary_search(t).is_err())
            .collect();
        self.missed.sort_unstable();
        self.missed.dedup();
    }
}
pub(super) struct Schedule(Vec<(usize, Vec<u32>)>);
impl Schedule {
    pub(super) fn moving(c: &Clip, b: &Binding, inst: &Instance) -> Self {
        let mut schedule = Self::new(c, b);
        for (i, ticks) in &mut schedule.0 {
            let l = &c.layers[*i];
            if (!inst.layout.flight.is_empty() && inst.layout.shared & (1 << *i) == 0)
                || (inst.layout.formation_moves()
                    && inst
                        .group
                        .is_some_and(|g| b.score.groups[g].keys.len() != 1))
            {
                *ticks = l.sample_times(b.life, c.smart, true);
            }
            if c.smart {
                let span = l.span(b.life);
                let authored = inst.layout.group_ticks(b, inst.start, *i);
                for &t in &authored {
                    if !span.contains(&t) || ticks.contains(&t) || l.pose(t).reveal == 0. {
                        continue;
                    }
                    // Move a nearby sample to the key rather than doubling up.
                    if let Some(slot) = ticks
                        .iter_mut()
                        .filter(|s| {
                            **s != span.start
                                && **s != span.end - 1
                                && s.abs_diff(t) * 2 <= l.interval
                                && !authored.contains(s)
                                && !l.keys.iter().any(|k| k.tick == **s)
                        })
                        .min_by_key(|s| s.abs_diff(t))
                    {
                        *slot = t;
                    } else {
                        ticks.push(t);
                    }
                }
                ticks.sort_unstable();
            }
        }
        schedule
    }
    pub(super) fn new(c: &Clip, b: &Binding) -> Self {
        let mut rows = c
            .layers
            .iter()
            .enumerate()
            .filter(|(_, l)| l.enabled)
            .map(|(i, _)| (i, b.clip_schedule(i)))
            .collect::<Vec<_>>();
        rows.sort_by_key(|(i, _)| std::cmp::Reverse(c.layers[*i].priority));
        Self(rows)
    }
}
pub(super) struct Plan<'a> {
    pub e: &'a Effect,
    pub p: &'a Program,
    pub tr: &'a Track,
    pub b: &'a Binding,
    pub clip: &'a Clip,
    pub layer: usize,
    pub shade: (Vec3, f64),
}
impl Plan<'_> {
    pub(super) fn reserve(
        &self,
        schedule: &Schedule,
        inst: &mut Instance,
        budget: &mut Capacity,
        dest: &mut joint::Destination<'_>,
        work: &mut usize,
    ) -> Result<usize> {
        let b = self.b;
        let h = &self.tr.events[inst.event];
        let (shade, grain) = self.shade;
        let mut first = u32::MAX;
        inst.layers
            .resize_with(self.clip.layers.len(), LayerStats::default);
        let mut requested = 0;
        for (i, ticks) in &schedule.0 {
            let l = &self.clip.layers[*i];
            let attach = l.attach.unwrap_or(b.attach);
            if attach == Attach::Surface && h.surface.is_none() {
                continue;
            }
            *work += ticks.len() + l.keys.len();
            ensure!(
                *work <= 1_000_000,
                "动画片段采样与关键帧检查超过百万，请减少事件或缩短片段"
            );
            let group_keys = inst.layout.group_ticks(b, inst.start, *i);
            for &age in ticks {
                let k = l.pose(age);
                let count = l.point_count(&k);
                let width = (count as f64 * k.reveal).ceil() as usize;
                if width == 0 {
                    continue;
                }
                let tick = inst.start + age;
                if tick >= self.e.duration {
                    inst.clipped += width;
                    continue;
                }
                if inst.layout.hidden(*i) {
                    inst.shared += width;
                    continue;
                }
                inst.layers[*i].requested += width;
                requested += width;
                let t = tick as usize;
                let n = if b.score.smart {
                    width
                } else {
                    budget.free[t].min(width)
                };
                if n == 0 {
                    continue;
                }
                if !b.score.smart {
                    budget.free[t] -= n;
                }
                budget.candidates += n;
                ensure!(
                    budget.candidates <= 1_000_000,
                    "事件图案与物理候选合计超过百万"
                );
                inst.emitted += n;
                inst.layers[*i].emitted += n;
                inst.layers[*i].ticks.push(age);
                let pose = compose(
                    b.pose_at(
                        self.e,
                        self.p,
                        self.tr,
                        inst,
                        tick,
                        (attach, inst.layout.shared & (1 << *i) != 0),
                    ),
                    &k,
                    inst,
                    *i,
                    age,
                );
                if tick < first {
                    first = tick;
                    inst.position = pose.center;
                }
                let fade = 1. + (b.fade - 1.) * age as f64 / b.life.saturating_sub(1).max(1) as f64;
                let rgb = std::array::from_fn(|j| {
                    let tint = blend(
                        b.color[j] * k.color[j],
                        shade[j],
                        l.inherit_color.unwrap_or(b.inherit_color),
                    );
                    (tint * fade * k.light).clamp(0., 1.)
                });
                let mut dust = paint::grain(
                    rgb,
                    blend(
                        b.size * k.size,
                        grain,
                        l.inherit_size.unwrap_or(b.inherit_size),
                    ),
                );
                if let Some(ink) = &b.ink {
                    ink.apply(&mut dust);
                }
                for (v, a) in dust.color.iter_mut().zip(inst.layout.transform.tint) {
                    *v *= a
                }
                for j in 0..n {
                    let point = if self.clip.smart && width == count {
                        l.mark(&k, j, n)
                    } else {
                        l.mark(&k, j * width / n, count)
                    };
                    let dot = Dot {
                        layer: self.layer,
                        index: inst.base | ((*i as u32) << 5) | j as u32,
                        position: pose.point(point),
                        dust,
                    };
                    dest.push(
                        t,
                        paint::Candidate {
                            priority: 4,
                            body: None,
                            surface: None,
                            dot,
                        },
                        l,
                        l.keys.iter().any(|key| key.tick == age) || group_keys.contains(&age),
                        n,
                    );
                }
            }
            if inst.layout.hidden(*i) {
                continue;
            }
            inst.layers[*i].check_keys(l, b, &inst.layout, inst.start, *i);
        }
        inst.end = inst.end.min(self.e.duration - 1).max(inst.start);
        inst.tier = if inst.emitted < requested {
            if inst.emitted > 0 {
                Tier::Outline
            } else {
                Tier::Skipped
            }
        } else if inst.clipped > 0 {
            Tier::Clipped
        } else if requested == 0 {
            Tier::Empty
        } else {
            Tier::Full
        };
        Ok(requested - inst.emitted)
    }
}
