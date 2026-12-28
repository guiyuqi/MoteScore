use super::{DIM, EDGE, INK, MINT, Studio};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Shape, Ui, pos2, vec2};
use mcfx::effect::{CAPACITY, LoadTick};
const GOLD: Color32 = Color32::from_rgb(255, 192, 102);
const RED: Color32 = Color32::from_rgb(255, 112, 100);
fn value(v: &LoadTick, m: usize) -> u64 {
    match m {
        0 => v.commands,
        1 => v.requested,
        2 => v.alive(),
        _ => v.upper(),
    }
}
impl Studio {
    pub(super) fn load_chart(&mut self, ui: &mut Ui, height: f32) {
        let (rect, r) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4, INK);
        let solo = self.tools.solo && self.tools.layers;
        let active_id = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
        let forecast =
            if self.tab == super::Tab::Budget && !self.tools.layers && self.perf.error.is_none() {
                self.perf.forecast.as_ref()
            } else {
                None
            };
        let family = solo
            .then(|| self.effect.family_profile(active_id))
            .flatten();
        let Some(load) = (if let Some(f) = forecast {
            Some(&f.after[..])
        } else if solo {
            family.as_deref()
        } else {
            self.effect.load_profile()
        }) else {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                if solo {
                    "请选中可见图层，或关闭单看选层"
                } else {
                    "超过一百万次图层触发，请减少触发次数后查看负载"
                },
                FontId::proportional(14.),
                GOLD,
            );
            return;
        };
        let plot = Rect::from_min_max(rect.min + vec2(67., 34.), rect.max - vec2(21., 24.));
        self.tools.wheel(ui, plot);
        let view = self.tools.view;
        let m = self.tools.metric;
        let active = &load[view.first as usize..=view.end as usize];
        let baseline = forecast.map(|f| &f.before[view.first as usize..=view.end as usize]);
        let peak = active.iter().map(|v| value(v, m)).max().unwrap();
        let at = view.first + active.iter().position(|v| value(v, m) == peak).unwrap() as u32;
        let label = ["粒子命令", "新生粒子", "预计存活", "存活上界"][m];
        let risk = if active.iter().any(|v| v.worst_queue() > CAPACITY) {
            ("预计超限", RED)
        } else if active.iter().any(|v| v.queue_upper() > CAPACITY) {
            ("可能超限", GOLD)
        } else {
            ("队列正常", MINT)
        };
        let x = |t| view.x(t, plot.left(), plot.width());
        let ceiling = baseline
            .and_then(|b| b.iter().map(|t| value(t, m)).max())
            .unwrap_or(0)
            .max(peak);
        let y = |v: u64| plot.bottom() - v as f32 / ceiling.max(1) as f32 * plot.height();
        let hover = r
            .hover_pos()
            .map(|p| view.time(p.x, plot.left(), plot.width()));
        let tick = hover.unwrap_or(self.tick);
        let current = load[tick as usize];
        let font = FontId::proportional(13.);
        let prefix = if solo {
            "选层 · ".into()
        } else if forecast.is_some() {
            format!("{} 实例 · ", self.perf.instances)
        } else {
            String::new()
        };
        p.text(
            rect.min + vec2(12., 14.),
            Align2::LEFT_CENTER,
            format!(
                "{}{label}  /  {tick} t   ·   {}",
                prefix,
                value(&current, m)
            ),
            font.clone(),
            MINT,
        );
        let peak_button = ui.put(
            Rect::from_center_size(pos2(rect.center().x, rect.top() + 14.), vec2(184., 23.)),
            egui::Button::new(format!("定位峰值   {peak}  ·  {at} t")).frame(false),
        );
        p.text(
            pos2(rect.right() - 12., rect.top() + 14.),
            Align2::RIGHT_CENTER,
            format!(
                "{}   /   {}",
                if forecast.is_some() {
                    "金线 原始"
                } else if self.doc["timeline"]["loop"] == true {
                    "循环稳态"
                } else {
                    "单次播放"
                },
                risk.0
            ),
            font.clone(),
            risk.1,
        );
        for v in [0, ceiling / 2, ceiling] {
            p.hline(plot.x_range(), y(v), (1., EDGE));
            p.text(
                pos2(plot.left() - 8., y(v)),
                Align2::RIGHT_CENTER,
                v.to_string(),
                FontId::monospace(11.),
                DIM,
            );
        }
        let step = view.len().div_ceil((plot.width() / 67.).max(1.) as u32);
        for t in (view.first..=view.end).step_by(step as usize) {
            p.vline(x(t), plot.y_range(), (1., EDGE));
            p.text(
                pos2(x(t), plot.bottom() + 6.),
                Align2::CENTER_TOP,
                format!("{t}"),
                FontId::monospace(11.),
                DIM,
            );
        }
        // Preserve brief spikes, even at 72,000 ticks in one viewport.
        let stride = view.len().div_ceil(plot.width().max(1.) as u32) as usize;
        let width =
            (plot.width() / (view.len() - 1).max(1) as f32 * stride as f32 * 0.76).clamp(1., 20.);
        let color = [
            Color32::from_rgb(128, 172, 255),
            GOLD,
            MINT,
            Color32::from_rgb(199, 161, 255),
        ][m];
        let mut line = Vec::new();
        for (i, chunk) in active.chunks(stride).enumerate() {
            let v = chunk.iter().map(|t| value(t, m)).max().unwrap();
            let px = x(view.first + (i * stride) as u32);
            let c = if chunk.iter().any(|t| t.worst_queue() > CAPACITY) {
                RED
            } else {
                color
            };
            if v > 0 {
                p.rect_filled(
                    Rect::from_min_max(
                        pos2(px - width * 0.5, y(v).min(plot.bottom() - 1.)),
                        pos2(px + width * 0.5, plot.bottom()),
                    ),
                    1,
                    c.gamma_multiply(if m < 2 { 0.9 } else { 0.32 }),
                );
            }
            line.push(pos2(px, y(v)));
        }
        if m >= 2 && line.len() > 1 {
            p.add(Shape::line(line, (1.6, color)));
        }
        if let Some(orig) = baseline {
            let path: Vec<_> = orig
                .chunks(stride)
                .enumerate()
                .map(|(i, c)| {
                    pos2(
                        x(view.first + (i * stride) as u32),
                        y(c.iter().map(|t| value(t, m)).max().unwrap()),
                    )
                })
                .collect();
            if path.len() > 1 {
                p.add(Shape::line(path, (1.45, GOLD)));
            } else if let Some(point) = path.first() {
                p.circle_filled(*point, 3., GOLD);
            }
        }
        if view.contains(self.tick) {
            p.vline(x(self.tick), plot.y_range(), (1.4, Color32::WHITE));
        }
        if let Some(t) = hover {
            p.vline(x(t), plot.y_range(), (1., GOLD));
            p.circle_filled(pos2(x(t), y(value(&current, m))), 3.5, GOLD);
            let culprit = if let Some(f) = forecast {
                format!(
                    "原始{} {}   ·   当前{} {}",
                    label,
                    value(&f.before[t as usize], m),
                    label,
                    value(&current, m)
                )
            } else if solo {
                format!("选层  ·  {active_id}")
            } else {
                self.effect
                    .busiest(t)
                    .map(|(id, n)| {
                        let name = self.doc["emitters"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|l| l["id"] == id)
                            .and_then(|l| l["label"].as_str())
                            .unwrap_or(id);
                        format!("新生最多   {name}   ·   {n} 颗")
                    })
                    .unwrap_or_else(|| "本 tick 没有新发射".into())
            };
            r.clone().on_hover_text(format!("{t} tick   ·   命令 {}   新生 {}\n预计存活 {}   上界 {}\n{culprit}\n最繁忙队列预计 {} / {CAPACITY}\n每位观察者的需求估算，未扣除距离、画质或淘汰。",current.commands,current.requested,current.alive(),current.upper(),current.worst_queue()));
        }
        #[cfg(test)]
        {
            self.tools.chart = Some((plot, peak_button.rect));
        }
        if peak_button.clicked() {
            self.jump(at);
        } else if (r.clicked() || r.dragged())
            && let Some(pos) = r.interact_pointer_pos()
            && pos.y >= plot.top() - 4.
        {
            self.jump(view.time(pos.x, plot.left(), plot.width()));
        }
    }
}

impl Studio {
    pub(super) fn layer_inspector(&mut self, ui: &mut Ui) {
        let t = self.tick;
        let metric = self.tools.metric;
        let label = ["命令", "新生", "预计存活", "存活上界"][metric];
        let Some(full) = self.effect.load_profile() else {
            ui.label("计算量超出图表上限。");
            return;
        };
        let total = value(&full[t as usize], metric);
        ui.horizontal(|ui| {
            ui.colored_label(MINT, format!("{t} t   ·   {label}   {total}"));
            ui.toggle_value(&mut self.tools.solo, "单看选层")
                .on_hover_text("只切换负载曲线，保留画面和导出内容");
        });
        if let Some(band) = self.effect.lifetime_range() {
            ui.collapsing("原稿在场峰值与安全余量", |ui|{
                ui.label(format!("预测 {}  ·  90% 区间 {}–{}",band.expected,band.lower,band.upper));
                ui.label(format!("建议预留 {} 颗  ·  合批压力 {}",band.reserve,band.stress));
                ui.small("整件作品在发布抽稀前的独立寿命模型。合批模拟下一刻提前收到，单独列出，不计入区间。");
            });
        }
        ui.colored_label(DIM, "含关联副本。点击图层或峰值跳转。");
        let mut rows = Vec::new();
        for (i, l) in self.doc["emitters"].as_array().unwrap().iter().enumerate() {
            let node = super::Node::Layer(i);
            if !node.visible(&self.doc) {
                continue;
            }
            let Some(data) = self.effect.family_profile(l["id"].as_str().unwrap()) else {
                ui.label("图层数 × 时长超过 100 万，暂不展开分层曲线。");
                return;
            };
            let current = value(&data[t as usize], metric);
            let at = data
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| std::cmp::Reverse(value(v, metric)))
                .unwrap()
                .0;
            let sum = data.iter().map(|v| v.commands).sum::<u64>();
            rows.push((i, current, value(&data[at], metric), at as u32, sum));
        }
        rows.sort_by_key(|r| std::cmp::Reverse((r.1, r.4)));
        let mut action = None;
        for (i, current, peak, at, sum) in rows {
            let name = super::Node::Layer(i).caption(&self.doc);
            let fraction = current as f32 / total.max(1) as f32;
            let col = if self.selected == i {
                MINT
            } else {
                Color32::from_rgb(123, 168, 228)
            };
            ui.add_space(4.);
            ui.horizontal(|ui| {
                if ui
                    .add_sized(
                        [156., 22.],
                        egui::Button::selectable(self.selected == i, name).truncate(),
                    )
                    .on_hover_text(name)
                    .clicked()
                {
                    action = Some((i, None));
                }
                ui.colored_label(col, format!("{current}  {:.0}%", fraction * 100.));
            });
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.), Sense::hover());
            ui.painter().rect_filled(bar, 2, EDGE);
            if current > 0 {
                ui.painter().rect_filled(
                    Rect::from_min_size(bar.min, vec2(bar.width() * fraction.min(1.), 4.)),
                    2,
                    col,
                );
            }
            ui.horizontal(|ui| {
                if ui.small_button(format!("峰 {peak} · {at}t")).clicked() {
                    action = Some((i, Some(at)));
                }
                ui.colored_label(DIM, format!("周期 {sum} 条命令"));
            });
        }
        if metric == 2 {
            ui.colored_label(DIM, "各层存活估计独立取整，占比之和可能略有出入。");
        }
        if let Some((i, at)) = action {
            self.focus_node(super::Node::Layer(i));
            if let Some(t) = at {
                self.jump(t);
            }
        }
    }
}
