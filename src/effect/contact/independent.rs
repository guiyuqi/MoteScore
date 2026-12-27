//! Deterministic bodies born in effect space. Logical instances are independent
//! of the visual point stream, layer density, focus filtering and export LOD.
use super::{Effect, Style, Vec3};
use crate::effect::physics;
use serde::{Deserialize, Serialize};
mod paint;
mod solve;
pub(super) use solve::bake;

macro_rules! choices {
    ($name:ident, $first:ident $(, $next:ident)*) => {
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all="snake_case")]
        pub enum $name { #[default] $first, $($next),* }
    }
}
mod event;
pub use event::{
    Accent, Attach, Avoidance, Binding, Clip, ClipLayer, CurveEase, Detour, Direction, Encounter,
    EventGroup, EventPose, Facing, Glyph, GroupMotion, Guidance, GuidanceReport, GuideHeading,
    GuideTrack, Instance, InstanceEdit, LayerStats, PoseKey, Score, SpatialFrame, SpatialKey,
    SpatialShape, SpatialSuggestion, Tier, TravelMode, cluster,
};
choices!(Material, Stone, Water, Ice, Metal, Mud, Leaf, Shield);
choices!(Kind, Rain, Spark, Feather, Light);
choices!(Origin, World, Layer, Point, All, Array, Stream);
choices!(Action, Pass, Bounce, Slide, Stick, Vanish, Tint, Float);
choices!(Event, Born, Contact, Edge, Detach, Sleep, Expire, Limit);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Override {
    pub surface: String,
    pub action: Action,
    pub style: Style,
    pub restitution: f64,
    pub friction: f64,
    pub color: Vec3,
    pub count: u32,
    pub life: u32,
    pub radius: f64,
    pub children: u32,
    pub hold: u32,
}
impl Default for Override {
    fn default() -> Self {
        Self {
            surface: String::new(),
            action: Action::Pass,
            style: Style::None,
            restitution: 0.5,
            friction: 0.1,
            color: [0.55, 0.82, 1.],
            count: 4,
            life: 12,
            radius: 0.7,
            children: 0,
            hold: 0,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Emitter {
    pub source: String,
    pub origin: Origin,
    pub point: usize,
    pub kind: Kind,
    pub center: Vec3,
    pub half: Vec3,
    pub velocity: Vec3,
    pub spread: Vec3,
    pub start: u32,
    pub end: Option<u32>,
    pub interval: u32,
    pub count: u32,
    pub life: u32,
    pub seed: u64,
    pub radius: f64,
    pub mass: f64,
    pub gravity: f64,
    pub drag: f64,
    pub inherit: f64,
    pub color: Vec3,
    pub scale: f64,
    pub trail: u32,
    pub wind: Vec3,
    pub wind_end: Option<Vec3>,
    pub physics: physics::Program,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_ink: Option<crate::style::Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail_ink: Option<crate::style::Ink>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Binding>,
    pub overrides: Vec<Override>,
}
impl Default for Emitter {
    fn default() -> Self {
        Self {
            source: String::new(),
            origin: Origin::World,
            point: 0,
            kind: Kind::Rain,
            center: [0., 5., 0.],
            half: [0.; 3],
            velocity: [0., -0.1, 0.],
            spread: [0.; 3],
            start: 0,
            end: None,
            interval: 5,
            count: 1,
            life: 80,
            seed: 1,
            radius: 0.03,
            mass: 1.,
            gravity: 0.015,
            drag: 0.01,
            inherit: 0.,
            color: [0.55, 0.82, 1.],
            scale: 0.4,
            trail: 0,
            wind: [0.; 3],
            wind_end: None,
            physics: physics::Program::default(),
            body_ink: None,
            trail_ink: None,
            events: vec![],
            overrides: vec![],
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Simulation {
    pub emitters: Vec<Emitter>,
    pub max_live: u32,
    pub max_tests: u32,
    pub max_impacts: u32,
    pub max_depth: u32,
    pub visual_interval: u32,
    pub sleep: f64,
}
impl Default for Simulation {
    fn default() -> Self {
        Self {
            emitters: vec![],
            max_live: 512,
            max_tests: 200_000,
            max_impacts: 6,
            max_depth: 1,
            visual_interval: 1,
            sleep: 0.008,
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Sample {
    pub tick: u32,
    pub position: Vec3,
    pub velocity: Vec3,
    pub force: Vec3,
    pub sleeping: bool,
    pub visible: bool,
}
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Record {
    pub tick: u32,
    pub fraction: f64,
    pub event: Event,
    pub surface: Option<usize>,
    pub action: Option<Action>,
    pub position: Vec3,
    pub normal: Vec3,
    pub velocity: Vec3,
}
#[derive(Debug, Serialize)]
pub struct Track {
    pub id: usize,
    pub emitter: usize,
    pub parent: Option<usize>,
    pub depth: u32,
    pub birth: u32,
    pub life: u32,
    pub seed: u64,
    pub samples: Vec<Sample>,
    pub events: Vec<Record>,
}
impl Track {
    pub fn at(&self, t: u32) -> Option<&Sample> {
        self.samples.get(t.checked_sub(self.birth)? as usize)
    }
}
#[derive(Debug, Default, Serialize)]
pub struct Report {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub instances: Vec<Instance>,
    pub orphans: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<super::surface::Stats>,
    pub tracks: Vec<Track>,
    pub peak_live: usize,
    pub tests: usize,
    pub peak_tests: usize,
    pub peak_test_tick: usize,
    pub live_limited: usize,
    pub depth_limited: usize,
    pub step_limited: usize,
    pub event_limited: usize,
    pub interval_dropped: usize,
    pub budget_dropped: usize,
    pub trail_dropped: usize,
    pub key_dropped: usize,
    pub collisions: usize,
    pub sleeping: usize,
    pub emitted: usize,
    pub dropped: usize,
    pub limited: usize,
    pub merged: usize,
    pub clipped: usize,
    pub over_budget: usize,
}
impl Effect {
    pub fn simulation_report(&self) -> Option<&Report> {
        self.contacts.as_ref()?.program.simulation.as_ref()?;
        self.contacts.as_ref()?.simulation.as_ref()
    }
}

use super::{
    Program, Shape, Surface,
    geometry::{add, mul},
    idx,
};
use crate::effect::kinematics;
use anyhow::{Result, ensure};

impl Material {
    pub fn is_stone(&self) -> bool {
        *self == Self::Stone
    }
}
impl Emitter {
    pub fn response(&self, s: &Surface) -> Override {
        use Material::*;
        if let Some(r) = self.overrides.iter().find(|r| r.surface == s.id) {
            return r.clone();
        }
        let mut v = Override {
            surface: s.id.clone(),
            color: self.color,
            ..Default::default()
        };
        (v.action, v.style, v.restitution, v.friction) = match (self.kind, s.material) {
            (Kind::Rain, Water) => (Action::Vanish, Style::Ripple, 0., 0.),
            (Kind::Spark, Water) => (Action::Vanish, Style::Flash, 0., 0.),
            (Kind::Feather, Water) => (Action::Float, Style::Ripple, 0., 0.1),
            (Kind::Light, Water) => (Action::Pass, Style::Ripple, 0., 0.),
            (_, Shield) => {
                v.color = [0.4, 0.75, 1.];
                (Action::Bounce, Style::Flash, 0.95, 0.02)
            }
            (_, Mud) => (Action::Stick, Style::None, 0., 1.),
            (_, Ice) => (Action::Slide, Style::None, 0., 0.006),
            (_, Leaf) => (Action::Pass, Style::None, 0., 0.48),
            (Kind::Rain, Stone) if s.shape == Shape::Panel => {
                (Action::Slide, Style::None, 0., 0.05)
            }
            (Kind::Rain, Stone | Metal) => (Action::Vanish, Style::Splash, 0., 0.),
            (Kind::Feather, Stone | Metal) => (Action::Stick, Style::None, 0., 1.),
            (Kind::Light, Stone | Metal) => (Action::Bounce, Style::Flash, 0.78, 0.02),
            (Kind::Spark, Metal) => (Action::Bounce, Style::Spark, 0.78, 0.08),
            (Kind::Spark, Stone) => (Action::Bounce, Style::Spark, 0.48, 0.25),
        };
        v
    }
    fn anchor(&self, e: &Effect, layer: usize, t: u32, index: usize) -> Vec3 {
        if self.origin == Origin::World {
            return self.center;
        }
        let r = &e.emitters[layer];
        let n = r.geometry.samples.len().max(1);
        let map = kinematics::world(r, &e.parents, &e.offsets, (index / n) as u32, t).0;
        let pos = match self.origin {
            Origin::Layer => map.point([0.; 3]),
            Origin::Point => map.point(r.local_point(t, self.point)),
            Origin::All | Origin::Array => map.point(r.local_point(t, index % n)),
            Origin::Stream => e
                .launches(r, t, 1)
                .first()
                .map_or_else(|| map.point([0.; 3]), |p| p.0),
            Origin::World => unreachable!(),
        };
        add(pos, self.center)
    }
}
impl Effect {
    pub fn simulation_origin(&self, emitter: usize, t: u32) -> Option<Vec3> {
        if t >= self.duration {
            return None;
        }
        let cfg = self
            .contacts
            .as_ref()?
            .program
            .simulation
            .as_ref()?
            .emitters
            .get(emitter)?;
        Some(cfg.anchor(self, idx(self, &cfg.source).ok()?, t, 0))
    }
}
fn bounded(v: Vec3, low: f64, high: f64) -> bool {
    v.into_iter().all(|x| (low..=high).contains(&x))
}
impl Simulation {
    fn validate(&self, e: &Effect, p: &Program) -> Result<()> {
        ensure!(
            self.emitters.len() <= 64
                && (1..=4096).contains(&self.max_live)
                && (1..=2_000_000).contains(&self.max_tests)
                && (1..=16).contains(&self.max_impacts)
                && self.max_depth <= 3
                && (1..=60).contains(&self.visual_interval)
                && (0.0..=1.).contains(&self.sleep),
            "独立粒子预算无效"
        );
        let mut work = 0u64;
        for (i, cfg) in self.emitters.iter().enumerate() {
            let r = &e.emitters[idx(e, &cfg.source)?];
            let n = r.geometry.samples.len();
            ensure!(
                !p.rules
                    .iter()
                    .any(|rule| rule.template.as_ref() == Some(&cfg.source)),
                "物理源层不能用作触发模板"
            );
            match cfg.origin {
                Origin::All | Origin::Array | Origin::Point => ensure!(
                    n > 0
                        && !r.geometry.spray
                        && r.path.is_none()
                        && (cfg.origin != Origin::Point || cfg.point < n),
                    "造型锚点不存在或无法计算"
                ),
                Origin::Stream => ensure!(
                    r.stream.is_some()
                        && !self.emitters[..i]
                            .iter()
                            .any(|v| v.origin == Origin::Stream && v.source == cfg.source),
                    "接管发射需有已启用的图案发射器且只能接管一次"
                ),
                _ => (),
            }
            let end = cfg.end.unwrap_or(e.duration);
            ensure!(
                cfg.start < end
                    && end <= e.duration
                    && (1..=72000).contains(&cfg.interval)
                    && (1..=256).contains(&cfg.count)
                    && (1..=2400).contains(&cfg.life)
                    && cfg.trail <= 16,
                "发射区间、数量、寿命或拖尾无效"
            );
            let slots = match cfg.origin {
                Origin::Array => n as u64 * r.placement.copies() as u64,
                Origin::All => n as u64,
                _ => 1,
            };
            if cfg.origin == Origin::Stream {
                let stream = r.stream.as_ref().unwrap();
                work += (cfg.start..end)
                    .map(|t| stream.amount(t) as u64)
                    .sum::<u64>();
            } else {
                work += slots * cfg.count as u64 * (end - cfg.start).div_ceil(cfg.interval) as u64;
            }
            ensure!(
                work <= 65_536,
                "独立发射超过 65536 颗，请减少频率或阵列点数"
            );
            ensure!(
                bounded(cfg.center, -1e4, 1e4)
                    && bounded(cfg.half, 0., 1000.)
                    && bounded(cfg.velocity, -64., 64.)
                    && bounded(cfg.spread, 0., 64.)
                    && bounded(cfg.wind, -5., 5.)
                    && cfg.wind_end.is_none_or(|v| bounded(v, -5., 5.))
                    && bounded(cfg.color, 0., 1.)
                    && (0.01..=4.).contains(&cfg.scale)
                    && (0.0..=8.).contains(&cfg.radius)
                    && (0.01..=1000.).contains(&cfg.mass)
                    && (-5.0..=5.).contains(&cfg.gravity)
                    && (0.0..=1.).contains(&cfg.drag)
                    && (0.0..=1.).contains(&cfg.inherit),
                "独立粒子的空间、运动或外观参数无效"
            );
            ensure!(
                cfg.events.len() <= 16
                    && cfg
                        .body_ink
                        .iter()
                        .chain(&cfg.trail_ink)
                        .all(crate::style::Ink::valid),
                "独立粒子外观无效或绑定超过 16 条"
            );
            cfg.physics.validate(0)?;
            ensure!(cfg.overrides.len() <= p.surfaces.len(), "重复或缺失交互面");
            for (j, o) in cfg.overrides.iter().enumerate() {
                ensure!(
                    p.surfaces.iter().any(|s| s.id == o.surface)
                        && !cfg.overrides[..j].iter().any(|b| b.surface == o.surface)
                        && (0.0..=1.).contains(&o.restitution)
                        && (0.0..=1.).contains(&o.friction)
                        && (1..=64).contains(&o.count)
                        && (1..=240).contains(&o.life)
                        && (0.001..=64.).contains(&o.radius)
                        && o.children <= 12
                        && o.hold <= 240
                        && bounded(o.color, 0., 1.),
                    "交互面响应重复、引用失效或参数无效"
                );
            }
        }
        Ok(())
    }
}

pub(crate) fn has_events(doc: &serde_json::Value) -> bool {
    doc.pointer("/contacts/simulation/emitters")
        .and_then(|v| v.as_array())
        .is_some_and(|emitters| {
            emitters
                .iter()
                .any(|e| e["events"].as_array().is_some_and(|a| !a.is_empty()))
        })
}
