use super::{DIM, MINT, Studio, layers, number, ribbon::Tab, section};
use eframe::egui::{self, Button, RichText, Ui};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub(super) enum Track {
    #[default]
    Reveal,
    Density,
    Translation,
    Rotation,
    Scale,
    Radius,
    Color,
    Size,
    Rate,
    LaunchSpeed,
    Cone,
    Morph,
}
pub(super) const TRACKS: [Track; 12] = [
    Track::Reveal,
    Track::Density,
    Track::Translation,
    Track::Rotation,
    Track::Scale,
    Track::Radius,
    Track::Color,
    Track::Size,
    Track::Rate,
    Track::LaunchSpeed,
    Track::Cone,
    Track::Morph,
];
pub(super) const EASING: [(&str, &str); 5] = [
    ("linear", "线性"),
    ("smooth", "平滑"),
    ("ease_in", "渐入"),
    ("ease_out", "渐出"),
    ("step", "阶梯"),
];

#[derive(Default)]
pub(super) struct Animation {
    pub track: Track,
    clipboard: Option<(Track, Value)>,
    pub drag: Option<super::timeline::Drag>,
    pub preset: Option<Preset>,
    pub range: [u32; 2],
    pub timing: Option<super::timeline::Timing>,
    #[cfg(test)]
    pub markers: Vec<egui::Pos2>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Preset {
    Bloom,
    Draw,
}
impl Track {
    pub fn name(self) -> &'static str {
        match self {
            Self::Reveal => "绘制进度",
            Self::Density => "发射密度",
            Self::Translation => "位置",
            Self::Rotation => "旋转",
            Self::Scale => "缩放",
            Self::Radius => "半径",
            Self::Color => "颜色",
            Self::Size => "粒子大小",
            Self::Rate => "每次发射量",
            Self::LaunchSpeed => "初速度",
            Self::Cone => "锥半角",
            Self::Morph => "曲面形变",
        }
    }
    pub fn binding(self, l: &Value) -> &Value {
        match self {
            Self::Reveal => &l["reveal"],
            Self::Density => &l["density"],
            Self::Translation => &l["transform"]["translation"],
            Self::Rotation => &l["transform"]["rotation_deg"],
            Self::Scale => &l["transform"]["scale"],
            Self::Radius if l["source"]["kind"] == "trajectory" => &Value::Null,
            Self::Radius => &l["source"]["settings"]["radius"],
            Self::Color => &l["output"]["config"]["color"],
            Self::Size => &l["output"]["config"]["scale"],
            Self::Rate => &l["emission"]["rate"],
            Self::LaunchSpeed => &l["emission"]["speed"],
            Self::Morph => &Value::Null,
            Self::Cone => &l["emission"]["cone_deg"],
        }
    }
    pub fn replace(self, l: &mut Value, v: Value) {
        match self {
            Self::Reveal => l["reveal"] = v,
            Self::Density => l["density"] = v,
            Self::Translation => l["transform"]["translation"] = v,
            Self::Rotation => l["transform"]["rotation_deg"] = v,
            Self::Scale => l["transform"]["scale"] = v,
            Self::Radius => l["source"]["settings"]["radius"] = v,
            Self::Color => l["output"]["config"]["color"] = v,
            Self::Size => l["output"]["config"]["scale"] = v,
            Self::Rate => l["emission"]["rate"] = v,
            Self::LaunchSpeed => l["emission"]["speed"] = v,
            Self::Morph => l["source"]["settings"]["keys"] = v["keyframes"].clone(),
            Self::Cone => l["emission"]["cone_deg"] = v,
        }
    }
    pub fn editable(self, l: &Value) -> Value {
        if self == Self::Morph {
            json!({"keyframes":self.keys(l)})
        } else {
            self.binding(l).clone()
        }
    }
    pub fn keys(self, l: &Value) -> &[Value] {
        if self == Self::Morph {
            return if self.supports(l) {
                l["source"]["settings"]["keys"]
                    .as_array()
                    .map_or(&[], Vec::as_slice)
            } else {
                &[]
            };
        }
        self.binding(l)["keyframes"]
            .as_array()
            .map_or(&[], Vec::as_slice)
    }
    pub fn value(self, l: &Value, tick: u32) -> Value {
        if self == Self::Morph && self.supports(l) {
            return json!(super::sculpt::settings(l).pose(tick));
        }
        let b = self.binding(l);
        if let Some(c) = b.get("const") {
            return c.clone();
        }
        if let Some(mut vals) = mcfx::effect::track_samples(b, [tick]) {
            return vals.pop().unwrap();
        }
        match self {
            Self::Rotation | Self::Translation => json!([0, 0, 0]),
            Self::Scale | Self::Color => json!([1, 1, 1]),
            _ => json!(1),
        }
    }
    pub fn is_emission(self) -> bool {
        matches!(self, Self::Rate | Self::LaunchSpeed | Self::Cone)
    }
    pub fn supports(self, l: &Value) -> bool {
        if l.get("source").is_none() {
            return matches!(self, Self::Translation | Self::Rotation | Self::Scale);
        }
        if self == Self::Morph {
            return l["source"]["kind"] == "surface";
        }
        if self.is_emission() {
            return l["emission"].is_object();
        }
        if matches!(self, Self::Color | Self::Size) {
            return !self.binding(l).is_null();
        }
        self != Self::Radius || !self.binding(l).is_null()
    }
    pub fn key(self, l: &Value, t: u32) -> Result<usize, usize> {
        self.keys(l)
            .binary_search_by_key(&u64::from(t), |k| k["tick"].as_u64().unwrap())
    }
    pub fn put(self, l: &mut Value, t: u32, v: Value, force_key: bool) {
        if self == Self::Morph {
            if self.supports(l)
                && let Ok(mut k) = serde_json::from_value::<mcfx::effect::morph::Key>(v)
            {
                let mut s = super::sculpt::settings(l);
                k.tick = t;
                s.set(k);
                l["source"]["settings"] = json!(s);
            }
            return;
        }
        let mut keys = self.keys(l).to_vec();
        if keys.is_empty() && !force_key {
            self.replace(l, json!({"const":v}));
            return;
        }
        if keys.is_empty() && t != 0 {
            keys.push(json!({"tick":0,"value":self.value(l,0)}));
        }
        match keys.binary_search_by_key(&u64::from(t), |k| k["tick"].as_u64().unwrap()) {
            Ok(i) => keys[i]["value"] = v,
            Err(i) => {
                let ease = keys
                    .get(i.saturating_sub(1))
                    .and_then(|k| k["easing"].as_str())
                    .unwrap_or("linear");
                keys.insert(i, json!({"tick":t,"value":v,"easing":ease}));
            }
        }
        self.replace(l, json!({"keyframes":keys}));
    }
    pub fn remove(self, l: &mut Value, t: u32) {
        if let Ok(i) = self.key(l, t) {
            let mut keys = self.keys(l).to_vec();
            if self == Self::Morph && keys.len() == 1 {
                return;
            }
            let old = keys.remove(i);
            self.replace(
                l,
                if keys.is_empty() {
                    json!({"const":old["value"]})
                } else {
                    json!({"keyframes":keys})
                },
            );
        }
    }
    pub fn limits(self, l: &Value, i: usize, last: u32) -> std::ops::RangeInclusive<u32> {
        super::dynamics::key_range(self.keys(l), i, last)
    }
    pub fn move_key(self, l: &mut Value, i: usize, t: u32, last: u32) -> u32 {
        let limits = self.limits(l, i, last);
        let t = t.clamp(*limits.start(), *limits.end());
        let mut binding = self.editable(l);
        binding["keyframes"][i]["tick"] = json!(t);
        self.replace(l, binding);
        t
    }
    fn set_easing(self, l: &mut Value, i: usize, easing: &str) {
        let mut binding = self.editable(l);
        binding["keyframes"][i]["easing"] = json!(easing);
        self.replace(l, binding);
    }
    // The regular property inspector and the animation inspector use the same binding.
    pub fn edit(self, ui: &mut Ui, l: &mut Value, tick: u32) -> bool {
        if self == Self::Morph {
            ui.colored_label(DIM, "在形状页拖动控制点或绘制权重。");
            return false;
        }
        if !self.supports(l) {
            return false;
        }
        let mut value = self.value(l, tick);
        let before = value.clone();
        let title = match (self, l["source"]["kind"].as_str()) {
            (Self::Radius, Some("box")) => "半边长",
            (Self::Radius, Some("wave")) => "半宽",
            _ => self.name(),
        };
        match self {
            Self::Rotation | Self::Translation | Self::Scale => {
                layers::vector(
                    ui,
                    title,
                    &mut value,
                    match self {
                        Self::Rotation => 0.5,
                        Self::Scale => 0.01,
                        _ => 0.02,
                    },
                );
            }
            Self::Color => {
                let mut rgb = std::array::from_fn(|i| value[i].as_f64().unwrap() as f32);
                ui.horizontal(|ui| {
                    ui.add_sized([98., 24.], egui::Label::new(title));
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        value = json!(rgb);
                    }
                });
                if l["output"]["point_color"] == "replace" {
                    ui.colored_label(DIM, "独立点颜色优先于图层颜色");
                }
            }
            Self::Rate => number(ui, title, &mut value, 0.0..=16384., 1.),
            Self::LaunchSpeed => number(ui, title, &mut value, 0.0..=100., 0.002),
            Self::Cone => number(ui, title, &mut value, 0.0..=180., 0.5),
            Self::Radius => number(ui, title, &mut value, 0.000001..=1e6, 0.02),
            Self::Size => number(ui, title, &mut value, 0.01..=4., 0.02),
            _ => {
                let mut percent = value.as_f64().unwrap() * 100.;
                ui.spacing_mut().slider_width = 148.;
                ui.label(title);
                if ui
                    .add(
                        egui::Slider::new(&mut percent, 0.0..=100.)
                            .clamping(egui::SliderClamping::Edits)
                            .suffix(" %")
                            .max_decimals(2),
                    )
                    .changed()
                {
                    value = json!(percent / 100.);
                }
            }
        }
        if value != before {
            self.put(l, tick, value, false);
            true
        } else {
            false
        }
    }
}
impl Studio {
    pub(super) fn current_track(&self) -> Track {
        let tr = self.anim.track;
        let n = self.node();
        if tr.supports(n.get(&self.doc)) {
            tr
        } else if n.is_layer() {
            Track::Reveal
        } else {
            Track::Rotation
        }
    }
    pub(super) fn show_animation(&mut self, tr: Track) {
        self.tab = Tab::Animate;
        self.tools.load = false;
        self.anim.track = tr;
        self.motion_tab = false;
        self.editor.observe = true;
    }
    pub(super) fn jump(&mut self, t: u32) {
        let lap = self.elapsed.saturating_sub(u64::from(self.tick));
        self.seek(t);
        self.elapsed += lap;
        self.running = false;
    }
    pub(super) fn finish_edit(&mut self) {
        if let Ok(Some(prev)) = self.validate_edit() {
            self.remember(prev);
        }
    }
    pub(super) fn keys_bar(&mut self, ui: &mut Ui) {
        let t = self.tick;
        let tr = self.current_track();
        let l = self.node().get(&self.doc);
        let keys = tr.keys(l);
        let current = tr.key(l, t);
        let i = current.unwrap_or_else(|i| i);
        let prev = if i > 0 {
            Some(keys[i - 1]["tick"].as_u64().unwrap() as u32)
        } else {
            None
        };
        let next = keys
            .get(i + usize::from(current.is_ok()))
            .map(|k| k["tick"].as_u64().unwrap() as u32);
        let can_paste = self
            .anim
            .clipboard
            .as_ref()
            .is_some_and(|(ty, _)| *ty == tr);
        if ui
            .add_enabled(prev.is_some(), Button::new("上一关键帧"))
            .on_hover_text("上一个关键帧")
            .clicked()
        {
            self.jump(prev.unwrap());
        }
        if ui
            .add_enabled(next.is_some(), Button::new("下一关键帧"))
            .on_hover_text("下一个关键帧")
            .clicked()
        {
            self.jump(next.unwrap());
        }
        let mut edited = false;
        let layer = self.node().edit(&mut self.doc);
        if ui
            .add_enabled(current.is_err(), Button::new("+ 关键帧"))
            .on_hover_text("K   在播放头插入当前值，首次启用时保留零点")
            .clicked()
        {
            tr.put(layer, t, tr.value(layer, t), true);
            edited = true;
        }
        if ui
            .add_enabled(current.is_ok(), Button::new("删帧"))
            .on_hover_text("删除最后一帧时保留当前值")
            .clicked()
        {
            tr.remove(layer, t);
            edited = true;
        }
        if ui
            .add_enabled(current.is_ok(), Button::new("复制帧"))
            .clicked()
        {
            self.anim.clipboard = Some((tr, tr.keys(layer)[i].clone()));
        }
        if ui
            .add_enabled(can_paste, Button::new("粘贴帧"))
            .on_hover_text("粘贴到同类轨道的当前时刻")
            .clicked()
        {
            let key = &self.anim.clipboard.as_ref().unwrap().1;
            tr.put(
                layer,
                t,
                if tr == Track::Morph {
                    key.clone()
                } else {
                    key["value"].clone()
                },
                true,
            );
            tr.set_easing(
                layer,
                tr.key(layer, t).unwrap(),
                key["easing"].as_str().unwrap_or("linear"),
            );
            edited = true;
        }
        if edited {
            self.running = false;
            self.finish_edit();
        }
    }

    pub(super) fn animation_inspector(&mut self, ui: &mut Ui) {
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let t = self.tick;
        self.anim.track = self.current_track();
        let node = self.node();
        let l = node.edit(&mut self.doc);
        ui.colored_label(MINT, "动画轨道");
        egui::Grid::new("track_grid")
            .num_columns(2)
            .spacing([6., 4.])
            .show(ui, |ui| {
                for (j, tr) in TRACKS
                    .into_iter()
                    .filter(|tr| {
                        (node.is_layer() && !tr.is_emission() && *tr != Track::Morph)
                            || tr.supports(l)
                    })
                    .enumerate()
                {
                    let n = tr.keys(l).len();
                    let text = if n == 0 {
                        tr.name().to_string()
                    } else {
                        format!("{}   · {}", tr.name(), n)
                    };
                    ui.add_enabled_ui(tr.supports(l), |ui| {
                        if ui
                            .add_sized([121., 23.], Button::selectable(self.anim.track == tr, text))
                            .clicked()
                        {
                            self.anim.track = tr;
                        }
                    });
                    if j % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        ui.separator();
        let tr = self.anim.track;
        let key = tr.key(l, t);
        let has = !tr.keys(l).is_empty();
        let mut seek = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{t} t")).strong().color(MINT));
            if let Ok(i) = key {
                let mut tick = t;
                if ui
                    .add(
                        egui::DragValue::new(&mut tick)
                            .range(tr.limits(l, i, last))
                            .prefix("帧位置 "),
                    )
                    .changed()
                {
                    seek = Some(tr.move_key(l, i, tick, last));
                }
                if ui.button("删除").clicked() {
                    tr.remove(l, t);
                    self.running = false;
                }
            } else if ui.button("+ 关键帧").clicked() {
                tr.put(l, t, tr.value(l, t), true);
                self.running = false;
            }
        });
        let at = seek.unwrap_or(t);
        if tr.edit(ui, l, at) {
            self.running = false;
        }
        if let Ok(i) = tr.key(l, at) {
            ui.horizontal(|ui| {
                ui.label("至下一帧");
                let mut ease = tr.keys(l)[i]["easing"].as_str().unwrap_or("linear");
                let prev = ease;
                egui::ComboBox::from_id_salt("ease")
                    .selected_text(EASING.iter().find(|e| e.0 == ease).unwrap().1)
                    .show_ui(ui, |ui| {
                        for (id, label) in EASING {
                            ui.selectable_value(&mut ease, id, label);
                        }
                    });
                if ease != prev {
                    let ease = ease.to_owned();
                    tr.set_easing(l, i, &ease);
                    self.running = false;
                }
            });
        } else {
            section(
                ui,
                if has {
                    "修改数值会在此处插入关键帧"
                } else {
                    "固定值，添加关键帧后可制作动画"
                },
            );
        }
        if tr == Track::Reveal {
            if l.pointer("/modifiers/0/settings/copies/const")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                > 1
            {
                let mut seq = l["reveal_mode"] == "sequential";
                if ui.checkbox(&mut seq, "按阵列顺序逐份绘制").changed() {
                    l["reveal_mode"] = json!(if seq { "sequential" } else { "together" });
                }
            }
            section(ui, "进度控制笔顺，密度控制疏密。");
        }
        if let Some(d) = l["schedule"]["interval_ticks"].as_u64() {
            section(ui, &format!("每 {d} tick 发射一次"));
        } else if node.is_layer() {
            section(ui, "此层仅在指定时刻发射一次");
        }
        if let Some(t) = seek {
            self.jump(t);
        }
    }
}

impl Studio {
    pub(super) fn prepare_preset(&mut self, preset: Preset) {
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        self.anim.preset = Some(preset);
        self.anim.range = [0, (last * 2 / 3).max(1).min(last)];
        self.running = false;
    }
    pub(super) fn preset_dialog(&mut self, ctx: &egui::Context) {
        let Some(preset) = self.anim.preset else {
            return;
        };
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let mut apply = false;
        let mut cancel = false;
        let modal = egui::Modal::new("apply-animation".into()).show(ctx, |ui| {
            ui.set_width(370.);
            let bloom = preset == Preset::Bloom;
            ui.heading(if bloom {
                "法阵展开"
            } else {
                "符文逐绘"
            });
            ui.label(if bloom {
                "按图层顺序错时放大，再轻微回弹。将替换已启用图层的缩放与绘制进度轨道。"
            } else {
                "沿笔顺逐段点亮选中图层。将替换本层的绘制进度轨道，阵列默认逐份绘制。"
            });
            ui.horizontal(|ui| {
                for (i, label) in ["起点  ", "终点  "].into_iter().enumerate() {
                    ui.add(
                        egui::DragValue::new(&mut self.anim.range[i])
                            .prefix(label)
                            .suffix(" t")
                            .range(0..=last),
                    );
                }
            });
            ui.colored_label(
                DIM,
                "按实际发射时刻对齐。区间内少于两次发射的层会跳过，整次操作可撤销。",
            );
            ui.horizontal(|ui| {
                apply = ui
                    .add_enabled(
                        self.anim.range[0] < self.anim.range[1],
                        Button::new("生成关键帧"),
                    )
                    .clicked();
                cancel = ui.button("取消").clicked();
            });
        });
        if apply || cancel || modal.should_close() {
            self.anim.preset = None;
        }
        if apply {
            self.apply_preset(preset);
        }
    }
    pub(super) fn apply_preset(&mut self, preset: Preset) {
        let [start, end] = self.anim.range;
        let mut changes = vec![];
        let layers = self.doc["emitters"].as_array().unwrap();
        for (index, l) in layers.iter().enumerate() {
            if !super::Node::Layer(index).visible(&self.doc)
                || (preset == Preset::Draw && index != self.selected)
            {
                continue;
            }
            let s = &l["schedule"];
            let Some(step) = s["interval_ticks"].as_u64().map(|i| i as u32) else {
                continue;
            };
            let first = s["start_tick"].as_u64().unwrap() as u32;
            let last = end.min(s["end_tick"].as_u64().unwrap() as u32 - 1);
            let first = first.saturating_add(start.saturating_sub(first).div_ceil(step) * step);
            if last >= first && last - first >= step {
                changes.push((index, first, step, (last - first) / step));
            }
        }
        let layers = self.doc["emitters"].as_array_mut().unwrap();
        let count = changes.len();
        if count == 0 {
            self.message = "区间内没有可连续发射两次的启用图层，请调整区间或间隔".into();
            return;
        }
        for (j, &(index, first, step, steps)) in changes.iter().enumerate() {
            let l = &mut layers[index];
            let end = first + steps * step;
            let delay = (steps / 3) * j as u32 / (count as u32).saturating_sub(1).max(1);
            let from = first + delay * step;
            if preset == Preset::Bloom {
                let base = Track::Scale.value(l, end);
                let scaled = |f: f64| {
                    (0..3)
                        .map(|i| base[i].as_f64().unwrap() * f)
                        .collect::<Vec<_>>()
                };
                let mut keys = vec![json!({"tick":from,"value":scaled(0.08),"easing":"ease_out"})];
                if steps - delay >= 3 {
                    keys.push(json!({"tick":end-((steps-delay)/5).max(1)*step,"value":scaled(1.06),"easing":"smooth"}));
                }
                keys.push(json!({"tick":end,"value":base}));
                Track::Scale.replace(l, json!({"keyframes":keys}));
            } else if l
                .pointer("/modifiers/0/settings/copies/const")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                > 1
            {
                l["reveal_mode"] = json!("sequential");
            }
            let ease = if preset == Preset::Bloom {
                "smooth"
            } else {
                "linear"
            };
            l["reveal"] =
                json!({"keyframes":[{"tick":from,"value":0,"easing":ease},{"tick":end,"value":1}]});
        }
        if let Ok(prev) = self.validate_edit() {
            if let Some(before) = prev {
                self.remember(before);
            }
            self.focus_node(super::Node::Layer(changes[0].0));
            self.show_animation(Track::Reveal);
            self.seek(start);
            self.running = true;
            self.message = format!("已为 {count} 层生成关键帧   ·   Ctrl+Z 可撤销");
        }
    }
}
