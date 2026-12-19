//! Independent normalized particle-age curves and shared scene-time fields.
use super::{
    Button, Color32, DIM, EDGE, INK, MINT, Studio, Tab, Track, Ui, accent, animation::EASING,
    integer, layers, number,
};
use eframe::egui::{self, Align2, FontId, Sense, Shape, pos2, vec2};
use mcfx::effect::track_samples;
use serde_json::{Value, json};

pub(super) const KINDS: [(&str, &str); 6] = [
    ("attract", "引力"),
    ("repel", "斥力"),
    ("vortex", "涡旋"),
    ("wind", "定向风"),
    ("turbulence", "湍流"),
    ("guide", "路径引导"),
];
pub(super) const LIFE: [(&str, &str); 6] = [
    ("color", "颜色"),
    ("size", "大小"),
    ("speed", "速度倍率"),
    ("gravity", "重力"),
    ("drag", "阻力"),
    ("spin_deg", "旋转"),
];
pub(super) const FIELD: [(&str, &str); 3] =
    [("strength", "强度"), ("center", "中心"), ("radius", "范围")];
pub(super) struct Controls {
    pub field: usize,
    pub age: u32,
    pub life_track: usize,
    pub field_track: usize,
    pub vectors: bool,
    pub guides: bool,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            field: 0,
            age: 0,
            life_track: 0,
            field_track: 0,
            vectors: true,
            guides: true,
        }
    }
}
pub(super) fn fields(doc: &Value) -> &[Value] {
    doc["fields"].as_array().map_or(&[], Vec::as_slice)
}
pub(super) fn sample(binding: &Value, t: u32) -> Value {
    if let Some(v) = binding.get("const") {
        return v.clone();
    }
    track_samples(binding, [t]).unwrap().pop().unwrap()
}
pub(super) fn keys(b: &Value) -> &[Value] {
    b["keyframes"].as_array().map_or(&[], Vec::as_slice)
}
pub(super) fn key_range(keys: &[Value], i: usize, last: u32) -> std::ops::RangeInclusive<u32> {
    let first = if i == 0 { 0 } else { time(&keys[i - 1]) + 1 };
    let end = keys.get(i + 1).map_or(last, |k| time(k) - 1);
    first..=end
}
fn time(v: &Value) -> u32 {
    v["tick"].as_u64().unwrap() as u32
}
pub(super) fn put(b: &mut Value, t: u32, value: Value, key: bool) {
    if keys(b).is_empty() {
        if !key {
            *b = json!({"const":value});
            return;
        }
        let v = b["const"].clone();
        *b = json!({"keyframes":[{"tick":0,"value":v,"easing":"smooth"}]});
    }
    let list = b["keyframes"].as_array_mut().unwrap();
    match list.binary_search_by_key(&t, time) {
        Ok(i) => list[i]["value"] = value,
        Err(i) => {
            let ease = list[i.saturating_sub(1)]["easing"]
                .as_str()
                .unwrap_or("linear")
                .to_owned();
            list.insert(i, json!({"tick":t,"value":value,"easing":ease}));
        }
    }
}
fn remove_key(b: &mut Value, i: usize) {
    let list = b["keyframes"].as_array_mut().unwrap();
    let k = list.remove(i);
    if list.is_empty() {
        *b = json!({"const":k["value"]});
    }
}
fn rgb(v: &Value) -> Color32 {
    let [r, g, b] = std::array::from_fn(|i| (v[i].as_f64().unwrap() * 255.) as u8);
    Color32::from_rgb(r, g, b)
}
fn graph(ui: &mut Ui, b: &Value, t: &mut u32, last: u32, color: bool, normalized: bool) {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 92.), Sense::click_and_drag());
    let p = ui.painter_at(r);
    p.rect_filled(r, 5, INK);
    let plot = egui::Rect::from_min_max(r.min + vec2(9., 9.), r.max - vec2(9., 25.));
    let end = last.max(1);
    let x = |at: u32| plot.left() + plot.width() * at as f32 / end as f32;
    let ticks: Vec<_> = (0..=end.min(248)).map(|i| i * end / end.min(248)).collect();
    let values = track_samples(b, ticks.iter().copied()).unwrap();
    let vector = values[0].is_array();
    let mut lo = 0f64;
    let mut hi = 0.00001f64;
    for v in &values {
        for n in v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice) {
            let n = n.as_f64().unwrap();
            lo = lo.min(n);
            hi = hi.max(n);
        }
    }
    let y = |v: f64| plot.bottom() - plot.height() * ((v - lo) / (hi - lo)) as f32;
    for i in 0..=4 {
        let a = i * last / 4;
        p.vline(x(a), plot.y_range(), (1., EDGE));
        if i % 2 == 0 {
            let label = if normalized {
                format!("{a}%")
            } else {
                format!("{a}t")
            };
            p.text(
                pos2(x(a), r.bottom() - 10.),
                [
                    Align2::LEFT_CENTER,
                    Align2::CENTER_CENTER,
                    Align2::RIGHT_CENTER,
                ][i as usize / 2],
                label,
                FontId::monospace(11.),
                DIM,
            );
        }
    }
    if color {
        for i in 1..values.len() {
            p.rect_filled(
                egui::Rect::from_min_max(
                    pos2(x(ticks[i - 1]), plot.top()),
                    pos2(x(ticks[i]) + 0.5, plot.bottom()),
                ),
                0,
                rgb(&values[i - 1]),
            );
        }
    } else {
        p.hline(plot.x_range(), y(0.), (1., EDGE));
        for i in 0..if vector { 3 } else { 1 } {
            let points = ticks
                .iter()
                .zip(&values)
                .map(|(t, v)| pos2(x(*t), y(if vector { &v[i] } else { v }.as_f64().unwrap())))
                .collect();
            p.add(Shape::line(
                points,
                (1.8, if vector { crate::view::COLORS[i] } else { MINT }),
            ));
        }
    }
    if (response.clicked() || response.dragged())
        && let Some(mouse) = response.interact_pointer_pos()
    {
        let near = keys(b)
            .iter()
            .map(time)
            .min_by(|a, b| (x(*a) - mouse.x).abs().total_cmp(&(x(*b) - mouse.x).abs()));
        *t = near
            .filter(|at| response.clicked() && (x(*at) - mouse.x).abs() < 6.)
            .unwrap_or_else(|| {
                (((mouse.x - plot.left()) / plot.width()).clamp(0., 1.) * last as f32).round()
                    as u32
            });
    }
    p.vline(x(*t), plot.y_range(), (1.6, Color32::WHITE));
    for k in keys(b) {
        let at = time(k);
        let center = pos2(
            x(at),
            if color || vector {
                plot.bottom()
            } else {
                y(k["value"].as_f64().unwrap())
            },
        );
        p.circle(
            center,
            if at == *t { 6. } else { 4. },
            if color { rgb(&k["value"]) } else { MINT },
            (1.5, if at == *t { Color32::WHITE } else { INK }),
        );
    }
}
fn curve(ui: &mut Ui, b: &mut Value, t: &mut u32, last: u32, key: &str, label: &str) {
    let field = matches!(key, "center" | "radius" | "strength");
    graph(ui, b, t, last, key == "color", !field);

    ui.horizontal(|ui| {
        ui.label(if field { "时刻 / t" } else { "年龄 / %" });
        ui.add(egui::DragValue::new(t).range(0..=last));
        if let Some(i) = keys(b).iter().position(|k| time(k) == *t) {
            if ui.small_button("删除键").clicked() {
                remove_key(b, i);
            }
        } else if ui.small_button("＋ 插帧").clicked() {
            put(b, *t, sample(b, *t), true);
        }
    });
    let mut value = sample(b, *t);
    let original = value.clone();
    if key == "color" {
        let mut c = std::array::from_fn(|i| value[i].as_f64().unwrap() as f32);
        ui.horizontal(|ui| {
            ui.label("轨迹颜色");
            if ui.color_edit_button_rgb(&mut c).changed() {
                value = json!(c);
            }
            let [r, g, b, _] = rgb(&value).to_array();
            ui.colored_label(DIM, format!("#{r:02X}{g:02X}{b:02X}"));
        });
    } else if key == "center" {
        layers::components(ui, &mut value, 0.02);
    } else {
        let (range, step) = match key {
            "size" => (0.01..=4., 0.01),
            "speed" => (0.0..=10., 0.01),
            "spin_deg" => (-360.0..=360., 0.1),
            "drag" => (0.0..=1., 0.002),
            "radius" => (0.01..=1e6, 0.01),
            _ => (-10.0..=10., 0.0001),
        };
        if key == "strength" || key == "gravity" {
            let mut n = value.as_f64().unwrap();
            ui.horizontal(|ui| {
                ui.label(format!("{label} / 格/t²"));
                if ui
                    .add(
                        egui::DragValue::new(&mut n)
                            .speed(step)
                            .range(range)
                            .max_decimals(5),
                    )
                    .changed()
                {
                    value = json!(n);
                }
            });
        } else {
            number(ui, label, &mut value, range, step);
        }
    }
    if value != original {
        put(b, *t, value, false);
    }
    if let Some(i) = keys(b).iter().position(|k| time(k) == *t) {
        let mut to = *t;
        let limits = key_range(keys(b), i, last);
        ui.horizontal(|ui| {
            ui.label(if field {
                "移动键至 / t"
            } else {
                "移动键至 / %"
            });
            if ui
                .add(egui::DragValue::new(&mut to).range(limits))
                .changed()
            {
                b["keyframes"][i]["tick"] = json!(to);
                *t = to;
            }
        });
        let k = &mut b["keyframes"][i];
        let mut name = k["easing"].as_str().unwrap_or("linear").to_owned();
        ui.horizontal(|ui| {
            ui.label("至下一键");
            egui::ComboBox::from_id_salt("life easing")
                .selected_text(EASING.iter().find(|e| e.0 == name).unwrap().1)
                .show_ui(ui, |ui| {
                    for (v, n) in EASING {
                        if ui.selectable_value(&mut name, v.to_owned(), n).changed() {
                            k["easing"] = json!(name);
                        }
                    }
                });
        });
    }
}
fn set_fields(layer: &mut Value, id: &Value, active: bool) {
    let p = &mut layer["emission"];
    if !p.is_object() {
        return;
    }
    if !p["fields"].is_array() {
        p["fields"] = json!([]);
    }
    let list = p["fields"].as_array_mut().unwrap();
    list.retain(|v| v != id);
    if active {
        list.push(id.clone());
    }
}
fn bound(l: &Value, id: &Value) -> bool {
    l["emission"]["fields"]
        .as_array()
        .is_some_and(|v| v.contains(id))
}
fn is_trail(l: &Value) -> bool {
    let p = &l["emission"];
    p["enabled"] == true && p["mode"] != "native"
}
fn life_defaults(l: &Value, t: u32) -> Value {
    let p = &l["emission"];
    let (color, size) = if l["output"]["particle"] == "minecraft:end_rod" {
        (json!([1, 1, 1]), json!(1))
    } else {
        (Track::Color.value(l, t), Track::Size.value(l, t))
    };
    json!({"enabled":true,"shorten":0.0,"size_variation":0.0,
        "color":{"const":color},"size":{"const":size},"speed":{"const":1},
        "gravity":{"const":p["gravity"]},"drag":{"const":p["drag"]},"spin_deg":{"const":p["spin_deg"]}})
}
impl Studio {
    pub(super) fn life_active(&self) -> bool {
        let l = &self.doc["emitters"][self.selected];
        is_trail(l) && l["emission"]["life"]["enabled"] == true
    }
    pub(super) fn toggle_life(&mut self) {
        let on = !self.life_active();
        let l = &mut self.doc["emitters"][self.selected];
        if !l["emission"].is_object() {
            l["emission"] = super::emission_ui::defaults();
        }
        if !l["emission"]["life"].is_object() {
            l["emission"]["life"] = life_defaults(l, self.tick);
        }
        let p = &mut l["emission"];
        if on {
            p["enabled"] = json!(true);
            if p["mode"] == "native" {
                p["mode"] = json!("hybrid");
            }
        }
        p["life"]["enabled"] = json!(on);
        self.finish_edit();
        self.running = false;
        if on {
            self.locate_emission();
        }
    }
    pub(super) fn life_inspector(&mut self, ui: &mut Ui) {
        self.emission_picker(ui);
        if !self.life_active() {
            ui.label(
                "按单颗粒子的年龄改变颜色、大小和运动。原版模式启用后切到混合输出，新增粉尘命令。",
            );
            if accent(ui, "启用生命周期") {
                self.toggle_life();
            }
            return;
        }
        let p = &mut self.doc["emitters"][self.selected]["emission"];
        ui.add_space(4.);
        ui.colored_label(MINT, "出生 0%    ·    消散 100%");
        let (key, label) = LIFE[self.dynamics.life_track];
        let l = &mut p["life"];
        curve(ui, &mut l[key], &mut self.dynamics.age, 100, key, label);
        ui.separator();
        let scale = sample(&l["size"], self.dynamics.age).as_f64().unwrap();
        let color = rgb(&sample(&l["color"], self.dynamics.age));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
        ui.painter().rect_filled(r, 4, INK);
        ui.painter().circle_filled(
            r.left_center() + vec2(24., 0.),
            (8. * scale as f32).clamp(1., 20.),
            color,
        );
        ui.painter().text(
            r.left_center() + vec2(52., 0.),
            Align2::LEFT_CENTER,
            format!(
                "大小 {scale:.2}    速度 ×{:.2}",
                sample(&l["speed"], self.dynamics.age).as_f64().unwrap()
            ),
            FontId::proportional(14.),
            DIM,
        );
        ui.separator();
        integer(ui, "最长寿命 / t", &mut p["trail_ticks"], 80);
        let l = &mut p["life"];
        for (id, title) in [
            ("shorten", "寿命随机缩短"),
            ("size_variation", "大小浮动 ±"),
        ] {
            let mut val = l[id].as_f64().unwrap() * 100.;
            ui.horizontal(|ui| {
                ui.label(title);
                if ui
                    .add(egui::Slider::new(&mut val, 0.0..=100.).suffix("%"))
                    .changed()
                {
                    l[id] = json!(val / 100.);
                }
            });
        }
        ui.colored_label(
            DIM,
            "随机值在出生时确定。曲线控制轨迹的发射点，已生成的粉尘按游戏规则消散。",
        );
        ui.colored_label(DIM, "轨迹使用这里的颜色和大小，原图案仍用图层设置。");
        if ui.button("编辑作用力场").clicked() {
            self.choose_tab(Tab::Field);
        }
    }
}

fn new_field(kind: &str, title: &str, id: &str, center: [f64; 3]) -> Value {
    let mut f = json!({"id":id,"label":title,"enabled":true,"kind":kind,
        "center":{"const":center},"axis":[0,1,0],"radius":{"const":2.5},
        "strength":{"const":0.018},"falloff":1.0});
    if kind == "guide" {
        f["points"] = json!([[-1.75, 0, 0], [0, 1, 0], [1.75, 0, 0]]);
    }
    f
}
impl Studio {
    pub(super) fn add_field(&mut self, kind: &str, title: &str) {
        let list = fields(&self.doc);
        if list.len() >= 32 {
            return;
        }
        let id = (1..)
            .map(|i| format!("field_{i}"))
            .find(|id| list.iter().all(|f| f["id"] != *id))
            .unwrap();
        let layer = &self.doc["emitters"][self.selected];
        let center = self
            .effect
            .layer_map(layer["id"].as_str().unwrap(), self.tick)
            .map_or([0.; 3], |m| m.point([0.; 3]));
        let f = new_field(kind, title, &id, center);
        self.dynamics.field = list.len();
        let attach = is_trail(layer);
        if attach {
            set_fields(&mut self.doc["emitters"][self.selected], &f["id"], true);
        }
        if !self.doc["fields"].is_array() {
            self.doc["fields"] = json!([]);
        }
        self.doc["fields"].as_array_mut().unwrap().push(f);
        self.editor.observe = false;
        self.running = false;
        self.finish_edit();
        self.message = if attach {
            "已添加力场并关联当前图层"
        } else {
            "已添加力场，请勾选受影响的轨迹图层"
        }
        .into();
    }
    pub(super) fn delete_field(&mut self) {
        let i = self.dynamics.field;
        if i >= fields(&self.doc).len() {
            return;
        }
        let f = self.doc["fields"].as_array_mut().unwrap().remove(i);
        for l in self.doc["emitters"].as_array_mut().unwrap() {
            if bound(l, &f["id"]) {
                set_fields(l, &f["id"], false);
            }
        }
        self.dynamics.field = i.saturating_sub(1);
        self.finish_edit();
    }
    pub(super) fn field_inspector(&mut self, ui: &mut Ui) {
        let list = fields(&self.doc);
        if list.is_empty() {
            ui.label("在顶部添加力场。可将同一力场分配给多个图层，拖动三维手柄编辑范围和方向。");
            if accent(ui, "添加引力场") {
                self.add_field("attract", "引力");
            }
            return;
        }
        self.dynamics.field = self.dynamics.field.min(list.len() - 1);
        let name = |f: &Value| {
            format!(
                "{}   ·   {}",
                KINDS.iter().find(|(k, _)| f["kind"] == *k).unwrap().1,
                f["label"].as_str().unwrap_or(f["id"].as_str().unwrap())
            )
        };
        egui::ComboBox::from_id_salt("field pick")
            .width(265.)
            .truncate()
            .selected_text(name(&list[self.dynamics.field]))
            .show_ui(ui, |ui| {
                for (j, f) in list.iter().enumerate() {
                    ui.selectable_value(&mut self.dynamics.field, j, name(f));
                }
            });
        let i = self.dynamics.field;
        let f = &mut self.doc["fields"][i];
        let id = f["id"].clone();
        let mut enabled = f["enabled"] == true;
        let mut label = f["label"]
            .as_str()
            .unwrap_or(id.as_str().unwrap())
            .to_owned();
        ui.horizontal(|ui| {
            if ui.checkbox(&mut enabled, "启用").changed() {
                f["enabled"] = json!(enabled);
            }
            if ui
                .add_sized(
                    [168., 24.],
                    egui::TextEdit::singleline(&mut label).char_limit(64),
                )
                .changed()
            {
                f["label"] = json!(label);
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            for (j, (_, title)) in FIELD.iter().enumerate() {
                ui.selectable_value(&mut self.dynamics.field_track, j, *title);
            }
        });
        let (key, title) = FIELD[self.dynamics.field_track];
        let mut cursor = self.tick;
        let last = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32 - 1;
        let f = &mut self.doc["fields"][i];
        curve(ui, &mut f[key], &mut cursor, last, key, title);
        number(ui, "衰减指数", &mut f["falloff"], 0.0..=4., 0.01);
        if f["kind"] == "wind" || f["kind"] == "vortex" {
            layers::vector(ui, "方向轴", &mut f["axis"], 0.01);
        }
        if f["kind"] == "guide" {
            egui::CollapsingHeader::new("引导折线 · 局部坐标").show(ui, |ui| {
                let points = f["points"].as_array_mut().unwrap();
                for p in points.iter_mut() {
                    layers::components(ui, p, 0.02);
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(points.len() < 32, Button::new("添加点"))
                        .clicked()
                    {
                        let mut next = points.last().unwrap().clone();
                        next[0] = json!(next[0].as_f64().unwrap() + 0.75);
                        points.push(next);
                    }
                    if ui
                        .add_enabled(points.len() > 2, Button::new("删末点"))
                        .clicked()
                    {
                        points.pop();
                    }
                });
            });
        }
        if cursor != self.tick {
            self.jump(cursor);
        }
        ui.separator();
        let mut jump = None;
        ui.colored_label(MINT, "作用图层   ·   勾选以关联");
        for (j, l) in self.doc["emitters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            if !l["emission"].is_object() {
                continue;
            }
            let mut selected = bound(l, &id);
            let active = is_trail(l);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        active || selected,
                        egui::Checkbox::without_text(&mut selected),
                    )
                    .changed()
                {
                    set_fields(l, &id, selected);
                }
                let name = l["label"].as_str().unwrap_or(l["id"].as_str().unwrap());
                if ui
                    .add(egui::Button::selectable(j == self.selected, name).truncate())
                    .clicked()
                {
                    jump = Some(j);
                }
                if !active {
                    ui.colored_label(DIM, "未烘焙");
                }
            });
        }
        if let Some(j) = jump {
            self.focus_node(super::Node::Layer(j));
        }
        if !is_trail(&self.doc["emitters"][self.selected]) {
            ui.colored_label(DIM, "原版白色粒子由游戏模拟，力场只影响粉尘轨迹。");
            if ui.button("选择图层并启用轨迹").clicked() {
                self.choose_tab(Tab::Life);
            }
        } else if ui.small_button("定位所选图层发射").clicked() {
            self.locate_emission();
        }
        ui.colored_label(
            DIM,
            "强度可为负。衰减为 0 时范围内等强，调高后边缘逐渐变弱。",
        );
    }
}
