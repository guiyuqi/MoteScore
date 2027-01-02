//! One row per linked instance. The payload is never duplicated for a drag.
use super::*;
use egui::{FontId, Sense, pos2};
use fx::Timing;
use std::sync::mpsc::{self, Receiver, TryRecvError};

struct Suggestion {
    component: String,
    window: u32,
    source: Value,
    outcome: Result<(Value, Option<Value>)>,
}
impl Suggestion {
    fn matches(&self, doc: &Value, id: &str, window: u32) -> bool {
        self.component == id && self.window == window && self.source == *doc
    }
}
const MODES: [(&str, &str); 7] = [
    ("order", "顺序"),
    ("wave", "波浪"),
    ("radial", "扩散"),
    ("path", "沿线"),
    ("scatter", "随机"),
    ("sync", "同步"),
    ("converge", "齐收"),
];
pub(super) struct Rhythm {
    mode: usize,
    step: f64,
    origin: Point,
    direction: Point,
    snap: u32,
    seed: u32,
    start: u32,
    reverse: bool,
    extend: bool,
    pub(super) show: bool,
    pub(super) chart: bool,
    job: Option<Receiver<Suggestion>>,
    proposal: Option<Suggestion>,
    window: u32,
    message: String,
    drag: Option<Slide>,
    first: usize,
}
struct Slide {
    doc: Vec<u8>,
    index: usize,
    start: u32,
    anchor: u32,
    at: u32,
}
impl Default for Rhythm {
    fn default() -> Self {
        Self {
            mode: 0,
            step: 6.,
            origin: [0.; 3],
            direction: [1., 0., 0.],
            snap: 1,
            seed: 7,
            start: 0,
            reverse: false,
            extend: false,
            job: None,
            proposal: None,
            window: 6,
            message: String::new(),
            show: false,
            chart: false,
            drag: None,
            first: 0,
        }
    }
}
impl Rhythm {
    fn stagger(&mut self, ui: &mut Ui, doc: &mut Value, id: &str) {
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok(proposal) => {
                    self.proposal = Some(proposal);
                    self.job = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    self.message = "错峰试算中断，请重试。".into();
                }
                Err(TryRecvError::Empty) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("正在核对每组错峰的触发与余辉…");
                    });
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(120));
                    return;
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut self.window)
                    .range(1..=32)
                    .prefix("让步 ")
                    .suffix(" 刻"),
            );
            if button(ui, "预算错峰") {
                self.message.clear();
                self.proposal = None;
                let (tx, rx) = mpsc::channel();
                self.job = Some(rx);
                let source = doc.clone();
                let component = id.to_owned();
                let window = self.window;
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let outcome = fx::fit_stagger(&source, &component, window);
                    let _ = tx.send(Suggestion {
                        component,
                        window,
                        source,
                        outcome,
                    });
                    ctx.request_repaint();
                });
            }
        });
        let Some(s) = &mut self.proposal else { return };
        if !s.matches(doc, id, self.window) {
            self.proposal = None;
            self.message = "源稿、组件或窗口已变化，请重新试算。".into();
            return;
        }
        match &mut s.outcome {
            Err(e) => {
                ui.colored_label(GOLD, format!("{e:#}"));
            }
            Ok((_, None)) => {
                ui.small("保留当前编排。没有同时满足事件、寿命和发射预算的改进。");
            }
            Ok((report, next)) => {
                ui.label(format!(
                    "预计峰值 {} → {}，寿命上界 {} → {}",
                    report["before"]["peak"],
                    report["after"]["peak"],
                    report["before"]["upper"],
                    report["after"]["upper"]
                ));
                if button(ui, "采用错峰") {
                    *doc = next.take().unwrap();
                    self.proposal = None;
                    self.message = "已应用。请回看运动节奏与实机轮廓，Ctrl+Z 撤销。".into();
                }
            }
        }
    }
    pub(super) fn cancel(&mut self) {
        self.drag = None;
    }
    fn plan(&self) -> Value {
        json!({"kind":MODES[self.mode].0,"start":self.start,"step":self.step,"snap":self.snap,"seed":self.seed,
     "origin":self.origin,"direction":self.direction,"reverse":self.reverse,"extend":self.extend})
    }
    pub(super) fn panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        c: &Definition,
        index: usize,
    ) -> Result<()> {
        let n = app.doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少时长")? as u32;
        let inst = index.checked_sub(1).and_then(|i| c.instances.get(i));
        let mut time = timing(c, index);
        let original = time;
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut self.chart, "负载图");
            ui.toggle_value(&mut self.show, "传播手柄");
            ui.small(format!("出场 {} 刻", time.start));
        });
        ui.collapsing("局部时间", |ui| {
            ui.add_enabled_ui(inst.is_none_or(|q| !q.locked), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        DragValue::new(&mut time.start)
                            .range(0..=n - 1)
                            .prefix("出场 "),
                    );
                    ui.add(
                        DragValue::new(&mut time.speed)
                            .range(0.125..=8.)
                            .speed(0.025)
                            .prefix("速度 ")
                            .suffix("×"),
                    );
                    ui.add(
                        DragValue::new(&mut time.repeat)
                            .range(1..=32)
                            .prefix("循环 "),
                    );
                });
                let mut end = time.to.unwrap_or(n);
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        DragValue::new(&mut time.from)
                            .range(0..=end - 1)
                            .prefix("源入 "),
                    );
                    if ui
                        .add(
                            DragValue::new(&mut end)
                                .range(time.from + 1..=n)
                                .prefix("源出 "),
                        )
                        .changed()
                    {
                        time.to = (end < n).then_some(end);
                    }
                    ui.add(
                        DragValue::new(&mut time.phase)
                            .range(0..=end - time.from - 1)
                            .prefix("相位 "),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        DragValue::new(&mut time.hold_in)
                            .range(0..=n - 1)
                            .prefix("首留 "),
                    );
                    ui.add(
                        DragValue::new(&mut time.hold_out)
                            .range(0..=n - 1)
                            .prefix("尾留 "),
                    );
                    if ui.small_button("复位").clicked() {
                        time = Timing::default();
                    }
                });
            });
            ui.small("源出不含该刻。首尾驻留按原间隔保持边界帧。风场仍按作品时间传播。");
        });
        if time != original {
            fx::set_timing(&mut app.doc, &c.id, inst.map(|q| q.id.as_str()), time)?;
        }
        ui.collapsing("群体节奏与错峰", |ui| -> Result<()> {
            ui.horizontal_wrapped(|ui| {
                for (k, (_, name)) in MODES.iter().enumerate() {
                    ui.selectable_value(&mut self.mode, k, *name);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut self.start)
                        .range(0..=n - 1)
                        .prefix("首刻 "),
                );
                if self.mode < 5 {
                    ui.add(
                        DragValue::new(&mut self.step)
                            .range(0.0..=72000.)
                            .speed(0.1)
                            .suffix(if matches!(self.mode, 1..=3) {
                                " 刻/格"
                            } else {
                                " 刻/份"
                            }),
                    );
                }
                ui.add(DragValue::new(&mut self.snap).range(1..=n).prefix("吸附 "));
            });
            if self.mode == 4 {
                ui.add(DragValue::new(&mut self.seed).prefix("种子 "));
            }
            if self.mode == 2 {
                ui.label("扩散中心");
                vector(ui, &mut self.origin);
            }
            if self.mode == 1 {
                ui.label("传播方向");
                vector(ui, &mut self.direction);
            }
            if self.mode == 3 {
                ui.small("按源到各副本的折线累计距离排布。");
            }
            ui.horizontal_wrapped(|ui| {
                if self.mode != 6 {
                    ui.checkbox(&mut self.reverse, "反向");
                } else {
                    self.reverse = false;
                    self.snap = 1;
                }
                ui.checkbox(&mut self.extend, "允许延长作品");
            });
            if button(ui, "编排起点") {
                fx::sequence(&mut app.doc, &c.id, &self.plan())?;
                self.message = "已写入出场时间，锁定和停用的副本保持原样".into();
            }
            ui.separator();
            self.stagger(ui, &mut app.doc, &c.id);
            ui.small(&self.message);
            Ok(())
        })
        .body_returned
        .transpose()?;
        if self.show {
            ui.small("在视口拖动橙色圆点移动扩散中心，拖动箭头决定波浪方向。按「编排起点」应用。");
        }
        Ok(())
    }
    pub(super) fn handles(&self) -> [Point; 2] {
        [
            self.origin,
            std::array::from_fn(|k| self.origin[k] + self.direction[k]),
        ]
    }
    pub(super) fn set_handle(&mut self, index: usize, p: Point) {
        if index == 0 {
            self.origin = p;
            self.mode = 2;
        } else {
            self.direction = std::array::from_fn(|k| p[k] - self.origin[k]);
            self.mode = 1;
        }
    }
}
fn timing(c: &Definition, i: usize) -> Timing {
    if i == 0 {
        c.timing.unwrap_or_default()
    } else {
        c.instances[i - 1].timing.unwrap_or_default()
    }
}
impl Studio {
    pub(in crate::studio::ride) fn component_lane(&mut self, ui: &mut Ui, height: f32, n: u32) {
        let Ok(defs) = fx::definitions(&self.doc) else {
            return;
        };
        let Some(c) = defs.get(self.ride.component.row) else {
            return self.load_chart(ui, height);
        };
        if self.ride.component.rhythm.chart {
            return self.load_chart(ui, height);
        }
        let count = c.instances.len() + 1;
        let visible = ((height - 24.) / 23.).floor().max(1.) as usize;
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        super::super::super::assembly::hit(resp.clone(), "组件时间条");
        self.tools.wheel(ui, rect);
        let left = rect.left() + 104.;
        let width = (rect.right() - left - 8.).max(4.);
        let paint = ui.painter_at(rect);
        let view = self.tools.view;
        let x = |t| view.x(t, left, width);
        let at = |p: Pos2| view.time(p.x, left, width).min(n - 1);
        let e = &mut self.ride.component;
        let rhythm = &mut e.rhythm;
        if e.copy < rhythm.first {
            rhythm.first = e.copy;
        }
        if e.copy >= rhythm.first + visible {
            rhythm.first = e.copy + 1 - visible;
        }
        rhythm.first = rhythm.first.min(count.saturating_sub(visible));
        let rows = visible.min(count);
        let row_h = ((height - 21.) / rows as f32).clamp(13., 34.);
        let font = FontId::proportional(12.);
        let top = rect.top() + 21.;
        paint.rect_filled(rect, 6, Color32::from_rgb(18, 26, 38));
        paint.text(
            rect.left_top() + vec2(10., 10.),
            Align2::LEFT_CENTER,
            "组件出场",
            font.clone(),
            DIM,
        );
        let plot = paint.with_clip_rect(Rect::from_min_max(pos2(left, rect.top()), rect.max));
        let span = view.end.saturating_sub(view.first);
        let divisions = span.clamp(1, 6);
        for j in 0..=divisions {
            let t = view.first + span * j / divisions;
            plot.vline(x(t), rect.y_range(), (1., DIM.gamma_multiply(0.16)));
            let last = j == divisions;
            plot.text(
                pos2(x(t) + if last { -3. } else { 3. }, top - 11.),
                if last {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                },
                t.to_string(),
                font.clone(),
                DIM,
            );
        }
        let pos = resp.interact_pointer_pos();
        if ui.input(|i| !i.focused || i.key_pressed(egui::Key::Escape))
            || rhythm.drag.as_ref().is_some_and(|v| v.doc != self.snapshot)
        {
            rhythm.drag = None;
        } else if (resp.clicked() || resp.drag_started())
            && let Some(p) = pos
        {
            let down = if resp.drag_started() {
                ui.input(|i| i.pointer.press_origin()).unwrap_or(p)
            } else {
                p
            };
            let index = rhythm.first + ((down.y - top) / row_h).floor().max(0.) as usize;
            if down.y < top && down.x >= left && resp.clicked() {
                self.jump(at(p));
                return;
            }
            if down.y >= top && index < count {
                e.copy = index;
                let locked = index != 0
                    && (c.instances[index - 1].locked || !c.instances[index - 1].enabled);
                if resp.drag_started() && !locked && down.x >= left {
                    self.running = false;
                    let start = timing(c, index).start;
                    rhythm.drag = Some(Slide {
                        doc: self.snapshot.clone(),
                        index,
                        start,
                        anchor: at(down),
                        at: start,
                    });
                } else if resp.clicked() && down.x >= left {
                    self.jump(at(p));
                    return;
                }
            }
        }
        if let Some(g) = &mut rhythm.drag
            && let Some(p) = pos
        {
            let dt = at(p) as i32 - g.anchor as i32;
            let snap = if ui.input(|i| i.modifiers.shift) {
                rhythm.snap.max(3)
            } else {
                1
            };
            g.at = ((((g.start as i32 + dt).max(0) as f64 / snap as f64).round() as u32) * snap)
                .min(n - 1);
        }
        for j in 0..rows {
            let i = j + rhythm.first;
            let inst = i.checked_sub(1).map(|i| &c.instances[i]);
            let mut time = timing(c, i);
            if let Some(g) = rhythm.drag.as_ref().filter(|d| d.index == i) {
                time.start = g.at;
            }
            let hue = if inst.is_some_and(|q| q.locked || !q.enabled) {
                DIM
            } else if i == e.copy {
                GOLD
            } else {
                MINT
            };
            let y = top + row_h * (j as f32 + 0.5);
            let label = inst.map_or_else(
                || "源".to_string(),
                |q| {
                    format!(
                        "{}{}",
                        if q.locked { "锁 " } else { "" },
                        q.id.chars().take(9).collect::<String>()
                    )
                },
            );
            paint.text(
                pos2(rect.left() + 10., y),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                hue,
            );
            let end = time.end(n).min(n);
            let band = Rect::from_min_max(
                pos2(x(time.start), y - row_h * 0.38),
                pos2(x(end - 1).max(x(time.start) + 3.), y + row_h * 0.38),
            );
            plot.rect_filled(band, 4, hue.gamma_multiply(0.24));
            plot.vline(band.left(), band.y_range(), (2., hue));
            for cycle in 1..time.repeat {
                plot.vline(
                    x(time.start + time.hold_in + time.length(n) * cycle),
                    band.y_range(),
                    (1., hue),
                );
            }
            plot.text(
                pos2(band.left().max(left) + 7., y),
                Align2::LEFT_CENTER,
                format!("{} 刻    {}×    {} 遍", time.start, time.speed, time.repeat),
                font.clone(),
                hue,
            );
        }
        plot.vline(x(self.tick), rect.y_range(), (1., Color32::WHITE));
        if resp.drag_stopped()
            && let Some(g) = rhythm.drag.take()
            && g.at != g.start
        {
            let mut time = timing(c, g.index);
            time.start = g.at;
            let mut doc = self.doc.clone();
            match fx::set_timing(
                &mut doc,
                &c.id,
                g.index.checked_sub(1).map(|i| c.instances[i].id.as_str()),
                time,
            ) {
                Ok(()) => {
                    self.commit_component(doc);
                }
                Err(err) => self.ride.component.error = format!("{err:#}"),
            }
        }
    }
}
