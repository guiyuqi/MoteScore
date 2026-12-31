//! Compare all the accents together. Profiles are suggestions until accepted.
//! Bind every job to the snapshot, event and policy from which it was launched.
use super::*;
use mcfx::effect::ride::{
    rhythm::{self, Report, Request},
    visibility,
};
use std::sync::mpsc::{Receiver, TryRecvError};

const PROFILES: [(&str, &str); 6] = [
    ("balanced", "均衡"),
    ("fade", "渐弱"),
    ("rise", "渐强"),
    ("middle", "中间强调"),
    ("final", "重音收尾"),
    ("custom", "自定"),
];
pub(super) struct Rhythm {
    primary: usize,
    tolerance: u8,
    profile: usize,
    joint: bool,
    start: usize,
    count: usize,
    weights: std::collections::BTreeMap<(String, String), f64>,
    job: Option<Receiver<Job>>,
    latest: Option<Job>,
}
impl Default for Rhythm {
    fn default() -> Self {
        Self {
            primary: 0,
            tolerance: 20,
            profile: 0,
            joint: false,
            start: 0,
            count: 12,
            weights: Default::default(),
            job: None,
            latest: None,
        }
    }
}
struct Job {
    bytes: Vec<u8>,
    settings: Value,
    result: anyhow::Result<Report>,
}
impl Job {
    fn run(bytes: Vec<u8>, query: Request) -> Self {
        let settings = json!(query);
        let result = serde_json::from_slice(&bytes)
            .map_err(anyhow::Error::from)
            .and_then(|doc| rhythm::optimize(&doc, &query));
        Self {
            bytes,
            settings,
            result,
        }
    }
    fn matches(&self, app: &Studio, query: &Request) -> bool {
        self.bytes == app.snapshot && self.settings == json!(query)
    }
    fn accept(&self, app: &mut Studio, query: &Request) {
        if let Ok(report) = &self.result
            && self.matches(app, query)
            && report.selected != "original"
            && app.doc == serde_json::from_slice::<Value>(&self.bytes).unwrap()
        {
            app.doc = report.document.clone();
            if let Ok(Some(prev)) = app.validate_edit() {
                app.remember(prev);
                app.running = false;
                app.message = format!(
                    "节奏已更新 · {} · Ctrl+Z 可撤销",
                    rhythm::label(&report.selected)
                );
            }
        }
    }
}
impl Rhythm {
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui, track: &str) {
        let Some(index) = response_picker(ui, &app.doc, track, &mut app.ride.cue) else {
            ui.label("先关联一条重复响应，再检查轻重与余辉。");
            return;
        };
        let event = app.doc["responses"][index]["id"]
            .as_str()
            .unwrap()
            .to_string();
        let hits = app
            .effect
            .ride_plan
            .instances
            .iter()
            .filter(|x| x.event == event && x.active)
            .map(|x| (x.key.clone(), x.occurrence, x.contact.tick, x.locked))
            .collect::<Vec<_>>();
        if hits.len() < 2 {
            ui.label("至少需要两次有效触发。单次可在「对照」中检查。");
            return;
        }
        self.start = self.start.min(hits.len() - 2);
        if hits.len() > 2 {
            ui.add(egui::Slider::new(&mut self.start, 0..=hits.len() - 2).text("跳过前几次"));
        } else {
            self.start = 0;
        }
        let upper = (hits.len() - self.start).min(12);
        let mut n = self.count.clamp(2, upper);
        if upper > 2
            && ui
                .add(egui::Slider::new(&mut n, 2..=upper).text("联评次数"))
                .changed()
        {
            self.count = n;
        }
        let hits = &hits[self.start..self.start + n];
        ui.horizontal_wrapped(|ui| {
            for (i, (_, title)) in PROFILES.iter().enumerate() {
                ui.selectable_value(&mut self.profile, i, *title);
            }
        });
        let mut query = Request {
            event,
            preset: PROFILES[self.profile].0.into(),
            occurrences: hits.iter().map(|h| h.1).collect(),
            ..Default::default()
        };
        ui.horizontal_wrapped(|ui| {
            for (key, i, t, protected) in hits {
                let suffix = if *protected { " · 锁" } else { "" };
                if ui.small_button(format!("#{i}  {t}t{suffix}")).clicked() {
                    app.jump(*t);
                    app.ride.instance = key.clone();
                }
                if query.preset == "custom" {
                    let weight = self
                        .weights
                        .entry((query.event.clone(), key.clone()))
                        .or_insert(1.);
                    ui.push_id(key, |ui| {
                        ui.add(egui::Slider::new(weight, 0.1..=1.).step_by(0.01))
                    });
                    query.weights.push(*weight);
                    ui.end_row();
                }
            }
        });
        ui.checkbox(&mut self.joint, "允许选中事件间调配采样")
            .on_hover_text("默认保持各次响应的发射配额。启用后检查借出和补入的位置。");
        query.joint = self.joint;
        ui.collapsing("观察与容差", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.primary, 0, "均衡");
                for (i, key) in ["front", "side", "detail", "top"].into_iter().enumerate() {
                    ui.selectable_value(&mut self.primary, i + 1, visibility::label(key));
                }
            });
            ui.add(egui::Slider::new(&mut self.tolerance, 0..=100).text("容差 ‰"));
        });
        query.primary = self
            .primary
            .checked_sub(1)
            .map(|i| ["front", "side", "detail", "top"][i].to_owned());
        query.tolerance = self.tolerance as f64 / 1000.;
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(value) => {
                    self.latest = Some(value);
                    self.job = None;
                }
                Err(TryRecvError::Empty) => {
                    ui.spinner();
                    ui.label("正在对齐四机位、接触与余辉…");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(120));
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    ui.label("比较中断，请重试。");
                }
            }
        }
        if button(ui, "评估整段节奏") {
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            let bytes = app.snapshot.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Job::run(bytes, query));
                ctx.request_repaint();
            });
            self.job = Some(rx);
            self.latest = None;
            return;
        }
        let Some(job) = &self.latest else {
            ui.colored_label(
                DIM,
                "目标强度表示相对轻重。四视角离线试算，采纳后才修改作品。",
            );
            return;
        };
        if !job.matches(app, &query) {
            ui.colored_label(egui::Color32::GOLD, "作品或策略已变，请重新评估。");
            return;
        }
        let r = match &job.result {
            Ok(report) => report,
            Err(error) => {
                ui.colored_label(egui::Color32::GOLD, format!("{error:#}"));
                return;
            }
        };
        ui.separator();
        ui.colored_label(MINT, format!("推荐 · {}", rhythm::label(&r.selected)));
        if let (Some(a), Some(b)) = (
            r.candidates.iter().find(|c| c.name == "original"),
            r.candidates.iter().find(|c| c.name == r.selected),
        ) {
            ui.colored_label(DIM, format!("节奏偏差 {:.3} → {:.3}", a.error, b.error));
            ui.horizontal(|ui| {
                ui.colored_label(egui::Color32::GOLD, "目标");
                ui.colored_label(DIM, "原稿");
                ui.colored_label(MINT, "推荐");
                ui.small("点柱跳转");
            });
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 72.), egui::Sense::hover());
            let draw = ui.painter_at(rect);
            draw.rect_filled(rect, 4., egui::Color32::from_rgb(9, 20, 31));
            let width = rect.width() / r.windows.len() as f32;
            let max = r.weights.iter().copied().fold(0.1, f64::max);
            for (i, w) in r.windows.iter().enumerate() {
                let cell = egui::Rect::from_min_size(
                    rect.min + egui::vec2(i as f32 * width, 0.),
                    egui::vec2(width, rect.height()),
                );
                let response = ui.interact(cell, ui.id().with(("accent", i)), egui::Sense::click());
                if response.clicked() {
                    app.ride.instance = w.key.clone();
                    app.jump(w.contact);
                }
                if response.hovered() || app.ride.instance == w.key {
                    draw.rect_filled(cell, 3., MINT.gamma_multiply(0.1));
                }
                let x = cell.center().x;
                let y = |value: f64| cell.bottom() - 5. - (cell.height() - 10.) * value as f32;
                let dx = (width * 0.22).min(11.);
                for (left, color, h) in [
                    (x - dx, DIM, a.strengths[i]),
                    (x + 1., MINT, b.strengths[i]),
                ] {
                    draw.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(left, y(h)),
                            egui::pos2(left + dx - 1., y(0.)),
                        ),
                        1.,
                        color,
                    );
                }
                draw.hline(
                    (x - dx - 2.)..=(x + dx + 2.),
                    y(r.weights[i] / max),
                    (1.8, egui::Color32::GOLD),
                );
                response.on_hover_text(format!(
                    "第 {} 次 · {}t\n相对目标 {:.0}%\n原稿 {:.2} → 推荐 {:.2}",
                    w.occurrence,
                    w.contact,
                    r.weights[i] / max * 100.,
                    a.strengths[i],
                    b.strengths[i]
                ));
            }
            ui.label(format!(
                "重叠 {:.3} → {:.3} · 调配 {}",
                a.overlap, b.overlap, b.transfers
            ));
            ui.label(format!(
                "峰值 {} · 总数 {} · 存活上界 {}",
                b.budget.peak, b.budget.total, b.budget.upper
            ));
            if r.selected != "original" && button(ui, "采用推荐节奏") {
                job.accept(app, &query);
                self.latest = None;
                return;
            }
            ui.collapsing("查看最弱机位与阶段", |ui| {
                for (hit, e) in r.windows.iter().zip(&b.events) {
                    if let Some(view) = e.views.iter().min_by(|x, y| x.worst.total_cmp(&y.worst))
                        && let Some(t) = view.worst_tick
                        && ui
                            .link(format!(
                                "#{} · {} {}t · {:.3}",
                                hit.occurrence,
                                visibility::label(&view.camera),
                                t,
                                view.worst
                            ))
                            .clicked()
                    {
                        app.jump(t);
                    }
                }
            });
        }
        ui.label("候选 · 综合分 / 最低分");
        for c in &r.candidates {
            ui.colored_label(
                if c.eligible { MINT } else { DIM },
                format!(
                    "{}  {:.3} / {:.3}{}",
                    rhythm::label(&c.name),
                    c.score,
                    c.worst,
                    if c.eligible { "" } else { " ×" }
                ),
            )
            .on_hover_text(if c.eligible {
                "预算与视觉保护通过".to_owned()
            } else {
                c.blocked
                    .iter()
                    .map(|k| rhythm::label(k))
                    .collect::<Vec<_>>()
                    .join("、")
            });
        }
    }
}
#[test]
fn rhythm841_one_revision_across_all_contacts() -> anyhow::Result<()> {
    let mut app = Studio::fresh()?;
    app.load(include_bytes!("../../../../examples/win84_c.mcfx.json"))?;
    let mut query = Request {
        event: "splash".into(),
        ..Default::default()
    };
    let before = app.snapshot.clone();
    let job = Job::run(before.clone(), query.clone());
    let result = job.result.as_ref().unwrap();
    assert_eq!(result.windows.len(), 3);
    query.joint = true;
    job.accept(&mut app, &query);
    assert_eq!(app.snapshot, before);
    query.joint = false;
    job.accept(&mut app, &query);
    assert_eq!(app.doc, result.document);
    if app.snapshot != before {
        app.history(true);
        assert_eq!(app.snapshot, before);
    }
    Ok(())
}
