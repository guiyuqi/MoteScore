//! The inspector and overlay both read the immutable playback, even when
//! the particle renderer has discarded every optional point.
use super::*;
use mcfx::flight::{
    V,
    ccd::{Hurt, Q, Sweep, at},
};

fn contact(s: &Sweep) -> bool {
    s.wall.is_some() || s.pairs.iter().any(|v| v.entry.is_some() || v.blink)
}
impl Editor {
    pub(super) fn collision(&mut self, ui: &mut Ui) {
        let field = self.doc.field.as_mut().unwrap();
        ui.horizontal_wrapped(|ui| {
            ui.strong("受击体积");
            egui::ComboBox::from_id_salt("hurt-actor")
                .selected_text(&field.actors[self.arena.owner].name)
                .show_ui(ui, |ui| {
                    for (i, a) in field.actors.iter().enumerate() {
                        ui.selectable_value(&mut self.arena.owner, i, &a.name);
                    }
                });
        });
        let actor = &mut field.actors[self.arena.owner];
        ui.horizontal_wrapped(|ui| {
            for (active, label, kind) in [
                (matches!(actor.hurt, Hurt::Point), "点", Hurt::Point),
                (
                    matches!(actor.hurt, Hurt::Sphere { .. }),
                    "球",
                    Hurt::Sphere { radius: 0.3 },
                ),
                (
                    matches!(actor.hurt, Hurt::Box { .. }),
                    "盒",
                    Hurt::Box {
                        width: 0.6,
                        height: 1.8,
                    },
                ),
            ] {
                if ui.selectable_label(active, label).clicked() && !active {
                    actor.hurt = kind;
                }
            }
            let size = |ui: &mut Ui, v: &mut f64, label: &str, min, max| {
                ui.add(
                    DragValue::new(v)
                        .speed(0.01)
                        .range(min..=max)
                        .max_decimals(2)
                        .prefix(label),
                );
            };
            match &mut actor.hurt {
                Hurt::Point => {
                    ui.small("脚底上方 1 格");
                }
                Hurt::Sphere { radius } => size(ui, radius, "半径 ", 0.05, 2.),
                Hurt::Box { width, height } => {
                    size(ui, width, "宽 ", 0.1, 4.);
                    size(ui, height, "高 ", 0.1, 4.);
                }
            }
        });
        ui.small("球心高 1 格，盒从脚底向上。走位中用「保持」断开瞬移。");
        ui.separator();
        let Some(run) = &self.run else { return };
        let b = &self.arena.physics;
        let rows = &run.playback.rows;
        let t = self.t as usize;
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong("碰撞记录");
            for (label, point) in [
                (
                    "上一次",
                    rows.iter()
                        .take(t)
                        .rposition(|r| r.sweeps.iter().any(contact)),
                ),
                (
                    "下一次",
                    rows.iter()
                        .enumerate()
                        .skip(t + 1)
                        .find(|(_, r)| r.sweeps.iter().any(contact))
                        .map(|(i, _)| i),
                ),
            ] {
                if ui
                    .add_enabled(point.is_some(), Button::new(label))
                    .clicked()
                {
                    jump = point;
                }
            }
        });
        let Some(row) = rows.get(t) else { return };
        if row.sweeps.is_empty() {
            ui.colored_label(DIM, "这一刻没有飞行物，点击上下次或下方曲线定位。");
        } else {
            if self.arena.collision_tick != Some(self.t) {
                self.arena.collision_tick = Some(self.t);
                if let Some(i) = row.sweeps.iter().position(contact) {
                    self.arena.contact = i;
                }
            }
            self.arena.contact = self.arena.contact.min(row.sweeps.len() - 1);
            if row.sweeps.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    ui.label("箭");
                    for i in 0..row.sweeps.len() {
                        ui.selectable_value(&mut self.arena.contact, i, format!("{}", i + 1));
                    }
                });
            }
            let s = &row.sweeps[self.arena.contact];
            ui.label(format!(
                "{} t   ·   {}   ·   半径 {:.2}",
                t,
                s.detection.title(),
                s.radius
            ));
            if let Some(q) = s.wall.filter(|q| *q == s.stop) {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    format!("方块阻挡   + {:.3} t", q as f64 / Q as f64),
                );
            }
            for v in &s.pairs {
                let name = v
                    .actor
                    .and_then(|j| field.actors.get(j))
                    .map_or("靶标", |a| a.name.as_str());
                let why = match v.result {
                    "hit" => "命中",
                    "blocked" => "遭遮挡",
                    "limit" => "穿透已满",
                    "cooldown" => "冷却中",
                    _ if v.blink => "瞬移断开",
                    _ => "未相交",
                };
                let time = v
                    .entry
                    .map(|q| format!("   + {:.3} t", q as f64 / Q as f64))
                    .unwrap_or_default();
                ui.colored_label(
                    if v.result == "hit" { MINT } else { DIM },
                    format!(
                        "{}  {name}    {why}{time}",
                        v.actor.map_or(v.target, |j| j + 1)
                    ),
                );
            }
            let at = at(s.from, s.to, s.stop);
            ui.small(format!(
                "落点   {:.3}    {:.3}    {:.3}",
                at[0], at[1], at[2]
            ));
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong("物理预算");
            let mut limit = field.space.allowance();
            if ui
                .add(
                    DragValue::new(&mut limit)
                        .speed(4.)
                        .range(1..=65536)
                        .suffix(" / t"),
                )
                .changed()
            {
                field.space.physics_budget = limit;
            }
            if ui.small_button("重置").clicked() {
                field.space.physics_budget = 0;
            }
        });
        if let Some(load) = b.ticks.get(t) {
            ui.label(format!(
                "{} 支箭    {} 步    {} 方块检查    {} 目标对",
                load.arrows, load.steps, load.blocks, load.pairs
            ));
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    if load.work > b.limit { AMBER } else { MINT },
                    format!("本刻 {}", load.work),
                );
                if ui
                    .link(format!("峰值 {} · {} t", b.peak, b.peak_tick))
                    .clicked()
                {
                    jump = Some(b.peak_tick as usize);
                }
            });
        }
        let (r, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), 51.), Sense::click_and_drag());
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 4., DEEP);
        let w = r.width() / b.ticks.len().max(1) as f32;
        let y = |n: u32| r.bottom() - n as f32 / b.peak.max(1) as f32 * (r.height() - 4.);
        for (i, m) in b.ticks.iter().enumerate() {
            if m.work == 0 {
                continue;
            }
            let x = r.left() + w * i as f32;
            painter.rect_filled(
                Rect::from_min_max(pos2(x, y(m.work)), pos2(x + w.max(1.), r.bottom())),
                0.,
                if m.work > b.limit {
                    AMBER
                } else {
                    MINT.gamma_multiply(0.67)
                },
            );
        }
        if b.limit <= b.peak {
            painter.hline(r.x_range(), y(b.limit), (1., AMBER));
        }
        painter.vline(r.left() + w * (t as f32 + 0.5), r.y_range(), (1.5, PAPER));
        if (res.dragged() || res.clicked())
            && let Some(pos) = res.interact_pointer_pos()
        {
            jump = Some((((pos.x - r.left()) / w) as usize).min(rows.len() - 1));
        }
        ui.small("估算权重 = 步数 + 方块检查 + 16 × 目标对。超额只提示，保留每次判定。");
        if let Some(i) = jump {
            self.t = i as u32;
            self.playing = false;
        }
    }

    pub(super) fn collision_overlay(&self, p: &egui::Painter, r: Rect) {
        if self.page != 3 || self.arena.space.tool != Tool::Collision {
            return;
        }
        let Some(row) = self
            .run
            .as_ref()
            .and_then(|v| v.playback.rows.get(self.t as usize))
        else {
            return;
        };
        let project = |v: V| self.camera.project(r, v.map(|x| x as f32)).0;
        let sphere = |center: V, radius: f64, color: Color32| {
            for k in 0..3 {
                let point = |j: usize| {
                    let theta = std::f64::consts::TAU * j as f64 / 32.;
                    let mut v = center;
                    v[k] += radius * theta.sin();
                    v[(k + 1) % 3] += radius * theta.cos();
                    project(v)
                };
                for j in 0..32 {
                    p.line_segment([point(j), point(j + 1)], (1., color));
                }
            }
        };
        let Some(f) = &self.doc.field else { return };
        for a in f.actors.iter().filter(|a| a.alive(self.t)) {
            let [x, y, z] = a.sample(self.t).pos;
            match a.hurt {
                Hurt::Point => {
                    p.circle_filled(project([x, y + 1., z]), 2.8, AMBER);
                }
                Hurt::Sphere { radius } => sphere([x, y + 1., z], radius, AMBER),
                Hurt::Box { width, height } => {
                    let corner = |i: usize| {
                        project([
                            x + if i & 1 == 0 { -width / 2. } else { width / 2. },
                            y + if i & 2 == 0 { 0. } else { height },
                            z + if i & 4 == 0 { -width / 2. } else { width / 2. },
                        ])
                    };
                    for i in 0..8 {
                        for mask in [1, 2, 4] {
                            if i & mask == 0 {
                                p.line_segment([corner(i), corner(i | mask)], (1., AMBER));
                            }
                        }
                    }
                }
            }
        }
        for (i, s) in row.sweeps.iter().enumerate() {
            let end = at(s.from, s.to, s.stop);
            let active = i == self.arena.contact;
            p.line_segment([project(s.from), project(s.to)], (1., DIM));
            p.line_segment(
                [project(s.from), project(end)],
                (if active { 3. } else { 1. }, MINT),
            );
            if !active {
                continue;
            }
            sphere(end, s.radius, MINT.gamma_multiply(0.75));
            for v in &s.pairs {
                if !v.blink {
                    p.line_segment([project(v.prior), project(v.now)], (1.5, AMBER));
                }
                if v.result == "hit"
                    && let Some(q) = v.entry
                {
                    let a = project(at(s.from, s.to, q));
                    let b = project(at(v.prior, v.now, q));
                    p.line_segment([a, b], (1.5, PAPER));
                    p.circle_filled(a, 4., PAPER);
                    p.circle_stroke(b, 5., (1.5, AMBER));
                }
            }
            if s.wall == Some(s.stop) {
                p.circle_filled(project(end), 5., Color32::LIGHT_RED);
            }
        }
    }
}
