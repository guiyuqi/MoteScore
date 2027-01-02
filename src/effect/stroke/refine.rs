//! Appearance in material coordinates. The exposure clock, selected ordinals
//! and xyz are immutable during a locked pass. The actual dust demands of the
//! resulting rows replace the provisional budgets used to schedule the stroke.
use super::{Vec3, lerp, palette::Clock};
use crate::budget::{Demand, LifetimeRange};
use crate::effect::{Effect, PROTECTED_INDEX, Site};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
mod edits;
pub use edits::{RefineEdit, SamplingDelta, edit_refine};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub size: f64,
    pub gain: f64,
    pub tint: Vec3,
    pub mix: f64,
    /// Dust has no opacity. Fade by shrinking and darkening new births.
    pub fade: f64,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            size: 1.,
            gain: 1.,
            tint: [1.; 3],
            mix: 0.,
            fade: 0.,
        }
    }
}
impl Look {
    pub fn validate(self) -> Result<()> {
        ensure!(
            (0.1..=4.).contains(&self.size)
                && (0.0..=4.).contains(&self.gain)
                && [self.mix, self.fade]
                    .into_iter()
                    .chain(self.tint)
                    .all(|x| (0.0..=1.).contains(&x)),
            "外观尺寸为 0.1–4 倍、亮度为 0–4 倍，颜色、混色和淡出为 0–1"
        );
        Ok(())
    }
    fn blend(self, b: Self, w: f64) -> Self {
        let mix = self.mix + (b.mix - self.mix) * w;
        // Interpolate premultiplied tint, so an uncoloured key does not
        // bleach the preceding tint as it falls back to the source.
        let tint = if mix > 1e-12 {
            lerp(self.tint, b.tint, (b.mix * w / mix).clamp(0., 1.))
        } else {
            self.tint
        };
        Self {
            size: self.size + (b.size - self.size) * w,
            gain: self.gain + (b.gain - self.gain) * w,
            fade: self.fade + (b.fade - self.fade) * w,
            tint,
            mix,
        }
    }
    fn factor(self) -> f64 {
        self.size * (1. - self.fade)
    }
    pub(super) fn color(self, rgb: Vec3) -> Vec3 {
        lerp(rgb, self.tint, self.mix).map(|x| (x * self.gain * (1. - self.fade)).clamp(0., 1.))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookKey {
    pub tick: u32,
    pub look: Look,
    /// Smooth the interval leaving this key.
    #[serde(default)]
    pub smooth: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dab {
    pub arc: f64,
    pub radius: f64,
    #[serde(default)]
    pub hardness: f64,
    pub look: Look,
}
fn distance(a: f64, b: f64, closed: bool) -> f64 {
    let d = (a - b).abs();
    if closed { d.min(1. - d) } else { d }
}
impl Dab {
    pub fn validate(self) -> Result<()> {
        ensure!(
            (0.0..=1.).contains(&self.arc)
                && (0.002..=1.).contains(&self.radius)
                && (0.0..=1.).contains(&self.hardness),
            "落笔弧长、硬度范围为 0–1，半径为 0.002–1"
        );
        self.look.validate()
    }
    pub fn weight(self, s: f64, closed: bool) -> f64 {
        let u = distance(s, self.arc, closed) / self.radius;
        if u > 1. {
            return 0.;
        }
        if u <= self.hardness {
            return 1.;
        }
        let t = (1. - u) / (1. - self.hardness);
        t * t * (3. - 2. * t)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sweep {
    pub start: u32,
    pub end: u32,
    pub from: f64,
    pub to: f64,
    pub radius: f64,
    pub look: Look,
}
impl Sweep {
    pub fn brush(self, t: u32) -> Option<Dab> {
        if !(self.start..=self.end).contains(&t) || self.end <= self.start {
            return None;
        }
        let phase = (t - self.start) as f64 / (self.end - self.start) as f64;
        Some(Dab {
            arc: self.from + (self.to - self.from) * phase,
            radius: self.radius,
            hardness: 0.27,
            look: self.look,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Refine {
    pub locked: bool,
    /// A single non-recursive size reference. Captured only when freezing
    /// an already resampled pass so the lock itself does not move a grain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<Box<Refine>>,
    pub base: Look,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<LookKey>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Dab>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sweep: Option<Sweep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Box<super::palette::Track>>,
}
impl Default for Refine {
    fn default() -> Self {
        Self {
            locked: true,
            reference: None,
            base: Look::default(),
            keys: vec![],
            marks: vec![],
            sweep: None,
            color: None,
        }
    }
}
impl Refine {
    pub fn set_locked(&mut self, locked: bool) {
        if locked != self.locked {
            self.reference = locked.then(|| {
                Box::new(Self {
                    color: None,
                    ..self.clone()
                })
            });
            self.locked = locked;
        }
    }
    pub(super) fn sample(&self) -> Option<&Self> {
        if self.locked {
            self.reference.as_deref()
        } else {
            Some(self)
        }
    }
    pub fn validate(&self, duration: u32) -> Result<()> {
        if let Some(reference) = &self.reference {
            ensure!(
                self.locked && !reference.locked && reference.reference.is_none(),
                "只能锁定一层重采样参考"
            );
            ensure!(reference.color.is_none(), "采样参考不可包含共享外观");
            reference.validate(duration)?;
        }
        self.base.validate()?;
        if let Some(s) = self.sweep {
            ensure!(
                s.start < s.end
                    && s.end < duration
                    && (0.0..=1.).contains(&s.from)
                    && (0.0..=1.).contains(&s.to),
                "沿线高光的起止刻须递增且在作品内，弧长为 0–1"
            );
            s.brush(s.start).unwrap().validate()?;
        }
        ensure!(
            self.keys.len() <= 128
                && self.keys.windows(2).all(|w| w[0].tick < w[1].tick)
                && self.keys.last().is_none_or(|k| k.tick < duration),
            "每层最多 128 个外观关键帧，时间需递增、不重叠且在作品范围内"
        );
        ensure!(
            self.marks.len() <= 128,
            "每层最多 128 个局部笔印，请增大半径或擦除旧笔印"
        );
        for key in &self.keys {
            key.look.validate()?
        }
        for mark in &self.marks {
            mark.validate()?
        }
        Ok(())
    }
    pub fn put_key(&mut self, key: LookKey) {
        match self.keys.binary_search_by_key(&key.tick, |k| k.tick) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }
    pub fn at(&self, t: u32) -> Look {
        let n = self.keys.partition_point(|k| k.tick <= t);
        if n == 0 {
            return self.keys.first().map_or_else(Look::default, |k| k.look);
        }
        let a = self.keys[n - 1];
        let Some(b) = self.keys.get(n) else {
            return a.look;
        };
        let w = (t - a.tick) as f64 / (b.tick - a.tick) as f64;
        a.look
            .blend(b.look, if a.smooth { w * w * (3. - 2. * w) } else { w })
    }
    pub fn paint(&mut self, dab: Dab, closed: bool, erase: bool) -> Result<()> {
        dab.validate()?;
        if erase {
            self.marks
                .retain(|m| distance(m.arc, dab.arc, closed) > dab.radius);
        } else {
            // A long drag samples the same material many times. Replace nearby
            // dabs and compose the strongest, never multiply overlapping sizes.
            self.marks
                .retain(|m| distance(m.arc, dab.arc, closed) > 0.22 * m.radius.min(dab.radius));
            ensure!(
                self.marks.len() < 128,
                "局部笔印已满，请擦除旧笔印或增大半径"
            );
            self.marks.push(dab);
        }
        Ok(())
    }
    pub fn local(&self, s: f64, closed: bool) -> Look {
        let mut w = 0.;
        let mut look = Look::default();
        for m in &self.marks {
            let k = m.weight(s, closed);
            if k > 0. && k >= w {
                w = k;
                look = m.look;
            }
        }
        Look::default().blend(look, w)
    }
    pub(super) fn factor(&self, t: u32, s: f64, closed: bool) -> f64 {
        self.base.factor() * self.at(t).factor() * self.local_at(t, s, closed).factor()
    }
    pub fn local_at(&self, t: u32, s: f64, closed: bool) -> Look {
        let local = self.local(s, closed);
        self.sweep
            .and_then(|h| h.brush(t))
            .map_or(local, |dab| local.blend(dab.look, dab.weight(s, closed)))
    }
}

struct Edit {
    output: usize,
    scale: f64,
    color: Vec3,
    arc: f64,
}
#[derive(Default)]
pub(in crate::effect) struct FinishPass {
    rows: Vec<Vec<Edit>>,
    pub costs: HashMap<String, Vec<(usize, u32, Demand)>>,
    baseline: LifetimeRange,
    sample_warning: String,
    locked: bool,
}
impl FinishPass {
    pub(in crate::effect) fn apply(&self, tick: u32, sites: &mut [Site<'_>]) {
        for edit in &self.rows[tick as usize] {
            let d = &mut sites[edit.output].dust;
            d.scale = edit.scale;
            d.color = edit.color;
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct FinishStats {
    pub locked: bool,
    pub grains: usize,
    pub before: LifetimeRange,
    pub after: LifetimeRange,
    pub limit: Option<u64>,
}
impl Effect {
    /// Normalized arc of a *finished* material site, including a moving nib,
    /// sub-sample temporal phase, a copy and optional downstream LOD.
    pub fn refined_arc(&self, t: u32, ordinal: usize) -> Option<f64> {
        let row = self.finish_pass.as_ref()?.rows.get(t as usize)?;
        let slot = if let Some(out) = &self.output {
            *out.kept.get(t as usize)?.get(ordinal)? as usize
        } else {
            ordinal
        };
        row.binary_search_by_key(&slot, |e| e.output)
            .ok()
            .map(|i| row[i].arc)
    }
    /// Shared by the finish pass and local inspection on an unfinished work.
    pub(in crate::effect) fn site_arc(
        &self,
        t: u32,
        output: usize,
        e: &crate::effect::EmitterIR,
        index: u32,
    ) -> Option<f64> {
        let pen = e.geometry.stroke.as_ref()?;
        let i = (index & !PROTECTED_INDEX) as usize % pen.ids.len();
        let changes = self.temporal.rows.get(t as usize);
        Some(
            changes
                .and_then(|c| {
                    c.binary_search_by_key(&output, |x| x.output)
                        .ok()
                        .map(|j| c[j].arc)
                })
                .or_else(|| e.repairs.as_ref().and_then(|p| p.get(&(t, i))).copied())
                .unwrap_or_else(|| pen.arc(e.clock.as_ref().and_then(|c| c.at(t)).unwrap_or(t), i)),
        )
    }
    pub fn finish_stats(&self) -> Option<FinishStats> {
        let p = self.finish_pass.as_ref()?;
        Some(FinishStats {
            locked: p.locked,
            grains: p.rows.iter().map(Vec::len).sum(),
            before: p.baseline,
            after: self.lifetime_range()?,
            limit: self
                .cadence_report()
                .map(|r| r.alive_limit)
                .filter(|&x| x != u64::MAX && x != 0),
        })
    }
    pub(in crate::effect) fn prepare_refine(
        &mut self,
        previous: Option<&FinishPass>,
    ) -> Result<()> {
        let blank = Refine::default();
        let score = &self.color_score;
        let lights = score
            .lighting
            .as_deref()
            .filter(|l| l.active() && !l.unified);
        if let Some(l) = lights {
            ensure!(
                l.work().saturating_mul(self.counts.total as u64) <= 64_000_000,
                "空间光色超过计算上限，请减少沿线路径点或光色层"
            );
        }
        let master = (!score.master.idle() || lights.is_some()).then_some(&blank);
        let pens = self
            .emitters
            .iter()
            .filter_map(|e| {
                let pen = e.geometry.stroke.as_ref()?;
                let r = pen.refine.as_deref().or(master)?;
                let shared = r
                    .color
                    .as_ref()
                    .and_then(|c| score.asset(&c.style).map(|asset| (c, asset)));
                let clock = shared
                    .and_then(|(track, a)| a.flow.map(|flow| Clock::new(self, &e.id, track, flow)))
                    .transpose();
                Some(clock.map(|clock| (e.id.as_str(), (e, pen, r, shared, clock))))
            })
            .collect::<Result<HashMap<_, _>>>()?;
        if pens.is_empty() {
            return Ok(());
        }
        ensure!(
            self.counts.total <= 1_000_000 && self.counts.peak <= 65536,
            "精修前整段最多 100 万点，单刻最多 65536 点"
        );
        let mut pass = FinishPass {
            locked: pens.values().all(|(_, _, r, _, _)| r.locked),
            baseline: previous
                .map(|p| p.baseline)
                .or_else(|| self.lifetime_range())
                .context("外观精修超出寿命分析上限")?,
            sample_warning: previous
                .map(|p| p.sample_warning.clone())
                .unwrap_or_else(|| {
                    self.rhythm
                        .as_ref()
                        .map(|r| r.warning.clone())
                        .unwrap_or_default()
                }),
            rows: Vec::with_capacity(self.duration as usize),
            costs: self
                .emitters
                .iter()
                .map(|e| (e.id.clone(), vec![]))
                .collect(),
        };
        for t in 0..self.duration {
            let (mut sites, slots) = self.material_frame_for_finish(t)?;
            let lighting = lights.map(|l| l.frame(self, t)).transpose()?;
            let offset = self.offset(t);
            let mut edits = Vec::new();
            for (output, site) in sites.iter_mut().enumerate() {
                let Some(&(e, pen, r, shared, clock)) = pens.get(site.emitter) else {
                    continue;
                };
                // Reused material IDs on detached trails, relays or secondary
                // patterns must not accidentally inherit a brush.
                let origin = self.focus_origin(t, output);
                if slots.binary_search_by_key(&origin, |s| s.ordinal).is_err()
                    || !site.dust.kind.dust()
                {
                    continue;
                }
                let i = (site.index & !PROTECTED_INDEX) as usize % pen.ids.len();
                let arc = self
                    .site_arc(t, output, e, site.index)
                    .context("无效笔触材料坐标")?;
                let time = e.clock.as_ref().and_then(|c| c.at(t)).unwrap_or(t);
                let key = r.at(time);
                let local = r.local_at(time, arc, pen.closed);
                let cue = lighting.as_ref().and_then(|_| {
                    self.focus
                        .as_ref()?
                        .color_cue(t, site, e.geometry.skeleton.is_some())
                });
                let d = &mut site.dust;
                let mut factor = 1.;
                if let Some((track, asset)) = shared {
                    let ink = &asset.ink;
                    let s = if track.reverse { 1. - arc } else { arc };
                    let light = (t as i32) - track.sweep_delay;
                    let brush = if light >= 0 {
                        ink.local_at(light as u32, s, pen.closed)
                    } else {
                        ink.local(s, pen.closed)
                    };
                    let time = ink.at(t);
                    factor = ink.base.factor() * time.factor() * brush.factor();
                    let rgb = time.color(brush.color(ink.base.color(d.color)));
                    let w = track.weight(arc)
                        * clock.map_or(1., |c| c.passage(t, s, site.position).weight);
                    d.color = asset.grade.paint(score, t, s, rgb, w);
                }
                if r.locked {
                    let value = r.base.factor() * key.factor() * local.factor() * factor;
                    if let Some(reference) = &r.reference {
                        // A reflowed material may have hit either dust limit
                        // before the author pinned it. Dividing that clamped
                        // result by its old factor loses the source size, most
                        // visibly when reversing a complete fade. Replay only
                        // the material, preserving the admitted slot and arc.
                        if value != reference.factor(time, arc, pen.closed) {
                            let mut fresh = *d;
                            fresh.scale = e.appearance.scale.at(time) * value;
                            let s = e
                                .repairs
                                .as_ref()
                                .and_then(|p| p.get(&(t, i)))
                                .copied()
                                .unwrap_or_else(|| pen.arc(time, i));
                            pen.paint(time, i, s, &mut fresh);
                            let finished = e.finish.map_or(fresh, |f| f.paint(fresh));
                            let grain = self
                                .focus
                                .as_ref()
                                .map_or(1., |f| f.material_grain(t, origin));
                            d.scale = (finished.scale * grain).clamp(0.01, 4.);
                        }
                    } else {
                        d.scale = (d.scale * value).clamp(0.01, 4.);
                    }
                } else if factor != 1. {
                    d.scale = (d.scale * factor).clamp(0.01, 4.);
                }
                d.color = key.color(local.color(r.base.color(d.color)));
                if let Some(c) = &r.color {
                    d.color = c.grade.paint(score, t, arc, d.color, c.weight(arc));
                }
                d.color = score.master.paint(score, t, arc, d.color, 1.);
                if let Some(l) = &lighting {
                    d.color = l.paint(
                        score,
                        site.emitter,
                        arc,
                        super::add(site.position, offset),
                        cue,
                        d.color,
                    );
                }
                edits.push(Edit {
                    output,
                    scale: d.scale,
                    color: d.color,
                    arc,
                });
            }
            pass.rows.push(edits);
            for run in sites.chunk_by(|a, b| {
                a.emitter == b.emitter && Demand::from(a.dust) == Demand::from(b.dust)
            }) {
                pass.costs.get_mut(run[0].emitter).unwrap().push((
                    run.len(),
                    t,
                    run[0].dust.into(),
                ));
            }
        }
        self.finish_pass = Some(Box::new(pass));
        self.types.take();
        self.profile.take();
        self.lives.take();
        self.live_range.take();
        for e in &mut self.emitters {
            e.profile.take();
        }
        let range = self.lifetime_range().context("精修后超出寿命分析上限")?;
        if let Some(report) = &mut self.rhythm {
            if let Some(p) = previous {
                report.warning.clone_from(&p.sample_warning);
            }
            report.after.alive = range.expected;
            if range.upper > report.alive_limit {
                if !report.warning.is_empty() {
                    report.warning.push(' ');
                }
                report.warning.push_str(&format!(
                    "外观精修后预计峰值 {}，90% 上界 {} 超过目标 {}，请缩小颗粒。",
                    range.expected, range.upper, report.alive_limit
                ));
            }
        }
        Ok(())
    }
    fn material_frame_for_finish(
        &self,
        t: u32,
    ) -> Result<(Vec<Site<'_>>, Vec<crate::effect::MaterialSlot>)> {
        // A contact tick can consist solely of independent droplets, without
        // any direct material. They must still enter the lifetime convolution.
        if let Some(c) = &self.contacts {
            return Ok((
                self.raw_frame(t, true)?,
                c.material.get(&t).cloned().unwrap_or_default(),
            ));
        }
        let (mut sites, direct) = self.material_frame(t)?;
        self.temporal.apply(t, &mut sites, false);
        Ok((sites, direct))
    }
}
