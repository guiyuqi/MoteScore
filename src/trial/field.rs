//! One battle clock for complete skill programs. Inputs, including refused
//! casts, are the source of truth. Outcomes are always derived.
use super::*;
use crate::{
    accord::Lane,
    flight::{Target, V},
    skill::Verdict,
};
pub const LIMIT: usize = 64;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Actor {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub hurt: crate::flight::ccd::Hurt,
    pub team: u8,
    pub path: Target,
    pub yaw: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<space::Key>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub face: space::Face,
    pub exit: Option<u32>,
    #[serde(default)]
    pub gear: Vec<String>,
}
fn is_default<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}
impl Actor {
    pub fn new(name: &str, team: u8, pos: V) -> Self {
        Self {
            name: name.into(),
            hurt: Default::default(),
            team,
            path: Target {
                from: pos,
                to: pos,
                travel: 1,
            },
            yaw: 0,
            keys: vec![],
            face: Default::default(),
            exit: None,
            gear: vec![],
        }
    }
    pub fn blinks(&self, t: u32) -> bool {
        self.keys
            .iter()
            .any(|k| k.tick == t && k.ease == space::Ease::Hold)
    }
    pub fn alive(&self, t: u32) -> bool {
        self.exit.is_none_or(|x| t < x)
    }
    pub fn equipped(&self, id: &str) -> bool {
        self.gear.is_empty() || self.gear.iter().any(|v| v == id)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub name: String,
    pub ttl: u32,
    pub cap: u8,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Enemy,
    Ally,
    Any,
}
impl Side {
    pub fn title(self) -> &'static str {
        match self {
            Self::Enemy => "敌方",
            Self::Ally => "友方",
            Self::Any => "双方",
        }
    }
    fn allows(self, same: bool) -> bool {
        self == Self::Any || (self == Self::Ally) == same
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub side: Side,
    /// State numbers are 1..4, zero disables this condition.
    pub need: u8,
    pub stacks: u8,
    pub consume: bool,
    pub grant: u8,
    pub projectile: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub sight: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub cover: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub pass: bool,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            side: Side::Enemy,
            need: 0,
            stacks: 1,
            consume: true,
            grant: 0,
            projectile: false,
            sight: false,
            cover: false,
            pass: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub tick: u32,
    pub actor: usize,
    /// Empty means interrupt this actor's running skills.
    pub skill: String,
    pub target: Option<usize>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub actors: Vec<Actor>,
    pub states: [State; 4],
    pub rules: BTreeMap<String, Rule>,
    pub inputs: Vec<Input>,
    #[serde(default, skip_serializing_if = "space::Space::empty")]
    pub space: space::Space,
}
impl Default for Field {
    fn default() -> Self {
        Self {
            actors: vec![
                Actor::new("剑士", 1, [0., 0., -6.]),
                Actor::new("首领", 2, [0., 0., -3.5]),
            ],
            states: ["霜印", "破甲", "易伤", "禁锢"].map(|name| State {
                name: name.into(),
                ttl: 24,
                cap: 3,
            }),
            rules: BTreeMap::new(),
            inputs: vec![],
            space: Default::default(),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[repr(u32)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Cast,
    Cooldown,
    Full,
    Target,
    State,
    Gone,
    Gear,
    Cut,
    Idle,
}
impl Outcome {
    pub fn title(self) -> &'static str {
        match self {
            Self::Cast => "已释放",
            Self::Cooldown => "冷却中",
            Self::Full => "并发已满",
            Self::Target => "目标无效或超距",
            Self::State => "状态层数不足",
            Self::Gone => "角色已离场",
            Self::Gear => "未装备或禁用",
            Self::Cut => "打断",
            Self::Idle => "没有可打断的技能",
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Receipt {
    pub index: usize,
    pub tick: u32,
    pub target: Option<usize>,
    pub result: Outcome,
    pub ready: u32,
}
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub tick: u32,
    pub input: Option<usize>,
    pub actor: usize,
    pub state: u8,
    pub stacks: u8,
    pub until: u32,
    pub reason: &'static str,
}
#[derive(Default, Debug, Serialize)]
pub struct Battle {
    pub receipts: Vec<Receipt>,
    pub changes: Vec<Change>,
    pub peak: usize,
    pub accepted: Vec<usize>,
    pub targets: Vec<Vec<usize>>,
    pub trace: Vec<u32>,
    pub events: Vec<u32>,
}
impl Battle {
    pub fn stacks(&self, actor: usize, state: u8, tick: u32) -> u8 {
        self.changes
            .iter()
            .rev()
            .find(|c| c.tick <= tick && c.actor == actor && c.state == state)
            .filter(|c| c.until > tick)
            .map_or(0, |c| c.stacks)
    }
    fn change(
        &mut self,
        tick: u32,
        input: Option<usize>,
        actor: usize,
        state: u8,
        (stacks, until): (u8, u32),
        reason: &'static str,
    ) {
        let kind = match reason {
            "附加" => 1,
            "消耗" => 2,
            _ => 3,
        };
        self.events.push(
            tick * 1_000_000
                + input.map_or(64, |n| n as u32) * 10000
                + kind * 1000
                + actor as u32 * 50
                + state as u32 * 10
                + stacks as u32,
        );
        self.changes.push(Change {
            tick,
            input,
            actor,
            state,
            stacks,
            until,
            reason,
        })
    }
}
impl Field {
    pub fn rule(&self, id: &str) -> Rule {
        self.rules.get(id).copied().unwrap_or_default()
    }
    pub fn validate(&self, d: &Trial) -> Result<()> {
        ensure!(
            d.casts.is_empty()
                && (2..=16).contains(&self.actors.len())
                && self.inputs.len() <= LIMIT,
            "战场需要 2–16 个角色、最多 64 条输入，不可混用独立靶场"
        );
        self.validate_space(d)?;
        let valid = |id: &str| d.slots.iter().any(|s| s.id == id);
        for a in &self.actors {
            ensure!(
                !a.name.trim().is_empty()
                    && a.name.len() <= 96
                    && (1..=8).contains(&a.team)
                    && (-180..=180).contains(&a.yaw)
                    && a.gear.len() <= 12
                    && a.gear.iter().all(|s| valid(s))
                    && a.exit.is_none_or(|t| t < 960)
                    && (1..=160).contains(&a.path.travel)
                    && a.path
                        .from
                        .into_iter()
                        .chain(a.path.to)
                        .all(|v| v.abs() <= 30.),
                "战场角色、装备或移动区间无效"
            );
        }
        for s in &self.states {
            ensure!(
                !s.name.trim().is_empty()
                    && s.name.len() <= 60
                    && (1..=9).contains(&s.cap)
                    && (1..=480).contains(&s.ttl),
                "状态需要名称、1–9 层、1–480 刻"
            );
        }
        for (id, r) in &self.rules {
            ensure!(
                valid(id)
                    && r.need <= 4
                    && r.grant <= 4
                    && (1..=9).contains(&r.stacks)
                    && (r.need == 0 || r.stacks <= self.states[r.need as usize - 1].cap),
                "{} 的状态条件无效或超过层数上限",
                id
            );
        }
        for a in &self.inputs {
            ensure!(
                a.actor < self.actors.len()
                    && a.target.is_none_or(|v| v < self.actors.len())
                    && a.tick < 960
                    && (if a.skill.is_empty() {
                        a.target.is_none()
                    } else {
                        valid(&a.skill)
                    }),
                "施法输入的时刻、角色或技能无效"
            );
        }
        Ok(())
    }
    pub(crate) fn candidates(&self, i: &Input, r: Rule) -> Vec<usize> {
        let actor = &self.actors[i.actor];
        let mut ids: Vec<_> = (0..self.actors.len())
            .filter(|&j| {
                j != i.actor
                    && self.actors[j].alive(i.tick)
                    && r.side.allows(actor.team == self.actors[j].team)
            })
            .collect();
        ids.sort_by(|&a, &b| self.distance(i, a).total_cmp(&self.distance(i, b)));
        ids
    }
    pub(crate) fn distance(&self, i: &Input, j: usize) -> f64 {
        let p = self.actors[i.actor].sample(i.tick).pos;
        let q = self.actors[j].sample(i.tick).pos;
        (0..3).map(|k| (p[k] - q[k]).powi(2)).sum()
    }
    fn lane(
        &self,
        n: usize,
        targets: &[usize],
        d: &Accord,
        slot: &Slot,
        locked: bool,
    ) -> Result<Lane> {
        let i = &self.inputs[n];
        let a = self.pose(i.actor, i.tick);
        let pos = a.pos;
        let mut p = d.skills[&i.skill].resolve(None)?;
        let mut stop = self.actors[i.actor].exit.unwrap_or(u32::MAX);
        for cut in &self.inputs {
            if cut.actor == i.actor && cut.skill.is_empty() && cut.tick > i.tick {
                stop = stop.min(cut.tick);
            }
        }
        let end = (i.tick + p.period).min(stop);
        let stage = space::Stage {
            field: self,
            input: i,
            targets,
            locked,
            origin: [pos[0], pos[1], pos[2] + 6.],
        };
        let training = &mut p.doc.training;
        // Placeholders preserve target indices. Real positions are sampled at the
        // exact pulse/flight age (also for delayed or repeated children).
        let dummy = Target {
            from: [0.; 3],
            to: [0.; 3],
            travel: 1,
        };
        training.targets = vec![dummy.clone(); targets.len()];
        training.interrupt = (end < i.tick + p.period).then_some(end - i.tick);
        training.heading = a.yaw.round() as i32;
        ensure!(
            targets.len() <= 12 && (p.lanes.is_empty() || targets.len() <= 8),
            "单次技能最多模拟 12 个区域目标或 8 个飞行碰撞目标，请按阵营分组"
        );
        for &lane in p.lanes.values() {
            let shot = &mut p.flight.shots[lane];
            shot.targets = if !locked && shot.motion == crate::flight::Motion::Homing {
                vec![]
            } else {
                training.targets.clone()
            };
            shot.wall = None;
            if self.rule(&i.skill).pass {
                shot.blocks = false;
            }
        }
        let exits = targets
            .iter()
            .map(|&j| self.actors[j].exit.unwrap_or(u32::MAX) - i.tick)
            .collect::<Vec<_>>();
        let mut jobs = Vec::new();
        let run = p.rehearse_field(Some(&mut jobs), Some((&exits, &stage)))?;
        let mut cue = Cue::new(&format!("c{n:02}"), &i.skill, i.tick, pos[0]);
        cue.priority = slot.priority;
        cue.offset = [pos[0], pos[1], pos[2] + 6.];
        Ok(Lane {
            start: i.tick,
            end,
            origin: cue.offset,
            cue,
            plan: p,
            run,
            jobs,
        })
    }
    pub(super) fn play(&self, d: &Trial, mut score: Accord) -> Result<(Score, Battle)> {
        ensure!(
            (1..=16384).contains(&d.commands)
                && (1..=2097152).contains(&d.requests)
                && (1..=8).contains(&d.hold),
            "战场预算或轮换间隔越界"
        );
        let mut log = Battle::default();
        let mut lanes = Vec::<Lane>::new();
        let mut cds = BTreeMap::new();
        let mut marks = vec![[(0u8, 0u32); 4]; self.actors.len()];
        let mut duration = self
            .inputs
            .iter()
            .map(|v| v.tick + 1)
            .max()
            .unwrap_or(1)
            .max(60);
        duration = duration.max(
            self.actors
                .iter()
                .filter_map(|a| a.keys.last().map(|k| k.tick + 1))
                .max()
                .unwrap_or(0),
        );
        let mut t = 0;
        let mut bytes = 0;
        let mut points = 0;
        let mut pending: BTreeMap<u32, Vec<(usize, usize, u8)>> = BTreeMap::new();
        while t < duration {
            for (j, row) in marks.iter_mut().enumerate() {
                for (k, (value, until)) in row.iter_mut().enumerate() {
                    if *value > 0 && (*until <= t || !self.actors[j].alive(t)) {
                        *value = 0;
                        log.change(t, None, j, k as u8 + 1, (0, t), "失效");
                    }
                }
            }
            // Interruptions precede new casts even if the arranger was reordered.
            for interrupt in [true, false] {
                for (n, i) in self
                    .inputs
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| i.tick == t && i.skill.is_empty() == interrupt)
                {
                    let owner = &self.actors[i.actor];
                    let r = self.rule(&i.skill);
                    let slot = d.slots.iter().find(|s| s.id == i.skill && s.enabled);
                    let key = (i.actor, i.skill.as_str());
                    let mut ready = cds.get(&key).copied().unwrap_or(0);
                    let mut target = None;
                    let mut ids = self.candidates(i, r);
                    let result = if !owner.alive(t) {
                        Outcome::Gone
                    } else if interrupt {
                        if lanes.iter().enumerate().any(|(k, l)| {
                            l.end == t
                                && l.plan.doc.training.interrupt.is_some()
                                && self.inputs[log.accepted[k]].actor == i.actor
                        }) && !log.receipts.iter().any(|v| {
                            v.tick == t
                                && v.result == Outcome::Cut
                                && self.inputs[v.index].actor == i.actor
                        }) {
                            Outcome::Cut
                        } else {
                            Outcome::Idle
                        }
                    } else if slot.is_none() || !owner.equipped(&i.skill) {
                        Outcome::Gear
                    } else if ready > t {
                        Outcome::Cooldown
                    } else if lanes.iter().filter(|l| l.end > t).count() >= 12 {
                        Outcome::Full
                    } else {
                        let slot = slot.context("技能未启用")?;
                        let legal = |j: &usize| {
                            ids.contains(j)
                                && self.distance(i, *j) <= (slot.range as f64).powi(2)
                                && (!r.sight
                                    || self
                                        .space
                                        .ray(owner.sample(t).pos, self.actors[*j].sample(t).pos)
                                        .is_none())
                        };
                        target = match i.target {
                            Some(j) => Some(j).filter(legal),
                            None => ids.iter().copied().find(legal),
                        };
                        if target.is_none()
                            && (i.target.is_some() || slot.require_target || r.need > 0)
                        {
                            Outcome::Target
                        } else if r.need > 0
                            && marks[target.unwrap()][r.need as usize - 1].0 < r.stacks
                        {
                            Outcome::State
                        } else {
                            if let Some(j) = target {
                                ids.retain(|&k| k != j);
                                ids.insert(0, j);
                                if r.need > 0 && r.consume {
                                    let m = &mut marks[j][r.need as usize - 1];
                                    m.0 -= r.stacks;
                                    log.change(t, Some(n), j, r.need, *m, "消耗");
                                }
                            }
                            bytes += serde_json::to_vec(&score.skills[&i.skill])?.len();
                            ensure!(bytes <= 48 << 20, "战场展开超过 48 MiB");
                            let lane = self.lane(n, &ids, &score, slot, target.is_some())?;
                            points += lane.run.playback.stats["particle_commands"]
                                .as_u64()
                                .unwrap();
                            ensure!(points <= 600000, "战场超过 60 万粒子命令");
                            let stamp = |tick: u32| (tick + t) * 1_000_000 + n as u32 * 10000;
                            for code in events(&lane) {
                                log.trace.push(stamp(code / 512) + code % 512);
                            }
                            for v in &lane.run.decisions {
                                let j = ids[v.target];
                                log.trace.push(
                                    stamp(v.tick)
                                        + 500
                                        + j as u32 * 256
                                        + v.track as u32 * 4
                                        + v.verdict as u32,
                                );
                                if v.verdict == Verdict::Hit && !r.projectile && r.grant > 0 {
                                    pending.entry(t + v.tick).or_default().push((n, j, r.grant));
                                }
                            }
                            for v in &lane.run.events {
                                if v.signal == Signal::Hit && v.victim > 0 {
                                    let j = ids[v.victim - 1];
                                    log.trace.push(
                                        stamp(v.tick)
                                            + 5000
                                            + j as u32 * 64
                                            + lane.plan.doc.index(&v.track) as u32,
                                    );
                                    if r.projectile && r.grant > 0 {
                                        pending
                                            .entry(t + v.tick)
                                            .or_default()
                                            .push((n, j, r.grant));
                                    }
                                }
                            }
                            ready = t + slot.cooldown;
                            cds.insert(key, ready);
                            duration = duration.max(lane.end);
                            lanes.push(lane);
                            log.accepted.push(n);
                            log.targets.push(ids);
                            Outcome::Cast
                        }
                    };
                    log.events.push(
                        t * 1_000_000
                            + n as u32 * 10000
                            + result as u32 * 32
                            + target.map_or(0, |j| 1 + j as u32),
                    );
                    log.receipts.push(Receipt {
                        index: n,
                        tick: t,
                        target,
                        result,
                        ready,
                    });
                }
            }
            log.peak = log.peak.max(lanes.iter().filter(|l| l.end > t).count());
            if let Some(mut hits) = pending.remove(&t) {
                hits.sort_by_key(|&(n, _, _)| {
                    d.slots.iter().position(|s| s.id == self.inputs[n].skill)
                });
                for (n, j, k) in hits {
                    let m = &mut marks[j][k as usize - 1];
                    let s = &self.states[k as usize - 1];
                    *m = ((m.0 + 1).min(s.cap), t + s.ttl);
                    log.change(t, Some(n), j, k, *m, "附加");
                    duration = duration.max(m.1 + 1);
                }
            }
            t += 1;
        }
        ensure!(
            duration <= 1085 && log.trace.len() + log.events.len() <= 20000,
            "战场超过 1085 刻或 2 万条事件"
        );
        log.trace.sort_unstable();
        log.events.sort_unstable();
        score.cues = lanes.iter().map(|l| l.cue.clone()).collect();
        let revision = hash(&serde_json::to_vec(&(d, &log))?);
        Ok((
            Score {
                doc: score,
                lanes,
                duration,
                revision,
                baked: false,
                field_order: Some(
                    d.slots
                        .iter()
                        .filter(|s| s.enabled)
                        .map(|s| (s.id.clone(), s.priority))
                        .collect(),
                ),
            },
            log,
        ))
    }
}
impl Plan {
    pub fn recording(&self) -> Result<Vec<u8>> {
        ensure!(self.battle.is_some(), "需要战场工程");
        let doc = self.frozen()?;
        let digest = hash(&serde_json::to_vec(&(
            &doc,
            &self.battle,
            &self.score.simulate().ticks,
        ))?);
        Ok(serde_json::to_vec_pretty(
            &json!({"format":"mcfx-battle-replay","engine":env!("CARGO_PKG_VERSION"),"trial":doc,"digest":digest}),
        )?)
    }
}
impl Trial {
    pub fn replay(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 32 << 20, "录像超过 32 MiB");
        let v: Value = serde_json::from_slice(bytes)?;
        ensure!(
            v["format"] == "mcfx-battle-replay"
                && (v["engine"] == env!("CARGO_PKG_VERSION")
                    || v["engine"] == "0.31.0"
                    || v["engine"] == "0.34.0"
                    || v["engine"] == "0.36.0"
                    || v["engine"] == "0.37.0"
                    || v["engine"] == "0.35.0"
                    || v["engine"] == "0.33.0"
                    || v["engine"] == "0.32.0"),
            "战斗录像格式或引擎版本不符"
        );
        let d = Self::parse(&serde_json::to_vec(&v["trial"])?)?;
        let p = d.resolve(None)?;
        let mut fresh: Value = serde_json::from_slice(&p.recording()?)?;
        // An earlier recording must reproduce the entire document and simulation digest.
        fresh["engine"] = v["engine"].clone();
        ensure!(fresh == v, "录像输入、事件或画质分配发生变化");
        Ok(d)
    }
}
