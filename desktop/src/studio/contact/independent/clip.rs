//! A clip is stored on an event rule. The chosen occurrence, the return path
//! and all audition state stay in the inspector and never enter the document.
use super::artwork::float as scalar;
use super::*;
use crate::view::Camera;
use mcfx::effect::contact::independent::{Attach, Binding, ClipLayer, CurveEase, Glyph, PoseKey};
mod lane;

#[derive(PartialEq)]
enum KeyEdit {
    Insert,
    Delete,
    Duplicate,
    DeletePoint,
    DuplicatePoint,
}

// egui counts clicks globally, including the button that just switched panels.
// Restrict double taps to one target so a quick return and two marker clicks
// still open the clip, and a single click after editing controls never adds a key.
pub(in crate::studio::contact) fn double_tap(response: &egui::Response, tick: u32) -> bool {
    let Some(pos) = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())
    else {
        return false;
    };
    let id = response.id.with(("clip_tap", tick));
    let now = response.ctx.input(|i| i.time);
    let (delay, distance) = response.ctx.options(|o| {
        (
            o.input_options.max_double_click_delay,
            o.input_options.max_click_dist,
        )
    });
    response.ctx.data_mut(|d| {
        if let Some((before, at)) = d.get_temp::<(f64, egui::Pos2)>(id)
            && now - before < delay
            && pos.distance(at) <= distance
        {
            d.remove::<(f64, egui::Pos2)>(id);
            true
        } else {
            d.insert_temp(id, (now, pos));
            false
        }
    })
}

pub(in crate::studio::contact) struct Desk {
    saved_tick: u32,
    camera: Camera,
    flags: (bool, bool, bool, bool, usize),
    pub layer: usize,
    pub solo: bool,
    pub ghosts: bool,
    pub retime: Option<(usize, u32)>,
    page: usize,
}

impl Desk {
    fn select(&mut self, i: usize) {
        self.layer = i;
        self.retime = None;
    }
}

// All key ticks belong to the clip, even if a layer is trimmed.
fn upsert(layer: &mut ClipLayer, k: PoseKey) -> bool {
    match layer.keys.binary_search_by_key(&k.tick, |k| k.tick) {
        Ok(i) => layer.keys[i] = k,
        Err(i) if layer.keys.len() < 32 => layer.keys.insert(i, k),
        Err(_) => return false,
    }
    true
}

pub(in crate::studio::contact) fn write_pose(
    layer: &mut ClipLayer,
    tick: u32,
    edit: impl FnOnce(&mut PoseKey),
) -> bool {
    let mut k = layer.pose(tick);
    k.tick = tick;
    edit(&mut k);
    upsert(layer, k)
}

// New/deleted point IDs must exist in every pose, including trimmed keys.
pub(in crate::studio::contact) fn add_point(layer: &mut ClipLayer, at: V) -> Option<usize> {
    let n = layer.keys.first()?.points.len();
    if n >= 32 || layer.shape != Glyph::Draw {
        return None;
    }
    for k in &mut layer.keys {
        k.points.push(at);
    }
    if layer.count as usize == n {
        layer.count += 1;
    }
    Some(n)
}

fn point_action(layer: &mut ClipLayer, selected: &mut usize, copy: bool) {
    let i = *selected;
    let n = layer.keys[0].points.len();
    if i >= n || (copy && n >= 32) || (!copy && n <= 1) {
        return;
    }
    for k in &mut layer.keys {
        if copy {
            let mut point = k.points[i];
            point[0] = (point[0] + 0.1).min(16.);
            k.points.insert(i + 1, point);
        } else {
            k.points.remove(i);
        }
    }
    *selected = if copy { i + 1 } else { i.saturating_sub(1) };
    if copy && layer.count as usize == n {
        layer.count += 1;
    }
}

impl Studio {
    pub(in crate::studio) fn event_clip_open(&self) -> bool {
        self.glyph_open() && self.contact.physics.art.clip.is_some()
    }
    pub(in crate::studio::contact) fn clip_bounds(&self) -> Option<(u32, u32)> {
        if !self.event_clip_open() {
            return None;
        }
        let ed = &self.contact.physics;
        let b = self.effect.event_binding(ed.emitter, ed.art.binding)?;
        b.clip.as_ref()?;
        let (_, item) = ed.selected_glyph(self.effect.simulation_report()?)?;
        let last = self.doc["timeline"]["duration_ticks"].as_u64()? as u32 - 1;
        (item.start <= last).then_some((item.start, (item.start + b.life - 1).min(last)))
    }
    #[cfg(test)]
    pub(in crate::studio) fn clip_preview(&mut self) {
        self.event_preview();
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        let Some(instance) = report
            .instances
            .iter()
            .filter(|s| !s.layers.is_empty() && s.emitted > 0)
            .min_by_key(|s| {
                (
                    s.start
                        .saturating_sub(self.tick)
                        .max(self.tick.saturating_sub(s.end)),
                    (s.start + (s.end.saturating_sub(s.start) / 2)).abs_diff(self.tick),
                )
            })
        else {
            return;
        };
        let ed = &mut self.contact.physics;
        ed.select(&report.tracks[instance.track], Some(instance.event));
        ed.art.binding = instance.binding;
        self.enter_clip();
        if let Some(d) = &mut self.contact.physics.art.clip {
            d.ghosts = true;
            d.page = 1;
        }
    }
    fn enter_clip(&mut self) {
        let ed = &mut self.contact.physics;
        let Some(b) = self.effect.event_binding(ed.emitter, ed.art.binding) else {
            return;
        };
        if b.clip.is_none() {
            self.message = "请先选中一条内置或自绘规则，点「建立动画片段」。".into();
            return;
        }
        let Some(report) = self.effect.simulation_report() else {
            return;
        };
        if ed.selected_glyph(report).is_none()
            && let Some(item) = report
                .instances
                .iter()
                .filter(|i| {
                    report.tracks[i.track].emitter == ed.emitter && i.binding == ed.art.binding
                })
                .min_by_key(|i| i.start.abs_diff(self.tick))
        {
            ed.select(&report.tracks[item.track], Some(item.event));
        }
        let Some((_, instance)) = ed.selected_glyph(report) else {
            self.message = "此规则还没有实例。请先检查启用状态、触发事件和限定面。".into();
            return;
        };
        let t = self.tick.saturating_sub(instance.start).min(b.life - 1);
        let layer = b
            .clip
            .as_ref()
            .unwrap()
            .layers
            .iter()
            .enumerate()
            .min_by_key(|(i, l)| {
                let active = l.enabled && (l.start..l.start + l.duration).contains(&t);
                let draw = instance
                    .layers
                    .get(*i)
                    .is_some_and(|s| s.ticks.contains(&t));
                (
                    !(active && l.keys.iter().any(|k| k.tick == t)),
                    !draw,
                    !active,
                )
            })
            .map_or(0, |(i, _)| i);
        let art = &mut ed.art;
        art.clip = Some(Desk {
            saved_tick: self.tick,
            camera: self.camera,
            flags: (art.solo, art.repeat, art.hidden, art.points, art.point),
            layer,
            page: 0,
            solo: false,
            ghosts: false,
            retime: None,
        });
        art.solo = false;
        art.repeat = true;
        art.hidden = false;
        art.points = false;
        art.point = 0;
        if let Some((a, b)) = self.clip_bounds() {
            self.jump(self.tick.clamp(a, b));
            self.message = "拖动手柄自动落键 · K 插键 · 双击轨道添加 · Esc 返回主轨".into();
        } else {
            self.leave_clip();
            self.message = "片段起点在作品末尾之后，请延长作品或缩短延迟。".into();
        }
    }
    fn leave_clip(&mut self) {
        let art = &mut self.contact.physics.art;
        if let Some(s) = art.clip.take() {
            (art.solo, art.repeat, art.hidden, art.points, art.point) = s.flags;
            art.drag = None;
            self.camera = s.camera;
            self.jump(
                s.saved_tick
                    .min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
            );
        }
    }
    pub(super) fn clip_header(&mut self, ui: &mut Ui) -> bool {
        if self.glyph_open() && std::mem::take(&mut self.contact.physics.art.open_clip) {
            self.enter_clip();
        }
        if !self.event_clip_open() {
            return false;
        }
        let Some((a, b)) = self.clip_bounds() else {
            self.leave_clip();
            return false;
        };
        if !(a..=b).contains(&self.tick) {
            self.jump(self.tick.clamp(a, b));
        }
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            back = button(ui, "返回主轨");
            ui.colored_label(MINT, format!("片段 +{}t", self.tick - a));
            ui.small(format!("主轨 {}t · 源片段", self.tick));
        });
        if back {
            self.leave_clip();
        }
        true
    }
    pub(in crate::studio::contact) fn store_event_binding(&mut self, b: Binding) {
        let ed = &self.contact.physics;
        self.doc["contacts"]["simulation"]["emitters"][ed.emitter]["events"][ed.art.binding] =
            json!(b);
        self.running = false;
        self.finish_edit();
    }
    fn edit_clip_key(&mut self, op: KeyEdit) {
        let Some((a, b)) = self.clip_bounds() else {
            return;
        };
        let ed = &mut self.contact.physics;
        let Some(state) = ed.art.clip.as_ref() else {
            return;
        };
        let Some(mut src) = self
            .effect
            .event_binding(ed.emitter, ed.art.binding)
            .cloned()
        else {
            return;
        };
        let Some(layer) = src
            .clip
            .as_mut()
            .and_then(|c| c.layers.get_mut(state.layer))
        else {
            return;
        };
        let tick = self.tick.clamp(a, b) - a;
        let mut jump = None;
        if matches!(op, KeyEdit::DeletePoint | KeyEdit::DuplicatePoint) {
            let copy = op == KeyEdit::DuplicatePoint;
            let n = layer.keys[0].points.len();
            if layer.shape != Glyph::Draw || (copy && n >= 32) || (!copy && n <= 1) {
                self.message = "每个自绘造型保留 1–32 个点。".into();
                return;
            }
            point_action(layer, &mut ed.art.point, copy);
        } else if op == KeyEdit::Delete {
            if !layer.keys.iter().any(|k| k.tick == tick) {
                self.message = "当前刻没有关键帧。请先点击轨道上的菱形。".into();
                return;
            }
            if layer.keys.len() <= 1 {
                self.message = "每层至少保留一个关键帧。".into();
                return;
            }
            layer.keys.retain(|k| k.tick != tick);
        } else if op == KeyEdit::Duplicate {
            let Some(target) =
                (tick + 1..=b - a).find(|t| !layer.keys.iter().any(|k| k.tick == *t))
            else {
                self.message = "当前刻之后没有空位。".into();
                return;
            };
            if !write_pose(layer, tick, |k| k.tick = target) {
                self.message = "每层最多 32 个关键帧。".into();
                return;
            }
            jump = Some(target + a);
        } else if !write_pose(layer, tick, |_| {}) {
            self.message = "每层最多 32 个关键帧。".into();
            return;
        }
        self.store_event_binding(src);
        if let Some(t) = jump {
            self.jump(t);
        }
    }
    pub(super) fn clip_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let points = self.contact.physics.art.points;
        if key(Key::Escape) {
            self.leave_clip();
        } else if key(Key::K) {
            self.edit_clip_key(KeyEdit::Insert);
        } else if key(Key::Delete) {
            self.edit_clip_key(if points {
                KeyEdit::DeletePoint
            } else {
                KeyEdit::Delete
            });
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D)) {
            self.edit_clip_key(if points {
                KeyEdit::DuplicatePoint
            } else {
                KeyEdit::Duplicate
            });
        }
    }
    pub(super) fn clip_panel(&mut self, ui: &mut Ui, p: &mut Program) {
        let Some((a, last)) = self.clip_bounds() else {
            return;
        };
        let ed = &self.contact.physics;
        let Some(b) = p
            .simulation
            .as_mut()
            .and_then(|s| s.emitters.get_mut(ed.emitter))
            .and_then(|e| e.events.get_mut(ed.art.binding))
        else {
            return;
        };
        let Some(c) = b.clip.as_mut() else {
            return;
        };
        let t = self.tick.clamp(a, last) - a;
        let ed = &mut self.contact.physics;
        let art = &mut ed.art;
        let desk = art.clip.as_mut().unwrap();
        let mut jump = None;
        desk.layer = desk.layer.min(c.layers.len() - 1);
        let i = desk.layer;
        ui.horizontal_wrapped(|ui| {
            hit(
                ui.checkbox(&mut c.smart, "智能采样")
                    .on_hover_text("优先保留关键帧和端点，按运动幅度调整整个片段的采样刻"),
                "智能采样",
            );
            hit(ui.checkbox(&mut desk.ghosts, "邻帧"), "邻帧");
            hit(ui.checkbox(&mut art.hidden, "净画"), "片段净画");
        });
        ui.horizontal_wrapped(|ui| {
            for (j, title) in ["图层", "姿态", "采样", "片段库"].iter().enumerate() {
                hit(
                    ui.selectable_value(&mut desk.page, j, *title),
                    &format!("片段{}", title.trim_start_matches("片段")),
                );
            }
        });
        ui.separator();
        let layer = &mut c.layers[i];
        if layer.shape != Glyph::Draw {
            art.points = false;
        }
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(MINT, format!("L{} / {}", i + 1, layer.name));
            if !layer.enabled {
                ui.colored_label(Color32::GOLD, "已静音");
            }
            if layer.shape == Glyph::Draw {
                hit(ui.checkbox(&mut art.points, "点编辑"), "片段点编辑");
            }
        });
        if art.points {
            ui.small("拖动白点自动落键，Shift 单击补点。增删点会同步到所有键。");
        }
        let mut remove = false;
        let mut duplicate = false;
        let mut insert = false;
        let mut reorder = 0;
        match desk.page {
            0 => {
                ui.horizontal_wrapped(|ui| {
                    insert = button(ui, "新增层");
                    duplicate = button(ui, "复制层");
                    remove = button(ui, "删除层");
                    if button(ui, "上移") {
                        reorder = -1;
                    }
                    if button(ui, "下移") {
                        reorder = 1;
                    }
                });
                settings(ui, layer, b.life, &mut art.points, &mut art.point);
            }
            1 => {
                jump = key_panel(ui, layer, t, last - a, &mut art.point, &mut self.message);
            }
            2 => {
                let stats = ed
                    .track
                    .zip(ed.event)
                    .and_then(|(track, event)| {
                        self.effect.simulation_report()?.instances.iter().find(|s| {
                            s.track == track && s.event == event && s.binding == art.binding
                        })
                    })
                    .and_then(|s| s.layers.get(i));
                ui.label(format!(
                    "主轨起点 {a}t · 延迟 {}t · 寿命 {}t",
                    b.delay, b.life
                ));
                let plan = self
                    .effect
                    .event_binding(ed.emitter, art.binding)
                    .map_or_else(Vec::new, |b| b.clip_schedule(i));
                ui.label(format!("计划 {} 次 · {}", plan.len(), format_ticks(&plan)));
                if let Some(s) = stats {
                    ui.label(format!(
                        "实际 {} 次 · {}",
                        s.ticks.len(),
                        format_ticks(&s.ticks)
                    ));
                    ui.colored_label(
                        if s.requested > s.emitted {
                            Color32::GOLD
                        } else {
                            MINT
                        },
                        format!("本层 {} / {} 点", s.emitted, s.requested),
                    );
                    if !s.missed.is_empty() {
                        ui.colored_label(
                            Color32::GOLD,
                            format!("关键帧未绘制 · {}", format_ticks(&s.missed)),
                        );
                        if button(ui, "定位漏采") {
                            jump = Some(s.missed[0].min(last - a));
                        }
                    }
                }
                ui.small("下轨短线为实际输出，橙色关键帧没有命中输出。可启用智能采样、缩短间隔、提高优先级或调整点数。");
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.label("片段名");
                    ui.add(
                        egui::TextEdit::singleline(&mut c.name)
                            .char_limit(48)
                            .desired_width(170.),
                    );
                });
                if self.clip_library(ui, b) {
                    ensemble::remap(&mut b.score, |_| None);
                    let art = &mut self.contact.physics.art;
                    art.points = false;
                    if let Some(d) = &mut art.clip {
                        d.select(0);
                        d.solo = false;
                        d.page = 0;
                    }
                }
                return;
            }
        }
        if insert || duplicate || remove || reorder != 0 {
            if (insert || duplicate) && c.layers.len() >= 8 {
                self.message = "一个片段最多 8 层。".into();
                return;
            }
            if remove && c.layers.len() == 1 {
                self.message = "片段至少保留一层。".into();
                return;
            }
            if insert || duplicate {
                let mut next = if duplicate {
                    c.layers[i].clone()
                } else {
                    ClipLayer::new(Glyph::Ring, b.life)
                };
                next.name = format!(
                    "{} {}",
                    if duplicate { "副本" } else { "图层" },
                    c.layers.len() + 1
                );
                c.layers.insert(i + 1, next);
                ensemble::remap(&mut b.score, |n| Some(n + usize::from(n > i)));
                desk.select(i + 1);
            } else if remove {
                c.layers.remove(i);
                ensemble::remap(&mut b.score, |n| (n != i).then(|| n - usize::from(n > i)));
                desk.select(i.min(c.layers.len() - 1));
            } else if let Some(j) = i.checked_add_signed(reorder)
                && j < c.layers.len()
            {
                c.layers.swap(i, j);
                ensemble::remap(&mut b.score, |n| {
                    Some(if n == i {
                        j
                    } else if n == j {
                        i
                    } else {
                        n
                    })
                });
                desk.select(j);
            }
            art.points = false;
            art.point = 0;
        }
        if let Some(t) = jump {
            self.jump(a + t);
        }
    }
}

fn format_ticks(ticks: &[u32]) -> String {
    let mut text = ticks
        .iter()
        .take(16)
        .map(|t| format!("+{t}"))
        .collect::<Vec<_>>()
        .join(" ");
    if ticks.len() > 16 {
        text.push_str(" …");
    }
    text
}

fn settings(ui: &mut Ui, l: &mut ClipLayer, life: u32, drawing: &mut bool, point: &mut usize) {
    ui.horizontal(|ui| {
        ui.label("层名");
        hit(
            ui.add(
                egui::TextEdit::singleline(&mut l.name)
                    .desired_width(170.)
                    .char_limit(48),
            ),
            "片段层名",
        );
    });
    ui.horizontal_wrapped(|ui| {
        control(ui, "起始", &mut l.start, 0, 255);
        control(ui, "长度", &mut l.duration, 1, 256);
        control(ui, "间隔", &mut l.interval, 1, 64);
    });
    if l.start >= life {
        ui.colored_label(Color32::GOLD, "本层在片段结束后才开始，无法绘制。");
    } else if l.start + l.duration > life {
        ui.colored_label(
            Color32::GOLD,
            format!("片段末尾裁去 {} 刻。", l.start + l.duration - life),
        );
    }
    let old = l.shape;
    menu(
        ui,
        "层造型",
        &mut l.shape,
        &[
            (Glyph::Ring, "光环"),
            (Glyph::Lotus, "莲花"),
            (Glyph::Thread, "丝线"),
            (Glyph::Star, "星印"),
            (Glyph::Draw, "自绘点集"),
        ],
    );
    if old != l.shape {
        *drawing = l.shape == Glyph::Draw;
        *point = 0;
        if *drawing {
            // Non-drawing layers may come from older presets with no point data.
            let first = l.keys[0].points.len();
            if first == 0 || l.keys.iter().any(|k| k.points.len() != first) {
                let init = &ClipLayer::new(Glyph::Draw, life).keys[0].points;
                for k in &mut l.keys {
                    k.points.clone_from(init);
                }
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        if matches!(l.shape, Glyph::Star | Glyph::Lotus) {
            control(
                ui,
                if l.shape == Glyph::Star {
                    "星角"
                } else {
                    "瓣数"
                },
                &mut l.petals,
                3,
                12,
            );
        }
        control(ui, "层点数", &mut l.count, 1, 32);
        control(ui, "优先级", &mut l.priority, 0, 9);
    });
    if matches!(l.shape, Glyph::Star | Glyph::Lotus) && l.count < l.petals * 2 {
        ui.colored_label(
            Color32::GOLD,
            format!("建议至少 {} 点，兼顾尖端和内谷。", l.petals * 2),
        );
    }
    if l.shape == Glyph::Draw && l.keys[0].points.len() > l.count as usize {
        ui.colored_label(Color32::GOLD, "部分控制点会被抽稀。");
        if button(ui, "绘制全部点") {
            l.count = l.keys[0].points.len() as u32;
        }
    }
    menu(
        ui,
        "层附着",
        &mut l.attach,
        &[
            (None, "沿用规则"),
            (Some(Attach::World), "留在世界"),
            (Some(Attach::Particle), "跟随粒子"),
            (Some(Attach::Surface), "跟随交互面"),
        ],
    );
    if l.attach == Some(Attach::Surface) {
        ui.small("事件没有交互面时，本层不发射。");
    }
    ui.collapsing("覆盖规则继承", |ui| {
        for (name, v) in [
            ("颜色", &mut l.inherit_color),
            ("颗粒", &mut l.inherit_size),
        ] {
            ui.horizontal_wrapped(|ui| {
                let mut enabled = v.is_some();
                if ui.checkbox(&mut enabled, format!("覆盖{name}")).changed() {
                    *v = enabled.then_some(1.);
                }
                if let Some(k) = v {
                    scalar(ui, &format!("{name}继承"), k, 0., 1.);
                }
            });
        }
    });
    ui.small("数字大的层先分配。改姿态会自动落键，规则的整体变换仍然生效。");
}

fn key_panel(
    ui: &mut Ui,
    l: &mut ClipLayer,
    t: u32,
    last: u32,
    selected: &mut usize,
    message: &mut String,
) -> Option<u32> {
    let mut jump = None;
    let mut manual = false;
    ui.horizontal_wrapped(|ui| {
        let keys = &l.keys;
        if button(ui, "上一键") {
            jump = keys.iter().rev().find(|k| k.tick < t).map(|k| k.tick);
        }
        if button(ui, "下一键") {
            jump = keys
                .iter()
                .find(|k| k.tick > t && k.tick <= last)
                .map(|k| k.tick);
        }
        ui.small(format!("{} / 32 键", keys.len()));
    });
    let index = l.keys.iter().position(|k| k.tick == t);
    if t < l.start || t >= l.start + l.duration {
        ui.colored_label(Color32::GOLD, "层区间外的键可影响插值，此刻不绘制。");
    }
    let mut k = l.pose(t);
    let mut dest = t;
    if index.is_some() {
        ui.horizontal_wrapped(|ui| {
            control(ui, "移至刻", &mut dest, 0, last);
            ui.small("拖动下方菱形也可移键");
        });
    } else {
        manual = button(ui, "在插值处落键");
    }
    let original = k.clone();
    menu(
        ui,
        "出段缓动",
        &mut k.ease,
        &[
            (CurveEase::Linear, "线性"),
            (CurveEase::Smooth, "平滑"),
            (CurveEase::Step, "阶梯"),
            (CurveEase::EaseIn, "缓入"),
            (CurveEase::EaseOut, "缓出"),
        ],
    );
    if l.shape == Glyph::Draw {
        *selected = (*selected).min(k.points.len() - 1);
        let mut add = false;
        let mut delete = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(selected)
                    .prefix("点 #")
                    .range(0..=k.points.len() - 1),
            );
            add = button(ui, "添一点");
            delete = button(ui, "删一点");
        });
        if add || delete {
            if add {
                if let Some(n) = add_point(l, [0.; 3]) {
                    *selected = n;
                }
            } else {
                point_action(l, selected, false);
            }
            return jump;
        }
        xyz(ui, "点位置", &mut k.points[*selected], -16., 16.);
        ui.small("增删点会同步到本层所有键。移动只记录当前刻。");
    } else if l.shape != Glyph::Thread {
        ui.horizontal_wrapped(|ui| {
            if l.shape == Glyph::Lotus {
                scalar(ui, "展开", &mut k.open, 0., 1.);
            }
            scalar(ui, "高度", &mut k.height, -4., 4.);
            scalar(ui, "宽度", &mut k.width, 0.05, 4.);
        });
    }
    xyz(ui, "层偏移", &mut k.offset, -16., 16.);
    ui.horizontal_wrapped(|ui| {
        scalar(ui, "层缩放", &mut k.scale, 0.01, 16.);
        scalar(ui, "层转角", &mut k.angle, -1080., 1080.);
        scalar(ui, "显现", &mut k.reveal, 0., 1.);
        scalar(ui, "层颗粒", &mut k.size, 0.01, 4.);
        scalar(ui, "亮度", &mut k.light, 0., 2.);
    });
    color(ui, &mut k.color);
    ui.small("当前刻自动落键 · 颜色、颗粒和尺寸乘以规则值。");
    if dest != t
        && let Some(index) = index
    {
        if l.keys.iter().any(|key| key.tick == dest) {
            *message = "目标刻已有关键帧，未覆盖。".into();
        } else {
            l.keys[index].tick = dest;
            l.keys.sort_by_key(|key| key.tick);
            jump = Some(dest);
        }
    } else if (manual || original != k) && !upsert(l, k) {
        *message = "每层最多 32 个关键帧。".into();
    }
    jump
}
