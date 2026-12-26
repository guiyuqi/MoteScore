//! Project links point to existing content/mcfx effects. A detached file
//! retains an editable snapshot. Never follow links during a catalog scan.
use super::*;

// Event and rig instances share the same one-level dependency graph.
// Inspect only direct slots. A snapshot in a slot must never be traversed.
const SLOTS: [(&str, &str, &str); 3] = [
    ("/contacts/simulation/emitters", "/events", "/pattern"),
    ("/emitters", "/emission/events/rules", "/pattern"),
    (
        "/emitters",
        "/source/settings/plume/tracks",
        "/instance/pattern",
    ),
];
fn attached(doc: &Value) -> impl Iterator<Item = &Value> {
    SLOTS.into_iter().flat_map(move |(path, list, slot)| {
        doc.pointer(path)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .flat_map(move |e| {
                e.pointer(list)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(move |r| r.pointer(slot).filter(|c| !c.is_null()))
            })
    })
}
#[derive(Debug)]
pub struct Impact {
    pub id: String,
    pub peak: [usize; 2],
    pub total: [usize; 2],
}
fn might_link(bytes: &[u8]) -> bool {
    bytes.windows(9).any(|w| w == b"\"pattern\"") || bytes.contains(&b'\\')
}
impl Project {
    pub fn pattern_refs(&self, id: &str) -> Result<BTreeSet<String>> {
        let path = self.source(id)?;
        ensure!(fs::metadata(&path)?.len() <= 4_000_000, "工程效果过大");
        let bytes = fs::read(path)?;
        if !might_link(&bytes) {
            return Ok(BTreeSet::new());
        }
        let doc: Value = serde_json::from_slice(&bytes)?;
        attached(&doc)
            .filter(|c| c["linked"] == true)
            .map(|c| {
                let key = c["source"]["id"].as_str().context("子图案引用缺少 ID")?;
                ensure!(safe_id(key) && id != key, "无效子图案引用 {key}");
                Ok(key.to_owned())
            })
            .collect()
    }
    pub fn pattern_users(&self, id: &str) -> Result<Vec<String>> {
        let mut out = vec![];
        for key in &self.effects {
            if key != id && self.pattern_refs(key)?.contains(id) {
                out.push(key.clone())
            }
        }
        Ok(out)
    }
    pub fn resolve_behaviors(&self, bytes: Vec<u8>) -> Result<Vec<u8>> {
        self.resolve_patterns(bytes, None)
    }
    fn resolve_patterns(
        &self,
        bytes: Vec<u8>,
        replacement: Option<(&str, &Value)>,
    ) -> Result<Vec<u8>> {
        let bytes = self.resolve_motion(bytes)?;
        if !might_link(&bytes) {
            return Ok(bytes);
        }
        let mut doc: Value = serde_json::from_slice(&bytes)?;
        let owner = doc["id"].as_str().context("作品没有 ID")?.to_owned();
        let mut library = BTreeMap::<String, (Value, usize)>::new();
        let mut budget = 4_000_000usize;
        ensure!(doc["emitters"].is_array(), "作品没有图层");
        for (path, list, slot) in SLOTS {
            for e in doc
                .pointer_mut(path)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                let Some(rules) = e.pointer_mut(list).and_then(Value::as_array_mut) else {
                    continue;
                };
                for rule in rules {
                    let Some(c) = rule.pointer_mut(slot).filter(|c| c["linked"] == true) else {
                        continue;
                    };
                    let key = c["source"]["id"].as_str().context("子图案引用缺少 ID")?;
                    ensure!(
                        safe_id(key) && owner != key,
                        "子图案不能引用自身或无效 ID {key}"
                    );
                    if !library.contains_key(key) {
                        let child = if let Some((id, v)) = replacement
                            && key == id
                        {
                            v.clone()
                        } else {
                            let original = self.raw_effect(key).with_context(|| {
                                format!("{owner} 引用的子图案 {key} 缺失或不可用")
                            })?;
                            serde_json::from_slice(&self.resolve_motion(original)?)?
                        };
                        ensure!(
                            attached(&child).next().is_none(),
                            "{owner} → {key} 不允许嵌套或循环"
                        );
                        let len = serde_json::to_vec(&child)?.len();
                        library.insert(key.to_owned(), (child, len));
                    }
                    let (child, len) = &library[key];
                    budget = budget.checked_sub(*len).context("子图案展开超过 4 MB")?;
                    c["source"] = child.clone();
                }
            }
        }
        if library.is_empty() {
            return Ok(bytes);
        }
        let out = serde_json::to_vec(&doc)?;
        ensure!(out.len() <= 4_000_000, "展开子图案后作品超过 4 MB");
        Effect::parse(&out)?;
        Ok(out)
    }
    pub fn preview_pattern(&self, bytes: Vec<u8>, id: &str, child: &Value) -> Result<Vec<u8>> {
        ensure!(child["id"] == id && safe_id(id), "源图案 ID 不一致");
        self.resolve_patterns(bytes, Some((id, child)))
    }
    pub fn pattern_impact(&self, id: &str, child: &Value) -> Result<Vec<Impact>> {
        let fresh = self.fresh()?;
        let mut rows = vec![];
        for key in fresh.pattern_users(id)? {
            let input = fresh.raw_effect(&key)?;
            let old = Effect::parse(&fresh.resolve_behaviors(input.clone())?)?;
            let new = Effect::parse(
                &fresh
                    .preview_pattern(input, id, child)
                    .with_context(|| format!("无法更新 {key}"))?,
            )?;
            rows.push(Impact {
                id: key,
                peak: [old.counts.peak, new.counts.peak],
                total: [old.counts.total, new.counts.total],
            });
        }
        Ok(rows)
    }
    pub(super) fn check_pattern_update(&self, id: &str, resolved: &[u8]) -> Result<()> {
        let child: Value = serde_json::from_slice(resolved)?;
        for name in self.pattern_users(id)? {
            self.resolve_patterns(self.raw_effect(&name)?, Some((id, &child)))
                .with_context(|| format!("不能更新 {id}，会使 {name} 无法播放"))?;
        }
        Ok(())
    }
}
