//! A signal belongs to the score. Targets carry the artistic mapping.
use super::clips::params::{graph, picker, title};
use super::*;
use crate::view::Camera;
use egui::{Align2, Color32, FontId, Sense, pos2, vec2};
use mcfx::effect::ride::modulation::{
    Binding, CHANNELS, CLOCKS, Modulator, SHAPES, bounds, displacement,
};
#[derive(Default)]
pub(super) struct Editor {
    pub open: bool,
    track: usize,
    output: usize,
    grab: Option<Grab>,
    clipboard: Option<Modulator>,
    from: String,
    borrowed: Vec<Modulator>,
}
struct Grab {
    src: Vec<u8>,
    handle: usize,
    start: egui::Pos2,
    camera: Camera,
    rect: egui::Rect,
    original: Modulator,
    draft: Modulator,
}
fn mapping(id: &str) -> Vec<[f64; 2]> {
    match id {
        "x" | "y" | "z" => vec![[0., 0.], [1., 0.6]],
        "turn" => vec![[0., -20.], [1., 20.]],
        "grain" => vec![[0., 0.65], [1., 1.]],
        _ => vec![[0., 0.55], [1., 1.15]],
    }
}
fn new_binding(d: &Value, more: bool) -> Option<Binding> {
    let layers = options(d, "emitters");
    let clips = options(d, "response_clips");
    let target = if more && !clips.is_empty() {
        json!({"clip":clips[0].0})
    } else {
        json!({"layer":layers.get(usize::from(more)).or_else(||layers.first())?.0})
    };
    let channel = if more { "width" } else { "light" };
    let mut row = target;
    row["channel"] = json!(channel);
    row["curve"] = json!(mapping(channel));
    serde_json::from_value(row).ok()
}
fn borrow_wave(target: &mut Modulator, source: &Modulator) {
    *target = Modulator {
        id: target.id.clone(),
        label: target.label.clone(),
        bindings: target.bindings.clone(),
        enabled: target.enabled,
        locked: target.locked,
        clock: if target.bindings.iter().any(|b| b.ride.is_some()) {
            "global".into()
        } else {
            source.clock.clone()
        },
        ..source.clone()
    };
}
fn create(d: &Value, n: u32) -> Option<Modulator> {
    let id = unique(d, "mod");
    let end = n.saturating_sub(1).max(2);
    serde_json::from_value(
        json!({"id":id,"label":format!("风息 · {id}"),"shape":"curve",
        "curve":[[0,0],[end/2,1],[end,0]],"bindings":[new_binding(d,false)?]}),
    )
    .ok()
}
fn target(b: &Binding) -> (&str, &str) {
    if let Some(v) = &b.clip {
        ("片段", v)
    } else if let Some(v) = &b.ride {
        ("轨迹", v)
    } else {
        ("图层", b.layer.as_deref().unwrap_or(""))
    }
}
fn binding(ui: &mut Ui, d: &Value, b: &mut Binding, global: bool) {
    let old = target(b);
    let mut change = None;
    ComboBox::from_id_salt("destination")
        .width(211.)
        .selected_text(format!("{} · {}", old.0, old.1))
        .show_ui(ui, |ui| {
            for (category, key) in [
                ("图层", "emitters"),
                ("片段", "response_clips"),
                ("轨迹", "rides"),
            ] {
                if !global && key == "rides" {
                    continue;
                }
                for (id, label) in options(d, key) {
                    if ui
                        .selectable_label(
                            old == (category, id.as_str()),
                            format!("{category} · {label}"),
                        )
                        .clicked()
                        && old != (category, id.as_str())
                    {
                        change = Some((key, id))
                    }
                }
            }
        });
    let was = b.channel.clone();
    if let Some((key, id)) = change {
        b.key = None;
        b.pivot = None;
        b.layer = (key == "emitters").then(|| id.clone());
        b.clip = (key == "response_clips").then(|| id.clone());
        b.ride = (key == "rides").then_some(id);
        if b.ride.is_some() && !displacement(&b.channel) {
            b.channel = "x".into();
        }
    }
    ui.horizontal(|ui| {
        let channels = if b.ride.is_some() {
            &CHANNELS[9..]
        } else {
            &CHANNELS[..]
        };
        picker(ui, "channel", &mut b.channel, channels);
        ui.add(
            DragValue::new(&mut b.delay)
                .range(-72000..=72000)
                .prefix("错开 ")
                .suffix(" 刻"),
        );
    });
    if b.channel != was {
        b.curve = mapping(&b.channel);
    }
    graph(ui, &mut b.curve, bounds(&b.channel), false);
    let mut fixed = b.position.is_some();
    if ui.checkbox(&mut fixed, "单独指定采样位置").changed() {
        b.position = fixed.then_some([0.; 3])
    }
    if let Some(pos) = &mut b.position {
        vector(ui, pos);
    }
    let group = b.clip.as_ref().and_then(|id| {
        d["response_clips"]
            .as_array()?
            .iter()
            .find(|r| r["id"] == *id)
    });
    let repeat =
        d["responses"].as_array().into_iter().flatten().any(|r| {
            b.layer.as_ref().is_some_and(|k| r["target"] == *k) && r["repeat"].is_object()
        });
    if group.is_some() || repeat {
        let mut single = b.key.is_some();
        if ui.checkbox(&mut single, "只作用于一个触点").changed() {
            b.key = single.then(|| "k0".into())
        }
        if let Some(key) = &mut b.key {
            ui.text_edit_singleline(key);
        }
    } else if b.layer.is_some() {
        let mut local = b.pivot.is_some();
        if ui.checkbox(&mut local, "指定造型中心").changed() {
            b.pivot = local.then_some([0.; 3])
        }
        if let Some(p) = &mut b.pivot {
            vector(ui, p);
        }
    }
}
fn signal(ui: &mut Ui, m: &mut Modulator, n: u32) {
    let routed = m.bindings.iter().any(|b| b.ride.is_some());
    ui.horizontal(|ui| {
        ui.add_enabled_ui(!routed, |ui| picker(ui, "clock", &mut m.clock, &CLOCKS));
        picker(ui, "shape", &mut m.shape, &SHAPES);
    });
    if routed {
        ui.small("位移先于触点计算，轨迹使用作品时间。");
    }
    match m.shape.as_str() {
        "curve" => {
            if m.curve.is_empty() {
                m.curve = vec![[0., 0.], [n.saturating_sub(1).max(1) as f64, 1.]]
            }
            graph(ui, &mut m.curve, (0., 1.), false)
        }
        "envelope" => {
            ui.horizontal_wrapped(|ui| {
                for (p, label) in [
                    (&mut m.attack, "起 "),
                    (&mut m.hold, "停 "),
                    (&mut m.release, "收 "),
                ] {
                    ui.add(
                        DragValue::new(p)
                            .range(0..=72000)
                            .prefix(label)
                            .suffix(" 刻"),
                    );
                }
            });
        }
        _ => {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    DragValue::new(&mut m.period)
                        .range(1.0..=72000.)
                        .speed(0.1)
                        .prefix("周期 "),
                );
                ui.add(
                    DragValue::new(&mut m.phase)
                        .range(-1024.0..=1024.)
                        .speed(0.01)
                        .prefix("相位 "),
                );
                if m.shape == "noise" {
                    ui.add(DragValue::new(&mut m.seed).prefix("种子 "));
                }
            });
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.add(
            DragValue::new(&mut m.gain)
                .speed(0.01)
                .range(0.0..=8.)
                .prefix("增益 "),
        );
        ui.add(
            DragValue::new(&mut m.bias)
                .speed(0.01)
                .range(-8.0..=8.)
                .prefix("偏置 "),
        );
        ui.add(
            DragValue::new(&mut m.delay)
                .range(-72000..=72000)
                .prefix("延迟 "),
        );
        ui.add(DragValue::new(&mut m.smooth).range(0..=32).prefix("平滑 "));
    });
    ui.collapsing("空间传播与衰减", |ui| {
        ui.small("视口可拖动风源和方向。速度 0 同步，半径 0 无衰减。");
        ui.label("风源");
        vector(ui, &mut m.origin);
        ui.label("方向");
        vector(ui, &mut m.direction);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                DragValue::new(&mut m.speed)
                    .range(0.0..=30000000.)
                    .speed(0.002)
                    .prefix("格/刻 "),
            );
            ui.add(
                DragValue::new(&mut m.range)
                    .range(0.0..=30000000.)
                    .speed(0.05)
                    .prefix("半径 "),
            );
        });
    });
}
impl Studio {
    // The inspector edits the authored binding. The plot, viewport and
    // readout use the resolved copy with its position, delay and strength.
    fn preview_binding<'a>(&'a self, m: &'a Modulator, i: usize) -> &'a Binding {
        let b = &m.bindings[i];
        if !self.doc["components"].is_array() {
            return b;
        }
        self.effect
            .ride_plan
            .modulators
            .iter()
            .find(|row| row.id == m.id)
            .and_then(|row| row.bindings.get(i))
            .filter(|v| {
                v.ride == b.ride
                    && v.layer == b.layer
                    && v.clip == b.clip
                    && v.channel == b.channel
                    && v.key == b.key
            })
            .unwrap_or(b)
    }
    fn current_mod(&self) -> Option<Modulator> {
        // The runtime adds a binding for every generated copy and moves
        // adopted sampling anchors. Editing those would bake the expansion
        // into the source and apply it a second time on the next parse.
        if self.doc["components"].is_array() {
            let rows = self.doc["modulators"].as_array()?;
            let row = rows.get(self.ride.signal.track.min(rows.len().saturating_sub(1)))?;
            return serde::Deserialize::deserialize(row).ok();
        }
        let mods = &self.effect.ride_plan.modulators;
        mods.get(self.ride.signal.track.min(mods.len().saturating_sub(1)))
            .cloned()
    }
    pub(super) fn modulation_inspector(&mut self, ui: &mut Ui, n: u32) {
        let rows = options(&self.doc, "modulators");
        ui.horizontal(|ui| {
            if button(ui, "新建调制")
                && let Some(m) = create(&self.doc, n)
            {
                self.ride.signal.track = rows.len();
                self.ride.signal.output = 0;
                self.ride_property(Edit::Modulator { modulator: m });
            }
            if !rows.is_empty() {
                let k = &mut self.ride.signal.track;
                *k = (*k).min(rows.len() - 1);
                ComboBox::from_id_salt("mod_id")
                    .width(146.)
                    .show_index(ui, k, rows.len(), |i| &rows[i].1);
            }
        });
        let Some(mut m) = self.current_mod() else {
            ui.label("新建一条参数轨道，将同一阵风交给多个图层、片段和运动轨迹。");
            ui.small("先画强弱，再分别指定亮度、外形或位移。");
            return;
        };
        let before = m.clone();
        ui.horizontal_wrapped(|ui| {
            if button(ui, "使用包络") {
                if !m.bindings.iter().any(|b| b.ride.is_some()) {
                    m.clock = "local".into()
                }
                m.shape = "envelope".into()
            }
            if button(ui, "加入绑定")
                && let Some(b) = new_binding(&self.doc, true)
            {
                self.ride.signal.output = m.bindings.len();
                m.bindings.push(b);
            }
            if button(ui, "反向输出") {
                m.invert = !m.invert
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut m.enabled, "启用");
            ui.checkbox(&mut m.invert, "反向");
            ui.checkbox(&mut m.locked, "锁定自动优化");
        });
        ui.add(
            egui::TextEdit::singleline(&mut m.label)
                .hint_text("轨道名称")
                .desired_width(211.),
        );
        ui.push_id(("signal", m.id.clone()), |ui| signal(ui, &mut m, n));
        ui.separator();
        let k = &mut self.ride.signal.output;
        *k = (*k).min(m.bindings.len() - 1);
        ComboBox::from_id_salt("links")
            .width(222.)
            .show_index(ui, k, m.bindings.len(), |i| {
                let b = &m.bindings[i];
                format!(
                    "{}   {} · {}",
                    i + 1,
                    target(b).1,
                    title(&CHANNELS, &b.channel)
                )
            });
        let i = *k;
        let b = &mut m.bindings[i];
        ui.push_id(("mapping", &m.id, i), |ui| {
            binding(ui, &self.doc, b, m.clock == "global")
        });
        let b = self.preview_binding(&m, i);
        let (hit, pos) = reference(self, b, self.tick);
        // reference() returns world-space contacts from the report. Sample
        // directly so an implicit anchor does not pass through its pose twice.
        let strength = m.sample(self.tick, hit, b.position.unwrap_or(pos), b.delay);
        ui.colored_label(
            MINT,
            format!(
                "第 {} 刻    触发 {}    输出 {:.3}",
                self.tick,
                hit,
                mcfx::effect::ride::param::sample(&b.curve, strength)
            ),
        );
        if m.bindings.len() > 1 && ui.small_button("移除此绑定").clicked() {
            m.bindings.remove(i);
        }
        if let Some(project) = self.workspace.project.as_ref() {
            ui.collapsing("从工程取用波形", |ui| {
                let editor = &mut self.ride.signal;
                let mut load = false;
                ComboBox::from_id_salt("from_effect")
                    .width(211.)
                    .selected_text(if editor.from.is_empty() {
                        "选择已保存的作品"
                    } else {
                        &editor.from
                    })
                    .show_ui(ui, |ui| {
                        for id in &project.effects {
                            if ui.selectable_label(&editor.from == id, id).clicked() {
                                editor.from = id.clone();
                                load = true;
                            }
                        }
                    });
                // Load just the chosen work. The result is a value snapshot,
                // so removing or editing the source cannot break the new work.
                if load {
                    editor.borrowed.clear();
                    match project.raw_effect(&editor.from).and_then(|raw| {
                        let d: Value = serde_json::from_slice(&raw)?;
                        Ok(serde_json::from_value(
                            d.get("modulators").cloned().unwrap_or(json!([])),
                        )?)
                    }) {
                        Ok(rows) => editor.borrowed = rows,
                        Err(e) => self.message = format!("读取波形失败  {e:#}"),
                    }
                }
                if !editor.from.is_empty() && editor.borrowed.is_empty() {
                    ui.small("没有可用的调制轨道");
                }
                for row in &editor.borrowed {
                    if ui
                        .button(format!("取用 {} · {}", row.id, row.label))
                        .clicked()
                    {
                        borrow_wave(&mut m, row);
                    }
                }
                ui.small("应用波形和传播参数，保留当前绑定。副本独立保存。");
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("复制波形").clicked() {
                self.ride.signal.clipboard = Some(m.clone());
            }
            if let Some(source) = &self.ride.signal.clipboard
                && ui.button("粘贴波形").clicked()
            {
                borrow_wave(&mut m, source);
            }
            if ui.button("复制整轨").clicked() {
                m.id = unique(&self.doc, "mod");
                m.label.push_str(" 副本");
                m.enabled = false;
                self.ride.signal.track = rows.len();
            }
            if ui.button("删除调制").clicked() {
                self.ride_property(Edit::RemoveModulator { id: m.id.clone() });
                return;
            }
            if before != m {
                self.ride_property(Edit::Modulator { modulator: m });
            }
        });
    }
}
fn reference(app: &Studio, b: &Binding, t: u32) -> (u32, [f64; 3]) {
    let plan = &app.effect.ride_plan;
    let group = plan.clips.iter().find(|c| Some(&c.id) == b.clip.as_ref());
    if let Some(x) = plan
        .instances
        .iter()
        .filter(|x| {
            x.active
                && (b.key.is_none() || b.key.as_ref() == Some(&x.key))
                && (b.layer.as_ref() == Some(&x.target)
                    || group.is_some_and(|g| g.events.contains(&x.event)))
        })
        .min_by_key(|x| (x.contact.tick > t, x.contact.tick.abs_diff(t)))
    {
        return (x.contact.tick, x.contact.position);
    }
    if let Some(id) = &b.layer {
        if let Some(hit) = plan
            .cues
            .iter()
            .find(|c| c.target == *id && c.active)
            .and_then(|c| c.contact)
        {
            return (hit.tick, hit.position);
        }
        if let Some(layer) = app.doc["emitters"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["id"] == *id))
        {
            let s = &layer["schedule"];
            return (
                s["start_tick"]
                    .as_u64()
                    .or_else(|| s["at_tick"].as_u64())
                    .unwrap_or(0) as u32,
                plan.report_map(id).point([0.; 3]),
            );
        }
    }
    let first = app.doc["rides"]
        .as_array()
        .and_then(|a| a.iter().find(|v| v["id"].as_str() == b.ride.as_deref()))
        .and_then(|r| serde_json::from_value(r["keys"][0]["value"].clone()).ok())
        .unwrap_or([0.; 3]);
    (
        0,
        b.ride
            .as_ref()
            .map_or(first, |id| plan.report_map(id).point(first)),
    )
}

impl Studio {
    pub(super) fn signal_lane(&mut self, ui: &mut Ui, height: f32, n: u32) {
        let Some(m) = self.current_mod() else {
            ui.label("新建调制后，这里会显示强弱与传播时差。");
            return;
        };
        let (rect, r) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        self.tools.wheel(ui, rect);
        let view = self.tools.view;
        let ink = ui.painter_at(rect);
        ink.rect_filled(rect, 5, super::super::INK);
        let left = rect.left() + 68.;
        let w = (rect.right() - left - 12.).max(4.);
        let time = |x| view.time(x, left, w).min(n - 1);
        let b = self.preview_binding(&m, self.ride.signal.output.min(m.bindings.len() - 1));
        let (hit, pos) = reference(self, b, self.tick);
        let rows = [
            ("原信号", MINT),
            ("目标输入", Color32::from_rgb(247, 193, 98)),
        ];
        for (i, (name, color)) in rows.into_iter().enumerate() {
            let y = rect.top() + (0.5 + i as f32) * height * 0.5;
            ink.text(
                pos2(left - 9., y),
                Align2::RIGHT_CENTER,
                name,
                FontId::proportional(12.),
                color,
            );
            let path = (0..=w.ceil() as usize)
                .map(|k| {
                    let x = left + k as f32;
                    let t = time(x);
                    let v = if i == 0 {
                        m.sample(t, hit, m.origin, 0)
                    } else {
                        m.sample(t, hit, b.position.unwrap_or(pos), b.delay)
                    };
                    pos2(x, y + height * 0.36 * (0.5 - v as f32))
                })
                .collect();
            ink.add(egui::Shape::line(path, (1.5, color)));
        }
        for x in self
            .effect
            .ride_plan
            .instances
            .iter()
            .filter(|x| x.active)
            .map(|x| view.x(x.contact.tick, left, w))
        {
            if x >= left {
                ink.vline(x, rect.y_range(), (1., DIM));
            }
        }
        ink.vline(
            view.x(self.tick, left, w),
            rect.y_range(),
            (1., Color32::WHITE),
        );
        if (r.clicked() || r.dragged())
            && let Some(pt) = r.interact_pointer_pos()
        {
            self.jump(time(pt.x));
        }
    }
}
fn handles(m: &Modulator) -> [[f64; 3]; 2] {
    [
        m.origin,
        std::array::from_fn(|i| m.origin[i] + 2. * m.direction[i]),
    ]
}
fn project(c: Camera, r: egui::Rect, p: [f64; 3]) -> (egui::Pos2, f32) {
    c.project(r, p.map(|x| x as f32))
}
impl Studio {
    pub(super) fn signal_overlay(&self, ui: &Ui, r: &egui::Response, c: Camera) {
        let Some(mut m) = self.current_mod() else {
            return;
        };
        if let Some(g) = &self.ride.signal.grab {
            m = g.draft.clone()
        }
        let ink = ui.painter_at(r.rect);
        let [a, b] = handles(&m).map(|p| project(c, r.rect, p).0);
        ink.arrow(a, b - a, (1.8, MINT));
        for (p, label) in [(a, "风源"), (b, "方向")] {
            ink.circle_filled(p, 5., MINT);
            ink.text(
                p + vec2(8., if label == "风源" { -12. } else { 0. }),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.),
                MINT,
            );
        }
        for i in 0..m.bindings.len() {
            let link = self.preview_binding(&m, i);
            let (hit, pos) = reference(self, link, self.tick);
            let at = link.position.unwrap_or(pos);
            let x = project(c, r.rect, at).0;
            let value = m.sample(self.tick, hit, at, link.delay);
            let tint = if self.ride.signal.output == i {
                Color32::WHITE
            } else {
                Color32::from_rgb(247, 193, 98)
            };
            ink.circle_stroke(x, 4. + value as f32 * 10., (1.4, tint));
        }
    }
    pub(super) fn signal_input(&mut self, ui: &Ui, r: &egui::Response) {
        let Some(m) = self.current_mod() else { return };
        let camera = self.physics_camera();
        let (press, mouse, cancel, release) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.interact_pos(),
                !i.focused || i.key_pressed(egui::Key::Escape),
                i.pointer.primary_released(),
            )
        });
        if cancel
            || self
                .ride
                .signal
                .grab
                .as_ref()
                .is_some_and(|g| g.src != self.snapshot || g.rect != r.rect || g.original != m)
        {
            self.ride.signal.grab = None;
            return;
        }
        if let Some(start) = mouse
            && press
            && r.hovered()
            && let Some(handle) = handles(&m)
                .iter()
                .position(|p| project(camera, r.rect, *p).0.distance(start) < 13.)
        {
            self.ride.signal.grab = Some(Grab {
                src: self.snapshot.clone(),
                handle,
                start,
                camera,
                rect: r.rect,
                original: m.clone(),
                draft: m,
            });
            self.running = false;
        }
        if let Some(g) = self.ride.signal.grab.as_mut()
            && let Some(p) = mouse
        {
            let at = handles(&g.original)[g.handle];
            let d = g
                .camera
                .plane((p - g.start) / project(g.camera, g.rect, at).1.max(0.001))
                .map(f64::from);
            if g.handle == 0 {
                g.draft.origin = std::array::from_fn(|i| at[i] + d[i])
            } else {
                g.draft.direction = std::array::from_fn(|i| g.original.direction[i] + d[i] * 0.5)
            }
        }
        if release
            && let Some(g) = self.ride.signal.grab.take()
            && g.original != g.draft
        {
            self.ride_apply(vec![Edit::Modulator { modulator: g.draft }]);
        }
    }
}
impl Editor {
    pub(super) fn cancel(&mut self) {
        self.grab = None;
    }
}
#[cfg(test)]
#[test]
fn component88_signal_readout_follows_placed_bell_without_baking_its_anchor() -> anyhow::Result<()>
{
    let mut app = Studio::fresh()?;
    app.load(include_bytes!("../../../../examples/hl88_c.mcfx.json"))?;
    let snapshot = app.snapshot.clone();
    let m = app.current_mod().unwrap();
    let i = m
        .bindings
        .iter()
        .position(|b| b.ride.as_deref() == Some("east_swing") && b.channel == "x")
        .unwrap();
    let b = app.preview_binding(&m, i);
    let p = b.position.unwrap();
    assert!((p[0] - 2.88).abs() < 1e-8);
    let (_, implicit) = reference(&app, b, 231);
    assert!((implicit[0] - 2.88).abs() < 1e-8);
    // t231 - (2.88 - (-3.60)) / 0.06 = t123, the crest of the gust.
    assert!((m.sample(231, 0, p, b.delay) - 1.).abs() < 1e-8);
    assert_eq!(m.bindings[i].position, Some([2.52, 2.72, 0.9]));
    assert_eq!(app.snapshot, snapshot);
    Ok(())
}
impl Studio {
    pub(super) fn signal_ribbon(&mut self, ui: &mut Ui) {
        let Some(mut m) = self.current_mod() else {
            ui.label("在右侧新建调制，选择一条曲线和它要带动的图层。");
            return;
        };
        super::super::ribbon::group(ui, "调制预览", |ui| {
            if button(
                ui,
                if m.enabled {
                    "旁路本轨"
                } else {
                    "恢复本轨"
                },
            ) {
                m.enabled = !m.enabled;
                self.ride_apply(vec![Edit::Modulator {
                    modulator: m.clone(),
                }]);
            }
            if button(ui, "上一轨") {
                self.step_signal(false)
            }
            if button(ui, "下一轨") {
                self.step_signal(true)
            }
        });
        if m.shape == "curve" && m.clock == "global" {
            super::super::ribbon::group(ui, "原信号关键帧", |ui| {
                let t = self.tick as f64 - m.delay as f64;
                let k = m.curve.partition_point(|v| v[0] < t);
                if button(ui, "插入强度点") {
                    if !(0.0..=72000.).contains(&t) || m.curve.len() >= 128 {
                        self.message = "信号时间超出范围或已达到 128 个节点".into();
                    } else if m.curve.get(k).is_some_and(|p| p[0] == t) {
                        self.message = "此刻已有强度点，请在右侧曲线上调整强弱".into();
                    } else {
                        let v = mcfx::effect::ride::param::sample(&m.curve, t);
                        m.curve.insert(k, [t, v]);
                        self.ride_apply(vec![Edit::Modulator {
                            modulator: m.clone(),
                        }]);
                    }
                }
                for (name, prev) in [("前一点", true), ("后一点", false)] {
                    if button(ui, name) {
                        let point = if prev {
                            m.curve.iter().rev().find(|v| v[0] < t)
                        } else {
                            m.curve.iter().find(|v| v[0] > t)
                        };
                        if let Some(p) = point {
                            let n =
                                self.doc["timeline"]["duration_ticks"].as_u64().unwrap_or(1) as u32;
                            self.jump(
                                ((p[0] + m.delay as f64).round() as u32).min(n.saturating_sub(1)),
                            );
                        }
                    }
                }
            });
        }
    }
    fn step_signal(&mut self, next: bool) {
        let n = self.effect.ride_plan.modulators.len();
        if n > 0 {
            self.ride.signal.track = (self.ride.signal.track + if next { 1 } else { n - 1 }) % n;
            self.ride.signal.output = 0;
            self.ride.signal.cancel();
        }
    }
}
