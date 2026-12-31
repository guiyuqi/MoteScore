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
