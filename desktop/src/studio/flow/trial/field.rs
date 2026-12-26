use super::*;
mod collision;
mod guide;
mod space;
use mcfx::trial::field::{Actor, Field, Input, LIMIT, Outcome, Side};
use mcfx::trial::space::Face;
use space::{Spatial, Tool, add_key};

#[derive(Default)]
pub(super) struct Controls {
    pub owner: usize,
    pub aim: Option<usize>,
    endpoint: bool,
    space: Spatial,
    guide: guide::Guides,
    pub physics: mcfx::trial::physics::Budget,
    pub contact: usize,
    pub collision_tick: Option<u32>,
    zoom: u32,
    pub recording: bool,
    drag_time: Option<(usize, u32)>,
}
pub(super) fn conditions(ui: &mut Ui, f: &mut Field, id: &str) {
    let mut r = f.rule(id);
    let old = r;
    ui.horizontal_wrapped(|ui| {
        ui.label("筛选");
        for side in [Side::Enemy, Side::Ally, Side::Any] {
            ui.selectable_value(&mut r.side, side, side.title());
        }
    });
    let choose = |ui: &mut Ui, key: &str, code: &mut u8| {
        let label = if *code == 0 {
            "无"
        } else {
            &f.states[*code as usize - 1].name
        };
        egui::ComboBox::from_label(key)
            .selected_text(label)
            .show_ui(ui, |ui| {
                ui.selectable_value(code, 0, "无");
                for (j, s) in f.states.iter().enumerate() {
                    ui.selectable_value(code, j as u8 + 1, &s.name);
                }
            });
    };
    choose(ui, "目标需持有", &mut r.need);
    if r.need > 0 {
        let max = f.states[r.need as usize - 1].cap;
        ui.horizontal(|ui| {
            ui.add(DragValue::new(&mut r.stacks).range(1..=max).suffix(" 层"));
            ui.checkbox(&mut r.consume, "起手成功时消耗");
        });
    }
    choose(ui, "命中后附加", &mut r.grant);
    if r.grant > 0 {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut r.projectile, false, "区域命中");
            ui.selectable_value(&mut r.projectile, true, "飞行物命中");
        });
        let s = &f.states[r.grant as usize - 1];
        ui.colored_label(
            MINT,
            format!(
                "{}   +1 层    ·    上限 {}    ·    刷新至 {} t",
                s.name, s.cap, s.ttl
            ),
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut r.sight, "选敌需视线");
        ui.checkbox(&mut r.cover, "掩体挡区域");
        ui.checkbox(&mut r.pass, "弹道穿墙");
    });
    if old != r {
        f.rules.insert(id.to_owned(), r);
    }
    ui.small("同刻按输入顺序检查，命中产生的状态从下一刻可用于施法。");
}
impl Editor {
    pub(super) fn update_space(&mut self) {
        self.arena.physics = self
            .plan
            .as_ref()
            .zip(self.run.as_ref())
            .map(|(p, r)| p.physics(r))
            .unwrap_or_default();
        self.arena.guide.checks = self
            .plan
            .as_ref()
            .zip(self.run.as_ref())
            .map(|(p, r)| p.warning_checks(r))
            .unwrap_or_default();
        self.arena.space.checks = self
            .plan
            .as_ref()
            .map(|p| p.spatial_checks())
            .unwrap_or_default();
    }
    pub(super) fn field_hint(&self) -> &'static str {
        match self.arena.space.tool {
            Tool::Map if self.page == 3 => "拖动障碍编号移位    ·    滚轮缩放    ·    右侧调整边界",
            Tool::Motion if self.page == 3 => "拖动角色记录走位    ·    拖动时间轴菱形改时刻",
            Tool::Guide if self.page == 3 => {
                "拖动白点改尺寸    ·    红叉为遮挡    ·    青色为结算边界"
            }
            Tool::Collision if self.page == 3 => {
                "青线为箭体    ·    琥珀色为目标运动    ·    白点为接触位置"
            }
            Tool::Debug if self.page == 3 => "点右侧判定跳转    ·    红色表示受阻    ·    滚轮缩放",
            _ => "左键选人    ·    右键锁定    ·    拖动移位    ·    1–9 施法    ·    X 打断",
        }
    }
    pub(super) fn space_demo(&mut self) {
        self.arena.guide.debug = self.doc.id.starts_with("bwall");
        self.arena.space.tool = if self.doc.label.contains("穿隙") {
            self.arena.owner = 1;
            self.arena.aim = None;
            Tool::Collision
        } else if self.doc.label.contains("示界") {
            Tool::Guide
        } else if self.doc.id.starts_with("ewall") || self.doc.id.starts_with("ehunt") {
            Tool::Debug
        } else {
            Tool::Motion
        };
        if self.doc.id.starts_with("efeint") {
            self.arena.owner = 1;
            self.arena.aim = None;
        }
    }
    pub(super) fn fit_actors(&mut self) {
        let Some(f) = &self.doc.field else { return };
        let mut lo = f.actors[0].path.from;
        let mut hi = lo;
        for p in f
            .actors
            .iter()
            .flat_map(|a| {
                [a.path.from, a.path.to]
                    .into_iter()
                    .chain(a.keys.iter().map(|k| k.pos))
            })
            .chain(
                f.space
                    .obstacles
                    .iter()
                    .flat_map(|b| [b.min.map(f64::from), b.max.map(f64::from)]),
            )
        {
            for j in 0..3 {
                lo[j] = lo[j].min(p[j]);
                hi[j] = hi[j].max(p[j]);
            }
        }
        self.camera = Camera {
            yaw: -0.32,
            pitch: 0.83,
            zoom: (if f.actors.iter().any(|a| !a.keys.is_empty()) {
                7.9
            } else {
                6.1
            }) / ((hi[0] - lo[0]).max(hi[2] - lo[2]) as f32 + 4.).max(8.),
            target: [
                ((lo[0] + hi[0]) * 0.5) as f32,
                ((lo[1] + hi[1]) * 0.5 + 0.5) as f32,
                ((lo[2] + hi[2]) * 0.5) as f32,
            ],
        };
    }
    pub(super) fn convert_field(&mut self) {
        let mut f = Field::default();
        let mut actors: Vec<Actor> = vec![];
        for c in &self.doc.casts {
            let k = actors
                .iter()
                .position(|a| a.path.from == c.pos && a.yaw == c.yaw)
                .unwrap_or(actors.len());
            if k == actors.len() {
                if k >= 15 || c.tick >= 960 || c.pos.iter().any(|v| v.abs() > 30.) {
                    self.error = Some(
                        "转换需要至多 15 个起点，坐标在 ±30 格，输入早于 960 t。原排练已保留。"
                            .into(),
                    );
                    return;
                }
                let mut a = Actor::new(&format!("角色 {}", k + 1), 1, c.pos);
                a.yaw = c.yaw;
                actors.push(a);
            }
            if c.tick >= 960 {
                self.error = Some("输入超出 960 刻".into());
                return;
            }
            f.inputs.push(Input {
                tick: c.tick,
                actor: k,
                target: None,
                skill: c.skill.clone(),
            });
        }
        if !actors.is_empty() {
            actors.push(f.actors.pop().unwrap());
            f.actors = actors;
        }
        self.doc.casts.clear();
        self.doc.field = Some(f);
        self.page = 3;
        self.select_input(0);
        self.fit_actors();
    }
    pub(super) fn select_input(&mut self, n: usize) {
        if let Some(i) = self.doc.field.as_ref().and_then(|f| f.inputs.get(n)) {
            self.focus = n;
            self.arena.owner = i.actor;
            self.arena.aim = i.target;
            if let Some(j) = self.doc.slots.iter().position(|s| s.id == i.skill) {
                self.slot = j;
            }
            self.t = i.tick;
            self.playing = false;
        }
    }
    fn record(&mut self, interrupt: bool) {
        let Some(f) = &mut self.doc.field else { return };
        if f.inputs.len() >= LIMIT || self.t >= 960 {
            self.error = Some("可录入 64 条输入，时间范围 0–959 t".into());
            return;
        }
        self.focus = f.inputs.len();
        f.inputs.push(Input {
            tick: self.t,
            actor: self.arena.owner,
            target: if interrupt { None } else { self.arena.aim },
            skill: if interrupt {
                String::new()
            } else {
                self.doc.slots[self.slot].id.clone()
            },
        });
    }
    pub(super) fn field_keys(&mut self, ctx: &egui::Context) {
        for (i, k) in [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ]
        .into_iter()
        .enumerate()
        .take(self.doc.slots.len())
        {
            if ctx.input(|v| v.key_pressed(k)) {
                self.slot = i;
                self.record(false);
            }
        }
        if ctx.input(|v| v.key_pressed(Key::X)) {
            self.record(true);
        }
        if self.page == 3
            && let Some(f) = &mut self.doc.field
        {
            let owner = self.arena.owner;
            if ctx.input(|v| v.key_pressed(Key::K)) {
                self.arena.space.tool = Tool::Motion;
                add_key(&mut f.actors[owner], self.t);
            }
            if ctx.input(|v| v.key_pressed(Key::Delete)) {
                match self.arena.space.tool {
                    Tool::Motion => {
                        f.actors[owner].keys.retain(|k| k.tick != self.t);
                        return;
                    }
                    Tool::Map => {
                        let j = self.arena.space.tile;
                        if j < f.space.obstacles.len() {
                            f.space.obstacles.remove(j);
                        }
                        return;
                    }
                    _ => {}
                }
            }
        }
        if ctx.input(|v| v.key_pressed(Key::Delete))
            && let Some(f) = &mut self.doc.field
            && self.focus < f.inputs.len()
        {
            f.inputs.remove(self.focus);
        }
    }
    pub(super) fn characters(&mut self, ui: &mut Ui) {
        let f = self.doc.field.as_mut().unwrap();
        let c = &mut self.arena;
        ui.horizontal(|ui| {
            ui.strong("战场角色");
            ui.colored_label(DIM, format!("{} / 16", f.actors.len()));
            if ui
                .add_enabled(f.actors.len() < 16, Button::new("+ 角色"))
                .clicked()
            {
                c.owner = f.actors.len();
                f.actors.push(Actor::new(
                    &format!("角色 {}", c.owner + 1),
                    1,
                    [2., 0., -4.],
                ));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (j, a) in f.actors.iter().enumerate() {
                let label = if a.alive(self.t) {
                    format!("{}  {}", j + 1, a.name)
                } else {
                    format!("{} 离场", a.name)
                };
                let res = ui.selectable_label(c.owner == j, label);
                if res.clicked() {
                    c.owner = j;
                    if c.aim == Some(j) {
                        c.aim = None;
                    }
                }
                if res.secondary_clicked() && c.owner != j {
                    c.aim = Some(j);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("锁定");
            egui::ComboBox::from_id_salt("victim")
                .selected_text(c.aim.map_or("最近有效目标", |j| &f.actors[j].name))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut c.aim, None, "最近有效目标");
                    for (j, a) in f.actors.iter().enumerate() {
                        if j != c.owner {
                            ui.selectable_value(&mut c.aim, Some(j), &a.name);
                        }
                    }
                });
        });
        ui.separator();
        let a = &mut f.actors[c.owner];
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut a.name)
                    .desired_width(95.)
                    .char_limit(24),
            );
            ui.add(DragValue::new(&mut a.team).range(1..=8).prefix("队伍 "));
            ui.add(DragValue::new(&mut a.yaw).range(-180..=180).suffix("°"));
        });
        if !a.keys.is_empty() {
            ui.colored_label(
                MINT,
                format!("已启用 {} 个运动帧，请到走位页编辑。", a.keys.len()),
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut c.endpoint, false, "起点");
                ui.selectable_value(&mut c.endpoint, true, "终点");
                ui.add(
                    DragValue::new(&mut a.path.travel)
                        .range(1..=160)
                        .suffix(" t 到达"),
                );
                if ui.small_button("原地").clicked() {
                    a.path.to = a.path.from;
                    c.endpoint = false;
                }
            });
            let fixed = a.path.from == a.path.to;
            let xyz = if c.endpoint {
                &mut a.path.to
            } else {
                &mut a.path.from
            };
            ui.horizontal(|ui| {
                for (v, axis) in xyz.iter_mut().zip(["X ", "Y ", "Z "]) {
                    ui.add(
                        DragValue::new(v)
                            .speed(0.05)
                            .range(-30.0..=30.)
                            .prefix(axis)
                            .max_decimals(2),
                    );
                }
            });
            if fixed && !c.endpoint {
                a.path.to = a.path.from;
            }
        }
        ui.horizontal(|ui| {
            let mut out = a.exit.is_some();
            if ui.checkbox(&mut out, "离场并打断").changed() {
                a.exit = out.then_some(self.t.min(959));
            }
            if let Some(t) = &mut a.exit {
                ui.add(DragValue::new(t).range(0..=959).suffix(" t"));
            }
        });
        ui.collapsing("限定角色装备", |ui| {
            ui.small("未勾选时共享全部启用技能。");
            for slot in &self.doc.slots {
                let mut ok = a.gear.contains(&slot.id);
                if ui.checkbox(&mut ok, &slot.id).changed() {
                    if ok {
                        a.gear.push(slot.id.clone());
                    } else {
                        a.gear.retain(|k| k != &slot.id);
                    }
                }
            }
        });
        if ui
            .add_enabled(f.actors.len() > 2, Button::new("移除角色与相关输入"))
            .clicked()
        {
            let j = c.owner;
            f.actors.remove(j);
            for a in &mut f.actors {
                if let Face::Look(n) = a.face {
                    a.face = if n == j {
                        Face::Keys
                    } else {
                        Face::Look(n - usize::from(n > j))
                    };
                }
            }
            f.inputs.retain(|i| i.actor != j && i.target != Some(j));
            for i in &mut f.inputs {
                if i.actor > j {
                    i.actor -= 1;
                }
                if let Some(t) = &mut i.target
                    && *t > j
                {
                    *t -= 1;
                }
            }
            c.owner = 0;
            c.aim = None;
            return;
        }
        ui.separator();
        ui.strong("快捷施法");
        let mut fire = None;
        ui.horizontal_wrapped(|ui| {
            for (j, s) in self.doc.slots.iter().enumerate() {
                let name = self
                    .plan
                    .as_ref()
                    .and_then(|p| p.score.doc.skills.get(&s.id))
                    .map_or(s.id.as_str(), |s| s.label.as_str());
                let cd = self
                    .plan
                    .as_ref()
                    .and_then(|p| p.battle.as_ref())
                    .and_then(|b| {
                        b.receipts.iter().rev().find(|v| {
                            v.tick <= self.t
                                && v.result == Outcome::Cast
                                && f.inputs
                                    .get(v.index)
                                    .is_some_and(|i| i.actor == c.owner && i.skill == s.id)
                        })
                    })
                    .map_or(0, |v| v.ready.saturating_sub(self.t));
                let time = if cd == 0 {
                    String::new()
                } else {
                    format!("   冷却 {cd} t")
                };
                if ui.button(format!("{}   {name}{time}", j + 1)).clicked() {
                    fire = Some(j);
                }
            }
        });
        if ui.link("编辑施法条件与命中状态 ›").clicked() {
            self.page = 1;
        }
        ui.collapsing("共享状态   /   名称、层数、期限", |ui| {
            for (k, s) in f.states.iter_mut().enumerate() {
                ui.push_id(k, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut s.name)
                                .desired_width(74.)
                                .char_limit(14),
                        );
                        ui.add(DragValue::new(&mut s.cap).range(1..=9).suffix(" 层"));
                        ui.add(DragValue::new(&mut s.ttl).range(1..=480).suffix(" t"));
                    })
                });
            }
        });
        ui.separator();
        ui.strong("事件记录");
        if let Some(log) = self.plan.as_ref().and_then(|p| p.battle.as_ref()) {
            let mut entries = Vec::new();
            for v in &log.receipts {
                if let Some(i) = f.inputs.get(v.index) {
                    entries.push((
                        v.tick,
                        format!(
                            "{}   {}   {}",
                            f.actors[i.actor].name,
                            i.skill,
                            v.result.title()
                        ),
                        Some(v.index),
                    ));
                }
            }
            for v in &log.changes {
                if let Some(a) = f.actors.get(v.actor) {
                    entries.push((
                        v.tick,
                        format!(
                            "{}   {}{}   余 {} 层",
                            a.name,
                            v.reason,
                            f.states[v.state as usize - 1].name,
                            v.stacks
                        ),
                        v.input,
                    ));
                }
            }
            entries.sort_by_key(|e| e.0);
            for (t, label, index) in entries {
                let color = if t == self.t {
                    MINT
                } else if t < self.t {
                    PAPER
                } else {
                    DIM
                };
                if ui
                    .link(RichText::new(format!("{t:>3} t     {label}")).color(color))
                    .clicked()
                {
                    self.t = t;
                    self.playing = false;
                    if let Some(n) = index {
                        self.focus = n;
                        if let Some(i) = f.inputs.get(n) {
                            c.owner = i.actor;
                            c.aim = i.target;
                            if let Some(k) = self.doc.slots.iter().position(|s| s.id == i.skill) {
                                self.slot = k;
                            }
                        }
                    }
                }
            }
        }
        if let Some(j) = fire {
            self.slot = j;
            self.record(false);
        }
    }
    pub(super) fn actor_input(&mut self, ui: &mut Ui, r: Rect, res: &egui::Response, invert: bool) {
        if self.guide_input(ui, r, res) {
            return;
        }
        let cam = self.camera;
        let f = self.doc.field.as_mut().unwrap();
        let c = &mut self.arena;
        if self.page == 3 && c.space.tool == Tool::Map {
            let s = &mut c.space;
            let hit = |p: Pos2| {
                f.space
                    .obstacles
                    .iter()
                    .enumerate()
                    .filter_map(|(j, o)| {
                        let delta = p - cam.project(r, o.center().map(|v| v as f32)).0;
                        (delta.length() < 18.).then_some((j, delta))
                    })
                    .min_by(|a, b| a.1.length_sq().total_cmp(&b.1.length_sq()))
            };
            if res.clicked()
                && let Some((i, _)) = res.interact_pointer_pos().and_then(hit)
            {
                s.tile = i;
            }
            if res.drag_started_by(egui::PointerButton::Primary) {
                s.moving = ui.input(|i| i.pointer.press_origin()).and_then(hit);
            }
            if !ui.input(|i| i.pointer.any_down()) {
                s.moving = None;
            }
            if let Some((i, delta)) = s.moving
                && let Some(o) = f.space.obstacles.get_mut(i)
            {
                s.tile = i;
                let mut plane = cam;
                let p = o.center();
                plane.target[1] -= p[1] as f32;
                if let Some([x, z]) = res
                    .interact_pointer_pos()
                    .and_then(|q| desk::ground(plane, r, q - delta))
                {
                    o.translate([(x - p[0]).round() as i32, 0, (z - p[2]).round() as i32]);
                }
            } else {
                self.camera.navigate(res, invert);
            }
            return;
        }
        let motion = self.page == 3 && c.space.tool == Tool::Motion;
        let pick = |pt: Pos2| {
            f.actors
                .iter()
                .enumerate()
                .filter_map(|(j, a)| {
                    let v = a.sample(self.t).pos;
                    let delta = pt - cam.project(r, v.map(|x| x as f32)).0;
                    (delta.length() < 21.).then_some((j, delta))
                })
                .min_by(|a, b| a.1.length_sq().total_cmp(&b.1.length_sq()))
        };
        let hit = res.interact_pointer_pos().and_then(pick);
        if res.drag_started_by(egui::PointerButton::Primary) {
            let pos = ui.input(|i| i.pointer.press_origin());
            self.drag = pos.and_then(pick);
            if motion
                && !c.recording
                && let Some(pt) = pos
                && self.drag.is_none()
            {
                let owner = c.owner;
                if let Some((t, d)) = f.actors[owner]
                    .keys
                    .iter()
                    .filter_map(|k| {
                        let d = pt - cam.project(r, k.pos.map(|v| v as f32)).0;
                        (d.length() < 12.).then_some((k.tick, d))
                    })
                    .min_by(|a, b| a.1.length_sq().total_cmp(&b.1.length_sq()))
                {
                    self.drag = Some((owner, d));
                    self.t = t;
                }
            }
        }
        if let Some((j, delta)) = self.drag {
            let mut plane = cam;
            if let Some(a) = f.actors.get(j) {
                plane.target[1] -= a.sample(self.t).pos[1] as f32;
            }
            if let Some([x, z]) = res
                .interact_pointer_pos()
                .and_then(|p| desk::ground(plane, r, p - delta))
                && let Some(a) = f.actors.get_mut(j)
            {
                c.owner = j;
                if c.aim == Some(j) {
                    c.aim = None;
                }
                if !c.recording {
                    self.playing = false;
                }
                if motion || c.recording {
                    if !c.recording
                        || a.keys
                            .last()
                            .is_none_or(|k| k.tick == self.t || self.t.abs_diff(k.tick) >= 2)
                    {
                        add_key(a, self.t);
                        if let Some(k) = a.keys.iter_mut().find(|k| k.tick == self.t) {
                            k.pos[0] = snap(x).clamp(-30., 30.);
                            k.pos[2] = snap(z).clamp(-30., 30.);
                        } else {
                            self.error = Some("最多 96 帧，录制区间为 0–959 t".into());
                            self.playing = false;
                        }
                    }
                    return;
                }
                let v = a.sample(self.t).pos;
                for (k, value) in [(0, x), (2, z)] {
                    let d = snap(value) - v[k];
                    if c.endpoint && a.keys.is_empty() {
                        a.path.to[k] = snap(value).clamp(-30., 30.);
                    } else {
                        for key in &mut a.keys {
                            key.pos[k] = (key.pos[k] + d).clamp(-30., 30.)
                        }
                        a.path.from[k] = (a.path.from[k] + d).clamp(-30., 30.);
                        a.path.to[k] = (a.path.to[k] + d).clamp(-30., 30.);
                    }
                }
            }
        } else {
            self.camera.navigate(res, invert);
            if res.secondary_clicked() {
                c.aim = hit.map(|v| v.0).filter(|&j| j != c.owner);
            }
            if res.clicked()
                && let Some((j, _)) = hit
            {
                c.owner = j;
                if c.aim == Some(j) {
                    c.aim = None;
                }
            }
            if let Some(id) = res.dnd_release_payload::<String>() {
                if let Some((j, _)) = hit {
                    c.owner = j;
                    if c.aim == Some(j) {
                        c.aim = None;
                    }
                }
                self.equip(Slot::follow(&id));
                if self.doc.slots[self.slot].id == *id {
                    self.record(false);
                }
            }
        }
    }
    pub(super) fn paint_actors(&self, p: &egui::Painter, r: Rect) {
        let f = self.doc.field.as_ref().unwrap();
        let c = &self.arena;
        let proj = |v: [f64; 3]| self.camera.project(r, v.map(|x| x as f32)).0;
        self.overlay(p, r);
        self.guide_overlay(p, r);
        self.collision_overlay(p, r);
        let src = &f.actors[c.owner];
        if let Some(aim) = c.aim {
            let points = [src.sample(self.t).pos, f.actors[aim].sample(self.t).pos].map(proj);
            p.line_segment(points, (1.3, AMBER.gamma_multiply(0.6)));
        }
        for (j, a) in f.actors.iter().enumerate() {
            let v = a.sample(self.t).pos;
            let at = proj(v);
            let color = if !a.alive(self.t) {
                DIM
            } else if a.team == src.team {
                MINT
            } else {
                AMBER
            };
            if !a.keys.is_empty() {
                let mut prev = a.path.from;
                for k in &a.keys {
                    p.line_segment([proj(prev), proj(k.pos)], (1.4, color.gamma_multiply(0.58)));
                    if j == c.owner {
                        p.circle_stroke(proj(k.pos), 5., (1.4, color));
                    }
                    prev = k.pos;
                }
            } else if a.path.from != a.path.to {
                p.line_segment(
                    [a.path.from, a.path.to].map(proj),
                    (1.5, color.gamma_multiply(0.6)),
                );
                p.circle_stroke(proj(a.path.to), 5., (1.5, color));
            }
            let yaw = f.pose(j, self.t).yaw.to_radians();
            let tip = proj([v[0] - 0.65 * yaw.sin(), v[1], v[2] + 0.65 * yaw.cos()]);
            p.arrow(at, tip - at, (2., color));
            p.circle_filled(at, 11., BG);
            p.circle_stroke(at, 11., (1.5, color));
            if j == c.owner || Some(j) == c.aim {
                p.circle_stroke(at, 15., (1.5, if j == c.owner { PAPER } else { AMBER }));
            }
            p.text(
                at,
                Align2::CENTER_CENTER,
                j + 1,
                FontId::proportional(13.),
                color,
            );
            let mut label = a.name.clone();
            if let Some(b) = self.plan.as_ref().and_then(|p| p.battle.as_ref()) {
                for (k, s) in f.states.iter().enumerate() {
                    let count = b.stacks(j, k as u8 + 1, self.t);
                    if count > 0 {
                        label += &format!("   {} ×{count}", s.name);
                    }
                }
            }
            if f.actors.len() > 5 && j != c.owner && Some(j) != c.aim && label == a.name {
                continue;
            }
            let font = FontId::proportional(13.);
            let text = p.layout_no_wrap(label, font, color);
            let rect = Rect::from_center_size(at + vec2(0., 27.), text.size());
            p.rect_filled(rect.expand(3.), 3., BG.gamma_multiply(0.94));
            p.galley(rect.min, text, color);
        }
    }

    pub(super) fn combat_timeline(&mut self, ui: &mut Ui, root: &Path) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.playing { "暂停" } else { "播放" })
                .clicked()
            {
                self.playing = !self.playing;
                if self.playing
                    && self
                        .plan
                        .as_ref()
                        .is_some_and(|p| self.t + 1 >= p.score.duration)
                {
                    self.t = 0;
                }
                self.clock = Instant::now();
                self.arena.recording = false;
            }
            if ui.button("回到起点").clicked() {
                self.t = 0;
                self.playing = false;
                self.arena.recording = false;
            }
            ui.checkbox(&mut self.cycle, "循环");
            if ui
                .selectable_label(
                    self.arena.recording,
                    if self.arena.recording {
                        "停止录制"
                    } else {
                        "实时录制"
                    },
                )
                .clicked()
            {
                self.arena.recording = !self.arena.recording;
                self.playing = self.arena.recording;
                self.clock = Instant::now();
            }
            if ui
                .button("保存录像")
                .on_hover_text("冻结技能和输入，拖回首页可校验重演")
                .clicked()
            {
                let save = (|| -> Result<PathBuf> {
                    let bytes = self
                        .plan
                        .as_ref()
                        .context("请先处理工程错误")?
                        .recording()?;
                    Trial::replay(&bytes)?;
                    let file = arena::folder(root, &self.doc.id)?
                        .join(format!("{}.replay.json", self.doc.id));
                    recovery::install_new(&file, &bytes)?;
                    Ok(file)
                })();
                match save {
                    Ok(p) => self.note = format!("已保存   {}", p.display()),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            ui.separator();
            let slot = &self.doc.slots[self.slot];
            let name = self
                .plan
                .as_ref()
                .and_then(|p| p.score.doc.skills.get(&slot.id))
                .map_or(slot.id.as_str(), |s| s.label.as_str());
            if accent(
                ui,
                &format!("施放   {}", name.chars().take(14).collect::<String>()),
            ) {
                self.record(false);
            }
            if ui.button("打断 X").clicked() {
                self.record(true);
            }
            if ui.button("清空输入").clicked() {
                self.doc.field.as_mut().unwrap().inputs.clear();
                self.t = 0;
            }
            ui.small(format!(
                "{} / {LIMIT}",
                self.doc.field.as_ref().unwrap().inputs.len()
            ));
        });
        let duration = self
            .plan
            .as_ref()
            .map_or(60, |p| p.score.duration)
            .max(self.t + 1);
        let log = self.plan.as_ref().and_then(|p| p.battle.as_ref());
        let f = self.doc.field.as_mut().unwrap();
        let mut remove = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(egui::Slider::new(&mut self.t, 0..=duration - 1).suffix(" t"))
                .changed()
            {
                self.playing = false;
                self.arena.recording = false;
            }
            if let Some(i) = f.inputs.get_mut(self.focus) {
                ui.label(format!(
                    "#{}   {}   {}",
                    self.focus + 1,
                    f.actors[i.actor].name,
                    i.skill
                ));
                if ui
                    .add(DragValue::new(&mut i.tick).range(0..=959).suffix(" t"))
                    .changed()
                {
                    self.playing = false;
                }
                if let Some(v) = log.and_then(|b| b.receipts.iter().find(|r| r.index == self.focus))
                {
                    let target = v
                        .target
                        .and_then(|j| f.actors.get(j))
                        .map_or("", |a| a.name.as_str());
                    let note = if v.result == Outcome::Cooldown {
                        format!("可用 {} t", v.ready)
                    } else {
                        target.to_owned()
                    };
                    ui.colored_label(
                        if matches!(v.result, Outcome::Cast | Outcome::Cut) {
                            MINT
                        } else {
                            AMBER
                        },
                        format!("{}   {note}", v.result.title()),
                    );
                }
                if !i.skill.is_empty()
                    && (i.actor != self.arena.owner
                        || i.target != self.arena.aim
                        || i.skill != self.doc.slots[self.slot].id)
                    && ui
                        .small_button("应用当前选择")
                        .on_hover_text("替换这条输入的施法者、目标与技能")
                        .clicked()
                {
                    i.actor = self.arena.owner;
                    i.target = self.arena.aim;
                    i.skill = self.doc.slots[self.slot].id.clone();
                }
                remove = ui.small_button("删除").clicked();
            } else {
                ui.label("选择角色，按数字键录入完整技能。");
            }
        });
        if remove {
            f.inputs.remove(self.focus);
            return;
        }
        let mut select = None;
        let mut seek = None;
        let mut moved = None;
        if ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
            let wheel = ui.input(|i| {
                if i.modifiers.command {
                    i.raw_scroll_delta.y
                } else {
                    0.
                }
            });
            if wheel != 0. {
                self.arena.zoom =
                    (self.arena.zoom as i32 + wheel.signum() as i32).clamp(0, 4) as u32;
            }
        }
        let motion = self.page == 3 && self.arena.space.tool == Tool::Motion;
        let total = self
            .arena
            .space
            .time
            .map_or_else(
                || self.arena.drag_time.map_or(duration, |(_, n)| n),
                |(_, _, n)| n,
            )
            .max(1);
        let width = (ui.available_width() - 22.).max(440.) * (1 << self.arena.zoom) as f32;
        ScrollArea::both().id_salt("field-timeline").show(ui, |ui| {
            let row = if motion { 46. } else { 26. };
            let (rect, res) = ui.allocate_exact_size(
                vec2(width, row * (f.actors.len() + 1) as f32),
                Sense::click_and_drag(),
            );
            let paint = ui.painter();
            let left = rect.left() + 128.;
            let x = |t: u32| left + (rect.right() - left - 14.) * (t as f32 / total as f32);
            let y = |j: usize| rect.top() + 39. + row * j as f32;
            let line = |x: f32, color: Color32| {
                paint.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], (1., color));
            };
            let font = FontId::proportional(13.);
            paint.text(
                rect.min + vec2(5., 5.),
                Align2::LEFT_TOP,
                "角色   /   时间",
                font.clone(),
                DIM,
            );
            for (j, a) in f.actors.iter().enumerate() {
                let bar = Rect::from_min_max(
                    pos2(rect.left(), y(j) - 12.),
                    pos2(rect.right(), y(j) + 12.),
                );
                paint.rect_filled(
                    bar,
                    3.,
                    if self.arena.owner == j {
                        Color32::from_rgb(26, 53, 68)
                    } else {
                        DEEP
                    },
                );
                paint.text(
                    pos2(rect.left() + 6., y(j)),
                    Align2::LEFT_CENTER,
                    format!("{}   {}", j + 1, a.name.chars().take(8).collect::<String>()),
                    font.clone(),
                    if j == self.arena.owner { MINT } else { PAPER },
                );
                if let Some(t) = a.exit {
                    paint.text(
                        pos2(x(t), y(j)),
                        Align2::LEFT_CENTER,
                        "离场",
                        font.clone(),
                        AMBER,
                    );
                }
            }
            let step = [1, 2, 5, 10, 20, 40, 80, 160, 320]
                .into_iter()
                .find(|k| x(*k) - left > 55.)
                .unwrap_or(320);
            for t in (0..total).step_by(step as usize) {
                line(x(t), Color32::from_rgb(39, 64, 80));
                paint.text(
                    pos2(x(t), rect.top() + 4.),
                    Align2::LEFT_TOP,
                    format!("{t} t"),
                    font.clone(),
                    DIM,
                );
            }
            if let Some(b) = log {
                for v in &b.changes {
                    if v.actor >= f.actors.len() {
                        continue;
                    }
                    let cy = y(v.actor) + 8.;
                    if v.stacks > 0 {
                        let end = b
                            .changes
                            .iter()
                            .find(|q| q.actor == v.actor && q.state == v.state && q.tick > v.tick)
                            .map_or(v.until, |q| q.tick.min(v.until));
                        paint.line_segment([pos2(x(v.tick), cy), pos2(x(end), cy)], (3., AMBER));
                    }
                    paint.circle_filled(
                        pos2(x(v.tick), cy),
                        3.,
                        if v.stacks > 0 { AMBER } else { PAPER },
                    );
                }
            }
            for (j, i) in f.inputs.iter().enumerate() {
                let cy = y(i.actor) - 2.;
                if let Some(l) = log
                    .and_then(|b| b.accepted.iter().position(|&n| n == j))
                    .and_then(|k| self.plan.as_ref()?.score.lanes.get(k))
                {
                    let bar = Rect::from_min_max(
                        pos2(x(i.tick), cy - 8.),
                        pos2(x(l.end.max(i.tick)), cy + 7.),
                    );
                    paint.rect_filled(
                        bar,
                        3.,
                        if self.focus == j {
                            Color32::from_rgb(30, 113, 108)
                        } else {
                            Color32::from_rgb(38, 72, 99)
                        },
                    );
                    for c in self.arena.guide.checks.iter().filter(|c| {
                        self.plan
                            .as_ref()
                            .and_then(|p| p.battle.as_ref())
                            .and_then(|b| b.accepted.get(c.lane))
                            == Some(&j)
                    }) {
                        let stroke = if c.status == "同步" {
                            AMBER
                        } else {
                            Color32::LIGHT_RED
                        };
                        let from = x(c.start);
                        let to = x(c.end);
                        paint.line_segment([pos2(from, cy + 6.), pos2(to, cy + 6.)], (2.8, stroke));
                        if let Some(t) = c.lock {
                            paint.circle_filled(pos2(x(t), cy + 5.), 3.6, Color32::WHITE);
                        }
                        paint.circle_filled(pos2(to, cy + 5.), 3.6, stroke);
                    }
                    for ev in &l.run.events {
                        let pt = x(l.start + ev.tick);
                        paint.line_segment(
                            [pos2(pt, cy - 6.), pos2(pt, cy + 5.)],
                            (
                                1.4,
                                if ev.signal == mcfx::skill::Signal::Hit {
                                    AMBER
                                } else {
                                    MINT
                                },
                            ),
                        );
                    }
                }
            }
            let mut over = None;
            let pt = res.interact_pointer_pos().or_else(|| res.hover_pos());
            for (j, i) in f.inputs.iter().enumerate() {
                let cy = y(i.actor) - 2.;
                let at = pos2(x(i.tick), cy);
                let verdict = log
                    .and_then(|b| b.receipts.iter().find(|v| v.index == j))
                    .map(|v| v.result);
                let color = if verdict == Some(Outcome::Cast) {
                    MINT
                } else {
                    AMBER
                };
                paint.circle_filled(at, 8., color);
                paint.text(
                    at,
                    Align2::CENTER_CENTER,
                    j + 1,
                    FontId::proportional(11.),
                    BG,
                );
                if j == self.focus {
                    paint.circle_stroke(at, 10., (1.3, PAPER));
                }
                if pt.is_some_and(|p| p.distance(at) < 12.) {
                    over = Some(j);
                }
            }
            let mut knot = None;
            if motion {
                for (j, a) in f.actors.iter().enumerate() {
                    let cy = y(j) + 21.;
                    paint.text(
                        pos2(rect.left() + 20., cy),
                        Align2::LEFT_CENTER,
                        "走位",
                        font.clone(),
                        DIM,
                    );
                    paint.line_segment(
                        [pos2(left, cy), pos2(x(total), cy)],
                        (1., DIM.gamma_multiply(0.5)),
                    );
                    for (n, k) in a.keys.iter().enumerate() {
                        let pos = pos2(x(k.tick), cy);
                        let color = if k.tick == self.t && j == self.arena.owner {
                            AMBER
                        } else {
                            MINT
                        };
                        paint.add(egui::Shape::convex_polygon(
                            [vec2(-5., 0.), vec2(0., -5.), vec2(5., 0.), vec2(0., 5.)]
                                .map(|v| pos + v)
                                .to_vec(),
                            color,
                            egui::Stroke::NONE,
                        ));
                        if pt.is_some_and(|p| p.distance(pos) < 9.) {
                            knot = Some((j, n));
                        }
                    }
                }
            }
            line(x(self.t.min(total)), PAPER);
            if let Some(j) = over {
                let i = &f.inputs[j];
                let result = log
                    .and_then(|b| b.receipts.iter().find(|v| v.index == j))
                    .map_or("待计算", |v| v.result.title());
                res.clone().on_hover_text(format!(
                    "{} t   {}   {}   {result}   ·   拖移改时间，双击编辑",
                    i.tick, f.actors[i.actor].name, i.skill
                ));
            }
            if let Some(pos) = pt {
                let time = (((pos.x - left) / (x(total) - left)).clamp(0., 1.) * total as f32)
                    .round() as u32;
                if res.drag_started() {
                    let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                    if motion {
                        self.arena.space.time = f.actors.iter().enumerate().find_map(|(j, a)| {
                            a.keys
                                .iter()
                                .position(|k| origin.distance(pos2(x(k.tick), y(j) + 21.)) < 10.)
                                .map(|n| (j, n, total))
                        });
                    }
                    self.arena.drag_time = f
                        .inputs
                        .iter()
                        .enumerate()
                        .find(|(_, i)| origin.distance(pos2(x(i.tick), y(i.actor) - 2.)) < 13.)
                        .map(|(j, _)| (j, total));
                }
                if res.dragged()
                    && let Some((j, n, _)) = self.arena.space.time
                    && let Some(a) = f.actors.get_mut(j)
                    && n < a.keys.len()
                {
                    let lo = if n == 0 { 0 } else { a.keys[n - 1].tick + 1 };
                    let hi = a.keys.get(n + 1).map_or(959, |k| k.tick - 1);
                    a.keys[n].tick = time.clamp(lo, hi);
                    self.arena.owner = j;
                    seek = Some(a.keys[n].tick);
                } else if res.dragged()
                    && let Some((j, _)) = self.arena.drag_time
                {
                    moved = Some((j, time.min(959)));
                } else if res.clicked() || res.double_clicked() {
                    if let Some((j, n)) = knot {
                        self.arena.owner = j;
                        seek = Some(f.actors[j].keys[n].tick);
                    } else if let Some(j) = over {
                        select = Some(j);
                        self.edit = res.double_clicked() && !f.inputs[j].skill.is_empty();
                    } else {
                        if motion
                            && let Some(j) =
                                (0..f.actors.len()).find(|&j| (pos.y - y(j) - 21.).abs() < 10.)
                        {
                            self.arena.owner = j;
                            if res.double_clicked() && pos.x >= left {
                                add_key(&mut f.actors[j], time.min(duration - 1));
                            }
                        } else if let Some(j) =
                            (0..f.actors.len()).find(|&j| (pos.y - y(j)).abs() < 13.)
                        {
                            self.arena.owner = j;
                            if self.arena.aim == Some(j) {
                                self.arena.aim = None;
                            }
                        }
                        if pos.x >= left {
                            seek = Some(time.min(duration - 1));
                        }
                    }
                } else if res.dragged() {
                    seek = Some(time.min(duration - 1));
                }
            }
            if !ui.input(|i| i.pointer.any_down()) {
                self.arena.drag_time = None;
                self.arena.space.time = None;
            }
        });
        if let Some((j, t)) = moved
            && let Some(i) = f.inputs.get_mut(j)
        {
            i.tick = t;
            select = Some(j);
        }
        if let Some(t) = seek {
            self.t = t;
            self.playing = false;
        }
        if let Some(j) = select {
            self.select_input(j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_waits_for_confirmation_and_undo_restores_collision() -> Result<()> {
        let root = std::env::temp_dir();
        let d = Trial::evade(3, Policy::Fair);
        let mut e = Editor::new(d.clone(), None, &root)?;
        assert_eq!(e.arena.space.checks[0].reason, "撞墙");
        e.terrain_file(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/evade/lab.terrain.json"),
        )?;
        assert!(e.doc == d && e.page == 3 && e.arena.space.tool == Tool::Map);
        e.gesture = Some(d.clone());
        e.apply_terrain();
        e.refresh();
        e.commit();
        assert!(e.arena.space.checks.iter().all(|c| c.reason != "撞墙"));
        e.history(true);
        assert_eq!(e.doc, d);
        assert_eq!(e.arena.space.checks[0].reason, "撞墙");
        Ok(())
    }
    #[test]
    fn drag_before_hit_and_undo_and_recast() -> Result<()> {
        let root = std::env::temp_dir();
        let d = Trial::clash(2, Policy::Fair);
        let mut e = Editor::new(d.clone(), None, &root)?;
        e.select_input(2);
        assert_eq!(
            (e.arena.owner, e.arena.aim, e.slot, e.t),
            (2, Some(1), 1, 22)
        );
        e.gesture = Some(d.clone());
        e.doc.field.as_mut().unwrap().inputs[2].tick = 18;
        e.refresh();
        e.commit();
        assert_eq!(
            e.plan.as_ref().unwrap().battle.as_ref().unwrap().receipts[2].result,
            Outcome::State
        );
        e.history(true);
        assert_eq!(e.doc, d);
        e.t = 40;
        e.record(false);
        e.refresh();
        assert_eq!(e.doc.field.as_ref().unwrap().inputs.len(), 5);
        let bytes = e.plan.unwrap().recording()?;
        assert_eq!(Trial::replay(&bytes)?.field, e.doc.field);
        Ok(())
    }
    #[test]
    fn convert_preserves_source_and_undo() -> Result<()> {
        let doc = Trial::demo(0, Policy::Ordered);
        let mut e = Editor::new(doc.clone(), None, &std::env::temp_dir())?;
        e.gesture = Some(doc.clone());
        e.convert_field();
        e.refresh();
        e.commit();
        assert_eq!(e.doc.slots, doc.slots);
        assert_eq!(e.plan.as_ref().unwrap().score.lanes.len(), 1);
        e.history(true);
        assert_eq!(e.doc, doc);
        assert_eq!(e.page, 0);
        Ok(())
    }
}
