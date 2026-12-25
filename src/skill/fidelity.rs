//! Rank source points once, before styling. Each pass only contains the new
//! members of a level. Simulation and the pack writer consume the same lists.
use super::*;
use crate::{
    flight::{Frame, add},
    style::Role,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Static,
    Dynamic,
}
pub const LEVELS: [&str; 5] = ["极简", "低", "中", "高", "原始"];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Quality {
    pub mode: Mode,
    pub level: u8,
    pub adaptive: bool,
    pub requests: u32,
}
impl Default for Quality {
    fn default() -> Self {
        Self {
            mode: Mode::Dynamic,
            level: 4,
            adaptive: false,
            requests: 4096,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Contour {
    pub points: u8,
    pub priority: u8,
}
impl Default for Contour {
    fn default() -> Self {
        Self {
            points: 3,
            priority: 1,
        }
    }
}
pub(super) fn validate(s: &Skill) -> Result<()> {
    ensure!(
        s.quality
            .is_none_or(|q| q.level <= 4 && (1..=262144).contains(&q.requests)),
        "画质档位须为 0 到 4，请求上限须为 1 到 262144"
    );
    for k in &s.tracks {
        ensure!(
            k.contour.is_none_or(|c| matches!(
                k.action,
                Action::Visual { .. } | Action::Warning(_)
            ) && c.points <= 32
                && c.priority <= 3),
            "仅视觉轨可设置轮廓保底 0–32 和优先级 0–3"
        );
    }
    Ok(())
}
pub(super) fn adapt(c: &mut Content) {
    let pattern = |p: &mut Value| {
        if let Some(layers) = p["emitters"].as_array_mut() {
            for e in layers {
                if e["source"]["kind"] == "trajectory" && e["source"]["settings"].is_object() {
                    e["source"]["settings"]["adaptive"] = json!(true);
                }
            }
        }
    };
    match c {
        Content::Pattern { document } => pattern(document),
        Content::Scene { patterns, .. } => patterns.values_mut().for_each(pattern),
        _ => (),
    }
}

type Point = Site<'static>;
pub(crate) type Ranks = [Vec<usize>; 5];

fn dist2(p: &Point, q: &Point) -> f64 {
    (0..3)
        .map(|i| (p.position[i] - q.position[i]).powi(2))
        .sum()
}
/// Endpoints first. Then weighted farthest-point sampling preserves sharp
/// changes without depending on camera angle or the order of other layers.
fn progressive(p: &[Point], ids: &[usize]) -> Vec<usize> {
    if ids.len() < 3 {
        return ids.to_vec();
    }
    let mut rank = vec![ids[0], *ids.last().unwrap()];
    let mut best: Vec<_> = ids.iter().map(|&i| dist2(&p[i], &p[ids[0]])).collect();
    let mut weights = vec![1.; ids.len()];
    for (j, w) in ids.windows(3).enumerate() {
        let (a, b, c) = (&p[w[0]], &p[w[1]], &p[w[2]]);
        let x = dist2(a, b).sqrt();
        let y = dist2(c, b).sqrt();
        let bend = ((x + y).powi(2) - dist2(a, c)) / (2. * x * y).max(1e-12);
        let change = (0..3)
            .map(|i| (a.dust.color[i] - c.dust.color[i]).abs())
            .sum::<f64>();
        weights[j + 1] += bend.clamp(0., 2.) * 2. + change + (a.dust.scale - c.dust.scale).abs();
    }
    best[0] = -1.;
    while rank.len() < ids.len() {
        let last = *rank.last().unwrap();
        let mut pick = 0;
        let mut score = -1.;
        for (j, &i) in ids.iter().enumerate() {
            if i == last {
                best[j] = -1.;
            }
            best[j] = best[j].min(dist2(&p[i], &p[last]));
            let v = best[j] * weights[j];
            if v > score {
                score = v;
                pick = j;
            }
        }
        rank.push(ids[pick]);
    }
    rank
}
pub(crate) fn ranks(s: &[Point], c: Contour) -> Ranks {
    let mut bins: Ranks = Default::default();
    let mut start = 0;
    for layer in s.chunk_by(|a, b| a.index < b.index) {
        let ids = start..start + layer.len();
        start += layer.len();
        let mut core = vec![];
        let mut edge = vec![];
        let mut detail = vec![];
        let mut echo = vec![];
        for j in ids {
            match s[j].dust.role {
                Role::After => echo.push(j),
                Role::Spark => detail.push(j),
                Role::Edge => edge.push(j),
                _ => core.push(j),
            }
        }
        // A two-row ribbon has no dedicated centreline.
        if core.is_empty() {
            std::mem::swap(&mut core, &mut edge);
        }
        let mut tier = |v: &[usize], floor: usize, base: usize| {
            let min = floor.min(v.len());
            for (j, i) in progressive(s, v).into_iter().enumerate() {
                let l = if j < min {
                    0
                } else {
                    base + (j - min) * (5 - base) / (v.len() - min)
                };
                bins[l].push(i);
            }
        };
        let min = usize::from(c.points);
        tier(&core, min, 1);
        tier(&edge, 0, 2);
        tier(&detail, 0, 3);
        tier(&echo, 0, 3);
    }
    bins
}
pub(crate) fn passes(q: Quality) -> usize {
    usize::from(q.level) + 1
}
pub(crate) fn chunk(level: usize, q: Quality) -> usize {
    if level == 0 || q.mode == Mode::Static {
        256
    } else {
        4
    }
}
pub(crate) fn ordered(d: &Skill) -> Vec<usize> {
    let mut v: Vec<_> = d
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, k)| matches!(k.action, Action::Visual { .. } | Action::Warning(_)))
        .map(|(i, _)| i)
        .collect();
    v.sort_by_key(|&i| {
        (
            std::cmp::Reverse(d.tracks[i].contour.unwrap_or_default().priority),
            &d.tracks[i].id,
        )
    });
    v
}
#[derive(Default, Debug, Clone, Serialize)]
pub struct Load {
    pub source: u32,
    pub minimum: u32,
    pub min_requests: u32,
    pub protected: u32,
    pub missing: u32,
    pub reduced: u32,
    pub levels: [u32; 5],
}
pub(crate) struct Job {
    pub track: usize,
    pub age: usize,
    pub slot: usize,
    pub pos: V,
    pub yaw: f64,
    pub marks: Vec<warning::Mark>,
}
impl Job {
    pub fn world(&self, v: V) -> V {
        if self.yaw == 0. {
            add(self.pos, v)
        } else {
            crate::anchor::Pose {
                pos: self.pos,
                yaw: self.yaw,
            }
            .world(v)
        }
    }
}
pub(super) fn schedule(plan: &Plan, q: Quality, row: &mut Frame, jobs: &[Job]) -> Load {
    let mut l = Load {
        source: row.commands + row.dropped,
        minimum: row.commands + row.dropped,
        min_requests: row.requested,
        missing: u32::from(row.dropped > 0),
        ..Default::default()
    };
    let mut ready = vec![];
    for i in ordered(&plan.doc) {
        for j in jobs.iter().filter(|j| j.track == i) {
            let p = &plan.visuals[&i][j.age];
            if p.is_empty() {
                continue;
            }
            l.source += p.len() as u32;
            ready.push((j, plan.doc.tracks[i].styled(j.slot, p), false));
        }
    }
    for level in 0..passes(q) {
        for (job, points, blocked) in &mut ready {
            if *blocked {
                continue;
            }
            let ids = &plan.grades[&job.track][job.age][level];
            for part in ids.chunks(chunk(level, q)) {
                let n = part.len() as u32;
                let ask = part
                    .iter()
                    .map(|&i| points[i].dust.count.max(1))
                    .sum::<u32>();
                if level == 0 {
                    l.minimum += n;
                    l.min_requests += ask;
                }
                if row.commands + n > plan.doc.budget || row.requested + ask > q.requests {
                    if level == 0 || q.mode == Mode::Static {
                        l.missing += 1;
                        row.dropped += n;
                    }
                    *blocked = true;
                    break;
                }
                if level == 0 {
                    l.protected += 1;
                }
                row.commands += n;
                row.requested += ask;
                l.levels[level] += n;
                for &i in part {
                    let mut p = points[i].clone();
                    p.position = job.world(p.position);
                    row.sites.push(p);
                }
            }
        }
    }
    l.reduced = l.source.saturating_sub(row.commands);
    l
}
