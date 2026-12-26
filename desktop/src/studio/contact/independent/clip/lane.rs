//! One row per layer. Scale all rows against the clip's own time span. Muting is
//! authored; solo, cursor, ghost hints and in-progress key drags are temporary.
use super::*;
use egui::{Align2, FontId, Sense, Shape, Stroke, pos2, vec2};
use mcfx::effect::contact::independent::LayerStats;

const ROW: f32 = 26.;
const NAME: f32 = 182.;
const WARN: Color32 = Color32::from_rgb(251, 182, 77);
const GRAY: Color32 = Color32::from_rgb(51, 74, 90);

// Keep the timeline read-only until release. Some authored clips have
// hundreds of point arrays and should not be cloned merely to paint a frame.
enum Edit {
    Mute(usize),
    Move(usize, usize, u32),
}
#[derive(Default)]
struct Action {
    jump: Option<u32>,
    change: Option<Edit>,
    key: Option<KeyEdit>,
    select: Option<usize>,
    solo: Option<usize>,
    warn: bool,
}
struct Lane<'a> {
    last: u32,
    time: u32,
    stats: &'a [LayerStats],
    selected: usize,
    solo: bool,
    drag: Option<(usize, u32)>,
    action: Action,
}
fn x_at(r: Rect, last: u32, t: u32) -> f32 {
    if last == 0 {
        r.left()
    } else {
        r.left() + r.width() * t.min(last) as f32 / last as f32
    }
}
fn tick_at(r: Rect, last: u32, x: f32) -> u32 {
    (((x - r.left()) / r.width().max(1.)).clamp(0., 1.) * last as f32).round() as u32
}
impl Lane<'_> {
    fn ruler(&mut self, ui: &mut Ui) {
        let (row, response) = ui.allocate_exact_size(
            vec2(ui.available_width().max(1.), 21.),
            Sense::click_and_drag(),
        );
        let paint = ui.painter_at(row);
        paint.text(
            row.left_center(),
            Align2::LEFT_CENTER,
            "启用   独奏   图层",
            FontId::proportional(12.),
            DIM,
        );
        let r = Rect::from_min_max(
            pos2(row.left() + NAME + 8., row.top()),
            pos2(row.right() - 8., row.bottom()),
        );
        if r.width() < 1. {
            return;
        }
        let step = (self.last as f32 * 44. / r.width()).ceil().max(1.) as usize;
        for t in (0..=self.last).step_by(step) {
            let x = x_at(r, self.last, t);
            paint.vline(x, row.bottom() - 3. ..=row.bottom(), (1., DIM));
            paint.text(
                pos2(x, row.top()),
                Align2::CENTER_TOP,
                format!("+{t}"),
                FontId::monospace(11.),
                DIM,
            );
        }
        if self.time <= self.last {
            let x = x_at(r, self.last, self.time);
            paint.circle_filled(pos2(x, row.bottom() - 3.), 3., MINT);
        }
        if (response.dragged() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            self.action.jump = Some(tick_at(r, self.last, pointer.x));
        }
        #[cfg(test)]
        response
            .ctx
            .data_mut(|d| d.insert_temp(egui::Id::new("clip_ruler"), r));
    }
    fn row(&mut self, ui: &mut Ui, i: usize, l: &ClipLayer) {
        let w = ui.available_width();
        let active = i == self.selected;
        let (all, _) = ui.allocate_exact_size(vec2(w.max(1.), ROW), Sense::hover());
        let paint = ui.painter_at(all);
        paint.rect_filled(
            all,
            3.,
            if active {
                Color32::from_rgb(29, 58, 68)
            } else {
                Color32::from_rgb(18, 33, 45)
            },
        );
        let left = Rect::from_min_size(all.min, vec2(NAME, ROW));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left)
                .id_salt(("clip_track", i))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                ui.spacing_mut().button_padding.x = 3.;
                ui.add_space(3.);
                let (rect, enabled) = ui.allocate_exact_size(vec2(21., 21.), Sense::click());
                let tint = if enabled.hovered() {
                    Color32::WHITE
                } else {
                    MINT
                };
                ui.painter().circle_stroke(rect.center(), 6., (1.4, tint));
                if l.enabled {
                    ui.painter().circle_filled(rect.center(), 4., tint);
                }
                let enabled = enabled.on_hover_text("左键启用或静音，影响导出。右键临时独奏");
                if enabled.secondary_clicked() {
                    self.action.solo = Some(i);
                }
                if hit(enabled, &format!("层开关{i}")) {
                    self.action.change = Some(Edit::Mute(i));
                }
                if hit(
                    ui.selectable_label(active && self.solo, "S")
                        .on_hover_text("仅预览此层，再次点击还原"),
                    &format!("层独奏{i}"),
                ) {
                    self.action.solo = Some(i);
                }
                if hit(
                    ui.add(
                        egui::Button::selectable(active, format!("{} · {}", i + 1, l.name))
                            .truncate(),
                    )
                    .on_hover_text(&l.name),
                    &format!("选择片段层{i}"),
                ) {
                    self.action.select = Some(i);
                }
            },
        );
        let full = Rect::from_min_max(pos2(left.right(), all.top()), all.right_bottom());
        if full.width() < 20. {
            return;
        }
        let r = full.shrink2(vec2(8., 0.));
        let response = ui.interact(
            full,
            ui.id().with(("clip_keys", i)),
            Sense::click_and_drag(),
        );
        #[cfg(test)]
        response
            .ctx
            .data_mut(|d| d.insert_temp(egui::Id::new(("clip_row", i)), r));
        let color = if !l.enabled || self.solo && !active {
            GRAY
        } else if active {
            MINT
        } else {
            Color32::from_rgb(119, 171, 221)
        };
        let x = |t| x_at(r, self.last, t);
        let y = r.center().y - 2.;
        if l.start <= self.last {
            let right = x(l.start + l.duration - 1);
            let span = Rect::from_min_max(pos2(x(l.start) - 2., y - 6.), pos2(right + 2., y + 6.));
            paint.rect_filled(span, 3., color.gamma_multiply(0.24));
        }
        let stats = self.stats.get(i);
        if let Some(s) = stats {
            for &t in &s.ticks {
                if t <= self.last {
                    paint.vline(x(t), y + 7. ..=y + 12., (2., color));
                }
            }
        }
        for key in l.keys.iter().filter(|k| k.tick <= self.last) {
            let center = pos2(x(key.tick), y);
            let missed = stats.is_some_and(|s| s.missed.contains(&key.tick));
            let tint = if missed { WARN } else { color };
            let d = if key.tick == self.time { 6. } else { 5. };
            paint.add(Shape::convex_polygon(
                vec![
                    center + vec2(0., -d),
                    center + vec2(d, 0.),
                    center + vec2(0., d),
                    center + vec2(-d, 0.),
                ],
                tint,
                Stroke::new(
                    1_f32,
                    if active && key.tick == self.time {
                        Color32::WHITE
                    } else {
                        GRAY
                    },
                ),
            ));
        }
        paint.vline(x(self.time), r.y_range(), (1., MINT));
        let (pressed, down, cancel, pointer) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.key_pressed(egui::Key::Escape) || !input.focused,
                input.pointer.interact_pos(),
            )
        });
        if cancel {
            self.drag = None;
            return;
        }
        let near = pointer.and_then(|p| {
            l.keys
                .iter()
                .filter(|k| k.tick <= self.last)
                .min_by(|a, b| (x(a.tick) - p.x).abs().total_cmp(&(x(b.tick) - p.x).abs()))
                .filter(|k| (x(k.tick) - p.x).abs() < 7.5 && (p.y - y).abs() < 10.)
                .map(|k| k.tick)
        });
        if pressed
            && response.is_pointer_button_down_on()
            && let Some(key) = near
        {
            self.drag = Some((i, key));
            self.action.select = Some(i);
        }
        if let Some((slot, key)) = self.drag {
            if slot != i {
                return;
            }
            let target = pointer.map_or(key, |p| tick_at(r, self.last, p.x));
            let free = !l.keys.iter().any(|k| k.tick == target && k.tick != key);
            if down {
                let tint = if free { WARN } else { Color32::LIGHT_RED };
                paint.vline(x(target), r.y_range(), (2.5, tint));
                paint.text(
                    pos2(x(target) + 3., y),
                    Align2::LEFT_CENTER,
                    format!("+{target}"),
                    FontId::monospace(12.),
                    tint,
                );
            } else {
                self.drag = None;
                if target != key
                    && free
                    && response.drag_stopped()
                    && let Some(index) = l.keys.iter().position(|k| k.tick == key)
                {
                    self.action.change = Some(Edit::Move(i, index, target));
                    self.action.jump = Some(target);
                } else {
                    self.action.jump = Some(key);
                    self.action.warn = !free;
                }
            }
        } else if (response.clicked() || response.dragged())
            && let Some(p) = response.interact_pointer_pos()
        {
            self.action.select = Some(i);
            let target = tick_at(r, self.last, p.x);
            self.action.jump = Some(target);
            if double_tap(&response, target) {
                self.action.key = Some(KeyEdit::Insert);
            }
        }
    }
}

impl Studio {
    pub(in crate::studio) fn clip_lane(&mut self, ctx: &egui::Context) {
        let Some((a, b)) = self.clip_bounds() else {
            return;
        };
        let ed = &self.contact.physics;
        let Some(d) = &ed.art.clip else {
            return;
        };
        let Some(rule) = self.effect.event_binding(ed.emitter, ed.art.binding) else {
            return;
        };
        let Some(c) = rule.clip.as_ref() else {
            return;
        };
        let Some((_, x)) = self
            .effect
            .simulation_report()
            .and_then(|report| ed.selected_glyph(report))
        else {
            return;
        };
        let mut lane = Lane {
            last: b - a,
            time: self.tick.clamp(a, b) - a,
            stats: &x.layers,
            selected: d.layer,
            solo: d.solo,
            drag: d.retime,
            action: Action::default(),
        };
        let mut play = false;
        let cap = if ctx.content_rect().height() < 780. {
            3
        } else {
            5
        };
        let height = ROW * c.layers.len().min(cap) as f32 + 69.;
        egui::TopBottomPanel::bottom("local_clip64")
            .exact_height(height)
            .show(ctx, |ui| {
                ui.add_space(3.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    ui.spacing_mut().button_padding.x = 5.;
                    play = button(
                        ui,
                        if self.running {
                            "暂停片段"
                        } else {
                            "循环播放"
                        },
                    );
                    if button(ui, "片头") {
                        lane.action.jump = Some(0);
                    }
                    let mut local = lane.time;
                    if ui
                        .add(
                            DragValue::new(&mut local)
                                .prefix("+")
                                .suffix(" t")
                                .range(0..=lane.last),
                        )
                        .changed()
                    {
                        lane.action.jump = Some(local);
                    }
                    if button(ui, "插键") {
                        lane.action.key = Some(KeyEdit::Insert);
                    }
                    if button(ui, "删键") {
                        lane.action.key = Some(KeyEdit::Delete);
                    }
                    if ui.available_width() > 235. {
                        ui.small("双击落键 · 拖动菱形移键 · 短线为实际绘制");
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("clip_lanes")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        lane.ruler(ui);
                        for (i, l) in c.layers.iter().enumerate() {
                            lane.row(ui, i, l);
                        }
                    });
            });
        let drag = lane.drag;
        let action = lane.action;
        let changed = action.change.map(|edit| {
            let mut b = rule.clone();
            let layers = &mut b.clip.as_mut().unwrap().layers;
            match edit {
                Edit::Mute(i) => layers[i].enabled = !layers[i].enabled,
                Edit::Move(i, index, t) => {
                    let keys = &mut layers[i].keys;
                    keys[index].tick = t;
                    keys.sort_by_key(|k| k.tick);
                }
            }
            b
        });
        let art = &mut self.contact.physics.art;
        let desk = art.clip.as_mut().unwrap();
        if let Some(i) = action.select.or(action.solo) {
            if action.solo.is_some() {
                desk.solo = desk.layer != i || !desk.solo;
            }
            if i != desk.layer {
                desk.select(i);
                art.points = false;
                art.point = 0;
            }
        }
        desk.retime = drag;
        if drag.is_some() {
            self.running = false;
        }
        if action.warn {
            self.message = "目标刻已有关键帧，未覆盖。".into();
        }
        if let Some(t) = action.jump {
            self.jump(a + t);
        }
        if let Some(b) = changed {
            self.store_event_binding(b);
        }
        if let Some(key) = action.key {
            self.edit_clip_key(key);
        }
        if play {
            self.toggle(
                self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32,
                false,
            );
        }
    }
}
