//! Non-destructive visual edits tied to a particle birth, physical event and
//! surface. Never identify an event by its position in the admission queue.
use super::*;
use std::collections::{BTreeSet, HashSet};

choices!(GroupMotion, Together, Sequence, Wave, Mirror, Orbit, Relay);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Accent {
    pub offset: Vec3,
    pub angle: f64,
    pub scale: f64,
    pub tint: Vec3,
    pub delay: i32,
}
impl Default for Accent {
    fn default() -> Self {
        Self {
            offset: [0.; 3],
            angle: 0.,
            scale: 1.,
            tint: [1.; 3],
            delay: 0,
        }
    }
}
impl Accent {
    fn valid(&self) -> bool {
        bounded(self.offset, -16., 16.)
            && bounded(self.tint, 0., 1.)
            && (-1080.0..=1080.).contains(&self.angle)
            && (0.01..=16.).contains(&self.scale)
            && (-256..=256).contains(&self.delay)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InstanceEdit {
    pub key: String,
    pub transform: Accent,
    pub locked: bool,
    pub muted: bool,
    pub hidden: Vec<usize>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EventGroup {
    pub name: String,
    pub members: Vec<String>,
    pub motion: GroupMotion,
    pub transform: Accent,
    pub stagger: u32,
    pub spread: f64,
    pub turn: f64,
    pub unfold: u32,
    pub shared: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<SpatialKey>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guide: Option<Guidance>,
}
impl Default for EventGroup {
    fn default() -> Self {
        Self {
            name: "群组".into(),
            members: vec![],
            motion: GroupMotion::Together,
            transform: Accent::default(),
            stagger: 2,
            spread: 0.65,
            turn: 0.,
            unfold: 6,
            shared: vec![],
            keys: vec![],
            stable: false,
            guide: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Score {
    pub smart: bool,
    pub cap: u32,
    pub avoid: f64,
    pub groups: Vec<EventGroup>,
    pub edits: Vec<InstanceEdit>,
}
impl Default for Score {
    fn default() -> Self {
        Self {
            smart: false,
            cap: 0,
            avoid: 0.025,
            groups: vec![],
            edits: vec![],
        }
    }
}
impl Score {
    pub(super) fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn edit_mut(&mut self, key: &str) -> &mut InstanceEdit {
        if let Some(i) = self.edits.iter().position(|e| e.key == key) {
            return &mut self.edits[i];
        }
        self.edits.push(InstanceEdit {
            key: key.into(),
            ..Default::default()
        });
        self.edits.last_mut().unwrap()
    }
    pub fn group(&self, key: &str) -> Option<usize> {
        self.groups
            .iter()
            .position(|g| g.members.iter().any(|k| k == key))
    }
    pub fn assign(&mut self, keys: &[String], target: Option<usize>) {
        if target.is_some_and(|i| i >= self.groups.len()) {
            return;
        }
        let mut set = keys.iter().collect::<HashSet<_>>();
        for g in &mut self.groups {
            g.members.retain(|k| !set.contains(k));
        }
        if let Some(i) = target {
            self.groups[i]
                .members
                .extend(keys.iter().filter(|k| set.remove(k)).cloned());
        }
        self.groups.retain(|g| !g.members.is_empty());
        for g in &mut self.groups {
            if let Some(guide) = &mut g.guide {
                guide.detours.retain(|d| g.members.contains(&d.key));
            }
        }
    }
    pub fn missing(&self, valid: &[String]) -> Vec<String> {
        let known = valid.iter().collect::<HashSet<_>>();
        self.edits
            .iter()
            .map(|v| &v.key)
            .chain(self.groups.iter().flat_map(|g| &g.members))
            .filter(|k| !known.contains(k))
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub(in crate::effect) fn validate(&self) -> Result<()> {
        let key = |k: &str| (1..=256).contains(&k.len()) && !k.chars().any(char::is_control);
        let layers = |v: &[usize]| {
            v.len() <= 8
                && v.iter().all(|&i| i < 8)
                && v.iter().collect::<HashSet<_>>().len() == v.len()
        };
        let mut ids = HashSet::new();
        ensure!(
            self.cap <= 16384
                && (0.0..=1.).contains(&self.avoid)
                && self.edits.len() <= 1024
                && self.groups.len() <= 128
                && self.edits.iter().all(|e| key(&e.key)
                    && ids.insert(&e.key)
                    && layers(&e.hidden)
                    && e.transform.valid()),
            "事件实例覆写重复或超出范围，请检查实例、隐藏图层与联合预算"
        );
        ids.clear();
        for g in &self.groups {
            spatial::validate(&g.keys)?;
            if let Some(guide) = &g.guide {
                guide.validate()?;
            }
            ensure!(
                !g.name.trim().is_empty()
                    && g.name.chars().count() <= 48
                    && (1..=1024).contains(&g.members.len())
                    && g.members.iter().all(|k| key(k) && ids.insert(k))
                    && g.transform.valid()
                    && g.stagger <= 64
                    && g.unfold <= 256
                    && (0.0..=16.).contains(&g.spread)
                    && (-360.0..=360.).contains(&g.turn)
                    && layers(&g.shared),
                "群组参数无效或同一事件被重复编组"
            );
        }
        ensure!(ids.len() <= 1024, "每条规则最多同时编排 1024 个群组成员");
        Ok(())
    }
}

/// Selection is in physical space and time, even when the animation is retimed.
pub fn cluster(report: &Report, anchor: usize, radius: f64, window: u32) -> Vec<String> {
    let Some(a) = report.instances.get(anchor) else {
        return vec![];
    };
    let tr = &report.tracks[a.track];
    let h = tr.events[a.event];
    let mut hits = Vec::new();
    for inst in &report.instances {
        let b = &report.tracks[inst.track];
        if inst.binding != a.binding || b.emitter != tr.emitter {
            continue;
        }
        let event = b.events[inst.event];
        if event.surface == h.surface
            && h.tick.abs_diff(event.tick) <= window
            && norm(delta(h.position, event.position)) <= radius
        {
            hits.push((event.tick, b.id, inst.event, inst.key.clone()))
        }
    }
    hits.sort_unstable();
    hits.into_iter().map(|x| x.3).collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Layout {
    pub transform: Accent,
    pub muted: bool,
    pub locked: bool,
    pub group: Option<usize>,
    pub hidden: u8,
    pub shared: u8,
    pub slot: Option<spatial::Slot>,
    pub flight: Vec<guidance::Frame>,
    drift: Vec3,
    unfold: u32,
}
impl Layout {
    pub fn hidden(&self, i: usize) -> bool {
        self.hidden & (1 << i) != 0
    }
    pub fn at(&self, age: u32) -> Vec3 {
        let v = if self.unfold == 0 {
            1.
        } else {
            age.min(self.unfold) as f64 / self.unfold as f64
        };
        add(
            self.transform.offset,
            mul(self.drift, v * v * (3. - 2. * v)),
        )
    }
    pub fn moving(&self) -> bool {
        !self.flight.is_empty() || self.formation_moves()
    }
    pub fn formation_moves(&self) -> bool {
        self.slot.is_some_and(|s| s.keyed) || (self.unfold > 0 && self.drift != [0.; 3])
    }
    fn compose(&mut self, edit: &Accent) {
        let t = &mut self.transform;
        t.offset = add(t.offset, edit.offset);
        t.angle += edit.angle;
        t.scale *= edit.scale;
        t.delay += edit.delay;
        for (v, a) in t.tint.iter_mut().zip(edit.tint) {
            *v *= a
        }
    }
}

/// Element identity includes a same-surface occurrence counter, not a tick.
/// Changing visual timing, other emitters or unrelated collisions preserves it.
pub(super) fn key(tr: &Track, n: usize, p: &Program, occurrence: usize) -> String {
    let hit = tr.events[n];
    let surface = hit.surface.map_or("", |i| p.surfaces[i].id.as_str());
    format!("{:016x}.{:?}.{occurrence}.{surface}", tr.seed, hit.event)
}
pub(super) fn arrange(
    score: &Score,
    items: &HashMap<String, usize>,
    queue: &mut [Proposal],
    report: &mut Report,
) {
    let mut missing = HashSet::new();
    for e in &score.edits {
        let Some(&id) = items.get(&e.key) else {
            missing.insert(&e.key);
            continue;
        };
        let l = &mut queue[id].layout;
        l.muted = e.muted;
        l.locked = e.locked;
        l.compose(&e.transform);
        for &i in &e.hidden {
            l.hidden |= 1 << i
        }
    }
    for (gidx, g) in score.groups.iter().enumerate() {
        let mut order = Vec::<usize>::new();
        for key in &g.members {
            let Some(&i) = items.get(key) else {
                missing.insert(key);
                continue;
            };
            queue[i].layout.group = Some(gidx);
            if !queue[i].layout.muted {
                order.push(i);
            }
        }
        if order.is_empty() {
            continue;
        }
        let pos = |i: usize| {
            let q = &queue[i];
            report.tracks[q.track].events[q.event].position
        };
        if g.motion == GroupMotion::Wave {
            let origin = pos(order[0]);
            let distance = |i: usize| norm(delta(pos(i), origin));
            order.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
        }
        let count = order.len();
        let anchor = pos(order[0]);
        let mut start = u32::MAX;
        for (rank, &i) in order.iter().enumerate() {
            let l = &mut queue[i].layout;
            l.compose(&g.transform);
            if rank == 0 {
                for &k in &g.shared {
                    l.shared |= 1 << k;
                }
            } else {
                for &k in &g.shared {
                    l.hidden |= 1 << k;
                }
            }
            l.unfold = g.unfold;
            let r = rank as f64;
            let a = g.turn.to_radians();
            let (radius, angle) = match g.motion {
                GroupMotion::Together | GroupMotion::Sequence | GroupMotion::Wave => (0., a),
                GroupMotion::Mirror => {
                    let side = if count == 1 {
                        0.
                    } else {
                        2. * r / (count - 1) as f64 - 1.
                    };
                    (side * g.spread, a)
                }
                GroupMotion::Orbit | GroupMotion::Relay => (g.spread, a + TAU * r / count as f64),
            };
            let (s, c) = libm::sincos(angle);
            l.drift = [radius * c, 0., radius * s];
            if matches!(
                g.motion,
                GroupMotion::Sequence | GroupMotion::Wave | GroupMotion::Relay
            ) {
                l.transform.delay += (g.stagger * rank as u32) as i32;
            }
            let delay = l.transform.delay;
            let q = &queue[i];
            start = start.min(
                q.start
                    .saturating_add_signed(delay)
                    .max(report.tracks[q.track].events[q.event].tick),
            );
        }
        for (rank, i) in order.into_iter().enumerate() {
            queue[i].layout.slot = Some(spatial::Slot {
                rank,
                count,
                start,
                anchor,
                keyed: !g.keys.is_empty(),
            });
        }
    }
    report.orphans += missing.len();
}

impl Instance {
    /// Offset from the source rule, before clamping playback to the hit.
    pub fn signed_delay(&self) -> i32 {
        self.layout.transform.delay
    }
}
