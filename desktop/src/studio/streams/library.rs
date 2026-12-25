//! Keep the portable snapshot next to the link. Updating a shared asset is
//! an explicit project write, separate from ordinary local parameter edits.
use super::*;
use anyhow::{Context, Result, ensure};
#[derive(Default)]
pub(super) struct Picker {
    id: String,
    label: String,
    inspect: Option<Inspect>,
    notice: String,
}
struct Inspect {
    root: std::path::PathBuf,
    asset: Value,
    old: Vec<u8>,
    users: Vec<String>,
    confirm: bool,
}
struct DropAsset(String);
fn identify(rows: &mut Value, previous: &Value) {
    let Some(list) = rows.as_array_mut() else {
        return;
    };
    let mut used = list
        .iter()
        .chain(previous.as_array().into_iter().flatten())
        .filter_map(|b| b["uid"].as_str().map(str::to_owned))
        .collect::<std::collections::BTreeSet<_>>();
    for b in list {
        if b["uid"].is_null() {
            let uid = (1..)
                .map(|n| format!("op_{n}"))
                .find(|id| used.insert(id.clone()))
                .unwrap();
            b["uid"] = json!(uid);
        }
    }
}
fn apply(p: &mut Value, a: &Value, linked: bool) {
    p["behaviors"] = a["behaviors"].clone();
    if linked {
        p["behavior_link"] = json!({"id":a["id"],"base":a["behaviors"]});
    } else {
        p.as_object_mut().unwrap().remove("behavior_link");
    }
}
impl Studio {
    pub(super) fn asset_panel(&mut self, ui: &mut Ui) {
        if let Err(err) = self.asset_actions(ui) {
            self.channels.library.notice = format!("{err:#}");
        }
        if !self.channels.library.notice.is_empty() {
            ui.colored_label(Color32::GOLD, &self.channels.library.notice);
        }
    }
    fn asset_actions(&mut self, ui: &mut Ui) -> Result<()> {
        let l = &mut self.doc["emitters"][self.selected];
        let p = &mut l["emission"];
        if !p.is_object() {
            return Ok(());
        }
        if let Some(id) = p["behavior_link"]["id"].as_str().map(str::to_owned) {
            ui.colored_label(MINT, format!("已关联 · {id}"));
            if p["behavior_link"]["base"] != p["behaviors"] {
                ui.colored_label(Color32::GOLD, "有局部调整。增删或重排会保留本地组合。");
            }
            ui.horizontal(|ui| {
                if button(ui, "还原参数") {
                    p["behaviors"] = p["behavior_link"]["base"].clone();
                }
                if button(ui, "解除关联") {
                    p.as_object_mut().unwrap().remove("behavior_link");
                }
            });
        }
        let Some(project) = self.workspace.project.as_mut() else {
            ui.label("请关联数据包工程，保存和复用行为组合。独立文件保留上次保存的动作。");
            if button(ui, "打开工程面板") {
                self.workspace.visible = true;
            }
            return Ok(());
        };
        let state = &mut self.channels.library;
        if state
            .inspect
            .as_ref()
            .is_some_and(|s| s.root != project.root)
        {
            *state = Picker::default();
        }
        ui.label("另存当前组合");
        super::super::assembly::hit(
            ui.add(egui::TextEdit::singleline(&mut state.id).hint_text("ID · 例如 firefly")),
            "行为 ID",
        );
        super::super::assembly::hit(
            ui.add(egui::TextEdit::singleline(&mut state.label).hint_text("显示名称")),
            "行为名称",
        );
        if button(ui, "新建并关联") {
            let mut a = json!({"id":state.id.trim(),"format":"mcfx-behavior-v1","label":state.label.trim(),"behaviors":p["behaviors"]});
            identify(&mut a["behaviors"], &Value::Null);
            let mut copy = p.clone();
            apply(&mut copy, &a, true);
            ensure!(
                serde_json::to_vec(&copy)?.len() < 512000,
                "引用过大，请精简行为"
            );
            project.save_behavior(&a, None)?;
            *p = copy;
            state.inspect = None;
            state.notice = "已写入工程库。记得保存作品。".into();
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.colored_label(MINT, "工程行为");
            if ui.small_button("刷新列表").clicked() {
                match project.fresh() {
                    Ok(v) => {
                        *project = v;
                        state.inspect = None;
                    }
                    Err(e) => state.notice = e.to_string(),
                }
            }
        });
        let mut show = None;
        for id in &project.behaviors {
            let r = ui.add(
                egui::Button::selectable(
                    state.inspect.as_ref().is_some_and(|s| s.asset["id"] == *id),
                    id,
                )
                .sense(egui::Sense::click_and_drag()),
            );
            if super::super::assembly::hit(r.clone(), id) {
                show = Some(id)
            }
            r.dnd_set_drag_payload(DropAsset(id.clone()));
        }
        if let Some(id) = show {
            let (asset, old) = project.read_behavior(id)?;
            state.inspect = Some(Inspect {
                asset,
                old,
                users: project.behavior_users(id)?,
                root: project.root.clone(),
                confirm: false,
            });
            state.notice.clear();
        }
        let (_, drop) = ui.dnd_drop_zone::<DropAsset, ()>(egui::Frame::group(ui.style()), |ui| {
            ui.label("拖到这里关联当前发射器");
        });
        if let Some(a) = drop {
            apply(p, &project.read_behavior(&a.0)?.0, true);
            state.notice = "已关联，参数修改只影响此处。".into();
        }
        if let Some(s) = &mut state.inspect {
            let id = s.asset["id"].as_str().context("资产 ID 无效")?.to_owned();
            ui.label(s.asset["label"].as_str().unwrap());
            if let Some(ops) = s.asset["behaviors"].as_array() {
                for (i, b) in ops
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b["tempo"].is_object())
                {
                    let c = &b["tempo"];
                    let timing = if let Some(t) = c["arrival"].as_u64() {
                        format!("到拍 {t} · 周期 {}", c["period"].as_u64().unwrap_or(0))
                    } else if let Some(v) = c["speed"].as_f64() {
                        format!("{v:.3} 格/刻")
                    } else if let Some(n) = c["duration"].as_u64() {
                        format!("定时 {n} 刻")
                    } else {
                        "等弧长".to_owned()
                    };
                    ui.colored_label(MINT, format!("#{} · {timing}", i + 1));
                    if ui.small_button(format!("只取节奏 #{}", i + 1)).clicked() {
                        if let Some(target) = p["behaviors"]
                            .get_mut(self.channels.behavior)
                            .filter(|t| t["kind"] == "guide")
                        {
                            target["tempo"] = c.clone();
                            state.notice = "已复制节奏，空间路径保留。".into();
                        } else {
                            state.notice = "请在编排中选中一条路径。".into();
                        }
                    }
                }
            }
            ui.label(
                s.asset["behaviors"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(debug::op_title)
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
            ui.label(format!(
                "已保存引用 {} 项  {}",
                s.users.len(),
                s.users.join("、")
            ));
            ui.horizontal(|ui| {
                if button(ui, "关联") {
                    apply(p, &s.asset, true);
                }
                if button(ui, "独立副本") {
                    apply(p, &s.asset, false);
                }
            });
            if self.parent.is_some() {
                ui.label("在主轨内可关联和局部调整。要更新所有引用，请在工程中单独打开图案。");
            } else if s.confirm {
                ui.colored_label(
                    Color32::GOLD,
                    "将用当前动作更新库。其他引用下次打开或构建时同步。",
                );
                if button(ui, "确认更新共享动作") {
                    s.confirm = false;
                    let latest = project.fresh()?.behavior_users(&id)?;
                    if latest != s.users {
                        s.users = latest;
                        anyhow::bail!("引用列表已变，请重新检查")
                    }
                    let mut a = s.asset.clone();
                    a["behaviors"] = p["behaviors"].clone();
                    identify(&mut a["behaviors"], &s.asset["behaviors"]);
                    s.old = project.save_behavior(&a, Some(&s.old))?;
                    if p["behavior_link"]["id"] == id {
                        apply(p, &a, true);
                    }
                    s.asset = a;
                    state.notice = "共享动作已更新，撤销只影响当前作品。".into();
                    let bytes = project.resolve_behaviors(serde_json::to_vec(&self.doc)?)?;
                    self.doc = serde_json::from_slice(&bytes)?;
                    return Ok(());
                }
                if button(ui, "取消") {
                    s.confirm = false;
                }
            } else if button(ui, "更新共享动作") {
                s.confirm = true;
            }
        }
        Ok(())
    }
}
