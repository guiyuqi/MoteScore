//! Diagnostics live on the moving material arc. They never change brightness.
use super::*;
use mcfx::effect::stroke::palette::light::Watch;

fn push(stack: &mut Lighting, id: &str, s: f64, t: u32, d: u32) -> Option<usize> {
    if stack.watches.len() >= 8 || d < 2 {
        return None;
    }
    let n = stack.watches.len();
    let pin = t.clamp(1, d - 1);
    stack.watches.push(Watch {
        layer: id.into(),
        arc: [(s - 0.08).max(0.), (s + 0.08).min(1.)],
        start: pin.saturating_sub(8),
        pin,
        end: (pin + 9).min(d),
        tolerance: 0.01,
    });
    Some(n)
}
impl Board {
    pub(in crate::studio::pen::appearance::colors) fn mark(
        &mut self,
        app: &mut Studio,
        ui: &Ui,
        r: &Response,
        m: &mut Model,
        s: Option<f64>,
    ) -> bool {
        if self.page != Page::Watch {
            return false;
        }
        if let Some(s) = s
            && r.clicked()
            && !ui.input(|i| i.modifiers.alt || i.key_down(egui::Key::Space))
        {
            let duration = app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(0) as u32;
            if let Some(n) = push(
                m.score.lighting.get_or_insert_with(Default::default),
                &m.id,
                s,
                app.tick,
                duration,
            ) {
                self.watch = n;
                m.commit(app);
            } else {
                app.message = "最多保护八处，作品需至少两刻".into();
            }
        }
        true
    }
    pub(in crate::studio::pen::appearance::colors) fn marks(
        &self,
        app: &Studio,
        r: &Response,
        p: &egui::Painter,
        m: &Model,
        line: &[Pos2],
    ) -> bool {
        if self.page != Page::Watch {
            return false;
        }
        p.text(
            r.rect.left_bottom() + vec2(14., -14.),
            Align2::LEFT_BOTTOM,
            if line.len() >= 2 {
                "点选笔触添加保护区   ·   金色为当前区间"
            } else {
                "选择一条笔触后可标记局部"
            },
            FontId::proportional(13.),
            DIM,
        );
        if line.len() > 1
            && let Some(l) = &m.score.lighting
        {
            for (i, w) in l
                .watches
                .iter()
                .enumerate()
                .filter(|(_, w)| w.layer == m.id)
            {
                let col = if self.watch == i {
                    GOLD
                } else if (w.start..w.end).contains(&app.tick) {
                    MINT
                } else {
                    DIM
                };
                let at = |n: usize| {
                    super::super::viewport::pos(
                        line,
                        w.arc[0] + (w.arc[1] - w.arc[0]) * n as f64 / 32.,
                    )
                };
                for n in 0..32 {
                    p.line_segment([at(n), at(n + 1)], (3., col));
                }
                for n in [0, 32] {
                    p.circle_filled(at(n), 4., col);
                }
                p.text(
                    at(16) - vec2(0., 10.),
                    Align2::CENTER_BOTTOM,
                    format!("{} · t{}", i + 1, w.pin),
                    FontId::proportional(13.),
                    col,
                );
            }
        }
        true
    }
    pub(super) fn watch_panel(
        &mut self,
        ui: &mut Ui,
        app: &mut Studio,
        stack: &mut Lighting,
        id: &str,
        t: u32,
        d: u32,
    ) {
        let stroke = app.doc["emitters"][app.selected]["source"]["kind"] == KIND;
        if stroke {
            ui.small("点击视口中当前笔触的一段。试色会分别检查这段弧线及关注刻，原色不变。");
        } else {
            ui.small("当前图层没有笔触弧长。可在「叠层」保护整层，或切换到一笔设置局部保护。");
        }
        if d < 2 {
            ui.label("复测需要至少两刻");
            return;
        }
        if stroke && stack.watches.len() < 8 && button(ui, "保护笔触中段") {
            self.watch = push(stack, id, 0.5, t, d).unwrap();
        }
        ui.horizontal_wrapped(|ui| {
            for (i, w) in stack.watches.iter().enumerate() {
                ui.selectable_value(
                    &mut self.watch,
                    i,
                    format!("{} · {} @{}", i + 1, w.layer, w.pin),
                );
            }
        });
        self.watch = self.watch.min(stack.watches.len().saturating_sub(1));
        let Some(w) = stack.watches.get_mut(self.watch) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            if button(ui, "定位保护区") {
                if let Some(i) = app.doc["emitters"]
                    .as_array()
                    .and_then(|e| e.iter().position(|x| x["id"] == w.layer))
                {
                    app.selected = i;
                }
                app.jump(w.pin);
            }
            if button(ui, "移到当前刻") {
                let pin = t.clamp(1, d - 1);
                w.start = pin.saturating_sub(w.pin - w.start);
                w.end = (pin + w.end - w.pin).min(d);
                w.pin = pin;
            }
        });
        let [a, b] = w.arc;
        // Imported watches may be narrower than the inspector's editing step.
        // Just viewing the tab must not expand such a protected interval.
        ui.add(Slider::new(&mut w.arc[0], 0.0..=(b - 0.001).max(a)).text("弧长起点"));
        ui.add(Slider::new(&mut w.arc[1], (a + 0.001).min(b)..=1.0).text("弧长终点"));
        ui.add(Slider::new(&mut w.start, 0..=w.pin).text("从"));
        ui.add(Slider::new(&mut w.pin, w.start.max(1)..=w.end - 1).text("关注刻"));
        ui.add(Slider::new(&mut w.end, w.pin + 1..=d).text("止 · 不含"));
        ui.add(
            Slider::new(&mut w.tolerance, 0.0..=0.2)
                .fixed_decimals(3)
                .text("退步容差"),
        );
        if button(ui, "移除保护区") {
            stack.watches.remove(self.watch);
        }
        ui.small("弧长 0 是笔根，1 是笔尖。第 0 刻无法复拍，最早关注第 1 刻。");
    }
}
