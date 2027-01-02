//! Narrow, serializable proposal operations. Only the emitter's dedicated
//! refine block can change. Caller decides whether to preview, save or undo.
use super::*;
use crate::effect::stroke::palette::{Grade, Score, Tone, Track};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum RefineEdit {
    Base {
        look: Look,
    },
    Scale {
        factor: f64,
    },
    Lock {
        locked: bool,
    },
    Key {
        tick: u32,
        look: Look,
        #[serde(default)]
        smooth: bool,
    },
    DeleteKey {
        tick: u32,
    },
    Paint {
        dab: Dab,
    },
    Sweep {
        sweep: Option<Sweep>,
    },
    Erase {
        arc: f64,
        radius: f64,
    },
    Grade {
        grade: Grade,
    },
    Balance {
        delta: Tone,
    },
    Track {
        track: Box<Track>,
    },
    ClearMarks,
    Reset,
}

impl Refine {
    pub fn read(layer: &Value) -> Result<Self> {
        ensure!(layer["source"]["kind"] == "ink_stroke", "请选择笔触图层");
        Ok(layer
            .get("refine")
            .cloned()
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default())
    }
}

pub fn edit_refine(original: &Value, layers: &[String], edits: &[RefineEdit]) -> Result<Value> {
    ensure!(
        (1..=128).contains(&layers.len())
            && layers.iter().collect::<BTreeSet<_>>().len() == layers.len()
            && (1..=128).contains(&edits.len()),
        "外观精修需要 1–128 个不同的笔触和 1–128 个操作"
    );
    let duration = u32::try_from(
        original["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少时长")?,
    )?;
    let score = Score::read(original)?;
    let mut doc = original.clone();
    for id in layers {
        let row = doc["emitters"]
            .as_array_mut()
            .context("缺少图层")?
            .iter_mut()
            .find(|r| r["id"] == *id)
            .context("笔触图层不存在")?;
        let mut r = Refine::read(row)?;
        let closed = row["source"]["settings"]["closed"] == true;
        let mut reset = false;
        for edit in edits {
            reset = false;
            match *edit {
                RefineEdit::Lock { locked } => r.set_locked(locked),
                RefineEdit::Base { look } => r.base = look,
                RefineEdit::Scale { factor } => r.base.size *= factor,
                RefineEdit::Key { tick, look, smooth } => r.put_key(LookKey { tick, look, smooth }),
                RefineEdit::DeleteKey { tick } => {
                    let i = r
                        .keys
                        .binary_search_by_key(&tick, |k| k.tick)
                        .ok()
                        .context("指定外观帧不存在")?;
                    r.keys.remove(i);
                }
                RefineEdit::Paint { dab } => r.paint(dab, closed, false)?,
                RefineEdit::Sweep { sweep } => r.sweep = sweep,
                RefineEdit::Erase { arc, radius } => r.paint(
                    Dab {
                        arc,
                        radius,
                        hardness: 0.,
                        look: Look::default(),
                    },
                    closed,
                    true,
                )?,
                RefineEdit::Balance { delta } => {
                    r.color
                        .get_or_insert_with(Default::default)
                        .grade
                        .balance(delta)?;
                }
                RefineEdit::Grade { ref grade } => {
                    r.color.get_or_insert_with(Default::default).grade = grade.clone()
                }
                RefineEdit::Track { ref track } => r.color = Some(track.clone()),
                RefineEdit::ClearMarks => r.marks.clear(),
                RefineEdit::Reset => {
                    r = Refine {
                        color: r.color.take(),
                        ..Default::default()
                    };
                    reset = r.color.is_none()
                }
            }
            r.validate(duration)?;
            if let Some(track) = &r.color {
                track.validate(&score, duration)?;
            }
        }
        if reset {
            row.as_object_mut()
                .context("笔触图层格式错误")?
                .remove("refine");
        } else {
            row["refine"] = serde_json::to_value(r)?
        }
    }
    Ok(doc)
}

/// Ordered comparison on the actual playable output, not a proxy such as
/// a budget total. Moving one point from t to t+1 cannot pass as unchanged.
#[derive(Default, Debug, Clone, Copy, Serialize)]
pub struct SamplingDelta {
    pub identical: bool,
    pub compared: u64,
    pub moved: u64,
    pub reassigned: u64,
    pub unpaired: u64,
    pub resized: u64,
    pub recolored: u64,
    /// Changes that survive the Minecraft command serializer. Keep the raw
    /// counts above for callers diagnosing tiny floating-point differences.
    pub output_resized: u64,
    pub output_recolored: u64,
    pub first_output_appearance: Option<u32>,
    pub first_change: Option<u32>,
    /// First appearance difference at an otherwise unchanged material slot.
    pub first_appearance: Option<u32>,
}
impl Effect {
    pub fn sampling_delta(&self, candidate: &Self) -> Result<SamplingDelta> {
        let mut d = SamplingDelta {
            identical: self.duration == candidate.duration && self.looping == candidate.looping,
            ..Default::default()
        };
        ensure!(
            self.counts.total <= 2_000_000 && candidate.counts.total <= 2_000_000,
            "采样核对单件作品最多 200 万点"
        );
        for t in 0..self.duration.max(candidate.duration) {
            let a = if t < self.duration {
                self.frame(t)?
            } else {
                vec![]
            };
            let b = if t < candidate.duration {
                candidate.frame(t)?
            } else {
                vec![]
            };
            d.unpaired += a.len().abs_diff(b.len()) as u64;
            for (x, y) in a.iter().zip(&b) {
                d.compared += 1;
                let moved = x.position != y.position;
                let reassigned = x.emitter != y.emitter || x.index != y.index;
                let resized = x.dust.scale != y.dust.scale;
                use crate::particle::Params;
                let recolored = x.dust.color != y.dust.color
                    || matches!((x.dust.params, y.dust.params),
                        (Params::Transition(a), Params::Transition(b)) if a != b);
                d.moved += u64::from(moved);
                d.reassigned += u64::from(reassigned);
                d.resized += u64::from(resized);
                d.recolored += u64::from(recolored);
                let (size, color) = crate::pack::appearance_change(x, y);
                d.output_resized += u64::from(size);
                d.output_recolored += u64::from(color);
                if !moved && !reassigned && (size || color) {
                    d.first_output_appearance.get_or_insert(t);
                }
                if !moved && !reassigned && (resized || recolored) {
                    d.first_appearance.get_or_insert(t);
                }
            }
            if d.moved + d.reassigned + d.unpaired > 0 || !d.identical {
                d.identical = false;
                d.first_change.get_or_insert(t);
            }
        }
        Ok(d)
    }
}

impl Effect {
    /// Reuse the solved sampling plan for interactive sliders. A different
    /// document revision, a changed size reference, removal, or any edit
    /// outside this pass returns false and requires the normal full compiler.
    pub fn try_refine_edit(&mut self, original: &[u8], edited: &[u8]) -> Result<bool> {
        let Some(input) = &self.finish_input else {
            return Ok(false);
        };
        if original == edited || *input != crate::pack::hash(original) {
            return Ok(false);
        }
        let mut before: Value = serde_json::from_slice(original)?;
        let next: Value = serde_json::from_slice(edited)?;
        // The fast path indexes source rows 1:1. Linked copies require a fresh expansion.
        if before.get("components").is_some() || next.get("components").is_some() {
            return Ok(false);
        }
        if self.unified_light() || next["color_score"]["lighting"]["unified"] == true {
            return Ok(false);
        }
        let mut score = if before.get("color_score") != next.get("color_score") {
            let Some(value) = next.get("color_score").filter(|v| v.is_object()) else {
                return Ok(false);
            };
            let s = Score::read(&next)?;
            s.validate(self.duration)?;
            s.check_targets(&next)?;
            if (!self.color_score.master.idle()
                || self
                    .color_score
                    .lighting
                    .as_ref()
                    .is_some_and(|l| l.active()))
                && s.master.idle()
                && !s.lighting.as_ref().is_some_and(|l| l.active())
                && !next["emitters"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|e| e.get("refine").is_some()))
            {
                return Ok(false);
            }
            before["color_score"] = value.clone();
            Some(s)
        } else {
            None
        };
        let Some(old) = before["emitters"].as_array_mut() else {
            return Ok(false);
        };
        let Some(new) = next["emitters"].as_array() else {
            return Ok(false);
        };
        let mut edits = vec![];
        for (a, b) in old.iter_mut().zip(new) {
            if let Some(c) = b.get("refine").and_then(|r| r.get("color")) {
                serde_json::from_value::<Track>(c.clone())?
                    .validate(score.as_ref().unwrap_or(&self.color_score), self.duration)?;
            }
            if a.get("refine") == b.get("refine") {
                continue;
            }
            let Some(value) = b.get("refine").filter(|v| v.is_object()) else {
                return Ok(false);
            };
            let Some(i) = self.emitters.iter().position(|e| a["id"] == e.id) else {
                return Ok(false);
            };
            let Some(pen) = self.emitters[i].geometry.stroke.as_ref() else {
                return Ok(false);
            };
            let settings: Box<Refine> = serde_json::from_value(value.clone())?;
            settings.validate(self.duration)?;
            if !settings.locked || settings.sample() != pen.refine.as_ref().and_then(|r| r.sample())
            {
                return Ok(false);
            }
            a["refine"] = value.clone();
            edits.push((i, Some(settings)));
        }
        if (edits.is_empty() && score.is_none()) || before != next {
            return Ok(false);
        }
        let swap = |fx: &mut Self, edits: &mut Vec<(usize, Option<Box<Refine>>)>| {
            for (i, value) in edits {
                let pen = fx.emitters[*i].geometry.stroke.as_mut().unwrap();
                std::mem::swap(&mut pen.refine, value);
            }
        };
        if let Some(s) = &mut score {
            std::mem::swap(&mut self.color_score, s);
        }
        swap(self, &mut edits);
        let previous = self.finish_pass.take();
        if let Err(err) = self.prepare_refine(previous.as_deref()) {
            swap(self, &mut edits);
            if let Some(s) = &mut score {
                std::mem::swap(&mut self.color_score, s);
            }
            self.finish_pass = previous;
            return Err(err);
        }
        // Recompute near/far profiles on the caller's next set_output.
        self.output = None;
        self.finish_input = Some(crate::pack::hash(edited));
        Ok(true)
    }
}
