//! One level of visual instances, scheduled only after all trajectories are final.
//! The editor uses the same moving frame as the exporter, including sub-tick hits.
use super::super::{
    CHILD_INDEX, Dot,
    geometry::{basis, unit},
    surface::Motion,
};
use super::*;
use crate::{
    effect::{
        kinematics::{delta, norm},
        skeleton::plume::{Motif, Pattern},
    },
    style::Ink,
};
use std::collections::HashMap;
use std::f64::consts::TAU;

mod clip;
mod guidance;
mod joint;
mod score;
mod spatial;
pub use clip::{Clip, ClipLayer, CurveEase, LayerStats, PoseKey};
pub use guidance::{
    Avoidance, Detour, Encounter, Guidance, GuidanceReport, GuideHeading, GuideTrack, TravelMode,
};
use score::Layout;
pub use score::{Accent, EventGroup, GroupMotion, InstanceEdit, Score, cluster};
pub use spatial::{Facing, SpatialFrame, SpatialKey, SpatialShape, SpatialSuggestion};
choices!(Attach, World, Surface, Particle);
choices!(Direction, Normal, Velocity, Up);
choices!(Glyph, Ring, Lotus, Thread, Star, Draw, Pattern);
choices!(
    Tier, Full, Outline, Flash, Skipped, Merged, Cooldown, Limited, Clipped, Empty
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Binding {
    pub enabled: bool,
    pub event: Event,
    pub surface: String,
    pub attach: Attach,
    pub direction: Direction,
    pub shape: Glyph,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Vec3>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<Pattern>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<Clip>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ink: Option<Ink>,
    pub color: Vec3,
    pub offset: Vec3,
    pub angle: f64,
    pub spin: f64,
    pub scale: f64,
    pub grow: f64,
    pub size: f64,
    pub fade: f64,
    pub inherit_color: f64,
    pub inherit_size: f64,
    pub speed_gain: f64,
    pub inherit_velocity: f64,
    pub merge: f64,
    pub life: u32,
    pub delay: u32,
    pub interval: u32,
    pub count: u32,
    pub cooldown: u32,
    pub max_active: u32,
    pub replace: bool,
    #[serde(skip_serializing_if = "Score::is_default")]
    pub score: Score,
}
impl Default for Binding {
    fn default() -> Self {
        Self {
            enabled: true,
            event: Event::Contact,
            surface: String::new(),
            attach: Attach::World,
            direction: Direction::Normal,
            shape: Glyph::Ring,
            points: vec![],
            pattern: None,
            clip: None,
            ink: None,
            color: [1.; 3],
            offset: [0.; 3],
            angle: 0.,
            spin: 0.,
            scale: 1.,
            grow: 1.,
            size: 0.4,
            fade: 0.2,
            inherit_color: 0.,
            inherit_size: 0.,
            speed_gain: 0.,
            inherit_velocity: 0.,
            merge: 0.,
            life: 10,
            delay: 0,
            interval: 1,
            count: 8,
            cooldown: 0,
            max_active: 16,
            replace: true,
            score: Score::default(),
        }
    }
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Instance {
    pub key: String,
    pub group: Option<usize>,
    pub saved: usize,
    pub contested: usize,
    pub shared: usize,
    #[serde(skip)]
    layout: Layout,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<LayerStats>,
    #[serde(skip)]
    base: u32,
    pub track: usize,
    pub event: usize,
    pub binding: usize,
    pub start: u32,
    pub end: u32,
    pub tier: Tier,
    pub emitted: usize,
    pub clipped: usize,
    pub position: Vec3,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventPose {
    pub origin: Vec3,
    pub offset_scale: f64,
    pub center: Vec3,
    pub u: Vec3,
    pub n: Vec3,
    pub v: Vec3,
    pub scale: f64,
    pub angle: f64,
}
impl Binding {
    pub(super) fn matches(&self, p: &Program, h: &Record) -> bool {
        self.enabled
            && self.event == h.event
            && (self.attach != Attach::Surface
                || h.surface.is_some()
                || self.clip.as_ref().is_some_and(|c| {
                    c.layers
                        .iter()
                        .any(|l| l.enabled && l.attach.unwrap_or(self.attach) != Attach::Surface)
                }))
            && (self.surface.is_empty()
                || h.surface.is_some_and(|i| p.surfaces[i].id == self.surface))
    }
    fn capture(&self, e: &Effect, p: &Program) -> Result<Option<Motif>> {
        ensure!(
            self.event != Event::Limit
                && (self.surface.is_empty() || p.surfaces.iter().any(|s| s.id == self.surface))
                && self.points.len() <= 32
                && self.points.iter().all(|&v| bounded(v, -16., 16.))
                && (self.shape != Glyph::Draw || !self.points.is_empty())
                && (self.shape == Glyph::Pattern) == self.pattern.is_some()
                && self.ink.as_ref().is_none_or(Ink::valid)
                && bounded(self.color, 0., 1.)
                && bounded(self.offset, -16., 16.)
                && (-360.0..=360.).contains(&self.angle)
                && (-180.0..=180.).contains(&self.spin)
                && (0.01..=16.).contains(&self.scale)
                && (0.0..=8.).contains(&self.grow)
                && (0.01..=4.).contains(&self.size)
                && (0.0..=2.).contains(&self.fade)
                && (0.0..=1.).contains(&self.inherit_color)
                && (0.0..=1.).contains(&self.inherit_size)
                && (0.0..=8.).contains(&self.speed_gain)
                && (0.0..=2.).contains(&self.inherit_velocity)
                && (0.0..=8.).contains(&self.merge)
                && (1..=256).contains(&self.life)
                && self.delay <= 256
                && (1..=64).contains(&self.interval)
                && (1..=32).contains(&self.count)
                && self.cooldown <= 256
                && (1..=128).contains(&self.max_active),
            "独立粒子事件图案的触发器、交互面、外观或预算参数无效"
        );
        self.score.validate()?;
        if let Some(c) = &self.clip {
            ensure!(self.pattern.is_none(), "动画片段不能同时嵌套外部图案");
            c.validate()?;
        }
        let Some(pattern) = &self.pattern else {
            return Ok(None);
        };
        let source = &pattern.source;
        ensure!(
            source["id"] != e.id
                && source["minecraft_version"] == e.version
                && source.get("contacts").is_none_or(|x| x.is_null()),
            "事件图案禁止自引用、跨版本或再次包含物理交互"
        );
        // Existing plume assets already enforce a single non-recursive level.
        let asset = crate::effect::skeleton::plume::Instance {
            pattern: Some(pattern.clone()),
            ..Default::default()
        };
        Ok(Some(asset.capture(self.count as usize)?))
    }
    fn pose_at(
        &self,
        e: &Effect,
        p: &Program,
        tr: &Track,
        inst: &Instance,
        tick: u32,
        channel: (Attach, bool),
    ) -> EventPose {
        let mut pose = self.unguided_pose(e, p, tr, inst, tick, channel);
        // Shared accents stay on the original event. Layer-specific
        // attachments inherit the same world correction as the group root.
        if !channel.1 && !inst.layout.flight.is_empty() {
            let age = (tick.saturating_sub(inst.start) as usize).min(inst.layout.flight.len() - 1);
            inst.layout.flight[age].apply(&mut pose, self, inst, age);
        }
        pose
    }
    fn unguided_pose(
        &self,
        e: &Effect,
        p: &Program,
        tr: &Track,
        inst: &Instance,
        tick: u32,
        (attach, shared): (Attach, bool),
    ) -> EventPose {
        let h = &tr.events[inst.event];
        let start = inst.start;
        let t = tick.clamp(start, start + self.life - 1);
        let age = (t - start) as f64;
        let n = unit(match self.direction {
            Direction::Normal => h.normal,
            Direction::Velocity => h.velocity,
            Direction::Up => [0., 1., 0.],
        });
        let (u, v) = basis(n);
        let mut axes = [u, n, v];
        let mut origin = h.position;
        let mut spatial = if shared {
            None
        } else {
            inst.layout.placement(self, e, p, h, t)
        };
        let mut ratio = 1.;
        match attach {
            Attach::Surface => {
                if let Some(i) = h.surface {
                    let s = &p.surfaces[i];
                    let at = Motion::new(s, e, h.tick).at(h.fraction);
                    let now = s.pose(e, t);
                    origin = now.point(at.local(origin));
                    ratio = now.scale / at.scale;
                    if let Some((xyz, _, _)) = &mut spatial {
                        *xyz = now.vector(mul(at.inverse_direction(*xyz), 1. / at.scale));
                    }
                    axes = axes.map(|a| now.direction(at.inverse_direction(a)));
                }
            }
            Attach::Particle => {
                if let Some(s) = tr.at(t).or_else(|| tr.samples.last()) {
                    origin = s.position;
                }
            }
            Attach::World => {}
        }
        origin = add(origin, mul(h.velocity, self.inherit_velocity * age));
        let [u, n, v] = axes;
        let mut center = origin;
        let mut angle = self.angle + self.spin * age + inst.layout.transform.angle;
        let mut size = inst.layout.transform.scale;
        let offset = if let Some((xyz, yaw, scale)) = spatial {
            center = add(center, xyz);
            angle += yaw;
            size *= scale;
            inst.layout.transform.offset
        } else {
            inst.layout.at(t - start)
        };
        for (axis, d) in axes.into_iter().zip(add(self.offset, offset)) {
            center = add(center, mul(axis, d * ratio));
        }
        let scale = self.scale
            * size
            * ratio
            * (1. + (self.grow - 1.) * age / self.life.saturating_sub(1).max(1) as f64)
            * (1. + norm(h.velocity) * self.speed_gain);
        EventPose {
            origin,
            offset_scale: ratio,
            center,
            u,
            n,
            v,
            scale,
            angle,
        }
    }
}
// Preserve authored endpoints exactly, including complete inheritance.
fn blend(a: f64, b: f64, t: f64) -> f64 {
    if t == 1. { b } else { a + (b - a) * t }
}
const INDEX: u32 = CHILD_INDEX | (1 << 23);
impl Effect {
    pub fn event_binding(&self, emitter: usize, binding: usize) -> Option<&Binding> {
        self.contacts
            .as_ref()?
            .program
            .simulation
            .as_ref()?
            .emitters
            .get(emitter)?
            .events
            .get(binding)
    }
    pub fn event_pose(
        &self,
        track: usize,
        event: usize,
        binding: usize,
        tick: u32,
    ) -> Option<EventPose> {
        let p = &self.contacts.as_ref()?.program;
        let tr = self.simulation_report()?.tracks.get(track)?;
        let h = tr.events.get(event)?;
        let b = p
            .simulation
            .as_ref()?
            .emitters
            .get(tr.emitter)?
            .events
            .get(binding)?;
        let inst = self.event_instance(track, event, binding)?;
        b.matches(p, h)
            .then(|| b.pose_at(self, p, tr, inst, tick, (b.attach, false)))
    }
    fn event_instance(&self, track: usize, event: usize, binding: usize) -> Option<&Instance> {
        self.simulation_report()?
            .instances
            .iter()
            .find(|i| i.track == track && i.event == event && i.binding == binding)
    }
    /// Reserved world positions before a separate scene-level LOD pass.
    pub fn event_points(&self, instance: usize, tick: u32) -> Vec<Vec3> {
        self.event_samples(instance, tick)
            .into_iter()
            .map(|s| s.0)
            .collect()
    }
    pub fn event_samples(&self, instance: usize, tick: u32) -> Vec<(Vec3, Vec3, f64)> {
        self.layer_samples(instance, None, tick)
    }
    pub fn clip_samples(&self, instance: usize, layer: usize, tick: u32) -> Vec<(Vec3, Vec3, f64)> {
        self.layer_samples(instance, Some(layer), tick)
    }
    fn layer_samples(
        &self,
        instance: usize,
        layer: Option<usize>,
        tick: u32,
    ) -> Vec<(Vec3, Vec3, f64)> {
        let Some(plan) = &self.contacts else {
            return vec![];
        };
        let Some(inst) = self
            .simulation_report()
            .and_then(|r| r.instances.get(instance))
        else {
            return vec![];
        };
        if !(inst.start..=inst.end).contains(&tick) || inst.emitted == 0 {
            return vec![];
        }
        if layer.is_some_and(|i| i >= inst.layers.len()) {
            return vec![];
        }
        let id = inst.base | ((layer.unwrap_or(0) as u32) << 5);
        let mask = if !inst.layers.is_empty() && layer.is_none() {
            !255
        } else {
            !31
        };
        let mut dots: Vec<_> = plan
            .rows
            .get(tick as usize)
            .into_iter()
            .flatten()
            .filter(|d| d.index & mask == id)
            .collect();
        // Paint breaks budget ties by a stable hash. Editors need the authored
        // order for handle-to-point correspondence, including overlapping clips.
        if !inst.layers.is_empty() {
            dots.sort_unstable_by_key(|d| d.index);
        }
        dots.into_iter()
            .map(|d| {
                (
                    add(d.position, self.offset(tick)),
                    d.dust.color,
                    d.dust.scale,
                )
            })
            .collect()
    }
}

impl Binding {
    fn width(&self, asset: Option<&Motif>, age: u32) -> usize {
        let k = self.count as usize;
        if let Some(m) = asset {
            m.frames[age as usize % m.frames.len()].len()
        } else if self.shape == Glyph::Draw {
            k.min(self.points.len())
        } else {
            k
        }
    }
    fn mark(
        &self,
        asset: Option<&Motif>,
        age: u32,
        index: usize,
        width: usize,
    ) -> (Vec3, Vec3, f64) {
        let f = index as f64 / width as f64;
        let angle = TAU * f;
        let at = |r: f64| [libm::cos(angle) * r, 0., libm::sin(angle) * r];
        let v = match self.shape {
            Glyph::Draw => self.points[index * self.points.len() / width],
            Glyph::Pattern => {
                let m = asset.unwrap();
                return m.frames[age as usize % m.frames.len()][index];
            }
            Glyph::Lotus => {
                let petals = (self.count / 3).clamp(3, 8) as f64;
                let r = 0.64 + 0.36 * libm::cos(angle * petals);
                let mut pt = at(r);
                pt[1] = r * r * 0.22;
                pt
            }
            Glyph::Ring => at(1.),
            Glyph::Thread => [
                0.,
                -(index as f64 / width.saturating_sub(1).max(1) as f64),
                0.,
            ],
            Glyph::Star => at(if index.is_multiple_of(2) { 1. } else { 0.42 }),
        };
        (v, [1.; 3], 1.)
    }
}
impl EventPose {
    pub fn point(self, [x, y, z]: Vec3) -> Vec3 {
        let (s, c) = libm::sincos(self.angle.to_radians());
        let ray = add(
            add(mul(self.u, x * c - z * s), mul(self.v, x * s + z * c)),
            mul(self.n, y),
        );
        add(self.center, mul(ray, self.scale))
    }
}
struct Proposal {
    track: usize,
    event: usize,
    binding: usize,
    start: u32,
    speed: f64,
    key: String,
    layout: Layout,
}
#[derive(Default)]
struct Active {
    ends: Vec<u32>,
    accepted: Vec<(Option<usize>, Vec3)>,
    cooldown: HashMap<Option<usize>, u32>,
    tick: Option<u32>,
}
impl Active {
    fn reject(&mut self, b: &Binding, start: u32, h: &Record) -> Option<Tier> {
        if self.tick != Some(start) {
            self.accepted.clear();
            self.tick = Some(start);
            self.ends.retain(|&t| t >= start);
        }
        if b.merge > 0.
            && self
                .accepted
                .iter()
                .any(|&(s, x)| s == h.surface && norm(delta(x, h.position)) <= b.merge)
        {
            Some(Tier::Merged)
        } else if self
            .cooldown
            .get(&h.surface)
            .is_some_and(|&until| start < until)
        {
            Some(Tier::Cooldown)
        } else if self.ends.len() >= b.max_active as usize {
            Some(Tier::Limited)
        } else {
            None
        }
    }
}
/// Budget slots are committed across the entire instance before any frame is emitted.
/// A child can only add dots, never a body or another proposal.
pub(super) fn reserve(
    e: &Effect,
    p: &Program,
    sim: &Simulation,
    layers: &[usize],
    r: &mut Report,
    pending: &mut [Vec<paint::Candidate>],
    mut budget: Capacity,
) -> Result<()> {
    let mut queue = Vec::new();
    let mut assets = HashMap::new();
    let mut schedules = HashMap::new();
    let mut work = 0usize;
    let mut memory = 0usize;
    for (i, cfg) in sim.emitters.iter().enumerate() {
        for (j, b) in cfg.events.iter().enumerate() {
            if let Some(m) = b.capture(e, p)? {
                memory += m.frames.iter().map(Vec::len).sum::<usize>();
                ensure!(
                    memory <= 131072,
                    "事件图案快照展开超过 131072 点，请减少图案引用或帧数"
                );
                assets.insert((i, j), m);
            }
            if let Some(c) = &b.clip {
                schedules.insert((i, j), clip::Schedule::new(c, b));
            }
        }
    }
    let mut groups = HashMap::<(usize, usize), HashMap<String, usize>>::new();
    for tr in &r.tracks {
        let mut occurrences = HashMap::new();
        let cfg = &sim.emitters[tr.emitter];
        for (event, h) in tr.events.iter().enumerate() {
            let count = occurrences
                .entry((h.event as u8, h.surface))
                .or_insert(0usize);
            let occurrence = *count;
            *count += 1;
            for (binding, b) in cfg
                .events
                .iter()
                .enumerate()
                .filter(|(_, b)| b.matches(p, h))
            {
                ensure!(
                    queue.len() < 65536,
                    "事件图案请求超过 65536，请缩小粒子范围或降低发射频率"
                );
                let key = score::key(tr, event, p, occurrence);
                if !b.score.groups.is_empty() || !b.score.edits.is_empty() {
                    let old = groups
                        .entry((tr.emitter, binding))
                        .or_default()
                        .insert(key.clone(), queue.len());
                    ensure!(old.is_none(), "事件身份冲突，请检查发射器随机种子");
                }
                queue.push(Proposal {
                    key,
                    layout: Layout::default(),
                    track: tr.id,
                    event,
                    binding,
                    start: h.tick + b.delay,
                    speed: norm(h.velocity),
                });
            }
        }
    }
    for (emitter, cfg) in sim.emitters.iter().enumerate() {
        for (binding, b) in cfg.events.iter().enumerate() {
            if !b.score.groups.is_empty() || !b.score.edits.is_empty() {
                let items = groups.remove(&(emitter, binding)).unwrap_or_default();
                score::arrange(&b.score, &items, &mut queue, r);
            }
        }
    }
    for q in &mut queue {
        q.start = q
            .start
            .saturating_add_signed(q.layout.transform.delay)
            .max(r.tracks[q.track].events[q.event].tick);
    }
    queue.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| b.speed.total_cmp(&a.speed))
    });
    // Plan paths on every authored member, before visual admission. Index
    // and stable slot order cannot depend on a per-tick budget or tier.
    let mut instances = queue
        .into_iter()
        .enumerate()
        .map(|(id, q)| {
            let tr = &r.tracks[q.track];
            let b = &sim.emitters[tr.emitter].events[q.binding];
            Instance {
                key: q.key,
                saved: 0,
                contested: 0,
                shared: 0,
                group: q.layout.group,
                layout: q.layout,
                base: INDEX | ((id as u32) << 5),
                layers: vec![],
                track: q.track,
                event: q.event,
                binding: q.binding,
                start: q.start,
                end: q.start + b.life - 1,
                tier: Tier::Skipped,
                emitted: 0,
                clipped: 0,
                position: tr.events[q.event].position,
            }
        })
        .collect::<Vec<_>>();
    guidance::bake(e, p, sim, r, &mut instances)?;
    let mut state = HashMap::<_, Active>::new();
    let mut joint = joint::Joint::new(e.duration);
    for mut inst in instances {
        let tr = &r.tracks[inst.track];
        let cfg = &sim.emitters[tr.emitter];
        let h = &tr.events[inst.event];
        let b = &cfg.events[inst.binding];
        let key = (tr.emitter, inst.binding);
        let asset = assets.get(&key);
        let active = state.entry(key).or_default();
        let start = inst.start;
        if inst.layout.muted {
            inst.tier = Tier::Empty;
        } else if let Some(tier) = active.reject(b, start, h) {
            inst.tier = tier;
        } else if start < e.duration
            && (budget.total >= p.max_events || budget.starts[start as usize] >= p.per_tick)
        {
            inst.tier = Tier::Limited;
        } else if let Some(c) = &b.clip {
            inst.base = INDEX | (1 << 22) | (budget.total << 8);
            let plan = clip::Plan {
                e,
                p,
                tr,
                b,
                clip: c,
                layer: layers[tr.emitter],
                shade: paint::inherited(cfg, tr, h, p),
            };
            let schedule = if inst.layout.moving() {
                &clip::Schedule::moving(c, b, &inst)
            } else {
                &schedules[&key]
            };
            let index = r.instances.len();
            let mut dest = joint.destination(b, index, &inst, pending);
            r.budget_dropped +=
                plan.reserve(schedule, &mut inst, &mut budget, &mut dest, &mut work)?;
            r.clipped += inst.clipped;
        } else {
            let mut frames = Vec::new();
            let mut requested = 0usize;
            for t in (start..=inst.end).step_by(b.interval as usize) {
                let width = b.width(asset, t - start);
                if t >= e.duration {
                    inst.clipped += width;
                } else if width > 0 {
                    frames.push((t, width));
                    requested += width;
                }
            }
            r.clipped += inst.clipped;
            inst.end = inst.end.min(e.duration - 1).max(start);
            let tier = if frames.is_empty() {
                if inst.clipped > 0 {
                    Tier::Clipped
                } else {
                    Tier::Empty
                }
            } else if frames.iter().all(|&(t, n)| budget.free[t as usize] >= n) {
                if inst.clipped > 0 {
                    Tier::Clipped
                } else {
                    Tier::Full
                }
            } else if frames
                .iter()
                .all(|&(t, n)| budget.free[t as usize] >= n.div_ceil(2))
            {
                Tier::Outline
            } else if budget.free[start as usize] > 0 {
                Tier::Flash
            } else {
                Tier::Skipped
            };
            inst.tier = tier;
            if tier == Tier::Flash {
                inst.end = start;
                frames = vec![(start, 1)];
            }
            if tier != Tier::Skipped && !frames.is_empty() {
                let index = inst.base;
                let (shade, grain) = paint::inherited(cfg, tr, h, p);
                for (t, width) in frames {
                    let pose = b.pose_at(e, p, tr, &inst, t, (b.attach, false));
                    if inst.emitted == 0 {
                        inst.position = pose.center;
                    }
                    let age = t - start;
                    let fade =
                        1. + (b.fade - 1.) * age as f64 / b.life.saturating_sub(1).max(1) as f64;
                    let n = if tier == Tier::Outline {
                        width.div_ceil(2)
                    } else {
                        width
                    };
                    budget.free[t as usize] -= n;
                    budget.candidates += n;
                    ensure!(
                        budget.candidates <= 1_000_000,
                        "事件图案与物理候选合计超过百万"
                    );
                    inst.emitted += n;
                    for j in 0..n {
                        let k = j * width / n;
                        let (point, color, scale) = if tier == Tier::Flash {
                            ([0.; 3], [1.; 3], 1.)
                        } else {
                            b.mark(asset, age, k, width)
                        };
                        let rgb = std::array::from_fn(|i| {
                            let tint = blend(b.color[i], shade[i], b.inherit_color);
                            (tint * color[i] * fade).clamp(0., 1.)
                        });
                        let mut dust =
                            paint::grain(rgb, blend(b.size, grain, b.inherit_size) * scale);
                        if let Some(ink) = &b.ink {
                            ink.apply(&mut dust);
                        }
                        for (v, a) in dust.color.iter_mut().zip(inst.layout.transform.tint) {
                            *v *= a
                        }
                        let dot = Dot {
                            layer: layers[tr.emitter],
                            index: index + k as u32,
                            position: pose.point(point),
                            dust,
                        };
                        pending[t as usize].push(paint::Candidate {
                            priority: 4,
                            body: None,
                            surface: None,
                            dot,
                        });
                    }
                }
            }
            r.budget_dropped += requested.saturating_sub(inst.emitted);
        }
        if inst.emitted > 0 {
            active.cooldown.insert(h.surface, start + b.cooldown);
            active.ends.push(inst.end);
            active.accepted.push((h.surface, h.position));
            budget.total += 1;
            budget.starts[start as usize] += 1;
        }
        match inst.tier {
            Tier::Limited | Tier::Cooldown => r.event_limited += 1,
            Tier::Merged => r.merged += 1,
            _ => {}
        }
        r.instances.push(inst);
    }
    joint.finish(e, sim, r, pending, &mut budget)
}
pub(super) struct Capacity {
    pub total: u32,
    pub starts: Vec<u32>,
    pub free: Vec<usize>,
    pub candidates: usize,
}
