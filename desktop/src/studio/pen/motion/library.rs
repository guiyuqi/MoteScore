//! Loading a gesture is a copy. Replacing a project asset is an explicit,
//! conflict-checked operation that cannot mutate any open or closed pattern.
use super::*;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Shelf {
    root: Option<PathBuf>,
    loaded: Option<(StrokeMotion, Vec<u8>)>,
    query: String,
    id: String,
    approve: bool,
    message: String,
}
fn copy_of(clip: &StrokeMotion, list: &[StrokeMotion]) -> StrokeMotion {
    let mut m = clip.clone();
    if list.iter().any(|l| l.id == m.id) {
        m.id = next_id(list);
    }
    m.solo = false;
    m
}

fn breeze(front: bool) -> StrokeMotion {
    StrokeMotion {
        id: if front { "passing" } else { "sway" }.into(),
        label: if front {
            "一阵过风"
        } else {
            "轻摆回正"
        }
        .into(),
        keys: [(0, 0.), (22, 0.72), (38, -0.18), (55, 0.045), (72, 0.)]
            .map(|(tick, x)| Bend {
                tick,
                delta: [x, -x * x * 0.21, 0.],
            })
            .into(),
        markers: [("crest".to_owned(), 22)].into(),
        field: front.then(|| WindZone {
            kind: WindKind::Front,
            center: [0., 2.5, 0.],
            radius: 12.,
            speed: 0.3,
            ..Default::default()
        }),
        ..Default::default()
    }
}

impl Shelf {
    pub(super) fn show(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        active: Option<&StrokeMotion>,
        list: &[StrokeMotion],
    ) -> Result<Option<StrokeMotion>> {
        let project = app.workspace.project.as_mut();
        let root = project.as_ref().map(|p| p.root.clone());
        if root != self.root {
            *self = Self {
                root,
                ..Default::default()
            }
        }
        ui.small("导入会在当前作品内新建动作。选「绑定本笔」即可使用，原作品和其他副本的动作均保持不变。");
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            for front in [false, true] {
                let preset = breeze(front);
                if button(ui, &preset.label) {
                    next = Some(copy_of(&preset, list));
                }
            }
        });
        ui.separator();
        let Some(p) = project else {
            ui.small("从「工程」打开 project.json 后，可保存和读取共享动作资产。");
            return Ok(next);
        };
        ui.label("工程动作 · 只读预览");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("筛选动作 ID")
                    .desired_width(130.),
            );
            if button(ui, "刷新列表") {
                self.loaded = None;
                self.approve = false;
                *p = p.fresh()?;
            }
            Ok::<_, anyhow::Error>(())
        })
        .inner?;
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .id_salt("gesture_list")
            .max_height(122.)
            .show(ui, |ui| {
                for id in p.gestures.iter().filter(|id| id.contains(&self.query)) {
                    if hit(
                        ui.selectable_label(
                            self.loaded.as_ref().is_some_and(|(m, _)| m.id == *id),
                            id,
                        ),
                        &format!("读取动作 {id}"),
                    ) {
                        chosen = Some(id.clone());
                    }
                }
                if p.gestures.is_empty() {
                    ui.small("尚未保存动作。");
                }
            });
        if let Some(id) = chosen {
            self.approve = false;
            self.message.clear();
            self.loaded = Some(p.read_gesture(&id)?);
            self.id = id;
        }
        if let Some((clip, _)) = &self.loaded {
            ui.label(format!(
                "{} · {} 帧 · {} 个标记{}",
                clip.label,
                clip.keys.len(),
                clip.markers.len(),
                if clip.field.is_some() {
                    " · 含空间风场"
                } else {
                    ""
                }
            ));
            if button(ui, "导入动作副本") {
                next = Some(copy_of(clip, list));
            }
        }
        ui.separator();
        if let Some(m) = active {
            ui.label(format!("保存当前动作 · {}", m.id));
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.id)
                        .hint_text("资产 ID，留空用动作 ID")
                        .desired_width(192.),
                )
                .changed()
            {
                self.approve = false;
            }
            let mut clip = m.clone();
            if !self.id.trim().is_empty() {
                clip.id = self.id.trim().to_string();
            }
            clip.solo = false;
            let exists = p.gestures.contains(&clip.id);
            let old = self
                .loaded
                .as_ref()
                .filter(|(a, _)| a.id == clip.id)
                .map(|(_, raw)| raw.as_slice());
            if exists {
                if old.is_some() {
                    ui.checkbox(&mut self.approve, format!("确认替换工程资产 {}", clip.id));
                } else {
                    ui.small("已有同名动作，请先在列表读取或换一个 ID。");
                }
            }
            if hit(
                ui.add_enabled(
                    !exists || old.is_some() && self.approve,
                    egui::Button::new(if exists {
                        "更新工程动作"
                    } else {
                        "保存到工程"
                    }),
                ),
                "写入工程动作",
            ) {
                self.approve = false;
                let raw = p.save_gesture(&clip, old)?;
                self.message = format!("已保存 {} · 资产写入独立于作品撤销。", clip.id);
                self.loaded = Some((clip, raw));
            }
        }
        if !self.message.is_empty() {
            ui.colored_label(MINT, &self.message);
        }
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copies_use_new_ids_and_never_take_over_solo() {
        for front in [false, true] {
            let mut p = breeze(front);
            p.solo = true;
            p.validate().unwrap();
            let copy = copy_of(&p, std::slice::from_ref(&p));
            assert_ne!(p.id, copy.id);
            assert!(!copy.solo);
            assert_eq!(p.field, copy.field);
            assert_eq!(p.markers, copy.markers);
        }
    }
}
