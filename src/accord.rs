//! Complete skills on a shared rehearsal clock. The authored document keeps
//! source identities; evaluation freezes assets before resolving event links.
pub mod demo;
use crate::{
    flight::{Frame, Playback, V, add},
    pack::hash,
    project::{Project, safe_id},
    skill::{
        self, Signal, Skill,
        fidelity::{self, Job, Quality},
    },
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    Independent,
    Ordered,
    Fair,
}
impl Policy {
    pub const ALL: [Self; 3] = [Self::Independent, Self::Ordered, Self::Fair];
    pub fn title(self) -> &'static str {
        match self {
            Self::Independent => "独立原始",
            Self::Ordered => "0.27 顺序共享",
            Self::Fair => "智能调度",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub cue: String,
    pub track: String,
    pub signal: Signal,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub id: String,
    pub skill: String,
    pub start: u32,
    pub offset: V,
    pub yaw: i32,
    pub priority: u8,
    pub boost: Option<[u32; 2]>,
    pub power: Option<u32>,
    pub enabled: bool,
    pub locked: bool,
    pub after: Option<Link>,
}
impl Cue {
    pub fn new(id: &str, skill: &str, start: u32, x: f64) -> Self {
        Self {
            id: id.into(),
            skill: skill.into(),
            start,
            offset: [x, 0., 0.],
            yaw: 0,
            priority: 2,
            boost: None,
            power: None,
            enabled: true,
            locked: true,
            after: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accord {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub policy: Policy,
    pub commands: u32,
    pub requests: u32,
    pub hold: u32,
    pub auto: bool,
    pub skills: BTreeMap<String, Skill>,
    pub cues: Vec<Cue>,
}
pub struct Lane {
    pub cue: Cue,
    pub start: u32,
    pub end: u32,
    pub origin: V,
    pub plan: skill::Plan,
    pub run: skill::Run,
    pub(crate) jobs: Vec<Vec<Job>>,
}
impl Lane {
    pub fn age(&self, t: u32) -> Option<usize> {
        (self.start..self.end)
            .contains(&t)
            .then(|| ((t - self.start) % self.plan.period) as usize)
    }
    fn priority(&self, t: u32) -> u8 {
        if let (Some([a, b]), Some(age)) = (self.cue.boost, self.age(t))
            && (a..=b).contains(&(age as u32))
        {
            4
        } else {
            self.cue.priority
        }
    }
}
pub struct Plan {
    pub doc: Accord,
    pub lanes: Vec<Lane>,
    pub duration: u32,
    pub revision: String,
    pub baked: bool,
    pub(crate) field_order: Option<Vec<(String, u8)>>,
}
#[derive(Clone, Default, Debug, Serialize)]
pub struct Cost {
    pub commands: u32,
    pub requests: u32,
    pub minimum: u32,
    pub min_requests: u32,
    pub demand: u32,
    pub wanted: u32,
    pub levels: [u32; 5],
    pub missing: u32,
    pub detail_cuts: u32,
    pub tracks: BTreeMap<String, u32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub guides: BTreeMap<String, skill::warning::Coverage>,
}
#[derive(Clone, Default, Serialize)]
pub struct Tick {
    pub lanes: Vec<Cost>,
    pub demand: u32,
    pub wanted: u32,
    pub minimum: u32,
    pub min_requests: u32,
    pub missing: u32,
}
pub struct Run {
    pub playback: Playback,
    pub ticks: Vec<Tick>,
}
impl Run {
    pub fn timeline(&self) -> Value {
        let mut s = self.playback.stats.clone();
        s["ticks"] = json!(self.playback.rows);
        s["allocation"] = json!(self.ticks);
        s
    }
}
impl Accord {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 16 << 20, "战斗工程超过 16 MiB");
        let doc: Self = serde_json::from_slice(bytes)?;
        doc.validate()?;
        Ok(doc)
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mc-particle-accord"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8"
                && safe_id(&self.id)
                && !self.label.trim().is_empty()
                && self.label.len() <= 180,
            "无效的联合工程或版本"
        );
        ensure!(
            (1..=16).contains(&self.cues.len())
                && self.skills.len() <= 32
                && (1..=16384).contains(&self.commands)
                && (1..=2097152).contains(&self.requests)
                && (1..=8).contains(&self.hold),
            "需要 1–16 个片段、合法预算和 1–8 刻轮换间隔"
        );
        let mut ids = BTreeSet::new();
        for (id, s) in &self.skills {
            ensure!(id == &s.id && safe_id(id), "素材 ID 不符");
        }
        for k in &self.cues {
            ensure!(
                safe_id(&k.id)
                    && ids.insert(&k.id)
                    && self.skills.contains_key(&k.skill)
                    && k.start < 2200
                    && k.offset.iter().all(|x| x.is_finite() && x.abs() <= 64.)
                    && (-180..=180).contains(&k.yaw)
                    && k.priority <= 4
                    && k.boost.is_none_or(|[a, b]| a <= b && b < 480)
                    && k.power.is_none_or(|p| p <= 1000),
                "片段 {} 的引用、位置、优先级或时间无效",
                k.id
            );
        }
        let mut seen = BTreeSet::new();
        while seen.len() < self.cues.len() {
            let k = self
                .cues
                .iter()
                .find(|k| {
                    !seen.contains(k.id.as_str())
                        && k.after
                            .as_ref()
                            .is_none_or(|a| seen.contains(a.cue.as_str()))
                })
                .context("事件引用缺失或循环")?;
            seen.insert(k.id.as_str());
        }
        Ok(())
    }
    pub fn resolve(&self, project: Option<&Project>) -> Result<Plan> {
        self.validate()?;
        let mut lanes = Vec::<Lane>::new();
        let mut seen = BTreeSet::new();
        let mut duration = 0;
        let mut sites = 0u64;
        let mut instances = 0;
        let mut decisions = 0;
        let mut size = 0;
        while seen.len() < self.cues.len() {
            let k = self
                .cues
                .iter()
                .find(|k| {
                    !seen.contains(k.id.as_str())
                        && k.after
                            .as_ref()
                            .is_none_or(|a| seen.contains(a.cue.as_str()))
                })
                .context("事件无法排序")?;
            seen.insert(k.id.as_str());
            if !k.enabled {
                continue;
            }
            let (mut start, mut origin) = (k.start, k.offset);
            if let Some(a) = &k.after {
                let Some(parent) = lanes.iter().find(|l| l.cue.id == a.cue) else {
                    continue;
                };
                let index = parent
                    .plan
                    .doc
                    .tracks
                    .iter()
                    .position(|v| v.id == a.track)
                    .context("联动轨道不存在")?;
                ensure!(
                    parent.plan.lanes.contains_key(&index)
                        && matches!(
                            a.signal,
                            Signal::Hit | Signal::Block | Signal::End | Signal::Lost
                        ),
                    "联动需要飞行轨的接触或结束事件"
                );
                // Consume only the first matching contact. A missed shot cannot
                // create the follow-up just because the planned time arrived.
                let Some(event) = parent
                    .run
                    .events
                    .iter()
                    .find(|v| v.signal == a.signal && v.track == a.track)
                else {
                    continue;
                };
                start += parent.start + event.tick;
                origin = add(add(parent.origin, event.pos), add(origin, [0., 0., 6.]));
            }
            let mut doc = self.skills[&k.skill].clone();
            doc.quality.get_or_insert_with(Quality::default).mode = fidelity::Mode::Dynamic;
            if let Some(p) = k.power {
                doc.power = p;
            }
            if k.yaw != 0 {
                ensure!(
                    doc.training.instances == 1
                        && !doc
                            .tracks
                            .iter()
                            .any(|t| matches!(t.action, skill::Action::Projectile { .. })),
                    "仅单路非飞行片段可以旋转，请在源技能编辑其他朝向"
                );
                doc.training.heading = (doc.training.heading + k.yaw + 180).rem_euclid(360) - 180;
                for target in &mut doc.training.targets {
                    for point in [&mut target.from, &mut target.to] {
                        *point = rotate(*point, k.yaw);
                    }
                }
            }
            let mut plan = doc
                .resolve(project)
                .with_context(|| format!("片段 {}", k.id))?;
            size += serde_json::to_vec(&plan.doc)?.len();
            ensure!(size <= 32 << 20, "联合工程展开后超过 32 MiB");
            if k.yaw != 0 {
                for frame in plan
                    .visuals
                    .iter_mut()
                    .filter(|(i, _)| {
                        !matches!(plan.doc.tracks[**i].action, skill::Action::Warning(_))
                    })
                    .flat_map(|(_, v)| v)
                {
                    for p in frame {
                        p.position = rotate(p.position, k.yaw);
                        p.dust.delta = rotate(p.dust.delta, k.yaw);
                    }
                }
            }
            let mut jobs = Vec::new();
            let run = plan.rehearse(Some(&mut jobs))?;
            jobs.resize_with(plan.period as usize, Vec::new);
            let stats = &run.playback.stats;
            ensure!(
                stats["dropped_sites"] == 0,
                "{} 本身保底不足，请调整源技能预算",
                k.id
            );
            let end = start + plan.period * doc.training.rounds;
            duration = duration.max(end);
            instances += doc.training.instances;
            sites += stats["particle_commands"].as_u64().unwrap();
            decisions += stats["area_tests"].as_u64().unwrap();
            ensure!(
                duration <= 2200 && instances <= 32 && sites <= 600000 && decisions <= 4096,
                "联合排练上限 2200 刻、32 路、60 万点和 4096 次区域检查"
            );
            lanes.push(Lane {
                cue: k.clone(),
                start,
                end,
                origin,
                plan,
                run,
                jobs,
            });
        }
        ensure!(!lanes.is_empty(), "请启用至少一条可触发的技能");
        let baked = self.policy == Policy::Fair
            && self.auto
            && lanes
                .iter()
                .all(|l| l.cue.after.is_none() && l.plan.lanes.is_empty());
        let revision = hash(&serde_json::to_vec(&(
            self,
            lanes.iter().map(|l| &l.plan.revision).collect::<Vec<_>>(),
        ))?);
        Ok(Plan {
            doc: self.clone(),
            lanes,
            duration,
            revision,
            baked,
            field_order: None,
        })
    }
}
fn rotate([x, y, z]: V, yaw: i32) -> V {
    let (s, c) = libm::sincos((yaw as f64).to_radians());
    [c * x - s * z, y, s * x + c * z]
}
impl Plan {
    /// Hold an order for a short interval to avoid per-frame priority flicker.
    /// Sorting by ID makes ties independent of the order of the source files.
    pub fn order(&self, t: u32) -> Vec<usize> {
        if let Some(skills) = &self.field_order {
            // Like the game hub, rotate equipped programs (including those
            // idle this tick), advancing the clock only during combat.
            let mut through = 0;
            let mut busy = 0;
            for l in &self.lanes {
                let end = l.end.min(t);
                busy += end.saturating_sub(l.start.max(through));
                through = through.max(end);
            }
            let mut out = vec![];
            let fair = self.doc.policy == Policy::Fair;
            for priority in (0..=if fair { 4 } else { 0 }).rev() {
                let mut group = skills
                    .iter()
                    .filter(|(_, v)| !fair || *v == priority)
                    .collect::<Vec<_>>();
                if fair && !group.is_empty() {
                    let n = (busy / self.doc.hold) as usize % group.len();
                    group.rotate_left(n);
                }
                for (id, _) in group {
                    out.extend(self.lanes.iter().enumerate().filter_map(|(j, l)| {
                        (&l.cue.skill == id && l.age(t).is_some()).then_some(j)
                    }));
                }
            }
            return out;
        }
        if self.doc.policy != Policy::Fair {
            return (0..self.lanes.len()).collect();
        }
        let mut out = Vec::new();
        for priority in (0..=4).rev() {
            let mut group = (0..self.lanes.len())
                .filter(|&i| {
                    self.lanes[i].age(t).is_some() && self.lanes[i].priority(t) == priority
                })
                .collect::<Vec<_>>();
            group.sort_by_key(|&i| &self.lanes[i].cue.id);
            if !group.is_empty() {
                let n = (t / self.doc.hold) as usize % group.len();
                group.rotate_left(n);
                out.extend(group);
            }
        }
        out
    }
    pub fn simulate(&self) -> Run {
        let mut rows = Vec::new();
        let mut ticks = Vec::new();
        let mut paths = vec![];
        let mut members = vec![];
        for l in &self.lanes {
            let s = &l.run.playback.stats;
            members.push(json!({"id":l.cue.id,"skill":l.cue.skill,"start":l.start,"end":l.end,"origin":l.origin,"casts":s["casts"],"area_hits":s["area_hits"],"area_tests":s["area_tests"],"hits":s["hits"],"zones":s["zones"],"hooks":s["hooks"],"revision":l.plan.revision}));
            paths.extend(
                l.run
                    .playback
                    .paths
                    .iter()
                    .map(|p| p.iter().map(|v| add(l.origin, *v)).collect()),
            );
        }
        for t in 0..self.duration {
            let (frame, tick) = self.frame(t);
            rows.push(frame);
            ticks.push(tick);
        }
        for (i, m) in members.iter_mut().enumerate() {
            let total =
                |f: fn(&Cost) -> u32| ticks.iter().map(|r| u64::from(f(&r.lanes[i]))).sum::<u64>();
            m["sent"] = json!(total(|a| a.commands));
            m["requests"] = json!(total(|a| a.requests));
            m["demand"] = json!(total(|a| a.demand));
        }
        let total = |f: fn(&Frame) -> u32| rows.iter().map(|r| u64::from(f(r))).sum::<u64>();
        let peak = |f: fn(&Frame) -> u32| rows.iter().map(f).max().unwrap_or_default();
        let high = |f: fn(&Tick) -> u32| ticks.iter().map(f).max().unwrap_or_default();
        let count = |k: &str| members.iter().map(|m| m[k].as_u64().unwrap()).sum::<u64>();
        let mut stats = json!({"id":self.doc.id,"label":self.doc.label,"revision":self.revision,"policy":self.doc.policy,
            "strategy":self.strategy(),"duration_ticks":self.duration,"casts":count("casts"),"area_tests":count("area_tests"),"area_hits":count("area_hits"),"hits":count("hits"),
            "particle_commands":total(|r|r.commands),"requested_particles":total(|r|r.requested),
            "peak_sites":peak(|r|r.commands),"peak_requested":peak(|r|r.requested),
            "peak_demand":high(|r|r.demand),"peak_wanted":high(|r|r.wanted),
            "minimum_commands":high(|r|r.minimum),"minimum_requests":high(|r|r.min_requests),
            "first_missing":ticks.iter().position(|r|r.missing>0),"dropped_sites":total(|r|r.dropped),
            "conflicts":ticks.iter().filter(|r|r.demand>self.doc.commands||r.wanted>self.doc.requests).count(),
            "members":members});
        if ticks
            .iter()
            .any(|t| t.lanes.iter().any(|c| !c.guides.is_empty()))
        {
            let sum = |f: fn(&skill::warning::Coverage) -> u32| {
                ticks
                    .iter()
                    .flat_map(|t| &t.lanes)
                    .flat_map(|c| c.guides.values())
                    .map(f)
                    .sum::<u32>()
            };
            stats["warnings"] = json!({"boundary":sum(|c|c.boundary),"masked":sum(|c|c.masked),"visible":sum(|c|c.visible),
                "protected":sum(|c|c.protected),"minimum":sum(|c|c.minimum),"missed":sum(|c|c.missed),"probes":sum(|c|c.probes),"sent":sum(|c|c.sent),"clipped":sum(|c|c.clipped),"projected":sum(|c|c.projected),
                "peak_probes":high(|t|t.lanes.iter().flat_map(|c|c.guides.values()).map(|v|v.probes).sum())});
        }
        Run {
            playback: Playback { rows, stats, paths },
            ticks,
        }
    }
    pub fn strategy(&self) -> &'static str {
        match self.doc.policy {
            Policy::Independent => "independent",
            Policy::Ordered => "ordered",
            Policy::Fair if self.baked => "baked",
            _ => "rotating",
        }
    }
    fn frame(&self, t: u32) -> (Frame, Tick) {
        let mut frame = Frame::default();
        let mut tick = Tick {
            lanes: vec![Cost::default(); self.lanes.len()],
            ..Default::default()
        };
        let mut batches = vec![];
        // A screened-out point still reserves its share of the pass. Do not
        // spend its refund on a different track on a later quality pass.
        let mut hidden = 0;
        let mut fuel = skill::warning::PROBES;
        let shared = self.doc.policy != Policy::Independent;
        for (i, l) in self.lanes.iter().enumerate() {
            let Some(age) = l.age(t) else {
                batches.push(vec![]);
                continue;
            };
            let source = &l.run.playback.rows[age];
            frame
                .sweeps
                .extend(source.sweeps.iter().map(|s| s.shifted(l.origin)));
            let base = &l.run.quality[age];
            let visual = base.levels.iter().sum::<u32>();
            let fixed = source.commands - visual;
            let c = &mut tick.lanes[i];
            c.minimum = base.minimum;
            c.min_requests = base.min_requests;
            c.demand = source.commands;
            c.wanted = source.requested;
            tick.demand += c.demand;
            tick.wanted += c.wanted;
            tick.minimum += c.minimum;
            tick.min_requests += c.min_requests;
            for point in &source.sites[..fixed as usize] {
                let mut p = point.clone();
                p.position = add(l.origin, p.position);
                c.requests += p.dust.count.max(1);
                frame.sites.push(p);
            }
            c.commands = fixed;
            frame.commands += fixed;
            frame.requested += c.requests;
            let mut jobs = vec![];
            for tr in fidelity::ordered(&l.plan.doc) {
                for j in l.jobs[age].iter().filter(|j| j.track == tr) {
                    let points = l.plan.doc.tracks[tr].styled(j.slot, &l.plan.visuals[&tr][j.age]);
                    if !j.marks.is_empty() {
                        let cov = c
                            .guides
                            .entry(l.plan.doc.tracks[tr].id.clone())
                            .or_default();
                        for mark in &j.marks {
                            if mark.core {
                                cov.boundary += 1;
                                cov.masked += u32::from(mark.hidden);
                            }
                        }
                        cov.minimum += l.plan.grades[&tr][j.age][0].len() as u32;
                    }
                    jobs.push((j, points, false));
                }
            }
            batches.push(jobs);
        }
        if shared && (tick.minimum > self.doc.commands || tick.min_requests > self.doc.requests) {
            tick.missing = 1;
        }
        let order = self.order(t);
        let mut spend = BTreeMap::new();
        let bucket = |i: usize| {
            if self.field_order.is_some() {
                &self.lanes[i].cue.skill
            } else {
                &self.lanes[i].cue.id
            }
        };
        for &i in &order {
            let totals = spend.entry(bucket(i)).or_insert((0u32, 0u32));
            totals.0 += tick.lanes[i].commands;
            totals.1 += tick.lanes[i].requests;
        }
        for level in 0..5 {
            for &i in &order {
                let l = &self.lanes[i];
                let q = l.plan.doc.quality.unwrap();
                if level >= fidelity::passes(q) {
                    continue;
                }
                let c = &mut tick.lanes[i];
                let local = spend.get_mut(bucket(i)).unwrap();
                for (job, points, blocked) in &mut batches[i] {
                    if *blocked {
                        continue;
                    }
                    let ids = &l.plan.grades[&job.track][job.age][level];
                    for part in ids.chunks(fidelity::chunk(level, q)) {
                        let n = part.len() as u32;
                        let ask = part
                            .iter()
                            .map(|&j| points[j].dust.count.max(1))
                            .sum::<u32>();
                        if (shared
                            && (frame.commands + n > self.doc.commands
                                || frame.requested + ask > self.doc.requests))
                            || local.0 + n > l.plan.doc.budget
                            || local.1 + ask > q.requests
                        {
                            if level == 0 {
                                c.missing += n;
                                frame.dropped += n;
                                tick.missing += n;
                            } else {
                                c.detail_cuts += 1;
                            }
                            *blocked = true;
                            break;
                        }
                        local.0 += n;
                        local.1 += ask;
                        c.levels[level] += n;
                        c.commands += n;
                        c.requests += ask;
                        *c.tracks
                            .entry(l.plan.doc.tracks[job.track].id.clone())
                            .or_default() += n;
                        frame.commands += n;
                        frame.requested += ask;
                        for &j in part {
                            let mut p = points[j].clone();
                            let id = &l.plan.doc.tracks[job.track].id;
                            let pos = if let Some(mark) = job.marks.get(j) {
                                let cov = c.guides.get_mut(id).unwrap();
                                let over = mark.probes > fuel;
                                cov.probes += fuel.min(mark.probes);
                                fuel = fuel.saturating_sub(mark.probes);
                                cov.missed += u32::from(over);
                                if !over && level == 0 {
                                    cov.protected += 1;
                                }
                                if mark.hidden || over {
                                    cov.clipped += 1;
                                    hidden += 1;
                                    c.commands -= 1;
                                    c.requests -= 1;
                                    c.levels[level] -= 1;
                                    *c.tracks.get_mut(id).unwrap() -= 1;
                                    continue;
                                }
                                cov.sent += 1;
                                cov.projected += u32::from(mark.shift.abs() > 1e-6);
                                cov.visible += u32::from(mark.core);
                                mark.pos
                            } else {
                                job.world(p.position)
                            };
                            p.position = add(pos, l.origin);
                            frame.sites.push(p);
                        }
                    }
                }
            }
        }
        frame.commands -= hidden;
        frame.requested -= hidden;
        (frame, tick)
    }
}

impl Accord {
    /// Greedy, bounded, forward-only placement. Event chains are indivisible.
    pub fn stagger(&mut self, window: u32, project: Option<&Project>) -> Result<()> {
        ensure!(window <= 64, "错峰范围应在 0–64 刻");
        let mut plan = self.resolve(project)?;
        let mut sum = vec![[0u32; 4]; 2200];
        let update = |sum: &mut [[u32; 4]], l: &Lane, start: u32, add: bool| {
            for j in 0..l.end - l.start {
                let idx = (j % l.plan.period) as usize;
                let f = &l.run.playback.rows[idx];
                let q = &l.run.quality[idx];
                for (v, n) in sum[(start + j) as usize].iter_mut().zip([
                    q.minimum,
                    q.min_requests,
                    f.commands,
                    f.requested,
                ]) {
                    if add {
                        *v += n;
                    } else {
                        *v -= n;
                    }
                }
            }
        };
        for l in &plan.lanes {
            update(&mut sum, l, l.start, true);
        }
        for l in &mut plan.lanes {
            if l.cue.locked
                || l.cue.after.is_some()
                || self
                    .cues
                    .iter()
                    .any(|c| c.after.as_ref().is_some_and(|a| a.cue == l.cue.id))
            {
                continue;
            }
            update(&mut sum, l, l.start, false);
            let mut best = None;
            for start in l.start..=l.start + window.min(2200 - l.end) {
                update(&mut sum, l, start, true);
                let mut cost = (0u64, 0u64, 0u64, start);
                for &[m, r, c, a] in &sum {
                    cost.0 += u64::from(
                        m.saturating_sub(self.commands) + r.saturating_sub(self.requests),
                    );
                    cost.1 += u64::from(
                        c.saturating_sub(self.commands) + a.saturating_sub(self.requests),
                    );
                    cost.2 += u64::from(c).pow(2) + u64::from(a).pow(2);
                }
                if best.is_none_or(|b| cost < b) {
                    best = Some(cost);
                }
                update(&mut sum, l, start, false);
            }
            let start = best.unwrap().3;
            update(&mut sum, l, start, true);
            self.cues
                .iter_mut()
                .find(|c| c.id == l.cue.id)
                .unwrap()
                .start = start;
        }
        Ok(())
    }
}
