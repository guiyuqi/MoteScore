//! Hit testing and previews use the very same projected line. Its indices are
//! uniform in bind-space arc length, including after wind and rig deformation.
use super::*;
use temporal::{CORAL, Tool};

pub(super) struct Line(Vec<Pos2>);

impl Line {
    pub(super) fn new(s: &Stroke, tick: u32, camera: Camera, rect: Rect, map: LayerMap) -> Self {
        Self(
            s.centerline_at(tick, (s.points.len() * 8).clamp(512, 2048) + 1)
                .into_iter()
                .map(|p| project(camera, rect, map, p))
                .collect(),
        )
    }

    fn pick(&self, mouse: Pos2) -> Option<f64> {
        let (i, t, d) = nearest(&self.0, mouse)?;
        (d <= 14.).then(|| (i as f64 + f64::from(t)) / (self.0.len() - 1) as f64)
    }

    fn pos(&self, u: f64) -> Pos2 {
        let t = u * (self.0.len() - 1) as f64;
        let i = (t as usize).min(self.0.len() - 2);
        self.0[i].lerp(self.0[i + 1], (t - i as f64) as f32)
    }

    pub(super) fn paint(&self, paint: &Painter, s: &Stroke, mouse: Option<Pos2>) {
        if self.0.len() < 2 {
            return;
        }
        paint.add(Shape::line(self.0.clone(), (1.3, MINT)));
        let n = (self.0.len() - 1) as f64;
        for &[a, b] in &s.temporal.gaps {
            let mut segment = vec![self.pos(a)];
            let first = (a * n).ceil() as usize;
            let last = (b * n).floor() as usize;
            if first <= last {
                segment.extend_from_slice(&self.0[first..=last]);
            }
            segment.push(self.pos(b));
            paint.add(Shape::line(segment, (4., CORAL)));
            for u in [a, b] {
                paint.circle(self.pos(u), 3.5, CORAL, (1., INK));
            }
        }
        for &u in &s.protect {
            paint.circle(self.pos(u), 5., INK, (2., GOLD));
        }
        if let Some(u) = mouse.and_then(|p| self.pick(p)) {
            let p = self.pos(u);
            paint.circle_stroke(p, 8., (1.5, Color32::WHITE));
            paint.text(
                p - egui::vec2(0., 13.),
                egui::Align2::CENTER_BOTTOM,
                format!("{:.1}%", 100. * u),
                egui::FontId::proportional(13.),
                Color32::WHITE,
            );
        }
    }
}

pub(super) struct Trace {
    pub line: Line,
    tool: Tool,
    first: f64,
    last: f64,
    pins: Vec<f64>,
    gaps: Vec<[f64; 2]>,
    error: Option<&'static str>,
}

impl Trace {
    pub(super) fn start(line: Line, mouse: Pos2, tool: Tool, s: &Stroke) -> Option<Self> {
        let first = line.pick(mouse)?;
        Some(Self {
            line,
            tool,
            first,
            last: first,
            pins: s.protect.clone(),
            gaps: s.temporal.gaps.clone(),
            error: None,
        })
    }

    pub(super) fn drag(&mut self, p: Pos2, s: &mut Stroke) {
        // Unwrap the closed seam so a drag from 98% to 3% only paints 5%.
        if let Some(u) = self.line.pick(p) {
            self.last = if s.closed {
                u + (self.last - u).round()
            } else {
                u
            };
        }
        let a = self.first.min(self.last);
        let b = self.first.max(self.last);
        s.protect.clone_from(&self.pins);
        s.temporal.gaps.clone_from(&self.gaps);
        self.error = None;
        match self.tool {
            Tool::Protect => {
                let steps = ((b - a).min(1.) * 20.).ceil() as usize;
                for i in 0..=steps {
                    let u = a + (b - a).min(1.) * i as f64 / steps.max(1) as f64;
                    let u = if s.closed {
                        u.rem_euclid(1.)
                    } else {
                        u.clamp(0., 1.)
                    };
                    if !s.protect.iter().any(|v| (u - v).abs() < 0.001) {
                        s.protect.push(u);
                    }
                }
                if s.protect.len() > 64 {
                    self.error = Some("最多 64 个保护点，请缩短范围或先擦除部分保护点");
                    s.protect.clone_from(&self.pins);
                } else if s.protect.len() != self.pins.len() {
                    s.protect.sort_by(f64::total_cmp);
                }
            }
            Tool::Gap => {
                let gaps = &mut s.temporal.gaps;
                let (lo, hi) = if b - a < 0.001 {
                    (a - 0.01, a + 0.01)
                } else {
                    (a, b)
                };
                insert_gap(gaps, lo, hi, s.closed);
                if gaps.len() > 32 {
                    self.error = Some("最多 32 段留白，请先擦除部分留白");
                    gaps.clone_from(&self.gaps);
                }
            }
            Tool::Erase => {
                let gaps = &mut s.temporal.gaps;
                if let Some(i) = gaps
                    .iter()
                    .position(|&[a, b]| (a..=b).contains(&self.first))
                {
                    gaps.remove(i);
                } else if let Some((i, _)) = self
                    .pins
                    .iter()
                    .enumerate()
                    .map(|(i, &u)| (i, self.line.pos(u).distance(self.line.pos(self.first))))
                    .filter(|(_, d)| *d <= 10.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                {
                    s.protect.remove(i);
                }
            }
        }
    }

    pub(super) fn commit(self, app: &mut Studio, next: &Stroke) {
        if let Some(message) = self.error {
            app.message = message.into();
            return;
        }
        let layer = &mut app.doc["emitters"][app.selected];
        if let Some(old) = stroke(layer)
            && old != *next
        {
            inspector::update_settings(&mut layer["source"]["settings"], &old, next);
            if let Ok(Some(prev)) = app.validate_edit() {
                app.remember(prev);
                app.message = format!(
                    "已保护 {} 点 · 留白 {} 段 · Ctrl+Z 撤销",
                    next.protect.len(),
                    next.temporal.gaps.len()
                );
            }
        }
    }
}

fn insert_gap(gaps: &mut Vec<[f64; 2]>, a: f64, b: f64, closed: bool) {
    if b - a >= 1. {
        gaps.clear();
        gaps.push([0., 1.]);
        return;
    }
    if closed && a + 1. < 1. {
        gaps.push([a + 1., 1.]);
    }
    if closed && b > 1. {
        gaps.push([0., b - 1.]);
    }
    let middle = [a.max(0.), b.min(1.)];
    if middle[0] < middle[1] {
        gaps.push(middle);
    }
    gaps.sort_by(|a, b| a[0].total_cmp(&b[0]));
    gaps.dedup_by(|next, prev| {
        if next[0] <= prev[1] {
            prev[1] = prev[1].max(next[1]);
            true
        } else {
            false
        }
    });
}
