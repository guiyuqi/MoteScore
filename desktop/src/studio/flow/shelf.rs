//! The shelf lists local snapshots by filename. Load the full Pattern and
//! its budget once, when the author actually picks it up.
use super::*;
#[derive(Clone)]
pub(super) struct CopyEntry {
    pub id: String,
    pub label: String,
    path: PathBuf,
}
pub(super) fn scan(root: &Path) -> Vec<CopyEntry> {
    let mut result = vec![];
    // A saved starter contains a normal Pattern. Keep different snapshots
    // distinct even when they were made from the same recipe.
    if let Ok(dirs) = fs::read_dir(root.join("battles")) {
        for dir in dirs
            .flatten()
            .filter(|d| d.file_type().is_ok_and(|v| v.is_dir()))
        {
            let name = dir.file_name();
            let Some((base, n)) = name.to_str().and_then(|s| s.rsplit_once('-')) else {
                continue;
            };
            let id = base.strip_suffix("_test").unwrap_or(base);
            if !mcfx::practice::IDS.contains(&id)
                || !(3..=4).contains(&n.len())
                || !n.bytes().all(|c| c.is_ascii_digit())
            {
                continue;
            }
            let path = dir.path().join(format!("{id}.mcfx.json"));
            if path.is_file()
                && !path.is_symlink()
                && dir.path().join(format!("{id}.practice.json")).is_file()
            {
                result.push(CopyEntry {
                    id: format!("practice_{base}_{n}"),
                    label: format!("{id}   ·   {base}-{n}"),
                    path,
                });
            }
        }
    }
    let Ok(entries) = fs::read_dir(root.join("projects")) else {
        result.sort_by_key(|e| std::cmp::Reverse(e.label.clone()));
        return result;
    };
    for file in entries.flatten() {
        let path = file.path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|name| name.strip_suffix(".mcfx.json"))
        else {
            continue;
        };
        let Some((id, n)) = name.rsplit_once('-') else {
            continue;
        };
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            || !(3..=4).contains(&n.len())
            || !n.bytes().all(|b| b.is_ascii_digit())
            || !file.file_type().is_ok_and(|t| t.is_file())
        {
            continue;
        }
        let alias = format!(
            "{}_v{}_{}",
            &id[..id.len().min(32)],
            n,
            &pack::hash(name.as_bytes())[..7]
        );
        result.push(CopyEntry {
            id: alias,
            label: format!("{id}   ·   {n}"),
            path,
        });
    }
    result.sort_by_key(|e| std::cmp::Reverse(e.label.clone()));
    result
}
impl CopyEntry {
    fn load(&self) -> Result<Source> {
        let path = &self.path;
        ensure!(
            !path.is_symlink()
                && !sidecar(path).is_symlink()
                && fs::metadata(path)?.len() <= MAX_DOCUMENT as u64,
            "副本路径或大小不合规"
        );
        let bytes = fs::read(path)?;
        let mut raw: Value = serde_json::from_slice(&bytes)?;
        let id = raw["id"].as_str().context("副本缺少 ID")?;
        ensure!(
            self.label.split_whitespace().next() == Some(id),
            "副本名称与内容不匹配"
        );
        raw["id"] = json!(self.id);
        let label = raw["label"].as_str().unwrap_or(&self.label);
        raw["label"] = json!(format!(
            "{} · {}",
            label.chars().take(112).collect::<String>(),
            self.label.split_whitespace().last().unwrap()
        ));
        Source::new(&self.id, serde_json::to_vec(&raw)?, Policy::beside(path)?)
    }
}
impl Flow {
    pub(super) fn load_pattern(&mut self, id: &str) -> Result<()> {
        if !self.lib.contains_key(id) {
            let source = if let Some(p) = &self.project {
                p.scene_source(id)?
            } else if let Some(copy) = self.copies.iter().find(|entry| entry.id == id) {
                copy.load()?
            } else {
                builtin(id)?
            };
            self.lib.insert(id.into(), Arc::new(source));
        }
        Ok(())
    }
    pub(super) fn insert_pattern(
        &mut self,
        id: &str,
        at: u32,
        target: Option<usize>,
    ) -> Result<()> {
        ensure!(self.doc.clips.len() < MAX_CLIPS, "最多 64 个片段");
        self.load_pattern(id)?;
        let src = self.lib[id].clone();
        let mut c = Clip::new(id, src.duration());
        c.label = src.label.clone();
        c.start = at;
        ensure!(c.end() <= MAX_TIME, "片段超出 72000 t，换一个更早的落点");
        if let Some(i) = target {
            ensure!(i < self.doc.clips.len(), "目标轨道已变化");
            c.lane = self.lane_for(i)?;
        }
        let mut doc = self.doc.clone();
        if let Some(i) = target {
            doc.clips[i].lane = c.lane;
        }
        doc.duration_ticks = doc.duration_ticks.max(c.end());
        doc.clips.push(c);
        doc.validate(&self.lib)?;
        if let Some(i) = target {
            self.listen.promote(i, doc.clips[i].lane);
        }
        self.clear_batch();
        self.doc = doc;
        self.selected = self.doc.clips.len() - 1;
        self.lab.cue = None;
        self.lab.reveal_selection = true;
        self.note = format!(
            "已在 {at} t {}「{}」。Ctrl+D 接续，Ctrl+B 切分，Delete 移除。",
            if target.is_some() {
                "插入"
            } else {
                "新建轨道并添加"
            },
            src.label
        );
        Ok(())
    }
}
