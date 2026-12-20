//! Event graph for a single cast. Edges are expanded in parent-before-child
//! order once, shared by the deterministic rehearsal and the pack writer.
use super::*;
use crate::scene::{Scene, Source};
use std::collections::BTreeSet;

pub mod demo;
mod playback;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    Contact,
    Target,
    Caster,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Facing {
    World,
    Incoming,
    Normal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seek {
    Forward,
    Next,
    Caster,
    Target,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub on: Event,
    pub asset: String,
    pub enabled: bool,
    pub delay: u32,
    pub repeat: u32,
    pub gap: u32,
    pub chance: u32,
    pub anchor: Anchor,
    pub facing: Facing,
    pub yaw: f64,
    pub pitch: f64,
    pub scale: f64,
    pub inherit_color: bool,
    pub inherit_speed: bool,
}
impl Link {
    pub fn new(on: Event, asset: &str) -> Self {
        Self {
            on,
            asset: asset.into(),
            enabled: true,
            delay: 0,
            repeat: 1,
            gap: 4,
            chance: 100,
            anchor: Anchor::Contact,
            facing: Facing::World,
            yaw: 0.,
            pitch: 0.,
            scale: 1.,
            inherit_color: false,
            inherit_speed: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Content {
    Pattern {
        document: Value,
    },
    Scene {
        document: Value,
        patterns: BTreeMap<String, Value>,
    },
    Bolt {
        ticks: u32,
        speed: f64,
        seek: Seek,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub label: String,
    pub source: Content,
    pub links: Vec<Link>,
}
impl Asset {
    pub fn duration(&self) -> u32 {
        let n = match &self.source {
            Content::Pattern { document } => &document["timeline"]["duration_ticks"],
            Content::Scene { document, .. } => &document["duration_ticks"],
            Content::Bolt { ticks, .. } => return *ticks,
        };
        n.as_u64()
            .and_then(|x| x.try_into().ok())
            .unwrap_or_default()
    }
    pub fn events(&self) -> &'static [Event] {
        if matches!(self.source, Content::Bolt { .. }) {
            &[Event::Hit, Event::Block, Event::Lost, Event::End]
        } else {
            &[Event::End]
        }
    }
    pub(crate) fn sample(&self) -> Result<Vec<Vec<Site<'static>>>> {
        let duration = self.duration();
        ensure!(
            (1..=160).contains(&duration),
            "子效果「{}」需为 1 到 160 刻",
            self.label
        );
        let mut frames = Vec::new();
        let mut total = 0;
        let mut push = |sites: Vec<Site<'_>>| -> Result<()> {
            total += sites.len();
            ensure!(
                sites.len() <= 256
                    && total <= 8192
                    && sites
                        .iter()
                        .all(|s| s.dust.count <= 128 && s.position.iter().all(|x| x.abs() <= 64.)),
                "子效果「{}」超过每帧 256 点、全段 8192 点、单点 128 粒子或 64 格范围",
                self.label
            );
            frames.push(
                sites
                    .into_iter()
                    .map(|p| Site {
                        emitter: "chain",
                        index: p.index,
                        position: p.position,
                        dust: p.dust,
                    })
                    .collect(),
            );
            Ok(())
        };
        match &self.source {
            Content::Pattern { document } => {
                let fx = Effect::parse(&serde_json::to_vec(document)?)?;
                ensure!(
                    fx.version == "1.21.8" && fx.duration == duration,
                    "仅支持 1.21.8 子效果"
                );
                for t in 0..duration {
                    push(fx.frame(t)?)?;
                }
            }
            Content::Scene { document, patterns } => {
                let scene = Scene::parse(&serde_json::to_vec(document)?)?;
                ensure!(
                    scene.minecraft_version == "1.21.8" && scene.runtime.empty(),
                    "子场景只嵌入 1.21.8 视觉编排，含交互阶段或回调的场景请先另存为纯视觉版本"
                );
                let lib = scene.load(|key| {
                    Source::new(
                        key,
                        serde_json::to_vec(
                            patterns
                                .get(key)
                                .with_context(|| format!("缺少场景依赖 {key}"))?,
                        )?,
                        Default::default(),
                    )
                })?;
                ensure!(patterns.len() == lib.len(), "子场景中有多余依赖");
                for t in 0..duration {
                    push(scene.frame(&lib, t, None)?)?;
                }
            }
            Content::Bolt { speed, .. } => {
                ensure!(
                    (0.05..=1.).contains(speed),
                    "子弹速度范围为 0.05 到 1 格/刻"
                );
                return Ok(frames);
            }
        }
        ensure!(total > 0, "子效果「{}」没有可播放的粒子", self.label);
        Ok(frames)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chain {
    pub assets: BTreeMap<String, Asset>,
    pub depth: u32,
    pub per_cast: u32,
    pub per_tick: u32,
    pub pending: u32,
    pub seed: u32,
}
impl Default for Chain {
    fn default() -> Self {
        Self {
            assets: BTreeMap::new(),
            depth: 4,
            per_cast: 16,
            per_tick: 32,
            pending: 64,
            seed: 17,
        }
    }
}
impl Chain {
    pub(super) fn standard(&self) -> bool {
        self == &Self::default()
    }
    // Also called while the document is being edited, before graph validation.
    pub(crate) fn tail(&self, links: &[Link]) -> u32 {
        if links.is_empty() {
            return 0;
        }
        fn longest(
            c: &Chain,
            links: &[Link],
            level: u32,
            memo: &mut BTreeMap<(String, u32), u32>,
        ) -> u32 {
            if level > c.depth.min(5) {
                return 0;
            }
            links
                .iter()
                .filter(|l| l.enabled)
                .filter_map(|l| {
                    let a = c.assets.get(&l.asset)?;
                    let key = (l.asset.clone(), level);
                    let tail = if let Some(t) = memo.get(&key) {
                        *t
                    } else {
                        let t = longest(c, &a.links, level + 1, memo);
                        memo.insert(key, t);
                        t
                    };
                    Some(
                        l.delay
                            .saturating_add(l.repeat.saturating_sub(1).saturating_mul(l.gap))
                            .saturating_add(a.duration().saturating_sub(1))
                            .saturating_add(tail),
                    )
                })
                .max()
                .unwrap_or(0)
        }
        longest(self, links, 1, &mut BTreeMap::new())
    }
    fn validate(&self, doc: &Flight) -> Result<()> {
        ensure!(
            self.assets.len() <= 32
                && (1..=5).contains(&self.depth)
                && (1..=64).contains(&self.per_cast)
                && (1..=64).contains(&self.per_tick)
                && (1..=96).contains(&self.pending)
                && self.seed <= 9999,
            "连锁保护参数越界"
        );
        let edges = |links: &[Link], events: &[Event]| -> Result<()> {
            ensure!(links.len() <= 12, "每个来源最多 12 条连接");
            for l in links {
                ensure!(
                    self.assets.contains_key(&l.asset),
                    "找不到子效果 {}",
                    l.asset
                );
                ensure!(
                    events.contains(&l.on) && (l.facing != Facing::Normal || l.on == Event::Block),
                    "来源不支持该事件或法线"
                );
                ensure!(
                    l.delay <= 100
                        && (1..=8).contains(&l.repeat)
                        && (1..=60).contains(&l.gap)
                        && l.chance <= 100
                        && l.yaw.abs() <= 180.
                        && l.pitch.abs() <= 90.
                        && (0.1..=4.).contains(&l.scale),
                    "子效果时间、角度或缩放越界"
                );
            }
            Ok(())
        };
        for s in &doc.shots {
            edges(
                &s.links,
                &[
                    Event::Launch,
                    Event::Hit,
                    Event::Block,
                    Event::End,
                    Event::Lost,
                ],
            )?;
        }
        for (k, a) in &self.assets {
            ensure!(
                safe_id(k) && a.label.chars().count() <= 48,
                "子效果名称或 ID 无效"
            );
            edges(&a.links, a.events())?;
        }
        // Disabled and currently unreachable links are checked too.
        fn visit<'a>(
            c: &'a Chain,
            key: &'a str,
            stack: &mut BTreeSet<&'a str>,
            seen: &mut BTreeSet<&'a str>,
        ) -> Result<()> {
            if seen.contains(key) {
                return Ok(());
            }
            ensure!(
                stack.insert(key),
                "禁止循环触发，检查「{}」",
                c.assets[key].label
            );
            for l in &c.assets[key].links {
                visit(c, &l.asset, stack, seen)?;
            }
            stack.remove(key);
            seen.insert(key);
            Ok(())
        }
        let mut seen = BTreeSet::new();
        for k in self.assets.keys() {
            visit(self, k, &mut BTreeSet::new(), &mut seen)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Trace {
    pub slot: usize,
    pub asset: String,
    pub age: u32,
    pub from: V,
    pub pos: V,
    pub bolt: bool,
    pub outcome: Option<Event>,
}
#[derive(Default, Clone, Debug, Serialize)]
pub struct Activity {
    pub spawned: u32,
    pub finished: u32,
    pub blocked: u32,
    pub skipped: u32,
    pub active: u32,
    pub impacts: u32,
    pub lost: u32,
    pub starts: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub traces: Vec<Trace>,
}
impl Activity {
    pub(super) fn empty(&self) -> bool {
        self.active + self.spawned + self.blocked + self.skipped == 0
    }
}

pub(crate) struct Node {
    pub slot: usize,
    pub parent: Option<usize>,
    pub edge: Link,
    pub depth: u32,
    pub scale: f64,
    pub speed: f64,
    pub color: V,
    pub duration: u32,
    pub seek: Option<Seek>,
    pub frames: Vec<Vec<Site<'static>>>,
}
impl Node {
    pub fn draw(&self, t: u32) -> &[Site<'static>] {
        &self.frames[if self.seek.is_some() { 0 } else { t as usize }]
    }
}
#[derive(Default)]
pub(crate) struct Tree {
    pub nodes: Vec<Node>,
    worst: u32,
    sites: u32,
}
impl Tree {
    pub fn build(doc: &Flight) -> Result<Self> {
        let c = &doc.chain;
        c.validate(doc)?;
        let mut frames = BTreeMap::new();
        for (k, a) in &c.assets {
            frames.insert(k, a.sample()?);
        }
        let mut tree = Self::default();
        let mut counts = Vec::new();
        let mut i = 0;
        while i < doc.shots.len() + tree.nodes.len() {
            let parent = i.checked_sub(doc.shots.len());
            let slot = parent.map_or(i, |p| tree.nodes[p].slot);
            let shot = &doc.shots[slot];
            let links = parent.map_or(&shot.links, |p| &c.assets[&tree.nodes[p].edge.asset].links);
            for l in links.iter().filter(|l| l.enabled) {
                let a = &c.assets[&l.asset];
                let depth = parent.map_or(1, |p| tree.nodes[p].depth + 1);
                let repeats = l.repeat
                    * parent.map_or_else(
                        || if l.on == Event::Hit { shot.max_hits } else { 1 },
                        |p| counts[p],
                    );
                ensure!(
                    tree.nodes.len() < 128 && tree.worst + repeats <= 4096,
                    "连锁展开超出安全上限，减少连接、重复或穿透次数"
                );
                tree.worst += repeats;
                counts.push(repeats);
                let scale = parent.map_or(1., |p| tree.nodes[p].scale) * l.scale;
                ensure!(
                    (0.01..=8.).contains(&scale),
                    "累计缩放需在 0.01 到 8 倍之间"
                );
                let mut speed = parent.map_or(shot.speed, |p| tree.nodes[p].speed);
                let mut color = parent.map_or(shot.color, |p| tree.nodes[p].color);
                let mut seek = None;
                let mut data = frames[&l.asset].clone();
                if let Content::Bolt {
                    speed: v,
                    seek: mode,
                    ..
                } = a.source
                {
                    speed = if l.inherit_speed {
                        speed.clamp(0.05, 1.)
                    } else {
                        v
                    };
                    seek = Some(mode);
                    if !l.inherit_color {
                        color = [1., 0.88, 0.5];
                    }
                    data.push(vec![Site {
                        index: 0,
                        emitter: "bolt",
                        position: [0.; 3],
                        dust: ParticleIR {
                            role: Default::default(),
                            scale: 1.15,
                            count: 1,
                            delta: [0.; 3],
                            speed: 0.,
                            force: false,
                            kind: crate::particle::Kind::Dust,
                            params: Default::default(),
                            color,
                        },
                    }]);
                } else if !l.inherit_color
                    && let Some(s) = data.iter().flatten().next()
                {
                    color = s.dust.color;
                }
                for s in data.iter_mut().flatten() {
                    s.position = mul(s.position, scale);
                    s.dust.scale = (s.dust.scale * scale).clamp(0.01, 4.);
                    if l.inherit_color {
                        s.dust.color = color;
                    }
                    if l.inherit_speed {
                        s.dust.speed = (s.dust.speed * speed).min(16.);
                    }
                    tree.sites += 1;
                }
                ensure!(
                    tree.sites <= 65536,
                    "连锁展开超过 65536 点，请减少素材或缩短片段"
                );
                tree.nodes.push(Node {
                    slot,
                    parent,
                    edge: l.clone(),
                    depth,
                    scale,
                    speed,
                    color,
                    duration: a.duration(),
                    seek,
                    frames: data,
                });
            }
            i += 1;
            // Children beyond the configured depth only contribute refused attempts.
            if i >= doc.shots.len()
                && tree
                    .nodes
                    .get(i - doc.shots.len())
                    .is_some_and(|n| n.depth > c.depth)
            {
                break;
            }
        }
        Ok(tree)
    }
    pub fn edges(
        &self,
        slot: usize,
        parent: Option<usize>,
        event: Event,
    ) -> impl Iterator<Item = (usize, &Node)> {
        self.nodes
            .iter()
            .enumerate()
            .filter(move |(_, n)| n.slot == slot && n.parent == parent && n.edge.on == event)
    }
    pub fn salt(i: usize, repeat: u32, seed: u32) -> u32 {
        ((i as u32 + 1) * 53 + repeat * 29 + seed * 31) % 100
    }
}
