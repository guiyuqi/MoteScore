//! Inactive instances remain pickable at their first visual location.
//! Overlapping triggers can be disambiguated in the member list and lanes.
use super::*;
use mcfx::effect::contact::independent::{Instance, Report as Sim};

impl Studio {
    fn member_pin(&self, x: &Instance, camera: Camera, rect: Rect) -> Pos2 {
        let center = if x.emitted > 0 && (x.start..=x.end).contains(&self.tick) {
            self.effect
                .event_pose(x.track, x.event, x.binding, self.tick)
                .map_or(x.position, |p| p.center)
        } else {
            x.position
        };
        project(camera, rect, center)
    }
    fn matching<'a>(&'a self, report: &'a Sim) -> impl Iterator<Item = (usize, &'a Instance)> {
        let ed = &self.contact.physics;
        report.instances.iter().enumerate().filter(move |(_, x)| {
            ed.same_rule(report, x)
                && (!ed.art.solo || (ed.track == Some(x.track) && ed.event == Some(x.event)))
        })
    }
    pub(super) fn pick_member(&mut self, r: &egui::Response, pos: Pos2, toggle: bool) {
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        let mut best = None;
        for (id, x) in self.matching(report) {
            let d = self.member_pin(x, self.camera, r.rect).distance(pos);
            let distance = if d < 11. {
                d
            } else if x.emitted > 0 && (x.start..=x.end).contains(&self.tick) {
                self.effect
                    .event_points(id, self.tick)
                    .iter()
                    .map(|&v| project(self.camera, r.rect, v).distance(pos))
                    .fold(f32::INFINITY, f32::min)
            } else {
                continue;
            };
            if distance > 11. {
                continue;
            }
            let score = (
                distance.round() as u32,
                x.start
                    .saturating_sub(self.tick)
                    .max(self.tick.saturating_sub(x.end)),
                x.start.abs_diff(self.tick),
                toggle && self.contact.physics.track == Some(x.track),
            );
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, id));
            }
        }
        if let Some((_, id)) = best {
            let x = &report.instances[id];
            let ed = &mut self.contact.physics;
            ed.pick_local(report, x, toggle);
            if !toggle {
                ed.art.open_clip = self
                    .effect
                    .event_binding(ed.emitter, ed.art.binding)
                    .is_some_and(|b| b.clip.is_some())
                    && clip::double_tap(r, id as u32);
                if !(x.start..=x.end).contains(&self.tick) {
                    self.jump(
                        x.start.min(
                            self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1,
                        ),
                    );
                }
            }
        }
    }
    pub(super) fn marquee(&mut self, ui: &Ui, r: &egui::Response) -> bool {
        let ed = &mut self.contact.physics;
        if ed.art.hidden || ed.art.drag.is_some() {
            return false;
        }
        let (pos, begin, down) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed() && i.modifiers.command,
                i.pointer.primary_down(),
            )
        });
        let state = &mut ed.art.ensemble;
        if begin && let Some(p) = pos.filter(|p| r.rect.contains(*p)) {
            state.marquee = Some((p, p));
            self.running = false;
        }
        let Some((a, b)) = state.marquee.take() else {
            return false;
        };
        let end = pos.unwrap_or(b);
        if down {
            state.marquee = Some((a, end));
        } else if a.distance(end) < 4. {
            self.pick_member(r, end, true);
        } else if let Some(report) = self.effect.simulation_report() {
            let region = Rect::from_two_pos(a, end).intersect(r.rect);
            let mut keys = self
                .matching(report)
                .filter(|(_, x)| region.contains(self.member_pin(x, self.camera, r.rect)))
                .take(1025)
                .map(|(_, x)| x.key.clone())
                .collect::<Vec<_>>();
            if keys.len() > 1024 {
                keys.truncate(1024);
                self.message = "最多选中 1024 个成员，请缩小选区。".into();
            }
            self.contact.physics.art.ensemble.mark_region(keys);
        }
        true
    }
    pub(super) fn members_overlay(&self, p: &Painter, r: Rect, camera: Camera) {
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        let ed = &self.contact.physics;
        let current = ed.selected_glyph(report).map(|(_, x)| x);
        let selection = ed
            .art
            .ensemble
            .marquee
            .map(|(a, b)| Rect::from_two_pos(a, b));
        if let Some(area) = selection {
            p.rect_filled(area, 2., MINT.gamma_multiply(0.12));
            p.rect_stroke(area, 2., (1., MINT), egui::StrokeKind::Inside);
        }
        let mut labels = 0;
        for (i, x) in self.matching(report) {
            let selected = current.is_some_and(|s| s.key == x.key);
            let sibling = x.group.is_some() && x.group == current.and_then(|s| s.group);
            let mut c = self.member_pin(x, camera, r);
            let origin = project(camera, r, report.tracks[x.track].events[x.event].position);
            if sibling
                && !selected
                && let Some(d) = &ed.art.drag
                && d.next.target.as_ref().is_some_and(|t| !t.one())
                && let Some(pose) = self
                    .effect
                    .event_pose(x.track, x.event, x.binding, self.tick)
            {
                let delta = mul(sub(d.next.offset, d.previous.offset), pose.offset_scale);
                let new = moved(&pose, delta);
                c = project(camera, r, new);
                for v in self.effect.event_points(i, self.tick) {
                    let shift = mul(
                        rotate(
                            local(&pose, sub(v, pose.center)),
                            d.next.angle - d.previous.angle,
                        ),
                        d.next.scale / d.previous.scale,
                    );
                    let world = add(new, sub(moved(&pose, shift), pose.center));
                    p.circle_filled(project(camera, r, world), 2.7, BLUE);
                }
            }
            let marked =
                selection.map_or_else(|| ed.art.ensemble.marked(&x.key), |q| q.contains(c));
            let color = if marked {
                GOLD
            } else if selected {
                MINT
            } else if sibling {
                BLUE
            } else {
                DIM
            };
            if selected || sibling || marked {
                p.line_segment([origin, c], (1., color.gamma_multiply(0.6)));
                p.circle_filled(origin, 2.7, GOLD);
            }
            if !r.contains(c) {
                continue;
            }
            p.circle_stroke(c, if marked { 9. } else { 5. }, (1.5, color));
            // The selected number already sits below the transform ring.
            if (selected && ed.local_target(x).is_none())
                || (!selected && (sibling || marked) && labels < 24)
            {
                labels += 1;
                p.text(
                    c + vec2(9., if selected { -10. } else { 10. }),
                    if selected {
                        egui::Align2::LEFT_BOTTOM
                    } else {
                        egui::Align2::LEFT_TOP
                    },
                    format!("#{}", x.track),
                    egui::FontId::monospace(12.),
                    color,
                );
            }
        }
    }
}
