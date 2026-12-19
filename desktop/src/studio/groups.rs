//! Stable group membership is stored by id. Row indices live only in the editor.
use super::{DIM, MINT, Studio, Track, accent, layers};
use eframe::egui::{self, Button, Color32, Ui};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Node {
    Whole,
    Group(usize),
    Layer(usize),
}
impl Node {
    pub fn get(self, doc: &Value) -> &Value {
        match self {
            Self::Whole => doc,
            Self::Group(i) => &doc["groups"][i],
            Self::Layer(i) => &doc["emitters"][i],
        }
    }
    pub fn edit(self, doc: &mut Value) -> &mut Value {
        match self {
            Self::Whole => doc,
            Self::Group(i) => &mut doc["groups"][i],
            Self::Layer(i) => &mut doc["emitters"][i],
        }
    }
    pub fn caption(self, doc: &Value) -> &str {
        if self == Self::Whole {
            return "整体";
        }
        let n = self.get(doc);
        n["label"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| n["id"].as_str())
            .unwrap_or("未命名")
    }
    pub fn name(self, doc: &Value) -> String {
        match self {
            Self::Whole => "整体变换".into(),
            Self::Group(_) => format!("组 · {}", self.caption(doc)),
            Self::Layer(_) => format!("层 · {}", self.caption(doc)),
        }
    }
    pub fn is_layer(self) -> bool {
        matches!(self, Self::Layer(_))
    }
    pub fn visible(self, doc: &Value) -> bool {
        let n = self.get(doc);
        n["enabled"] != false
            && (n["group"].is_null()
                || groups(doc)
                    .iter()
                    .all(|g| g["id"] != n["group"] || g["enabled"] != false))
    }
    pub fn members(self, doc: &Value) -> Vec<usize> {
        let layers = doc["emitters"].as_array().unwrap();
        (0..layers.len())
            .filter(|&i| match self {
                Self::Layer(j) => i == j,
                Self::Group(_) => layers[i]["group"] == self.get(doc)["id"],
                Self::Whole => true,
            })
            .collect()
    }
}
pub(super) fn groups(doc: &Value) -> &[Value] {
    doc["groups"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}
#[derive(Default)]
pub(super) struct Arrangement {
    pub parent: Option<Node>,
    pub multi: Vec<Node>,
    pub sheet: bool,
    pub folded: HashSet<usize>,
    pub grouping: Option<GroupDraft>,
    pub clips: Option<super::clips::Dialog>,
    pub slide: Option<super::sheet::Slide>,
    #[cfg(test)]
    pub rows: Vec<(Node, egui::Rect)>,
}

pub(super) struct GroupDraft {
    index: Option<usize>,
    label: String,
    checked: Vec<bool>,
    error: String,
}
impl Studio {
    pub(super) fn node(&self) -> Node {
        self.arrange
            .parent
            .filter(|n| !n.get(&self.doc).is_null())
            .unwrap_or(Node::Layer(self.selected))
    }
    pub(super) fn selected_nodes(&self) -> Vec<Node> {
        if self.arrange.multi.len() > 1 && self.arrange.multi.contains(&self.node()) {
            self.arrange.multi.clone()
        } else {
            vec![self.node()]
        }
    }
    pub(super) fn focus_node(&mut self, n: Node) {
        self.arrange.multi.clear();
        if let Node::Layer(i) = n {
            self.arrange.parent = None;
            self.selected = i;
            self.point = 0;
            if let Some(g) = groups(&self.doc)
                .iter()
                .position(|g| g["id"] == n.get(&self.doc)["group"])
            {
                self.arrange.folded.remove(&g);
            }
        } else {
            self.arrange.parent = Some(n);
        }
        self.motion_tab = false;
        self.anim.track = self.current_track();
    }
    pub(super) fn scope_picker(&mut self, ui: &mut Ui) {
        let n = self.node();
        let mut next = n;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("scope")
                .width(179.)
                .truncate()
                .selected_text(n.name(&self.doc))
                .show_ui(ui, |ui| {
                    let choices = std::iter::once(Node::Whole)
                        .chain((0..groups(&self.doc).len()).map(Node::Group))
                        .chain(
                            (0..self.doc["emitters"].as_array().unwrap().len()).map(Node::Layer),
                        );
                    for node in choices {
                        ui.selectable_value(&mut next, node, node.name(&self.doc));
                    }
                });
            if ui
                .button("分组")
                .on_hover_text("创建分组或调整成员")
                .clicked()
            {
                self.open_groups();
            }
        });
        if next != n {
            self.focus_node(next);
        }
        let node = self.node();
        if node.is_layer() {
            if self.arrange.multi.len() > 1 {
                ui.colored_label(
                    MINT,
                    format!(
                        "已选 {} 层，可成组、平移或套用片段",
                        self.arrange.multi.len()
                    ),
                );
            }
            if let Some(i) = groups(&self.doc)
                .iter()
                .position(|g| g["id"] == node.get(&self.doc)["group"])
            {
                let g = Node::Group(i);
                if ui
                    .link(format!("所属组   {}", g.caption(&self.doc)))
                    .clicked()
                {
                    self.focus_node(g);
                }
            }
        } else {
            ui.colored_label(
                DIM,
                format!(
                    "影响 {} 层   ·   位置、旋转、缩放可插帧",
                    node.members(&self.doc).len()
                ),
            );
            let target = node.edit(&mut self.doc);
            let mut pivot = target
                .get("pivot")
                .cloned()
                .unwrap_or_else(|| json!([0, 0, 0]));
            let prev = pivot.clone();
            layers::vector(ui, "变换中心", &mut pivot, 0.02);
            if pivot != prev {
                target["pivot"] = pivot;
                self.running = false;
            }
        }
        ui.separator();
    }
    pub(super) fn parent_inspector(&mut self, ui: &mut Ui) {
        let n = self.node();
        for track in [Track::Translation, Track::Rotation, Track::Scale] {
            if track.edit(ui, n.edit(&mut self.doc), self.tick) {
                self.running = false;
            }
        }
        if ui.button("编辑变换动画").clicked() {
            self.arrange.sheet = true;
            self.show_animation(self.current_track());
        }
        if ui.button("返回图层").clicked() {
            self.focus_node(Node::Layer(self.selected));
        }
    }
    fn group_draft(&self, index: Option<usize>) -> GroupDraft {
        let gs = groups(&self.doc);
        let label = index.map_or_else(
            || format!("分组 {}", gs.len() + 1),
            |i| Node::Group(i).caption(&self.doc).to_owned(),
        );
        let checked = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, l)| {
                index.map_or(
                    if self.arrange.multi.len() > 1 {
                        self.arrange.multi.contains(&Node::Layer(i))
                    } else {
                        i == self.selected
                    },
                    |g| l["group"] == gs[g]["id"],
                )
            })
            .collect();
        GroupDraft {
            index,
            label,
            checked,
            error: String::new(),
        }
    }
    pub(super) fn open_groups(&mut self) {
        let idx = match self.node() {
            _ if self.arrange.multi.len() > 1 => None,
            Node::Group(i) => Some(i),
            Node::Layer(i) => groups(&self.doc)
                .iter()
                .position(|g| g["id"] == self.doc["emitters"][i]["group"]),
            Node::Whole => None,
        };
        self.arrange.grouping = Some(self.group_draft(idx));
        self.running = false;
    }
    fn commit_group(&mut self, d: &GroupDraft, remove: bool) -> Result<(), String> {
        if !remove && (d.label.trim().is_empty() || !d.checked.contains(&true)) {
            return Err("请填写组名并选择至少一层".into());
        }
        let gs = groups(&self.doc);
        let id = if let Some(i) = d.index {
            gs[i]["id"].clone()
        } else {
            if gs.len() >= 128 {
                return Err("已达到 128 个组".into());
            }
            let next = (1..)
                .map(|i| format!("group_{i}"))
                .find(|id| !gs.iter().any(|g| g["id"] == *id))
                .unwrap();
            json!(next)
        };
        let i = d.index.unwrap_or(gs.len());
        if self.doc.get("groups").is_none() {
            self.doc["groups"] = json!([]);
        }
        let gs = self.doc["groups"].as_array_mut().unwrap();
        if remove {
            gs.remove(i);
        } else if let Some(idx) = d.index {
            gs[idx]["label"] = json!(d.label.trim());
        } else {
            gs.push(json!({"id":id,"label":d.label.trim()}));
        }
        for (l, &member) in self.doc["emitters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(&d.checked)
        {
            if !remove && member {
                l["group"] = id.clone();
            } else if l["group"] == id {
                l.as_object_mut().unwrap().remove("group");
            }
        }
        if self.doc["groups"].as_array().unwrap().is_empty() {
            self.doc.as_object_mut().unwrap().remove("groups");
        }
        if let Some(prev) = self.validate_edit().map_err(|_| self.message.clone())? {
            self.remember(prev);
        }
        self.arrange.folded.clear();
        let node = if remove {
            Node::Layer(self.selected)
        } else {
            Node::Group(i)
        };
        self.focus_node(node);
        self.show_animation(self.current_track());
        self.arrange.sheet = true;
        self.message = if remove {
            "已解散分组，保留成员的局部动画"
        } else {
            "已更新分组   ·   可调整变换中心并编辑组动画"
        }
        .into();
        Ok(())
    }
    pub(super) fn group_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.arrange.grouping.take() else {
            return;
        };
        let panel =
            egui::Modal::new("groups".into()).show(ctx, |ui| self.group_contents(ui, &mut d));
        if !panel.inner && !panel.should_close() {
            self.arrange.grouping = Some(d);
        }
    }
    fn group_contents(&mut self, ui: &mut Ui, d: &mut GroupDraft) -> bool {
        let (mut apply, mut remove, mut cancel) = (false, false, false);
        ui.set_width(432.);
        ui.heading("图层分组");
        let gs = groups(&self.doc);
        let mut choice = d.index;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("pick_group")
                .width(175.)
                .truncate()
                .selected_text(choice.map_or("+ 新建分组", |i| Node::Group(i).caption(&self.doc)))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut choice, None, "+ 新建分组");
                    for i in 0..gs.len() {
                        ui.selectable_value(
                            &mut choice,
                            Some(i),
                            Node::Group(i).caption(&self.doc),
                        );
                    }
                });
            if choice != d.index {
                *d = self.group_draft(choice);
            }
            ui.label("组名");
            ui.add(
                egui::TextEdit::singleline(&mut d.label)
                    .char_limit(48)
                    .desired_width(166.),
            );
        });
        ui.horizontal(|ui| {
            if ui.button("全选").clicked() {
                d.checked.fill(true);
            }
            if ui.button("清空").clicked() {
                d.checked.fill(false);
            }
            ui.colored_label(
                MINT,
                format!("已选 {} 层", d.checked.iter().filter(|v| **v).count()),
            );
        });
        egui::ScrollArea::vertical()
            .id_salt("members")
            .max_height((ui.ctx().content_rect().height() * 0.39).min(326.))
            .show(ui, |ui| {
                ui.set_min_width(398.);
                ui.spacing_mut().item_spacing.y = 3.;
                for (i, c) in d.checked.iter_mut().enumerate() {
                    let n = Node::Layer(i);
                    ui.horizontal(|ui| {
                        ui.checkbox(c, n.caption(&self.doc));
                        if let Some(j) =
                            gs.iter().position(|g| g["id"] == n.get(&self.doc)["group"])
                        {
                            ui.colored_label(
                                DIM,
                                format!("· {}", Node::Group(j).caption(&self.doc)),
                            );
                        }
                    });
                }
            });
        ui.separator();
        ui.colored_label(
            DIM,
            "每层属于一个组或独立存在。改组或解散会保留图层本身的动画，移除原组变换。可整次撤销。",
        );
        if !d.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &d.error);
        }
        ui.horizontal(|ui| {
            apply = accent(
                ui,
                if d.index.is_some() {
                    "更新分组"
                } else {
                    "创建分组"
                },
            );
            cancel = ui.button("取消").clicked();
            remove = ui
                .add_enabled(d.index.is_some(), Button::new("解散分组"))
                .clicked();
        });

        if cancel {
            return true;
        }
        if apply || remove {
            match self.commit_group(d, remove) {
                Ok(()) => return true,
                Err(e) => d.error = e,
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{BLOOM, Effect, source_bytes};
    #[test]
    fn group_membership_and_dissolve_leave_local_keys_intact() -> anyhow::Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load(BLOOM)?;
        let original = app.doc.clone();
        app.arrange.multi = vec![Node::Layer(0), Node::Layer(4)];
        app.open_groups();
        let mut d = app.arrange.grouping.take().unwrap();
        d.label = "外圈".into();
        app.commit_group(&d, false).unwrap();
        assert_eq!(app.node(), Node::Group(0));
        assert_eq!(app.node().members(&app.doc), vec![0, 4]);
        assert_eq!(app.effect.frame(50)?, Effect::parse(BLOOM)?.frame(50)?);
        let mut d = app.group_draft(Some(0));
        d.label = "中心".into();
        d.checked[1] = true;
        d.checked[4] = false;
        app.commit_group(&d, false).unwrap();
        assert_eq!(app.node().members(&app.doc), vec![0, 1]);
        assert_eq!(app.node().caption(&app.doc), "中心");
        Track::Translation.put(app.node().edit(&mut app.doc), 50, json!([0, 1, 0]), true);
        app.finish_edit();
        let moved = app.effect.frame(50)?;
        let before = Effect::parse(BLOOM)?;
        for (a, b) in moved.iter().zip(before.frame(50)?) {
            let y = if matches!(a.emitter, "petals" | "lattice") {
                1.
            } else {
                0.
            };
            assert!((a.position[1] - b.position[1] - y).abs() < 1e-9);
        }
        let data = source_bytes(&app.doc)?;
        assert_eq!(Effect::parse(&data)?.frame(50)?, moved);
        app.commit_group(&d, true).unwrap();
        assert_eq!(app.doc, original);
        assert!(!app.dirty());
        app.history(true);
        assert_eq!(Node::Group(0).members(&app.doc), vec![0, 1]);
        app.history(false);
        assert_eq!(app.doc, original);
        Ok(())
    }
}
