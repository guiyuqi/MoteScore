use super::*;
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Space,
    Tone,
    Focus,
}
pub(in crate::studio::pen::appearance::colors) struct Shift {
    source: Vec<u8>,
    row: usize,
    layer: usize,
    kind: Kind,
    from: u32,
    to: u32,
    grab: f32,
    rect: Rect,
}
impl Kind {
    fn times(self, s: &Lighting, index: usize) -> Vec<u32> {
        let l = s.layers.get(index);
        match self {
            Self::Space => l
                .into_iter()
                .flat_map(|x| x.keys.iter().map(|k| k.tick))
                .collect(),
            Self::Tone => l
                .into_iter()
                .flat_map(|x| x.grade.keys.iter().map(|k| k.tick))
                .collect(),
            Self::Focus => s.attention.keys.iter().map(|k| k.tick).collect(),
        }
    }
    fn add(self, s: &mut Lighting, index: usize, tick: u32, id: &str) {
        if self == Self::Focus {
            s.attention.enabled = true;
            s.attention.put(FocusKey {
                tick,
                subjects: vec![id.into()],
                amount: 1.,
                smooth: true,
            });
        } else if let Some(l) = s.layers.get_mut(index) {
            if self == Self::Space {
                l.key(tick, l.at(tick));
            } else {
                l.grade.put_key(ToneKey {
                    tick,
                    tone: l.grade.at(tick),
                    smooth: true,
                });
            }
        }
    }
    fn update(self, s: &mut Lighting, index: usize, from: u32, to: Option<u32>) {
        if self == Self::Focus {
            if let Some(i) = s.attention.keys.iter().position(|k| k.tick == from) {
                let mut k = s.attention.keys.remove(i);
                if let Some(t) = to {
                    k.tick = t;
                    s.attention.put(k);
                }
            }
        } else if let Some(l) = s.layers.get_mut(index) {
            if self == Self::Space {
                if let Some(i) = l.keys.iter().position(|k| k.tick == from) {
                    let mut k = l.keys.remove(i);
                    if let Some(t) = to {
                        k.tick = t;
                        l.keys.push(k);
                        l.keys.sort_by_key(|k| k.tick);
                    }
                }
            } else if let Some(i) = l.grade.keys.iter().position(|k| k.tick == from) {
                let mut k = l.grade.keys.remove(i);
                if let Some(t) = to {
                    k.tick = t;
                    l.grade.put_key(k);
                }
            }
        }
    }
}
impl Board {
    pub(in crate::studio::pen::appearance::colors) fn lane(
        &mut self,
        app: &mut Studio,
        ui: &Ui,
        response: &Response,
        bar: Rect,
        duration: u32,
        m: &mut Model,
    ) {
        let view = app.tools.view;
        let rect = response.rect;
        let draw = ui.painter_at(bar);
        let labels = ui.painter_at(rect);
        let x = |tick| view.x(tick, bar.left(), bar.width());
        let t = |px| view.time(px, bar.left(), bar.width()).min(duration - 1);
        let h = ((bar.height() - 22.) / 3.).max(2.);
        let y = |i: usize| bar.top() + 21. + (i as f32 + 0.5) * h;
        let kinds = [
            (Kind::Space, "空间", Page::Space),
            (Kind::Tone, "光调", Page::Tone),
            (Kind::Focus, "焦点", Page::Focus),
        ];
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
        let mut s = m.score.lighting.clone().unwrap_or_default();
        let mut commit = false;
        if cancel
            || self.timing.as_ref().is_some_and(|d| {
                d.row != app.selected
                    || d.layer != self.index
                    || rect != d.rect
                    || d.source != app.snapshot
                    || !down && !release
            })
        {
            if let Some(d) = self.timing.take() {
                app.jump(d.from);
            }
        } else if let Some(mouse) =
            mouse.filter(|p| response.contains_pointer() && bar.contains(*p))
        {
            if let Some(i) = (0..3).find(|&i| (mouse.y - y(i)).abs() <= h * 0.5) {
                let (kind, _, page) = kinds[i];
                if kind == Kind::Focus || self.index < s.layers.len() {
                    let a = kind.times(&s, self.index);
                    let near = a
                        .iter()
                        .copied()
                        .filter(|&tick| view.contains(tick) && (x(tick) - mouse.x).abs() <= 9.)
                        .min_by(|&a, &b| (x(a) - mouse.x).abs().total_cmp(&(x(b) - mouse.x).abs()));
                    if response.secondary_clicked() || del && !ui.ctx().wants_keyboard_input() {
                        if let Some(from) = near
                            .or_else(|| del.then_some(app.tick))
                            .filter(|f| a.contains(f))
                        {
                            kind.update(&mut s, self.index, from, None);
                            commit = true;
                        }
                        self.timing = None;
                    } else if response.double_clicked() {
                        let tick = near.unwrap_or_else(|| t(mouse.x));
                        if !a.contains(&tick) {
                            kind.add(&mut s, self.index, tick, &m.id);
                            commit = true;
                        }
                        self.timing = None;
                        self.page = page;
                        app.jump(tick);
                    } else if start {
                        self.page = page;
                        app.jump(near.unwrap_or_else(|| t(mouse.x)));
                        if let Some(from) = near {
                            self.timing = Some(Shift {
                                row: app.selected,
                                layer: self.index,
                                source: app.snapshot.clone(),
                                rect,
                                kind,
                                from,
                                to: from,
                                grab: mouse.x - x(from),
                            });
                        }
                    }
                }
            }
            if self.timing.is_none() && down && response.dragged() {
                app.jump(t(mouse.x));
            }
        }
        if let Some(g) = &mut self.timing
            && let Some(mouse) = mouse
        {
            g.to = t(mouse.x - g.grab);
            app.jump(g.to);
            if g.to != g.from {
                if g.kind.times(&s, g.layer).contains(&g.to) {
                    if release {
                        app.jump(g.from);
                        app.message = "目标位置已有帧，未覆盖".into();
                    }
                } else {
                    g.kind.update(&mut s, g.layer, g.from, Some(g.to));
                    commit = release;
                }
            }
        }
        if release {
            self.timing = None;
        }
        if commit {
            if !s.unified && app.doc["emitters"][m.row]["source"]["kind"] != KIND {
                if m.score.lighting.is_some() {
                    app.message = "请到「联动」启用统一光色后再编辑此层。".into();
                    return;
                }
                s.unified = true;
            }
            m.score.lighting = (*s != Lighting::default()).then(|| s.clone());
            m.commit(app);
        }
        let font = FontId::proportional(12.);
        labels.text(
            pos2(rect.left() + 9., bar.top() + 3.),
            Align2::LEFT_TOP,
            "光色关键帧",
            font.clone(),
            DIM,
        );
        let n = (bar.width() / 70.).clamp(1., 22.) as u32;
        for i in 0..=n {
            let a = view.first + (view.len() - 1) * i / n;
            draw.vline(x(a), bar.y_range(), (1., Color32::from_white_alpha(16)));
            draw.text(
                pos2(x(a) + 3., bar.top() + 3.),
                Align2::LEFT_TOP,
                a.to_string(),
                font.clone(),
                DIM,
            );
        }
        let light = s.layers.get(self.index);
        for (i, (kind, title, page)) in kinds.into_iter().enumerate() {
            let active = self.page == page;
            labels.text(
                pos2(rect.left() + 9., y(i)),
                Align2::LEFT_CENTER,
                title,
                font.clone(),
                if active { MINT } else { DIM },
            );
            draw.hline(bar.x_range(), y(i), (1., Color32::from_white_alpha(40)));
            if kind != Kind::Focus && light.is_none() {
                continue;
            }
            let strip = Rect::from_min_max(
                pos2(bar.left(), y(i) - h * 0.38),
                pos2(bar.right(), y(i) + h * 0.38),
            );
            let n = view.len().clamp(1, 160);
            let dx = bar.width() / n as f32;
            for j in 0..n {
                let tick = view.first + (view.len() - 1) * j / (n - 1).max(1);
                let rgb = match kind {
                    Kind::Space => times([0.33, 0.96, 0.84], light.unwrap().at(tick).amount),
                    Kind::Tone => {
                        light
                            .unwrap()
                            .grade
                            .paint(&m.score, tick, 0.5, [0.48, 0.52, 0.57], 1.)
                    }
                    Kind::Focus => {
                        let [a, b] = s.attention.weights(tick, &m.id, None);
                        plus(times([1., 0.73, 0.26], a), times([0.26, 0.4, 0.61], b))
                    }
                };
                let left = bar.left() + dx * j as f32;
                draw.rect_filled(
                    Rect::from_min_max(
                        pos2(left, strip.top()),
                        pos2(left + dx + 0.6, strip.bottom()),
                    ),
                    0.,
                    color(times(rgb, if active { 0.85 } else { 0.54 })),
                );
            }
            if active {
                draw.rect_stroke(strip, 1., (1., MINT), StrokeKind::Inside);
            }
            for k in kind.times(&s, self.index) {
                let c = pos2(x(k), y(i));
                let r = if k == app.tick && active { 7. } else { 5. };
                draw.add(egui::Shape::convex_polygon(
                    vec![
                        c + vec2(-r, 0.),
                        c + vec2(0., r),
                        c + vec2(r, 0.),
                        c + vec2(0., -r),
                    ],
                    if active { Color32::WHITE } else { GOLD },
                    (1.2, INK),
                ));
            }
        }
        if view.contains(app.tick) {
            draw.vline(x(app.tick), bar.y_range(), (1.4, Color32::WHITE));
        }
        response.clone().on_hover_text("双击加帧 · 拖动改时 · 右击删除 · Esc 取消\n空间轨为光区强度，光调轨为中性底色预估。焦点轨显示选中笔的显式主体与背景权重。");
    }
}
