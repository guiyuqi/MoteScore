//! Rehearsal controls are editor state. Choosing a breakpoint or changing
//! the watched caster does not mutate the saved skill.
use super::*;
use mcfx::flight::Target;
#[derive(Default)]
pub(super) struct DebugView {
    pub lane: usize,
    pub target: usize,
    pub stopped: bool,
    pub event: Option<usize>,
    pub armed: bool,
    pub audit: Option<SkillAudit>,
    bp: Breakpoint,
    this_track: bool,
    this_target: bool,
    drag: Option<(usize, bool)>,
    end: bool,
}

pub(in crate::studio::flow) fn zone_editor(ui: &mut Ui, z: &mut Zone) {
    let mut shape = match z.region {
        Region::Circle { .. } => 0,
        Region::Sector { .. } => 1,
        Region::Lane { .. } => 2,
    };
    let old = shape;
    choice(ui, &mut shape, &[(0, "圆形"), (1, "扇形"), (2, "直线")]);
    if old != shape {
        let size = match z.region {
            Region::Circle { radius } | Region::Sector { radius, .. } => radius,
            Region::Lane { length, .. } => length,
        };
        z.region = match shape {
            0 => Region::Circle { radius: size },
            1 => Region::Sector {
                radius: size,
                angle: 90,
            },
            _ => Region::Lane {
                length: size,
                width: 2.,
            },
        };
    }
    match &mut z.region {
        Region::Circle { radius } | Region::Sector { radius, .. } => {
            slider(ui, "半径", radius, 0.1, 24., " 格")
        }
        Region::Lane { length, width } => {
            slider(ui, "长度", length, 0.1, 24., " 格");
            slider(ui, "宽度", width, 0.1, 24., " 格");
        }
    }
    if let Region::Sector { angle, .. } = &mut z.region {
        slider(ui, "张角", angle, 15, 300, "°");
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("高度差 ±");
        ui.add(DragValue::new(&mut z.height).speed(0.05).range(0.1..=8.));
        ui.label("高度偏移");
        ui.add(
            DragValue::new(&mut z.offset_y)
                .speed(0.05)
                .range(-16.0..=16.),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("持续");
        ui.add(DragValue::new(&mut z.duration).range(1..=160).suffix(" t"));
        ui.label("间隔");
        ui.add(DragValue::new(&mut z.interval).range(1..=160).suffix(" t"));
        ui.colored_label(MINT, format!("{} 次", z.duration.div_ceil(z.interval)));
    });
    ui.horizontal_wrapped(|ui| {
        let mut once = z.cooldown == 0;
        if ui.checkbox(&mut once, "每个目标只命中一次").changed() {
            z.cooldown = if once { 0 } else { z.interval };
        }
        if !once {
            ui.label("冷却");
            ui.add(DragValue::new(&mut z.cooldown).range(1..=160).suffix(" t"));
        }
    });
    ui.checkbox(&mut z.feedback, "绘制轮廓和受击闪光")
        .on_hover_text("关闭视觉反馈或粒子预算不足时照常判定。");
    ui.colored_label(DIM, "以目标脚下为准，边界算命中。每个区域独立计时。");
}

pub(super) fn color(v: Verdict) -> Color32 {
    match v {
        Verdict::Hit => MINT,
        Verdict::Outside => DIM,
        Verdict::Repeat => AMBER,
        Verdict::Height => Color32::LIGHT_RED,
    }
}
fn title(on: StopOn) -> &'static str {
    match on {
        StopOn::Contact(s) => s.title(),
        StopOn::Decision(None) => "任意区域判定",
        StopOn::Decision(Some(Verdict::Hit)) => "区域命中",
        StopOn::Decision(Some(v)) => v.title(),
        StopOn::Cut => "打断",
        StopOn::Power => "强度不足",
    }
}
impl StudioSkill {
    #[cfg(test)]
    pub(in crate::studio::flow) fn demo_debug(&mut self, tab: &str) {
        self.tab = if tab.ends_with("targets") { 4 } else { 2 };
        self.debug.armed = true;
        self.debug.lane = 1;
        self.debug.bp.on = StopOn::Decision(Some(Verdict::Repeat));
    }
    pub(super) fn targets(&mut self, ui: &mut Ui) {
        ui.heading("移动目标");
        ui.colored_label(
            DIM,
            "各路共享同一组训练目标。实战只检测带 hurt 标签的实体。",
        );
        let tr = &mut self.doc.training;
        ui.horizontal_wrapped(|ui| {
            ui.label("施法者");
            ui.add(DragValue::new(&mut tr.instances).range(1..=16));
            ui.label("间距");
            ui.add(DragValue::new(&mut tr.spacing).speed(0.05).range(0.5..=8.));
            if tr.instances > 1 {
                ui.label("内收");
                ui.add(DragValue::new(&mut tr.fan).range(-90..=90).suffix("°"))
                    .on_hover_text("最外侧施法者面向中心的角度，只影响区域方向。");
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for i in 0..tr.targets.len() {
                ui.selectable_value(&mut self.debug.target, i, format!("T{}", i + 1));
            }
            if ui
                .add_enabled(tr.targets.len() < 12, Button::new("＋ 目标"))
                .clicked()
            {
                let i = tr.targets.len();
                let from = [i as f64 % 5. - 2., 0., 3. + (i / 5) as f64];
                tr.targets.push(Target {
                    from,
                    to: from,
                    travel: 20,
                });
                self.debug.target = i;
            }
        });
        let j = self.debug.target;
        if tr.targets.get(j).is_none() {
            ui.label("添加目标后，在视口拖动起点和终点。");
            return;
        }
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("T{} 路线", j + 1));
            ui.selectable_value(&mut self.debug.end, false, "起点");
            ui.selectable_value(&mut self.debug.end, true, "终点");
            if ui.small_button("移除").clicked() {
                tr.targets.remove(j);
                self.debug.target = j.saturating_sub(1);
            }
        });
        let Some(target) = tr.targets.get_mut(j) else {
            return;
        };
        let mut stationary = target.from == target.to;
        if ui.checkbox(&mut stationary, "固定站位").changed() {
            target.to = target.from;
            if !stationary {
                target.to[0] += if target.from[0] > 60. { -3. } else { 3. };
                self.debug.end = true;
            } else {
                self.debug.end = false;
            }
        }
        if !stationary {
            slider(ui, "移动时长", &mut target.travel, 1, 480, " t");
        }
        let p = if !stationary && self.debug.end {
            &mut target.to
        } else {
            &mut target.from
        };
        ui.horizontal_wrapped(|ui| {
            for (x, name) in p.iter_mut().zip(["X", "Y", "Z"]) {
                ui.label(name);
                ui.add(DragValue::new(x).speed(0.02).range(-64.0..=64.));
            }
        });
        if stationary {
            target.to = target.from;
        }
        ui.colored_label(
            DIM,
            "坐标相对施法队列中心。拖动圆点调整位置，Shift 吸附到 1/16 格。",
        );
        if ui.button("查看判定与断点   ›").clicked() {
            self.tab = 2;
        }
    }
    pub(super) fn drag_target(&mut self, ui: &Ui, res: &egui::Response) -> bool {
        let cam = self.camera;
        let tr = &mut self.doc.training;
        let pick = |p: Pos2| {
            let mut nearest = None;
            let mut dist = 13.;
            for (j, target) in tr.targets.iter().enumerate() {
                for (end, point) in [(false, target.from), (true, target.to)] {
                    let pos = cam
                        .project(res.rect, add(point, [0., 0., -6.]).map(|v| v as f32))
                        .0;
                    let d = p.distance(pos);
                    if d < dist {
                        nearest = Some((j, end));
                        dist = d;
                    }
                }
            }
            nearest
        };
        if res.hovered() && res.hover_pos().and_then(pick).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if res.clicked()
            && let Some((j, end)) = res.interact_pointer_pos().and_then(pick)
        {
            self.debug.target = j;
            self.debug.end = end;
        }
        if res.drag_started_by(egui::PointerButton::Primary) {
            self.debug.drag = ui.input(|i| i.pointer.press_origin()).and_then(pick);
        }
        if !res.dragged_by(egui::PointerButton::Primary) {
            self.debug.drag = None;
            return false;
        }
        let Some((j, end)) = self.debug.drag else {
            return false;
        };
        let Some(target) = tr.targets.get_mut(j) else {
            return false;
        };
        self.debug.target = j;
        self.debug.end = end;
        let fixed = target.from == target.to;
        let mut point = if end { target.to } else { target.from };
        let mut shifted = cam;
        shifted.target[1] -= point[1] as f32;
        if let Some([x, z]) = res
            .interact_pointer_pos()
            .and_then(|p| desk::ground(shifted, res.rect, p))
        {
            let grid = if ui.input(|i| i.modifiers.shift) {
                16.
            } else {
                64.
            };
            let snap = |v: f64| (v.clamp(-64., 64.) * grid).round() / grid;
            let before = self.doc.clone();
            point[0] = snap(x);
            point[2] = snap(z + 6.);
            let target = &mut self.doc.training.targets[j];
            if !end || fixed {
                target.from = point;
            }
            if end || fixed {
                target.to = point;
            }
            self.update(before);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        true
    }
}

impl StudioSkill {
    fn next_stop(&self, frames: u32) -> Option<mcfx::skill::Stop> {
        let mut bp = self.debug.bp;
        bp.slot = Some(self.debug.lane);
        bp.track = (self.debug.this_track && bp.on != StopOn::Cut).then_some(self.slot);
        bp.target = (self.debug.this_target
            && matches!(bp.on, StopOn::Decision(_))
            && !self.doc.training.targets.is_empty())
        .then_some(self.debug.target);
        let length = self.plan.period * self.doc.training.rounds;
        let last = self.t + frames.min(length);
        self.run
            .breakpoint(&self.doc, bp, self.t + 1, last)
            .or_else(|| {
                if last < length {
                    return None;
                }
                self.run.breakpoint(&self.doc, bp, 0, last - length)
            })
    }
    pub(super) fn advance(&mut self, frames: u32) {
        self.debug.stopped = false;
        self.debug.event = None;
        if self.debug.armed
            && let Some(stop) = self.next_stop(frames)
        {
            self.stop_at(stop);
        } else {
            self.t = (self.t + frames) % (self.plan.period * self.doc.training.rounds);
        }
    }
    fn stop_at(&mut self, stop: mcfx::skill::Stop) {
        self.seek(stop.tick);
        self.debug.stopped = true;
        self.tab = 2;
        if let Some(i) = stop.track {
            self.select(i);
        }
        if let Some(j) = stop.target {
            self.debug.target = j;
        }
    }
    pub(super) fn audit_panel(&mut self, ui: &mut Ui) {
        if let Some(a) = &self.debug.audit {
            ui.colored_label(if a.differences == 0 { MINT } else { AMBER }, a.summary());
            if let Some((Some(t), _)) = &a.first
                && ui.button("定位首处差异").clicked()
            {
                self.seek(*t);
                self.tab = 2;
            }
        } else {
            ui.colored_label(DIM, "拖入 Observer 的 profile.zip 对照当前版本。");
        }
        ui.separator();
    }
    pub(super) fn debug_panel(&mut self, ui: &mut Ui) {
        let age = self.t % self.plan.period;
        let base = self.t - age;
        let tr = &self.doc.training;
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            ui.heading("事件调试");
            let mut lane = self.debug.lane + 1;
            ui.label("施法");
            if ui
                .add(
                    DragValue::new(&mut lane)
                        .range(1..=tr.instances as usize)
                        .suffix(format!(" / {}", tr.instances)),
                )
                .changed()
            {
                self.debug.lane = lane - 1;
            }
            if self.debug.stopped {
                ui.colored_label(AMBER, "已暂停");
            }
        });
        if tr.instances > 1 {
            ui.horizontal_wrapped(|ui| {
                for j in 0..tr.instances as usize {
                    ui.selectable_value(&mut self.debug.lane, j, format!("第 {} 路", j + 1));
                }
            });
        }
        ui.separator();
        let dbg = &mut self.debug;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut dbg.armed, "断点")
                .on_hover_text("播放抵达所选条件时暂停。空格继续，方向键逐刻查看。");
            egui::ComboBox::from_id_salt("stop-on")
                .width(112.)
                .selected_text(title(dbg.bp.on))
                .show_ui(ui, |ui| {
                    use StopOn::*;
                    for on in [
                        Decision(Some(Verdict::Hit)),
                        Decision(Some(Verdict::Repeat)),
                        Decision(Some(Verdict::Outside)),
                        Decision(Some(Verdict::Height)),
                        Decision(None),
                        Contact(Signal::Start),
                        Contact(Signal::Hit),
                        Contact(Signal::Block),
                        Contact(Signal::Lost),
                        Contact(Signal::End),
                        Power,
                        Cut,
                    ] {
                        ui.selectable_value(
                            &mut dbg.bp.on,
                            on,
                            if on == Contact(Signal::Hit) {
                                "飞行命中"
                            } else {
                                title(on)
                            },
                        );
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            if dbg.bp.on != StopOn::Cut {
                ui.checkbox(&mut dbg.this_track, "仅选中轨");
            }
            if matches!(dbg.bp.on, StopOn::Decision(_)) && !tr.targets.is_empty() {
                ui.checkbox(&mut dbg.this_target, "指定目标");
                if dbg.this_target {
                    let mut j = dbg.target + 1;
                    if ui
                        .add(
                            DragValue::new(&mut j)
                                .range(1..=tr.targets.len())
                                .prefix("T"),
                        )
                        .changed()
                    {
                        dbg.target = j - 1;
                    }
                }
            }
        });
        let lane = dbg.lane;
        let next = self.next_stop(self.plan.period * self.doc.training.rounds);
        let mut stop = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(next.is_some(), Button::new("下一处断点   ›"))
                .clicked()
            {
                stop = next;
            }
            if let Some(s) = next {
                ui.colored_label(
                    DIM,
                    format!(
                        "第 {} 轮 · {} t",
                        s.tick / self.plan.period + 1,
                        s.tick % self.plan.period
                    ),
                );
            } else {
                ui.colored_label(DIM, "无匹配事件");
            }
        });
        ui.separator();
        let results: Vec<_> = self
            .run
            .decisions
            .iter()
            .filter(|d| d.slot == lane)
            .collect();
        if !results.is_empty() {
            let hits = results.iter().filter(|d| d.verdict == Verdict::Hit).count();
            pair(
                ui,
                "本轮受击 / 判定",
                format!("{hits} / {}", results.len()),
                MINT,
            );
            let mut ticks: Vec<_> = results.iter().map(|d| d.tick).collect();
            ticks.dedup();
            ui.horizontal_wrapped(|ui| {
                for t in ticks {
                    if ui.selectable_label(age == t, format!("{t} t")).clicked() {
                        jump = Some(t);
                    }
                }
            });
            if !results.iter().any(|d| d.tick == age) {
                ui.colored_label(DIM, "选择上方判定刻，逐个检查目标。");
            }
            for d in results.into_iter().filter(|d| d.tick == age) {
                let trk = &self.doc.tracks[d.track];
                let c = color(d.verdict);
                let [x, y, z] = d.feet;
                let o = d.pivot.pos;
                let delta = (x - o[0]).hypot(z - o[2]);
                ui.horizontal_wrapped(|ui|{
                    if ui.selectable_label(d.target==self.debug.target,format!("T{}",d.target+1)).clicked(){self.debug.target=d.target;}
                    ui.colored_label(c,RichText::new(d.verdict.title()).strong()).on_hover_text(format!("{}  ·  片段 {}\n目标脚下 [{x:.3}, {y:.3}, {z:.3}]\n中心 [{:.3}, {:.3}, {:.3}]",trk.label,d.occurrence+1,o[0],o[1],o[2]));
                    ui.colored_label(DIM,format!("水平 {delta:.3}   ΔY {:+.3}",y-o[1]));
                });
            }
            ui.separator();
        } else if self
            .doc
            .tracks
            .iter()
            .any(|k| matches!(k.action, Cue::Zone(_)))
            && tr.targets.is_empty()
            && ui.link("去「目标」添加排练对象   ›").clicked()
        {
            self.tab = 4;
            self.overlay = true;
        }
        for skip in self.run.gated.iter().filter(|s| s.slot == lane) {
            if ui
                .button(format!(
                    "{} t · {} 强度不足",
                    skip.tick,
                    self.doc.tracks[skip.track.unwrap()].label
                ))
                .clicked()
            {
                jump = Some(skip.tick);
            }
        }
        if let Some(t) = tr.interrupt
            && ui.button(format!("{t} t · 打断")).clicked()
        {
            jump = Some(t);
        }
        self.events(ui);
        if let Some(t) = jump {
            self.seek(base + t);
        }
        if let Some(s) = stop {
            self.stop_at(s);
        }
    }
    pub(super) fn draw_zones(&self, p: &egui::Painter, rect: Rect, t: u32) {
        if self.doc.training.interrupt.is_some_and(|cut| cut <= t) {
            return;
        }
        let tr = &self.doc.training;
        let proj = |v: V| self.camera.project(rect, v.map(|x| x as f32)).0;
        for o in &self.run.occurrences {
            let k = &self.doc.tracks[o.track];
            if let Cue::Zone(z) = &k.action {
                let pivot = z.pivot(&o.context);
                let focus = o.slot == self.debug.lane;
                if t > o.end + 2 || (t < o.start.saturating_sub(k.delay.max(10)) && self.tab != 4) {
                    continue;
                }
                let c = if focus {
                    if t >= o.start && z.pulse(t - o.start) {
                        MINT
                    } else {
                        AMBER
                    }
                } else {
                    DIM.gamma_multiply(0.42)
                };
                let ring = |dy| {
                    (0..=80)
                        .map(|j| {
                            proj(pivot.world(add(z.region.edge(j as f64 / 80.), [0., dy, 0.])))
                        })
                        .collect()
                };
                p.add(egui::Shape::line(
                    ring(0.),
                    Stroke::new(if focus { 1.8_f32 } else { 1. }, c),
                ));
                if focus && (self.tab == 4 || self.tab == 0) {
                    p.add(egui::Shape::line(
                        ring(z.height),
                        Stroke::new(1_f32, c.gamma_multiply(0.35)),
                    ));
                    for j in 0..8 {
                        let pt = z.region.edge(j as f64 / 8.);
                        p.line_segment(
                            [
                                proj(pivot.world(pt)),
                                proj(pivot.world(add(pt, [0., z.height, 0.]))),
                            ],
                            (1., c.gamma_multiply(0.28)),
                        );
                    }
                }
                if self.tab == 2 || self.tab == 4 {
                    let q = proj(pivot.pos);
                    p.circle_filled(q, 4., c);
                    p.text(
                        q + vec2(0., 10.),
                        Align2::CENTER_TOP,
                        format!("P{}", o.slot + 1),
                        FontId::monospace(13.),
                        c,
                    );
                }
            }
        }
        let mut badges = Vec::<Rect>::new();
        for (j, target) in tr.targets.iter().enumerate() {
            let feet = tr.feet(j, t);
            let point = proj(feet);
            let head = proj(add(feet, [0., 1.6, 0.]));
            let selected = self.debug.target == j;
            let verdict = self
                .run
                .decisions
                .iter()
                .find(|d| {
                    d.tick == t
                        && d.slot == self.debug.lane
                        && d.target == j
                        && d.track == self.slot
                })
                .or_else(|| {
                    self.run
                        .decisions
                        .iter()
                        .find(|d| d.tick == t && d.slot == self.debug.lane && d.target == j)
                });
            let c = verdict.map_or(hue(5), |d| color(d.verdict));
            if self.tab == 4 {
                let [a, b] = [target.from, target.to].map(|v| proj(add(v, [0., 0., -6.])));
                p.extend(egui::Shape::dashed_line(&[a, b], (1.5, DIM), 4., 3.));
                for (end, x) in [(false, a), (true, b)] {
                    p.circle_filled(x, 5., if end { AMBER } else { MINT });
                    if selected && target.from != target.to {
                        p.text(
                            x + vec2(9., 3.),
                            Align2::LEFT_CENTER,
                            if end { "终" } else { "起" },
                            FontId::proportional(13.),
                            PAPER,
                        );
                    }
                }
            }
            p.line_segment([point, head], (1.6, c));
            p.circle_stroke(head, 5., (1.6, c));
            if selected {
                p.circle_stroke(point, 9., (1.7, PAPER));
            }
            let label = if let Some(d) = verdict
                && self.tab == 2
            {
                format!("T{} · {}", j + 1, d.verdict.title())
            } else {
                format!("T{}", j + 1)
            };
            let anchor = head + vec2(0., -10.);
            let galley = p.layout_no_wrap(label, FontId::proportional(13.), c);
            let mut badge = Align2::CENTER_BOTTOM.anchor_size(anchor, galley.size());
            for _ in 0..badges.len() {
                if !badges.iter().any(|r| r.expand(8.).intersects(badge)) {
                    break;
                }
                badge = badge.translate(vec2(0., -galley.size().y - 9.));
            }
            if badge.bottom() < anchor.y - 1. {
                p.line_segment([head, badge.center_bottom()], (1., c.gamma_multiply(0.6)));
            }
            badges.push(badge);
            p.rect_filled(badge.expand(3.), 3., DEEP);
            p.galley(badge.min, galley, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_lane_pause_across_frames_and_wrap_without_editing() -> Result<()> {
        let mut e = StudioSkill::new(Skill::breach(4), None, Path::new("."))?;
        e.debug.lane = 1;
        e.debug.bp.on = StopOn::Decision(Some(Verdict::Repeat));
        e.debug.armed = true;
        e.seek(15);
        e.playing = true;
        e.advance(15);
        assert_eq!(e.t, 20);
        assert_eq!(e.tab, 2);
        assert!(e.debug.stopped && !e.playing);
        assert_eq!(e.debug.target, 0);
        e.advance(10);
        assert_eq!(e.t, 24);
        e.seek(260);
        e.advance(40);
        assert_eq!(e.t, 20);
        assert_eq!(e.saved, e.doc);
        Ok(())
    }

    #[test]
    fn actual_pointer_drag_of_moving_endpoint_is_one_undo_step() -> Result<()> {
        let mut e = StudioSkill::new(Skill::breach(1), None, Path::new("."))?;
        let ctx = egui::Context::default();
        let draw = |e: &mut StudioSkill, events| {
            let mut rect = Rect::NOTHING;
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let response = ui.allocate_response(
                            egui::vec2(800., 500.),
                            egui::Sense::click_and_drag(),
                        );
                        rect = response.rect;
                        e.drag_target(ui, &response);
                    });
                },
            );
            rect
        };
        let rect = draw(&mut e, vec![]);
        let a = e.camera.project(rect, [0., 0., 1.]).0;
        let b = e.camera.project(rect, [2., 0., 0.]).0;
        let mouse = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        use egui::Event::PointerMoved;
        draw(&mut e, vec![PointerMoved(a), mouse(a, true)]);
        draw(&mut e, vec![PointerMoved(a.lerp(b, 0.5))]);
        draw(&mut e, vec![PointerMoved(b)]);
        draw(&mut e, vec![mouse(b, false)]);
        e.commit();
        let t = &e.doc.training.targets[0];
        assert_eq!(t.from, [0., 0., 2.]);
        assert_eq!(t.to, [2., 0., 6.]);
        assert_eq!(e.undo.len(), 1);
        e.history(true);
        assert_eq!(e.saved, e.doc);
        Ok(())
    }

    #[test]
    fn deleting_watched_sweep_rebuilds_before_paint() -> Result<()> {
        let mut e = StudioSkill::new(Skill::breach(2), None, Path::new("."))?;
        let ctx = egui::Context::default();
        let frame = |e: &mut StudioSkill, events| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(960., 640.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    e.draw(ctx, Path::new("."), false);
                },
            );
        };
        e.seek(16);
        e.select(1);
        for tab in [0, 1, 3, 4, 2] {
            e.tab = tab;
            frame(&mut e, vec![]);
        }
        assert_eq!(e.saved, e.doc);
        frame(
            &mut e,
            vec![egui::Event::Key {
                key: Key::Delete,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert_eq!(e.doc.tracks.len(), 1);
        assert!(e.run.decisions.is_empty());
        e.history(true);
        assert_eq!(e.run.decisions.len(), 5);
        Ok(())
    }
}
