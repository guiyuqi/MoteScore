//! Both panes use the same camera and cursor tick. The weight brush accumulates
//! the largest coverage per point and commits one edit on release.
use super::*;
use crate::view::Camera;
use egui::{Align2, Color32, FontId, Rect, Response, vec2};
use mcfx::effect::LayerMap;
const ICE: Color32 = Color32::from_rgb(121, 189, 246);
const GOLD: Color32 = Color32::from_rgb(253, 189, 88);
pub(super) struct Brush {
    pub radius: f64,
    pub spread: f64,
    pub value: f64,
    pub force: f64,
    pub dot: usize,
    pub enabled: bool,
    pub smooth: bool,
    stroke: Option<Stroke>,
}
struct Stroke {
    before: Skeleton,
    preview: Skeleton,
    last: Pos2,
    coverage: Vec<f64>,
}
impl Default for Brush {
    fn default() -> Self {
        Self {
            radius: 26.,
            value: 0.75,
            force: 0.8,
            spread: 0.24,
            dot: 0,
            enabled: false,
            smooth: false,
            stroke: None,
        }
    }
}
fn weight(r: &Skeleton, i: usize, j: usize) -> f64 {
    r.influences(i)
        .iter()
        .find(|w| w.joint == j)
        .map_or(0., |w| w.weight)
}
impl Brush {
    fn dab(&mut self, p: Pos2, positions: &[Pos2], joint: usize) {
        let a = self.stroke.as_mut().unwrap();
        let mut nearest = f32::INFINITY;
        let segment = p - a.last;
        for (i, &q) in positions.iter().enumerate() {
            let k = ((q - a.last).dot(segment) / segment.length_sq().max(0.001)).clamp(0., 1.);
            let dist = q.distance(a.last + segment * k);
            let w = (1. - f64::from(dist) / self.radius).clamp(0., 1.) * self.force;
            if w <= a.coverage[i] {
                continue;
            }
            if dist < nearest {
                self.dot = i;
                nearest = dist;
            }
            a.coverage[i] = w;
            let value = weight(&a.before, i, joint);
            a.preview.points[i] = a.before.points[i].clone();
            a.preview
                .paint_weight(i, joint, value + (self.value - value) * w);
        }
        if self.smooth {
            a.preview = a.before.clone();
            let indices: Vec<_> = (0..positions.len())
                .filter(|&i| a.coverage[i] > 0.)
                .collect();
            a.preview.blur_weights(&indices, self.force);
        }
        a.last = p;
    }
}
struct Pane {
    rect: Rect,
    joints: Vec<Pos2>,
    points: Vec<Pos2>,
}
impl Pane {
    fn new(r: &Skeleton, t: u32, rest: bool, camera: Camera, rect: Rect, map: LayerMap) -> Self {
        let project = |p: V| camera.project(rect, map.point(p).map(|x| x as f32)).0;
        if rest {
            Self {
                rect,
                joints: r.joints.iter().map(|j| project(j.pivot)).collect(),
                points: r.points.iter().map(|p| project(p.at)).collect(),
            }
        } else {
            let f = r.frame(t);
            Self {
                rect,
                joints: f.pivots.into_iter().map(project).collect(),
                points: f
                    .dots
                    .into_iter()
                    .take(r.points.len())
                    .map(project)
                    .collect(),
            }
        }
    }
    fn hit(&self, p: Pos2) -> Option<usize> {
        if !self.rect.contains(p) {
            return None;
        }
        self.joints
            .iter()
            .enumerate()
            .map(|(i, &q)| (i, q.distance(p)))
            .filter(|(_, d)| *d < 12.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}
impl Bench {
    pub(in crate::studio::bones) fn dragging(&self) -> bool {
        self.wire || self.brush.stroke.is_some()
    }
    pub(in crate::studio::bones) fn cancel(&mut self) {
        self.wire = false;
        self.brush.stroke = None;
    }
    fn panes(
        &self,
        r: &Skeleton,
        camera: Camera,
        rect: Rect,
        map: LayerMap,
        t: u32,
    ) -> (Option<Pane>, Pane) {
        let painting = self.page == 1;
        let split = self.source.is_some() && !painting && !self.overlay;
        let (mut a, mut b) = (rect, rect);
        if split {
            a.max.x = rect.center().x - 3.;
            b.min.x = rect.center().x + 3.;
        }
        let source = if painting {
            None
        } else {
            self.source
                .as_ref()
                .map(|src| Pane::new(src, t.min(self.duration() - 1), self.rest, camera, a, map))
        };
        let mut target = Pane::new(r, t, self.rest || painting, camera, b, map);
        let mut source = source;
        // Use a common framing transform, so changing proportions or camera
        // angles cannot disguise the relative size of the two skeletons.
        if !self.manual_camera && !painting {
            let mut bounds = Rect::NOTHING;
            for pane in source.iter().chain(std::iter::once(&target)) {
                for &p in pane.points.iter().chain(&pane.joints) {
                    bounds.extend_with((p - pane.rect.center()).to_pos2());
                }
            }
            let scale = ((b.width() - 52.).max(30.) / bounds.width().max(1.))
                .min((b.height() - 94.).max(32.) / bounds.height().max(1.))
                .min(2. / camera.zoom)
                * camera.zoom;
            let pan = camera.project(b, map.point([0.; 3]).map(|v| v as f32)).0 - b.center();
            for pane in source.iter_mut().chain(std::iter::once(&mut target)) {
                let c = pane.rect.center();
                for p in pane.points.iter_mut().chain(&mut pane.joints) {
                    *p = c + (*p - c - bounds.center().to_vec2()) * scale + pan;
                }
            }
        }
        (source, target)
    }
}
impl Studio {
    pub(in crate::studio::bones) fn adapt_input(
        &mut self,
        ui: &Ui,
        res: &Response,
        s: &Skeleton,
        map: LayerMap,
    ) {
        let b = &mut self.rig.bench;
        let (pos, pressed, down, cancel, alt) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.key_pressed(egui::Key::Escape) || !i.focused,
                i.modifiers.alt,
            )
        });
        if cancel {
            b.cancel();
            return;
        }
        if !pressed && !b.dragging() {
            self.camera.navigate(res, self.invert_x);
            return;
        }
        let Some(p) = pos else {
            if !down {
                b.cancel()
            }
            return;
        };
        let (src, dst) = b.panes(s, self.camera, res.rect, map, self.tick);
        if pressed && res.hovered() {
            if b.page == 1 && b.brush.enabled && !alt {
                self.running = false;
                b.brush.stroke = Some(Stroke {
                    preview: s.clone(),
                    before: s.clone(),
                    last: p,
                    coverage: vec![0.; s.points.len()],
                });
            } else if let Some(i) = src.as_ref().and_then(|a| a.hit(p))
                && !alt
            {
                self.running = false;
                b.input = i;
                b.wire = true;
            } else if let Some(j) = dst.hit(p) {
                self.running = false;
                b.output = j;
                if let Some(m) = &b.mapping
                    && let Some(driver) = m.rows[j].drivers.first()
                {
                    b.input = driver.joint;
                }
            } else if b.page == 1
                && let Some((i, _)) = dst
                    .points
                    .iter()
                    .enumerate()
                    .map(|(i, q)| (i, q.distance(p)))
                    .filter(|x| x.1 < 10.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                b.brush.dot = i;
            }
        }
        if b.wire && !down {
            if let Some(j) = dst.hit(p)
                && (!b.overlay
                    || src
                        .as_ref()
                        .is_some_and(|a| a.joints[b.input].distance(p) > 3.))
            {
                b.output = j;
                b.pair();
            }
            b.wire = false;
        }
        if let Some(a) = &b.brush.stroke {
            if a.before != *s || b.page != 1 {
                b.cancel();
                return;
            }
            b.brush.dab(p, &dst.points, b.output);
            if !down {
                let a = b.brush.stroke.take().unwrap();
                if a.before != a.preview {
                    self.doc["emitters"][self.selected]["source"]["settings"] = json!(a.preview);
                    if let Ok(Some(before)) = self.validate_edit() {
                        self.remember(before);
                    }
                }
            }
        }
    }
    #[cfg(test)]
    pub(in crate::studio) fn retarget_handles(&self) -> (Vec<Pos2>, Vec<Pos2>, Vec<Pos2>) {
        let r = self.rig_current().unwrap();
        let layer = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
        let (a, b) = self.rig.bench.panes(
            &r,
            self.camera,
            self.editor.rect.unwrap(),
            self.effect.layer_map(layer, self.tick).unwrap(),
            self.tick,
        );
        (a.map(|p| p.joints).unwrap_or_default(), b.joints, b.points)
    }
    pub(in crate::studio::bones) fn adapt_overlay(
        &self,
        ui: &Ui,
        res: &Response,
        s: &Skeleton,
        map: LayerMap,
    ) {
        let b = &self.rig.bench;
        let paint = b.page == 1;
        let (src, dst) = b.panes(s, self.camera, res.rect, map, self.tick);
        let painter = ui.painter_at(res.rect);
        let mouse = ui.input(|i| i.pointer.interact_pos());
        let brush = &b.brush;
        let target = brush.stroke.as_ref().map_or(s, |a| &a.preview);
        painter.rect_filled(res.rect, 0., Color32::from_rgb(11, 17, 26));
        let render = |pane: &Pane, r: &Skeleton, original: bool, selected: usize| {
            let rect = pane.rect;
            let q = ui.painter_at(rect);
            let color = if original { ICE } else { MINT };
            if original || src.is_none() || !b.overlay {
                q.rect_filled(rect.shrink(1.), 5., Color32::from_rgb(16, 26, 39));
                for n in -8..=8 {
                    let v = n as f32 * rect.width() / 12.;
                    let style = (1., Color32::from_rgb(24, 38, 54));
                    q.line_segment(
                        [
                            rect.center_top() + vec2(v, 0.),
                            rect.center_bottom() + vec2(v, 0.),
                        ],
                        style,
                    );
                    q.line_segment(
                        [
                            rect.left_center() + vec2(0., v),
                            rect.right_center() + vec2(0., v),
                        ],
                        style,
                    );
                }
            }
            let name = if original {
                "源动作"
            } else if paint {
                "权重"
            } else {
                "目标"
            };
            let title = format!("{name}  ·  {} 关节", r.joints.len());
            let right = b.overlay && !original && !paint;
            q.text(
                if right {
                    rect.right_top() + vec2(-14., 12.)
                } else {
                    rect.left_top() + vec2(14., 12.)
                },
                if right {
                    Align2::RIGHT_TOP
                } else {
                    Align2::LEFT_TOP
                },
                title,
                FontId::proportional(15.),
                color,
            );
            for e in &r.edges {
                q.line_segment(
                    e.ends.map(|i| pane.points[i]),
                    (1., color.gamma_multiply(0.38)),
                );
            }
            for (i, &p) in pane.points.iter().enumerate() {
                let c = if paint {
                    let w = weight(r, i, selected);
                    Color32::from_rgb(
                        (67. + 188. * w) as u8,
                        (104. + 91. * w) as u8,
                        (175. - 110. * w) as u8,
                    )
                } else if original {
                    ICE.gamma_multiply(0.65)
                } else {
                    let [x, y, z] = r.points[i].color.map(|v| (v * 255.) as u8);
                    Color32::from_rgb(x, y, z)
                };
                q.circle_filled(p, if paint { 5. } else { 2.7 }, c);
                if paint && brush.dot == i {
                    q.circle_stroke(p, 9., (1.5, Color32::WHITE));
                }
            }
            for (j, bone) in r.joints.iter().enumerate() {
                let pos = pane.joints[j];
                let c = if !original
                    && !paint
                    && b.mapping
                        .as_ref()
                        .is_some_and(|m| m.rows[j].confidence < 80)
                {
                    GOLD
                } else {
                    color
                };
                if let Some(k) = bone.parent {
                    q.line_segment([pane.joints[k], pos], (1.65, c.gamma_multiply(0.76)));
                }
                if !paint {
                    q.circle_filled(pos, 4., Color32::from_rgb(19, 30, 44));
                }
                q.circle_stroke(pos, 4., (1.5, c));
            }
            if let Some(&pos) = pane.joints.get(selected) {
                q.circle_stroke(pos, 9., (2., GOLD));
                let label = Bind::capture(r)[selected].name.clone();
                q.text(
                    pos + vec2(10., -9.),
                    Align2::LEFT_BOTTOM,
                    label,
                    FontId::proportional(14.),
                    GOLD,
                );
            }
        };
        if let (Some(a), Some(r)) = (&src, &b.source) {
            render(a, r, true, b.input);
        }
        render(&dst, target, false, b.output);
        if let (Some(a), Some(m)) = (&src, &b.mapping) {
            if b.wire
                && let Some(p) = mouse
            {
                painter.line_segment([a.joints[b.input], p], (2., GOLD));
            } else if let Some(row) = m.rows.get(b.output) {
                for e in &row.drivers {
                    let line = [a.joints[e.joint], dst.joints[b.output]];
                    painter.add(egui::Shape::dashed_line(&line, (1.5, GOLD), 6., 5.));
                }
            }
        }
        let help = if paint {
            "Alt 点关节选择　·　热度表示影响强度"
        } else if b.overlay {
            "重叠对照　·　Alt 点选目标"
        } else {
            "拖动空白处旋转　·　滚轮缩放　·　金色为待确认关节"
        };
        painter.text(
            res.rect.center_bottom() - vec2(0., 14.),
            Align2::CENTER_BOTTOM,
            help,
            FontId::proportional(13.),
            DIM,
        );
        if paint
            && brush.enabled
            && res.hovered()
            && let Some(p) = mouse
        {
            painter.circle_stroke(p, brush.radius as f32, (1.3, Color32::WHITE));
        }
    }
}

impl Studio {
    pub(in crate::studio) fn adapt_lane(&mut self, ui: &mut Ui, height: f32, d: u32) {
        let Some(r) = self.rig_current() else {
            ui.label("从右侧选择骨架");
            return;
        };
        let b = &self.rig.bench;
        let (rect, resp) = ui.allocate_exact_size(
            vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        let p = ui.painter_at(rect);
        let left = rect.left() + 106.;
        let width = (rect.right() - left - 8.).max(1.);
        let last = (d - 1).max(1) as f32;
        let x = |k: u32| left + width * (k as f32 / last);
        for (row, (name, rig, i, color)) in [
            ("源", b.source.as_ref(), b.input, ICE),
            ("目标", Some(&r), b.output, MINT),
        ]
        .into_iter()
        .enumerate()
        {
            let y = rect.top() + 15. + row as f32 * 27.;
            let Some(a) = rig.and_then(|r| r.animation.as_ref()) else {
                continue;
            };
            let Some(part) = a.parts.get(i) else { continue };
            p.text(
                egui::pos2(left - 8., y),
                Align2::RIGHT_CENTER,
                format!("{name}  {}", part.name),
                FontId::proportional(13.),
                color,
            );
            p.line_segment(
                [egui::pos2(left, y), egui::pos2(left + width, y)],
                (1., Color32::from_gray(74)),
            );
            for g in &a.take.targets {
                if g.tip == i || g.base == i {
                    p.line_segment(
                        [
                            egui::pos2(x(g.start), y + 6.),
                            egui::pos2(x(g.end - 1), y + 6.),
                        ],
                        (2., GOLD),
                    );
                }
            }
            for key in &a.take.tracks[i] {
                p.line_segment(
                    [
                        egui::pos2(x(key.tick), y - 4.),
                        egui::pos2(x(key.tick), y + 4.),
                    ],
                    (2., color),
                );
            }
        }
        p.line_segment(
            [
                egui::pos2(x(self.tick), rect.top()),
                egui::pos2(x(self.tick), rect.bottom()),
            ],
            (2., GOLD),
        );
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.jump((((pos.x - left) / width).clamp(0., 1.) * last).round() as u32);
        }
    }
}
