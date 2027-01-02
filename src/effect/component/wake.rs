//! World-space accents triggered by solved group sockets. Decisions consume
//! motion samples only. Accents never become inputs to a second event.
use super::*;
use crate::effect::{Effect, PROTECTED_INDEX, ParticleIR};
use crate::{budget::Demand, particle::Kind};
use std::collections::HashMap;
mod render;
mod trigger;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub kind: String,
    pub members: Vec<String>,
    pub socket: Vec3,
    pub center: Vec3,
    pub radius: f64,
    pub angle: f64,
    pub start: u32,
    pub end: Option<u32>,
    pub cooldown: u32,
    pub limit: u32,
    pub first: bool,
    pub pattern: String,
    pub color: Vec3,
    pub size: f64,
    pub scale: f64,
    pub duration: u32,
    pub delay: u32,
    pub inherit: f64,
    pub points: u32,
    pub merge: f64,
    pub enabled: bool,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            id: "water".into(),
            kind: "plane".into(),
            members: vec![],
            socket: [0.; 3],
            center: [0.; 3],
            radius: 1.,
            angle: 45.,
            start: 0,
            end: None,
            cooldown: 12,
            limit: 16,
            first: false,
            pattern: "ring".into(),
            color: [0.5, 0.85, 1.],
            size: 1.2,
            scale: 0.6,
            duration: 20,
            delay: 0,
            inherit: 0.,
            points: 4,
            merge: 0.,
            enabled: true,
        }
    }
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: Vec3, w: f64) -> Vec3 {
    a.map(|x| x * w)
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn point(p: &motion::Placement, t: u32, offset: Vec3) -> Vec3 {
    let pose = p.at(t);
    pose.point(add(pose.pivot, offset))
}
fn roster(c: &Definition) -> impl Iterator<Item = (usize, &String)> {
    std::iter::once((0, &c.id)).chain(
        c.instances
            .iter()
            .enumerate()
            .filter(|(_, v)| v.enabled)
            .map(|(i, v)| (i + 1, &v.id)),
    )
}
impl Rule {
    fn check(&self, n: u32) -> Result<()> {
        ensure!((1..=72000).contains(&n), "时间轴越界");
        let end = self.end.unwrap_or(n - 1);
        ensure!(
            valid_id(&self.id)
                && matches!(
                    self.kind.as_str(),
                    "plane" | "near" | "arrive" | "enter" | "split" | "merge" | "turn"
                )
                && matches!(self.pattern.as_str(), "ring" | "star" | "splash" | "arc"),
            "未知运动事件、图案或名称无效"
        );
        ensure!(
            self.start <= end
                && end < n
                && self.cooldown <= 72000
                && (1..=128).contains(&self.limit)
                && self.delay <= 320
                && (1..=320).contains(&self.duration)
                && (1..=32).contains(&self.points),
            "事件时间、点数或次数越界"
        );
        ensure!(
            self.socket
                .iter()
                .chain(&self.center)
                .all(|x| x.abs() <= 64.)
                && (0.01..=64.).contains(&self.radius)
                && (0.0..=180.).contains(&self.angle)
                && (0.0..=16.).contains(&self.merge)
                && self.color.iter().all(|x| (0.0..=1.).contains(x))
                && (0.01..=16.).contains(&self.size)
                && (0.05..=4.).contains(&self.scale)
                && self.inherit.abs() <= 1.,
            "事件空间、颜色或继承参数越界"
        );
        Ok(())
    }
    fn select<'a>(&self, c: &'a Definition) -> Result<Vec<(usize, &'a String)>> {
        let rows = roster(c)
            .filter(|(_, v)| self.members.is_empty() || self.members.contains(v))
            .collect::<Vec<_>>();
        ensure!(
            !rows.is_empty()
                && (self.members.is_empty() || rows.len() == self.members.len())
                && rows.iter().map(|(_, v)| *v).collect::<BTreeSet<_>>().len() == rows.len(),
            "运动事件成员不存在、重复或已禁用"
        );
        Ok(rows)
    }
}
pub fn sockets(c: &Definition, n: u32, tick: u32, rule: &Rule) -> Result<Vec<(String, Vec3)>> {
    ensure!(tick < n, "挂点采样刻越界");
    let paths = motion::prepare(c, n)?;
    Ok(rule
        .select(c)?
        .into_iter()
        .map(|(i, k)| (k.clone(), point(&paths[i], tick, rule.socket)))
        .collect())
}
pub fn local_delta(c: &Definition, n: u32, tick: u32, member: &str, delta: Vec3) -> Result<Vec3> {
    ensure!(tick < n && valid_vec(delta), "挂点拖动越界");
    let (i, _) = roster(c)
        .find(|(_, k)| k.as_str() == member)
        .context("成员不存在")?;
    let pose = motion::prepare(c, n)?[i].at(tick);
    Ok(std::array::from_fn(|j| {
        let mut unit = [0.; 3];
        unit[j] = 1.;
        let axis = pose.vector(unit);
        dot(delta, axis) / dot(axis, axis).max(1e-14)
    }))
}
#[derive(Serialize)]
struct Hit {
    rule: String,
    tick: u32,
    fraction: f64,
    start: u32,
    end: u32,
    position: Vec3,
    velocity: Vec3,
    members: Vec<String>,
    points: u32,
    #[serde(skip)]
    index: usize,
}
struct Swap {
    site: usize,
    emitter: String,
    index: u32,
    at: Vec3,
    dust: ParticleIR,
}
#[derive(Default)]
pub(in crate::effect) struct Plan {
    pub costs: HashMap<String, Vec<(usize, u32, Demand)>>,
    changes: BTreeMap<u32, Vec<Swap>>,
    reports: BTreeMap<String, Value>,
}
#[derive(Default, Serialize)]
struct Stats {
    hits: Vec<Hit>,
    requested: u64,
    emitted: u64,
    merged: u32,
    suppressed: u32,
    frames: Vec<Value>,
}
impl Plan {
    // Moving a splash along with the wing is fine. A motion-only solver
    // may not move a contact to a different beat or lose an accent.
    pub(super) fn timing(&self) -> Value {
        let mut groups = serde_json::Map::new();
        for (id, report) in &self.reports {
            let hits = report["hits"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|h| {
                    (
                        &h["rule"],
                        &h["members"],
                        &h["tick"],
                        &h["start"],
                        &h["end"],
                        &h["points"],
                    )
                })
                .collect::<Vec<_>>();
            groups.insert(
                id.clone(),
                json!([hits, report["merged"], report["suppressed"]]),
            );
        }
        Value::Object(groups)
    }
    pub(in crate::effect) fn indices(&self, t: u32) -> impl Iterator<Item = usize> + '_ {
        self.changes.get(&t).into_iter().flatten().map(|s| s.site)
    }
    pub fn apply(&self, t: u32, sites: &mut [Site<'_>]) {
        if let Some(changes) = self.changes.get(&t) {
            for change in changes {
                if let Some(site) = sites.get_mut(change.site)
                    && site.emitter == change.emitter
                    && site.index == change.index
                {
                    site.position = change.at;
                    site.dust = change.dust;
                }
            }
        }
    }
    pub fn bake(d: &Value, fx: &Effect) -> Result<Self> {
        ensure!(
            fx.counts.total <= 250000 && fx.duration <= 4096,
            "运动事件最多 4096 刻、25 万发射点"
        );
        let mut out = Self::default();
        let mut work = 0usize;
        let groups = definitions(d)?;
        ensure!(
            groups.iter().map(|c| c.wakes.len()).sum::<usize>() <= 64,
            "作品最多 64 条运动事件规则"
        );
        for c in groups.iter().filter(|g| !g.wakes.is_empty()) {
            let mut stats = trigger::detect(c, fx, &mut work)?;
            render::allocate(d, c, fx, &mut stats, &mut out)?;
            out.reports
                .insert(c.id.clone(), serde_json::to_value(stats)?);
        }
        // Measure the material actually emitted, including its new lifetime.
        for t in 0..fx.duration {
            let mut sites = fx.raw_frame(t, false)?;
            out.apply(t, &mut sites);
            for site in sites {
                if !out.costs.contains_key(site.emitter) {
                    out.costs.insert(site.emitter.to_string(), Vec::new());
                }
                let runs = out.costs.get_mut(site.emitter).unwrap();
                let d: Demand = site.dust.into();
                if let Some((n, at, last)) = runs.last_mut()
                    && *at == t
                    && *last == d
                {
                    *n += 1;
                } else {
                    runs.push((1, t, d));
                }
            }
        }
        Ok(out)
    }
}
pub fn cached_report<'a>(fx: &'a Effect, id: &str) -> Option<&'a Value> {
    fx.wakes.as_ref()?.reports.get(id)
}
pub fn report(d: &Value, id: &str) -> Result<Value> {
    index(d, id)?;
    let fx = Effect::parse(&serde_json::to_vec(d)?)?;
    Ok(fx
        .wakes
        .as_ref()
        .and_then(|p| p.reports.get(id))
        .cloned()
        .unwrap_or_else(|| json!(Stats::default())))
}
