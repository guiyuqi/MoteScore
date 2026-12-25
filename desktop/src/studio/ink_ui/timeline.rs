use super::*;
use eframe::egui::{Sense, pos2, vec2};
use mcfx::effect::morph::Easing;
fn insert(f: &mut Flow, t: u32) {
    if let Err(i) = f.keys.binary_search_by_key(&t, |k| k.tick)
        && f.keys.len() < 128
    {
        let mut k = f.sample(f64::from(t));
        k.tick = t;
        f.keys.insert(i, k);
    }
}
fn bounds(f: &Flow, i: usize, duration: u32) -> std::ops::RangeInclusive<u32> {
    let lo = if i == 0 { 0 } else { f.keys[i - 1].tick + 1 };
    lo..=f.keys.get(i + 1).map_or(duration - 1, |k| k.tick - 1)
}
fn source(f: &Flow, t: u32, duration: u32) -> u32 {
    (f.clock[0] * f64::from(t) + f.clock[1])
        .round()
        .clamp(0., f64::from(duration - 1)) as u32
}
impl Studio {
    pub(super) fn flow_keys(ui: &mut Ui, f: &mut Flow, tick: u32, duration: u32) {
        let t = source(f, tick, duration);
        ui.horizontal(|ui| {
            if button(ui, "此刻加帧") {
                insert(f, t);
            }
            if button(ui, "删帧")
                && f.keys.len() > 2
                && let Ok(i) = f.keys.binary_search_by_key(&t, |k| k.tick)
            {
                f.keys.remove(i);
            }
            ui.colored_label(DIM, format!("源时间 {t} t"));
        });
        ui.colored_label(MINT, "时刻        进度        强度        缓动");
        for i in 0..f.keys.len() {
            let range = bounds(f, i, duration);
            let k = &mut f.keys[i];
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.x = 42.;
                ui.add(DragValue::new(&mut k.tick).range(range));
                for v in [&mut k.phase, &mut k.strength] {
                    ui.add(
                        DragValue::new(v)
                            .range(0.0..=1.)
                            .speed(0.01)
                            .fixed_decimals(2),
                    );
                }
                let modes = [
                    (Easing::Linear, "线性"),
                    (Easing::Smooth, "平滑"),
                    (Easing::Step, "保持"),
                    (Easing::EaseIn, "缓入"),
                    (Easing::EaseOut, "缓出"),
                ];
                egui::ComboBox::from_id_salt(("ink-key", i))
                    .width(66.)
                    .selected_text(modes.iter().find(|v| v.0 == k.easing).unwrap().1)
                    .show_ui(ui, |ui| {
                        for (m, n) in modes {
                            ui.selectable_value(&mut k.easing, m, n);
                        }
                    });
            });
        }
    }
    pub(in crate::studio) fn ink_lane(&mut self, ui: &mut Ui, height: f32, duration: u32) {
        let (all, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let p = ui.painter_at(all);
        p.rect_filled(all, 4, super::super::INK);
        let rect = all.shrink2(vec2(12., 6.));
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("ink-lane"), rect));
        self.tools.wheel(ui, all);
        let view = self.tools.view;
        let x = |t: u32| view.x(t, rect.left(), rect.width());
        let y = rect.center().y + 6.;
        let mut setting = self
            .ink_ready()
            .then(|| sculpt::settings(&self.doc["emitters"][self.selected]));
        let mut routes = self.routes();
        let clock = routes.get(self.ink.route).and_then(|r| {
            r.branch.as_ref()?;
            let s = self.effect.surface(&r.parts.first()?.surface)?;
            s.settings
                .paint
                .iter()
                .find(|layer| layer.span.as_ref().is_some_and(|span| span.route == r.id))?
                .flow
                .as_ref()
                .map(|f| f.clock)
        });
        let flow = if self.ink.cross {
            routes
                .get_mut(self.ink.route)
                .and_then(|r| r.style.flow.as_mut())
        } else {
            setting
                .as_mut()
                .and_then(|s| s.paint.get_mut(self.ink.slot))
                .and_then(|l| l.flow.as_mut())
        };
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let time = |c: f32| view.time(c, rect.left(), rect.width());
        let mut hot = None;
        let mut selected = None;
        for j in 0..=8 {
            let xx = rect.left() + rect.width() * (j as f32 / 8.);
            p.text(
                pos2(xx, rect.top()),
                egui::Align2::CENTER_TOP,
                time(xx).to_string(),
                egui::FontId::monospace(11.),
                DIM,
            );
            p.vline(xx, y - 8.0..=y + 8., (1., super::super::EDGE));
        }
        if let Some(f) = flow {
            let authored = f.clock;
            if self.ink.cross
                && let Some(c) = clock
            {
                f.clock = c;
            }
            let to_tick = |key: &Key| ((f64::from(key.tick) - f.clock[1]) / f.clock[0]).round();
            let left = x(to_tick(&f.keys[0]).max(0.) as u32);
            let right = x(to_tick(f.keys.last().unwrap()).max(0.) as u32);
            p.rect_filled(
                egui::Rect::from_two_pos(pos2(left, y - 6.), pos2(right, y + 6.)),
                3,
                swatch(f.color).gamma_multiply(0.27),
            );
            for (i, k) in f.keys.iter().enumerate() {
                let tick = to_tick(k);
                if tick < 0. || tick >= f64::from(duration) || !view.contains(tick as u32) {
                    continue;
                }
                let q = pos2(x(tick as u32), y);
                p.circle_filled(q, 5., swatch(f.color));
                if pointer.is_some_and(|a| a.distance(q) < 10.) {
                    hot = Some(i);
                    selected = Some(tick as u32);
                }
            }
            if res.drag_started()
                && let Some(origin) = ui.input(|i| i.pointer.press_origin())
                && let Some(i) = f
                    .keys
                    .iter()
                    .position(|k| origin.distance(pos2(x(to_tick(k) as u32), y)) < 10.)
            {
                self.ink.moving = Some((i, self.snapshot.clone()));
            }
            if res.double_clicked()
                && let Some(q) = pointer
            {
                let t = time(q.x);
                insert(f, source(f, t, duration));
                self.jump(t);
                self.ink.editor = 2;
            }
            if let Some((i, _)) = &self.ink.moving
                && *i < f.keys.len()
                && let Some(q) = pointer
            {
                let tick = source(f, time(q.x), duration);
                let range = bounds(f, *i, duration);
                let clamped = tick.clamp(*range.start(), *range.end());
                f.keys[*i].tick = clamped;
                self.jump(
                    ((f64::from(clamped) - f.clock[1]) / f.clock[0])
                        .round()
                        .clamp(0., f64::from(duration - 1)) as u32,
                );
            }
            f.clock = authored;
        }
        if hot.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if self.ink.moving.is_none()
            && (res.clicked() || res.dragged())
            && let Some(q) = pointer
        {
            self.jump(selected.unwrap_or_else(|| time(q.x)));
        }
        if let Some(s) = setting
            && (self.ink.moving.is_some() || res.double_clicked())
        {
            if self.ink.cross {
                if !routes.is_empty() {
                    self.doc["routes"] = json!(routes);
                }
            } else {
                self.ink_store(&s);
            }
            if self.ink.moving.is_none() {
                self.finish_edit();
            } else {
                let _ = self.validate_edit();
            }
        }
        let (down, cancel) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        if (!down || cancel)
            && let Some((_, before)) = self.ink.moving.take()
        {
            if cancel {
                self.doc = serde_json::from_slice(&before).unwrap();
                let _ = self.validate_edit();
            } else if before != self.snapshot {
                self.remember(before);
            }
        }
        self.check_ticks(&p, rect, y, x);
        p.vline(x(self.tick), all.y_range(), (1.6, MINT));
    }
}
