//! Spatial adjustment layers live in the work. The selected layer, grip and
//! diagnostic snapshot are transient and never enter an undo record.
use super::*;
use mcfx::effect::{
    focus::Role,
    stroke::palette::light::{Anchor, FocusKey, Light, Lighting, Pose, Shape as Volume},
};
mod audit;
mod gizmo;
mod stack;
mod time;
#[derive(Default, PartialEq, Clone, Copy)]
pub(super) enum Page {
    #[default]
    Space,
    Tone,
    Layers,
    Focus,
    Inspect,
}
#[derive(Default)]
pub(super) struct Board {
    pub(super) index: usize,
    pub(super) page: Page,
    behind: bool,
    pub(super) moving: Option<gizmo::Motion>,
    pub(super) timing: Option<time::Shift>,
    audit: audit::Inspector,
}
fn plus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
fn minus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn times(a: Point, w: f64) -> Point {
    a.map(|x| x * w)
}
fn store_pose(l: &mut Light, t: u32, p: Pose) {
    if l.keys.is_empty() {
        l.pose = p
    } else {
        l.key(t, p)
    }
}
impl Editor {
    pub(super) fn light_panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        m: &mut Model,
        duration: u32,
    ) -> Result<()> {
        let t = app.tick.min(duration - 1);
        let mut stack = m.score.lighting.clone().unwrap_or_default();
        let old_page = self.lighting.page;
        let old_id = stack.layers.get(self.lighting.index).map(|l| l.id.clone());
        let board = &mut self.lighting;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            for (page, label) in [
                (Page::Space, "光区"),
                (Page::Tone, "光调"),
                (Page::Layers, "叠层"),
                (Page::Focus, "焦点"),
                (Page::Inspect, "检查"),
            ] {
                hit(
                    ui.selectable_value(&mut board.page, page, label),
                    &format!("光色{label}"),
                );
            }
        });
        if !matches!(board.page, Page::Focus | Page::Inspect) {
            board.header(app, ui, m, &mut stack, t);
        }
        let id = stack.layers.get(board.index).map(|l| l.id.clone());
        if old_id != id || old_page != board.page {
            self.cancel();
            self.stop = 0;
        }
        let board = &mut self.lighting;
        let layer = stack.layers.get_mut(board.index);
        match board.page {
            Page::Focus => board.focus(app, ui, m, &mut stack, t),
            Page::Inspect => board.audit.show(app, ui, &m.id),
            Page::Layers => board.layers(ui, app, m, &mut stack),
            Page::Space => {
                if let Some(l) = layer {
                    space(app, ui, l, t, &m.id)
                }
            }
            Page::Tone => {
                if let Some(l) = layer {
                    self.grade_controls(app, ui, &m.score, &mut l.grade, t);
                    if button(ui, "还原本层色调与渐变") {
                        l.grade = Grade::default();
                    }
                }
            }
        }
        if *stack != *m.score.lighting.as_deref().unwrap_or(&Lighting::default()) {
            stack.check_targets(
                app.doc["emitters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|e| e["source"]["kind"] == KIND)
                    .filter_map(|e| e["id"].as_str()),
            )?;
            m.score.lighting = (*stack != Lighting::default()).then_some(stack);
        }
        Ok(())
    }
}
fn coords(ui: &mut Ui, label: &str, p: &mut Point) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.;
        ui.small(label);
        for (v, axis) in p.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add(
                egui::DragValue::new(v)
                    .prefix(axis)
                    .speed(0.01)
                    .max_decimals(3)
                    .range(-4096.0..=4096.),
            );
        }
    });
}
fn space(app: &mut Studio, ui: &mut Ui, l: &mut Light, t: u32, id: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        for s in Volume::ALL {
            if hit(
                ui.selectable_value(&mut l.shape, s, s.title()),
                &format!("光区{}", s.title()),
            ) && l.shape == Volume::Path
                && l.route.len() < 2
            {
                l.route = vec![[-1., -0.5, 0.], [0., 0.6, 0.], [1., -0.5, 0.]];
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("第 {t} 刻"));
        if let Some(i) = l.keys.iter().position(|k| k.tick == t) {
            if button(ui, "删空间帧") {
                l.keys.remove(i);
            }
        } else if l.keys.len() < 128 && button(ui, "加空间帧") {
            l.key(t, l.at(t));
        }
        if let Some(k) = l.keys.iter_mut().find(|k| k.tick == t) {
            ui.checkbox(&mut k.smooth, "平滑");
        }
        if let Some(prev) = l.keys.iter().rev().find(|k| k.tick < t)
            && button(ui, "前帧")
        {
            app.jump(prev.tick)
        }
        if let Some(next) = l.keys.iter().find(|k| k.tick > t)
            && button(ui, "后帧")
        {
            app.jump(next.tick)
        }
    });
    let before = l.at(t);
    let mut p = before;
    let mut snap = None;
    if l.shape != Volume::All {
        ui.horizontal_wrapped(|ui| {
            if let Some(a) = &l.follow {
                let title = app.doc["emitters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|row| row["id"] == a.layer)
                    .map(layer_name)
                    .unwrap_or(&a.layer);
                ui.colored_label(MINT, format!("随动 · {title}"))
                    .on_hover_text(&a.layer);
                if button(ui, "取消跟随") {
                    snap = Some(None);
                }
            }
            if l.follow.as_ref().is_none_or(|a| a.layer != id) && button(ui, "跟随选中笔") {
                snap = Some(Some(Anchor {
                    layer: id.into(),
                    arc: 0.5,
                }));
            }
        });
        if let Some(target) = snap {
            let old = l.origin(&app.effect, t);
            let was = std::mem::replace(&mut l.follow, target);
            if let (Some(from), Some(to)) = (old, l.origin(&app.effect, t)) {
                let delta = minus(from, to);
                l.pose.center = plus(l.pose.center, delta);
                for k in &mut l.keys {
                    k.pose.center = plus(k.pose.center, delta);
                }
                p = l.at(t);
            } else {
                l.follow = was;
                app.message = "请选择可用的普通笔触作为挂点".into();
            }
        }
        if let Some(a) = &mut l.follow {
            slider(ui, "挂点弧长", &mut a.arc, 0., 1.);
            if button(ui, "贴到挂点") {
                p.center = [0.; 3];
            }
        }
    }
    let before = l.at(t);
    if l.shape != Volume::All {
        coords(
            ui,
            if l.follow.is_some() {
                "偏移"
            } else {
                "中心"
            },
            &mut p.center,
        );
        if l.shape.directional() {
            coords(ui, "方向", &mut p.axis);
        }
        slider(
            ui,
            match l.shape {
                Volume::Plane => "半厚",
                Volume::Cone => "底半径",
                _ => "半径",
            },
            &mut p.radius,
            0.01,
            16.,
        );
        if matches!(l.shape, Volume::Cylinder | Volume::Cone) {
            slider(ui, "长度", &mut p.length, 0.01, 32.);
        }
        slider(ui, "柔边", &mut p.feather, 0., 1.);
    }
    slider(ui, "光区强度", &mut p.amount, 0., 1.);
    if before != p {
        store_pose(l, t, p);
    }
    if !l.keys.is_empty() {
        ui.small("已有空间动画，改动参数或拖动手柄会在当前刻落帧。");
    }
    if l.shape == Volume::Path {
        ui.collapsing("沿线控制点 · 相对中心", |ui| {
            let mut del = None;
            let n = l.route.len();
            for (i, pt) in l.route.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    coords(ui, &(i + 1).to_string(), pt);
                    if n > 2 && ui.small_button("移除此点").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                l.route.remove(i);
            }
            if n < 32 && button(ui, "延伸一路点") {
                let p = l.route[n - 1];
                l.route.push(plus(p, [0.5, 0., 0.]));
            }
        });
    }
    ui.collapsing("作用范围与弧长遮罩", |ui| {
        stack::targets(ui, app, l, id)
    });
}
