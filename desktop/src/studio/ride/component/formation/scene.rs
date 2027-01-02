//! World-space editing at the selected key. Local control points are converted
//! through the key's yaw. Off-key previews show only the evaluated motion.
use super::*;
use egui::StrokeKind;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Center,
    Spacing,
    Point(usize),
    Select,
}
#[derive(Clone, Copy)]
struct Handle {
    at: Point,
    screen: Pos2,
    kind: Kind,
}
pub(super) struct Drag {
    grab: Grab,
    current: Pos2,
    kind: Kind,
    add: bool,
}
fn to_world(k: &Key, origin: Point, p: Point) -> Point {
    plus(origin, plus(k.offset, rotate(p, k.yaw)))
}
fn root(app: &Studio, t: u32) -> Point {
    app.effect
        .path()
        .get(t as usize)
        .copied()
        .unwrap_or_default()
}
fn handles(k: &Key, origin: Point, cam: Camera, r: Rect) -> Vec<Handle> {
    let center = if matches!(&*k.form, "guide" | "custom") {
        to_world(k, origin, center(&k.points))
    } else {
        plus(origin, k.offset)
    };
    let p = project(cam, r, center).0;
    let mut out = Vec::new();
    if matches!(&*k.form, "guide" | "custom") {
        for (j, point) in k.points.iter().enumerate() {
            let at = to_world(k, origin, *point);
            out.push(Handle {
                at,
                screen: project(cam, r, at).0,
                kind: Kind::Point(j),
            });
        }
    }
    // If the middle slot shares the group pivot, keep both handles accessible.
    let delta = if out.iter().any(|a| a.screen.distance(p) < 18.) {
        vec2(0., -24.)
    } else {
        vec2(0., 0.)
    };
    out.push(Handle {
        at: center,
        screen: p + delta,
        kind: Kind::Center,
    });
    if matches!(&*k.form, "line" | "ring" | "vee") {
        let at = to_world(k, origin, [k.spacing, 0., 0.]);
        out.push(Handle {
            at,
            screen: project(cam, r, at).0 + vec2(18., 12.),
            kind: Kind::Spacing,
        });
    }
    out
}
impl Drag {
    fn apply(&self, k: &mut Key) {
        match self.kind {
            Kind::Center => k.offset = plus(k.offset, self.grab.delta),
            Kind::Point(j) => k.points[j] = plus(k.points[j], rotate(self.grab.delta, -k.yaw)),
            Kind::Spacing => {
                let stretch = rotate(self.grab.delta, -k.yaw)[0];
                k.spacing = (k.spacing + stretch).clamp(0.01, 64.)
            }
            Kind::Select => {}
        }
    }
}
impl Desk {
    fn pick(&mut self, c: &Definition, g: &Drag) {
        let Some(frame) = self.frame(g.grab.tick) else {
            return;
        };
        let allowed = enabled(c);
        let candidates = names(c)
            .zip(frame)
            .filter_map(|(id, p)| {
                if !allowed.contains(id) || (self.solo && !self.selected.contains(id)) {
                    return None;
                }
                let q = plus(g.grab.origin, *p);
                Some((id, project(g.grab.camera, g.grab.rect, q).0))
            })
            .collect::<Vec<_>>();
        let rect = Rect::from_two_pos(g.current, g.grab.start);
        let click = rect.size().length() < 5.;
        let mut picks = Vec::new();
        if click {
            if let Some((id, _)) = candidates
                .iter()
                .map(|(id, p)| (*id, p.distance(g.current)))
                .filter(|(_, dx)| *dx < 13.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                picks.push(id)
            }
        } else {
            picks.extend(
                candidates
                    .iter()
                    .filter(|(_, p)| rect.contains(*p))
                    .map(|(id, _)| *id),
            );
        }
        if !g.add {
            self.selected.clear()
        }
        for id in picks {
            if !(click && g.add && self.selected.remove(id)) {
                self.selected.insert(id.into());
            }
        }
        if self.selected.is_empty() {
            self.solo = false
        }
    }
    fn active_key<'a>(&self, c: &'a Definition, t: u32) -> Option<&'a Key> {
        if self.group {
            return None;
        }
        let a = self.current(c)?;
        if protected(c, a) {
            return None;
        }
        let k = a.keys.get(self.key)?;
        (a.start + k.tick == t).then_some(k)
    }
}
impl Studio {
    pub(in crate::studio::ride::component) fn swarm_input(&mut self, ui: &Ui, r: &egui::Response) {
        let cam = self.physics_camera();
        let origin = root(self, self.tick);
        let (press, down, release, pos, mods, cancel) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.modifiers,
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let e = &mut self.ride.component;
        let d = &mut e.formation;
        if cancel
            || d.drag.as_ref().is_some_and(|g| {
                g.grab.tick != self.tick
                    || g.grab.source != self.snapshot
                    || g.grab.rect != r.rect
                    || (!down && !release)
            })
        {
            d.drag = None;
            return;
        }
        if d.drag.is_none() && (!press || !r.contains_pointer() || mods.alt) {
            self.camera.navigate(r, self.invert_x);
            return;
        }
        let Ok(defs) = fx::definitions(&self.doc) else {
            return;
        };
        let Some(c) = defs.get(e.row) else { return };
        if press && let Some(start) = pos {
            let (kind, pivot) = if d.group {
                (Kind::Select, origin)
            } else {
                let Some(key) = d.active_key(c, self.tick) else {
                    return;
                };
                let Some(h) = handles(key, origin, cam, r.rect)
                    .into_iter()
                    .filter(|h| h.screen.distance(start) < 13.)
                    .min_by(|a, b| {
                        a.screen
                            .distance(start)
                            .total_cmp(&b.screen.distance(start))
                    })
                else {
                    return;
                };
                if let Kind::Point(index) = h.kind {
                    d.point = index
                }
                (h.kind, h.at)
            };
            self.running = false;
            d.drag = Some(Drag {
                grab: Grab {
                    tick: self.tick,
                    source: self.snapshot.clone(),
                    index: d.key,
                    rect: r.rect,
                    camera: cam,
                    start,
                    origin: pivot,
                    delta: [0.; 3],
                    vertical: mods.ctrl && kind != Kind::Spacing,
                },
                kind,
                current: start,
                add: mods.shift,
            });
        }
        if let Some(g) = &mut d.drag
            && let Some(p) = pos
        {
            g.current = p;
            g.grab.update(p, mods.shift);
        }
        if release && let Some(g) = d.drag.take() {
            if g.kind == Kind::Select {
                d.pick(c, &g)
            } else if g.current.distance(g.grab.start) > 1.5
                && let Some(mut score) = c.formation.clone()
                && let Some(a) = score.clips.iter_mut().find(|a| a.id == d.clip)
                && let Some(k) = a.keys.get_mut(g.grab.index)
                && a.start + k.tick == self.tick
            {
                g.apply(k);
                self.commit_swarm(c, score);
            }
        }
    }
    pub(in crate::studio::ride::component) fn swarm_overlay(
        &self,
        ui: &Ui,
        r: Rect,
        cam: Camera,
        c: &Definition,
    ) {
        let d = &self.ride.component.formation;
        if d.snapshot != self.snapshot {
            return;
        }
        let Some(frame) = d.frame(self.tick) else {
            return;
        };
        let painter = ui.painter_at(r);
        let screen = |p| project(cam, r, p).0;
        let origin = root(self, self.tick);
        let visible = enabled(c);
        if d.paths {
            let ticks = self.tick.saturating_sub(10)..=self.tick.saturating_add(10);
            let pieces = ticks
                .filter_map(|t| d.frame(t).map(|frame| (t, root(self, t), frame)))
                .collect::<Vec<_>>();
            for (i, _) in names(c)
                .enumerate()
                .filter(|(_, id)| d.selected.contains(*id))
            {
                if i > 0 && !c.instances[i - 1].enabled {
                    continue;
                }
                for q in pieces.windows(2) {
                    let line = [
                        screen(plus(q[0].1, q[0].2[i])),
                        screen(plus(q[1].1, q[1].2[i])),
                    ];
                    let tint = if q[0].0 < self.tick { MINT } else { BLUE };
                    painter.line_segment(line, (1.1, tint.gamma_multiply(0.63)));
                }
            }
        }
        let selection = d
            .drag
            .as_ref()
            .filter(|g| g.kind == Kind::Select)
            .map(|g| Rect::from_two_pos(g.current, g.grab.start));
        for (i, (id, point)) in names(c).zip(frame).enumerate() {
            if (i > 0 && !c.instances[i - 1].enabled) || (d.solo && !d.selected.contains(id)) {
                continue;
            }
            let p = screen(plus(origin, *point));
            let tint = if !visible.contains(id) {
                DIM
            } else if selection.is_some_and(|q| q.contains(p)) {
                GOLD
            } else if d.selected.contains(id) {
                MINT
            } else {
                BLUE.gamma_multiply(0.62)
            };
            painter.circle_stroke(p, if d.group { 7. } else { 4.5 }, (1.6, tint));
            if d.group
                || ui.input(|input| {
                    input
                        .pointer
                        .hover_pos()
                        .is_some_and(|q| q.distance(p) < 13.)
                })
            {
                painter.text(
                    p + vec2(9., -8.),
                    Align2::LEFT_BOTTOM,
                    format!("{} · {id}", i + 1),
                    FontId::proportional(12.),
                    tint,
                );
            }
        }
        if let Some(boxed) = selection {
            painter.rect_filled(boxed, 2, MINT.gamma_multiply(0.10));
            painter.rect_stroke(boxed, 2, (1., MINT), StrokeKind::Inside);
        }
        let Some(clip) = d.current(c) else { return };
        let mut note = format!(
            "{}    {}–{} 刻    {} 份",
            clip.id,
            clip.start,
            clip.end,
            clip.members.len()
        );
        if d.solo {
            note.push_str("    独奏")
        }
        painter.text(
            r.left_top() + vec2(18., 39.),
            Align2::LEFT_TOP,
            note,
            FontId::proportional(13.),
            MINT,
        );
        if self.running {
            return;
        }
        let Some(mut k) = d.active_key(c, self.tick).cloned() else {
            return;
        };
        if let Some(g) = d.drag.as_ref() {
            g.apply(&mut k);
        }
        if k.form == "guide" {
            let mut previous = None;
            for i in 0..=48 {
                let q = screen(plus(fx::formation::guide(&k, i as f64 / 48.), origin));
                if let Some(p) = previous {
                    painter.line_segment([p, q], (1.6, BLUE));
                }
                previous = Some(q);
            }
        }
        let slots = fx::formation::slots(&k, clip.members.len());
        for (i, slot) in slots.iter().enumerate() {
            let point = screen(plus(*slot, origin));
            painter.circle_stroke(point, 8., (1., GOLD.gamma_multiply(0.76)));
            if slots.len() <= 10 || d.drag.is_some() {
                painter.text(
                    point + vec2(0., 11.),
                    Align2::CENTER_TOP,
                    (i + 1).to_string(),
                    FontId::monospace(11.),
                    GOLD,
                );
            }
        }
        for h in handles(&k, origin, cam, r) {
            let p = h.screen;
            let (color, label) = match h.kind {
                Kind::Center => (
                    GOLD,
                    if k.form == "offset" {
                        "偏移"
                    } else {
                        "组心"
                    },
                ),
                Kind::Spacing => (ROSE, if k.form == "ring" { "半径" } else { "间隔" }),
                Kind::Point(i) => (if i == d.point { MINT } else { BLUE }, ""),
                Kind::Select => continue,
            };
            painter.line_segment([p, screen(h.at)], (1., color));
            painter.rect_filled(Rect::from_center_size(p, vec2(10., 10.)), 2, color);
            if !label.is_empty() {
                painter.text(
                    p + vec2(8., 0.),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.),
                    color,
                );
            }
        }
    }
}
