//! Shared project.json, isolated content/mcfx sources and one managed function tree.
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
    pub styles: Vec<String>,
    pub items: Vec<String>,
    pub poses: Vec<String>,
    pub legacy: Vec<String>,
    pack: PathBuf,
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
fn list(root: &Path, folder: &str, ext: &str) -> Result<Vec<String>> {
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
fn put(p: &Path, old: Option<&[u8]>, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("mcfx-tmp");
    let mut f = fs::File::create_new(&tmp).with_context(|| format!("busy: {}", p.display()))?;
    let result = (|| -> Result<()> {
        f.write_all(bytes)?;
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
        Ok(Self {
            items: list(&root, "content/items", ".json")?,
            poses: list(&root, "content/poses", ".json")?,
            legacy: list(&root, "content/fx", ".json")?,
            effects: list(&root, "content/mcfx", ".mcfx.json")?,
            scenes: list(&root, "content/mcfx-scenes", ".scene.json")?,
            battles: list(&root, "content/mcfx-battles", ".battle.json")?,
            flights: list(&root, "content/mcfx-flights", ".flight.json")?,
            trials: list(&root, "content/mcfx-trials", ".trial.json")?,
            skills: list(&root, "content/mcfx-skills", ".skill.json")?,
            styles: list(&root, "content/mcfx-styles", ".style.json")?,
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
        let updated = Self::open(&self.root)?;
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
            let input = self.read(id).with_context(|| format!("effect {id}"))?;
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
            let a = pack::scoped(&input, &score, &prefix, &policy)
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
            let a = scene
                .scoped(&lib, &score, &prefix, pool.as_mut())
                .with_context(|| format!("场景 {id}"))?;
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
    pub fn build(&self, check: bool) -> Result<Value> {
        let current = self.fresh()?;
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
