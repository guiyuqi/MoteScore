use super::*;
use crate::view::{AXES, COLORS, V, add, scale};
pub(super) struct Drag {
    i: usize,
    initial: Clip,
    screen: Pos2,
    unit: f32,
    mode: Handle,
    camera: Camera,
}
enum Handle {
    Center,
    Axis(V, Vec2),
    Rotate,
    Scale,
}
impl Drag {
    fn apply(&self, p: Pos2) -> Clip {
        let mut c = self.initial.clone();
        let d = p - self.screen;
        let shift = match self.mode {
            Handle::Center => self.camera.plane(d / self.unit),
            Handle::Axis(axis, delta) => scale(axis, d.dot(delta) / delta.length_sq().max(0.001)),
            Handle::Rotate => {
                c.rotation_deg[1] = (c.rotation_deg[1] + d.x as f64).clamp(-1e5, 1e5);
                [0.; 3]
            }
            Handle::Scale => {
                c.scale = (c.scale * (d.x as f64 / 110.).exp()).clamp(0.01, 100.);
                [0.; 3]
            }
        };
        c.offset = std::array::from_fn(|i| (c.offset[i] + shift[i] as f64).clamp(-1e5, 1e5));
        c
    }
}
impl Flow {
    pub(super) fn paint_particles(&mut self, ui: &Ui, rect: Rect) {
        match self.simulation.playback(
            self.lab
                .solo
                .as_ref()
                .or(self.listen.preview.as_ref())
                .unwrap_or(&self.doc),
            &self.lib,
            (self.tick, &self.stage.history),
            self.viewer(),
            if self.lab.stress {
                self.doc.budget.instances
            } else {
                1
            },
        ) {
            Ok(()) => {
                let atlas = &self
                    .textures
                    .get_or_insert_with(|| render::Materials::new(ui.ctx()))
                    .atlas;
                self.simulation.paint(ui, rect, self.camera, atlas);
                if self.simulation.limited {
                    ui.painter_at(rect).text(
                        rect.left_top() + vec2(18., 18.),
                        Align2::LEFT_TOP,
                        "达到预览容量，部分粒子已隐藏",
                        FontId::proportional(14.),
                        AMBER,
                    );
                }
            }
            Err(e) => {
                ui.painter_at(rect).text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    e.to_string(),
                    FontId::proportional(14.),
                    AMBER,
                );
            }
        }
    }
    fn handles(&mut self, ui: &Ui, rect: Rect, response: &egui::Response) {
        let i = self.selected;
        if i >= self.doc.clips.len() {
            return;
        }
        let paint = ui.painter_at(rect);
        let c = &self.doc.clips[i];
        let point = c.offset.map(|x| x as f32);
        let (center, unit) = self.camera.project(rect, point);
        let pointer = ui.input(|v| v.pointer.press_origin());
        let hit = |pos: Pos2| pointer.is_some_and(|p| pos.distance(p) < 11.);
        let mut handle = None;
        for (j, c) in self.doc.clips.iter().enumerate() {
            if j == i || !c.enabled {
                continue;
            }
            let p = self.camera.project(rect, c.offset.map(|x| x as f32)).0;
            if p.distance(center) > 19. {
                paint.circle_filled(p, 7., DEEP);
                paint.circle_stroke(p, 7., (1.5, hue(j)));
                paint.text(
                    p + vec2(10., 0.),
                    Align2::LEFT_CENTER,
                    format!("{:02}", j + 1),
                    FontId::proportional(13.),
                    hue(j),
                );
                if response.clicked()
                    && response
                        .interact_pointer_pos()
                        .is_some_and(|v| v.distance(p) <= 12.)
                {
                    self.selected = j;
                }
            }
        }
        for (k, axis) in AXES.iter().enumerate() {
            let delta = self.camera.project(rect, add(point, *axis)).0 - center;
            if delta.length() < unit * 0.1 {
                continue;
            }
            let end = center + delta.normalized() * 68.;
            paint.line_segment([center, end], (2.5, COLORS[k]));
            paint.circle_filled(end, 5.5, COLORS[k]);
            paint.text(
                end + delta.normalized() * 14.,
                Align2::CENTER_CENTER,
                ["X", "Y", "Z"][k],
                FontId::proportional(14.),
                COLORS[k],
            );
            if hit(end) {
                handle = Some(Handle::Axis(*axis, delta));
            }
        }
        for (n, text) in ["转", "缩"].iter().enumerate() {
            let pos = center + vec2(41. + n as f32 * 32., -38.);
            paint.circle_filled(pos, 12., INK);
            paint.circle_stroke(pos, 12., (1., MINT));
            paint.text(
                pos,
                Align2::CENTER_CENTER,
                *text,
                FontId::proportional(13.),
                MINT,
            );
            if hit(pos) {
                handle = Some(if n == 0 {
                    Handle::Rotate
                } else {
                    Handle::Scale
                });
            }
        }
        paint.circle_filled(center, 8., DEEP);
        paint.circle_stroke(center, 8., (2., hue(i)));
        paint.circle_filled(center, 3., Color32::WHITE);
        if hit(center) {
            handle = Some(Handle::Center);
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let (Some(screen), Some(mode)) = (pointer, handle)
        {
            self.drag = Some(Drag {
                i,
                initial: c.clone(),
                screen,
                unit,
                mode,
                camera: self.camera,
            });
            self.running = false;
        }
        if let Some(d) = &self.drag
            && d.i == self.selected
            && let Some(p) = response.interact_pointer_pos()
        {
            self.doc.clips[d.i] = d.apply(p);
        }
    }
    pub(super) fn viewport(&mut self, ui: &mut Ui, invert: bool, render: bool) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if render {
            self.camera.navigate(&response, invert);
            if self.lab.compare {
                self.paint_pair(ui, rect);
            } else {
                self.paint_particles(ui, rect);
            }
            return;
        }
        let paint = ui.painter_at(rect);
        let preview = self.listen.preview.as_ref().unwrap_or(&self.doc);
        let active = preview
            .clips
            .iter()
            .filter(|c| {
                c.local(self.tick).is_some()
                    && self
                        .stage
                        .history
                        .front()
                        .cloned()
                        .unwrap_or_else(|| preview.runtime.cursor())
                        .active(&preview.runtime, c)
            })
            .count();
        match self.camera.arrangement(
            ui,
            rect,
            preview,
            &self.lib,
            (self.tick, &self.stage.history),
            self.viewer(),
        ) {
            Ok(true) => {
                paint.text(
                    rect.center_top() + vec2(0., 15.),
                    Align2::CENTER_TOP,
                    "部分残影已截断",
                    FontId::proportional(12.),
                    AMBER,
                );
            }
            Err(e) => self.error = Some(e.to_string()),
            _ => {}
        }
        if self.step == Step::Review && self.lab.tab == 2 {
            self.observer_handles(ui, rect, &response);
        }
        if self.step == Step::Place {
            self.handles(ui, rect, &response);
        }
        if self.drag.is_none() && self.lab.drag.is_none() {
            self.camera.navigate(&response, invert);
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
        let font = FontId::proportional(14.);
        if self.doc.clips.is_empty() {
            paint.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "在右侧点选效果，开始第一条轨道",
                FontId::proportional(18.),
                PAPER,
            );
        } else {
            let title = if self.listen.active() {
                format!("{}  ·  仅试听", self.listen.status())
            } else {
                "联合预览".to_string()
            };
            paint.text(
                rect.left_top() + vec2(16., 15.),
                Align2::LEFT_TOP,
                format!("{title}   /   {active} 个片段播放中"),
                font.clone(),
                MINT,
            );
            if self.step == Step::Place
                && let Some(c) = self.doc.clips.get(self.selected)
            {
                let msg = if c.local(self.tick).is_some() {
                    "拖中心移动，拖轴端点约束方向，左右拖动「转」「缩」"
                } else {
                    "当前时刻未播放所选轨道，点右侧「定位」查看"
                };
                paint.text(
                    rect.left_bottom() + vec2(16., -14.),
                    Align2::LEFT_BOTTOM,
                    msg,
                    font,
                    DIM,
                );
            } else {
                paint.text(
                    rect.left_bottom() + vec2(16., -14.),
                    Align2::LEFT_BOTTOM,
                    "几何预览    ·    空格播放    ·    F6 查看粒子运动",
                    font,
                    DIM,
                );
            }
        }
    }
}
