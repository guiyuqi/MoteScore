//! Non-destructive local appearance. A dab is keyed by a material sample,
//! never by its projected location, draw order or post-LOD ordinal.
use super::super::PROTECTED_INDEX;
use super::{Birth, Effect, Lane, Mark, Mode, Plan, Vec3};
use crate::effect::{Site, Source};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Locks {
    pub position: bool,
    pub emission: bool,
    pub grain: bool,
    pub color: bool,
    pub continuity: bool,
    pub intensity: bool,
}

/// Inclusive range in a single source's material address space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub first: u32,
    pub last: u32,
    #[serde(default = "one")]
    pub weight: f64,
}
fn one() -> f64 {
    1.
}
impl Default for Span {
    fn default() -> Self {
        Self {
            first: 0,
            last: 0,
            weight: 1.,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Brush {
    pub name: String,
    pub enabled: bool,
    pub emitter: String,
    pub instance: String,
    pub binding: Option<usize>,
    pub layer: Option<usize>,
    pub start: u32,
    pub end: u32,
    pub fade_in: u32,
    pub fade_out: u32,
    pub signature: String,
    pub weights: BTreeMap<u32, f64>,
    pub spans: Vec<Span>,
    pub opacity: f64,
    pub color: Option<Vec3>,
    pub offset: Vec3,
    pub grain: f64,
    pub density: f64,
    pub glow: f64,
    pub mode: Option<Mode>,
    pub locks: Locks,
}
impl Default for Brush {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            emitter: String::new(),
            instance: String::new(),
            binding: None,
            layer: None,
            start: 0,
            end: 0,
            fade_in: 0,
            fade_out: 0,
            signature: String::new(),
            weights: BTreeMap::new(),
            spans: vec![],
            opacity: 1.,
            color: None,
            offset: [0.; 3],
            grain: 1.,
            density: 1.,
            glow: 1.,
            mode: None,
            locks: Locks::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BrushPoint {
    pub emitter: String,
    pub instance: String,
    pub binding: Option<usize>,
    pub layer: Option<usize>,
    pub id: u32,
    pub index: u32,
    pub signature: String,
    pub position: Vec3,
    pub color: Vec3,
    pub scale: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BrushStats {
    /// Counts are commands, except missing which counts distinct material IDs.
    pub matched: usize,
    pub emitted: usize,
    pub missing: usize,
    pub stale: bool,
    pub unsupported: usize,
}

impl Brush {
    pub fn from_point(p: &BrushPoint) -> Self {
        Self {
            emitter: p.emitter.clone(),
            instance: p.instance.clone(),
            binding: p.binding,
            layer: p.layer,
            signature: p.signature.clone(),
            ..Self::default()
        }
    }
    pub fn from_mark(m: &Mark) -> Self {
        Self {
            emitter: m.emitter.clone(),
            instance: m.instance.clone(),
            binding: m.binding,
            layer: m.layer,
            signature: m.signature.clone(),
            weights: BTreeMap::from([(m.id, 1.)]),
            ..Self::default()
        }
    }
    fn address(
        &self,
        emitter: &str,
        instance: &str,
        binding: Option<usize>,
        layer: Option<usize>,
    ) -> bool {
        // A plain point 10 and point 10 in a nested event are unrelated.
        let event = self.binding.is_some() || self.layer.is_some() || !self.instance.is_empty();
        self.emitter == emitter
            && !emitter.is_empty()
            && event == binding.is_some()
            && (self.instance.is_empty() || self.instance == instance)
            && (self.binding.is_none() || self.binding == binding)
            && (self.layer.is_none() || self.layer == layer)
    }
    pub fn matches(&self, p: &BrushPoint) -> bool {
        self.address(&p.emitter, &p.instance, p.binding, p.layer)
            && (self.signature.is_empty() || self.signature == p.signature)
    }
    pub fn weight(&self, id: u32) -> f64 {
        self.weights
            .get(&id)
            .copied()
            .or_else(|| {
                self.spans
                    .iter()
                    .rev()
                    .find(|s| (s.first..=s.last).contains(&id))
                    .map(|s| s.weight)
            })
            .unwrap_or(0.)
    }
    /// The envelope is sampled on the command's birth tick, never on
    /// subsequent visible ages of that same particle.
    pub fn opacity_at(&self, tick: u32, duration: u32) -> f64 {
        let end = if self.end == 0 {
            duration
        } else {
            self.end.min(duration)
        };
        if !self.enabled || !(self.start..end).contains(&tick) {
            return 0.;
        }
        let ramp = |n: u32, d: u32| {
            if d == 0 {
                1.
            } else {
                (n as f64 / d as f64).min(1.)
            }
        };
        self.opacity
            * ramp(tick - self.start, self.fade_in).min(ramp(end - 1 - tick, self.fade_out))
    }

    pub(super) fn validate(&self, duration: u32) -> Result<usize> {
        let ratio = |x: f64| (0.0..=1.).contains(&x);
        ensure!(
            self.name.chars().count() <= 48
                && !self.name.chars().any(char::is_control)
                && (self.emitter.is_empty() || crate::effect::valid_id(&self.emitter))
                && self.instance.len() <= 256
                && !self.instance.chars().any(char::is_control)
                && self.signature.len() <= 96
                && !self.signature.chars().any(char::is_control)
                && self.binding.is_none_or(|n| n < 16)
                && self.layer.is_none_or(|n| n < 8)
                && self.start < duration
                && self.fade_in <= 72000
                && self.fade_out <= 72000
                && (self.end == 0 || self.start < self.end && self.end <= duration),
            "局部绘制的名称、来源或时段无效"
        );
        ensure!(
            ratio(self.opacity)
                && ratio(self.density)
                && (0.1..=3.).contains(&self.grain)
                && (0.0..=2.).contains(&self.glow)
                && self.offset.iter().all(|x| x.abs() <= 8.)
                && self.color.is_none_or(|c| c.into_iter().all(ratio)),
            "局部绘制的强度、颜色、颗粒、密度、余辉或偏移量超出范围"
        );
        ensure!(
            self.weights.len() <= 16384
                && self.spans.len() <= 128
                && self
                    .weights
                    .iter()
                    .all(|(&id, &w)| id & PROTECTED_INDEX == 0 && ratio(w))
                && self.spans.iter().all(|s| s.first <= s.last
                    && s.last - s.first < 16384
                    && (s.first | s.last) & PROTECTED_INDEX == 0
                    && ratio(s.weight)),
            "局部绘制点号、权重或范围无效，单段最多 16384 点"
        );
        Ok(self.weights.len()
            + self
                .spans
                .iter()
                .map(|s| (s.last - s.first + 1) as usize)
                .sum::<usize>())
    }
}

// Fingerprint the bind pose and sampling topology, excluding changes to
// animation, coloring, output type and the camera. Keep no source JSON in IR.
pub(in crate::effect) fn signature(s: &Source) -> String {
    let mut h = Sha256::new();
    match s {
        Source::Points { points, .. } => {
            h.update(b"points");
            for p in points {
                for x in p.position {
                    h.update(x.to_le_bytes())
                }
            }
        }
        Source::Generator { kind, settings } => {
            h.update(kind);
            let mut update = |v: &serde_json::Value| h.update(v.to_string());
            match kind.as_str() {
                "skeleton" => {
                    for p in settings["points"].as_array().into_iter().flatten() {
                        update(&p["at"]);
                        update(&p["joint"]);
                    }
                    for e in settings["edges"].as_array().into_iter().flatten() {
                        update(&e["ends"]);
                        update(&e["samples"]);
                    }
                }
                "surface" => {
                    for key in ["count", "layout", "reference", "seed"] {
                        update(&settings[key]);
                    }
                }
                _ => update(&settings["count"]),
            }
        }
    }
    format!("{:x}", h.finalize())[..24].to_owned()
}

impl crate::effect::EmitterIR {
    pub(super) fn arc_ids(&self) -> Vec<u32> {
        let Some(stroke) = &self.geometry.stroke else {
            return vec![];
        };
        (0..self.placement.copies())
            .flat_map(|n| {
                stroke
                    .ids
                    .iter()
                    .map(move |id| n * crate::effect::stroke::STRIDE + id)
            })
            .collect()
    }
}

impl Lane {
    pub(super) fn id(&self, index: u32) -> u32 {
        if self.binding.is_some() {
            index & 31
        } else {
            let i = index & !PROTECTED_INDEX;
            self.arc_ids.get(i as usize).copied().unwrap_or(i)
        }
    }
    fn point(&self, index: u32, position: Vec3, color: Vec3, scale: f64) -> BrushPoint {
        BrushPoint {
            emitter: self.emitter.clone(),
            instance: self.instance.clone(),
            binding: self.binding,
            layer: self.layer,
            id: self.id(index),
            index,
            signature: self.signature.clone(),
            position,
            color,
            scale,
        }
    }
}

impl Effect {
    /// Signature for a whole emitter's direct material samples. Event
    /// instances and independent bodies have their own addresses.
    pub fn brush_signature(&self, emitter: &str) -> Option<&str> {
        self.emitters
            .iter()
            .find(|r| r.id == emitter)
            .map(|r| r.brush_signature.as_str())
    }
    /// World-space bind candidates for the current tick. Even an opt-out
    /// effect is paintable before a vision program is added to its document.
    pub fn brush_points(&self, tick: u32) -> Result<Vec<BrushPoint>> {
        ensure!(tick < self.duration, "局部绘制超出时间轴");
        if let Some(p) = self.focus.as_ref().and_then(|f| f.vision.as_ref()) {
            return Ok(p.rows[tick as usize]
                .iter()
                .map(|b| p.lanes[b.lane].point(b.index, b.origin, b.dust.color, b.dust.scale))
                .collect());
        }
        let mut lanes = vec![];
        let events = super::assign::event_lanes(self, &mut lanes);
        let sources: HashMap<_, _> = self
            .emitters
            .iter()
            .map(|r| (r.id.as_str(), (&r.brush_signature, r.arc_ids())))
            .collect();
        Ok(self
            .frame(tick)?
            .into_iter()
            .map(|s| {
                let id = s.index & !PROTECTED_INDEX;
                if let Some(&i) = events.get(&(id & !31)) {
                    let mut p = lanes[i].point(s.index, s.position, s.dust.color, s.dust.scale);
                    p.emitter = s.emitter.to_owned();
                    p
                } else {
                    BrushPoint {
                        emitter: s.emitter.to_owned(),
                        signature: sources[s.emitter].0.clone(),
                        index: s.index,
                        id: sources[s.emitter].1.get(id as usize).copied().unwrap_or(id),
                        position: s.position,
                        color: s.dust.color,
                        scale: s.dust.scale,
                        ..Default::default()
                    }
                }
            })
            .collect())
    }
}

pub(super) fn luminance(rgb: Vec3) -> f64 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// The requested appearance, separate from both run-time sources and
/// automatic decisions. Storage exists only for points touched by a brush.
#[derive(Default)]
pub(super) struct Paint {
    pub mask: u64,
    pub locks: Locks,
    pub color: Vec3,
    pub offset: Vec3,
    pub size: f64,
    pub density: f64,
    pub glow: f64,
    pub minimum: f64,
    pub mode: Option<Mode>,
    pub clock: Option<(u32, u32)>,
}
impl Paint {
    fn new(b: &Birth) -> Self {
        Self {
            color: b.dust.color,
            size: b.dust.scale,
            density: 1.,
            glow: 1.,
            ..Self::default()
        }
    }
    fn blend(&mut self, i: usize, layer: &Brush, w: f64, tint: bool, dust: bool) {
        self.mask |= 1 << i;
        let factor = |x: f64| 1. + (x - 1.) * w;
        if !self.locks.position {
            for (v, x) in self.offset.iter_mut().zip(layer.offset) {
                *v += x * w;
            }
        }
        let old = (self.color, self.size);
        if !self.locks.color
            && tint
            && let Some(c) = layer.color
        {
            for (v, x) in self.color.iter_mut().zip(c) {
                *v += (x - *v) * w;
            }
        }
        if !self.locks.grain && dust {
            self.size = (self.size * factor(layer.grain)).clamp(0.01, 4.);
        }
        if self.locks.intensity && luminance(self.color) * self.size * self.size < self.minimum {
            // The earlier lock wins over a subsequent contradictory lock.
            if !dust || self.locks.grain || luminance(self.color) * 16. < self.minimum {
                (self.color, self.size) = old;
            } else {
                self.size = libm::sqrt(self.minimum / luminance(self.color)).min(4.);
            }
        }
        if !self.locks.emission {
            self.density *= factor(layer.density);
        }
        if w >= 0.5
            && let Some(mode) = layer.mode
        {
            self.mode = Some(mode);
            self.clock = Some((layer.start, layer.end));
        }
        self.glow = (self.glow * factor(layer.glow)).min(2.);
        let k = layer.locks;
        self.locks.color |= k.color;
        self.locks.position |= k.position;
        self.locks.grain |= k.grain;
        self.locks.emission |= k.emission;
        self.locks.continuity |= k.continuity;
        if k.intensity && !self.locks.intensity {
            self.locks.intensity = true;
            self.minimum = luminance(self.color) * self.size * self.size;
        }
    }
    pub(super) fn scale(&self, automatic: f64) -> f64 {
        if self.locks.grain {
            return self.size;
        }
        let floor = if self.minimum > 0. {
            libm::sqrt(self.minimum / luminance(self.color))
        } else {
            0.
        };
        (self.size * automatic * self.glow)
            .max(floor)
            .clamp(0.01, 4.)
    }
}

impl Birth {
    pub(super) fn mask(&self) -> u64 {
        self.paint.as_ref().map_or(0, |p| p.mask)
    }
    pub(super) fn position(&self, before: bool) -> Vec3 {
        if !before && let Some(p) = &self.paint {
            return std::array::from_fn(|i| self.origin[i] + p.offset[i]);
        }
        self.origin
    }
    pub(super) fn tint(&self, before: bool) -> Vec3 {
        if !before && let Some(p) = &self.paint {
            return p.color;
        }
        self.dust.color
    }
    pub(super) fn selected(&self) -> impl Iterator<Item = usize> {
        let mut bits = self.mask();
        std::iter::from_fn(move || {
            if bits == 0 {
                return None;
            }
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            Some(i)
        })
    }
}

impl Plan {
    /// Resolve the selection once. A stale signature never silently falls back
    /// to another emitter or another admitted instance.
    pub(super) fn paint(&mut self, e: &Effect) -> Result<()> {
        if self.p.brushes.is_empty() {
            return Ok(());
        }
        let mut stats = vec![BrushStats::default(); self.p.brushes.len()];
        let duration = self.rows.len() as u32;
        for (i, layer) in self.p.brushes.iter().enumerate() {
            if !layer.enabled || layer.opacity == 0. {
                continue;
            }
            let mut weights = HashMap::new();
            for s in &layer.spans {
                for id in s.first..=s.last {
                    weights.insert(id, (s.weight, false));
                }
            }
            let lane = self.lanes.iter().find(|l| {
                !l.arc_ids.is_empty() && layer.address(&l.emitter, &l.instance, l.binding, l.layer)
            });
            if let Some(lane) = lane {
                // A particular arc coordinate can fall between two samples
                // after reshaping or resampling. Rebind a dab only to a
                // neighbor on the same contour and the same array copy.
                let mut ids = lane.arc_ids.clone();
                ids.sort_unstable();
                weights.retain(|id, _| ids.binary_search(id).is_ok());
                let domain = |id: u32| {
                    let stride = crate::effect::stroke::STRIDE;
                    (
                        id / stride,
                        match id % stride {
                            0..=8191 => 0,
                            8192..=16367 => 1,
                            k => k,
                        },
                    )
                };
                let mut best = HashMap::<u32, (u32, f64)>::new();
                for (&id, &w) in &layer.weights {
                    let pos = ids.partition_point(|x| *x < id);
                    let Some(&target) = [pos.wrapping_sub(1), pos]
                        .into_iter()
                        .filter_map(|k| ids.get(k))
                        .filter(|&i| domain(*i) == domain(id))
                        .min_by_key(|v| v.abs_diff(id))
                    else {
                        weights.insert(id, (w, false));
                        continue;
                    };
                    let gap = target.abs_diff(id);
                    let old = best.entry(target).or_insert((gap, w));
                    if gap < old.0 || gap == old.0 && w > old.1 {
                        *old = (gap, w)
                    }
                }
                weights.extend(best.into_iter().map(|(id, (_, w))| (id, (w, false))));
            } else {
                weights.extend(layer.weights.iter().map(|(&id, &w)| (id, (w, false))));
            }
            weights.retain(|_, (w, _)| *w > 0.);
            if weights.is_empty() {
                continue;
            }
            let end = if layer.end == 0 {
                self.rows.len()
            } else {
                layer.end as usize
            };
            let counts = &mut stats[i];
            for (elapsed, row) in self.rows[layer.start as usize..end].iter_mut().enumerate() {
                let opacity = layer.opacity_at(layer.start + elapsed as u32, duration);
                if opacity == 0. {
                    continue;
                }
                for b in row {
                    let l = &self.lanes[b.lane];
                    if !layer.address(&l.emitter, &l.instance, l.binding, l.layer) {
                        continue;
                    }
                    let Some((w, used)) = weights.get_mut(&l.id(b.index)) else {
                        continue;
                    };
                    let amount = *w * opacity;
                    if amount == 0. {
                        continue;
                    }
                    if !layer.signature.is_empty() && layer.signature != l.signature {
                        counts.stale = true;
                        continue;
                    }
                    *used = true;
                    counts.matched += 1;
                    let tint = b.dust.kind.tint();
                    let dust = b.dust.kind.dust();
                    if (!tint && layer.color.is_some()) || (!dust && layer.grain != 1.) {
                        counts.unsupported += 1;
                    }
                    if b.paint.is_none() {
                        b.paint = Some(Box::new(Paint::new(b)));
                    }
                    b.paint
                        .as_mut()
                        .unwrap()
                        .blend(i, layer, amount, tint, dust);
                }
            }
            counts.missing = weights.values().filter(|(_, used)| !*used).count();
        }
        self.report.brushes = stats;
        for (tick, row) in self.rows.iter_mut().enumerate() {
            let offset = e.offset(tick as u32);
            for b in row {
                let Some(p) = &b.paint else { continue };
                ensure!(
                    b.position(false)
                        .into_iter()
                        .zip(offset)
                        .all(|(v, d)| v.abs() <= 30_000_000. && (v - d).abs() <= 30_000_000.),
                    "局部绘制的视觉偏移超出世界坐标范围"
                );
                if let Some(m) = p.mode {
                    b.mode = m;
                }
                b.protected |= p.locks.emission;
                if p.locks.emission || p.locks.intensity || p.locks.continuity {
                    b.priority = 10;
                }
            }
        }
        Ok(())
    }
    pub(in crate::effect::focus) fn finish(&self, t: u32, sites: &mut [Site<'_>]) {
        if self.p.brushes.is_empty() {
            return;
        }
        for (s, b) in sites
            .iter_mut()
            .zip(self.rows[t as usize].iter().filter(|b| b.after.is_some()))
        {
            if let Some(p) = &b.paint {
                for (v, x) in s.position.iter_mut().zip(p.offset) {
                    *v += x;
                }
                if s.dust.kind.tint() {
                    s.dust.color = p.color;
                }
            }
        }
    }
}
