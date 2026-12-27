//! F6 is a frozen inspection session. Compare already-admitted births before
//! and after grading, so both panes use identical times, cameras and events.
use super::super::review::{gate, point};
use super::{DIM, MINT, Studio, hit, title};
use eframe::egui::{self, Color32, Rect, Ui};
use mcfx::effect::{
    focus::View,
    vision::{Confidence, Mark, Report, Stats},
};

mod metric;
use metric::Metric;

const GOLD: Color32 = Color32::from_rgb(255, 195, 108);
const RED: Color32 = Color32::from_rgb(250, 128, 145);

#[derive(Default, Clone, Copy, PartialEq)]
enum Show {
    #[default]
    Overlay,
    Current,
    History,
    Age,
}

#[derive(Default)]
pub(in crate::studio) struct Review {
    pub open: bool,
    pub compare: bool,
    show: Show,
    metric: Metric,
    risk: bool,
    camera: usize,
    cache: [Option<(u32, Vec<Mark>)>; 2],
}

pub(super) fn description(m: &Mark) -> String {
    let confidence = match m.confidence {
        Confidence::Measured => "实测曲线",
        Confidence::Analytic => "模型估算",
        Confidence::Approximate => "近似中心",
    };
    let mut source = m.emitter.clone();
    if !m.instance.is_empty() {
        source.push_str(&format!(" · {}", m.instance));
    }
    if let Some(i) = m.binding {
        source.push_str(&format!(" · 事件 {}", i + 1));
    }
    if let Some(i) = m.layer {
        source.push_str(&format!(" · 层 {}", i + 1));
    }
    source.push_str(&format!(" · 点 {}", m.id));
    if !m.brushes.is_empty() {
        let layers = m
            .brushes
            .iter()
            .map(|i| (i + 1).to_string())
            .collect::<Vec<_>>()
            .join("、");
        source.push_str(&format!(" · 属性层 {layers}"));
    }
    format!(
        "{source}\n{} ×{}   ·   {}{}   ·   出生 {}t   ·   年龄 {}t\n{}   ·   半径 {:.3} 格   ·   存活 {:.1}%",
        m.kind,
        m.count,
        title(m.mode),
        if m.protected { " · 保护" } else { "" },
        m.birth,
        m.age,
        confidence,
        m.radius,
        m.weight * 100.
    )
}

fn risk(s: &Stats, i: usize) -> f64 {
    s.risk.get(i).copied().unwrap_or_default()
}

pub(super) fn chart(ui: &mut Ui, r: &Report, view: usize, tick: u32, height: f32) -> Option<u32> {
    let frame = r.frames.get(tick as usize)?;
    let current = &frame.after;
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(MINT, format!("在场 {:.1}", current.live));
        ui.colored_label(GOLD, format!("余辉 {:.1}", current.glow));
        ui.colored_label(RED, format!("风险 {:.1}%", 100. * risk(current, view)));
        if height > 50. {
            ui.colored_label(
                DIM,
                format!(
                    "优化前在场 {:.1}   ·   发射 {} 条改为 {} 条   ·   覆盖 {:.2}%",
                    frame.before.live,
                    frame.before.commands,
                    current.commands,
                    current.coverage.get(view).copied().unwrap_or_default() * 100.
                ),
            );
            if current.over > 0. {
                ui.colored_label(GOLD, format!("超预算 +{:.1}", current.over));
            }
            super::note(ui, "拖动曲线定位");
        }
    });
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(1.), height),
        egui::Sense::click_and_drag(),
    );
    hit(response.clone(), "轮廓曲线");
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3., Color32::from_rgb(7, 15, 25));
    let w = rect.width();
    let n = r.frames.len();
    let x = |t: usize| rect.left() + w * t as f32 / (n - 1).max(1) as f32;
    let peak = r.before.live.max(r.after.live).max(1.);
    let stride = n.div_ceil(w.ceil() as usize);
    let mut lines: [Vec<_>; 4] = Default::default();
    for (i, chunk) in r.frames.chunks(stride).enumerate() {
        let mut values = [0.0_f64; 4];
        for f in chunk {
            for (out, v) in values.iter_mut().zip([
                f.before.live / peak,
                f.after.live / peak,
                f.after.glow / peak,
                risk(&f.after, view),
            ]) {
                *out = out.max(v);
            }
        }
        for (line, v) in lines.iter_mut().zip(values) {
            line.push(egui::pos2(
                x(i * stride),
                rect.bottom() - 3. - v as f32 * (height - 7.),
            ));
        }
    }
    for (line, c) in lines
        .into_iter()
        .zip([DIM.gamma_multiply(0.65), MINT, GOLD, RED])
    {
        painter.add(egui::Shape::line(line, (1.5, c)));
    }
    painter.vline(x(tick as usize), rect.y_range(), (1.25, Color32::WHITE));
    let pos = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos())?;
    let t = (((pos.x - rect.left()) / w).clamp(0., 1.) * (n - 1) as f32).round() as usize;
    let s = &r.frames[t].after;
    let seek = response.clicked() || response.dragged();
    response.on_hover_text(format!(
        "{t}t · 在场 {:.1} · 余辉 {:.1} · 风险 {:.1}%",
        s.live,
        s.glow,
        risk(s, view) * 100.
    ));
    seek.then_some(t as u32)
}

impl Review {
    pub fn new(app: &mut Studio) -> Self {
        if app.brush_open() {
            // Any previous inspection belongs to an older document or tick.
            app.focus.vision.pick = None;
        }
        Self {
            open: app.vision_open() && app.effect.vision_report().is_some(),
            camera: app.focus.view,
            ..Default::default()
        }
    }

    pub fn controls(&mut self, ui: &mut Ui, app: &mut Studio) {
        let Some(report) = app.effect.vision_report() else {
            self.open = false;
            return;
        };
        self.camera = self.camera.min(report.views.len() - 1);
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            hit(ui.toggle_value(&mut self.open, "动态轮廓"), "动态轮廓");
            if !self.open {
                super::note(ui, "按来源追溯余辉与在场负载");
                return;
            }
            for (show, name) in [
                (Show::Overlay, "叠加"),
                (Show::Current, "当前发射"),
                (Show::History, "仅历史"),
                (Show::Age, "年龄热图"),
            ] {
                hit(ui.selectable_value(&mut self.show, show, name), name);
            }
            ui.separator();
            hit(ui.checkbox(&mut self.compare, "优化前后"), "优化前后");
            hit(ui.checkbox(&mut self.risk, "风险标记"), "风险标记");
            ui.separator();
            for (i, view) in report.views.iter().enumerate() {
                hit(
                    ui.selectable_value(&mut self.camera, i, &view.name),
                    &format!("轮廓机位 {i}"),
                );
            }
            for (label, glow) in [("最大风险", false), ("余辉峰值", true)] {
                let score = |s: &Stats| if glow { s.glow } else { risk(s, self.camera) };
                if hit(
                    ui.add_enabled(score(&report.after) > 0., egui::Button::new(label)),
                    label,
                ) && let Some(f) = report
                    .frames
                    .iter()
                    .max_by(|a, b| score(&a.after).total_cmp(&score(&b.after)))
                {
                    jump = Some(f.tick);
                }
            }
            if report.truncated {
                ui.colored_label(GOLD, "可能还有更早的余辉");
            }
            if app.perf.policy.active() {
                super::note(ui, "本页分析早于部署预算");
            }
        });
        if self.open {
            app.focus.view = self.camera;
            if !report.brushes.is_empty() {
                jump = self.diagnostics(ui, report, app.tick).or(jump);
            } else {
                self.metric = Metric::Overview;
            }
            let selected = if self.metric == Metric::Overview {
                chart(ui, report, self.camera, app.tick, 56.)
            } else {
                self.metric.chart(ui, report, self.camera, app.tick)
            };
            if let Some(t) = selected.or(jump) {
                app.jump(t);
            }
        }
    }

    pub fn draw(&mut self, ui: &Ui, response: &egui::Response, app: &mut Studio) {
        let Some(report) = app.effect.vision_report() else {
            return;
        };
        let Some(frame) = report.frames.get(app.tick as usize) else {
            return;
        };
        let rect = response.rect;
        if rect.width() < 16. || rect.height() < 60. {
            return;
        }
        let view = &report.views[self.camera];
        let painter = ui.painter_at(rect);
        let tips = if self.show == Show::Age {
            "金色为当刻，青色到蓝色逐渐变旧"
        } else {
            "悬停查看来源，单击锁定并暂停"
        };
        let hint = app.focus.vision.pick.as_ref().map_or_else(
            || tips.to_owned(),
            |m| {
                format!(
                    "已选 {} · 点 {} · 出生 {}t · 年龄 {}t · 返回笔刷定位采样点",
                    m.emitter, m.id, m.birth, m.age
                )
            },
        );
        painter.text(
            rect.left_bottom() + egui::vec2(14., -9.),
            egui::Align2::LEFT_BOTTOM,
            hint,
            egui::FontId::proportional(14.),
            DIM,
        );
        let mut canvas = rect.shrink(10.);
        canvas.max.y -= 26.;
        let mut areas = [canvas, canvas];
        if self.compare {
            if canvas.aspect_ratio() >= view.aspect as f32 {
                areas[0].max.x = canvas.center().x - 5.;
                areas[1].min.x = canvas.center().x + 5.;
            } else {
                areas[0].max.y = canvas.center().y - 5.;
                areas[1].min.y = canvas.center().y + 5.;
            }
        }
        let history = app.doc["vision"]["history"].as_u64().unwrap_or(32) as f32;
        for (i, mut area) in areas.into_iter().enumerate() {
            let before = i == 0;
            if before && !self.compare {
                continue;
            }
            let stats = if before { &frame.before } else { &frame.after };
            let name = if before {
                "优化前"
            } else if self.compare {
                "优化后"
            } else {
                "当前方案"
            };
            painter.text(
                area.center_top(),
                egui::Align2::CENTER_TOP,
                if self.metric == Metric::Overview {
                    format!(
                        "{name}    ·    在场 {:.1}    ·    余辉 {:.1}    ·    风险 {:.1}%",
                        stats.live,
                        stats.glow,
                        risk(stats, self.camera) * 100.
                    )
                } else {
                    format!("{name}    ·    {}", self.metric.caption(stats, self.camera))
                },
                egui::FontId::proportional(15.),
                if before { GOLD } else { MINT },
            );
            area.min.y += 25.;
            if area.height() < 1. {
                continue;
            }
            let gate = gate(area, view);
            if gate.width() < 1. || gate.height() < 1. {
                continue;
            }
            #[cfg(test)]
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("vision_gate"), gate));
            painter.rect_filled(gate, 0., Color32::from_rgb(9, 16, 28));
            painter.rect_stroke(
                gate,
                0.,
                (1., Color32::from_rgb(50, 71, 92)),
                egui::StrokeKind::Inside,
            );
            if self.cache[i].as_ref().is_none_or(|(t, _)| *t != app.tick) {
                self.cache[i] = Some((app.tick, app.effect.vision_frame(app.tick, before)));
            }
            let marks = &self.cache[i].as_ref().unwrap().1;
            let lens = Lens {
                view,
                index: self.camera,
                gate,
                show: self.show,
                metric: self.metric,
                risk: self.risk,
                history,
            };
            if let Some(m) = lens.paint(ui, response, marks) {
                response.clone().on_hover_text(description(m));
                if response.clicked() {
                    app.focus.vision.pick = Some(m.clone());
                    app.running = false;
                }
            }
        }
    }
}

struct Lens<'a> {
    view: &'a View,
    index: usize,
    gate: Rect,
    show: Show,
    metric: Metric,
    risk: bool,
    history: f32,
}

impl Lens<'_> {
    fn paint<'a>(&self, ui: &Ui, response: &egui::Response, marks: &'a [Mark]) -> Option<&'a Mark> {
        let pointer = response.hover_pos().filter(|p| self.gate.contains(*p));
        let paint = ui.painter_at(self.gate);
        let mut nearest = None;
        let mut distance = f32::INFINITY;
        // Youngest births are first in the plan. Composite older strokes underneath.
        for m in marks.iter().rev() {
            if (self.show == Show::Current && m.age != 0)
                || (self.show == Show::History && m.age == 0)
            {
                continue;
            }
            let Some((p, k)) = point(self.gate, self.view, m.position) else {
                continue;
            };
            let radius = (k * m.radius as f32).clamp(0.75, self.gate.height());
            if !self.gate.expand(radius).contains(p) {
                continue;
            }
            let [r, g, b] = if self.show == Show::Age {
                if m.age == 0 {
                    [255, 206, 104]
                } else {
                    let t = (m.age as f32 / self.history).sqrt().clamp(0., 1.);
                    [63, (255. - 167. * t) as u8, (168. + 87. * t) as u8]
                }
            } else if self.metric == Metric::Intensity {
                let [r, g, b] = m.color;
                [(255. * (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0., 1.)).round() as u8; 3]
            } else {
                m.color.map(|c| (c.clamp(0., 1.) * 255.).round() as u8)
            };
            let alpha = (m.weight * m.opacity * f64::from(m.count)).clamp(0., 1.);
            if alpha < 1. / 255. {
                continue;
            }
            paint.circle_filled(
                p,
                radius,
                Color32::from_rgba_unmultiplied(r, g, b, (255. * alpha) as u8),
            );
            if self.metric == Metric::Local
                && let Some(&risk) = m.local_risk.get(self.index)
                && risk > 0.
            {
                paint.circle_stroke(
                    p,
                    (radius + 1.5).max(3.),
                    (1., RED.gamma_multiply(0.45 + 0.55 * risk as f32)),
                );
            } else if self.metric == Metric::Continuity && m.age == 0 {
                paint.circle_stroke(p, (radius + 1.).max(2.), (1., MINT));
            }
            if self.risk && m.risk[self.index] > 0.25 {
                paint.circle_stroke(p, radius + 1., (1., RED));
            }
            if let Some(pos) = pointer {
                let d = p.distance_sq(pos);
                if d <= distance && d < (radius + 5.).max(9.).powi(2) {
                    nearest = Some((m, p, radius));
                    distance = d;
                }
            }
        }
        let (m, p, radius) = nearest?;
        paint.circle_stroke(p, (radius + 2.).max(5.), (1.5, Color32::WHITE));
        Some(m)
    }
}

impl Studio {
    pub(in crate::studio) fn return_to_brush(&mut self) {
        self.open_brush();
        if let Some(mark) = self.focus.vision.pick.clone() {
            let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
            self.jump(mark.birth.min(duration - 1));
            self.focus.vision.brush.select_mark(&mark, &self.doc);
        }
    }
    pub(in crate::studio) fn return_to_vision(&mut self) {
        self.open_vision();
        if let Some(m) = self.focus.vision.pick.as_ref() {
            let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
            self.jump(m.birth.min(duration - 1));
        }
    }
}
