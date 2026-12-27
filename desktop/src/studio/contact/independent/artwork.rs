//! Visual instances use the solver's immutable track/event identities. Selection,
//! isolation, brushes and repetition live only in Studio.
use super::*;
use crate::studio::streams::events::LIBRARY;
use debugger::event_name;
use mcfx::effect::contact::independent::{Attach, Binding, Direction, Glyph, Instance, Tier};
use mcfx::effect::skeleton::plume::Pattern;
use mcfx::{project::Project, style::Role};

const EVENTS: [Event; 6] = [
    Event::Born,
    Event::Contact,
    Event::Edge,
    Event::Detach,
    Event::Sleep,
    Event::Expire,
];
const SHAPES: [(Glyph, &str); 6] = [
    (Glyph::Ring, "光环"),
    (Glyph::Lotus, "莲花"),
    (Glyph::Thread, "丝线"),
    (Glyph::Star, "星印"),
    (Glyph::Draw, "自绘点集"),
    (Glyph::Pattern, "图案库"),
];

#[derive(Default)]
pub(in crate::studio::contact) struct Editor {
    pub tail: bool,
    pub ensemble: ensemble::Editing,
    pub binding: usize,
    pub solo: bool,
    pub repeat: bool,
    pub hidden: bool,
    pub points: bool,
    pub point: usize,
    pub drag: Option<viewport::artwork::Drag>,
    pub clip: Option<clip::Desk>,
    pub open_clip: bool,
    section: usize,
    search: String,
    enter: bool,
}

pub(super) fn tier(t: Tier) -> &'static str {
    match t {
        Tier::Full => "完整",
        Tier::Outline => "轮廓",
        Tier::Flash => "单闪",
        Tier::Skipped => "跳过",
        Tier::Merged => "合并",
        Tier::Cooldown => "冷却",
        Tier::Limited => "限流",
        Tier::Clipped => "片尾截断",
        Tier::Empty => "未采到点",
    }
}
pub(super) fn choose_instance(ed: &mut Inspector, r: &SimulationReport, item: &Instance) {
    ed.select(&r.tracks[item.track], Some(item.event));
    ed.art.binding = item.binding;
}
impl Inspector {
    pub(in crate::studio::contact) fn selected_glyph<'a>(
        &self,
        r: &'a SimulationReport,
    ) -> Option<(usize, &'a Instance)> {
        let track = self.track?;
        let event = self.event?;
        r.instances.iter().enumerate().find(|(_, item)| {
            item.track == track && item.event == event && item.binding == self.art.binding
        })
    }
    pub(in crate::studio::contact) fn choose_event(
        &mut self,
        r: &SimulationReport,
        t: &Track,
        id: usize,
    ) {
        self.select(t, Some(id));
        if self.selected_glyph(r).is_none()
            && let Some(item) = r
                .instances
                .iter()
                .find(|x| x.track == t.id && x.event == id)
        {
            self.art.binding = item.binding;
        }
    }
    pub(super) fn select_near(&mut self, r: &SimulationReport, tick: u32, all: bool) {
        let previous = self.selected(r);
        if !all
            && let Some(t) = previous
            && let Some(id) = self
                .event
                .filter(|&i| t.events.get(i).is_some_and(|e| e.tick == tick))
        {
            self.choose_event(r, t, id);
            return;
        }
        if let Some(item) = r
            .instances
            .iter()
            .filter(|x| all || r.tracks[x.track].emitter == self.emitter)
            .min_by_key(|x| {
                (
                    x.start.saturating_sub(tick).max(tick.saturating_sub(x.end)),
                    x.emitted == 0,
                    r.tracks[x.track].events[x.event].event != Event::Contact,
                    x.start.abs_diff(tick),
                )
            })
        {
            choose_instance(self, r, item);
            return;
        }
        if let Some((t, i, _)) = r
            .tracks
            .iter()
            .filter(|t| all || t.emitter == self.emitter)
            .flat_map(|t| t.events.iter().enumerate().map(move |(i, e)| (t, i, e)))
            .filter(|(_, _, e)| e.event != Event::Limit)
            .min_by_key(|(t, _, e)| {
                (
                    Some(t.id) != self.track,
                    e.event != Event::Contact,
                    e.tick.abs_diff(tick),
                )
            })
        {
            self.choose_event(r, t, i);
        }
    }
}
fn recent(r: &SimulationReport, emitter: usize, binding: usize, tick: u32) -> Option<&Instance> {
    r.instances
        .iter()
        .filter(|x| x.binding == binding && r.tracks[x.track].emitter == emitter)
        .min_by_key(|x| {
            (
                x.start.saturating_sub(tick).max(tick.saturating_sub(x.end)),
                x.start.abs_diff(tick),
            )
        })
}
fn add_binding(ed: &mut Inspector, r: &SimulationReport, e: &mut Emitter, surfaces: &[Surface]) {
    let ev = ed
        .selected(r)
        .filter(|t| t.emitter == ed.emitter)
        .and_then(|t| t.events.get(ed.event?))
        .filter(|rec| rec.event != Event::Limit);
    let event = ev.map_or(Event::Contact, |v| v.event);
    let surface = ev
        .and_then(|v| v.surface)
        .and_then(|i| surfaces.get(i))
        .map_or(String::new(), |s| s.id.clone());
    let attach = match event {
        Event::Born | Event::Detach => Attach::Particle,
        Event::Edge | Event::Contact if !surface.is_empty() => Attach::Surface,
        _ => Attach::World,
    };
    ed.art.binding = e.events.len();
    ed.art.section = 0;
    ed.art.points = false;
    e.events.push(Binding {
        event,
        surface,
        attach,
        shape: if event == Event::Detach {
            Glyph::Thread
        } else {
            Glyph::Ring
        },
        ..Default::default()
    });
}
fn trigger(ui: &mut Ui, b: &mut Binding, surfaces: &[Surface]) {
    let old = b.event;
    menu(
        ui,
        "触发事件",
        &mut b.event,
        &EVENTS.map(|e| (e, event_name(e))),
    );
    if old != b.event && matches!(b.event, Event::Born | Event::Expire) {
        b.surface.clear();
        if b.attach == Attach::Surface {
            b.attach = Attach::World;
        }
    }
    let mut choices = vec![(String::new(), "不限")];
    choices.extend(surfaces.iter().map(|s| (s.id.clone(), s.id.as_str())));
    menu(ui, "限定面", &mut b.surface, &choices);
    menu(
        ui,
        "动态附着",
        &mut b.attach,
        &[
            (Attach::World, "留在世界"),
            (Attach::Surface, "跟随交互面"),
            (Attach::Particle, "跟随粒子"),
        ],
    );
    menu(
        ui,
        "朝向",
        &mut b.direction,
        &[
            (Direction::Normal, "沿表面法线"),
            (Direction::Velocity, "沿速度"),
            (Direction::Up, "竖直向上"),
        ],
    );
    ui.horizontal_wrapped(|ui| {
        control(ui, "延迟", &mut b.delay, 0, 256);
        control(ui, "持续", &mut b.life, 1, 256);
    });
    if b.event == Event::Contact {
        hit(
            ui.checkbox(&mut b.replace, "替换默认接触效果"),
            "替换默认接触效果",
        );
    }
    if b.attach == Attach::Surface || !b.surface.is_empty() {
        ui.small("只响应带交互面记录的事件。");
    } else if b.attach == Attach::Particle {
        ui.small("粒子消亡后保留最后位置，图案按自己的时长结束。");
    }
}
fn builtin(i: usize) -> Pattern {
    Pattern {
        source: serde_json::from_slice(LIBRARY[i].2).expect("built-in pattern"),
        linked: false,
    }
}
fn library(
    ui: &mut Ui,
    ed: &mut Editor,
    b: &mut Binding,
    project: Option<&Project>,
    owner: &str,
    message: &mut String,
) {
    let Some(pattern) = &mut b.pattern else {
        return;
    };
    let id = pattern.source["id"].as_str().unwrap_or_default().to_owned();
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(MINT, pattern.source["label"].as_str().unwrap_or(&id));
        if button(ui, "编辑源图案") {
            ed.enter = true;
        }
    });
    let mut load = None;
    if pattern.linked {
        ui.horizontal_wrapped(|ui| {
            if project.is_some() && button(ui, "同步工程源") {
                load = Some(id);
            }
            if button(ui, "解除关联") {
                pattern.linked = false;
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for (i, (_, name, _)) in LIBRARY.iter().enumerate() {
            if button(ui, name) {
                *pattern = builtin(i);
            }
        }
    });
    if let Some(p) = project {
        ui.add(
            egui::TextEdit::singleline(&mut ed.search)
                .hint_text("引用工程图案 · 按 ID 筛选")
                .desired_width(205.),
        );
        egui::ScrollArea::vertical()
            .id_salt("event63-shelf")
            .max_height(100.)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for key in p
                        .effects
                        .iter()
                        .filter(|k| k.as_str() != owner && k.contains(ed.search.trim()))
                    {
                        if button(ui, key) {
                            load = Some(key.clone());
                        }
                    }
                });
            });
        if let Some(id) = load {
            match p
                .read(&id)
                .and_then(|src| Ok(serde_json::from_slice(&src)?))
            {
                Ok(source) => {
                    *pattern = Pattern {
                        source,
                        linked: true,
                    }
                }
                Err(e) => *message = format!("图案读取失败  {e:#}"),
            }
        }
    }
    ui.small("截取前 256 刻静止彩尘。请选择无交互或嵌套的源图案。工程图案保留关联，内置图案使用独立副本。");
}
fn drawing(ui: &mut Ui, ed: &mut Editor, b: &mut Binding) {
    ui.horizontal_wrapped(|ui| {
        hit(ui.checkbox(&mut ed.points, "点编辑"), "点编辑");
        if b.points.len() < 32 && button(ui, "追加点") {
            b.points.push([0.; 3]);
            ed.point = b.points.len() - 1;
            ed.points = true;
        }
        if b.points.len() > 1 && button(ui, "删除点") {
            b.points.remove(ed.point.min(b.points.len() - 1));
        }
    });
    ed.point = ed.point.min(b.points.len() - 1);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut ed.point)
                .prefix("点 #")
                .range(0..=b.points.len() - 1),
        );
        ui.label(format!("共 {} / 32", b.points.len()));
    });
    xyz(ui, "坐标", &mut b.points[ed.point], -16., 16.);
    ui.small("拖动白点，Shift 单击加点，Delete 删除。关闭点编辑可调整体。");
}
fn geometry(
    ui: &mut Ui,
    ed: &mut Editor,
    b: &mut Binding,
    project: Option<&Project>,
    owner: &str,
    message: &mut String,
) {
    if b.clip.is_some() {
        ui.small("以下变换应用于整个片段。进入片段后可分别调整图层造型。");
        group_pose(ui, b);
        return;
    }
    let before = b.shape;
    menu(ui, "图案形状", &mut b.shape, &SHAPES);
    if b.shape != before {
        ed.points = b.shape == Glyph::Draw;
        ed.point = 0;
        if ed.points {
            b.points = vec![[0., 0., -1.], [0.43, 0., 0.], [0., 0., 1.], [-0.43, 0., 0.]];
        } else {
            b.points.clear();
        }
        b.pattern = (b.shape == Glyph::Pattern).then(|| builtin(0));
    }
    if b.shape == Glyph::Draw && !b.points.is_empty() {
        drawing(ui, ed, b);
    } else if b.shape == Glyph::Pattern {
        library(ui, ed, b, project, owner, message);
    }
    ui.horizontal_wrapped(|ui| {
        control(ui, "点数", &mut b.count, 1, 32);
        control(ui, "绘制间隔", &mut b.interval, 1, 64);
    });
    if b.shape == Glyph::Draw && b.points.len() > b.count as usize {
        ui.colored_label(Color32::GOLD, "绘制点超过限额，将等距抽取。");
        if button(ui, "显示全部绘制点") {
            b.count = b.points.len() as u32;
        }
    }
    group_pose(ui, b);
}
fn group_pose(ui: &mut Ui, b: &mut Binding) {
    xyz(ui, "偏移", &mut b.offset, -16., 16.);
    ui.horizontal_wrapped(|ui| {
        float(ui, "缩放", &mut b.scale, 0.01, 16.);
        float(ui, "转角", &mut b.angle, -360., 360.);
        float(ui, "末倍", &mut b.grow, 0., 8.);
        float(ui, "自旋", &mut b.spin, -180., 180.);
    });
}
pub(super) fn float(ui: &mut Ui, name: &str, v: &mut f64, lo: f64, hi: f64) {
    hit(
        ui.add(
            DragValue::new(v)
                .prefix(format!("{name} "))
                .range(lo..=hi)
                .speed(if hi > 32. { 0.5 } else { 0.01 })
                .max_decimals(4),
        ),
        name,
    );
}
fn inherited(ui: &mut Ui, b: &mut Binding, project: Option<&Project>, msg: &mut String) {
    ui.horizontal_wrapped(|ui| {
        color(ui, &mut b.color);
        float(ui, "颗粒", &mut b.size, 0.01, 4.);
        float(ui, "末亮度", &mut b.fade, 0., 2.);
    });
    field(ui, "继承颜色", &mut b.inherit_color, 0., 1.);
    field(ui, "继承尺寸", &mut b.inherit_size, 0., 1.);
    field(ui, "速度增益", &mut b.speed_gain, 0., 8.);
    field(ui, "沿速度漂移", &mut b.inherit_velocity, 0., 2.);
    skin::pigment(ui, &mut b.ink, project, Role::Impact, msg);
}
fn limits(ui: &mut Ui, b: &mut Binding, budget: &mut u32) {
    control(ui, "每刻点数", budget, 0, 16384);
    ui.horizontal_wrapped(|ui| {
        control(ui, "冷却", &mut b.cooldown, 0, 256);
        control(ui, "同时在场", &mut b.max_active, 1, 128);
    });
    field(ui, "合并距离", &mut b.merge, 0., 8.);
    ui.small(
        "每刻点数是全作品共享上限，0 为默认。按完整寿命预留，余量不足时依次尝试轮廓、单闪或跳过。",
    );
}

impl Studio {
    pub(in crate::studio) fn event_preview(&mut self) {
        if !self.independent_open() {
            self.toggle_independent();
        }
        self.contact.page = GLYPH;
        if let Some(r) = self.effect.simulation_report() {
            let ed = &mut self.contact.physics;
            ed.select_near(r, self.tick, ed.track.is_none() && ed.emitter == 0);
            self.message =
                "点选轨迹或时间轴上的事件，添加图案。拖动金心、蓝环和绿角可调整位置、转角与大小。"
                    .into();
        }
    }
    pub(in crate::studio) fn glyph_shortcuts(&mut self, ctx: &egui::Context) {
        if !self.glyph_open() || self.contact.draft.is_some() {
            return;
        }
        if self.event_clip_open() {
            self.clip_shortcuts(ctx);
            return;
        }
        if self.instance_lane_open() {
            self.ensemble_shortcuts(ctx);
            return;
        }
        let copy = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D));
        let remove = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete));
        if !copy && !remove {
            return;
        }
        let ed = &mut self.contact.physics;
        let mut program = read(&self.doc);
        let Some(e) = program
            .simulation
            .as_mut()
            .and_then(|s| s.emitters.get_mut(ed.emitter))
        else {
            return;
        };
        let n = e.events.len();
        let Some(b) = e.events.get_mut(ed.art.binding) else {
            return;
        };
        if ed.art.points && b.shape == Glyph::Draw {
            if ed.art.point >= b.points.len() {
                return;
            }
            if copy && b.points.len() < 32 {
                let mut v = b.points[ed.art.point];
                v[0] = (v[0] + 0.1).min(16.);
                ed.art.point += 1;
                b.points.insert(ed.art.point, v);
            } else if remove && b.points.len() > 1 {
                b.points.remove(ed.art.point);
                ed.art.point = ed.art.point.saturating_sub(1);
            } else {
                return;
            }
        } else if copy && n < 16 {
            let v = b.clone();
            e.events.push(v);
            ed.art.binding = n;
        } else if remove {
            e.events.remove(ed.art.binding);
            ed.art.binding = ed.art.binding.saturating_sub(1);
        } else {
            return;
        }
        self.doc["contacts"] = json!(program);
        self.running = false;
        self.finish_edit();
    }
    pub(in crate::studio) fn glyph_visibility(&mut self, ui: &mut Ui) {
        hit(
            ui.checkbox(&mut self.contact.physics.art.hidden, "隐藏手柄")
                .on_hover_text("临时隐藏手柄、轨迹和交互面辅助线"),
            "图案辅助显示",
        );
    }
    pub(in crate::studio) fn event_editor(&mut self) -> Option<(usize, usize, u32)> {
        if !self.glyph_open() {
            return None;
        }
        let ed = &mut self.contact.physics;
        if !std::mem::take(&mut ed.art.enter) {
            return None;
        }
        let t = ed
            .selected_glyph(self.effect.simulation_report()?)
            .map_or(0, |(_, x)| self.tick.saturating_sub(x.start));
        Some((ed.emitter, ed.art.binding, t))
    }
    pub(in crate::studio) fn glyph_open(&self) -> bool {
        self.independent_open() && self.contact.page == GLYPH && self.sketch.is_none()
    }
    pub(in crate::studio) fn glyph_loop(&self) -> Option<(u32, u32)> {
        let ed = &self.contact.physics;
        if !self.glyph_open() || !ed.art.repeat {
            return None;
        }
        if let Some((a, b)) = self.clip_bounds() {
            return Some((a, b));
        }
        let r = self.effect.simulation_report()?;
        let (_, x) = ed.selected_glyph(r)?;
        let last = self.doc["timeline"]["duration_ticks"].as_u64()? as u32 - 1;
        if ed.art.ensemble.grouped() && !ed.art.solo && x.group.is_some() {
            let range = r
                .instances
                .iter()
                .filter(|s| ed.same_rule(r, s) && s.group == x.group && s.start <= last)
                .map(|s| (s.start, s.end.min(last)))
                .reduce(|(a, b), (u, v)| (a.min(u), b.max(v)));
            return range;
        }
        (x.start <= last && x.end >= x.start).then_some((x.start, x.end.min(last)))
    }
    pub(super) fn glyph_panel(&mut self, ui: &mut Ui, p: &mut Program) {
        let Some(sim) = p.simulation.as_mut() else {
            return;
        };
        let Some(r) = self.effect.simulation_report() else {
            return;
        };
        let ed = &mut self.contact.physics;
        let from = ed.emitter;
        ed.choose_emitter(ui, sim);
        if from != ed.emitter || ed.selected(r).is_none_or(|t| t.emitter != ed.emitter) {
            ed.track = None;
            ed.event = None;
            ed.art.binding = 0;
            ed.select_near(r, self.tick, false);
        }
        let Some(e) = sim.emitters.get_mut(ed.emitter) else {
            return;
        };
        let mut jump = None;
        if !e.events.is_empty() {
            ed.art.ensemble.scope_buttons(ui);
        } else {
            ed.art.ensemble = Default::default();
        }
        let rule = ed.art.ensemble.rule();
        if rule && let Some(t) = ed.selected(r).filter(|t| t.emitter == ed.emitter) {
            let choices: Vec<_> = t
                .events
                .iter()
                .enumerate()
                .filter(|(_, v)| v.event != Event::Limit)
                .map(|(i, v)| {
                    (
                        i,
                        format!(
                            "{}t · {}{}",
                            v.tick,
                            event_name(v.event),
                            v.surface
                                .map_or(String::new(), |j| format!(" · 面{}", j + 1))
                        ),
                    )
                })
                .collect();
            let mut id = ed.event;
            let rows: Vec<_> = choices
                .iter()
                .map(|(i, s)| (Some(*i), s.as_str()))
                .collect();
            menu(ui, &format!("粒子 #{}", t.id), &mut id, &rows);
            if id != ed.event
                && let Some(i) = id
            {
                ed.choose_event(r, t, i);
                jump = Some(t.events[i].tick);
            }
        } else if rule {
            ui.small("尚无事件，仍可提前设定规则。");
        }
        if rule {
            ui.horizontal_wrapped(|ui| {
                if e.events.len() < 16 && button(ui, "添加图案") {
                    add_binding(ed, r, e, &p.surfaces);
                }
                if !e.events.is_empty() {
                    ed.art.binding = ed.art.binding.min(e.events.len() - 1);
                    if e.events.len() < 16 && button(ui, "复制图案") {
                        e.events.push(e.events[ed.art.binding].clone());
                        ed.art.binding = e.events.len() - 1;
                    }
                    if button(ui, "删除图案") {
                        e.events.remove(ed.art.binding);
                        ed.art.binding = ed.art.binding.saturating_sub(1);
                    }
                }
            });
        }
        if e.events.is_empty() {
            ui.small(
                "在轨迹或时间轴选中一次事件，点「添加图案」。规则会用于这个发射器下的同类事件。",
            );
            if let Some(t) = jump {
                self.jump(t);
            }
            return;
        }
        ed.art.binding = ed.art.binding.min(e.events.len() - 1);
        let titles: Vec<_> = e
            .events
            .iter()
            .enumerate()
            .map(|(i, v)| {
                format!(
                    "{} · {} / {}{}",
                    i + 1,
                    event_name(v.event),
                    v.clip.as_ref().map_or_else(
                        || label(v.shape, &SHAPES),
                        |c| if c.name.is_empty() {
                            "动画片段"
                        } else {
                            c.name.as_str()
                        }
                    ),
                    if v.enabled { "" } else { " · 停" }
                )
            })
            .collect();
        let old = ed.art.binding;
        menu(
            ui,
            "规则",
            &mut ed.art.binding,
            &titles
                .iter()
                .enumerate()
                .map(|(i, s)| (i, s.as_str()))
                .collect::<Vec<_>>(),
        );
        if old != ed.art.binding {
            ed.art.points = false;
            if let Some(x) = recent(r, ed.emitter, ed.art.binding, self.tick) {
                choose_instance(ed, r, x);
                jump = Some(x.start);
            }
        }
        let b = &mut e.events[ed.art.binding];
        if !rule {
            ed.art.points = false;
            let target = ed.ensemble_panel(
                ui,
                &self.effect,
                &self.snapshot,
                b,
                self.tick,
                &mut self.message,
            );
            if let Some(t) = target.or(jump) {
                self.jump(
                    t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
                );
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut b.enabled, "启用"), "启用图案");
            hit(ui.checkbox(&mut ed.art.solo, "独奏"), "独奏图案");
            hit(ui.checkbox(&mut ed.art.repeat, "循环"), "循环图案");
            hit(ui.checkbox(&mut ed.art.hidden, "净画"), "隐藏图案手柄");
        });
        let selected = ed.selected_glyph(r).map(|(_, x)| x);
        if b.shape == Glyph::Pattern {
            ui.small("图案库引用独立播放。建立片段前，请在「造型」中换成内置图形或自绘点集。");
        } else if let Some(n) = b.clip.as_ref().map(|c| c.layers.len()) {
            ed.art.points = false;
            ui.horizontal_wrapped(|ui| {
                if button(ui, "编辑片段") {
                    ed.art.open_clip = true;
                }
                ui.small(format!("{n} 层 · {}t", b.life));
                if button(ui, "移除片段") {
                    b.clip = None;
                    ensemble::remap(&mut b.score, |_| None);
                }
            });
        } else if button(ui, "建立动画片段") {
            ed.art.points = false;
            b.ensure_clip();
            ed.art.open_clip = true;
        }
        if let Some(x) = selected {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    if x.tier == Tier::Full {
                        MINT
                    } else {
                        Color32::GOLD
                    },
                    format!("{}–{}t · {} {}点", x.start, x.end, tier(x.tier), x.emitted),
                );
                if x.clipped > 0 {
                    ui.colored_label(
                        Color32::GOLD,
                        format!("片尾少 {} 点，可延长时间轴", x.clipped),
                    );
                }
                if x.tier == Tier::Empty {
                    ui.small("试着缩短绘制间隔或增加寿命。");
                }
                if button(ui, "起点") {
                    jump = Some(x.start);
                }
            });
        } else if let Some(x) = recent(r, ed.emitter, ed.art.binding, self.tick) {
            if button(ui, &format!("定位最近实例 · {}t", x.start)) {
                choose_instance(ed, r, x);
                jump = Some(x.start);
            }
        } else if b.enabled {
            ui.colored_label(Color32::GOLD, "暂无实例，检查触发事件、限定面与延迟。");
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (i, s) in ["触发", "造型", "继承", "分配"].iter().enumerate() {
                hit(
                    ui.selectable_value(&mut ed.art.section, i, *s),
                    &format!("图案{s}"),
                );
            }
        });
        ui.push_id(("event63", ed.emitter, ed.art.binding), |ui| {
            let proj = self.workspace.project.as_ref();
            match ed.art.section {
                0 => trigger(ui, b, &p.surfaces),
                1 => geometry(
                    ui,
                    &mut ed.art,
                    b,
                    proj,
                    self.doc["id"].as_str().unwrap_or(""),
                    &mut self.message,
                ),
                2 => inherited(ui, b, proj, &mut self.message),
                _ => limits(ui, b, &mut p.budget),
            }
        });
        if ed.art.section != 1 {
            ed.art.points = false;
        }
        ui.small("金心偏移 · 蓝环旋转 · 绿角缩放 · Esc 取消");
        let kind = e.kind;

        let targets = sim
            .emitters
            .iter()
            .enumerate()
            .filter(|(i, v)| *i != ed.emitter && v.kind == kind && v.events.len() < 16)
            .count();
        if targets > 0
            && button(
                ui,
                &format!("追加给其余 {targets} 个{}", label(kind, &KINDS)),
            )
        {
            let copy = sim.emitters[ed.emitter].events[ed.art.binding].clone();
            for (i, v) in sim.emitters.iter_mut().enumerate() {
                if i != ed.emitter && v.kind == kind && v.events.len() < 16 {
                    v.events.push(copy.clone());
                }
            }
        }
        if let Some(t) = jump {
            self.jump(t.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1));
        }
    }
}
pub(in crate::studio::contact) fn summary(
    ui: &mut Ui,
    r: &SimulationReport,
    ed: &mut Inspector,
) -> Option<u32> {
    if r.orphans > 0 {
        ui.colored_label(
            Color32::GOLD,
            format!(
                "{} 个实例暂未匹配。切到「图案 / 仅这一次 / 联合预算」检查。",
                r.orphans
            ),
        );
    }
    if r.instances.is_empty() {
        return None;
    }
    ui.separator();
    ui.colored_label(MINT, format!("事件图案  ·  {} 次请求", r.instances.len()));
    ui.horizontal_wrapped(|ui| {
        for t in [
            Tier::Full,
            Tier::Outline,
            Tier::Flash,
            Tier::Skipped,
            Tier::Merged,
            Tier::Cooldown,
            Tier::Limited,
            Tier::Clipped,
            Tier::Empty,
        ] {
            let n = r.instances.iter().filter(|x| x.tier == t).count();
            if n > 0 {
                ui.label(format!("{} {n}", tier(t)));
            }
        }
    });
    if let Some(x) = r.instances.iter().find(|x| x.tier != Tier::Full)
        && button(ui, "定位首处降级或限流")
    {
        choose_instance(ed, r, x);
        return Some(if x.emitted == 0 {
            r.tracks[x.track].events[x.event].tick
        } else {
            x.start
        });
    }
    None
}
