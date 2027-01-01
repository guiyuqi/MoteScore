//! One inspector for exposed controls, their input signals and the clip clock.
use super::*;
use mcfx::effect::ride::{
    Instance,
    param::{self, Binding, Parameter},
};

#[derive(Default)]
pub(super) struct Editor {
    index: usize,
    output: usize,
    time: bool,
}
pub(in crate::studio::ride) fn title<'a>(rows: &'a [(&str, &str)], id: &str) -> &'a str {
    rows.iter().find(|r| r.0 == id).map_or("未知", |r| r.1)
}
pub(in crate::studio::ride) fn picker(
    ui: &mut Ui,
    id: &str,
    key: &mut String,
    options: &[(&str, &str)],
) {
    ComboBox::from_id_salt(id)
        .selected_text(title(options, key))
        .width(110.)
        .show_ui(ui, |ui| {
            for &(v, t) in options {
                ui.selectable_value(key, v.to_owned(), t);
            }
        });
}

pub(in crate::studio::ride) fn graph(
    ui: &mut Ui,
    curve: &mut Vec<[f64; 2]>,
    range: (f64, f64),
    clock: bool,
) {
    if curve.is_empty() {
        return;
    }
    // Keep the viewport fixed during drags. Endpoints can be edited numerically.
    let (rect, r) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 88.),
        egui::Sense::click_and_drag(),
    );
    let plot = rect.shrink(8.);
    let a = curve[0][0];
    let b = curve.last().unwrap()[0].max(a + 1e-6);
    let lo = if clock {
        0.
    } else {
        curve.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min)
    };
    let hi = if clock {
        1.
    } else {
        curve.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max)
    };
    let pad = ((hi - lo) * 0.18).max(0.2);
    let natural = if clock {
        (0., 1.)
    } else {
        ((lo - pad).max(range.0), (hi + pad).min(range.1))
    };
    let drag_id = r.id.with("bound");
    let axis = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_insert_with(drag_id, || natural));
    let (lo, hi) = if r.dragged() {
        axis
    } else {
        ui.ctx().data_mut(|d| d.insert_temp(drag_id, natural));
        natural
    };
    let to_screen = |p: [f64; 2]| {
        egui::pos2(
            plot.left() + plot.width() * ((p[0] - a) / (b - a)) as f32,
            plot.bottom() - plot.height() * ((p[1] - lo) / (hi - lo).max(1e-9)) as f32,
        )
    };
    let paint = ui.painter_at(rect);
    paint.rect_filled(rect, 4., egui::Color32::from_rgb(11, 21, 32));
    for j in 0..5 {
        paint.hline(
            plot.x_range(),
            plot.top() + plot.height() * j as f32 / 4.,
            (1., DIM.gamma_multiply(0.16)),
        );
    }
    for pair in curve.windows(2) {
        paint.line_segment([to_screen(pair[0]), to_screen(pair[1])], (1.6, MINT));
    }
    for &k in curve.iter() {
        paint.circle_filled(to_screen(k), 3.8, MINT);
    }
    let from_screen = |p: egui::Pos2| {
        [
            a + (b - a) * f64::from(((p.x - plot.left()) / plot.width()).clamp(0., 1.)),
            (lo + (hi - lo) * f64::from(((plot.bottom() - p.y) / plot.height()).clamp(0., 1.)))
                .clamp(range.0, range.1),
        ]
    };
    let key = r.id.with("drag");
    if r.drag_started()
        && let Some(pos) = ui.input(|i| i.pointer.press_origin())
    {
        let i = curve
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                to_screen(**a)
                    .distance(pos)
                    .total_cmp(&to_screen(**b).distance(pos))
            })
            .map(|v| v.0)
            .unwrap();
        ui.ctx().data_mut(|d| d.insert_temp(key, i));
    }
    if r.dragged()
        && let Some(i) = ui.ctx().data(|d| d.get_temp::<usize>(key))
        && i < curve.len()
        && let Some(pt) = r.interact_pointer_pos()
    {
        let [x, y] = from_screen(pt);
        if i > 0 && i + 1 < curve.len() {
            if curve[i - 1][0] < x && x < curve[i + 1][0] {
                curve[i][0] = x;
            }
            curve[i][1] = if clock {
                y.clamp(curve[i - 1][1], curve[i + 1][1])
            } else {
                y
            };
        } else if !clock {
            curve[i][1] = y;
        }
    }
    if r.double_clicked()
        && curve.len() < (if clock { 32 } else { 64 })
        && let Some(pt) = r.interact_pointer_pos()
    {
        let p = from_screen(pt);
        let i = curve.partition_point(|v| v[0] < p[0]);
        if i > 0
            && i < curve.len()
            && curve[i][0] > p[0]
            && (!clock || (curve[i - 1][1]..=curve[i][1]).contains(&p[1]))
        {
            curve.insert(i, p);
        }
    }
    ui.small("拖动控制点 · 双击线图插点");
    ui.collapsing("编辑节点数值", |ui| {
        let n = curve.len();
        let mut remove = None;
        for (i, p) in curve.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let fixed = clock && (i == 0 || i + 1 == n);
                ui.add_enabled(
                    !fixed,
                    DragValue::new(&mut p[0]).speed(0.01).max_decimals(6),
                );
                ui.label("对应");
                ui.add_enabled(
                    !fixed,
                    DragValue::new(&mut p[1])
                        .speed(0.01)
                        .range(range.0..=range.1)
                        .max_decimals(6),
                );
                if !fixed && n > 1 && ui.small_button("删除").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            curve.remove(i);
        }
        if !clock && n < 64 && ui.button("末尾加点").clicked() {
            let [x, y] = *curve.last().unwrap();
            curve.push([x + 1., y]);
        }
    });
}

fn auto_curve(p: &Parameter, duration: u32, hits: &[Instance]) -> Vec<[f64; 2]> {
    let high = match p.source.as_str() {
        "angle" => 90.,
        "order" => hits.len().max(2) as f64,
        "timeline" => duration.saturating_sub(1).max(1) as f64,
        "distance" => 8.,
        "speed" | "horizontal" | "vertical" | "acceleration" => 0.2,
        _ => 1.,
    };
    let mid = p.value;
    let range = (p.max - p.min) * 0.15;
    vec![
        [
            if p.source == "order" { 1. } else { 0. },
            (mid - range).max(p.min),
        ],
        [high, (mid + range).min(p.max)],
    ]
}
fn initial(p: &Parameter, out: &str) -> Vec<[f64; 2]> {
    let (a, b) = match out {
        "delay" => (0., 6.),
        "turn" => (0., 45.),
        "duration" => (1., 1.5),
        _ => (0.5, 1.5),
    };
    vec![[p.min, a], [p.max, b]]
}
fn setup(ui: &mut Ui, p: &mut Parameter, duration: u32, hits: &[Instance]) {
    ui.text_edit_singleline(&mut p.label);
    ui.horizontal(|ui| {
        ui.checkbox(&mut p.exposed, "对外显示");
        ui.checkbox(&mut p.handle, "视口手柄");
    });
    ui.horizontal(|ui| {
        ui.label("范围");
        ui.add(DragValue::new(&mut p.min).speed(0.01));
        ui.add(DragValue::new(&mut p.max).speed(0.01));
    });
    if p.max <= p.min {
        return;
    }
    p.value = p.value.clamp(p.min, p.max);
    let source = p.source.clone();
    picker(ui, "source", &mut p.source, &param::INPUTS);
    if source != p.source {
        p.curve = if p.source == "manual" {
            vec![]
        } else {
            auto_curve(p, duration, hits)
        };
    }
    if p.source == "random" {
        ui.add(DragValue::new(&mut p.seed).prefix("种子 "));
    }
    if p.source == "distance" {
        ui.horizontal(|ui| {
            for x in &mut p.origin {
                ui.add(DragValue::new(x).speed(0.01));
            }
        });
    }
    if p.source != "manual" {
        ui.small(if p.source == "timeline" {
            "按作品刻取值 · 只在触点采样"
        } else {
            "输入与参数值"
        });
        if p.curve.is_empty() && ui.button("建立输入映射").clicked() {
            p.curve = auto_curve(p, duration, hits);
        }
        ui.push_id("in", |ui| graph(ui, &mut p.curve, (p.min, p.max), false));
    }
}

// The default slider rounds even without input. That can turn a sampled
// driver into a persistent override just by displaying the inspector.
fn slider(value: &mut f64, range: std::ops::RangeInclusive<f64>) -> egui::Slider<'_> {
    egui::Slider::new(value, range).clamping(egui::SliderClamping::Edits)
}

fn time(ui: &mut Ui, c: &mut Clip, focus: &str) {
    let mut duration = c.duration.unwrap_or(1.);
    if ui
        .add(
            slider(&mut duration, 0.25..=4.)
                .text("全段时长")
                .step_by(0.01),
        )
        .changed()
    {
        c.duration = Some(duration);
    }
    if !focus.is_empty() {
        let mut local = c.time_overrides.get(focus).copied().unwrap_or(duration);
        if ui
            .add(slider(&mut local, 0.25..=4.).text("本次时长").step_by(0.01))
            .changed()
        {
            c.time_overrides.insert(focus.into(), local);
        }
        if c.time_overrides.contains_key(focus) && ui.small_button("跟随全段").clicked() {
            c.time_overrides.remove(focus);
        }
    }
    ui.small("拖动整组色条右端只调整本次。触点与起笔不动，不重复发射。");
    ui.horizontal_wrapped(|ui| {
        for (name, knots) in [
            ("匀速", vec![]),
            ("先快后慢", vec![[0.5, 0.28]]),
            ("先慢后快", vec![[0.5, 0.72]]),
            ("中段放缓", vec![[0.45, 0.3], [0.55, 0.7]]),
            // No integer source tick fits inside this open interval, even at
            // the maximum 72,000 tick document length. Keep x strictly ordered.
            ("停顿", vec![[0.5, 0.3], [0.500005, 0.7]]),
        ] {
            if ui.button(name).clicked() {
                c.warp = if knots.is_empty() {
                    vec![]
                } else {
                    [vec![[0., 0.]], knots, vec![[1., 1.]]].concat()
                };
            }
        }
    });
    ui.small("源进度与播放进度");
    let mut keys = if c.warp.is_empty() {
        vec![[0., 0.], [1., 1.]]
    } else {
        c.warp.clone()
    };
    graph(ui, &mut keys, (0., 1.), true);
    if !c.warp.is_empty() || keys.len() > 2 {
        c.warp = keys;
    }
}

impl Editor {
    fn panel(&mut self, ui: &mut Ui, c: &mut Clip, hits: &[Instance], focus: &str, duration: u32) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.time, false, "力度与映射");
            hit(ui.selectable_value(&mut self.time, true, "变速"), "变速");
        });
        if self.time {
            time(ui, c, focus);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if c.params.len() < 16 && button(ui, "新建力度") {
                let id = (1..)
                    .map(|i| {
                        if i == 1 {
                            "impact".to_owned()
                        } else {
                            format!("impact{i}")
                        }
                    })
                    .find(|id| c.params.iter().all(|p| p.id != *id))
                    .unwrap();
                let mut p = Parameter {
                    id,
                    label: "力度".into(),
                    handle: true,
                    ..Default::default()
                };
                p.bindings.push(Binding {
                    channel: "scale".into(),
                    curve: initial(&p, "scale"),
                    event: None,
                });
                self.index = c.params.len();
                c.params.push(p);
                self.output = 0;
            }
            for (i, p) in c.params.iter().enumerate() {
                if ui
                    .selectable_value(
                        &mut self.index,
                        i,
                        if p.label.is_empty() { &p.id } else { &p.label },
                    )
                    .clicked()
                {
                    self.output = 0;
                }
            }
        });
        if c.params.is_empty() {
            ui.label("一个力度可以同时驱动水纹半径、飞溅高度和映光。先新建力度，再添加输出。");
            return;
        }
        self.index = self.index.min(c.params.len() - 1);
        let p = &mut c.params[self.index];
        if let Some(h) = hits.iter().find(|h| h.key == focus) {
            let actual = h.motion.values.get(&p.id).copied().unwrap_or(p.value);
            let mut local = actual;
            ui.horizontal_wrapped(|ui| {
                if button(ui, "本次加重") {
                    p.overrides
                        .insert(focus.into(), (actual + (p.max - p.min) * 0.1).min(p.max));
                }
                if p.overrides.contains_key(focus) && button(ui, "恢复联动") {
                    p.overrides.remove(focus);
                }
            });
            if ui
                .add(
                    slider(&mut local, p.min..=p.max)
                        .text("本次")
                        .max_decimals(4),
                )
                .changed()
            {
                p.overrides.insert(focus.into(), local);
            }
        }
        if p.source == "manual" {
            ui.add(
                slider(&mut p.value, p.min..=p.max)
                    .text("全段")
                    .max_decimals(4),
            );
        }
        ui.horizontal_wrapped(|ui| {
            for h in hits.iter().take(12) {
                if let Some(v) = h.motion.values.get(&p.id) {
                    ui.colored_label(
                        if h.key == focus { MINT } else { DIM },
                        format!("{}t {:.2}", h.contact.tick, v),
                    );
                }
            }
        });
        ui.collapsing("名称、范围与驱动源", |ui| {
            setup(ui, p, duration, hits)
        });
        ui.separator();
        ui.label("参数与图层输出");
        ui.horizontal_wrapped(|ui| {
            for (i, b) in p.bindings.iter().enumerate() {
                ui.selectable_value(&mut self.output, i, title(&param::OUTPUTS, &b.channel));
            }
        });
        if p.bindings.len() < 32
            && button(ui, "添加输出")
            && let Some((event, ch)) = std::iter::once(None)
                .chain(c.events.iter().cloned().map(Some))
                .find_map(|event| {
                    param::OUTPUTS
                        .iter()
                        .find(|(ch, _)| {
                            !p.bindings
                                .iter()
                                .any(|b| b.event == event && b.channel == *ch)
                        })
                        .map(|(ch, _)| (event, *ch))
                })
        {
            self.output = p.bindings.len();
            p.bindings.push(Binding {
                event,
                channel: ch.into(),
                curve: initial(p, ch),
            });
        }
        self.output = self.output.min(p.bindings.len().saturating_sub(1));
        let mut remove = false;
        if let Some(b) = p.bindings.get_mut(self.output) {
            let old = b.channel.clone();
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("event")
                    .selected_text(b.event.as_deref().unwrap_or("全组"))
                    .width(84.)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut b.event, None, "全组");
                        for e in &c.events {
                            ui.selectable_value(&mut b.event, Some(e.clone()), e);
                        }
                    });
                picker(ui, "channel", &mut b.channel, &param::OUTPUTS);
            });
            if b.channel != old {
                let k = b.channel.clone();
                let curve = initial(p, &k);
                p.bindings[self.output].curve = curve;
            }
            let b = &mut p.bindings[self.output];
            ui.push_id(("out", self.index, self.output), |ui| {
                graph(ui, &mut b.curve, param::bounds(&b.channel), false)
            });
            remove = ui.small_button("删除输出").clicked();
        }
        if remove {
            p.bindings.remove(self.output);
        }
        if ui.small_button("删除此参数").clicked() {
            c.params.remove(self.index);
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui, app: &mut Studio, c: &mut Clip, hits: &[Instance]) {
        let old = c.clone();
        self.panel(
            ui,
            c,
            hits,
            &app.ride.instance,
            app.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32,
        );
        if *c != old {
            app.ride_property(Edit::Clip { clip: c.clone() });
        }
    }
}

#[test]
fn params86_reading_sliders_keeps_drivers_and_precise_values() -> Result<()> {
    let mut app = Studio::fresh()?;
    app.load(include_bytes!("../../../../../examples/bell86.mcfx.json"))?;
    let mut clip = owner(&app.doc, "pulse").unwrap();
    let hits = &app.effect.ride_plan.instances;
    let focus = &hits
        .iter()
        .find(|h| h.event == "pulse" && h.contact.tick == 183)
        .unwrap()
        .key;
    let ctx = egui::Context::default();
    let mut editor = Editor::default();
    let inspect = |editor: &mut Editor, clip: &mut Clip| {
        let old = clip.clone();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                editor.panel(ui, clip, hits, focus, 320);
            });
        });
        assert_eq!(clip.params[0].overrides, old.params[0].overrides);
        assert_eq!(*clip, old);
    };
    inspect(&mut editor, &mut clip);
    clip.params[0].source = "manual".into();
    clip.params[0].curve.clear();
    clip.params[0].value = 0.123456;
    inspect(&mut editor, &mut clip);
    editor.time = true;
    clip.duration = Some(1.23456);
    clip.time_overrides.insert(focus.clone(), 0.98765);
    inspect(&mut editor, &mut clip);
    Ok(())
}
