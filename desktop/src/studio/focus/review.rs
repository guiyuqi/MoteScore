//! Dedicated F6 views. Project on the authored film gate, with letterboxing
//! outside it, rather than estimating the composition from the editor window.
use super::{
    lenses::{heatbar, worst},
    *,
};
use crate::studio::{
    material::Atlas,
    particles::{Filter, Simulation},
};
use anyhow::Result;
use mcfx::effect::{Effect, focus::Mark};

#[derive(Default, Clone, Copy, PartialEq)]
enum Mode {
    #[default]
    Material,
    Subject,
    History,
    Heat,
    Roles,
    Compare,
}
#[derive(Default)]
pub(in crate::studio) struct Review {
    pub open: bool,
    program: Option<Program>,
    index: usize,
    mode: Mode,
    raw: Option<(Effect, Simulation)>,
    marks: Option<(u32, Vec<Mark>)>,
}
pub(super) fn gate(r: Rect, v: &View) -> Rect {
    let h = r.height().min(r.width() / v.aspect as f32);
    Rect::from_center_size(r.center(), egui::vec2(h * v.aspect as f32, h))
}
pub(super) fn point(r: Rect, v: &View, p: [f64; 3]) -> Option<(egui::Pos2, f32)> {
    let ([x, y], k) = v.project(p)?;
    let pixel = r.center() + egui::vec2(x as f32 * r.width() * 0.5, -y as f32 * r.height() * 0.5);
    Some((pixel, k as f32 * r.height() * 0.5))
}
fn film(ui: &Ui, r: Rect, v: &View, s: &Simulation, atlas: &Atlas) {
    s.projected(ui, r, atlas, Filter::default(), |pos| {
        let (p, k) = point(r, v, pos.map(f64::from))?;
        Some((p, k, k))
    });
}
impl Review {
    pub fn new(app: &Studio) -> Self {
        let program = read(&app.doc);
        let index = program
            .as_ref()
            .map_or(0, |p| app.focus.view.min(p.views.len() - 1));
        Self {
            program,
            index,
            ..Default::default()
        }
    }
    pub fn available(&self) -> bool {
        self.program.is_some()
    }
    pub fn controls(&mut self, ui: &mut Ui, app: &mut Studio) {
        let Some(p) = &self.program else { return };
        ui.horizontal_wrapped(|ui| {
            hit(ui.toggle_value(&mut self.open, "构图检查"), "构图检查");
            if self.open {
                for (i, v) in p.views.iter().enumerate() {
                    hit(
                        ui.selectable_value(&mut self.index, i, &v.name),
                        &format!("机位 {i}"),
                    );
                }
                ui.separator();
                for (mode, title) in [
                    (Mode::Material, "材质"),
                    (Mode::Subject, "主体分离"),
                    (Mode::History, "余辉预测"),
                    (Mode::Heat, "遮挡热图"),
                    (Mode::Roles, "视觉角色"),
                    (Mode::Compare, "同帧对照"),
                ] {
                    hit(ui.selectable_value(&mut self.mode, mode, title), title);
                }
            } else {
                ui.small("切换固定机位，检查出画、余辉和焦点层次");
            }
        });
        if !self.open {
            return;
        }
        let Some(report) = app.effect.focus_report() else {
            return;
        };
        let row = &report.views[self.index];
        let mut seek = None;
        ui.horizontal_wrapped(|ui| {
            for (clip, label) in [(false, "最大遮挡"), (true, "最多出画")] {
                if let Some(t) = worst(row, clip)
                    && hit(ui.small_button(format!("{label} {t}t")), label)
                {
                    seek = Some(t as u32);
                }
            }
            if let Some(s) = row.get(app.tick as usize) {
                let before = &report.before[self.index][app.tick as usize];
                ui.label(format!(
                    "主体 {}  ·  出画 {}  ·  留白前 {:.2}%  ·  当前遮挡 {:.2}%  ·  余辉风险 {:.2}%",
                    s.subject,
                    s.clipped,
                    before.risk * 100.,
                    s.risk * 100.,
                    s.glow * 100.
                ));
                if !s.blocker.is_empty() {
                    ui.colored_label(Color32::GOLD, format!("主要遮挡源  {}", s.blocker));
                }
            } else {
                ui.small("尾段消散");
            }
            if app.perf.policy.active() {
                ui.small("构图分析在部署预算前计算");
            }
        });
        if let Some(t) = heatbar(ui, row, app.tick).or(seek) {
            app.jump(t);
        }
    }
    pub fn draw(
        &mut self,
        ui: &Ui,
        r: Rect,
        app: &Studio,
        sim: &mut Simulation,
        atlas: &Atlas,
    ) -> Result<()> {
        if r.width() < 2. || r.height() < 2. {
            return Ok(());
        }
        let Some(p) = &self.program else {
            return Ok(());
        };
        let v = &p.views[self.index];
        let timeline = &app.doc["timeline"];
        let duration = timeline["duration_ticks"].as_u64().unwrap() as u32;
        let looping = timeline["loop"].as_bool().unwrap();
        let tick = app.tick;
        let paint = ui.painter_at(r);
        let border = |gate: Rect| {
            paint.rect_filled(gate, 0., Color32::from_rgb(5, 10, 20));
            paint.rect_stroke(
                gate,
                0.,
                (1., Color32::from_rgb(49, 68, 91)),
                egui::StrokeKind::Inside,
            );
        };
        let caption = |at: egui::Pos2, text: String, color: Color32| {
            let galley = paint.layout(
                text,
                egui::FontId::proportional(14.),
                color,
                r.width().max(1.),
            );
            paint.rect_filled(
                Rect::from_min_size(at, galley.size()).expand(5.),
                3.,
                Color32::from_black_alpha(192),
            );
            paint.galley(at, galley, color);
        };
        paint.rect_filled(r, 0., Color32::from_rgb(1, 4, 9));
        if self.mode == Mode::Compare {
            if self.raw.is_none() {
                let mut doc = app.doc.clone();
                if p.smart {
                    doc["focus"]["smart"] = json!(false)
                } else {
                    doc.as_object_mut().unwrap().remove("focus");
                }
                let mut raw = Effect::parse(&serde_json::to_vec(&doc)?)?;
                raw.set_output(&app.perf.policy, app.perf.band())?;
                self.raw = Some((raw, Simulation::default()));
            }
            let (raw, raw_sim) = self.raw.as_mut().unwrap();
            let mut left = r;
            let mut right = r;
            if r.aspect_ratio() > v.aspect as f32 {
                left.max.x = r.center().x - 1.;
                right.min.x = r.center().x + 1.;
            } else {
                left.max.y = r.center().y - 1.;
                right.min.y = r.center().y + 1.;
            }
            for (area, e, s, title, color) in [
                (
                    left,
                    &*raw,
                    raw_sim,
                    if p.smart { "手动分层" } else { "原始" },
                    Color32::GOLD,
                ),
                (right, &app.effect, sim, "焦点方案", MINT),
            ] {
                let gate = gate(area, v);
                border(gate);
                s.seek(e, tick, duration, looping)?;
                film(ui, gate, v, s, atlas);
                let total = e
                    .load_profile()
                    .and_then(|v| v.get(tick as usize))
                    .map_or(0, |l| l.commands);
                caption(
                    area.min + egui::vec2(14., 14.),
                    format!(
                        "{title}  ·  当前 {total} 条  ·  存活估计 {} 颗{}",
                        s.count(),
                        if s.limited { "（已采样）" } else { "" }
                    ),
                    color,
                );
            }
            return Ok(());
        }
        let gate = gate(r, v);
        border(gate);
        if self.mode == Mode::Material || tick >= duration {
            sim.seek(&app.effect, tick, duration, looping)?;
            film(ui, gate, v, sim, atlas);
            if sim.limited {
                caption(
                    r.min + egui::vec2(15., 15.),
                    "达到预览上限".into(),
                    Color32::GOLD,
                );
            }
            return Ok(());
        }
        if self.marks.as_ref().is_none_or(|(t, _)| *t != tick) {
            self.marks = Some((tick, app.effect.focus_frame(tick)?));
        }
        let marks = &self.marks.as_ref().unwrap().1;
        let draw = ui.painter_at(gate);
        let mut count = 0;
        for m in marks {
            let subject = matches!(m.role, Some(Role::Subject | Role::Contour));
            let Some((pos, k)) = point(gate, v, m.position) else {
                continue;
            };
            let mut radius = (m.scale as f32 * k * 0.11).clamp(1.8, 120.);
            if !gate.expand(radius).contains(pos) {
                continue;
            }
            let base = Color32::from_rgb(
                (m.color[0] * 255.) as u8,
                (m.color[1] * 255.) as u8,
                (m.color[2] * 255.) as u8,
            );
            let color = match self.mode {
                Mode::Subject if subject && m.age == 0 => base,
                Mode::History if m.age > 0 => base.gamma_multiply(m.weight.sqrt() as f32),
                Mode::Heat if subject && m.age == 0 => MINT,
                Mode::Heat => {
                    let risk = m.risk[self.index].clamp(0., 1.).sqrt() as f32;
                    if risk > 0. {
                        radius += 3. * risk;
                        Color32::from_rgb(255, 88, 64).gamma_multiply(0.3 + 0.7 * risk)
                    } else {
                        DIM.gamma_multiply(0.16 * m.weight.sqrt() as f32)
                    }
                }
                Mode::Roles if m.age == 0 => m.role.map_or(Color32::DARK_GRAY, tint),
                _ => continue,
            };
            draw.circle_filled(pos, radius, color);
            count += 1;
            if count >= 16384 {
                break;
            }
        }
        let tip = match self.mode {
            Mode::Subject => "当刻主体及受保护轮廓",
            Mode::History => "仅过去发射的颗粒，亮度表示预测存留权重",
            Mode::Heat => "青色为主体，红色为可能遮挡主体的颗粒",
            Mode::Roles => {
                let mut x = r.left() + 12.;
                for (role, label) in ROLES {
                    caption(egui::pos2(x, r.top() + 14.), label.to_string(), tint(role));
                    x += 82.;
                }
                "当刻角色，灰色为未指定"
            }
            _ => "",
        };
        let limit = if count >= 16384 {
            "  ·  已达预览上限"
        } else {
            ""
        };
        caption(
            r.left_bottom() + egui::vec2(16., -30.),
            format!("{tip}  ·  {count} 点{limit}"),
            DIM,
        );
        Ok(())
    }
}

#[cfg(test)]
impl Studio {
    pub(in crate::studio) fn focus_preview(&mut self, ctx: &egui::Context, mode: &str) {
        self.choose_tab(Tab::View);
        self.toggle_focus();
        self.focus.tab = match mode {
            "roles" => 0,
            "space" => 1,
            _ => 2,
        };
        if matches!(mode, "roles" | "space" | "lenses") {
            return;
        }
        self.start_render(ctx);
        self.running = false;
        let r = &mut self.render.as_mut().unwrap().review;
        r.open = r.available();
        if self.doc["id"] == "mingzhu" {
            r.index = 1;
        }
        r.mode = match mode {
            "heat" => Mode::Heat,
            "compare" => Mode::Compare,
            "history" => Mode::History,
            "subject" => Mode::Subject,
            "colors" => Mode::Roles,
            _ => Mode::Material,
        }
    }
}
