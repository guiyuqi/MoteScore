//! On-demand inspection only. Evaluate candidate edits with the same pose
//! solver used by the compiler, never changing the authored group or report.
use super::*;
use crate::effect::focus::{Program as Focus, View};

#[derive(Default, Debug, Clone)]
pub struct SpatialFrame {
    pub start: u32,
    pub origin: Vec3,
    pub key: SpatialKey,
    pub centers: Vec<(usize, Vec3)>,
    pub radii: Vec<f64>,
    pub risk: Vec<f64>,
    pub pair: Vec<Option<[usize; 2]>>,
    pub clipped: Vec<usize>,
    pub glow: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct SpatialSuggestion {
    pub name: String,
    pub keys: Vec<SpatialKey>,
    pub risk: Vec<f64>,
    pub centers: Vec<(usize, Vec3)>,
}
#[derive(Clone, Copy)]
struct Subject {
    id: usize,
    center: Vec3,
    radius: f64,
}
impl Subject {
    fn projected(&self, v: &View) -> Option<Self> {
        let ([x, y], k) = v.project(self.center)?;
        if x.abs() > 1. || y.abs() > 1. {
            return None;
        }
        Some(Self {
            id: self.id,
            center: [x * v.aspect, y, 0.],
            radius: self.radius * k,
        })
    }
    // Normalized separation risk, not a measured pixel-occlusion percentage.
    fn risk(&self, other: &Self) -> f64 {
        let d = delta(self.center, other.center);
        let r = (self.radius + other.radius).max(1e-8);
        1. / (1. + 4. * dot(d, d) / (r * r))
    }
}

struct Inspection<'a> {
    e: &'a Effect,
    p: &'a Program,
    r: &'a Report,
    b: &'a Binding,
    group: usize,
    slot: Slot,
    ids: Vec<usize>,
    views: Vec<View>,
}
impl Effect {
    pub fn spatial_views(&self) -> Vec<View> {
        if self.spatial_lenses.is_empty() {
            Focus::default().views
        } else {
            self.spatial_lenses.clone()
        }
    }
    fn inspect_group(
        &self,
        emitter: usize,
        binding: usize,
        group: usize,
    ) -> Option<Inspection<'_>> {
        let b = self.event_binding(emitter, binding)?;
        let p = &self.contacts.as_ref()?.program;
        let r = self.simulation_report()?;
        let mut ids = r
            .instances
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                (x.binding == binding
                    && x.group == Some(group)
                    && x.layout.slot.is_some()
                    && r.tracks[x.track].emitter == emitter)
                    .then_some(i)
            })
            .collect::<Vec<_>>();
        ids.sort_unstable_by_key(|&i| r.instances[i].layout.slot.unwrap().rank);
        let slot = r.instances[*ids.first()?].layout.slot?;
        Some(Inspection {
            e: self,
            p,
            r,
            b,
            group,
            slot,
            ids,
            views: self.spatial_views(),
        })
    }
    /// Gestures do not need footprint evaluation or historical projections.
    pub fn spatial_handles(
        &self,
        emitter: usize,
        binding: usize,
        group: usize,
        tick: u32,
    ) -> Option<SpatialFrame> {
        if tick >= self.duration {
            return None;
        }
        let ctx = self.inspect_group(emitter, binding, group)?;
        Some(SpatialFrame {
            start: ctx.slot.start,
            origin: ctx.slot.anchor,
            key: ctx.capture(tick),
            ..Default::default()
        })
    }
    pub fn spatial_frame(
        &self,
        emitter: usize,
        binding: usize,
        group: usize,
        tick: u32,
    ) -> Option<SpatialFrame> {
        if tick >= self.duration {
            return None;
        }
        let ctx = self.inspect_group(emitter, binding, group)?;
        let mut frame = ctx.inspect(ctx.b, tick, true);
        frame.key = ctx.capture(tick);
        Some(frame)
    }
    /// Rank candidates by worst-view risk, with a small all-view term.
    /// A proposal cannot win by pushing a member outside a camera.
    pub fn spatial_suggestions(
        &self,
        emitter: usize,
        binding: usize,
        group: usize,
        tick: u32,
    ) -> Vec<SpatialSuggestion> {
        if tick >= self.duration {
            return vec![];
        }
        let Some(ctx) = self.inspect_group(emitter, binding, group) else {
            return vec![];
        };
        // Choosing among seven layouts would require seven full plans. The
        // interactive suggestion panel has a smaller budget than one export.
        if ctx.b.score.groups[group].guide.is_some()
            && ctx.ids.len() * ctx.ids.len() * ctx.b.life as usize > 65_536
        {
            return vec![];
        }
        let current = ctx.inspect(ctx.b, tick, false);
        if current.centers.len() < 2 {
            return vec![];
        }
        let original = &ctx.b.score.groups[group];
        let keys = if original.keys.is_empty() {
            if ctx.ids.len() > 128 {
                return vec![];
            }
            let mut keys = vec![ctx.capture(ctx.slot.start)];
            if original.unfold > 0 {
                keys[0].ease = CurveEase::Smooth;
                keys.push(ctx.capture(ctx.slot.start + original.unfold))
            }
            keys
        } else {
            original.keys.clone()
        };
        let cost = |risk: &[f64]| {
            risk.iter().copied().fold(0., f64::max)
                + 0.1 * risk.iter().sum::<f64>() / risk.len() as f64
        };
        let mut b = ctx.b.clone();
        let mut out = vec![];
        // Relative corrections keep the authored rhythm and layer animation.
        let candidates = [
            ("顺转 10°", 10., 0., 1.),
            ("逆转 10°", -10., 0., 1.),
            ("顺转 35°", 35., 0., 1.),
            ("逆转 35°", -35., 0., 1.),
            ("高低错落", 0., 0.52, 1.),
            ("拉开间距", 0., 0., 1.14),
            ("斜向分层", 10., 0.32, 1.05),
        ];
        for (name, angle, rise, expand) in candidates {
            let mut proposal = keys.clone();
            for k in &mut proposal {
                if k.shape == SpatialShape::Origin {
                    continue;
                }
                k.turn = (k.turn + angle).clamp(-1080., 1080.);
                k.radius = (k.radius * expand).min(16.);
                if matches!(k.shape, SpatialShape::Path | SpatialShape::Free) {
                    let n = k.points.len();
                    for (i, p) in k.points.iter_mut().enumerate() {
                        p[1] += line(i, n) * rise / k.radius;
                    }
                } else if matches!(
                    k.shape,
                    SpatialShape::Line
                        | SpatialShape::Ring
                        | SpatialShape::Arc
                        | SpatialShape::Rings
                        | SpatialShape::Helix
                ) {
                    // Keep the lower member above its authored waterline.
                    let h = (k.height + rise).clamp(-16., 16.);
                    k.center[1] += (h - k.height) * 0.5;
                    k.height = h;
                }
            }
            if validate(&proposal).is_err() || proposal == keys {
                continue;
            }
            b.score.groups[group].keys = proposal.clone();
            let f = ctx.inspect(&b, tick, false);
            if f.clipped.iter().zip(&current.clipped).any(|(a, b)| a > b)
                || cost(&f.risk) >= cost(&current.risk) - 1e-8
                || out
                    .iter()
                    .any(|s: &SpatialSuggestion| s.centers == f.centers)
            {
                continue;
            }
            out.push(SpatialSuggestion {
                name: name.into(),
                keys: proposal,
                risk: f.risk,
                centers: f.centers,
            })
        }
        out.sort_by(|a, b| cost(&a.risk).total_cmp(&cost(&b.risk)));
        out
    }
}

impl Inspection<'_> {
    fn capture(&self, tick: u32) -> SpatialKey {
        let start = self.slot.start;
        let age = tick.saturating_sub(start).min(4095);
        let keys = &self.b.score.groups[self.group].keys;
        let tween = Tween::at(keys, age);
        let shift = |id: usize| {
            let x = &self.r.instances[id];
            tick.checked_sub(x.start)
                .and_then(|age| x.layout.flight.get(age as usize))
                .map_or([0.; 3], |frame| frame.shift)
        };
        let guided = self.b.score.groups[self.group].guide.is_some()
            && self.ids.iter().any(|&id| shift(id) != [0.; 3]);
        if let Some(t) = &tween
            && ((!guided && t.to.is_none()) || self.ids.len() > 128)
        {
            return SpatialKey {
                tick: age,
                ..t.from.as_ref().clone()
            };
        }
        if self.ids.len() > 128 {
            return SpatialKey {
                tick: age,
                shape: SpatialShape::Origin,
                ..Default::default()
            };
        }
        // During a shape change the in-between silhouette is a free point set
        // in stable slot order. Do not bake the user's per-instance offsets.
        let mut key = SpatialKey {
            tick: age,
            shape: SpatialShape::Free,
            ..Default::default()
        };
        for &id in &self.ids {
            let x = &self.r.instances[id];
            let tr = &self.r.tracks[x.track];
            let h = &tr.events[x.event];
            let slot = x.layout.slot.unwrap();
            let displacement = if let Some(t) = &tween {
                let v = t.sample(slot, h, self.p, self.e);
                key.scale = v.scale;
                v.displacement
            } else {
                let p =
                    self.b
                        .unguided_pose(self.e, self.p, tr, x, x.start, (Attach::World, false));
                let [u, n, v] = delta(
                    x.layout.at(tick.saturating_sub(x.start)),
                    x.layout.transform.offset,
                );
                add(mul(p.u, u), add(mul(p.n, n), mul(p.v, v)))
            };
            // A newly authored key pins the guide. Include its current world
            // correction, expressed in the impact frame, to avoid a jump.
            let mut correction = shift(id);
            if self.b.attach == Attach::Surface
                && correction != [0.; 3]
                && let Some(index) = h.surface
            {
                let surface = &self.p.surfaces[index];
                let at = Motion::new(surface, self.e, h.tick).at(h.fraction);
                let now = surface.pose(self.e, tick);
                correction = mul(
                    at.direction(now.inverse_direction(correction)),
                    at.scale / now.scale,
                );
            }
            key.points.push(add(
                add(delta(h.position, slot.anchor), displacement),
                correction,
            ));
        }
        let reach = key
            .points
            .iter()
            .flatten()
            .map(|v| v.abs())
            .fold(0., f64::max);
        if reach > 32. {
            key.radius = (reach / 32.).min(16.);
            for pt in &mut key.points {
                *pt = mul(*pt, 1. / key.radius)
            }
        }
        key
    }
    fn subjects(&self, b: &Binding, tick: u32) -> Vec<Subject> {
        let proposal = if std::ptr::eq(b, self.b) {
            None
        } else {
            guidance::suggested_centers(self.e, self.p, self.r, b, self.group, &self.ids, tick)
        };
        self.ids
            .iter()
            .filter_map(|&id| {
                let x = &self.r.instances[id];
                if !(x.start..=x.end).contains(&tick) || x.emitted == 0 {
                    return None;
                }
                let tr = &self.r.tracks[x.track];
                let pose = b.pose_at(self.e, self.p, tr, x, tick, (b.attach, false));
                let age = tick - x.start;
                let footprint = if let Some(c) = &b.clip {
                    let mut w = None;
                    for (i, l) in c.layers.iter().enumerate() {
                        if !l.enabled
                            || x.layout.hidden(i)
                            || x.layout.shared & (1 << i) != 0
                            || !l.span(b.life).contains(&age)
                        {
                            continue;
                        }
                        let k = l.pose(age);
                        if k.reveal <= 0. {
                            continue;
                        }
                        let mut reach = 0.;
                        for pt in l.points(age) {
                            reach = f64::max(reach, norm(pt));
                        }
                        w = Some(f64::max(
                            w.unwrap_or_default(),
                            norm(k.offset) + k.scale * reach,
                        ));
                    }
                    w?
                } else {
                    1.
                };
                Some(Subject {
                    id,
                    center: proposal
                        .as_ref()
                        .and_then(|v| v.get(&id))
                        .copied()
                        .unwrap_or(pose.center),
                    radius: (pose.scale * footprint).max(0.04),
                })
            })
            .collect()
    }
    fn inspect(&self, b: &Binding, tick: u32, glow: bool) -> SpatialFrame {
        let now = self.subjects(b, tick);
        let history = if glow && !now.is_empty() {
            (tick.saturating_sub(4)..tick)
                .flat_map(|t| {
                    self.subjects(b, t)
                        .into_iter()
                        .map(move |s| (s, (5 - (tick - t)) as f64 / 5.))
                })
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let mut f = SpatialFrame {
            start: self.slot.start,
            origin: self.slot.anchor,
            key: SpatialKey::default(),
            centers: now.iter().map(|s| (s.id, s.center)).collect(),
            radii: now.iter().map(|s| s.radius).collect(),
            risk: vec![],
            pair: vec![],
            clipped: vec![],
            glow: vec![],
        };
        for v in &self.views {
            let visible = now
                .iter()
                .filter_map(|s| s.projected(v))
                .collect::<Vec<_>>();
            let trail = history
                .iter()
                .filter_map(|(s, w)| s.projected(v).map(|p| (p, *w)))
                .collect::<Vec<_>>();
            let (mut risk, mut pair, mut after) = (0., None, 0f64);
            for (i, a) in visible.iter().enumerate() {
                for z in &visible[..i] {
                    let level = a.risk(z);
                    if level > risk {
                        risk = level;
                        pair = Some([z.id, a.id]);
                    }
                }
                for (z, w) in &trail {
                    if z.id != a.id {
                        after = after.max(a.risk(z) * w)
                    }
                }
            }
            f.risk.push(risk);
            f.pair.push(pair);
            f.clipped.push(now.len() - visible.len());
            f.glow.push(after);
        }
        f
    }
}
