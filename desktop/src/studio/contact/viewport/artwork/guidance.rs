//! Route handles author the shared curve. A member handle adds a visual
//! excursion addressed by a stable birth key, without moving the hit.
use super::super::super::independent::ensemble::guidance::{Desk, Slot, excursion};
use super::*;
use mcfx::effect::contact::independent::{Guidance, GuidanceReport, GuideHeading, GuideTrack};
mod paint;

#[derive(Clone, Copy)]
enum Grip {
    Node(usize),
    Member(usize, u32),
}
pub(in crate::studio::contact) struct Move {
    slot: Slot,
    tick: u32,
    grip: Grip,
    start: Pos2,
    anchor: V,
    delta: V,
    old: Guidance,
}
fn rounded(v: f64) -> f64 {
    ((v * 10000.).round() / 10000.).clamp(-64., 64.)
}
impl Move {
    fn update(&mut self, camera: Camera, r: Rect, p: Pos2, snap: bool) {
        if self.start.distance(p) < 1. {
            self.delta = [0.; 3];
            return;
        }
        let scale = camera.project(r, self.anchor.map(|x| x as f32)).1;
        self.delta = camera.plane((p - self.start) / scale).map(f64::from);
        let grid = |v: f64| if snap { (v * 10.).round() / 10. } else { v };
        self.delta = match self.grip {
            Grip::Node(i) => {
                let v = self.old.points[i];
                sub(add(v, self.delta).map(|x| rounded(grid(x))), v)
            }
            Grip::Member(..) => self.delta.map(|x| round(grid(x))),
        };
    }
    fn node(&self) -> Option<(usize, V)> {
        let Grip::Node(i) = self.grip else {
            return None;
        };
        Some((i, add(self.old.points[i], self.delta).map(rounded)))
    }
}

fn sample(track: &GuideTrack, tick: u32) -> Option<usize> {
    let i = tick.checked_sub(track.start)? as usize;
    (i < track.centers.len()).then_some(i)
}

fn append(camera: Camera, r: Rect, pos: Pos2, origin: V, height: f64) -> Option<V> {
    let p = EventPose {
        origin,
        offset_scale: 1.,
        center: origin,
        u: [1., 0., 0.],
        n: [0., 1., 0.],
        v: [0., 0., 1.],
        scale: 1.,
        angle: 0.,
    };
    on_plane_raw(camera, r, pos, &p, height).map(|v| v.map(rounded))
}
fn pick(
    desk: &Desk,
    guide: &Guidance,
    report: &GuidanceReport,
    tick: u32,
    at: impl Fn(V) -> f32,
) -> Option<(Grip, V)> {
    if desk.route() {
        return guide
            .points
            .iter()
            .enumerate()
            .map(|(i, &v)| (Grip::Node(i), add(report.origin, v)))
            .filter(|&(_, v)| at(v) < 10.)
            .min_by(|a, b| at(a.1).total_cmp(&at(b.1)));
    }
    if !desk.member() {
        return None;
    }
    let local = tick.checked_sub(report.start)?;
    report
        .tracks
        .iter()
        .filter_map(|t| Some((Grip::Member(t.id, local), t.centers[sample(t, tick)?])))
        .filter(|&(_, v)| at(v) < 11.)
        .min_by(|a, b| at(a.1).total_cmp(&at(b.1)))
}

impl Studio {
    fn guide_slot(&self) -> Option<Slot> {
        let ed = &self.contact.physics;
        let (_, x) = ed.selected_glyph(self.effect.simulation_report()?)?;
        Some((ed.emitter, x.binding, x.group?))
    }
    fn commit_guide(&mut self, (e, b, g): Slot, guide: Guidance) {
        if let Some(mut rule) = self.effect.event_binding(e, b).cloned()
            && let Some(group) = rule.score.groups.get_mut(g)
        {
            group.guide = Some(guide);
            self.store_spatial_binding(rule);
        }
    }
    pub(super) fn guidance_input(&mut self, ui: &Ui, r: &egui::Response) -> bool {
        if !self.instance_lane_open() || !self.contact.physics.art.ensemble.guided() {
            self.contact.physics.art.ensemble.guide.drag = None;
            return false;
        }
        let camera = self.camera;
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
        let slot = self.guide_slot();
        let ed = &mut self.contact.physics;
        let desk = &mut ed.art.ensemble.guide;
        let data = slot.filter(|_| !ed.art.hidden).and_then(|slot| {
            let q = self
                .effect
                .event_binding(slot.0, slot.1)?
                .score
                .groups
                .get(slot.2)?
                .guide
                .as_ref()?;
            let (report, trial) = desk.frame(slot, &self.snapshot)?;
            trial.is_none().then_some((slot, q, report))
        });
        let Some((slot, q, report)) = data else {
            desk.drag = None;
            self.camera.navigate(r, self.invert_x);
            if !ed.art.hidden
                && r.clicked()
                && let Some(pos) = pos
            {
                self.pick_member(r, pos, false);
            }
            return true;
        };
        let origin = report.origin;
        if pressed
            && r.is_pointer_button_down_on()
            && let Some(start) = start.filter(|p| rect.contains(*p))
            && let Some((grip, anchor)) = pick(desk, q, report, self.tick, |v| {
                project(camera, rect, v).distance(start)
            })
        {
            if let Grip::Node(i) = grip {
                desk.point = i;
            }
            desk.drag = Some(Move {
                slot,
                tick: self.tick,
                grip,
                start,
                anchor,
                delta: [0.; 3],
                old: q.clone(),
            });
            self.running = false;
        }
        if let Some(mut drag) = desk.drag.take() {
            if drag.slot != slot || drag.tick != self.tick || *q != drag.old {
                return true;
            }
            if let Some(p) = pos {
                drag.update(camera, rect, p, shift);
            }
            if down {
                desk.drag = Some(drag);
            } else if let Some((i, v)) = drag.node() {
                if drag.delta != [0.; 3] {
                    let mut next = q.clone();
                    next.points[i] = v;
                    self.commit_guide(slot, next);
                }
            } else if let Grip::Member(id, t) = drag.grip
                && let Some(r) = self.effect.simulation_report()
                && let Some(x) = r.instances.get(id)
            {
                let window = desk.window;
                ed.pick_local(r, x, false);
                if drag.delta != [0.; 3] {
                    if !(1..4095).contains(&t) {
                        self.message = "离队动作需要前后留出一刻，请向片段中间移动播放头。".into();
                    } else if q.detours.len() >= 128 {
                        self.message = "本簇已有 128 个偏移，请先删除闲置动作。".into();
                    } else {
                        let mut next = q.clone();
                        next.detours
                            .push(excursion(x.key.clone(), t, window, drag.delta));
                        self.commit_guide(slot, next);
                    }
                }
            }
            return true;
        }
        self.camera.navigate(r, self.invert_x);
        if r.clicked()
            && let Some(pos) = pos
        {
            if shift && desk.route() && !q.points.is_empty() {
                if q.points.len() >= 128 {
                    self.message = "引导线最多 128 点。".into();
                } else if let Some(v) =
                    append(camera, rect, pos, origin, q.points.last().unwrap()[1])
                {
                    let mut next = q.clone();
                    desk.point = next.points.len();
                    next.points.push(v);
                    self.commit_guide(slot, next);
                } else {
                    self.message = "无法确定高度，请稍微俯视后再添加。".into();
                }
            } else {
                self.pick_member(r, pos, false);
            }
        }
        true
    }
    pub(super) fn guidance_overlay(&self, p: &Painter, r: Rect, camera: Camera) {
        let ed = &self.contact.physics;
        let desk = &ed.art.ensemble.guide;
        let Some((slot, (report, trial))) = self
            .guide_slot()
            .and_then(|s| Some((s, desk.frame(s, &self.snapshot)?)))
        else {
            self.members_overlay(p, r, camera);
            return;
        };
        let guide = trial.or_else(|| {
            self.effect
                .event_binding(slot.0, slot.1)?
                .score
                .groups
                .get(slot.2)?
                .guide
                .as_ref()
        });
        let Some(sim) = self.effect.simulation_report() else {
            return;
        };
        let selected = ed.selected_glyph(sim).map(|(i, _)| i);
        let brush = paint::Brush {
            p,
            camera,
            r,
            desk,
            tick: self.tick,
            report,
        };
        brush.tracks(selected, sim, guide, ed.art.solo);
        if let Some(q) = guide {
            brush.route(q);
        }
        if trial.is_some() {
            p.text(
                r.left_bottom() + vec2(18., -42.),
                egui::Align2::LEFT_BOTTOM,
                "试算中 · 轨迹预览，粒子仍按当前方案播放",
                egui::FontId::proportional(14.),
                GOLD,
            );
        }
    }
}
