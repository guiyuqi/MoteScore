//! The response is the shared animation. Per-hit edits are keyed by a path
//! segment rather than row number. No edit is created by selecting an instance.
use super::*;
use mcfx::effect::{
    contact::independent::InstanceEdit,
    ride::{Instance, Repeat, Socket},
};

pub(super) fn edit_for<'a>(batch: &'a mut Repeat, key: &str) -> &'a mut InstanceEdit {
    let index = batch
        .edits
        .iter()
        .position(|e| e.key == key)
        .unwrap_or_else(|| {
            batch.edits.push(InstanceEdit {
                key: key.into(),
                ..Default::default()
            });
            batch.edits.len() - 1
        });
    &mut batch.edits[index]
}

fn attachment(ui: &mut Ui, d: &Value, r: &Track, s: &mut Socket) {
    let mut names = vec![(String::new(), "轨迹中心".into())];
    names.extend(
        options(d, "emitters")
            .into_iter()
            .filter(|(id, _)| r.members.iter().any(|m| m.layer == *id)),
    );
    let mut member = s.layer.clone().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("跟随");
        if select(ui, "socket_member", &mut member, &names) {
            *s = Socket {
                layer: (!member.is_empty()).then_some(member.clone()),
                ..Default::default()
            };
        }
    });
    if let Some(e) = d["emitters"]
        .as_array()
        .and_then(|rows| rows.iter().find(|v| v["id"] == member))
    {
        let source = &e["source"];
        match source["kind"].as_str() {
            Some("ink_stroke") => {
                let mut on = s.arc.is_some();
                if ui.checkbox(&mut on, "沿笔触取点").changed() {
                    s.arc = on.then_some(0.5);
                }
                if let Some(p) = &mut s.arc {
                    ui.add(egui::Slider::new(p, 0.0..=1.).text("弧长"));
                }
            }
            Some("surface") => {
                let mut on = s.uv.is_some();
                if ui.checkbox(&mut on, "绑定独立曲面").changed() {
                    s.uv = on.then_some([0.5; 2]);
                }
                if let Some([u, v]) = &mut s.uv {
                    ui.add(egui::Slider::new(u, 0.0..=1.).text("U"));
                    ui.add(egui::Slider::new(v, 0.0..=1.).text("V"));
                }
            }
            Some("skeleton") => {
                let count = source["settings"]["joints"].as_array().map_or(0, Vec::len);
                let mut on = s.joint.is_some();
                if ui.checkbox(&mut on, "绑定骨架关节").changed() {
                    s.joint = on.then_some(0);
                }
                if let Some(j) = &mut s.joint {
                    ui.add(
                        DragValue::new(j)
                            .range(0..=count.saturating_sub(1))
                            .prefix("关节 #"),
                    );
                }
            }
            _ => {
                if let Some(points) = source["points"].as_array().filter(|l| !l.is_empty()) {
                    ui.horizontal(|ui| {
                        for (title, i) in [("取首点", 0), ("取尾点", points.len() - 1)] {
                            if ui.small_button(title).clicked()
                                && let Ok(p) = serde_json::from_value(points[i]["position"].clone())
                            {
                                s.offset = p;
                            }
                        }
                    });
                }
            }
        }
    }
    ui.label("局部偏移");
    vector(ui, &mut s.offset);
    if ui.small_button("清空偏移").clicked() {
        s.offset = [0.; 3];
    }
}

fn profile(ui: &mut Ui, r: &mut Repeat, can_tint: bool) {
    let choices = [
        ("speed", "速度"),
        ("vertical", "垂直速度"),
        ("horizontal", "水平速度"),
        ("angle", "入射角"),
        ("order", "触发次序"),
    ];
    ui.horizontal(|ui| {
        ui.label("来源");
        let rows = choices.map(|(id, s)| (id.to_owned(), s.to_owned()));
        select(ui, "mapping", &mut r.input, &rows);
    });
    ui.horizontal(|ui| {
        ui.label("影响");
        let rows = [
            ("scale", "整体造型"),
            ("height", "水花高度"),
            ("stretch", "沿 X 拉伸"),
            ("size", "颗粒尺寸"),
        ]
        .map(|(id, s)| (id.to_owned(), s.to_owned()));
        select(ui, "channel", &mut r.channel, &rows);
    });
    ui.add_enabled(
        can_tint,
        egui::Slider::new(&mut r.inherit_color, 0.0..=1.0).text("继承颜色"),
    )
    .on_hover_text("选择一个成员挂点后，从该图层在触发瞬间取色");
    ui.checkbox(&mut r.heading, "随水平运动方向旋转");
    if r.curve.is_empty() {
        if ui.button("启用尺寸映射").clicked() {
            let max = match r.input.as_str() {
                "angle" => 90.,
                "order" => 3.,
                _ => 0.2,
            };
            r.curve = vec![[0., 0.5], [max, 1.5]];
        }
        return;
    }
    ui.label("输入值 · 输出倍率");
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 83.), egui::Sense::hover());
    let draw = ui.painter_at(rect);
    draw.rect_filled(rect, 3., super::super::INK);
    let max_x = r.curve.last().unwrap()[0].max(0.001) as f32;
    let max_y = r.curve.iter().map(|p| p[1] as f32).fold(1., f32::max) * 1.2;
    let p: Vec<_> = r
        .curve
        .iter()
        .map(|[x, y]| {
            rect.left_bottom()
                + egui::vec2(
                    6. + *x as f32 / max_x * (rect.width() - 12.),
                    -5. - *y as f32 / max_y * (rect.height() - 10.),
                )
        })
        .collect();
    let normal_y = rect.bottom() - 5. - (rect.height() - 10.) / max_y;
    draw.hline(rect.x_range(), normal_y, (1., DIM.gamma_multiply(0.28)));
    for (i, &v) in p.iter().enumerate() {
        let dot = ui.interact(
            egui::Rect::from_center_size(v, egui::vec2(13., 13.)),
            ui.id().with(("gain_knot", i)),
            egui::Sense::drag(),
        );
        draw.circle_filled(
            v,
            if dot.hovered() || dot.dragged() {
                5.
            } else {
                3.5
            },
            MINT,
        );
        if dot.dragged() {
            let delta = dot.drag_delta();
            let left = if i == 0 {
                0.
            } else {
                r.curve[i - 1][0] + 0.00001
            };
            let right = r.curve.get(i + 1).map_or(1e6, |p| p[0] - 0.00001);
            let [x, y] = &mut r.curve[i];
            *x = (*x + f64::from(delta.x * max_x / (rect.width() - 12.).max(1.)))
                .clamp(left.min(*x), right.max(*x));
            *y = (*y - f64::from(delta.y * max_y / (rect.height() - 10.))).clamp(0.01, 16.);
        }
        dot.on_hover_text(format!(
            "输入 {:.4} · 输出 {:.2}×  拖动改映射",
            r.curve[i][0], r.curve[i][1]
        ));
    }
    draw.add(egui::Shape::line(p, (1.5, MINT)));
    let mut remove = None;
    let total = r.curve.len();
    for i in 0..total {
        let low = if i == 0 {
            0.
        } else {
            r.curve[i - 1][0] + 0.00001
        };
        let high = r.curve.get(i + 1).map_or(1e6, |p| p[0] - 0.00001);
        let [x, y] = &mut r.curve[i];
        let bounds = low.min(*x)..=high.max(*x);
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.add(DragValue::new(x).speed(0.001).range(bounds).max_decimals(5));
                ui.label("倍率");
                ui.add(DragValue::new(y).speed(0.01).range(0.01..=16.).suffix(" ×"));
                if total > 2 && ui.small_button("删").clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        r.curve.remove(i);
    }
    if r.curve.len() == 1 && ui.small_button("新增右端点").clicked() {
        let [x, y] = r.curve[0];
        if x < 1e6 {
            r.curve.push([(x + 0.1).min(1e6), y]);
        } else {
            r.curve.insert(0, [0., y]);
        }
    }
    ui.horizontal(|ui| {
        if (2..64).contains(&r.curve.len())
            && ui.small_button("插入中点").clicked()
            && let Some((i, p)) = r
                .curve
                .windows(2)
                .enumerate()
                .max_by(|(_, a), (_, b)| (a[1][0] - a[0][0]).total_cmp(&(b[1][0] - b[0][0])))
        {
            let mid = std::array::from_fn(|j| (p[0][j] + p[1][j]) * 0.5);
            r.curve.insert(i + 1, mid);
        }
        if ui.small_button("清除映射").clicked() {
            r.curve.clear();
        }
    });
}

fn budget(ui: &mut Ui, r: &mut Repeat, n: u32) {
    ui.label("本响应限额 · 0 不另设上限");
    ui.horizontal(|ui| {
        ui.add(DragValue::new(&mut r.peak).range(0..=16384).prefix("每刻 "));
        ui.add(
            DragValue::new(&mut r.total)
                .range(0..=1_000_000)
                .prefix("总量 "),
        );
    });
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut r.merge)
                .speed(0.02)
                .range(0.0..=16.)
                .prefix("合并距离 "),
        );
        ui.add(DragValue::new(&mut r.window).range(0..=n).suffix(" 刻内"));
    });
}
pub(super) fn reason(s: &str) -> &str {
    match s {
        "thinned" => "已抽稀",
        "empty" => "空片段",
        "muted" => "本次静音",
        "merged" => "合并邻近触点",
        "budget" | "limited" => "预算限额",
        "clipped" => "超出时间",
        "max" | "limit" => "触发次数上限",
        "inactive" | "disabled" => "已停用",
        "skipped" => "不在选取间隔",
        "" | "active" | "played" => "播放",
        _ => s,
    }
}
fn instance_panel(ui: &mut Ui, batch: &mut Repeat, inst: &Instance) {
    ui.separator();
    ui.colored_label(
        MINT,
        format!("仅第 {} 次  ·  {}", inst.occurrence, inst.key),
    );
    ui.label(format!(
        "触发 {}t · 起播 {}t · {:.2}×",
        inst.contact.tick, inst.start, inst.scale
    ));
    ui.colored_label(
        if inst.active {
            DIM
        } else {
            egui::Color32::GOLD
        },
        format!(
            "分配 {} / {} 点  {}",
            inst.assigned,
            inst.limit,
            reason(&inst.reason)
        ),
    );
    if inst.active && inst.clipped {
        ui.colored_label(egui::Color32::GOLD, "已截去超出作品时间的部分");
    }
    if !batch.curve.is_empty() {
        let v = inst.contact.velocity;
        let horizontal = v[0].hypot(v[2]);
        let (input, x) = match batch.input.as_str() {
            "vertical" => ("垂直速度", v[1].abs()),
            "horizontal" => ("水平速度", horizontal),
            "angle" => ("入射角", v[1].abs().atan2(horizontal).to_degrees()),
            "order" => ("次序", inst.occurrence as f64),
            _ => ("速度", horizontal.hypot(v[1])),
        };
        let output = match batch.channel.as_str() {
            "height" => "高度",
            "stretch" => "拉伸",
            "size" => "粒径",
            _ => "造型",
        };
        ui.label(format!("{input} {x:.3} · {output} {:.2}×", inst.gain));
    }
    let mut entry = batch
        .edits
        .iter()
        .find(|e| e.key == inst.key)
        .cloned()
        .unwrap_or_else(|| InstanceEdit {
            key: inst.key.clone(),
            ..Default::default()
        });
    let before = entry.clone();
    ui.horizontal(|ui| {
        ui.checkbox(&mut entry.locked, "保护");
        ui.checkbox(&mut entry.muted, "静音");
    });
    let x = &mut entry.transform;
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut x.delay)
                .range(-256..=256)
                .suffix(" 刻")
                .prefix("错拍 "),
        );
        ui.add(
            DragValue::new(&mut x.scale)
                .range(0.01..=16.)
                .speed(0.01)
                .prefix("尺寸 "),
        );
    });
    ui.horizontal(|ui| {
        ui.add(
            DragValue::new(&mut x.angle)
                .range(-1080.0..=1080.)
                .prefix("旋转 ")
                .suffix("°"),
        );
        let mut rgb = x.tint.map(|v| v as f32);
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            x.tint = rgb.map(f64::from);
        }
    });
    vector(ui, &mut x.offset);
    let mut local = batch.looks.get(&inst.key).cloned().unwrap_or_default();
    let changed = ui
        .horizontal(|ui| {
            let a = ui.add(
                DragValue::new(&mut local.tilt)
                    .prefix("倾角 ")
                    .range(-180.0..=180.)
                    .suffix("°"),
            );
            let b = ui.add(
                DragValue::new(&mut local.grain)
                    .prefix("颗粒 ")
                    .range(0.01..=16.)
                    .speed(0.01)
                    .suffix(" ×"),
            );
            a.changed() || b.changed()
        })
        .inner;
    if changed {
        batch.looks.insert(inst.key.clone(), local);
    }
    if ui.small_button("还原本次调整").clicked() {
        batch.looks.remove(&inst.key);
        batch.edits.retain(|e| e.key != inst.key);
    } else if before != entry {
        *edit_for(batch, &inst.key) = entry;
    }
}
impl Studio {
    pub(in crate::studio) fn open_response_layer(&mut self, c: &Response) {
        if let Some(i) = self.doc["emitters"]
            .as_array()
            .and_then(|rows| rows.iter().position(|e| e["id"] == c.target))
        {
            self.ride.return_tick = Some(self.tick);
            self.selected = i;
            self.focus_node(super::super::Node::Layer(i));
            self.choose_tab(Tab::Animate);
            self.show_animation(super::super::animation::Track::Scale);
            self.jump(c.at);
            self.message =
                "编辑源图层的局部动画 · 修改会同步到该响应的全部实例 · 点「返回事件」回到当前刻"
                    .into();
        }
    }
    pub(super) fn score_panel(&mut self, ui: &mut Ui, track: &Track, n: u32) {
        if response_picker(ui, &self.doc, &track.id, &mut self.ride.cue).is_none() {
            ui.label("先在「触发」添加一个独立响应层。");
            if ui.button("添加响应").clicked() {
                self.ride.page = Page::Cue;
            }
            return;
        }
        let mut c: Response =
            serde_json::from_value(self.doc["responses"][self.ride.cue].clone()).unwrap();
        let prior = (c.socket.clone(), c.repeat.clone());
        if let Some(clip) = self.current_clip() {
            ui.colored_label(MINT, format!("片段「{}」 · 挂点与触发条件共用", clip.label));
        }
        if let Some(Edit::Link { response }) = self.ride.drag.as_ref().and_then(|v| v.draft())
            && response.id == c.id
        {
            c = (**response).clone();
        }
        if self.ride.page == Page::Socket {
            let mut socket = c.socket.clone().unwrap_or_default();
            let original = socket.clone();
            attachment(ui, &self.doc, track, &mut socket);
            if let Some(basis) = self.effect.ride_plan.socket(&c.id, self.tick) {
                let [x, y, z] = basis.point(socket.offset);
                ui.colored_label(MINT, format!("位置  {x:.2} / {y:.2} / {z:.2}"));
            }
            if matches!(c.kind, Trigger::Touch | Trigger::Leave) {
                ui.label(format!("水平面 Y {:.3}", c.level));
            }
            let count = self
                .effect
                .ride_plan
                .instances
                .iter()
                .filter(|h| h.event == c.id)
                .count();
            if count == 0 {
                ui.colored_label(egui::Color32::GOLD, "当前未触发 · 检查挂点高度和轨迹");
            } else {
                ui.label(format!("当前有 {count} 次触发 · 切到「实例」检查"));
            }
            ui.colored_label(
                DIM,
                "拖动青色挂点改变接触位置。Ctrl 改纵深，Shift 按 1/16 格吸附。蓝线预览挂点路径，松开后重新计算接触。",
            );
            if original != socket {
                c.socket = Some(socket);
            }
            if ui.button("恢复轨迹中心").clicked() {
                c.socket = None;
            }
        } else {
            let hits = self
                .effect
                .ride_plan
                .instances
                .iter()
                .filter(|e| e.event == c.id)
                .cloned()
                .collect::<Vec<_>>();
            if ui
                .button("编辑源图层")
                .on_hover_text("在动画时间轴打开选定响应层")
                .clicked()
            {
                self.open_response_layer(&c);
                return;
            }
            if let Some(batch) = &mut c.repeat {
                ui.horizontal(|ui| {
                    ui.add(
                        DragValue::new(&mut batch.every)
                            .range(1..=128)
                            .prefix("每 ")
                            .suffix(" 次"),
                    );
                    ui.add(
                        DragValue::new(&mut batch.max)
                            .range(1..=128)
                            .prefix("最多 ")
                            .suffix(" 次"),
                    );
                });
                if !hits.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for i in &hits {
                            if ui
                                .selectable_label(
                                    self.ride.instance == i.key,
                                    format!("{}t", i.contact.tick),
                                )
                                .on_hover_text("定位到触发时刻")
                                .clicked()
                            {
                                self.ride.instance = i.key.clone();
                                self.jump(i.contact.tick);
                            }
                        }
                    });
                    if !hits.iter().any(|i| i.key == self.ride.instance) {
                        self.ride.instance = hits
                            .iter()
                            .min_by_key(|i| i.contact.tick.abs_diff(self.tick))
                            .unwrap()
                            .key
                            .clone();
                    }
                    if let Some(i) = hits.iter().find(|i| i.key == self.ride.instance) {
                        instance_panel(ui, batch, i);
                    }
                } else {
                    ui.label("未检测到符合条件的触发。请检查挂点与接触范围。");
                }
                let lost = batch
                    .edits
                    .iter()
                    .map(|e| &e.key)
                    .chain(batch.looks.keys())
                    .filter(|key| !hits.iter().any(|i| &i.key == *key))
                    .collect::<std::collections::HashSet<_>>()
                    .len();
                if lost > 0 {
                    ui.colored_label(
                        egui::Color32::GOLD,
                        format!("有 {lost} 项调整尚未匹配。保留它们可以恢复原接触。"),
                    );
                    if ui.small_button("移除未匹配调整").clicked() {
                        batch.edits.retain(|e| hits.iter().any(|i| i.key == e.key));
                        batch.looks.retain(|k, _| hits.iter().any(|i| i.key == *k));
                    }
                }
                ui.collapsing("运动参数与外观映射", |ui| {
                    profile(
                        ui,
                        batch,
                        c.socket.as_ref().is_some_and(|s| s.layer.is_some()),
                    )
                });
                ui.collapsing("发射预算与合并", |ui| {
                    budget(ui, batch, n);
                    ui.separator();
                    ui.label("全部重复响应共用");
                    let mut peak = self.doc["event_budget"]["peak"].as_u64().unwrap_or(0);
                    let mut total = self.doc["event_budget"]["total"].as_u64().unwrap_or(0);
                    ui.horizontal(|ui| {
                        let a = ui.add(DragValue::new(&mut peak).range(0..=16384).prefix("每刻 "));
                        let b = ui.add(
                            DragValue::new(&mut total)
                                .range(0..=1_000_000)
                                .prefix("总量 "),
                        );
                        if a.changed() || b.changed() {
                            self.doc["event_budget"] = json!({"peak":peak,"total":total});
                        }
                    });
                    let planned: u64 = self
                        .effect
                        .ride_plan
                        .instances
                        .iter()
                        .map(|i| i.limit as u64)
                        .sum();
                    let used: u64 = self
                        .effect
                        .ride_plan
                        .instances
                        .iter()
                        .map(|i| i.assigned as u64)
                        .sum();
                    ui.colored_label(
                        if used < planned {
                            egui::Color32::GOLD
                        } else {
                            DIM
                        },
                        format!("实例分配 {used} / {planned} 点"),
                    );
                    ui.label("此处只限制重复响应。检查全片峰值与存活上界请打开「负载」。");
                });
                if ui.small_button("恢复单次并移除实例调整").clicked() {
                    c.repeat = None;
                }
            } else {
                ui.label("当前只播放指定的一次响应。");
                if button(ui, "每次触发") {
                    c.repeat = Some(Repeat::default());
                }
            }
        }
        if self.ride.drag.is_none() && (prior.0 != c.socket || prior.1 != c.repeat) {
            if c.socket.as_ref().is_none_or(|s| s.layer.is_none())
                && let Some(r) = &mut c.repeat
                && r.inherit_color > 0.0
            {
                r.inherit_color = 0.;
                self.message = "已回到轨迹中心，挂点借色同步关闭。Ctrl+Z 可一起恢复。".into();
            }
            self.ride_property(Edit::Link {
                response: Box::new(c),
            });
        }
    }
}
