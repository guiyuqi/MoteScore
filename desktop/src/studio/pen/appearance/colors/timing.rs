use super::*;

pub(super) struct Drag {
    row: usize,
    before: Vec<u8>,
    rect: Rect,
    scope: Scope,
    from: u32,
    to: u32,
    grab: f32,
}
impl Editor {
    pub(in crate::studio::pen::appearance) fn lane(
        &mut self,
        app: &mut Studio,
        ui: &Ui,
        response: &Response,
        bar: Rect,
        duration: u32,
    ) {
        let Ok(mut m) = Model::load(app) else {
            return;
        };
        if self.tool == Tool::Light {
            self.lighting.lane(app, ui, response, bar, duration, &mut m);
            return;
        }
        let view = app.tools.view;
        let rect = response.rect;
        let draw = ui.painter_at(bar);
        let p = ui.painter_at(rect);
        let x = |tick| view.x(tick, bar.left(), bar.width());
        let t = |px| view.time(px, bar.left(), bar.width()).min(duration - 1);
        let h = ((bar.height() - 22.) / 3.).max(2.);
        let y = |index: usize| bar.top() + 21. + (index as f32 + 0.5) * h;
        let scopes = [Scope::Master, Scope::Shared, Scope::Local];
        let (down, start, release, cancel, del, mouse) = ui.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Delete),
                i.pointer.interact_pos(),
            )
        });
        if cancel
            || self.drag.as_ref().is_some_and(|d| {
                d.row != app.selected
                    || rect != d.rect
                    || d.before != app.snapshot
                    || !down && !release
            })
        {
            if let Some(d) = self.drag.take() {
                app.jump(d.from);
            }
        } else if let Some(pos) = mouse.filter(|p| response.contains_pointer() && bar.contains(*p))
        {
            let lane = (0..3).find(|&i| (y(i) - pos.y).abs() <= h * 0.50);
            if let Some(scope) = lane.map(|i| scopes[i]).filter(|s| m.scope(*s) == *s) {
                let mut g = m.grade(scope).clone();
                let near = g
                    .keys
                    .iter()
                    .filter(|k| view.contains(k.tick))
                    .map(|k| (k.tick, (x(k.tick) - pos.x).abs()))
                    .filter(|(_, d)| *d <= 9.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|v| v.0);
                if response.secondary_clicked() || del && !ui.ctx().wants_keyboard_input() {
                    if let Some(when) = near.or_else(|| del.then_some(app.tick)) {
                        g.keys.retain(|k| k.tick != when);
                        m.put(scope, g);
                        m.commit(app);
                    }
                    self.drag = None;
                } else if response.double_clicked() {
                    let tick = near.unwrap_or_else(|| t(pos.x));
                    if near.is_none() {
                        g.put_key(ToneKey {
                            tick,
                            tone: g.at(tick),
                            smooth: true,
                        });
                        m.put(scope, g);
                        m.commit(app);
                    }
                    self.drag = None;
                    self.tool = Tool::Grade;
                    self.scope = scope;
                    app.jump(tick);
                } else if start {
                    self.scope = scope;
                    self.tool = Tool::Grade;
                    app.running = false;
                    if let Some(from) = near {
                        app.jump(from);
                        self.drag = Some(Drag {
                            row: app.selected,
                            before: app.snapshot.clone(),
                            rect,
                            scope,
                            from,
                            to: from,
                            grab: pos.x - x(from),
                        });
                    } else {
                        app.jump(t(pos.x));
                    }
                }
            }
            if self.drag.is_none() && down && response.dragged() {
                app.jump(t(pos.x));
            }
        }
        if let Some(d) = &mut self.drag
            && let Some(pos) = mouse
        {
            d.to = t(pos.x - d.grab);
            app.jump(d.to);
            let mut g = m.grade(d.scope).clone();
            if d.to != d.from {
                if g.keys.iter().any(|k| k.tick == d.to) {
                    if release {
                        app.message = "该刻已有调色帧，两帧均保留".into();
                        app.jump(d.from);
                    }
                } else if let Some(k) = g.keys.iter_mut().find(|k| k.tick == d.from) {
                    k.tick = d.to;
                    g.keys.sort_by_key(|k| k.tick);
                    m.put(d.scope, g);
                    if release {
                        m.commit(app);
                    }
                }
            }
        }
        if release {
            self.drag = None;
        }
        let font = FontId::proportional(12.);
        let steps = (bar.width() / 70.).clamp(1., 22.) as u32;
        for i in 0..=steps {
            let at = view.first + (view.len() - 1) * i / steps;
            draw.vline(x(at), bar.y_range(), (1., Color32::from_white_alpha(18)));
            draw.text(
                pos2(x(at) + 3., bar.top() + 3.),
                Align2::LEFT_TOP,
                at.to_string(),
                font.clone(),
                DIM,
            );
        }
        p.text(
            pos2(rect.left() + 9., bar.top() + 4.),
            Align2::LEFT_TOP,
            "调色关键帧",
            font.clone(),
            DIM,
        );
        for (i, scope) in scopes.into_iter().enumerate() {
            let current = m.scope(self.scope) == scope;
            let enabled = m.scope(scope) == scope;
            let text = if !enabled {
                "共享 · 未关联"
            } else {
                scope.label()
            };
            p.text(
                pos2(rect.left() + 9., y(i)),
                Align2::LEFT_CENTER,
                text,
                font.clone(),
                if current { MINT } else { DIM },
            );
            let r = Rect::from_min_max(
                pos2(bar.left(), y(i) - h * 0.39),
                pos2(bar.right(), y(i) + h * 0.39),
            );
            if !enabled {
                draw.hline(bar.x_range(), y(i), (1., DIM));
                continue;
            }
            let grade = m.grade(scope);
            let n = view.len().clamp(1, 180);
            let dx = bar.width() / n as f32;
            for z in 0..n {
                let tick = view.first + ((view.len() - 1) * z) / (n - 1).max(1);
                let v = grade.paint(&m.score, tick, 0.5, [0.48, 0.52, 0.57], 1.);
                let a = bar.left() + z as f32 * dx;
                draw.rect_filled(
                    Rect::from_min_max(pos2(a, r.top()), pos2(a + dx + 0.6, r.bottom())),
                    0.,
                    color(v.map(|c| c * if current { 0.88 } else { 0.58 })),
                );
            }
            if current {
                draw.rect_stroke(r, 2., (1., MINT), StrokeKind::Inside);
            }
            if scope == Scope::Shared
                && let Some(f) = m.score.asset(&m.track.style).and_then(|a| a.flow)
            {
                draw.vline(x(f.start), r.y_range(), (2., GOLD));
                draw.text(
                    pos2(x(f.start) + 4., r.top()),
                    Align2::LEFT_TOP,
                    f.mode.label(),
                    font.clone(),
                    INK,
                );
            }
            for k in &grade.keys {
                let center = pos2(x(k.tick), y(i));
                let radius = if k.tick == app.tick && current {
                    7.
                } else {
                    5.
                };
                draw.add(egui::Shape::convex_polygon(
                    vec![
                        center - vec2(radius, 0.),
                        center - vec2(0., radius),
                        center + vec2(radius, 0.),
                        center + vec2(0., radius),
                    ],
                    if current { Color32::WHITE } else { GOLD },
                    (1.4, INK),
                ));
            }
        }
        if view.contains(app.tick) {
            draw.vline(x(app.tick), bar.y_range(), (1.4, Color32::WHITE));
        }
        response.clone().on_hover_text("双击轨道加帧 · 拖动改时 · 右击删除 · Esc 取消\n色带用中性底色预估弧长中点的各级调色。金线是共享传播起点或齐达刻。");
    }
}
