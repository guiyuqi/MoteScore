use super::*;

pub(super) struct Slide {
    pub index: usize,
    pub at: f64,
    rect: Rect,
    row: usize,
    before: Vec<u8>,
}
pub(super) fn add(g: &mut Grade, score: &Score, s: f64) -> usize {
    if let Some(i) = g.stops.iter().position(|v| (v.at - s).abs() < 0.001) {
        return i;
    }
    let k = g.stops.partition_point(|x| x.at < s);
    if g.stops.len() >= 32 {
        return k.min(31);
    }
    let color = g
        .gradient(score, s)
        .map(Pigment::Literal)
        .unwrap_or_else(|| {
            score
                .swatches
                .first()
                .map(|s| Pigment::Swatch(s.id.clone()))
                .unwrap_or(Pigment::Literal([1., 0.57, 0.09]))
        });
    g.stops.insert(k, Stop { at: s, color });
    k
}
pub(super) fn reposition(g: &mut Grade, index: usize, at: f64) -> usize {
    if index >= g.stops.len() {
        return 0;
    }
    if g.stops
        .iter()
        .enumerate()
        .any(|(i, c)| i != index && (at - c.at).abs() < 0.001)
    {
        return index;
    }
    let mut stop = g.stops.remove(index);
    stop.at = at;
    let i = g.stops.partition_point(|c| c.at < at);
    g.stops.insert(i, stop);
    i
}
pub(super) fn tone(ui: &mut Ui, t: &mut Tone) {
    slider(ui, "色相 °", &mut t.hue, -360., 360.);
    slider(ui, "饱和度", &mut t.saturation, 0., 3.);
    slider(ui, "明度", &mut t.lightness, -1., 1.);
    slider(ui, "冷暖", &mut t.warmth, -1., 1.);
    slider(ui, "混合量", &mut t.mix, 0., 1.);
    ui.horizontal_wrapped(|ui| {
        if button(ui, "暖调") {
            t.warmth = 0.45;
            t.saturation = 1.1;
        }
        if button(ui, "冷调") {
            t.warmth = -0.42;
            t.saturation = 0.92;
        }
        if button(ui, "水墨") {
            t.warmth = 0.;
            t.saturation = 0.;
        }
        if button(ui, "还原色调") {
            *t = Tone::default();
        }
    });
}
fn heading(ui: &mut Ui, t: u32, g: &mut Grade, app: &mut Studio) {
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("第 {t} 刻"));
        if let Ok(i) = g.keys.binary_search_by_key(&t, |k| k.tick) {
            if button(ui, "删调色帧") {
                g.keys.remove(i);
            }
        } else if button(ui, "加调色帧") {
            g.put_key(ToneKey {
                tick: t,
                tone: g.at(t),
                smooth: true,
            });
        }
        if let Some(k) = g.keys.iter().rev().find(|k| k.tick < t)
            && button(ui, "前帧")
        {
            app.jump(k.tick);
        }
        if let Some(k) = g.keys.iter().find(|k| k.tick > t)
            && button(ui, "后帧")
        {
            app.jump(k.tick);
        }
    });
}
impl Editor {
    pub(super) fn grade_panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        m: &mut Model,
        duration: u32,
    ) {
        let t = app.tick.min(duration - 1);
        let mut scope = m.scope(self.scope);
        ui.horizontal_wrapped(|ui| {
            for s in [Scope::Local, Scope::Shared, Scope::Master] {
                if s == Scope::Shared && m.index().is_none() {
                    continue;
                }
                if hit(
                    ui.selectable_value(&mut scope, s, s.label()),
                    &format!("调色{}", s.label()),
                ) {
                    self.scope = s;
                    self.stop = 0;
                    self.cancel();
                }
            }
            if scope == Scope::Master {
                ui.colored_label(GOLD, "所有笔触");
            }
        });
        let mut g = m.grade(scope).clone();
        self.grade_controls(app, ui, &m.score, &mut g, t);
        if scope != Scope::Master {
            ui.collapsing("本笔染色遮罩", |ui| mask(ui, &mut m.track));
        }
        if button(ui, "清空这一级调色") {
            g = Grade::default();
        }
        m.put(scope, g);
    }
    pub(super) fn grade_controls(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        score: &Score,
        g: &mut Grade,
        t: u32,
    ) {
        self.gradient_strip(app, ui, score, g);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut g.space, Space::Oklab, "感知渐变");
            ui.selectable_value(&mut g.space, Space::Rgb, "RGB");
            if g.stops.is_empty() {
                if button(ui, "双色渐变") {
                    for (i, rgb) in [[0.06, 0.51, 0.45], [1., 0.82, 0.26]]
                        .into_iter()
                        .enumerate()
                    {
                        let c = score
                            .swatches
                            .get(i)
                            .map(|s| Pigment::Swatch(s.id.clone()))
                            .unwrap_or(Pigment::Literal(rgb));
                        g.stops.push(Stop {
                            at: i as f64,
                            color: c,
                        });
                    }
                }
            } else if button(ui, "沿用底色") {
                g.stops.clear();
                self.stop = 0;
            }
        });
        if g.stops.is_empty() {
            ui.small(if self.tool == Tool::Light {
                "沿用底色。双击色带添加光色渐变，沿每笔的弧长变化。"
            } else {
                "当前沿用下层颜色。双击色带或 Shift 点选笔触创建色标。"
            });
        } else {
            self.edit_stop(ui, score, g);
        }
        ui.separator();
        heading(ui, t, g, app);
        let current = g.at(t);
        if let Some(k) = g.keys.iter_mut().find(|k| k.tick == t) {
            ui.checkbox(&mut k.smooth, "平滑过渡到下帧");
            tone(ui, &mut k.tone);
        } else if g.keys.first().is_none_or(|k| k.tick > t) {
            if !g.keys.is_empty() {
                ui.small("首帧前使用基础色调");
            }
            tone(ui, &mut g.tone);
        } else {
            ui.label(format!(
                "插值中　色相 {:.1}°　明度 {:+.2}",
                current.hue, current.lightness
            ));
            if button(ui, "在这里继续调色") {
                g.put_key(ToneKey {
                    tick: t,
                    tone: current,
                    smooth: true,
                });
            }
        }
    }
    fn edit_stop(&mut self, ui: &mut Ui, score: &Score, g: &mut Grade) {
        self.stop = self.stop.min(g.stops.len() - 1);
        let i = self.stop;
        let mut at = g.stops[i].at;
        let mut remove = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("色标 {}/{}", i + 1, g.stops.len()));
            let mut rgb = g.stops[i].color.resolve(score).unwrap_or_default();
            let saved = rgb;
            edit_rgb(ui, &mut rgb);
            if rgb != saved {
                g.stops[i].color = Pigment::Literal(rgb);
            }
            hit(
                ui.add(
                    egui::DragValue::new(&mut at)
                        .speed(0.003)
                        .range(0.0..=1.)
                        .max_decimals(3),
                ),
                "色标弧长",
            );
            remove = button(ui, "删色标");
        });
        if !score.swatches.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for c in &score.swatches {
                    let value = Pigment::Swatch(c.id.clone());
                    if chip(
                        ui,
                        score.color(&c.id).unwrap(),
                        &c.id,
                        g.stops[i].color == value,
                    ) {
                        g.stops[i].color = value;
                    }
                }
            });
        }
        if remove {
            g.stops.remove(i);
            self.stop = i.saturating_sub(1);
        } else if at != g.stops[i].at {
            self.stop = reposition(g, i, at);
        }
    }
    fn gradient_strip(&mut self, app: &Studio, ui: &mut Ui, score: &Score, g: &mut Grade) {
        let (box_rect, resp) = ui.allocate_exact_size(
            vec2(ui.available_width().max(2.), 41.),
            Sense::click_and_drag(),
        );
        hit(resp.clone(), "调色色带");
        let r = box_rect.shrink2(vec2(7., 8.));
        let p = ui.painter_at(box_rect);
        let x = |s: f64| r.left() + r.width() * s as f32;
        let s = |v: Pos2| f64::from(((v.x - r.left()) / r.width().max(1.)).clamp(0., 1.));
        let (start, down, release, cancel, mouse) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.pointer.interact_pos(),
            )
        });
        if cancel
            || self.slider.as_ref().is_some_and(|m| {
                m.rect != r
                    || m.row != app.selected
                    || m.before != app.snapshot
                    || !down && !release
            })
        {
            self.slider = None;
        } else if let Some(pos) = mouse.filter(|_| resp.contains_pointer()) {
            let near = g
                .stops
                .iter()
                .enumerate()
                .map(|(i, v)| (i, (x(v.at) - pos.x).abs()))
                .filter(|(_, d)| *d < 8.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|v| v.0);
            if resp.double_clicked() {
                self.slider = None;
                self.stop = near.unwrap_or_else(|| add(g, score, s(pos)));
            } else if resp.secondary_clicked() {
                if let Some(i) = near {
                    g.stops.remove(i);
                    self.stop = i.saturating_sub(1);
                }
            } else if start && let Some(i) = near {
                self.stop = i;
                self.slider = Some(Slide {
                    index: i,
                    at: g.stops[i].at,
                    rect: r,
                    row: app.selected,
                    before: app.snapshot.clone(),
                });
            }
        }
        if let Some(m) = &mut self.slider
            && let Some(pos) = mouse
            && (resp.dragged() || resp.drag_stopped())
        {
            m.at = s(pos);
        }
        if release && let Some(m) = self.slider.take() {
            self.stop = reposition(g, m.index, m.at);
        }
        let mut preview = g.clone();
        let active = self
            .slider
            .as_ref()
            .map_or(self.stop, |m| reposition(&mut preview, m.index, m.at));
        for i in 0..112 {
            let a = i as f64 / 112.;
            let b = (i + 1) as f64 / 112.;
            let rgb = preview
                .gradient(score, (a + b) / 2.)
                .unwrap_or([0.14, 0.19, 0.25]);
            p.rect_filled(
                Rect::from_min_max(pos2(x(a), r.top()), pos2(x(b) + 0.5, r.bottom())),
                0.,
                color(rgb),
            );
        }
        p.rect_stroke(r, 3., (1., DIM), StrokeKind::Inside);
        for (i, k) in preview.stops.iter().enumerate() {
            let pos = pos2(x(k.at), r.center().y);
            p.vline(
                pos.x,
                box_rect.y_range(),
                (if i == active { 2. } else { 1. }, INK),
            );
            p.circle_filled(pos, 5., color(k.color.resolve(score).unwrap_or_default()));
            p.circle_stroke(
                pos,
                if i == active { 6. } else { 5. },
                (
                    if i == active { 2. } else { 1. },
                    if i == active { MINT } else { Color32::WHITE },
                ),
            );
        }
        resp.on_hover_text("双击添加 · 拖动调整 · 右击删除 · Esc 取消拖动");
    }
}
fn mask(ui: &mut Ui, track: &mut Track) {
    slider(ui, "染色强度", &mut track.amount, 0., 1.);
    ui.small("沿本笔弧长控制共享渐变和本笔调色，保留原有颗粒尺寸。");
    arc_mask(ui, &mut track.mask);
}
pub(super) fn arc_mask(ui: &mut Ui, mask: &mut Vec<(f64, f64)>) {
    ui.horizontal_wrapped(|ui| {
        if button(ui, "只染尖端") {
            *mask = vec![(0., 0.), (0.42, 0.), (1., 1.)];
        }
        if button(ui, "只染中段") {
            *mask = vec![(0., 0.), (0.5, 1.), (1., 0.)];
        }
        if button(ui, "全笔") {
            mask.clear();
        }
    });
    let mut del = None;
    for (i, (s, w)) in mask.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add(
                egui::DragValue::new(s)
                    .range(0.0..=1.)
                    .speed(0.002)
                    .prefix("弧长 "),
            );
            ui.add(
                egui::DragValue::new(w)
                    .range(0.0..=1.)
                    .speed(0.002)
                    .prefix("权重 "),
            );
            if ui.small_button("×").clicked() {
                del = Some(i);
            }
        });
    }
    if let Some(i) = del {
        mask.remove(i);
    }
    if mask.len() < 64 && button(ui, "插入遮罩点") {
        let mut values = vec![0.];
        values.extend(mask.iter().map(|v| v.0));
        values.push(1.);
        let pair = values
            .windows(2)
            .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))
            .unwrap();
        mask.push(((pair[0] + pair[1]) * 0.5, 1.));
        mask.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
}
