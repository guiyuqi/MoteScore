//! Scoped colour trials and clipboard exchange. Only the grade of an existing
//! shared look or the work's master grade can be replaced. An agent never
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
}

/// A Studio request for automatic colour is more specific than an open
/// draft. Rebuild only the requested grade to reject mixed changes even
/// when a shared look and a master grade happen to cover the same strokes.
pub enum GradeTarget {
    Local(String),
    Shared(String),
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
        let master = (old.master != new.master).then_some(new.master);
        ensure!(
            master.is_some() || !shared.is_empty(),
            "候选只能替换现有调色层"
        );
        Ok(Some(Self { master, shared }))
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
        ensure!(!ids.is_empty(), "空调色补丁");
        Score::read(doc)?.validate(duration)?;
        Ok(ids)
    }
}
