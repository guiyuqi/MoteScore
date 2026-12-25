//! A reusable loadout. A release is a reference to a full Skill, never a
//! projection onto a small set of combat archetypes. Placement is rehearsal
//! data. Live casts get their position, direction and target in the world.
pub mod bounds;
pub mod catalog;
pub mod clash;
pub mod demo;
pub mod evade;
pub mod field;
pub mod guide;
pub mod physics;
pub mod slip;
pub mod space;
use crate::{
    accord::{Accord, Cue, Plan as Score, Policy},
    pack::hash,
    project::{Project, safe_id},
    skill::{Action, Mode, Signal, Skill, fidelity::Quality},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    External,
    Item,
    Timer,
}
impl Trigger {
    pub fn title(self) -> &'static str {
        match self {
            Self::External => "函数调用",
            Self::Item => "使用物品",
            Self::Timer => "定时触发",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub id: String,
    pub mode: Mode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Skill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    pub enabled: bool,
    pub trigger: Trigger,
    pub cooldown: u32,
    pub interval: u32,
    pub range: u32,
    pub require_target: bool,
    pub priority: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_snapshot: Option<Value>,
}
impl Slot {
    pub fn follow(id: &str) -> Self {
        Self {
            id: id.into(),
            mode: Mode::Reference,
            snapshot: None,
            revision: None,
            enabled: true,
            trigger: Trigger::External,
            cooldown: 0,
            interval: 60,
            range: 32,
            require_target: false,
            priority: 2,
            item: None,
            item_snapshot: None,
        }
    }
    pub fn copy(s: Skill) -> Self {
        let mut a = Self::follow(&s.id);
        a.snapshot = Some(s);
        a.mode = Mode::Copy;
        a
    }
    pub fn pin(&mut self, s: &Skill) -> Result<()> {
        ensure!(s.id == self.id, "锁定的技能 ID 不匹配");
        let p = s.resolve(None)?;
        self.mode = Mode::Pinned;
        self.snapshot = Some(p.doc);
        self.revision = Some(p.revision);
        Ok(())
    }
    pub fn link(&mut self) {
        self.mode = Mode::Reference;
        self.revision = None;
        self.snapshot = None;
    }
    pub fn source(&self, project: Option<&Project>) -> Result<Skill> {
        match self.mode {
            Mode::Reference => Skill::parse(
                &project
                    .context("跟随引用需要打开工程")?
                    .read_skill(&self.id)?,
            ),
            _ => self.snapshot.clone().context("缺少技能快照"),
        }
    }
    pub fn resolve(&self, project: Option<&Project>) -> Result<crate::skill::Plan> {
        let s = self.source(project)?;
        ensure!(s.id == self.id, "技能 ID 与引用不一致");
        let p = s.resolve(if self.mode == Mode::Pinned {
            None
        } else {
            project
        })?;
        if self.mode == Mode::Pinned {
            ensure!(
                self.revision.as_ref() == Some(&p.revision),
                "{} 固定快照校验失败",
                self.id
            );
        }
        Ok(p)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cast {
    pub skill: String,
    pub tick: u32,
    /// Feet, in rehearsal coordinates.
    pub pos: [f64; 3],
    pub yaw: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trial {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub commands: u32,
    pub requests: u32,
    pub hold: u32,
    pub policy: Policy,
    pub slots: Vec<Slot>,
    pub casts: Vec<Cast>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<field::Field>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Output {
    Game,
    Practice,
    Solo,
    Score,
}
impl Output {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "game" => Self::Game,
            "practice" => Self::Practice,
            "solo" => Self::Solo,
            "score" => Self::Score,
            _ => anyhow::bail!("输出模式应为 game / practice / solo / score"),
        })
    }
}
pub struct Plan {
    pub doc: Trial,
    pub score: Score,
    pub dependencies: Value,
    pub revision: String,
    pub items: BTreeMap<String, String>,
    pub battle: Option<field::Battle>,
}
impl Trial {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 32 << 20, "技能组超过 32 MiB");
        let d: Self = serde_json::from_slice(bytes)?;
        d.validate()?;
        Ok(d)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mc-particle-trial"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8"
                && safe_id(&self.id)
                && !self.label.trim().is_empty()
                && self.label.len() <= 180,
            "技能组格式、版本或名称无效"
        );
        ensure!(
            (1..=12).contains(&self.slots.len()) && self.casts.len() <= 16,
            "可装备 1–12 个技能，排练最多 16 次施法"
        );
        let mut ids = BTreeSet::new();
        let mut items = BTreeSet::new();
        for a in &self.slots {
            ensure!(
                ids.insert(&a.id)
                    && safe_id(&a.id)
                    && a.priority <= 4
                    && (1..=64).contains(&a.range)
                    && a.cooldown <= 1200
                    && (1..=1200).contains(&a.interval),
                "重复的技能或触发参数越界 {}",
                a.id
            );
            ensure!(
                (a.mode == Mode::Reference) == a.snapshot.is_none()
                    && (a.mode == Mode::Pinned) == a.revision.is_some()
                    && a.snapshot.as_ref().is_none_or(|s| s.id == a.id),
                "无效技能绑定 {}",
                a.id
            );
            ensure!(
                a.item_snapshot.is_none() || a.item.is_some(),
                "物品快照缺少来源 ID"
            );
            if let Some(id) = &a.item {
                ensure!(safe_id(id), "无效物品 ID");
                if a.enabled && a.trigger == Trigger::Item {
                    ensure!(items.insert(id), "物品 {id} 被重复绑定");
                }
            }
        }
        if let Some(f) = &self.field {
            f.validate(self)?;
        }
        for c in &self.casts {
            ensure!(
                ids.contains(&c.skill)
                    && c.tick < 2100
                    && c.pos.iter().all(|v| v.is_finite() && v.abs() <= 48.)
                    && (-180..=180).contains(&c.yaw),
                "释放时间、位置、角度或技能引用无效"
            );
        }
        Ok(())
    }
    pub fn resolve(&self, project: Option<&Project>) -> Result<Plan> {
        self.validate()?;
        let mut skills = BTreeMap::new();
        let mut dependencies = BTreeMap::new();
        let mut excluded = vec![];
        let mut items = BTreeMap::new();
        let mut callbacks = BTreeSet::new();
        let mut cues = vec![];
        let mut size = 0;
        for a in &self.slots {
            if !a.enabled {
                excluded.push(&a.id);
                continue;
            }
            let p = a
                .resolve(project)
                .with_context(|| format!("解析技能 {}", a.id))?;
            let mut skill = p.doc;
            if let Some(map) = self
                .field
                .as_ref()
                .and_then(|f| f.space.bindings.get(&a.id))
            {
                for (key, b) in map {
                    let k = skill
                        .tracks
                        .iter()
                        .find(|k| &k.id == key)
                        .with_context(|| format!("技能 {} 已无轨道 {key}，请移除失效绑定", a.id))?;
                    ensure!(
                        skill.warning_for(key).is_none(),
                        "区域 {key} 的位置由预警继承，请在预警轨编辑绑定"
                    );
                    if b.source == space::Source::Projectile {
                        ensure!(
                            k.on == Signal::Start
                                && k.after.as_ref().is_some_and(|id| skill
                                    .tracks
                                    .iter()
                                    .any(|p| &p.id == id
                                        && matches!(p.action, Action::Projectile { .. }))),
                            "飞行物绑定需要直接由飞行轨开始事件触发"
                        );
                    }
                }
            }
            size += serde_json::to_vec(&skill)?.len();
            ensure!(size <= 24 << 20, "技能组展开超过 24 MiB");
            for tr in &skill.tracks {
                if !tr.enabled {
                    continue;
                }
                let cb = match &tr.action {
                    Action::Callback { function } => function,
                    Action::Area { callback, .. } => callback,
                    Action::Zone(z) => &z.callback,
                    _ => continue,
                };
                if !cb.is_empty() {
                    callbacks.insert(cb.clone());
                }
            }
            if a.trigger == Trigger::Item
                && let Some(key) = &a.item
            {
                let base = match &a.item_snapshot {
                    Some(d) => Project::item_predicate(key, d)?,
                    None => project.context("物品引用需要打开工程")?.trigger_item(key)?,
                };
                ensure!(
                    !items.values().any(|v| v == &base),
                    "物品标记重复，请给每个物品单独的 custom_data"
                );
                items.insert(a.id.clone(), base);
            }
            dependencies.insert(a.id.clone(),json!({"mode":a.mode,"revision":p.revision,"assets":p.dependencies,"item":a.item,"label":skill.label}));
            // One cast takes a single instance of the full track graph. The
            // source's swarm count, periodic repeats and test cut are fixtures.
            skill.training.instances = 1;
            skill.training.rounds = 1;
            skill.training.interrupt = None;
            skill.training.fan = 0;
            skill.quality.get_or_insert_with(Quality::default).mode =
                crate::skill::fidelity::Mode::Dynamic;
            skills.insert(a.id.clone(), skill);
        }
        ensure!(!skills.is_empty(), "至少勾选一个要发布的技能");
        for (i, c) in self.casts.iter().enumerate() {
            if !skills.contains_key(&c.skill) {
                continue;
            }
            let mut q = Cue::new(&format!("c{i:02}"), &c.skill, c.tick, c.pos[0]);
            q.offset = [c.pos[0], c.pos[1], c.pos[2] + 6.];
            q.yaw = c.yaw;
            q.priority = self
                .slots
                .iter()
                .find(|a| a.id == c.skill)
                .unwrap()
                .priority;
            cues.push(q);
        }
        if cues.is_empty() {
            cues.push(Cue::new(
                "preview",
                skills.first_key_value().unwrap().0,
                0,
                0.,
            ));
        }
        let d = Accord {
            format: "mc-particle-accord".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            id: self.id.clone(),
            label: self.label.clone(),
            commands: self.commands,
            requests: self.requests,
            hold: self.hold,
            policy: self.policy,
            auto: false,
            skills,
            cues,
        };
        let (score, battle) = if let Some(f) = &self.field {
            let (score, battle) = f.play(self, d)?;
            (score, Some(battle))
        } else {
            (d.resolve(None)?, None)
        };
        let deps = json!({"skills":dependencies,"excluded":excluded,"external_functions":callbacks,"items":items});
        let revision = hash(&serde_json::to_vec(&(self, &deps, &score.revision))?);
        Ok(Plan {
            doc: self.clone(),
            score,
            battle,
            dependencies: deps,
            revision,
            items,
        })
    }
}
/// Codes represent a local tick, track, and the kind of notification. The
/// occurrence count is significant, e.g. when a projectile pierces targets.
pub fn events(l: &crate::accord::Lane) -> Vec<u32> {
    let mut codes: Vec<_> = l
        .run
        .events
        .iter()
        .map(|e| {
            let code = match e.signal {
                Signal::Start => 0,
                Signal::End => 1,
                Signal::Hit => 2,
                Signal::Block => 3,
                Signal::Lost => 4,
            };
            e.tick * 512 + l.plan.doc.index(&e.track) as u32 * 8 + code
        })
        .collect();
    codes.sort_unstable();
    codes
}
impl Plan {
    pub fn frozen(&self) -> Result<Trial> {
        let mut d = self.doc.clone();
        if d.field.is_none() {
            d.slots.retain(|s| s.enabled);
            d.casts
                .retain(|c| self.score.doc.skills.contains_key(&c.skill));
        }
        for a in &mut d.slots {
            // Disabled IDs still participate in refusal records and gear
            // masks, but their assets must not leak into the recording.
            if !a.enabled {
                a.link();
                a.item_snapshot = None;
                continue;
            }
            a.pin(&self.score.doc.skills[&a.id])?;
            if let Some(arg) = self.items.get(&a.id) {
                let (base, tag) = arg
                    .split_once("[minecraft:custom_data~")
                    .context("物品标记格式不正确")?;
                let data: Value =
                    serde_json::from_str(tag.strip_suffix(']').context("物品标记不完整")?)?;
                a.item_snapshot = Some(json!({"id":a.item,"base_item":base,"custom_data":data}));
            }
        }
        Ok(d)
    }
    pub fn timeline(&self) -> Value {
        let run = self.score.simulate();
        let entries: Vec<_> = self
            .score
            .lanes
            .iter()
            .map(|l| {
                json!({
                    "id":l.cue.id,"skill":l.cue.skill,"start":l.start,"signals":events(l),
                    "events":l.run.events,"decisions":l.run.codes(1)
                })
            })
            .collect();
        let ticks = run
            .ticks
            .iter()
            .enumerate()
            .flat_map(|(t, row)| {
                row.lanes
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| !c.guides.is_empty())
                    .map(move |(i, c)| json!({"tick":t,"lane":i,"tracks":c.guides}))
            })
            .collect::<Vec<_>>();
        json!({"summary":run.playback.stats,"revision":self.revision,
            "dependencies":self.dependencies,"lanes":entries,"battle":self.battle,
            "collisions":self.collisions(&run),"spatial":self.spatial_checks(),"warning_checks":self.warning_checks(&run),"warning_ticks":ticks})
    }
}
