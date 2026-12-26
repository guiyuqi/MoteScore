use super::{DIM, MINT, Node, Studio, Tab, Track, accent, integer, layers, number};
use eframe::egui::{self, Color32, RichText, Ui};
use serde_json::{Value, json};

pub(super) fn defaults() -> Value {
    json!({
        "enabled":true,"draw_source":true,"mode":"native",
        "timing":"follow","delay":0,"period":20,"width":5,"interval":2,
        "direction":"axis","axis":[0,1,0],"region":"point","extent":[0.3,0.5,0.3],
        "rate":{"const":16},"speed":{"const":0.18},"cone_deg":{"const":12},
        "variation":0.25,"seed":0,"reroll":true,
        "trail_ticks":12,"gravity":0.002,"drag":0.02,"spin_deg":0
    })
}
fn check(ui: &mut Ui, v: &mut Value, label: &str) {
    let mut b = v == true;
    if ui.checkbox(&mut b, label).changed() {
        *v = json!(b);
    }
}
pub(super) fn pick(ui: &mut Ui, v: &mut Value, choices: &[(&str, &str)]) {
    for &(id, title) in choices {
        ui.selectable_value(v, json!(id), title);
    }
}
fn region_settings(ui: &mut Ui, l: &mut Value, t: u32) -> bool {
    let p = &mut l["emission"];
    ui.separator();
    ui.colored_label(MINT, "每个采样点的发射区域");
    ui.horizontal(|ui| {
        pick(
            ui,
            &mut p["region"],
            &[
                ("point", "点"),
                ("ellipsoid", "椭球"),
                ("box", "方盒"),
                ("cone", "圆锥"),
            ],
        )
    });
    if p["region"] != "point" {
        for (i, name) in ["半宽 X", "半高 Y", "半深 Z"].into_iter().enumerate() {
            let name = if i == 1 && p["region"] == "cone" {
                "锥高"
            } else {
                name
            };
            number(ui, name, &mut p["extent"][i], 0.0..=1e6, 0.01);
        }
    }
    let mut seed = p["seed"].as_u64().unwrap();
    ui.horizontal(|ui| {
        ui.label("图层随机种子");
        if ui
            .add(egui::DragValue::new(&mut seed).range(0..=u32::MAX as u64))
            .changed()
        {
            p["seed"] = json!(seed);
        }
    });
    Track::Radius.edit(ui, l, t)
}
impl Studio {
    pub(super) fn emitter_active(&self) -> bool {
        self.doc["emitters"][self.selected]["emission"]["enabled"] == true
    }
    pub(super) fn emission_switch(&mut self) {
        let on = !self.emitter_active();
        let l = &mut self.doc["emitters"][self.selected];
        if !l["emission"].is_object() {
            l["emission"] = defaults();
        }
        l["emission"]["enabled"] = json!(on);
        self.finish_edit();
        self.editor.observe = false;
        self.editor.area = false;
        self.running = false;
        if on {
            self.anim.track = Track::LaunchSpeed;
            self.locate_emission();
        }
    }
    pub(super) fn locate_emission(&mut self) {
        let layer = &self.doc["emitters"][self.selected];
        let id = layer["id"].as_str().unwrap();
        if let Some(t) = self.effect.next_emission(id, self.tick) {
            self.jump(t);
            self.message = format!("第 {t} tick 发射   ·   拖动手柄调整方向、速度与范围");
        } else {
            self.message = "当前层没有有效发射，请检查图层开关、绘制进度、发射量或时段".into();
        }
    }
    pub(super) fn emission_picker(&mut self, ui: &mut Ui) {
        let mut selected = self.selected;
        egui::ComboBox::from_id_salt("emitter layer")
            .width(265.)
            .truncate()
            .selected_text(Node::Layer(selected).name(&self.doc))
            .show_ui(ui, |ui| {
                for (i, l) in self.doc["emitters"].as_array().unwrap().iter().enumerate() {
                    let item = Node::Layer(i);
                    let tag = if !item.visible(&self.doc) {
                        "隐藏"
                    } else if l["emission"]["enabled"] == true {
                        "发射"
                    } else {
                        "图案"
                    };
                    ui.selectable_value(
                        &mut selected,
                        i,
                        format!("{tag}   ·   {}", item.caption(&self.doc)),
                    );
                }
            });
        if selected != self.selected {
            self.focus_node(Node::Layer(selected));
            self.editor.observe = false;
            if self.emitter_active() {
                self.locate_emission();
            }
        }
    }
    pub(super) fn emission_inspector(&mut self, ui: &mut Ui) {
        self.emission_picker(ui);
        super::palette::params(
            ui,
            &mut self.doc["emitters"][self.selected],
            &mut self.library.open,
        );
        ui.add_space(3.);
        let l = &mut self.doc["emitters"][self.selected];
        if l["source"]["kind"] == "surface_stream" {
            if l["emission"]["surface"]["own_color"] == true && Track::Color.edit(ui, l, self.tick)
            {
                self.running = false;
            }
            if Track::Size.edit(ui, l, self.tick) {
                self.running = false;
            }
        }
        self.surface_inspector(ui);
        if !self.emitter_active() {
            ui.label("使用此图层的采样点发射粒子。原有形状、动画和分组都能保留。");
            if accent(ui, "启用图案发射") {
                self.emission_switch();
            }
            return;
        }
        let node = Node::Layer(self.selected);
        let mut jump = None;
        let duration = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32;
        let t = self.tick;
        let l = node.get(&self.doc);
        let id = l["id"].as_str().unwrap();
        let total = self
            .material_index(self.selected)
            .map(|root| self.doc["emitters"][root]["id"].as_str().unwrap())
            .map_or_else(
                || self.effect.layer_count(id),
                |id| self.effect.layer_count(id),
            );
        let (native, trail) = self.effect.emission_load(id, t).unwrap_or_default();
        if !node.visible(&self.doc) {
            ui.colored_label(Color32::GOLD, "图层或所属组已隐藏，启用后可在视口编辑。");
        } else {
            let cost = format!("{t} t   /   原版 {native}    轨迹 {trail}    ·    本层新增命令");
            ui.colored_label(MINT, cost)
                .on_hover_text("仅含本层发射器的命令。完整效果请看下方负载图。");
            if self.effect.next_emission(id, t).is_none() {
                ui.colored_label(Color32::GOLD, "没有有效发射，请检查时间、方向和采样量。");
            }
        }
        let once = l["schedule"]["type"] == "once";
        let l = node.edit(&mut self.doc);
        ui.horizontal(|ui| {
            if l["source"]["kind"] != "surface_stream" {
                check(ui, &mut l["emission"]["draw_source"], "保留原图案");
            }
            check(ui, &mut l["emission"]["reroll"], "每次重采样");
        });
        if self.editor.area {
            if region_settings(ui, l, t) {
                self.running = false;
            }
            ui.colored_label(DIM, "视口只标出首个采样点的区域。尺寸会应用到每个发射点。");
        }
        ui.separator();
        ui.horizontal(|ui| {
            pick(
                ui,
                &mut l["emission"]["direction"],
                &[
                    ("axis", "定向"),
                    ("outward", "离心"),
                    ("inward", "向心"),
                    ("tangent", "切向"),
                ],
            )
        });
        if l["emission"]["direction"] != "axis" {
            ui.colored_label(
                DIM,
                "参考轴控制切向、旋转和锥形区域。实际方向见各点的预测线。",
            );
        }
        for tr in [Track::LaunchSpeed, Track::Cone, Track::Rate] {
            if tr.edit(ui, l, t) {
                self.running = false;
            }
        }
        ui.horizontal(|ui| {
            if ui
                .small_button("每点一颗")
                .on_hover_text("以图案完全展开时的点数设置发射量，包含所有阵列副本")
                .clicked()
                && total > 0
            {
                Track::Rate.put(l, t, json!(total), false);
            }
            ui.colored_label(DIM, format!("完整图案   {total} 点"));
        });
        let p = &mut l["emission"];
        number(ui, "速度浮动 ±", &mut p["variation"], 0.0..=1., 0.005);
        ui.horizontal(|ui| {
            ui.label("局部轴");
            for (title, a) in [
                ("+X", [1, 0, 0]),
                ("+Y", [0, 1, 0]),
                ("−Y", [0, -1, 0]),
                ("+Z", [0, 0, 1]),
            ] {
                if ui.small_button(title).clicked() {
                    p["axis"] = json!(a);
                }
            }
        });
        layers::components(ui, &mut p["axis"], 0.02);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("发射节奏").color(MINT));
            if once {
                ui.colored_label(DIM, "单次图层仅触发一轮");
            }
        });
        ui.horizontal(|ui| {
            pick(
                ui,
                &mut p["timing"],
                &[
                    ("follow", "跟随"),
                    ("once", "单次"),
                    ("stream", "连续"),
                    ("pulse", "脉冲"),
                ],
            )
        });
        let mut delay = p["delay"].as_u64().unwrap();
        ui.horizontal(|ui| {
            ui.add_sized([98., 24.], egui::Label::new("延迟 / tick"));
            if ui
                .add(egui::DragValue::new(&mut delay).range(0..=71999))
                .changed()
            {
                p["delay"] = json!(delay);
            }
        });
        if p["timing"] == "pulse" || p["timing"] == "stream" {
            integer(ui, "间隔 / tick", &mut p["interval"], 72000);
        }
        if p["timing"] == "pulse" {
            integer(ui, "周期 / tick", &mut p["period"], 72000);
            let period = p["period"].as_u64().unwrap();
            if p["width"].as_u64().unwrap() > period {
                p["width"] = json!(period);
            }
            integer(ui, "开启 / tick", &mut p["width"], period as u32);
        }
        ui.colored_label(DIM, "节奏受图层时间范围限制。跟随使用图层原有间隔。");
        if p["mode"] != "native" {
            ui.separator();
            ui.colored_label(MINT, "粉尘轨迹");
            integer(ui, "时长 / tick", &mut p["trail_ticks"], 80);
            if p["life"]["enabled"] == true {
                ui.colored_label(DIM, "当前轨迹由「生命周期」的颜色、大小和运动曲线控制。");
            } else {
                number(ui, "下落加速度", &mut p["gravity"], -10.0..=10., 0.0002);
                number(ui, "阻力", &mut p["drag"], 0.0..=1., 0.002);
                number(ui, "旋转 ° / tick", &mut p["spin_deg"], -360.0..=360., 0.1);
                ui.colored_label(DIM, "轨迹使用图层颜色和大小，在效果周期末截断。");
            }
            jump = super::bones::inline_physics(ui, p, t, duration, true);
        }
        if !self.editor.area && region_settings(ui, l, t) {
            self.running = false;
        }
        if l["emission"]["mode"] != "native" {
            for tr in [Track::Color, Track::Size] {
                if tr.edit(ui, l, t) {
                    self.running = false;
                }
            }
        }
        if ui.button("回到图层调整形状").clicked() {
            self.choose_tab(Tab::Home);
        }
        if let Some(time) = jump {
            self.jump(time)
        }
    }
}
