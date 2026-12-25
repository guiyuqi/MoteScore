//! Project rig templates contain a rest skeleton and its replaceable skin.
//! Inserting a template or a mapping always copies into an editable document.
use super::*;
use crate::effect::skeleton::{
    Skeleton,
    animation::Animation,
    retarget::{Bind, Mapping},
};
use serde::Serialize;
use std::path::PathBuf;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RigAsset {
    pub format: String,
    pub id: String,
    pub label: String,
    pub rig: Skeleton,
}
impl RigAsset {
    pub fn capture(id: &str, label: &str, source: &Skeleton) -> Self {
        let mut rig = source.clone();
        rig.actions.clear();
        rig.plume = None;
        rig.performance = None;
        for j in &mut rig.joints {
            j.poses.clear()
        }
        let mut empty = Animation::empty(rig.joints.len());
        if let Some(a) = rig.animation.take() {
            empty.parts = a.parts
        }
        rig.animation = Some(Box::new(empty));
        Self {
            format: "mcfx-rig-v1".into(),
            id: id.into(),
            label: label.into(),
            rig,
        }
    }
    fn check(&self) -> Result<()> {
        self.rig.validate(1)?;
        ensure!(
            Self::capture(&self.id, &self.label, &self.rig) == *self,
            "骨架模板只保存参考姿态与外观"
        );
        Ok(())
    }
    pub fn replace_skin(&self, rig: &mut Skeleton, d: u32) -> Result<()> {
        self.validate()?;
        rig.validate(d)?;
        let a = Bind::capture(&self.rig);
        let b = Bind::capture(rig);
        ensure!(
            a.len() == b.len()
                && a.iter()
                    .zip(&b)
                    .all(|(x, y)| x.id == y.id && x.parent == y.parent && x.pivot == y.pivot),
            "替换外观要求关节 ID、父级与绑定位置相同"
        );
        let mut next = rig.clone();
        if let Some(p) = &rig.plume {
            next.plume = Some(Box::new(p.transfer(rig, &self.rig, None)?));
        }
        next.points = self.rig.points.clone();
        next.edges = self.rig.edges.clone();
        next.views = self.rig.views;
        next.gap = self.rig.gap;
        next.validate(d)?;
        *rig = next;
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MapAsset {
    pub format: String,
    pub id: String,
    pub label: String,
    pub mapping: Mapping,
}
impl MapAsset {
    fn check(&self) -> Result<()> {
        self.mapping.validate()
    }
}
macro_rules! library {
    ($ty:ident,$format:literal,$suffix:literal) => {
        impl $ty {
            pub fn list(root: &Path) -> Result<Vec<String>> {
                list(root, "content/mcfx-rigs", $suffix)
            }
            fn path(root: &Path, id: &str) -> Result<PathBuf> {
                ensure!(safe_id(id), "资产 ID 无效");
                inside(
                    root,
                    Path::new(&format!("content/mcfx-rigs/{id}{}", $suffix)),
                )
            }
            pub fn validate(&self) -> Result<()> {
                ensure!(
                    self.format == $format
                        && safe_id(&self.id)
                        && !self.label.trim().is_empty()
                        && self.label.chars().count() <= 80,
                    "骨架资产 ID、名称或格式无效"
                );
                self.check()
            }
            pub fn open(root: &Path, id: &str) -> Result<Self> {
                let path = Self::path(root, id)?;
                ensure!(fs::metadata(&path)?.len() <= 2_000_000, "骨架资产过大");
                let a: Self = serde_json::from_slice(&fs::read(path)?)?;
                a.validate()?;
                ensure!(a.id == id, "资产文件名与 ID 不符");
                Ok(a)
            }
            pub fn save_new(&self, root: &Path) -> Result<()> {
                self.validate()?;
                let file = Self::path(root, &self.id)?;
                ensure!(!file.try_exists()?, "已有同名资产，请另存新 ID");
                let bytes = serde_json::to_vec(self)?;
                ensure!(bytes.len() <= 2_000_000, "骨架资产过大");
                put(&file, None, &bytes)
            }
        }
    };
}
library!(RigAsset, "mcfx-rig-v1", ".rig.json");
library!(MapAsset, "mcfx-map-v1", ".map.json");

/// Retain the bind rig so a saved track group can be remapped without the
/// original effect. Never copy action clips or world-space motion into the asset.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MountAsset {
    pub format: String,
    pub id: String,
    pub label: String,
    pub duration: u32,
    pub rig: Skeleton,
}
impl MountAsset {
    pub fn capture(id: &str, label: &str, src: &Skeleton, duration: u32) -> Result<Self> {
        let mut rig = RigAsset::capture(id, label, src).rig;
        rig.plume = src.plume.clone();
        let a = Self {
            format: "mcfx-mount-v1".into(),
            id: id.into(),
            label: label.into(),
            duration,
            rig,
        };
        a.validate()?;
        Ok(a)
    }
    fn check(&self) -> Result<()> {
        ensure!(
            (1..=72000).contains(&self.duration)
                && self
                    .rig
                    .plume
                    .as_ref()
                    .is_some_and(|p| !p.tracks.is_empty()),
            "请先添加随动轨"
        );
        self.rig.validate(self.duration)?;
        self.rig.plume.as_ref().unwrap().capture_patterns()?;
        let mut bind = self.rig.clone();
        bind.plume = None;
        ensure!(
            RigAsset::capture(&self.id, &self.label, &bind).rig == bind,
            "随动预设不保存骨架动作"
        );
        Ok(())
    }
}
library!(MountAsset, "mcfx-mount-v1", ".mount.json");
