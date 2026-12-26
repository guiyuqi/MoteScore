//! Pigments modify the same logical particle, without creating more bodies.
use super::*;
use mcfx::{
    particle::Kind as Particle,
    project::Project,
    style::{Ink, Role},
};

fn tint(ui: &mut Ui, label: &str, v: &mut V) {
    let mut rgb = v.map(|v| v as f32);
    ui.label(label);
    if ui.color_edit_button_rgb(&mut rgb).changed() {
        *v = rgb.map(f64::from);
    }
}
fn make(kind: Particle) -> Ink {
    Ink::make(kind, [1.; 3], [0.28, 0.7, 1.])
}
pub(super) fn pigment(
    ui: &mut Ui,
    ink: &mut Option<Ink>,
    project: Option<&Project>,
    role: Role,
    message: &mut String,
) {
    let current = ink.as_ref().and_then(|v| Particle::find(&v.particle));
    let mut particle = current;
    let mut options = vec![(None, "原始彩尘")];
    options.extend(Particle::ALL.iter().map(|p| (Some(*p), p.name())));
    menu(ui, "原版粒子", &mut particle, &options);
    if particle != current {
        *ink = particle.map(make);
    }
    if let (Some(kind), Some(v)) = (particle, ink.as_mut()) {
        if !v.active {
            ui.checkbox(&mut v.active, "启用此样式");
        }
        if !kind.resources().is_empty() {
            let choices: Vec<_> = kind
                .resources()
                .iter()
                .map(|&s| (s.to_owned(), s.trim_start_matches("minecraft:")))
                .collect();
            menu(ui, "材质", &mut v.resource, &choices);
        }
        ui.horizontal_wrapped(|ui| {
            if kind.tint() {
                tint(ui, "混色", &mut v.color);
            }
            if kind == Particle::Transition {
                tint(ui, "末色", &mut v.end);
            }
        });
        if kind.dust() {
            field(ui, "颗粒倍率", &mut v.scale, 0.01, 4.);
        }
        if matches!(kind, Particle::Entity | Particle::Flash) {
            field(ui, "不透明度", &mut v.alpha, 0., 1.);
        }
        if !kind.tint() {
            ui.small("此原版粒子自带配色。着色参数不会改变它的颜色。");
        }
        ui.small(format!(
            "{} · 最长余辉估计 {} 刻",
            kind.group(),
            kind.max_age()
        ));
    }
    if let Some(project) = project.filter(|p| !p.styles.is_empty()) {
        ui.collapsing(format!("复制工程样式 · {}", role.title()), |ui| {
            ui.small("使用此槽的快照。工程样式变动时可重新复制。");
            ui.horizontal_wrapped(|ui| {
                for id in &project.styles {
                    if button(ui, id) {
                        match project.read_style(id) {
                            Ok(style) => {
                                let choice = &style.inks[role as usize - 1];
                                *ink = choice.active.then(|| choice.clone());
                            }
                            Err(e) => *message = format!("样式不可用  {e:#}"),
                        }
                    }
                }
            });
        });
    }
}
fn pair(ui: &mut Ui, e: &mut Emitter) {
    ui.horizontal_wrapped(|ui| {
        ui.label("预设");
        if button(ui, "银丝") {
            e.body_ink = Some(make(Particle::Transition));
            e.trail_ink = Some(Ink {
                color: [0.72, 0.88, 1.],
                scale: 0.74,
                ..make(Particle::Dust)
            });
            e.trail = e.trail.max(2);
        }
        if button(ui, "电花") {
            e.body_ink = Some(make(Particle::Spark));
            e.trail_ink = Some(make(Particle::Transition));
            e.trail = e.trail.max(1);
        }
        if button(ui, "清除样式") {
            e.body_ink = None;
            e.trail_ink = None;
        }
    });
}
impl Studio {
    pub(super) fn body_look(&mut self, ui: &mut Ui, sim: &mut Simulation) {
        let ed = &mut self.contact.physics;
        ed.choose_emitter(ui, sim);
        let Some(e) = sim.emitters.get_mut(ed.emitter) else {
            return;
        };
        pair(ui, e);
        ui.horizontal_wrapped(|ui| {
            tint(ui, "底色", &mut e.color);
            hit(
                ui.add(
                    DragValue::new(&mut e.scale)
                        .prefix("颗粒 ")
                        .range(0.01..=4.)
                        .speed(0.01),
                ),
                "底层颗粒",
            );
            control(ui, "拖尾", &mut e.trail, 0, 16);
        });
        ui.small("先算底色与生命周期变化，再乘以样式。拖尾点数计入每刻预算。");
        ui.separator();
        ui.horizontal(|ui| {
            hit(ui.selectable_value(&mut ed.art.tail, false, "本体"), "本体");
            hit(
                ui.selectable_value(&mut ed.art.tail, true, "拖尾"),
                "独立拖尾",
            );
        });
        let (ink, role) = if ed.art.tail {
            if e.trail == 0 {
                ui.colored_label(Color32::GOLD, "拖尾为 0，当前只编辑样式。");
                if button(ui, "开启拖尾") {
                    e.trail = 2;
                }
            }
            (&mut e.trail_ink, Role::After)
        } else {
            (&mut e.body_ink, Role::Main)
        };
        ui.push_id(role as u8, |ui| {
            pigment(
                ui,
                ink,
                self.workspace.project.as_ref(),
                role,
                &mut self.message,
            )
        });
        ui.separator();
        let kind = e.kind;
        let copy = (
            e.color,
            e.scale,
            e.trail,
            e.body_ink.clone(),
            e.trail_ink.clone(),
        );
        let count = sim.emitters.iter().filter(|v| v.kind == kind).count();
        if count > 1
            && button(
                ui,
                &format!("复制外观给其余 {} 个{}", count - 1, label(kind, &KINDS)),
            )
        {
            for v in sim.emitters.iter_mut().filter(|v| v.kind == kind) {
                (v.color, v.scale, v.trail, v.body_ink, v.trail_ink) = copy.clone();
            }
        }
        ui.small("改外观不会改变碰撞半径或运动。可在「图案」按事件添加装饰。");
    }
}
