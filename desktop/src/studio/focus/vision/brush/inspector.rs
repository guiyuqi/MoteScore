//! Tool and draft settings live in the editor. Only a committed stroke or an
//! explicit layer action writes attributes into the archived effect.
use super::super::title;
use super::{
    Brush, Color32, LIMIT, Page, Panel, Program, Studio, Tool, Ui, bind, egui, hit, label, note,
    template, tint,
};
use egui::{Button, DragValue, Slider};
use mcfx::effect::vision::{Locks, Mode, Span};

fn action(ui: &mut Ui, enabled: bool, label: &str, key: &str) -> bool {
    hit(ui.add_enabled(enabled, Button::new(label)), key)
}

fn scalar(ui: &mut Ui, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>) {
    let mut edit = *value;
    let response = ui.add(
        Slider::new(&mut edit, range)
            .clamping(egui::SliderClamping::Edits)
            .text(label)
            .max_decimals(2)
            .step_by(0.01),
    );
    if response.changed() {
        *value = edit;
    }
    hit(response, label);
}

fn attributes(ui: &mut Ui, layer: &mut Brush, duration: u32) {
    let edit = egui::TextEdit::singleline(&mut layer.name)
        .hint_text("属性层名称")
        .char_limit(48)
        .desired_width(ui.available_width() - 6.);
    hit(ui.add(edit), "属性层名称");
    scalar(ui, "层强度", &mut layer.opacity, 0.0..=1.);
    ui.horizontal_wrapped(|ui| {
        hit(
            ui.add(
                DragValue::new(&mut layer.start)
                    .prefix("从 ")
                    .range(0..=duration - 1),
            ),
            "笔刷开始",
        );
        if layer.end != 0 {
            layer.end = layer.end.max(layer.start + 1);
            hit(
                ui.add(
                    DragValue::new(&mut layer.end)
                        .prefix("至 ")
                        .range(layer.start + 1..=duration),
                )
                .on_hover_text("不含结束刻"),
                "笔刷结束",
            );
        }
        let mut follow = layer.end == 0;
        let toggle = ui.checkbox(&mut follow, "随片尾");
        if toggle.changed() {
            layer.end = if follow { 0 } else { duration };
        }
        hit(toggle, "笔刷随片尾");
    });
    ui.horizontal_wrapped(|ui| {
        for (key, ticks) in [("淡入", &mut layer.fade_in), ("淡出", &mut layer.fade_out)] {
            hit(
                ui.add(
                    DragValue::new(ticks)
                        .range(0..=72000)
                        .prefix(format!("{key} "))
                        .suffix("t"),
                ),
                key,
            );
        }
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let mut graded = layer.color.is_some();
        let set = ui.checkbox(&mut graded, "颜色");
        if set.changed() {
            layer.color = if graded { template().color } else { None };
        }
        hit(set, "层颜色");
        if let Some(color) = &mut layer.color {
            let mut rgb = tint(*color).to_array()[..3].try_into().unwrap();
            let result = ui.color_edit_button_srgb(&mut rgb);
            if result.changed() {
                *color = rgb.map(|v| f64::from(v) / 255.);
            }
            hit(result, "笔刷色板");
            for (name, tones) in [
                ("朱", [0.96, 0.14, 0.06]),
                ("金", [1., 0.62, 0.11]),
                ("青", [0.09, 0.78, 0.8]),
                ("白", [1., 1., 1.]),
            ] {
                if hit(
                    ui.button(egui::RichText::new(name).color(tint(tones))),
                    &format!("笔色{name}"),
                ) {
                    *color = tones;
                }
            }
        }
    });
    scalar(ui, "颗粒大小", &mut layer.grain, 0.1..=3.);
    scalar(ui, "发射密度", &mut layer.density, 0.0..=1.);
    scalar(ui, "余辉倍率", &mut layer.glow, 0.0..=2.);
    ui.horizontal_wrapped(|ui| {
        for m in [
            None,
            Some(Mode::Natural),
            Some(Mode::Crisp),
            Some(Mode::Trail),
            Some(Mode::Dissolve),
            Some(Mode::Custom),
        ] {
            let name = m.map_or("沿用", title);
            hit(
                ui.selectable_value(&mut layer.mode, m, name),
                &format!("笔触{name}"),
            );
        }
    });
    ui.collapsing("视觉偏移 · 世界坐标", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (v, name) in layer.offset.iter_mut().zip(["X ", "Y ", "Z "]) {
                hit(
                    ui.add(
                        DragValue::new(v)
                            .prefix(name)
                            .range(-8.0..=8.)
                            .speed(0.01)
                            .max_decimals(3),
                    ),
                    &format!("偏移{}", name.trim()),
                );
            }
        });
        note(ui, "偏移仅作用于画面。权重圈仍标在原始采样点上。");
    });
    note(
        ui,
        "余辉由尘粒尺寸和重发频率共同影响。实际寿命由客户端决定。",
    );
}

fn locks(ui: &mut Ui, layer: &mut Brush) {
    let l = &mut layer.locks;
    ui.horizontal_wrapped(|ui| {
        for (flag, label, help) in [
            (
                &mut l.position,
                "位置",
                "锁住当前偏移，后续属性层无法再移动该点",
            ),
            (&mut l.emission, "发射", "保留该点的每次发射，可超过预算"),
            (&mut l.grain, "粒径", "保留本层处理后的颗粒大小"),
            (&mut l.color, "色彩", "锁定本层处理后的颜色"),
            (&mut l.continuity, "连续性", "优先补回过长的笔触缺口"),
            (&mut l.intensity, "亮度", "保护本层形成的视觉强度下限"),
        ] {
            hit(
                ui.checkbox(flag, label).on_hover_text(help),
                &format!("锁定{label}"),
            );
        }
    });
    note(ui, "保护从本层处理后生效。属性层从上到下叠加。");
}

fn protect() -> Locks {
    Locks {
        position: true,
        emission: true,
        grain: true,
        color: true,
        continuity: true,
        intensity: true,
    }
}

fn range(ui: &mut Ui, first: &mut u32, last: &mut u32) {
    // Detached and secondary particle IDs retain their high bit. Only the
    // separate protection bit is stripped from each material address.
    let base = *first & mcfx::effect::RELEASE_INDEX;
    let max = base + mcfx::effect::PROTECTED_INDEX - 1;
    ui.add(DragValue::new(first).prefix("点 ").range(base..=max));
    *last = (*last).max(*first);
    ui.add(
        DragValue::new(last)
            .prefix("至 ")
            .range(*first..=first.saturating_add(16383).min(max)),
    );
}

impl Panel {
    fn layers(&mut self, ui: &mut Ui, p: &mut Program) {
        if self.selected.is_some_and(|i| i >= p.brushes.len())
            || (self.selected.is_none() && self.known != Some(p.brushes.len()))
        {
            self.selected = p.brushes.len().checked_sub(1);
        }
        self.known = Some(p.brushes.len());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            let caption = self
                .selected
                .map_or_else(|| "新笔触".into(), |i| label(&p.brushes[i], i));
            let chooser = egui::ComboBox::from_id_salt("attribute_layers")
                .width((ui.available_width() - 102.).max(72.))
                .selected_text(caption)
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, layer) in p.brushes.iter().enumerate() {
                        hit(
                            ui.selectable_value(&mut self.selected, Some(i), label(layer, i)),
                            &format!("属性层 {}", i + 1),
                        );
                    }
                });
            hit(chooser.response, "属性层列表");
            if action(ui, p.brushes.len() < LIMIT, "新建", "新建属性层") {
                self.selected = None;
                self.template = template();
                self.pen.tool = Tool::Paint;
                self.page = Page::Brush;
            }
            if action(
                ui,
                self.selected.is_some() && p.brushes.len() < LIMIT,
                "复制",
                "复制属性层",
            ) && let Some(i) = self.selected
            {
                let mut copy = p.brushes[i].clone();
                copy.name = format!("{} · 副本", copy.name.chars().take(42).collect::<String>());
                p.brushes.insert(i + 1, copy);
                self.selected = Some(i + 1);
            }
        });
        if let Some(i) = self.selected {
            ui.horizontal_wrapped(|ui| {
                hit(ui.checkbox(&mut p.brushes[i].enabled, "启用"), "启用属性层");
                if action(ui, i > 0, "上移", "上移属性层") {
                    p.brushes.swap(i, i - 1);
                    self.selected = Some(i - 1);
                }
                if action(ui, i + 1 < p.brushes.len(), "下移", "下移属性层") {
                    p.brushes.swap(i, i + 1);
                    self.selected = Some(i + 1);
                }
                if action(ui, true, "删除", "删除属性层") {
                    p.brushes.remove(i);
                    self.selected = p.brushes.len().checked_sub(1).map(|j| j.min(i));
                    self.template = template();
                }
            });
        } else {
            note(ui, "第一笔自动建立属性层，跟随同一来源的采样点。");
        }
    }

    fn tools(&mut self, ui: &mut Ui, layer: &mut Brush) {
        ui.horizontal_wrapped(|ui| {
            for mode in [Tool::Paint, Tool::Smooth, Tool::Erase, Tool::Sample] {
                hit(
                    ui.selectable_value(&mut self.pen.tool, mode, mode.name()),
                    &format!("画笔{}", mode.name()),
                );
            }
        });
        hit(
            ui.add(
                Slider::new(&mut self.pen.radius, 2.0..=160.)
                    .text("半径")
                    .suffix(" px")
                    .step_by(1.),
            ),
            "笔刷半径",
        );
        hit(
            ui.add(
                Slider::new(&mut self.pen.hardness, 0.0..=1.)
                    .text("硬度")
                    .max_decimals(2),
            ),
            "笔刷硬度",
        );
        scalar(ui, "笔力", &mut self.pen.strength, 0.0..=1.);
        ui.horizontal_wrapped(|ui| {
            hit(ui.checkbox(&mut self.mask, "显示权重"), "显示权重");
            hit(
                ui.checkbox(&mut self.pen.through, "穿透")
                    .on_hover_text("允许同时修改同一来源的前后两面"),
                "画笔穿透",
            );
            if !self.pen.through {
                hit(
                    ui.add(
                        DragValue::new(&mut self.pen.depth)
                            .prefix("深 ")
                            .suffix(" 格")
                            .range(0.01..=8.)
                            .speed(0.01),
                    )
                    .on_hover_text("以最近采样点为中心，沿视线向前后各延伸的深度"),
                    "画笔深度",
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(c) = layer.color {
                ui.colored_label(tint(c), "●");
            }
            if action(ui, self.sample.is_some(), "取色", "取色")
                && let Some(point) = &self.sample
            {
                layer.color = Some(point.color);
            }
            if let Some(point) = &self.sample {
                ui.colored_label(tint(point.color), "●");
            }
        });
        note(ui, "左键绘制 · Alt 旋转 · 右键平移 · 滚轮缩放");
        note(ui, "Shift 平滑 · Ctrl 擦除 · Esc 取消本笔");
    }

    fn protection(&mut self, ui: &mut Ui, layer: &mut Brush) {
        locks(ui, layer);
        ui.separator();
        ui.label("连续点号 · 两端都包含");
        if let Some(p) = &self.sample {
            if (!layer.matches(p) || layer.signature.is_empty())
                && action(ui, true, "重新绑定到拾取来源", "重新绑定")
            {
                bind(layer, p);
            }
            note(ui, format!("拾取点 {} · {}", p.id, p.emitter));
        }
        ui.horizontal_wrapped(|ui| {
            range(ui, &mut self.first, &mut self.last);
            if action(
                ui,
                !layer.emitter.is_empty() && layer.spans.len() < 128,
                "添加",
                "添加点段",
            ) {
                layer.spans.push(Span {
                    first: self.first,
                    last: self.last,
                    weight: 1.,
                });
            }
        });
        let mut remove = None;
        for (n, span) in layer.spans.iter_mut().enumerate() {
            ui.push_id(n, |ui| {
                ui.horizontal_wrapped(|ui| {
                    range(ui, &mut span.first, &mut span.last);
                    if ui.small_button("移除").clicked() {
                        remove = Some(n);
                    }
                });
                scalar(ui, "区段权重", &mut span.weight, 0.0..=1.);
            });
        }
        if let Some(n) = remove {
            layer.spans.remove(n);
        }
        if action(
            ui,
            !layer.weights.is_empty(),
            "清空逐点覆盖",
            "清空逐点覆盖",
        ) {
            layer.weights.clear();
        }
        note(
            ui,
            "逐点绘制和擦除优先于区段。来源重采样后，请核对点号再重新绑定。",
        );
    }

    pub(in crate::studio::focus::vision) fn controls(
        &mut self,
        ui: &mut Ui,
        app: &Studio,
        p: &mut Program,
        duration: u32,
    ) {
        self.layers(ui, p);
        if app.effect.counts.total == 0 {
            note(ui, "当前没有发射点。请先在造型页添加图案，或检查发射时段。");
        }
        if self.sample.is_some() {
            ui.horizontal_wrapped(|ui| {
                if action(ui, p.brushes.len() < LIMIT, "保护此点", "保护此点")
                    && let Some(point) = &self.sample
                {
                    let mut guard = Brush::from_point(point);
                    guard.name = format!("保护点 {}", point.id);
                    guard.locks = protect();
                    guard.weights.insert(point.id, 1.);
                    self.selected = Some(p.brushes.len());
                    p.brushes.push(guard);
                }
                if let Some(point) = &self.sample {
                    ui.colored_label(tint(point.color), "●");
                    ui.add(
                        egui::Label::new(format!("{} · 点 {}", point.emitter, point.id)).truncate(),
                    );
                }
            });
        }
        if let Some(i) = self.selected {
            let b = &p.brushes[i];
            if b.enabled
                && b.opacity > 0.
                && let Some(stats) = app.effect.vision_report().and_then(|r| r.brushes.get(i))
            {
                if b.weights.is_empty() && b.spans.is_empty() {
                    note(ui, "这一层还没有笔触，可继续拖动绘制");
                } else if stats.stale {
                    ui.colored_label(Color32::GOLD, "来源已改变 · 请拾取后重新绑定");
                } else if stats.unsupported > 0 {
                    ui.colored_label(
                        Color32::GOLD,
                        format!("{} 次发射不支持部分属性", stats.unsupported),
                    );
                } else if stats.missing > 0 || stats.matched == 0 {
                    ui.colored_label(
                        Color32::GOLD,
                        format!("匹配 {} · 缺失 {} 点", stats.matched, stats.missing),
                    );
                } else {
                    note(
                        ui,
                        format!(
                            "命中 {} · 发射 {} · 点段 {}",
                            stats.matched,
                            stats.emitted,
                            b.spans.len()
                        ),
                    );
                }
            }
            if !b.enabled || app.tick < b.start || (b.end != 0 && app.tick >= b.end) {
                ui.colored_label(Color32::GOLD, "本刻未启用此层");
            } else {
                let opacity = b.opacity_at(app.tick, duration);
                note(
                    ui,
                    format!(
                        "本刻层强度 {:.1}% · {} 个逐点覆盖",
                        opacity * 100.,
                        b.weights.len()
                    ),
                );
            }
        }
        if let Some(r) = app.effect.vision_report()
            && r.after.over > 0.
        {
            ui.colored_label(
                Color32::GOLD,
                format!("在场预算峰值超出 {:.1}", r.after.over),
            );
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (page, label) in [
                (Page::Brush, "笔刷"),
                (Page::Properties, "属性"),
                (Page::Protection, "保护"),
            ] {
                hit(
                    ui.selectable_value(&mut self.page, page, label),
                    &format!("局部{label}"),
                );
            }
        });
        let mut layer = self
            .selected
            .map_or_else(|| self.template.clone(), |i| p.brushes[i].clone());
        match self.page {
            Page::Brush => self.tools(ui, &mut layer),
            Page::Properties => attributes(ui, &mut layer, duration),
            Page::Protection => self.protection(ui, &mut layer),
        }
        if let Some(i) = self.selected {
            p.brushes[i] = layer;
        } else {
            self.template = layer;
        }
    }
}
