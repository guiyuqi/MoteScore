//! Link edits are ordinary document transactions. Shape and timing remain
//! independently editable, even when many leaves refer to the same template.
use super::*;
use egui::DragValue;
use mcfx::effect::stroke::{Bind, Flex};

pub(super) fn xyz(ui: &mut Ui, name: &str, p: &mut Point, speed: f64, limit: f64) {
    ui.label(name);
    ui.horizontal_wrapped(|ui| {
        for (x, axis) in p.iter_mut().zip(["X", "Y", "Z"]) {
            ui.add(
                DragValue::new(x)
                    .prefix(axis)
                    .range(-limit..=limit)
                    .speed(speed)
                    .max_decimals(5),
            );
        }
    });
}
pub(super) fn effective(doc: &Value, index: usize) -> Option<Stroke> {
    let layers = doc["emitters"].as_array()?;
    let mut s = stroke(layers.get(index)?)?;
    let mut b = s.bind.clone();
    for _ in 0..layers.len() {
        let Some(id) = b.and_then(|x| x.master) else {
            return Some(s);
        };
        let master = stroke(layers.iter().find(|l| l["id"] == id)?)?;
        s.copy_shape(&master);
        b = master.bind;
    }
    None
}
pub(super) fn copy(app: &mut Studio, i: usize, mut socket: Bind) -> Option<usize> {
    let layers = app.doc["emitters"].as_array_mut()?;
    if layers.len() >= 128 {
        app.message = "图层已满，无法新增关联副本".into();
        return None;
    }
    let mut new = layers[i].clone();
    let settings = &mut new["source"]["settings"];
    socket.master = Some(
        settings["bind"]["master"]
            .as_str()
            .unwrap_or(layers[i]["id"].as_str()?)
            .to_owned(),
    );
    settings["bind"] = json!(socket);
    Some(layers::append(layers, new))
}
pub(super) fn inspect(
    panel: &mut Panel,
    app: &mut Studio,
    ui: &mut Ui,
    s: &mut Stroke,
    d: u32,
) -> bool {
    if panel.mode == Mode::Draw {
        ui.label("先画一笔，选择「编辑已有」再拖动根部挂接或弯曲末端。");
        return true;
    }
    if s.rig.is_some() {
        ui.label("骨架笔触请使用骨架挂点。");
        return true;
    }
    let i = app.selected;
    let tick = app.tick;
    ui.small("金色根点拖到父笔上 · Alt 拖出关联副本\n薄荷色梢点拖出形变 · Shift 调纵深");
    let layers = app.doc["emitters"].as_array().unwrap();
    let mut parent = s
        .bind
        .as_ref()
        .map(|b| b.parent.clone())
        .unwrap_or_default();
    let name = |id: &str| {
        layers
            .iter()
            .find(|e| e["id"] == id)
            .map_or("未挂接", layer_name)
    };
    let mut goto = None;
    egui::ComboBox::from_id_salt("parent77")
        .selected_text(name(&parent))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut parent, String::new(), "解除挂接，恢复原位置");
            for (j, l) in layers.iter().enumerate() {
                if i != j && l["source"]["kind"] == KIND && l["source"]["settings"]["rig"].is_null()
                {
                    ui.selectable_value(
                        &mut parent,
                        l["id"].as_str().unwrap().to_string(),
                        layer_name(l),
                    );
                }
            }
        });
    if parent.is_empty() {
        s.bind = None
    } else {
        s.bind.get_or_insert_with(Bind::default).parent = parent;
    }
    if let Some(b) = &mut s.bind {
        if let Some(master) = &b.master {
            ui.label(format!("母版 · {}", name(master)));
            ui.horizontal_wrapped(|ui| {
                if button(ui, "编辑母版") {
                    goto = layers.iter().position(|l| l["id"] == *master);
                }
            });
            if button(ui, "转为独立笔形") {
                if let Some(shape) = effective(&app.doc, i) {
                    s.copy_shape(&shape);
                }
                s.bind.as_mut().unwrap().master = None;
                return false;
            }
        }
        if let Some(j) = goto {
            panel.select(app, j);
            panel.page = Page::Shape;
            return true;
        }
        inspector::scalar(ui, "挂接位置", &mut b.arc, 0.0..=1.);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut b.angle)
                    .speed(0.5)
                    .range(-3600.0..=3600.)
                    .suffix("°"),
            );
            ui.add(
                DragValue::new(&mut b.scale)
                    .speed(0.01)
                    .range(0.01..=20.)
                    .suffix(" 倍"),
            );
            ui.checkbox(&mut b.tangent, "随切线");
        });
        if !Node::Layer(i).visible(&app.doc)
            || app
                .effect
                .layer_map(layers[i]["id"].as_str().unwrap(), tick)
                .is_none()
        {
            ui.colored_label(GOLD, "检查父节点是否可见");
        }
        ui.collapsing("挂点偏移与沿线复制", |ui| {
            xyz(ui, "局部偏移", &mut b.offset, 0.01, 1024.);
            ui.horizontal(|ui| {
                ui.add(
                    DragValue::new(&mut panel.copies)
                        .range(1..=16)
                        .prefix("副本 "),
                );
                if button(ui, "均匀分布") {
                    let n = panel.copies.clamp(1, 16);
                    if app.doc["emitters"].as_array().unwrap().len() + n > 128 {
                        app.message = "图层数量超过 128".into();
                        return;
                    }
                    for k in 1..=n {
                        let mut next = b.clone();
                        next.arc = (b.arc + k as f64 / (n + 1) as f64).rem_euclid(1.);
                        copy(app, i, next);
                    }
                }
            });
        });
        if let Some(c) = &b.cue {
            let at = app
                .effect
                .stroke_release(app.doc["emitters"][i]["id"].as_str().unwrap_or_default());
            ui.small(format!(
                "由「动作 · 本笔」的 {} 控制离枝 · {}",
                c.motion,
                at.map_or("未触发".to_string(), |t| format!("t{t}"))
            ));
            if button(ui, "改为固定离枝刻") {
                b.release = Some(at.unwrap_or(tick));
                b.cue = None;
            }
        } else {
            let mut release = b.release.is_some();
            if hit(ui.checkbox(&mut release, "离枝动画"), "离枝动画") {
                b.release = release.then_some(tick);
            }
        }
        if let Some(t) = &mut b.release {
            ui.horizontal(|ui| {
                ui.add(DragValue::new(t).range(0..=d - 1).suffix(" 刻"));
                if button(ui, "此刻离枝") {
                    *t = tick
                }
                if button(ui, "定位") {
                    app.jump(*t)
                }
            });
        }
        if b.cue.is_some() || b.release.is_some() {
            inspector::scalar(ui, "继承速度", &mut b.inherit, 0.0..=2.);
            ui.add(
                DragValue::new(&mut b.spin)
                    .range(-360.0..=360.)
                    .speed(0.05)
                    .suffix(" °/刻"),
            );
            xyz(ui, "离枝加速度 · 格/刻²", &mut b.gravity, 0.00001, 1.);
        }
    }
    ui.separator();
    if s.closed {
        ui.small("开放笔触可以拖梢形变。");
        return false;
    }
    let mut flex = s.flex.is_some();
    if hit(ui.checkbox(&mut flex, "柔性形变"), "柔性形变") {
        s.flex = flex.then(Flex::default)
    }
    if let Some(f) = &mut s.flex {
        ui.horizontal_wrapped(|ui| {
            if button(ui, "记录姿态") {
                f.set(tick, f.value(tick as f64))
            }
            if button(ui, "回到原形") {
                f.set(tick, [0.; 3])
            }
            if button(ui, "删此帧") {
                f.keys.retain(|k| k.tick != tick)
            }
        });
        if let Some(k) = f.keys.iter_mut().find(|k| k.tick == tick) {
            xyz(ui, "梢端位移（保长前）", &mut k.delta, 0.01, 128.);
        }
        ui.horizontal_wrapped(|ui| {
            for k in &f.keys {
                if ui
                    .selectable_label(tick == k.tick, k.tick.to_string())
                    .clicked()
                {
                    app.jump(k.tick)
                }
            }
        });
        inspector::scalar(ui, "固定至", &mut f.pin, 0.0..=0.95);
        inspector::scalar(ui, "权重", &mut f.weight, 0.0..=1.);
        if f.weight == 0. {
            ui.colored_label(GOLD, "权重为零时梢点锁定。调高权重后可拖动。");
        }
        inspector::scalar(ui, "保长", &mut f.length, 0.0..=1.);
        inspector::scalar(ui, "回摆", &mut f.rebound, 0.0..=1.);
        ui.add(egui::Slider::new(&mut f.delay, 0..=120).text("传递延迟"));
    }
    let c = app.effect.counts;
    ui.small(format!(
        "全作峰值 {} · 总计 {} · 挂点优先保留",
        c.peak, c.total
    ));
    false
}
