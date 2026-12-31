use super::*;
use egui::{DragValue, Key, Slider};
use std::ops::RangeInclusive;

fn axis(ui: &mut Ui, label: &str, axis: &mut f64, bounds: RangeInclusive<f64>) {
    ui.label(label);
    ui.add(
        DragValue::new(axis)
            .range(bounds)
            .clamp_existing_to_range(false)
            .speed(0.02)
            .max_decimals(3),
    );
}

pub(super) fn scalar(ui: &mut Ui, name: &str, value: &mut f64, range: RangeInclusive<f64>) {
    hit(
        ui.add(
            Slider::new(value, range)
                .text(name)
                .max_decimals(3)
                .clamping(egui::SliderClamping::Edits),
        ),
        &format!("书写{name}"),
    );
}

fn shape(panel: &mut Panel, app: &mut Studio, ui: &mut Ui, s: &mut Stroke) {
    if panel.mode == Mode::Draw {
        ui.colored_label(DIM, "在视口拖动落笔 · Shift 拉直");
        ui.horizontal_wrapped(|ui| {
            for (plane, name) in [
                (Plane::View, "视角"),
                (Plane::Local(1), "XZ"),
                (Plane::Local(2), "XY"),
                (Plane::Local(0), "YZ"),
                (Plane::Surface, "曲面"),
            ] {
                if hit(
                    ui.selectable_value(&mut panel.plane, plane, name),
                    &format!("笔触面{name}"),
                ) && let Plane::Local(axis) = plane
                {
                    app.camera.pitch = if axis == 1 {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        0.
                    };
                    app.camera.yaw = if axis == 0 {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        0.
                    };
                }
            }
        });
        if panel.plane == Plane::Surface {
            ui.small("沿当前可见曲面落笔，记录当前姿态。随形动画可用「绘色」的描线工具。");
        } else {
            ui.horizontal(|ui| {
                ui.label(if panel.plane == Plane::View {
                    "视角纵深"
                } else {
                    "平面偏移"
                });
                ui.add(
                    DragValue::new(&mut panel.elevation)
                        .range(-128.0..=128.)
                        .speed(0.03)
                        .suffix(" 格"),
                );
            });
        }
        ui.horizontal(|ui| {
            ui.label("镜像");
            for (axis, name) in [(None, "关"), (Some(0), "X"), (Some(1), "Y"), (Some(2), "Z")] {
                hit(
                    ui.selectable_value(&mut panel.mirror, axis, name),
                    &format!("同步镜像{name}"),
                );
            }
        });
        ui.add(
            Slider::new(&mut panel.simplify, 0.25..=10.)
                .text("简化")
                .suffix(" px"),
        );
    } else {
        let count = s.points.len();
        panel.point = panel.point.min(count - 1);
        ui.horizontal(|ui| {
            if button(ui, "前一点") {
                panel.point = (panel.point + count - 1) % count
            }
            ui.label(format!("{}/{}", panel.point + 1, count));
            if button(ui, "后一点") {
                panel.point = (panel.point + 1) % count
            }
            if hit(
                ui.add_enabled(count > minimum(s), egui::Button::new("删点")),
                "笔触删点",
            ) {
                s.points.remove(panel.point);
                panel.point = panel.point.min(count - 2);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (v, label) in s.points[panel.point].iter_mut().zip(["X", "Y", "Z"]) {
                axis(ui, label, v, -1e5..=1e5);
            }
        });
        ui.small("拖点修线 · Shift 拖点改纵深 · 双击控制线加点 · Alt 拖线复制");
        if s.rig.is_some() || s.wind.vector != [0.; 3] {
            ui.colored_label(GOLD, "正在编辑静止形状，播放时隐藏控制线");
        }
        ui.horizontal(|ui| {
            if button(ui, "沿 X 翻转") {
                flip(s, 0)
            }
            if button(ui, "沿 Y 翻转") {
                flip(s, 1)
            }
            if button(ui, "沿 Z 翻转") {
                flip(s, 2)
            }
        });
    }
    ui.separator();
    scalar(ui, "平滑", &mut s.smooth, 0.0..=1.);
    ui.horizontal(|ui| {
        if hit(
            ui.add_enabled(
                s.points.is_empty() || s.points.len() > 2,
                egui::Checkbox::new(&mut s.closed, "闭合"),
            ),
            "笔触闭合",
        ) && !s.closed
        {
            s.fill = false;
        }
        hit(
            ui.add_enabled(s.closed, egui::Checkbox::new(&mut s.fill, "填充")),
            "笔触填充",
        );
    });
    budget(ui, s);
    ui.horizontal(|ui| {
        ui.label("画笔");
        let chosen = if s.style.name.is_empty() {
            "自定"
        } else {
            &s.style.name
        };
        egui::ComboBox::from_id_salt("pen_style")
            .width(120.)
            .selected_text(chosen)
            .show_ui(ui, |ui| {
                for (name, preset) in mcfx::effect::stroke::presets() {
                    if ui.selectable_label(preset == s.style, name).clicked() {
                        s.style = preset;
                        panel.key = 0;
                    }
                }
            });
        if ui.button("更多").clicked() {
            panel.page = Page::Asset;
        }
    });
    ui.separator();
    let max_width = s.style.width.iter().map(|k| k.1).fold(0., f64::max);
    let mut width = max_width;
    hit(
        ui.add(
            Slider::new(&mut width, 0.0..=2.)
                .text("全宽")
                .suffix(" 格")
                .clamping(egui::SliderClamping::Edits)
                .max_decimals(3),
        ),
        "笔触全宽",
    );
    if width != max_width {
        resize(&mut s.style, width)
    }
    ui.small("按 [ 或 ] 调整宽度 · 在「笔形」中调整提按曲线");
    ui.collapsing("保护弧长位置", |ui| {
        scalar(ui, "行程", &mut panel.protect, 0.0..=1.);
        let have = s
            .protect
            .iter()
            .any(|&t| (t - panel.protect).abs() < 0.0001);
        if ui
            .add_enabled(!have && s.protect.len() < 64, egui::Button::new("保护这里"))
            .clicked()
        {
            s.protect.push(panel.protect);
            s.protect.sort_by(f64::total_cmp);
        }
        ui.horizontal_wrapped(|ui| {
            s.protect
                .retain(|t| !ui.small_button(format!("{:.1}% ×", 100. * t)).clicked())
        });
        if s.protect.len() + minimum(s) + s.write.tip > s.count {
            ui.colored_label(GOLD, "采样预算可能不足以保留全部保护位置");
        }
    });
}

pub(super) fn budget(ui: &mut Ui, s: &mut Stroke) {
    clamp_count(s);
    ui.horizontal(|ui| {
        ui.label("每刻上限");
        let min = reserved(s);
        let range = min..=limit(s);
        hit(
            ui.add(DragValue::new(&mut s.count).range(range).suffix(" 点"))
                .on_hover_text(format!("端点、保护点和笔尖共需至少 {min} 点。")),
            "落笔预算",
        );
        ui.small("含笔尖");
    });
}

fn resize(style: &mut Style, width: f64) {
    let max = style.width.iter().map(|k| k.1).fold(0., f64::max);
    if max < 1e-9 {
        style.width = vec![(0., width), (1., width)];
    } else {
        for k in &mut style.width {
            k.1 = (k.1 / max * width).clamp(0., 32.);
        }
    }
}

fn write(panel: &mut Panel, app: &mut Studio, ui: &mut Ui, s: &mut Stroke, duration: u32) {
    let min = minimum(s);
    let w = &mut s.write;
    ui.horizontal(|ui| {
        for (direction, title) in [
            (Direction::Forward, "正向"),
            (Direction::Reverse, "反向"),
            (Direction::Center, "两端展开"),
        ] {
            hit(
                ui.selectable_value(&mut w.direction, direction, title),
                &format!("书写{title}"),
            );
        }
    });
    ui.horizontal(|ui| {
        if button(ui, "从此刻起笔") {
            w.start = app.tick
        }
        if button(ui, "定位收笔") {
            app.jump((w.start + w.duration).min(duration - 1));
        }
    });
    egui::Grid::new("pen_schedule")
        .num_columns(4)
        .show(ui, |ui| {
            for (i, (name, v, last)) in [
                ("起笔", &mut w.start, duration - 1),
                ("书写", &mut w.duration, 72000),
                ("驻留", &mut w.hold, 72000),
                ("消散", &mut w.fade, 72000),
            ]
            .into_iter()
            .enumerate()
            {
                ui.label(name);
                hit(
                    ui.add(
                        DragValue::new(v)
                            .range(0..=last)
                            .clamp_existing_to_range(false)
                            .suffix(" t"),
                    ),
                    &format!("书写时长{name}"),
                );
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    if w.start + w.duration + w.hold + w.fade >= duration {
        ui.colored_label(GOLD, "片段结束时仍有未完成的阶段");
    }
    ui.small("书写 0 刻立即显现。驻留和消散均为 0 时一直保留。");
    scalar(ui, "缓动", &mut w.ease, 0.0..=1.);
    scalar(ui, "笔锋高光", &mut w.glow, 0.0..=1.);
    ui.add(Slider::new(&mut w.tip, 0..=(s.count - min).min(16)).text("笔尖点数"));
    if panel.mode == Mode::Edit {
        ui.separator();
        ui.small("将各层的起笔时间按图层顺序错开");
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut panel.stagger)
                    .range(1..=duration)
                    .suffix(" t"),
            );
            if button(ui, "依次起笔") {
                let rows = app.doc["emitters"].as_array_mut().unwrap();
                let count = rows
                    .iter()
                    .filter(|row| row["source"]["kind"] == KIND)
                    .count();
                if app.tick + panel.stagger * (count as u32 - 1) >= duration {
                    app.message = "错峰后有笔触超出时间轴，请将播放头前移或缩短间隔".into();
                } else {
                    for (n, (i, row)) in rows
                        .iter_mut()
                        .enumerate()
                        .filter(|(_, r)| r["source"]["kind"] == KIND)
                        .enumerate()
                    {
                        let start = app.tick + panel.stagger * n as u32;
                        let mut next = lane::read(row);
                        next.start = start;
                        lane::retime(row, &next, duration);
                        if app.selected == i {
                            w.start = start
                        }
                    }
                    app.running = false;
                }
            }
        });
    }
    ui.separator();
    ui.label("随风摆动");
    ui.horizontal_wrapped(|ui| {
        for (v, label) in s.wind.vector.iter_mut().zip(["X", "Y", "Z"]) {
            axis(ui, label, v, -32.0..=32.);
        }
    });
    ui.horizontal(|ui| {
        ui.label("周期");
        ui.add(
            DragValue::new(&mut s.wind.period)
                .range(2..=72000)
                .suffix(" t"),
        );
        ui.label("相位");
        ui.add(
            DragValue::new(&mut s.wind.phase)
                .range(-100.0..=100.)
                .speed(0.01)
                .suffix(" 周"),
        );
    });
}

// Handle extremely close nodes from imported documents without inverting a range.
fn bound<T>(keys: &[(f64, T)], i: usize, x: f64) -> f64 {
    let at = keys[i].0;
    let min = if i == 0 {
        0.
    } else {
        (keys[i - 1].0 + 0.001).min(at)
    };
    let max = keys.get(i + 1).map_or(1., |k| (k.0 - 0.001).max(at));
    x.clamp(min, max)
}
fn insert<T>(keys: &mut Vec<(f64, T)>, key: &mut usize, u: f64, v: T) {
    if keys.len() >= 64 {
        return;
    }
    if let Some(i) = keys.iter().position(|k| (k.0 - u).abs() < 0.001) {
        *key = i;
        return;
    }
    *key = keys.partition_point(|k| k.0 < u);
    keys.insert(*key, (u, v));
}
fn range<T>(ui: &mut Ui, keys: &mut Vec<(f64, T)>, key: &mut usize) -> bool {
    *key = (*key).min(keys.len().saturating_sub(1));
    if keys.is_empty() {
        ui.small("点击图中空白处添加节点");
        return false;
    }
    let i = *key;
    ui.horizontal(|ui| {
        ui.label(format!("{}/{}", i + 1, keys.len()));
        if ui.small_button("‹").clicked() {
            *key = i.saturating_sub(1)
        }
        if ui.small_button("›").clicked() {
            *key = (i + 1).min(keys.len() - 1)
        }
        let mut t = keys[i].0 * 100.;
        if ui
            .add(
                DragValue::new(&mut t)
                    .range(0.0..=100.)
                    .speed(0.1)
                    .suffix(" %"),
            )
            .changed()
        {
            keys[i].0 = bound(keys, i, t / 100.);
        }
        if button(ui, "删键") {
            keys.remove(i);
            *key = (*key).min(keys.len().saturating_sub(1));
        }
    });
    !keys.is_empty()
}
fn tint(c: Point) -> Color32 {
    let [r, g, b] = c.map(|a| (a * 255.).round() as u8);
    Color32::from_rgb(r, g, b)
}

fn graph(ui: &mut Ui, height: f32) -> (Response, Rect) {
    let (r, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click_and_drag(),
    );
    hit(response.clone(), "笔形曲线画布");
    ui.painter().rect_filled(r, 4., INK);
    let r = r.shrink(7.);
    for i in 0..=4 {
        let x = egui::lerp(r.x_range(), i as f32 / 4.);
        ui.painter()
            .vline(x, r.y_range(), (1., Color32::from_gray(48)));
    }
    (response, r)
}

fn profile(ui: &mut Ui, keys: &mut Vec<(f64, f64)>, key: &mut usize, lo: f64, hi: f64, span: f64) {
    *key = (*key).min(keys.len().saturating_sub(1));
    let (r, b) = graph(ui, 105.);
    let axis = r.id.with("span");
    let inferred = span
        .max(keys.iter().map(|k| k.1).fold(0., f64::max) * 1.12)
        .min(hi);
    let max = if r.dragged() && !r.drag_started() {
        ui.data(|d| d.get_temp::<f64>(axis)).unwrap_or(inferred)
    } else {
        ui.data_mut(|d| d.insert_temp(axis, inferred));
        inferred
    };
    let point = |(x, y): (f64, f64)| {
        egui::pos2(
            b.left() + b.width() * x as f32,
            b.bottom() - b.height() * ((y - lo) / (max - lo)) as f32,
        )
    };
    let mut line = keys.iter().map(|&k| point(k)).collect::<Vec<_>>();
    if let Some(&p) = line.first() {
        line.insert(0, egui::pos2(b.left(), p.y));
        line.push(egui::pos2(b.right(), line.last().unwrap().y));
        ui.painter().add(egui::Shape::line(line, (1.6, MINT)));
    }
    for (i, &q) in keys.iter().enumerate() {
        ui.painter().circle_filled(
            point(q),
            if i == *key { 4.5 } else { 3.5 },
            if i == *key { GOLD } else { MINT },
        );
    }
    let uv = |p: Pos2| {
        (
            ((p.x - b.left()) / b.width()).clamp(0., 1.) as f64,
            lo + (max - lo) * f64::from(((b.bottom() - p.y) / b.height()).clamp(0., 1.)),
        )
    };
    if (r.clicked() || r.drag_started())
        && let Some(p) = ui
            .input(|i| i.pointer.press_origin())
            .or(r.interact_pointer_pos())
    {
        if let Some(i) = keys.iter().position(|&k| point(k).distance(p) < 9.) {
            *key = i;
        } else {
            let (u, v) = uv(p);
            insert(keys, key, u, v);
        }
    }
    if r.dragged()
        && *key < keys.len()
        && let Some(p) = r.interact_pointer_pos()
    {
        let (x, y) = uv(p);
        keys[*key] = (bound(keys, *key, x), y);
    }
    if range(ui, keys, key) {
        ui.add(
            Slider::new(&mut keys[*key].1, lo..=hi)
                .max_decimals(3)
                .clamping(egui::SliderClamping::Edits)
                .text("数值"),
        );
    }
}
fn color_graph(ui: &mut Ui, keys: &mut Vec<(f64, Point)>, key: &mut usize) {
    *key = (*key).min(keys.len().saturating_sub(1));
    let (r, b) = graph(ui, 52.);
    let pos = |x: f64| b.left() + b.width() * x as f32;
    let sample = |x: f64| {
        let i = keys.partition_point(|v| v.0 <= x);
        if i == 0 {
            return keys.first().map(|q| q.1).unwrap_or([1.; 3]);
        }
        let (x0, a) = keys[i - 1];
        if let Some(&(x1, c)) = keys.get(i) {
            std::array::from_fn(|k| a[k] + (c[k] - a[k]) * (x - x0) / (x1 - x0))
        } else {
            a
        }
    };
    for i in 0..96 {
        let x = f64::from(i) / 96.;
        ui.painter().rect_filled(
            Rect::from_min_max(
                egui::pos2(pos(x), b.top()),
                egui::pos2(pos(x + 1. / 96.) + 0.5, b.bottom() - 6.),
            ),
            0.,
            tint(sample(x)),
        );
    }
    for (i, k) in keys.iter().enumerate() {
        ui.painter().circle(
            egui::pos2(pos(k.0), b.bottom() - 3.),
            5.,
            tint(k.1),
            (2., if i == *key { GOLD } else { Color32::WHITE }),
        );
    }
    let coordinate = |p: Pos2| f64::from(((p.x - b.left()) / b.width()).clamp(0., 1.));
    if (r.clicked() || r.drag_started())
        && let Some(p) = ui
            .input(|i| i.pointer.press_origin())
            .or(r.interact_pointer_pos())
    {
        if let Some(i) = keys.iter().position(|k| (pos(k.0) - p.x).abs() < 8.) {
            *key = i;
        } else {
            let u = coordinate(p);
            let v = sample(u);
            insert(keys, key, u, v);
        }
    }
    if r.dragged()
        && *key < keys.len()
        && let Some(p) = r.interact_pointer_pos()
    {
        keys[*key].0 = bound(keys, *key, coordinate(p));
    }
    if range(ui, keys, key) {
        let mut c = keys[*key].1.map(|v| v as f32);
        ui.horizontal(|ui| {
            ui.label("节点颜色");
            if ui.color_edit_button_rgb(&mut c).changed() {
                keys[*key].1 = c.map(f64::from);
            }
            let [r, g, b] = keys[*key].1.map(|x| (255. * x).round() as u8);
            ui.monospace(format!("#{r:02x}{g:02x}{b:02x}"));
        });
    }
}
fn style(panel: &mut Panel, ui: &mut Ui, s: &mut Style, linked: bool) {
    ui.horizontal(|ui| {
        for (i, name) in ["宽度", "颗粒", "密度", "颜色"].into_iter().enumerate() {
            if hit(
                ui.selectable_value(&mut panel.curve, i, name),
                &format!("曲线{name}"),
            ) {
                panel.key = 0;
            }
        }
    });
    ui.small("横轴为沿笔触的行程。点空白处加键，拖动修改。");
    ui.push_id(("pen_curve", panel.curve), |ui| match panel.curve {
        0 if linked => {
            ui.small("笔宽与母版同步。在「关联」中编辑母版或转为独立笔形。");
        }
        0 => profile(ui, &mut s.width, &mut panel.key, 0., 32., 0.5),
        1 => profile(ui, &mut s.grain, &mut panel.key, 0.05, 8., 2.),
        2 => profile(ui, &mut s.density, &mut panel.key, 0., 1., 1.),
        _ => color_graph(ui, &mut s.colors, &mut panel.key),
    });
    ui.separator();
    scalar(ui, "羽化", &mut s.feather, 0.0..=1.);
    scalar(ui, "散乱 / 格", &mut s.scatter, 0.0..=8.);
    scalar(ui, "扭转 / °", &mut s.twist, -3600.0..=3600.);
    ui.small("宽度控制两侧展开的距离，颗粒曲线独立调整单粒大小。");
}

impl Panel {
    pub(super) fn inspect(&mut self, app: &mut Studio, ui: &mut Ui, duration: u32) {
        ui.spacing_mut().slider_width = 112.;
        ui.spacing_mut().item_spacing.y = 7.;
        if self.mode == Mode::Edit {
            let all = self.appearance_tracks() && self.appearance.editing_lights();
            let mut selected = None;
            let mut count = 0;
            egui::ComboBox::from_id_salt("pen_layer")
                .width(ui.available_width() - 6.)
                .selected_text(
                    if all || app.doc["emitters"][app.selected]["source"]["kind"] == KIND {
                        layer_name(&app.doc["emitters"][app.selected])
                    } else {
                        "选择笔触"
                    },
                )
                .show_ui(ui, |ui| {
                    for (i, row) in app.doc["emitters"].as_array().unwrap().iter().enumerate() {
                        if (all || row["source"]["kind"] == KIND)
                            && ui
                                .selectable_label(i == app.selected, layer_name(row))
                                .clicked()
                        {
                            selected = Some(i)
                        }
                    }
                });
            for row in app.doc["emitters"].as_array().unwrap() {
                count += usize::from(all || row["source"]["kind"] == KIND);
            }
            if let Some(i) = selected
                && i != app.selected
                && !(self.risk_tracks() && self.screen.block_switch(app))
            {
                self.select(app, i);
            }
            if all && app.doc["emitters"][app.selected]["source"]["kind"] != KIND {
                self.appearance.inspect_lights(app, ui, duration);
                return;
            }
            if count == 0 {
                ui.label("尚无书写笔触，点击「新笔触」后在视口落笔。");
                return;
            }
        } else {
            ui.colored_label(DIM, "以下设置用于下一笔");
        }
        let mut s = if self.mode == Mode::Draw {
            self.draft.clone()
        } else if let Some(s) = stroke(&app.doc["emitters"][app.selected]) {
            s
        } else {
            ui.label("双击画面中的笔触或选择时间轴上的笔画。");
            return;
        };
        let old = s.clone();
        let linked = s.bind.as_ref().is_some_and(|b| b.master.is_some());
        match self.page {
            Page::Appearance => {
                if self.mode == Mode::Edit {
                    self.appearance.inspect(app, ui, duration);
                } else {
                    ui.small("请先画一笔，再切换到「编辑已有」精修颗粒。");
                }
                return;
            }
            Page::Motion => {
                if self.mode == Mode::Edit {
                    self.motion.inspect(app, ui, &s, duration);
                } else {
                    ui.small("先画一笔，再选「编辑已有」绑定共享动作。");
                }
                return;
            }
            Page::Link => {
                if links::inspect(self, app, ui, &mut s, duration) {
                    return;
                }
            }
            Page::Shape if s.bind.as_ref().is_some_and(|b| b.master.is_some()) => {
                ui.label("此笔形随母版更新。在「关联」中编辑母版或转为独立笔形。");
                return;
            }
            Page::Shape => shape(self, app, ui, &mut s),
            Page::Style => style(self, ui, &mut s.style, linked),
            Page::Write => write(self, app, ui, &mut s, duration),
            Page::Temporal => temporal::inspect(self, app, ui, &mut s),
            Page::Screen => {
                if self.mode == Mode::Edit {
                    self.screen.panel(app, ui, duration);
                } else {
                    ui.small("先画一笔，再选「编辑已有」检查屏幕缺口。");
                }
                return;
            }
            Page::Cadence => {
                if self.mode == Mode::Draw {
                    ui.small("先画一笔，再选「编辑已有」设置发射节奏。");
                } else {
                    let row = &mut app.doc["emitters"][app.selected];
                    if let Some(t) = cadence::panel(
                        ui,
                        row,
                        &app.effect,
                        app.tick,
                        duration,
                        Some(&mut self.erase_rhythm),
                    ) {
                        app.jump(t);
                    }
                }
            }
            Page::Asset => {
                let mut preset = json!(s.style);
                if pen_assets::library(app, ui, &mut self.shelf, &mut preset)
                    && let Ok(updated) = serde_json::from_value(preset)
                {
                    s.style = updated;
                    self.key = 0;
                }
            }
        }
        if !ui.ctx().wants_keyboard_input() && self.gesture.is_none() {
            let shrink = ui.input(|i| i.key_pressed(Key::OpenBracket));
            let grow = ui.input(|i| i.key_pressed(Key::CloseBracket));
            if !linked && (shrink || grow) {
                let max = s.style.width.iter().map(|k| k.1).fold(0., f64::max);
                let width = if shrink {
                    (max / 1.2 - 0.01).max(0.)
                } else {
                    (max * 1.2 + 0.01).min(32.)
                };
                resize(&mut s.style, width);
            }
        }
        if self.mode == Mode::Edit {
            ui.separator();
            if button(ui, "用这支画笔继续绘制") {
                self.draft.style = s.style.clone();
                self.draft.count = s.count;
                self.draft.write = s.write.clone();
                self.draft.smooth = s.smooth;
                self.draft.temporal = s.temporal.clone();
                self.draft.temporal.gaps.clear();
                self.draft.protect.clear();
                self.start_draw();
                return;
            }
            if old != s {
                let row = &mut app.doc["emitters"][app.selected];
                if old.write != s.write {
                    lane::retime(row, &s.write, duration);
                }
                // Keep omitted defaults and imported skeleton settings intact
                // when only the shape, pen or timing changes.
                update_settings(&mut row["source"]["settings"], &old, &s);
                app.running = false;
            }
        } else {
            self.draft = s;
        }
    }
}

// A default temporal block is omitted by serde. Reverting the last option
// must also remove the old block, including when the last gap was erased.
pub(super) fn update_settings(settings: &mut Value, old: &Stroke, new: &Stroke) {
    let before = json!(old);
    let after = json!(new);
    for (field, value) in after.as_object().unwrap() {
        if before[field] != *value {
            settings[field] = value.clone();
        }
    }
    for key in ["flex", "bind"] {
        if before.get(key).is_some() && after.get(key).is_none() {
            settings.as_object_mut().unwrap().remove(key);
        }
    }
    if old.temporal != new.temporal && after.get("temporal").is_none() {
        settings.as_object_mut().unwrap().remove("temporal");
    }
}
