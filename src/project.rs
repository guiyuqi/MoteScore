//! Shared project.json, isolated content/mcfx sources and one managed function tree.
mod event_clips;
mod response_clips;
pub use event_clips::EventClip;
pub use response_clips::ResponseClip;
mod actions;
mod rigs;
pub use patterns::Impact;
pub use rigs::{MapAsset, MountAsset, RigAsset};
mod behaviors;
pub use actions::{ActionClip, PoseAsset};
mod cache;
mod gestures;
mod looks;
pub use looks::{LibraryLook, LookUse};
mod patterns;
mod pens;
use crate::{
    effect::{Effect, valid_id},
    pack::{self, Artifact, GENERATOR, MANIFEST, hash},
    quality::Policy,
    scene::{Library, Scene, Source},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
struct Config {
    id: String,
    label: Option<String>,
    namespace: String,
    datapack: PathBuf,
    minecraft_version: String,
}
#[derive(Clone, Debug)]
pub struct Project {
    pub root: PathBuf,
    pub namespace: String,
    pub label: String,
    pub effects: Vec<String>,
    pub scenes: Vec<String>,
    pub battles: Vec<String>,
    pub flights: Vec<String>,
    pub skills: Vec<String>,
    pub trials: Vec<String>,
    pub behaviors: Vec<String>,
    pub styles: Vec<String>,
    pub pens: Vec<String>,
    pub gestures: Vec<String>,
    pub looks: Vec<String>,
    pub items: Vec<String>,
    pub poses: Vec<String>,
    pub legacy: Vec<String>,
    pack: PathBuf,
    cache: cache::Cache,
    /// An explicit example-project selector. None keeps normal project semantics.
    selector: Option<Vec<u8>>,
    pub preview: Option<String>,
}
pub(crate) fn inside(base: &Path, p: &Path) -> Result<PathBuf> {
    let mut out = base.to_path_buf();
    for part in p.components() {
        ensure!(matches!(part, Component::Normal(_)), "invalid project path");
        out.push(part);
        ensure!(
            !out.is_symlink(),
            "symlink in project path: {}",
            out.display()
        );
    }
    Ok(out)
}
pub(crate) fn list(root: &Path, folder: &str, ext: &str) -> Result<Vec<String>> {
    let dir = inside(root, Path::new(folder))?;
    let mut files = vec![];
    if dir.try_exists()? {
        for f in fs::read_dir(dir)? {
            let f = f?;
            let name = f.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(ext)
                && name != "_build_manifest.json"
            {
                ensure!(f.file_type()?.is_file(), "expected plain file: {name}");
                files.push(id.to_string());
            }
        }
    }
    files.sort();
    Ok(files)
}
pub(crate) fn safe_id(id: &str) -> bool {
    valid_id(id)
        && !matches!(id, "nul" | "con" | "prn" | "aux")
        && !(id.len() == 4
            && (id.starts_with("com") || id.starts_with("lpt"))
            && id.as_bytes()[3].is_ascii_digit())
}
fn read_opt(p: &Path) -> Result<Option<Vec<u8>>> {
    if p.try_exists()? {
        Ok(Some(fs::read(p)?))
    } else {
        Ok(None)
    }
}
// Stage in the destination directory. Never silently overwrite an externally edited source/tag.
pub(crate) fn put(p: &Path, old: Option<&[u8]>, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("mcfx-tmp");
    let mut f = fs::File::create_new(&tmp).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            anyhow::anyhow!("busy: {}。请先另存副本。关闭其他编辑器后，备份并核对临时文件 {}，确认无写入再移走。", p.display(), tmp.display())
        } else {
            anyhow::Error::from(e).context(format!("无法暂存 {}", p.display()))
        }
    })?;
    let result = (|| -> Result<()> {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        ensure!(
            read_opt(p)?.as_deref() == old,
            "changed on disk: {}",
            p.display()
        );
        fs::rename(&tmp, p)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
impl Project {
    pub fn open(path: &Path) -> Result<Self> {
        let root = if path.is_dir() {
            path
        } else {
            ensure!(
                path.file_name().is_some_and(|v| v == "project.json"),
                "请选择 project.json 或其所在目录"
            );
            path.parent().unwrap()
        };
        let root = fs::canonicalize(std::path::absolute(root)?)?;
        let c: Config =
            serde_json::from_slice(&fs::read(inside(&root, Path::new("project.json"))?)?)?;
        ensure!(c.minecraft_version == "1.21.8", "MCFX 仅支持 1.21.8");
        ensure!(
            !c.namespace.is_empty()
                && c.namespace != "minecraft"
                && c.namespace
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
                && !matches!(c.namespace.as_str(), "." | ".."),
            "invalid namespace"
        );
        ensure!(!c.datapack.as_os_str().is_empty(), "missing datapack");
        let pack = inside(&root, &c.datapack)?;
        let meta: Value =
            serde_json::from_slice(&fs::read(inside(&pack, Path::new("pack.mcmeta"))?)?)?;
        ensure!(meta["pack"]["pack_format"] == 81, "pack_format must be 81");
        let selector = read_opt(&inside(&root, Path::new("mcfx-preview.json"))?)?;
        let preview = if let Some(bytes) = &selector {
            let spec: Value = serde_json::from_slice(bytes)?;
            ensure!(
                spec["format"] == "mcfx-preview-v1"
                    && spec
                        .as_object()
                        .is_some_and(|o| o.len() == 2 && o.contains_key("effect"))
                    && (spec["effect"].is_null() || spec["effect"].as_str().is_some_and(safe_id)),
                "无效的示例构建选择 mcfx-preview.json"
            );
            spec["effect"].as_str().map(str::to_owned)
        } else {
            None
        };
        Ok(Self {
            selector,
            preview,
            cache: Default::default(),
            items: list(&root, "content/items", ".json")?,
            poses: list(&root, "content/poses", ".json")?,
            legacy: list(&root, "content/fx", ".json")?,
            effects: list(&root, "content/mcfx", ".mcfx.json")?,
            scenes: list(&root, "content/mcfx-scenes", ".scene.json")?,
            battles: list(&root, "content/mcfx-battles", ".battle.json")?,
            flights: list(&root, "content/mcfx-flights", ".flight.json")?,
            trials: list(&root, "content/mcfx-trials", ".trial.json")?,
            skills: list(&root, "content/mcfx-skills", ".skill.json")?,
            behaviors: list(&root, "content/mcfx-behaviors", ".behavior.json")?,
            styles: list(&root, "content/mcfx-styles", ".style.json")?,
            gestures: list(&root, "content/mcfx-gestures", ".gesture.json")?,
            looks: list(&root, "content/mcfx-looks", ".look.json")?,
            pens: list(&root, "content/mcfx-pens", ".pen.json")?,
            label: c.label.unwrap_or(c.id),
            namespace: c.namespace,
            root,
            pack,
        })
    }
    fn source(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            safe_id(id),
            "效果 ID 请使用 1–48 个小写字母、数字或下划线，避开 Windows 保留名"
        );
        inside(
            &self.root,
            Path::new(&format!("content/mcfx/{id}.mcfx.json")),
        )
    }
    pub fn read(&self, id: &str) -> Result<Vec<u8>> {
        let bytes = self.raw_effect(id)?;
        self.resolve_behaviors(bytes)
    }
    pub fn raw_effect(&self, id: &str) -> Result<Vec<u8>> {
        let path = self.source(id)?;
        ensure!(fs::metadata(&path)?.len() <= 4_000_000, "工程效果超过 4 MB");
        let bytes = fs::read(path)?;
        ensure!(Effect::parse(&bytes)?.id == id, "效果 ID 必须与文件名匹配");
        Ok(bytes)
    }
    /// Read a pose inventoried by the shared project. The pose editor owns this file.
    pub fn read_pose(&self, id: &str) -> Result<Vec<u8>> {
        self.read_asset(id, &self.poses, "poses")
    }
    pub fn read_legacy(&self, id: &str) -> Result<Vec<u8>> {
        self.read_asset(id, &self.legacy, "fx")
    }
    fn read_asset(&self, id: &str, files: &[String], folder: &str) -> Result<Vec<u8>> {
        ensure!(
            files.iter().any(|name| name == id)
                && !id.is_empty()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'),
            "未知工程资源"
        );
        let path = inside(
            &self.root,
            Path::new(&format!("content/{folder}/{id}.json")),
        )?;
        let info = fs::metadata(&path)?;
        ensure!(
            info.is_file() && info.len() <= 4_000_000,
            "工程资源必须是 4 MB 以内的文件"
        );
        Ok(fs::read(path)?)
    }
    pub fn fresh(&self) -> Result<Self> {
        let mut updated = Self::open(&self.root)?;
        updated.cache = self.cache.clone();
        ensure!(
            self.namespace == updated.namespace && self.pack == updated.pack,
            "project.json 已变更，请重新打开"
        );
        Ok(updated)
    }
    pub fn save(&mut self, id: &str, bytes: &[u8], original: Option<&[u8]>) -> Result<()> {
        self.fresh()?;
        let path = self.source(id)?;
        ensure!(
            bytes.len() <= 4_000_000 && Effect::parse(bytes)?.id == id,
            "文件过大或效果 ID 不一致"
        );
        ensure!(
            read_opt(&path)?.as_deref() == original,
            "同名效果已存在或已被外部修改，请重新打开或使用新 ID"
        );
        let resolved = self.resolve_behaviors(bytes.to_vec())?;
        if original.is_some() {
            self.fresh()?.check_pattern_update(id, &resolved)?;
        }
        put(&path, original, bytes)?;
        *self = self.fresh()?;
        Ok(())
    }
    fn policy_path(&self, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "invalid effect id");
        inside(
            &self.root,
            Path::new(&format!("content/mcfx/{id}.budget.json")),
        )
    }
    pub fn read_policy(&self, id: &str) -> Result<Option<Vec<u8>>> {
        let path = self.policy_path(id)?;
        if !path.try_exists()? {
            return Ok(None);
        }
        ensure!(fs::metadata(&path)?.len() <= 65536, "预算文件超过 64 KB");
        let bytes = fs::read(path)?;
        Policy::parse(&bytes)?;
        Ok(Some(bytes))
    }
    /// Check both revisions before committing either file. Roll back the
    /// sidecar on a source conflict without overwriting new external changes.
    pub fn save_with_policy(
        &mut self,
        id: &str,
        bytes: &[u8],
        original: Option<&[u8]>,
        p: &Policy,
        original_policy: Option<&[u8]>,
    ) -> Result<Option<Vec<u8>>> {
        self.fresh()?;
        p.validate()?;
        let path = self.policy_path(id)?;
        ensure!(
            self.read_policy(id)?.as_deref() == original_policy,
            "预算已被外部修改，请重新打开或更换效果 ID"
        );
        if original_policy.is_none() && p == &Policy::default() {
            self.save(id, bytes, original)?;
            return Ok(None);
        }
        ensure!(
            read_opt(&self.source(id)?)?.as_deref() == original,
            "同名效果已存在或已被外部修改，请重新打开或使用新 ID"
        );
        let config = serde_json::to_vec_pretty(p)?;
        put(&path, original_policy, &config)?;
        if let Err(err) = self.save(id, bytes, original) {
            if let Some(old) = original_policy {
                put(&path, Some(&config), old)?;
            } else if read_opt(&path)?.as_deref() == Some(&config) {
                fs::remove_file(&path)?;
            }
            return Err(err);
        }
        Ok(Some(config))
    }
    pub fn scene_source(&self, id: &str) -> Result<Source> {
        let p = self
            .read_policy(id)?
            .as_deref()
            .map(Policy::parse)
            .transpose()?
            .unwrap_or_default();
        Source::new(id, self.read(id)?, p)
    }
    pub fn scene_library(&self, doc: &Scene) -> Result<Library> {
        doc.load(|id| self.scene_source(id))
    }
    fn scene_path(&self, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "场景 ID 无效");
        inside(
            &self.root,
            Path::new(&format!("content/mcfx-scenes/{id}.scene.json")),
        )
    }
    pub fn read_flight(&self, id: &str) -> Result<crate::flight::Flight> {
        ensure!(
            safe_id(id) && self.flights.iter().any(|p| p == id),
            "无效飞行作品 ID"
        );
        let path = inside(
            &self.root,
            Path::new(&format!("content/mcfx-flights/{id}.flight.json")),
        )?;
        ensure!(fs::metadata(&path)?.len() <= 2 << 20, "飞行作品过大");
        let doc = crate::flight::Flight::parse(&fs::read(path)?)?;
        ensure!(doc.id == id, "飞行作品 ID 与文件名不同");
        Ok(doc)
    }
    fn style_path(&self, id: &str) -> Result<PathBuf> {
        ensure!(safe_id(id), "无效的样式 ID");
        inside(
            &self.root,
            Path::new(&format!("content/mcfx-styles/{id}.style.json")),
        )
    }
    pub fn style_bytes(&self, id: &str) -> Result<Vec<u8>> {
        let p = self.style_path(id)?;
        ensure!(fs::metadata(&p)?.len() <= 65536, "样式文件过大");
        let b = fs::read(p)?;
        ensure!(
            crate::style::Style::parse(&b)?.id == id,
            "样式与文件名不一致"
        );
        Ok(b)
    }
    pub fn read_style(&self, id: &str) -> Result<crate::style::Style> {
        crate::style::Style::parse(&self.style_bytes(id)?)
    }
    pub fn save_style(&mut self, s: &crate::style::Style, old: Option<&[u8]>) -> Result<Vec<u8>> {
        s.validate()?;
        let path = self.fresh()?.style_path(&s.id)?;
        let bytes = serde_json::to_vec_pretty(s)?;
        put(&path, old, &bytes)?;
        *self = self.fresh()?;
        Ok(bytes)
    }
    pub fn read_skill(&self, id: &str) -> Result<Vec<u8>> {
        ensure!(
            safe_id(id) && self.skills.iter().any(|x| x == id),
            "技能 ID 不存在"
        );
        let path = inside(
            &self.root,
            Path::new(&format!("content/mcfx-skills/{id}.skill.json")),
        )?;
        ensure!(fs::metadata(&path)?.len() <= 4 << 20, "技能文档过大");
        let bytes = fs::read(path)?;
        ensure!(
            crate::skill::Skill::parse(&bytes)?.id == id,
            "技能 ID 和文件名不同"
        );
        Ok(bytes)
    }
    pub fn save_skill(&mut self, doc: &crate::skill::Skill, old: Option<&[u8]>) -> Result<Vec<u8>> {
        let fresh = self.fresh()?;
        doc.resolve(Some(&fresh))?;
        let path = inside(
            &fresh.root,
            Path::new(&format!("content/mcfx-skills/{}.skill.json", doc.id)),
        )?;
        let bytes = serde_json::to_vec_pretty(doc)?;
        crate::skill::Skill::parse(&bytes)?;
        put(&path, old, &bytes)?;
        *self = self.fresh()?;
        Ok(bytes)
    }
    pub fn read_trial(&self, id: &str) -> Result<Vec<u8>> {
        ensure!(
            safe_id(id) && self.trials.iter().any(|x| x == id),
            "技能组 ID 不存在"
        );
        let path = inside(
            &self.root,
            Path::new(&format!("content/mcfx-trials/{id}.trial.json")),
        )?;
        ensure!(fs::metadata(&path)?.len() <= 32 << 20, "技能组文档过大");
        let bytes = fs::read(path)?;
        ensure!(
            crate::trial::Trial::parse(&bytes)?.id == id,
            "技能组 ID 和文件名不同"
        );
        Ok(bytes)
    }
    pub fn save_trial(&mut self, doc: &crate::trial::Trial, old: Option<&[u8]>) -> Result<Vec<u8>> {
        let fresh = self.fresh()?;
        doc.resolve(Some(&fresh))?;
        let path = inside(
            &fresh.root,
            Path::new(&format!("content/mcfx-trials/{}.trial.json", doc.id)),
        )?;
        let bytes = serde_json::to_vec_pretty(doc)?;
        crate::trial::Trial::parse(&bytes)?;
        put(&path, old, &bytes)?;
        *self = self.fresh()?;
        Ok(bytes)
    }
    pub fn trigger_item(&self, id: &str) -> Result<String> {
        ensure!(
            safe_id(id) && self.items.iter().any(|k| k == id),
            "找不到工程物品 {id}"
        );
        let path = inside(&self.root, Path::new(&format!("content/items/{id}.json")))?;
        ensure!(fs::metadata(&path)?.len() <= 1048576, "物品文档过大");
        let d: Value = serde_json::from_slice(&fs::read(path)?)?;
        Self::item_predicate(id, &d)
    }
    pub(crate) fn item_predicate(id: &str, d: &Value) -> Result<String> {
        let base = d["base_item"].as_str().unwrap_or_default();
        ensure!(
            d["id"] == id
                && matches!(
                    base,
                    "minecraft:carrot_on_a_stick" | "minecraft:warped_fungus_on_a_stick"
                ),
            "{id} 需使用萝卜钓竿或诡异菌钓竿"
        );
        let cd = d["custom_data"]
            .as_object()
            .filter(|m| !m.is_empty())
            .context("绑定物品需要唯一的 custom_data")?;
        let tag = serde_json::to_string(cd)?;
        ensure!(
            tag.len() <= 1024
                && !tag.contains(['\\', '\n'])
                && tag
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_:.{},-[]\" ".contains(c)),
            "物品标记需使用简单键值"
        );
        Ok(format!("{base}[minecraft:custom_data~{tag}]"))
    }
    pub fn read_battle(&self, id: &str) -> Result<crate::battle::Battle> {
        ensure!(
            safe_id(id) && self.battles.iter().any(|p| p == id),
            "无效战斗 ID"
        );
        let path = inside(
            &self.root,
            Path::new(&format!("content/mcfx-battles/{id}.battle.json")),
        )?;
        ensure!(fs::metadata(&path)?.len() <= 131072, "战斗文档过大");
        let b = crate::battle::Battle::parse(&fs::read(path)?)?;
        ensure!(b.id == id, "战斗 ID 与文件名不同");
        Ok(b)
    }
    pub fn read_scene(&self, id: &str) -> Result<Vec<u8>> {
        let path = self.scene_path(id)?;
        ensure!(fs::metadata(&path)?.len() <= 262144, "场景文件超过 256 KiB");
        let bytes = fs::read(path)?;
        ensure!(Scene::parse(&bytes)?.id == id, "场景 ID 必须与文件名匹配");
        Ok(bytes)
    }
    pub fn save_scene(&mut self, scene: &Scene, old: Option<&[u8]>) -> Result<Vec<u8>> {
        self.fresh()?;
        self.scene_library(scene)?;
        let path = self.scene_path(&scene.id)?;
        let bytes = scene.document_bytes()?;
        Scene::parse(&bytes)?;
        ensure!(
            read_opt(&path)?.as_deref() == old,
            "场景已存在或被外部修改，请重新打开或更换 ID"
        );
        put(&path, old, &bytes)?;
        *self = self.fresh()?;
        Ok(bytes)
    }
    /// None builds all editor entry points. A selection compiles just its
    /// reachable scene frames without exposing the referenced effects as roots.
    pub(crate) fn functions(&self, selection: Option<&[String]>) -> Result<Artifact> {
        let ns = &self.namespace;
        let standalone: &[String] = if selection.is_none() {
            &self.effects
        } else {
            &[]
        };
        let chosen = selection.unwrap_or(&self.scenes);
        let mut sources = Library::new();
        let mut files = BTreeMap::new();
        let mut ids = BTreeSet::new();
        let mut effects = BTreeMap::new();
        let mut load = String::new();
        let mut tick = String::new();
        for id in standalone {
            let path = self.source(id)?;
            ensure!(fs::metadata(&path)?.len() <= 4_000_000, "工程效果超过 4 MB");
            let input = self.resolve_behaviors(fs::read(path)?)?;
            let score = format!("m{}", &hash(format!("{ns}:{id}").as_bytes())[..8]);
            ensure!(ids.insert(score.clone()), "scoreboard collision");
            let prefix = format!("{ns}:mcfx/{id}/");
            let bytes = self
                .read_policy(id)
                .with_context(|| format!("budget {id}"))?;
            let policy = bytes
                .as_deref()
                .map(Policy::parse)
                .transpose()?
                .unwrap_or_default();
            let key = hash(&serde_json::to_vec(&(
                "effect",
                env!("CARGO_PKG_VERSION"),
                &prefix,
                hash(&input),
                &policy,
            ))?);
            let (a, _) = self
                .cache
                .bake(key, || {
                    let a = pack::scoped(&input, &score, &prefix, &policy)?;
                    let manifest: Value = serde_json::from_str(&a.files[MANIFEST])?;
                    ensure!(manifest["id"] == *id, "效果 ID 必须与文件名匹配");
                    Ok((a, BTreeMap::new()))
                })
                .with_context(|| format!("effect {id}"))?;
            let base = format!("data/{score}/function/");
            for (p, body) in a.files {
                if let Some(path) = p.strip_prefix(&base) {
                    files.insert(format!("{id}/{path}"), body);
                }
            }
            effects.insert(
                id,
                json!({"source_sha256":hash(&input),"scoreboard":score,"stats":a.stats}),
            );
            load.push_str(&format!("function {prefix}load\n"));
            tick.push_str(&format!("function {prefix}dispatch\n"));
        }
        let mut scenes = BTreeMap::new();
        let mut pool = (chosen.len() > 1).then(|| pack::FramePool::new(ns));
        if let Some(p) = &pool {
            ensure!(ids.insert(p.score.clone()), "scoreboard collision");
            load.push_str(&format!("scoreboard objectives add {}.t dummy\n", p.score));
        }
        for id in chosen {
            let input = self.read_scene(id).with_context(|| format!("场景 {id}"))?;
            let mut scene = Scene::parse(&input)?;
            if selection.is_some() {
                scene.clips.retain(|c| c.enabled);
                ensure!(!scene.clips.is_empty(), "场景 {id} 没有启用片段");
            }
            let lib = scene
                .load_cached(&mut sources, |key| self.scene_source(key))
                .with_context(|| format!("场景 {id} 的引用无效"))?;
            let score = format!("m{}", &hash(format!("{ns}:scenes/{id}").as_bytes())[..8]);
            ensure!(ids.insert(score.clone()), "scoreboard collision");
            let prefix = format!("{ns}:mcfx/scenes/{id}/");
            let key = hash(&serde_json::to_vec(&(
                "scene",
                env!("CARGO_PKG_VERSION"),
                &prefix,
                pool.is_some(),
                &scene,
                scene.dependencies(&lib),
            ))?);
            let (a, shared) = self
                .cache
                .bake(key, || {
                    // A hit must restore this scene's shared frames even when an earlier
                    // scene that used to intern the same frames has just been removed.
                    let mut own = pool.as_ref().map(|_| pack::FramePool::new(ns));
                    let a = scene.scoped(&lib, &score, &prefix, own.as_mut())?;
                    Ok((a, own.map(|p| p.files).unwrap_or_default()))
                })
                .with_context(|| format!("场景 {id}"))?;
            if let Some(pool) = &mut pool {
                pool.files.extend(shared);
            }
            let base = format!("data/{score}/function/");
            for (p, body) in a.files {
                if let Some(path) = p.strip_prefix(&base) {
                    ensure!(
                        files.insert(format!("scenes/{id}/{path}"), body).is_none(),
                        "场景函数路径冲突"
                    );
                }
            }
            scenes.insert(
                id,
                json!({"source_sha256":hash(&input),"scoreboard":score,"stats":a.stats}),
            );
            load.push_str(&format!("function {prefix}load\n"));
            tick.push_str(&format!("function {prefix}dispatch\n"));
        }
        if let Some(p) = pool {
            for (path, body) in p.files {
                ensure!(files.insert(path, body).is_none(), "场景帧路径冲突");
            }
        }
        for (key, body) in [("load", load), ("tick", tick)] {
            files.insert(
                format!("{key}.mcfunction"),
                format!("# MCFX project\n{body}"),
            );
        }
        let outputs: BTreeMap<_, _> = files.iter().map(|(p, b)| (p, hash(b.as_bytes()))).collect();
        let manifest = json!({"generator":GENERATOR,"namespace":ns,"minecraft_version":"1.21.8",
            "compiler_version":env!("CARGO_PKG_VERSION"),"effects":effects,"scenes":scenes,"outputs":outputs});
        files.insert(MANIFEST.to_string(), format!("{manifest:#}\n"));
        Ok(Artifact {
            files,
            stats: if scenes.is_empty() {
                json!(effects)
            } else {
                json!({"effects":effects,"scenes":scenes})
            },
        })
    }
    pub fn on_demand(&self) -> bool {
        self.selector.is_some()
    }
    /// Hits, misses and compressed bytes retained by this open project.
    pub fn cache_stats(&self) -> (usize, usize, usize) {
        self.cache.stats()
    }
    pub fn build(&self, check: bool) -> Result<Value> {
        let current = self.fresh()?;
        let preview = current.preview.clone();
        current.build_set(preview.as_deref(), check)
    }
    /// Only projects with an explicit preview selector may replace the managed
    /// tree with a single effect. Keep the author's full source inventory intact.
    pub fn build_example(&self, id: Option<&str>) -> Result<Value> {
        let current = self.fresh()?;
        ensure!(
            self.on_demand() && self.selector == current.selector,
            "仅按需工程支持切换，选择变化后请先刷新"
        );
        let path = inside(&current.root, Path::new("mcfx-preview.json"))?;
        let old = current.selector.clone();
        let changed = current.preview.as_deref() != id;
        let result = current.build_set(id, false)?;
        if changed {
            let next = serde_json::to_vec_pretty(&json!({"format":"mcfx-preview-v1","effect":id}))?;
            put(&path, old.as_deref(), &next)?;
        }
        Ok(result)
    }
    fn build_set(mut self, id: Option<&str>, check: bool) -> Result<Value> {
        if let Some(id) = id {
            ensure!(
                safe_id(id) && self.effects.iter().any(|s| s == id),
                "请先保存效果 {id} 或选择已有示例"
            );
            self.effects = vec![id.to_owned()];
            self.scenes.clear();
        }
        let current = &self;
        let ns = &self.namespace;
        let dir = inside(&self.pack, Path::new(&format!("data/{ns}/function/mcfx")))?;
        ensure!(
            !current.effects.is_empty()
                || !current.scenes.is_empty()
                || (self.root.join("content/mcfx").is_dir() && dir.join(MANIFEST).is_file()),
            "没有可构建的粒子效果"
        );
        let a = current.functions(None)?;
        let mut tags = vec![];
        for key in ["load", "tick"] {
            let path = inside(
                &self.pack,
                Path::new(&format!("data/minecraft/tags/function/{key}.json")),
            )?;
            let old = read_opt(&path)?;
            let mut doc: Value = match &old {
                Some(v) => serde_json::from_slice(v)?,
                None => json!({"values":[]}),
            };
            let values = doc["values"]
                .as_array_mut()
                .context("invalid load/tick tag")?;
            let hook = format!("{ns}:mcfx/{key}");
            let matches = values
                .iter()
                .filter(|v| **v == hook || v["id"] == hook)
                .count();
            ensure!(matches <= 1, "duplicate hook {hook}");
            if matches == 0 {
                ensure!(!check, "missing hook {hook}");
                values.push(json!(hook));
                tags.push((path, old, format!("{doc:#}\n")));
            }
        }
        a.write(&dir, check)?;
        for (p, old, new) in tags {
            put(&p, old.as_deref(), new.as_bytes())?;
        }
        Ok(a.stats)
    }
}
