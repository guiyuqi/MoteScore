//! Editable project brushes. Application copies a style, so a standalone
//! effect always opens and renders without the project or its library.
use super::{Project, inside, put, safe_id};
use crate::effect::stroke::Style;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const FORMAT: &str = "mcfx-pen-v1";
const LIMIT: u64 = 65536;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    format: String,
    id: String,
    style: Style,
}

impl Project {
    fn pen_path(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            safe_id(id),
            "画笔 ID 请用小写英文字母、数字和下划线，避开系统保留名"
        );
        inside(
            &self.root,
            Path::new(&format!("content/mcfx-pens/{id}.pen.json")),
        )
    }
    pub fn read_pen(&self, id: &str) -> Result<(Style, Vec<u8>)> {
        let file = fs::File::open(self.pen_path(id)?)?;
        ensure!(file.metadata()?.is_file(), "请选择画笔文件");
        let mut bytes = Vec::new();
        file.take(LIMIT + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= LIMIT, "画笔文件超过 64 KiB");
        let a: Asset = serde_json::from_slice(&bytes)?;
        ensure!(
            a.format == FORMAT && a.id == id,
            "画笔格式或名称与文件不一致"
        );
        a.style.validate()?;
        Ok((a.style, bytes))
    }
    /// Pass back the bytes read by the editor when explicitly updating a brush.
    pub fn save_pen(
        &mut self,
        id: &str,
        style: &Style,
        previous: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        style.validate()?;
        let path = self.fresh()?.pen_path(id)?;
        if let Some(old) = previous {
            ensure!(
                self.read_pen(id)?.1 == old,
                "画笔已被修改，请重新读取或另存"
            );
        } else {
            ensure!(!path.try_exists()?, "同名画笔已存在，请另存或先读取");
        }
        let data = serde_json::to_vec_pretty(&Asset {
            format: FORMAT.into(),
            id: id.into(),
            style: style.clone(),
        })?;
        ensure!(data.len() as u64 <= LIMIT, "画笔文件超过 64 KiB");
        put(&path, previous, &data)?;
        *self = self.fresh()?;
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pen_library_roundtrips_isolated_styles_and_rejects_lost_updates() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "mcfx-pen-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        fs::create_dir(root.join("pack"))?;
        fs::write(
            root.join("pack/pack.mcmeta"),
            r#"{"pack":{"pack_format":81}}"#,
        )?;
        fs::write(
            root.join("project.json"),
            r#"{"id":"orchid","namespace":"orchid","minecraft_version":"1.21.8","datapack":"pack"}"#,
        )?;
        let mut p = Project::open(&root)?;
        let mut style = Style {
            name: "兰叶".into(),
            width: vec![(0., 0.), (0.3, 0.12), (1., 0.)],
            ..Default::default()
        };
        let bytes = p.save_pen("leaf", &style, None)?;
        assert_eq!(p.pens, ["leaf"]);
        let (snapshot, file) = Project::open(&root)?.read_pen("leaf")?;
        assert_eq!((snapshot.clone(), file), (style.clone(), bytes.clone()));
        style.width[1].1 = 0.4;
        assert!(p.save_pen("leaf", &style, None).is_err());
        let revised = p.save_pen("leaf", &style, Some(&bytes))?;
        assert_ne!(snapshot, style);
        assert!(p.save_pen("leaf", &snapshot, Some(&bytes)).is_err());
        assert_eq!(p.read_pen("leaf")?.1, revised);
        for id in ["../escape", "con", "ab/c"] {
            assert!(p.save_pen(id, &snapshot, None).is_err());
        }
        style.density = vec![(0., 2.)];
        assert!(p.save_pen("invalid", &style, None).is_err());
        fs::write(p.pen_path("other")?, bytes)?;
        assert!(p.read_pen("other").is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
