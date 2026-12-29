//! Project gesture assets are version-checked snapshots. Refreshing is explicit:
//! standalone patterns and their compiled functions never depend on an editor file.
use super::{Project, inside, put, safe_id};
use crate::effect::stroke::StrokeMotion;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    format: String,
    motion: StrokeMotion,
}
const FORMAT: &str = "mcfx-gesture-v1";
const MAX: u64 = 384 * 1024;
impl Project {
    fn gesture_path(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            safe_id(id),
            "动作 ID 请用小写字母、数字、下划线，避开系统保留名"
        );
        inside(
            &self.root,
            Path::new(&format!("content/mcfx-gestures/{id}.gesture.json")),
        )
    }
    pub fn read_gesture(&self, id: &str) -> Result<(StrokeMotion, Vec<u8>)> {
        let file = fs::File::open(self.gesture_path(id)?)?;
        ensure!(file.metadata()?.is_file(), "动作资产必须是普通文件");
        let mut bytes = vec![];
        file.take(MAX + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX, "动作文件超过 384 KiB");
        let a: Asset = serde_json::from_slice(&bytes)?;
        ensure!(
            a.format == FORMAT && a.motion.id == id,
            "动作格式或文件名不匹配"
        );
        a.motion.validate()?;
        Ok((a.motion, bytes))
    }
    pub fn save_gesture(
        &mut self,
        motion: &StrokeMotion,
        previous: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        motion.validate()?;
        let path = self.fresh()?.gesture_path(&motion.id)?;
        if let Some(old) = previous {
            ensure!(
                self.read_gesture(&motion.id)?.1 == old,
                "动作已被更改，请重新读取或另存"
            );
        } else {
            ensure!(!path.try_exists()?, "工程已有同名动作，请先读取再更新");
        }
        let bytes = serde_json::to_vec_pretty(&Asset {
            format: FORMAT.into(),
            motion: motion.clone(),
        })?;
        ensure!(bytes.len() as u64 <= MAX, "动作文件超过 384 KiB");
        put(&path, previous, &bytes)?;
        *self = self.fresh()?;
        Ok(bytes)
    }
}
