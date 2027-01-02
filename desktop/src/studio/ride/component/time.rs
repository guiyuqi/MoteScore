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
// Match the compiler defaults for sparse saved plans. A new, unlinked UI
// session still starts with its historical random seed of 7.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Plan {
    kind: String,
    step: f64,
    origin: Point,
    direction: Point,
    snap: u32,
    seed: u32,
    start: u32,
    reverse: bool,
    extend: bool,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            kind: "order".into(),
            step: 6.,
            origin: [0.; 3],
            direction: [1., 0., 0.],
            snap: 1,
            seed: 1,
            start: 0,
            reverse: false,
            extend: false,
        }
    }
}
struct Linked {
    id: String,
    source: Value,
    saved: Plan,
    unlinked: Plan,
}
pub(super) struct Rhythm {
    draft: Plan,
    linked: Option<Linked>,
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
            draft: Plan {
                seed: 7,
                ..Default::default()
            },
            linked: None,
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
    // A member selection or a position edit must not throw away an unapplied
    // handle drag. Switching groups, undo and redo must reload the saved rule.
    fn sync_link(&mut self, c: &Definition) -> Result<()> {
        if let Some(source) = &c.sequence {
            if self
                .linked
                .as_ref()
                .is_some_and(|l| l.id == c.id && l.source == *source)
            {
                return Ok(());
            }
            let saved: Plan = serde_json::from_value(source.clone())?;
            let unlinked = self
                .linked
                .take()
                .map_or_else(|| self.draft.clone(), |l| l.unlinked);
            self.draft = saved.clone();
            self.linked = Some(Linked {
                id: c.id.clone(),
                source: source.clone(),
                saved,
                unlinked,
            });
        } else if let Some(old) = self.linked.take() {
            self.draft = if old.id == c.id {
                old.saved
            } else {
                old.unlinked
            };
        } else {
            return Ok(());
        }
        self.message.clear();
        self.cancel();
        Ok(())
    }
    fn pending(&self) -> bool {
        self.linked.as_ref().is_some_and(|l| l.saved != self.draft)
    }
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
    pub(super) fn sliding(&self) -> bool {
        self.drag.is_some()
    }
    pub(super) fn cancel(&mut self) {
        self.drag = None;
    }
    fn plan(&self) -> Value {
        json!(self.draft)
    }
    pub(super) fn panel(
        &mut self,
        app: &mut Studio,
        ui: &mut Ui,
        c: &Definition,
        index: usize,
    ) -> Result<()> {
        self.sync_link(c)?;
        let linked = c.sequence.is_some();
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
            if linked {
                ui.small("联动中 · 在群体节奏中固定起点后可单独拖动");
            }
        });
        ui.collapsing("局部时间", |ui| {
            ui.add_enabled_ui(
                c.sequence.is_none() && inst.is_none_or(|q| !q.locked),
                |ui| {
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
                },
            );
            ui.small("源出不含该刻。首尾驻留按原间隔保持边界帧。风场仍按作品时间传播。");
        });
        if time != original {
            fx::set_timing(&mut app.doc, &c.id, inst.map(|q| q.id.as_str()), time)?;
        }
        ui.collapsing("群体节奏与错峰", |ui| -> Result<()> {
            let draft = &mut self.draft;
            ui.horizontal_wrapped(|ui| {
                for (kind, name) in MODES {
                    if ui.selectable_label(draft.kind == kind, name).clicked() {
                        draft.kind = kind.into();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut draft.start)
                        .range(0..=n - 1)
                        .prefix("首刻 "),
                );
                if !matches!(draft.kind.as_str(), "sync" | "converge") {
                    let distance = matches!(draft.kind.as_str(), "wave" | "radial" | "path");
                    ui.add(
                        DragValue::new(&mut draft.step)
                            .range(0.0..=72000.)
                            .speed(0.1)
                            .suffix(if distance { " 刻/格" } else { " 刻/份" }),
                    );
                }
                let max_snap = if linked { 72000 } else { n };
                ui.add(
                    DragValue::new(&mut draft.snap)
                        .range(1..=max_snap)
                        .prefix("吸附 "),
                );
            });
            if draft.kind == "scatter" {
                ui.add(DragValue::new(&mut draft.seed).prefix("种子 "));
            }
            if draft.kind == "radial" {
                ui.label("扩散中心");
                vector(ui, &mut draft.origin);
            }
            if draft.kind == "wave" {
                ui.label("传播方向");
                vector(ui, &mut draft.direction);
            }
            if draft.kind == "path" {
                ui.small("按源到各副本的折线累计距离排布。");
            }
            ui.horizontal_wrapped(|ui| {
                if draft.kind != "converge" {
                    ui.checkbox(&mut draft.reverse, "反向");
                } else {
                    draft.reverse = false;
                    draft.snap = 1;
                }
                if !linked {
                    ui.checkbox(&mut draft.extend, "允许延长作品");
                }
            });
            if linked {
                let pending = self.pending();
                if pending {
                    ui.colored_label(GOLD, "参数待更新，切换组件会放弃本次调整。");
                }
                ui.horizontal_wrapped(|ui| -> Result<()> {
                    if ui
                        .add_enabled_ui(pending, |ui| button(ui, "更新联动"))
                        .inner
                    {
                        fx::motion::link(&mut app.doc, &c.id, self.plan())?;
                    }
                    if pending {
                        if button(ui, "还原参数")
                            && let Some(l) = &self.linked
                        {
                            self.draft = l.saved.clone();
                        }
                    } else if button(ui, "固定联动起点") {
                        fx::motion::link(&mut app.doc, &c.id, Value::Null)?;
                    }
                    Ok(())
                })
                .inner?;
            } else if !self.draft.extend && button(ui, "联动阵列与起点") {
                fx::motion::link(&mut app.doc, &c.id, self.plan())?;
            }
            if !linked && button(ui, "编排起点") {
                fx::sequence(&mut app.doc, &c.id, &self.plan())?;
                self.message = "已写入出场时间，锁定和停用的副本保持原样".into();
            }
            ui.separator();
            if !linked {
                self.stagger(ui, &mut app.doc, &c.id);
            }
            ui.small(&self.message);
            Ok(())
        })
        .body_returned
        .transpose()?;
        if self.show {
            let action = if linked {
                "更新联动"
            } else {
                "编排起点"
            };
            ui.small(format!(
                "拖动橙色圆点移动扩散中心，拖动箭头决定波浪方向。按「{action}」应用。"
            ));
        }
        Ok(())
    }
    pub(super) fn handles(&self) -> [Point; 2] {
        [
            self.draft.origin,
            std::array::from_fn(|k| self.draft.origin[k] + self.draft.direction[k]),
        ]
    }
    pub(super) fn set_handle(&mut self, index: usize, p: Point) {
        if index == 0 {
            self.draft.origin = p;
            self.draft.kind = "radial".into();
        } else {
            self.draft.direction = std::array::from_fn(|k| p[k] - self.draft.origin[k]);
            self.draft.kind = "wave".into();
        }
    }
}
fn can_slide(c: &Definition, i: usize) -> bool {
    c.sequence.is_none()
        && (i == 0
            || c.instances
                .get(i - 1)
                .is_some_and(|q| q.enabled && !q.locked))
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
        if self.ride.component.trail.open {
            return self.trail_lane(ui, height, n);
        }
        if self.ride.component.wake.open {
            return self.wake_lane(ui, height, n, c);
        }
        if self.ride.component.formation.open {
            return self.swarm_lane(ui, height, n, c);
        }
        if self.ride.component.encounter.open {
            return self.encounter_lane(ui, height, n);
        }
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
            if c.sequence.is_some() {
                "出场 · 联动"
            } else {
                "组件出场"
            },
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
            || rhythm
                .drag
                .as_ref()
                .is_some_and(|v| v.doc != self.snapshot || !can_slide(c, v.index))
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
                if resp.drag_started() && can_slide(c, index) && down.x >= left {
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
                rhythm.draft.snap.max(3)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn leaves() -> Value {
        json!({"timeline":{"duration_ticks":320},"components":[{
            "id":"motif","layers":["mark"],
            "instances":[{"id":"second","offset":[2,0,0]},{"id":"third","offset":[4,0,0]}],
            "sequence":{"kind":"wave","direction":[1,0,0],"step":18,"snap":3}
        }]})
    }

    #[test]
    fn linked_wave_loads_from_source_and_only_updates_on_apply() -> Result<()> {
        let original = leaves();
        let mut doc = original.clone();
        let mut editor = Rhythm::default();
        let c = &fx::definitions(&doc)?[0];
        editor.sync_link(c)?;
        assert_eq!(editor.draft.kind, "wave");
        assert_eq!((editor.draft.step, editor.draft.snap), (18., 3));
        assert_eq!(timing(c, 1).start, 36);
        assert!(!editor.pending());
        assert!(!(0..3).any(|i| can_slide(c, i)));

        editor.set_handle(1, [-1., 0., 0.]);
        editor.sync_link(c)?;
        assert!(editor.pending());
        assert_eq!(doc, original);
        fx::motion::link(&mut doc, &c.id, editor.plan())?;
        let reverse = &fx::definitions(&doc)?[0];
        editor.sync_link(reverse)?;
        assert_eq!([0, 1, 2].map(|i| timing(reverse, i).start), [72, 36, 0]);
        assert!(!editor.pending());
        editor.set_handle(1, [0.; 3]);
        let before = doc.clone();
        assert!(fx::motion::link(&mut doc, &c.id, editor.plan()).is_err());
        assert_eq!(doc, before);
        assert!(editor.pending());

        // Undo the applied update. The saved rule takes precedence over a draft.
        editor.sync_link(c)?;
        assert_eq!(editor.handles()[1], [1., 0., 0.]);
        assert!(!editor.pending());
        let mut fixed = original;
        fx::motion::link(&mut fixed, &c.id, Value::Null)?;
        let mut plain = fx::definitions(&fixed)?.remove(0);
        editor.sync_link(&plain)?;
        assert_eq!(timing(&plain, 1).start, 36);
        assert!((0..3).all(|i| can_slide(&plain, i)));
        plain.instances[0].locked = true;
        plain.instances[1].enabled = false;
        assert!(!can_slide(&plain, 1) && !can_slide(&plain, 2));
        Ok(())
    }

    #[test]
    fn linked_controls_do_not_leak_between_groups_or_replace_unlinked_defaults() -> Result<()> {
        let mut editor = Rhythm::default();
        let defaults = editor.plan();
        assert_eq!(defaults["kind"], "order");
        assert_eq!(defaults["seed"], 7);
        let mut c = fx::definitions(&leaves())?.remove(0);
        editor.sync_link(&c)?;
        editor.set_handle(0, [3., 1., 0.]);
        c.id = "other".into();
        editor.sync_link(&c)?;
        assert!(!editor.pending());
        assert_eq!(editor.handles()[0], [0.; 3]);
        c.sequence = Some(json!({"kind":"scatter","reverse":true}));
        editor.sync_link(&c)?;
        assert_eq!(editor.draft.kind, "scatter");
        assert!(editor.draft.reverse);
        assert_eq!(editor.draft.seed, 1);
        c.id = "plain".into();
        c.sequence = None;
        editor.sync_link(&c)?;
        assert_eq!(editor.plan(), defaults);
        Ok(())
    }
}
