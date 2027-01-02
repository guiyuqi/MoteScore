use super::{DIM, EDGE, INK, MINT, Studio, accent, animation::Track, dynamics, ribbon::Tab};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Shape, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};

pub(super) struct Drag {
    node: super::Node,
    track: Track,
    surface: bool,
    field: Option<(usize, &'static str)>,
    index: usize,
    old_tick: u32,
    before: Vec<u8>,
}

impl Studio {
    fn field_binding(&self) -> Option<(usize, &'static str)> {
        let i = self.dynamics.field;
        (self.tab == Tab::Field && i < dynamics::fields(&self.doc).len())
            .then(|| (i, dynamics::FIELD[self.dynamics.field_track].0))
    }
    pub(super) fn timeline(&mut self, ctx: &egui::Context) {
        if self.event_clip_open() {
            self.clip_lane(ctx);
            return;
        }
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let mut looping = self.doc["timeline"]["loop"].as_bool().unwrap();
        let animate = self.tab == Tab::Animate;
        let pose = self.workspace.pose.is_some();
        let last = duration - 1;
        let sheet = animate && self.arrange.sheet && !self.tools.load;
        let motion = self.motion_open();
        let plume = self.tab == Tab::Bones && self.rig.page == 12 && !self.tools.load;
        let adapting = self.tab == Tab::Bones && self.rig.page == 11 && !self.tools.load;
        let posed = self.tab == Tab::Bones && matches!(self.rig.page, 8..=10) && !self.tools.load;
        let graph_height = if self.instance_lane_open() && !self.tools.load {
            (ctx.content_rect().height() * 0.135).clamp(94., 141.)
        } else if self.design_motion_open() && !self.tools.load {
            (ctx.content_rect().height() * 0.13).clamp(82., 134.)
        } else if adapting {
            66.
        } else if posed || plume {
            (ctx.content_rect().height() * 0.19).clamp(105., 180.)
        } else if motion && !self.tools.load {
            155.
        } else if (self.ride_open() || self.pen_open()) && !self.tools.load {
            (ctx.content_rect().height() * 0.16).clamp(82., 145.)
        } else if self.tools.load {
            163.
        } else if sheet {
            24. + 25.
                * ((ctx.content_rect().height() - 100.) / 100.)
                    .round()
                    .clamp(5., 11.)
        } else if animate {
            91.
        } else {
            54.
        } + if pose && !sheet { 16. } else { 0. };
        egui::TopBottomPanel::bottom("timeline")
            .exact_height(graph_height + 78.)
            .show(ctx, |ui| {
                ui.add_space(3.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    ui.spacing_mut().button_padding.x = 8.;
                    if accent(ui, if self.running { "暂停" } else { "播放" }) {
                        self.toggle(duration, looping);
                    }
                    if ui.button("回到开头").clicked() {
                        self.seek(0);
                    }
                    self.cadence_menu(ui);
                    let mut tick = self.tick;
                    if ui
                        .add(egui::DragValue::new(&mut tick).range(0..=last).suffix(" t"))
                        .on_hover_text("输入精确 tick 或拖动定位")
                        .changed()
                    {
                        self.jump(tick);
                    }
                    ui.monospace(format!("/ {last}"));
                    if ui.checkbox(&mut looping, "循环").changed() {
                        self.doc["timeline"]["loop"] = json!(looping);
                        self.finish_edit();
                    }
                    if ui.available_width() > 525. {
                        if let Some(pose) = &self.workspace.pose {
                            ui.colored_label(MINT, pose.status(self.elapsed));
                        } else {
                            ui.colored_label(DIM, format!("{:.2} 秒", self.tick as f32 / 20.));
                        }
                    }
                    if animate {
                        ui.spacing_mut().button_padding.x = 6.;
                        if ui.selectable_label(sheet, "多图层").clicked() {
                            self.arrange.sheet = true;
                            self.tools.load = false;
                        }
                        if ui
                            .selectable_label(!self.arrange.sheet && !self.tools.load, "曲线")
                            .clicked()
                        {
                            self.arrange.sheet = false;
                            self.tools.load = false;
                        }
                    }
                    ui.toggle_value(&mut self.tools.load, "负载")
                        .on_hover_text("每 tick 命令、新生、预计存活与寿命上界");
                    if ui.available_width() > 145. {
                        self.sampling_menu(ui);
                    }
                    let tr = self.current_track();
                    if ui.available_width() > 105.0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.pen_open() && !self.tools.load {
                                if self.pen.appearance_tracks() {
                                    ui.colored_label(MINT,if ui.available_width()>235.{"双击添加 · 拖菱形调时 · 右键删除"}else{"拖菱形调时"});
                                } else if self.pen.motion_tracks() {
                                    ui.colored_label(MINT,if ui.available_width()>235.{"拖菱形改时间 · 滚轮翻看参与笔触"}else{"拖菱形改时间"});
                                } else if self.pen.risk_tracks() {
                                    self.pen.risk_legend(ui);
                                } else if ui.available_width()>218. {
                                    ui.colored_label(MINT,"拖动笔画改起点 · 拖笔尖改时长");
                                }
                                return;
                            }
                            if plume{
                                if self.selected_is_stream(){
                                    ui.colored_label(MINT,if ui.available_width()>235.{"点轨名展开 · Ctrl 多选实例"}else{"点轨名展开"}).on_hover_text("青色为完整发射，金色为降级，红色为未入场。展开后，蓝色表示蓄能，绿条表示飞行。");
                                    return;
                                }
                                let mounted=self.doc["emitters"][self.selected]["source"]["settings"]["plume"]["tracks"].as_array().is_some_and(|v|v.iter().any(|a|a["instance"].is_object()));
                                let wide=ui.available_width()>230.;
                                ui.colored_label(MINT,match (mounted,wide){
                                   (true,true)=>"拖动菱形 · 双击设脱离刻",
                                   (true,false)=>"拖菱形",
                                   (false,true)=>"拖动定位 · 双击增删标记",
                                   _=>"拖动定位",
                                }).on_hover_text("挂载图案可拖动金色菱形保留触发条件，双击设置立即脱离。普通轨双击增删标记。Ctrl 点击选择多条轨道。");
                                return;
                            }
                            if adapting{ui.colored_label(MINT,if ui.available_width()>250.{"拖动同步定位 · 姿态页编辑关键帧"}else{"拖动同步定位"});return;}
                            if posed{ui.colored_label(MINT,"点标尺定位 · 拖动选中帧");return;}
                            if self.events_open(){
                                let r=&self.doc["emitters"][self.selected]["emission"]["events"]["rules"][self.channels.events.rule];
                                ui.colored_label(MINT,if r["pattern"].is_object(){"色条调延迟 · 白点调时长"}else{"点击定位 · 拖动色条改延迟"});return;
                            }
                            if self.design_motion_open(){ui.colored_label(MINT,"交互面转角   ·   拖菱形改时刻   ·   双击加帧");return;}
                            if self.instance_lane_open(){
                                if ui.available_width()>285.{ui.colored_label(MINT,"拖条改节奏 · 双击改源 · Ctrl 多选");}
                                else if ui.available_width()>92.{ui.colored_label(MINT,"拖条改节奏");}
                                return;
                            }
                            if self.independent_open(){
                                let name=if self.glyph_open(){"粒子事件"}else{"碰撞时刻"};
                                if ui.available_width()>245.{ui.colored_label(MINT,format!("{name}   ·   点标记定位   ·   滚轮缩放"));}
                                else if ui.available_width()>92.{ui.colored_label(MINT,"点标记定位");}
                                return;
                            }
                            if self.ride_open(){
                                if self.ride.page == super::ride::Page::Component {
                                    if self.trail_open() || self.wake_open() {
                                        let title=if self.trail_open(){"余辉 · 拖青条选时窗 · 点色柱定位"} else {"事件 · 拖青条改触发区间 · 拖金点改响应"};
                                        if ui.available_width()>250. {ui.colored_label(MINT,title);}
                                        else if ui.available_width()>100. {ui.colored_label(MINT,"拖青条改时段");}
                                        return;
                                    }
                                    if self.swarm_open() {
                                        if ui.available_width()>285. {ui.colored_label(MINT,"拖动片段或帧 · 拉边缘变速 · Ctrl+滚轮缩放");}
                                        else if ui.available_width()>105. {ui.colored_label(MINT,"分合 · 拖动片段或帧");}
                                        return;
                                    }
                                    if self.encounter_open() {
                                        if ui.available_width()>275. {ui.colored_label(MINT,"交会时间条 · 拖动定位 · Ctrl+滚轮缩放");}
                                        else if ui.available_width()>105. {ui.colored_label(MINT,"交会 · 拖动定位");}
                                        return;
                                    }
                                    if ui.available_width()>285. {ui.colored_label(MINT,"拖动时间条改出场   ·   Shift 吸附   ·   Esc 取消");}
                                    else if ui.available_width()>130. {ui.colored_label(MINT,"拖时间条改出场");}
                                    return;
                                }
                                if self.ride.events && self.ride.page == super::ride::Page::Clips {
                                    ui.colored_label(MINT,if ui.available_width()>280.{"点轨名展开 · 拖整组或单层 · 双击改源"}else{"拖动色条调整节奏"});
                                    return;
                                }
                                let score = self.ride.events && self.ride.page == super::ride::Page::Score
                                    && self.doc["responses"][self.ride.cue]["repeat"].is_object();
                                if ui.available_width()>285. {ui.colored_label(MINT,if self.modulating(){"灰线标记触点   ·   拖动查看强度"}else if score{"拖色条改错拍   ·   双击编辑源图层"}else{"路径行双击加帧   ·   点击事件定位"});}
                                else if ui.available_width()>130. {ui.colored_label(MINT,if self.modulating(){"拖动查看强度"}else if score{"拖色条改错拍"}else{"点击事件定位"});}
                                return;
                            }
                            if self.contact_open(){ui.colored_label(MINT,"接触时刻   ·   点标记检查   ·   滚轮缩放");return;}
                            if self.formation_open(){
                                let hint = if self.sequence_index().is_some(){if ui.available_width()>235.{"造型帧 · 拖动改时刻 · 双击空白加帧"}else{"拖动造型帧"}}else if ui.available_width() > 255. { "点击到达柱跳转 · 拖动下方时间图预览" } else { "点柱子跳转" };
                                ui.colored_label(MINT,hint);
                                return;
                            }
                            if self.tempo_open(){ui.colored_label(MINT,"横轴为行程时间 · 双击加键 · Esc 取消");return;}
                            if motion {ui.colored_label(MINT,"行为 · 拖条平移 · 拖两端调整 · 点标尺定位");return;}
                            if self.tab==Tab::Ink {ui.colored_label(MINT,"流光   ·   双击加帧   ·   拖动改时刻"); return;}
                            if self.sculpting() {
                                let n=self.doc["emitters"][self.selected]["source"]["settings"]["keys"].as_array().unwrap().len();
                                ui.colored_label(MINT,format!("形变   ·   {n} 帧   ·   双击加帧"));
                                return;
                            }
                            if let Some((i, key)) = self.field_binding() {
                                let title = dynamics::FIELD[self.dynamics.field_track].1;
                                let n = dynamics::keys(&self.doc["fields"][i][key]).len();
                                ui.colored_label(MINT, format!("力场 · {title}   {n} 个关键帧"));
                                return;
                            }
                            if matches!(self.tab, Tab::Field | Tab::Life | Tab::Budget) {
                                ui.colored_label(DIM, "场景时间 / t");
                                return;
                            }
                            if ui
                                .button(RichText::new(tr.name()).color(MINT))
                                .on_hover_text("打开动画编辑器")
                                .clicked()
                            {
                                self.show_animation(tr);
                            }
                            if ui.available_width() > 135. {
                                let n = tr.keys(self.node().get(&self.doc)).len();
                                ui.label(
                                    RichText::new(format!("{n} 个关键帧")).size(13.).color(DIM),
                                );
                            }
                        });
                    }
                });
                if self.ride_open() && !self.tools.load { self.ride_lane(ui,graph_height,duration);return; }
                if self.pen_open() && !self.tools.load { self.pen_lane(ui,graph_height,duration); return; }
                if plume{self.plume_lane(ui,graph_height,duration);return;}
                if adapting{self.adapt_lane(ui,graph_height,duration);return;}
                if posed{self.pose_lane(ui,graph_height,duration);return;}
                if motion && !self.tools.load{
                    ui.horizontal(|ui|{
                        ui.colored_label(DIM,"作品时间");
                        let mut tick=self.tick;
                        ui.spacing_mut().slider_width=(ui.available_width()-160.).max(80.);
                        if ui.add(egui::Slider::new(&mut tick,0..=last).show_value(false)).changed(){self.jump(tick)}
                        if self.channels.pinned.is_some() && ui.small_button("解除粒子锁定").clicked(){self.channels.pinned=None;self.channels.isolate=false;}
                    });
                }else{self.time_tools(ui, last, animate);}
                if self.tools.load {
                    self.load_chart(ui, graph_height);
                } else if motion {self.behavior_lane(ui,graph_height);}else if self.tab==Tab::Ink {self.ink_lane(ui,graph_height,duration); } else if sheet {
                    self.sheet(ui, graph_height, duration);
                } else {
                    self.graph(ui, graph_height, duration, animate);
                }
            });
    }
    fn graph(&mut self, ui: &mut Ui, height: f32, duration: u32, animate: bool) {
        let (full, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        let painter = ui.painter_at(full);
        painter.rect_filled(full, 5, INK);
        let mut rect = full.shrink2(vec2(11., 0.));
        let left = rect.left();
        let w = rect.width();
        self.tools.wheel(ui, full);
        let view = self.tools.view;
        let x = |i| view.x(i, left, w);
        let visible = view.len();
        if let Some(pose) = &self.workspace.pose {
            rect.max.y -= 16.;
            let lap = self.elapsed.saturating_sub(u64::from(self.tick));
            let mut t = view.first;
            // Skip subpixel spans when viewing very long or fast sequences.
            let min_step = ((visible as f32 / rect.width().max(1.)).ceil() as u32).max(1);
            while t <= view.end {
                let (f, left) = pose.span(lap + u64::from(t));
                let end = t + left.min(u64::from(view.end + 1 - t)) as u32;
                let right = if end > view.end { rect.right() } else { x(end) };
                let band = egui::Rect::from_min_max(
                    egui::pos2(x(t), rect.bottom() + 1.),
                    egui::pos2(right, full.bottom()),
                );
                let color = if f % 2 == 0 {
                    Color32::from_rgb(36, 75, 82)
                } else {
                    Color32::from_rgb(44, 62, 86)
                };
                painter.rect_filled(band, 0, color);
                if band.width() > 44. {
                    painter.text(
                        band.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("姿势 {}", f + 1),
                        egui::FontId::proportional(11.),
                        Color32::from_rgb(167, 211, 219),
                    );
                }
                t = end.max(t + min_step);
            }
        }

        let area = Rect::from_min_max(
            pos2(rect.left(), rect.top() + 25.),
            pos2(rect.right(), rect.bottom() - 10.),
        );
        let step = visible.div_ceil(100);
        for i in (view.first..=view.end).step_by(step as usize) {
            painter.vline(x(i), rect.top() + 15. ..=rect.top() + 19., (1., EDGE));
        }
        let every = visible.div_ceil((rect.width() / 75.).clamp(2., 10.) as u32);
        for i in (view.first..=view.end).step_by(every as usize) {
            painter.vline(x(i), area.y_range(), (1., EDGE));
            painter.text(
                pos2(x(i), rect.top() + 2.),
                Align2::LEFT_TOP,
                i.to_string(),
                FontId::monospace(11.),
                DIM,
            );
        }
        if self.contact_open() {
            self.contact_timeline(ui, rect, &response);
            return;
        }
        let tr = self.current_track();
        let layer = self.node().get(&self.doc);
        if animate && self.node().is_layer() && self.node().visible(&self.doc) {
            let s = &layer["schedule"];
            let mark = |t| {
                painter.line_segment(
                    [
                        pos2(x(t), rect.bottom() - 4.),
                        pos2(x(t), rect.bottom() - 1.),
                    ],
                    (1.5, Color32::from_rgb(67, 145, 143)),
                )
            };
            if let Some(l) = self
                .effect
                .cadence_report()
                .and_then(|r| r.layer(layer["id"].as_str()?))
                && !l.frames.is_empty()
            {
                let mut last = -2.;
                for t in view.first..=view.end {
                    if l.frames.get(t as usize).is_some_and(|f| f.after > 0) && x(t) - last >= 1. {
                        mark(t);
                        last = x(t);
                    }
                }
            } else if let Some(t) = s["at_tick"].as_u64() {
                mark(t as u32);
            } else {
                let from = s["start_tick"].as_u64().unwrap() as u32;
                let to = s["end_tick"].as_u64().unwrap() as u32;
                let step = s["interval_ticks"].as_u64().unwrap() as usize;
                let min_pixels = (visible as f32 / rect.width().max(1.)).ceil() as usize;
                let step = step * min_pixels.div_ceil(step).max(1);
                let start = from
                    + (view.first.saturating_sub(from) as usize).div_ceil(step) as u32
                        * step as u32;
                for t in (start..to.min(view.end + 1)).step_by(step) {
                    mark(t);
                }
            }
        }
        let field = self.field_binding();
        let surface = self.sculpting()
            || (tr == Track::Morph
                && field.is_none()
                && !matches!(self.tab, Tab::Field | Tab::Life | Tab::Budget));
        let keys = if surface {
            layer["source"]["settings"]["keys"]
                .as_array()
                .unwrap()
                .as_slice()
        } else if let Some((i, key)) = field {
            dynamics::keys(&self.doc["fields"][i][key])
        } else if matches!(self.tab, Tab::Field | Tab::Life | Tab::Budget) {
            &[]
        } else {
            tr.keys(layer)
        };
        let mut centers = vec![];
        let primary = |val: &Value| {
            if surface {
                0.
            } else {
                val.as_f64().unwrap_or_else(|| val[0].as_f64().unwrap())
            }
        };
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for k in keys {
            let v = &k["value"];
            for j in 0..v.as_array().map_or(1, Vec::len) {
                let value = v[j].as_f64().unwrap_or_else(|| primary(v));
                low = low.min(value);
                high = high.max(value);
            }
        }
        if matches!(tr, Track::Density | Track::Reveal | Track::Color) {
            low = 0.;
            high = 1.;
        }
        let y = |v: f64| {
            if animate && high > low {
                area.bottom() - ((v - low) / (high - low)) as f32 * area.height()
            } else {
                area.center().y
            }
        };
        if animate && !keys.is_empty() {
            let skip = visible.div_ceil(area.width().max(1.) as u32);
            let ticks: Vec<_> = (view.first..=view.end)
                .step_by(skip as usize)
                .chain(std::iter::once(view.end))
                .collect();
            if let Some(vals) =
                mcfx::effect::track_samples(tr.binding(layer), ticks.iter().copied())
            {
                let dimensions = vals[0].as_array().map_or(1, Vec::len);
                for i in 0..dimensions {
                    let color = if dimensions == 1 {
                        MINT
                    } else {
                        [
                            Color32::from_rgb(255, 135, 113),
                            MINT,
                            Color32::from_rgb(117, 166, 255),
                        ][i]
                    };
                    let mut pts = vec![];
                    for (v, t) in vals.iter().zip(&ticks) {
                        let vy = v[i].as_f64().unwrap_or_else(|| primary(v));
                        let pt = pos2(x(*t), y(vy));
                        if let Some(prev) = pts.last().copied() {
                            let egui::Pos2 { x: px, y: py } = prev;
                            if py != pt.y {
                                let idx = keys.partition_point(|k| {
                                    k["tick"].as_u64().unwrap() < u64::from(*t)
                                });
                                if idx > 0 && keys[idx - 1]["easing"] == "step" {
                                    pts.push(pos2(pt.x, py));
                                }
                            }
                            if px == pt.x {
                                continue;
                            }
                        }
                        pts.push(pt);
                    }
                    painter.add(Shape::line(pts, Stroke::new(1.7_f32, color)));
                }
            }
        } else {
            painter.hline(area.x_range(), area.center().y, (1., EDGE));
        }
        let node = self.node();
        for key in keys {
            let t = key["tick"].as_u64().unwrap() as u32;
            let p = pos2(x(t), y(primary(&key["value"])));
            centers.push(p);
            if !view.contains(t) {
                continue;
            }
            if field.is_none() && (!surface || animate) {
                self.tools.row_point(node, tr, tr, t, p);
                if self.tools.selected.contains(&(node, tr, t)) {
                    painter.circle_stroke(p, 8.5, (2., MINT));
                }
            }
            let radius = if t == self.tick { 7. } else { 5.5 };
            let points =
                [vec2(0., -1.), vec2(1., 0.), vec2(0., 1.), vec2(-1., 0.)].map(|v| p + v * radius);
            painter.add(Shape::convex_polygon(
                points.to_vec(),
                Color32::from_rgb(255, 196, 93),
                Stroke::new(1.3_f32, INK),
            ));
        }
        if animate && keys.is_empty() {
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                "定位播放头后点击「+ 关键帧」开始动画",
                FontId::proportional(14.),
                DIM,
            );
        }
        let last = duration - 1;
        let time = |p: egui::Pos2| view.time(p.x, left, w);
        if animate && self.tools.boxing && self.anim.drag.is_none() {
            if self.tools.marquee(ui, full) {
                self.running = false;
            }
            painter.vline(x(self.tick), full.y_range(), (1.4, MINT));
            return;
        }
        let (mouse, pressed, down, cancel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        #[cfg(test)]
        self.anim.markers.clone_from(&centers);
        let hit = mouse.and_then(|p| {
            centers
                .iter()
                .enumerate()
                .filter(|(i, pt)| {
                    view.contains(keys[*i]["tick"].as_u64().unwrap() as u32)
                        && pt.distance(p) <= 10.
                })
                .min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p)))
                .map(|(i, _)| i)
        });
        if response.hovered() && hit.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if pressed
            && response.hovered()
            && let Some(index) = hit
        {
            let old_tick = keys[index]["tick"].as_u64().unwrap() as u32;
            self.anim.drag = Some(Drag {
                node: self.node(),
                track: tr,
                field,
                surface,
                index,
                old_tick,
                before: self.snapshot.clone(),
            });
            self.jump(old_tick);
        }
        if let Some(drag) = self.anim.drag.take() {
            if cancel {
                self.snapshot = drag.before;
                self.doc = serde_json::from_slice(&self.snapshot).unwrap();
                self.effect = mcfx::effect::Effect::parse(&self.snapshot).unwrap();
                self.refresh_output();
                self.jump(drag.old_tick);
            } else {
                if (response.dragged() || response.drag_stopped())
                    && let Some(pos) = mouse
                {
                    let tick = if drag.surface {
                        let keys = &mut drag.node.edit(&mut self.doc)["source"]["settings"]["keys"];
                        let range = dynamics::key_range(keys.as_array().unwrap(), drag.index, last);
                        let to = time(pos).clamp(*range.start(), *range.end());
                        keys[drag.index]["tick"] = json!(to);
                        to
                    } else if let Some((i, key)) = drag.field {
                        let b = &mut self.doc["fields"][i][key];
                        let range = dynamics::key_range(dynamics::keys(b), drag.index, last);
                        let to = time(pos).clamp(*range.start(), *range.end());
                        b["keyframes"][drag.index]["tick"] = json!(to);
                        to
                    } else {
                        drag.track.move_key(
                            drag.node.edit(&mut self.doc),
                            drag.index,
                            time(pos),
                            last,
                        )
                    };
                    if self.validate_edit().is_ok() {
                        self.jump(tick);
                    }
                }
                if down {
                    self.anim.drag = Some(drag);
                } else if self.snapshot != drag.before {
                    self.remember(drag.before);
                }
            }
        } else if (response.clicked() || response.dragged())
            && let Some(p) = response.interact_pointer_pos()
        {
            self.jump(time(p));
            if response.double_clicked() && hit.is_none() && surface {
                self.surface_key(false);
            } else if response.double_clicked()
                && hit.is_none()
                && let Some((i, key)) = field
            {
                let b = &mut self.doc["fields"][i][key];
                dynamics::put(b, self.tick, dynamics::sample(b, self.tick), true);
                self.finish_edit();
            } else if response.double_clicked() && hit.is_none() && animate {
                let l = self.node().edit(&mut self.doc);
                tr.put(l, self.tick, tr.value(l, self.tick), true);
                self.finish_edit();
            }
        }
        if (animate || field.is_some() || surface)
            && response.hovered()
            && !down
            && let Some(pos) = mouse
        {
            let t = hit.map_or_else(
                || time(pos),
                |i| {
                    let keys = if surface {
                        self.node().get(&self.doc)["source"]["settings"]["keys"]
                            .as_array()
                            .unwrap()
                            .as_slice()
                    } else if let Some((at, key)) = field {
                        dynamics::keys(&self.doc["fields"][at][key])
                    } else {
                        tr.keys(self.node().get(&self.doc))
                    };
                    keys[i]["tick"].as_u64().unwrap() as u32
                },
            );
            let action = if hit.is_some() {
                "拖动改时刻"
            } else {
                "双击添加关键帧"
            };
            response
                .clone()
                .on_hover_text(format!("{t} tick   ·   {action}"));
        }
        painter.vline(x(self.tick), full.y_range(), (1.4, MINT));
        painter.rect_filled(
            Rect::from_center_size(pos2(x(self.tick), rect.top() + 4.), vec2(9., 8.)),
            2,
            MINT,
        );
    }
}

/// The duration and layer schedule are edited together so the source stays valid.
pub(super) struct Timing {
    duration: u32,
    start: u32,
    end: u32,
    step: u32,
    once: bool,
    error: String,
}
impl Studio {
    pub(super) fn open_timing(&mut self) {
        let s = &self.doc["emitters"][self.selected]["schedule"];
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        self.anim.timing = Some(Timing {
            duration,
            start: s["start_tick"]
                .as_u64()
                .or_else(|| s["at_tick"].as_u64())
                .unwrap() as u32,
            end: s["end_tick"].as_u64().map_or(duration, |n| n as u32),
            step: s["interval_ticks"].as_u64().unwrap_or(1) as u32,
            once: s["type"] == "once",
            error: String::new(),
        });
        self.running = false;
    }
    pub(super) fn timing_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.anim.timing.take() else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let resp = egui::Modal::new("timing".into()).show(ctx, |ui| {
            ui.set_width(365.);
            ui.heading("时间设置");
            let old = draft.duration;
            ui.horizontal(|ui| {
                ui.label("效果总时长");
                if ui
                    .add(
                        egui::DragValue::new(&mut draft.duration)
                            .range(1..=72000)
                            .suffix(" tick"),
                    )
                    .changed()
                    && draft.end == old
                {
                    draft.end = draft.duration;
                }
                ui.colored_label(DIM, format!("{:.2} 秒", draft.duration as f32 / 20.));
            });
            ui.separator();
            if self.node().is_layer() {
                let l = &self.doc["emitters"][self.selected];
                ui.label(format!(
                    "当前图层   {}",
                    l["label"].as_str().unwrap_or(l["id"].as_str().unwrap())
                ));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut draft.once, false, "重复发射");
                    ui.selectable_value(&mut draft.once, true, "单次发射");
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut draft.start)
                            .range(0..=draft.duration - 1)
                            .prefix("起点 "),
                    );
                    if !draft.once {
                        ui.add(
                            egui::DragValue::new(&mut draft.end)
                                .range(draft.start + 1..=draft.duration)
                                .prefix("终点 "),
                        );
                        ui.add(
                            egui::DragValue::new(&mut draft.step)
                                .range(1..=72000)
                                .prefix("间隔 "),
                        );
                    }
                });
            } else {
                ui.label("要调整发射计划，请先在时间轴中选中图层。");
            }
            ui.colored_label(
                DIM,
                "终点不发射。原本延续到结尾的图层随总时长调整。已有关键帧保持原时刻。",
            );
            if !draft.error.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, &draft.error);
            }
            ui.horizontal(|ui| {
                apply = accent(ui, "应用");
                cancel = ui.button("取消").clicked();
            });
        });
        if cancel || resp.should_close() {
            return;
        }
        if apply {
            if self.apply_timing(&draft) {
                return;
            }
            draft.error = format!("请先调整超出时长的关键帧或图层。{}", self.message);
        }
        self.anim.timing = Some(draft);
    }
    fn apply_timing(&mut self, t: &Timing) -> bool {
        let old = self.doc["timeline"]["duration_ticks"].as_u64().unwrap();
        self.doc["timeline"]["duration_ticks"] = json!(t.duration);
        if let Some(rules) = self
            .doc
            .pointer_mut("/contacts/rules")
            .and_then(Value::as_array_mut)
        {
            for r in rules {
                if r["end"] == old {
                    r["end"] = json!(t.duration);
                }
            }
        }
        if let Some(cues) = self
            .doc
            .pointer_mut("/focus/cues")
            .and_then(Value::as_array_mut)
        {
            for cue in cues {
                if cue["end"] == old {
                    cue["end"] = json!(t.duration);
                }
            }
        }
        for l in self.doc["emitters"].as_array_mut().unwrap() {
            if l["schedule"]["end_tick"] == old {
                l["schedule"]["end_tick"] = json!(t.duration);
            }
        }
        if self.node().is_layer() {
            self.doc["emitters"][self.selected]["schedule"] = if t.once {
                json!({"type":"once","at_tick":t.start})
            } else {
                json!({"type":"repeating","start_tick":t.start,"end_tick":t.end,"interval_ticks":t.step})
            };
        }
        match self.validate_edit() {
            Ok(prev) => {
                if let Some(prev) = prev {
                    self.remember(prev);
                }
                self.seek(self.tick.min(t.duration - 1));
                self.message = "时间设置已应用".into();
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duration_changes_preserve_keys_and_reject_truncation() -> anyhow::Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load(super::super::BLOOM)?;
        app.open_timing();
        let mut t = app.anim.timing.take().unwrap();
        t.duration = 40;
        t.end = 40;
        assert!(!app.apply_timing(&t));
        assert!(!app.dirty());
        t.duration = 140;
        t.end = 130;
        t.step = 5;
        assert!(app.apply_timing(&t));
        assert_eq!(app.doc["emitters"][1]["schedule"]["end_tick"], 140);
        assert_eq!(app.doc["emitters"][0]["schedule"]["interval_ticks"], 5);
        app.jump(130);
        app.history(true);
        assert_eq!(app.tick, 99);
        assert_eq!(app.elapsed, 99);
        assert!(!app.dirty());
        Ok(())
    }
}
