//! One marker per moving projectile. Both the preview and the pack consume
//! the same distance samples; live contact tests use the current game world.
use crate::{
    effect::{Effect, ParticleIR, Site},
    project::safe_id,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub mod ccd;
pub mod chain;
pub type V = [f64; 3];
pub const NAMES: [&str; 6] = ["灵矢", "追魂", "炎弹", "贯星", "回风", "断光"];
pub const IDS: [&str; 6] = ["arrow", "seeker", "ember", "pierce", "recall", "ray"];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    Line,
    Homing,
    Arc,
    Return,
    Bezier,
    Orbit,
    Ray,
}
impl Motion {
    pub const ALL: [Self; 7] = [
        Self::Line,
        Self::Homing,
        Self::Arc,
        Self::Return,
        Self::Bezier,
        Self::Orbit,
        Self::Ray,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Line => "直线",
            Self::Homing => "追踪",
            Self::Arc => "抛物线",
            Self::Return => "折返",
            Self::Bezier => "贝塞尔",
            Self::Orbit => "环绕发射",
            Self::Ray => "射线",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trail {
    World,
    Local,
    Off,
}
#[derive(Clone, Copy, Debug, Ord, PartialOrd, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Launch,
    Body,
    Trail,
    Hit,
    Block,
    End,
    Lost,
}
impl Event {
    pub const ALL: [Self; 7] = [
        Self::Launch,
        Self::Body,
        Self::Trail,
        Self::Hit,
        Self::Block,
        Self::End,
        Self::Lost,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Launch => "发射",
            Self::Body => "弹体",
            Self::Trail => "拖尾",
            Self::Hit => "命中实体",
            Self::Block => "撞击方块",
            Self::End => "到达终点",
            Self::Lost => "目标丢失",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Launch => "launch",
            Self::Body => "body",
            Self::Trail => "trail",
            Self::Hit => "hit",
            Self::Block => "block",
            Self::End => "end",
            Self::Lost => "lost",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Center offsets relative to the lane origin, not the feet.
    pub from: V,
    pub to: V,
    pub travel: u32,
}
impl Target {
    pub fn at(&self, t: u32) -> V {
        add(
            self.from,
            mul(
                sub(self.to, self.from),
                t.min(self.travel) as f64 / self.travel as f64,
            ),
        )
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp {
    pub pattern: String,
    pub tick: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    pub label: String,
    pub motion: Motion,
    pub offset: V,
    pub height: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub ticks: u32,
    pub speed: f64,
    pub accel: f64,
    pub gravity: f64,
    pub range: f64,
    pub turn: f64,
    pub curve: [V; 2],
    pub radius: f64,
    #[serde(default, skip_serializing_if = "ccd::Detection::standard")]
    pub detection: ccd::Detection,
    pub trail: Trail,
    pub spacing: f64,
    pub color: V,
    pub blocks: bool,
    pub max_hits: u32,
    /// Zero means at most once per target for the entire flight.
    pub cooldown: u32,
    pub targets: Vec<Target>,
    pub wall: Option<f64>,
    #[serde(default)]
    pub stamps: BTreeMap<Event, Stamp>,
    #[serde(default)]
    pub callbacks: BTreeMap<Event, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<chain::Link>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flight {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub shots: Vec<Shot>,
    pub interval: u32,
    pub rounds: u32,
    pub budget: u32,
    /// Embedded .mcfx.json documents keep all event assets portable.
    #[serde(default)]
    pub patterns: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "chain::Chain::standard")]
    pub chain: chain::Chain,
}
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub d: V,
    pub q: i32,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Move {
    pub steps: Vec<Step>,
    pub trails: Vec<(V, i32)>,
    pub tail: Vec<V>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Contact {
    pub slot: usize,
    pub event: Event,
    pub pos: V,
    pub victim: Option<usize>,
    #[serde(skip)]
    pub(crate) heading: V,
}
#[derive(Clone, Debug, Serialize, Default)]
pub struct Frame {
    #[serde(skip)]
    pub sweeps: Vec<ccd::Sweep>,
    pub probes: u32,
    pub block_tests: u32,
    pub candidates: u32,
    pub commands: u32,
    pub dropped: u32,
    pub requested: u32,
    pub active: u32,
    pub contacts: Vec<Contact>,
    #[serde(default, skip_serializing_if = "chain::Activity::empty")]
    pub chain: chain::Activity,
    #[serde(skip)]
    pub heads: Vec<(usize, V)>,
    #[serde(skip)]
    pub sites: Vec<Site<'static>>,
}
pub struct Playback {
    pub rows: Vec<Frame>,
    pub stats: Value,
    pub paths: Vec<Vec<V>>,
}
pub(crate) type Paint = BTreeMap<Event, Vec<Site<'static>>>;
pub(crate) struct Plan {
    pub moves: Vec<Move>,
    pub paint: Paint,
}
pub fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, s: f64) -> V {
    a.map(|x| x * s)
}
fn norm(v: V) -> f64 {
    libm::sqrt(v.iter().map(|x| x * x).sum())
}
fn rotate([x, y, z]: V, yaw: f64, pitch: f64) -> V {
    let (u, v) = libm::sincos(pitch.to_radians());
    let (s, c) = libm::sincos(yaw.to_radians());
    let forward = z * v + y * u;
    [x * c - s * forward, y * v - z * u, x * s + c * forward]
}
fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}
fn turn_toward([x, y, z]: V, yaw: &mut f64, pitch: &mut f64, turn: f64) {
    if x * x + y * y + z * z < 1e-12 {
        return;
    }
    let angle = |v: f64| (v * 100.).floor() / 100.;
    let diff =
        (angle(-libm::atan2(x, z).to_degrees()) - angle(*yaw) + 180.).rem_euclid(360.) - 180.;
    *yaw = angle(*yaw) + diff.clamp(-turn, turn);
    let pitch_to = angle(-libm::atan2(y, libm::sqrt(x * x + z * z)).to_degrees());
    *pitch = angle(*pitch) + (pitch_to - angle(*pitch)).clamp(-turn, turn);
}
impl Shot {
    pub fn preset(k: usize) -> Self {
        let mut s = Self {
            label: NAMES[k].into(),
            motion: Motion::Line,
            offset: [0., 0., -6.],
            height: 1.,
            yaw: 0.,
            pitch: 0.,
            ticks: 24,
            speed: 0.72,
            accel: 0.,
            gravity: 0.06,
            range: 13.,
            turn: 6.,
            curve: [[-3., 2., 4.], [3., 0., 7.]],
            radius: 0.55,
            detection: Default::default(),
            trail: Trail::World,
            spacing: 0.28,
            color: [
                [0.4, 0.86, 1.],
                [0.78, 0.45, 1.],
                [1., 0.37, 0.09],
                [1., 0.85, 0.4],
                [0.26, 1., 0.71],
                [1., 0.32, 0.49],
            ][k],
            blocks: true,
            max_hits: 1,
            cooldown: 0,
            targets: vec![],
            wall: Some(12.),
            stamps: BTreeMap::new(),
            callbacks: BTreeMap::new(),
            links: vec![],
        };
        let stationary = |z| Target {
            from: [0., 1., z],
            to: [0., 1., z],
            travel: 1,
        };
        match k {
            0 => {
                s.accel = 0.025;
                s.targets.push(stationary(10.));
            }
            1 => {
                s.motion = Motion::Homing;
                s.speed = 0.54;
                s.yaw = 21.;
                s.targets.push(Target {
                    from: [-1.8, 1., 9.5],
                    to: [1.6, 1.8, 10.],
                    travel: 20,
                });
            }
            2 => {
                s.motion = Motion::Arc;
                s.pitch = -43.;
                s.speed = 0.7;
                s.range = 18.;
                s.wall = None;
            }
            3 => {
                s.speed = 4.8;
                s.max_hits = 3;
                s.spacing = 0.32;
                s.targets = [3., 6.5, 10.].map(stationary).into();
            }
            4 => {
                s.motion = Motion::Return;
                s.range = 11.;
                s.wall = None;
                s.max_hits = 2;
                s.cooldown = 6;
                s.targets.push(stationary(5.));
            }
            _ => {
                s.motion = Motion::Ray;
                s.wall = Some(9.);
                s.spacing = 0.2;
                s.targets.push(stationary(11.));
            }
        }
        s
    }
    pub fn control(&self, v: V) -> V {
        rotate(v, self.yaw, self.pitch)
    }
    pub fn inverse_control(&self, v: V) -> V {
        rotate(rotate(v, -self.yaw, 0.), 0., -self.pitch)
    }
    // A virtual wall uses the same fixed-point grid as the training pack.
    // Include the bin immediately below an exact boundary. Repeated local
    // steps can end a few floating-point ulps short of that boundary.
    pub(crate) fn wall_units(z: f64) -> u32 {
        (z * 64.).ceil() as u32 - 1
    }
    fn wall_at(&self, pos: V) -> bool {
        self.wall
            .is_some_and(|z| pos[2] - self.offset[2] >= Self::wall_units(z) as f64 / 64. - 1e-6)
    }
    pub fn origin(&self) -> V {
        add(self.offset, [0., self.height, 0.])
    }
    fn check(&self) -> Result<()> {
        let vec = |v: V, max: f64| v.iter().all(|x| x.abs() <= max);
        ensure!(
            self.label.chars().count() <= 48
                && vec(self.offset, 96.)
                && (0.1..=8.).contains(&self.height)
                && self.yaw.abs() <= 180.
                && self.pitch.abs() <= 89.
                && (1..=160).contains(&self.ticks)
                && (0.05..=12.).contains(&self.speed)
                && self.accel.abs() <= 1.
                && (0.0..=2.).contains(&self.gravity)
                && (0.5..=48.).contains(&self.range)
                && (0.1..=180.).contains(&self.turn)
                && self.curve.iter().all(|v| vec(*v, 48.)),
            "飞行参数越界"
        );
        ensure!(
            (0.15..=2.).contains(&self.radius)
                && (0.12..=3.).contains(&self.spacing)
                && self.color.iter().all(|x| (0.0..=1.).contains(x))
                && (1..=8).contains(&self.max_hits)
                && self.cooldown <= 160
                && self.wall.is_none_or(|z| (0.25..=64.).contains(&z))
                && self.targets.len() <= 8
                && self
                    .targets
                    .iter()
                    .all(|d| vec(d.from, 64.) && vec(d.to, 64.) && (1..=160).contains(&d.travel)),
            "拖尾、判定或靶标参数无效"
        );
        ensure!(
            self.callbacks
                .iter()
                .all(|(k, v)| !matches!(k, Event::Body | Event::Trail)
                    && crate::scene::runtime::valid_function(v)),
            "回调须为合法的外部函数 ID"
        );
        Ok(())
    }
    /// Coordinates in the horizontal launch frame. Homing uses its own
    /// mutable yaw/pitch. Curved paths are baked into local deltas.
    pub(crate) fn delta(&self, t: u32) -> V {
        let age = t as f64;
        let n = self.ticks as f64;
        let speed = (self.speed + self.accel * age).clamp(0., 12.);
        let diff = |f: &dyn Fn(f64) -> V| sub(f((age + 1.) / n), f(age / n));
        let v = match self.motion {
            Motion::Homing => return [0., 0., speed],
            Motion::Ray => [0., 0., self.range],
            Motion::Arc => {
                let mut d = rotate([0., 0., speed], 0., self.pitch);
                d[1] -= self.gravity * (age + 0.5);
                return rotate(d, self.yaw, 0.);
            }
            Motion::Bezier => diff(&|u| {
                let [a, b] = self.curve;
                add(
                    add(
                        mul(a, 3. * (1. - u).powi(2) * u),
                        mul(b, 3. * (1. - u) * u * u),
                    ),
                    [0., 0., self.range * u.powi(3)],
                )
            }),
            Motion::Return => diff(&|u| [0., 0., self.range * libm::sin(u * std::f64::consts::PI)]),
            Motion::Orbit if age < (n / 2.).floor() => {
                let orbit = |a: f64| {
                    let (s, c) = libm::sincos(std::f64::consts::TAU * a / (n / 2.).floor());
                    [1.2 * (c - 1.), 0., 1.2 * s]
                };
                sub(orbit(age + 1.), orbit(age))
            }
            _ => [0., 0., speed],
        };
        rotate(v, self.yaw, self.pitch)
    }
    fn route(&self) -> Result<Vec<Move>> {
        let mut moves = vec![];
        let mut distance = 0.;
        let mut next = self.spacing;
        use ccd::Q;
        let bounded = !matches!(self.motion, Motion::Return | Motion::Bezier | Motion::Orbit);
        for t in 0..self.ticks {
            let v = self.delta(t);
            let len = norm(v);
            let travel = if bounded {
                len.min((self.range - distance).max(0.))
            } else {
                len
            };
            let dir = if len == 0. { [0.; 3] } else { mul(v, 1. / len) };
            let mut m = Move::default();
            // Physics always runs on the same chord. Separate world-space
            // stamps retain their residual distance across ticks.
            let steps = (travel * 8.).ceil().max(1.) as i32;
            ensure!(steps <= 480, "单刻飞行过远，请缩短射线");
            for i in 1..=steps {
                let q = (i * Q + steps / 2) / steps;
                m.steps.push(Step {
                    d: mul(dir, travel * i as f64 / steps as f64).map(round6),
                    q,
                });
            }
            while self.trail == Trail::World && next <= distance + travel + 1e-8 {
                let v = (next - distance).min(travel);
                m.trails.push((
                    mul(dir, v).map(round6),
                    (v / travel * Q as f64 + 1e-8).floor() as i32,
                ));
                next += self.spacing;
            }
            distance += travel;
            if self.trail == Trail::Local {
                for j in 1..=6 {
                    let d = self.spacing * j as f64;
                    if d <= distance + 1e-8 {
                        m.tail.push(mul(dir, -d));
                    }
                }
            }
            moves.push(m);
            if (bounded && distance + 1e-8 >= self.range) || self.motion == Motion::Ray {
                break;
            }
        }
        Ok(moves)
    }
    fn paint(&self, patterns: &BTreeMap<String, Value>) -> Result<Paint> {
        let mut out = Paint::new();
        for event in Event::ALL {
            let mut sites = vec![];
            if let Some(stamp) = self.stamps.get(&event) {
                let raw = patterns.get(&stamp.pattern).context("缺少引用的 Pattern")?;
                let fx = Effect::parse(&serde_json::to_vec(raw)?)?;
                ensure!(
                    fx.version == "1.21.8" && stamp.tick < fx.duration,
                    "Pattern 需为 1.21.8 且采样刻有效"
                );
                for p in fx.frame(stamp.tick)? {
                    ensure!(
                        p.position.iter().all(|v| v.abs() <= 64.) && p.dust.count <= 128,
                        "事件 Pattern 范围或单点请求过大"
                    );
                    sites.push(Site {
                        emitter: event.key(),
                        index: p.index,
                        position: p.position,
                        dust: p.dust,
                    });
                }
                let limit = if event == Event::Trail { 8 } else { 128 };
                ensure!(
                    !sites.is_empty() && sites.len() <= limit,
                    "{}的 Pattern 采样帧应有 1 至 {limit} 点",
                    event.title()
                );
            } else {
                let (n, r, size, color) = match event {
                    Event::Body => (1, 0., 1.35, self.color),
                    Event::Trail => (1, 0., 0.63, self.color),
                    Event::Launch => (6, 0.19, 0.74, self.color),
                    Event::Hit => (14, 0.44, 1., [1., 0.93, 0.68]),
                    Event::Block => (12, 0.42, 0.95, [1., 0.55, 0.29]),
                    Event::Lost => (5, 0.23, 0.7, [0.62, 0.68, 0.75]),
                    Event::End => (6, 0.25, 0.72, self.color),
                };
                for i in 0..n {
                    let (s, c) = libm::sincos(i as f64 * 2.39996323);
                    let k = r * (0.45 + 0.55 * (i % 3) as f64 / 2.);
                    sites.push(Site {
                        emitter: event.key(),
                        index: i,
                        position: [k * c, k * s, k * ((i % 3) as f64 - 1.) * 0.6],
                        dust: ParticleIR {
                            role: Default::default(),
                            kind: crate::particle::Kind::Dust,
                            params: Default::default(),
                            color,
                            scale: size,
                            count: 1,
                            delta: [0.; 3],
                            speed: 0.,
                            force: false,
                        },
                    });
                }
            }
            out.insert(event, sites);
        }
        Ok(out)
    }
}

impl Flight {
    pub fn preset(k: usize) -> Self {
        Self {
            format: "mc-particle-flight".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            id: IDS[k].into(),
            label: NAMES[k].into(),
            shots: vec![Shot::preset(k)],
            interval: 30,
            rounds: 1,
            budget: 640,
            patterns: BTreeMap::new(),
            chain: Default::default(),
        }
    }
    pub fn group(count: usize, stress: bool) -> Self {
        let mut doc = Self::preset(0);
        doc.id = if stress {
            format!("range{count}")
        } else {
            "volley".into()
        };
        doc.label = if stress {
            format!("流矢 · {count} 路耐久")
        } else {
            "实战基础特效合集Ⅲ · 流矢".into()
        };
        doc.rounds = if stress { 40 } else { 1 };
        doc.shots = (0..count)
            .map(|i| {
                let mut s = Shot::preset(i % 6);
                s.offset[0] =
                    (i as f64 - (count - 1) as f64 * 0.5) * if count > 8 { 2.2 } else { 4.6 };
                s
            })
            .collect();
        doc
    }
    pub fn period(&self) -> u32 {
        self.shots
            .iter()
            .map(|s| s.ticks.saturating_add(self.chain.tail(&s.links)))
            .max()
            .unwrap_or(1)
            .max(self.interval)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 2 << 20, "飞行作品不能超过 2 MiB");
        let doc: Self = serde_json::from_slice(bytes)?;
        doc.plans()?;
        chain::Tree::build(&doc)?;
        Ok(doc)
    }
    pub(crate) fn plans(&self) -> Result<Vec<Plan>> {
        ensure!(
            self.format == "mc-particle-flight"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8"
                && safe_id(&self.id)
                && self.label.chars().count() <= 80
                && (1..=16).contains(&self.shots.len())
                && (1..=2048).contains(&self.budget)
                && (1..=200).contains(&self.interval)
                && (1..=80).contains(&self.rounds)
                && self.period().saturating_mul(self.rounds) <= 2300,
            "无效飞行作品，最多 16 路、2300 t"
        );
        ensure!(
            self.patterns.len() <= 32
                && self.patterns.keys().all(|id| safe_id(id))
                && serde_json::to_vec_pretty(self)?.len() <= 2 << 20,
            "Pattern 名称、数量或文档大小超限"
        );
        let mut plans = vec![];
        for s in &self.shots {
            s.check()?;
            plans.push(Plan {
                moves: s.route()?,
                paint: s.paint(&self.patterns)?,
            });
        }
        for t in 0..self.period() as usize {
            let probes = plans
                .iter()
                .filter_map(|p| p.moves.get(t))
                .map(|m| m.steps.len())
                .sum::<usize>();
            ensure!(
                probes <= 880,
                "第 {t} t 合计 {probes} 次分段检测，请降低速度或并发"
            );
        }
        Ok(plans)
    }
    pub fn simulate(&self) -> Result<Playback> {
        self.evaluate(&self.plans()?, &chain::Tree::build(self)?)
    }
    pub(crate) fn evaluate(&self, plans: &[Plan], tree: &chain::Tree) -> Result<Playback> {
        self.evaluate_until(plans, tree, &[], None)
    }
    pub(crate) fn with_exits(
        &self,
        exits: &[u32],
        launch: crate::trial::space::Launch,
    ) -> Result<Playback> {
        self.evaluate_until(
            &self.plans()?,
            &chain::Tree::build(self)?,
            exits,
            Some(launch),
        )
    }
    fn evaluate_until(
        &self,
        plans: &[Plan],
        tree: &chain::Tree,
        exits: &[u32],
        launch: Option<crate::trial::space::Launch<'_>>,
    ) -> Result<Playback> {
        let period = self.period();
        let mut rows = vec![Frame::default(); period as usize];
        let mut paths = vec![];
        let mut events = BTreeMap::new();
        for (slot, (s, plan)) in self.shots.iter().zip(plans).enumerate() {
            let mut pos = s.origin();
            let (mut yaw, mut pitch) = (s.yaw, s.pitch);
            let mut path = vec![pos];
            let mut count = 0;
            let mut last = vec![None; s.targets.len()];
            'flight: for (age, m) in plan.moves.iter().enumerate() {
                let row = &mut rows[age];
                row.active += 1;
                let heading = std::cell::Cell::new(if s.motion == Motion::Homing {
                    rotate([0., 0., 1.], yaw, pitch)
                } else {
                    s.delta(age as u32)
                });
                let mut draw = |kind: Event, at: V, victim: Option<usize>| {
                    if !matches!(kind, Event::Body | Event::Trail) {
                        row.contacts.push(Contact {
                            slot: slot + 1,
                            event: kind,
                            pos: at,
                            victim,
                            heading: heading.get(),
                        });
                        *events.entry(kind.key()).or_insert(0u32) += self.rounds;
                    }
                    let sites = &plan.paint[&kind];
                    if row.commands + sites.len() as u32 > self.budget {
                        row.dropped += sites.len() as u32;
                        return;
                    }
                    for site in sites {
                        let mut p = site.clone();
                        p.position = add(at, p.position);
                        row.requested += p.dust.count.max(1);
                        row.commands += 1;
                        row.sites.push(p);
                    }
                };
                if age == 0 {
                    draw(Event::Launch, pos, None);
                }
                let sample = |i: usize, d: &Target| match &launch {
                    Some(l) => add(
                        sub(l.stage.feet(i, l.tick + age as u32), l.from),
                        [0., 1., 0.],
                    ),
                    None => d.at(age as u32),
                };
                let dynamic = s.motion == Motion::Homing;
                if dynamic {
                    let Some(d) = s
                        .targets
                        .first()
                        .filter(|_| exits.first().is_none_or(|t| (age as u32) < *t))
                    else {
                        draw(Event::Lost, pos, None);
                        break;
                    };
                    let diff = sub(add(s.offset, sample(0, d)), pos);
                    if norm(diff) > 64. {
                        draw(Event::Lost, pos, None);
                        break;
                    }
                    turn_toward(diff, &mut yaw, &mut pitch, s.turn);
                }
                let vector = |d| if dynamic { rotate(d, yaw, pitch) } else { d };
                let start = pos;
                let delta = vector(m.steps.last().unwrap().d);
                heading.set(delta);
                let end = add(start, delta);
                let mut sweep = ccd::Sweep {
                    slot: slot + 1,
                    from: start,
                    to: end,
                    radius: s.radius,
                    detection: s.detection,
                    steps: 0,
                    blocks: 0,
                    wall: None,
                    stop: ccd::Q,
                    pairs: vec![],
                };
                for step in &m.steps {
                    let p = add(start, vector(step.d));
                    sweep.steps += 1;
                    if s.blocks {
                        sweep.blocks += 1;
                        let blocked = match &launch {
                            Some(l) => l
                                .stage
                                .field
                                .space
                                .solid(l.stage.world(add(l.from, p)))
                                .is_some(),
                            None => p[1] - s.offset[1] < -0.000001 || s.wall_at(p),
                        };
                        if blocked {
                            sweep.wall = Some(step.q);
                            break;
                        }
                    }
                }
                row.probes += sweep.steps;
                row.block_tests += sweep.blocks;
                for (i, target) in s.targets.iter().enumerate() {
                    if exits.get(i).is_some_and(|t| age as u32 >= *t) {
                        continue;
                    }
                    let now = add(s.offset, sample(i, target));
                    let (shape, blink) = launch.as_ref().map_or((ccd::Hurt::Point, false), |l| {
                        let a = &l.stage.field.actors[l.stage.targets[i]];
                        (a.hurt, a.blinks(l.stage.input.tick + l.tick + age as u32))
                    });
                    let prior = if age == 0 || blink {
                        now
                    } else {
                        add(
                            s.offset,
                            match &launch {
                                Some(l) => add(
                                    sub(l.stage.feet(i, l.tick + age as u32 - 1), l.from),
                                    [0., 1., 0.],
                                ),
                                None => target.at(age as u32 - 1),
                            },
                        )
                    };
                    let entry = ccd::entry(start, end, prior, now, shape, s.radius, s.detection);
                    sweep.pairs.push(ccd::Pair {
                        target: i + 1,
                        actor: launch.as_ref().map(|l| l.stage.targets[i]),
                        now,
                        prior,
                        shape,
                        blink,
                        entry,
                        result: "miss",
                    });
                }
                sweep.pairs.sort_by_key(|p| p.entry.unwrap_or(ccd::Q + 1));
                let mut stopped = false;
                for pair in &mut sweep.pairs {
                    let Some(q) = pair.entry else { continue };
                    if sweep.wall.is_some_and(|w| q >= w) {
                        pair.result = "blocked";
                        continue;
                    }
                    if stopped {
                        pair.result = "limit";
                        continue;
                    }
                    row.candidates += 1;
                    let i = pair.target - 1;
                    if last[i].is_some_and(|v| s.cooldown == 0 || age as u32 - v < s.cooldown) {
                        pair.result = "cooldown";
                        continue;
                    }
                    pair.result = "hit";
                    last[i] = Some(age as u32);
                    count += 1;
                    pos = ccd::at(start, end, q);
                    draw(Event::Hit, pos, Some(i + 1));
                    if count >= s.max_hits {
                        sweep.stop = q;
                        stopped = true
                    }
                }
                if !stopped {
                    sweep.stop = sweep.wall.unwrap_or(ccd::Q);
                    pos = if sweep.wall.is_some() {
                        add(start, vector(m.steps[sweep.steps as usize - 1].d))
                    } else {
                        end
                    };
                    if sweep.wall.is_some() {
                        draw(Event::Block, pos, None);
                        stopped = true;
                    }
                }
                for &(d, q) in &m.trails {
                    if !stopped || q < sweep.stop {
                        draw(Event::Trail, add(start, vector(d)), None)
                    }
                }
                path.extend(
                    m.steps
                        .iter()
                        .filter(|p| p.q < sweep.stop)
                        .map(|p| add(start, vector(p.d))),
                );
                path.push(pos);
                row.sweeps.push(sweep);
                if stopped {
                    break 'flight;
                }
                if age + 1 == plan.moves.len() {
                    draw(Event::End, pos, None);
                    break;
                }
                for &d in &m.tail {
                    draw(Event::Trail, add(pos, vector(d)), None);
                }
                draw(Event::Body, pos, None);
                row.heads.push((slot, pos));
            }
            paths.push(path);
        }
        let chain = tree.play(self, &mut rows)?;
        let total = |get: fn(&Frame) -> u32| rows.iter().map(get).sum::<u32>() * self.rounds;
        let peak = |get: fn(&Frame) -> u32| rows.iter().map(get).max().unwrap_or(0);
        let mut stats = json!({"id":self.id,"instances":self.shots.len(),"duration_ticks":period*self.rounds,"rounds":self.rounds,
            "period":period,"launches":self.shots.len()*self.rounds as usize,"peak_instances":peak(|r|r.active),
            "particle_commands":total(|r|r.commands),"peak_sites":peak(|r|r.commands),"requested_particles":total(|r|r.requested),"peak_requested":peak(|r|r.requested),
            "dropped_sites":total(|r|r.dropped),"probes":total(|r|r.probes),"peak_probes":peak(|r|r.probes),
            "block_tests":total(|r|r.block_tests),"candidates":total(|r|r.candidates),"peak_candidates":peak(|r|r.candidates),"events":events});
        if !tree.nodes.is_empty() {
            stats["chain"] = chain;
        }
        Ok(Playback { rows, paths, stats })
    }
}
