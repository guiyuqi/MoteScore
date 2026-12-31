//! A clipboard roundtrip scoped to one Studio copy. No local paths, edits
//! outside cadence, motion, event or stroke finish fields, automatic writes or project authority.
#[path = "event_patch.rs"]
mod event_patch;
#[path = "motion_patch.rs"]
mod motion_patch;
use crate::{
    effect::{cadence::Settings, stroke::palette::GradePatch},
    quality::Policy,
};
use anyhow::{Context, Result, ensure};
use event_patch::EventPatch;
use motion_patch::MotionPatch;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const PATCH_BYTES: usize = 64 * 1024;
pub const LAYERS: usize = 16;
pub const DOC_BYTES: usize = 4_000_000;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub emitter: String,
    pub tick: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    format: String,
    session: String,
    pub policy: Policy,
    // A string preserves floating-point and integer representations when the
    // envelope passes through a JavaScript client.
    pub document: String,
    // Part of the ticket digest. Older envelopes without an editor selection
    // must keep their exact previous digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<Selection>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    emitter: String,
    cadence: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Patch {
    format: String,
    id: String,
    base: String,
    result: String,
    changes: Vec<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    motion: Option<MotionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    events: Option<EventPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grading: Option<GradePatch>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    appearance: BTreeMap<String, Value>,
}

pub struct Candidate {
    pub document: Value,
    pub emitters: Vec<String>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Draft {
    pub fn copy(document: &Value, policy: &Policy) -> Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let draft = Self {
            format: "mcfx-cadence-draft-v1".into(),
            session: format!(
                "{}-{}-{}",
                std::process::id(),
                SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ),
            policy: policy.clone(),
            document: serde_json::to_string(document)?,
            selection: None,
        };
        draft.validate()?;
        Ok(draft)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mcfx-cadence-draft-v1" && (1..=80).contains(&self.session.len()),
            "草稿版本或会话不符"
        );
        ensure!(
            self.document.len() <= DOC_BYTES && serde_json::to_vec(self)?.len() <= 7 * 1024 * 1024,
            "草稿过大，请缩小作品后重试"
        );
        if let Some(selection) = &self.selection {
            let doc: Value = serde_json::from_str(&self.document)?;
            ensure!(
                doc["emitters"]
                    .as_array()
                    .is_some_and(|layers| layers.iter().any(|r| r["id"] == selection.emitter))
                    && doc["timeline"]["duration_ticks"]
                        .as_u64()
                        .is_some_and(|n| u64::from(selection.tick) < n),
                "复制的图层或播放头已超出作品范围"
            );
        }
        self.policy.validate()
    }

    // Used by the MCP process after all trial steps. Diff against the
    // ORIGINAL draft so a change on a second layer retains the first.
    pub fn patch(&self, edited: &Value) -> Result<Value> {
        let original: Value = serde_json::from_str(&self.document)?;
        let layers = |doc: &Value| doc["emitters"].as_array().map(Vec::len);
        ensure!(layers(&original) == layers(edited), "图层已变更");
        let mut changes = Vec::new();
        let mut appearance = BTreeMap::new();
        for (i, layer) in original["emitters"]
            .as_array()
            .context("缺少图层")?
            .iter()
            .enumerate()
        {
            let next = &edited["emitters"][i];
            if layer["refine"] != next["refine"] {
                appearance.insert(
                    layer["id"].as_str().context("缺少图层 ID")?.to_owned(),
                    next["refine"].clone(),
                );
            }
            if layer["cadence"] != next["cadence"] {
                changes.push(Change {
                    emitter: layer["id"].as_str().context("缺少图层 ID")?.to_owned(),
                    cadence: next["cadence"].clone(),
                });
            }
        }
        let motion = MotionPatch::diff(&original, edited)?;
        let grading = GradePatch::diff(&original, edited)?;
        let events = EventPatch::diff(&original, edited)?;
        let patch = Patch {
            format: if events.is_some() {
                "mcfx-event-patch-v1"
            } else if grading.is_some() {
                "mcfx-grading-patch-v1"
            } else if !appearance.is_empty() {
                "mcfx-appearance-patch-v1"
            } else if motion.is_some() {
                "mcfx-motion-patch-v1"
            } else {
                "mcfx-cadence-patch-v1"
            }
            .into(),
            motion,
            events,
            grading,
            appearance,
            id: original["id"].as_str().context("缺少作品 ID")?.into(),
            base: digest(&serde_json::to_vec(self)?),
            result: digest(&serde_json::to_vec(edited)?),
            changes,
        };
        let text = serde_json::to_string(&patch)?;
        // Reconstruct solely from whitelisted fields before returning.
        self.preview(&text)?;
        Ok(serde_json::to_value(patch)?)
    }

    pub fn preview(&self, text: &str) -> Result<Candidate> {
        ensure!(
            text.len() <= PATCH_BYTES,
            "候选超过 64 KiB，请减少图层或标记"
        );
        self.validate()?;
        let patch: Patch = serde_json::from_str(text).context(
            "请粘贴 ride_preview、appearance_preview、motion_preview 或 cadence_preview 返回的 studio_patch 对象",
        )?;
        ensure!(
            patch.format
                == if patch.events.is_some() {
                    "mcfx-event-patch-v1"
                } else if patch.grading.is_some() {
                    "mcfx-grading-patch-v1"
                } else if !patch.appearance.is_empty() {
                    "mcfx-appearance-patch-v1"
                } else if patch.motion.is_some() {
                    "mcfx-motion-patch-v1"
                } else {
                    "mcfx-cadence-patch-v1"
                }
                && patch.base == digest(&serde_json::to_vec(self)?),
            "候选不属于这次复制的草稿，请重新试算"
        );
        ensure!(
            patch.events.is_none()
                || (patch.grading.is_none()
                    && patch.motion.is_none()
                    && patch.changes.is_empty()
                    && patch.appearance.is_empty()),
            "请单独交回事件片段与节奏候选"
        );
        ensure!(
            patch.changes.len() <= LAYERS
                && patch.appearance.len() <= LAYERS
                && (patch.events.is_some()
                    || patch.grading.is_some()
                    || patch.motion.is_some()
                    || !patch.changes.is_empty()
                    || !patch.appearance.is_empty()),
            "需要 1 至 {LAYERS} 个实际变更的图层"
        );
        let mut doc: Value = serde_json::from_str(&self.document)?;
        ensure!(doc["id"] == patch.id, "作品 ID 不符");
        let duration = u32::try_from(
            doc["timeline"]["duration_ticks"]
                .as_u64()
                .context("缺少时长")?,
        )?;
        let layers = doc["emitters"].as_array_mut().context("缺少图层")?;
        let mut ids = BTreeSet::new();
        for Change { emitter, cadence } in patch.changes {
            ensure!(cadence.is_object(), "节奏应为 JSON 对象");
            let settings: Settings = serde_json::from_value(cadence.clone())?;
            settings.validate(duration)?;
            let row = layers
                .iter_mut()
                .find(|r| r["id"] == emitter)
                .context("图层不存在")?;
            ensure!(row["cadence"] != cadence, "节奏没有变化");
            ensure!(ids.insert(emitter), "同一图层重复修改");
            row["cadence"] = cadence;
        }
        for (id, finish) in patch.appearance {
            let row = layers
                .iter_mut()
                .find(|r| r["id"] == id && r["source"]["kind"] == "ink_stroke")
                .context("找不到需要精修的笔触")?;
            ensure!(row["refine"] != finish, "外观没有变化");
            if finish.is_null() {
                row.as_object_mut()
                    .context("笔触格式错误")?
                    .remove("refine");
            } else {
                let settings: crate::effect::stroke::Refine =
                    serde_json::from_value(finish.clone())?;
                settings.validate(duration)?;
                row["refine"] = finish;
            }
            ids.insert(id);
        }
        if let Some(events) = patch.events {
            ids.extend(events.apply(&mut doc)?);
        }
        if let Some(grading) = patch.grading {
            ids.extend(grading.apply(&mut doc)?);
        }
        if let Some(motion) = patch.motion {
            ids.extend(motion.apply(&mut doc)?);
        }
        ensure!(ids.len() <= LAYERS, "同时改动的图层过多");
        let bytes = serde_json::to_vec(&doc)?;
        ensure!(
            bytes.len() <= DOC_BYTES && digest(&bytes) == patch.result,
            "候选不完整或包含其他修改，请重新试算"
        );
        Ok(Candidate {
            document: doc,
            emitters: ids.into_iter().collect(),
        })
    }
}
