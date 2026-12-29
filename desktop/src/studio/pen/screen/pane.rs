//! Reference cameras are part of the authored effect, separate from the main
//! orbit camera. Reproject the same material curve for overlay and selection.
use super::*;
use egui::{Align2, FontId, Key, Painter, StrokeKind, Vec2, vec2};
use mcfx::effect::cadence::screen::survival;

const OCEAN: Color32 = Color32::from_rgb(11, 19, 30);
const STEEL: Color32 = Color32::from_rgb(45, 66, 85);

pub(super) struct Drag {
    start: Pos2,
    tick: u32,
    rect: Rect,
    orbit: bool,
}

fn fit(r: Rect) -> Rect {
    let scale = (r.width() / 1280.).min(r.height() / 720.).max(0.);
    Rect::from_center_size(r.center(), vec2(1280., 720.) * scale)
}

fn panes(rect: Rect, compare: bool) -> (Option<Rect>, Rect) {
    if !compare {
        return (None, fit(rect));
    }
    let mut first = rect;
    let mut second = rect;
    if rect.width() > rect.height() * 16. / 9. {
        first.max.x = rect.center().x - 6.;
        second.min.x = rect.center().x + 6.;
    } else {
        first.max.y = rect.center().y - 14.;
        second.min.y = rect.center().y + 14.;
    }
    (Some(fit(first)), fit(second))
}

// Clip in reference pixel space. Picking both endpoints alone loses narrow
// intersections, especially on a foreshortened stroke with coarse rig samples.
fn clip(r: Rect, a: Pos2, b: Pos2) -> Option<[f32; 2]> {
    let d = b - a;
    let (mut left, mut right) = (0f32, 1f32);
    for (start, delta, lo, hi) in [(a.x, d.x, r.min.x, r.max.x), (a.y, d.y, r.min.y, r.max.y)] {
        if delta.abs() < 1e-6 {
            if start < lo || start > hi {
                return None;
            }
        } else {
            let u = (lo - start) / delta;
            let v = (hi - start) / delta;
            left = left.max(u.min(v));
            right = right.min(u.max(v));
        }
    }
    (left < right).then_some([left, right])
}

struct Path(Vec<Option<Pos2>>);

impl Path {
    fn segments(&self, region: Rect) -> impl Iterator<Item = ([f64; 2], [Pos2; 2])> + '_ {
        let n = self.0.len().saturating_sub(1) as f64;
        self.0
            .windows(2)
            .enumerate()
            .filter_map(move |(i, points)| {
                let (a, b) = (points[0]?, points[1]?);
                let cut = clip(region, a, b)?;
                Some((
                    cut.map(|t| (i as f64 + f64::from(t)) / n),
                    cut.map(|t| a.lerp(b, t)),
                ))
            })
    }

    fn arcs(&self, region: Rect) -> Vec<[f64; 2]> {
        let mut selected = Vec::<[f64; 2]>::new();
        for (arc, _) in self.segments(region) {
            if let Some(last) = selected.last_mut()
                && (last[1] - arc[0]).abs() < 1e-8
            {
                last[1] = arc[1];
            } else {
                selected.push(arc);
            }
        }
        selected
    }

    fn line(&self, p: &Painter, range: [f64; 2], width: f32, color: Color32) {
        for ([lo, hi], [a, b]) in self.segments(p.clip_rect()) {
            if hi <= range[0] || lo >= range[1] {
                continue;
            }
            let span = range.map(|x| a.lerp(b, ((x - lo) / (hi - lo)).clamp(0., 1.) as f32));
            p.line_segment(span, (width, color));
        }
    }
}

// The current birth and at most one pass through the previous ticks.
// A non-looping work has no incoming afterglow on its first tick.
fn history(
    tick: u32,
    duration: u32,
    looping: bool,
    forecast: u32,
) -> impl Iterator<Item = (u32, u32)> {
    let last = if looping { duration - 1 } else { tick };
    (0..=forecast.min(last)).map(move |age| (age, (tick + duration - age) % duration))
}

#[derive(Clone, Copy)]
struct View<'a> {
    lens: &'a Lens,
    tick: u32,
    duration: u32,
    id: &'a str,
    forecast: u32,
    looping: bool,
    config: &'a Settings,
    heat: bool,
}
impl View<'_> {
    fn position(self, rect: Rect, point: Point) -> Option<(Pos2, f64)> {
        let [x, y, depth] = self.lens.project(point, self.tick, self.duration)?;
        let offset = vec2((x - 639.5) as f32, (y - 359.5) as f32);
        let k = rect.width() / 1280.;
        let focal = 360. / (self.lens.fov.to_radians() * 0.5).tan();
        Some((rect.center() + k * offset, focal / depth))
    }

    fn path(self, app: &Studio, stroke: &Stroke, rect: Rect) -> Result<Path> {
        let map = app
            .effect
            .layer_map(self.id, self.tick)
            .context("无法定位补笔图层")?;
        let n = (stroke.points.len() * 8).clamp(256, 1024) + 1;
        let points = app
            .effect
            .stroke_line(self.id, self.tick, n)
            .unwrap_or_else(|| stroke.centerline_at(self.tick, n));
        Ok(Path(
            points
                .into_iter()
                .map(|v| self.position(rect, map.point(v)).map(|(p, _)| p))
                .collect(),
        ))
    }

    fn particles(self, p: &Painter, rect: Rect, fx: &Effect) -> Result<(usize, bool)> {
        // Bound the geometry uploaded to egui even if several dense layers
        // overlap. Always keep the current emission ahead of older afterglow.
        const LIMIT: usize = 32768;
        let mut points = Vec::new();
        let mut now = 0;
        let mut limited = false;
        let zoom = rect.width() / 1280.;
        'history: for (age, t) in history(self.tick, self.duration, self.looping, self.forecast) {
            for site in fx.frame(t)? {
                let dust = site.dust.kind.dust();
                if age > 0 && !dust {
                    continue;
                }
                let mut position = site.position;
                position[1] += 0.003 * age as f64;
                let Some((loc, k)) = self.position(rect, position) else {
                    continue;
                };
                let life = if age == 0 {
                    1.
                } else {
                    survival(fx, site.dust.scale, age)
                };
                let grain = site.dust.scale * 0.05 * k;
                if life <= 0. || (dust && grain < self.config.min_px) {
                    continue;
                }
                if self.heat && dust && site.emitter == self.id {
                    let cover = (grain.max(self.config.radius_px) + self.config.spacing_px * 0.25)
                        * life.sqrt();
                    let radius = cover as f32 * zoom;
                    if rect.expand(radius).contains(loc) {
                        p.circle_stroke(loc, radius, (1., MINT.gamma_multiply(0.4 * life as f32)));
                    }
                }
                if !rect.contains(loc) {
                    continue;
                }
                if points.len() == LIMIT {
                    limited = true;
                    break 'history;
                }
                now += usize::from(age == 0);
                let alpha = life / (1. + f64::from(age)).sqrt();
                let rgb = site.dust.color.map(|v| (255. * v.clamp(0., 1.)) as u8);
                let radius = (zoom * grain as f32).clamp(1.2, 32.);
                let color =
                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (255. * alpha) as u8);
                points.push((loc, radius, color));
            }
        }
        let mut mesh = egui::Mesh::default();
        for (loc, radius, color) in points.into_iter().rev() {
            mesh.add_colored_rect(Rect::from_center_size(loc, Vec2::splat(radius * 2.)), color);
        }
        if !mesh.is_empty() {
            p.add(egui::Shape::mesh(mesh));
        }
        Ok((now, limited))
    }

    fn scene(self, ui: &Ui, rect: Rect, fx: &Effect, label: &str) -> Result<()> {
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0., OCEAN);
        let (n, limited) = self.particles(&p, rect, fx)?;
        p.rect_stroke(rect, 0., (1., STEEL), StrokeKind::Inside);
        let status = if limited { " · 已限预览" } else { "" };
        ui.painter_at(rect.expand2(vec2(0., 22.))).text(
            rect.left_top() - vec2(0., 4.),
            Align2::LEFT_BOTTOM,
            format!("{label}  ·  本刻可见 {n} 点{status}"),
            FontId::proportional(13.),
            if limited { GOLD } else { MINT },
        );
        Ok(())
    }
}

fn orbit(lens: &mut Lens, delta: Vec2, invert: bool) {
    let [x, y, z]: Point = std::array::from_fn(|i| lens.eye[i] - lens.target[i]);
    let dist = x.hypot(z).hypot(y);
    if dist < 0.0001 {
        return;
    }
    let yaw = x.atan2(z) + f64::from(delta.x) * if invert { -0.009 } else { 0.009 };
    let pitch = ((y / dist).clamp(-1., 1.).asin() + f64::from(delta.y) * 0.009).clamp(-1.56, 1.56);
    let dir = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    lens.eye = std::array::from_fn(|i| lens.target[i] + dist * dir[i]);
}

impl Desk {
    fn overlay(
        &self,
        view: View<'_>,
        fx: &Effect,
        p: &Painter,
        path: &Path,
        stroke: &Stroke,
        measured: bool,
    ) {
        if !self.heat {
            return;
        }
        path.line(p, [0., 1.], 1., MINT.gamma_multiply(0.48));
        if !self.remove {
            for (i, r) in self.draft.rules.iter().enumerate() {
                if r.start > view.tick || (r.end > 0 && r.end <= view.tick) {
                    continue;
                }
                let shade = match r.action {
                    Action::Protect => GOLD,
                    Action::Auto => MINT,
                    Action::Thin => DIM,
                    Action::Density => Color32::LIGHT_BLUE,
                    Action::Retime => cadence::GHOST,
                    Action::Essential => Color32::from_rgb(164, 243, 119),
                    Action::Blank => Color32::from_rgb(91, 156, 255),
                };
                path.line(p, r.arc, if i == self.selected { 4. } else { 2. }, shade);
            }
        }
        for &gap in &stroke.temporal.gaps {
            path.line(p, gap, 2., STEEL);
        }
        // The compiler supplies the worst visible arc for one camera. Never
        // show a stale measurement over a different lens or an unbaked edit.
        if let Some(f) = stats(fx, view.id).and_then(|s| s.frames.get(view.tick as usize))
            && f.active
            && f.longest_px > 0.
            && f.camera == self.camera
            && measured
        {
            path.line(p, f.arc, 2., cadence::SPEED);
        }
    }

    fn gesture(&mut self, app: &mut Studio, ui: &Ui, r: &Response, rect: Rect, path: &Path) {
        let (pos, press, alt, down, alt_down, cancel) = ui.input(|i| {
            let mouse = &i.pointer;
            (
                mouse.interact_pos(),
                mouse.primary_pressed(),
                mouse.secondary_pressed(),
                mouse.primary_down(),
                mouse.secondary_down(),
                i.key_pressed(Key::Escape)
                    || !i.focused
                    || self.drag.as_ref().is_some_and(|d| {
                        if d.orbit {
                            !mouse.secondary_down() && !mouse.secondary_released()
                        } else {
                            !mouse.primary_down() && !mouse.primary_released()
                        }
                    }),
            )
        });
        if cancel
            || self
                .drag
                .as_ref()
                .is_some_and(|d| d.rect != rect || d.tick != app.tick)
        {
            self.drag = None;
            return;
        }
        let Some(pos) = pos else {
            if !down && !alt_down {
                self.drag = None;
            }
            return;
        };
        let lens_edit = self.tab == Tab::Cameras;
        if r.hovered() && rect.contains(pos) && !self.remove {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if self.drag.is_none() {
                if press || (lens_edit && alt) {
                    app.running = false;
                    self.drag = Some(Drag {
                        start: pos,
                        rect,
                        tick: app.tick,
                        orbit: !press,
                    });
                } else if lens_edit {
                    let dy = ui.input(|i| i.raw_scroll_delta.y);
                    if dy != 0. {
                        self.invalidate();
                        let c = &mut self.draft.cameras[self.camera];
                        c.fov = (c.fov - f64::from(dy) * 0.1).clamp(20., 120.);
                    }
                }
            }
        }
        let Some(d) = self.drag.take() else {
            return;
        };
        let p = ui.painter_at(rect);
        if d.orbit {
            if alt_down {
                p.line_segment([d.start, pos], (1., GOLD));
                self.drag = Some(d);
            } else if d.start.distance(pos) > 1. {
                self.invalidate();
                orbit(
                    &mut self.draft.cameras[self.camera],
                    pos - d.start,
                    app.invert_x,
                );
            }
            return;
        }
        let area = if pos.distance(d.start) < 4. {
            Rect::from_center_size(d.start, Vec2::splat(14.))
        } else {
            Rect::from_two_pos(d.start, pos).expand(0.5)
        }
        .intersect(rect);
        let arcs = path.arcs(area);
        if down {
            p.rect_filled(area, 0., MINT.gamma_multiply(0.14));
            p.rect_stroke(area, 0., (1., MINT), StrokeKind::Inside);
            for &arc in &arcs {
                path.line(&p, arc, 3., Color32::WHITE);
            }
            self.drag = Some(d);
        } else {
            self.add_rules(arcs, d.tick);
        }
    }

    pub(super) fn view(
        &mut self,
        app: &mut Studio,
        ui: &Ui,
        r: &Response,
        stroke: &Stroke,
    ) -> Result<()> {
        let frame = r.rect.shrink2(vec2(6., 27.));
        if frame.width() < 60. || frame.height() < 48. {
            return Ok(());
        }
        let compare = self.compare && self.trial.is_some();
        let wipe = compare && self.wipe;
        let (left, main) = panes(frame, compare && !wipe);
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new(("assembly", "补笔画面")), main));
        let row = &app.doc["emitters"][self.layer];
        let rhythm = cadence::read(row);
        let mut lens = self.draft.cameras[self.camera].clone();
        let orbiting = self.drag.as_ref().is_some_and(|drag| drag.orbit);
        if let Some(d) = self.drag.as_ref().filter(|d| d.orbit)
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
            && d.start.distance(pos) > 1.
        {
            orbit(&mut lens, pos - d.start, app.invert_x);
        }
        let view = View {
            lens: &lens,
            id: row["id"].as_str().unwrap(),
            tick: app.tick,
            duration: app.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32,
            forecast: rhythm.forecast,
            looping: app.doc["timeline"]["loop"].as_bool().unwrap_or(false),
            config: &self.draft,
            heat: self.heat,
        };
        if let Some(rect) = left {
            View {
                heat: false,
                ..view
            }
            .scene(ui, rect, &app.effect, "原稿")?;
        }
        let (effect, label) = if let Some(t) = &self.trial {
            (&t.effect, "试算")
        } else {
            (&app.effect, "原稿")
        };
        if wipe {
            // Hold the same framing at full resolution and only move the clip.
            self.drag = None;
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if (r.clicked() || r.dragged_by(egui::PointerButton::Primary))
                && let Some(pos) = r.interact_pointer_pos()
            {
                app.running = false;
                self.divide = ((pos.x - main.left()) / main.width()).clamp(0., 1.);
            }
            let cut = main.left() + self.divide * main.width();
            let paint = ui.painter_at(main);
            paint.rect_filled(main, 0., OCEAN);
            let mut limited = false;
            for (clip, fx, heat) in [
                (
                    Rect::from_min_max(main.left_top(), Pos2::new(cut, main.bottom())),
                    &app.effect,
                    false,
                ),
                (
                    Rect::from_min_max(Pos2::new(cut, main.top()), main.right_bottom()),
                    effect,
                    self.heat,
                ),
            ] {
                let p = paint.with_clip_rect(clip);
                let (_, truncated) = View { heat, ..view }.particles(&p, main, fx)?;
                limited |= truncated;
                if heat {
                    let path = view.path(app, stroke, main)?;
                    self.overlay(view, fx, &p, &path, stroke, true);
                }
            }
            paint.vline(cut, main.y_range(), (1.5, Color32::WHITE));
            paint.circle_filled(Pos2::new(cut, main.center().y), 4., Color32::WHITE);
            let p = ui.painter_at(r.rect);
            p.text(
                main.left_top() - vec2(0., 4.),
                Align2::LEFT_BOTTOM,
                "原稿",
                FontId::proportional(13.),
                DIM,
            );
            p.text(
                main.right_top() - vec2(0., 4.),
                Align2::RIGHT_BOTTOM,
                "试算",
                FontId::proportional(13.),
                MINT,
            );
            p.text(
                main.left_bottom() + vec2(0., 5.),
                Align2::LEFT_TOP,
                format!(
                    "{} · 第 {} 刻 · 左拖划屏{}",
                    view.lens.name,
                    view.tick,
                    if limited { " · 已限预览" } else { "" }
                ),
                FontId::proportional(12.),
                if limited { GOLD } else { DIM },
            );
            return Ok(());
        }
        view.scene(ui, main, effect, label)?;
        let path = view.path(app, stroke, main)?;
        let measured = !self.remove
            && (self.trial.is_some()
                || (!self.alternate && rhythm.screen.as_deref() == Some(&self.draft)));
        let p = ui.painter_at(main);
        self.overlay(view, effect, &p, &path, stroke, measured && !orbiting);
        let tip = if self.tab == Tab::Cameras {
            "右拖转动起始机位 · 滚轮调视角"
        } else if self.in_guard() && self.heat {
            "橙红标记最长断线 · 绿色关键 · 蓝色留白"
        } else if self.heat {
            "左拖框选 · 橙红标记最长缺口"
        } else {
            "左拖框选 · Esc 取消"
        };
        ui.painter_at(r.rect).text(
            main.left_bottom() + vec2(0., 5.),
            Align2::LEFT_TOP,
            format!("{}  ·  第 {} 刻  ·  {tip}", view.lens.name, view.tick),
            FontId::proportional(12.),
            DIM,
        );
        self.gesture(app, ui, r, main, &path);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;
    #[test]
    fn screen74_forecast_includes_the_last_age_and_wraps_once() {
        assert_eq!(
            history(3, 4, false, 2).collect::<Vec<_>>(),
            [(0, 3), (1, 2), (2, 1)]
        );
        assert_eq!(history(0, 4, false, 12).collect::<Vec<_>>(), [(0, 0)]);
        assert_eq!(
            history(0, 4, true, 12).collect::<Vec<_>>(),
            [(0, 0), (1, 3), (2, 2), (3, 1)]
        );
        assert_eq!(history(0, 1, true, 12).collect::<Vec<_>>(), [(0, 0)]);
    }
    #[test]
    fn screen74_clip_separates_crossings_and_skips_behind_camera() {
        let path = Path(vec![
            Some(pos2(-2., 1.)),
            Some(pos2(2., 1.)),
            Some(pos2(-2., 1.)),
            None,
            Some(pos2(0., 1.)),
        ]);
        let r = Rect::from_min_max(pos2(-1., 0.), pos2(1., 2.));
        assert_eq!(path.arcs(r), vec![[0.0625, 0.1875], [0.3125, 0.4375]]);
        assert!(path.arcs(r.translate(vec2(0., 10.))).is_empty());
        assert_eq!(path.arcs(r.expand(4.)), vec![[0., 0.5]]);
    }
    #[test]
    fn screen74_fit_and_mirrored_orbit() {
        for [w, h] in [[510., 530.], [1480., 320.]] {
            let (a, b) = panes(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), true);
            assert!((a.unwrap().size() - b.size()).length() < 0.001);
            assert!(!a.unwrap().intersects(b));
            assert!((b.aspect_ratio() - 16. / 9.).abs() < 0.001);
        }
        let mut a = Lens {
            target: [0.; 3],
            eye: [0., 0., 10.],
            ..Default::default()
        };
        let mut b = a.clone();
        orbit(&mut a, vec2(56., 10.), false);
        orbit(&mut b, vec2(56., 10.), true);
        assert!(a.eye[0] > 0.);
        assert_eq!(a.eye[0], -b.eye[0]);
        assert_eq!(a.eye[1..], b.eye[1..]);
    }
}
