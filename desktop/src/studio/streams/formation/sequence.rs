//! Select a specific arrival beat for diagnostics. The authored keys are
//! relative offsets shared by every beat, never absolute preview ticks.
use super::*;
use egui::{Align2, FontId, Rect, pos2, vec2};
use mcfx::effect::formation::Stage;

#[derive(Default)]
pub(in crate::studio) struct Editor {
    pub index: usize,
    pub base: bool,
    pub beat: Option<u32>,
    pub ghosts: bool,
    src: usize,
    dst: usize,
    drag: Option<(usize, i32)>,
    tail: Option<i32>,
    exit_drag: Option<i32>,
    pub hold: hold::Panel,
}
fn time(v: &Value) -> i32 {
    v.as_i64().unwrap_or(0) as i32
}
fn duration(k: &Value) -> i32 {
    if k["stay"].is_object() {
        k["stay"]["ticks"].as_i64().unwrap_or(6) as i32
    } else {
        0
    }
}
fn last_tick(k: &Value) -> i32 {
    time(&k["at"]) + duration(k)
}
fn limits(track: &Value, i: usize) -> (i32, i32) {
    let lo = if i == 0 {
        time(&track["start"])
    } else {
        last_tick(&track["keys"][i - 1])
    };
    (
        lo + 1,
        track["keys"][i + 1]["at"].as_i64().unwrap_or(81) as i32 - 1 - duration(&track["keys"][i]),
    )
}
fn title(k: &Value) -> String {
    let shape = match k["pose"]["shape"].as_str() {
        Some("point") => "单点",
        Some("arc") => "圆弧",
        Some("sphere") => "球面",
        Some("helix") => "螺旋",
        Some("petal") => "花瓣",
        Some("path") => "折线",
        Some("layer") => "图层",
        _ => "圆环",
    };
    format!("{:+}  {}", time(&k["at"]), shape)
}
fn add_frame(track: &mut Value, i: usize, at: i32) -> usize {
    let keys = track["keys"].as_array_mut().unwrap();
    let at = at.clamp(-79, 80);
    let pos = keys.partition_point(|k| time(&k["at"]) < at);
    if keys.len() >= 24 {
        return i;
    }
    if pos > 0 && last_tick(&keys[pos - 1]) >= at {
        return pos - 1;
    }
    if keys.get(pos).is_some_and(|k| time(&k["at"]) == at) {
        return pos;
    }
    let mut k = json!({"at":at,"pose":keys[i]["pose"]});
    if keys[i]["offset"].is_array() {
        k["offset"] = keys[i]["offset"].clone();
    }
    keys.insert(pos, k);
    pos
}
impl Studio {
    fn seq(&self) -> &Value {
        &self.doc["emitters"][self.selected]["emission"]["behaviors"][self.channels.behavior]["formation"]
            ["track"]
    }
    pub(in crate::studio) fn sequence_index(&self) -> Option<usize> {
        if self.channels.formation.sequence.base {
            return None;
        }
        let n = self.seq()["keys"].as_array()?.len();
        Some(
            self.channels
                .formation
                .sequence
                .index
                .min(n.checked_sub(1)?),
        )
    }
    pub(in crate::studio) fn sequence_beat(&self) -> Option<u32> {
        let row = &self.doc["emitters"][self.selected];
        let r = self.effect.formation_report(row["id"].as_str()?)?;
        let t = self.channels.formation.sequence.beat.unwrap_or(self.tick);
        r.beats.keys().min_by_key(|v| v.abs_diff(t)).copied()
    }
    pub(in crate::studio) fn sequence_stage(&self, i: usize) -> Option<Stage> {
        let id = self.doc["emitters"][self.selected]["id"].as_str()?;
        self.effect.formation_stage(
            id,
            self.sequence_beat()?,
            i,
            self.channels.formation.spacing,
        )
    }
    fn go_frame(&mut self, i: usize) {
        let due = self.sequence_beat();
        let edit = &mut self.channels.formation.sequence;
        edit.hold.reset_pointer();
        edit.hold.open = self.doc["emitters"][self.selected]["emission"]["behaviors"]
            [self.channels.behavior]["formation"]["track"]["keys"][i]["stay"]
            .is_object();
        edit.hold.departure = self.doc["emitters"][self.selected]["emission"]["behaviors"]
            [self.channels.behavior]["formation"]["track"]["keys"][i]["stay"]["exit"]
            .is_object();
        edit.ghosts = !edit.hold.open;
        edit.index = i;
        edit.base = false;
        edit.beat = due;
        self.channels.grip = 0;
        if let Some(t) = due {
            let at = time(&self.seq()["keys"][i]["at"]);
            let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
            self.jump(t.saturating_add_signed(at).min(last));
        }
    }
    pub(super) fn select_sequence(&mut self, t: u32) {
        // Reopening a copy (or applying a lesson to an older work) should
        // land on the editable exit even when the work has a different ID.
        let exit = self.seq()["keys"]
            .as_array()
            .and_then(|keys| keys.iter().position(|k| k["stay"]["exit"].is_object()));
        let i = exit.unwrap_or(match self.doc["id"].as_str() {
            Some("bow") => 3,
            Some("pearl" | "gleam" | "zephyr") => 1,
            _ => 0,
        });
        let beat = match self.doc["id"].as_str() {
            Some("meteor" | "vesper" | "ever" | "six" | "aster") => 80,
            Some("gleam") => 180,
            Some("zephyr") => 155,
            Some("bow") => 105,
            Some("pearl") => 183,
            _ => t,
        };
        let beat = if exit.is_some() && self.doc["id"] == "gleam" {
            155
        } else {
            beat
        };
        let stay = self.seq()["keys"][i]["stay"].is_object();
        self.channels.formation.sequence = Editor {
            index: i,
            beat: Some(beat),
            ghosts: !stay,
            ..Default::default()
        };
        if let Some(i) = self.sequence_index() {
            self.go_frame(i);
            if stay {
                self.channels.formation.sequence.hold.open = true;
                let tick = match self.doc["id"].as_str() {
                    Some("meteor") => 103,
                    Some("vesper") => 106,
                    Some("zephyr") => 168,
                    Some("ever") if exit.is_some() => 103,
                    Some("six") if exit.is_some() => 106,
                    Some("gleam") if exit.is_some() => 168,
                    _ if exit.is_some() => {
                        let id = self.doc["emitters"][self.selected]["id"].as_str().unwrap();
                        self.sequence_beat()
                            .and_then(|b| self.effect.departure_report(id, b, i))
                            .map_or(self.tick, |r| ((r.start + r.end) / 2).max(0) as u32)
                    }
                    Some("ever") => 97,
                    Some("six") => 98,
                    _ => self.tick,
                };
                self.jump(
                    tick.min(self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1),
                );
            }
        }
    }
    pub(super) fn sequence_controls(&mut self, ui: &mut Ui) {
        let due = self.sequence_beat().unwrap_or(self.tick);
        let row = self.selected;
        let op = self.channels.behavior;
        let f = &mut self.doc["emitters"][row]["emission"]["behaviors"][op]["formation"];
        let Some(keys) = f["track"]["keys"].as_array() else {
            if button(ui, "＋ 连续造型") {
                let mut pose = f.clone();
                pose.as_object_mut().unwrap().retain(|k, _| {
                    matches!(
                        k.as_str(),
                        "shape"
                            | "radius"
                            | "phase"
                            | "tilt"
                            | "yaw"
                            | "roll"
                            | "petals"
                            | "turns"
                            | "height"
                            | "span"
                            | "points"
                            | "layer"
                            | "reverse"
                    )
                });
                let start = if f["direct"] == true {
                    0
                } else {
                    (time(&f["delay"]) + f["expand"].as_i64().unwrap_or(4) as i32).min(74)
                };
                f["track"] = json!({"start":start,"keys":[{"at":start+6,"pose":pose}]});
                self.channels.formation.sequence = Editor {
                    beat: Some(due),
                    ghosts: true,
                    ..Default::default()
                };
                self.go_frame(0);
            }
            return;
        };
        let n = keys.len();
        let ed = &mut self.channels.formation.sequence;
        let i = ed.index.min(n - 1);
        let mut seek = None;
        ui.horizontal(|ui| {
            if ui.selectable_label(ed.base, "基准").clicked() {
                ed.base = true;
            }
            egui::ComboBox::from_id_salt("shape_key")
                .width(ui.available_width() - 5.)
                .selected_text(if ed.base {
                    "选择造型帧".to_owned()
                } else {
                    format!("帧 {}/{}   {}", i + 1, n, title(&keys[i]))
                })
                .show_ui(ui, |ui| {
                    for (j, k) in keys.iter().enumerate() {
                        if ui
                            .selectable_label(
                                i == j && !ed.base,
                                format!("{}    {}", j + 1, title(k)),
                            )
                            .clicked()
                        {
                            seek = Some(j);
                        }
                    }
                });
        });
        let current = time(&keys[i]["at"]);
        let length = duration(&keys[i]);
        let first = time(&keys[0]["at"]);
        let mut start = time(&f["track"]["start"]);
        let (lo, hi) = limits(&f["track"], i);
        let mut at = current;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    egui::DragValue::new(&mut start)
                        .range(-80..=first - 1)
                        .prefix("起点 ")
                        .suffix(" t"),
                )
                .changed()
            {
                f["track"]["start"] = json!(start);
            }
            if !ed.base
                && ui
                    .add(
                        egui::DragValue::new(&mut at)
                            .range(lo..=hi)
                            .prefix("本帧 ")
                            .suffix(" t"),
                    )
                    .changed()
            {
                f["track"]["keys"][i]["at"] = json!(at);
                seek = Some(i);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ed.base {
                if button(ui, "移除连续造型") {
                    f.as_object_mut().unwrap().remove("track");
                }
            } else {
                if i > 0 && button(ui, "上一帧") {
                    seek = Some(i - 1);
                }
                if i + 1 < n && button(ui, "下一帧") {
                    seek = Some(i + 1);
                }
                if n < 24 && current < hi && button(ui, "复制造型") {
                    let dest = if i + 1 == n {
                        (current + 6).min(hi)
                    } else {
                        (current + hi + 1).div_euclid(2)
                    };
                    seek = Some(add_frame(&mut f["track"], i, dest + length));
                }
                if n > 1 && button(ui, "删帧") {
                    f["track"]["keys"].as_array_mut().unwrap().remove(i);
                    seek = Some(i.min(n - 2));
                }
            }
        });
        if let Some(i) = seek {
            self.go_frame(i);
        }
    }

    pub(super) fn sequence_inspector(&mut self, ui: &mut Ui, i: usize) {
        let row = &self.doc["emitters"][self.selected];
        let id = row["id"].as_str().unwrap().to_owned();
        let due = self.sequence_beat();
        let stage = self.sequence_stage(i);
        let mut seek = false;
        let mut locate = None;
        let mut adjust = None;
        if let (Some(r), Some(due), Some(s)) = (self.effect.formation_report(&id), due, &stage) {
            let at = time(&self.seq()["keys"][i]["at"]);
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(MINT, "到达批次");
                egui::ComboBox::from_id_salt("beat44")
                    .selected_text(format!("第 {due} 刻 · {} 点", s.total))
                    .show_ui(ui, |ui| {
                        for (&t, &n) in &r.beats {
                            if ui
                                .selectable_label(t == due, format!("{t} 刻 · {n} 点"))
                                .clicked()
                            {
                                self.channels.formation.sequence.beat = Some(t);
                                seek = true;
                            }
                        }
                    });
            });
            let tick = due as i32 + at;
            ui.colored_label(
                if s.alive + s.relayed == s.total {
                    MINT
                } else {
                    Color32::GOLD
                },
                if s.relayed > 0 {
                    format!(
                        "第 {tick} 刻 · 原轨 {} + 接力 {} / {}",
                        s.alive, s.relayed, s.total
                    )
                } else {
                    format!(
                        "第 {tick} 刻   可达 {} / {}    过早 {}   过晚 {}",
                        s.alive, s.total, s.early, s.late
                    )
                },
            );
            if s.alive < s.total && s.relayed == 0 {
                ui.horizontal_wrapped(|ui| {
                    if let Some(x) = s.recommended.filter(|&v| v != at) {
                        let n = s.coverage.iter().find(|p| p.0 == x).unwrap().1;
                        if button(ui, &format!("改到 {x:+} 刻 · 可达 {n}")) {
                            adjust = Some(x);
                            seek = true;
                        }
                    } else {
                        ui.label("当前区间已最优，可调整邻帧或寿命。");
                    }
                    if button(ui, "定位缺席") {
                        locate = s.first_loss;
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "最快 {:.2} 格/刻 · 近交 {} 对",
                    s.peak, s.crossings
                ))
                .on_hover_text(
                    s.tightest.map_or("本段没有刻间最近点。".to_owned(), |d| {
                        format!("同批粒子在两刻之间的最近距离为 {d:.3} 格。端点重叠请看密度。")
                    }),
                );
                if button(ui, "定位最快") {
                    locate = s.fastest;
                }
            });
            if s.limited {
                ui.label("近交和连线取前 128 点。");
            }
            ui.small("改动会作用于所有批次。红色表示赶不上本帧。");
        } else {
            ui.colored_label(Color32::GOLD, "当前没有可到达的粒子，请检查路径时长。");
        }
        let opts = &mut self.channels.formation;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut opts.sequence.ghosts, "前后轮廓");
            ui.checkbox(&mut opts.links, "对应线");
            ui.checkbox(&mut opts.heat, "密度");
            ui.add(
                egui::DragValue::new(&mut opts.spacing)
                    .speed(0.005)
                    .range(0.001..=10.)
                    .prefix("近距 "),
            );
        });
        ui.separator();
        let k = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"]
            [self.channels.behavior]["formation"]["track"]["keys"][i];
        if let Some(at) = adjust {
            k["at"] = json!(at);
        }
        ui.colored_label(MINT, "位置对应 · 上一帧到本帧");
        pick(
            ui,
            k,
            "mapping",
            "order",
            &[
                ("order", "原序"),
                ("shortest", "最短路程"),
                ("contour", "轮廓"),
                ("lifetime", "寿命优先"),
                ("manual", "手动"),
            ],
        );
        let map = k["mapping"].as_str().unwrap_or("order");
        if map == "manual" {
            let max = stage
                .as_ref()
                .and_then(|s| s.links.first())
                .map_or(16384, |l| l.count);
            let ed = &mut opts.sequence;
            let mut src = (ed.src + 1).min(max);
            let mut dst = (ed.dst + 1).min(max);
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::DragValue::new(&mut src).prefix("从 ").range(1..=max));
                ui.add(egui::DragValue::new(&mut dst).prefix("至 ").range(1..=max));
                ed.src = src - 1;
                ed.dst = dst - 1;
                if button(ui, "配对") {
                    let mut list = k["pins"].as_array().cloned().unwrap_or_default();
                    list.retain(|p| p[0] != ed.src && p[1] != ed.dst);
                    if list.len() < 512 {
                        list.push(json!([ed.src, ed.dst]));
                        k["pins"] = json!(list);
                        opts.links = true;
                    } else {
                        self.message = "最多手动指定 512 对".into();
                    }
                }
            });
            ui.small("按上一帧和本帧的位置编号配对。点击已有配对取消。");
            if let Some(pins) = k.get_mut("pins").and_then(Value::as_array_mut) {
                ui.horizontal_wrapped(|ui| {
                    pins.retain(|p| {
                        !button(ui, &format!("{} 至 {} ×", time(&p[0]) + 1, time(&p[1]) + 1))
                    });
                });
            }
        } else if map == "shortest" {
            ui.small("最小化整组总路程，每组上限 96 个位置。");
        }
        ui.colored_label(MINT, "过渡");
        pick(
            ui,
            k,
            "motion",
            "line",
            &[
                ("line", "直线"),
                ("curve", "弧线"),
                ("spiral", "旋转"),
                ("outline", "沿轮廓"),
                ("radial", "向外扩散"),
                ("wave", "逐点波动"),
                ("random", "随机错峰"),
            ],
        );
        match k["motion"].as_str() {
            Some("curve" | "spiral" | "outline") => {
                scalar(ui, k, "amount", "幅度 ", 1., -32.0..=32., 0.01)
            }
            Some("radial" | "wave" | "random") => {
                scalar(ui, k, "stagger", "错峰比例 ", 0.45, 0.0..=0.95, 0.005)
            }
            _ => {}
        }
        pick(
            ui,
            k,
            "ease",
            "smooth",
            &[
                ("linear", "匀速"),
                ("smooth", "平滑"),
                ("in", "渐快"),
                ("out", "渐慢"),
            ],
        );
        ui.label("相对引导终点的偏移");
        let mut xyz = [0.; 3];
        for (i, x) in xyz.iter_mut().enumerate() {
            *x = k["offset"][i].as_f64().unwrap_or(0.);
        }
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["X ", "Y ", "Z "].iter().enumerate() {
                if ui
                    .add(
                        egui::DragValue::new(&mut xyz[i])
                            .range(-1000.0..=1000.)
                            .speed(0.01)
                            .prefix(*label),
                    )
                    .changed()
                {
                    k["offset"] = json!(xyz);
                }
            }
        });
        if seek {
            self.go_frame(i);
        }
        if let Some((b, n, t)) = locate {
            self.channels.pinned = Some((id, b, n));
            self.jump(t);
        }
    }

    pub(super) fn sequence_chart(&mut self, ui: &mut Ui, bounds: Rect, i: usize) {
        let Some(due) = self.sequence_beat() else {
            return;
        };
        let stage = self.sequence_stage(i);
        let track = &self.doc["emitters"][self.selected]["emission"]["behaviors"]
            [self.channels.behavior]["formation"]["track"];
        let keys = track["keys"].as_array().unwrap();
        let start = time(&track["start"]);
        let (lo, hi) = limits(track, i);
        let end = last_tick(keys.last().unwrap());
        let exit = &keys[i]["stay"]["exit"];
        let free = exit.is_object() && i + 1 == keys.len();
        let len = exit["ticks"].as_i64().unwrap_or(8) as i32;
        let preview = self.channels.formation.sequence.exit_drag.unwrap_or(len);
        let report = exit
            .is_object()
            .then(|| {
                self.effect.departure_report(
                    self.doc["emitters"][self.selected]["id"].as_str()?,
                    due,
                    i,
                )
            })
            .flatten();
        let extent = if free { end + len } else { end };
        let chart = Rect::from_min_max(bounds.min + vec2(10., 26.), bounds.max - vec2(10., 24.));
        let (left, right) = (
            (start.min(0) - 4).max(-80),
            (extent.max(0) + 10).min(if free { 164 } else { 80 }),
        );
        let x = |at: i32| chart.left() + (at - left) as f32 * chart.width() / (right - left) as f32;
        let painter = ui.painter_at(bounds);
        painter.rect_filled(chart, 3, Color32::from_rgb(20, 35, 53));
        let label = |pos, text: String, color| {
            painter.text(
                pos,
                Align2::LEFT_TOP,
                text,
                FontId::proportional(13.),
                color,
            );
        };
        let drag = self.channels.formation.sequence.drag;
        let current = drag.map_or(time(&keys[i]["at"]), |x| x.1);
        let first = time(&keys[i]["at"]);
        let max_hold = (hi + duration(&keys[i]) - first).min(80);
        let span = self
            .channels
            .formation
            .sequence
            .tail
            .unwrap_or(duration(&keys[i]));
        label(
            bounds.min + vec2(7., 4.),
            if span > 0 {
                format!("到达 {due}    {current:+} 刻    驻留 {span} 刻")
            } else if bounds.width() < 195. {
                format!("到达 {due}    {current:+} 刻")
            } else if bounds.width() < 302. {
                format!("到达 {due}   {current:+} 刻   ·   青柱为可达人数")
            } else {
                format!("连续造型    到达 {due}    {current:+} 刻    •    青色为可达人数")
            },
            MINT,
        );
        if let Some(s) = stage {
            let width = (x(1) - x(0)).min(9.);
            for (t, n) in s.coverage {
                if t < left || t > right {
                    continue;
                }
                painter.vline(
                    x(t),
                    chart.bottom() - chart.height() * n as f32 / s.total as f32..=chart.bottom(),
                    (width, MINT.gamma_multiply(0.28)),
                );
            }
        }
        painter.vline(x(0), chart.y_range(), (1., Color32::GOLD));
        let playhead = self.tick as i32 - due as i32;
        if (left..=right).contains(&playhead) {
            painter.vline(x(playhead), chart.y_range(), (1.5, Color32::WHITE));
        }
        let q = |at: i32| pos2(x(at), chart.center().y);
        painter.line_segment([q(start), q(end)], (1.5, Color32::LIGHT_BLUE));
        painter.circle_filled(q(start), 4., Color32::LIGHT_BLUE);
        let points: Vec<_> = keys.iter().map(|k| q(time(&k["at"]))).collect();
        let tab = |t| q(t) + vec2(0., -14.);
        let grip = tab(first + span);
        let track_y = chart.center().y + 14.;
        let tail = |t| pos2(x(t), track_y);
        let stop = tail((end + preview).min(right));
        if let Some(r) = report {
            let purple = Color32::from_rgb(201, 155, 255);
            let last = if free {
                end + preview
            } else {
                r.end - due as i32
            };
            painter.line_segment(
                [tail(first + span), tail(last.min(right))],
                (3., purple.gamma_multiply(0.45)),
            );
            for (t, n, gap) in r.coverage {
                let at = t as i32 - due as i32;
                if at > last {
                    break;
                }
                let c = if gap > 0 || n == 0 {
                    Color32::LIGHT_RED
                } else {
                    purple
                };
                painter.line_segment([tail(at - 1), tail(at)], (4., c));
            }
            if free {
                painter.circle_filled(stop, 5.5, purple);
                #[cfg(test)]
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("exit46-end"), stop));
            }
        }
        for (j, k) in keys.iter().enumerate() {
            let start = drag.filter(|d| d.0 == j).map_or(time(&k["at"]), |d| d.1);
            let len = if j == i { span } else { duration(k) };
            let color = if j == i {
                Color32::GOLD
            } else {
                Color32::LIGHT_BLUE
            };
            if len > 0 {
                painter.line_segment([q(start), q(start + len)], (6., color.gamma_multiply(0.78)));
            }
            if j == i && max_hold > 0 {
                painter.line_segment([q(start + len), tab(start + len)], (1.5, color));
                painter.rect_filled(
                    Rect::from_center_size(tab(start + len), vec2(10., 9.)),
                    2.,
                    color,
                );
            }
        }
        for (j, &pos) in points.iter().enumerate() {
            let p = drag.filter(|d| d.0 == j).map_or(pos, |d| q(d.1));
            let c = if j == i {
                Color32::GOLD
            } else {
                Color32::WHITE
            };
            painter.add(egui::Shape::convex_polygon(
                vec![
                    p - vec2(6., 0.),
                    p - vec2(0., 7.),
                    p + vec2(6., 0.),
                    p + vec2(0., 7.),
                ],
                c,
                egui::Stroke::NONE,
            ));
        }
        label(
            pos2(chart.left(), chart.bottom() + 4.),
            if free {
                format!("紫点拖动离场 · {preview} 刻")
            } else if exit.is_object() {
                "紫线为接力 · 红色为缺口".into()
            } else if bounds.width() < 194. {
                format!("{left:+}  双击加帧  {right:+}")
            } else if bounds.width() < 320. {
                format!("{left:+}   拖动改时刻 · 双击加帧   {right:+}")
            } else {
                format!("{left:+}   菱形调时刻 · 方块拉驻留 · 双击加帧   {right:+}")
            },
            Color32::LIGHT_GRAY,
        );
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("sequence44-points"), points.clone()));
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("hold45-end"), grip));
        let action = ui.interact(
            chart,
            ui.id().with("formation-key-chart"),
            egui::Sense::click_and_drag(),
        );
        let near = |p: egui::Pos2| {
            points
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))
                .filter(|(_, q)| q.distance(p) < 11.)
                .map(|(j, _)| j)
        };
        let at = |p: egui::Pos2| {
            (left + ((p.x - chart.left()) / chart.width() * (right - left) as f32).round() as i32)
                .clamp(left, right)
        };
        if ui.input(|v| v.key_pressed(egui::Key::Escape)) {
            self.channels.formation.sequence.drag = None;
            self.channels.formation.sequence.tail = None;
            self.channels.formation.sequence.exit_drag = None;
            return;
        }
        if free
            && action.drag_started()
            && ui
                .input(|v| v.pointer.press_origin())
                .is_some_and(|p| p.distance(stop) < 10.)
        {
            self.running = false;
            self.channels.formation.sequence.exit_drag = Some(len);
        }
        if free && let Some(mut ticks) = self.channels.formation.sequence.exit_drag {
            if let Some(p) = action.interact_pointer_pos() {
                let dt = (p.x - x(end)) / (x(1) - x(0));
                ticks = (dt.round() as i32).clamp(1, 80);
            }
            if action.drag_stopped() {
                self.channels.formation.sequence.exit_drag = None;
                self.doc["emitters"][self.selected]["emission"]["behaviors"]
                    [self.channels.behavior]["formation"]["track"]["keys"][i]["stay"]["exit"]["ticks"] =
                    json!(ticks);
                self.finish_edit();
                let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
                self.jump(due.saturating_add_signed(end + ticks).min(last));
            } else {
                self.channels.formation.sequence.exit_drag = Some(ticks);
            }
            return;
        }
        if max_hold > 0
            && action.drag_started()
            && ui
                .input(|v| v.pointer.press_origin())
                .is_some_and(|p| p.distance(grip) <= 10.)
        {
            self.running = false;
            self.channels.formation.sequence.tail = Some(span);
        }
        if let Some(mut ticks) = self.channels.formation.sequence.tail {
            if let Some(p) = action.interact_pointer_pos() {
                ticks = (at(p) - first).clamp(1, max_hold);
            }
            if action.drag_stopped() {
                self.channels.formation.sequence.tail = None;
                self.resize_stay(i, ticks);
                self.finish_edit();
                let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
                self.jump(due.saturating_add_signed(first + ticks).min(last));
            } else {
                self.channels.formation.sequence.tail = Some(ticks);
            }
            return;
        }
        if action.drag_started()
            && let Some(j) = ui.input(|v| v.pointer.press_origin()).and_then(near)
        {
            self.channels.formation.sequence.drag = Some((j, time(&keys[j]["at"])));
        }
        if let Some(p) = action.interact_pointer_pos() {
            if action.clicked() {
                if exit.is_object() && (p.y - track_y).abs() < 6. && at(p) >= first + span {
                    let panel = &mut self.channels.formation.sequence.hold;
                    panel.open = true;
                    panel.departure = true;
                    panel.reset_pointer();
                    self.jump(
                        due.saturating_add_signed(at(p)).min(
                            self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1,
                        ),
                    );
                } else if let Some(j) = near(p) {
                    self.go_frame(j);
                } else if action.double_clicked() && at(p) > start && points.len() < 24 {
                    let track = &mut self.doc["emitters"][self.selected]["emission"]["behaviors"]
                        [self.channels.behavior]["formation"]["track"];
                    let j = add_frame(track, i, at(p));
                    self.finish_edit();
                    self.go_frame(j);
                } else {
                    let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
                    self.jump(due.saturating_add_signed(at(p)).min(last));
                }
            } else if action.dragged()
                && let Some((j, _)) = self.channels.formation.sequence.drag
                && j < points.len()
            {
                let (lo, hi) = if j == i {
                    (lo, hi)
                } else {
                    limits(self.seq(), j)
                };
                self.channels.formation.sequence.drag = Some((j, at(p).clamp(lo, hi)));
            }
        }
        if action.drag_stopped()
            && let Some((j, t)) = self.channels.formation.sequence.drag.take()
            && j < points.len()
        {
            let (lo, hi) = limits(self.seq(), j);
            self.doc["emitters"][self.selected]["emission"]["behaviors"][self.channels.behavior]
                ["formation"]["track"]["keys"][j]["at"] = json!(t.clamp(lo, hi));
            self.finish_edit();
            self.go_frame(j);
        }
    }
}
