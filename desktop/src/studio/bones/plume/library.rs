//! Mounts use the same suspended editor, optimistic save and Pattern reference
//! resolution as the event editor. Standalone files retain editable sources.
use super::*;
use crate::studio::{SourceSlot, source_bytes};
use anyhow::ensure;
use mcfx::project::MountAsset;

#[derive(Default)]
pub(super) struct Shelf {
    id: String,
    list: Vec<String>,
    replace: bool,
}
impl Studio {
    pub(in crate::studio) fn take_mount_request(&mut self) -> Option<usize> {
        self.rig.glow.open.take()
    }
    pub(in crate::studio) fn enter_mount(&mut self, i: usize) -> Result<()> {
        let layer = &self.doc["emitters"][self.selected];
        let t = self
            .effect
            .accents(layer["id"].as_str().unwrap(), self.tick)
            .and_then(|r| {
                self.rig
                    .glow
                    .members
                    .member(r, i)
                    .map(|m| m.pose)
                    .or_else(|| r.signals.get(i)?.pose)
            })
            .map_or(0, |p| p.source_tick);
        self.enter_instance_pattern(SourceSlot::Mount(i), t)
    }
    pub(in crate::studio) fn enter_particle_pattern(
        &mut self,
        emitter: usize,
        binding: usize,
        tick: u32,
    ) -> Result<()> {
        self.enter_instance_pattern(SourceSlot::Event { emitter, binding }, tick)
    }
    fn enter_instance_pattern(&mut self, i: SourceSlot, t: u32) -> Result<()> {
        ensure!(
            self.parent.is_none() && self.exporting.is_none() && self.can_render(),
            "请先完成当前编辑"
        );
        let pattern = self
            .doc
            .pointer(&i.path(self.selected))
            .context("请选择已添加的图案")?;
        let source = &pattern["source"];
        let id = source["id"].as_str().context("请选择已挂载的图案")?;
        let mut child = Self::fresh()?;
        child.root = self.root.clone();
        child.invert_x = self.invert_x;
        child.load_configured(&source_bytes(source)?, Default::default())?;
        if pattern["linked"] == true
            && let Some(p) = &self.workspace.project
        {
            let original = p.raw_effect(id)?;
            ensure!(
                serde_json::from_slice::<Value>(&p.resolve_behaviors(original.clone())?)?
                    == *source,
                "工程源已变化，请先同步或解除关联"
            );
            child.workspace.opened = Some((id.into(), original));
        }
        let duration = source["timeline"]["duration_ticks"]
            .as_u64()
            .context("图案缺少时间轴")? as u32;
        child.seek(t.min(duration.saturating_sub(1)));
        child.undo.clear();
        child.redo.clear();
        child.running = false;
        child.mount_source = Some(i);
        child.message = "正在编辑子图案。返回后将恢复原机位、实例和时刻。".into();
        self.running = false;
        let parent = std::mem::replace(self, child);
        self.parent = Some(Box::new(parent));
        Ok(())
    }
    pub(in crate::studio) fn write_mount(&mut self, i: SourceSlot) -> Result<()> {
        let parent = self.parent.as_mut().context("原作品已关闭")?;
        let path = i.path(parent.selected);
        let old = &parent.doc.pointer(&path).context("找不到原始图案")?["source"];
        let id = old["id"].as_str().context("原始图案无效")?;
        ensure!(self.doc["id"] == id, "请保留源图案 ID");
        let doc = if let Some((_, base)) = &self.workspace.opened {
            let p = parent
                .workspace
                .project
                .as_mut()
                .context("请重新打开工程")?;
            ensure!(
                serde_json::from_slice::<Value>(&p.read(id)?)? == *old,
                "工程源或依赖已变化，取消写回"
            );
            let new = p.preview_pattern(source_bytes(&parent.doc)?, id, &self.doc)?;
            let doc = serde_json::from_slice(&new)?;
            p.save(id, &source_bytes(&self.doc)?, Some(base))?;
            doc
        } else {
            let mut doc = parent.doc.clone();
            let c = doc.pointer_mut(&path).context("找不到原始图案")?;
            c["linked"] = json!(false);
            c["source"] = self.doc.clone();
            mcfx::effect::Effect::parse(&source_bytes(&doc)?)?;
            doc
        };
        parent.doc = doc;
        parent.finish_edit();
        parent.message = if self.workspace.opened.is_some() {
            "工程图案已写回，同源实例已同步"
        } else {
            "已更新独立图案，可撤销"
        }
        .into();
        Ok(())
    }
    pub(super) fn shelf_panel(&mut self, ui: &mut Ui, s: &mut Skeleton, d: u32) {
        let root = self.action_root();
        let mut insert = None;
        let ed = &mut self.rig.glow;
        ui.collapsing("随动预设库", |ui| {
            ui.small("保存挂点和联动。载入时按当前骨架匹配，保留原动作。");
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut ed.library.id)
                        .hint_text("预设 ID")
                        .desired_width(96.),
                );
                if ui.button("另存预设").clicked() {
                    let key = ed.library.id.trim();
                    ed.message =
                        match MountAsset::capture(key, key, s, d).and_then(|a| a.save_new(&root)) {
                            Ok(()) => {
                                ed.library.list = MountAsset::list(&root).unwrap_or_default();
                                format!("已保存 {key}")
                            }
                            Err(e) => format!("{e:#}"),
                        }
                }
                if ui.button("刷新").clicked() {
                    match MountAsset::list(&root) {
                        Ok(v) => ed.library.list = v,
                        Err(e) => ed.message = e.to_string(),
                    }
                }
            });
            ui.checkbox(&mut ed.library.replace, "替换现有轨道");
            if ed.library.list.is_empty() {
                ui.small("点刷新列出工程预设，默认追加。");
            }
            for key in &ed.library.list {
                if ui.button(format!("载入 · {key}")).clicked() {
                    insert = Some(key.clone());
                }
            }
        });
        if let Some(key) = insert {
            let replace = self.rig.glow.library.replace;
            let saved = self.rig.glow.clip.take();
            let result = (|| -> Result<Skeleton> {
                let a = MountAsset::open(&root, &key)?;
                self.rig.glow.clip = Some(a.rig);
                let mut next = s.clone();
                self.transfer_tracks(&mut next, d)?;
                if !replace && let Some(old) = &s.plume {
                    let mut combined = old.clone();
                    combined.tracks.extend(next.plume.take().unwrap().tracks);
                    next.plume = Some(combined);
                }
                next.validate(d)?;
                let mut doc = self.doc.clone();
                doc["emitters"][self.selected]["source"]["settings"] = json!(next);
                let bytes = source_bytes(&doc)?;
                let bytes = if let Some(p) = &self.workspace.project {
                    p.resolve_behaviors(bytes)?
                } else {
                    bytes
                };
                mcfx::effect::Effect::parse(&bytes)?;
                let live: Value = serde_json::from_slice(&bytes)?;
                Ok(serde_json::from_value(
                    live["emitters"][self.selected]["source"]["settings"].clone(),
                )?)
            })();
            self.rig.glow.clip = saved;
            self.rig.glow.message = match result {
                Ok(next) => {
                    self.rig.glow.selected = if replace {
                        0
                    } else {
                        s.plume.as_ref().map_or(0, |v| v.tracks.len())
                    };
                    self.rig.glow.points =
                        next.plume.as_ref().unwrap().tracks[self.rig.glow.selected].points;
                    *s = next;
                    format!("已载入 {key}，可撤销")
                }
                Err(e) => format!("{e:#}"),
            };
        }
    }
}
