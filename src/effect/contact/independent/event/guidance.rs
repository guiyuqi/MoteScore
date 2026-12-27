//! Group motion is solved once after physics, on the same clock and slots as
//! spatial keys. Rendering, export and the editor all read that same solution.
//! No admission decision (including skipping a whole member) changes the path.
use super::*;
use std::collections::BTreeMap;
mod avoid;
mod path;
use path::Route;

choices!(TravelMode, Hold, Loop, PingPong, Return);
choices!(GuideHeading, Keep, Upright, Velocity);
choices!(Avoidance, Off, Side, Lift, Time, Auto);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detour {
    pub key: String,
    pub start: u32,
    pub end: u32,
    pub offset: Vec3,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Guidance {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Vec3>,
    pub start: u32,
    pub end: u32,
    pub ease: CurveEase,
    pub speed: f64,
    pub reverse: bool,
    pub alternate: bool,
    pub mode: TravelMode,
    pub spacing: f64,
    pub delay: u32,
    pub blend: u32,
    pub weight: f64,
    pub heading: GuideHeading,
    pub smooth: u32,
    pub turn: f64,
    pub bank: f64,
    pub avoid: Avoidance,
    pub clearance: f64,
    pub limit: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub locks: Vec<[u32; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub detours: Vec<Detour>,
}
impl Default for Guidance {
    fn default() -> Self {
        Self {
            points: vec![],
            start: 0,
            end: 40,
            ease: CurveEase::Linear,
            speed: 1.,
            reverse: false,
            alternate: false,
            mode: TravelMode::Hold,
            spacing: 1.2,
            delay: 0,
            blend: 3,
            weight: 1.,
            heading: GuideHeading::Keep,
            smooth: 2,
            turn: 35.,
            bank: 0.,
            avoid: Avoidance::Off,
            clearance: 1.,
            limit: 0.8,
            locks: vec![],
            detours: vec![],
        }
    }
}
impl Guidance {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.points.len() <= 128
                && self.points.iter().all(|&v| bounded(v, -64., 64.))
                && (self.points.is_empty()
                    || self
                        .points
                        .windows(2)
                        .any(|p| norm(delta(p[0], p[1])) > 1e-8)),
            "引导线需要至少两个不同的点，最多 128 个点，各轴在 ±64 格内。清空路线可单独启用避让"
        );
        ensure!(
            self.start < self.end
                && self.end <= 4095
                && (0.05..=16.).contains(&self.speed)
                && (0.0..=16.).contains(&self.spacing)
                && self.delay <= 64
                && self.blend <= 64
                && (0.0..=1.).contains(&self.weight)
                && self.smooth <= 16
                && (0.0..=180.).contains(&self.turn)
                && (0.0..=60.).contains(&self.bank),
            "群体引导的起止刻、速度、队距或转向参数无效"
        );
        ensure!(
            (0.01..=16.).contains(&self.clearance)
                && (0.0..=16.).contains(&self.limit)
                && self.locks.len() <= 32
                && self.locks.iter().all(|&[a, b]| a <= b && b <= 4095)
                && self.detours.len() <= 128
                && self.detours.iter().all(|d| d.start < d.end
                    && d.end <= 4095
                    && (1..=256).contains(&d.key.len())
                    && !d.key.chars().any(char::is_control)
                    && bounded(d.offset, -16., 16.)),
            "避让范围、锁定时间或离队动作无效"
        );
        Ok(())
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct GuideTrack {
    pub id: usize,
    pub key: String,
    /// Absolute start. All arrays contain one sample per tick of actual
    /// authored lifetime inside the effect, including visually culled ticks.
    pub start: u32,
    pub original: Vec<Vec3>,
    pub planned: Vec<Vec3>,
    pub centers: Vec<Vec3>,
    pub yaw: Vec<f64>,
    pub bank: Vec<f64>,
    fixed: Vec<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encounter {
    pub tick: u32,
    pub fraction: f64,
    pub pair: [usize; 2],
    pub distance: f64,
    pub locked: bool,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuidanceReport {
    pub start: u32,
    pub origin: Vec3,
    pub tracks: Vec<GuideTrack>,
    pub before: Vec<Encounter>,
    pub after: Vec<Encounter>,
    pub clearance: f64,
    pub limited: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
    pub(super) shift: Vec3,
    heading: GuideHeading,
    yaw: f64,
    bank: f64,
}
impl Frame {
    pub(super) fn apply(&self, pose: &mut EventPose, b: &Binding, inst: &Instance, age: usize) {
        pose.center = add(pose.center, self.shift);
        if self.heading == GuideHeading::Keep {
            return;
        }
        pose.u = [1., 0., 0.];
        pose.n = [0., 1., 0.];
        pose.v = [0., 0., 1.];
        if self.heading == GuideHeading::Upright {
            return;
        }
        // Replace only the old formation tangent. The binding's artistic
        // rotation and spin still apply in the new local frame.
        pose.angle = b.angle + inst.layout.transform.angle + b.spin * age as f64 + self.yaw;
        if self.bank != 0. {
            let (s, c) = libm::sincos(self.yaw.to_radians());
            let (a, b) = libm::sincos(self.bank.to_radians());
            let forward = [c, 0., s];
            let side = [-s * b, -a, c * b];
            pose.u = add(mul(forward, c), mul(side, -s));
            pose.v = add(mul(forward, s), mul(side, c));
            pose.n = [-s * a, b, c * a];
        }
    }
}

struct Plan<'a> {
    effect: &'a Effect,
    program: &'a Program,
    physics: &'a Report,
    binding: &'a Binding,
    group: &'a EventGroup,
    guide: &'a Guidance,
    slot: spatial::Slot,
}
impl Plan<'_> {
    fn track(&self, id: usize, x: &Instance, route: &Route) -> GuideTrack {
        let b = self.binding;
        let g = self.guide;
        let tr = &self.physics.tracks[x.track];
        let hit = &tr.events[x.event];
        let rank = x.layout.slot.unwrap().rank;
        let mut flight = GuideTrack {
            id,
            key: x.key.clone(),
            start: x.start,
            ..Default::default()
        };
        let detours = g
            .detours
            .iter()
            .filter(|d| d.key == x.key)
            .collect::<Vec<_>>();
        let end = (x.start + b.life).min(self.effect.duration);
        for t in x.start..end {
            let age = t - self.slot.start;
            let pose = b.unguided_pose(self.effect, self.program, tr, x, t, (b.attach, false));
            let base = pose.center;
            let mut target = base;
            let nearest = self
                .group
                .keys
                .iter()
                .map(|k| age.abs_diff(k.tick))
                .min()
                .unwrap_or(u32::MAX);
            let pin = path::ramp(nearest, g.blend);
            if pin > 0. {
                if let Some((point, w)) = route.target(g, age, rank) {
                    // Remove only the authored formation. Retain the original
                    // parent motion, velocity inheritance and manual offsets.
                    let mut root = pose.origin;
                    for (axis, amount) in [pose.u, pose.n, pose.v]
                        .into_iter()
                        .zip(add(b.offset, x.layout.transform.offset))
                    {
                        root = add(root, mul(axis, amount * pose.offset_scale));
                    }
                    let shift = delta(add(self.slot.anchor, point), hit.position);
                    let destination = add(root, shift);
                    target = add(base, mul(delta(destination, base), w * pin));
                }
                for d in &detours {
                    if age > d.start && age < d.end {
                        let f = (age - d.start) as f64 / (d.end - d.start) as f64;
                        let envelope = CurveEase::Smooth.factor(1. - (2. * f - 1.).abs());
                        target = add(target, mul(d.offset, envelope * pin));
                    }
                }
            }
            flight.original.push(base);
            flight.planned.push(target);
            // InstanceEdit.locked protects visual allocation only. Changing
            // that priority cannot steer the group or change its geometry.
            flight
                .fixed
                .push(nearest == 0 || g.locks.iter().any(|&[a, b]| (a..=b).contains(&age)));
            // A stationary start falls back to the formation's angle. The
            // binding spin and manual yaw are composed once by Frame::apply.
            let authored = b.angle + b.spin * (t - x.start) as f64 + x.layout.transform.angle;
            flight.yaw.push(if g.heading == GuideHeading::Velocity {
                pose.angle - authored
            } else {
                pose.angle
            });
        }
        flight.centers = flight.planned.clone();
        flight
    }
    fn solve(&self, instances: &[Instance], ids: &[usize], inspect: bool) -> GuidanceReport {
        let route = Route::new(self.guide);
        let mut r = GuidanceReport {
            start: self.slot.start,
            origin: self.slot.anchor,
            tracks: ids
                .iter()
                .map(|&id| self.track(id, &instances[id], &route))
                .collect(),
            clearance: self.guide.clearance,
            ..Default::default()
        };
        if inspect || self.guide.avoid != Avoidance::Off {
            avoid::run(self.guide, &mut r, inspect);
        }
        for track in &mut r.tracks {
            track.orient(self.guide);
        }
        r
    }
}

// Visual work is bounded independently of the number of physical proposals.
// Limits reject an unbakeable edit before writing a partial flight.
const MAX_SAMPLES: usize = 262_144;
pub(super) fn bake(
    e: &Effect,
    p: &Program,
    sim: &Simulation,
    r: &Report,
    instances: &mut [Instance],
) -> Result<()> {
    let mut groups = BTreeMap::<(usize, usize, usize), Vec<usize>>::new();
    let mut samples = 0;
    for (id, x) in instances.iter().enumerate() {
        let Some(index) = x.group else { continue };
        let emitter = r.tracks[x.track].emitter;
        let b = &sim.emitters[emitter].events[x.binding];
        if x.layout.slot.is_some() && x.start < e.duration && b.score.groups[index].guide.is_some()
        {
            samples += b.life.min(e.duration - x.start) as usize;
            groups
                .entry((emitter, x.binding, index))
                .or_default()
                .push(id);
        }
    }
    ensure!(
        samples <= MAX_SAMPLES,
        "引导轨迹超过 262144 个成员采样，请减少成员或缩短片段"
    );
    let mut work = 0;
    for ((emitter, binding, index), mut ids) in groups {
        ids.sort_unstable_by_key(|&i| instances[i].layout.slot.unwrap().rank);
        let b = &sim.emitters[emitter].events[binding];
        let g = &b.score.groups[index];
        let guide = g.guide.as_ref().unwrap();
        if guide.avoid != Avoidance::Off {
            let checks = avoid::cost(&ids, instances, b.life, e.duration);
            ensure!(
                checks <= avoid::MAX_PAIRS,
                "单组连续避让检查超过 100 万次，请拆分群组、缩短片段或关闭避让"
            );
            work += checks;
            ensure!(
                work <= 4 * avoid::MAX_PAIRS,
                "全工程群体避让检查过多，请拆分大群组或缩短片段"
            );
        }
        let solution = Plan {
            effect: e,
            program: p,
            physics: r,
            binding: b,
            group: g,
            guide,
            slot: instances[ids[0]].layout.slot.unwrap(),
        }
        .solve(instances, &ids, false);
        ensure!(
            !solution.limited,
            "单组连续避让检查超过上限，请拆分群组、缩短片段或关闭避让"
        );
        for track in solution.tracks {
            let x = &mut instances[track.id];
            if guide.heading == GuideHeading::Keep && track.centers == track.original {
                continue;
            }
            x.layout.flight = (0..track.centers.len())
                .map(|i| Frame {
                    shift: delta(track.centers[i], track.original[i]),
                    heading: guide.heading,
                    yaw: track.yaw[i],
                    bank: track.bank[i],
                })
                .collect();
        }
    }
    Ok(())
}

/// A proposed edit to a spatial key changes the reference path and therefore
/// the neighbours' corrections. Never reuse the old flight for that preview.
pub(super) fn suggested_centers(
    e: &Effect,
    p: &Program,
    r: &Report,
    b: &Binding,
    group: usize,
    ids: &[usize],
    tick: u32,
) -> Option<HashMap<usize, Vec3>> {
    let group = &b.score.groups[group];
    let guide = group.guide.as_ref()?;
    let slot = r.instances[*ids.first()?].layout.slot?;
    let selected = ids
        .iter()
        .copied()
        .filter(|&i| r.instances[i].start < e.duration)
        .collect::<Vec<_>>();
    let captures = Plan {
        effect: e,
        program: p,
        physics: r,
        binding: b,
        group,
        guide,
        slot,
    }
    .solve(&r.instances, &selected, false);
    Some(
        captures
            .tracks
            .into_iter()
            .filter_map(|track| {
                let frame = tick.checked_sub(track.start)? as usize;
                Some((track.id, *track.centers.get(frame)?))
            })
            .collect(),
    )
}

impl Effect {
    pub fn guidance_report(
        &self,
        emitter: usize,
        binding: usize,
        group: usize,
    ) -> Option<GuidanceReport> {
        let g = self
            .event_binding(emitter, binding)?
            .score
            .groups
            .get(group)?;
        let fallback = Guidance::default();
        self.preview_guidance(
            emitter,
            binding,
            group,
            g.guide.as_ref().unwrap_or(&fallback),
        )
    }
    pub fn preview_guidance(
        &self,
        emitter: usize,
        binding: usize,
        group: usize,
        guide: &Guidance,
    ) -> Option<GuidanceReport> {
        guide.validate().ok()?;
        let b = self.event_binding(emitter, binding)?;
        let g = b.score.groups.get(group)?;
        let r = self.simulation_report()?;
        let mut ids = r
            .instances
            .iter()
            .enumerate()
            .filter_map(|(id, x)| {
                (x.binding == binding
                    && x.group == Some(group)
                    && x.layout.slot.is_some()
                    && x.start < self.duration
                    && r.tracks[x.track].emitter == emitter)
                    .then_some(id)
            })
            .collect::<Vec<_>>();
        ids.sort_unstable_by_key(|&i| r.instances[i].layout.slot.unwrap().rank);
        let slot = r.instances[*ids.first()?].layout.slot?;
        if ids.len() * b.life as usize > MAX_SAMPLES
            || avoid::cost(&ids, &r.instances, b.life, self.duration) > avoid::MAX_PAIRS
        {
            return Some(GuidanceReport {
                start: slot.start,
                origin: slot.anchor,
                clearance: guide.clearance,
                limited: true,
                ..Default::default()
            });
        }
        Some(
            Plan {
                effect: self,
                program: &self.contacts.as_ref()?.program,
                physics: r,
                binding: b,
                group: g,
                guide,
                slot,
            }
            .solve(&r.instances, &ids, true),
        )
    }
    /// Reuse the first drawable path. A light blend keeps the authored poses
    /// readable. Without one, suggest a line across the current arrangement.
    pub fn guide_from_group(
        &self,
        emitter: usize,
        binding: usize,
        group: usize,
    ) -> Option<Guidance> {
        let b = self.event_binding(emitter, binding)?;
        let g = b.score.groups.get(group)?;
        let mut points = g
            .keys
            .iter()
            .find(|k| k.shape == SpatialShape::Path)
            .map(|k| {
                k.points
                    .iter()
                    .map(|&p| k.to_world([0.; 3], p))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if points.iter().any(|&v| !bounded(v, -64., 64.))
            || !points.windows(2).any(|p| norm(delta(p[0], p[1])) > 1e-8)
        {
            let f = self.guidance_report(emitter, binding, group)?;
            if f.limited {
                return None;
            }
            let report = self.simulation_report()?;
            points = f
                .tracks
                .iter()
                .take(128)
                .map(|t| {
                    // Sampling the physical anchor excludes manual offsets,
                    // which are applied later in the new guide's frame.
                    let x = &report.instances[t.id];
                    delta(report.tracks[x.track].events[x.event].position, f.origin)
                })
                .filter(|&v| bounded(v, -64., 64.))
                .collect();
            if !points.windows(2).any(|p| norm(delta(p[0], p[1])) > 1e-8) {
                points = vec![[0.; 3], [2., 0.2, 0.4], [4., 0., 0.]];
            }
        }
        Some(Guidance {
            points,
            end: b.life.saturating_sub(1).max(1),
            weight: if g.keys.is_empty() { 1. } else { 0.12 },
            avoid: Avoidance::Auto,
            ..Default::default()
        })
    }
}
