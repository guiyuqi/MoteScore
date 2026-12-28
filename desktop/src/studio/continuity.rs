//! Selected stroke in the isolated F6 simulation. A real stroke can be present
//! between births. Compare its current centerline with all surviving dust, even
//! on silent ticks, in the same camera and with the same quality policy.
use super::{Camera, DIM, MINT, Node, Studio, assembly, material::Atlas, particles::Simulation};
use anyhow::{Context, Result};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Ui, vec2};
use mcfx::effect::{
    Effect,
    stroke::{Direction, Stroke},
};
use serde_json::Value;
use std::collections::VecDeque;
const GAP: Color32 = Color32::from_rgb(255, 116, 101);
const CROWDED: Color32 = Color32::from_rgb(250, 193, 85);
const TRAIL: Color32 = Color32::from_rgb(178, 147, 250);
#[derive(Default)]
pub(super) struct Review {
    pub(super) open: bool,
    pub(super) compare: bool,
    rhythm: bool,
    trace: bool,
    choices: Vec<(usize, String)>,
    index: usize,
    reference: Option<(Effect, Simulation)>,
    gap: bool,
    cluster: bool,
    ghost: bool,
    history: [History; 2],
}
#[derive(Default)]
struct History {
    values: VecDeque<(u32, f32)>,
    camera: Option<([f32; 6], Rect)>,
}
impl History {
    // Do not report a scrub, a camera change or two draws of the same tick as flicker.
    fn record(&mut self, tick: u32, light: f32, c: Camera, r: Rect) -> Option<f32> {
        let key = (
            [
                c.yaw,
                c.pitch,
                c.zoom,
                c.target[0],
                c.target[1],
                c.target[2],
            ],
            r,
        );
        if self.camera != Some(key)
            || self
                .values
                .back()
                .is_some_and(|(last, _)| tick < *last || tick > *last + 1)
        {
            self.values.clear();
        }
        self.camera = Some(key);
        if self.values.back().is_some_and(|(last, _)| tick == *last) {
            self.values.pop_back();
        }
        self.values.push_back((tick, light));
        if self.values.len() > 12 {
            self.values.pop_front();
        }
        if self.values.len() < 2 {
            return None;
        }
        let mean = self.values.iter().map(|(_, l)| l).sum::<f32>() / self.values.len() as f32;
        if mean < 0.001 {
            return None;
        }
        Some(
            (self
                .values
                .iter()
                .map(|(_, l)| (l - mean).powi(2))
                .sum::<f32>()
                / self.values.len() as f32)
                .sqrt()
                / mean,
        )
    }
}

struct Dot {
    pos: Pos2,
    r: f32,
    age: usize,
    light: f32,
}
struct Segment {
    pos: Pos2,
    len: f32,
    hits: u16,
}
#[derive(Default)]
struct Stats {
    length: f32,
    covered: f32,
    repeated: f32,
    gap: f32,
    light: f32,
    history: usize,
    off: usize,
    missing: Vec<Pos2>,
    clusters: Vec<Pos2>,
    outside: Vec<Pos2>,
}

// A repeating stroke can have surviving coverage on the intervening ticks.
// A single emission has only one target tick, even when the dust outlives it.
fn in_window(schedule: &Value, tick: u32) -> bool {
    let t = u64::from(tick);
    if let Some(at) = schedule["at_tick"].as_u64() {
        return t == at;
    }
    schedule["start_tick"].as_u64().is_some_and(|a| a <= t)
        && schedule["end_tick"].as_u64().is_some_and(|b| t < b)
}

// The overlay has only copy zero's path, whereas the simulation retains
// every copy under one emitter ID. Keep the comparison, omit its metrics.
fn is_array(layer: &Value) -> bool {
    layer["modifiers"][0]["settings"]["copies"]["const"]
        .as_u64()
        .is_some_and(|n| n > 1)
}

fn active(s: &Stroke, t: u32, u: f64) -> bool {
    let w = &s.write;
    let phase = match w.direction {
        Direction::Center => (2. * u - 1.).abs(),
        Direction::Reverse => 1. - u,
        Direction::Forward => u,
    };
    if t < w.start
        || phase > w.progress(t)
        || (w.hold + w.fade > 0 && t >= w.start + w.duration + w.hold + w.fade)
    {
        return false;
    }
    if s.temporal.gaps.iter().any(|&[a, b]| a <= u && u <= b) {
        return false;
    }
    let d = &s.style.density;
    if d.is_empty() {
        return true;
    }
    let i = d.partition_point(|&(x, _)| x < u);
    let a = d[i.saturating_sub(1)];
    let b = d[i.min(d.len() - 1)];
    if a.0 == b.0 {
        a.1 > 0.
    } else {
        a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0) > 0.
    }
}

// Arc segments are weighted by projected length. Missing or deliberately blank
// samples break a run. Occupied length counts each segment at most once.
fn measure(segments: &mut [Segment], dots: &[Dot], closed: bool) -> Stats {
    let mut stats = Stats::default();
    for d in dots {
        let mut near = false;
        stats.light += d.light * d.r * d.r;
        let radius = d.r + 1.5;
        for segment in segments.iter_mut().filter(|s| s.len > 0.) {
            let dist = segment.pos.distance_sq(d.pos);
            near |= dist <= (radius * 2.2).powi(2);
            if dist <= radius * radius {
                segment.hits = segment.hits.saturating_add(1);
            }
        }
        if d.age > 0 {
            stats.history += 1;
            if !near {
                stats.outside.push(d.pos);
            }
        }
    }
    let (mut run, mut first, mut leading) = (0., 0., true);
    for s in segments {
        stats.length += s.len;
        if s.hits == 0 && s.len > 0. {
            run += s.len;
            if leading {
                first = run;
            }
            stats.gap = stats.gap.max(run);
            stats.missing.push(s.pos);
        } else {
            run = 0.;
            leading = false;
            stats.covered += s.len;
            if s.hits > 1 {
                stats.repeated += s.len;
                stats.clusters.push(s.pos);
            }
        }
    }
    if closed && !leading {
        stats.gap = stats.gap.max(run + first);
    }
    if stats.length > 0. {
        stats.off = stats.outside.len();
    } else {
        stats.outside.clear();
    }
    stats
}

fn choices(doc: &Value) -> Vec<(usize, String)> {
    doc["emitters"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(i, l)| l["source"]["kind"] == "ink_stroke" && Node::Layer(*i).visible(doc))
        .map(|(i, _)| (i, Node::Layer(i).caption(doc).to_owned()))
        .collect()
}

impl Review {
    pub(super) fn new(app: &Studio) -> Self {
        let choices = choices(&app.doc);
        let index = choices
            .iter()
            .position(|(i, _)| *i == app.selected)
            .unwrap_or(0);
        Self {
            choices,
            index,
            gap: true,
            rhythm: app.effect.cadence_report().is_some(),
            ..Default::default()
        }
    }
    pub(super) fn available(&self) -> bool {
        !self.choices.is_empty()
    }
    pub(super) fn controls(&mut self, ui: &mut Ui, app: &mut Studio) {
        ui.horizontal_wrapped(|ui| {
            if assembly::hit(ui.toggle_value(&mut self.open, "笔迹检查"), "笔迹检查") && self.open
            {
                app.running = false;
            }
            if !self.open {
                ui.small("选一笔看缺口、聚集与余辉偏离");
                return;
            }
            let old = self.index;
            egui::ComboBox::from_id_salt("diagnostic_stroke")
                .width(118.)
                .selected_text(&self.choices[self.index].1)
                .show_ui(ui, |ui| {
                    for (k, (_, name)) in self.choices.iter().enumerate() {
                        ui.selectable_value(&mut self.index, k, name);
                    }
                });
            let array = is_array(&app.doc["emitters"][self.choices[self.index].0]);
            if !array {
                ui.checkbox(&mut self.gap, egui::RichText::new("缺口").color(GAP));
                ui.checkbox(
                    &mut self.cluster,
                    egui::RichText::new("聚集").color(CROWDED),
                );
                ui.checkbox(
                    &mut self.ghost,
                    egui::RichText::new("余辉偏离").color(TRAIL),
                )
                .on_hover_text("偏离本刻中心线的历史颗粒，可能包含刻意保留的拖尾");
            }
            let title = if self.rhythm {
                "原排程对照"
            } else {
                "固定对照"
            };
            let toggle = ui.toggle_value(&mut self.compare, title);
            if assembly::hit(toggle, title) || self.index != old {
                self.history = Default::default();
            }
            if app.effect.cadence_report().is_some() {
                if assembly::hit(ui.toggle_value(&mut self.rhythm, "发射节奏"), "发射节奏")
                {
                    self.reference = None;
                    self.history = Default::default();
                }
                if self.rhythm {
                    ui.checkbox(&mut self.trace, "历史轮廓")
                        .on_hover_text("叠加前 1、3、6 刻中心线，仅供运动参考。");
                }
            }
            if array {
                ui.colored_label(CROWDED, "阵列笔触暂不估算，可逐刻对照");
                return;
            }
            ui.small("投影估算 (?)").on_hover_text(concat!(
                "按当前镜头和所选笔触的中心线估计。主动留白不计入断线。\n",
                "亮度波动取最近 12 个连续游戏刻的变异系数。移动镜头或跳刻会重置。"
            ));
        });
        if self.open && self.rhythm {
            let id = app.doc["emitters"][self.choices[self.index].0]["id"]
                .as_str()
                .unwrap();
            if let Some(layer) = app.effect.cadence_report().and_then(|r| r.layer(id)) {
                if let Some(t) = super::pen::cadence::plot(ui, layer, app.tick, true) {
                    app.jump(t);
                }
            } else {
                ui.small("所选笔触沿用原排程，可选择已启用发射节奏的图层。");
            }
        }
    }
    pub(super) fn draw(
        &mut self,
        ui: &Ui,
        rect: Rect,
        app: &Studio,
        live: &mut Simulation,
        atlas: &Atlas,
    ) -> Result<()> {
        let i = self.choices[self.index].0;
        let layer = &app.doc["emitters"][i];
        let id = layer["id"].as_str().context("缺少笔触 ID")?;
        let settings: Stroke = serde_json::from_value(layer["source"]["settings"].clone())?;
        let duration = app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let looping = app.doc["timeline"]["loop"].as_bool().unwrap_or(false);
        let t = app.tick;
        let camera = app.camera;
        let array = is_array(layer);
        let points = if !array && in_window(&layer["schedule"], t) {
            let map = app.effect.layer_map(id, t).context("找不到笔触变换")?;
            settings
                .centerline_at(t, 256)
                .into_iter()
                .map(|p| map.point(p).map(|v| v as f32))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut current = rect;
        if self.compare {
            if self.reference.is_none() {
                let mut doc = app.doc.clone();
                for l in doc["emitters"].as_array_mut().unwrap() {
                    if self.rhythm {
                        l.as_object_mut().unwrap().remove("cadence");
                    } else if l["source"]["kind"] == "ink_stroke"
                        && l["source"]["settings"]["temporal"].is_object()
                    {
                        l["source"]["settings"]["temporal"]["mode"] = Value::from("fixed");
                    }
                }
                let mut base = Effect::parse(&serde_json::to_vec(&doc)?)?;
                if app.perf.policy.active() {
                    base.set_output(&app.perf.policy, app.perf.band())?;
                }
                self.reference = Some((base, Simulation::default()));
            }
            current.min.x = rect.center().x;
            ui.painter()
                .vline(rect.center().x, rect.y_range(), (1., DIM));
        }
        let mut panes = vec![(
            current,
            &app.effect,
            live,
            if self.rhythm {
                "当前节奏"
            } else {
                "当前采样"
            },
            MINT,
        )];
        if self.compare
            && let Some((base, sim)) = &mut self.reference
        {
            let mut left = rect;
            left.max.x = rect.center().x;
            panes.push((
                left,
                base,
                sim,
                if self.rhythm {
                    "原排程"
                } else {
                    "固定采样"
                },
                CROWDED,
            ));
        }
        for ((area, fx, sim, label, color), history) in panes.into_iter().zip(&mut self.history) {
            sim.seek_stroke(fx, t, duration, looping, self.compare && self.rhythm)?;
            let paint = ui.painter_at(area);
            let mut field = area.shrink2(vec2(8., 36.));
            field.max.y -= 23.;
            if field.height() < 8. || field.width() < 8. {
                continue;
            }
            sim.paint(ui, field, camera, atlas);
            let status = if sim.limited {
                "  ·  预览截断"
            } else {
                ""
            };
            if array {
                paint.text(
                    area.min + vec2(18., 13.),
                    Align2::LEFT_TOP,
                    format!("{label}{status}"),
                    FontId::proportional(16.),
                    color,
                );
                continue;
            }
            if self.rhythm && self.trace {
                for age in [6, 3, 1] {
                    if let Some(old) = t.checked_sub(age)
                        && in_window(&layer["schedule"], old)
                        && let Some(map) = fx.layer_map(id, old)
                    {
                        let points = settings
                            .centerline_at(old, 129)
                            .into_iter()
                            .map(|v| camera.project(field, map.point(v).map(|x| x as f32)).0)
                            .collect();
                        paint.add(egui::Shape::line(
                            points,
                            (1., TRAIL.gamma_multiply(0.85 / age as f32)),
                        ));
                    }
                }
                if points.len() > 1 {
                    paint.add(egui::Shape::line(
                        points.iter().map(|&p| camera.project(field, p).0).collect(),
                        (1.3, MINT),
                    ));
                }
            }
            let mut segments = Vec::new();
            for (k, pair) in points.windows(2).enumerate() {
                let u = (k as f64 + 0.5) / (points.len() - 1) as f64;
                let a = camera.project(field, pair[0]).0;
                let b = camera.project(field, pair[1]).0;
                let pos = a.lerp(b, 0.5);
                let valid =
                    active(&settings, t, u) && camera.depth(pair[0]) < 24.9 && field.contains(pos);
                segments.push(Segment {
                    pos,
                    len: if valid { a.distance(b) } else { 0. },
                    hits: 0,
                });
            }
            let dots = sim
                .stroke_dots(id)
                .filter_map(|(point, size, age, light)| {
                    let (pos, k) = camera.project(field, point);
                    (field.contains(pos) && camera.depth(point) < 24.9).then_some(Dot {
                        pos,
                        r: (size * k * 0.91).clamp(0.5, 180.),
                        age,
                        light,
                    })
                })
                .collect::<Vec<_>>();
            let stats = measure(&mut segments, &dots, settings.closed);
            for (enabled, set, tint) in [
                (self.gap, &stats.missing, GAP),
                (self.cluster, &stats.clusters, CROWDED),
                (self.ghost, &stats.outside, TRAIL),
            ] {
                if enabled {
                    for &p in set {
                        paint.circle_filled(p, 1.7, tint);
                    }
                }
            }
            let variation = history
                .record(t, stats.light, camera, field)
                .map_or_else(|| "—".into(), |v| format!("{:.1}%", 100. * v));
            let coverage = if stats.length > 0. {
                format!(
                    "覆盖 {:.0}%    最长断线 {:.1} px    重复覆盖 {:.0}%",
                    100. * stats.covered / stats.length,
                    stats.gap,
                    100. * stats.repeated / stats.length
                )
            } else {
                "当前视野无目标轮廓".into()
            };
            let off = if stats.length > 0. && stats.history > 0 {
                format!("{:.1}%", stats.off as f32 * 100. / stats.history as f32)
            } else {
                "—".into()
            };
            let efficiency = stats.covered / (dots.len().max(1) as f32);
            paint.text(
                area.min + vec2(18., 13.),
                Align2::LEFT_TOP,
                format!("{label}    {} 颗{status}", dots.len()),
                FontId::proportional(16.),
                color,
            );
            paint.text(
                area.left_bottom() + vec2(18., -39.),
                Align2::LEFT_BOTTOM,
                coverage,
                FontId::proportional(15.),
                Color32::WHITE,
            );
            paint.text(
                area.left_bottom() + vec2(18., -14.),
                Align2::LEFT_BOTTOM,
                format!("余辉偏离 {off}    亮度波动 {variation}    {efficiency:.2} px/颗"),
                FontId::proportional(14.),
                DIM,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn single_emission_ends_immediately_but_repeating_strokes_include_silent_ticks() {
        let once = json!({"type":"once","at_tick":7});
        let repeat = json!({"type":"repeating","start_tick":7,"end_tick":11,"interval_ticks":2});
        assert_eq!(
            [6, 7, 8, 10, 11].map(|t| in_window(&once, t)),
            [false, true, false, false, false]
        );
        assert_eq!(
            [6, 7, 8, 10, 11].map(|t| in_window(&repeat, t)),
            [false, true, true, true, false]
        );
    }

    #[test]
    fn visible_arrays_allow_comparison_but_only_a_single_copy_has_a_matching_path() {
        let mut layer = json!({"id":"leaf","source":{"kind":"ink_stroke"}});
        assert!(!is_array(&layer));
        layer["modifiers"] = json!([{"type":"radial","settings":{"copies":{"const":1}}}]);
        assert!(!is_array(&layer));
        layer["modifiers"][0]["settings"]["copies"]["const"] = json!(2);
        assert!(is_array(&layer));
        let mut doc =
            json!({"groups":[{"id":"hidden","enabled":false}],"emitters":[layer,layer,layer]});
        doc["emitters"][0]["enabled"] = json!(false);
        doc["emitters"][1]["group"] = json!("hidden");
        assert_eq!(choices(&doc), vec![(2, "leaf".to_owned())]);
    }

    #[test]
    fn changing_the_camera_or_seeking_restarts_the_light_window() {
        let mut h = History::default();
        let mut camera = Camera::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(300., 200.));
        assert_eq!(h.record(3, 1., camera, rect), None);
        assert_eq!(h.record(4, 3., camera, rect), Some(0.5));
        assert_eq!(h.record(4, 1., camera, rect), Some(0.));
        assert_eq!(h.record(6, 2., camera, rect), None);
        assert_eq!(h.record(4, 2., camera, rect), None);
        camera.zoom *= 1.1;
        assert_eq!(h.record(5, 2., camera, rect), None);
        for t in 6..=18 {
            h.record(t, 1., camera, rect);
        }
        assert_eq!(h.values.len(), 12);
        assert_eq!(h.record(19, 1., camera, rect), Some(0.));
    }

    #[test]
    fn closed_gaps_join_at_the_seam_but_stop_at_deliberate_whitespace() {
        let mut segments = [4., 6., 0., 3., 7.].map(|len| Segment {
            pos: Pos2::ZERO,
            len,
            hits: 0,
        });
        segments[1].hits = 2;
        let stats = measure(&mut segments, &[], true);
        assert_eq!(
            (stats.length, stats.covered, stats.repeated, stats.gap),
            (20., 6., 6., 14.)
        );
        assert_eq!(measure(&mut segments, &[], false).gap, 10.);
        segments[4].len = 0.;
        assert_eq!(measure(&mut segments, &[], true).gap, 4.);
        let dots = [0, 3].map(|age| Dot {
            pos: Pos2::new(100., 100.),
            r: 1.,
            age,
            light: 1.,
        });
        let stats = measure(&mut segments, &dots, false);
        assert_eq!((stats.off, stats.history), (1, 1));
        assert_eq!(measure(&mut [], &dots, false).off, 0);
    }
}
