//! Bake physical probes from material coordinates once, before visual selection.
//! Only deterministic motion participates. Client sprites are never queried.
use super::{
    CHILD_INDEX, Effect, Kind, MaterialSlot, Params, ParticleIR, SiteCounts, Vec3,
    array::{cross, dot},
    kinematics::{delta, norm},
};
use crate::trial::space::Obstacle;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
mod geometry;
pub mod independent;
pub mod surface;
use geometry::{add, basis, mul};
mod visuals;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Plane,
    Panel,
    Sphere,
    Box,
    Cylinder,
    Curve,
    Terrain,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Surface {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<surface::Design>,
    pub id: String,
    pub shape: Shape,
    #[serde(skip_serializing_if = "independent::Material::is_stone")]
    pub material: independent::Material,
    pub center: Vec3,
    pub normal: Vec3,
    pub half: Vec3,
    pub radius: f64,
    pub bind: Option<String>,
    pub anchor: Option<usize>,
    pub boxes: Vec<Obstacle>,
}
impl Default for Surface {
    fn default() -> Self {
        Self {
            design: None,
            id: "water".into(),
            shape: Shape::Plane,
            material: Default::default(),
            center: [0.; 3],
            normal: [0., 1., 0.],
            half: [1.; 3],
            radius: 1.,
            bind: None,
            anchor: None,
            boxes: vec![],
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    #[default]
    #[serde(alias = "enter")]
    Touch,
    Stay,
    Exit,
    Cross,
    Near,
    Closest,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Response {
    #[default]
    Pass,
    Bounce,
    Slide,
    Stick,
    Vanish,
    Tint,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Ripple,
    Splash,
    Spark,
    Flash,
    None,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub source: String,
    pub point: Option<usize>,
    pub surface: String,
    pub on: Trigger,
    pub start: u32,
    pub end: Option<u32>,
    pub near: f64,
    pub cooldown: u32,
    pub response: Response,
    pub gravity: f64,
    pub restitution: f64,
    pub friction: f64,
    pub bounces: u32,
    pub template: Option<String>,
    pub delay: u32,
    pub gain: f64,
    pub style: Style,
    pub count: u32,
    pub life: u32,
    pub radius: f64,
    pub color: Vec3,
    pub scale: f64,
    pub secondary: bool,
    pub inherit: f64,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            source: String::new(),
            point: None,
            surface: "water".into(),
            on: Trigger::Touch,
            start: 0,
            end: None,
            near: 0.25,
            cooldown: 4,
            response: Response::Pass,
            gravity: 0.026,
            restitution: 0.6,
            friction: 0.1,
            bounces: 3,
            template: None,
            delay: 0,
            gain: 0.,
            style: Style::Ripple,
            count: 6,
            life: 16,
            radius: 0.8,
            color: [0.45, 0.82, 1.],
            scale: 0.36,
            secondary: false,
            inherit: 0.,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Program {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simulation: Option<independent::Simulation>,
    pub surfaces: Vec<Surface>,
    pub rules: Vec<Rule>,
    pub budget: u32,
    pub max_events: u32,
    pub per_tick: u32,
    pub merge: f64,
}
impl Default for Program {
    fn default() -> Self {
        Self {
            surfaces: vec![],
            simulation: None,
            rules: vec![],
            budget: 0,
            max_events: 128,
            per_tick: 8,
            merge: 0.1,
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub tick: u32,
    pub fraction: f64,
    pub rule: usize,
    pub point: usize,
    pub position: Vec3,
    pub velocity: Vec3,
    pub normal: Vec3,
    pub strength: f64,
    pub accepted: bool,
}
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub hits: Vec<Hit>,
    pub tests: usize,
    pub merged: usize,
    pub limited: usize,
    pub emitted: usize,
    pub dropped: usize,
    pub over_budget: usize,
    pub secondary: usize,
    pub clipped: usize,
}
#[derive(Clone, Copy)]
pub(super) struct Dot {
    pub layer: usize,
    pub index: u32,
    pub position: Vec3,
    pub dust: ParticleIR,
}
pub(super) struct Plan {
    pub rows: Vec<Vec<Dot>>,
    pub material: HashMap<u32, Vec<MaterialSlot>>,
    pub cadence_locks: HashSet<(usize, u32)>,
    report: Report,
    simulation: Option<independent::Report>,
    program: Program,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Change {
    position: Option<Vec3>,
    tint: Option<Vec3>,
    hidden: bool,
}
pub(super) type Changes = HashMap<(usize, usize, u32), Change>;
impl Change {
    pub(super) fn apply(&self, point: &mut super::Site<'_>, offset: Vec3) -> Result<bool> {
        if self.hidden {
            return Ok(false);
        }
        if let Some(at) = self.position {
            point.position = delta(at, offset);
            validate_point(point.position, offset)?;
        }
        if let Some(c) = self.tint {
            point.dust.color = c;
        }
        Ok(true)
    }
}
fn validate_point(local: Vec3, offset: Vec3) -> Result<()> {
    ensure!(
        local
            .into_iter()
            .zip(offset)
            .all(|(x, d)| x.abs() <= 3e7 && (x + d).abs() <= 3e7),
        "接触点超出坐标范围"
    );
    Ok(())
}
struct Probe {
    layer: usize,
    point: usize,
}
impl Probe {
    fn at(&self, e: &Effect, t: u32) -> Vec3 {
        let r = &e.emitters[self.layer];
        super::kinematics::world(r, &e.parents, &e.offsets, 0, t)
            .0
            .point(r.local_point(t, self.point))
    }
}
fn idx(e: &Effect, id: &str) -> Result<usize> {
    e.emitters
        .iter()
        .position(|v| v.id == id)
        .with_context(|| format!("接触引用图层 {id} 未启用或不存在"))
}
impl Surface {
    fn origin(&self, e: &Effect, t: u32) -> Vec3 {
        if let Some(id) = &self.bind {
            let layer = idx(e, id).expect("validated contact anchor");
            let at = if let Some(point) = self.anchor {
                Probe { layer, point }.at(e, t)
            } else {
                e.layer_map(id, t).unwrap().point([0.; 3])
            };
            add(at, self.center)
        } else {
            self.center
        }
    }
}
impl Program {
    fn validate(&self, e: &Effect) -> Result<()> {
        ensure!(
            self.rules.len() <= 64
                && self.surfaces.len() <= 32
                && self.budget <= 16384
                && (1..=4096).contains(&self.max_events)
                && (1..=256).contains(&self.per_tick)
                && (0.0..=64.).contains(&self.merge),
            "接触预算或规则数量无效"
        );
        let mut ids = HashSet::new();
        let mut sources = HashSet::new();
        for s in &self.surfaces {
            ensure!(
                super::valid_id(&s.id)
                    && ids.insert(&s.id)
                    && s.center.iter().all(|x| x.abs() <= 3e7)
                    && s.normal.iter().all(|x| x.abs() <= 1e6)
                    && norm(s.normal) > 1e-8
                    && s.half.iter().all(|x| (0.001..=1e4).contains(x))
                    && (0.001..=1e4).contains(&s.radius),
                "交互面名称重复或尺寸、方向无效"
            );
            ensure!(
                s.boxes.len() <= 128
                    && s.boxes.iter().all(|b| b.valid() && b.solid)
                    && (s.shape != Shape::Terrain || !s.boxes.is_empty()),
                "交互地形需要有效的实体方块"
            );
            if let Some(d) = &s.design {
                d.validate(e, s)?;
                sources.insert(&d.source);
            }
            if let Some(id) = &s.bind {
                let i = idx(e, id)?;
                ensure!(
                    s.anchor
                        .is_none_or(|j| j < e.emitters[i].geometry.samples.len()),
                    "交互面绑定点不存在"
                );
                sources.insert(id);
            } else {
                ensure!(s.anchor.is_none(), "交互面缺少绑定层")
            }
        }
        let mut work = 0u64;
        let controls_motion = |r: &Rule| !matches!(r.response, Response::Pass | Response::Tint);
        for (i, rule) in self.rules.iter().enumerate() {
            if controls_motion(rule) {
                ensure!(
                    !self.rules[..i].iter().any(|prev| controls_motion(prev)
                        && prev.source == rule.source
                        && (prev.point == rule.point
                            || prev.point.is_none()
                            || rule.point.is_none())
                        && prev.start < rule.end.unwrap_or(e.duration)
                        && rule.start < prev.end.unwrap_or(e.duration)),
                    "同一点在重叠时段只能有一条运动或消失规则，其他规则可选穿过或染色"
                );
            }
            let s = self
                .surfaces
                .iter()
                .find(|s| s.id == rule.surface)
                .context("规则缺少交互面")?;
            let r = &e.emitters[idx(e, &rule.source)?];
            sources.insert(&rule.source);
            let n = r.geometry.samples.len();
            let end = rule.end.unwrap_or(e.duration);
            ensure!(
                n > 0
                    && rule.point.is_none_or(|i| i < n)
                    && r.path.is_none()
                    && r.show_source()
                    && !r.geometry.spray,
                "检测对象需要可计算的造型点，请选择可见的几何图层或骨架"
            );
            ensure!(
                rule.start < end
                    && end <= e.duration
                    && rule.delay <= 72000
                    && rule.cooldown <= 72000
                    && (0.0..=100.).contains(&rule.near),
                "接触时段、延迟、冷却或距离无效"
            );
            ensure!(
                (0.0..=1.).contains(&rule.gain)
                    && (0.0..=1.).contains(&rule.restitution)
                    && (0.0..=1.).contains(&rule.friction)
                    && (0.0..=10.).contains(&rule.gravity)
                    && rule.bounces <= 16
                    && (0.0..=1.).contains(&rule.inherit),
                "碰撞运动参数无效"
            );
            ensure!(
                (1..=128).contains(&rule.count)
                    && (1..=1200).contains(&rule.life)
                    && (0.001..=256.).contains(&rule.radius)
                    && (0.01..=4.).contains(&rule.scale)
                    && rule.color.iter().all(|c| (0.0..=1.).contains(c)),
                "接触视觉参数无效"
            );
            let points = if rule.point.is_some() { 1 } else { n };
            work += u64::from(end - rule.start) * points as u64 * s.boxes.len().max(1) as u64;
        }
        ensure!(
            work <= 2_000_000
                && e.counts.total <= 500_000
                && e.duration as usize * e.emitters.len() <= 1_000_000,
            "接触分析过大，请减少检测点、地形盒或时长"
        );
        for name in self.rules.iter().filter_map(|r| r.template.as_ref()) {
            idx(e, name)?;
            ensure!(
                !sources.contains(name),
                "接触模板不能同时作为检测来源或交互面挂点，避免循环"
            );
        }
        Ok(())
    }
}
struct Body {
    pos: Vec3,
    velocity: Vec3,
    left: u32,
}
impl Rule {
    fn mark(&self, change: &mut Change) {
        if self.response == Response::Vanish {
            change.hidden = true;
        } else {
            change.tint = Some(self.color);
        }
    }
    fn react(&self, body: &mut Body, n: Vec3) {
        let normal = mul(n, dot(body.velocity, n));
        let tangent = mul(delta(body.velocity, normal), 1. - self.friction);
        let bounce = self.response == Response::Bounce && body.left > 0;
        body.velocity = if bounce {
            delta(tangent, mul(normal, self.restitution))
        } else {
            tangent
        };
        body.left = body.left.saturating_sub(1);
        if self.response == Response::Stick {
            body.velocity = [0.; 3]
        }
    }
    fn evaluate(
        &self,
        e: &Effect,
        s: &Surface,
        number: usize,
        report: &mut Report,
        changes: &mut Changes,
    ) -> Result<()> {
        let layer = idx(e, &self.source)?;
        let r = &e.emitters[layer];
        let mut active = r.schedule.ticks();
        let birth = active.next().unwrap_or(0);
        let end = self.end.unwrap_or(e.duration).min(match r.schedule {
            super::Schedule::Repeating { end_tick, .. } => end_tick,
            _ => e.duration,
        });
        let range = self.point.map_or(0..r.geometry.samples.len(), |p| p..p + 1);
        for point in range {
            let probe = Probe { layer, point };
            let mut next = 0;
            let mut body = None::<Body>;
            let mut permanent = false;
            let start = self.start.max(birth + 1);
            for tick in start..end {
                let key = (layer, point, tick);
                if permanent {
                    self.mark(changes.entry(key).or_default());
                    continue;
                }
                // Animated surfaces integrate free motion in world space. Only
                // attached points are stored in the rotating local frame.
                let motion = s.moving_frame().then(|| surface::Motion::new(s, e, tick));
                let (a, b) = if motion.is_some() {
                    ([0.; 3], [0.; 3])
                } else {
                    (s.origin(e, tick - 1), s.origin(e, tick))
                };
                let (p, v) = if let Some(d) = &mut body {
                    if self.response == Response::Stick {
                        changes.entry(key).or_default().position =
                            Some(motion.map_or_else(|| add(b, d.pos), |m| m.b.point(d.pos)));
                        continue;
                    }
                    d.velocity[1] -= self.gravity;
                    (d.pos, d.velocity)
                } else {
                    let p = delta(probe.at(e, tick - 1), a);
                    (p, delta(delta(probe.at(e, tick), b), p))
                };
                report.tests += motion.map_or(1, |m| m.steps);
                ensure!(
                    report.tests <= 2_000_000,
                    "旋转交互面检测过多，请减少检测点或缩短时段"
                );
                let trigger = if body.is_some() {
                    Trigger::Touch
                } else {
                    self.on
                };
                let hit = match motion {
                    Some(m) => m.probe(s, p, v, trigger, self.near),
                    None => s.hit(p, v, trigger, self.near),
                };
                if let Some((fraction, local, normal)) = hit {
                    let position = add(add(a, mul(delta(b, a), fraction)), local);
                    let carrier = motion.map_or([0.; 3], |m| m.velocity(position, fraction));
                    let relative = delta(v, carrier);
                    let strength = dot(relative, normal).abs();
                    // Resting contacts still block penetration. They are not
                    // fresh impacts and must not emit sparks on every gravity step.
                    if tick >= next
                        && body.as_ref().is_none_or(|d| {
                            self.response == Response::Bounce && d.left > 0 && self.restitution > 0.
                        })
                    {
                        ensure!(
                            report.hits.len() < 65536,
                            "接触过多，请加长冷却或缩短检测时段"
                        );
                        report.hits.push(Hit {
                            tick,
                            fraction,
                            rule: number,
                            point,
                            position,
                            velocity: relative,
                            normal,
                            strength,
                            accepted: false,
                        });
                        next = tick + self.cooldown.max(1);
                    }
                    match self.response {
                        Response::Tint | Response::Vanish => permanent = true,
                        Response::Pass => {}
                        _ => {
                            let d = body.get_or_insert(Body {
                                pos: local,
                                velocity: v,
                                left: self.bounces,
                            });
                            d.pos = add(local, mul(normal, 1e-7));
                            d.velocity = relative;
                            self.react(d, normal);
                            if let Some(m) = motion {
                                if self.response == Response::Stick {
                                    d.pos = m.at(fraction).local(d.pos);
                                } else {
                                    let inherit = s.design.as_ref().unwrap().inherit;
                                    d.velocity = add(d.velocity, mul(carrier, inherit));
                                }
                            }
                            d.pos = add(d.pos, mul(d.velocity, 1. - fraction));
                        }
                    }
                } else if let Some(d) = &mut body {
                    d.pos = add(p, v)
                }
                if let Some(d) = &body {
                    changes.entry(key).or_default().position = Some(match motion {
                        Some(m) if self.response == Response::Stick => m.b.point(d.pos),
                        _ => add(b, d.pos),
                    });
                }
                if permanent {
                    self.mark(changes.entry(key).or_default());
                }
            }
        }
        Ok(())
    }
}
impl Effect {
    pub(super) fn prepare_contacts(&mut self, program: Program) -> Result<()> {
        program.validate(self)?;
        let mut report = Report::default();
        let mut changes = Changes::new();
        for (i, r) in program.rules.iter().enumerate() {
            let s = program.surfaces.iter().find(|s| s.id == r.surface).unwrap();
            r.evaluate(self, s, i, &mut report, &mut changes)?;
        }
        let mut material = HashMap::new();
        let mut rows = visuals::bake(self, &program, &mut report, &changes, &mut material)?;
        // A modified probe may be invisible on the authored schedule. A new
        // pulse there would still bind to the surface or vanish on contact.
        let mut cadence_locks = HashSet::new();
        for &(layer, _, tick) in changes.keys() {
            if self.emitters[layer].adaptive() {
                cadence_locks.insert((layer, tick));
            }
        }
        drop(changes);
        let simulation = if program.simulation.is_some()
            || program.surfaces.iter().any(|s| s.design.is_some())
        {
            let empty = independent::Simulation::default();
            Some(independent::bake(
                self,
                &program,
                program.simulation.as_ref().unwrap_or(&empty),
                &report,
                &mut rows,
            )?)
        } else {
            None
        };
        self.counts = SiteCounts {
            peak: rows.iter().map(Vec::len).max().unwrap_or_default(),
            events: rows.iter().filter(|r| !r.is_empty()).count(),
            total: rows.iter().map(Vec::len).sum(),
        };
        self.contacts = Some(Plan {
            material,
            cadence_locks,
            rows,
            report,
            simulation,
            program,
        });
        Ok(())
    }
    pub fn contact_report(&self) -> Option<&Report> {
        self.contacts.as_ref().map(|p| &p.report)
    }
    pub fn contact_surface(&self, i: usize, t: u32) -> Option<(&Surface, Vec3)> {
        if t >= self.duration {
            return None;
        }
        let s = self.contacts.as_ref()?.program.surfaces.get(i)?;
        Some((s, s.pose(self, t).center))
    }
    pub fn probe_position(&self, id: &str, point: usize, t: u32) -> Option<Vec3> {
        let layer = idx(self, id).ok()?;
        (point < self.emitters[layer].geometry.samples.len() && t < self.duration)
            .then(|| Probe { layer, point }.at(self, t))
    }
}
