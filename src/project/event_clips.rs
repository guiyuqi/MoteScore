//! Immutable project snapshots. Effects contain the complete clip, so deleting
//! a library entry never changes a saved project or a published pack.
use super::*;
use crate::effect::contact::independent::{Binding, Clip};
const DIR: &str = "content/mcfx-event-clips";
const MAX_BYTES: usize = 1024 * 1024;
#[derive(Clone, Debug, PartialEq, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventClip {
    format: String,
    minecraft_version: String,
    pub life: u32,
    pub clip: Clip,
}
impl EventClip {
    pub fn snapshot(b: &Binding) -> Result<Self> {
        let clip = b.clip.clone().context("请先创建事件片段")?;
        let asset = Self {
            format: "mcfx-event-clip-v1".into(),
            minecraft_version: "1.21.8".into(),
            life: b.life,
            clip,
        };
        asset.validate()?;
        Ok(asset)
    }
    pub fn apply(&self, b: &mut Binding) -> Result<()> {
        self.validate()?;
        ensure!(b.pattern.is_none(), "请先解除图案引用");
        b.life = self.life;
        b.clip = Some(self.clip.clone());
        Ok(())
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mcfx-event-clip-v1"
                && self.minecraft_version == "1.21.8"
                && (1..=256).contains(&self.life),
            "片段版本或寿命不兼容"
        );
        self.clip.validate()
    }
    pub fn list(root: &Path) -> Result<Vec<String>> {
        list(root, DIR, ".json")
    }
    fn path(root: &Path, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "无效片段标识");
        inside(root, &Path::new(DIR).join(format!("{id}.json")))
    }
    pub fn open(root: &Path, id: &str) -> Result<Self> {
        let path = Self::path(root, id)?;
        ensure!(fs::metadata(&path)?.len() <= MAX_BYTES as u64, "片段过大");
        let bytes = fs::read(path)?;
        ensure!(Self::id(&bytes) == id, "片段文件已被修改");
        let c: Self = serde_json::from_slice(&bytes)?;
        c.validate()?;
        Ok(c)
    }
    fn id(bytes: &[u8]) -> String {
        format!("clip_{}", &hash(bytes)[..24])
    }
    pub fn save(&self, root: &Path) -> Result<String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self)?;
        ensure!(bytes.len() <= MAX_BYTES, "片段过大");
        let id = Self::id(&bytes);
        let path = Self::path(root, &id)?;
        if path.try_exists()? {
            ensure!(Self::open(root, &id)? == *self, "同名片段已被修改");
        } else {
            put(&path, None, &bytes)?;
        }
        Ok(id)
    }
}
