//! The shelf reads a Pattern only on selection or drop. Project references
//! keep their local instance parameters outside the editable source snapshot.
use super::*;
use crate::studio::source_bytes;
use anyhow::{Context, Result, ensure};
use mcfx::project::Project;

#[derive(Clone)]
pub(in crate::studio) enum Asset {
    Builtin(usize),
    Shared(String),
}
impl Asset {
    pub(super) fn attach(self, r: &mut Value, project: Option<&Project>) -> Result<()> {
        let (src, linked): (Value, bool) = match self {
            Self::Builtin(j) => (serde_json::from_slice(LIBRARY[j].2)?, false),
            Self::Shared(id) => {
                let p = project.context("请先打开工程")?;
                (serde_json::from_slice(&p.read(&id)?)?, true)
            }
        };
        let duration = src["timeline"]["duration_ticks"]
            .as_u64()
            .context("图案缺少时间轴")?
            .min(80);
        if !r["pattern"].is_object() {
            r["pattern"] = json!({});
        }
        looks::replace_source(&mut r["pattern"], src);
        r["pattern"]["linked"] = json!(linked);
        r["pattern"]["from"] = json!(0);
        r["pattern"]["to"] = json!(duration - 1);
        r["ticks"] = json!(duration);
        Ok(())
    }
}

fn card(ui: &mut Ui, asset: Asset, label: &str, pick: &mut Option<Asset>) {
    let response = ui.add(
        egui::Button::new(label)
            .sense(egui::Sense::click_and_drag())
            .truncate(),
    );
    response.dnd_set_drag_payload(asset.clone());
    if hit(
        response.on_hover_text("点击套用到当前规则，或拖到视口金圈。会替换本规则的源区间。"),
        label,
    ) {
        *pick = Some(asset);
    }
}

fn shelf(
    ui: &mut Ui,
    editor: &mut Editor,
    project: &mut Option<Project>,
    owner: &str,
) -> Option<Asset> {
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        for (j, (_, title, _)) in LIBRARY.iter().enumerate() {
            card(ui, Asset::Builtin(j), title, &mut pick);
        }
    });
    if let Some(p) = project {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut editor.search)
                    .desired_width(128.)
                    .hint_text("工程 Pattern ID"),
            );
            if ui.small_button("刷新").clicked() {
                match p.fresh() {
                    Ok(v) => *p = v,
                    Err(e) => editor.notice = format!("{e:#}"),
                }
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("pattern-shelf")
            .max_height(110.)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for id in p
                        .effects
                        .iter()
                        .filter(|k| k.as_str() != owner && k.contains(editor.search.trim()))
                    {
                        card(ui, Asset::Shared(id.clone()), id, &mut pick);
                    }
                });
            });
    } else {
        ui.small("在工程中可引用其他 Pattern。独立作品使用可编辑副本。");
    }
    pick
}

pub(super) fn inspector(
    ui: &mut Ui,
    r: &mut Value,
    edit: &mut Editor,
    project: &mut Option<Project>,
    owner: &str,
    notice: &mut String,
) {
    if !r["pattern"].is_object() {
        ui.strong("子图案库");
        ui.small("选一个图案，或拖到金圈上。当前支持单点彩尘。");
        if let Some(input) = shelf(ui, edit, project, owner)
            && let Err(e) = input.attach(r, project.as_ref())
        {
            *notice = format!("{e:#}");
        }
        return;
    }
    let c = &r["pattern"];
    let id = c["source"]["id"].as_str().unwrap_or_default().to_owned();
    let linked = c["linked"] == true;
    let name = c["source"]["label"].as_str().unwrap_or(&id);
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(MINT, name);
        ui.small(if linked && project.is_some() {
            "工程引用"
        } else {
            "独立副本"
        });
        if button(ui, "编辑源图案") {
            edit.enter = true;
        }
    });
    if linked && project.is_some() {
        ui.small(format!("来源  {id}  ·  本处参数独立"));
    }
    let mut pick = None;
    ui.collapsing("子图案库 · 替换与关联", |ui| {
        pick = shelf(ui, edit, project, owner);
        if linked {
            if let Some(p) = project.as_ref()
                && button(ui, "同步工程源")
            {
                match p
                    .read(&id)
                    .and_then(|bytes| Ok(serde_json::from_slice::<Value>(&bytes)?))
                {
                    Ok(data) => looks::replace_source(&mut r["pattern"], data),
                    Err(e) => *notice = format!("{e:#}"),
                }
            }
            if button(ui, "解除关联") {
                r["pattern"]["linked"] = json!(false);
            }
        } else if let Some(p) = project.as_mut() {
            if p.effects.contains(&id) {
                if button(ui, "改用工程同名源") {
                    pick = Some(Asset::Shared(id.clone()));
                }
            } else if id != owner && button(ui, "收录到工程并关联") {
                match source_bytes(&r["pattern"]["source"]).and_then(|v| p.save(&id, &v, None)) {
                    Ok(()) => {
                        r["pattern"]["linked"] = json!(true);
                        *notice = format!("已新增工程素材 {id}");
                    }
                    Err(e) => *notice = format!("{e:#}"),
                }
            }
        }
        ui.small("替换会重置区间。同步只更新源，保留本处变换。");
        if !edit.notice.is_empty() {
            ui.colored_label(Color32::GOLD, &edit.notice);
        }
    });
    if let Some(input) = pick
        && let Err(e) = input.attach(r, project.as_ref())
    {
        *notice = format!("{e:#}");
    }
    let c = &mut r["pattern"];
    ui.separator();
    ui.strong("联合触发");
    ui.horizontal_wrapped(|ui| {
        for (k, title) in [
            ("each", "逐点"),
            ("batch", "整批首点"),
            ("center", "几何中心"),
            ("nearby", "邻近"),
            ("count", "每满 N 点"),
        ] {
            if hit(
                ui.selectable_label(c["gather"].as_str().unwrap_or("each") == k, title),
                title,
            ) {
                c["gather"] = json!(k);
            }
        }
    });
    match c["gather"].as_str().unwrap_or("each") {
        "nearby" => scalar(ui, c, "distance", "合并半径 ", 1., 0.01, 10000.),
        "count" => {
            number(ui, c, "every", "每组 ", 2, 1, 16384);
            ui.small("同批按顺序分组，余下不足一组时跳过。");
        }
        "batch" => {
            ui.small("同一批只在第一个位置播放。");
        }
        "center" => {
            ui.small("以同批所有触发点的平均位置播放一次。");
        }
        _ => {
            ui.small("每个触发点播放一份。");
        }
    }
    ui.separator();
    let last = c["source"]["timeline"]["duration_ticks"]
        .as_u64()
        .unwrap()
        .saturating_sub(1);
    ui.strong(format!("源区间  ·  0 – {last} 刻"));
    ui.horizontal_wrapped(|ui| {
        let end = c["to"].as_u64().unwrap_or(0);
        number(ui, c, "from", "从 ", 0, 0, end);
        number(ui, c, "to", "至 ", 0, c["from"].as_u64().unwrap_or(0), last);
    });
    ui.horizontal_wrapped(|ui| {
        number(ui, r, "ticks", "播放刻数 ", 5, 1, 80);
        scalar(ui, r, "inherit", "继承速度 ", 0., -4., 4.);
    });
    check(ui, r, "align", "局部 Y 轴跟随父速度", false);
    let c = &mut r["pattern"];
    ui.horizontal_wrapped(|ui| {
        scalar(ui, c, "scale", "缩放 ", 1., 0.001, 1000.);
        scalar(ui, c, "tint", "继承颜色 ", 0., 0., 1.);
    });
    ui.horizontal_wrapped(|ui| {
        scalar(ui, c, "jitter", "随机变化 ", 0., 0., 1.);
    });
    vector(ui, c, "offset", "位置偏移", [0.; 3]);
    vector(ui, c, "rotation", "旋转角度", [0.; 3]);
    check(ui, r, "flash", "不够时改单闪", false);
    ui.small("逐刻预留，依次尝试完整、半量、轮廓。");
    if button(ui, "移除子图案") {
        r.as_object_mut().unwrap().remove("pattern");
        edit.part = 1;
    }
}

impl Studio {
    pub(in crate::studio) fn drop_on_trace(&mut self, asset: Asset, slot: usize, progress: f64) {
        let edit = &mut self.channels.events;
        let r = &mut self.doc["emitters"][self.selected]["emission"]["events"]["rules"][edit.rule];
        if !r.is_object() {
            return;
        }
        if let Err(e) = asset.attach(r, self.workspace.project.as_ref()) {
            self.message = format!("{e:#}");
            return;
        }
        r.as_object_mut().unwrap().remove("parent");
        r["on"] = json!("progress");
        r["progress"] = json!(progress.clamp(0., 1.));
        r["slots"] = json!([slot]);
        r["delay"] = json!(0);
        r["pattern"]["gather"] = json!("each");
        if !r["pattern"]["motion"].is_object() {
            r["pattern"]["motion"] = json!({"attach":"heading"});
        }
        edit.focus(0, None);
        edit.local = false;
        edit.part = 4;
        self.running = false;
        self.finish_edit();
    }
    pub(in crate::studio) fn drop_pattern(&mut self, asset: Asset) {
        let edit = &mut self.channels.events;
        let rule =
            &mut self.doc["emitters"][self.selected]["emission"]["events"]["rules"][edit.rule];
        if let Err(e) = asset.attach(rule, self.workspace.project.as_ref()) {
            self.message = format!("{e:#}");
            return;
        }
        edit.part = 3;
        self.finish_edit();
    }
    pub(in crate::studio) fn enter_child(&mut self) -> Result<()> {
        ensure!(
            self.exporting.is_none() && self.can_render(),
            "请先完成当前操作"
        );
        let i = self.channels.events.rule;
        let r = &self.doc["emitters"][self.selected]["emission"]["events"]["rules"][i];
        let c = &r["pattern"];
        let id = c["source"]["id"].as_str().context("选择一份子图案")?;
        let mut child = Self::fresh()?;
        child.root = self.root.clone();
        child.invert_x = self.invert_x;
        child.load_configured(&source_bytes(&c["source"])?, Default::default())?;
        if c["linked"] == true
            && let Some(p) = &self.workspace.project
        {
            let original = p.raw_effect(id)?;
            let live: Value = serde_json::from_slice(&p.resolve_behaviors(original.clone())?)?;
            ensure!(live == c["source"], "工程源已变化，请先同步或解除关联");
            child.workspace.opened = Some((id.into(), original));
        }
        let start = self.active_batch().map_or(self.tick, |(_, b)| b.start);
        let den = r["ticks"].as_u64().unwrap_or(5).saturating_sub(1);
        let age = u64::from(self.tick.saturating_sub(start)).min(den);
        let first = c["from"].as_u64().unwrap_or(0);
        let last = c["to"].as_u64().unwrap_or(0);
        let source_tick = self
            .active_batch()
            .and_then(|(_, b)| {
                b.instances.get(
                    self.channels
                        .events
                        .anchor
                        .min(b.instances.len().saturating_sub(1)),
                )
            })
            .map_or_else(
                || (first + ((last - first) * age + den / 2) / den.max(1)) as u32,
                |u| u.pose(self.tick).source_tick,
            );
        child.seek(source_tick);
        child.undo.clear();
        child.redo.clear();
        child.running = false;
        child.message = "正在编辑子图案。局部缩放、朝向和颜色将在返回时叠加。".into();
        self.running = false;
        let parent = std::mem::replace(self, child);
        self.parent = Some(Box::new(parent));
        Ok(())
    }
    pub(in crate::studio) fn apply_child(&mut self) -> Result<()> {
        let original = self.workspace.opened.as_ref();
        let parent = self.parent.as_mut().context("找不到原作品")?;
        let mut doc = parent.doc.clone();
        let selected = parent.selected;
        let rule = parent.channels.events.rule;
        let c = &mut doc["emitters"][selected]["emission"]["events"]["rules"][rule]["pattern"];
        let id = c["source"]["id"]
            .as_str()
            .context("源图案已失效")?
            .to_string();
        ensure!(self.doc["id"] == id, "子图案编辑时请保留原 ID");
        if original.is_some() {
            for layer in doc["emitters"].as_array_mut().unwrap() {
                if let Some(rules) = layer
                    .pointer_mut("/emission/events/rules")
                    .and_then(Value::as_array_mut)
                {
                    for r in rules {
                        if r["pattern"]["linked"] == true && r["pattern"]["source"]["id"] == id {
                            looks::replace_source(&mut r["pattern"], self.doc.clone());
                        }
                    }
                }
            }
        } else {
            looks::replace_source(c, self.doc.clone());
            if c["linked"] == true {
                c["linked"] = json!(false);
            }
        }
        let bytes = source_bytes(&doc)?;
        Effect::parse(&bytes)?;
        if let Some((_, base)) = original {
            let p = parent.workspace.project.as_mut().context("工程已关闭")?;
            let old = &parent.doc["emitters"][selected]["emission"]["events"]["rules"][rule]["pattern"]
                ["source"];
            ensure!(
                serde_json::from_slice::<Value>(&p.read(&id)?)? == *old,
                "工程源或共享行为已修改，取消写回"
            );
            p.save(&id, &source_bytes(&self.doc)?, Some(base))?;
        }
        parent.doc = doc;
        parent.finish_edit();
        parent.message = if original.is_some() {
            format!("已写回 {id}，其他作品在下次打开或构建时同步")
        } else {
            "已更新当前子图案，可撤销".into()
        };
        Ok(())
    }
}
