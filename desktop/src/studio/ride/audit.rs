//! Compare the same contact in four views. The worker only sees an immutable
//! copy. A later edit invalidates the entire comparison, including its proposal.
use super::*;
use crate::view::Camera;
use anyhow::Result;
use mcfx::effect::{
    Effect,
    ride::visibility::{self, Report, Request},
};
use std::sync::mpsc::{Receiver, TryRecvError};
mod dual;
mod lifetime;

#[derive(PartialEq)]
struct Source {
    bytes: Vec<u8>,
    event: String,
    occurrence: u32,
    primary: usize,
    tolerance: f64,
}
const VIEWS: [&str; 4] = ["front", "side", "detail", "top"];
struct Dot([f32; 3], egui::Color32, f32);
struct Sample {
    tick: u32,
    sides: [Vec<Dot>; 2],
    center: [f32; 3],
}
struct Pair {
    layers: Result<Vec<visibility::layers::Layer>>,
    report: Report,
    samples: Vec<Sample>,
}
fn dots(effect: &Effect, tick: u32, w: &visibility::Windows) -> Result<Vec<Dot>> {
    // Show the last six ticks at a fixed scale, not an inferred lifetime.
    let mut points = Vec::new();
    for t in tick.saturating_sub(5)..=tick {
        for p in effect
            .frame(t)?
            .into_iter()
            .filter(|s| {
                s.emitter == w.target && effect.ride_plan.owns(&w.event, w.occurrence, t, s.index)
            })
            .take(1024)
        {
            let [r, g, b] = p.dust.color.map(|v| (v * 255.) as u8);
            points.push(Dot(
                p.position.map(|v| v as f32),
                egui::Color32::from_rgb(r, g, b).gamma_multiply(1. - (tick - t) as f32 * 0.1),
                p.dust.scale as f32,
            ));
        }
    }
    Ok(points)
}
impl Source {
    fn measure(&self) -> Result<Pair> {
        let req = Request {
            event: self.event.clone(),
            occurrence: self.occurrence,
            primary: self.primary.checked_sub(1).map(|i| VIEWS[i].to_owned()),
            tolerance: self.tolerance,
            ..Default::default()
        };
        let report = visibility::optimize(&serde_json::from_slice(&self.bytes)?, &req)?;
        let a = Effect::parse(&self.bytes)?;
        let b = Effect::parse(&serde_json::to_vec(&report.document)?)?;
        let mut samples = vec![];
        for &tick in &report.windows.ticks {
            let sides = [
                dots(&a, tick, &report.windows)?,
                dots(&b, tick, &report.windows)?,
            ];
            let mut sum = [0.; 3];
            let count = sides.iter().flatten().count().max(1) as f32;
            for d in sides.iter().flatten() {
                for (s, v) in sum.iter_mut().zip(d.0) {
                    *s += v / count;
                }
            }
            samples.push(Sample {
                tick,
                sides,
                center: sum,
            });
        }
        Ok(Pair {
            layers: visibility::layers::inspect(&a, &req),
            report,
            samples,
        })
    }
}
type Reply = (Source, Result<Pair>);
pub(super) struct Audit {
    lifetime: lifetime::Panel,
    dual: dual::Desk,
    occurrence: u32,
    primary: usize,
    tolerance: f64,
    job: Option<Receiver<Reply>>,
    latest: Option<Reply>,
    view: usize,
}
impl Default for Audit {
    fn default() -> Self {
        Self {
            lifetime: lifetime::Panel::default(),
            dual: dual::Desk::default(),
            occurrence: 1,
            primary: 0,
            tolerance: 0.02,
            job: None,
            latest: None,
            view: 0,
        }
    }
}
impl Sample {
    fn show(&self, ui: &mut Ui, view: usize) {
        let (yaw, pitch, zoom) = [
            (0., 0.07, 2.4),
            (1.57, 0.08, 2.4),
            (0.45, 0.5, 3.5),
            (0., 1.57, 2.4),
        ][view];
        let cam = Camera {
            yaw,
            pitch,
            zoom,
            target: self.center,
        };
        let w = (ui.available_width() - 5.) * 0.5;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            for (label, points) in ["原稿", "推荐"].into_iter().zip(&self.sides) {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 82.), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4., egui::Color32::from_rgb(9, 20, 31));
                for p in points {
                    let (pos, k) = cam.project(rect, p.0);
                    painter.circle_filled(pos, (k * p.2 * 0.12).clamp(0.8, 6.), p.1);
                }
                painter.text(
                    rect.min + egui::vec2(5., 3.),
                    egui::Align2::LEFT_TOP,
                    label,
                    egui::FontId::proportional(12.),
                    DIM,
                );
            }
        });
        ui.label(format!("{} 刻 · 响应层最近六刻投影，非实拍", self.tick));
    }
}
impl Audit {
    pub(super) fn select(&mut self, occurrence: u32) {
        self.occurrence = occurrence;
    }
    fn matches(&self, source: &Source, app: &Studio, event: &str) -> bool {
        source.bytes == app.snapshot
            && source.primary == self.primary
            && source.event == event
            && source.occurrence == self.occurrence
            && source.tolerance == self.tolerance
    }
    fn accept(&mut self, app: &mut Studio, event: &str) {
        if let Some((source, Ok(pair))) = &self.latest
            && self.matches(source, app, event)
            && pair.report.selected != "original"
            && app.doc == serde_json::from_slice::<Value>(&source.bytes).unwrap()
        {
            app.doc = pair.report.document.clone();
            app.running = false;
            if let Ok(Some(prev)) = app.validate_edit() {
                app.remember(prev);
                app.message = format!(
                    "已采用{} · Ctrl+Z 可撤销",
                    visibility::label(&pair.report.selected)
                );
            }
            self.latest = None;
        }
    }
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui, track: &str) {
        if self.dual.show(app, ui) || self.lifetime.show(app, ui) {
            return;
        }
        let Some(index) = response_picker(ui, &app.doc, track, &mut app.ride.cue) else {
            ui.label("先在「触发」关联一个水环或其他响应层，再来比较多个视角。");
            return;
        };
        let id = app.doc["responses"][index]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let event = &id;
        let hits = app
            .effect
            .ride_plan
            .instances
            .iter()
            .filter(|i| i.event == *event && i.active)
            .collect::<Vec<_>>();
        if hits.is_empty() {
            ui.label("还没有有效响应。请在「触发」「挂点」和「实例」检查触发条件与发射预算。");
            return;
        }
        let mut row = hits
            .iter()
            .position(|i| i.occurrence == self.occurrence)
            .or_else(|| {
                hits.iter()
                    .enumerate()
                    .min_by_key(|(_, i)| i.contact.tick.abs_diff(app.tick))
                    .map(|(j, _)| j)
            })
            .unwrap_or(0);
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("visibility_occurrence")
                .width(128.)
                .show_index(ui, &mut row, hits.len(), |i| {
                    format!("#{} · {}t", hits[i].occurrence, hits[i].contact.tick)
                });
            ui.add(
                DragValue::new(&mut self.tolerance)
                    .range(0.0..=0.1)
                    .speed(0.001)
                    .prefix("容差 "),
            );
        });
        self.occurrence = hits[row].occurrence;
        app.ride.instance = hits[row].key.clone();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.primary, 0, "均衡");
            for (i, name) in VIEWS.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.primary, i + 1, visibility::label(name))
                    .clicked()
                {
                    self.view = i
                }
            }
        });
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(pair) => {
                    self.latest = Some(pair);
                    self.job = None
                }
                Err(TryRecvError::Empty) => {
                    ui.label("正在比较四机位与逐刻预算…");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(150));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    ui.label("检查中断，请重试。");
                }
            }
        }
        if button(ui, "评估局部外观") {
            let source = Source {
                bytes: app.snapshot.clone(),
                event: event.clone(),
                primary: self.primary,
                occurrence: self.occurrence,
                tolerance: self.tolerance,
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let pair = source.measure();
                let _ = tx.send((source, pair));
                ctx.request_repaint();
            });
            self.job = Some(rx);
            self.latest = None;
            return;
        }
        let Some((source, out)) = &self.latest else {
            ui.colored_label(
                DIM,
                "按触发时刻对齐，优先改善主视角，保护其余机位与发射预算。结果需手动采用。",
            );
            return;
        };
        if !self.matches(source, app, event) {
            ui.colored_label(egui::Color32::GOLD, "工程、事件或策略已变，请重新评估。");
            return;
        }
        let pair = match out {
            Ok(p) => p,
            Err(e) => {
                ui.colored_label(egui::Color32::GOLD, format!("{e:#}"));
                return;
            }
        };
        let r = &pair.report;
        ui.separator();
        ui.colored_label(
            MINT,
            format!(
                "{} · 触发 {}t",
                visibility::label(&r.selected),
                r.windows.contact
            ),
        );
        ui.horizontal_wrapped(|ui| {
            for &t in &r.windows.ticks {
                if ui.small_button(format!("{t}t")).clicked() {
                    app.jump(t);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (i, name) in VIEWS.iter().enumerate() {
                ui.selectable_value(&mut self.view, i, visibility::label(name));
            }
        });
        ui.collapsing("分层可读性 · 原稿", |ui| {
            let layers = match &pair.layers {
                Ok(rows) => rows,
                Err(e) => {
                    ui.label(format!("分层投影不可用 · {e}"));
                    return;
                }
            };
            ui.small("四机位余辉投影估计。选一行跳至观察刻，旧波只计同层其他触点。");
            for layer in layers {
                ui.colored_label(MINT, format!("{} · {} 点", layer.target, layer.assigned));
                let Some(view) = layer.views.get(self.view) else {
                    ui.label(format!("未输出 · {}", layer.reason));
                    continue;
                };
                for f in &view.frames {
                    if !f.active {
                        ui.small(format!("{}t · 本次未在场", f.tick));
                        continue;
                    }
                    let text = if f.support < 1e-6 {
                        format!("{}t · 画面外", f.tick)
                    } else {
                        format!(
                            "{}t · 可见 {:.0}% · 旧波 {:.0}% · 异层 {:.0}%",
                            f.tick,
                            100. * f.visible / f.support,
                            100. * f.interference,
                            100. * (f.occlusion - f.interference).max(0.)
                        )
                    };
                    if ui
                        .selectable_label(app.tick == f.tick, text)
                        .on_hover_text(format!(
                            "预计覆盖 {:.1} px² · 内部重叠 {:.1}%",
                            f.visible,
                            f.overlap * 100.
                        ))
                        .clicked()
                    {
                        app.jump(f.tick);
                    }
                }
            }
        });
        if let Some(sample) = pair
            .samples
            .iter()
            .min_by_key(|s| s.tick.abs_diff(app.tick))
        {
            sample.show(ui, self.view);
        }
        for c in &r.candidates {
            let selected = c.name == r.selected;
            let blocked = c
                .blocked
                .iter()
                .map(|k| visibility::label(k))
                .collect::<Vec<_>>()
                .join("、");
            let details = if c.eligible {
                "预算与机位通过"
            } else {
                &blocked
            };
            let color = if selected {
                MINT
            } else if c.eligible {
                ui.visuals().text_color()
            } else {
                DIM
            };
            ui.colored_label(
                color,
                format!(
                    "{}  {:.3} · 最低 {:.3}{}",
                    visibility::label(&c.name),
                    c.score,
                    c.worst,
                    if c.eligible { "" } else { " ×" }
                ),
            )
            .on_hover_text(details);
            if selected || c.name == "original" {
                ui.label(format!(
                    "峰值 {} · 总数 {} · 存活上界 {}",
                    c.budget.peak, c.budget.total, c.budget.upper
                ));
                if let Some(v) = c.views.iter().find(|v| v.camera == VIEWS[self.view]) {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}  {:.3}", visibility::label(&v.camera), v.score));
                        if let Some(t) = v.worst_tick
                            && ui.link(format!("最弱 {t}t")).clicked()
                        {
                            app.jump(t);
                        }
                    });
                }
            }
        }
        if r.selected == "original" {
            ui.label("保留原稿。");
        } else if button(ui, "采用推荐外观") {
            self.accept(app, event);
        }
    }
}

#[test]
fn visibility831_only_uses_the_inspected_revision() -> Result<()> {
    let mut app = Studio::fresh()?;
    app.load(include_bytes!("../../../../examples/fly83_c.mcfx.json"))?;
    let mut audit = Audit::default();
    let event = app.doc["responses"][0]["id"].as_str().unwrap().to_string();
    let request = Source {
        bytes: app.snapshot.clone(),
        event: event.clone(),
        occurrence: 1,
        primary: 0,
        tolerance: 0.02,
    };
    let pair = request.measure()?;
    assert_eq!(pair.samples.len(), 6);
    assert!(
        pair.samples
            .iter()
            .any(|s| s.sides.iter().all(|side| !side.is_empty()))
    );
    assert_eq!(pair.report.windows.contact, 207);
    let before = app.snapshot.clone();
    let proposed = pair.report.document.clone();
    audit.latest = Some((request, Ok(pair)));
    audit.primary = 2;
    audit.accept(&mut app, &event);
    assert_eq!(app.snapshot, before);
    audit.primary = 0;
    audit.accept(&mut app, &event);
    assert_eq!(app.doc, proposed);
    if app.snapshot != before {
        app.history(true);
        assert_eq!(app.snapshot, before);
    }
    Ok(())
}
