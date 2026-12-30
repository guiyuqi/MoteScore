//! Explicit copy/paste exchange. A preview never replaces the open document.
use super::{Camera, DIM, GOLD, MINT, Studio, Ui, button, egui, hit};
use anyhow::{Context, Result, ensure};
use mcfx::{
    effect::Effect,
    exchange::{Candidate, Draft, PATCH_BYTES, Selection},
    quality::{Band, totals},
};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Exchange {
    ticket: Option<Ticket>,
    input: String,
    problem: String,
    preview: Option<Box<Preview>>,
}

struct Ticket {
    draft: Draft,
    project: Option<PathBuf>,
    id: String,
}

struct Preview {
    candidate: Candidate,
    effect: Effect,
    band: Band,
    first_change: Option<u32>,
    first_appearance: Option<u32>,
    summary: String,
}

impl Ticket {
    fn current(&self, app: &Studio) -> bool {
        self.draft.document.as_bytes() == app.snapshot
            && app.perf.policy == self.draft.policy
            && app.workspace.id == self.id
            && app.workspace.project.as_ref().map(|p| &p.root) == self.project.as_ref()
    }

    fn check(&self, app: &Studio) -> Result<()> {
        ensure!(
            self.current(app) && serde_json::to_vec(&app.doc)? == app.snapshot,
            "作品、工程或预算有变化，请重新复制草稿并试算"
        );
        ensure!(
            !app.pen_dragging() && app.drag_start.is_none(),
            "请先结束拖动"
        );
        Ok(())
    }
}

impl Exchange {
    fn copy(&mut self, app: &Studio) -> Result<String> {
        let mut draft = Draft::copy(&app.doc, &app.perf.policy)?;
        draft.selection = app.doc["emitters"][app.selected]["id"]
            .as_str()
            .map(|id| Selection {
                emitter: id.to_owned(),
                tick: app.tick,
            });
        draft.validate()?;
        let ticket = Ticket {
            draft,
            project: app.workspace.project.as_ref().map(|p| p.root.clone()),
            id: app.workspace.id.clone(),
        };
        ticket.check(app)?;
        let text = serde_json::to_string(&ticket.draft)?;
        self.ticket = Some(ticket);
        self.input.clear();
        self.preview = None;
        Ok(text)
    }

    fn inspect(&mut self, app: &Studio) -> Result<()> {
        self.preview = None;
        let ticket = self.ticket.as_ref().context("请先复制草稿")?;
        ticket.check(app)?;
        let candidate = ticket.draft.preview(&self.input)?;
        let mut effect = Effect::parse(&serde_json::to_vec(&candidate.document)?)?;
        let a = totals(
            app.effect
                .source_profile()
                .context("原稿负载超出分析范围")?,
        );
        let b = totals(effect.source_profile().context("候选负载超出分析范围")?);
        for k in [
            "peak_sites",
            "particle_commands",
            "peak_requested",
            "requested_particles",
        ] {
            ensure!(b[k].as_u64() <= a[k].as_u64(), "候选超过原稿的发射预算");
        }
        let band = app.perf.band();
        effect.set_output(&app.perf.policy, band)?;
        let before = app.effect.load_profile().context("原稿负载超出分析范围")?;
        let after = effect.load_profile().context("候选负载超出分析范围")?;
        let mut first_change = before
            .iter()
            .zip(after)
            .position(|(a, b)| a.commands != b.commands)
            .map(|i| i as u32);
        let mut first_appearance = None;
        let mut summary = format!(
            "全程 {} 至 {}　峰值 {} 至 {}",
            a["particle_commands"], b["particle_commands"], a["peak_sites"], b["peak_sites"]
        );
        if candidate.document["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .any(|(i, l)| l["refine"] != app.doc["emitters"][i]["refine"])
        {
            let delta = app.effect.sampling_delta(&effect)?;
            let status = if delta.identical {
                "排布一致"
            } else {
                "排布已变"
            };
            first_change = delta.first_change.or(first_change);
            first_appearance = delta.first_appearance;
            summary.push_str(&format!(
                "\n{status} · {} 处尺寸变化，{} 处颜色变化",
                delta.resized, delta.recolored
            ));
            if let (Some(a), Some(b)) = (app.effect.lifetime_range(), effect.lifetime_range()) {
                summary.push_str(&format!("\n在场上界 {} → {}", a.upper, b.upper));
            }
        }
        self.preview = Some(Box::new(Preview {
            candidate,
            effect,
            band,
            first_change,
            first_appearance,
            summary,
        }));
        Ok(())
    }

    fn accept(&mut self, app: &mut Studio) -> Result<()> {
        self.ticket.as_ref().context("请先复制草稿")?.check(app)?;
        let preview = self.preview.as_ref().context("请先预览候选")?;
        ensure!(
            app.perf.band() == preview.band,
            "预览距离已变，请重新预览候选"
        );
        app.doc = preview.candidate.document.clone();
        let prev = app
            .validate_edit()
            .map_err(|()| anyhow::anyhow!(app.message.clone()))?
            .context("作品没有变化")?;
        app.remember(prev);
        app.running = false;
        app.message = "已采纳候选 · Ctrl+Z 撤销，Ctrl+S 保存".into();
        *self = Self::default();
        Ok(())
    }

    fn show(&mut self, app: &mut Studio, ui: &mut Ui) -> Result<()> {
        ui.small("复制作品、预算、选中层和当前刻。Agent 可用 appearance_compare 试算外观，motion_edit 调动作，或用 contour_optimize 和 stroke_repair 调采样。回传候选由你预览和采纳。");
        ui.small("补笔页待试算的内容需要先点「应用」，才会随作品一起复制。");
        if button(ui, "复制本次草稿") {
            ui.ctx().copy_text(self.copy(app)?);
            self.problem.clear();
            app.message = "已复制完整草稿 · 将内容交给可信任的 Agent".into();
        }
        let Some(ticket) = &self.ticket else {
            return Ok(());
        };
        if let Some(selected) = &ticket.draft.selection {
            ui.small(format!(
                "复制时选中 {} · 第 {} 刻　屏幕估算需在实机复核",
                selected.emitter, selected.tick
            ));
        }
        if !ticket.current(app) {
            self.preview = None;
            ui.colored_label(GOLD, "当前作品或预算已变化，请重新复制草稿。");
            return Ok(());
        }
        let paste = egui::ScrollArea::vertical()
            .id_salt("agent_patch")
            .max_height(60.)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.input)
                        .desired_rows(2)
                        .desired_width(ui.available_width())
                        .char_limit(PATCH_BYTES + 1)
                        .hint_text("粘贴 Agent 预览返回的 studio_patch 对象"),
                )
            })
            .inner;
        if paste.changed() {
            self.problem.clear();
            self.preview = None;
        }
        hit(paste, "Agent 候选输入");
        ui.horizontal_wrapped(|ui| -> Result<()> {
            if button(ui, "预览候选") {
                app.running = false;
                self.problem.clear();
                self.inspect(app)?;
            }
            if button(ui, "清除交接") {
                *self = Self::default();
            }
            Ok(())
        })
        .inner?;
        if let Some(view) = &self.preview {
            if app.perf.band() != view.band {
                self.preview = None;
                ui.colored_label(GOLD, "观察距离切换了画质，请重新预览。");
                return Ok(());
            }
            ui.colored_label(MINT, &view.summary);
            ui.collapsing(
                format!("查看 {} 层的参数变更", view.candidate.emitters.len()),
                |ui| view.changes(app, ui),
            );
            ui.small(format!("第 {} 刻 · 变更层的新发射点", app.tick))
                .on_hover_text("与主视口共用相机和播放头，不含历史余辉。拖动时间轴可逐刻检查。");
            view.draw(app, ui)?;
            if let Some(r) = view.effect.cadence_report() {
                if !r.warning.is_empty() {
                    ui.colored_label(GOLD, &r.warning);
                }
                for id in &view.candidate.emitters {
                    if let Some(l) = r.layer(id) {
                        ui.small(format!(
                            "{id}   调配 {} 条 · 空刻 {}",
                            l.borrowed, l.empty_after
                        ));
                        if let Some(screen) = &l.screen {
                            if let Some(frame) =
                                screen.frames.get(app.tick as usize).filter(|f| f.active)
                            {
                                ui.small(format!(
                                    "本刻预计缺口 {:.1}% 至 {:.1}% · 最长 {:.1} px",
                                    frame.before * 100.,
                                    frame.after * 100.,
                                    frame.longest_px
                                ))
                                .on_hover_text(
                                    "同一候选进入屏幕调配前后的差异。机位与覆盖参数会影响估算。",
                                );
                            }
                            ui.small(format!(
                                "补点 {} · 收到 {} · 出借 {}",
                                screen.interpolated, screen.received, screen.donated
                            ));
                            if !screen.warning.is_empty() {
                                ui.colored_label(GOLD, &screen.warning);
                            }
                        }
                        if !l.note.is_empty() {
                            ui.colored_label(GOLD, &l.note);
                        }
                    }
                }
            }
            if let Some(t) = view.first_change
                && button(ui, "定位首次排布变化")
            {
                app.jump(t);
            }
            if let Some(t) = view.first_appearance
                && button(ui, "定位首次外观变化")
            {
                app.jump(t);
            }
            let motion = app.doc["stroke_motions"] != view.candidate.document["stroke_motions"]
                || app.doc["emitters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .zip(
                        view.candidate.document["emitters"]
                            .as_array()
                            .into_iter()
                            .flatten(),
                    )
                    .any(|(a, b)| {
                        let (a, b) = (&a["source"]["settings"], &b["source"]["settings"]);
                        ["drives", "flex", "bind"].iter().any(|&k| a[k] != b[k])
                    });
            let appearance = view.candidate.document["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .any(|(i, l)| l["refine"] != app.doc["emitters"][i]["refine"]);
            if button(
                ui,
                if appearance && !motion {
                    "采纳外观候选"
                } else if motion {
                    "采纳动作候选"
                } else {
                    "采纳节奏候选"
                },
            ) {
                self.accept(app)?;
            }
        }
        Ok(())
    }
}

impl Preview {
    fn changes(&self, app: &Studio, ui: &mut Ui) {
        use serde_json::Value;
        let display = |v: &Value| {
            if v.is_null() {
                "默认".into()
            } else {
                v.to_string()
            }
        };
        let old = &app.doc["stroke_motions"];
        let new = &self.candidate.document["stroke_motions"];
        if old != new {
            ui.colored_label(MINT, "共享动作");
            for m in new.as_array().into_iter().flatten() {
                if !old.as_array().is_some_and(|l| l.contains(m)) {
                    ui.small(format!(
                        "{} · {} 帧 · {}",
                        m["id"].as_str().unwrap_or_default(),
                        m["keys"].as_array().map_or(0, Vec::len),
                        m["field"]["kind"].as_str().unwrap_or("局部位移")
                    ));
                    ui.collapsing(format!("查看动作 {}", m["id"]), |ui| {
                        ui.small(display(m))
                    });
                }
            }
            for m in old.as_array().into_iter().flatten() {
                if !new
                    .as_array()
                    .is_some_and(|l| l.iter().any(|a| a["id"] == m["id"]))
                {
                    ui.colored_label(GOLD, format!("移除动作 {}", m["id"]));
                }
            }
        }
        for (i, row) in self.candidate.document["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let prev = &app.doc["emitters"][i]["source"]["settings"];
            let next = &row["source"]["settings"];
            if prev != next {
                ui.label(format!("笔触 {}", row["id"]));
                for k in ["flex", "drives", "bind"] {
                    if prev[k] != next[k] {
                        ui.small(format!(
                            "{k}  {} 至 {}",
                            display(&prev[k]),
                            display(&next[k])
                        ));
                    }
                }
            }
            let a = &app.doc["emitters"][i]["cadence"];
            let b = &row["cadence"];
            if a == b {
                continue;
            }
            ui.label(row["id"].as_str().unwrap_or_default());
            let fields = [a, b]
                .into_iter()
                .filter_map(Value::as_object)
                .flat_map(|obj| obj.keys())
                .collect::<std::collections::BTreeSet<_>>();
            for key in fields {
                if a[key] != b[key] {
                    ui.small(format!(
                        "{key}  {} 至 {}",
                        display(&a[key]),
                        display(&b[key])
                    ));
                }
            }
        }
    }

    fn draw(&self, app: &Studio, ui: &mut Ui) -> Result<()> {
        let camera: Camera = app.camera;
        let (area, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 94.), egui::Sense::hover());
        let center = area.center().x;
        for (effect, label, x0, x1) in [
            (&app.effect, "当前", area.left(), center - 2.),
            (&self.effect, "候选", center + 2., area.right()),
        ] {
            let rect = egui::Rect::from_x_y_ranges(x0..=x1, area.y_range());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 3., egui::Color32::from_rgb(11, 19, 31));
            let frame = effect.frame(app.tick)?;
            let sites = frame
                .iter()
                .filter(|s| self.candidate.emitters.iter().any(|id| id == s.emitter));
            let n = sites.clone().count();
            let mut plot = rect;
            plot.min.y += 14.;
            for site in sites.take(1024) {
                let (pos, _) = camera.project(plot, site.position.map(|v| v as f32));
                if plot.contains(pos) {
                    p.circle_filled(pos, 1.4, MINT);
                }
            }
            let count = if n > 1024 {
                format!("1024/{n}")
            } else {
                n.to_string()
            };
            p.text(
                rect.left_top() + egui::vec2(5., 3.),
                egui::Align2::LEFT_TOP,
                format!("{label}  {count}"),
                egui::FontId::proportional(11.),
                DIM,
            );
        }
        Ok(())
    }
}

impl Studio {
    pub(crate) fn agent_cadence_panel(&mut self, ui: &mut Ui) {
        ui.collapsing("Agent 协作", |ui| {
            let mut exchange = std::mem::take(&mut self.pen.agent);
            if let Err(e) = exchange.show(self, ui) {
                exchange.problem = format!("{e:#}");
            }
            if !exchange.problem.is_empty() {
                ui.colored_label(GOLD, &exchange.problem);
            }
            self.pen.agent = exchange;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn frost79_agent_review_seeks_an_appearance_edit_without_changing_sampling() -> Result<()> {
        use mcfx::effect::stroke::refine::{RefineEdit, edit_refine};
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/pin79.mcfx.json"))?;
        let mut exchange = Exchange::default();
        let draft: Draft = serde_json::from_str(&exchange.copy(&app)?)?;
        let original = app.snapshot.clone();
        let history = app.undo.len();
        let candidate = edit_refine(
            &app.doc,
            &["practice".into()],
            &[RefineEdit::Scale { factor: 0.85 }],
        )?;
        let patch = draft.patch(&candidate)?;
        assert_eq!(patch["format"], "mcfx-appearance-patch-v1");
        exchange.input = patch.to_string();
        exchange.inspect(&app)?;
        let view = exchange.preview.as_ref().unwrap();
        assert!(view.summary.contains("排布一致") && view.summary.contains("在场上界"));
        assert_eq!(view.first_change, None);
        let t = view.first_appearance.unwrap();
        assert_ne!(app.effect.frame(t)?, view.effect.frame(t)?);
        assert_eq!(app.undo.len(), history);
        assert_eq!(app.snapshot, original);
        app.jump(t);
        exchange.accept(&mut app)?;
        assert_eq!(app.doc, candidate);
        assert_eq!(app.undo.len(), history + 1);
        assert!(exchange.accept(&mut app).is_err());
        app.history(true);
        assert_eq!(app.snapshot, original);
        app.history(false);
        assert_eq!(app.doc, candidate);
        Ok(())
    }

    #[test]
    fn motion78_agent_patch_is_reviewed_and_reversible() -> Result<()> {
        use mcfx::effect::stroke::{MotionEdit, edit_motions};
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/reed77.mcfx.json"))?;
        let mut exchange = Exchange::default();
        let draft: Draft = serde_json::from_str(&exchange.copy(&app)?)?;
        let original = app.snapshot.clone();
        let candidate = edit_motions(
            &app.doc,
            &[
                MotionEdit::Extract {
                    motion: "wind".into(),
                    layer: "culm".into(),
                    matching: true,
                    link_releases: true,
                },
                MotionEdit::Key {
                    motion: "wind".into(),
                    from: Some(146),
                    tick: 150,
                    delta: [1., -0.28, -0.29],
                },
            ],
        )?;
        let mut changed = candidate.clone();
        changed["emitters"][0]["source"]["settings"]["points"][2][1] = json!(7.);
        assert!(draft.patch(&changed).is_err());
        exchange.input = draft.patch(&candidate)?.to_string();
        exchange.inspect(&app)?;
        assert_eq!(app.snapshot, original);
        assert_eq!(app.effect.stroke_release("dew"), Some(142));
        assert_eq!(
            exchange
                .preview
                .as_ref()
                .unwrap()
                .effect
                .stroke_release("dew"),
            Some(146)
        );
        exchange.accept(&mut app)?;
        assert_eq!(app.doc, candidate);
        assert_eq!(app.effect.stroke_release("sun"), Some(168));
        app.history(true);
        assert_eq!(app.snapshot, original);
        app.history(false);
        assert_eq!(app.doc, candidate);
        Ok(())
    }

    #[test]
    fn agent_exchange_previews_then_accepts_as_one_undoable_edit() -> Result<()> {
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/flick72.mcfx.json"))?;
        let mut exchange = Exchange::default();
        let draft: Draft = serde_json::from_str(&exchange.copy(&app)?)?;
        let selected = draft.selection.as_ref().unwrap();
        assert_eq!(selected.tick, app.tick);
        assert_eq!(app.doc["emitters"][app.selected]["id"], selected.emitter);
        let previous = app.snapshot.clone();
        let history = app.undo.len();
        let mut candidate = app.doc.clone();
        candidate["emitters"][0]["cadence"]["mode"] = json!("contour");
        exchange.input = draft.patch(&candidate)?.to_string();
        exchange.inspect(&app)?;
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| exchange.show(&mut app, ui).unwrap());
        });
        assert_eq!(app.snapshot, previous);
        assert_eq!(app.undo.len(), history);
        app.workspace.id.push('x');
        assert!(exchange.accept(&mut app).is_err());
        app.workspace.id.pop();
        let commands = app.perf.policy.commands;
        app.perf.policy.commands = commands + 1;
        assert!(exchange.accept(&mut app).is_err());
        app.perf.policy.commands = commands;
        let label = app.doc["label"].clone();
        app.doc["label"] = json!("编辑中");
        assert!(exchange.accept(&mut app).is_err());
        app.doc["label"] = label;
        exchange.accept(&mut app)?;
        assert_eq!(app.doc, candidate);
        assert_eq!(app.saved, previous);
        assert_eq!(app.undo.len(), history + 1);
        assert!(exchange.ticket.is_none());
        app.history(true);
        assert_eq!(app.snapshot, previous);
        app.history(false);
        assert_eq!(app.doc, candidate);
        Ok(())
    }
}
