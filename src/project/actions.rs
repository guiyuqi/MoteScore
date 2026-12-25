//! Applying a clip copies its parameters; editing a performance never rewrites another one.
use super::*;
use crate::effect::skeleton::Action;
use serde::Serialize;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionClip {
    pub format: String,
    pub id: String,
    pub label: String,
    pub actions: Vec<Action>,
}
const DIR: &str = "content/mcfx-actions";
impl ActionClip {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            safe_id(&self.id)
                && self.format == "mcfx-action-v1"
                && !self.label.trim().is_empty()
                && self.label.chars().count() <= 80
                && (1..=8).contains(&self.actions.len()),
            "无效动作名称、ID 或层数"
        );
        for a in &self.actions {
            a.validate()?;
        }
        Ok(())
    }
    pub fn list(root: &Path) -> Result<Vec<String>> {
        list(root, DIR, ".action.json")
    }
    fn path(root: &Path, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "动作 ID 请使用小写字母、数字、下划线");
        inside(root, Path::new(&format!("{DIR}/{id}.action.json")))
    }
    pub fn open(root: &Path, id: &str) -> Result<Self> {
        let path = Self::path(root, id)?;
        ensure!(fs::metadata(&path)?.len() <= 65536, "动作文件过大");
        let clip: Self = serde_json::from_slice(&fs::read(path)?)?;
        clip.validate()?;
        ensure!(clip.id == id, "动作 ID 与文件名不符");
        Ok(clip)
    }
    pub fn save_new(&self, root: &Path) -> Result<()> {
        self.validate()?;
        let p = Self::path(root, &self.id)?;
        ensure!(!p.try_exists()?, "同名动作已存在，请另存为新名称");
        put(&p, None, &serde_json::to_vec_pretty(self)?)
    }
}

// Full keyed actions keep a standalone snapshot in every instance. Only an
// explicit link re-resolves that snapshot when loading or building a project.
use crate::effect::skeleton::animation::Motion;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PoseAsset {
    pub format: String,
    pub id: String,
    pub label: String,
    pub motion: Motion,
}
impl PoseAsset {
    pub fn list(root: &Path) -> Result<Vec<String>> {
        list(root, DIR, ".motion.json")
    }
    fn path(root: &Path, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "动作 ID 请用小写字母、数字、下划线");
        inside(root, Path::new(&format!("{DIR}/{id}.motion.json")))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mcfx-motion-v1"
                && safe_id(&self.id)
                && !self.label.trim().is_empty()
                && self.label.chars().count() <= 80,
            "姿态动作 ID、名称或格式错误"
        );
        self.motion.validate()
    }
    pub fn open(root: &Path, id: &str) -> Result<Self> {
        let p = Self::path(root, id)?;
        ensure!(fs::metadata(&p)?.len() <= 2_000_000, "姿态动作超过 2 MB");
        let a: Self = serde_json::from_slice(&fs::read(p)?)?;
        a.validate()?;
        ensure!(a.id == id, "动作 ID 与文件名不符");
        Ok(a)
    }
    pub fn save(&self, root: &Path, expected: Option<&Self>) -> Result<()> {
        self.validate()?;
        let file = Self::path(root, &self.id)?;
        let old = read_opt(&file)?;
        if let Some(previous) = expected {
            ensure!(
                old.as_deref()
                    .and_then(|b| serde_json::from_slice::<Self>(b).ok())
                    .as_ref()
                    == Some(previous),
                "源动作已更改，请重新加载"
            );
            ensure!(
                previous.motion.ids == self.motion.ids
                    && previous.motion.parents == self.motion.parents,
                "不可更换关联骨架"
            );
        } else {
            ensure!(old.is_none(), "同名动作已存在，请换一个 ID")
        }
        let bytes = serde_json::to_vec(self)?;
        ensure!(bytes.len() <= 2_000_000, "姿态动作超过 2 MB");
        put(&file, old.as_deref(), &bytes)
    }
}
impl Project {
    pub(super) fn resolve_poses(&self, bytes: Vec<u8>) -> Result<Vec<u8>> {
        if !bytes.windows(11).any(|w| w == b"\"animation\"") && !bytes.contains(&b'\\') {
            return Ok(bytes);
        }
        let mut doc: Value = serde_json::from_slice(&bytes)?;
        let mut total = 0;
        for layer in doc["emitters"].as_array_mut().context("图层缺失")? {
            if layer["source"]["kind"] != "skeleton" {
                continue;
            }
            let Some(clips) = layer
                .pointer_mut("/source/settings/animation/clips")
                .and_then(Value::as_array_mut)
            else {
                continue;
            };
            for c in clips {
                if let Some(id) = c["source"].as_str() {
                    let a = PoseAsset::open(&self.root, id)
                        .with_context(|| format!("关联姿态动作 {id} 不可用"))?;
                    let snapshot = serde_json::to_value(a.motion)?;
                    total += serde_json::to_vec(&snapshot)?.len();
                    ensure!(total <= 4_000_000, "姿态动作展开超过 4 MB");
                    c["motion"] = snapshot;
                }
            }
        }
        if total == 0 {
            return Ok(bytes);
        }
        let out = serde_json::to_vec(&doc)?;
        ensure!(out.len() <= 4_000_000, "关联姿态动作展开后超过 4 MB");
        Effect::parse(&out)?;
        Ok(out)
    }
}
