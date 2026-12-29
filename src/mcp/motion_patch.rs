//! An explicit, narrow allowlist. A motion proposal cannot replace a shape,
//! reparent a branch, change a schedule, or change the particle material.
use super::*;
use crate::effect::stroke::motion_layers;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MotionPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bank: Option<Vec<Value>>,
    layers: BTreeMap<String, BTreeMap<String, Value>>,
}
fn field<'a>(settings: &'a Value, key: &str) -> &'a Value {
    match key {
        "cue" | "release" => &settings["bind"][key],
        _ => &settings[key],
    }
}
impl MotionPatch {
    pub(super) fn diff(before: &Value, after: &Value) -> Result<Option<Self>> {
        let bank = if before["stroke_motions"] != after["stroke_motions"] {
            Some(if let Some(v) = after.get("stroke_motions") {
                v.as_array().context("共享动作应为列表")?.clone()
            } else {
                vec![]
            })
        } else {
            None
        };
        let mut layers = BTreeMap::new();
        for (i, e) in before["emitters"]
            .as_array()
            .context("缺少图层")?
            .iter()
            .enumerate()
        {
            if e["source"]["kind"] != "ink_stroke" {
                continue;
            }
            let a = &e["source"]["settings"];
            let b = &after["emitters"][i]["source"]["settings"];
            let mut fields = BTreeMap::new();
            for key in ["drives", "flex", "cue", "release"] {
                if field(a, key) != field(b, key) {
                    fields.insert(key.into(), field(b, key).clone());
                }
            }
            if !fields.is_empty() {
                layers.insert(e["id"].as_str().context("缺少笔触 ID")?.to_owned(), fields);
            }
        }
        Ok((bank.is_some() || !layers.is_empty()).then_some(Self { bank, layers }))
    }
    pub(super) fn apply(self, doc: &mut Value) -> Result<Vec<String>> {
        ensure!(self.layers.len() <= LAYERS, "单次候选独立编辑的笔触过多");
        let before = doc.clone();
        if let Some(bank) = self.bank {
            if bank.is_empty() {
                doc.as_object_mut()
                    .context("作品格式有误")?
                    .remove("stroke_motions");
            } else {
                doc["stroke_motions"] = Value::Array(bank);
            }
        }
        for (id, changes) in self.layers {
            let e = doc["emitters"]
                .as_array_mut()
                .context("缺少图层")?
                .iter_mut()
                .find(|e| e["id"] == id && e["source"]["kind"] == "ink_stroke")
                .context("找不到要编辑的笔触")?;
            let s = &mut e["source"]["settings"];
            for (key, v) in changes {
                let dest = match key.as_str() {
                    "cue" | "release" => s.get_mut("bind").context("需要既有挂点")?,
                    "drives" | "flex" => &mut *s,
                    _ => anyhow::bail!("动作候选试图修改不允许的笔触字段"),
                };
                let obj = dest.as_object_mut().context("需要现有的笔触与挂点")?;
                if v.is_null() {
                    obj.remove(&key);
                } else {
                    obj.insert(key, v);
                }
            }
        }
        ensure!(*doc != before, "动作没有变化");
        // Validate the motion references and all timing and cost guards, even for
        // layers which are currently hidden. Reject malformed clipboard input.
        crate::effect::Effect::parse(&serde_json::to_vec(doc)?)?;
        motion_layers(&before, doc)
    }
}
