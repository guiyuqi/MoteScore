//! The field and the single-skill inspector edit the same track pair.
use super::*;
use mcfx::{
    anchor::{Pose, Region},
    skill::Action,
    trial::{
        guide::{Check, Shape},
        space::Source,
    },
};
#[derive(Default)]
pub(super) struct Guides {
    pub checks: Vec<Check>,
    area: String,
    drag: Option<(usize, egui::Vec2)>,
    pub(super) debug: bool,
}
fn handles(p: Pose, z: Region) -> Vec<[f64; 3]> {
    match z {
        Region::Circle { radius } => vec![p.world([radius, 0., 0.])],
        Region::Sector { radius, angle } => {
            let (s, c) = (angle as f64 * 0.5).to_radians().sin_cos();
            vec![
                p.world([0., 0., radius]),
                p.world([radius * s, 0., radius * c]),
            ]
        }
        Region::Lane { length, width } => vec![
            p.world([0., 0., length]),
            p.world([width / 2., 0., length / 2.]),
        ],
    }
}
fn resize(z: &mut Region, p: Pose, j: usize, x: f64, y: f64) {
    let (s, c) = p.yaw.to_radians().sin_cos();
    let x = x - p.pos[0];
    let y = y - p.pos[2];
    let (side, forward) = (x * c + y * s, y * c - x * s);
    let dim = |v: f64| (v.clamp(0.1, 24.) * 100.).round() / 100.;
    match z {
        Region::Sector { angle, .. } if j == 1 => {
            *angle = (2. * side.abs().atan2(forward).to_degrees())
                .round()
                .clamp(15., 300.) as _
        }
        Region::Sector { radius, .. } | Region::Circle { radius } => {
            *radius = dim(side.hypot(forward))
        }
        Region::Lane { length, width } => {
            if j == 0 {
                *length = dim(forward)
            } else {
                *width = dim(2. * side.abs())
            }
        }
    }
}
impl Editor {
    fn chosen_area(&self) -> Option<&Check> {
        let id = &self.doc.slots.get(self.slot)?.id;
        let active = &self.arena.guide.area;
        self.arena
            .guide
            .checks
            .iter()
            .filter(|c| &c.skill == id && (active.is_empty() || &c.area == active))
            .min_by_key(|a| self.t.abs_diff(self.t.clamp(a.start, a.end)))
    }
    fn guide_shape(&self) -> Option<Shape> {
        if self.page != 3 || self.arena.space.tool != Tool::Guide {
            return None;
        }
        let c = self.chosen_area()?;
        let p = self.plan.as_ref()?;
        p.warning_shape(c.lane, &c.area, self.t.clamp(c.start, c.end))
    }
    pub(super) fn guides(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (j, s) in self.doc.slots.iter().enumerate() {
                if s.enabled && ui.selectable_value(&mut self.slot, j, &s.id).changed() {
                    self.arena.guide.area.clear();
                }
            }
        });
        let s = &mut self.doc.slots[self.slot];
        let id = s.id.clone();
        if s.mode != Mode::Copy {
            ui.label("当前技能来自工程。可在源技能编辑，或复制到本战场。");
            if ui.button("转为战场副本").clicked() {
                if let Some(sk) = self.plan.as_ref().and_then(|p| p.score.doc.skills.get(&id)) {
                    s.snapshot = Some(sk.clone());
                    s.mode = Mode::Copy;
                    s.revision = None;
                } else {
                    self.error = Some("请先修复工程技能引用".into());
                }
            }
            return;
        }
        let Some(sk) = &mut s.snapshot else { return };
        let areas: Vec<_> = sk
            .tracks
            .iter()
            .filter(|k| matches!(k.action, Action::Zone(_)))
            .map(|k| (k.id.clone(), k.label.clone()))
            .collect();
        if areas.is_empty() {
            ui.label("先进入技能编辑，在素材页添加区域判定。");
            return;
        }
        let g = &mut self.arena.guide;
        if !areas.iter().any(|(a, _)| *a == g.area) {
            g.area = areas[0].0.clone();
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("作用区域");
            for (a, name) in &areas {
                ui.selectable_value(&mut g.area, a.clone(), name);
            }
        });
        let field = self.doc.field.as_mut().unwrap();
        let key = g.area.clone();
        let j = sk.index(&key);
        let Some(i) = sk.warning_for(&key) else {
            let lead = if sk.tracks[j].delay == 0 {
                16
            } else {
                sk.tracks[j].delay.min(160)
            };
            if sk.tracks[j].delay == 0 {
                ui.colored_label(AMBER, "当前立即结算，生成预警会推迟 16 刻。");
            }
            if ui.button(format!("生成联动预警 · {lead} t")).clicked() {
                match sk.warn(&key, lead) {
                    Ok(new) => {
                        if let Some(m) = field.space.bindings.get_mut(&id)
                            && let Some(b) = m.remove(&key)
                        {
                            m.insert(new, b);
                        }
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            if let Action::Zone(z) = &mut sk.tracks[j].action {
                skill::zone_editor(ui, z);
            }
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut g.debug, false, "预警样式");
            ui.selectable_value(&mut g.debug, true, "视觉一致性");
        });
        if g.debug {
            self.guide_checks(ui);
            return;
        }
        if let Action::Zone(z) = &mut sk.tracks[j].action {
            ui.collapsing("尺寸、持续与命中规则", |ui| {
                skill::zone_editor(ui, z)
            });
        }
        let k = &mut sk.tracks[i];
        let Action::Warning(w) = &mut k.action else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut k.enabled, "显示预警")
                .on_hover_text("关闭只隐藏粒子，保留计时与结算。");
            let mut rule = field.rule(&id);
            if ui.checkbox(&mut rule.cover, "掩体挡区域").changed() {
                field.rules.insert(id.clone(), rule);
            }
        });
        skill::warning_editor(ui, w, &mut k.contour);
        if let Some(b) = field
            .space
            .bindings
            .get_mut(&id)
            .and_then(|m| m.get_mut(&k.id))
        {
            ui.horizontal_wrapped(|ui| {
                ui.label("跟随");
                ui.selectable_value(&mut b.source, Source::Caster, "施法者");
                ui.selectable_value(&mut b.source, Source::Target, "目标");
                ui.selectable_value(&mut b.source, Source::Start, "起点");
            });
            if b.source != Source::Event {
                ui.horizontal_wrapped(|ui| {
                    let mut lock = b.lock.is_some();
                    if ui.checkbox(&mut lock, "锁定").changed() {
                        b.lock = lock.then_some(w.lead.saturating_sub(5));
                    }
                    if let Some(t) = &mut b.lock {
                        ui.add(DragValue::new(t).range(0..=959).suffix(" t 后"));
                    }
                    ui.small("朝向见「绑定」");
                });
            }
        } else if ui.link("＋ 绑定到施法者").clicked() {
            field
                .space
                .bindings
                .entry(id.clone())
                .or_default()
                .insert(k.id.clone(), Default::default());
        }
        if ui.small_button("解除联动并保留结算时间").clicked() {
            match sk.remove_warning(&key) {
                Ok(old) => {
                    if let Some(m) = field.space.bindings.get_mut(&id)
                        && let Some(b) = m.remove(&old)
                    {
                        m.insert(key, b);
                    }
                }
                Err(e) => self.error = Some(e.to_string()),
            }
            return;
        }
        ui.separator();
        self.guide_summary(ui);
    }
    fn guide_summary(&mut self, ui: &mut Ui) {
        let Some(c) = self.chosen_area().cloned() else {
            ui.small("尚未触发此区域。请先施法或检查事件条件。");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (label, t) in [
                ("起", Some(c.start)),
                ("锁", c.lock),
                ("判", Some(c.strike)),
            ] {
                if let Some(t) = t
                    && ui.small_button(format!("{label} {t} t")).clicked()
                {
                    self.t = t.min(c.end);
                    self.playing = false;
                }
            }
            ui.colored_label(if c.status == "同步" { MINT } else { AMBER }, c.status);
        });
        let v = c.final_frame;
        ui.label(format!(
            "结算边界 {}/{}   ·   遮挡 {}   ·   命中 {}/{}",
            v.visible,
            v.boundary - v.masked,
            v.masked,
            c.hits,
            c.tests
        ));
    }
    fn guide_checks(&mut self, ui: &mut Ui) {
        self.guide_summary(ui);
        let Some(c) = self.chosen_area().cloned() else {
            return;
        };
        if let (Some(d), Some(a), Some(t)) = (c.drift, c.turn, c.check) {
            ui.label(format!(
                "偏移 {d:.3} 格   ·   转角 {a:.1}°   ·   时差 {} t",
                t as i64 - c.strike as i64
            ));
        }
        ui.small("按轨道和时刻汇总。同刻重叠的边界合并计数。");
        let Some(r) = &self.run else { return };
        if let Some(v) = r
            .ticks
            .get(self.t as usize)
            .and_then(|t| t.lanes.get(c.lane))
            .and_then(|v| v.guides.get(&c.track))
        {
            ui.label(format!(
                "当前 {} t   ·   已发 {}   ·   裁剪 {}   ·   高差 {}",
                self.t, v.sent, v.clipped, v.projected
            ));
            ui.label(format!(
                "轮廓保底 {}/{}   ·   探测 {}   ·   超限 {}",
                v.protected, v.minimum, v.probes, v.missed
            ));
        } else {
            ui.small("当前刻没有预警刷新");
        }
        ui.separator();
        ui.label("点击跳至刷新刻");
        for t in c.start..=c.end {
            if let Some(v) = r
                .ticks
                .get(t as usize)
                .and_then(|r| r.lanes.get(c.lane))
                .and_then(|v| v.guides.get(&c.track))
            {
                let n = v.boundary - v.masked;
                let label = format!(
                    "{t:>3} t    {}/{} 点   遮挡 {}   省略 {}",
                    v.visible,
                    n,
                    v.masked,
                    n.saturating_sub(v.visible)
                );
                if ui.selectable_label(t == self.t, label).clicked() {
                    self.t = t;
                    self.playing = false;
                }
            }
        }
        ui.separator();
        let input = self
            .plan
            .as_ref()
            .and_then(|p| p.battle.as_ref())
            .and_then(|b| b.accepted.get(c.lane));
        for a in self
            .arena
            .space
            .checks
            .iter()
            .filter(|v| v.tick == c.strike && Some(&v.input) == input)
        {
            ui.small(format!(
                "目标 {}    {}",
                a.target.map_or(0, |n| n + 1),
                a.reason
            ));
        }
        if let Some(a) = &self.audit {
            ui.label(format!(
                "Observer   ·   {} 次采集   ·   {} 处差异",
                a.runs, a.differences
            ));
        }
    }
    pub(super) fn guide_overlay(&self, p: &egui::Painter, r: Rect) {
        let (Some(shape), Some(c)) = (self.guide_shape(), self.chosen_area()) else {
            return;
        };
        let project = |v: [f64; 3]| self.camera.project(r, v.map(|x| x as f32)).0;
        let border = |pose: Pose, color: Color32| {
            p.add(egui::Shape::line(
                (0..=80)
                    .map(|i| project(pose.world(shape.region.edge(i as f64 / 80.))))
                    .collect(),
                (1.1, color),
            ));
        };
        if let Some(pos) = c.hit_position {
            border(
                Pose {
                    pos,
                    yaw: c.hit_yaw.unwrap_or(c.yaw),
                },
                MINT.gamma_multiply(0.62),
            );
        }
        border(shape.pose, AMBER.gamma_multiply(0.68));
        for (v, hidden) in &shape.points {
            let q = project(*v);
            if *hidden {
                for u in [vec2(3., 3.), vec2(-3., 3.)] {
                    p.line_segment([q - u, q + u], (1.6, Color32::LIGHT_RED));
                }
            } else {
                p.circle_stroke(q, 2.3, (1., AMBER));
            }
        }
        for v in handles(shape.pose, shape.region) {
            let q = project(v);
            p.circle_filled(q, 6., Color32::WHITE);
            p.circle_stroke(q, 6., (1.7, Color32::BLACK));
        }
    }
    pub(super) fn guide_input(&mut self, ui: &Ui, r: Rect, res: &egui::Response) -> bool {
        if !ui.input(|i| i.pointer.primary_down()) {
            self.arena.guide.drag = None;
        }
        let Some(shape) = self.guide_shape() else {
            return false;
        };
        let pose = shape.pose;
        if res.drag_started_by(egui::PointerButton::Primary)
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            self.arena.guide.drag = handles(pose, shape.region)
                .into_iter()
                .enumerate()
                .find_map(|(j, p)| {
                    let delta = q - self.camera.project(r, p.map(|x| x as f32)).0;
                    (delta.length() < 13.).then_some((j, delta))
                });
        }
        let Some((j, delta)) = self.arena.guide.drag else {
            return false;
        };
        self.playing = false;
        let mut plane = self.camera;
        plane.target[1] -= pose.pos[1] as f32;
        if let Some([x, z]) = res
            .interact_pointer_pos()
            .and_then(|q| desk::ground(plane, r, q - delta))
            && let Some(sk) = &mut self.doc.slots[self.slot].snapshot
            && let Some(k) = sk.tracks.iter_mut().find(|k| k.id == self.arena.guide.area)
            && let Action::Zone(zone) = &mut k.action
        {
            resize(&mut zone.region, pose, j, x, z);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotated_handles_edit_local_dimensions() {
        let pose = Pose {
            pos: [-2., 1., 4.],
            yaw: 90.,
        };
        let mut z = Region::Lane {
            length: 4.,
            width: 2.,
        };
        resize(&mut z, pose, 0, -8., 4.);
        resize(&mut z, pose, 1, -5., 6.);
        assert_eq!(
            z,
            Region::Lane {
                length: 6.,
                width: 4.
            }
        );
        z = Region::Sector {
            radius: 4.,
            angle: 20,
        };
        resize(&mut z, pose, 1, -4., 6.);
        assert_eq!(
            z,
            Region::Sector {
                radius: 4.,
                angle: 90
            }
        );
        for v in [
            Region::Circle { radius: 3.3 },
            z,
            Region::Lane {
                length: 2.5,
                width: 2.5,
            },
        ] {
            let mut copy = v;
            for (i, [x, _, z]) in handles(pose, v).into_iter().enumerate() {
                resize(&mut copy, pose, i, x, z);
            }
            assert_eq!(copy, v);
        }
    }
}
