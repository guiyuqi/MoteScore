//! Motion, bindings and cover are evaluated in battlefield coordinates.
//! Skill playback still uses the local spawn at (0,0,-6).
use super::{field::*, *};
use crate::{
    anchor::Pose,
    flight::{V, add},
};

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    #[default]
    Linear,
    Hold,
    In,
    Out,
    Smooth,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    pub pos: V,
    pub yaw: f64,
    #[serde(default)]
    pub ease: Ease,
}
impl Actor {
    pub fn sample(&self, t: u32) -> Pose {
        let end = self.keys.partition_point(|k| k.tick <= t);
        let Some(b) = self.keys.get(end) else {
            return self.keys.last().map_or(
                Pose {
                    pos: self.path.at(t),
                    yaw: self.yaw as f64,
                },
                |k| Pose {
                    pos: k.pos,
                    yaw: k.yaw,
                },
            );
        };
        let a = if end == 0 {
            Key {
                tick: 0,
                pos: self.path.from,
                yaw: self.yaw as f64,
                ease: Ease::Linear,
            }
        } else {
            self.keys[end - 1]
        };
        let u = (t - a.tick) as f64 / (b.tick - a.tick) as f64;
        let w = match b.ease {
            Ease::Hold => 0.,
            Ease::Linear => u,
            Ease::In => u * u,
            Ease::Out => u * (2. - u),
            Ease::Smooth => u * u * (3. - 2. * u),
        };
        Pose {
            pos: std::array::from_fn(|i| a.pos[i] + (b.pos[i] - a.pos[i]) * w),
            yaw: wrap(a.yaw + wrap(b.yaw - a.yaw) * w),
        }
    }
    pub fn end(&self) -> u32 {
        self.keys.last().map_or(self.path.travel, |k| k.tick)
    }
    pub fn put(&mut self, k: Key) {
        if self.keys.is_empty() && self.path.from != self.path.to {
            self.keys.push(Key {
                pos: self.path.to,
                yaw: self.yaw as f64,
                tick: self.path.travel,
                ease: Ease::Linear,
            });
        }
        match self.keys.binary_search_by_key(&k.tick, |v| v.tick) {
            Ok(j) => self.keys[j] = k,
            Err(j) => self.keys.insert(j, k),
        }
    }
}
pub fn wrap(a: f64) -> f64 {
    (a + 180.).rem_euclid(360.) - 180.
}
fn facing(p: V, q: V, yaw: f64) -> f64 {
    if p[0] == q[0] && p[2] == q[2] {
        yaw
    } else {
        libm::atan2(p[0] - q[0], q[2] - p[2]).to_degrees()
    }
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    #[default]
    Keys,
    Velocity,
    Look(usize),
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    #[default]
    Full,
    Lower,
    Upper,
    North,
    South,
    East,
    West,
    NorthTop,
    SouthTop,
    EastTop,
    WestTop,
}
impl Profile {
    pub const ALL: [Self; 11] = [
        Self::Full,
        Self::Lower,
        Self::Upper,
        Self::North,
        Self::South,
        Self::East,
        Self::West,
        Self::NorthTop,
        Self::SouthTop,
        Self::EastTop,
        Self::WestTop,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Full => "整块",
            Self::Lower => "下半砖",
            Self::Upper => "上半砖",
            Self::North => "北向台阶",
            Self::South => "南向台阶",
            Self::East => "东向台阶",
            Self::West => "西向台阶",
            Self::NorthTop => "北向倒台阶",
            Self::SouthTop => "南向倒台阶",
            Self::EastTop => "东向倒台阶",
            Self::WestTop => "西向倒台阶",
        }
    }
    fn full(&self) -> bool {
        *self == Self::Full
    }
}
/// Half-open, integer-aligned region. Does not modify terrain on export.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Obstacle {
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub solid: bool,
    #[serde(default, skip_serializing_if = "Profile::full")]
    pub profile: Profile,
}
impl Obstacle {
    pub fn valid(&self) -> bool {
        (0..3).all(|i| self.min[i] >= -64 && self.max[i] <= 64 && self.min[i] < self.max[i])
    }
    pub fn parts(&self) -> impl Iterator<Item = (V, V)> {
        let min = self.min.map(f64::from);
        let max = self.max.map(f64::from);
        let mid = self.center();
        let (mut a, mut b) = (min, max);
        let mut extra = None;
        match self.profile {
            Profile::Full => {}
            Profile::Upper => a[1] = mid[1],
            profile => {
                let inverted = matches!(
                    profile,
                    Profile::NorthTop | Profile::SouthTop | Profile::EastTop | Profile::WestTop
                );
                if inverted {
                    a[1] = mid[1]
                } else {
                    b[1] = mid[1]
                }
                if profile != Profile::Lower {
                    let (mut c, mut d) = (min, max);
                    if inverted {
                        d[1] = mid[1]
                    } else {
                        c[1] = mid[1]
                    }
                    match profile {
                        Profile::North | Profile::NorthTop => d[2] = mid[2],
                        Profile::South | Profile::SouthTop => c[2] = mid[2],
                        Profile::East | Profile::EastTop => c[0] = mid[0],
                        _ => d[0] = mid[0],
                    }
                    extra = Some((c, d));
                }
            }
        }
        std::iter::once((a, b)).chain(extra)
    }
    pub fn contains(&self, p: V) -> bool {
        self.solid
            && self
                .parts()
                .any(|(a, b)| (0..3).all(|i| p[i] >= a[i] && p[i] < b[i]))
    }
    pub fn center(&self) -> V {
        std::array::from_fn(|i| (self.min[i] + self.max[i]) as f64 * 0.5)
    }
    pub fn translate(&mut self, d: [i32; 3]) {
        for (i, v) in d.into_iter().enumerate() {
            let delta = v.clamp(-64 - self.min[i], 64 - self.max[i]);
            self.min[i] += delta;
            self.max[i] += delta;
        }
    }
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Caster,
    Target,
    Event,
    Start,
    Victim,
    Projectile,
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    #[default]
    Caster,
    Target,
    World,
    Event,
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Bind {
    pub source: Source,
    pub turn: Turn,
    pub offset: V,
    /// Track-local, inclusive. None follows throughout.
    pub lock: Option<u32>,
    pub ground: bool,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Space {
    #[serde(skip_serializing_if = "zero")]
    pub physics_budget: u32,
    pub obstacles: Vec<Obstacle>,
    pub bindings: BTreeMap<String, BTreeMap<String, Bind>>,
}
fn zero(x: &u32) -> bool {
    *x == 0
}
impl Space {
    pub fn allowance(&self) -> u32 {
        if self.physics_budget == 0 {
            crate::flight::ccd::LIMIT
        } else {
            self.physics_budget
        }
    }
    pub fn empty(&self) -> bool {
        self.physics_budget == 0 && self.obstacles.is_empty() && self.bindings.is_empty()
    }
    pub fn solid(&self, at: V) -> Option<usize> {
        self.obstacles.iter().position(|b| b.contains(at))
    }
    // Sample feet + 1 along the line, exactly as in the server's stepped ray.
    pub fn ray(&self, a: V, b: V) -> Option<(usize, V)> {
        if self.obstacles.is_empty() {
            return None;
        }
        self.trace(a, b).0
    }
    pub(crate) fn trace(&self, a: V, b: V) -> (Option<(usize, V)>, u32) {
        let mut steps = 0;
        let d: V = std::array::from_fn(|i| b[i] - a[i]);
        let len = libm::sqrt(d.iter().map(|v| v * v).sum());
        let mut p = add(a, [0., 1., 0.]);
        for i in 0..256 {
            if len <= (i + 1) as f64 * 0.25 {
                break;
            }
            p = std::array::from_fn(|j| p[j] + d[j] * (0.25 / len));
            steps += 1;
            if let Some(id) = self.solid(p) {
                return (Some((id, p)), steps);
            }
        }
        (None, steps)
    }
    pub fn ground(&self, mut pos: V) -> V {
        let y = pos[1].floor();
        for i in 0..=8 {
            let test = [pos[0], y - i as f64 - 1., pos[2]];
            if self.solid(test).is_some() {
                pos[1] = test[1] + 1.;
                break;
            }
        }
        pos
    }
}
impl Field {
    pub fn pose(&self, j: usize, t: u32) -> Pose {
        let a = &self.actors[j];
        let mut p = a.sample(t);
        match a.face {
            Face::Keys => {}
            Face::Look(k) => {
                if let Some(b) = self.actors.get(k).filter(|b| b.alive(t)) {
                    p.yaw = facing(p.pos, b.sample(t).pos, p.yaw)
                }
            }
            Face::Velocity => {
                let v = a.sample(t.saturating_sub(1)).pos;
                p.yaw = facing(v, a.sample(t + 1).pos, p.yaw)
            }
        }
        p
    }
    pub(super) fn validate_space(&self, d: &Trial) -> Result<()> {
        ensure!(self.space.physics_budget <= 65536, "物理预算超过 65536");
        for (i, a) in self.actors.iter().enumerate() {
            ensure!(
                a.hurt.valid(),
                "{} 的受击球半径需 0.05~2 格，受击盒宽高需 0.1~4 格",
                a.name
            );
            ensure!(
                a.keys.len() <= 96
                    && a.keys.windows(2).all(|p| p[0].tick < p[1].tick)
                    && a.keys.iter().all(|k| k.tick < 960
                        && k.yaw.abs() <= 180.
                        && k.pos.iter().all(|v| v.abs() <= 30.))
                    && !matches!(a.face,Face::Look(j) if i==j||j>=self.actors.len()),
                "角色 {} 运动帧无效，最多 96 帧，时间不可重复，坐标 ±30",
                a.name
            );
        }
        ensure!(
            self.space.obstacles.len() <= 128 && self.space.obstacles.iter().all(Obstacle::valid),
            "最多 128 个障碍物，边界在 ±64 格内，长宽高必须为正"
        );
        for (skill, map) in &self.space.bindings {
            ensure!(
                d.slots.iter().any(|s| s.id == *skill)
                    && map.len() <= 64
                    && map.iter().all(|(id, b)| safe_id(id)
                        && b.lock.is_none_or(|t| t < 960)
                        && b.offset.iter().all(|v| v.abs() <= 32.)),
                "轨道空间绑定无效"
            );
        }
        Ok(())
    }
}
pub(crate) struct Stage<'a> {
    pub field: &'a Field,
    pub input: &'a Input,
    pub targets: &'a [usize],
    pub locked: bool,
    pub origin: V,
}
impl Stage<'_> {
    pub fn local(&self, p: V) -> V {
        std::array::from_fn(|i| p[i] - self.origin[i])
    }
    pub fn world(&self, p: V) -> V {
        add(self.origin, p)
    }
    pub fn feet(&self, j: usize, t: u32) -> V {
        self.local(
            self.field.actors[self.targets[j]]
                .sample(self.input.tick + t)
                .pos,
        )
    }
    pub fn binding(&self, id: &str) -> Option<Bind> {
        self.field
            .space
            .bindings
            .get(&self.input.skill)?
            .get(id)
            .copied()
    }
    pub fn apply(&self, b: Bind, t: u32, ctx: &mut crate::skill::ContextFrame) -> bool {
        let tick = self.input.tick + t;
        let actor = |j| self.field.pose(j, tick);
        let target = |n: usize| {
            self.targets
                .get(n)
                .copied()
                .filter(|&j| self.field.actors[j].alive(tick))
                .map(actor)
        };
        let caster = actor(self.input.actor);
        let locked = self.locked.then(|| target(0)).flatten();
        let pos = match b.source {
            Source::Caster => caster.pos,
            Source::Target => {
                if let Some(a) = locked {
                    a.pos
                } else {
                    return false;
                }
            }
            Source::Victim => {
                if let Some(a) = ctx.victim.checked_sub(1).and_then(target) {
                    a.pos
                } else {
                    return false;
                }
            }
            Source::Event | Source::Projectile => self.world(ctx.pos),
            Source::Start => self.field.pose(self.input.actor, self.input.tick).pos,
        };
        let yaw = match b.turn {
            Turn::Caster => caster.yaw,
            Turn::Target => {
                if let Some(a) = locked {
                    a.yaw
                } else {
                    return false;
                }
            }
            Turn::World => 0.,
            Turn::Event => libm::atan2(-ctx.direction[0], ctx.direction[2]).to_degrees(),
        };
        let at = Pose { pos, yaw }.world(b.offset);
        ctx.pos = self.local(if b.ground {
            self.field.space.ground(at)
        } else {
            at
        });
        let (s, c) = libm::sincos(yaw.to_radians());
        ctx.direction = [-s, 0., c];
        true
    }
}
pub(crate) struct Launch<'a> {
    pub stage: &'a Stage<'a>,
    pub from: V,
    pub tick: u32,
}

/// A selected check can be inspected even if the admission never built a lane.
#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub tick: u32,
    pub input: usize,
    pub target: Option<usize>,
    pub track: String,
    pub reason: &'static str,
    pub from: V,
    pub point: V,
    pub obstacle: Option<usize>,
    pub region: Option<(crate::anchor::Region, f64)>,
    pub vector: V,
}
impl Plan {
    pub fn spatial_checks(&self) -> Vec<Check> {
        let mut out = vec![];
        let (Some(field), Some(battle)) = (&self.doc.field, &self.battle) else {
            return out;
        };
        for r in &battle.receipts {
            let i = &field.inputs[r.index];
            if r.result != Outcome::Target || !field.rule(&i.skill).sight {
                continue;
            }
            let from = field.actors[i.actor].sample(i.tick).pos;
            for j in field.candidates(i, field.rule(&i.skill)) {
                if i.target.is_some_and(|k| k != j) {
                    continue;
                }
                let to = field.actors[j].sample(i.tick).pos;
                if let Some((id, point)) = field.space.ray(from, to) {
                    out.push(Check {
                        tick: i.tick,
                        input: r.index,
                        target: Some(j),
                        track: i.skill.clone(),
                        reason: "视线受阻",
                        from,
                        point,
                        obstacle: Some(id),
                        region: None,
                        vector: [0.; 3],
                    });
                }
            }
        }
        for (n, l) in self.score.lanes.iter().enumerate() {
            let input = battle.accepted[n];
            let i = &field.inputs[input];
            let targets = &battle.targets[n];
            let to_world = |p| add(p, l.origin);
            for a in &l.run.decisions {
                let Action::Zone(z) = &l.plan.doc.tracks[a.track].action else {
                    continue;
                };
                let from = to_world(a.pivot.pos);
                let feet = to_world(a.feet);
                let cover = if field.rule(&i.skill).cover
                    && z.test(a.pivot, a.feet, a.tick, None) == crate::skill::Verdict::Hit
                {
                    field.space.ray(from, feet)
                } else {
                    None
                };
                out.push(Check {
                    tick: l.start + a.tick,
                    input,
                    target: Some(targets[a.target]),
                    track: l.plan.doc.tracks[a.track].label.clone(),
                    reason: if cover.is_some() {
                        "区域被遮挡"
                    } else {
                        a.verdict.title()
                    },
                    from,
                    point: cover.map_or(feet, |v| v.1),
                    obstacle: cover.map(|v| v.0),
                    region: Some((z.region, a.pivot.yaw)),
                    vector: [0.; 3],
                });
            }
            for e in &l.run.events {
                let reason = match e.signal {
                    Signal::Block => "撞墙",
                    Signal::Lost => "丢失目标",
                    Signal::Hit => "飞行命中",
                    Signal::End if l.plan.lanes.contains_key(&l.plan.doc.index(&e.track)) => {
                        "飞行结束"
                    }
                    _ => continue,
                };
                let point = to_world(e.pos);
                let from = l
                    .run
                    .occurrences
                    .get(e.parent_id.saturating_sub(2))
                    .map_or(field.actors[i.actor].sample(i.tick).pos, |v| {
                        to_world(v.context.pos)
                    });
                out.push(Check {
                    tick: l.start + e.tick,
                    input,
                    target: e
                        .victim
                        .checked_sub(1)
                        .and_then(|k| targets.get(k))
                        .copied()
                        .or(i.target),
                    track: e.track.clone(),
                    reason,
                    from,
                    point,
                    obstacle: if e.signal == Signal::Block {
                        field.space.solid(point)
                    } else {
                        None
                    },
                    region: None,
                    vector: e.direction,
                });
            }
        }
        out.sort_by_key(|v| v.tick);
        out
    }
}
