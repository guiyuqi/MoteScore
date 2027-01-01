//! Content-addressed standalone motion clips. Effect playback never reads the shelf.
use super::*;
use crate::effect::ride::clip::validate_snapshot;
const DIR: &str = "content/mcfx-response-clips";
const MAX: usize = 4 * 1024 * 1024;
pub struct ResponseClip;
impl ResponseClip {
    fn key(bytes: &[u8]) -> String {
        format!("response_{}", &hash(bytes)[..24])
    }
    fn path(root: &Path, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "片段标识无效");
        inside(root, &Path::new(DIR).join(format!("{id}.json")))
    }
    pub fn list(root: &Path) -> Result<Vec<String>> {
        list(root, DIR, ".json")
    }
    pub fn open(root: &Path, id: &str) -> Result<Value> {
        let path = Self::path(root, id)?;
        let meta = fs::metadata(&path)?;
        ensure!(
            meta.is_file() && meta.len() <= MAX as u64,
            "需要 4 MiB 以内的片段文件"
        );
        let bytes = fs::read(path)?;
        ensure!(Self::key(&bytes) == id, "片段文件有外部修改");
        let v = serde_json::from_slice(&bytes)?;
        validate_snapshot(&v)?;
        Ok(v)
    }
    pub fn save(root: &Path, asset: &Value) -> Result<String> {
        validate_snapshot(asset)?;
        let bytes = serde_json::to_vec(asset)?;
        ensure!(bytes.len() <= MAX, "片段超过 4 MiB");
        let id = Self::key(&bytes);
        let path = Self::path(root, &id)?;
        if path.try_exists()? {
            ensure!(Self::open(root, &id)? == *asset, "已有同名文件");
        } else {
            put(&path, None, &bytes)?
        }
        Ok(id)
    }
}

/// Explicit pin and upgrade actions. No library I/O in the playback loop.
impl ResponseClip {
    pub fn install_linked(
        root: &Path,
        doc: &Value,
        revision: &str,
        id: &str,
        event: &str,
    ) -> Result<Value> {
        let asset = Self::open(root, revision)?;
        let mut d = crate::effect::ride::clip::install(doc, &asset, id, event)?;
        let c = d["response_clips"]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap();
        c["revision"] = json!(revision);
        Ok(d)
    }
    pub fn preview_update(root: &Path, doc: &Value, id: &str, revision: &str) -> Result<Value> {
        let row = doc["response_clips"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["id"] == id))
            .context("片段不存在")?;
        let old = row["revision"].as_str().context("这是独立副本")?;
        ensure!(old != revision, "已使用这个版本");
        let prev = Self::open(root, old)?;
        let next = Self::open(root, revision)?;
        let changed = crate::effect::ride::clip::refresh(doc, id, &prev, &next, revision)?;
        Effect::parse(&serde_json::to_vec(&changed)?)?;
        Ok(changed)
    }
    pub fn references(project: &Project, revision: &str) -> Result<Vec<(String, String)>> {
        let mut out = vec![];
        for id in &project.effects {
            let path = project.source(id)?;
            ensure!(fs::metadata(&path)?.len() <= 4_000_000, "作品过大");
            let doc: Value = serde_json::from_slice(&fs::read(path)?)?;
            for c in doc["response_clips"].as_array().into_iter().flatten() {
                if c["revision"] == revision {
                    out.push((
                        id.clone(),
                        c["id"].as_str().context("关联片段缺少标识")?.to_owned(),
                    ));
                }
            }
        }
        Ok(out)
    }
}
