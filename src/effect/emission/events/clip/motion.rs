//! Attached Pattern instances are baked from the same paid traces as the parent.
//! The playback clock and transport frame are independent of sampling quality.
use super::*;
use crate::effect::physics;

#[derive(Deserialize, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Attach {
    World,
    Velocity,
    #[default]
    Position,
    Heading,
    Center,
}
#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
enum Layout {
    #[default]
    Line,
    Ring,
    Arc,
    Helix,
}
#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "snake_case")]
enum Order {
    #[default]
    Forward,
    Reverse,
    Outward,
    Together,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Input {
    Speed,
    Age,
    Index,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Target {
    Scale,
    Rate,
    Tint,
    Spread,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    input: Input,
    target: Target,
    curve: Vec3,
}
fn one() -> f64 {
    1.
}
fn white() -> Vec3 {
    [1.; 3]
}
fn single() -> usize {
    1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    id: usize,
    #[serde(default)]
    offset: Vec3,
    #[serde(default)]
    rotation: Vec3,
    #[serde(default = "one")]
    scale: f64,
    #[serde(default = "white")]
    color: Vec3,
    #[serde(default = "one")]
    rate: f64,
    #[serde(default)]
    phase: f64,
    #[serde(default)]
    delay: u32,
    #[serde(default)]
    duration: Option<u32>,
    #[serde(default)]
    priority: bool,
    #[serde(default)]
    hidden: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::effect::emission::events) struct Motion {
    #[serde(default)]
    attach: Attach,
    physics: Option<physics::Program>,
    #[serde(default)]
    release: u32,
    #[serde(default = "one")]
    coast: f64,
    #[serde(default = "single")]
    copies: usize,
    #[serde(default)]
    layout: Layout,
    #[serde(default = "one")]
    spacing: f64,
    #[serde(default)]
    order: Order,
    #[serde(default)]
    stagger: u32,
    #[serde(default)]
    phase: f64,
    #[serde(default)]
    phase_step: f64,
    #[serde(default = "one")]
    rate: f64,
    #[serde(default)]
    repeat: bool,
    #[serde(default = "white")]
    color: Vec3,
    #[serde(default)]
    seed: u32,
    #[serde(default)]
    min_gap: f64,
    #[serde(default)]
    keep_shape: bool,
    #[serde(default)]
    local_layout: bool,
    #[serde(default)]
    maps: Vec<Mapping>,
    #[serde(default)]
    edits: Vec<Edit>,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub position: Vec3,
    pub direction: Vec3,
    pub side: Vec3,
    pub attached: bool,
    light: f64,
    spin: Vec3,
    pub source_tick: u32,
    frame: usize,
    scale: f64,
    tint: f64,
}
#[derive(Debug)]
pub struct Instance {
    pub id: usize,
    pub start: u32,
    pub poses: Vec<Pose>,
    pub quality: Outcome,
    pub priority: bool,
    rotation: Vec3,
    color: Vec3,
}
impl Instance {
    pub fn pose(&self, t: u32) -> &Pose {
        &self.poses[(t.saturating_sub(self.start) as usize).min(self.poses.len() - 1)]
    }
    pub fn active(&self, t: u32) -> bool {
        t >= self.start && t - self.start < self.poses.len() as u32
    }
    pub(in crate::effect::emission::events) fn emit(
        &self,
        c: &Clip,
        r: &Rule,
        plan: &mut Plan,
        b: &Batch,
        origin: usize,
    ) -> Result<(Origin, u32)> {
        let o = b.anchors[origin];
        let mut end = Origin {
            seed: seed(&o, b.rule, self.id),
            ..o
        };
        let xyz = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        let local = xyz.map(|mut v| {
            for (axis, deg) in xyz.into_iter().zip(self.rotation) {
                v = rotate(v, axis, deg.to_radians());
            }
            v
        });
        for (age, p) in self.poses.iter().enumerate() {
            let t = self.start + age as u32;
            let f = &c.frames[p.frame];
            let axes = [p.side, p.direction, cross(p.side, p.direction)];
            let basis = local.map(|u| {
                transform(
                    axes,
                    if p.spin == [0.; 3] {
                        u
                    } else {
                        crate::effect::LayerMap::rotation(p.spin).vector(u)
                    },
                )
            });
            let indices = f.select(self.quality);
            for ray in 0..f.len(self.quality) {
                let ix = indices.map_or(ray, |v| v[ray]);
                let d = f.points[ix];
                let position = plus(p.position, scale(transform(basis, d.at), p.scale));
                ensure!(valid_vec(position), "附着实例超出坐标上限");
                let mut dust = d.dust;
                dust.color = lerp(dust.color, o.color, p.tint);
                for (v, k) in dust.color.iter_mut().zip(self.color) {
                    *v = (*v * k * p.light).clamp(0., 1.);
                }
                plan.frames.entry(t).or_default().push(Sample {
                    batch: plan.batches.len(),
                    origin,
                    ray: ix,
                    position,
                    dust,
                    protected: d.keep || self.priority,
                    mark: Some(d.mark),
                });
            }
            end.velocity = if age == 0 {
                scale(o.velocity, r.inherit)
            } else {
                minus(p.position, end.position)
            };
            end.position = p.position;
        }
        Ok((end, self.start + self.poses.len() as u32 - 1))
    }
}
fn transform(axes: [Vec3; 3], v: Vec3) -> Vec3 {
    plus(
        plus(scale(axes[0], v[0]), scale(axes[1], v[1])),
        scale(axes[2], v[2]),
    )
}

// Minimal twist: transport the previous side vector instead of rebuilding it
// from a fixed up axis. At a U-turn keep that side as the rotation axis.
fn transport(side: Vec3, before: Vec3, after: Vec3) -> Vec3 {
    let n = cross(before, after);
    let v = if dot(n, n) < 1e-14 {
        side
    } else {
        rotate(
            side,
            unit(n, side),
            libm::atan2(dot(n, n).sqrt(), dot(before, after)),
        )
    };
    unit(minus(v, scale(after, dot(v, after))), basis(after).0)
}
pub(super) struct Track {
    center: Vec3,
    start: Vec3,
    velocity: Vec3,
    positions: Vec<Vec3>,
}
pub(in crate::effect::emission::events) struct Context<'a> {
    pub effect: &'a Effect,
    pub e: &'a EmitterIR,
    pub rule: &'a Rule,
    pub rule_index: usize,
    pub tick: u32,
    pub start: u32,
    pub origins: &'a [Origin],
    pub room: &'a [(usize, usize)],
    pub slots: usize,
    pub work: &'a mut usize,
}
pub(in crate::effect::emission::events) struct Allocation {
    pub requested: usize,
    pub anchors: Vec<Origin>,
    pub instances: Vec<Instance>,
    pub rates: Vec<usize>,
    pub outcome: Outcome,
    pub short: Option<u32>,
}
impl Context<'_> {
    fn charge(&mut self, steps: usize) -> Result<()> {
        *self.work += steps;
        ensure!(
            *self.work <= 1_000_000,
            "动态实例候选轨迹超过一百万刻，请减少副本、父粒子或播放时长"
        );
        Ok(())
    }
    fn track(&mut self, group: &[Origin], len: usize) -> Result<Track> {
        let o = mean(group);
        let mut track = Track {
            center: o.position,
            start: o.position,
            velocity: o.velocity,
            positions: vec![],
        };
        if self.rule.on == Trigger::ChildEnd {
            return Ok(track);
        }
        let e = self.e;
        let stream = e.stream.as_ref().unwrap();
        let traces = group
            .iter()
            .map(|p| {
                self.effect
                    .cached_traces(e, stream, p.birth)
                    .and_then(|v| v.get(p.ordinal))
            })
            .collect::<Vec<_>>();
        for age in 0..len {
            let t = self.start + age as u32;
            self.charge(group.len())?;
            let mut center = [0.; 3];
            for (k, (p, tr)) in group.iter().zip(&traces).enumerate() {
                let Some(pos) = (if t == self.tick {
                    Some(p.position)
                } else {
                    tr.and_then(|v| v.path.get((t - p.birth) as usize).copied())
                        .or_else(|| e.relay.replacement(t, p.birth, p.ordinal))
                }) else {
                    return Ok(track);
                };
                center = lerp(center, pos, 1. / (k + 1) as f64);
            }
            track.positions.push(center);
        }
        if self.start > self.tick && !track.positions.is_empty() {
            let t = self.start - 1;
            let mut center = [0.; 3];
            for (k, (p, tr)) in group.iter().zip(&traces).enumerate() {
                let Some(pos) = tr
                    .and_then(|v| v.path.get((t - p.birth) as usize).copied())
                    .or_else(|| e.relay.replacement(t, p.birth, p.ordinal))
                else {
                    return Ok(track);
                };
                center = lerp(center, pos, 1. / (k + 1) as f64);
            }
            track.start = center;
        }
        Ok(track)
    }
}

impl Motion {
    pub(super) fn validate(&self) -> Result<()> {
        if let Some(p) = &self.physics {
            p.validate(0)?;
        }
        let rgb = |v: Vec3| v.iter().all(|n| (0.0..=1.).contains(n));
        ensure!(
            (1..=128).contains(&self.copies)
                && self.release <= 80
                && self.stagger <= 80
                && (0.0..=1000.).contains(&self.spacing)
                && (self.min_gap == 0. || (0.001..=1000.).contains(&self.min_gap))
                && self.coast.abs() <= 4.
                && self.phase.abs() <= 32.
                && self.phase_step.abs() <= 32.
                && (0.01..=32.).contains(&self.rate)
                && rgb(self.color)
                && self.edits.len() <= 512
                && self.maps.len() <= 4,
            "实例编排参数越界"
        );
        let mut ids = BTreeSet::new();
        for a in &self.edits {
            ensure!(
                a.id < 16384
                    && ids.insert(a.id)
                    && valid_vec(a.offset)
                    && valid_vec(a.rotation)
                    && (0.001..=1000.).contains(&a.scale)
                    && rgb(a.color)
                    && (0.01..=32.).contains(&a.rate)
                    && a.phase.abs() <= 32.
                    && a.delay <= 240
                    && a.duration.is_none_or(|v| (1..=80).contains(&v)),
                "实例编号重复或局部参数无效"
            );
        }
        let mut targets = BTreeSet::new();
        for m in &self.maps {
            ensure!(
                targets.insert(m.target as u8) && m.curve.iter().all(|v| (0.0..=8.).contains(v)),
                "参数映射目标重复或曲线无效"
            );
        }
        Ok(())
    }
    fn distribution(&self, j: usize) -> Vec3 {
        if self.copies == 1 {
            return [0.; 3];
        }
        let u = j as f64 / (self.copies - 1) as f64;
        match self.layout {
            Layout::Line => [j as f64 - (self.copies - 1) as f64 / 2., 0., 0.],
            Layout::Ring => {
                let (s, c) = libm::sincos(TAU * j as f64 / self.copies as f64);
                [c, 0., s]
            }
            Layout::Arc => {
                let (s, c) = libm::sincos((u - 0.5) * TAU / 2.);
                [s, c - 0.5, 0.]
            }
            Layout::Helix => {
                let (s, c) = libm::sincos(u * TAU * 2.);
                [c, 2. * u - 1., s]
            }
        }
    }
    fn lane(&self, i: usize, n: usize) -> u32 {
        (match self.order {
            Order::Forward => i,
            Order::Reverse => n - i - 1,
            Order::Outward => (2 * i).abs_diff(n - 1) / 2,
            Order::Together => 0,
        }) as u32
    }
}

struct Candidate<'a> {
    origin: Origin,
    id: usize,
    count: usize,
    delay: usize,
    edit: Option<&'a Edit>,
}
impl Motion {
    fn animate(
        &self,
        c: &Clip,
        ctx: &Context<'_>,
        tr: &Track,
        key: Candidate<'_>,
    ) -> Result<Instance> {
        let Candidate {
            origin: o,
            id,
            count,
            delay,
            edit,
        } = key;
        let r = ctx.rule;
        let duration = edit.and_then(|a| a.duration).unwrap_or(r.ticks);
        let mut rand = pattern::random(seed(&o, ctx.rule_index, id) ^ u64::from(self.seed));
        let magnitude = c.scale * edit.map_or(1., |a| a.scale) * (1. + (rand() - 0.5) * c.jitter);
        let mut rotation = plus(c.rotation, edit.map_or([0.; 3], |a| a.rotation));
        rotation[1] += (rand() - 0.5) * 360. * c.jitter;
        let offset = plus(c.offset, edit.map_or([0.; 3], |a| a.offset));
        let mut instance = Instance {
            id,
            start: ctx.start + delay as u32,
            rotation,
            quality: Outcome::Full,
            poses: Vec::with_capacity(duration as usize),
            priority: edit.is_some_and(|a| a.priority),
            color: std::array::from_fn(|k| self.color[k] * edit.map_or(1., |a| a.color[k])),
        };
        let mut phase = self.phase + self.phase_step * id as f64 + edit.map_or(0., |a| a.phase);
        let rate = self.rate * edit.map_or(1., |a| a.rate);
        let mut axis = [0., 1., 0.];
        let mut side = [1., 0., 0.];
        let mut velocity = tr.velocity;
        let origin_shift = if self.attach == Attach::Center {
            minus(o.position, tr.center)
        } else {
            [0.; 3]
        };
        let mut p = tr.start;
        // A delayed instance starts at the parent's current position. If the
        // parent dies during the delay, continue from the actual last paid step.
        if delay > 0
            && let Some(&last) = tr
                .positions
                .get(delay.min(tr.positions.len()).saturating_sub(1))
        {
            let n = delay.min(tr.positions.len());
            if n > 1 {
                velocity = minus(last, tr.positions[n - 2])
            }
            p = plus(last, scale(velocity, self.coast * (delay - n) as f64));
        }
        let mut solver = physics::Solver::default();
        let mut depart = None;
        for age in 0..duration {
            let t = delay + age as usize;
            let mut attached = false;
            match self.attach {
                Attach::World => {
                    p = o.position;
                    velocity = [0.; 3];
                }
                Attach::Velocity => {
                    velocity = scale(o.velocity, r.inherit);
                    p = plus(o.position, scale(velocity, age as f64));
                }
                _ => {
                    if let Some(&next) = tr
                        .positions
                        .get(t)
                        .filter(|_| self.release == 0 || age < self.release)
                    {
                        if t != 0 || ctx.start != ctx.tick {
                            velocity = minus(next, p);
                        }
                        p = next;
                        attached = true;
                    } else if t > 0 || ctx.rule.on != Trigger::ChildEnd {
                        p = plus(p, scale(velocity, self.coast));
                    }
                }
            }
            if self.attach == Attach::Heading || r.align {
                let dir = unit(
                    if self.attach == Attach::Heading {
                        velocity
                    } else {
                        o.velocity
                    },
                    axis,
                );
                side = transport(side, axis, dir);
                axis = dir;
            }
            let fraction = age as f64 / duration.saturating_sub(1).max(1) as f64;
            let mut size = magnitude;
            let mut spread = self.spacing;
            let mut step = rate;
            let mut tint = c.tint;
            for map in &self.maps {
                let u = match map.input {
                    Input::Age => fraction,
                    Input::Index => id as f64 / (count - 1).max(1) as f64,
                    Input::Speed => dot(velocity, velocity).sqrt().min(1.),
                };
                let k = usize::from(u > 0.5);
                let f = map.curve[k] + (map.curve[k + 1] - map.curve[k]) * (u * 2. - k as f64);
                match map.target {
                    Target::Scale => size *= f,
                    Target::Spread => spread *= f,
                    Target::Rate => step *= f,
                    Target::Tint => tint = f.min(1.),
                }
            }
            let idx = if self.repeat {
                (phase.rem_euclid(1.) * c.frames.len() as f64).floor() as usize % c.frames.len()
            } else {
                (phase.clamp(0., 1.) * (c.frames.len() - 1) as f64).round() as usize
            };
            phase += step
                / if self.repeat {
                    duration as f64
                } else {
                    duration.saturating_sub(1).max(1) as f64
                };
            let shift = scale(self.distribution(id % self.copies), spread);
            let position = plus(
                plus(p, origin_shift),
                plus(
                    offset,
                    if self.local_layout {
                        transform([side, axis, cross(side, axis)], shift)
                    } else {
                        shift
                    },
                ),
            );
            let mut light = 1.;
            let mut spin = [0.; 3];
            let mut position = position;
            if let Some(prog) = &self.physics
                && !attached
            {
                let b = *depart.get_or_insert(age);
                solver.step(
                    prog,
                    position,
                    physics::Step {
                        source: physics::Frame::at(p),
                        t: instance.start + age,
                        age: age - b,
                        life: duration - b,
                        shared: &[],
                    },
                );
                position = solver.center;
                size *= solver.size;
                light = solver.light;
                spin = solver.spin;
                if prog.align && dot(solver.reading.velocity, solver.reading.velocity) > 1e-12 {
                    let dir = unit(solver.reading.velocity, axis);
                    side = transport(side, axis, dir);
                    axis = dir;
                }
            }

            ensure!(valid_vec(position), "实例位置超限");
            let den = c.frames.len().saturating_sub(1).max(1) as u32;
            instance.poses.push(Pose {
                position,
                direction: axis,
                side,
                attached,
                light,
                spin,
                scale: size,
                tint,
                frame: idx,
                source_tick: c.from + ((c.to - c.from) * idx as u32 + den / 2) / den,
            });
        }
        Ok(instance)
    }
    pub(in crate::effect::emission::events) fn arrange(
        &self,
        c: &Clip,
        mut ctx: Context<'_>,
    ) -> Result<Allocation> {
        let groups = match c.gather {
            Gather::Each => ctx.origins.iter().map(|v| vec![*v]).collect(),
            Gather::Batch => vec![vec![ctx.origins[0]]],
            Gather::Center => vec![ctx.origins.to_vec()],
            Gather::Count => ctx
                .origins
                .chunks_exact(c.every)
                .map(|v| v.to_vec())
                .collect(),
            Gather::Nearby => nearby(ctx.origins, c.distance),
        };
        let requested = groups.len() * self.copies;
        let mut result = Allocation {
            requested,
            anchors: vec![],
            instances: vec![],
            rates: vec![],
            outcome: Outcome::Threshold,
            short: None,
        };
        ensure!(
            requested <= 16384,
            "单批实例超过 16384，请减少副本或合并触发点"
        );
        if requested == 0 {
            return Ok(result);
        }
        if ctx.slots == 0 {
            result.outcome = Outcome::Limit;
            return Ok(result);
        }
        let edits = self
            .edits
            .iter()
            .map(|a| (a.id, a))
            .collect::<BTreeMap<_, _>>();
        let mut candidates = Vec::new();
        let mut span = 0;
        for id in 0..requested {
            let edit = edits.get(&id).copied();
            if edit.is_some_and(|a| a.hidden) {
                continue;
            }
            let d = self.lane(id, requested) * self.stagger + edit.map_or(0, |a| a.delay);
            let len = edit.and_then(|a| a.duration).unwrap_or(ctx.rule.ticks);
            ensure!(d + len <= 320, "错峰后单批超过 320 刻，请减少间隔或副本");
            span = span.max(d + len);
            ctx.charge(len as usize * self.physics.as_ref().map_or(1, |p| p.cost(&[])))?;
        }
        let track = if self.attach == Attach::Center {
            Some(ctx.track(ctx.origins, span as usize)?)
        } else {
            None
        };
        for (g, members) in groups.iter().enumerate() {
            let o = mean(members);
            let own;
            let tr = if let Some(tr) = &track {
                tr
            } else {
                own = if matches!(self.attach, Attach::World | Attach::Velocity) {
                    Track {
                        center: o.position,
                        start: o.position,
                        velocity: o.velocity,
                        positions: vec![],
                    }
                } else {
                    ctx.track(members, span as usize)?
                };
                &own
            };
            for j in 0..self.copies {
                let id = g * self.copies + j;
                let edit = edits.get(&id).copied();
                if edit.is_some_and(|a| a.hidden) {
                    continue;
                }
                let delay = (self.lane(id, requested) * self.stagger + edit.map_or(0, |a| a.delay))
                    as usize;
                let unit = self.animate(
                    c,
                    &ctx,
                    tr,
                    Candidate {
                        origin: o,
                        id,
                        count: requested,
                        delay,
                        edit,
                    },
                )?;
                if unit
                    .poses
                    .iter()
                    .any(|p| !c.frames[p.frame].points.is_empty())
                {
                    candidates.push((o, unit));
                }
            }
        }
        if candidates.is_empty() {
            return Ok(result);
        }
        // Reserve whole lifetimes. First try a uniform tier, then reduce the
        // population in a nested spatial order without renumbering the survivors.
        let tiers = [Outcome::Full, Outcome::Reduced, Outcome::Outline];
        let mut totals = vec![0usize; span as usize];
        let start = ctx.start;
        let fail = |rates: &[usize]| {
            crate::effect::instances::first_short(rates.iter().copied(), |t| {
                ctx.room.get(t).map(|r| r.1)
            })
        };
        let mut chosen = Outcome::Full;
        let mut all = false;
        if candidates.len() <= ctx.slots && self.min_gap == 0. {
            for level in tiers {
                if self.keep_shape && level != Outcome::Full {
                    break;
                }
                totals.fill(0);
                for (_, u) in &candidates {
                    for (age, p) in u.poses.iter().enumerate() {
                        totals[(u.start - start) as usize + age] += c.frames[p.frame].len(level);
                    }
                }
                if let Some(t) = fail(&totals) {
                    result.short.get_or_insert(start + t as u32);
                } else {
                    chosen = level;
                    all = true;
                    break;
                }
            }
        }
        if all {
            for (o, mut u) in candidates {
                u.quality = chosen;
                result.anchors.push(o);
                result.instances.push(u);
            }
        } else {
            totals.fill(0);
            candidates.sort_by_key(|(_, u)| (!u.priority, u.id.reverse_bits()));
            let mut occupied = Grid::default();
            let mut kept = vec![];
            for (o, mut u) in candidates {
                if kept.len() == ctx.slots {
                    break;
                }
                let base = (u.start - start) as usize;
                for level in tiers {
                    if self.keep_shape && level != Outcome::Full {
                        break;
                    }
                    if let Some(t) = crate::effect::instances::first_short(
                        u.poses.iter().map(|p| c.frames[p.frame].len(level)),
                        |i| {
                            ctx.room
                                .get(base + i)
                                .map(|r| r.1.saturating_sub(totals[base + i]))
                        },
                    ) {
                        result.short.get_or_insert(u.start + t as u32);
                        continue;
                    }
                    if self.min_gap > 0. && !occupied.accept(&u, self.min_gap) {
                        break;
                    }
                    for (age, p) in u.poses.iter().enumerate() {
                        totals[base + age] += c.frames[p.frame].len(level);
                    }
                    u.quality = level;
                    if level == Outcome::Outline
                        || (chosen == Outcome::Full && level == Outcome::Reduced)
                    {
                        chosen = level;
                    }
                    kept.push((o, u));
                    break;
                }
            }
            kept.sort_by_key(|(_, u)| u.id);
            if kept.len() < requested && chosen == Outcome::Full {
                chosen = Outcome::Reduced
            }
            for (o, u) in kept {
                result.anchors.push(o);
                result.instances.push(u);
            }
        }
        if result.instances.is_empty() {
            result.outcome = if result.short.is_some_and(|t| t >= ctx.effect.duration) {
                Outcome::End
            } else {
                Outcome::Budget
            };
        } else {
            let length = result
                .instances
                .iter()
                .map(|u| (u.start - start) as usize + u.poses.len())
                .max()
                .unwrap();
            totals.truncate(length);
            result.rates = totals;
            result.outcome = chosen;
        }
        Ok(result)
    }
}

// Compare simultaneously visible pivots, including crossings after birth.
#[derive(Default)]
struct Grid(BTreeMap<(u32, i64, i64, i64), Vec<Vec3>>);
impl Grid {
    fn accept(&mut self, u: &Instance, d: f64) -> bool {
        let cell = |age: usize, p: Vec3| {
            let [x, y, z] = p.map(|v| (v / d).floor() as i64);
            (u.start + age as u32, x, y, z)
        };
        for (age, p) in u.poses.iter().enumerate() {
            let (t, x, y, z) = cell(age, p.position);
            for i in x - 1..=x + 1 {
                for j in y - 1..=y + 1 {
                    for k in z - 1..=z + 1 {
                        if let Some(group) = self.0.get(&(t, i, j, k)) {
                            for &other in group {
                                let delta = minus(p.position, other);
                                if dot(delta, delta) < d * d {
                                    return false;
                                }
                            }
                        }
                    }
                }
            }
        }
        for (age, p) in u.poses.iter().enumerate() {
            self.0
                .entry(cell(age, p.position))
                .or_default()
                .push(p.position);
        }
        true
    }
}
