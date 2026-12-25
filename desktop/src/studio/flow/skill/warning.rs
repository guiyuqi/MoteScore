use super::*;
use mcfx::skill::{
    Warning,
    fidelity::Contour,
    warning::{Animation, Surface},
};

pub(in crate::studio::flow) fn warning_editor(
    ui: &mut Ui,
    w: &mut Warning,
    contour: &mut Option<Contour>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("提前");
        ui.add(DragValue::new(&mut w.lead).range(1..=160).suffix(" t"));
        ui.label("每");
        ui.add(
            DragValue::new(&mut w.interval)
                .range(1..=10)
                .suffix(" t 刷新"),
        );
    });
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("animation")
            .selected_text(w.animation.title())
            .width(110.)
            .show_ui(ui, |ui| {
                for v in Animation::ALL {
                    ui.selectable_value(&mut w.animation, v, v.title());
                }
            });
        egui::ComboBox::from_id_salt("surface")
            .selected_text(w.surface.title())
            .width(110.)
            .show_ui(ui, |ui| {
                for v in Surface::ALL {
                    ui.selectable_value(&mut w.surface, v, v.title());
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        for (name, c) in [("边界", &mut w.color), ("装饰", &mut w.accent)] {
            ui.label(name);
            let mut rgb = c.map(|v| v as f32);
            if ui.color_edit_button_rgb(&mut rgb).changed() {
                *c = rgb.map(f64::from);
            }
        }
        ui.add(
            DragValue::new(&mut w.scale)
                .range(0.1..=2.)
                .speed(0.01)
                .prefix("装饰 × "),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.add(DragValue::new(&mut w.points).range(8..=64).prefix("点数 "));
        let mut c = contour.unwrap_or_default();
        if ui
            .add(DragValue::new(&mut c.points).range(0..=32).prefix("保底 "))
            .changed()
        {
            *contour = Some(c);
        }
        ui.add(
            DragValue::new(&mut w.lift)
                .range(-4.0..=4.)
                .speed(0.01)
                .prefix("抬高 "),
        );
    });
    if w.surface != Surface::Plane {
        ui.small("贴地使用战场障碍或游戏方块，单技能视图按平面预览。");
    }
}
