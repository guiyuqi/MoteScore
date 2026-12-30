//! Project-level shared stroke finishes. A library file freezes the palette
//! active at publication, so importing never overwrites another work's colours.
use super::{Project, inside, put, safe_id};
use crate::{
    effect::stroke::palette::{Asset, Origin, Pigment, Score},
    pack::hash,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const FORMAT: &str = "mcfx-look-v1";
const MAX: u64 = 384 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryLook {
    format: String,
    pub asset: Asset,
}
#[derive(Debug, Serialize)]
pub struct LookUse {
    pub effect: String,
    pub style: String,
    pub layers: Vec<String>,
    pub outdated: bool,
    pub edited: bool,
}
impl LibraryLook {
    pub fn capture(score: &Score, id: &str) -> Result<Self> {
        let mut asset = score.asset(id).cloned().context("请先选择共享外观")?;
        asset.origin = None;
        for stop in &mut asset.grade.stops {
            stop.color = Pigment::Literal(stop.color.resolve(score).context("共享外观缺少色标")?);
        }
        let file = Self {
            format: FORMAT.into(),
            asset,
        };
        file.validate()?;
        Ok(file)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == FORMAT && self.asset.origin.is_none(),
            "工程外观格式错误或嵌套来源"
        );
        Score {
            assets: vec![self.asset.clone()],
            ..Default::default()
        }
        .validate(72000)
    }
    pub fn bytes(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self)?;
        ensure!(bytes.len() as u64 <= MAX, "工程外观超过 384 KiB");
        Ok(bytes)
    }
    pub fn revision(&self) -> Result<String> {
        Ok(hash(&self.bytes()?))
    }
    pub fn matches(&self, score: &Score, id: &str) -> Result<bool> {
        let mut local = Self::capture(score, id)?;
        local.asset.id.clone_from(&self.asset.id);
        Ok(local.asset == self.asset)
    }
    /// Generate a draft only. The caller previews the full document and uses
    /// normal editor undo / save guards. Never follow sources transitively.
    pub fn import(&self, doc: &Value, id: &str, refresh: bool) -> Result<Value> {
        let mut score = Score::read(doc)?;
        let mut asset = self.asset.clone();
        asset.id = id.into();
        asset.origin = Some(Origin {
            id: self.asset.id.clone(),
            revision: self.revision()?,
        });
        if refresh {
            let dest = score
                .assets
                .iter_mut()
                .find(|a| a.id == id)
                .context("找不到待更新的外观")?;
            ensure!(
                dest.origin.as_ref().is_some_and(|o| o.id == self.asset.id),
                "本地外观来源不同，请作为新外观导入"
            );
            *dest = asset;
        } else {
            ensure!(score.asset(id).is_none(), "作品已有同名外观，请另取 ID");
            score.assets.push(asset);
        }
        let mut next = doc.clone();
        score.write(&mut next)?;
        Ok(next)
    }
}
impl Project {
    fn look_path(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            safe_id(id),
            "外观 ID 请使用小写英文、数字和下划线，避开系统保留名"
        );
        inside(
            &self.root,
            Path::new(&format!("content/mcfx-looks/{id}.look.json")),
        )
    }
    pub fn read_look(&self, id: &str) -> Result<(LibraryLook, Vec<u8>)> {
        let f = fs::File::open(self.look_path(id)?)?;
        ensure!(f.metadata()?.is_file(), "工程外观应是普通文件");
        let mut bytes = Vec::new();
        f.take(MAX + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX, "工程外观超过 384 KiB");
        let a: LibraryLook = serde_json::from_slice(&bytes)?;
        ensure!(a.asset.id == id, "外观文件名与 ID 不符");
        a.validate()?;
        Ok((a, bytes))
    }
    pub fn save_look(&mut self, a: &LibraryLook, previous: Option<&[u8]>) -> Result<Vec<u8>> {
        let bytes = a.bytes()?;
        let p = self.fresh()?.look_path(&a.asset.id)?;
        if let Some(old) = previous {
            ensure!(
                self.read_look(&a.asset.id)?.1 == old,
                "工程外观已被修改，请重新读取并比较"
            );
        } else {
            ensure!(!p.try_exists()?, "工程已有同名外观，请先读取再更新");
        }
        put(&p, previous, &bytes)?;
        *self = self.fresh()?;
        Ok(bytes)
    }
    /// Read only the small JSON snapshots, without compiling a whole gallery.
    pub fn look_users(&self, a: &LibraryLook) -> Result<Vec<LookUse>> {
        let revision = a.revision()?;
        let p = self.fresh()?;
        let mut users = Vec::new();
        for id in &p.effects {
            let file = fs::File::open(p.source(id)?)?;
            ensure!(file.metadata()?.is_file(), "效果文件异常 {id}");
            let mut bytes = Vec::new();
            file.take(4_000_001).read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= 4_000_000, "效果文件 {id} 超过 4 MB");
            if !bytes.windows(11).any(|x| x == b"color_score") {
                continue;
            }
            let doc: Value =
                serde_json::from_slice(&bytes).with_context(|| format!("读取 {id}"))?;
            let score = Score::read(&doc)?;
            for asset in &score.assets {
                let Some(o) = asset.origin.as_ref().filter(|o| o.id == a.asset.id) else {
                    continue;
                };
                let mut copy = LibraryLook::capture(&score, &asset.id)?;
                copy.asset.id.clone_from(&o.id);
                users.push(LookUse {
                    effect: id.clone(),
                    style: asset.id.clone(),
                    layers: score
                        .users(&doc, &asset.id)
                        .into_iter()
                        .map(String::from)
                        .collect(),
                    outdated: o.revision != revision,
                    edited: o.revision != copy.revision()?,
                });
            }
        }
        Ok(users)
    }
}
