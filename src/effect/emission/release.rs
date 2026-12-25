//! A surface stream samples the material, not the display point list. Resolve
//! triggers and reserve complete lifetimes before computing the load chart.
use super::*;
use crate::effect::{
    geometry::lerp,
    ink::{self, Flow, Kind, Uv},
    morph::{self, Surface},
    rig::Edge,
};
use anyhow::Context;

#[derive(Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
enum Origin {
    #[default]
    Face,
    Left,
    Right,
    Base,
    Tip,
    Paint,
    Route,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
enum Trigger {
    #[default]
    Steady,
    Light,
    Pass,
    Fade,
    End,
    Meet,
}
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Source {
    source: Origin,
    slot: usize,
    route: String,
    trigger: Trigger,
    partner: String,
    threshold: f64,
    pub(super) hold: u32,
    inherit: f64,
    budget: usize,
    flip: bool,
    density: Vec<ink::Mask>,
    marks: Vec<brush::Mark>,
    priority: u8,
    quota: usize,
    solo: bool,
    continuous: bool,
    own_color: bool,
}
impl Source {
    pub(super) fn validate(&self, e: &EmitterIR) -> Result<()> {
        let patch = e.geometry.surface.as_ref();
        ensure!(
            patch.is_some() || e.parent_surface.is_some(),
            "局部发射需要曲面"
        );
        brush::validate(&self.marks)?;
        ensure!(
            self.priority <= 3 && self.quota <= 16384,
            "优先级或独立配额越界"
        );
        ensure!(
            self.hold <= 80
                && (-4.0..=4.).contains(&self.inherit)
                && (0.0..=1.).contains(&self.threshold)
                && self.budget <= 16384,
            "附着、继承、触发阈值或预算无效"
        );
        ensure!(
            self.source != Origin::Paint
                || patch.is_none_or(|s| s
                    .settings
                    .paint
                    .get(self.slot)
                    .is_some_and(|l| l.span.is_none())),
            "发射色层已不存在，请重新选择"
        );
        ensure!(
            self.source != Origin::Route || super::super::valid_id(&self.route),
            "请选择跨面纹路"
        );
        ensure!(
            self.trigger == Trigger::Steady || matches!(self.source, Origin::Paint | Origin::Route),
            "流光触发需要色层或跨面纹路"
        );
        ensure!(
            self.trigger != Trigger::Meet
                || (self.source == Origin::Route
                    && self.route != self.partner
                    && super::super::valid_id(&self.partner)),
            "汇合需要另一条跨面纹路"
        );
        ensure!(
            self.density.len() <= 128
                && self.density.iter().all(|m| ink::valid_path(&m.path)
                    && !m.path.is_empty()
                    && (0.001..=2.).contains(&m.radius)
                    && [m.hardness, m.strength]
                        .iter()
                        .all(|x| (0.0..=1.).contains(x))),
            "发射密度笔迹无效"
        );
        Ok(())
    }
    fn edge(&self) -> Option<Edge> {
        match self.source {
            Origin::Left => Some(Edge::Left),
            Origin::Right => Some(Edge::Right),
            Origin::Base => Some(Edge::Base),
            Origin::Tip => Some(Edge::Tip),
            _ => None,
        }
    }
}

impl EmitterIR {
    pub(in crate::effect) fn check_parent(&self, slots: usize) -> Result<()> {
        if let Some(src) = self
            .stream
            .as_ref()
            .and_then(|s| s.settings.surface.as_ref())
        {
            ensure!(
                src.source != Origin::Paint || src.slot < slots,
                "来源曲面没有这个色层"
            );
        }
        Ok(())
    }
}
struct Probe {
    speed: f64,
    vector: Uv,
    owner: usize,
    uv: Uv,
    along: Uv,
    slot: Option<usize>,
    fraction: f64,
    weight: f64,
    density: f64,
    phase: f64,
    partner: Option<(usize, f64, f64)>,
}
#[derive(Clone, Copy)]
pub(super) struct Birth {
    point: usize,
    copy: u32,
    color: Vec3,
    sub: f64,
}
pub(super) struct Plan {
    probes: Vec<Probe>,
    priority: u8,
    reserved: Vec<usize>,
    steps: Vec<usize>,
    linked: bool,
    births: Vec<Vec<Birth>>,
    pub(super) held: Vec<Vec<Birth>>,
    requested: Vec<usize>,
}
fn surface(e: &EmitterIR) -> &Surface {
    e.geometry.surface.as_deref().unwrap()
}
fn delta(p: Uv, q: Uv) -> Uv {
    [p[0] - q[0], p[1] - q[1]]
}
fn signal(f: &Flow, t: f64, x: f64) -> f64 {
    let time = t * f.clock[0] + f.clock[1];
    let draw = f.draw.map_or(1., |[a, b]| {
        (((time - a as f64) / (b - a) as f64 * 1.1 - x) * 10.).clamp(0., 1.)
    });
    draw * f.intensity_time(time, x)
}
impl Probe {
    fn intensity(
        &self,
        emitters: &[EmitterIR],
        src: &Source,
        tick: u32,
        steps: usize,
    ) -> (f64, f64) {
        let e = &emitters[self.owner];
        if !e.schedule.hits(tick) && src.source == Origin::Route {
            return (0., 1.);
        }
        let layers = &surface(e).settings.paint;
        let Some(i) = self.slot else {
            return (self.weight, 1.);
        };
        let Some(flow) = &layers[i].flow else {
            return (self.weight, 1.);
        };
        if src.trigger == Trigger::Steady {
            return (self.weight, 1.);
        }
        let x = if src.trigger == Trigger::End {
            let end = if flow.reverse { 0. } else { 1. };
            if (self.phase - end).abs() > 0.015 {
                return (0., 1.);
            }
            end
        } else {
            self.phase
        };
        let gate = |t| {
            let level = signal(flow, t, x);
            if let Some((slot, pos, a)) = self.partner {
                level.min(signal(layers[slot].flow.as_ref().unwrap(), t, pos) * a)
            } else {
                level
            }
        };
        let on = |x: f64| x > 0. && x >= src.threshold;
        let mut prev = if tick == 0 {
            0.
        } else {
            gate((tick - 1) as f64)
        };
        let mut best = (0., 1.);
        for i in 1..=steps {
            let sub = i as f64 / steps as f64;
            let amount = gate(tick as f64 - 1. + sub);
            let gain = match src.trigger {
                Trigger::Light if on(amount) => amount,
                Trigger::Pass | Trigger::Meet if on(amount) && !on(prev) => amount,
                Trigger::End if on(amount) && !on(prev) => 1.,
                Trigger::Fade if !on(amount) && on(prev) => prev,
                _ => 0.,
            };
            if gain > best.0 {
                best = (gain, sub);
            }
            prev = amount;
        }
        (self.weight * best.0, best.1)
    }
}

impl Plan {
    fn build(es: &[EmitterIR], owner: usize, src: &Source, duration: u32) -> Result<Self> {
        let linked = es[owner].parent_surface.is_some();
        let master = if let Some(id) = &es[owner].parent_surface {
            es.iter()
                .position(|e| e.id == *id && e.geometry.surface.is_some())
                .context("来源曲面不可见")?
        } else {
            owner
        };
        let mut steps = vec![1usize; duration as usize];
        let mut sections = vec![];
        if src.source == Origin::Route {
            for (id, e) in es.iter().enumerate() {
                if let Some(s) = &e.geometry.surface {
                    for (slot, l) in s.settings.paint.iter().enumerate() {
                        if let Some(span) = &l.span
                            && span.route == src.route
                        {
                            sections.push((id, Some(slot), span.start, span.end));
                        }
                    }
                }
            }
            sections.sort_by(|a, b| a.2.total_cmp(&b.2));
            ensure!(!sections.is_empty(), "找不到可见的发射纹路 {}", src.route);
        } else {
            for (i, e) in es.iter().enumerate() {
                if i == master || (linked && es[master].linked.contains(&e.id)) {
                    sections.push((i, (src.source == Origin::Paint).then_some(src.slot), 0., 1.));
                }
            }
        }
        let mask = ink::Layer {
            masks: src.density.clone(),
            ..Default::default()
        };
        let mut probes = vec![];

        for (id, slot, start, end) in sections {
            let s = surface(&es[id]);
            let layers = &s.settings.paint;
            let layer = slot
                .map(|i| layers.get(i).context("来源色层不存在"))
                .transpose()?;
            let patch = es
                .iter()
                .find(|e| e.linked.contains(&es[id].id))
                .unwrap_or(&es[id]);
            if src.continuous {
                for (t, n) in steps.iter_mut().enumerate().skip(1) {
                    let t = t as u32;
                    for flow in layers
                        .iter()
                        .enumerate()
                        .filter(|(i, l)| {
                            Some(*i) == slot
                                || (src.trigger == Trigger::Meet
                                    && l.span.as_ref().is_some_and(|p| p.route == src.partner))
                        })
                        .filter_map(|(_, l)| l.flow.as_ref())
                    {
                        let phase = |t| flow.sample(flow.time(t)).phase * flow.cycles as f64;
                        let travel = (phase(t) - phase(t - 1)).abs();
                        *n = (*n).max((travel * 4. / flow.width).ceil() as usize).min(64);
                    }
                    let distance = s
                        .controls(t)
                        .iter()
                        .zip(s.controls(t - 1))
                        .map(|(a, b)| {
                            let d = minus(*a, b);
                            dot(d, d).sqrt()
                        })
                        .fold(0., f64::max);
                    *n = (*n).max((distance / 0.18).ceil().min(8.) as usize);
                }
            }
            if let Some(l) = layer {
                ensure!(
                    src.trigger == Trigger::Steady || l.flow.is_some(),
                    "选择的色层还没有流光动画"
                );
                if !l.visible {
                    continue;
                }
            }
            let edge = src.edge();
            let path = if let Some(e) = edge {
                Some(ink::arc(&s.settings.reference, &[e.uv(0.), e.uv(1.)])?)
            } else if let Some(l) = layer.filter(|l| l.kind == Kind::Line) {
                Some(ink::arc(&s.settings.reference, &l.path)?)
            } else {
                None
            };
            // Each seam belongs to one half-open interval on a global arc.
            let mut n = if path.is_some() { 512 } else { 1024 };
            if src.continuous {
                let mut width = brush::width(&src.marks);
                for m in &src.density {
                    width = width.min(m.radius)
                }
                if let Some(l) = layer {
                    width = width.min(l.radius);
                    if let Some(f) = &l.flow {
                        width = width.min(f.width)
                    }
                    for m in &l.masks {
                        width = width.min(m.radius)
                    }
                }
                n = if path.is_some() {
                    (8. / width).ceil().clamp(512., 4096.) as usize
                } else {
                    (2. / width.powi(2)).ceil().clamp(1024., 4096.) as usize
                };
            }
            let mut area = if path.is_none() {
                morph::coordinates(&s.settings.reference, n, morph::Layout::Area)?
            } else {
                vec![]
            };
            if src.continuous && path.is_none() {
                // A very small spot may lie between all samples. Include the
                // author's actual UVs without multiplying the release rate.
                area.extend(brush::anchors(&src.marks, &patch.id));
                if let Some(l) = layer
                    && l.kind == Kind::Brush
                    && l.radius < 0.025
                {
                    area.extend(l.path.iter().copied());
                }
                n = area.len();
            }
            for j in 0..n {
                let u = (j as f64 + 0.5) / n as f64;
                if !(start..end).contains(&u) {
                    continue;
                }
                let f = (u - start) / (end - start);
                let (uv, along) = if let Some(a) = &path {
                    (a.at(f), delta(a.at(f + 0.001), a.at(f - 0.001)))
                } else {
                    (*area.get(j).context("曲面面积采样数量不匹配")?, [0., 1.])
                };
                let (a, phase) = layer.map_or((1., u), |l| ink::Stack::signal(l, j, uv, f));
                let paint = brush::sample(&src.marks, &patch.id, uv, mask.mask_at(uv));
                let weight = a * paint.region;
                if weight <= 0. {
                    continue;
                }
                let mut partner = None;
                if src.trigger == Trigger::Meet {
                    for (k, l) in layers.iter().enumerate() {
                        if !l
                            .span
                            .as_ref()
                            .is_some_and(|span| span.route == src.partner)
                        {
                            continue;
                        }
                        ensure!(l.flow.is_some(), "汇合纹路还没有流光动画");

                        let (gap, v) = ink::nearest(uv, &l.path);
                        if gap <= l.radius.max(0.02) {
                            let (a, x) = ink::Stack::signal(l, j, uv, v);
                            if a > 0. {
                                partner = Some((k, x, a));
                                break;
                            }
                        }
                    }
                    if partner.is_none() {
                        continue;
                    }
                }
                probes.push(Probe {
                    owner: id,
                    uv,
                    along,
                    slot,
                    fraction: f,
                    weight,
                    density: paint.density,
                    speed: paint.speed,
                    vector: paint.vector,
                    phase,
                    partner,
                });
            }
        }
        ensure!(
            src.trigger != Trigger::Meet
                || es
                    .iter()
                    .any(|e| e.geometry.surface.as_ref().is_some_and(|s| s
                        .settings
                        .paint
                        .iter()
                        .any(|l| l.span.as_ref().is_some_and(|p| p.route == src.partner)
                            && l.flow.is_some()))),
            "请给第二条纹路设置流光并让两者相交"
        );
        Ok(Self {
            probes,
            linked,
            steps,
            priority: src.priority,
            reserved: vec![0; duration as usize],
            births: vec![vec![]; duration as usize],
            held: vec![vec![]; duration as usize],
            requested: vec![0; duration as usize],
        })
    }

    fn choose(
        &mut self,
        es: &[EmitterIR],
        index: usize,
        t: u32,
        loads: &mut [usize],
        cap: usize,
        remaining: &mut usize,
    ) -> Result<()> {
        let e = &es[index];
        let s = e.stream.as_ref().unwrap();
        let p = &s.settings;
        let src = p.surface.as_ref().unwrap();
        let release = t + src.hold;
        if release as usize >= loads.len() || !p.hits(&e.schedule, t) {
            return Ok(());
        }
        let rate =
            (p.rate.at(t) * e.sampling.reveal.at(t) * e.sampling.density.at(t)).round() as usize;
        if rate == 0 {
            return Ok(());
        }
        let mut cdf = Vec::with_capacity(self.probes.len());
        let mut times = Vec::with_capacity(self.probes.len());
        let steps = self.steps[t as usize];
        let mut total = 0.;
        let mut unpainted = 0.;
        for probe in &self.probes {
            let (mut power, sub) = probe.intensity(es, src, t, steps);
            if self.linked {
                let owner = &es[probe.owner];
                power *= if owner.schedule.hits(t) {
                    owner.sampling.reveal.at(t) * owner.sampling.density.at(t)
                } else {
                    0.
                };
            }
            times.push(sub);
            unpainted += power;
            total += power * probe.density;
            cdf.push(total);
        }
        if total <= 0. {
            return Ok(());
        }
        let offset = if p.reroll {
            pattern::random(s.birth_seed(t))()
        } else {
            0.5
        };
        // A density brush thins the actual birth rate as well as shifting the
        // distribution. Dither fractional births with a fixed, seekable seed.
        let rate = if total < unpainted {
            (rate as f64 * total / unpainted + pattern::random(s.birth_seed(t) ^ 0xa4521b3)())
                .floor() as usize
        } else {
            rate
        };
        let at = release as usize;
        self.requested[at] = rate;
        let mut accepted = 0;
        for k in 0..rate {
            let len = if p.mode == Mode::Native {
                0
            } else {
                s.traits(release, k).ticks as usize
            };
            let first = if len == 0 { at } else { t as usize };
            let last = (at + len.max(1)).min(loads.len());
            let extra = usize::from(p.mode == Mode::Hybrid);
            let full = |row: &[usize], limit| {
                row[at] + 1 + extra > limit || row[first..last].iter().any(|&n| n >= limit)
            };
            if full(loads, cap) || (src.quota > 0 && full(&self.reserved, src.quota)) {
                break;
            }
            ensure!(
                *remaining >= last - first + extra,
                "曲面发射超过一百万点，请缩短寿命或减少发射量"
            );
            *remaining -= last - first + extra;
            for n in &mut loads[first..last] {
                *n += 1;
            }
            loads[at] += extra;
            for n in &mut self.reserved[first..last] {
                *n += 1;
            }
            self.reserved[at] += extra;
            accepted += 1;
        }
        let first = if p.mode == Mode::Native {
            at
        } else {
            t as usize
        };
        for j in 0..accepted {
            let rank = if p.reroll {
                (j as f64 * 0.6180339887498949 + offset).fract()
            } else {
                (j as f64 + offset) / if src.continuous { accepted } else { rate } as f64
            };
            let point = cdf
                .partition_point(|v| *v <= rank * total)
                .min(cdf.len() - 1);
            let pr = &self.probes[point];
            let owner = &es[pr.owner];
            let settings = &surface(owner).settings;
            let base = owner.appearance.color.at(t);
            let base = settings.tip.map_or(base, |tip| lerp(base, tip, pr.uv[1]));
            let color = if src.own_color {
                e.appearance.color.at(t)
            } else {
                ink::Stack::sample_at(
                    &settings.paint,
                    point,
                    pr.uv,
                    pr.slot.map(|i| (i, pr.fraction)),
                    t,
                    base,
                )
            };
            let copy = (j as u32 + (offset * owner.placement.copies() as f64) as u32)
                % owner.placement.copies();
            let sub = if src.hold == 0 && steps > 1 && src.trigger == Trigger::Steady {
                ((j % steps) as f64 + 1.) / steps as f64
            } else if src.hold == 0 {
                times[point]
            } else {
                1.
            };
            let b = Birth {
                point,
                copy,
                color,
                sub,
            };
            self.births[at].push(b);
            for row in &mut self.held[first..at] {
                row.push(b);
            }
        }
        Ok(())
    }
}

pub(in crate::effect) fn plan_surfaces(
    es: &mut [EmitterIR],
    fields: &[Field],
    duration: u32,
    remaining: &mut usize,
) -> Result<()> {
    let solo = es.iter().any(|e| {
        e.stream
            .as_ref()
            .and_then(|s| s.settings.surface.as_ref())
            .is_some_and(|s| s.solo)
    });
    let mut plans = vec![];
    let mut cap = usize::MAX;
    let mut work = 0u64;
    for id in 0..es.len() {
        let e = &es[id];
        if let Some(src) = e.stream.as_ref().and_then(|s| s.settings.surface.as_ref()) {
            if solo && !src.solo {
                es[id].stream = None;
                continue;
            }
            let plan = Plan::build(es, id, src, duration)?;
            work += plan.steps.iter().sum::<usize>() as u64 * plan.probes.len() as u64;
            ensure!(
                work <= 100_000_000,
                "局部发射范围过大，请缩短时间轴或减少发射源"
            );
            if src.budget > 0 {
                cap = cap.min(src.budget);
            }
            plans.push((id, plan));
        }
    }
    if plans.is_empty() {
        return Ok(());
    }
    let mut loads = vec![0usize; duration as usize];
    for e in es.iter() {
        e.each_tick(duration, |t| e.runs(t, |n, _| loads[t as usize] += n));
    }
    plans.sort_by_key(|(_, p)| std::cmp::Reverse(p.priority));
    let mut space = *remaining;
    for t in 0..duration {
        for (id, plan) in &mut plans {
            plan.choose(es, *id, t, &mut loads, cap, &mut space)?;
        }
        for group in plans.chunk_by_mut(|a, b| a.1.priority == b.1.priority) {
            group.rotate_left(1);
        }
    }
    for (i, plan) in plans {
        let e = &mut es[i];
        let s = e.stream.as_mut().unwrap();
        for (j, row) in plan.births.iter().enumerate() {
            s.prefix[j + 1] = s.prefix[j] + row.len() as u32;
        }
        s.plan = Some(plan);
        e.prepare_dynamics(fields, duration, remaining)?;
    }
    Ok(())
}

impl Effect {
    fn material(&self, p: &Probe, copy: u32, t: u32) -> (Vec3, LayerMap, LayerMap) {
        let e = &self.emitters[p.owner];
        let (map, orient) =
            crate::effect::kinematics::world(e, &self.parents, &self.offsets, copy, t);
        let seed =
            p.uv[0].to_bits().rotate_left(21) ^ p.uv[1].to_bits() ^ surface(e).settings.seed as u64;
        let q = surface(e).material(t, p.uv, seed);
        (map.point(q), map, orient)
    }
    fn release_basis(
        &self,
        s: &Stream,
        pr: &Probe,
        copy: u32,
        t: u32,
    ) -> (Vec3, Vec3, LayerMap, LayerMap) {
        let (pos, map, rotation) = self.material(pr, copy, t);
        let p = &s.settings;
        let src = p.surface.as_ref().unwrap();
        let axis = unit(rotation.vector(p.axis), [0., 1., 0.]);
        let net = surface(&self.emitters[pr.owner]).controls(t);
        let [u, v] = pr.uv;
        let derivative = |i: usize| {
            let mut a = pr.uv;
            let mut b = pr.uv;
            a[i] = (a[i] - 0.001).max(0.);
            b[i] = (b[i] + 0.001).min(1.);
            map.vector(minus(morph::patch(&net, b), morph::patch(&net, a)))
        };
        let x = derivative(0);
        let y = derivative(1);
        let radial = minus(pos, map.point([0.; 3]));
        let dir = match p.direction {
            Direction::Axis => axis,
            Direction::Normal => cross(x, y),
            Direction::Stroke => plus(scale(x, pr.along[0]), scale(y, pr.along[1])),
            Direction::Edge => match src.edge() {
                Some(Edge::Base) => scale(y, -1.),
                Some(Edge::Tip) => y,
                Some(Edge::Left) => scale(x, -1.),
                Some(Edge::Right) => x,
                None => plus(scale(x, u - 0.5), scale(y, v - 0.5)),
            },
            Direction::Outward => radial,
            Direction::Inward => scale(radial, -1.),
            Direction::Tangent => cross(axis, radial),
        };
        (
            pos,
            {
                let base = unit(dir, axis);
                let [a, b] = pr.vector;
                let painted = unit(plus(scale(x, a), scale(y, b)), base);
                scale(
                    unit(lerp(base, painted, libm::hypot(a, b)), base),
                    if src.flip { -1. } else { 1. },
                )
            },
            map,
            rotation,
        )
    }
    pub(super) fn held_origin(&self, s: &Stream, t: u32, k: usize, birth: u32) -> Option<Vec3> {
        let plan = s.plan.as_ref()?;
        let b = plan.births[t as usize][k];
        (birth < t).then(|| self.material(&plan.probes[b.point], b.copy, birth).0)
    }
    pub(super) fn detached(&self, s: &Stream, plan: &Plan, t: u32, k: usize) -> Shot {
        let b = plan.births[t as usize][k];
        let pr = &plan.probes[b.point];
        let p = &s.settings;
        let (pos, dir, map, rotation) = self.release_basis(s, pr, b.copy, t);
        let mut random = pattern::random(s.shot_seed(t, k));
        let local_axis = unit(p.axis, [0., 1., 0.]);
        let pos = if b.sub < 1. && t > 0 {
            lerp(self.material(pr, b.copy, t - 1).0, pos, b.sub)
        } else {
            pos
        };
        let origin = plus(pos, map.vector(p.jitter(local_axis, &mut random)));
        let y = 1. - random() * (1. - libm::cos(p.cone_deg.at(t).to_radians()));
        let side = azimuth(dir, TAU * random());
        let speed = pr.speed * p.speed.at(t) * (1. + (2. * random() - 1.) * p.variation);
        let mut velocity = scale(
            plus(scale(dir, y), scale(side, (1. - y * y).max(0.).sqrt())),
            speed,
        );
        let inherit = p.surface.as_ref().unwrap().inherit;
        if inherit != 0. && t > 0 {
            // Difference the SAME material coordinate, never two successive beam centres.
            let prev = self.material(pr, b.copy, t - 1).0;
            velocity = plus(
                velocity,
                scale(crate::effect::kinematics::delta(pos, prev), inherit / b.sub),
            );
        }
        Shot {
            traits: s.traits(t, k),
            origin,
            center: map.point([0.; 3]),
            velocity,
            axis: rotation.vector(local_axis),
            index: crate::effect::RELEASE_INDEX | b.point as u32,
            color: Some(b.color),
        }
    }
    pub(super) fn attached<'a>(
        &'a self,
        e: &'a EmitterIR,
        plan: &Plan,
        t: u32,
        sites: &mut Vec<Site<'a>>,
        limit: usize,
    ) -> Result<()> {
        let row = &plan.held[t as usize];
        ensure!(sites.len() + row.len() <= limit, "附着粒子超出单刻预算");
        for b in row {
            let pos = self.material(&plan.probes[b.point], b.copy, t).0;
            ensure!(
                pos.into_iter().all(|v| v.abs() <= 30_000_000.),
                "附着坐标越界"
            );
            sites.push(Site {
                emitter: &e.id,
                index: crate::effect::RELEASE_INDEX | b.point as u32,
                position: minus(pos, self.offset(t)),
                dust: ParticleIR {
                    color: b.color,
                    ..e.output_at(t, false)
                },
            });
        }
        Ok(())
    }
    /// Requested births, releases and attached samples at the selected tick.
    pub fn surface_load(&self, id: &str, t: u32) -> Option<(usize, usize, usize)> {
        let s = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?
            .stream
            .as_ref()?;
        let plan = s.plan.as_ref()?;
        Some((
            plan.requested[t as usize],
            s.amount(t),
            plan.held[t as usize].len(),
        ))
    }
    /// Requested and accepted releases, then peak reserved output per tick.
    pub fn release_totals(&self, id: &str) -> Option<(usize, usize, usize)> {
        let p = self
            .emitters
            .iter()
            .find(|e| e.id == id)?
            .stream
            .as_ref()?
            .plan
            .as_ref()?;
        Some((
            p.requested.iter().sum(),
            p.births.iter().map(Vec::len).sum(),
            p.reserved.iter().max().copied().unwrap_or(0),
        ))
    }
    pub fn surface_handle(&self, id: &str, t: u32) -> Option<(Vec3, Vec3)> {
        self.surface_basis(id, t).map(|(pos, dir, ..)| (pos, dir))
    }
    pub(super) fn surface_basis(
        &self,
        id: &str,
        t: u32,
    ) -> Option<(Vec3, Vec3, LayerMap, LayerMap)> {
        let s = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?
            .stream
            .as_ref()?;
        let plan = s.plan.as_ref()?;
        let b = plan.births[t as usize]
            .first()
            .or_else(|| plan.held[t as usize].first())?;
        Some(self.release_basis(s, &plan.probes[b.point], b.copy, t))
    }
}
