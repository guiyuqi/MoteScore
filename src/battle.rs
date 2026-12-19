//! A battle references finite performances. Scene time and hooks are sampled
//! separately from the four nested sets of particle births.
use crate::{
    budget::Budget,
    effect::Site,
    planning::{Priority, View},
    project::safe_id,
    scene::{Library, Scene, Source, runtime::Cursor},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

pub type Roster = BTreeMap<String, (Scene, Library)>;
pub const LEVELS: [&str; 5] = ["停发", "轮廓", "精简", "平衡", "完整"];
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Full,
    Static,
    #[default]
    Dynamic,
}
impl Mode {
    pub const ALL: [Self; 3] = [Self::Full, Self::Static, Self::Dynamic];
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "原始版",
            Self::Static => "静态优化版",
            Self::Dynamic => "动态调度版",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Static => "static",
            Self::Dynamic => "dynamic",
        }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cast {
    pub scene: String,
    pub label: String,
    pub demo: Option<String>,
    pub start: u32,
    pub offset: [f64; 3],
    pub scale: f64,
    pub priority: Priority,
    /// Optional half-open local time range with highest priority.
    pub focus: Option<[u32; 2]>,
    /// Opt-in, per active clip/emitter. Zero retains the original density ladder.
    #[serde(skip_serializing_if = "no_guard")]
    pub min_points: u8,
    pub static_tier: u8,
    pub static_delay: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<crate::anchor::Anchor>,
}
fn no_guard(x: &u8) -> bool {
    *x == 0
}
impl Default for Cast {
    fn default() -> Self {
        Self {
            scene: String::new(),
            label: String::new(),
            demo: None,
            start: 0,
            offset: [0.; 3],
            scale: 1.,
            priority: Priority::Normal,
            focus: None,
            min_points: 0,
            static_tier: 3,
            static_delay: 0,
            anchor: None,
        }
    }
}
impl Cast {
    pub fn begin(&self, mode: Mode) -> u32 {
        self.start.saturating_add(if mode == Mode::Static {
            self.static_delay
        } else {
            0
        })
    }
    pub(crate) fn rank(&self) -> u8 {
        self.priority as u8
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Battle {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub mode: Mode,
    pub commands: u32,
    pub requested: u32,
    pub sustain: u32,
    /// Distances from cast origin to nearest player. None disables culling.
    #[serde(default)]
    pub distances: Option<[u32; 3]>,
    pub casts: Vec<Cast>,
}
impl Default for Battle {
    fn default() -> Self {
        Self {
            format: "mc-particle-battle".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            id: "arena".into(),
            label: "战斗模拟".into(),
            mode: Mode::Dynamic,
            commands: 1750,
            requested: 1900,
            sustain: 800,
            distances: None,
            casts: vec![],
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Cost {
    pub cmds: u32,
    pub req: u32,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Row {
    pub tiers: Vec<Option<u8>>,
    pub commands: u32,
    pub requested: u32,
    pub active: u32,
    pub demand: u32,
    pub queue: u64,
    pub upper: u64,
    pub callbacks: Vec<String>,
    /// One-based slots. Distance culling is distinct from budget starvation.
    pub missed: Vec<usize>,
    pub culled: Vec<usize>,
    pub reserved: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub anchors: Vec<AnchorState>,
}
#[derive(Clone, Debug, Serialize)]
pub struct AnchorState {
    pub slot: usize,
    pub sample: crate::anchor::Sample,
    pub hit: Option<bool>,
}
#[derive(Clone, Debug)]
pub struct Run {
    pub duration: u32,
    pub rows: Vec<Row>,
    pub summary: Value,
    pub(crate) routes: Vec<Vec<Cursor>>,
    pub first_failure: Option<(usize, usize)>,
}
impl Run {
    pub fn length(&self, i: usize) -> u32 {
        self.routes[i].len() as u32
    }
    pub fn frame<'a>(&self, b: &Battle, lib: &'a Roster, t: u32) -> Result<Vec<Site<'a>>> {
        let mut out = vec![];
        self.visit_frame(b, lib, t, |_, site| out.push(site))?;
        Ok(out)
    }

    /// Visit only the points actually scheduled, with their zero-based cast index.
    pub fn visit_frame<'a>(
        &self,
        b: &Battle,
        lib: &'a Roster,
        t: u32,
        mut visit: impl FnMut(usize, Site<'a>),
    ) -> Result<()> {
        let row = self.rows.get(t as usize).context("超出战斗时间")?;
        for (i, tier) in row.tiers.iter().enumerate() {
            let Some(q) = *tier else { continue };
            if q == 0 {
                continue;
            }
            let c = b.casts.get(i).context("战斗实例变化，请重新试算")?;
            let local = t
                .checked_sub(c.begin(b.mode))
                .context("战斗时刻变化，请重新试算")?;
            let frame = b.layers(
                lib,
                i,
                self.routes[i]
                    .get(local as usize)
                    .context("战斗轨迹已变化")?,
            )?;
            for mut p in frame.into_iter().take(q as usize).flatten() {
                if let Some(a) = &c.anchor {
                    p.position = a.point(local, p.position);
                }
                for (x, v) in p.position.iter_mut().zip(c.offset) {
                    *x += v;
                }
                visit(i, p);
            }
        }
        Ok(())
    }
}
impl Battle {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 128 * 1024, "战斗文档过大");
        let b: Self = serde_json::from_slice(bytes)?;
        b.check()?;
        Ok(b)
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.format == "mc-particle-battle"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8"
                && safe_id(&self.id)
                && self.label.chars().count() <= 128,
            "无效战斗文档或游戏版本"
        );
        ensure!((1..=32).contains(&self.casts.len()), "需要 1 至 32 个实例");
        ensure!(
            (1..=16384).contains(&self.commands)
                && (1..=1_000_000).contains(&self.requested)
                && (1..=self.requested).contains(&self.sustain),
            "预算无效，持续额度不得超过单刻请求上限"
        );
        if let Some([n, m, f]) = self.distances {
            ensure!(
                n > 0 && n < m && m < f && f <= 512,
                "距离档位必须严格递增且不超过 512 格"
            )
        }
        for c in &self.casts {
            ensure!(
                safe_id(&c.scene)
                    && c.label.chars().count() <= 64
                    && c.start < 4096
                    && c.static_delay < 4096
                    && c.min_points <= 64
                    && (1..=4).contains(&c.static_tier)
                    && (0.05..=10.).contains(&c.scale)
                    && c.offset.iter().all(|x| x.abs() <= 512.),
                "实例的场景、位置、倍率、画质或时间无效"
            );
        }
        Ok(())
    }
    pub fn load(&self, dir: &Path) -> Result<Roster> {
        let mut out = Roster::new();
        self.check()?;
        let project = if dir.ends_with("content/mcfx-battles") {
            Some(crate::project::Project::open(
                dir.parent()
                    .and_then(Path::parent)
                    .context("无效工程路径")?,
            )?)
        } else {
            None
        };
        for c in &self.casts {
            if out.contains_key(&c.scene) {
                continue;
            }
            if let Some(p) = &project {
                let scene = Scene::parse(&p.read_scene(&c.scene)?)?;
                let sources = p.scene_library(&scene)?;
                out.insert(c.scene.clone(), (scene, sources));
                continue;
            }
            let name = dir.join(format!("{}.scene.json", c.scene));
            ensure!(
                !name.is_symlink() && fs::metadata(&name)?.len() <= 262144,
                "无效场景文件"
            );
            let doc = Scene::parse(&fs::read(&name)?)?;
            let lib = doc.load(|id| Source::read(dir, id))?;
            ensure!(doc.id == c.scene, "场景文件名与 ID 不一致");
            out.insert(doc.id.clone(), (doc, lib));
        }
        Ok(out)
    }
    pub(crate) fn order(&self) -> Vec<usize> {
        let mut v: Vec<_> = (0..self.casts.len()).collect();
        v.sort_by_key(|&i| std::cmp::Reverse(self.casts[i].rank()));
        v
    }
    fn routes(&self, lib: &Roster) -> Result<Vec<Vec<Cursor>>> {
        self.check()?;
        let mut routes = vec![];
        for c in &self.casts {
            let (doc, sources) = lib
                .get(&c.scene)
                .with_context(|| format!("缺少场景 {}", c.scene))?;
            ensure!(doc.id == c.scene && !doc.looping, "请选择同名的非循环场景");
            doc.validate(sources)?;
            let d = c
                .demo
                .as_ref()
                .or(doc.runtime.autoplay.as_ref())
                .map(|name| {
                    doc.runtime
                        .demos
                        .iter()
                        .find(|v| &v.id == name)
                        .with_context(|| format!("{} 缺少演示 {}", c.scene, name))
                })
                .transpose()?;
            let trace = doc.runtime.trace(doc, d)?;
            let len = trace.len() as u32;
            ensure!(
                c.begin(self.mode) + len <= 4096 && len > 0,
                "战斗上限 4096 t，请缩短时间或指定有限演示"
            );
            if let Some([a, b]) = c.focus {
                ensure!(a < b && b <= len, "优先区间必须在实例时长内");
            }
            if let Some(a) = &c.anchor {
                a.check(len, c.scale)?;
            }
            routes.push(trace);
        }
        Ok(routes)
    }
    /// Split sites into disjoint layers by original clip/emitter order. A
    /// promotion only emits the missing detail and never duplicates the base.
    pub(crate) fn layers<'a>(
        &self,
        lib: &'a Roster,
        i: usize,
        cursor: &Cursor,
    ) -> Result<[Vec<Site<'a>>; 4]> {
        let c = &self.casts[i];
        let (doc, sources) = lib.get(&c.scene).context("缺少引用场景")?;
        let mut ids = vec![];
        let points =
            doc.instance_frame(sources, cursor, View::Uniform(Some(0.)), Some(&mut ids))?;
        if let Some(a) = &c.anchor {
            ensure!(
                points
                    .iter()
                    .all(|p| p.dust.count != 0 || p.dust.delta == [0.; 3] || p.dust.speed == 0.),
                "锚定实例不支持定向速度，请改用位置动画"
            );
            if a.link {
                ensure!(
                    points
                        .iter()
                        .all(|p| p.position[0] == 0. && (0.0..=1.).contains(&p.position[2])),
                    "连线需要 X = 0、Z = 0 至 1 的归一化采样"
                );
            }
        }
        let mut layers = std::array::from_fn(|_| Vec::new());
        // Partition the original sample sequence without modifying source geometry.
        // Keep a fixed-size, evenly distributed silhouette, then add detail.
        if c.min_points > 0 && self.mode == Mode::Dynamic {
            let mut at = 0;
            while at < points.len() {
                let mut end = at + 1;
                while end < points.len()
                    && (ids[end] >> 17) == (ids[at] >> 17)
                    && points[end].emitter == points[at].emitter
                {
                    end += 1;
                }
                let n = end - at;
                let base = n.min(c.min_points as usize);
                for (j, site) in points[at..end].iter().enumerate() {
                    let mut site = site.clone();
                    for x in &mut site.position {
                        *x *= c.scale;
                        ensure!(x.abs() <= 1_000_000., "战斗位置超出范围");
                    }
                    let layer = if (j * base).div_ceil(n) != ((j + 1) * base).div_ceil(n) {
                        0
                    } else {
                        match j % 4 {
                            0 => 1,
                            2 => 2,
                            _ => 3,
                        }
                    };
                    layers[layer].push(site);
                }
                at = end;
            }
            return Ok(layers);
        }
        let mut last = None;
        let mut seq = 0usize;
        for (id, mut site) in ids.into_iter().zip(points) {
            let ci = (id >> 17) as usize;
            let group = (ci, site.emitter);
            if last != Some(group) {
                seq = 0;
                last = Some(group);
            }
            let k = match doc.clips[ci].priority {
                Priority::Core => seq * 2,
                Priority::Decorative => seq * 2 + 1,
                _ => seq,
            };
            let level = match k % 8 {
                0 => 0,
                4 => 1,
                2 | 6 => 2,
                _ => 3,
            };
            seq += 1;
            for x in &mut site.position {
                *x *= c.scale;
                ensure!(x.abs() <= 1_000_000., "战斗位置超出范围");
            }
            layers[level].push(site);
        }
        Ok(layers)
    }
    // Carry only what future protected frames cannot recover through refill.
    // Compute for the whole finite performance, even for a distant preview:
    // a player can move into range before the next cue.
    fn reserves(&self, lib: &Roster, routes: &[Vec<Cursor>], duration: usize) -> Result<Vec<u32>> {
        let mut needs = vec![0u32; duration];
        if self.mode != Mode::Dynamic {
            return Ok(needs);
        }
        let mut total = 0;
        for (i, c) in self
            .casts
            .iter()
            .enumerate()
            .filter(|(_, c)| c.min_points > 0)
        {
            for (t, cursor) in routes[i].iter().enumerate() {
                let layers = self.layers(lib, i, cursor)?;
                total += layers.iter().map(Vec::len).sum::<usize>();
                ensure!(total <= 4_000_000, "战斗原始发射点超过 400 万");
                let need = &mut needs[c.start as usize + t];
                *need = need
                    .saturating_add(cost(&layers[0])?.req)
                    .min(self.requested);
            }
        }
        let mut carry = 0;
        for n in needs.iter_mut().rev() {
            let next = (*n + carry)
                .min(self.requested)
                .saturating_sub(self.sustain);
            *n = carry;
            carry = next;
        }
        Ok(needs)
    }
    pub fn simulate(&self, lib: &Roster, eye: Option<[f64; 3]>) -> Result<Run> {
        let routes = self.routes(lib)?;
        let duration = self
            .casts
            .iter()
            .zip(&routes)
            .map(|(c, r)| c.begin(self.mode) + r.len() as u32)
            .max()
            .unwrap();
        let mut budget = Budget::new(duration + 160, false);
        let mut rows = Vec::new();
        let mut credit = self.requested;
        let mut counts = [0u32; 5];
        let mut calls = BTreeMap::new();
        let mut births = 0usize;
        let order = self.order();
        let reserved = self.reserves(lib, &routes, duration as usize)?;
        let mut coverage = vec![Coverage::default(); self.casts.len()];
        let mut first_failure = None;
        for (t, hold) in reserved.into_iter().enumerate() {
            let mut row = Row {
                tiers: vec![None; self.casts.len()],
                reserved: hold,
                ..Default::default()
            };
            let mut frames = vec![];
            for &i in &order {
                let c = &self.casts[i];
                let Some(tick) = (t as u32).checked_sub(c.begin(self.mode)) else {
                    continue;
                };
                let Some(cursor) = routes[i].get(tick as usize) else {
                    continue;
                };
                let doc = &lib[&c.scene].0;
                for h in &doc.runtime.hooks {
                    if h.at(doc) == Some(cursor.pos) {
                        row.callbacks.push(format!("{} · {}", i + 1, h.id));
                        *calls.entry(format!("{}/{}", c.scene, h.id)).or_insert(0u32) += 1;
                    }
                }
                let mut origin = c.offset;
                if let Some(a) = &c.anchor {
                    let s = a.bind.sample(tick);
                    for (x, offset) in origin.iter_mut().zip(s.frame.pos) {
                        *x += offset;
                    }
                    if a.bind.lock == Some(tick) {
                        row.callbacks.push(format!("{} · 锁定", i + 1));
                    }
                    let mut sample = s;
                    for p in [
                        &mut sample.caster.pos,
                        &mut sample.target,
                        &mut sample.frame.pos,
                    ] {
                        for (v, d) in p.iter_mut().zip(c.offset) {
                            *v += d;
                        }
                    }
                    let hit = a
                        .impact
                        .as_ref()
                        .filter(|h| h.tick == tick)
                        .map(|h| h.contains(sample.frame, sample.target, c.scale));
                    row.anchors.push(AnchorState {
                        slot: i + 1,
                        sample,
                        hit,
                    });
                    if let Some(yes) = hit {
                        row.callbacks.push(format!(
                            "{} · {}",
                            i + 1,
                            if yes { "命中目标" } else { "目标躲开" }
                        ));
                    }
                }
                let cap = match self.mode {
                    Mode::Full => 4,
                    Mode::Static => c.static_tier,
                    Mode::Dynamic => {
                        if let (Some(pos), Some([a, b, d])) = (eye, self.distances) {
                            let dist =
                                libm::sqrt((0..3).map(|j| (pos[j] - origin[j]).powi(2)).sum());
                            if dist <= a as f64 {
                                4
                            } else if dist <= b as f64 {
                                3
                            } else if dist <= d as f64 {
                                2
                            } else {
                                0
                            }
                        } else {
                            4
                        }
                    }
                };
                let layers = self.layers(lib, i, cursor)?;
                let n = layers.iter().map(Vec::len).sum::<usize>();
                births += n;
                ensure!(
                    births <= 4_000_000,
                    "战斗原始发射点超过 400 万，请减少实例或缩短时长"
                );
                row.demand += n as u32;
                row.active += 1;
                row.tiers[i] = Some(0);
                let focus = c.focus.is_some_and(|[a, b]| (a..b).contains(&tick));
                frames.push((i, layers, cap, focus));
            }
            frames.sort_by_key(|x| (self.casts[x.0].min_points == 0, !x.3));
            ensure!(row.demand <= 65536, "战斗单帧原始点数超过 65536");
            for pass in 0..2 {
                for (i, layers, cap, _) in &frames {
                    for l in if pass == 0 { 0..1 } else { 1..4 } {
                        if l >= *cap as usize || row.tiers[*i] != Some(l as u8) {
                            break;
                        }
                        let sites = &layers[l];
                        let cost = cost(sites)?;
                        let free = credit.saturating_sub(row.requested);
                        let available = if l == 0 && self.casts[*i].min_points > 0 {
                            free
                        } else {
                            free.saturating_sub(hold)
                        };
                        if self.mode == Mode::Dynamic
                            && (cost.cmds > self.commands - row.commands || cost.req > available)
                        {
                            break;
                        }
                        row.commands += cost.cmds;
                        row.requested = row
                            .requested
                            .checked_add(cost.req)
                            .context("单刻请求数超限")?;
                        row.tiers[*i] = Some(l as u8 + 1);
                        budget.observe(t as u32, sites);
                    }
                }
            }
            for (i, layers, cap, _) in frames {
                if layers.iter().any(|l| !l.is_empty()) {
                    let stats = &mut coverage[i];
                    stats.slot = i + 1;
                    stats.protected = self.casts[i].min_points > 0 && self.mode == Mode::Dynamic;
                    stats.frames += 1;
                    let visible = layers
                        .iter()
                        .take(row.tiers[i].unwrap() as usize)
                        .any(|v| !v.is_empty());
                    if cap == 0 {
                        row.culled.push(i + 1);
                        stats.culled += 1;
                    } else if !visible {
                        row.missed.push(i + 1);
                        stats.misses += 1;
                        stats.first_miss.get_or_insert(t);
                        if stats.protected {
                            first_failure.get_or_insert((t, i + 1));
                        }
                    } else {
                        stats.shown += 1;
                    }

                    counts[row.tiers[i].unwrap() as usize] += 1;
                } else {
                    row.tiers[i] = None;
                }
            }
            if self.mode == Mode::Dynamic {
                credit = (credit - row.requested + self.sustain).min(self.requested);
            }
            rows.push(row);
        }
        rows.resize(
            duration as usize + 160,
            Row {
                tiers: vec![None; self.casts.len()],
                ..Default::default()
            },
        );
        for (r, load) in rows.iter_mut().zip(budget.ticks) {
            r.queue = load.worst_queue();
            r.upper = load.queue_upper();
        }
        while rows.len() > duration as usize && rows.last().unwrap().upper == 0 {
            rows.pop();
        }
        for (i, s) in coverage.iter_mut().enumerate() {
            s.slot = i + 1;
            s.protected = self.casts[i].min_points > 0 && self.mode == Mode::Dynamic;
            if s.protected && s.frames == 0 {
                first_failure.get_or_insert((self.casts[i].start as usize, i + 1));
            }
        }
        let summary = json!({"id":self.id,"mode":self.mode,"duration_ticks":duration,
            "visibility":coverage,"guard_failed":first_failure.is_some(),
            "missed_frames":coverage.iter().map(|s|s.misses).sum::<usize>(),
            "fully_missed":coverage.iter().filter(|s|s.misses>0 && s.shown==0).count(),
            "instances":self.casts.len(),"peak_instances":rows.iter().map(|r|r.active).max(),
            "particle_commands":rows.iter().map(|r|u64::from(r.commands)).sum::<u64>(),
            "peak_sites":rows.iter().map(|r|r.commands).max(),"peak_requested":rows.iter().map(|r|r.requested).max(),
            "peak_per_queue":rows.iter().map(|r|r.queue).max(),"queue_upper":rows.iter().map(|r|r.upper).max(),
            "over_ticks":rows.iter().filter(|r|r.queue>16384).count(),"tiers":counts,"callbacks":calls});
        Ok(Run {
            duration,
            rows,
            summary,
            routes,
            first_failure,
        })
    }
}
#[derive(Clone, Default, Serialize)]
struct Coverage {
    slot: usize,
    protected: bool,
    frames: usize,
    shown: usize,
    misses: usize,
    culled: usize,
    first_miss: Option<usize>,
}
pub(crate) fn cost(sites: &[Site<'_>]) -> Result<Cost> {
    let req = sites
        .iter()
        .map(|p| u64::from(p.dust.count.max(1)))
        .sum::<u64>();
    ensure!(req <= i32::MAX as u64, "请求超出计分板范围");
    Ok(Cost {
        cmds: sites.len() as u32,
        req: req as u32,
    })
}
