//! Scene budgets are evaluated at near range. Observer positions are inspection
//! views, so moving a camera cannot silently change a game export.
use crate::{
    budget::{CAPACITY, LoadTick},
    quality::{Mode, Policy, Quality, totals},
    scene::{Clip, Library, Mix, Scene},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Decorative,
    #[default]
    Normal,
    Important,
    Core,
}
impl Priority {
    pub fn normal(&self) -> bool {
        *self == Self::Normal
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Decorative => "装饰",
            Self::Normal => "普通",
            Self::Important => "重要",
            Self::Core => "核心",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub commands: u32,
    pub requested: u32,
    pub queue: u32,
    pub instances: u32,
    pub reserve: u32,
    pub distance_lod: bool,
    pub observers: Vec<[f64; 3]>,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            commands: 2400,
            requested: 2600,
            queue: CAPACITY as u32,
            instances: 1,
            reserve: 5,
            distance_lod: false,
            observers: vec![[0., 1.6, 8.], [0., 1.6, 16.], [0., 1.6, 24.]],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Uniform(Option<f64>),
    Observer([f64; 3]),
    Together,
}
impl View {
    pub fn distance(self, origin: [f64; 3], limits: &Limits) -> Option<f64> {
        let d = |p: [f64; 3]| libm::sqrt((0..3).map(|i| (origin[i] - p[i]).powi(2)).sum());
        match self {
            Self::Uniform(v) => v,
            Self::Observer(p) => Some(d(p)),
            Self::Together => limits.observers.iter().copied().map(d).reduce(f64::min),
        }
    }
}
impl Scene {
    pub fn policy(&self, c: &Clip, s: &crate::scene::Source) -> Policy {
        self.distance_policy(c.policy(s))
    }
    pub fn policy_at(&self, c: &Clip, s: &crate::scene::Source, local: u32) -> Policy {
        self.distance_policy(c.policy_for(s, c.quality_at(local)))
    }
    fn distance_policy(&self, mut p: Policy) -> Policy {
        if self.budget.distance_lod && !p.distance_enabled() {
            if !p.active() {
                p.mode = Mode::Enforce;
                p.quality = Quality::High;
                p.commands = 16384;
                p.requested = 1_000_000;
            }
            p.culling = Policy::default().culling;
        }
        p
    }
}
impl Limits {
    pub fn standard(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=1_048_576).contains(&self.commands)
                && (1..=64_000_000).contains(&self.requested)
                && (1..=CAPACITY as u32).contains(&self.queue)
                && (1..=64).contains(&self.instances)
                && self.reserve <= 90,
            "场景预算范围无效"
        );
        ensure!(
            (1..=8).contains(&self.observers.len())
                && self.observers.iter().flatten().all(|v| v.abs() <= 100000.),
            "需要 1 至 8 个有效观察位置"
        );
        Ok(())
    }
    pub fn targets(&self) -> [u64; 3] {
        [self.commands, self.requested, self.queue]
            .map(|v| u64::from(v) * u64::from(100 - self.reserve) / 100)
    }
    pub fn peaks(&self, m: &Mix) -> [u64; 3] {
        let mut peaks = [0; 3];
        for &t in &m.ticks {
            let v = t.copies(self.instances);
            for (a, b) in peaks
                .iter_mut()
                .zip([v.commands, v.requested, v.worst_queue()])
            {
                *a = (*a).max(b)
            }
        }
        peaks
    }
    pub fn fits(&self, m: &Mix) -> bool {
        self.peaks(m)
            .into_iter()
            .zip(self.targets())
            .all(|(v, cap)| v <= cap)
    }
    pub fn assess(&self, m: &Mix) -> Value {
        let ticks = m
            .ticks
            .iter()
            .map(|&t| t.copies(self.instances))
            .collect::<Vec<_>>();
        let mut stats = totals(&ticks);
        let [commands, requested, queue] = self.targets();
        stats["targets"] = json!({"commands":commands,"requested":requested,"queue":queue});
        stats["instances"] = json!(self.instances);
        stats["reserve"] = json!(self.reserve);
        stats["within_target"] = json!(self.fits(m));
        stats["queue_risk"] = json!(ticks.iter().any(|t| t.queue_upper() > CAPACITY));
        let peak = ticks.iter().map(LoadTick::worst_queue).max().unwrap_or(0);
        stats["queue_tick"] = json!(ticks.iter().position(|t| t.worst_queue() == peak));
        stats
    }
    // Compare the worst relative excess, then all overflowing ticks, including
    // decay after the last emission. Integer scores make results reproducible.
    fn excess(&self, m: &Mix) -> (u128, u128) {
        let caps = self.targets();
        let (mut peak, mut area) = (0, 0);
        for &t in &m.ticks {
            let v = t.copies(self.instances);
            for (a, b) in [v.commands, v.requested, v.worst_queue()]
                .into_iter()
                .zip(caps)
            {
                let e =
                    (u128::from(a.saturating_sub(b)) * 1_000_000).div_ceil(u128::from(b.max(1)));
                peak = peak.max(e);
                area += e;
            }
        }
        (peak, area)
    }
}

/// The author, timing-only and allocated versions are separate immutable inputs
/// to the render/compare tools. Only explicit apply/save mutates a project.
pub struct Plan {
    pub staggered: Scene,
    pub result: Scene,
    pub before: Value,
    pub shifted: Value,
    pub after: Value,
}
impl Plan {
    pub fn compute(doc: &Scene, lib: &Library) -> Result<Self> {
        let mut m = Mix::new(doc, lib, Some(0.))?;
        let limits = &doc.budget;
        let before = limits.assess(&m);
        let mut staggered = doc.clone();
        m.stagger(doc);
        staggered.apply_starts(&m.starts)?;
        let shifted = limits.assess(&m);
        // Keep authored timing if it already fits, or if a command-oriented
        // stagger would worsen the combined excess (e.g. long-lived dust).
        let mut result = staggered.clone();
        let authored = doc.clips.iter().map(|c| c.start).collect::<Vec<_>>();
        if m.starts != authored {
            let score = limits.excess(&m);
            m.starts = authored;
            m.rebuild();
            if limits.fits(&m) || limits.excess(&m) < score {
                result = doc.clone();
            } else {
                m.starts = staggered.clips.iter().map(|c| c.start).collect();
                m.rebuild();
            }
        }
        let mut history = Vec::new();
        // One rung at a time within a priority class. Never touch a core track.
        // Keep prior arrays to restore redundant cuts without resampling.
        for priority in [Priority::Decorative, Priority::Normal, Priority::Important] {
            for tier in [Quality::Balanced, Quality::Economy] {
                let mut order = (0..result.clips.len())
                    .filter(|&i| {
                        let c = &result.clips[i];
                        let p = result.policy(c, &lib[&c.effect]);
                        c.enabled
                            && c.priority == priority
                            && (!p.active() || p.quality.percent() > tier.percent())
                    })
                    .collect::<Vec<_>>();
                order.sort_by_key(|&i| {
                    std::cmp::Reverse(m.tracks[i].iter().map(|t| t.commands).sum::<u64>())
                });
                for i in order {
                    let score = limits.excess(&m);
                    if score.0 == 0 {
                        break;
                    }
                    let mut c = result.clips[i].clone();
                    c.quality = Some(tier);
                    let track = Mix::track(&result, &c, lib, View::Uniform(Some(0.)), &mut 0)?;
                    let old = std::mem::replace(&mut m.tracks[i], track);
                    m.rebuild();
                    if limits.excess(&m) < score {
                        history.push((i, result.clips[i].quality, old));
                        result.clips[i] = c;
                    } else {
                        m.tracks[i] = old;
                        m.rebuild();
                    }
                }
            }
        }
        // Restore the most valuable content first if another cut made it redundant.
        for (i, quality, old) in history.into_iter().rev() {
            let score = limits.excess(&m);
            let reduced = std::mem::replace(&mut m.tracks[i], old);
            m.rebuild();
            if limits.excess(&m) <= score {
                result.clips[i].quality = quality;
            } else {
                m.tracks[i] = reduced;
                m.rebuild();
            }
        }
        result.validate(lib)?;
        let after = limits.assess(&m);
        Ok(Self {
            staggered,
            result,
            before,
            shifted,
            after,
        })
    }
    /// Recover detail in quiet intervals, without splitting clips or touching
    /// authored keys. Recheck *all* ticks, including repeated cycles and tails.
    pub fn segmented(doc: &Scene, lib: &Library) -> Result<Self> {
        use crate::scene::QualityKey;
        let mut plan = Self::compute(doc, lib)?;
        if plan.after["within_target"] != true || plan.result == *doc {
            return Ok(plan);
        }
        let mut m = Mix::new(&plan.result, lib, Some(0.))?;
        let mut order = (0..doc.clips.len()).collect::<Vec<_>>();
        order.sort_by_key(|&i| std::cmp::Reverse(doc.clips[i].priority));
        let mut total = m.ticks.iter().map(|t| t.commands).sum::<u64>();
        for i in order {
            let c = &doc.clips[i];
            let tier = plan.result.clips[i].quality;
            if c.quality == tier
                || !c.quality_keys.is_empty()
                || c.priority == Priority::Core
                || c.length < 10
            {
                continue;
            }
            let n = (c.length / 5).min(4);
            let mut restore = vec![false; n as usize];
            for quarter in 0..n as usize {
                restore[quarter] = true;
                let mut proposed = plan.result.clips[i].clone();
                proposed.quality = c.quality;
                proposed.quality_keys.clear();
                let mut prev = true;
                for (k, &full) in restore.iter().enumerate() {
                    if prev != full {
                        proposed.set_key(QualityKey {
                            tick: k as u32 * c.length / n,
                            quality: if full { None } else { tier },
                        });
                        prev = full;
                    }
                }
                let track = Mix::track(
                    &plan.result,
                    &proposed,
                    lib,
                    View::Uniform(Some(0.)),
                    &mut 0,
                )?;
                let commands = |track: &[LoadTick]| track.iter().map(|t| t.commands).sum::<u64>();
                let next = total - commands(&m.tracks[i]) + commands(&track);
                let old = std::mem::replace(&mut m.tracks[i], track);
                m.rebuild();
                if next > total && next <= 2_000_000 && doc.budget.fits(&m) {
                    total = next;
                    plan.result.clips[i] = proposed;
                } else {
                    restore[quarter] = false;
                    m.tracks[i] = old;
                    m.rebuild();
                }
            }
        }
        plan.result.validate(lib)?;
        plan.after = doc.budget.assess(&m);
        Ok(plan)
    }
    pub fn report(&self, doc: &Scene, lib: &Library) -> Result<Value> {
        let mut observers = vec![];
        for (i, &p) in doc.budget.observers.iter().enumerate() {
            let view = View::Observer(p);
            observers.push(json!({"index":i,"position":p,
              "before":doc.budget.assess(&Mix::at(doc,lib,view)?),
              "after":doc.budget.assess(&Mix::at(&self.result,lib,view)?)}));
        }
        let together = doc
            .budget
            .assess(&Mix::at(&self.result, lib, View::Together)?);
        Ok(
            json!({"before":self.before,"staggered":self.shifted,"after":self.after,
             "observers":observers,"together":together,"basis":"near_synchronized",
             "scene":self.result,"staggered_scene":self.staggered}),
        )
    }
}
