//! Standalone scene bundles. Planning never writes to the author's pack.
//! Reference measurements and limits are documented in docs/PUBLISH.md.
use crate::{
    pack::{Artifact, GENERATOR, MANIFEST, hash},
    project::{Project, inside, safe_id},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use zip::write::SimpleFileOptions;

pub const DEFAULT_HEAP: u32 = 1500;
pub const MAX_SCENES: usize = 64;

pub struct Publication {
    pub report: Value,
    artifact: Artifact,
}

impl Artifact {
    /// Count the functions the game must parse, once per distinct file. This
    /// includes dispatch and distance variants, unlike playback peak metrics.
    pub fn load_cost(&self, heap_mib: u32) -> Result<Value> {
        ensure!(
            (256..=131072).contains(&heap_mib),
            "参考堆须在 256 至 131072 MiB 之间"
        );
        let (mut functions, mut commands, mut particles, mut bytes, mut largest) =
            (0u64, 0u64, 0u64, 0u64, 0u64);
        for (path, body) in &self.files {
            if !path.ends_with(".mcfunction") {
                continue;
            }
            functions += 1;
            bytes += body.len() as u64;
            let mut n = 0;
            for line in body.lines().map(str::trim_start) {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                n += 1;
                particles += u64::from(line.starts_with("particle "));
            }
            largest = largest.max(n);
            commands += n;
        }
        // Java 21, vanilla 1.21.8, empty flat world, no players, after GC.
        // A rough interpolation, never a promised minimum heap or server TPS.
        let additional = commands.div_ceil(750);
        let estimated = 122 + additional;
        let target = u64::from(heap_mib);
        let risk = if estimated >= target {
            "over"
        } else if estimated * 4 > target * 3 {
            "tight"
        } else {
            "within"
        };
        Ok(
            json!({"functions":functions,"commands":commands,"particle_commands":particles,
            "function_bytes":bytes,"largest_function":largest,"heap_mib":heap_mib,
            "estimated_heap_mib":estimated,"additional_heap_mib":additional,"risk":risk,
            "reserve_percent":25,"extrapolated":commands>1_194_135,"model":"vanilla-1.21.8-java21-flat-v1"}),
        )
    }
}

impl Project {
    pub fn publication(
        &self,
        scenes: &[String],
        heap_mib: u32,
        compare: bool,
    ) -> Result<Publication> {
        ensure!(
            !scenes.is_empty() && scenes.len() <= MAX_SCENES,
            "请选择 1 至 {MAX_SCENES} 个场景"
        );
        ensure!(
            (256..=131072).contains(&heap_mib),
            "参考堆须在 256 至 131072 MiB 之间"
        );
        let p = self.fresh()?;
        let ns = &p.namespace;
        let mut selected = scenes.to_vec();
        selected.sort();
        for id in &selected {
            ensure!(safe_id(id) && p.scenes.contains(id), "未知场景 {id}");
        }
        ensure!(
            !selected.windows(2).any(|ab| ab[0] == ab[1]),
            "场景选择重复"
        );
        let mut a = p.functions(Some(&selected))?;
        let cost = a.load_cost(heap_mib)?;
        let mut patterns: BTreeMap<String, Value> = BTreeMap::new();
        let mut usage = BTreeMap::<String, Vec<String>>::new();
        let mut entries = Vec::new();
        let mut raw = 0;
        for id in &selected {
            let scene = &a.stats["scenes"][id];
            let stats = &scene["stats"];
            let deps = stats["dependencies"].as_object().context("缺少依赖清单")?;
            for (key, dep) in deps {
                patterns.insert(key.to_owned(), dep.clone());
                usage.entry(key.clone()).or_default().push(id.clone());
            }
            raw += stats["stored_particle_commands"]
                .as_u64()
                .context("缺少场景统计")?;
            entries.push(json!({"id":id,"scoreboard":scene["scoreboard"],"source_sha256":scene["source_sha256"],
                "spawn":format!("/function {ns}:mcfx/scenes/{id}/spawn"),
                "patterns":deps.keys().collect::<Vec<_>>(),
                "particle_commands":stats["stored_particle_commands"],"peak_per_tick":stats["peak_sites"]}));
        }
        let omitted_scenes: Vec<_> = p
            .scenes
            .iter()
            .filter(|id| !selected.contains(id))
            .collect();
        let omitted_patterns: Vec<_> = p
            .effects
            .iter()
            .filter(|id| !patterns.contains_key(*id))
            .collect();
        // Only reachable content goes in the manifest. Other project names and
        // the optional comparison are private to the editor.
        let mut files = BTreeMap::new();
        for (k, v) in std::mem::take(&mut a.files) {
            if k != MANIFEST {
                files.insert(format!("data/{ns}/function/mcfx/{k}"), v);
            }
        }
        for key in ["load", "tick"] {
            files.insert(
                format!("data/minecraft/tags/function/{key}.json"),
                format!("{}\n", json!({"values":[format!("{ns}:mcfx/{key}")]})),
            );
        }
        files.insert(
            "pack.mcmeta".into(),
            format!(
                "{}\n",
                json!({"pack":{
            "pack_format":81,"description":format!("MoteScore / {ns} / {} scenes",selected.len())}})
            ),
        );
        let outputs: BTreeMap<_, _> = files.iter().map(|(k, v)| (k, hash(v.as_bytes()))).collect();
        let mut manifest = json!({"generator":GENERATOR,"backend":"scene-bundle","compiler_version":env!("CARGO_PKG_VERSION"),
            "minecraft_version":"1.21.8","pack_format":81,"namespace":ns,"scenes":entries,"dependencies":patterns,"outputs":outputs});
        let revision = hash(&serde_json::to_vec(&manifest)?);
        manifest["revision"] = json!(revision);
        files.insert(MANIFEST.into(), format!("{manifest:#}\n"));
        a.files = files;
        let saved = raw.saturating_sub(cost["particle_commands"].as_u64().unwrap());
        let mut report = json!({"namespace":ns,"scenes":entries,"patterns":usage,"revision":revision,
            "dependencies":patterns,"omitted_scenes":omitted_scenes,"omitted_patterns":omitted_patterns,
            "files":a.files.len(),"uncompressed_bytes":a.files.values().map(|b|b.len() as u64).sum::<u64>(),
            "shared_particle_commands":saved,"load":cost});
        if compare {
            // An invalid unused draft must never block a valid selection.
            match p.functions(None).and_then(|all| all.load_cost(heap_mib)) {
                Ok(full) => report["full_load"] = full,
                Err(e) => report["comparison_error"] = json!(format!("{e:#}")),
            }
        }
        Ok(Publication {
            report,
            artifact: a,
        })
    }
    /// Default target for the editor and MCP. Never accept an agent-supplied path.
    pub fn publication_path(&self, plan: &Publication) -> Result<PathBuf> {
        let file = plan.filename();
        ensure!(plan.report["namespace"] == self.namespace, "发布工程不一致");
        inside(&self.root, &Path::new("dist/mcfx").join(file))
    }
}

impl Publication {
    pub fn filename(&self) -> String {
        let entries = self.report["scenes"].as_array().unwrap();
        let id = if entries.len() == 1 {
            entries[0]["id"].as_str().unwrap().to_string()
        } else {
            format!("{}-scenes", entries.len())
        };
        format!(
            "{}-{id}-{}-1.21.8.zip",
            self.report["namespace"].as_str().unwrap(),
            &self.revision()[..12]
        )
    }
    pub fn revision(&self) -> &str {
        self.report["revision"].as_str().unwrap()
    }
    pub fn ensure_revision(&self, revision: &str) -> Result<()> {
        ensure!(self.revision() == revision, "发布内容已变化，请重新预检");
        Ok(())
    }
    pub fn write(&self, out: &Path, check: bool) -> Result<()> {
        if out
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
        {
            return self.artifact.write_zip(out, check);
        }
        if !check && out.join(MANIFEST).is_file() {
            let prev: Value = serde_json::from_slice(&fs::read(out.join(MANIFEST))?)?;
            ensure!(
                prev["backend"] == "scene-bundle",
                "目标目录已有其他类型的数据包"
            );
        }
        self.artifact.write(out, check)?;
        if !check {
            self.artifact.write(out, true)?;
        }
        Ok(())
    }
}
impl Artifact {
    fn verify_zip(&self, path: &Path) -> Result<()> {
        let mut archive = zip::ZipArchive::new(fs::File::open(path)?)?;
        ensure!(archive.len() == self.files.len(), "ZIP 文件数量不一致");
        let mut found = BTreeSet::new();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let name = file.name().to_owned();
            let expected = self.files.get(&name).context("ZIP 中有未知文件")?;
            ensure!(
                found.insert(name.clone()) && file.size() == expected.len() as u64,
                "ZIP 条目不符 {name}"
            );
            let mut bytes = Vec::new();
            use std::io::Read;
            file.by_ref()
                .take(expected.len() as u64 + 1)
                .read_to_end(&mut bytes)?;
            ensure!(bytes == expected.as_bytes(), "ZIP 内容不一致 {name}");
        }
        Ok(())
    }
    fn zip_to<W: Write + std::io::Seek>(&self, out: W) -> Result<W> {
        let mut z = zip::ZipWriter::new(out);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (path, body) in &self.files {
            z.start_file(path, options)?;
            z.write_all(body.as_bytes())?;
        }
        Ok(z.finish()?)
    }
    pub fn zip_sha256(&self) -> Result<String> {
        Ok(hash(
            &self.zip_to(std::io::Cursor::new(Vec::new()))?.into_inner(),
        ))
    }
    pub fn write_zip(&self, out: &Path, check: bool) -> Result<()> {
        ensure!(!out.is_symlink(), "不支持链接目标");
        if check || out.try_exists()? {
            ensure!(out.is_file(), "找不到 ZIP 文件");
            return self
                .verify_zip(out)
                .context("ZIP 与预检内容不一致，请使用新文件名");
        }
        let parent = out.parent().context("无效输出路径")?;
        fs::create_dir_all(parent)?;
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let tmp = parent.join(format!(
            ".mcfx-zip-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let result = (|| -> Result<()> {
            self.zip_to(f)?.sync_all()?;
            self.verify_zip(&tmp)?;
            // Atomically expose only verified files, never clobber another writer.
            fs::hard_link(&tmp, out).context("无法创建 ZIP，请选择可写的本地目录或新文件名")?;
            Ok(())
        })();
        let _ = fs::remove_file(&tmp);
        result
    }
}

#[test]
fn cost_skips_comments_and_flags_heap_pressure() -> Result<()> {
    let mut compiled = Artifact {
        files: BTreeMap::new(),
        stats: Value::Null,
    };
    compiled.files.insert(
        "dummy.mcfunction".into(),
        format!("# ignored\n  \n{}", "say test\n".repeat(750 * 70)),
    );
    let small = compiled.load_cost(256)?;
    assert_eq!(small["risk"], "within");
    assert_eq!(small["largest_function"], 750 * 70);
    compiled
        .files
        .insert("more.mcfunction".into(), "say test\n".into());
    assert_eq!(compiled.load_cost(256)?["risk"], "tight");
    compiled
        .files
        .insert("big.mcfunction".into(), "say test\n".repeat(750 * 64));
    assert_eq!(compiled.load_cost(256)?["risk"], "over");
    assert_eq!(compiled.load_cost(1024)?["risk"], "within");
    Ok(())
}
