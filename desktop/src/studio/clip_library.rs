use super::assembly::button;
use super::*;
use mcfx::{effect::contact::independent::Binding, project::EventClip};
#[derive(Default)]
pub(super) struct Shelf {
    buffer: Option<EventClip>,
    root: Option<PathBuf>,
    rows: Vec<(String, String)>,
    message: String,
}
impl Shelf {
    fn refresh(&mut self, root: &Path) -> Result<()> {
        self.rows.clear();
        self.root = Some(root.to_owned());
        for id in EventClip::list(root)? {
            let label = EventClip::open(root, &id).map_or_else(
                |e| format!("⚠ {id} · {e}"),
                |a| {
                    format!(
                        "{} · {} 层 · {}t · {}",
                        a.clip.name,
                        a.clip.layers.len(),
                        a.life,
                        &id[5..11]
                    )
                },
            );
            self.rows.push((id, label));
        }
        Ok(())
    }
    fn show(&mut self, ui: &mut Ui, b: &mut Binding, project: Option<&Path>) -> Result<bool> {
        let mut changed = false;
        ui.label("复用各层与寿命。触发条件、整体变换及继承参数沿用当前绑定。");
        ui.horizontal_wrapped(|ui| -> Result<()> {
            if button(ui, "复制片段") {
                self.buffer = Some(EventClip::snapshot(b)?);
                self.message = "已复制，可在其他事件中粘贴".into();
            }
            if let Some(a) = &self.buffer
                && button(ui, "粘贴片段")
            {
                a.apply(b)?;
                self.message = format!("已粘贴「{}」", a.clip.name);
                changed = true;
            }
            Ok(())
        })
        .inner?;
        if let Some(root) = project {
            if self.root.as_deref() != Some(root) {
                self.message.clear();
                self.refresh(root)?;
            }
            ui.horizontal_wrapped(|ui| -> Result<()> {
                if button(ui, "保存为工程片段") {
                    let a = EventClip::snapshot(b)?;
                    let id = a.save(root)?;
                    self.refresh(root)?;
                    self.message = format!("已保存「{}」 · {}", a.clip.name, &id[5..11]);
                }
                if button(ui, "刷新") {
                    self.refresh(root)?;
                }
                Ok(())
            })
            .inner?;
            ui.label(format!(
                "工程片段 · {} 份快照，点击套用副本",
                self.rows.len()
            ));
            egui::ScrollArea::vertical()
                .max_height(200.)
                .id_salt("event_clip_assets")
                .show(ui, |ui| -> Result<()> {
                    for (id, label) in &self.rows {
                        if ui.button(label).clicked() {
                            let a = EventClip::open(root, id)?;
                            a.apply(b)?;
                            self.message = format!("已套用「{}」", a.clip.name);
                            changed = true;
                        }
                    }
                    Ok(())
                })
                .inner?;
        } else {
            ui.label("关联数据包工程后可保存到片段库。独立文件也会保留完整的动画。");
        }
        Ok(changed)
    }
}
impl Studio {
    pub(super) fn clip_library(&mut self, ui: &mut Ui, b: &mut Binding) -> bool {
        let root = self.workspace.project.as_ref().map(|p| p.root.as_path());
        let shelf = &mut self.clip_shelf;
        let changed = shelf.show(ui, b, root).unwrap_or_else(|e| {
            shelf.message = format!("片段库 · {e:#}");
            false
        });
        if !shelf.message.is_empty() {
            ui.colored_label(Color32::GOLD, &shelf.message);
        }
        changed
    }
}
