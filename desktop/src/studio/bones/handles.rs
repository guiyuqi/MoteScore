use super::super::sketch::Sketch;
use super::*;
use egui::{Color32, Stroke};

fn distance(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let v = b - a;
    let t = ((p - a).dot(v) / v.length_sq().max(0.0001)).clamp(0., 1.);
    p.distance(a + v * t)
}
impl Studio {
    pub(in crate::studio) fn dragging_bone(&self) -> bool {
        self.rig.glow.grip.is_some()
            || self.rig.bench.dragging()
            || self.rig.drag.is_some()
            || self.rig.pose.grip.is_some()
    }
    pub(in crate::studio) fn rig_input(&mut self, ui: &Ui, res: &egui::Response) {
        let Some(mut s) = self.rig_current() else {
            self.camera.navigate(res, self.invert_x);
            return;
        };
        self.rig.limit(&s);
        let id = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
        let Some(map) = self.effect.layer_map(id, self.tick) else {
            return;
        };
        if self.rig.page == 12 || self.rig.glow.grip.is_some() {
            self.plume_input(ui, res, &s, map);
            return;
        }
        if self.rig.page == 11 {
            self.adapt_input(ui, res, &s, map);
            return;
        }
        if self.pose_input(ui, res, &s, map) {
            return;
        }
        let (mouse, pressed, down, cancel, snap) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape) || !i.focused,
                i.modifiers.shift,
            )
        });
        let axis = [2, 0, 1][self.rig.plane];
        let camera = self.camera;
        let rect = res.rect;
        let unproject =
            |pos: Pos2, depth: f64| Sketch::on_plane(axis, depth as f32, camera, rect, pos, map);
        let screen = |p: V| camera.project(rect, map.point(p).map(|x| x as f32)).0;
        let brush = self.rig.page == 1 && self.rig.ink;
        if let Some(mut d) = self.rig.drag.take() {
            if cancel || d.layer != self.selected || d.target != self.rig.page {
                self.doc = serde_json::from_slice(&d.saved).unwrap();
                let _ = self.validate_edit();
                return;
            }
            if !down {
                if d.saved != self.snapshot {
                    self.remember(d.saved);
                }
                return;
            }
            if let Some(pos) = mouse {
                if brush {
                    let weight = s.points[self.rig.dot].weight;
                    for p in &mut s.points {
                        if distance(d.start, pos, screen(p.at)) < 18. {
                            p.weights.clear();
                            p.joint = self.rig.joint;
                            p.weight = weight;
                        }
                    }
                    d.start = pos;
                } else if let (Some(start), Some(current)) = (
                    unproject(d.start, d.original[axis]),
                    unproject(pos, d.original[axis]),
                ) {
                    let new = std::array::from_fn(|k| {
                        let v = d.original[k] + f64::from(current[k] - start[k]);
                        if snap && k != axis {
                            (v * 10.).round() / 10.
                        } else {
                            v
                        }
                    });
                    if d.target >= 4 {
                        if let Some(p) = &mut s.performance {
                            if d.target == 4
                                && let Some(k) = p.path.get_mut(d.index)
                            {
                                k.at = new;
                                score::sync_seam(p, d.index);
                            }
                            if d.target == 5 {
                                if let Some(g) = p.goals.get_mut(d.index) {
                                    g.at = new
                                } else if let Some(a) = p.aim.as_mut() {
                                    a.at = new
                                }
                            }
                        }
                    } else if d.bone {
                        if let Some(b) = s.joints.get_mut(d.index) {
                            b.pivot = new;
                        }
                    } else if let Some(p) = s.points.get_mut(d.index) {
                        p.at = new;
                    }
                }
                self.doc["emitters"][self.selected]["source"]["settings"] = json!(s);
                let _ = self.validate_edit();
            }
            self.rig.drag = Some(d);
            return;
        }
        if matches!(self.rig.page, 4 | 5)
            && !self.running
            && pressed
            && res.hovered()
            && let Some(pos) = mouse
            && let Some(p) = &s.performance
        {
            let path = self.rig.page == 4;
            let mut grips = if path {
                p.path.iter().map(|a| a.at).collect::<Vec<_>>()
            } else {
                p.goals
                    .iter()
                    .map(|a| a.at)
                    .chain(p.aim.iter().map(|a| a.at))
                    .collect()
            };
            if path && p.closed {
                grips.pop();
            }
            if let Some((index, original, _)) = grips
                .into_iter()
                .enumerate()
                .map(|(i, v)| (i, v, screen(v).distance(pos)))
                .filter(|q| q.2 < 13.)
                .min_by(|a, b| a.2.total_cmp(&b.2))
            {
                if path {
                    self.rig.score.knot = index
                } else {
                    self.rig.score.goal = index
                }
                self.rig.drag = Some(Drag {
                    start: pos,
                    original,
                    saved: self.snapshot.clone(),
                    index,
                    bone: false,
                    target: self.rig.page,
                    layer: self.selected,
                });
                return;
            }
        }
        if self.rig.page < 2
            && self.rig.rest
            && !self.running
            && pressed
            && res.hovered()
            && let Some(pos) = mouse
        {
            let bone = self.rig.page == 1;
            let mut candidates: Vec<_> = if bone {
                s.joints.iter().map(|p| p.pivot).collect()
            } else {
                s.points.iter().map(|p| p.at).collect()
            };
            if brush {
                candidates.clear();
            }
            let nearest = candidates
                .iter()
                .enumerate()
                .filter_map(|(i, &v)| {
                    let distance = pos.distance(screen(v));
                    (distance < 12.).then_some((i, v, distance))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if brush || nearest.is_some() {
                let (index, original, _) = nearest.unwrap_or((self.rig.dot, [0.; 3], 0.));
                let snapshot = self.snapshot.clone();
                if brush {
                    let weight = s.points[self.rig.dot].weight;
                    for p in &mut s.points {
                        if pos.distance(screen(p.at)) <= 18. {
                            p.weights.clear();
                            p.joint = self.rig.joint;
                            p.weight = weight;
                        }
                    }
                } else if bone {
                    self.rig.joint = index;
                } else {
                    if self.rig.link {
                        edge(&mut s, self.rig.dot, index);
                    }
                    self.rig.dot = index;
                }
                self.doc["emitters"][self.selected]["source"]["settings"] = json!(s);
                let _ = self.validate_edit();
                self.rig.drag = Some(Drag {
                    start: pos,
                    original,
                    saved: snapshot,
                    index,
                    bone,
                    target: self.rig.page,
                    layer: self.selected,
                });
                return;
            }
            if !bone && self.rig.add {
                let mut p = s.points[self.rig.dot].clone();
                if let Some(v) = unproject(pos, p.at[axis]) {
                    p.at = v.map(|c| {
                        if snap {
                            (c as f64 * 10.).round() / 10.
                        } else {
                            c as f64
                        }
                    });
                    p.weights.clear();
                    p.joint = self.rig.joint;
                    let i = s.points.len();
                    s.points.push(p);
                    if self.rig.link {
                        edge(&mut s, self.rig.dot, i);
                        self.rig.edge = s.edges.len().saturating_sub(1);
                    }
                    self.rig.dot = i;
                    self.doc["emitters"][self.selected]["source"]["settings"] = json!(s);
                    self.finish_edit();
                } else {
                    self.message = "视线与工作面平行，切换上方 XY、YZ 或 XZ".into();
                }
                return;
            }
        }
        self.camera.navigate(res, self.invert_x);
    }

    pub(in crate::studio) fn rig_overlay(&self, ui: &Ui, res: &egui::Response) {
        let Some(s) = self.rig_current() else { return };
        let layer = &self.doc["emitters"][self.selected];
        let Some(map) = self
            .effect
            .layer_map(layer["id"].as_str().unwrap(), self.tick)
        else {
            return;
        };
        if self.rig.page == 12 {
            self.plume_overlay(ui, res, &s, map);
            return;
        }
        if self.rig.page == 11 {
            self.adapt_overlay(ui, res, &s, map);
            return;
        }
        let painter = ui.painter_at(res.rect);
        let point = |v: V| {
            self.camera
                .project(res.rect, map.point(v).map(|n| n as f32))
                .0
        };
        if matches!(self.rig.page, 8..=10) {
            self.pose_overlay(&painter, &s, point);
            return;
        }
        let frame = s.frame(self.tick);
        let rest = self.rig.rest && !self.running;
        let dot = |i: usize| point(if rest { s.points[i].at } else { frame.dots[i] });
        let joint = |i: usize| {
            point(if rest {
                s.joints[i].pivot
            } else {
                frame.pivots[i]
            })
        };
        let gold = Color32::from_rgb(255, 196, 82);
        if self.rig.page >= 4
            && let Some(p) = &s.performance
        {
            if self.rig.score.ghosts && !self.running {
                let end = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
                for (t, col) in [
                    (self.tick.saturating_sub(5), MINT),
                    (end.min(self.tick + 5), gold),
                ] {
                    let past = s.frame(t);
                    for (i, b) in s.joints.iter().enumerate().skip(1) {
                        painter.line_segment(
                            [point(past.pivots[b.parent.unwrap()]), point(past.pivots[i])],
                            (1., col.gamma_multiply(0.42)),
                        );
                    }
                }
            }
            let blue = Color32::from_rgb(89, 178, 255);
            if !p.path.is_empty() {
                painter.add(egui::Shape::line(
                    p.curve().into_iter().map(point).collect(),
                    (1.5, blue),
                ));
            }
            if self.rig.page == 4 {
                for (i, k) in p.path.iter().enumerate() {
                    let pos = point(k.at);
                    painter.circle_filled(pos, 5., blue);
                    if i == self.rig.score.knot {
                        painter.circle_stroke(pos, 10., (2., Color32::WHITE));
                        painter.text(
                            pos + egui::vec2(11., -11.),
                            egui::Align2::LEFT_BOTTOM,
                            format!("{} · {}t", i + 1, k.tick),
                            egui::FontId::proportional(14.),
                            Color32::WHITE,
                        );
                    }
                }
            }
            if self.rig.page == 5 {
                if let Some(a) = &p.aim {
                    let color = Color32::from_rgb(198, 133, 255);
                    painter.line_segment([point(frame.pivots[a.joint]), point(a.at)], (1.5, color));
                    painter.circle_stroke(point(a.at), 9., (2., color));
                    painter.circle_filled(point(a.at), 4., color);
                }
                for (i, g) in p.goals.iter().enumerate() {
                    let color = Color32::from_rgb(255, 107, 120);
                    painter.line_segment([point(frame.pivots[g.tip]), point(g.at)], (1.5, color));
                    painter.circle_filled(point(g.at), 6., color);
                    if self.rig.score.goal == i {
                        painter.circle_stroke(point(g.at), 11., (2., color));
                    }
                }
            }
        }
        if self.rig.page == 3 {
            for (&p, &k) in frame.dots.iter().zip(&frame.keep) {
                if k {
                    painter.circle_stroke(point(p), 6., (1.3, gold));
                }
            }
            return;
        }
        if self.rig.page == 2 && self.running {
            return;
        }
        for (i, e) in s.edges.iter().enumerate() {
            let [a, b] = e.ends;
            let line = if self.rig.page == 0 && i == self.rig.edge {
                Stroke::new(2.0_f32, gold)
            } else {
                Stroke::new(1.0_f32, MINT.gamma_multiply(0.6))
            };
            if rest {
                let mid = std::array::from_fn(|k| {
                    0.5 * (s.points[a].at[k] + s.points[b].at[k]) + e.bend[k]
                });
                painter.add(egui::epaint::QuadraticBezierShape::from_points_stroke(
                    [dot(a), point(mid), dot(b)],
                    false,
                    Color32::TRANSPARENT,
                    line,
                ));
            } else {
                painter.line_segment([dot(a), dot(b)], line);
            }
        }
        for (i, p) in s.points.iter().enumerate() {
            let col = if self.rig.page == 1 && p.joint == self.rig.joint {
                gold.gamma_multiply(0.3 + 0.7 * p.weight as f32)
            } else {
                MINT
            };
            painter.circle_filled(dot(i), 3.3, col);
            if self.rig.dot == i {
                painter.circle_stroke(dot(i), 8., (1.4, gold));
            }
        }
        if self.rig.page != 0 {
            for (i, b) in s.joints.iter().enumerate() {
                if let Some(parent) = b.parent {
                    painter.line_segment([joint(parent), joint(i)], (2., gold));
                }
                painter.circle_stroke(
                    joint(i),
                    if i == self.rig.joint { 9. } else { 5. },
                    (
                        2.,
                        if i == self.rig.joint {
                            Color32::WHITE
                        } else {
                            gold
                        },
                    ),
                );
            }
            if self.rig.ink
                && let Some(mouse) = res.hover_pos()
            {
                painter.circle_stroke(mouse, 18., (1., MINT));
            }
        }
    }
}
