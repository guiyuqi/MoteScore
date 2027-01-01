//! Keep immutable source clips separate from occurrence edits. The preview
//! compiles a scratch copy against the actual destination contact and budget.
use super::*;
use mcfx::{effect::Effect, project::ResponseClip};
use std::path::{Path, PathBuf};
#[derive(Default)]
pub(super) struct Shelf {
    root: Option<PathBuf>,
    rows: Vec<(String, String)>,
    selected: Option<(String, Preview)>,
    message: String,
    update: Option<Upgrade>,
}
pub(in crate::studio::ride) struct DropAsset {
    root: PathBuf,
    id: String,
    event: String,
}
struct Upgrade {
    snapshot: Vec<u8>,
    clip: String,
    revision: String,
    doc: Value,
    summary: String,
}
struct Preview {
    event: String,
    snapshot: Vec<u8>,
    layers: Vec<String>,
    peak: usize,
    total: usize,
    count: usize,
    trimmed: usize,
    dots: Vec<(egui::Vec2, egui::Color32, f32)>,
}
impl Preview {
    fn sketch(&self, ui: &mut Ui) {
        if self.dots.is_empty() {
            return;
        }
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 99.), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 5., egui::Color32::from_rgb(13, 22, 32));
        let bounds = self
            .dots
            .iter()
            .fold(egui::vec2(0.1, 0.1), |v, (pt, ..)| v.max(pt.abs()));
        let scale = (rect.width() / bounds.x).min(rect.height() / bounds.y) * 0.44;
        for &(pt, color, radius) in &self.dots {
            painter.circle_filled(rect.center() + scale * pt, radius, color);
        }
        ui.small("离当前刻最近的一触 · 叠印各层初始、+6、+15 刻");
    }
}
impl Studio {
    fn document_with_asset(&self, root: &Path, id: &str, event: &str) -> Result<(Value, usize)> {
        ensure!(
            self.workspace
                .project
                .as_ref()
                .is_some_and(|p| p.root == root),
            "当前工程已改变"
        );
        ensure!(
            self.doc["responses"][self.ride.cue]["id"] == event,
            "当前响应已改变"
        );
        let asset = ResponseClip::open(root, id)?;
        let index = self.doc["responses"]
            .as_array()
            .context("请选择响应")?
            .len();
        let name = free_id(&self.doc, "clip");
        let doc = clip::install(&self.doc, &asset, &name, event)?;
        Ok((doc, index))
    }
    pub(in crate::studio::ride) fn place_response_asset(&mut self, payload: &DropAsset) {
        match self.document_with_asset(&payload.root, &payload.id, &payload.event) {
            Ok((doc, index)) => {
                if self.install_clip(doc, index) {
                    self.ride.page = Page::Clips;
                    self.ride.rack.scope = Scope::Group;
                    self.ride.rack.expanded = true;
                }
            }
            Err(e) => self.message = format!("无法加入片段 · {e:#}"),
        }
    }
}
impl Shelf {
    fn refresh(&mut self, root: &Path) -> Result<()> {
        self.rows.clear();
        self.update = None;
        self.selected = None;
        self.root = Some(root.to_owned());
        for id in ResponseClip::list(root)? {
            let asset = ResponseClip::open(root, &id);
            let text = match asset {
                Ok(v) => format!(
                    "{} · {} 层 · {}",
                    label(&v["clip"]),
                    v["layers"].as_array().map_or(0, Vec::len),
                    &id[9..15]
                ),
                Err(e) => format!("{id} · {e}"),
            };
            self.rows.push((id, text));
        }
        Ok(())
    }
    fn preview(&self, app: &Studio, root: &Path, id: &str, event: &str) -> Result<Preview> {
        let (doc, index) = app.document_with_asset(root, id, event)?;
        let fx = Effect::parse(&serde_json::to_vec(&doc)?)?;
        let mut count = 0;
        let mut trimmed = 0;
        let mut layers = vec![];
        for r in &doc["responses"].as_array().unwrap()[index..] {
            layers.push(format!(
                "{} · +{}t",
                r["target"].as_str().unwrap(),
                r["delay"]
            ));
            for i in fx.ride_plan.instances.iter().filter(|i| i.event == r["id"]) {
                count += 1;
                trimmed += usize::from(i.clipped || !i.active || i.assigned < i.limit);
            }
        }
        let mut dots = vec![];
        let plan = &fx.ride_plan;
        // Keep this contact-specific. Preview the imported layers only and
        // honour the point owner mask after the destination limits are applied.
        if fx.counts.peak <= 4096
            && let Some(focus) = plan
                .instances
                .iter()
                .filter(|h| h.event == doc["responses"][index]["id"])
                .min_by_key(|h| h.contact.tick.abs_diff(app.tick))
        {
            for h in plan.instances.iter().filter(|h| {
                h.active
                    && h.key == focus.key
                    && doc["responses"].as_array().unwrap()[index..]
                        .iter()
                        .any(|r| r["id"] == h.event)
            }) {
                for dt in [0, 6, 15] {
                    let t = h.start.saturating_add(dt);
                    if t >= doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 {
                        continue;
                    }
                    for point in fx
                        .frame(t)?
                        .into_iter()
                        .filter(|p| {
                            p.emitter == h.target && plan.owns(&h.event, h.occurrence, t, p.index)
                        })
                        .take(192)
                    {
                        let [x, y, z] = std::array::from_fn(|i| {
                            (point.position[i] - h.contact.position[i]) as f32
                        });
                        let [r, g, b] = point.dust.color.map(|v| (255. * v) as u8);
                        dots.push((
                            egui::vec2(x - 0.3 * z, -y + 0.37 * z),
                            egui::Color32::from_rgba_unmultiplied(r, g, b, 212),
                            (point.dust.scale as f32 * 3.).clamp(1., 3.),
                        ));
                    }
                }
            }
        }
        Ok(Preview {
            dots,
            event: event.into(),
            snapshot: app.snapshot.clone(),
            layers,
            peak: fx.counts.peak,
            total: fx.counts.total,
            count,
            trimmed,
        })
    }
    fn browse(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        clip: Option<&Clip>,
        event: &str,
    ) -> Result<()> {
        let Some(root) = app.workspace.project.as_ref().map(|p| p.root.clone()) else {
            ui.label("请先关联数据包工程。独立文件已含完整片段，可直接导出。");
            return Ok(());
        };
        if self.root.as_ref() != Some(&root) {
            self.refresh(&root)?;
            self.message.clear();
        }
        ui.horizontal_wrapped(|ui| -> Result<()> {
            if let Some(c) = clip
                && button(ui, "保存片段快照")
            {
                let asset = clip::snapshot(&app.doc, &c.id)?;
                ResponseClip::save(&root, &asset)?;
                self.refresh(&root)?;
                self.message = "已写入工程，保留源参数和图层，不保存单次覆盖。".into();
            }
            if button(ui, "刷新片段库") {
                self.refresh(&root)?;
            }
            Ok(())
        })
        .inner?;
        ui.small("点选预览负载，拖至时间轴或视口，沿用当前触发条件新增一份片段。");
        if let Some(c) = clip
            && let Some(rev) = &c.revision
        {
            ui.label(format!("当前关联 · {} · 内含可离线播放的副本", &rev[9..15]));
            if button(ui, "查看工程引用") {
                let uses = ResponseClip::references(app.workspace.project.as_ref().unwrap(), rev)?;
                self.message = format!(
                    "已保存的引用 {} 处 · {}",
                    uses.len(),
                    uses.iter()
                        .take(12)
                        .map(|(fx, id)| format!("{fx}/{id}"))
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
            }
            if button(ui, "转为独立副本") {
                let mut local = c.clone();
                local.revision = None;
                app.ride_apply(vec![Edit::Clip { clip: local }]);
                self.update = None;
                return Ok(());
            }
        }
        let mut pick = None;
        for (id, title) in &self.rows {
            let r = ui.add(egui::Button::new(title).sense(egui::Sense::click_and_drag()));
            r.dnd_set_drag_payload(DropAsset {
                root: root.clone(),
                id: id.clone(),
                event: event.into(),
            });
            if r.clicked() {
                pick = Some(id.clone());
            }
        }
        if let Some(id) = pick {
            self.update = None;
            self.selected = None;
            let p = self.preview(app, &root, &id, event)?;
            self.selected = Some((id, p));
            self.message.clear();
        }
        if let Some((id, p)) = &self.selected {
            if p.snapshot != app.snapshot || p.event != event {
                ui.label("作品或触点已变，重新点选查看负载。");
            } else {
                ui.colored_label(MINT, format!("合成后峰值 {} · 总量 {}", p.peak, p.total));
                p.sketch(ui);
                ui.label(p.layers.join(" / "));
                ui.label(format!("{} 个图层实例 · 裁剪或静音 {}", p.count, p.trimmed));
                let standalone = button(ui, "加入当前触点");
                if standalone || button(ui, "关联加入") {
                    let (d, i) = if standalone {
                        app.document_with_asset(&root, id, event)?
                    } else {
                        (
                            ResponseClip::install_linked(
                                &root,
                                &app.doc,
                                id,
                                &free_id(&app.doc, "clip"),
                                event,
                            )?,
                            app.doc["responses"].as_array().context("请选择响应")?.len(),
                        )
                    };
                    if app.install_clip(d, i) {
                        self.selected = None;
                    }
                    return Ok(());
                }
            }
            if let Some(c) = clip
                && c.revision.as_ref().is_some_and(|r| r != id)
            {
                if button(ui, "预览替换当前关联") {
                    self.update = None;
                    let doc = ResponseClip::preview_update(&root, &app.doc, &c.id, id)?;
                    let fx = Effect::parse(&serde_json::to_vec(&doc)?)?;
                    let old = &app.effect.counts;
                    let summary = format!(
                        "仅更新 {} · 峰值从 {} 到 {} · 总量从 {} 到 {} · 保留单次覆盖。新版会替换参数定义、驱动曲线、输出绑定和图层优先级。",
                        c.id, old.peak, fx.counts.peak, old.total, fx.counts.total
                    );
                    self.update = Some(Upgrade {
                        snapshot: app.snapshot.clone(),
                        clip: c.id.clone(),
                        revision: id.clone(),
                        doc,
                        summary,
                    });
                    self.message.clear();
                }
                if let Some(u) = &self.update
                    && u.snapshot == app.snapshot
                    && u.clip == c.id
                    && u.revision == *id
                {
                    ui.colored_label(MINT, &u.summary);
                    if button(ui, "应用到当前作品") {
                        let doc = ResponseClip::preview_update(&root, &app.doc, &c.id, id)?;
                        ensure!(doc == u.doc, "片段已变，请重新预览");
                        app.doc = doc;
                        if let Ok(Some(prev)) = app.validate_edit() {
                            app.remember(prev);
                            app.running = false;
                            self.message = "已更新当前片段，可撤销。其他作品未改动。".into();
                        }
                        self.update = None;
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui, clip: Option<&Clip>, event: &str) {
        if let Err(e) = self.browse(app, ui, clip, event) {
            self.message = format!("片段库 · {e:#}");
        }
        if !self.message.is_empty() {
            ui.colored_label(egui::Color32::GOLD, &self.message);
        }
    }
}
#[cfg(test)]
pub(super) fn exercise_asset(app: &mut Studio, root: &Path) -> Result<()> {
    let asset = clip::snapshot(&app.doc, "pool")?;
    let id = ResponseClip::save(root, &asset)?;
    let before = app.snapshot.clone();
    let preview = Shelf::default().preview(app, root, &id, "splash")?;
    assert_eq!(preview.layers.len(), 2);
    assert!(!preview.dots.is_empty());
    assert_eq!(preview.count, 6);
    assert_eq!(app.snapshot, before);
    app.place_response_asset(&DropAsset {
        root: root.into(),
        id: id.clone(),
        event: "splash".into(),
    });
    ensure!(
        app.doc["response_clips"].as_array().unwrap().len() == 2,
        "{}",
        app.message
    );
    app.history(true);
    assert_eq!(app.snapshot, before);
    assert_eq!(ResponseClip::open(root, &id)?, asset);
    Ok(())
}
