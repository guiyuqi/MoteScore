use super::*;
use crate::view::Camera;
use focus::{Report, Stats};
fn capture(cam: Camera, id: usize) -> View {
    let (y, z) = cam.pitch.sin_cos();
    let (x, w) = cam.yaw.sin_cos();
    let direction = [x * z, y, w * z];
    let target = cam.target.map(f64::from);
    let fov = (2. * (4. / (25. * f64::from(cam.zoom))).atan())
        .to_degrees()
        .clamp(10., 150.);
    let distance = 4. / (f64::from(cam.zoom) * (fov * 0.5).to_radians().tan());
    View {
        name: format!("自定义 {id}"),
        eye: std::array::from_fn(|i| target[i] + direction[i] as f64 * distance),
        target,
        fov,
        aspect: 16. / 9.,
    }
}
fn xyz(ui: &mut Ui, label: &str, p: &mut [f64; 3]) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (n, v) in ["X ", "Y ", "Z "].into_iter().zip(p.iter_mut()) {
            ui.add_sized(
                [77., 22.],
                DragValue::new(v).speed(0.02).prefix(n).max_decimals(3),
            );
        }
    });
}
pub(super) fn worst(stats: &[Stats], clip: bool) -> Option<usize> {
    let val = |s: &Stats| if clip { s.clipped as f64 } else { s.risk };
    stats
        .iter()
        .enumerate()
        .filter(|(_, s)| val(s) > 0.)
        .max_by(|(i, a), (j, b)| val(a).total_cmp(&val(b)).then(j.cmp(i)))
        .map(|(i, _)| i)
}
pub(super) fn heatbar(ui: &mut Ui, stats: &[Stats], tick: u32) -> Option<u32> {
    if stats.is_empty() {
        return None;
    }
    let (r, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 15.),
        egui::Sense::click_and_drag(),
    );
    let paint = ui.painter_at(r);
    paint.rect_filled(r, 2., Color32::from_rgb(28, 41, 57));
    let w = r.width().max(1.);
    let x = |i: usize| r.left() + w * i as f32 / stats.len() as f32;
    // Reduce per horizontal bucket with a max so a single bad frame survives.
    let step = stats.len().div_ceil(w.ceil() as usize);
    for (i, range) in stats.chunks(step).enumerate() {
        let risk = range.iter().map(|s| s.risk).fold(0., f64::max) as f32;
        let mut b = Rect::from_x_y_ranges(x(i * step)..=x((i + 1) * step), r.y_range());
        if range.iter().any(|s| s.subject > 0) {
            let color = if risk > 0. {
                Color32::from_rgb(255, 121, 100).gamma_multiply(0.35 + 0.65 * risk.sqrt())
            } else {
                MINT.gamma_multiply(0.35)
            };
            paint.rect_filled(b, 0., color);
        }
        if range.iter().any(|s| s.clipped > 0) {
            b.max.y = b.top() + 4.;
            paint.rect_filled(b, 0., Color32::GOLD);
        }
    }
    paint.vline(x(tick as usize), r.y_range(), (1.5, Color32::WHITE));
    let i = (((resp.interact_pointer_pos().or_else(|| resp.hover_pos())?.x - r.left()) / w
        * stats.len() as f32) as usize)
        .min(stats.len() - 1);
    let seek = resp.clicked() || resp.dragged();
    resp.on_hover_text(format!(
        "第 {i} 刻 · 遮挡风险 {:.1}% · 出画 {} 点",
        stats[i].risk * 100.,
        stats[i].clipped
    ));
    seek.then_some(i as u32)
}
impl Panel {
    pub(super) fn lenses(
        &mut self,
        ui: &mut Ui,
        p: &mut Program,
        camera: Camera,
        report: Option<&Report>,
        tick: u32,
    ) -> Option<u32> {
        let mut seek = None;
        ui.small("红色为遮挡风险，金线为主体出画。点击热条或极值定位。");
        for (i, v) in p.views.iter().enumerate() {
            ui.push_id(i, |ui| {
                let row = report.and_then(|r| r.views.get(i));
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [80., 19.],
                            egui::Button::selectable(self.view == i, &v.name).truncate(),
                        )
                        .clicked()
                    {
                        self.view = i;
                    }
                    if let Some(s) = row {
                        for clip in [false, true] {
                            if let Some(t) = worst(s, clip) {
                                let label = if clip {
                                    format!("出画 {t}t")
                                } else {
                                    format!("遮挡 {t}t")
                                };
                                if ui.small_button(label).clicked() {
                                    self.view = i;
                                    seek = Some(t as u32);
                                }
                            } else {
                                ui.small(if clip { "无出画" } else { "无重叠" });
                            }
                        }
                    }
                });
                if let Some(s) = row
                    && let Some(t) = heatbar(ui, s, tick)
                {
                    self.view = i;
                    seek = Some(t);
                }
            });
        }
        if let Some(s) = report
            .and_then(|r| r.views.get(self.view))
            .and_then(|s| s.get(tick as usize))
        {
            ui.colored_label(
                MINT,
                format!(
                    "第 {tick} 刻  ·  风险 {:.1}%  ·  余辉 {:.1}%",
                    s.risk * 100.,
                    s.glow * 100.
                ),
            );
            if !s.blocker.is_empty() {
                ui.small(format!("遮挡源  {}", s.blocker));
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            if hit(
                ui.add_enabled(p.views.len() < 8, egui::Button::new("记录当前角度")),
                "记录当前角度",
            ) {
                self.view = p.views.len();
                p.views.push(capture(camera, self.view + 1));
            }
            if ui
                .add_enabled(p.views.len() > 1, egui::Button::new("删除机位"))
                .clicked()
            {
                p.views.remove(self.view);
                self.view = self.view.min(p.views.len() - 1);
            }
        });
        let i = self.view;
        ui.collapsing("精调机位", |ui| {
            let v = &mut p.views[i];
            ui.label("名称");
            ui.add(egui::TextEdit::singleline(&mut v.name).char_limit(16));
            xyz(ui, "眼睛位置", &mut v.eye);
            xyz(ui, "瞄准位置", &mut v.target);
            ui.horizontal(|ui| {
                ui.add(
                    DragValue::new(&mut v.fov)
                        .range(10.0..=150.)
                        .prefix("视角 ")
                        .suffix("°")
                        .speed(0.1),
                );
                ui.add(
                    DragValue::new(&mut v.aspect)
                        .range(0.2..=5.)
                        .prefix("宽高比 ")
                        .speed(0.01),
                );
            });
            if ui.button("恢复四个默认机位").clicked() {
                p.views = Program::default().views;
                self.view = 0;
            }
        });
        seek
    }
}
