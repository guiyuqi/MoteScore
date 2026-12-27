use super::*;
use egui::{Button, Stroke, pos2};
use std::collections::BTreeMap;

pub(super) fn event_name(ev: Event) -> &'static str {
    match ev {
        Event::Born => "出生",
        Event::Contact => "碰撞",
        Event::Edge => "边沿",
        Event::Detach => "脱离",
        Event::Sleep => "休眠",
        Event::Expire => "结束",
        Event::Limit => "步数上限",
    }
}
fn magnitude(v: V) -> f64 {
    v.into_iter().map(|n| n * n).sum::<f64>().sqrt()
}
fn coords([x, y, z]: V) -> String {
    format!("{x:.3}  {y:.3}  {z:.3}")
}
impl Inspector {
    pub(in crate::studio::contact) fn selected<'a>(
        &self,
        report: &'a SimulationReport,
    ) -> Option<&'a Track> {
        report
            .tracks
            .get(self.track?)
            .filter(|track| Some(track.id) == self.track)
    }
    pub(in crate::studio::contact) fn select(&mut self, track: &Track, event: Option<usize>) {
        self.track = Some(track.id);
        self.emitter = track.emitter;
        self.event = event;
    }
}
impl Studio {
    #[cfg(test)]
    pub(in crate::studio) fn independent_preview(&mut self) {
        self.toggle_independent();
        self.contact.page = DEBUG;
        self.select_active_particle();
    }
    pub(super) fn select_active_particle(&mut self) {
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        let best = report
            .tracks
            .iter()
            .filter(|t| t.at(self.tick).is_some())
            .min_by_key(|t| {
                let distance = t
                    .events
                    .iter()
                    .filter(|r| r.event == Event::Contact)
                    .map(|r| r.tick.abs_diff(self.tick))
                    .min()
                    .unwrap_or(u32::MAX);
                (
                    distance,
                    t.emitter != self.contact.physics.emitter,
                    t.depth,
                    t.id,
                )
            })
            .or(report.tracks.first());
        if let Some(track) = best {
            self.contact.physics.select(track, None);
        }
    }
    pub(super) fn inspect_body(&mut self, ui: &mut Ui, p: &Program) {
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        if report.tracks.is_empty() {
            ui.label("当前没有实例。请检查来源、发射区间与点号。");
            return;
        }
        let ed = &mut self.contact.physics;
        if ed.selected(report).is_none() {
            ed.select(&report.tracks[0], None);
        }
        let mut current = ed.track.unwrap();
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("粒子");
            ui.add(
                DragValue::new(&mut current)
                    .prefix("#")
                    .range(0..=report.tracks.len() - 1),
            );
            if button(ui, "上一颗") {
                current = current.saturating_sub(1);
            }
            if button(ui, "下一颗") {
                current = (current + 1).min(report.tracks.len() - 1);
            }
        });
        let track = &report.tracks[current];
        if Some(current) != ed.track {
            ed.select(track, None);
            if track.at(self.tick).is_none() {
                jump = Some(track.birth);
            }
        }
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut ed.solo, "独奏"), "独奏粒子");
            hit(ui.checkbox(&mut ed.follow, "跟随"), "跟随粒子");
            hit(ui.checkbox(&mut ed.hidden, "显示省略点"), "显示省略点");
        });
        ui.small("点选粒子查看轨迹，点轨迹上的圆环定位碰撞。");
        ui.separator();
        let end = track.samples.last().map_or(track.birth, |s| s.tick);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                MINT,
                format!(
                    "发射器 {}   ·   第 {} 代",
                    track.emitter + 1,
                    track.depth + 1
                ),
            );
            if let Some(parent) = track.parent.and_then(|id| report.tracks.get(id))
                && button(ui, &format!("父粒子 #{}", parent.id))
            {
                ed.select(parent, None);
                jump = Some(
                    track
                        .birth
                        .min(parent.samples.last().map_or(parent.birth, |s| s.tick)),
                );
            }
        });
        ui.label(format!(
            "{}–{} t   ·   设定寿命 {} t",
            track.birth, end, track.life
        ));
        if let Some(s) = track.at(self.tick) {
            let status = if s.sleeping {
                "休眠"
            } else if self.tick == end {
                "末刻"
            } else {
                "运动"
            };
            let visible = if s.visible {
                "已绘制"
            } else if track
                .events
                .iter()
                .any(|h| h.tick == self.tick && h.action == Some(Action::Vanish))
            {
                "触面消散"
            } else {
                "绘制省略"
            };
            ui.colored_label(
                if s.visible { MINT } else { Color32::GOLD },
                format!(
                    "{} t   ·   {status}   ·   {visible}",
                    self.tick - track.birth
                ),
            );
            ui.monospace(coords(s.position));
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::GOLD, format!("速度 {:.4}", magnitude(s.velocity)))
                    .on_hover_text(coords(s.velocity));
                ui.colored_label(MINT, format!("合力 {:.4}", magnitude(s.force)))
                    .on_hover_text(coords(s.force));
                ui.colored_label(Color32::LIGHT_BLUE, "法线");
            });
        } else {
            ui.small("此刻无活动采样。点「出生」或「末刻」跳转。");
        }
        ui.horizontal_wrapped(|ui| {
            let contacts = || {
                track
                    .events
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.event == Event::Contact)
            };
            let prior = contacts().rev().find(|(i, r)| {
                r.tick < self.tick || (r.tick == self.tick && ed.event.is_some_and(|j| *i < j))
            });
            let next = contacts().find(|(i, r)| {
                r.tick > self.tick || (r.tick == self.tick && ed.event.is_none_or(|j| *i > j))
            });
            for (name, target) in [
                ("出生", Some((track.birth, None))),
                ("上次碰撞", prior.map(|(i, r)| (r.tick, Some(i)))),
                ("下次碰撞", next.map(|(i, r)| (r.tick, Some(i)))),
                ("末刻", Some((end, None))),
            ] {
                if hit(ui.add_enabled(target.is_some(), Button::new(name)), name)
                    && let Some((at, event)) = target
                {
                    ed.event = event;
                    jump = Some(at);
                }
            }
        });
        ui.separator();
        ui.label(format!("事件记录   ·   {} 条", track.events.len()));
        let active = ed
            .event
            .filter(|&i| track.events.get(i).is_some_and(|r| r.tick == self.tick))
            .or_else(|| track.events.iter().position(|r| r.tick == self.tick));
        let row = ui.text_style_height(&egui::TextStyle::Button) + 6.;
        egui::ScrollArea::vertical()
            .id_salt(("physics-events", track.id))
            .max_height(144.)
            .show_rows(ui, row, track.events.len(), |ui, range| {
                for i in range {
                    let r = &track.events[i];
                    let surface = r
                        .surface
                        .map_or(String::new(), |slot| format!(" · 面 {}", slot + 1));
                    let name = r
                        .action
                        .filter(|_| r.event == Event::Contact)
                        .map_or(event_name(r.event), |a| label(a, &ACTIONS));
                    if hit(
                        ui.selectable_label(
                            active == Some(i),
                            format!("{} t  +{:.1}%   {name}{surface}", r.tick, r.fraction * 100.),
                        ),
                        &format!("粒子事件{i}"),
                    ) {
                        ed.event = Some(i);
                        jump = Some(r.tick);
                    }
                }
            });
        if let Some(r) = active.map(|i| track.events[i]) {
            ui.small(format!(
                "{}   ·   刻内 {:.2}%",
                event_name(r.event),
                r.fraction * 100.
            ));
            ui.monospace(coords(r.position));
            if r.event != Event::Limit && button(ui, "为此事件设计图案") {
                ed.choose_event(report, track, active.unwrap());
                self.contact.page = GLYPH;
            }
            if let Some(s) = r.surface.filter(|&s| s < p.surfaces.len()) {
                if r.event == Event::Contact {
                    ui.small(format!("入射相对速度 {:.4} 格/刻", magnitude(r.velocity)));
                }
                if button(ui, "定位交互面") {
                    self.contact.surface = s;
                    self.contact.page = SURFACE;
                }
            }
        }
        if let Some(t) = jump {
            self.jump(t);
        }
    }

    pub(super) fn physics_budget(&mut self, ui: &mut Ui, p: &mut Program) {
        let sim = p.simulation.as_mut().unwrap();
        let Some(r) = self.effect.simulation_report() else {
            return;
        };
        ui.colored_label(MINT, "物理模拟");
        ui.horizontal_wrapped(|ui| {
            control(ui, "同时存活", &mut sim.max_live, 1, 4096);
            control(ui, "检测总量", &mut sim.max_tests, 1, 2_000_000);
        });
        ui.horizontal_wrapped(|ui| {
            control(ui, "每刻子步", &mut sim.max_impacts, 1, 16);
            control(ui, "子代上限", &mut sim.max_depth, 0, 3);
        });
        field(ui, "休眠速度", &mut sim.sleep, 0., 1.);
        for (title, num, limit) in [
            ("存活峰值", r.peak_live, sim.max_live),
            ("全程检测", r.tests, sim.max_tests),
        ] {
            let ratio = num as f32 / limit as f32;
            ui.add(
                egui::ProgressBar::new(ratio.min(1.))
                    .fill(if ratio > 0.9 {
                        Color32::GOLD
                    } else {
                        MINT.gamma_multiply(0.38)
                    })
                    .text(format!("{title}   {num} / {limit}")),
            );
        }
        ui.label(format!(
            "{} 个实例   ·   {} 次碰撞   ·   {} 休眠",
            r.tracks.len(),
            r.collisions,
            r.sleeping
        ));
        let peak = (r.peak_tests > 0
            && ui
                .horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "峰值 {} t  ·  {} 次检测",
                        r.peak_test_tick, r.peak_tests
                    ));
                    button(ui, "定位峰值")
                })
                .inner)
            .then_some(r.peak_test_tick as u32);
        ui.small("减少检测可延长发射间隔、缩短寿命。降低绘制密度只影响画面。");
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, "视觉输出");
            if button(ui, "隔刻绘制") {
                sim.visual_interval = 2;
            }
            if button(ui, "逐刻绘制") {
                sim.visual_interval = 1;
            }
        });
        ui.horizontal_wrapped(|ui| {
            control(ui, "采样间隔", &mut sim.visual_interval, 1, 60);
            control(ui, "每刻点数", &mut p.budget, 0, 16384);
        });
        ui.horizontal_wrapped(|ui| {
            control(ui, "每刻事件", &mut p.per_tick, 1, 256);
            control(ui, "事件总数", &mut p.max_events, 1, 4096);
        });
        field(ui, "合并距离", &mut p.merge, 0., 64.);
        ui.small("点数 0 表示不额外限制。点数、事件与合并距离也用于「空间交互」。");
        ui.label(format!("输出 {} 点   ·   省略 {} 点", r.emitted, r.dropped));
        if r.interval_dropped > 0 {
            ui.small(format!(
                "按间隔跳过 {} 点，逐刻绘制可取消跳过。",
                r.interval_dropped
            ));
        }
        if r.budget_dropped > 0 {
            ui.colored_label(
                Color32::GOLD,
                format!("每刻点数不足，省略 {} 点。", r.budget_dropped),
            );
            if r.trail_dropped > 0 {
                ui.small(format!("其中拖尾 {} 点，可缩短拖尾。", r.trail_dropped));
            }
            if r.key_dropped > 0 {
                ui.colored_label(
                    Color32::GOLD,
                    format!(
                        "其中关键点 {} 个，请错开发射或提高每刻点数。",
                        r.key_dropped
                    ),
                );
            }
        }
        if r.merged > 0 {
            ui.small(format!(
                "合并 {} 次同类效果，缩小合并距离可拆分。",
                r.merged
            ));
        }
        if r.clipped > 0 {
            ui.small(format!("片尾截断 {} 点，可提前停止发射。", r.clipped));
        }
        if r.over_budget > 0 {
            ui.colored_label(
                Color32::GOLD,
                format!("已有图层超额 {} 刻，请检查原始点数。", r.over_budget),
            );
        }
        if r.limited > 0 {
            ui.separator();
            ui.colored_label(Color32::GOLD, format!("限流 {} 次", r.limited));
            for (count, name, hint) in [
                (r.live_limited, "存活满额", "缩短寿命或错开发射"),
                (r.depth_limited, "子代超限", "检查连锁深度"),
                (r.step_limited, "子步用尽", "检查高速反弹或增加每刻子步"),
                (r.event_limited, "效果事件超限", "检查每刻事件与事件总数"),
            ] {
                if count > 0 {
                    ui.small(format!("{name} {count} 次，{hint}。"));
                }
            }
        }
        if let Some(t) = artwork::summary(ui, r, &mut self.contact.physics) {
            self.contact.page = GLYPH;
            self.jump(t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
        } else if let Some(tick) = peak {
            self.jump(tick);
        }
    }
    pub(in crate::studio::contact) fn physics_timeline(
        &mut self,
        ui: &Ui,
        rect: Rect,
        response: &egui::Response,
    ) {
        if self.instance_lane_open() {
            self.ensemble_lane(ui, rect, response);
            return;
        }
        let view = self.tools.view;
        let paint = ui.painter_at(rect);
        let x = |t| view.x(t, rect.left(), rect.width());
        let mut markers = BTreeMap::<u32, (usize, usize, usize)>::new();
        let ed = &self.contact.physics;
        if let Some(r) = self.effect.simulation_report() {
            if self.contact.page == GLYPH
                && let Some((_, item)) = ed.selected_glyph(r)
            {
                let area = Rect::from_min_max(
                    pos2(x(item.start), rect.top() + 2.),
                    pos2(x(item.end.saturating_add(1)), rect.bottom() - 2.),
                )
                .intersect(rect);
                if area.is_positive() {
                    paint.rect_filled(area, 3., MINT.gamma_multiply(0.22));
                }
            }
            let selected = ed
                .selected(r)
                .filter(|_| matches!(self.contact.page, DEBUG | GLYPH));
            if let Some(t) = selected {
                let y = rect.bottom() - 4.;
                paint.line_segment(
                    [
                        pos2(x(t.birth), y),
                        pos2(x(t.samples.last().map_or(t.birth, |s| s.tick)), y),
                    ],
                    Stroke::new(3_f32, MINT),
                );
            }
            let tracks = selected
                .filter(|_| {
                    if self.contact.page == GLYPH {
                        ed.art.solo
                    } else {
                        ed.solo
                    }
                })
                .map_or(&r.tracks[..], std::slice::from_ref);
            for t in tracks {
                for (i, event) in t.events.iter().enumerate() {
                    if event.event == Event::Limit
                        || (self.contact.page != GLYPH && event.event != Event::Contact)
                        || !view.contains(event.tick)
                    {
                        continue;
                    }
                    let entry = markers.entry(event.tick).or_insert((t.id, i, 0));
                    if Some(t.id) == ed.track
                        && (t.id != entry.0
                            || (self.contact.page == GLYPH && ed.event == Some(entry.1)))
                    {
                        entry.0 = t.id;
                        entry.1 = i;
                    }
                    entry.2 += 1;
                }
            }
        }
        let peak = markers.values().map(|r| r.2).max().unwrap_or(1) as f32;
        for (&time, &(id, _, n)) in &markers {
            let base = rect.bottom() - 9.;
            let y = base - 6. - n as f32 / peak * (rect.height() - 39.).max(0.);
            let c = if Some(id) == ed.track {
                MINT
            } else {
                Color32::GOLD
            };
            paint.vline(x(time), y..=base, (1.7, c));
            paint.circle_filled(pos2(x(time), y), 3., c);
            #[cfg(test)]
            if self.contact.page == GLYPH {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::new(("glyph_marker", time)), pos2(x(time), y))
                });
            }
        }
        if (response.clicked() || response.dragged())
            && let Some(at) = response.interact_pointer_pos()
        {
            let mut t = view.time(at.x, rect.left(), rect.width());
            if response.clicked()
                && let Some((&time, &(id, i, _))) = markers
                    .iter()
                    .min_by(|a, b| (x(*a.0) - at.x).abs().total_cmp(&(x(*b.0) - at.x).abs()))
                && (x(time) - at.x).abs() < 6.
                && let Some(report) = self.effect.simulation_report()
                && let Some(track) = report.tracks.get(id)
            {
                if self.contact.page == GLYPH {
                    self.contact.physics.choose_event(report, track, i);
                    if clip::double_tap(response, time) {
                        self.contact.physics.art.open_clip = true;
                    }
                } else {
                    self.contact.physics.select(track, Some(i));
                    self.contact.page = DEBUG;
                }
                t = time;
            } else if self.contact.page != GLYPH {
                self.contact.physics.event = None;
            }
            self.jump(t);
        }
        if view.contains(self.tick) {
            paint.vline(x(self.tick), rect.y_range(), (1.4, MINT));
        }
    }
}
