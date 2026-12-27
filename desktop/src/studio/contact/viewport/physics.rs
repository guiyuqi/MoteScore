//! Direct manipulation of the emitter and non-destructive particle inspection.
use super::*;
use mcfx::effect::contact::independent::{Emitter, Event, Origin, Track};

#[derive(Clone, Copy)]
enum Handle {
    Center,
    Velocity,
    Extents,
}
impl Handle {
    fn tip(self, e: &Emitter, center: V) -> V {
        match self {
            Self::Center => center,
            Self::Velocity => add(center, mul(e.velocity, 8.)),
            Self::Extents => add(center, e.half),
        }
    }
}
pub(in crate::studio::contact) struct EmitterDrag {
    slot: usize,
    start: Pos2,
    origin: V,
    original: Emitter,
    next: Emitter,
    handle: Handle,
}
impl EmitterDrag {
    fn update(&mut self, camera: Camera, rect: Rect, pos: Pos2) {
        let start = self.handle.tip(&self.original, self.origin);
        let k = camera.project(rect, start.map(|v| v as f32)).1;
        let d = camera.plane((pos - self.start) / k).map(f64::from);
        let e = &self.original;
        let round = |v: f64| (v * 100000.).round() / 100000.;
        match self.handle {
            Handle::Center => {
                self.next.center = add(e.center, d).map(|x| round(x).clamp(-10000., 10000.))
            }
            Handle::Velocity => {
                self.next.velocity =
                    add(e.velocity, mul(d, 0.125)).map(|x| round(x).clamp(-64., 64.))
            }
            Handle::Extents => self.next.half = add(e.half, d).map(|x| round(x.abs()).min(1000.)),
        }
    }
}
fn render_emitter(p: &Painter, camera: Camera, r: Rect, e: &Emitter, center: V) {
    let pos = |handle: Handle| project(camera, r, handle.tip(e, center));
    let c = pos(Handle::Center);
    let v = pos(Handle::Velocity);
    let b = pos(Handle::Extents);
    if norm(e.half) > 0. {
        let corners: [Pos2; 8] = std::array::from_fn(|bits| {
            project(
                camera,
                r,
                add(
                    center,
                    std::array::from_fn(|i| {
                        if bits & (1 << i) == 0 {
                            -e.half[i]
                        } else {
                            e.half[i]
                        }
                    }),
                ),
            )
        });
        for i in 0..8 {
            for mask in [1, 2, 4] {
                if i & mask == 0 {
                    p.line_segment(
                        [corners[i], corners[i | mask]],
                        (1.2, MINT.gamma_multiply(0.62)),
                    );
                }
            }
        }
        p.circle_filled(b, 6., MINT);
    }
    if c.distance(v) > 1. {
        p.arrow(c, v - c, (1.8, BLUE));
        p.circle_filled(v, 5.5, BLUE);
    }
    p.circle_filled(c, 6., GOLD);
    p.circle_stroke(c, 8., (1., Color32::WHITE));
}
fn render_track(
    p: &Painter,
    camera: Camera,
    r: Rect,
    track: &Track,
    tick: u32,
    selected: Option<usize>,
) {
    let at = |v| project(camera, r, v);
    let mut last = None;
    // Preserve all contact corners, including multiple impacts in a single tick.
    let mut events = track.events.iter().peekable();
    let stride = track.samples.len().div_ceil(1800).max(1);
    let mut connect = |v: V, t: u32| {
        let point = at(v);
        if let Some(from) = last {
            let stroke = if t <= tick {
                Stroke::new(2.4_f32, MINT)
            } else {
                Stroke::new(1.4_f32, BLUE.gamma_multiply(0.85))
            };
            p.line_segment([from, point], stroke);
        }
        last = Some(point);
    };
    for (i, s) in track.samples.iter().enumerate() {
        while events.peek().is_some_and(|e| e.tick <= s.tick) {
            let e = events.next().unwrap();
            if e.event == Event::Contact || e.event == Event::Edge {
                connect(e.position, e.tick);
            }
        }
        if i % stride == 0 || s.tick == tick || i + 1 == track.samples.len() {
            connect(s.position, s.tick);
        }
    }
    for (i, e) in track
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.event == Event::Contact)
    {
        let c = at(e.position);
        let live = e.tick == tick;
        p.circle_stroke(c, if live { 7. } else { 4. }, (1.8, GOLD));
        if live && selected.is_none_or(|j| j == i) {
            let end = at(add(e.position, mul(e.normal, 0.8)));
            if end.distance(c) > 1. {
                p.arrow(c, end - c, (2., BLUE));
            }
        }
    }
    if let Some(s) = track.at(tick) {
        let c = at(s.position);
        for (v, color, scale) in [(s.velocity, GOLD, 0.9), (s.force, MINT, 0.58)] {
            let end = at(add(s.position, mul(unit(v), scale)));
            if end.distance(c) > 1. {
                p.arrow(c, end - c, (2., color));
            }
        }
        p.circle_filled(c, 4., if s.visible { Color32::WHITE } else { DIM });
        p.circle_stroke(c, 8., (1.8, Color32::WHITE));
        p.text(
            c + egui::vec2(11., -9.),
            egui::Align2::LEFT_BOTTOM,
            format!("#{}", track.id),
            egui::FontId::monospace(14.),
            Color32::WHITE,
        );
    }
}
impl Studio {
    fn emitter_handle(&self) -> Option<(Emitter, V)> {
        let i = self.contact.physics.emitter;
        let c = self.effect.simulation_origin(i, self.tick)?;
        let e = serde_json::from_value(self.doc["contacts"]["simulation"]["emitters"][i].clone())
            .ok()?;
        Some((e, c))
    }
    fn inspected_track(&self) -> Option<&Track> {
        if !self.independent_open()
            || self.contact.page != independent::DEBUG
            || self.sketch.is_some()
        {
            return None;
        }
        self.contact
            .physics
            .selected(self.effect.simulation_report()?)
    }
    pub(in crate::studio) fn physics_camera(&self) -> Camera {
        let mut camera = self.camera;
        if self.contact.physics.follow
            && let Some(t) = self.inspected_track()
            && let Some(s) = t.at(self.tick).or_else(|| {
                if self.tick < t.birth {
                    t.samples.first()
                } else {
                    t.samples.last()
                }
            })
        {
            camera.target = s.position.map(|x| x as f32);
        }
        camera
    }
    pub(in crate::studio) fn physics_solo(&self) -> Option<usize> {
        if self.glyph_open()
            && self.glyph_solo()
            && self
                .contact
                .physics
                .selected_glyph(self.effect.simulation_report()?)
                .is_some()
        {
            return self.contact.physics.track;
        }
        self.contact
            .physics
            .solo
            .then(|| self.inspected_track().map(|t| t.id))
            .flatten()
    }
    fn bind_emission_point(&mut self, rect: Rect, pos: Pos2) {
        let Some((mut e, _)) = self.emitter_handle() else {
            return;
        };
        let Ok(sites) = self.effect.frame(self.tick) else {
            return;
        };
        let picked = sites
            .iter()
            .filter(|site| site.emitter == e.source && site.index & RELEASE_INDEX == 0)
            .filter_map(|site| {
                let point = (site.index & !PROTECTED_INDEX) as usize;
                let origin = self.effect.probe_position(&e.source, point, self.tick)?;
                let distance = project(self.camera, rect, origin).distance(pos);
                (distance < 11.).then_some((distance, point))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, point)) = picked else {
            self.message = if sites
                .iter()
                .any(|site| site.emitter == e.source && site.index & RELEASE_INDEX == 0)
            {
                "请按住 Shift 点选来源层首份造型上的点。".into()
            } else {
                format!(
                    "{} 此刻没有可拾取的造型点。请将时间轴移到来源层发射的时刻，再按 Shift 点选。",
                    e.source
                )
            };
            return;
        };
        e.origin = Origin::Point;
        e.point = point;
        e.center = [0.; 3];
        e.half = [0.; 3];
        self.running = false;
        self.doc["contacts"]["simulation"]["emitters"][self.contact.physics.emitter] = json!(e);
        self.finish_edit();
    }
    pub(super) fn physics_input(&mut self, ui: &Ui, r: &egui::Response) {
        let rect = r.rect;
        let (pos, start, pressed, down, shift) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.modifiers.shift,
            )
        });
        if pressed
            && !shift
            && self.contact.page == independent::EMIT
            && let Some(start) = start.filter(|p| rect.contains(*p))
            && let Some((original, origin)) = self.emitter_handle()
            && let Some(handle) = [Handle::Center, Handle::Velocity, Handle::Extents]
                .into_iter()
                .find(|&h| {
                    project(self.camera, rect, h.tip(&original, origin)).distance(start) < 10.
                })
        {
            self.contact.physics.drag = Some(EmitterDrag {
                slot: self.contact.physics.emitter,
                start,
                origin,
                next: original.clone(),
                original,
                handle,
            });
            self.running = false;
        }
        if let Some(d) = &mut self.contact.physics.drag {
            if let Some(pos) = pos {
                if pos.distance(d.start) < 1. {
                    d.next = d.original.clone();
                } else {
                    d.update(self.camera, rect, pos);
                }
            }
            if !down {
                let d = self.contact.physics.drag.take().unwrap();
                if d.next != d.original
                    && self.emitter_handle().is_some_and(|(e, _)| e == d.original)
                {
                    self.doc["contacts"]["simulation"]["emitters"][d.slot] = json!(d.next);
                    self.finish_edit();
                }
            }
            return;
        }
        self.camera.navigate(r, self.invert_x);
        if !r.clicked() || self.contact.page == independent::SURFACE {
            return;
        }
        let Some(pos) = pos else {
            return;
        };
        if shift && self.contact.page == independent::EMIT {
            self.bind_emission_point(rect, pos);
            return;
        }
        let camera = self.physics_camera();
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        let solo = self.physics_solo();
        let ed = &mut self.contact.physics;
        if self.contact.page == independent::DEBUG
            && let Some(track) = ed.selected(report)
            && let Some((i, h)) = track
                .events
                .iter()
                .enumerate()
                .filter(|(_, h)| {
                    h.event == Event::Contact
                        && project(camera, rect, h.position).distance(pos) < 8.
                })
                .min_by(|(_, a), (_, b)| {
                    project(camera, rect, a.position)
                        .distance(pos)
                        .total_cmp(&project(camera, rect, b.position).distance(pos))
                })
        {
            ed.event = Some(i);
            self.jump(h.tick);
            return;
        }
        let picked = report
            .tracks
            .iter()
            .filter(|t| solo.is_none_or(|id| id == t.id))
            .filter_map(|t| {
                let s = t.at(self.tick)?;
                if !s.visible && !ed.hidden && ed.track != Some(t.id) {
                    return None;
                }
                let d = project(camera, rect, s.position).distance(pos);
                (d < 11.).then_some((d, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, t)) = picked {
            ed.select(t, None);
            self.contact.page = independent::DEBUG;
            self.running = false;
            self.message = format!(
                "已选中粒子 #{}   ·   金色速度   ·   绿色合力   ·   蓝色法线",
                t.id
            );
        }
    }
    pub(super) fn physics_overlay(&self, p: &Painter, r: Rect, camera: Camera) {
        if self.contact.page == independent::EMIT {
            if let Some(d) = &self.contact.physics.drag {
                render_emitter(
                    p,
                    camera,
                    r,
                    &d.next,
                    add(d.origin, sub(d.next.center, d.original.center)),
                );
            } else if let Some((e, c)) = self.emitter_handle() {
                render_emitter(p, camera, r, &e, c);
            }
        }
        let Some(t) = self.inspected_track() else {
            return;
        };
        let ed = &self.contact.physics;
        if ed.hidden
            && !ed.solo
            && let Some(report) = self.effect.simulation_report()
        {
            for track in &report.tracks {
                if let Some(s) = track.at(self.tick).filter(|s| !s.visible) {
                    p.circle_stroke(project(camera, r, s.position), 3.2, (1., DIM));
                }
            }
        }
        let active = ed
            .event
            .filter(|&i| t.events.get(i).is_some_and(|h| h.tick == self.tick));
        render_track(p, camera, r, t, self.tick, active);
    }
}
