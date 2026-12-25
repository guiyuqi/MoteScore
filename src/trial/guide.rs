//! Correlate an occurrence with its own child, including repeated contacts.
//! Coverage is per track and tick. The count is shared by overlapping instances.
use super::*;
use crate::{
    anchor::{Pose, Region},
    flight::{V, add},
    skill::warning::Coverage,
};
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub lane: usize,
    pub skill: String,
    pub track: String,
    pub area: String,
    pub start: u32,
    pub lock: Option<u32>,
    pub strike: u32,
    pub end: u32,
    pub check: Option<u32>,
    pub position: V,
    pub yaw: f64,
    pub hit_position: Option<V>,
    pub hit_yaw: Option<f64>,
    pub drift: Option<f64>,
    pub turn: Option<f64>,
    pub tests: usize,
    pub hits: usize,
    pub status: &'static str,
    pub final_frame: Coverage,
}
pub struct Shape {
    pub pose: Pose,
    pub region: Region,
    pub points: Vec<(V, bool)>,
}
impl Plan {
    pub fn warning_shape(&self, lane: usize, id: &str, tick: u32) -> Option<Shape> {
        let l = self.score.lanes.get(lane)?;
        let doc = &l.plan.doc;
        let i = doc.warning_for(id)?;
        let age = l.age(tick)?;
        let j = l.jobs.get(age)?.iter().find(|j| j.track == i)?;
        let z = doc.area(id).ok()?;
        let pose = Pose {
            pos: add(l.origin, j.world([0., z.offset_y, 0.])),
            yaw: j.yaw,
        };
        Some(Shape {
            pose,
            region: z.region,
            points: j
                .marks
                .iter()
                .filter(|m| m.core)
                .map(|m| (add(m.pos, l.origin), m.hidden))
                .collect(),
        })
    }
    pub fn warning_checks(&self, run: &crate::accord::Run) -> Vec<Check> {
        let mut out = Vec::new();
        for (lane, l) in self.score.lanes.iter().enumerate() {
            let doc = &l.plan.doc;
            for (index, o) in l.run.occurrences.iter().enumerate() {
                let k = &doc.tracks[o.track];
                let Action::Warning(w) = &k.action else {
                    continue;
                };
                let area = doc.index(&w.area);
                let Action::Zone(z) = &doc.tracks[area].action else {
                    continue;
                };
                let strike = l.start + o.start + w.lead;
                let snapshot = z.pivot(&o.context);
                let zone = l.run.occurrences.iter().enumerate().find(|(_, a)| {
                    a.track == area
                        && a.context.parent_id == index + 1 + doc.training.instances as usize
                });
                let lock = self
                    .doc
                    .field
                    .as_ref()
                    .and_then(|f| f.space.bindings.get(&l.cue.skill))
                    .and_then(|v| v.get(&k.id))
                    .and_then(|v| v.lock)
                    .map(|u| l.start + o.start + u.min(w.lead));
                let mut tests = 0;
                let mut hits = 0;
                let pose = zone.map(|(n, a)| {
                    let mut pivot = z.pivot(&a.context);
                    for d in l.run.decisions.iter().filter(|d| d.occurrence == n) {
                        tests += 1;
                        hits += usize::from(d.verdict == crate::skill::Verdict::Hit);
                        pivot = d.pivot;
                    }
                    pivot
                });
                let drift = pose.map(|p| {
                    (0..3)
                        .map(|j| (p.pos[j] - snapshot.pos[j]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                });
                let turn = pose.map(|p| space::wrap(p.yaw - snapshot.yaw).abs());
                let check = zone.map(|(_, a)| l.start + a.start);
                let final_frame = run
                    .ticks
                    .get(strike as usize)
                    .and_then(|t| t.lanes.get(lane))
                    .and_then(|c| c.guides.get(&k.id))
                    .copied()
                    .unwrap_or_default();
                let status = if !k.enabled {
                    "预警隐藏"
                } else if o.end < o.start + w.lead {
                    "提前中断"
                } else if check.is_none() {
                    "未结算"
                } else if check != Some(strike) {
                    "时间偏差"
                } else if drift.is_some_and(|d| d > 1. / 64.) || turn.is_some_and(|d| d > 0.1) {
                    "位置偏差"
                } else if final_frame.missed > 0 {
                    "探测超限"
                } else if final_frame.minimum > final_frame.protected {
                    "保底不足"
                } else if final_frame.boundary == 0 {
                    "无预警采样"
                } else if final_frame.visible == 0 {
                    "边界不可见"
                } else {
                    "同步"
                };
                out.push(Check {
                    lane,
                    skill: l.cue.skill.clone(),
                    track: k.id.clone(),
                    area: w.area.clone(),
                    start: l.start + o.start,
                    lock,
                    strike,
                    end: l.start + o.end,
                    check,
                    position: add(snapshot.pos, l.origin),
                    yaw: snapshot.yaw,
                    hit_position: pose.map(|p| add(p.pos, l.origin)),
                    hit_yaw: pose.map(|p| p.yaw),
                    drift,
                    turn,
                    tests,
                    hits,
                    status,
                    final_frame,
                });
            }
        }
        out.sort_by_key(|c| c.strike);
        out
    }
}
