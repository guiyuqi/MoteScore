//! Clipboard edits for the score on existing repeated responses. Source
//! geometry, contact detection and the work's hard budget are out of scope.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Clips {
    Replace(Vec<Value>),
    Clear,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EventPatch {
    repeats: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clips: Option<Clips>,
}

impl EventPatch {
    pub(super) fn diff(before: &Value, after: &Value) -> Result<Option<Self>> {
        let mut repeats = BTreeMap::new();
        for (i, event) in before["responses"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let repeat = &after["responses"][i]["repeat"];
            if event["repeat"] != *repeat {
                repeats.insert(
                    event["id"].as_str().context("缺少响应 ID")?.to_owned(),
                    repeat.clone(),
                );
            }
        }
        let clips = if before.get("response_clips") == after.get("response_clips") {
            None
        } else {
            Some(match after.get("response_clips") {
                Some(rows) => Clips::Replace(rows.as_array().context("事件片段应为列表")?.clone()),
                None => Clips::Clear,
            })
        };
        Ok((!repeats.is_empty() || clips.is_some()).then_some(Self { repeats, clips }))
    }

    pub(super) fn apply(self, doc: &mut Value) -> Result<BTreeSet<String>> {
        let mut events = BTreeSet::new();
        if let Some(clips) = self.clips {
            let old = doc["response_clips"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let new = match clips {
                Clips::Clear => {
                    doc.as_object_mut()
                        .context("作品格式有误")?
                        .remove("response_clips");
                    vec![]
                }
                Clips::Replace(bank) => {
                    doc["response_clips"] = Value::Array(bank.clone());
                    bank
                }
            };
            ensure!(new.len() <= 128, "运动片段数量过多");
            for (rows, other) in [(&old, &new), (&new, &old)] {
                for clip in rows.iter().filter(|c| !other.contains(c)) {
                    // A pasted patch cannot add or remove the standalone layers
                    // which own these hits. Only a project edit can split them.
                    if clip["detached"].as_array().is_some_and(|a| !a.is_empty()) {
                        ensure!(
                            other.iter().any(|x| x["id"] == clip["id"]
                                && x["events"] == clip["events"]
                                && x["detached"] == clip["detached"]),
                            "请在工程副本中修改已拆分的片段成员"
                        );
                    }
                    for id in clip["events"].as_array().context("缺少片段成员")? {
                        events.insert(id.as_str().context("片段成员应为响应 ID")?.to_owned());
                    }
                }
            }
        }
        let responses = doc["responses"].as_array_mut().context("缺少重复响应")?;
        for (id, repeat) in self.repeats {
            let row = responses
                .iter_mut()
                .find(|r| r["id"] == id)
                .context("找不到响应")?;
            ensure!(
                row["repeat"].is_object()
                    && repeat.is_object()
                    && row["repeat"] != repeat
                    && row["repeat"]["only_key"] == repeat["only_key"],
                "只允许调整已有的重复响应"
            );
            row["repeat"] = repeat;
            events.insert(id);
        }
        ensure!(
            !events.is_empty() && events.len() <= LAYERS,
            "需要 1 至 {LAYERS} 条变更的响应"
        );
        let mut changed = BTreeSet::new();
        for id in events {
            let event = responses
                .iter()
                .find(|r| r["id"] == id)
                .context("片段引用了无效响应")?;
            changed.insert(event["target"].as_str().context("找不到目标层")?.to_owned());
        }
        crate::effect::ride::inspect(doc)?;
        Ok(changed)
    }
}
