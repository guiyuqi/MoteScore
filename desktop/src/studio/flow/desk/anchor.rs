use super::*;
use egui::Pos2;
use mcfx::anchor::{Binding, Heading, Origin};

pub(in crate::studio::flow) fn binding_ui(ui: &mut Ui, b: &mut Binding, end: u32, link: bool) {
    if link {
        ui.colored_label(MINT, "连线持续跟随两端");
    } else {
        ui.colored_label(DIM, "原点");
        choice(
            ui,
            &mut b.origin,
            &[(Origin::Caster, "施法者"), (Origin::Target, "目标")],
        );
        ui.colored_label(DIM, "水平方向");
        if b.origin == Origin::Target {
            if b.heading == Heading::Target {
                b.heading = Heading::World;
            }
            choice(
                ui,
                &mut b.heading,
                &[(Heading::Caster, "实体朝向"), (Heading::World, "世界 +Z")],
            );
        } else {
            choice(
                ui,
                &mut b.heading,
                &[
                    (Heading::Caster, "实体朝向"),
                    (Heading::Target, "瞄准目标"),
                    (Heading::World, "世界 +Z"),
                ],
            );
        }
        ui.colored_label(DIM, "追踪方式");
        let mut kind = match b.lock {
            None => 0,
            Some(0) => 1,
            _ => 2,
        };
        choice(
            ui,
            &mut kind,
            &[(0, "持续"), (1, "起手固定"), (2, "先追后锁")],
        );
        b.lock = match kind {
            0 => None,
            1 => Some(0),
            _ => Some(
                b.lock
                    .filter(|&v| v > 0)
                    .unwrap_or(end * 2 / 3)
                    .clamp(1, end.max(1)),
            ),
        };
        if let Some(t) = &mut b.lock
            && *t != 0
        {
            slider(ui, "锁定时刻", t, 1, end.max(1), " t");
        }
    }
    if b.needs_target() {
        ui.horizontal(|ui| {
            ui.label("最大追踪距离");
            ui.add(DragValue::new(&mut b.reach).range(1..=96).suffix(" 格"));
        });
    }
    ui.collapsing("预演路线与转身", |ui| {
        slider(ui, "移动时长", &mut b.travel, 1, 240, " t");
        for (i, n) in ["起始朝向", "结束朝向"].iter().enumerate() {
            slider(ui, n, &mut b.yaw[i], -180, 180, "°");
        }
        for (name, p) in [("施法者", &mut b.caster), ("目标", &mut b.target)] {
            ui.label(name);
            for (i, [x, z]) in p.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(["起", "终"][i]);
                    for (c, v) in [("X", x), ("Z", z)] {
                        ui.label(c);
                        ui.add(DragValue::new(v).speed(0.05).range(-24.0..=24.0));
                    }
                });
            }
        }
    });
}
pub(in crate::studio::flow) fn ground(cam: Camera, rect: Rect, mouse: Pos2) -> Option<[f64; 2]> {
    let plane = cam.plane((mouse - rect.center()) / cam.base(rect));
    let (s, c) = cam.yaw.sin_cos();
    let (u, v) = cam.pitch.sin_cos();
    let ray = [s * v, u, c * v];
    let denom = u - plane[1] / 25.;
    if denom.abs() < 0.025 {
        return None;
    }
    let mut depth = (-cam.target[1] - plane[1]) / denom;
    let scale = (1. - depth / 25.).clamp(0.4, 2.);
    if scale == 0.4 || scale == 2. {
        if u.abs() < 0.025 {
            return None;
        }
        depth = (-cam.target[1] - plane[1] * scale) / u;
    }
    Some([0, 2].map(|j| f64::from(cam.target[j] + plane[j] * scale + ray[j] * depth)))
}
fn point(b: &Binding, i: usize) -> [f32; 3] {
    let [x, z] = if i < 2 { b.caster[i] } else { b.target[i - 2] };
    [x as f32, 0., z as f32]
}
impl Desk {
    pub(super) fn anchors(&mut self, ui: &mut Ui) {
        let r = &mut self.doc;
        let warn = r.warning();
        let end = if warn { r.event() } else { r.end() - 1 };
        let Some(b) = &mut r.binding else {
            ui.label("让这件作品跟随实体，或跟踪一个指定目标。");
            if panels::large(ui, "启用空间锚定", true) {
                r.binding = Some(Binding {
                    lock: None,
                    ..Binding::default()
                });
                r.offset = [0., r.offset[1], 0.];
                r.yaw = 0;
            }
            ui.colored_label(DIM, "会改用实体的水平位置与朝向，保留粒子高度。可撤销。");
            return;
        };
        binding_ui(ui, b, end, r.kind == 7);
        if warn {
            ui.separator();
            let a = r.anchor().unwrap();
            let hit = a.impact.as_ref().unwrap();
            let s = a.bind.sample(hit.tick);
            let yes = hit.contains(s.frame, s.target, 1.);
            ui.horizontal(|ui| {
                ui.colored_label(
                    if yes { AMBER } else { MINT },
                    format!(
                        "{} t   ·   {}",
                        hit.tick,
                        if yes { "预计命中" } else { "预计躲开" }
                    ),
                );
                if ui.button("查看判定").clicked() {
                    self.t = hit.tick;
                    self.playing = false;
                }
            });
            ui.collapsing("命中范围与回调", |ui| {
                ui.label("半径、角度和宽度与「制作 › 形状」同步。");
                slider(ui, "脚下高度差", &mut r.height, 0.1, 8., " 格");
                ui.label("命中函数  ·  @s 为命中对象");
                ui.add(egui::TextEdit::singleline(&mut self.hook).hint_text("命名空间:函数路径"));
                if ui
                    .add_enabled(self.hook.trim() != r.on_hit, Button::new("应用回调"))
                    .clicked()
                {
                    r.on_hit = self.hook.trim().into();
                }
                ui.colored_label(
                    DIM,
                    if r.on_hit.is_empty() {
                        "当前只计数，不造成伤害"
                    } else {
                        &r.on_hit
                    },
                );
            });
        }
        ui.colored_label(DIM, "拖动起点或终点改变路线。拖空白处转动视角。");
        if r.kind < 7 && ui.small_button("解除绑定").clicked() {
            r.binding = None;
            r.on_hit.clear();
            self.hook.clear();
        }
    }
    pub(super) fn handles(&mut self, ui: &Ui, response: &egui::Response) -> bool {
        if self.large || self.multi() || self.job.is_some() || self.confirm.is_some() {
            self.handle = None;
            return false;
        }
        let Some(b) = self.doc.binding.as_ref() else {
            return false;
        };
        let rect = response.rect;
        let hover = ui.input(|i| i.pointer.hover_pos());
        let closest = |p: Pos2| {
            (0..4)
                .map(|i| (i, self.camera.project(rect, point(b, i)).0.distance(p)))
                .filter(|(_, d)| *d <= 14.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|v| v.0)
        };
        if response.hovered() && hover.and_then(closest).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.handle = ui.input(|i| i.pointer.press_origin()).and_then(closest);
        }
        if !response.dragged_by(egui::PointerButton::Primary) {
            self.handle = None;
        }
        let Some(i) = self.handle else {
            return false;
        };
        self.playing = false;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(p) = response
            .interact_pointer_pos()
            .and_then(|p| ground(self.camera, rect, p))
        {
            let before = self.doc.clone();
            let b = self.doc.binding.as_mut().unwrap();
            let pt = if i < 2 {
                &mut b.caster[i]
            } else {
                &mut b.target[i - 2]
            };
            *pt = p.map(|x| (x.clamp(-24., 24.) * 20.).round() / 20.);
            self.record(before);
        }
        true
    }
}
pub(in crate::studio::flow) fn overlay(
    paint: &egui::Painter,
    cam: Camera,
    rect: Rect,
    cast: &mcfx::battle::Cast,
    t: u32,
    edit: bool,
) {
    let Some(a) = cast.anchor.as_ref() else {
        return;
    };
    let offset = cast.offset;
    let scale = cast.scale;
    let s = a.bind.sample(t);
    let project = |p: [f64; 3]| {
        cam.project(rect, std::array::from_fn(|j| (offset[j] + p[j]) as f32))
            .0
    };
    if edit {
        for (i, color) in [(0, MINT), (2, AMBER)] {
            let [from, to] = [i, i + 1].map(|k| project(point(&a.bind, k).map(f64::from)));
            paint.extend(egui::Shape::dashed_line(
                &[from, to],
                (1.5, color.gamma_multiply(0.78)),
                6.,
                5.,
            ));
            for (p, name) in [(from, "起"), (to, "终")] {
                paint.circle(p, 7., DEEP, (2., color));
                paint.text(
                    p + vec2(0., 12.),
                    Align2::CENTER_TOP,
                    name,
                    FontId::proportional(13.),
                    color,
                );
            }
        }
    }
    let src = project(s.caster.pos);
    let dst = project(s.target);
    let center = project(s.frame.pos);
    if let Some(hit) = &a.impact {
        let edge = (0..160)
            .map(|i| {
                project(
                    s.frame
                        .world(hit.region.edge(i as f64 / 160.).map(|x| x * scale)),
                )
            })
            .collect::<Vec<_>>();
        let shade = if s.locked {
            Color32::from_rgb(142, 188, 255)
        } else {
            AMBER
        };
        paint.add(egui::Shape::closed_line(
            edge,
            (if edit { 1.6 } else { 0.9 }, shade),
        ));
        paint.circle_stroke(center, 5., (1.5, shade));
        if edit && t >= hit.tick {
            let at = a.bind.sample(hit.tick);
            let yes = hit.contains(at.frame, at.target, scale);
            let text = if yes { "命中" } else { "躲开" };
            paint.text(
                dst - vec2(0., 58.),
                Align2::CENTER_BOTTOM,
                text,
                FontId::proportional(19.),
                if yes { AMBER } else { MINT },
            );
        }
    }
    if a.bind.needs_target() && !s.locked {
        paint.extend(egui::Shape::dashed_line(&[src, dst], (1., DIM), 4., 6.));
    }
    if edit {
        paint.arrow(
            src,
            project(s.caster.world([0., 0., 1.25])) - src,
            (2., MINT),
        );
    }
    for (pos, feet, color) in [(s.caster.pos, src, MINT), (s.target, dst, AMBER)] {
        let head = project([pos[0], pos[1] + if edit { 0.85 } else { 0.35 }, pos[2]]);
        let k = if edit { 6. } else { 3. };
        paint.circle_filled(feet, k, color);
        paint.line_segment([feet, head], (k * 0.7, color));
        paint.circle(head, k, DEEP, (2., color));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floor_roundtrip() {
        let rect = Rect::from_min_size(pos2(32., 56.), vec2(900., 520.));
        for pitch in [0.6, 1.3, -0.45] {
            let cam = Camera {
                pitch,
                yaw: 1.4,
                zoom: 1.,
                target: [2., 1., -0.4],
            };
            for p in [[1., 0., 3.], [-2., 0., -3.], [15., 0., -5.]] {
                let [x, z] = ground(cam, rect, cam.project(rect, p).0).unwrap();
                assert!((x - p[0] as f64).abs() < 1e-4 && (z - p[2] as f64).abs() < 1e-4);
            }
        }
    }
}
