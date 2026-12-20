use super::{DIM, MINT};
use eframe::egui::{self, ComboBox, DragValue, Ui};
use mcfx::{
    effect::trajectory::{Form, Settings},
    style::Role,
};
use serde_json::{Value, json};
pub(super) fn layer(f: Form, duration: u32) -> Value {
    let mut s = Settings::preset(f);
    s.sweep = s.sweep.min(duration);
    mcfx::skill::shade::layer(&s, duration)
}
pub(super) fn role(ui: &mut Ui, r: &mut Value) {
    let old = serde_json::from_value::<Role>(r["role"].clone()).unwrap_or_default();
    let mut role = old;
    ui.horizontal(|ui| {
        ui.label("样式槽");
        ComboBox::from_id_salt("role")
            .width(88.)
            .selected_text(role.title())
            .show_ui(ui, |ui| {
                for k in std::iter::once(Role::Auto).chain(Role::ALL) {
                    ui.selectable_value(&mut role, k, k.title());
                }
            });
        ui.label(egui::RichText::new("技能共用").color(DIM));
    });
    if role != old {
        r["role"] = json!(role);
    }
}
pub(crate) fn tint(ui: &mut Ui, c: &mut [f64; 3]) {
    let mut v = c.map(|x| x as f32);
    if ui.color_edit_button_rgb(&mut v).changed() {
        *c = v.map(f64::from);
    }
}
fn value(ui: &mut Ui, title: &str, x: &mut f64, min: f64, max: f64, step: f64) {
    ui.add(
        DragValue::new(x)
            .prefix(title)
            .range(min..=max)
            .speed(step)
            .max_decimals(3),
    );
}
pub(super) fn inspector(
    ui: &mut Ui,
    r: &mut Value,
    tick: u32,
    point: &mut usize,
    view: &mut u8,
    limit: Option<u32>,
) -> bool {
    let schedule = &r["schedule"];
    let steps = match (
        schedule["start_tick"].as_u64(),
        schedule["end_tick"].as_u64(),
        schedule["interval_ticks"].as_u64(),
    ) {
        (Some(a), Some(b), Some(k)) if k > 0 => b.saturating_sub(a).div_ceil(k),
        _ => 1,
    };
    let emission = r["emission"]["enabled"] == true;
    let settings = &mut r["source"]["settings"];
    let Ok(mut s) = serde_json::from_value::<Settings>(settings.clone()) else {
        return false;
    };
    let before = s.clone();
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("form")
            .width(78.)
            .selected_text(s.form.title())
            .show_ui(ui, |ui| {
                for f in Form::ALL {
                    ui.selectable_value(&mut s.form, f, f.title());
                }
            });
        for (i, title) in ["中线", "轮廓", "粒子"].iter().enumerate() {
            ui.selectable_value(view, i as u8, *title);
        }
    });
    ui.checkbox(&mut s.adaptive, "自适应曲率采样")
        .on_hover_text("直段少放点，保留折弯、两侧边缘和颜色变化。点距决定源点密度。");
    if s.adaptive {
        value(ui, "误差 / 格", &mut s.tolerance, 0.0001, 0.5, 0.001);
        value(ui, "点距倍数", &mut s.gap_factor, 1., 4., 0.1);
    }
    if s.form != before.form {
        *point = 0;
    }
    if let Some(n) = limit
        && n > 0
    {
        ui.colored_label(
            egui::Color32::GOLD,
            format!("触发采样限制 {n} 次 · 试着增大点距"),
        );
    }
    if emission {
        ui.colored_label(
            DIM,
            "通用发射器从初始中线取点。勾选「保留原图案」同时绘制笔触和余辉。",
        );
    }
    ui.horizontal_wrapped(|ui| {
        if s.form == Form::Arc {
            value(ui, "半径 ", &mut s.radius, 0.01, 256., 0.02);
            value(ui, "圆心角 ° ", &mut s.angle, 1., 720., 0.5);
            value(ui, "起角 ° ", &mut s.start, -1080., 1080., 0.5);
            value(ui, "弓高 ", &mut s.bulge, -256., 256., 0.01);
        } else if !s.form.controls() {
            value(ui, "长度 ", &mut s.length, 0.01, 512., 0.02);
            if s.form != Form::Beam {
                value(ui, "振幅 ", &mut s.radius, 0.01, 256., 0.01);
                value(ui, "圈数 ", &mut s.turns, 0.01, 16., 0.05);
            }
        }
        if !s.form.controls() {
            value(ui, "高差 ", &mut s.rise, -512., 512., 0.02);
        }
        value(ui, "倾角 ° ", &mut s.tilt, -360., 360., 0.5);
    });
    if s.form.controls() {
        let i = (*point).min(s.points.len() - 1);
        ui.label(egui::RichText::new("双击中线插点 · 有造型帧时拖动会写帧").color(DIM));
        let mut p = s.controls_at(tick);
        let old = p[i];
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("点 {}", i + 1));
            for (j, a) in ["X ", "Y ", "Z "].iter().enumerate() {
                value(ui, a, &mut p[i][j], -1e6, 1e6, 0.01);
            }
        });
        if old != p[i] {
            if s.keys.is_empty() {
                s.points = p;
            } else {
                s.pose(tick, p);
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(s.points.len() < 32, egui::Button::new("插点"))
                .clicked()
            {
                s.insert(i);
                *point = i + 1;
            }
            if ui
                .add_enabled(s.points.len() > 2, egui::Button::new("删点"))
                .clicked()
            {
                s.points.remove(i);
                for k in &mut s.keys {
                    k.points.remove(i);
                }
                *point = i.min(s.points.len() - 1);
            }
            if ui.button("写造型帧").clicked() {
                s.pose(tick, s.controls_at(tick));
            }
            if s.keys.iter().any(|k| k.tick == tick) && ui.button("删帧").clicked() {
                s.keys.retain(|k| k.tick != tick);
            }
        });
        if !s.keys.is_empty() {
            ui.colored_label(
                MINT,
                format!(
                    "造型帧  {}",
                    s.keys
                        .iter()
                        .map(|k| k.tick.to_string())
                        .collect::<Vec<_>>()
                        .join(" · ")
                ),
            );
        }
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut s.reverse, "反向");
        ui.checkbox(&mut s.follow, "追踪首点")
            .on_hover_text("跟随首点的实际位移连续补点。为图层设置位置动画或为作品设置运动路径。");
        if !s.follow {
            ui.add(
                DragValue::new(&mut s.sweep)
                    .prefix("扫过 ")
                    .suffix(" 次")
                    .range(0..=4096),
            )
            .on_hover_text("0 为每次完整绘制，其他值为扫完所需的发射次数");
        }
        ui.add(
            DragValue::new(&mut s.tail)
                .prefix("余辉 ")
                .suffix(" 刻")
                .range(0..=32),
        );
        value(ui, "点距 ", &mut s.spacing, 0.01, 8., 0.005);
        ui.add(DragValue::new(&mut s.rows).prefix("横排 ").range(1..=9));
        ui.add(
            DragValue::new(&mut s.cap)
                .prefix("点 / 刻 ≤ ")
                .range(1..=1024),
        );
    });
    if !s.follow && u64::from(s.sweep) > steps {
        ui.colored_label(
            egui::Color32::GOLD,
            format!("当前只发射 {steps} 次，轨迹会提前截断。可缩短扫过或延长发射区间。"),
        );
        if ui.button("匹配发射次数").clicked() {
            s.sweep = steps as u32;
        }
    }
    ui.colored_label(MINT, "空间渐变 · 沿线 U / 横向 V");
    egui::Grid::new("stroke_profile")
        .spacing([6., 4.])
        .show(ui, |ui| {
            for t in ["位置", "颜色", "宽度", "尺寸", "密度"] {
                ui.label(t);
            }
            ui.end_row();
            for (i, t) in ["起点", "中段", "末端"].iter().enumerate() {
                ui.label(*t);
                tint(ui, &mut s.colors[i]);
                value(ui, "", &mut s.width[i], 0., 64., 0.01);
                value(ui, "", &mut s.sizes[i], 0.01, 4., 0.01);
                value(ui, "", &mut s.density[i], 0., 1., 0.01);
                ui.end_row();
            }
            ui.label("边缘");
            tint(ui, &mut s.edge);
            ui.label("×");
            value(ui, "", &mut s.edge_size, 0.01, 4., 0.01);
            value(ui, "", &mut s.edge_density, 0., 1., 0.01);
            ui.end_row();
        });
    ui.small("颜色和尺寸按粒子能力生效。时间变化使用颜色、尺寸动画轨道。");
    if before != s {
        *settings = json!(s);
        true
    } else {
        false
    }
}
