//! Scoped colour trials and clipboard exchange. Only the grade of an existing
//! spatial layer, shared look or the work's master grade can be replaced. An agent never
//! overwrites the palette, the flow clock, the project library or the origin.
use super::{Grade, Score, Tone};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl Grade {
    /// Retain the timing and relative motion of all existing controls.
    pub fn balance(&mut self, delta: Tone) -> Result<()> {
        delta.validate()?;
        let shift = |tone: &mut Tone| {
            tone.lightness = (tone.lightness + delta.lightness).clamp(-1., 1.);
            tone.warmth = (tone.warmth + delta.warmth).clamp(-1., 1.);
            tone.hue = (tone.hue + delta.hue).clamp(-360., 360.);
            tone.saturation = (tone.saturation * delta.saturation).clamp(0., 3.);
            tone.mix *= delta.mix;
        };
        shift(&mut self.tone);
        for key in &mut self.keys {
            shift(&mut key.tone);
        }
        Ok(())
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradePatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    master: Option<Grade>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    shared: BTreeMap<String, Grade>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    lights: BTreeMap<String, Grade>,
}

/// A Studio request for automatic colour is more specific than an open
/// draft. Rebuild only the requested grade to reject mixed changes even
/// when a shared look and a master grade happen to cover the same strokes.
pub enum GradeTarget {
    Local(String),
    Shared(String),
    Light(String),
    Master,
}
impl GradeTarget {
    pub fn check(&self, before: &Value, after: &Value) -> Result<()> {
        use crate::effect::stroke::refine::{Refine, RefineEdit, edit_refine};
        let expected = match self {
            Self::Local(id) => {
                let layer = after["emitters"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|r| r["id"] == *id))
                    .context("调色笔触不存在")?;
                let grade = Refine::read(layer)?.color.context("未收到本笔调色")?.grade;
                edit_refine(
                    before,
                    std::slice::from_ref(id),
                    &[
                        RefineEdit::Lock { locked: true },
                        RefineEdit::Grade { grade },
                    ],
                )?
            }
            _ => {
                let mut patch = GradePatch::default();
                let score = Score::read(after)?;
                if let Self::Shared(id) = self {
                    let grade = score.asset(id).context("共享外观不存在")?.grade.clone();
                    patch.shared.insert(id.clone(), grade);
                } else if let Self::Light(id) = self {
                    patch
                        .lights
                        .insert(id.clone(), GradePatch::light(&score, id)?.grade.clone());
                } else {
                    patch.master = Some(score.master);
                }
                let mut doc = before.clone();
                patch.apply(&mut doc)?;
                doc
            }
        };
        ensure!(
            &expected == after,
            "候选超出委托的调色范围。组合编辑请先复制本次草稿再试算"
        );
        Ok(())
    }
}

impl GradePatch {
    fn light<'a>(score: &'a Score, id: &str) -> Result<&'a super::light::Light> {
        let stack = score.lighting.as_ref().context("还没有光色层")?;
        let layer = stack
            .layers
            .iter()
            .find(|l| l.id == id)
            .context("没有对应的光区")?;
        ensure!(
            layer.enabled && (!stack.solo() || layer.solo),
            "光区未启用或已被另一光区独奏静音"
        );
        Ok(layer)
    }
    pub fn light_layers(doc: &Value, id: &str) -> Result<Vec<String>> {
        let score = Score::read(doc)?;
        let l = Self::light(&score, id)?;
        let stack = score.lighting.as_ref().unwrap();
        let mut ids = vec![];
        for row in doc["emitters"].as_array().context("缺少笔触")? {
            if !stack.unified && row["source"]["kind"] != "ink_stroke" {
                continue;
            }
            let key = row["id"].as_str().context("缺少笔触 ID")?;
            if stack.protect.iter().any(|s| s == key)
                || !l.layers.is_empty() && !l.layers.iter().any(|s| s == key)
            {
                continue;
            }
            ensure!(
                row["enabled"] != false && row["refine"]["locked"] != false,
                "光区包含隐藏或未锁点的笔触 {key}"
            );
            ids.push(key.to_owned());
        }
        ensure!(!ids.is_empty(), "光区内没有未保护的笔触");
        Ok(ids)
    }
    pub fn balance_light(doc: &Value, id: &str, delta: Tone) -> Result<Value> {
        let mut g = Self::light(&Score::read(doc)?, id)?.grade.clone();
        g.balance(delta)?;
        let mut patch = Self::default();
        patch.lights.insert(id.to_owned(), g);
        let mut next = doc.clone();
        patch.apply(&mut next)?;
        Ok(next)
    }
    /// A second trial starts from the saved grade again. Fade the proposed
    /// adjustment down *before* a weak exposure to account for lingering dust.
    /// Keep the original curve's knot times and stops; refuse crowded tracks.
    pub fn guard_light(
        doc: &Value,
        id: &str,
        delta: Tone,
        ticks: &[u32],
        floor: f64,
        lead: u32,
    ) -> Result<Value> {
        let duration = doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少时长")? as u32;
        ensure!(
            (1..=12).contains(&ticks.len())
                && ticks.windows(2).all(|w| w[0] < w[1])
                && ticks.iter().all(|&t| t > 0 && t < duration)
                && (0.0..=1.).contains(&floor)
                && (1..=40).contains(&lead),
            "复测校正区间无效"
        );
        let old = Self::light(&Score::read(doc)?, id)?.grade.clone();
        let mut shifted = old.clone();
        shifted.balance(delta)?;
        let mut knots: BTreeSet<u32> = old.keys.iter().map(|k| k.tick).collect();
        // Preserve the discontinuity between base and first animated key.
        if let Some(k) = old.keys.first()
            && k.tick > 0
        {
            knots.insert(k.tick - 1);
        }
        for &t in ticks {
            let left = t.saturating_sub(lead);
            for i in [
                left.saturating_sub(7),
                left,
                t,
                (t + 3).min(duration - 1),
                (t + 10).min(duration - 1),
            ] {
                knots.insert(i);
            }
        }
        // An incoming attack can intersect a previous release. Add the
        // discrete local maxima of the shared envelope in that case.
        let amount = |t: u32| {
            ticks
                .iter()
                .map(|&point| {
                    let left = point.saturating_sub(lead);
                    let d = left
                        .saturating_sub(t)
                        .max(t.saturating_sub(point + 3))
                        .min(7);
                    floor + (1. - floor) * super::ease(f64::from(d) / 7.)
                })
                .fold(1., f64::min)
        };
        for t in 1..duration - 1 {
            if amount(t) > amount(t - 1) && amount(t) >= amount(t + 1) {
                knots.insert(t);
            }
        }
        ensure!(knots.len() <= 128, "光调轨已满，请减少复测时刻");
        let mut g = shifted.clone();
        for tick in knots {
            let a = old.at(tick);
            let b = shifted.at(tick);
            let tone = a.blend(b, amount(tick));
            let smooth = old
                .keys
                .iter()
                .find(|k| k.tick == tick)
                .is_none_or(|k| k.smooth);
            g.put_key(super::ToneKey { tick, tone, smooth });
        }
        let mut patch = Self::default();
        patch.lights.insert(id.to_owned(), g);
        let mut next = doc.clone();
        patch.apply(&mut next)?;
        Ok(next)
    }

    /// Include *every* layer referencing the grade. The caller refuses an
    /// unmeasurable group instead of rating only a convenient subset.
    pub fn layers(doc: &Value, style: Option<&str>) -> Result<Vec<String>> {
        if let Some(id) = style {
            ensure!(
                !id.is_empty() && Score::read(doc)?.asset(id).is_some(),
                "找不到共享外观 {id}"
            );
        }
        let mut ids = vec![];
        for row in doc["emitters"].as_array().context("缺少笔触")? {
            if row["source"]["kind"] == "ink_stroke"
                && style.is_none_or(|id| row["refine"]["color"]["style"] == id)
            {
                let name = row["id"].as_str().context("缺少笔触 ID")?;
                ensure!(
                    row["enabled"] != false && row["refine"]["locked"] != false,
                    "完整调色范围中有隐藏或未锁点的笔触 {name}，请先显示并锁点或选择本笔调色"
                );
                ids.push(name.to_owned());
            }
        }
        ensure!(!ids.is_empty(), "没有笔触使用该调色层");
        Ok(ids)
    }
    pub fn balanced(doc: &Value, style: Option<&str>, delta: Tone) -> Result<Value> {
        let score = Score::read(doc)?;
        let mut patch = Self::default();
        let mut grade = if let Some(id) = style {
            score.asset(id).context("共享外观不存在")?.grade.clone()
        } else {
            score.master
        };
        grade.balance(delta)?;
        if let Some(id) = style {
            patch.shared.insert(id.to_owned(), grade);
        } else {
            patch.master = Some(grade);
        }
        let mut result = doc.clone();
        patch.apply(&mut result)?;
        Ok(result)
    }
    pub(crate) fn diff(before: &Value, after: &Value) -> Result<Option<Self>> {
        if before["color_score"] == after["color_score"] {
            return Ok(None);
        }
        let old = Score::read(before)?;
        let new = Score::read(after)?;
        let mut shared = BTreeMap::new();
        for item in new.assets {
            let prior = old.asset(&item.id).context("候选不能新增共享外观")?;
            if prior.grade != item.grade {
                shared.insert(item.id, item.grade);
            }
        }
        let mut lights = BTreeMap::new();
        if let Some(stack) = &new.lighting {
            for l in &stack.layers {
                let prior = old
                    .lighting
                    .as_ref()
                    .and_then(|s| s.layers.iter().find(|p| p.id == l.id))
                    .context("候选不能新增光色层")?;
                if prior.grade != l.grade {
                    lights.insert(l.id.clone(), l.grade.clone());
                }
            }
        }
        let master = (old.master != new.master).then_some(new.master);
        ensure!(
            master.is_some() || !shared.is_empty() || !lights.is_empty(),
            "候选只能替换现有调色层"
        );
        Ok(Some(Self {
            master,
            shared,
            lights,
        }))
    }
    pub(crate) fn apply(self, doc: &mut Value) -> Result<BTreeSet<String>> {
        let duration = u32::try_from(
            doc["timeline"]["duration_ticks"]
                .as_u64()
                .context("缺少时长")?,
        )?;
        let mut ids = BTreeSet::new();
        let current = Score::read(doc)?;
        if let Some(grade) = self.master {
            ensure!(grade != current.master, "全作调色没有变化");
            ids.extend(Self::layers(doc, None)?);
            doc["color_score"]["master"] = serde_json::to_value(grade)?;
        }
        for (id, grade) in self.shared {
            ensure!(
                current.asset(&id).context("共享外观不存在")?.grade != grade,
                "共享调色没有变化"
            );
            ids.extend(Self::layers(doc, Some(&id))?);
            let asset = doc["color_score"]["assets"]
                .as_array_mut()
                .context("缺少共享外观")?
                .iter_mut()
                .find(|a| a["id"] == id)
                .context("共享外观不存在")?;
            asset["grade"] = serde_json::to_value(grade)?;
        }
        for (id, grade) in self.lights {
            ensure!(
                Self::light(&current, &id)?.grade != grade,
                "光区调色没有变化"
            );
            ids.extend(Self::light_layers(doc, &id)?);
            let l = doc["color_score"]["lighting"]["layers"]
                .as_array_mut()
                .context("缺少光色层")?
                .iter_mut()
                .find(|l| l["id"] == id)
                .context("光色层不存在")?;
            l["grade"] = serde_json::to_value(grade)?;
        }
        ensure!(!ids.is_empty(), "空调色补丁");
        Score::read(doc)?.validate(duration)?;
        Ok(ids)
    }
}
