//! Sampling locks and editing locks have different scopes. Resolve the names
//! through the compiler so adopted siblings also address their own layers.
use super::*;
use mcfx::effect::cadence::isolation;

pub(super) fn panel(
    ui: &mut Ui,
    app: &mut Studio,
    group: Option<&Definition>,
    copy: usize,
) -> Result<()> {
    let active = app.doc.get("sampling").is_some();
    if !active {
        ui.small("先固定单刻上限，再锁定满意的图层。锁定同时保护发射时间、数量和位置。");
        if button(ui, "启用预算隔离") {
            app.doc["sampling"] = json!({"peak":app.effect.counts.peak,"base":0.0,"reserve":0.0});
        }
        return Ok(());
    }
    let Some(report) = app.effect.sampling_report() else {
        return Ok(());
    };
    ui.label(format!(
        "实际峰值 {} / {}　合计 {}",
        report.used, report.peak, report.total
    ));
    if let Some(row) = report.ticks.get(app.tick as usize) {
        let total = row.locked + row.base + row.shared + row.surge;
        let ratio = total as f32 / report.peak.max(1) as f32;
        let color = if row.surge > 0 { GOLD } else { MINT };
        ui.add(
            egui::ProgressBar::new(ratio)
                .fill(color)
                .text(format!("第 {} 刻　{} / {}", app.tick, total, report.peak)),
        );
        ui.small(format!(
            "锁定 {}　保底 {}　共享 {}　机动 {}",
            row.locked, row.base, row.shared, row.surge
        ));
    }
    let mut jump = None;
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("定位峰值").clicked() {
            jump = report
                .ticks
                .iter()
                .position(|r| r.locked + r.base + r.shared + r.surge == report.used);
        }
        if ui
            .add_enabled(report.reserved > 0, egui::Button::new("下一处机动").small())
            .clicked()
        {
            let n = report.ticks.len();
            jump = (1..=n)
                .map(|k| (app.tick as usize + k) % n)
                .find(|&i| report.ticks[i].surge > 0);
            if jump.is_none() {
                app.message = "当前排程没有动用机动余量。".into();
            }
        }
    });
    if !report.warning.is_empty() {
        ui.colored_label(GOLD, &report.warning);
    }
    let budget = &mut app.doc["sampling"];
    let mut peak = budget["peak"].as_u64().unwrap_or(0);
    let mut base = report.base;
    let mut reserve = report.reserve;
    if ui
        .add(
            DragValue::new(&mut peak)
                .range(0..=16_384)
                .prefix("每刻上限 "),
        )
        .on_hover_text("0 沿用原始排程峰值")
        .changed()
    {
        budget["peak"] = json!(peak);
    }
    if ui
        .add(egui::Slider::new(&mut base, 0.0..=1. - reserve).text("保底"))
        .changed()
    {
        budget["base"] = json!(base);
    }
    if ui
        .add(egui::Slider::new(&mut reserve, 0.0..=1. - base).text("机动"))
        .changed()
    {
        budget["reserve"] = json!(reserve);
    }
    ui.small(format!(
        "共享 {:.0}%　机动 {} 点",
        100. * (1. - base - reserve),
        report.reserved
    ));
    let ids = if let Some(c) = group {
        if copy == 0 {
            c.layers.clone()
        } else {
            let rows = fx::inventory(&app.doc)?;
            let found = rows
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["id"] == c.id)
                .context("找不到组件")?;
            serde_json::from_value(found["instances"][copy - 1]["layers"].clone())?
        }
    } else {
        Vec::new()
    };
    let mut edits = None;
    let mut locked = Vec::new();
    let mut open = Vec::new();
    for m in &report.layers {
        if m.total == 0 || (!ids.is_empty() && !ids.contains(&m.id)) {
            continue;
        }
        if m.locked {
            locked.push(m.id.clone())
        } else {
            open.push(m.id.clone())
        }
        let mut state = m.locked;
        if ui
            .checkbox(&mut state, format!("{}　{} / {}", m.id, m.peak, m.total))
            .on_hover_text("勾选锁定这一层 · 峰值 / 全程")
            .changed()
        {
            edits = Some((state, vec![m.id.clone()]));
        }
    }
    ui.horizontal_wrapped(|ui| {
        if !open.is_empty() && button(ui, "锁定本份采样") {
            edits = Some((true, open));
        }
        if !locked.is_empty() && button(ui, "解锁本份采样") {
            edits = Some((false, locked));
        }
    });
    if let Some((freeze, layers)) = edits {
        app.doc = if freeze {
            isolation::lock(&app.doc, &layers)?
        } else {
            isolation::unlock(&app.doc, &layers)?
        };
    } else if report.layers.iter().all(|m| !m.locked) && button(ui, "关闭预算隔离") {
        app.doc.as_object_mut().unwrap().remove("sampling");
    }
    if let Some(t) = jump {
        app.running = false;
        app.jump(t as u32);
    }
    Ok(())
}
