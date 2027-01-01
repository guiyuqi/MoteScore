//! Clip authoring shares the response plan used by the exporter. Keep source,
//! occurrence and individual-layer edits distinct, even when they coincide.
use super::super::{assembly::hit, layers};
use super::*;
use anyhow::{Context, Result, ensure};
use mcfx::effect::{
    contact::independent::{Accent, InstanceEdit},
    ride::{
        Repeat,
        clip::{self, Clip},
    },
};
mod lane;
#[cfg(test)]
mod tests;
pub(super) use lane::Slide;
pub(super) mod params;
mod shelf;
pub(super) use shelf::DropAsset;

#[derive(Default, PartialEq, Clone, Copy)]
enum Scope {
    #[default]
    Group,
    Source,
    Layers,
    Params,
    Shelf,
}
#[derive(Default)]
pub(super) struct Rack {
    scope: Scope,
    builder: Builder,
    shelf: shelf::Shelf,
    params: params::Editor,
    checked: std::collections::BTreeSet<String>,
    pub(super) expanded: bool,
}
pub(super) fn owner(d: &Value, event: &str) -> Option<Clip> {
    let v = d["response_clips"].as_array()?.iter().find(|x| {
        x["events"]
            .as_array()
            .is_some_and(|a| a.iter().any(|e| e == event))
    })?;
    serde_json::from_value(v.clone()).ok()
}
pub(super) fn entry(clip: &Clip, key: &str) -> InstanceEdit {
    clip.edits
        .iter()
        .find(|x| x.key == key)
        .cloned()
        .unwrap_or_else(|| InstanceEdit {
            key: key.into(),
            ..Default::default()
        })
}
fn free_id(d: &Value, prefix: &str) -> String {
    (1..)
        .map(|i| format!("{prefix}{i}"))
        .find(|name| {
            ["emitters", "rides", "responses", "response_clips"]
                .into_iter()
                .all(|field| {
                    !d[field]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|x| x["id"] == *name)
                })
        })
        .unwrap()
}
fn controls(ui: &mut Ui, x: &mut Accent) {
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut x.delay)
                .range(-256..=256)
                .suffix(" 刻")
                .prefix("错拍 "),
        );
        ui.add(
            DragValue::new(&mut x.scale)
                .range(0.01..=16.)
                .speed(0.01)
                .prefix("尺寸 "),
        );
    });
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut x.angle)
                .range(-1080.0..=1080.)
                .prefix("旋转 ")
                .suffix("°"),
        );
        let mut rgb = x.tint.map(|v| v as f32);
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            x.tint = rgb.map(f64::from);
        }
    });
    vector(ui, &mut x.offset);
}
struct Builder {
    count: u32,
    life: u32,
    size: f64,
    delay: u32,
    color: [f32; 3],
}
impl Default for Builder {
    fn default() -> Self {
        Self {
            count: 18,
            life: 36,
            size: 1.4,
            delay: 0,
            color: [0.36, 0.85, 1.],
        }
    }
}
impl Builder {
    // Add a shape with its own local envelope. Existing routes and contact
    // settings are copied verbatim, but the new style has no per-hit edits.
    fn build(
        &self,
        d: &Value,
        track: &str,
        template: Option<&Response>,
        kind: &str,
    ) -> Result<(Value, usize)> {
        let n = d["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少作品时长")? as u32;
        ensure!(n >= 2, "作品至少需要两刻");
        let mut doc = d.clone();
        let mut source = layers::layer(kind, n);
        let end = self.life.min(n).max(2);
        let span = (end - 1) as f64;
        let [r, g, b] = self.color;
        let settings = &mut source["source"]["settings"];
        settings["count"] = json!({"const":self.count});
        settings["radius"] = json!({"keyframes":[{"tick":0,"value":0.09},{"tick":end-1,"value":self.size,"easing":"smooth"}]});
        source["output"]["config"]["color"] = json!({"const":[r,g,b]});
        source["output"]["config"]["scale"] =
            json!({"keyframes":[{"tick":0,"value":0.55},{"tick":end-1,"value":0.12}]});
        source["schedule"] = json!({"type":"repeating","start_tick":0,"end_tick":end,"interval_ticks":if span>=12.{3}else{1}});
        let es = doc["emitters"].as_array_mut().context("没有图层")?;
        if es.len() == 1 && es[0]["id"] == "empty_canvas" && es[0]["density"]["const"] == 0. {
            es.clear();
        }
        ensure!(es.len() < 128, "图层已满");
        let index = layers::append(es, source);
        let target = es[index]["id"].clone();
        let mut response: Response = serde_json::from_value(
            json!({"id":free_id(&doc,"event"),"source":track,"target":target,"at":0,"anchor":[0.,0.,0.]}),
        )?;
        let mut clip = Clip {
            id: free_id(&doc, "clip"),
            label: "新片段".into(),
            ..Default::default()
        };
        let mut batch = Repeat::default();
        if let Some(r) = template {
            clip = owner(&doc, &r.id).context("请选择一份源片段")?;
            ensure!(clip.events.len() < 8, "片段最多八层");
            ensure!(clip.detached.is_empty(), "已解除的实例不能新增关联层");
            response = Response {
                id: response.id,
                target: response.target,
                delay: 0,
                anchor: [0.; 3],
                at: 0,
                velocity: 0.,
                ..r.clone()
            };
            let old = r.repeat.as_ref().context("请选择重复响应")?;
            batch.every = old.every;
            batch.only_key = old.only_key.clone();
            batch.max = old.max;
            batch.merge = old.merge;
            batch.window = old.window;
        }
        response.repeat = Some(batch);
        response.delay = self.delay.min(n - 1);
        clip.events.push(response.id.clone());
        let row = d["responses"].as_array().map_or(0, Vec::len);
        Ok((
            edit::apply(
                &doc,
                vec![
                    Edit::Link {
                        response: Box::new(response),
                    },
                    Edit::Clip { clip },
                ],
            )?,
            row,
        ))
    }
    fn panel(
        &mut self,
        ui: &mut Ui,
        app: &mut Studio,
        track: &str,
        template: Option<&Response>,
    ) -> bool {
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut self.count)
                    .prefix("点数 ")
                    .range(6..=256),
            );
            ui.add(
                DragValue::new(&mut self.life)
                    .prefix("时长 ")
                    .suffix(" 刻")
                    .range(2..=256),
            );
        });
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut self.size)
                    .prefix("半径 ")
                    .range(0.1..=16.)
                    .speed(0.01),
            );
            ui.add(
                DragValue::new(&mut self.delay)
                    .prefix("延迟 ")
                    .range(0..=256),
            );
            ui.color_edit_button_rgb(&mut self.color);
        });
        ui.horizontal_wrapped(|ui| {
            for (shape, title) in [
                ("ring", "环形层"),
                ("sphere", "球面层"),
                ("polygon", "星形层"),
            ] {
                if button(ui, title) {
                    match self.build(&app.doc, track, template, shape) {
                        Ok((doc, index)) => return app.install_clip(doc, index),
                        Err(e) => app.message = format!("无法新增图层 · {e:#}"),
                    }
                }
            }
            false
        })
        .inner
    }
}
impl Studio {
    pub(super) fn current_clip(&self) -> Option<Clip> {
        owner(
            &self.doc,
            self.doc["responses"][self.ride.cue]["id"].as_str()?,
        )
    }
    fn install_clip(&mut self, doc: Value, index: usize) -> bool {
        self.doc = doc;
        if let Ok(Some(prev)) = self.validate_edit() {
            self.remember(prev);
            self.ride.cue = index;
            self.ride.instance.clear();
            self.running = false;
            let info = &self.effect.ride_plan.cues[index];
            if let Some(hit) = info.contact {
                self.jump(hit.tick);
                self.message = "已添加片段图层 · 在时间轴拖动上排改整组，下排只改一层".into();
            } else {
                self.message = "已添加片段图层 · 尚未触发，请调整航线或接触面".into();
            }
            return true;
        }
        false
    }
}
#[cfg(test)]
impl Studio {
    pub(in crate::studio) fn focus_clip_parameters(&mut self) -> bool {
        if !self.focus_first_clip() {
            return false;
        }
        self.ride.rack.scope = Scope::Params;
        true
    }
}
impl Rack {
    fn ungrouped(&mut self, ui: &mut Ui, app: &mut Studio, r: &Track, event: &str) {
        let mut ids = vec![];
        let mut choices = vec![];
        for c in app.doc["responses"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["source"] == r.id && c["repeat"].is_object())
        {
            let id = c["id"].as_str().unwrap();
            if owner(&app.doc, id).is_some() {
                continue;
            }
            let text = app.doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == c["target"])
                .map_or_else(|| id.to_string(), label);
            choices.push((id.to_owned(), text));
        }
        if !choices.is_empty() && choices.iter().any(|(id, _)| id == event) {
            ui.label("勾选共用触点的响应层");
            for (id, title) in choices {
                let mut on = id == event || self.checked.contains(&id);
                if ui
                    .add_enabled(id != event, egui::Checkbox::new(&mut on, title))
                    .changed()
                {
                    if on {
                        self.checked.insert(id.clone());
                    } else {
                        self.checked.remove(&id);
                    }
                }
                if on {
                    ids.push(id);
                }
            }
            if button(ui, "合为片段")
                && app.ride_apply(vec![Edit::Clip {
                    clip: Clip {
                        id: free_id(&app.doc, "clip"),
                        label: "新片段".into(),
                        events: ids,
                        ..Default::default()
                    },
                }])
            {
                self.checked.clear();
                return;
            }
            ui.separator();
        } else if !event.is_empty() {
            ui.label("已有响应可在「触发」中改为每次触发，随后选择要合并的层。");
        }
        ui.label("新建片段 · 向下穿过 Y=0 时触发");
        self.builder.panel(ui, app, &r.id, None);
        ui.small("在「航线」中把起点拖至水平面上方，终点拖至下方。在「触发」中更换条件。");
    }
    pub(super) fn panel(&mut self, app: &mut Studio, ui: &mut Ui, r: &Track) {
        let idx = response_picker(ui, &app.doc, &r.id, &mut app.ride.cue);
        let Some(mut clip) = idx.and_then(|_| app.current_clip()) else {
            let event = idx
                .and_then(|j| app.doc["responses"][j]["id"].as_str())
                .unwrap_or_default()
                .to_string();
            self.ungrouped(ui, app, r, &event);
            if !event.is_empty() && app.doc["responses"][app.ride.cue]["repeat"].is_object() {
                ui.collapsing("从片段库复用", |ui| {
                    self.shelf.show(app, ui, None, &event)
                });
            }
            return;
        };
        let cue: Response =
            serde_json::from_value(app.doc["responses"][app.ride.cue].clone()).unwrap();
        let hits = app
            .effect
            .ride_plan
            .instances
            .iter()
            .filter(|h| h.event == cue.id && !clip.detached.contains(&h.key))
            .cloned()
            .collect::<Vec<_>>();
        let selected = hits
            .iter()
            .find(|h| h.key == app.ride.instance)
            .or_else(|| {
                hits.iter()
                    .min_by_key(|h| h.contact.tick.abs_diff(app.tick))
            });
        let head = if clip.label.is_empty() {
            &clip.id
        } else {
            &clip.label
        };
        ui.colored_label(
            MINT,
            format!("{head} · {} 层 · {} 触发", clip.events.len(), hits.len()),
        );
        if let Some(h) = selected {
            app.ride.instance = h.key.clone();
        }
        ui.horizontal_wrapped(|ui| {
            for h in &hits {
                if ui
                    .selectable_label(h.key == app.ride.instance, format!("{}t", h.contact.tick))
                    .clicked()
                {
                    app.ride.instance = h.key.clone();
                    app.jump(h.contact.tick);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (s, name) in [
                (Scope::Group, "本次"),
                (Scope::Source, "源片段"),
                (Scope::Layers, "图层"),
                (Scope::Params, "参数"),
                (Scope::Shelf, "片段库"),
            ] {
                hit(ui.selectable_value(&mut self.scope, s, name), name);
            }
        });
        match self.scope {
            Scope::Group => {
                let Some(h) = hits.iter().find(|h| h.key == app.ride.instance) else {
                    ui.label("还没有有效触点。请在「航线」「触发」检查穿越条件。");
                    return;
                };
                let batch: Vec<_> = app
                    .effect
                    .ride_plan
                    .instances
                    .iter()
                    .filter(|x| x.key == h.key && clip.events.contains(&x.event))
                    .collect();
                let assigned: u32 = batch.iter().map(|x| x.assigned).sum();
                let limit: u32 = batch.iter().map(|x| x.limit).sum();
                let blocked = assigned < limit || batch.iter().any(|x| !x.active || x.clipped);
                ui.colored_label(
                    if blocked { egui::Color32::GOLD } else { DIM },
                    format!(
                        "第 {} 次 · {assigned}/{limit} 点{}",
                        h.occurrence,
                        if blocked {
                            " · 请检查裁剪或静音"
                        } else {
                            ""
                        }
                    ),
                );
                let mut e = entry(&clip, &h.key);
                let orig = e.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.expanded, "展开图层");
                    ui.checkbox(&mut e.locked, "保护");
                    ui.checkbox(&mut e.muted, "静音");
                });
                controls(ui, &mut e.transform);
                ui.collapsing("本次显隐", |ui| {
                    for (j, event) in clip.events.iter().enumerate() {
                        let mut show = !e.hidden.contains(&j);
                        if ui.checkbox(&mut show, event).changed() {
                            if show {
                                e.hidden.retain(|k| *k != j)
                            } else {
                                e.hidden.push(j);
                            }
                        }
                    }
                });
                if e != orig {
                    app.ride_property(Edit::ClipInstance {
                        id: clip.id.clone(),
                        edit: e,
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if clip.edits.iter().any(|v| v.key == h.key) && button(ui, "重置整组") {
                        app.ride_apply(vec![Edit::ResetClipInstance {
                            id: clip.id.clone(),
                            key: h.key.clone(),
                        }]);
                    }
                    if ui
                        .button("单次独立")
                        .on_hover_text("将这一组变为独立响应，保留原始接触关系，停止跟随源片段调整")
                        .clicked()
                    {
                        app.ride_apply(vec![Edit::DetachClip {
                            id: clip.id.clone(),
                            key: h.key.clone(),
                        }]);
                    }
                });
                ui.small("拖中心移动本组，拖外柄调尺寸。展开后拖色条调单层，双击进入源动画。");
            }
            Scope::Source => {
                let before = clip.clone();
                ui.label("作用于全部关联实例，保留单次覆盖");
                ui.add(
                    egui::TextEdit::singleline(&mut clip.label)
                        .hint_text("片段名称")
                        .char_limit(48),
                );
                controls(ui, &mut clip.transform);
                ui.collapsing("采样上限与层优先级", |ui| {
                    ui.label("0 为不限制，仍受作品预算约束");
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            DragValue::new(&mut clip.peak)
                                .prefix("逐刻 ")
                                .range(0..=16384),
                        );
                        ui.add(
                            DragValue::new(&mut clip.total)
                                .prefix("总量 ")
                                .range(0..=1_000_000),
                        );
                    });
                    if button(ui, "取消本片段的限制") {
                        clip.peak = 0;
                        clip.total = 0;
                        clip.priorities.clear();
                    }
                    for event in &clip.events {
                        let mut priority = clip.priorities.get(event).copied().unwrap_or(50);
                        if ui
                            .add(egui::Slider::new(&mut priority, 0..=100).text(event))
                            .changed()
                        {
                            clip.priorities.insert(event.clone(), priority);
                        }
                    }
                });
                if clip != before {
                    app.ride_property(Edit::Clip { clip: clip.clone() });
                }
                ui.horizontal_wrapped(|ui| {
                    if button(ui, "还原源参数") {
                        clip.transform = Default::default();
                        app.ride_apply(vec![Edit::Clip { clip: clip.clone() }]);
                    }
                    if ui
                        .button("烘焙解组")
                        .on_hover_text("将参数写回各响应层，取消共享片段。")
                        .clicked()
                    {
                        app.ride_apply(vec![Edit::Unclip {
                            id: clip.id.clone(),
                        }]);
                    }
                });
            }
            Scope::Layers => {
                self.expanded = true;
                if clip.events.len() < 8 && self.builder.panel(ui, app, &r.id, Some(&cue)) {
                    return;
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if button(ui, "编辑源图层") {
                        app.open_response_layer(&cue);
                    }
                    if button(ui, "本层单次调整") {
                        app.ride.page = Page::Score;
                    }
                });
                for event in &clip.events {
                    if let Some(x) = app
                        .effect
                        .ride_plan
                        .instances
                        .iter()
                        .find(|x| x.event == *event && x.key == app.ride.instance)
                    {
                        ui.label(format!(
                            "{event}   {}t · {}/{} 点",
                            x.start, x.assigned, x.limit
                        ));
                    }
                }
            }
            Scope::Params => self.params.show(ui, app, &mut clip, &hits),
            Scope::Shelf => self.shelf.show(app, ui, Some(&clip), &cue.id),
        }
        let lost = clip
            .edits
            .iter()
            .filter(|e| !hits.iter().any(|h| h.key == e.key))
            .count();
        if lost > 0 {
            ui.colored_label(
                egui::Color32::GOLD,
                format!("{lost} 项整组调整尚未匹配，保留以便恢复原接触"),
            );
        }
    }
}

// Shared conditions include the geometric test and sampling stride. Timing,
// colour, relative animation and admission caps stay local to each layer.
pub(super) fn synchronize(doc: &Value, ops: Vec<Edit>) -> Vec<Edit> {
    let mut expanded = vec![];
    for op in ops {
        if let Edit::Link { response: r } = &op
            && let Some(clip) = owner(doc, &r.id)
        {
            for id in clip.events.into_iter().filter(|id| *id != r.id) {
                let Some(raw) = doc["responses"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|v| v["id"] == id))
                else {
                    continue;
                };
                let Ok(mut other) = serde_json::from_value::<Response>(raw.clone()) else {
                    continue;
                };
                let before = json!(other);
                other.kind = r.kind;
                other.level = r.level;
                other.center = r.center;
                other.radius = r.radius;
                other.other = r.other.clone();
                other.from = r.from;
                other.until = r.until;
                other.cooldown = r.cooldown;
                other.margin = r.margin;
                other.occurrence = r.occurrence;
                other.socket = r.socket.clone();
                if let (Some(a), Some(b)) = (&mut other.repeat, &r.repeat) {
                    a.every = b.every;
                    if other.socket.as_ref().is_none_or(|s| s.layer.is_none()) {
                        a.inherit_color = 0.;
                    }
                }
                if json!(other) != before {
                    expanded.push(Edit::Link {
                        response: Box::new(other),
                    });
                }
            }
        }
        expanded.push(op);
    }
    expanded
}
