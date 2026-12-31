//! A scene references effects by ID. Each clip has an explicit source interval,
//! a finite repeat count and a placement. Child clocks never advance independently.
use crate::{
    automation::{Automation, Control as P},
    budget::{Budget, LoadTick},
    effect::{Effect, LayerMap, Site},
    pack::hash,
    planning::{Limits, Priority, View},
    project::safe_id,
    quality::{self, Band, Mode, Policy, Quality, totals},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, sync::Arc};

mod cues;
mod light;
pub mod runtime;
pub use cues::{Cue, Link, QualityKey};
pub use runtime::{Gate, Runtime};
const MAX_SCENE_BYTES: usize = 256 * 1024;
pub const MAX_TIME: u32 = 72_000;
pub const MAX_CLIPS: usize = 64;
const TAIL: u32 = 160;
type V = [f64; 3];
fn is_zero(x: &u32) -> bool {
    *x == 0
}
fn one() -> u32 {
    1
}
fn unit() -> f64 {
    1.
}
fn white() -> V {
    [1.; 3]
}
fn on() -> bool {
    true
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub effect: String,
    #[serde(default)]
    pub label: String,
    pub start: u32,
    #[serde(default)]
    pub first: u32,
    pub length: u32,
    #[serde(default = "one")]
    pub repeats: u32,
    #[serde(default = "on")]
    pub enabled: bool,
    /// A closed interval of permissible launch ticks. None locks the start.
    #[serde(default)]
    pub window: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quality_keys: Vec<QualityKey>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub automation: Automation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Gate>,
    #[serde(default)]
    pub offset: V,
    #[serde(default)]
    pub rotation_deg: V,
    #[serde(default = "unit")]
    pub scale: f64,
    #[serde(default = "white")]
    pub tint: V,
    #[serde(default)]
    pub quality: Option<Quality>,
    #[serde(default, skip_serializing_if = "Priority::normal")]
    pub priority: Priority,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swap_rb: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lane: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub duration_ticks: u32,
    #[serde(rename = "loop")]
    pub looping: bool,
    pub clips: Vec<Clip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_score: Option<Box<crate::effect::stroke::palette::Score>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<Cue>,
    #[serde(default, skip_serializing_if = "Runtime::empty")]
    pub runtime: Runtime,
    #[serde(default, skip_serializing_if = "Limits::standard")]
    pub budget: Limits,
}
pub struct Source {
    pub effect: Effect,
    pub policy: Policy,
    pub bytes: Vec<u8>,
    pub label: String,
    pub digest: String,
}
pub type Library = BTreeMap<String, Arc<Source>>;
impl Source {
    pub fn new(id: &str, bytes: Vec<u8>, policy: Policy) -> Result<Self> {
        ensure!(
            safe_id(id) && bytes.len() <= 4_000_000,
            "效果 ID 或文件大小不合规"
        );
        let effect = Effect::parse(&bytes)?;
        ensure!(effect.id == id, "文件名与效果 ID 不符，期望 {id}");
        policy.validate()?;
        let doc: Value = serde_json::from_slice(&bytes)?;
        let label = doc["label"].as_str().unwrap_or(id).to_owned();
        Ok(Self {
            effect,
            policy,
            label,
            digest: hash(&bytes),
            bytes,
        })
    }
    pub fn duration(&self) -> u32 {
        self.effect.duration
    }
    pub fn read(dir: &Path, id: &str) -> Result<Self> {
        ensure!(safe_id(id), "无效效果 ID");
        let path = dir.join(format!("{id}.mcfx.json"));
        let cfg = quality::sidecar(&path);
        ensure!(
            !path.is_symlink() && !cfg.is_symlink() && fs::metadata(&path)?.len() <= 4_000_000,
            "无效效果路径"
        );
        Self::new(id, fs::read(&path)?, Policy::beside(&path)?)
    }
}
impl Clip {
    pub fn new(id: &str, length: u32) -> Self {
        Self {
            effect: id.to_owned(),
            label: String::new(),
            start: 0,
            first: 0,
            length,
            repeats: 1,
            enabled: true,
            window: None,
            link: None,
            quality_keys: vec![],
            automation: Automation::new(),
            when: None,
            offset: [0.; 3],
            rotation_deg: [0.; 3],
            scale: 1.,
            tint: white(),
            quality: None,
            priority: Priority::Normal,
            swap_rb: false,
            lane: 0,
        }
    }
    pub fn span(&self) -> u32 {
        self.length.saturating_mul(self.repeats)
    }
    pub fn end(&self) -> u32 {
        self.start.saturating_add(self.span())
    }
    pub fn local(&self, t: u32) -> Option<u32> {
        (self.enabled && t >= self.start && t < self.end())
            .then(|| self.first + (t - self.start) % self.length)
    }
    pub fn policy(&self, s: &Source) -> Policy {
        self.policy_for(s, self.quality)
    }
    pub(crate) fn policy_for(&self, s: &Source, q: Option<Quality>) -> Policy {
        let mut p = s.policy.clone();
        if let Some(q) = q {
            if !p.active() {
                p.culling.enabled = false;
                p.commands = 16384;
                p.requested = 1_000_000;
            }
            p.mode = Mode::Enforce;
            p.quality = q;
        }
        p
    }
    pub(crate) fn origin(&self, s: &Source, t: u32) -> V {
        let shift = LayerMap::rotation(self.rotation_deg).vector(s.effect.offset(t));
        std::array::from_fn(|i| {
            self.offset[i]
                + self.scale * shift[i]
                + self.parameter(&s.effect.parameters, [P::X, P::Y, P::Z][i], t)
        })
    }
    // Only count=0 deltas are vectors. A positive count carries axis-wise spread.
    pub(crate) fn sample<'a>(
        &self,
        s: &'a Source,
        t: u32,
        p: &Policy,
        b: Band,
    ) -> Result<Vec<Site<'a>>> {
        self.sample_ids(s, t, p, b, None)
    }
    pub(crate) fn sample_ids<'a>(
        &self,
        s: &'a Source,
        t: u32,
        p: &Policy,
        b: Band,
        indices: Option<&mut Vec<u32>>,
    ) -> Result<Vec<Site<'a>>> {
        if b == Band::Culled {
            return Ok(Vec::new());
        }
        let mut sites = s.effect.raw_frame(t, p.active())?;
        let defs = &s.effect.parameters;
        let param = |k| self.parameter(defs, k, t);
        let take = (sites.len() as f64 * param(P::Reveal)).round() as usize;
        sites.truncate(take);
        // Keep the original birth index through both density and LOD sampling.
        let density = param(P::Density);
        let mut kept = Vec::new();
        if density < 1. {
            let limit = (density * 4294967296.) as u64;
            kept = sites
                .iter()
                .enumerate()
                .filter(|(_, site)| u64::from(site.index.reverse_bits()) < limit)
                .map(|(i, _)| i as u32)
                .collect();
            quality::retain(&mut sites, &kept);
        }
        if p.active() {
            let mut ids = p.select(&s.effect, t, &sites, b);
            quality::retain(&mut sites, &ids);
            if let Some(out) = indices {
                if density < 1. {
                    for id in &mut ids {
                        *id = kept[*id as usize];
                    }
                }
                *out = ids;
            }
        } else if let Some(out) = indices {
            if density < 1. {
                *out = kept;
            } else {
                out.extend(0..sites.len() as u32);
            }
        }
        let r = LayerMap::rotation(self.rotation_deg);
        let yaw = self.angle(defs, t);
        let spin = (yaw != 0.).then(|| LayerMap::rotation([0., yaw, 0.]));
        let axes = [param(P::Radius), param(P::Height), param(P::Radius)];
        let shape = |v: V| std::array::from_fn(|i| v[i] * axes[i]);
        let transform = |v: V| {
            let v = shape(v);
            r.vector(spin.as_ref().map_or(v, |m| m.vector(v)))
                .map(|x| x * self.scale)
        };
        let rgb = [param(P::Red), param(P::Green), param(P::Blue)];
        let size = param(P::Size);
        let speed = param(P::Velocity);
        for site in &mut sites {
            site.position = transform(site.position);
            site.dust.speed *= speed;
            if site.dust.count == 0 {
                site.dust.delta = transform(site.dust.delta);
            } else {
                site.dust.delta = shape(site.dust.delta).map(|x| x * self.scale);
            }
            if site.dust.kind.tint() {
                if let crate::particle::Params::Transition(ref mut end) = site.dust.params {
                    if self.swap_rb {
                        end.swap(0, 2);
                    }
                    for ((dst, tint), gain) in end.iter_mut().zip(self.tint).zip(rgb) {
                        *dst = (*dst * tint * gain).clamp(0., 1.);
                    }
                }
                if self.swap_rb {
                    site.dust.color.swap(0, 2);
                }
                site.dust.scale = (site.dust.scale * size).clamp(0.01, 4.);
                for ((dst, tint), gain) in site.dust.color.iter_mut().zip(self.tint).zip(rgb) {
                    *dst = (*dst * tint * gain).clamp(0., 1.);
                }
            }
        }
        Ok(sites)
    }
}
impl Scene {
    pub fn empty(id: &str) -> Self {
        Self {
            format: "mc-particle-scene".into(),
            schema_version: 1,
            minecraft_version: "1.21.8".into(),
            id: id.into(),
            label: "我的场景".into(),
            duration_ticks: 160,
            looping: false,
            clips: vec![],
            color_score: None,
            cues: vec![],
            runtime: Runtime::default(),
            budget: Limits::default(),
        }
    }
    /// Dense automation can exceed the file limit from indentation alone.
    pub fn document_bytes(&self) -> Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec_pretty(self)?;
        if bytes.len() > MAX_SCENE_BYTES {
            bytes = serde_json::to_vec(self)?;
        }
        ensure!(
            bytes.len() <= MAX_SCENE_BYTES,
            "场景超过 256 KiB，请减少片段或自动化关键帧"
        );
        Ok(bytes)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_SCENE_BYTES, "场景文件超过 256 KiB");
        let doc: Self = serde_json::from_slice(bytes)?;
        doc.check()?;
        Ok(doc)
    }
    pub fn check(&self) -> Result<()> {
        self.budget.validate()?;
        ensure!(
            self.format == "mc-particle-scene"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8",
            "需要 1.21.8 的场景文件"
        );
        ensure!(
            safe_id(&self.id) && self.label.chars().count() <= 128,
            "场景 ID 或名称不合规"
        );
        ensure!(
            (1..=MAX_TIME).contains(&self.duration_ticks) && self.clips.len() <= MAX_CLIPS,
            "场景最长 72000 t，最多 64 条轨道"
        );
        self.check_cues()?;
        self.check_lights()?;
        self.runtime.check(self)?;
        for (i, c) in self.clips.iter().enumerate() {
            let row = i + 1;
            for (&k, lane) in &c.automation {
                lane.check(k, &BTreeMap::new(), MAX_TIME)
                    .with_context(|| format!("第 {row} 段"))?;
            }
            ensure!(
                safe_id(&c.effect) && c.lane <= 64 && c.label.chars().count() <= 128,
                "第 {row} 轨的引用或名称无效"
            );
            ensure!(
                (1..=64).contains(&c.repeats)
                    && c.length > 0
                    && c.end() <= self.duration_ticks
                    && c.first.saturating_add(c.length) <= MAX_TIME,
                "第 {row} 轨超出时间范围"
            );
            ensure!(
                c.offset
                    .iter()
                    .chain(&c.rotation_deg)
                    .all(|x| x.abs() <= 1e5)
                    && (0.01..=100.).contains(&c.scale)
                    && c.tint.iter().all(|x| (0.0..=1.0).contains(x)),
                "第 {row} 轨的空间或颜色参数无效"
            );
            if let Some([a, b]) = c.window {
                ensure!(
                    a <= c.start && c.start <= b && b <= self.duration_ticks - c.span(),
                    "第 {row} 轨的错峰范围无效"
                )
            }
        }
        Ok(())
    }
    pub fn load(&self, read: impl FnMut(&str) -> Result<Source>) -> Result<Library> {
        self.load_cached(&mut Library::new(), read)
    }
    pub(crate) fn load_cached(
        &self,
        cache: &mut Library,
        mut read: impl FnMut(&str) -> Result<Source>,
    ) -> Result<Library> {
        self.check()?;
        let mut library = Library::new();
        let mut bytes = 0;
        for clip in &self.clips {
            if !library.contains_key(&clip.effect) {
                let s = match cache.entry(clip.effect.clone()) {
                    std::collections::btree_map::Entry::Vacant(e) => e
                        .insert(Arc::new(read(&clip.effect).with_context(|| {
                            format!("找不到或无法读取效果 {}", clip.effect)
                        })?))
                        .clone(),
                    std::collections::btree_map::Entry::Occupied(e) => e.get().clone(),
                };
                bytes += s.bytes.len();
                ensure!(bytes <= 64_000_000, "场景引用超过 64 MB");
                library.insert(clip.effect.clone(), s);
            }
        }
        self.validate(&library)?;
        Ok(library)
    }
    pub fn validate(&self, lib: &Library) -> Result<()> {
        self.check()?;
        let mut ticks = 0;
        for c in &self.clips {
            let s = lib
                .get(&c.effect)
                .with_context(|| format!("缺少效果 {}", c.effect))?;
            ensure!(
                s.effect.id == c.effect && c.first + c.length <= s.duration(),
                "{} 的源片段超出 {} t",
                c.effect,
                s.duration()
            );
            for (&k, lane) in &c.automation {
                lane.check(k, &s.effect.parameters, s.duration())
                    .with_context(|| format!("{} 的自动化无效", c.effect))?;
            }
            if c.enabled {
                ticks += c.span();
                self.policy_at(c, s, 0).check_source(&s.effect)?;
                for key in &c.quality_keys {
                    self.policy_at(c, s, key.tick).check_source(&s.effect)?;
                }
            }
        }
        ensure!(ticks <= 1_000_000, "轨道累计超过 100 万 tick");
        Ok(())
    }
    pub fn frame<'a>(
        &self,
        lib: &'a Library,
        t: u32,
        distance: Option<f64>,
    ) -> Result<Vec<Site<'a>>> {
        self.frame_at(lib, t, View::Uniform(distance))
    }
    pub fn frame_at<'a>(&self, lib: &'a Library, t: u32, view: View) -> Result<Vec<Site<'a>>> {
        self.indexed_frame(lib, t, view, None)
    }
    pub fn indexed_frame<'a>(
        &self,
        lib: &'a Library,
        t: u32,
        view: View,
        indices: Option<&mut Vec<u64>>,
    ) -> Result<Vec<Site<'a>>> {
        let mut cursor = self.runtime.cursor();
        cursor.pos = t;
        self.instance_frame(lib, &cursor, view, indices)
    }
    pub fn instance_frame<'a>(
        &self,
        lib: &'a Library,
        cursor: &runtime::Cursor,
        view: View,
        mut indices: Option<&mut Vec<u64>>,
    ) -> Result<Vec<Site<'a>>> {
        let t = cursor.pos;
        ensure!(t < self.duration_ticks, "时刻不在场景内");
        let mut points = vec![];
        for (i, c) in self.clips.iter().enumerate() {
            if !cursor.active(&self.runtime, c) {
                continue;
            }
            let Some(local) = c.local(t) else { continue };
            let s = lib.get(&c.effect).context("引用缺失")?;
            let p = self.policy_at(c, s, local - c.first);
            let origin = c.origin(s, local);
            let band = p.band(view.distance(origin, &self.budget));
            let mut ids = Vec::new();
            let mut part =
                c.sample_ids(s, local, &p, band, indices.is_some().then_some(&mut ids))?;
            if let Some(out) = indices.as_deref_mut() {
                out.extend(ids.into_iter().map(|id| ((i as u64) << 17) | u64::from(id)));
            }
            ensure!(
                points.len() + part.len() <= 65536,
                "联合预览单帧超过 65536 点，请降低质量"
            );
            self.grade_clip(lib, t, c, origin, &mut part);
            for point in &mut part {
                for (v, x) in point.position.iter_mut().zip(origin) {
                    *v += x;
                }
            }
            points.extend(part);
        }
        Ok(points)
    }
    /// Dilate around the scene origin. Keep sample counts, dust size,
    /// camera positions, timing and source documents untouched.
    pub fn scale_layout(&mut self, factor: f64) -> Result<()> {
        ensure!(factor.is_finite() && factor > 0., "场地倍率必须为正数");
        let mut next = self.clone();
        for c in &mut next.clips {
            c.scale *= factor;
            c.offset = c.offset.map(|x| x * factor);
            for axis in [P::X, P::Y, P::Z] {
                if let Some(lane) = c.automation.get_mut(&axis) {
                    lane.value = lane.value.map(|x| x * factor);
                    for key in &mut lane.keys {
                        key.value *= factor;
                    }
                }
            }
        }
        next.check()?;
        *self = next;
        Ok(())
    }
    pub fn dependencies(&self, lib: &Library) -> Value {
        let mut ids = BTreeMap::new();
        for c in &self.clips {
            let s = &lib[&c.effect];
            ids.insert(&c.effect, json!({"sha256":s.digest,"policy":s.policy}));
        }
        json!(ids)
    }
}

/// Per-clip history starts empty, even for a source authored as a loop. Only
/// the scene's clock can wrap the tail into the beginning of a new cycle.
#[derive(Clone)]
pub struct Mix {
    pub ticks: Vec<LoadTick>,
    pub tracks: Vec<Vec<LoadTick>>,
    pub starts: Vec<u32>,
}
impl Mix {
    pub fn new(doc: &Scene, lib: &Library, distance: Option<f64>) -> Result<Self> {
        Self::at(doc, lib, View::Uniform(distance))
    }
    pub(crate) fn track(
        doc: &Scene,
        c: &Clip,
        lib: &Library,
        view: View,
        total: &mut usize,
    ) -> Result<Vec<LoadTick>> {
        if !c.enabled {
            return Ok(vec![]);
        }
        let s = &lib[&c.effect];

        let mut local = Budget::new(c.span() + TAIL, false);
        for t in 0..c.length {
            let k = c.first + t;
            let policy = doc.policy_at(c, s, t);
            let band = policy.band(view.distance(c.origin(s, k), &doc.budget));
            let sites = c.sample(s, k, &policy, band)?;
            *total += sites.len() * c.repeats as usize;
            ensure!(
                *total <= 2_000_000,
                "场景超过 200 万发射点，请降低轨道质量或减少重复"
            );
            for r in 0..c.repeats {
                local.observe(t + r * c.length, &sites);
            }
        }
        Ok(local.ticks)
    }
    pub fn at(doc: &Scene, lib: &Library, view: View) -> Result<Self> {
        doc.validate(lib)?;
        let mut total = 0;
        let tracks = doc
            .clips
            .iter()
            .map(|c| Self::track(doc, c, lib, view, &mut total))
            .collect::<Result<_>>()?;
        let span = doc.duration_ticks + if doc.looping { 0 } else { TAIL };
        let starts = doc.clips.iter().map(|c| c.start).collect();
        let mut result = Self {
            ticks: vec![LoadTick::default(); span as usize],
            tracks,
            starts,
        };
        result.rebuild();
        Ok(result)
    }
    fn overlay(dst: &mut [LoadTick], src: &[LoadTick], start: u32) {
        for (i, t) in src.iter().enumerate() {
            dst[(i + start as usize) % dst.len()].add(*t);
        }
    }
    pub fn rebuild(&mut self) {
        self.ticks.fill(LoadTick::default());
        for (v, &s) in self.tracks.iter().zip(&self.starts) {
            Self::overlay(&mut self.ticks, v, s);
        }
    }
    /// Load at a master tick including any tails from earlier loop cycles.
    pub fn contribution(&self, index: usize, tick: u32) -> LoadTick {
        let mut v = LoadTick::default();
        let n = self.ticks.len();
        let mut local = (tick as usize + n - self.starts[index] as usize) % n;
        while let Some(t) = self.tracks[index].get(local) {
            v.add(*t);
            local += n;
        }
        v
    }
    pub fn summary(&self) -> Value {
        let mut out = totals(&self.ticks);
        out["tracks"] = json!(
            self.tracks
                .iter()
                .zip(&self.starts)
                .map(|(v, &start)| {
                    let mut m = totals(v);
                    m["start"] = json!(start);
                    m
                })
                .collect::<Vec<_>>()
        );
        out
    }
    /// Lexicographic minimization. A bounded coordinate search keeps locked
    /// cues in place and never accepts a worse global score.
    pub fn stagger(&mut self, doc: &Scene) {
        let units = doc.units();
        let movable = units.len();
        if movable == 0 {
            return;
        }
        let cap = (8_000_000 / (self.ticks.len() * movable)).clamp(4, 401) as u32;
        let score = |v: &[LoadTick]| {
            let mut key = (0, 0, 0, 0u64);
            for t in v {
                key.0 = key.0.max(t.commands);
                key.1 = key.1.max(t.requested);
                key.2 = key.2.max(t.worst_queue());
                key.3 += t.commands * t.commands;
            }
            key
        };
        let mut best = score(&self.ticks);
        let mut scratch = self.ticks.clone();
        for _ in 0..3 {
            let mut changed = false;
            for (members, [a, b]) in &units {
                let (a, b) = (*a, *b);
                let i = members[0];
                let c = &doc.clips[i];
                let mut base = vec![LoadTick::default(); self.ticks.len()];
                for (j, v) in self.tracks.iter().enumerate() {
                    if !members.contains(&j) {
                        Self::overlay(&mut base, v, self.starts[j]);
                    }
                }
                let n = (b - a).min(cap);
                let old = self.starts[i];
                let mut choice = old;
                for s in (0..=n)
                    .map(|j| a + j * (b - a) / n)
                    .chain(old.saturating_sub(2).max(a)..=(old + 2).min(b))
                {
                    if s == old {
                        continue;
                    }
                    scratch.copy_from_slice(&base);
                    for &j in members {
                        let start = (s as i64 + self.starts[j] as i64 - old as i64) as u32;
                        Self::overlay(&mut scratch, &self.tracks[j], start);
                    }
                    let next = score(&scratch);
                    if next < best
                        || (next == best
                            && choice != old
                            && s.abs_diff(c.start) < choice.abs_diff(c.start))
                    {
                        best = next;
                        choice = s;
                    }
                }
                if choice != old {
                    changed = true;
                    for &j in members {
                        self.starts[j] =
                            (choice as i64 + self.starts[j] as i64 - old as i64) as u32;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.rebuild();
    }
}
