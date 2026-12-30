//! Deployment settings live beside an effect. Each tier is an ordered subset
//! of actual emission sites. The budget never changes count, delta or force.
use crate::{
    budget::{Budget, CAPACITY, LoadTick},
    effect::{Effect, Site, valid_id},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    ReportOnly,
    Enforce,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    High,
    Balanced,
    Economy,
}
impl Quality {
    pub fn percent(self) -> usize {
        match self {
            Self::High => 100,
            Self::Balanced => 70,
            Self::Economy => 40,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Band {
    Near,
    Middle,
    Far,
    Culled,
}
impl Band {
    pub fn name(self) -> &'static str {
        match self {
            Self::Near => "近景",
            Self::Middle => "中景",
            Self::Far => "远景",
            Self::Culled => "剔除",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Culling {
    pub enabled: bool,
    pub near: u32,
    pub middle: u32,
    pub max_distance: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub mode: Mode,
    pub quality: Quality,
    pub commands: u32,
    pub requested: u32,
    pub culling: Culling,
    /// Opt-in for ordinary patterns and scene clips. Omission preserves
    /// existing files, which pick a single tier for the entire instance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_viewer: bool,
    #[serde(default)]
    pub weights: BTreeMap<String, u32>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            mode: Mode::ReportOnly,
            quality: Quality::Balanced,
            commands: 420,
            requested: 640,
            per_viewer: false,
            culling: Culling {
                enabled: true,
                near: 12,
                middle: 20,
                max_distance: 28,
            },
            weights: BTreeMap::new(),
        }
    }
}
pub fn sidecar(path: &Path) -> PathBuf {
    let mut stem = path.file_stem().unwrap_or_default().to_os_string();
    if path
        .file_stem()
        .is_some_and(|v| Path::new(v).extension().is_some_and(|e| e == "mcfx"))
    {
        stem = Path::new(&stem).file_stem().unwrap().to_owned();
    }
    stem.push(".budget.json");
    path.with_file_name(stem)
}
impl Policy {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 65536, "预算文件超过 64 KB");
        let p: Self = serde_json::from_slice(bytes)?;
        p.validate()?;
        Ok(p)
    }
    pub fn read(path: &Path) -> Result<Self> {
        ensure!(fs::metadata(path)?.len() <= 65536, "预算文件超过 64 KB");
        Self::parse(&fs::read(path)?)
    }
    pub fn beside(path: &Path) -> Result<Self> {
        let config = sidecar(path);
        if config.try_exists()? {
            Self::read(&config)
        } else {
            Ok(Self::default())
        }
    }
    pub fn validate(&self) -> Result<()> {
        let c = self.culling;
        ensure!(
            (1..=16384).contains(&self.commands) && (1..=1_000_000).contains(&self.requested),
            "每实例每 tick 命令需在 1..16384，请求数在 1..1000000"
        );
        ensure!(
            c.near >= 1 && c.near < c.middle && c.middle < c.max_distance && c.max_distance <= 512,
            "距离需满足 1 ≤ 近景 < 中景 < 最远 ≤ 512"
        );
        ensure!(
            self.weights.len() <= 128
                && self
                    .weights
                    .iter()
                    .all(|(id, n)| valid_id(id) && (1..=4).contains(n)),
            "图层权重需为 1 至 4 的整数"
        );
        Ok(())
    }
    pub fn active(&self) -> bool {
        self.mode == Mode::Enforce
    }
    pub fn distance_enabled(&self) -> bool {
        self.active() && self.culling.enabled
    }
    pub fn split_audience(&self) -> bool {
        self.per_viewer && self.distance_enabled()
    }
    pub fn band(&self, distance: Option<f64>) -> Band {
        if !self.distance_enabled() {
            return Band::Near;
        }
        let d = distance.unwrap_or(f64::INFINITY);
        let c = self.culling;
        if d <= c.near as f64 {
            Band::Near
        } else if d <= c.middle as f64 {
            Band::Middle
        } else if d <= c.max_distance as f64 {
            Band::Far
        } else {
            Band::Culled
        }
    }
    pub(crate) fn check_source(&self, e: &Effect) -> Result<()> {
        self.validate()?;
        if self.active() {
            ensure!(
                e.counts.peak <= 65536 && e.counts.total <= 2_000_000 && e.counts.events <= 4096,
                "抽稀前超过保护上限，每 tick 最多 65536 点，整段最多 200 万点及 4096 个发射时刻"
            );
        }
        Ok(())
    }
    pub(crate) fn select(&self, e: &Effect, tick: u32, sites: &[Site<'_>], band: Band) -> Vec<u32> {
        let mut all = (0..sites.len() as u32).collect::<Vec<_>>();
        if !self.active() {
            return all;
        }
        if self.distance_enabled() && band == Band::Culled {
            return vec![];
        }
        all = self.reduce(sites, all, self.quality.percent(), true);
        if self.split_audience() {
            // Socket protection may exchange two indices. Protect *within*
            // the preceding tier so every far point is also a middle/near
            // point, including sparse parent branches and duplicate positions.
            e.protect_branches(sites, tick, &mut all);
            for (from, ratio) in [(Band::Near, 65), (Band::Middle, 54)] {
                if band == from || all.is_empty() {
                    break;
                }
                let subset = all
                    .iter()
                    .map(|&i| sites[i as usize].clone())
                    .collect::<Vec<_>>();
                let mut local =
                    self.reduce(&subset, (0..subset.len() as u32).collect(), ratio, false);
                e.protect_branches(&subset, tick, &mut local);
                all = local.into_iter().map(|j| all[j as usize]).collect();
            }
            return all;
        }
        if self.distance_enabled() && band != Band::Near {
            all = self.reduce(sites, all, 65, false);
            if band == Band::Far {
                all = self.reduce(sites, all, 54, false);
            }
        }
        e.protect_branches(sites, tick, &mut all);
        all
    }

    // Weighted fair allocation with an initial chance for each active group.
    // A group has a uniform price. An unaffordable spray cannot block cheap sites.
    fn reduce(&self, sites: &[Site<'_>], ids: Vec<u32>, percent: usize, first: bool) -> Vec<u32> {
        if ids.is_empty() {
            return ids;
        }
        let mut lookup = BTreeMap::new();
        let mut groups: Vec<Group> = vec![];
        for &i in &ids {
            let site = &sites[i as usize];
            let cost = site.dust.count.max(1);
            let priority = if site.index & crate::effect::PROTECTED_INDEX != 0 {
                2
            } else {
                u8::from(site.index & crate::effect::RELEASE_INDEX == 0)
            };
            let g = *lookup
                .entry((site.emitter, site.dust.kind, cost, priority))
                .or_insert_with(|| {
                    let weight = if first {
                        *self.weights.get(site.emitter).unwrap_or(&2)
                    } else {
                        1
                    };
                    groups.push(Group {
                        principal: priority,
                        weight,
                        cost,
                        ids: vec![],
                        take: 0,
                    });
                    groups.len() - 1
                });
            groups[g].ids.push(i);
        }
        let target = (ids.len() * percent)
            .div_ceil(100)
            .max(groups.len())
            .min(self.commands as usize);
        let mut left = self.requested;
        if target == ids.len()
            && groups
                .iter()
                .map(|g| g.ids.len() as u64 * u64::from(g.cost))
                .sum::<u64>()
                <= u64::from(left)
        {
            return ids;
        }
        let mut queue = BinaryHeap::new();
        for (i, g) in groups.iter().enumerate() {
            queue.push((g.principal, true, u64::from(g.weight), Reverse(i)));
        }
        let mut n = 0;
        while n < target {
            let Some((_, _, _, Reverse(i))) = queue.pop() else {
                break;
            };
            let g = &mut groups[i];
            if g.cost > left {
                continue;
            }
            left -= g.cost;
            g.take += 1;
            n += 1;
            if g.take < g.ids.len() {
                let score =
                    ((g.ids.len() as u64 * u64::from(g.weight)) << 32) / (g.take + 1) as u64;
                queue.push((g.principal, false, score, Reverse(i)));
            }
        }
        let mut chosen = Vec::with_capacity(n);
        for g in groups {
            // Midpoints of equal intervals preserve the full contour instead of
            // truncating it. Use distinct strata on repeated trail source points.
            let len = g.ids.len();
            let repeated = len > 2
                && g.ids[1..]
                    .iter()
                    .take(64)
                    .any(|i| sites[*i as usize].index == sites[g.ids[0] as usize].index);
            for j in 0..g.take {
                let at = if repeated && len >= 2 * g.take {
                    let start = j * len / g.take;
                    let width = (j + 1) * len / g.take - start;
                    start
                        + (((j as u32).wrapping_mul(0x9e3779b9) as u64 * width as u64) >> 32)
                            as usize
                } else {
                    (2 * j + 1) * len / (2 * g.take)
                };
                chosen.push(g.ids[at]);
            }
        }
        chosen.sort_unstable();
        chosen
    }
}

struct Group {
    principal: u8,
    weight: u32,
    cost: u32,
    ids: Vec<u32>,
    take: usize,
}
pub(crate) fn retain(sites: &mut Vec<Site<'_>>, ids: &[u32]) {
    let mut keep = ids.iter().copied().peekable();
    let mut i = 0u32;
    sites.retain(|_| {
        let selected = keep.next_if_eq(&i).is_some();
        i += 1;
        selected
    });
}

pub(crate) struct Output {
    pub policy: Policy,
    pub band: Band,
    pub kept: Vec<Vec<u32>>,
    pub particles: serde_json::Value,
    pub ticks: Vec<LoadTick>,
    pub layers: BTreeMap<String, Vec<LoadTick>>,
}

impl Effect {
    /// Materialise the chosen view only when a deployment setting changes.
    /// Keep indices, not duplicated 3D coordinates, for playback and seeking.
    pub fn set_output(&mut self, p: &Policy, band: Band) -> Result<()> {
        let band = if p.distance_enabled() {
            band
        } else {
            Band::Near
        };
        if self
            .output
            .as_ref()
            .is_some_and(|o| o.policy == *p && o.band == band)
        {
            return Ok(());
        }
        self.output = None;
        p.check_source(self)?;
        if !p.active() {
            return Ok(());
        }
        let mut profile = Budget::new(
            self.duration + if self.looping { 0 } else { 160 },
            self.looping,
        );
        let mut layers = BTreeMap::new();
        if self.layer_ids().len() * self.duration as usize <= 1_000_000 {
            for id in self.layer_ids() {
                layers.insert(id.to_owned(), Budget::new(self.duration, self.looping));
            }
        }
        let mut kept = Vec::with_capacity(self.duration as usize);
        let mut total = 0;
        for tick in 0..self.duration {
            let mut sites = self.raw_frame(tick, true)?;
            let selection = p.select(self, tick, &sites, band);
            total += selection.len();
            ensure!(total <= 1_000_000, "抽稀后整段仍超过 100 万点");
            retain(&mut sites, &selection);
            profile.observe(tick, &sites);
            for group in sites.chunk_by(|a, b| a.emitter == b.emitter) {
                if let Some(layer) = layers.get_mut(group[0].emitter) {
                    layer.observe(tick, group);
                }
            }
            kept.push(selection);
        }
        self.output = Some(Output {
            policy: p.clone(),
            band,
            kept,
            particles: profile.breakdown(),
            ticks: profile.ticks,
            layers: layers.into_iter().map(|(k, v)| (k, v.ticks)).collect(),
        });
        Ok(())
    }
    pub fn original_index(&self, t: u32, idx: usize) -> usize {
        let selected = self
            .output
            .as_ref()
            .map_or(idx, |o| o.kept[t as usize][idx] as usize);
        self.focus_origin(t, selected)
    }
    /// The loop case covers a complete steady-state period. A one-shot retains
    /// the decay tail and the last delayed instance, even outside the edit range.
    pub fn predict(&self, instances: u32, spacing: u32) -> Result<Vec<LoadTick>> {
        self.aggregate(instances, spacing, true)
    }
    /// Common start interval with every launch inside the first cycle.
    /// Scan short timelines exactly and sample a bounded grid on long effects.
    pub fn recommend_spacing(&self, n: u32) -> Result<u32> {
        ensure!((1..=64).contains(&n), "实例数为 1 至 64");
        if n == 1 {
            return Ok(0);
        }
        let single = self.predict(1, 0)?;
        let max = (self.duration - 1) / (n - 1);
        if max == 0 {
            return Ok(0);
        }
        let steps = (6_000_000 / (single.len() as u32 * n)).clamp(1, max);
        let mut best = (u64::MAX, u64::MAX, u64::MAX, 0);
        for gap in (0..=steps)
            .map(|j| (u64::from(j) * u64::from(max) / u64::from(steps)) as u32)
            .chain([self.duration / n])
        {
            let len = single.len();
            let end = if self.looping {
                len
            } else {
                len + ((n - 1) * gap) as usize
            };
            let mut score = (0, 0, 0, gap);
            for t in 0..end {
                let mut combined = LoadTick::default();
                for i in 0..n {
                    let offset = (i * gap) as usize;
                    if self.looping {
                        combined.add(single[(t + len - offset) % len]);
                    } else if let Some(v) = t.checked_sub(offset).and_then(|i| single.get(i)) {
                        combined.add(*v);
                    }
                }
                score.0 = score.0.max(combined.commands);
                score.1 = score.1.max(combined.requested);
                score.2 = score.2.max(combined.worst_queue());
                if score >= best {
                    break;
                }
            }
            best = score.min(best);
        }
        Ok(best.3)
    }
    pub fn predict_source(&self, instances: u32, spacing: u32) -> Result<Vec<LoadTick>> {
        self.aggregate(instances, spacing, false)
    }
    fn aggregate(&self, instances: u32, spacing: u32, use_budget: bool) -> Result<Vec<LoadTick>> {
        ensure!(
            (1..=64).contains(&instances) && spacing <= 72000,
            "实例数为 1 至 64，间隔为 0 至 72000 tick"
        );
        let tail;
        let ticks = if use_budget && let Some(o) = &self.output {
            &o.ticks[..]
        } else if self.looping {
            self.source_profile()
                .ok_or_else(|| anyhow::anyhow!("负载超出分析上限"))?
        } else {
            tail = self.with_tail()?;
            &tail[..]
        };
        let len = ticks.len();
        let span = if self.looping {
            len
        } else {
            len + (instances - 1) as usize * spacing as usize
        };
        ensure!(
            span <= 1_000_000,
            "预测跨度超过 100 万 tick，请减小间隔或实例数"
        );
        let mut all = vec![LoadTick::default(); span];
        for j in 0..instances {
            let shift = (j * spacing) as usize;
            for (i, v) in ticks.iter().enumerate() {
                all[(i + shift) % span].add(*v);
            }
        }
        Ok(all)
    }
}

pub fn totals(load: &[LoadTick]) -> Value {
    let peak = |metric: fn(&LoadTick) -> u64| load.iter().map(metric).max().unwrap_or_default();
    let commands = peak(|v| v.commands);
    json!({"particle_commands":load.iter().map(|v|v.commands).sum::<u64>(),
        "requested_particles":load.iter().map(|v|v.requested).sum::<u64>(),
        "peak_sites":commands,"peak_tick":load.iter().position(|t|t.commands==commands),
        "peak_requested":peak(|v|v.requested),"peak_expected_demand":peak(LoadTick::alive),
        "peak_upper_bound":peak(LoadTick::upper),"peak_per_queue":peak(LoadTick::worst_queue),
        "queue_upper":peak(LoadTick::queue_upper),"capacity":CAPACITY,"span":load.len()})
}
