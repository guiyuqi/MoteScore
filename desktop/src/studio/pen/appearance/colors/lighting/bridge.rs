//! Pick a driver from the same current or interleaved emissions as the
//! viewport. The active light always reads its colour from the unlit stage.
use super::*;
use mcfx::effect::stroke::palette::light::{Link, Part};
use std::collections::HashMap;

pub(super) fn center(app: &Studio, id: &str, t: u32) -> Option<Point> {
    let mut sum = [0.; 3];
    let mut n = 0_u32;
    for s in app
        .effect
        .frame(t)
        .ok()?
        .into_iter()
        .filter(|s| s.emitter == id)
    {
        sum = plus(sum, s.position);
        n += 1;
    }
    (n != 0).then(|| times(sum, 1. / f64::from(n)))
}

fn shift(l: &mut Light, d: Point) {
    l.pose.center = plus(l.pose.center, d);
    for k in &mut l.keys {
        k.pose.center = plus(k.pose.center, d);
    }
}

fn attach(l: &mut Light, id: String, part: Part, t: u32) {
    if !l.driven() {
        // Retain the shape of a keyed movement, now relative to the source.
        let d = times(l.at(t).center, -1.);
        shift(l, d);
        let link = l.link.get_or_insert_with(Link::default);
        link.mix = 0.65;
        link.tail = 8;
    }
    l.follow = None;
    let link = l.link.as_mut().unwrap();
    link.source = id;
    link.part = part;
}

fn detach(l: &mut Light, anchor: Point) {
    shift(l, anchor);
    if let Some(link) = l.link.take() {
        // A receive filter can still apply to a non-driven light.
        let filter = Link {
            receive: link.receive,
            gain: link.gain,
            ..Default::default()
        };
        l.link = (filter != Link::default()).then_some(filter);
    }
}

fn parts(ui: &mut Ui, title: &str, selected: &mut Part) {
    ui.horizontal(|ui| {
        ui.label(title);
        egui::ComboBox::from_id_salt(title)
            .selected_text(selected.title())
            .width(110.)
            .show_ui(ui, |ui| {
                for part in Part::ALL {
                    hit(
                        ui.selectable_value(selected, part, part.title()),
                        &format!("{title}{}", part.title()),
                    );
                }
            });
    });
}

struct Hit {
    id: String,
    pos: Pos2,
    part: Part,
    tick: u32,
}

fn closest(app: &Studio, r: &Response) -> Option<Hit> {
    let mouse = r.hover_pos()?;
    let mut nearest = 15.;
    let mut result = None;
    let mut recent = HashMap::new();
    for age in 0..app.finishing_window().unwrap_or(1) {
        let Some(tick) = app.tick.checked_sub(age) else {
            break;
        };
        for s in app.effect.frame(tick).ok()? {
            if *recent.entry(s.emitter).or_insert(tick) != tick {
                continue;
            }
            let pos = app.camera.project(r.rect, s.position.map(|x| x as f32)).0;
            let d = pos.distance(mouse);
            if d < nearest {
                nearest = d;
                result = Some(Hit {
                    id: s.emitter.into(),
                    pos,
                    part: Part::of(s.index),
                    tick,
                });
            }
        }
    }
    result
}

impl Board {
    pub(super) fn bridge(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        l: &mut Light,
        t: u32,
        id: &str,
    ) {
        let rows = app.doc["emitters"].as_array().unwrap();
        let source = l.link.as_ref().map_or("", |b| b.source.as_str());
        let label = rows
            .iter()
            .find(|e| e["id"] == source)
            .map_or("固定光区", layer_name);
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong("光源");
            egui::ComboBox::from_id_salt("light-source")
                .width(ui.available_width().clamp(90., 150.))
                .selected_text(if l.follow.is_some() {
                    "笔触挂点"
                } else {
                    label
                })
                .show_ui(ui, |ui| {
                    for row in rows {
                        let Some(key) = row["id"].as_str() else {
                            continue;
                        };
                        if hit(
                            ui.selectable_label(key == source, layer_name(row))
                                .on_hover_text(key),
                            &format!("来源{key}"),
                        ) {
                            next = Some(key.to_owned());
                        }
                    }
                });
            if hit(
                ui.selectable_label(
                    self.picking,
                    if self.picking {
                        "取消拾取"
                    } else {
                        "视口拾取"
                    },
                ),
                "视口拾取",
            ) {
                self.picking = !self.picking;
                app.running = false;
            }
        });
        if self.picking {
            ui.colored_label(MINT, "点击画面中的粒子，拾取来源图层和部位。Esc 取消。");
        }
        let already_selected = source == id;
        ui.horizontal_wrapped(|ui| {
            if !already_selected && button(ui, "跟随选中层") {
                next = Some(id.to_string());
            }
            if l.driven() && button(ui, "取消联动") {
                let from = l.origin(&app.effect, t);
                detach(l, from.unwrap_or_default());
                self.picking = false;
                if from.is_none() {
                    app.message = "当前刻找不到来源，光区已改用原来的偏移坐标。".into();
                }
            }
        });
        if let Some(key) = next {
            attach(l, key, Part::Any, t);
            self.picking = false;
        }

        if l.driven() {
            let sample = app.effect.light_sample(l, t);
            let link = l.link.as_mut().unwrap();
            parts(ui, "来源部位", &mut link.part);
            if let Some((_, tint, strength)) = sample {
                ui.horizontal_wrapped(|ui| {
                    if let Some(c) = tint {
                        let [r, g, b] = bytes(c);
                        ui.colored_label(color(c), "■");
                        ui.monospace(format!("#{r:02X}{g:02X}{b:02X}"));
                    } else {
                        ui.small("来源无可借颜色");
                    }
                    ui.small(format!("原光强度 {:.0}%", strength * 100.));
                })
                .response
                .on_hover_text("按光区处理前的发射点取中心和可借颜色，互相借色也不会反复叠亮。");
            } else {
                ui.colored_label(GOLD, "此刻没有来源。可调整部位、延迟或余韵。");
            }
            slider(ui, "借色", &mut link.mix, 0., 1.);
            hit(
                ui.add(Slider::new(&mut link.delay, 0..=160).text("延迟 / 刻")),
                "联动延迟",
            );
            hit(
                ui.add(Slider::new(&mut link.tail, 0..=160).text("余韵 / 刻"))
                    .on_hover_text("来源暂停发射时，保留最后的位置和原色，强度逐渐降到零。"),
                "联动余韵",
            );
            if l.shape != Volume::All && button(ui, "贴到来源") {
                let pose = Pose {
                    center: [0.; 3],
                    ..l.at(t)
                };
                store_pose(l, t, pose);
            }
        } else {
            ui.small("在上方选取移动的光源，再选取下方受光图层。固定光区也能限定受光部位。");
        }

        ui.separator();
        ui.strong("受光图层");
        stack::receivers(ui, app, l, id, true);
        let mut filter = l.link.clone().unwrap_or_default();
        parts(ui, "受光部位", &mut filter.receive);
        slider(ui, "受光量", &mut filter.gain, 0., 1.);
        if l.link.as_ref().unwrap_or(&Link::default()) != &filter {
            l.link = (filter != Link::default()).then_some(filter);
        }
        ui.small("留空会照亮所有可调色图层。在「叠层」调整光区顺序和保护名单。");
    }

    pub(super) fn pick(app: &mut Studio, ui: &Ui, r: &Response, m: &mut Model) {
        let index = app.pen.appearance.colors.lighting.index;
        if !ui.input(|i| i.focused) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.pen.appearance.colors.lighting.picking = false;
            return;
        }
        if !r.clicked() || ui.input(|i| i.modifiers.alt || i.key_down(egui::Key::Space)) {
            return;
        }
        let Some(hit) = closest(app, r) else {
            app.message = "未选中粒子，请再点一次，或按 Esc 取消。".into();
            return;
        };
        app.pen.appearance.colors.lighting.picking = false;
        if let Some(l) = m
            .score
            .lighting
            .as_mut()
            .filter(|s| s.unified)
            .and_then(|s| s.layers.get_mut(index))
        {
            attach(l, hit.id, hit.part, app.tick);
            m.commit(app);
        }
    }

    pub(super) fn hint(app: &Studio, r: &Response, draw: &egui::Painter) {
        if r.hovered() {
            r.ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if let Some(h) = closest(app, r) {
            draw.circle_stroke(h.pos, 8., (2., MINT));
            draw.text(
                h.pos + vec2(12., -12.),
                Align2::LEFT_BOTTOM,
                format!("{} · {} · t{}", h.id, h.part.title(), h.tick),
                FontId::proportional(14.),
                MINT,
            );
        }
        draw.text(
            r.rect.left_bottom() + vec2(15., -15.),
            Align2::LEFT_BOTTOM,
            "拾取发光图层与部位 · Esc 取消",
            FontId::proportional(13.),
            MINT,
        );
    }
}
