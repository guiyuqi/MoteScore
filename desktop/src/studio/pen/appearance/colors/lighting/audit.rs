//! A comparison belongs to a particular immutable revision and export band.
//! Repositioning the playhead is free. Editing invalidates both sides.
use super::*;
use mcfx::{
    color::Backdrop,
    effect::{
        Effect,
        cadence::screen::{LightAudit, LightWindow, adaptive::Objectives, refine_cameras},
        stroke::refine::SamplingDelta,
    },
    quality::{Band, Policy},
};
use std::sync::mpsc::{Receiver, TryRecvError};
#[derive(PartialEq)]
struct Input {
    bytes: Vec<u8>,
    ids: Vec<String>,
    policy: Policy,
    band: Band,
    bg: Backdrop,
    span: u32,
    watch: Option<mcfx::effect::stroke::palette::light::Watch>,
}
struct Pair {
    before: LightAudit,
    after: LightAudit,
    delta: SamplingDelta,
    distance: f64,
    duration: u32,
}
impl Input {
    fn analyze(&self) -> Result<Pair> {
        let mut doc: Value = serde_json::from_slice(&self.bytes)?;
        let mut score = Score::read(&doc)?;
        // Keep the same population on both sides. Dropping unified here
        // would limit the reference to ink strokes, excluding other layers.
        if let Some(stack) = score.lighting.as_mut().filter(|s| s.unified) {
            stack.layers.clear();
            stack.attention.enabled = false;
        } else {
            score.lighting = None;
        }
        score.write(&mut doc)?;
        let mut before = Effect::parse(&serde_json::to_vec(&doc)?)?;
        let mut after = Effect::parse(&self.bytes)?;
        before.set_output(&self.policy, self.band)?;
        after.set_output(&self.policy, self.band)?;
        let cameras = refine_cameras();
        Ok(Pair {
            delta: before.sampling_delta(&after)?,
            distance: before.grade_distance(&after)?,
            duration: doc["timeline"]["duration_ticks"]
                .as_u64()
                .context("缺少时长")? as u32,
            before: before.local_light_audit(
                &self.ids,
                &cameras,
                self.bg,
                self.span,
                self.watch.as_ref(),
            )?,
            after: after.local_light_audit(
                &self.ids,
                &cameras,
                self.bg,
                self.span,
                self.watch.as_ref(),
            )?,
        })
    }
}
#[derive(Default)]
pub(super) struct Inspector {
    bg: Backdrop,
    selected: bool,
    watch: Option<usize>,
    span: usize,
    job: Option<Receiver<(Input, Result<Pair>)>>,
    latest: Option<(Input, Result<Pair>)>,
}
impl Inspector {
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui, id: &str) {
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(r) => {
                    self.latest = Some(r);
                    self.job = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    ui.colored_label(GOLD, "检查中断，可重新测量");
                }
                Err(TryRecvError::Empty) => {
                    ui.label("正在分段比较五个机位…");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(180));
                    return;
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            for bg in Backdrop::ALL {
                ui.selectable_value(&mut self.bg, bg, bg.label());
            }
        });
        let spans = [40, 20, 80, 10];
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(!self.selected && self.watch.is_none(), "整幅")
                .clicked()
            {
                self.selected = false;
                self.watch = None
            }
            if ui
                .selectable_label(self.selected && self.watch.is_none(), "选中层")
                .clicked()
            {
                self.selected = true;
                self.watch = None
            }
            egui::ComboBox::from_id_salt("lighting_audit_span")
                .width(82.)
                .selected_text(format!("每 {} 刻", spans[self.span]))
                .show_ui(ui, |ui| {
                    for (i, n) in spans.iter().enumerate() {
                        ui.selectable_value(&mut self.span, i, format!("{n} 刻"));
                    }
                });
        });
        let watches = app.effect.light_watches();
        if self.watch.is_some_and(|i| i >= watches.len()) {
            self.watch = None;
        }
        if !watches.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (i, w) in watches.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.watch,
                        Some(i),
                        format!("保护区 {} · {}", i + 1, w.layer),
                    );
                }
            });
        }
        let watch = self.watch.map(|i| watches[i].clone());
        if button(ui, "检查光色前后") {
            let input = Input {
                bytes: app.snapshot.clone(),
                watch: watch.clone(),
                ids: if let Some(w) = &watch {
                    vec![w.layer.clone()]
                } else if self.selected {
                    vec![id.into()]
                } else {
                    vec![]
                },
                policy: app.perf.policy.clone(),
                band: app.perf.band(),
                bg: self.bg,
                span: spans[self.span],
            };
            let ctx = ui.ctx().clone();
            let (tx, rx) = std::sync::mpsc::channel();
            match std::thread::Builder::new()
                .name("mcfx-light-views".into())
                .spawn(move || {
                    let r = input.analyze();
                    let _ = tx.send((input, r));
                    ctx.request_repaint();
                }) {
                Ok(_) => {
                    self.job = Some(rx);
                    self.latest = None;
                }
                Err(e) => app.message = format!("无法开始检查 · {e}"),
            }
        }
        ui.small(
            "仅关闭动态光色作参照。按导出档位估算余辉、遮挡与明暗跳动。请用 Observer 核对光影。",
        );
        let Some((input, result)) = &self.latest else {
            return;
        };
        if input.bytes != app.snapshot
            || input.bg != self.bg
            || input.span != spans[self.span]
            || input.band != app.perf.band()
            || input.policy != app.perf.policy
            || input.watch != watch
            || watch.is_none()
                && (self.selected == input.ids.is_empty() || self.selected && input.ids[0] != id)
        {
            ui.colored_label(GOLD, "内容、范围或画质已变，请复测。");
            return;
        }
        match result {
            Err(e) => {
                ui.colored_label(GOLD, format!("{e:#}"));
            }
            Ok(p) => {
                if let Some(w) = &watch {
                    for (a, b) in p.before.views.iter().zip(&p.after.views) {
                        let mut pin = false;
                        let worst = a
                            .frames
                            .iter()
                            .zip(&b.frames)
                            .filter_map(|(x, y)| {
                                let v = x.loss(y)?;
                                pin |= x.tick == w.pin;
                                Some((x.tick, v))
                            })
                            .max_by(|a, b| a.1.total_cmp(&b.1));
                        let (tick, text, color) = match worst {
                            Some((t, x)) if x > w.tolerance + 1e-8 => {
                                (t, format!("t{t} 退步 {x:.3}"), GOLD)
                            }
                            Some(_) if pin => (w.pin, "在容差内".into(), MINT),
                            _ => (w.pin, "关注刻样本不足".into(), DIM),
                        };
                        if ui
                            .button(RichText::new(format!("{} · {text}", a.camera)).color(color))
                            .clicked()
                        {
                            app.jump(tick);
                        }
                    }
                }
                p.display(app, ui);
            }
        }
    }
}
fn risk(w: &LightWindow) -> String {
    format!(
        "{}–{} 刻　风险 {:.3}\n对比 {:.3}　弱边 {:.1}%　遮挡 {:.1}%\n高亮 {:.1}%　亮度跳动 {:.3}\n最弱 t{} · {}",
        w.start,
        w.end - 1,
        w.mean,
        w.contrast,
        100. * w.weak,
        100. * w.hidden,
        100. * w.glare,
        w.flicker,
        w.worst.tick,
        w.worst.layer
    )
}
fn jump(app: &mut Studio, w: &LightWindow) {
    app.jump(w.worst.tick);
    app.message = format!("第 {} 刻 · {} 对损失贡献最大", w.worst.tick, w.worst.layer);
}
impl Pair {
    fn display(&self, app: &mut Studio, ui: &mut Ui) {
        let d = &self.delta;
        if d.identical && d.resized == 0 {
            ui.colored_label(
                MINT,
                format!(
                    "{} 点排布与尺寸一致 · {} 点改色",
                    d.compared, d.output_recolored
                ),
            );
        } else {
            ui.colored_label(
                GOLD,
                format!(
                    "排布发生变化 · 移动 {} · 未配对 {} · 改尺寸 {}",
                    d.moved, d.unpaired, d.resized
                ),
            );
        }
        let a = Objectives::projected(std::slice::from_ref(&self.before));
        let b = Objectives::projected(std::slice::from_ref(&self.after));
        if let (Some(a), Some(b)) = (a, b) {
            ui.collapsing("五机位评价 · 当前底色", |ui| {
                ui.small("每项越低越好。仅比较当前底色的投影，光影需实拍。");
                egui::Grid::new("adaptive_light_costs")
                    .num_columns(3)
                    .show(ui, |ui| {
                        ui.strong("指标");
                        ui.strong("关闭光色");
                        ui.strong("当前");
                        ui.end_row();
                        for (name, x, y) in [
                            ("对比损失", a.contrast, b.contrast),
                            ("轮廓风险", a.contour, b.contour),
                            ("过亮", a.glare, b.glare),
                            ("跳动", a.flicker, b.flicker),
                            ("最高风险", a.worst, b.worst),
                        ] {
                            ui.label(name);
                            ui.monospace(format!("{x:.4}"));
                            let tint = if y < x - 0.00005 {
                                MINT
                            } else if y > x + 0.00005 {
                                GOLD
                            } else {
                                DIM
                            };
                            ui.colored_label(tint, format!("{y:.4}"));
                            ui.end_row();
                        }
                    });
                ui.small(format!("全作平均 OKLab 色差 {:.4}", self.distance));
            });
        } else {
            ui.small("部分机位无法辨认选区，暂停综合评分。");
        }
        ui.small("风险越低越好。青色改善，橙色上升，深灰无采样。点击色条跳到该段最弱一刻。");
        for (before, after) in self.before.views.iter().zip(&self.after.views) {
            let (Some(a), Some(b)) = (&before.summary, &after.summary) else {
                ui.small(format!("{} · 未观测", after.camera));
                continue;
            };
            ui.horizontal_wrapped(|ui| {
                ui.strong(&after.camera);
                ui.label(format!("{:.3} / {:.3}", a.mean, b.mean))
                    .on_hover_text("关闭光色 / 当前作品的风险");
                if ui
                    .small_button(format!("最弱 t{}", b.worst.tick))
                    .on_hover_text(risk(b))
                    .clicked()
                {
                    jump(app, b);
                }
            });
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::click());
            let p = ui.painter();
            p.rect_filled(rect, 2., Color32::from_gray(29));
            let x = |t: u32| rect.left() + rect.width() * (t as f32 / self.duration as f32);
            for w in &after.windows {
                let rect =
                    Rect::from_min_max(pos2(x(w.start), rect.top()), pos2(x(w.end), rect.bottom()));
                let old = before
                    .windows
                    .binary_search_by_key(&w.start, |k| k.start)
                    .ok()
                    .map(|i| &before.windows[i]);
                let col = match old {
                    Some(q) if w.mean > q.mean + 1e-6 => GOLD,
                    Some(q) if w.mean < q.mean - 1e-6 => MINT,
                    _ => DIM,
                };
                let alpha = (0.34 + w.worst.risk * 0.65).clamp(0.34, 1.) as f32;
                p.rect_filled(
                    rect.shrink2(vec2(0.45_f32.min(rect.width() * 0.12), 0.)),
                    1.,
                    col.gamma_multiply(alpha),
                );
                if response.hover_pos().is_some_and(|q| rect.contains(q)) {
                    response.clone().on_hover_text(format!(
                        "{}\n{}",
                        old.map_or_else(
                            || "参照缺测".into(),
                            |o| format!("参照风险 {:.3}", o.mean)
                        ),
                        risk(w)
                    ));
                    if response.clicked() {
                        jump(app, w);
                    }
                }
            }
            p.vline(x(app.tick), rect.y_range(), (1.2, Color32::WHITE));
            if let Some(w) = after
                .windows
                .iter()
                .find(|k| (k.start..k.end).contains(&app.tick))
            {
                ui.small(format!(
                    "弱边 {:.1}% · 遮挡 {:.1}% · 高亮 {:.1}% · ΔL {:.3}",
                    w.weak * 100.,
                    w.hidden * 100.,
                    w.glare * 100.,
                    w.flicker
                ));
                if let Some(i) = app.doc["emitters"]
                    .as_array()
                    .and_then(|v| v.iter().position(|l| l["id"] == w.worst.layer))
                    && ui
                        .small_button(format!("定位 {} · t{}", w.worst.layer, w.worst.tick))
                        .clicked()
                {
                    jump(app, w);
                    app.selected = i;
                    app.pen.looks();
                }
            }
        }
    }
}

#[test]
fn ferry82_unlit_reference_includes_non_stroke_receivers() -> Result<()> {
    let doc = json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
        "id":"audit_lamp", "timeline":{"duration_ticks":20,"loop":false},
        "emitters":[{"id":"water", "source":{"type":"points","points":[{"position":[0.,3.,0.]}]},
            "schedule":{"type":"once","at_tick":1},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[0.4,0.5,0.6]},"scale":{"const":0.6}}}
        }],
        "color_score":{"lighting":{"unified":true, "layers":[{"id":"light"}]}}
    });
    let pair = Input {
        bytes: serde_json::to_vec(&doc)?,
        ids: vec![],
        policy: Policy::default(),
        band: Band::Near,
        bg: Backdrop::Ink,
        span: 20,
        watch: None,
    }
    .analyze()?;
    assert_eq!(pair.before.targets, ["water"]);
    assert_eq!(pair.before.targets, pair.after.targets);
    assert!(pair.delta.identical && pair.delta.output_recolored > 0);
    Ok(())
}
