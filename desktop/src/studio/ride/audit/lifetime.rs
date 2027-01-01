//! Pending measurements are owned by their exact source revision. Changes
//! to the effect invalidate receipts as well as the optional local proposal.
use super::{
    ComboBox, DIM, DragValue, MINT, Receiver, Result, Studio, TryRecvError, Ui, Value, button,
    egui, visibility,
};
use visibility::risk::{self, Observation, Options, Report};

struct Trial {
    document: Vec<u8>,
    options: Options,
    result: Result<Report>,
}
impl Trial {
    fn new(document: Vec<u8>, options: Options) -> Self {
        let result = serde_json::from_slice(&document)
            .map_err(anyhow::Error::from)
            .and_then(|d| risk::optimize(&d, &options));
        Self {
            document,
            options,
            result,
        }
    }
}

#[derive(Default)]
pub(super) struct Panel {
    open: bool,
    options: Options,
    receipt_source: Vec<u8>,
    tick: u32,
    alive: u32,
    job: Option<Receiver<Trial>>,
    latest: Option<Trial>,
    hit: usize,
    camera: usize,
}

impl Panel {
    fn accept(&mut self, app: &mut Studio) {
        if let Some(Trial {
            document,
            options,
            result: Ok(r),
        }) = &self.latest
            && r.eligible
            && *options == self.options
            && *document == app.snapshot
            && serde_json::from_slice::<Value>(document).is_ok_and(|v| v == app.doc)
        {
            app.doc = r.document.clone();
            app.running = false;
            if let Ok(Some(prev)) = app.validate_edit() {
                app.remember(prev);
                app.message = "已采用局部粒径调整，Ctrl+Z 撤销。请用新版本复测。".into();
            }
            self.latest = None;
            self.options.observations.clear();
            self.receipt_source.clear();
        }
    }
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui) -> bool {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.open, false, "局部外观");
            ui.selectable_value(&mut self.open, true, "寿命风险");
        });
        if self.open {
            self.controls(app, ui);
        }
        self.open
    }
    fn controls(&mut self, app: &mut Studio, ui: &mut Ui) {
        let o = &mut self.options;
        if !o.observations.is_empty() && self.receipt_source != app.snapshot {
            o.observations.clear();
            self.receipt_source.clear();
            ui.colored_label(egui::Color32::GOLD, "作品已变化，已清除旧实测值。");
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut o.limit)
                    .range(0..=16384)
                    .prefix("上限 "),
            )
            .on_hover_text("0 自动取非零在场预算的最小值，未设时取 16384");
            ui.add(
                DragValue::new(&mut o.reserve)
                    .range(0..=16384)
                    .prefix("余量 "),
            );
            ui.add(
                DragValue::new(&mut o.rounds)
                    .range(16..=512)
                    .prefix("轮数 "),
            );
            ui.add(DragValue::new(&mut o.seed).prefix("种子 "));
        });
        let end = app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32 - 1
            + if app.doc["timeline"]["loop"].as_bool().unwrap_or(false) {
                0
            } else {
                160
            };
        ui.collapsing(
            format!("Observer 实测 · {} 条", o.observations.len()),
            |ui| {
                ui.label("填入同版本、同一刻的在场数。同刻多次取最大值，不填整场峰值。");
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("当前刻").clicked() {
                        self.tick = app.tick;
                    }
                    ui.add(DragValue::new(&mut self.tick).range(0..=end).suffix(" t"));
                    ui.add(DragValue::new(&mut self.alive).prefix("在场 "));
                    if ui.small_button("加入").clicked() && o.observations.len() < 4096 {
                        self.receipt_source = app.snapshot.clone();
                        o.observations.push(Observation {
                            tick: self.tick,
                            alive: self.alive,
                        });
                    }
                    if ui.small_button("清除").clicked() {
                        o.observations.clear();
                        self.receipt_source.clear();
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("risk_observations")
                    .max_height(78.)
                    .show(ui, |ui| {
                        o.observations.retain(|x| {
                            !ui.small_button(format!("{} t · {}  ×", x.tick, x.alive))
                                .clicked()
                        });
                    });
            },
        );
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(t) => {
                    if let Ok(r) = &t.result {
                        self.hit = r
                            .selected
                            .as_ref()
                            .and_then(|s| {
                                r.phases
                                    .chunks(20)
                                    .position(|p| p[0].event == s.event && p[0].key == s.key)
                            })
                            .unwrap_or(0);
                        self.tick = r.before.risk_tick;
                    }
                    self.job = None;
                    self.latest = Some(t);
                }
                Err(TryRecvError::Empty) => {
                    ui.spinner();
                    ui.label("正在配对抽样并比较四机位…");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(150));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    ui.label("评估中断，请重试。");
                }
            }
        }
        if button(ui, "评估寿命与五阶段保真") {
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            let snapshot = app.snapshot.clone();
            let options = o.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Trial::new(snapshot, options));
                ctx.request_repaint();
            });
            self.job = Some(rx);
            self.latest = None;
            return;
        }
        let Some(t) = &self.latest else {
            ui.colored_label(
                DIM,
                "离线估计全部在场粒子。仅尝试缩小次要响应的局部粒径，不改变发射数量和轨迹。",
            );
            return;
        };
        if t.document != app.snapshot || t.options != *o {
            ui.colored_label(egui::Color32::GOLD, "作品或测量条件已变，请重新评估。");
            return;
        }
        let r = match &t.result {
            Ok(r) => r,
            Err(e) => {
                ui.colored_label(egui::Color32::GOLD, format!("{e:#}"));
                return;
            }
        };
        review(app, ui, r, &mut self.tick, &mut self.hit, &mut self.camera);
        if r.eligible && button(ui, "采用局部调整") {
            self.accept(app);
        }
    }
}

fn review(
    app: &mut Studio,
    ui: &mut Ui,
    r: &Report,
    tick: &mut u32,
    hit: &mut usize,
    camera: &mut usize,
) {
    let (a, b) = (&r.before, &r.after);
    ui.colored_label(DIM, "离线预测 · 原稿 → 候选 · 仍需实机复测");
    ui.label(format!("上限 {} · 整场峰值 P95 {} → {}\n超限轮数 {} → {} / {}\n含余量峰值 {} → {} · 风险刻 {} → {}",a.limit,a.peak_p95,b.peak_p95,a.peak_over,b.peak_over,a.rounds,a.worst,b.worst,a.risk_ticks,b.risk_ticks));
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(tick)
                .range(0..=a.ticks.len() as u32 - 1)
                .suffix(" t"),
        );
        if ui.small_button("原稿最高").clicked() {
            *tick = a.risk_tick;
        }
        if ui.small_button("下个风险").clicked()
            && let Some(p) = a
                .ticks
                .iter()
                .cycle()
                .skip(*tick as usize + 1)
                .take(a.ticks.len())
                .find(|p| p.guarded > a.limit)
        {
            *tick = p.tick;
        }
        if *tick < app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32
            && ui.small_button("定位").clicked()
        {
            app.jump(*tick);
        }
    });
    let (p, q) = (&a.ticks[*tick as usize], &b.ticks[*tick as usize]);
    ui.label(format!(
        "{} t · 发射 {} · 在场 P95 {} → {}\n晚一刻 {} → {} · 含余量 {} → {}",
        p.tick, p.births, p.p95, q.p95, p.late, q.late, p.guarded, q.guarded
    ))
    .on_hover_text("晚一刻按上刻在场 P95 加本刻发射估算。含余量再计入实测超差和手动余量。");
    if let Some(n) = p.observed {
        ui.label(format!("原稿实测 {n} · 局部补偿 +{}", p.margin));
    }
    if let Some(x) = &r.selected {
        ui.label(format!(
            "{} #{} · 粒径倍率 {:.3} → {:.3}",
            x.event, x.occurrence, x.grain[0], x.grain[1]
        ));
    }
    let warn = egui::Color32::GOLD;
    if !r.blocked.is_empty() {
        ui.colored_label(warn, r.blocked.join("、"));
    }
    if b.risk_ticks > 0 {
        ui.colored_label(warn, "仍有在场风险，保留告警。");
    }
    if r.phases.is_empty() {
        return;
    }
    ui.separator();
    let veto = r.phases.iter().filter(|p| p.regression).count();
    let unknown = r.phases.iter().filter(|p| !p.measurable).count();
    ui.label(format!("五阶段 · 退步 {veto} · 覆盖不足 {unknown}"));
    if veto > 0
        && ui.link("定位首个退步").clicked()
        && let Some(i) = r.phases.iter().position(|p| p.regression)
    {
        *hit = i / 20;
        *camera = i % 20 / 5;
        *tick = r.phases[i].tick;
    }
    ComboBox::from_id_salt("life_hit").show_index(ui, hit, r.phases.len() / 20, |i| {
        let x = &r.phases[i * 20];
        format!("{} #{} · {}", x.event, x.occurrence, x.key)
    });
    let rows = &r.phases[*hit * 20..][..20];
    ui.horizontal_wrapped(|ui| {
        for (i, frames) in rows.chunks(5).enumerate() {
            ui.selectable_value(camera, i, visibility::label(&frames[0].camera));
        }
    });
    for x in &rows[*camera * 5..][..5] {
        let (color, label) = if x.regression {
            (warn, "退步")
        } else if x.measurable {
            (MINT, "")
        } else {
            (DIM, "不足")
        };
        let title = egui::RichText::new(format!(
            "{} {}t  {:.3} → {:.3} {label}",
            x.phase, x.tick, x.score[0], x.score[1]
        ))
        .color(color);
        if ui
            .selectable_label(*tick == x.tick, title)
            .on_hover_text(format!(
                "覆盖 {:.1} → {:.1} px² · 遮挡 {:.1}% → {:.1}%",
                x.visible[0],
                x.visible[1],
                100. * x.overpaint[0],
                100. * x.overpaint[1]
            ))
            .clicked()
        {
            *tick = x.tick;
            if *tick < app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32 {
                app.jump(*tick);
            }
        }
    }
}

#[test]
fn lifetime861_requires_matching_document_and_simulation() -> Result<()> {
    let mut app = Studio::fresh()?;
    app.load(include_bytes!("../../../../../examples/share86.mcfx.json"))?;
    let before = app.snapshot.clone();
    let mut panel = Panel::default();
    panel.options.observations.push(Observation {
        tick: 105,
        alive: 55,
    });
    let trial = Trial::new(before.clone(), panel.options.clone());
    assert!(trial.result.as_ref().unwrap().eligible);
    panel.latest = Some(trial);
    panel.options.reserve += 1;
    panel.accept(&mut app);
    assert_eq!(app.snapshot, before);
    panel.options.reserve -= 1;
    let label = app.doc["label"].take();
    panel.accept(&mut app);
    assert_eq!(app.snapshot, before);
    app.doc["label"] = label;
    panel.accept(&mut app);
    assert_ne!(app.snapshot, before);
    assert!(panel.options.observations.is_empty());
    app.history(true);
    assert_eq!(app.snapshot, before);
    Ok(())
}
