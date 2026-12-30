//! Global appearance clock of the selected stroke. Editing never moves its
//! geometry, write interval, shared motion keys or release marker.
use super::*;
use egui::{Align2, FontId, Shape, pos2, vec2};

fn channels(k: Look) -> [f64; 3] {
    [k.size, k.gain, k.fade]
}

// Use the entire stroke for the vertical scale so scrolling doesn't make a
// subtle change look stronger. One quarter unit is the minimum visible range.
fn scale(r: &Refine, i: usize) -> (f64, f64) {
    let value = channels(r.at(0))[i];
    let (lo, hi) = r.keys.iter().fold((value, value), |(lo, hi), k| {
        let v = channels(k.look)[i];
        (lo.min(v), hi.max(v))
    });
    let span = (hi - lo).max(0.25);
    let start = ((hi + lo - span) * 0.5).clamp(0., ([4., 4., 1.][i] - span).max(0.));
    (start, span)
}

// Always include key times, even if a one-tick accent lies between two pixels.
fn plot(r: &Refine, first: u32, last: u32, columns: u32) -> Vec<(u32, [f64; 3])> {
    let n = (last - first).min(columns).max(1);
    let mut ticks: Vec<_> = (0..=n)
        .map(|k| first + (u64::from(last - first) * u64::from(k) / u64::from(n)) as u32)
        .chain(
            r.keys
                .iter()
                .map(|k| k.tick)
                .filter(|t| (first..=last).contains(t)),
        )
        .collect();
    ticks.sort_unstable();
    ticks.dedup();
    ticks.into_iter().map(|t| (t, channels(r.at(t)))).collect()
}

pub(super) struct Move {
    revision: Vec<u8>,
    index: usize,
    old: u32,
    destination: u32,
    rect: Rect,
    grab: f32,
}
impl Desk {
    pub(in crate::studio::pen) fn tracks(
        &mut self,
        app: &mut Studio,
        ui: &Ui,
        response: &Response,
        bar: Rect,
        duration: u32,
    ) {
        if self.tab == Tab::Colors {
            self.colors.lane(app, ui, response, bar, duration);
            return;
        }
        let rect = response.rect;
        let p = ui.painter_at(rect);
        let font = FontId::proportional(12.);
        let Ok(mut r) = Refine::read(&app.doc["emitters"][app.selected]) else {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "选择一条笔触后，双击这里添加外观帧",
                font,
                DIM,
            );
            return;
        };
        let view = app.tools.view;
        let x = |tick| view.x(tick, bar.left(), bar.width());
        let t = |px| view.time(px, bar.left(), bar.width()).min(duration - 1);
        let y = bar.top() + 29.;
        let (down, start, release, escape, delete, mouse) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Delete),
                i.pointer.interact_pos(),
            )
        });
        let nearest = |v: Pos2| {
            r.keys
                .iter()
                .enumerate()
                .filter(|(_, k)| view.contains(k.tick))
                .map(|(j, k)| (j, k.tick, v.distance(pos2(x(k.tick), y))))
                .filter(|(_, _, d)| *d < 10.)
                .min_by(|a, b| a.2.total_cmp(&b.2))
        };
        if escape
            || self.timing.as_ref().is_some_and(|m| {
                m.index != app.selected
                    || rect != m.rect
                    || m.revision != app.snapshot
                    || !down && !release
            })
        {
            self.timing = None;
        } else if let Some(v) = mouse.filter(|v| response.contains_pointer() && bar.contains(*v)) {
            let close = nearest(v);
            if response.secondary_clicked() || delete && !ui.ctx().wants_keyboard_input() {
                let selected = close.map(|x| x.0).or_else(|| {
                    if delete {
                        r.keys.iter().position(|k| k.tick == app.tick)
                    } else {
                        None
                    }
                });
                if let Some(i) = selected {
                    r.keys.remove(i);
                    self.timing = None;
                    store(app, &r);
                }
            } else if response.double_clicked() {
                let at = close.map_or_else(|| t(v.x), |k| k.1);
                self.timing = None;
                app.jump(at);
                self.tab = Tab::Keys;
                if r.keys.iter().all(|k| k.tick != at) {
                    r.put_key(LookKey {
                        tick: at,
                        look: r.at(at),
                        smooth: true,
                    });
                    store(app, &r);
                }
            } else if start && self.gesture.is_none() {
                app.running = false;
                if let Some((_, tick, _)) = close {
                    app.jump(tick);
                    self.tab = Tab::Keys;
                    self.timing = Some(Move {
                        index: app.selected,
                        revision: app.snapshot.clone(),
                        old: tick,
                        destination: tick,
                        rect,
                        grab: v.x - x(tick),
                    });
                } else {
                    app.jump(t(v.x));
                }
            } else if down && self.timing.is_none() && self.gesture.is_none() && response.dragged()
            {
                app.jump(t(v.x));
            }
        }
        if let Some(m) = &mut self.timing
            && let Some(pos) = mouse
        {
            m.destination = t(pos.x - m.grab);
            app.jump(m.destination);
        }
        if release
            && let Some(m) = self.timing.take()
            && m.old != m.destination
        {
            if r.keys.iter().any(|k| k.tick == m.destination) {
                app.message = "该刻已有外观帧，两个帧都已保留".into();
                app.jump(m.old);
            } else if let Some(i) = r.keys.iter().position(|k| k.tick == m.old) {
                let mut key = r.keys.remove(i);
                key.tick = m.destination;
                r.put_key(key);
                store(app, &r);
            }
        }
        // r is a local snapshot. Preview a valid drag without writing to the
        // project or changing the source used by Esc and the undo stack.
        if let Some(m) = &self.timing
            && r.keys.iter().all(|k| k.tick != m.destination)
            && let Some(key) = r.keys.iter_mut().find(|k| k.tick == m.old)
        {
            key.tick = m.destination;
            r.keys.sort_by_key(|k| k.tick);
        }
        let draw = ui.painter_at(bar);
        let n = (bar.width() / 73.).clamp(1., 24.) as u32;
        for k in 0..=n {
            let tick = view.first + (view.len() - 1) * k / n;
            draw.vline(x(tick), bar.y_range(), (1., Color32::from_white_alpha(17)));
            draw.text(
                pos2(x(tick) + 3., bar.top() + 3.),
                Align2::LEFT_TOP,
                tick.to_string(),
                font.clone(),
                DIM,
            );
        }
        let title = |label: &str, y: f32, c| {
            p.text(
                pos2(rect.left() + 9., y),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                c,
            );
        };
        title("外观帧", y, GOLD);
        draw.hline(bar.x_range(), y, (2., Color32::from_white_alpha(50)));
        let a = bar.top() + 43.;
        let size = (bar.bottom() - a - 5.).max(42.) / 3.;
        let values = channels(r.at(app.tick));
        let points = plot(&r, view.first, view.end, (bar.width() * 0.6) as u32);
        if let Some(v) = response
            .hover_pos()
            .filter(|v| bar.contains(*v) && v.y >= a && !down)
        {
            let at = t(v.x);
            let k = r.at(at);
            response.clone().on_hover_text(format!(
                "第 {at} 刻　尺寸 ×{:.2}　亮度 ×{:.2}　淡出 {:.1}%\n各轨按整笔关键帧的范围显示，左侧为播放头处的插值",
                k.size, k.gain, k.fade * 100.
            ));
        }
        for (i, (name, color)) in [
            ("颗粒尺寸", MINT),
            ("亮度", GOLD),
            ("淡出", Color32::LIGHT_BLUE),
        ]
        .into_iter()
        .enumerate()
        {
            let base = a + size * (i + 1) as f32;
            title(name, base - size * 0.5, color);
            let label = if i == 2 {
                format!("{:.0}%", values[i] * 100.)
            } else {
                format!("×{:.2}", values[i])
            };
            p.text(
                pos2(bar.left() - 8., base - size * 0.5),
                Align2::RIGHT_CENTER,
                label,
                font.clone(),
                color,
            );
            draw.hline(bar.x_range(), base, (1., Color32::from_white_alpha(22)));
            let (lo, span) = scale(&r, i);
            let py = |value: f64| base - 3. - (size - 6.) * ((value - lo) / span) as f32;
            let curve = points
                .iter()
                .map(|(tick, v)| pos2(x(*tick), py(v[i])))
                .collect();
            draw.add(Shape::line(curve, (1.7, color)));
            for key in r.keys.iter().filter(|k| view.contains(k.tick)) {
                draw.circle_filled(pos2(x(key.tick), py(channels(key.look)[i])), 2.6, color);
            }
        }
        for k in &r.keys {
            let t = self
                .timing
                .as_ref()
                .filter(|m| m.old == k.tick)
                .map_or(k.tick, |m| m.destination);
            let v = pos2(x(t), y);
            let c = if t == app.tick { Color32::WHITE } else { GOLD };
            let d = if t == app.tick { 7. } else { 5.5 };
            draw.add(Shape::convex_polygon(
                vec![
                    v - vec2(d, 0.),
                    v - vec2(0., d),
                    v + vec2(d, 0.),
                    v + vec2(0., d),
                ],
                c,
                (1., INK),
            ));
        }
        if r.keys.is_empty() {
            draw.text(
                pos2(bar.left() + 9., y),
                Align2::LEFT_CENTER,
                "双击添加外观帧",
                font,
                MINT,
            );
        }
        if view.contains(app.tick) {
            draw.vline(x(app.tick), bar.y_range(), (1.3, Color32::WHITE));
        }
    }
}

#[test]
fn frost79_overview_preserves_one_tick_changes_and_stable_vertical_scale() {
    let mut look = Refine::default();
    for (tick, value) in [(46, 1.), (47, 1.12), (48, 1.)] {
        look.put_key(LookKey {
            tick,
            look: Look {
                size: value,
                ..Look::default()
            },
            smooth: false,
        });
    }
    let points = plot(&look, 0, 319, 10);
    assert!(points.iter().any(|(t, v)| *t == 47 && v[0] == 1.12));
    assert!(points.windows(2).all(|w| w[0].0 < w[1].0));
    assert_eq!(plot(&look, 47, 47, 0), [(47, [1.12, 1., 0.])]);
    assert_eq!(scale(&look, 0).1, 0.25);
    assert_eq!(scale(&look, 2), (0., 0.25));
    look.keys[0].look.gain = 0.;
    look.keys[2].look.gain = 4.;
    assert_eq!(scale(&look, 1), (0., 4.));
}
