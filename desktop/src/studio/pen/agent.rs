//! Explicit copy/paste exchange. A preview never replaces the open document.
use super::{Camera, DIM, GOLD, MINT, Studio, Ui, button, egui, hit};
use anyhow::{Context, Result, ensure};
use mcfx::{
    color::Backdrop,
    effect::{
        Effect,
        cadence::screen::adaptive::Strategy,
        stroke::palette::{GradePatch, GradeTarget},
    },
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
    request: GradeRequest,
}

struct GradeRequest {
    scope: usize,
    intent: usize,
    light: usize,
    guard: usize,
    strategy: Option<Strategy>,
    background: Backdrop,
    span: u32,
    tolerance: f64,
}

impl Default for GradeRequest {
    fn default() -> Self {
        Self {
            scope: 0,
            intent: 0,
            light: 0,
            guard: 0,
            strategy: None,
            background: Backdrop::default(),
            span: 40,
            tolerance: 0.01,
        }
    }
}

const SCOPES: [(&str, &str); 4] = [
    ("本笔", "local"),
    ("共享", "shared"),
    ("全作", "master"),
    ("光区", "light"),
];
const GUARDS: [(&str, &str); 5] = [
    ("原版优先", "vanilla"),
    ("兼顾明暗", "balanced"),
    ("突出主体", "subject"),
    ("柔和", "soft"),
    ("仅看全程", ""),
];
const INTENTS: [(&str, &str); 4] = [
    ("对比", "contrast"),
    ("暖调", "warm"),
    ("冷调", "cool"),
    ("水墨", "muted"),
];

impl GradeRequest {
    fn target(&self, app: &Studio) -> Result<(Vec<String>, Option<String>)> {
        let layer = &app.doc["emitters"][app.selected];
        let id = layer["id"].as_str().context("请先选择图层")?;
        ensure!(
            self.scope == 3 || layer["source"]["kind"] == "ink_stroke" && layer["enabled"] != false,
            "请改用光区范围，或选择显示中的书写笔触"
        );
        if self.scope == 0 {
            return Ok((vec![id.to_owned()], None));
        }
        if self.scope == 3 {
            let light = app.doc["color_score"]["lighting"]["layers"][self.light]["id"]
                .as_str()
                .context("先创建光区或选择现有光区")?;
            let ids = GradePatch::light_layers(&app.doc, light)?;
            ensure!(
                ids.len() <= mcfx::exchange::LAYERS,
                "光区超过 16 层，请缩小范围"
            );
            return Ok((ids, Some(light.into())));
        }
        let style = if self.scope == 1 {
            Some(
                layer["refine"]["color"]["style"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .context("当前笔没有关联共享外观")?
                    .to_owned(),
            )
        } else {
            None
        };
        let ids = GradePatch::layers(&app.doc, style.as_deref())?;
        ensure!(
            ids.len() <= mcfx::exchange::LAYERS,
            "一次试色最多 16 笔，请缩小调色范围"
        );
        Ok((ids, style))
    }
    fn controls(&mut self, app: &Studio, ui: &mut Ui) -> bool {
        let stroke = app.doc["emitters"][app.selected]["source"]["kind"] == "ink_stroke";
        if !stroke {
            self.scope = 3;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, (title, _)) in SCOPES.iter().enumerate() {
                if !stroke && i != 3 {
                    continue;
                }
                hit(
                    ui.selectable_value(&mut self.scope, i, *title),
                    &format!("委托范围{title}"),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (i, (title, _)) in INTENTS.iter().enumerate() {
                hit(
                    ui.selectable_value(&mut self.intent, i, *title),
                    &format!("委托调色{title}"),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            for bg in Backdrop::ALL {
                hit(
                    ui.selectable_value(&mut self.background, bg, bg.label()),
                    &format!("委托背景{}", bg.label()),
                );
            }
        });
        if self.scope == 3 {
            ui.horizontal_wrapped(|ui| {
                for (i, l) in app.doc["color_score"]["lighting"]["layers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    let name = l["label"].as_str().unwrap_or("光区");
                    let key = l["id"].as_str().unwrap_or_default();
                    hit(
                        ui.selectable_value(&mut self.light, i, name)
                            .on_hover_text(key),
                        &format!("委托光区{key}"),
                    );
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("评价策略");
            hit(
                ui.selectable_value(&mut self.strategy, None, "沿用旧版"),
                "调色策略旧版",
            );
            for strategy in Strategy::ALL {
                hit(
                    ui.selectable_value(&mut self.strategy, Some(strategy), strategy.title()),
                    &format!("调色策略{}", strategy.title()),
                );
            }
        });
        if let Some(strategy) = self.strategy {
            ui.small(match strategy {
                Strategy::Vanilla => "优先增强原版画面的对比度，检查原版实拍中的局部退步。",
                Strategy::Balanced => {
                    "试算深浅底色。实际迭代需要原版和光影两份回执，取损失较大的一方。"
                }
                Strategy::Contour => "关注弱边、遮挡和实拍可见密度，保持原有采样。",
                Strategy::Atmosphere => "压低过亮和闪动，检查实拍局部对比度。",
                Strategy::Conservative => "优先保护最差画面，尽量减小改色幅度。",
            });
            ui.small("先排除局部退步，再比较各项互有取舍的候选。光影表现以实拍为准。");
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label("分段保护");
                for (i, (label, _)) in GUARDS.iter().enumerate() {
                    hit(
                        ui.selectable_value(&mut self.guard, i, *label),
                        &format!("调色保护{label}"),
                    );
                }
            });
        }
        if self.strategy.is_some() || self.guard != 4 {
            ui.horizontal_wrapped(|ui| {
                ui.label("窗口");
                ui.add(
                    egui::DragValue::new(&mut self.span)
                        .range(5..=160)
                        .suffix(" 刻"),
                )
                .on_hover_text("短窗口适合观察转瞬的闪光。每 20 刻约合 1 秒。");
                ui.label("容差");
                ui.add(
                    egui::DragValue::new(&mut self.tolerance)
                        .speed(0.001)
                        .fixed_decimals(3)
                        .range(0.0..=0.04),
                )
                .on_hover_text(
                    "越小越严格。默认 0.010。设为零时，任一窗口的对比度下降都将否决候选。",
                );
            });
            ui.small("逐段核对五个机位，原稿也参评。预览后可让 Agent 用 appearance_retest 安排原稿、候选、原稿复拍。");
        }
        match self.target(app) {
            Ok((ids, _)) => {
                ui.small(format!("试算 {} 层 · 保留位置和粒径", ids.len()))
                    .on_hover_text(ids.join("、"));
                ui.small("含完整作品和预算。仅复制到剪贴板，交给已连接 MCP 的 Agent。");
                button(ui, "复制自动调色请求")
            }
            Err(e) => {
                ui.colored_label(GOLD, e.to_string());
                false
            }
        }
    }
}

struct Ticket {
    draft: Draft,
    grading: Option<GradeTarget>,
    strategy: Option<Strategy>,
    background: Backdrop,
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

fn event_edit(candidate: &Candidate, app: &Studio) -> bool {
    ["responses", "response_clips"]
        .iter()
        .any(|&field| candidate.document.get(field) != app.doc.get(field))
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
    fn prepare(app: &Studio) -> Result<Ticket> {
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
            grading: None,
            strategy: None,
            background: Backdrop::Ink,
            project: app.workspace.project.as_ref().map(|p| p.root.clone()),
            id: app.workspace.id.clone(),
        };
        ticket.check(app)?;
        Ok(ticket)
    }
    fn share(&mut self, ticket: Ticket) {
        self.ticket = Some(ticket);
        self.input.clear();
        self.preview = None;
    }

    fn copy(&mut self, app: &Studio) -> Result<String> {
        let ticket = Self::prepare(app)?;
        let text = serde_json::to_string(&ticket.draft)?;
        self.share(ticket);
        Ok(text)
    }
    fn copy_grade(&mut self, app: &Studio) -> Result<String> {
        let (ids, style) = self.request.target(app)?;
        let mut ticket = Self::prepare(app)?;
        ticket.background = self.request.background;
        ticket.strategy = self.request.strategy;
        ticket.grading = Some(match &style {
            Some(id) if self.request.scope == 3 => GradeTarget::Light(id.clone()),
            Some(id) => GradeTarget::Shared(id.clone()),
            None if self.request.scope == 0 => GradeTarget::Local(ids[0].clone()),
            None => GradeTarget::Master,
        });
        let mut args = serde_json::json!({"mode":"color","scope":SCOPES[self.request.scope].1,
            "intent":INTENTS[self.request.intent].1,"background":self.request.background,"draft":ticket.draft});
        if let Some(s) = self.request.strategy {
            args["strategy"] = serde_json::json!(s);
        }
        if self.request.strategy.is_some() || self.request.guard != 4 {
            args["guard"] = self
                .request
                .strategy
                .map_or(GUARDS[self.request.guard].1, Strategy::guard)
                .into();
            args["span"] = self.request.span.into();
            args["tolerance"] = self.request.tolerance.into();
        }
        if let Some(style) = style {
            args["style"] = style.into();
        }
        let text = serde_json::to_string(
            &serde_json::json!({"name":"appearance_compare","arguments":args}),
        )?;
        self.share(ticket);
        Ok(text)
    }
    fn inspect(&mut self, app: &Studio) -> Result<()> {
        self.preview = None;
        let ticket = self.ticket.as_ref().context("请先复制草稿")?;
        ticket.check(app)?;
        let candidate = ticket.draft.preview(&self.input)?;
        let events = event_edit(&candidate, app);
        if let Some(target) = &ticket.grading {
            ensure!(!events, "本次只接受调色，请单独复制事件草稿");
            target.check(&app.doc, &candidate.document)?;
        }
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
        if events {
            summary.push_str(&format!("\n事件变更 · {}", candidate.emitters.join("、")));
        }
        if events
            || candidate.document["color_score"] != app.doc["color_score"]
            || candidate.document["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .any(|(i, l)| l["refine"] != app.doc["emitters"][i]["refine"])
        {
            let delta = app.effect.sampling_delta(&effect)?;
            if ticket.grading.is_some() {
                ensure!(
                    delta.identical && delta.resized == 0 && delta.output_recolored > 0,
                    "自动调色需要保持点位、粒径，并且导出的颜色有变化"
                );
            }
            let status = if delta.identical {
                "排布一致"
            } else {
                "排布已变"
            };
            first_change = delta.first_change.or(first_change);
            first_appearance = delta.first_output_appearance;
            summary.push_str(&format!(
                "\n{status} · 导出改粒径 {} 处，变色 {} 处",
                delta.output_resized, delta.output_recolored
            ));
            if let Some(strategy) = ticket.strategy {
                summary.push_str(&format!(
                    "\n{} · 全作平均 OKLab 色差 {:.4}",
                    strategy.title(),
                    app.effect.grade_distance(&effect)?
                ));
            }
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
        if app.doc["responses"]
            .as_array()
            .is_some_and(|r| r.iter().any(|r| r["repeat"].is_object()))
        {
            ui.small("用 ride_optimize 调触发节奏，或用 ride_edit 改片段。请单独回传事件补丁。");
        }
        ui.small("补笔页待试算的内容需要先点「应用」，才会随作品一起复制。");
        if app.pen.page == super::Page::Appearance
            && ui
                .collapsing("MCP 自动调色", |ui| self.request.controls(app, ui))
                .body_returned
                == Some(true)
        {
            ui.ctx().copy_text(self.copy_grade(app)?);
            self.problem.clear();
            app.message = "已复制 MCP 调色请求 · 请让 Agent 试色并返回 studio_patch".into();
        }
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
        if let Some(target) = &ticket.grading {
            let scope = match target {
                GradeTarget::Light(id) => format!("光区 {id}"),
                GradeTarget::Local(id) => format!("本笔 {id}"),
                GradeTarget::Shared(id) => format!("共享 {id}"),
                GradeTarget::Master => "全作".to_owned(),
            };
            ui.small(format!("本次只接受调色 · {scope}"));
        }
        if !ticket.current(app) {
            self.preview = None;
            ui.colored_label(GOLD, "当前作品或预算已变化，请重新复制草稿。");
            return Ok(());
        }
        let background = ticket.background;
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
            view.draw(app, ui, background)?;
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
            let appearance = view.candidate.document["color_score"] != app.doc["color_score"]
                || view.candidate.document["emitters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .any(|(i, l)| l["refine"] != app.doc["emitters"][i]["refine"]);
            if button(
                ui,
                if event_edit(&view.candidate, app) {
                    "采纳事件候选"
                } else if appearance && !motion {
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
        ui.small(format!("影响图层　{}", self.candidate.emitters.join("、")));
        if event_edit(&self.candidate, app) {
            for (i, row) in self.candidate.document["responses"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                let old = &app.doc["responses"][i]["repeat"];
                let new = &row["repeat"];
                if old != new {
                    ui.collapsing(
                        format!("重复响应 · {}", row["id"].as_str().unwrap_or_default()),
                        |ui| {
                            ui.small(format!("原稿　{}\n候选　{}", display(old), display(new)));
                        },
                    );
                }
            }
            let old = &app.doc["response_clips"];
            let new = &self.candidate.document["response_clips"];
            if old != new {
                ui.collapsing("事件片段", |ui| {
                    ui.small(format!("原稿　{}\n候选　{}", display(old), display(new)));
                });
            }
        }
        let a = &app.doc["color_score"];
        let b = &self.candidate.document["color_score"];
        let grade = |ui: &mut Ui, title: &str, old: &Value, new: &Value| {
            if old == new {
                return;
            }
            use mcfx::effect::stroke::palette::Grade;
            let read = |v: &Value| serde_json::from_value::<Grade>(v.clone()).unwrap_or_default();
            let (x, y) = (read(old), read(new));
            ui.colored_label(MINT, title);
            for (name, v, w) in [
                ("色相 °", x.tone.hue, y.tone.hue),
                ("饱和度", x.tone.saturation, y.tone.saturation),
                ("冷暖", x.tone.warmth, y.tone.warmth),
                ("明度", x.tone.lightness, y.tone.lightness),
                ("混合量", x.tone.mix, y.tone.mix),
            ] {
                if v != w {
                    ui.small(format!("{name}　{v:.3} → {w:.3}"));
                }
            }
            if x.stops != y.stops || x.keys != y.keys || x.space != y.space {
                ui.small(format!(
                    "色标 {} → {}，调色帧 {} → {}",
                    x.stops.len(),
                    y.stops.len(),
                    x.keys.len(),
                    y.keys.len()
                ));
            }
            ui.collapsing(format!("查看{title}参数"), |ui| {
                ui.small(format!("原稿　{}\n候选　{}", display(old), display(new)));
            });
        };
        grade(ui, "全作调色", &a["master"], &b["master"]);
        for (i, light) in b["lighting"]["layers"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let label = light["label"].as_str().unwrap_or("未命名");
            let id = light["id"].as_str().unwrap_or_default();
            grade(
                ui,
                &format!("光区 · {label}（{id}）"),
                &a["lighting"]["layers"][i]["grade"],
                &light["grade"],
            );
        }
        for (i, asset) in b["assets"].as_array().into_iter().flatten().enumerate() {
            let label = asset["label"].as_str().unwrap_or_default();
            grade(
                ui,
                &format!("共享外观 · {label}"),
                &a["assets"][i]["grade"],
                &asset["grade"],
            );
        }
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
            let first = &app.doc["emitters"][i]["refine"];
            let second = &row["refine"];
            if first != second {
                let id = row["id"].as_str().unwrap_or_default();
                grade(
                    ui,
                    &format!("{id} 本笔调色"),
                    &first["color"]["grade"],
                    &second["color"]["grade"],
                );
                ui.collapsing(format!("{id} 逐项精修"), |ui| {
                    ui.small(format!(
                        "原稿　{}\n候选　{}",
                        display(first),
                        display(second)
                    ));
                });
            }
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

    fn draw(&self, app: &Studio, ui: &mut Ui, background: Backdrop) -> Result<()> {
        let rgb = |c: [f64; 3]| {
            let [r, g, b] = c.map(|v| (255. * v.clamp(0., 1.)).round() as u8);
            egui::Color32::from_rgb(r, g, b)
        };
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
            p.rect_filled(rect, 3., rgb(background.rgb()));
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
                    let tint = if site.dust.kind.tint() {
                        rgb(site.dust.color)
                    } else {
                        MINT
                    };
                    p.circle_filled(pos, 1.4, tint);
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
                if background == Backdrop::Paper {
                    egui::Color32::BLACK
                } else {
                    DIM
                },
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
    fn rain85_agent_draft_preview_accept_undo() -> Result<()> {
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/pearl84.mcfx.json"))?;
        let before = app.snapshot.clone();
        let mut exchange = Exchange::default();
        let draft: Draft = serde_json::from_str(&exchange.copy(&app)?)?;
        let mut update = app.doc.clone();
        update["response_clips"] = json!([{"id":"pond","events":["splash","foam"],
            "edits":[{"key":"k183","transform":{"scale":1.1}}]}]);
        let patch = draft.patch(&update)?;
        assert_eq!(patch["format"], "mcfx-event-patch-v1");
        exchange.input = patch.to_string();
        exchange.inspect(&app)?;
        assert_eq!(app.snapshot, before);
        let preview = exchange.preview.as_ref().unwrap();
        assert_eq!(preview.candidate.emitters, ["spray", "water"]);
        assert!(preview.summary.contains("事件变更"));
        assert_eq!(preview.first_change, Some(183));
        exchange.accept(&mut app)?;
        assert_eq!(app.doc, update);
        app.history(true);
        assert_eq!(app.snapshot, before);
        let _ = exchange.copy(&app)?;
        exchange.input = patch.to_string();
        assert!(exchange.inspect(&app).is_err());
        assert_eq!(app.snapshot, before);
        Ok(())
    }

    #[test]
    fn ferry82_agent_grade_previews_a_non_stroke_light_before_acceptance() -> Result<()> {
        use mcfx::effect::stroke::palette::Tone;
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/glow82.mcfx.json"))?;
        app.selected = app.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .position(|e| e["id"] == "fly")
            .unwrap();
        assert_ne!(
            app.doc["emitters"][app.selected]["source"]["kind"],
            "ink_stroke"
        );
        let before = app.snapshot.clone();
        let mut exchange = Exchange::default();
        exchange.request.scope = 3;
        exchange.request.background = Backdrop::Grove;
        let request: serde_json::Value = serde_json::from_str(&exchange.copy_grade(&app)?)?;
        let args = &request["arguments"];
        assert_eq!(args["scope"], "light");
        assert_eq!(args["style"], "echo");
        assert_eq!(args["draft"]["selection"]["emitter"], "fly");
        assert_eq!(
            exchange.ticket.as_ref().unwrap().background,
            Backdrop::Grove
        );
        let draft: Draft = serde_json::from_value(args["draft"].clone())?;
        let update = GradePatch::balance_light(
            &app.doc,
            "echo",
            Tone {
                lightness: -0.14,
                ..Default::default()
            },
        )?;
        exchange.input = draft.patch(&update)?.to_string();
        exchange.inspect(&app)?;
        assert_eq!(app.snapshot, before);
        assert!(
            exchange
                .preview
                .as_ref()
                .unwrap()
                .first_appearance
                .is_some()
        );
        exchange.accept(&mut app)?;
        assert_eq!(app.doc, update);
        app.history(true);
        assert_eq!(app.snapshot, before);
        Ok(())
    }

    #[test]
    fn adaptive821_grading_strategy_is_opt_in_and_bound_to_copied_draft() -> Result<()> {
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/glow82.mcfx.json"))?;
        let original = app.snapshot.clone();
        let mut exchange = Exchange::default();
        exchange.request.scope = 3;
        let old: serde_json::Value = serde_json::from_str(&exchange.copy_grade(&app)?)?;
        assert!(old["arguments"].get("strategy").is_none());
        for strategy in Strategy::ALL {
            exchange.request.strategy = Some(strategy);
            let request: serde_json::Value = serde_json::from_str(&exchange.copy_grade(&app)?)?;
            assert_eq!(request["arguments"]["strategy"], json!(strategy));
            assert_eq!(request["arguments"]["guard"], strategy.guard());
            assert_eq!(exchange.ticket.as_ref().unwrap().strategy, Some(strategy));
            assert_eq!(app.snapshot, original);
        }
        Ok(())
    }

    #[test]
    fn lamp81_grade_request_bounds_changes_to_the_selected_light() -> Result<()> {
        use mcfx::effect::stroke::palette::Tone;
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/qiu81_c.mcfx.json"))?;
        let before = app.snapshot.clone();
        let mut exchange = Exchange::default();
        exchange.request.scope = 3;
        exchange.request.span = 32;
        let request: serde_json::Value = serde_json::from_str(&exchange.copy_grade(&app)?)?;
        let a = &request["arguments"];
        for (key, value) in [("scope", "light"), ("style", "pool"), ("guard", "vanilla")] {
            assert_eq!(a[key], value);
        }
        assert_eq!(a["span"], 32);
        assert_eq!(a["tolerance"], 0.01);
        let draft: Draft = serde_json::from_value(a["draft"].clone())?;
        let change = Tone {
            lightness: 0.10,
            ..Default::default()
        };
        let wrong = GradePatch::balanced(&app.doc, None, change)?;
        exchange.input = draft.patch(&wrong)?.to_string();
        assert!(exchange.inspect(&app).is_err());
        assert!(exchange.preview.is_none());
        let updated = GradePatch::balance_light(&app.doc, "pool", change)?;
        exchange.input = draft.patch(&updated)?.to_string();
        exchange.inspect(&app)?;
        let review = exchange.preview.as_ref().unwrap();
        assert_eq!(review.first_appearance, Some(54));
        assert!(review.summary.contains("排布一致") && review.summary.contains("改粒径 0"));
        assert_eq!(app.snapshot, before);
        exchange.accept(&mut app)?;
        assert_eq!(app.doc, updated);
        app.history(true);
        assert_eq!(app.snapshot, before);
        exchange.request.guard = 4;
        let open: serde_json::Value = serde_json::from_str(&exchange.copy_grade(&app)?)?;
        for key in ["guard", "span", "tolerance"] {
            assert!(open["arguments"].get(key).is_none());
        }
        Ok(())
    }

    #[test]
    fn autumn80_agent_review_shared_scope_and_master_as_one_undo() -> Result<()> {
        use mcfx::effect::stroke::palette::{GradePatch, Tone};
        let mut app = Studio::fresh()?;
        app.load(include_bytes!("../../../../examples/link80.mcfx.json"))?;
        let before = app.snapshot.clone();
        let mut exchange = Exchange::default();
        exchange.request.scope = 1;
        exchange.request.intent = 2;
        exchange.request.background = Backdrop::Grove;
        let request: serde_json::Value = serde_json::from_str(&exchange.copy_grade(&app)?)?;
        assert_eq!(request["name"], "appearance_compare");
        let args = &request["arguments"];
        assert_eq!(args["mode"], "color");
        assert_eq!(args["style"], "lantern");
        assert_eq!(args["scope"], "shared");
        assert_eq!(args["intent"], "cool");
        assert_eq!(args["background"], "grove");
        assert!(args.get("emitters").is_none());
        let draft: Draft = serde_json::from_value(args["draft"].clone())?;
        let shifted = GradePatch::balanced(
            &app.doc,
            Some("lantern"),
            Tone {
                warmth: -0.5,
                ..Default::default()
            },
        )?;
        let next = GradePatch::balanced(
            &shifted,
            None,
            Tone {
                lightness: 0.09,
                ..Default::default()
            },
        )?;
        // The two grades affect exactly the same layers. Only the
        // explicitly commissioned grade may enter the colour preview.
        exchange.input = draft.patch(&next)?.to_string();
        assert!(exchange.inspect(&app).is_err());
        assert!(exchange.preview.is_none());
        exchange.input = draft.patch(&shifted)?.to_string();
        exchange.inspect(&app)?;
        assert_eq!(
            exchange.preview.as_ref().unwrap().candidate.document,
            shifted
        );
        // A general draft still accepts a chain of reviewed operations.
        let draft: Draft = serde_json::from_str(&exchange.copy(&app)?)?;
        exchange.input = draft.patch(&next)?.to_string();
        exchange.inspect(&app)?;
        let view = exchange.preview.as_ref().unwrap();
        assert!(view.summary.contains("排布一致") && view.summary.contains("改粒径 0"));
        assert!(view.first_appearance.is_some() && view.first_change.is_none());
        assert_eq!(view.candidate.emitters, ["end", "start"]);
        assert_eq!(app.snapshot, before);
        exchange.accept(&mut app)?;
        assert_eq!(app.doc, next);
        app.history(true);
        assert_eq!(app.snapshot, before);
        Ok(())
    }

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
