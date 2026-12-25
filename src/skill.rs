//! Skill tracks have an absolute cast time or a typed event origin. Resolution
//! snapshots the reachable asset graph before preview or pack generation.
use crate::{
    effect::Site,
    flight::{
        Flight, V,
        chain::{Asset, Content},
    },
    pack::hash,
    project::{Project, safe_id},
    scene::Scene,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod assets;
pub mod breach;
pub mod demo;
pub mod fidelity;
mod playback;
pub mod shade;
pub mod temper;
pub mod veil;
pub mod warning;
pub use warning::Warning;
pub(crate) mod zone;
pub use assets::{Binding, Kind, Mode, Payload};
pub use playback::{ContextFrame, Occurrence, Run};
pub use zone::{Breakpoint, Decision, Stop, StopOn, Verdict, Zone};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    Start,
    Hit,
    Block,
    End,
    Lost,
}
impl Signal {
    pub fn key(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Hit => "hit",
            Self::Block => "block",
            Self::End => "end",
            Self::Lost => "lost",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Start => "开始",
            Self::Hit => "命中",
            Self::Block => "撞墙",
            Self::End => "结束",
            Self::Lost => "丢失",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Visual {
        asset: String,
        scale: f64,
        offset: V,
    },
    Projectile {
        asset: String,
        lane: usize,
    },
    Warning(Warning),
    Zone(Zone),
    Area {
        radius: f64,
        callback: String,
    },
    Callback {
        function: String,
    },
    Power {
        value: u32,
    },
}
impl Action {
    pub fn asset(&self) -> Option<&str> {
        match self {
            Self::Visual { asset, .. } | Self::Projectile { asset, .. } => Some(asset),
            _ => None,
        }
    }
    pub fn signals(&self) -> &'static [Signal] {
        if matches!(self, Self::Projectile { .. }) {
            &[
                Signal::Start,
                Signal::Hit,
                Signal::Block,
                Signal::End,
                Signal::Lost,
            ]
        } else {
            &[Signal::Start, Signal::End]
        }
    }
    pub fn title(&self) -> &'static str {
        match self {
            Self::Visual { .. } => "视觉",
            Self::Projectile { .. } => "飞行",
            Self::Area { .. } => "球形区域",
            Self::Zone(_) => "区域判定",
            Self::Warning(_) => "区域预警",
            Self::Callback { .. } => "回调",
            Self::Power { .. } => "参数",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub after: Option<String>,
    pub on: Signal,
    pub delay: u32,
    #[serde(default)]
    pub min_power: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<temper::Style>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<crate::style::Look>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint_slot: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contour: Option<fidelity::Contour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<String>,
    pub action: Action,
}
impl Track {
    pub fn new(id: &str, label: &str, delay: u32, action: Action) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            enabled: true,
            after: None,
            on: Signal::Start,
            delay,
            min_power: 0,
            styles: vec![],
            looks: vec![],
            paint_slot: None,
            contour: None,
            fit: None,
            action,
        }
    }
    pub fn relative(mut self, id: &str, on: Signal) -> Self {
        self.after = Some(id.into());
        self.on = on;
        self
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Training {
    pub instances: u32,
    pub rounds: u32,
    pub interval: u32,
    pub spacing: f64,
    pub interrupt: Option<u32>,
    /// Shared rehearsal feet, relative to the midpoint of the cast formation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<crate::flight::Target>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fan: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub heading: i32,
}
fn is_zero(x: &i32) -> bool {
    *x == 0
}
impl Training {
    pub fn yaw(&self, slot: usize) -> f64 {
        if self.instances < 2 {
            return self.heading as f64;
        }
        self.heading as f64
            + self.fan as f64 * (2. * slot as f64 / (self.instances - 1) as f64 - 1.)
    }
    pub fn feet(&self, j: usize, t: u32) -> V {
        let mut p = self.targets[j].at(t);
        p[2] -= 6.;
        p.map(|x| (x * 64.).round() / 64.)
    }
}
impl Default for Training {
    fn default() -> Self {
        Self {
            instances: 1,
            rounds: 1,
            interval: 60,
            spacing: 3.5,
            interrupt: None,
            targets: vec![],
            fan: 0,
            heading: 0,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub power: u32,
    pub seed: u32,
    pub budget: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<fidelity::Quality>,
    pub training: Training,
    pub assets: BTreeMap<String, Binding>,
    pub tracks: Vec<Track>,
}
pub struct Plan {
    pub doc: Skill,
    pub order: Vec<usize>,
    pub duration: Vec<u32>,
    pub period: u32,
    pub dependencies: Value,
    pub revision: String,
    pub flight: Flight,
    pub lanes: BTreeMap<usize, usize>,
    pub(crate) grades: BTreeMap<usize, Vec<fidelity::Ranks>>,
    pub(crate) visuals: BTreeMap<usize, Vec<Vec<Site<'static>>>>,
}
impl Skill {
    pub fn empty() -> Self {
        Self {
            format: "mc-particle-skill".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            id: "skill".into(),
            label: "新技能".into(),
            power: 100,
            seed: 17,
            budget: 960,
            quality: None,
            training: Training::default(),
            assets: BTreeMap::new(),
            tracks: vec![],
        }
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 4 << 20, "技能文档超过 4 MiB");
        let s: Self = serde_json::from_slice(bytes)?;
        s.order()?;
        Ok(s)
    }
    fn order(&self) -> Result<Vec<usize>> {
        let t = &self.training;
        fidelity::validate(self)?;
        ensure!(
            self.format == "mc-particle-skill"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8"
                && safe_id(&self.id)
                && self.label.chars().count() <= 80,
            "无效的 1.21.8 技能文档"
        );
        ensure!(
            self.power <= 1000
                && self.seed <= 999999
                && (1..=2048).contains(&self.budget)
                && (1..=16).contains(&t.instances)
                && (1..=32).contains(&t.rounds)
                && (1..=480).contains(&t.interval)
                && (0.5..=8.).contains(&t.spacing)
                && t.interrupt.is_none_or(|x| x < 480),
            "技能参数或排练规模越界"
        );
        ensure!(
            self.tracks.len() <= 48
                && self.assets.len() <= 48
                && self.assets.keys().all(|id| safe_id(id))
                && serde_json::to_vec_pretty(self)?.len() <= 4 << 20,
            "最多 48 条轨道、48 个素材，ID 或文档大小越界"
        );
        ensure!(
            t.targets.len() <= 12
                && (-90..=90).contains(&t.fan)
                && (-180..=180).contains(&t.heading)
                && t.targets.iter().all(|x| (1..=480).contains(&x.travel)
                    && x.from.into_iter().chain(x.to).all(|n| n.abs() <= 64.)),
            "排练最多 12 个目标，坐标 ±64 格，移动 1–480 刻，夹角 ±90°"
        );
        let ids: BTreeMap<_, _> = self
            .tracks
            .iter()
            .enumerate()
            .map(|(i, k)| (k.id.as_str(), i))
            .collect();
        ensure!(ids.len() == self.tracks.len(), "轨道 ID 重复");
        for k in &self.tracks {
            ensure!(
                safe_id(&k.id)
                    && k.label.chars().count() <= 48
                    && k.delay <= 320
                    && k.min_power <= 1000,
                "轨道参数无效"
            );
            if let Some(id) = &k.after {
                let parent = &self.tracks[*ids
                    .get(id.as_str())
                    .with_context(|| format!("{} 缺少事件来源 {id}", k.label))?];
                ensure!(
                    parent.action.signals().contains(&k.on),
                    "{} 没有 {} 事件",
                    parent.label,
                    k.on.title()
                );
            } else {
                ensure!(k.on == Signal::Start, "绝对时间从施法开始计算");
            }
            if let Some(asset) = k.action.asset() {
                ensure!(self.assets.contains_key(asset), "找不到素材 {asset}");
            }
            ensure!(
                k.styles.is_empty()
                    || k.styles.len() <= 4 && matches!(k.action, Action::Visual { .. }),
                "仅视觉轨道支持 1 到 4 种轮换样式"
            );
            ensure!(
                (k.looks.is_empty() && k.paint_slot.is_none())
                    || (matches!(k.action, Action::Visual { .. })
                        && k.looks.len() <= 4
                        && (k.styles.is_empty() || k.looks.is_empty())
                        && k.paint_slot.is_none_or(|n| (1..=16).contains(&n))),
                "仅视觉轨道可设置最多四种工程样式和 1–16 路显示筛选"
            );
            self.check_warning(k)?;
            let valid = crate::scene::runtime::valid_function;
            ensure!(
                match &k.action {
                    Action::Visual { scale, offset, .. } =>
                        (0.05..=8.).contains(scale) && offset.iter().all(|v| v.abs() <= 64.),
                    Action::Projectile { lane, .. } => (1..=16).contains(lane),
                    Action::Zone(z) => z.valid(),
                    Action::Warning(_) => true,
                    Action::Area { radius, callback } =>
                        (0.1..=24.).contains(radius) && (callback.is_empty() || valid(callback)),
                    Action::Callback { function } => function.is_empty() || valid(function),
                    Action::Power { value } => *value <= 1000,
                },
                "{} 的参数或函数 ID 无效",
                k.label
            );
        }
        let mut out = Vec::new();
        while out.len() < ids.len() {
            let next = self.tracks.iter().enumerate().find(|(i, k)| {
                !out.contains(i)
                    && k.after
                        .as_ref()
                        .is_none_or(|p| out.contains(&ids[p.as_str()]))
            });
            out.push(next.context("事件来源形成循环，请检查相对时间轴")?.0);
        }
        Ok(out)
    }
    pub fn resolve(&self, project: Option<&Project>) -> Result<Plan> {
        let order = self.order()?;
        let mut doc = self.clone();
        let mut dependencies = BTreeMap::new();
        let mut frozen = BTreeMap::new();
        let mut unique = BTreeSet::new();
        let mut bytes = 0;
        for k in &self.tracks {
            if let Some(key) = k.action.asset()
                && !frozen.contains_key(key)
            {
                let a = &self.assets[key];
                let data = a
                    .resolve(project)
                    .with_context(|| format!("读取素材 {key}"))?;
                let blob = serde_json::to_vec(&data)?;
                bytes += blob.len();
                ensure!(bytes <= 8 << 20, "解析后的技能依赖超过 8 MiB");
                let digest = hash(&blob);
                unique.insert(digest.clone());
                let deps: Vec<_> = data.patterns.keys().cloned().collect();
                dependencies.insert(key,json!({"mode":a.mode,"kind":a.kind,"id":a.id,"revision":digest,"patterns":deps}));
                frozen.insert(key.to_owned(), Binding::copy(a.kind, &a.id, data));
            }
        }
        let mut style_deps = BTreeMap::new();
        for track in &mut doc.tracks {
            for (index, look) in track.looks.iter_mut().enumerate() {
                let style = look
                    .resolve(project)
                    .with_context(|| format!("轨道 {} 样式", track.id))?;
                let blob = serde_json::to_vec(&style)?;
                bytes += blob.len();
                ensure!(bytes <= 8 << 20, "解析后的技能依赖超过 8 MiB");
                style_deps.insert(
                    format!("{}_{index}", track.id),
                    json!({"id":style.id,"revision":hash(&blob)}),
                );
                *look = crate::style::Look::Copy(Box::new(style));
            }
        }
        doc.assets = frozen;
        let revision = hash(&serde_json::to_vec(&doc)?);
        let mut flight = Flight::preset(0);
        flight.shots.clear();
        flight.interval = 1;
        flight.budget = 2048;
        let mut duration = vec![1; order.len()];
        let mut cost = vec![1u32; order.len()];
        let mut starts = vec![0u32; order.len()];
        let mut period = self.training.interval;
        let mut lanes = BTreeMap::new();
        let mut visuals = BTreeMap::new();
        let mut sites = 0;
        let mut active = vec![false; order.len()];
        let mut peak_probes = 0;
        for &i in &order {
            let k = &doc.tracks[i];
            let mut base = 0;
            let mut enabled = k.enabled || matches!(k.action, Action::Warning(_));
            if let Some(parent) = &k.after {
                let p = doc.index(parent);
                enabled &= active[p];
                base = starts[p]
                    + if k.on == Signal::Start {
                        0
                    } else {
                        duration[p] - 1
                    };
                cost[i] = cost[p];
                if k.on == Signal::Hit
                    && let Some(&n) = lanes.get(&p)
                {
                    let s: &crate::flight::Shot = &flight.shots[n];
                    cost[i] = cost[i].saturating_mul(s.max_hits);
                }
            }
            starts[i] = base + k.delay;
            active[i] = enabled;
            match &k.action {
                Action::Zone(z) => duration[i] = z.duration,
                Action::Warning(w) => {
                    let z = doc.area(&w.area)?;
                    duration[i] = w.lead + 1;
                    let frames: Vec<_> = (0..=w.lead)
                        .map(|t| if k.enabled { w.samples(z, t) } else { vec![] })
                        .collect();
                    sites += frames.iter().map(Vec::len).sum::<usize>();
                    ensure!(sites <= 65536, "技能烘焙点数过多");
                    visuals.insert(i, frames);
                }
                Action::Projectile { asset, lane } => {
                    let a = &doc.assets[asset];
                    ensure!(a.kind == Kind::Flight, "请选择飞行物素材");
                    let f = Flight::parse(&serde_json::to_vec(&a.data()?.document)?)?;
                    let n = flight.shots.len();
                    flight.import_lane(f, *lane, n)?;
                    let shot = &flight.shots[n];
                    duration[i] = shot.ticks;
                    if enabled {
                        period =
                            period.max(starts[i] + shot.ticks + flight.chain.tail(&shot.links));
                    }
                    lanes.insert(i, n);
                }
                Action::Visual {
                    asset,
                    scale,
                    offset,
                } => {
                    let a = &doc.assets[asset];
                    let mut visual = a.data()?.visual(a.kind)?;
                    if doc.quality.is_some_and(|q| q.adaptive) {
                        fidelity::adapt(&mut visual.source);
                    }
                    let mut frames = visual.sample()?;
                    let scale = *scale
                        * if let Some(id) = &k.fit {
                            warning::extent(doc.area(id)?.region)
                        } else {
                            1.
                        };
                    duration[i] = frames.len() as u32;
                    for p in frames.iter_mut().flatten() {
                        p.position = std::array::from_fn(|j| offset[j] + p.position[j] * scale);
                        sites += 1;
                    }
                    ensure!(sites <= 65536, "技能烘焙点数过多");
                    visuals.insert(i, frames);
                }
                _ => {}
            }
            if enabled {
                period = period.max(starts[i] + duration[i]);
            }
        }
        ensure!(
            period <= 480 && period * self.training.rounds <= 2300,
            "含所有余效的轮长上限 480 t，排练全长上限 2300 t"
        );
        ensure!(
            self.training.interrupt.is_none_or(|x| x < period),
            "打断刻必须在轮次结束前"
        );
        ensure!(
            cost.iter().fold(0u32, |a, v| a.saturating_add(*v)) <= 128,
            "穿透分支展开超过每次施法 128 个事件片段"
        );
        let mut pulses = 0_u32;
        for &i in &order {
            if let Action::Zone(z) = &doc.tracks[i].action
                && active[i]
            {
                pulses += cost[i] * z.duration.div_ceil(z.interval);
            }
        }
        let tests =
            pulses as u64 * self.training.instances as u64 * self.training.targets.len() as u64;
        ensure!(
            tests <= 16384,
            "每轮区域判定超过 16384 次，请增大检测间隔或减少排练目标"
        );
        if !flight.shots.is_empty() {
            let plans = flight.plans()?;
            for (&i, &lane) in &lanes {
                peak_probes += plans[lane]
                    .moves
                    .iter()
                    .map(|m| m.steps.len() as u32)
                    .max()
                    .unwrap_or(0)
                    * cost[i];
            }
            ensure!(
                peak_probes * self.training.instances <= 880,
                "多路飞行物分段检测上界超过 880 次/刻"
            );
            crate::flight::chain::Tree::build(&flight)?;
        }
        let mut dependencies = json!({"assets":dependencies,"unique_sources":unique.len(),"bytes":bytes,"baked_sites":sites,"max_probes":peak_probes*self.training.instances});
        if !style_deps.is_empty() {
            dependencies["styles"] = json!(style_deps);
        }
        let mut grades = BTreeMap::new();
        if doc.quality.is_some() {
            for (&i, frames) in &visuals {
                let contour = doc.tracks[i].contour.unwrap_or_default();
                grades.insert(
                    i,
                    frames.iter().map(|p| fidelity::ranks(p, contour)).collect(),
                );
            }
        }
        Ok(Plan {
            grades,
            doc,
            order,
            duration,
            period,
            dependencies,
            revision,
            flight,
            lanes,
            visuals,
        })
    }
    pub fn index(&self, id: &str) -> usize {
        self.tracks
            .iter()
            .position(|t| t.id == id)
            .expect("validated parent")
    }
}
impl Plan {
    pub fn children(&self, id: Option<&str>, event: Signal) -> impl Iterator<Item = usize> + '_ {
        let owned = id.map(str::to_owned);
        self.order.iter().copied().filter(move |i| {
            let t = &self.doc.tracks[*i];
            (t.enabled || matches!(t.action, Action::Warning(_)))
                && t.after == owned
                && t.on == event
        })
    }
}
