//! Free casts and an input recording share the same bounded combat model.
//! Only source actions are compiled. Decisions and allocations are measured
//! independently in the server, not taken from the editor's playback.
pub mod demo;
mod simulate;
pub use crate::accord::Policy;
use crate::{
    effect::{Effect, ParticleIR, Site},
    flight::{Frame, Playback, V},
    pack::hash,
    project::safe_id,
    skill::fidelity,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
pub use simulate::*;
use std::collections::BTreeSet;

pub const SLOTS: usize = 12;
pub const MAX_TIME: u32 = 960;
pub const MAX_CASTS: u32 = 384;
pub type Xz = [f64; 2];
pub fn ground([x, z]: Xz) -> V {
    [x, 0., z]
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Actor {
    pub name: String,
    pub pos: Xz,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Blade,
    Bolt,
    Dash,
    Nova,
}
impl Kind {
    pub fn moving(self) -> bool {
        matches!(self, Self::Bolt | Self::Dash)
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Blade => "锁定斩击",
            Self::Bolt => "追踪飞弹",
            Self::Dash => "突进残影",
            Self::Nova => "范围爆发",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ability {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub windup: u32,
    pub life: u32,
    pub radius: f64,
    pub speed: f64,
    pub urgent: bool,
    pub give: u8,
    pub consume: u8,
    pub ttl: u32,
    pub pattern: Option<Value>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Input {
    Cast {
        id: u32,
        skill: usize,
        from: usize,
        to: usize,
    },
    Move {
        who: usize,
        pos: Xz,
    },
    Leave {
        who: usize,
    },
    Mark {
        who: usize,
        channel: u8,
        ttl: u32,
    },
    Pause {
        id: u32,
    },
    Resume {
        id: u32,
    },
    Cancel {
        id: u32,
    },
}
impl Input {
    pub fn title(&self) -> String {
        match self {
            Self::Cast {
                id,
                skill,
                from,
                to,
            } => format!("#{id}  {} 到 {}   技能 {}", from + 1, to + 1, skill + 1),
            Self::Move { who, pos } => format!("{} 移动  {:.1}, {:.1}", who + 1, pos[0], pos[1]),
            Self::Leave { who } => format!("{} 离场", who + 1),
            Self::Mark { who, channel, .. } => format!("{} 附加印记 {channel}", who + 1),
            Self::Pause { id } => format!("暂停 #{id}"),
            Self::Resume { id } => format!("恢复 #{id}"),
            Self::Cancel { id } => format!("打断 #{id}"),
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub tick: u32,
    pub input: Input,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Melee {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub seed: u32,
    pub length: u32,
    pub policy: Policy,
    pub commands: u32,
    pub requests: u32,
    pub hold: u32,
    pub actors: Vec<Actor>,
    pub obstacles: Vec<Xz>,
    pub skills: Vec<Ability>,
    pub actions: Vec<Action>,
}
pub type Point = Site<'static>;
pub type Layers = [Vec<Point>; 3];
pub struct Plan {
    pub doc: Melee,
    pub revision: String,
    pub(crate) frames: Vec<Vec<Layers>>,
}
pub(crate) const HIT: usize = 0;
pub(crate) const BURST: usize = 1;
pub(crate) const WALL: usize = 2;
pub(crate) const FIRST: usize = 3;
impl Melee {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 8 << 20, "战斗文档超过 8 MiB");
        let d: Self = serde_json::from_slice(bytes)?;
        d.validate()?;
        Ok(d)
    }
    pub fn read(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 32 << 20, "录像超过 32 MiB");
        if serde_json::from_slice::<Value>(bytes)?["format"] == "mc-particle-replay" {
            let tape: Value = serde_json::from_slice(bytes)?;
            let d = Self::parse(&serde_json::to_vec(&tape["source"])?)?;
            let p = d.resolve()?;
            let run = p.simulate()?;
            ensure!(tape == p.tape(&run), "录像内容与重新模拟的逐刻结果不符");
            Ok(d)
        } else {
            Self::parse(bytes)
        }
    }
    pub fn next_id(&self) -> u32 {
        self.actions
            .iter()
            .filter_map(|a| {
                if let Input::Cast { id, .. } = a.input {
                    Some(id)
                } else {
                    None
                }
            })
            .max()
            .unwrap_or(0)
            + 1
    }
    pub fn insert(&mut self, tick: u32, input: Input) {
        let j = self.actions.partition_point(|a| a.tick <= tick);
        self.actions.insert(j, Action { tick, input });
        self.length = self.length.max(tick + 1);
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mc-particle-melee"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8"
                && safe_id(&self.id)
                && !self.label.trim().is_empty()
                && self.label.len() <= 180,
            "战斗格式、版本或名称无效"
        );
        ensure!(
            (2..=16).contains(&self.actors.len())
                && self.obstacles.len() <= 24
                && (1..=8).contains(&self.skills.len())
                && self.actions.len() <= 2048
                && (1..=MAX_TIME).contains(&self.length),
            "需要 2–16 个角色、1–8 个技能、至多 24 道障碍、2048 个操作和 960 刻"
        );
        ensure!(
            (1..=4096).contains(&self.commands)
                && (1..=16384).contains(&self.requests)
                && (1..=8).contains(&self.hold)
                && self.seed <= 1_000_000,
            "预算、种子或轮换间隔无效"
        );
        let valid = |v: Xz| {
            v.iter().all(|n| {
                n.is_finite() && n.abs() <= 28. && (*n * 1000. - (*n * 1000.).round()).abs() < 1e-7
            })
        };
        ensure!(
            self.actors
                .iter()
                .all(|a| valid(a.pos) && !a.name.trim().is_empty() && a.name.len() <= 64)
                && self.obstacles.iter().copied().all(valid),
            "坐标范围 ±28 格，最多三位小数"
        );
        let mut keys = BTreeSet::new();
        for k in &self.skills {
            ensure!(
                safe_id(&k.id)
                    && keys.insert(&k.id)
                    && !k.name.trim().is_empty()
                    && k.name.len() <= 64
                    && k.windup <= 60
                    && (1..=64).contains(&k.life)
                    && (0.25..=16.).contains(&k.radius)
                    && (0.1..=1.5).contains(&k.speed)
                    && k.give <= 4
                    && k.consume <= 4
                    && (1..=600).contains(&k.ttl),
                "技能 {} 的 ID、时长、范围、速度或印记无效",
                k.id
            );
            ensure!(
                [k.radius, k.speed]
                    .iter()
                    .all(|n| (n * 1000. - (n * 1000.).round()).abs() < 1e-7),
                "范围和速度最多三位小数"
            );
        }
        let mut ids = BTreeSet::new();
        let mut here = vec![true; self.actors.len()];
        let mut t = 0;
        for a in &self.actions {
            ensure!(
                a.tick >= t && a.tick < self.length,
                "操作必须按时间排序且位于录制范围内"
            );
            t = a.tick;
            let present = |i: usize| here.get(i) == Some(&true);
            match a.input {
                Input::Cast {
                    id,
                    from,
                    to,
                    skill,
                } => ensure!(
                    (1..=MAX_CASTS).contains(&id)
                        && ids.insert(id)
                        && present(from)
                        && present(to)
                        && from != to
                        && skill < self.skills.len(),
                    "第 {t} 刻施法编号、技能或参与者无效"
                ),
                Input::Move { who, pos } => ensure!(present(who) && valid(pos), "移动输入无效"),
                Input::Leave { who } => {
                    ensure!(present(who), "角色已离场");
                    here[who] = false;
                }
                Input::Mark { who, channel, ttl } => ensure!(
                    present(who) && (1..=4).contains(&channel) && (1..=600).contains(&ttl),
                    "印记输入无效"
                ),
                Input::Pause { id } | Input::Resume { id } | Input::Cancel { id } => {
                    ensure!(ids.contains(&id), "控制指向未开始的施法 #{id}")
                }
            }
        }
        Ok(())
    }
    pub fn resolve(&self) -> Result<Plan> {
        self.validate()?;
        let mut frames = vec![];
        let mut total = 0;
        for k in &self.skills {
            let source = k
                .pattern
                .as_ref()
                .map(|s| Effect::parse(&serde_json::to_vec(s)?))
                .transpose()?;
            let mut set = vec![
                ring(11, 0.47, 1., [0.9, 0.91, 1.], 0.4),
                burst(),
                ring(13, 0.43, 1., [1., 0.53, 0.17], 1.2),
            ];
            for age in 0..k.windup + k.life {
                let mut points = if age < k.windup {
                    let r = if k.kind == Kind::Nova { k.radius } else { 0.42 };
                    let n = if k.kind == Kind::Nova { 36 } else { 8 };
                    ring(n, r, 0.09, [1., 0.43, 0.15], age as f64 * 0.12)
                } else if let Some(e) = &source {
                    let t = (age - k.windup) % e.duration;
                    e.frame(t)?
                        .into_iter()
                        .map(|s| Site {
                            emitter: "move",
                            index: s.index,
                            dust: s.dust,
                            position: s.position,
                        })
                        .collect()
                } else {
                    trail(k, age - k.windup)
                };
                for (i, p) in points.iter_mut().enumerate() {
                    p.index = i as u32;
                }
                set.push(points);
            }
            let mut rows = vec![];
            for mut s in set {
                for (j, p) in s.iter_mut().enumerate() {
                    p.index = j as u32;
                }
                ensure!(
                    s.len() <= 192
                        && s.iter()
                            .map(|p| u64::from(p.dust.count.max(1)))
                            .sum::<u64>()
                            <= 255,
                    "{} 的单刻视觉超过 192 条或 255 颗",
                    k.name
                );
                total += s.len();
                ensure!(total <= 36000, "技能库视觉源超过 36000 点");
                let mut layers: Layers = Default::default();
                let contour = fidelity::Contour {
                    points: if k.kind == Kind::Nova { 10 } else { 4 },
                    ..Default::default()
                };
                for (i, ids) in fidelity::ranks(&s, contour).into_iter().enumerate() {
                    layers[i.div_ceil(2)].extend(ids.iter().map(|&j| s[j].clone()));
                }
                rows.push(layers);
            }
            frames.push(rows);
        }
        Ok(Plan {
            doc: self.clone(),
            revision: hash(&serde_json::to_vec(self)?),
            frames,
        })
    }
}
fn point(position: V, color: V, scale: f64) -> Point {
    Site {
        emitter: "melee",
        index: 0,
        position,
        dust: ParticleIR {
            role: Default::default(),
            kind: crate::particle::Kind::Dust,
            params: Default::default(),
            color,
            scale,
            count: 1,
            delta: [0.; 3],
            speed: 0.,
            force: false,
        },
    }
}
fn ring(n: usize, r: f64, y: f64, c: V, offset: f64) -> Vec<Point> {
    (0..n)
        .map(|j| {
            let (s, b) = libm::sincos(offset + std::f64::consts::TAU * j as f64 / n as f64);
            point(
                [r * s, y + if y > 0.2 { 0.24 * b } else { 0. }, r * b],
                if j % 5 == 0 { [1.; 3] } else { c },
                0.76,
            )
        })
        .collect()
}
fn burst() -> Vec<Point> {
    let mut out = ring(25, 1.27, 0.48, [0.18, 0.77, 1.], 0.);
    for j in 0..8 {
        let (x, z) = libm::sincos(j as f64 * 2.4);
        for i in 1..=5 {
            let f = i as f64 / 5.;
            out.push(point(
                [x * f, 0.38 + f * (0.9 + (j % 3) as f64 * 0.72), z * f],
                if i == 5 { [1.; 3] } else { [0.5, 0.95, 1.] },
                1. - f * 0.52,
            ));
        }
    }
    out
}
fn trail(k: &Ability, t: u32) -> Vec<Point> {
    if k.kind == Kind::Nova {
        return ring(
            56,
            k.radius * (0.32 + 0.68 * (t + 1) as f64 / k.life as f64),
            0.18,
            [1., 0.28, 0.08],
            0.07 * t as f64,
        );
    }
    let dash = k.kind == Kind::Dash;
    let mut out = vec![];
    for j in 0..16 {
        let f = j as f64 / 16.;
        let (s, c) = libm::sincos(f * 8. + t as f64 * 0.5);
        let r = if dash { 0.57 } else { 0.14 };
        out.push(point(
            [s * r, 1. + r * c, -f * 1.35],
            if j % 4 == 0 {
                [1.; 3]
            } else if dash {
                [0.69, 0.42, 1.]
            } else {
                [0.21, 0.8, 1.]
            },
            1. - f * 0.6,
        ));
    }
    out
}
impl Plan {
    /// Reuse compiled pattern frames while recording motion and cast inputs.
    /// A rejected gesture must never replace the last good preview.
    pub fn update(&mut self, next: &Melee) -> Result<Run> {
        if self.doc.skills != next.skills {
            let p = next.resolve()?;
            let run = p.simulate()?;
            *self = p;
            return Ok(run);
        }
        next.validate()?;
        let rev = hash(&serde_json::to_vec(next)?);
        let old = std::mem::replace(&mut self.doc, next.clone());
        let key = std::mem::replace(&mut self.revision, rev);
        let result = self.simulate();
        if result.is_err() {
            self.doc = old;
            self.revision = key;
        }
        result
    }
    pub fn tape(&self, r: &Run) -> Value {
        json!({"format":"mc-particle-replay","schema_version":1,"source":self.doc,"result":r.timeline()})
    }
}
