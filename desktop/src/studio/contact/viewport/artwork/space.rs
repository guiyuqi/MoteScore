//! Spatial grips operate on group slots. The editor's selected particle can
//! be anywhere along the path and need not be alive at the current key.
use super::super::super::independent::ensemble::spatial::write_key;
use super::*;
use mcfx::effect::contact::independent::{Facing, SpatialFrame, SpatialKey, SpatialShape};

#[derive(Clone, Copy)]
enum Grip {
    Center,
    Turn,
    Radius,
    Node(usize),
    Aim,
}

pub(in crate::studio::contact) struct Move {
    slot: (usize, usize, usize),
    tick: u32,
    start: Pos2,
    grip: Grip,
    origin: V,
    old: SpatialKey,
    new: SpatialKey,
}

fn truncate(v: f64) -> f64 {
    ((v * 10000.).round() / 10000.).clamp(-32., 32.)
}

fn hit_test(
    camera: Camera,
    rect: Rect,
    pos: Pos2,
    f: &SpatialFrame,
    node_first: bool,
) -> Option<Grip> {
    let k = &f.key;
    let at = |world| project(camera, rect, world);
    let c = at(add(f.origin, k.center));
    if !node_first && pos.distance(c) < 8. {
        return Some(Grip::Center);
    }
    if matches!(k.shape, SpatialShape::Path | SpatialShape::Free)
        && let Some((i, _)) = k
            .points
            .iter()
            .enumerate()
            .map(|(i, &v)| (i, at(k.to_world(f.origin, v)).distance(pos)))
            .filter(|&(_, d)| d < 9.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    {
        return Some(Grip::Node(i));
    }
    if k.facing == Facing::Target && at(add(f.origin, k.target)).distance(pos) < 9. {
        return Some(Grip::Aim);
    }
    if pos.distance(c + vec2(RING, -RING)) < 11. {
        Some(Grip::Radius)
    } else if (pos.distance(c) - RING).abs() < 6. {
        Some(Grip::Turn)
    } else {
        None
    }
}
impl Move {
    fn update(&mut self, camera: Camera, rect: Rect, pos: Pos2, snap: bool) {
        if pos.distance(self.start) < 1. {
            self.new.clone_from(&self.old);
            return;
        }
        let center = add(self.origin, self.old.center);
        let c = project(camera, rect, center);
        let grid = |v: f64| if snap { (v * 10.).round() / 10. } else { v };
        let slide = |at: V| {
            let k = camera.project(rect, at.map(|x| x as f32)).1;
            add(at, camera.plane((pos - self.start) / k).map(f64::from))
        };
        match self.grip {
            Grip::Center => {
                self.new.center = sub(slide(center), self.origin).map(|x| truncate(grid(x)))
            }
            Grip::Aim => {
                self.new.target = sub(slide(add(self.origin, self.old.target)), self.origin)
                    .map(|x| truncate(grid(x)))
            }
            Grip::Radius => {
                let v =
                    self.old.radius * f64::from(pos.distance(c) / self.start.distance(c).max(1.));
                self.new.radius = round(grid(v)).max(0.01);
            }
            Grip::Turn => {
                let (a, b) = (self.start - c, pos - c);
                let angle =
                    self.old.turn + f64::from((a.y * b.x - a.x * b.y).atan2(a.dot(b)).to_degrees());
                self.new.turn = if snap {
                    (angle / 5.).round() * 5.
                } else {
                    (angle * 100.).round() / 100.
                }
                .clamp(-1080., 1080.);
            }
            Grip::Node(i) => {
                let v = slide(self.old.to_world(self.origin, self.old.points[i]));
                self.new.points[i] = self
                    .old
                    .from_world(self.origin, v)
                    .map(|x| truncate(grid(x)));
            }
        }
    }
}

/// Shift-click adds a path point to the horizontal plane through the group
/// center. Use the same perspective projection as the active view.
fn append(camera: Camera, rect: Rect, pos: Pos2, f: &SpatialFrame) -> Option<V> {
    let p = EventPose {
        origin: f.origin,
        offset_scale: 1.,
        center: add(f.origin, f.key.center),
        u: [1., 0., 0.],
        n: [0., 1., 0.],
        v: [0., 0., 1.],
        scale: 1.,
        angle: 0.,
    };
    let v = on_plane_raw(camera, rect, pos, &p, 0.)?;
    Some(f.key.from_world(f.origin, add(p.center, v)).map(truncate))
}

impl Studio {
    fn editing_space(&self) -> Option<((usize, usize, usize), SpatialFrame)> {
        let ed = &self.contact.physics;
        if !self.instance_lane_open() || !ed.art.ensemble.space() || ed.art.hidden {
            return None;
        }
        let (_, x) = ed.selected_glyph(self.effect.simulation_report()?)?;
        let slot = (ed.emitter, ed.art.binding, x.group?);
        let mut f = self
            .effect
            .spatial_handles(slot.0, slot.1, slot.2, self.tick)?;
        f.key.tick = self.tick.checked_sub(f.start).filter(|&t| t <= 4095)?;
        Some((slot, f))
    }
    fn commit_space(&mut self, (e, b, g): (usize, usize, usize), key: SpatialKey) {
        if let Some(mut rule) = self.effect.event_binding(e, b).cloned()
            && let Some(group) = rule.score.groups.get_mut(g)
            && write_key(group, key, &mut self.message)
        {
            self.store_spatial_binding(rule);
        }
    }
    pub(super) fn space_input(&mut self, ui: &Ui, r: &egui::Response) -> bool {
        let Some((slot, mut f)) = self.editing_space() else {
            self.contact.physics.art.ensemble.spatial.drag = None;
            return false;
        };
        let rect = r.rect;
        let camera = self.camera;
        let (pos, start, pressed, down, shift, alt) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.modifiers.shift,
                i.modifiers.alt,
            )
        });
        let desk = &mut self.contact.physics.art.ensemble.spatial;
        if pressed
            && r.is_pointer_button_down_on()
            && let Some(start) = start.filter(|p| rect.contains(*p))
            && let Some(grip) = hit_test(camera, rect, start, &f, alt)
        {
            if let Grip::Node(i) = grip {
                desk.point = i;
            }
            desk.drag = Some(Move {
                slot,
                tick: self.tick,
                start,
                grip,
                origin: f.origin,
                old: f.key.clone(),
                new: f.key.clone(),
            });
            self.running = false;
        }
        if let Some(mut d) = desk.drag.take() {
            if d.slot != slot || d.tick != self.tick || d.origin != f.origin || d.old != f.key {
                return true;
            }
            if let Some(p) = pos {
                d.update(camera, rect, p, shift);
            }
            if down {
                desk.drag = Some(d);
            } else if d.old != d.new {
                self.commit_space(slot, d.new);
            }
            return true;
        }
        self.camera.navigate(r, self.invert_x);
        if r.clicked()
            && let Some(pos) = pos
        {
            if shift && f.key.shape == SpatialShape::Path {
                if f.key.points.len() >= 128 {
                    self.message = "路径最多 128 点。".into();
                } else if let Some(v) = append(camera, rect, pos, &f) {
                    desk.point = f.key.points.len();
                    f.key.points.push(v);
                    self.commit_space(slot, f.key);
                } else {
                    self.message = "侧视时难以确定落点，请稍微俯视路径。".into();
                }
            } else {
                self.pick_member(r, pos, false);
            }
        }
        true
    }
    pub(super) fn space_overlay(&self, p: &Painter, r: Rect, camera: Camera) -> bool {
        let Some((slot, frame)) = self.editing_space() else {
            return false;
        };
        let ed = &self.contact.physics;
        let desk = &ed.art.ensemble.spatial;
        let key = desk.drag.as_ref().map_or(&frame.key, |d| &d.new);
        let at = |v| project(camera, r, v);
        let c = at(add(frame.origin, key.center));
        let n = self
            .effect
            .event_binding(slot.0, slot.1)
            .unwrap()
            .score
            .groups[slot.2]
            .members
            .len();
        let mut line = Vec::new();
        if !matches!(key.shape, SpatialShape::Origin | SpatialShape::Surface) {
            for i in (0..n).step_by(n.div_ceil(192).max(1)) {
                let pos = at(add(frame.origin, key.slot(i, n)));
                line.push(pos);
                p.circle_stroke(pos, 4., (1.2, MINT));
            }
        }
        if key.shape == SpatialShape::Path {
            line = key
                .points
                .iter()
                .map(|&v| at(key.to_world(frame.origin, v)))
                .collect();
        }
        if line.len() > 1
            && matches!(
                key.shape,
                SpatialShape::Path
                    | SpatialShape::Line
                    | SpatialShape::Arc
                    | SpatialShape::Helix
                    | SpatialShape::Ring
            )
        {
            if key.shape == SpatialShape::Ring && key.height == 0. {
                line.push(line[0]);
            }
            p.add(egui::Shape::line(line, (1.5, MINT.gamma_multiply(0.8))));
        }
        if matches!(key.shape, SpatialShape::Path | SpatialShape::Free) {
            for (i, &v) in key.points.iter().enumerate() {
                let pos = at(key.to_world(frame.origin, v));
                p.circle_filled(
                    pos,
                    4.8,
                    if i == desk.point {
                        GOLD
                    } else {
                        Color32::WHITE
                    },
                );
                p.circle_stroke(pos, 6., (1.1, BLUE));
                if i == desk.point {
                    p.text(
                        pos + vec2(7., 7.),
                        egui::Align2::LEFT_TOP,
                        format!("P{}", i + 1),
                        egui::FontId::monospace(12.),
                        GOLD,
                    );
                }
                #[cfg(test)]
                p.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new(("space_point", i)), pos));
            }
        }
        if key.facing == Facing::Target {
            let a = at(add(frame.origin, key.target));
            p.line_segment([c, a], (1., GOLD));
            p.circle_stroke(a, 7., (2., GOLD));
            p.circle_filled(a, 2., GOLD);
        }
        let corner = c + vec2(RING, -RING);
        p.line_segment([at(frame.origin), c], (1., GOLD));
        p.circle_stroke(c, RING, (1.25, BLUE));
        p.circle_filled(
            c + egui::Vec2::angled(-key.turn.to_radians() as f32) * RING,
            4.,
            BLUE,
        );
        p.circle_filled(c, 5.5, GOLD);
        p.circle_stroke(c, 7., (1., Color32::WHITE));
        p.line_segment([c + vec2(RING, -6.), corner], (1., MINT));
        p.rect_filled(Rect::from_center_size(corner, vec2(11., 11.)), 2., MINT);
        let label = format!("空间 +{}t · {:.1}° · {:.2}", key.tick, key.turn, key.radius);
        let galley = p.layout_no_wrap(label, egui::FontId::proportional(13.), Color32::WHITE);
        let pos = c + vec2(-galley.size().x * 0.5, RING + 9.);
        p.rect_filled(
            Rect::from_min_size(pos, galley.size()).expand(3.),
            3.,
            Color32::from_black_alpha(188),
        );
        p.galley(pos, galley, Color32::WHITE);
        #[cfg(test)]
        p.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("space_center"), c));
        true
    }
}
