//! A standalone effect keeps a playable snapshot. In a project, resolve the
//! shared stack before hashing/baking, preserving only locally edited fields.
use super::*;

fn validate(id: &str, v: &Value) -> Result<()> {
    ensure!(
        safe_id(id)
            && v["id"] == id
            && v["format"] == "mcfx-behavior-v1"
            && v["label"]
                .as_str()
                .is_some_and(|x| !x.trim().is_empty() && x.chars().count() <= 80),
        "无效的行为资产 {id}"
    );
    crate::effect::check_behavior(&v["behaviors"])
}
// Timing mode and its arguments are one choice. A local beat should not
// accidentally inherit a newly published fixed speed (or vice versa).
fn merge_tempo(base: &Value, local: &Value, next: &mut Value) {
    if !local.is_object() || !next.is_object() || !base.is_object() {
        *next = local.clone();
        return;
    }
    let clock = ["arrival", "period", "lead", "closing", "duration", "speed"];
    let changed = clock.iter().any(|k| base[*k] != local[*k]);
    for k in clock.into_iter().chain(["progress", "spread"]) {
        if !(changed && clock.contains(&k)) && local[k] == base[k] {
            continue;
        }
        if let Some(v) = local.get(k) {
            next[k] = v.clone();
        } else {
            next.as_object_mut().unwrap().remove(k);
        }
    }
    if next["speed"].is_number() && changed {
        next.as_object_mut().unwrap().remove("progress");
    }
}
fn merge(link: &mut Value, shared: &Value) -> Result<()> {
    let base = &link["behavior_link"]["base"];
    let local = &link["behaviors"];
    if base == shared {
        return Ok(());
    }
    let mut next = shared.clone();
    if base != local {
        let old = base.as_array().context("无效的行为快照")?;
        let ops = local.as_array().context("无效的局部行为")?;
        let new = shared.as_array().context("无效的共享行为")?;
        let same = |a: &Value, b: &Value| a["kind"] == b["kind"] && a["uid"] == b["uid"];
        if ops.len() != old.len() || !old.iter().zip(ops).all(|(a, b)| same(a, b)) {
            // The instance owns the arrangement after a local structural edit.
            return Ok(());
        }
        for (i, b) in ops.iter().enumerate() {
            if b == &old[i] {
                continue;
            }
            let j = if let Some(uid) = b["uid"].as_str() {
                new.iter()
                    .position(|r| same(b, r))
                    .with_context(|| format!("共享行为 {uid} 已移除或改变类型，仍有局部修改"))?
            } else {
                // Legacy documents without IDs can be upgraded by kind only
                // if a row is unambiguous. Do not guess after reordering.
                ensure!(
                    old.len() == new.len()
                        && old.iter().zip(new).all(|(a, b)| a["kind"] == b["kind"]),
                    "共享行为已重排，请还原局部参数或解除关联后重试"
                );
                ensure!(
                    old.iter().filter(|a| a["kind"] == b["kind"]).count() == 1 || new[i] == old[i],
                    "旧版同类行为无法匹配，请先还原局部参数或解除关联"
                );
                i
            };
            for (k, v) in b.as_object().context("行为必须为对象")? {
                if old[i][k] != *v {
                    if k == "tempo" {
                        merge_tempo(&old[i][k], v, &mut next[j][k])
                    } else {
                        next[j][k] = v.clone()
                    }
                }
            }
            for k in old[i].as_object().context("无效的行为快照")?.keys() {
                if b.get(k).is_none() {
                    next[j].as_object_mut().unwrap().remove(k);
                }
            }
        }
    }
    link["behaviors"] = next;
    link["behavior_link"]["base"] = shared.clone();
    Ok(())
}
impl Project {
    fn behavior_path(&self, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "行为 ID 请使用小写字母、数字或下划线");
        inside(
            &self.root,
            Path::new(&format!("content/mcfx-behaviors/{id}.behavior.json")),
        )
    }
    pub fn read_behavior(&self, id: &str) -> Result<(Value, Vec<u8>)> {
        let path = self.behavior_path(id)?;
        ensure!(
            fs::metadata(&path)
                .with_context(|| format!("缺少行为资产 {id}"))?
                .len()
                <= 256_000,
            "行为资产过大"
        );
        let bytes = fs::read(&path)?;
        let doc: Value = serde_json::from_slice(&bytes)?;
        validate(id, &doc)?;
        Ok((doc, bytes))
    }
    pub fn save_behavior(&mut self, asset: &Value, old: Option<&[u8]>) -> Result<Vec<u8>> {
        let inventory = self.fresh()?;
        let id = asset["id"].as_str().context("请填写行为 ID")?;
        validate(id, asset)?;
        let bytes = serde_json::to_vec_pretty(asset)?;
        ensure!(bytes.len() <= 256_000, "行为资产过大");
        if old.is_some() {
            for name in inventory.behavior_users(id)? {
                let mut v: Value = serde_json::from_slice(&self.read(&name)?)?;
                for l in v["emitters"].as_array_mut().unwrap() {
                    if l["emission"]["behavior_link"]["id"] == id {
                        merge(&mut l["emission"], &asset["behaviors"])
                            .with_context(|| format!("无法同步 {name}"))?;
                    }
                }
                let resolved = serde_json::to_vec(&v)?;
                ensure!(resolved.len() <= 4_000_000, "同步后 {name} 过大");
                Effect::parse(&resolved)?;
                inventory.check_pattern_update(&name, &resolved)?;
            }
        }
        put(&self.behavior_path(id)?, old, &bytes)?;
        *self = self.fresh()?;
        Ok(bytes)
    }
    // Catalog queries inspect references without preparing or baking a single trajectory.
    pub(crate) fn behavior_refs(&self, name: &str) -> Result<BTreeSet<String>> {
        let p = self.source(name)?;
        ensure!(fs::metadata(&p)?.len() <= 4_000_000, "工程效果超过 4 MB");
        let bytes = fs::read(p)?;
        if !bytes.windows(13).any(|w| w == b"behavior_link") && !bytes.contains(&b'\\') {
            return Ok(BTreeSet::new());
        }
        let doc: Value = serde_json::from_slice(&bytes)?;
        Ok(doc["emitters"]
            .as_array()
            .context("没有发射器")?
            .iter()
            .filter_map(|l| {
                l["emission"]["behavior_link"]["id"]
                    .as_str()
                    .map(str::to_owned)
            })
            .collect())
    }
    pub fn behavior_users(&self, id: &str) -> Result<Vec<String>> {
        let mut out = vec![];
        for name in &self.effects {
            if self.behavior_refs(name)?.contains(id) {
                out.push(name.clone());
            }
        }
        Ok(out)
    }
    pub(super) fn resolve_motion(&self, bytes: Vec<u8>) -> Result<Vec<u8>> {
        let bytes = self.resolve_poses(bytes)?;
        if !bytes.windows(13).any(|w| w == b"behavior_link") && !bytes.contains(&b'\\') {
            return Ok(bytes);
        }
        let mut v: Value = serde_json::from_slice(&bytes)?;
        let mut library = BTreeMap::new();
        let mut size = 0;
        for l in v["emitters"].as_array_mut().context("没有发射器")? {
            if let Some(id) = l["emission"]["behavior_link"]["id"]
                .as_str()
                .map(str::to_owned)
            {
                if !library.contains_key(&id) {
                    library.insert(id.clone(), self.read_behavior(&id)?.0);
                }
                let shared = &library[&id]["behaviors"];
                size += serde_json::to_vec(shared)?.len();
                ensure!(size <= 4_000_000, "行为资产展开过大");
                merge(&mut l["emission"], shared)?;
            }
        }
        if library.is_empty() {
            return Ok(bytes);
        }
        let out = serde_json::to_vec(&v)?;
        ensure!(out.len() <= 4_000_000, "行为展开后超过 4 MB");
        Effect::parse(&out)?;
        Ok(out)
    }
}
