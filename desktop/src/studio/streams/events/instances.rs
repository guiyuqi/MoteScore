//! The view and inspector edit the same stable, pre-budget instance indices.
use super::*;
use std::collections::BTreeSet;

pub(super) struct Info {
    id: Option<usize>,
    line: String,
    status: String,
}
impl Info {
    pub(super) fn read(b: &Batch, e: &Editor, t: u32) -> Self {
        let u = b
            .instances
            .get(e.anchor.min(b.instances.len().saturating_sub(1)));
        let status = u.map_or_else(String::new, |u| {
            let p = u.pose(t);
            let state = if t < u.start {
                "待发"
            } else if !u.active(t) {
                "已结束"
            } else if p.attached {
                "附着"
            } else {
                "独立"
            };
            format!(
                "#{} · {state} · 源 {} t · {}",
                u.id + 1,
                p.source_tick,
                result(u.quality)
            )
        });
        Self {
            id: u.map(|u| u.id),
            line: format!(
                "保留 {} / {}  ·  本刻 {} 点",
                b.instances.len(),
                b.requested,
                b.total_at(t)
            ),
            status,
        }
    }
}

pub(in crate::studio) fn get(m: &Value, id: usize) -> Option<&Value> {
    m["edits"].as_array()?.iter().find(|v| v["id"] == id)
}
pub(in crate::studio) fn patch(
    m: &mut Value,
    ids: &BTreeSet<usize>,
    mut f: impl FnMut(&mut Value),
) {
    if ids.is_empty() {
        return;
    }
    if !m["edits"].is_array() {
        m["edits"] = json!([]);
    }
    let edits = m["edits"].as_array_mut().unwrap();
    for &id in ids {
        let pos = edits.iter().position(|a| a["id"] == id).unwrap_or_else(|| {
            edits.push(json!({"id":id}));
            edits.len() - 1
        });
        f(&mut edits[pos]);
    }
}
fn modes(ui: &mut Ui, r: &mut Value, k: &str, base: &str, items: &[(&str, &str)]) {
    ui.push_id(k, |ui| {
        ui.horizontal_wrapped(|ui| {
            for &(id, name) in items {
                let selected = r[k].as_str().unwrap_or(base) == id;
                if hit(ui.selectable_label(selected, name), name) && !selected {
                    r[k] = json!(id);
                }
            }
        })
    });
}
fn clock(ui: &mut Ui, v: &mut Value) {
    ui.horizontal_wrapped(|ui| {
        scalar(ui, v, "rate", "倍速 ", 1., 0.01, 32.);
        scalar(ui, v, "phase", "相位 ", 0., -32., 32.);
        let mut rgb = serde_json::from_value(v["color"].clone()).unwrap_or([1.0; 3]);
        if ui
            .color_edit_button_rgb(&mut rgb)
            .on_hover_text("乘色 · 白色保留原色")
            .changed()
        {
            v["color"] = json!(rgb);
        }
    });
}
fn map_ui(ui: &mut Ui, m: &mut Value) {
    ui.label("为不同参数设置倍率");
    ui.small("三点依次为起点、中段与终点。速度按 0 到 1 格 / 刻映射。");
    let mut maps = m["maps"].as_array().cloned().unwrap_or_default();
    for (id, name) in [
        ("scale", "大小"),
        ("rate", "播放速度"),
        ("tint", "染色强度"),
        ("spread", "队形间距"),
    ] {
        ui.push_id(id, |ui| {
            if let Some(j) = maps.iter().position(|v| v["target"] == id) {
                let mut remove = false;
                ui.horizontal(|ui| {
                    ui.strong(name);
                    remove = ui.small_button("移除").clicked();
                });
                if remove {
                    maps.remove(j);
                    return;
                }
                let a = &mut maps[j];
                modes(
                    ui,
                    a,
                    "input",
                    "age",
                    &[("age", "年龄"), ("speed", "速度"), ("index", "序号")],
                );
                ui.horizontal_wrapped(|ui| {
                    for j in 0..3 {
                        let mut x = a["curve"][j].as_f64().unwrap_or(1.);
                        if ui
                            .add(
                                egui::DragValue::new(&mut x)
                                    .range(0.0..=8.)
                                    .speed(0.01)
                                    .prefix(["始 ", "中 ", "末 "][j]),
                            )
                            .changed()
                        {
                            a["curve"][j] = json!(x);
                        }
                    }
                });
            } else if ui.small_button(format!("＋ {name}")).clicked() {
                maps.push(json!({"target":id,"input":"age","curve":[1.,1.,1.]}));
            }
        });
    }
    if m["maps"].as_array().is_none_or(|old| *old != maps)
        && (!maps.is_empty() || m["maps"].is_array())
    {
        m["maps"] = json!(maps);
    }
}
fn local(ui: &mut Ui, m: &mut Value, edit: &Editor, id: usize, ticks: u64) {
    let ids = if edit.selected.contains(&id) {
        edit.selected.clone()
    } else {
        BTreeSet::from([id])
    };
    ui.label(format!("选中 {} 个 · 显示 #{} 的值", ids.len(), id + 1));
    ui.small("同一规则内的各批次共用编号。只覆盖你修改的字段。");
    let old = get(m, id).cloned().unwrap_or_else(|| json!({"id":id}));
    let mut a = old.clone();
    ui.horizontal_wrapped(|ui| {
        check(ui, &mut a, "priority", "优先保留", false);
        check(ui, &mut a, "hidden", "隐藏", false);
    });
    clock(ui, &mut a);
    ui.horizontal_wrapped(|ui| {
        number(ui, &mut a, "delay", "延迟 ", 0, 0, 240);
        number(ui, &mut a, "duration", "寿命 ", ticks, 1, 80);
        scalar(ui, &mut a, "scale", "缩放 ", 1., 0.001, 1000.);
    });
    vector(ui, &mut a, "offset", "世界偏移", [0.; 3]);
    vector(ui, &mut a, "rotation", "局部旋转 °", [0.; 3]);
    if a != old {
        patch(m, &ids, |v| {
            for (k, val) in a.as_object().unwrap() {
                if k != "id" && old[k] != *val {
                    v[k] = val.clone();
                }
            }
        });
    }
    if button(ui, "清除所选覆盖")
        && let Some(rows) = m.get_mut("edits").and_then(Value::as_array_mut)
    {
        rows.retain(|v| !ids.contains(&(v["id"].as_u64().unwrap() as usize)));
    }
}
pub(super) fn inspector(ui: &mut Ui, r: &mut Value, edit: &mut Editor, info: Option<Info>) {
    if !r["pattern"].is_object() {
        ui.label("先挑选一个子图案，再设置跟随与编排方式。");
        if button(ui, "选择子图案") {
            edit.part = 3;
        }
        return;
    }
    if !r["pattern"]["motion"].is_object() {
        ui.label("启用后可以让子图案跟随原粒子、排成队形或逐个出发。");
        if button(ui, "启用动态实例") {
            r["pattern"]["motion"] = json!({"attach":"position"});
            edit.focus(0, None);
            edit.local = false;
        }
        return;
    }
    let id = info.as_ref().and_then(|v| v.id);
    if let Some(info) = info {
        ui.colored_label(MINT, info.line);
        if !info.status.is_empty() {
            ui.label(info.status);
        }
    }
    ui.horizontal_wrapped(|ui| {
        hit(ui.selectable_value(&mut edit.local, false, "整组"), "整组");
        if id.is_some() {
            hit(
                ui.selectable_value(&mut edit.local, true, "选中实例"),
                "选中实例",
            );
        }
    });
    ui.small("Alt 点选或框选 · Ctrl 加选 · 双击进入源图案");
    ui.separator();
    let ticks = r["ticks"].as_u64().unwrap_or(5);
    if let Some(id) = id.filter(|_| edit.local) {
        local(ui, &mut r["pattern"]["motion"], edit, id, ticks);
    } else {
        let m = &mut r["pattern"]["motion"];
        ui.strong("附着方式");
        modes(
            ui,
            m,
            "attach",
            "position",
            &[
                ("world", "固定"),
                ("velocity", "惯性"),
                ("position", "跟随位置"),
                ("heading", "沿朝向"),
                ("center", "随质心"),
            ],
        );
        if m["attach"] == "velocity" {
            scalar(ui, r, "inherit", "触发速度倍率 ", 0., -4., 4.);
        } else if m["attach"] != "world" {
            ui.horizontal_wrapped(|ui| {
                number(ui, m, "release", "脱离刻 ", 0, 0, 80);
                scalar(ui, m, "coast", "惯性 ", 1., -4., 4.);
            });
            ui.small("0 为跟随到源结束。惯性设为 0 可在脱离处停留。");
        }
        let m = &mut r["pattern"]["motion"];
        ui.strong("群体编排");
        ui.horizontal_wrapped(|ui| {
            number(ui, m, "copies", "每处 ", 1, 1, 128);
            scalar(ui, m, "spacing", "间距 ", 1., 0., 1000.);
        });
        modes(
            ui,
            m,
            "layout",
            "line",
            &[
                ("line", "直线"),
                ("ring", "圆环"),
                ("arc", "弧线"),
                ("helix", "螺旋"),
            ],
        );
        check(ui, m, "local_layout", "队形随朝向旋转", false);
        modes(
            ui,
            m,
            "order",
            "forward",
            &[
                ("forward", "正序"),
                ("reverse", "逆序"),
                ("outward", "向外"),
                ("together", "齐发"),
            ],
        );
        ui.horizontal_wrapped(|ui| {
            number(ui, m, "stagger", "错峰 ", 0, 0, 80);
            scalar(ui, m, "phase_step", "相位差 ", 0., -32., 32.);
        });
        clock(ui, m);
        ui.horizontal_wrapped(|ui| {
            check(ui, m, "repeat", "循环", false);
            number(ui, m, "seed", "种子 ", 0, 0, u32::MAX as u64);
        });
        ui.collapsing("参数映射", |ui| map_ui(ui, m));
        ui.collapsing("实例预算", |ui| {
            check(ui, m, "keep_shape", "优先保留完整图案", false);
            scalar(ui, m, "min_gap", "最小间距 ", 0., 0., 1000.);
            ui.small("同批逐刻检查中心间距。切到预算页调整全层限额。");
        });
    }
    let c = &mut r["pattern"];
    if let Some(edits) = c["motion"].get_mut("edits").and_then(Value::as_array_mut) {
        let n = edits.iter().filter(|a| a["hidden"] == true).count();
        if n > 0 && ui.button(format!("显示隐藏的 {n} 个实例")).clicked() {
            for a in edits {
                a.as_object_mut().unwrap().remove("hidden");
            }
        }
    }
    if button(ui, "移除实例编排") {
        c.as_object_mut().unwrap().remove("motion");
        if let Some(l) = c["look"].as_object_mut() {
            l.remove("smart");
        }
        edit.local = false;
        edit.focus(0, None);
    }
}
