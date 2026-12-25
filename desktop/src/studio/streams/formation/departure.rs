//! Departure edits the outgoing interval. Budget and trajectory overlays use
//! the very same tick samples as the pack, including unfunded positions.
use super::*;
use crate::studio::assembly::hit;
use mcfx::effect::formation::{DepartureReport, HoldReport};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn paint(x: &mut Value, slots: &BTreeSet<usize>, delay: f64, delta: [f64; 3]) {
    let mut marks: BTreeMap<usize, Value> = x["marks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| (p["index"].as_u64().unwrap_or(0) as usize, p.clone()))
        .collect();
    for &index in slots {
        marks.insert(index, json!({"index":index,"delay":delay,"delta":delta}));
    }
    x["marks"] = json!(marks.into_values().collect::<Vec<_>>());
}
fn vector(ui: &mut Ui, name: &str, val: &mut [f64; 3]) -> bool {
    let mut changed = false;
    ui.push_id(name, |ui| {
        ui.small(name);
        ui.horizontal_wrapped(|ui| {
            for (axis, v) in ["X ", "Y ", "Z "].iter().zip(val) {
                changed |= ui
                    .add(
                        egui::DragValue::new(v)
                            .range(-100.0..=100.)
                            .speed(0.01)
                            .prefix(*axis)
                            .max_decimals(2),
                    )
                    .changed();
            }
        });
    });
    changed
}
fn paths(ui: &mut Ui, x: &mut Value, linked: bool) {
    ui.horizontal_wrapped(|ui| {
        for (mode, text) in [
            ("target", "接续"),
            ("fade", "消散"),
            ("radial", "扩散"),
            ("gravity", "坠落"),
            ("tangent", "切线"),
            ("spiral", "回旋"),
            ("wind", "乘风"),
            ("path", "曲线"),
        ] {
            let selected = x["mode"].as_str().unwrap_or("target") == mode;
            if hit(ui.selectable_label(selected, text), text) && !selected {
                // Preset the motion only. Keep hand-painted marks, thinning and colors.
                let (travel, spin, drift, bend) = match mode {
                    "gravity" => (1.8, -18., [0.4, 0., 0.], [0., 0.37, 0.]),
                    "tangent" => (1.52, 0., [0.; 3], [0., 0.12, 0.]),
                    "spiral" => (0.92, 133., [0.; 3], [0., 0.4, 0.]),
                    "radial" => (1.25, 0., [0.; 3], [0.; 3]),
                    "wind" => (0.6, 0., [1.8, 0.95, 0.], [0., 0.45, 0.36]),
                    "path" => (0., 0., [1.8, 0.2, 0.], [0., 1., 0.42]),
                    _ => (0., 0., [0.; 3], [0.; 3]),
                };
                x["mode"] = json!(mode);
                x["travel"] = json!(travel);
                x["spin"] = json!(spin);
                x["drift"] = json!(drift);
                x["bend"] = json!(bend);
                if mode == "fade" {
                    x["fade"] = json!(x["ticks"].as_u64().unwrap_or(8));
                    x["inherit"] = json!(0.);
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if !matches!(x["mode"].as_str(), None | Some("target" | "fade" | "path")) {
            scalar(ui, x, "travel", "幅度 ", 1., -100.0..=100., 0.01);
        }
        scalar(ui, x, "spin", "旋转 ° ", 0., -1440.0..=1440., 1.);
        scalar(ui, x, "inherit", "惯性 ", 0., -4.0..=4., 0.01);
    });
    pick(
        ui,
        x,
        "order",
        "slot",
        &[("slot", "逐点"), ("petal", "逐瓣"), ("random", "随机")],
    );
    scalar(ui, x, "stagger", "延迟比例 ", 0., 0.0..=0.95, 0.01);
    for (key, text) in [
        (
            "drift",
            if linked {
                "沿途偏移"
            } else {
                "终点偏移"
            },
        ),
        ("bend", "中段弯曲"),
    ] {
        let mut val = serde_json::from_value(x[key].clone()).unwrap_or_default();
        if vector(ui, text, &mut val) {
            x[key] = json!(val);
        }
    }
}
fn looks(ui: &mut Ui, x: &mut Value, shared: bool) {
    ui.small("从驻留末刻接色，随离场进度平滑过渡。");
    ui.horizontal_wrapped(|ui| {
        hold::palette(ui, x, "middle_color", "中段色", [1., 0.72, 0.25]);
        scalar(ui, x, "middle_size", "大小 ", 0.5, 0.01..=4., 0.01);
    });
    if shared {
        ui.label("下个驻留决定终点色和大小。");
    } else {
        ui.horizontal_wrapped(|ui| {
            hold::palette(ui, x, "end_color", "收尾色", [1., 0.38, 0.12]);
            scalar(ui, x, "end_size", "大小 ", 0.3, 0.01..=4., 0.01);
        });
        integer(ui, x, "fade", "末段淡出 ", 0, 0, 80);
    }
    ui.horizontal_wrapped(|ui| {
        for (label, fields) in [
            ("直达末色", vec!["middle_color", "middle_size"]),
            ("继承原色", vec!["middle_color", "end_color"]),
            ("继承原尺寸", vec!["middle_size", "end_size"]),
        ] {
            if button(ui, label) {
                for field in fields {
                    x.as_object_mut().unwrap().remove(field);
                }
            }
        }
    });
    ui.small("缩小新发射的彩尘，已发出的余辉由游戏决定。");
}
impl Studio {
    pub(super) fn departure_panel(
        &mut self,
        ui: &mut Ui,
        i: usize,
        hold: &HoldReport,
        r: Option<&DepartureReport>,
    ) {
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let op = self.channels.behavior;
        let keys = &self.doc["emitters"][self.selected]["emission"]["behaviors"][op]["formation"]["track"]
            ["keys"];
        let next = keys[i + 1].is_object();
        let shared = keys
            .as_array()
            .unwrap()
            .iter()
            .skip(i + 1)
            .any(|k| k["stay"].is_object());
        let h = &keys[i]["stay"];
        if !h["exit"].is_object() {
            ui.label(if next {
                "按已有对应关系接到后续造型。"
            } else {
                "从最后一帧向外延伸一段新动作。"
            });
            if button(ui, "＋ 离场接力") {
                let h = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"][op]["formation"]
                    ["track"]["keys"][i]["stay"];
                let fade = h["fade"].as_u64().unwrap_or(0).max(2);
                h["exit"] = if next {
                    json!({"mode":"target","fade":fade})
                } else {
                    json!({"mode":"gravity","ticks":9,"fade":fade,"travel":1.4,"bend":[0,0.36,0]})
                };
                self.finish_edit();
                self.jump(((hold.end + 1).max(0) as u32).min(last));
            }
            ui.small("接力沿用驻留的轮廓、优先级和装饰层。自然模式只移动尚未消散的原轨迹。");
            return;
        }
        let Some(r) = r else { return };
        let donor = h["donor"].as_str().unwrap_or("");
        let pool = self.effect.stay_transfer(donor, self.tick);
        let mut seek = None;
        let panel = &mut self.channels.formation.sequence.hold;
        let now = r.coverage.iter().find(|p| p.0 == self.tick);
        if r.end < r.start {
            ui.colored_label(Color32::LIGHT_RED, "作品已结束，前移驻留或延长时间轴。");
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    MINT,
                    format!("{}–{} 刻 · 末刻 {} 点", r.start, r.end, r.reached),
                );
                if button(ui, "离场起") {
                    seek = Some(r.start);
                }
                if button(ui, "离场末") {
                    seek = Some(r.end);
                }
            });
        }
        if let Some(t) = r.first_gap.into_iter().chain(r.first_silent).min() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    format!("缺 {} 点 · 空 {} 刻", r.missing, r.silent),
                );
                if button(ui, &format!("定位 {t}")) {
                    seek = Some(t as i32);
                }
            });
            if let Some(t) = r.last_full {
                ui.small(format!("连续覆盖至 {t} 刻。减少保留点或前移目标。"));
            }
        }
        if r.clipped > 0 {
            ui.colored_label(Color32::LIGHT_RED, format!("超出作品 {} 刻", r.clipped));
        }
        if r.compressed > 0 {
            ui.colored_label(
                Color32::GOLD,
                format!(
                    "缩短 {} 刻 · 额度 {} / 片尾 {}",
                    r.compressed,
                    r.budget_cut,
                    r.compressed - r.budget_cut
                ),
            );
        }
        if let Some(&(_, n, missing)) = now {
            ui.label(format!("本批 {n} 点 · 缺 {missing} · 峰值接力 {}", r.peak));
        }
        if h["mode"].as_str().unwrap_or("natural") == "natural"
            || (donor.is_empty() && h["extra"].as_u64().unwrap_or(0) == 0)
        {
            ui.colored_label(
                Color32::GOLD,
                "当前仅靠原轨迹。到「驻留与接力」选轮廓和装饰层。",
            );
        }
        if let Some((lent, remain)) = pool {
            ui.small(format!("本刻共调配 {lent} 点 · 装饰层余 {remain}"));
        }
        ui.horizontal_wrapped(|ui| {
            for (j, label) in ["运动", "外观", "调配", "局部"].into_iter().enumerate() {
                if hit(ui.selectable_label(panel.part == j, label), label) {
                    panel.part = j;
                    panel.reset_pointer();
                }
            }
        });
        if panel.part == 2 {
            let id = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
            if let Some(info) = self.effect.formation_report(id) {
                ui.collapsing(format!("检查全部 {} 批", info.beats.len()), |ui| {
                    let mut issues = 0;
                    let mut shortened = 0;
                    let mut extra = 0;
                    for &beat in info.beats.keys() {
                        let Some(q) = self.effect.departure_report(id, beat, i) else {
                            continue;
                        };
                        extra += q.extra;
                        let fail = q.missing + q.silent + q.clipped > 0 || q.reached == 0;
                        issues += usize::from(fail);
                        shortened += usize::from(q.compressed > 0);
                        if fail || q.compressed > 0 {
                            ui.horizontal_wrapped(|ui| {
                                if button(ui, &format!("到达 {beat}")) {
                                    self.channels.formation.sequence.beat = Some(beat);
                                    seek = Some(
                                        q.first_gap
                                            .into_iter()
                                            .chain(q.first_silent)
                                            .min()
                                            .map_or(q.end, |t| t as i32),
                                    );
                                }
                                if fail {
                                    ui.colored_label(
                                        Color32::LIGHT_RED,
                                        format!(
                                            "缺 {} · 空 {} · 超出 {}",
                                            q.missing, q.silent, q.clipped
                                        ),
                                    );
                                } else {
                                    ui.colored_label(
                                        Color32::GOLD,
                                        format!("缩短 {} 刻 · 末刻 {}", q.compressed, q.end),
                                    );
                                }
                            });
                        }
                    }
                    ui.label(format!(
                        "需检查 {issues} 批 · 缩短 {shortened} 批 · 新增 {extra} 点"
                    ));
                });
            }
        }
        let h = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"][op]["formation"]
            ["track"]["keys"][i]["stay"];
        let original = h["points"].as_u64().unwrap_or(12);
        let x = &mut h["exit"];
        ui.separator();
        match panel.part {
            0 => {
                if next {
                    ui.small("跟随下一帧 · 拖菱形改时长，拖弯曲手柄改路线");
                } else {
                    integer(ui, x, "ticks", "离场时长 ", 8, 1, 80);
                }
                paths(ui, x, next);
            }
            1 => looks(ui, x, shared),
            2 => {
                ui.label(format!("本批调配 {} 次 · 额外新增 {}", r.borrowed, r.extra));
                if !next {
                    let mut fit = x["fit"].as_bool().unwrap_or(true);
                    if ui.checkbox(&mut fit, "按预算与片尾缩短离场").changed() {
                        x["fit"] = json!(fit);
                    }
                }
                let mut thin = x["end_points"].is_number();
                if ui.checkbox(&mut thin, "逐级减少接力位置").changed() {
                    if thin {
                        x["end_points"] = json!((hold.protected as u64 / 3).max(1));
                    } else {
                        x.as_object_mut().unwrap().remove("end_points");
                    }
                }
                if thin {
                    ui.horizontal_wrapped(|ui| {
                        integer(ui, x, "end_points", "末段保留 ", original, 0, 16384);
                        integer(ui, x, "steps", "分级 ", 3, 2, 32);
                    });
                }
                ui.small("沿用驻留的优先级。末段保留数只限制补点，原轨迹仍会播放。");
                if button(ui, "回到额度设置") {
                    panel.departure = false;
                }
            }
            _ => {
                ui.horizontal_wrapped(|ui| {
                    for (k, label) in ["拖动花尖", "框选离场", "延迟笔刷"].iter().enumerate()
                    {
                        if hit(ui.selectable_label(panel.tool == k, *label), label) {
                            panel.reset_pointer();
                            panel.tool = k;
                            panel.show = true;
                            self.running = false;
                            self.editor.observe = false;
                            if k > 0 {
                                seek = Some(hold.end);
                            }
                        }
                    }
                });
                if panel.tool > 0 {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut panel.delay)
                                .speed(0.01)
                                .range(0.0..=0.95)
                                .prefix("延迟 "),
                        );
                        if panel.tool == 2 {
                            ui.add(
                                egui::DragValue::new(&mut panel.radius)
                                    .range(3.0..=100.)
                                    .prefix("半径 "),
                            );
                        }
                    });
                    vector(ui, "局部偏移", &mut panel.drift);
                    ui.small("在高亮点上绘制，松开生效。0.5 表示晚半段起动。");
                } else {
                    ui.small("拖动小圆点，单独调整这条轨迹。重叠时先转动视角。");
                }
                ui.label(format!(
                    "已调整 {} 个位置",
                    x["marks"].as_array().map_or(0, Vec::len)
                ));
                if button(ui, "清除局部调整") {
                    x.as_object_mut().unwrap().remove("marks");
                }
            }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut panel.paths, "运动线");
            ui.checkbox(&mut panel.show, "标记");
            if button(ui, "移除离场") {
                h.as_object_mut().unwrap().remove("exit");
                panel.reset_pointer();
                panel.departure = false;
            }
        });
        if let Some(t) = seek {
            self.jump(t.clamp(0, last as i32) as u32);
        }
    }
}
