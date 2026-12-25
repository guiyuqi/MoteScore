//! The same controls work on new documents, existing layers and embedded Patterns.
use super::{DIM, MINT, Node, Studio, Tab, Track, forms, layers, sculpt};
use anyhow::{Result, ensure};
use eframe::egui::{self, DragValue, Ui};
use mcfx::effect::{
    morph::Layout,
    rig::{Edge, Instance, Seam},
};
use serde_json::{Value, json};

pub(super) struct Panel {
    pub open: bool,
    pub page: u8,
    pub name: String,
    pub id: String,
    copies: usize,
    stagger: i32,
    pub copy: usize,
    pub folds: super::folds::FoldTools,
    seam: Seam,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            open: false,
            page: 0,
            name: String::new(),
            id: String::new(),
            copies: 7,
            stagger: 4,
            copy: 0,
            folds: Default::default(),
            seam: Seam {
                master: String::new(),
                from: Edge::Right,
                to: Edge::Left,
                flip: false,
                smooth: true,
            },
        }
    }
}
pub(super) fn blank() -> Vec<u8> {
    // Schema 1 requires an enabled layer. The zero-density placeholder is
    // removed atomically on the first addition, including through undo.
    let mut l = layers::layer("ring", 184);
    l["id"] = json!("empty_canvas");
    l["label"] = json!("空白");
    l["density"] = json!({"const":0.});
    serde_json::to_vec(&json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
        "id":"canvas","label":"空白造型","timeline":{"duration_ticks":184,"loop":false},"emitters":[l]})).unwrap()
}
fn empty(doc: &Value) -> bool {
    doc["emitters"].as_array().is_some_and(|l| {
        l.len() == 1 && l[0]["id"] == "empty_canvas" && l[0]["density"]["const"] == 0.
    })
}
pub(super) fn hit(r: egui::Response, _label: &str) -> bool {
    #[cfg(test)]
    r.ctx
        .data_mut(|d| d.insert_temp(egui::Id::new(("assembly", _label)), r.rect));
    r.clicked()
}
pub(super) fn button(ui: &mut Ui, label: &str) -> bool {
    hit(ui.button(label), label)
}
fn free_id(doc: &Value) -> String {
    (1..)
        .map(|i| format!("link_{i}"))
        .find(|id| {
            !doc["emitters"].as_array().unwrap().iter().any(|l| {
                l["id"] == *id
                    || l["copies"]
                        .as_array()
                        .is_some_and(|c| c.iter().any(|v| v["id"] == *id))
            })
        })
        .unwrap()
}
fn xyz(ui: &mut Ui, label: &str, v: &mut [f64; 3], step: f64) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (x, name) in v.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add_sized(
                [78., 23.],
                DragValue::new(x).speed(step).prefix(name).max_decimals(3),
            );
        }
    });
}
fn edges(ui: &mut Ui, id: &str, e: &mut Edge) {
    let pair = [
        (Edge::Left, "左缘"),
        (Edge::Right, "右缘"),
        (Edge::Base, "根部"),
        (Edge::Tip, "尖端"),
    ];
    egui::ComboBox::from_id_salt(id)
        .width(85.)
        .selected_text(pair.iter().find(|v| v.0 == *e).unwrap().1)
        .show_ui(ui, |ui| {
            for (k, n) in pair {
                ui.selectable_value(e, k, n);
            }
        });
}
impl Studio {
    pub(super) fn assemble(&mut self) {
        self.assembly.open = true;
        self.tab = Tab::Draw;
        self.motion_tab = false;
        self.tools.layers = false;
        self.tools.load = false;
        self.focus_node(Node::Layer(self.selected));
        self.editor.select_shape();
        self.running = false;
        self.anim.track = Track::Morph;
    }
    fn piece(&mut self, name: &str, duration: u32) {
        let blank = empty(&self.doc);
        let layers = self.doc["emitters"].as_array_mut().unwrap();
        if blank {
            layers.clear();
        }
        let i = layers::append(layers, forms::piece(name, duration, layers.len()));
        self.focus_node(Node::Layer(i));
        self.assembly.copy = 0;
        self.editor.select_shape();
        self.editor.sculpt.paint = None;
        self.running = false;
    }
    fn arrange_copies(&mut self, count: usize, stagger: i32, mirror: bool) -> Result<()> {
        let l = &self.doc["emitters"][self.selected];
        ensure!(l.get("seam").is_none(), "从面请先解除接缝");
        ensure!((2..=64).contains(&count), "份数须为 2–64");
        for i in 1..count {
            let c = Instance {
                id: free_id(&self.doc),
                mirror,
                delay: stagger * i as i32,
                rotation: [
                    0.,
                    if mirror {
                        0.
                    } else {
                        360. * i as f64 / count as f64
                    },
                    0.,
                ],
                ..Default::default()
            };
            let a = &mut self.doc["emitters"][self.selected]["copies"];
            if a.is_null() {
                *a = json!([]);
            }
            a.as_array_mut().unwrap().push(json!(c));
            self.assembly.copy = a.as_array().unwrap().len() - 1;
        }
        Ok(())
    }
    fn divide(&mut self, vertical: bool) -> Result<()> {
        let mut routes = self.routes();
        let mut layers = self.doc["emitters"].as_array().unwrap().clone();
        let l = &layers[self.selected];
        ensure!(
            l["copies"].as_array().is_none_or(Vec::is_empty)
                && l.get("seam").is_none()
                && !layers.iter().any(|x| x["seam"]["master"] == l["id"])
                && !routes
                    .iter()
                    .flat_map(|r| &r.parts)
                    .any(|part| part.surface == l["id"]),
            "请先独立副本、解除接缝和跨面引用再细分"
        );
        let mut right = l.clone();
        right["label"] = json!("细分曲面");
        right["seam"] = json!(Seam {
            master: l["id"].as_str().unwrap().into(),
            from: if vertical { Edge::Right } else { Edge::Tip },
            to: if vertical { Edge::Left } else { Edge::Base },
            flip: false,
            smooth: true
        });
        let index = layers::append(&mut layers, right);
        let ids = [&layers[self.selected], &layers[index]].map(|l| l["id"].as_str().unwrap());
        let [left, right] = mcfx::effect::weave::subdivide(
            sculpt::settings(&layers[self.selected]),
            vertical,
            ids,
            &mut routes,
        )?;
        layers[self.selected]["source"]["settings"] = json!(left);
        layers[index]["source"]["settings"] = json!(right);
        self.doc["emitters"] = json!(layers);
        if !routes.is_empty() {
            self.doc["routes"] = json!(routes);
        }
        self.selected = index;
        self.point = 15;
        Ok(())
    }
    fn links(&mut self, ui: &mut Ui, duration: u32) -> Result<()> {
        ui.colored_label(MINT, "关联副本   ·   共享源面的控制网与形变帧");
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut self.assembly.copies)
                    .range(2..=64)
                    .prefix("含源面 ")
                    .suffix(" 份"),
            );
            ui.add(
                DragValue::new(&mut self.assembly.stagger)
                    .range(-999..=999)
                    .prefix("时差 ")
                    .suffix(" t"),
            );
        });
        let mut result = Ok(());
        ui.horizontal(|ui| {
            if button(ui, "环形排列") {
                result = self.arrange_copies(self.assembly.copies, self.assembly.stagger, false);
            }
            if button(ui, "镜像 X") {
                result = self.arrange_copies(2, 0, true);
            }
            if button(ui, "关联一份") {
                result = self.arrange_copies(2, 0, false);
                if result.is_ok() {
                    let c = &mut self.doc["emitters"][self.selected]["copies"][self.assembly.copy];
                    c["rotation"] = json!([0., 0., 0.]);
                    c["translation"] = json!([1., 0., 0.]);
                }
            }
        });
        result?;
        let mut result = Ok(());
        let i = self.selected;
        let l = &mut self.doc["emitters"][i];
        if let Some(list) = l
            .get_mut("copies")
            .and_then(Value::as_array_mut)
            .filter(|a| !a.is_empty())
        {
            let index = &mut self.assembly.copy;
            *index = (*index).min(list.len() - 1);
            ui.horizontal_wrapped(|ui| {
                for j in 0..list.len() {
                    ui.selectable_value(index, j, format!("#{}", j + 1));
                }
            });
            let k = *index;
            let mut c: Instance = serde_json::from_value(list[k].clone())?;
            let before = json!(c);
            ui.horizontal(|ui| {
                ui.checkbox(&mut c.mirror, "镜像");
                ui.checkbox(&mut c.reverse, "倒放");
                let mut color = c.tint.map(|x| x as f32);
                if ui.color_edit_button_rgb(&mut color).changed() {
                    c.tint = color.map(f64::from);
                }
                ui.label("染色");
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(DragValue::new(&mut c.delay).speed(0.2).suffix(" t"));
                ui.add(
                    DragValue::new(&mut c.rate)
                        .range(0.01..=100.)
                        .speed(0.01)
                        .prefix("速率 "),
                );
                ui.add(
                    DragValue::new(&mut c.scale)
                        .range(0.01..=100.)
                        .speed(0.01)
                        .prefix("比例 "),
                );
            });
            xyz(ui, "局部位移", &mut c.translation, 0.02);
            xyz(ui, "旋转角", &mut c.rotation, 0.5);
            ui.collapsing("旋转与缩放中心", |ui| {
                xyz(ui, "局部坐标", &mut c.pivot, 0.02)
            });
            if json!(c) != before {
                list[k] = json!(c);
            }
            let mut detach = false;
            ui.horizontal(|ui| {
                detach = button(ui, "转为独立曲面");
                if button(ui, "删除副本") {
                    list.remove(k);
                }
            });
            if detach {
                let independent = c.detach(l, duration)?;
                l["copies"].as_array_mut().unwrap().remove(k);
                let layers = self.doc["emitters"].as_array_mut().unwrap();
                self.selected = layers.len();
                layers.push(independent);
                self.point = 0;
                return Ok(());
            }
        }
        ui.separator();
        ui.colored_label(MINT, "细分与共边");
        ui.horizontal(|ui| {
            if button(ui, "左右细分") {
                result = self.divide(true);
            }
            if button(ui, "根尖细分") {
                result = self.divide(false);
            }
        });
        result?;
        if self.selected != i {
            return Ok(());
        }
        let layers = self.doc["emitters"].as_array_mut().unwrap();
        if let Some(seam) = layers[i].get("seam") {
            let mut s: Seam = serde_json::from_value(seam.clone())?;
            ui.label(format!("由 {} 驱动", s.master));
            if ui.checkbox(&mut s.smooth, "平滑切线").changed() {
                layers[i]["seam"] = json!(s);
            }
            if button(ui, "解除接缝") {
                layers[i].as_object_mut().unwrap().remove("seam");
            }
        } else {
            let s = &mut self.assembly.seam;
            let candidates: Vec<_> = layers
                .iter()
                .enumerate()
                .filter(|(j, p)| i != *j && p["source"]["kind"] == "surface")
                .map(|(_, l)| l["id"].as_str().unwrap())
                .collect();
            if let Some(&first) = candidates.first() {
                if !candidates.contains(&s.master.as_str()) {
                    s.master = first.into();
                }
                egui::ComboBox::from_id_salt("owner")
                    .selected_text(&s.master)
                    .show_ui(ui, |ui| {
                        for id in candidates {
                            ui.selectable_value(&mut s.master, id.into(), id);
                        }
                    });
                ui.horizontal(|ui| {
                    edges(ui, "from", &mut s.from);
                    ui.label("→");
                    edges(ui, "to", &mut s.to);
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut s.smooth, "平滑切线");
                    ui.checkbox(&mut s.flip, "反向");
                });
                if button(ui, "接到源面") {
                    layers[i]["seam"] = json!(s);
                }
            }
        }
        ui.colored_label(DIM, "同一局部坐标系下共享边线。平滑会接管相邻控制行。");
        Ok(())
    }

    fn compose_tools(&mut self, ui: &mut Ui, duration: u32) -> Result<()> {
        let mut result = Ok(());
        ui.colored_label(MINT, "添加曲面");
        egui::Grid::new("pieces")
            .num_columns(5)
            .spacing([4., 4.])
            .show(ui, |ui| {
                for (j, name) in forms::FORMS.into_iter().enumerate() {
                    if button(ui, name) {
                        self.piece(name, duration);
                    }
                    if j % 5 == 4 {
                        ui.end_row();
                    }
                }
            });
        if empty(&self.doc) && duration == 184 && button(ui, "灯岸") {
            self.start_lantern();
            return Ok(());
        }
        if empty(&self.doc) || !self.sculpting() {
            ui.label("选择一个面片开始制作，或从形变曲面菜单添加基础形状。");
            return Ok(());
        }
        ui.separator();
        if let Some(i) = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .position(|l| l["emission"]["surface"].is_object())
            && button(ui, "编辑发射源")
        {
            self.open_source(i);
        }
        if button(ui, "首个面片")
            && let Some(i) = self.doc["emitters"]
                .as_array()
                .unwrap()
                .iter()
                .position(|l| l["source"]["kind"] == "surface")
        {
            self.focus_node(Node::Layer(i));
        }
        if button(ui, "多重发射") {
            self.open_source(self.selected);
            return Ok(());
        }
        ui.colored_label(MINT, "关联与固定");
        ui.horizontal_wrapped(|ui| {
            if button(ui, "左右镜像") {
                result = self.arrange_copies(2, 0, true);
            }
            if button(ui, "七等分") {
                result = self.arrange_copies(7, 4, false);
            }
            if button(ui, "五等分") {
                result = self.arrange_copies(5, 4, false);
            }
            if button(ui, "固定根部") {
                pin(&mut self.doc["emitters"][self.selected]);
            }
        });
        result?;
        ui.colored_label(MINT, "写入形变帧");
        let l = &mut self.doc["emitters"][self.selected];
        ui.horizontal_wrapped(|ui| {
            for name in ["汇聚", "展翼", "振翅", "迟拍", "含苞", "飘散"] {
                if button(ui, name) {
                    forms::motion(l, name, duration);
                }
            }
        });
        if let Some(e) = l["source"]["settings"]["keys"].as_array() {
            ui.colored_label(
                DIM,
                format!(
                    "{} 帧 · {} 份  /  同刻写入会覆盖",
                    e.len(),
                    1 + l["copies"].as_array().map_or(0, Vec::len)
                ),
            );
        }
        ui.horizontal_wrapped(|ui|{
            if button(ui,"倾斜花面"){let l=&mut self.doc["emitters"][self.selected];l["transform"]["rotation_deg"]=json!({"const":[51.,0.,0.]});l["transform"]["translation"]=json!({"const":[0.,3.32,0.]});}
            if button(ui,"弧线飞行"){self.doc["motion"]=json!({"kind":"bezier","start":[-1.42,-0.42,-0.32],"control1":[-1.38,1.36,1.12],"control2":[1.25,-0.86,-0.85],"end":[1.51,0.39,0.23],"ping_pong":false});}
            if button(ui,"轮廓减量"){
                if let Some(routes)=self.doc.get_mut("routes").and_then(Value::as_array_mut){
                    for r in routes{
                        if let Some(n)=r["style"]["samples"].as_u64().filter(|x|*x>0){
                            let min=r["parts"].as_array().unwrap().len() as u64 * if r["style"]["tracking"]==true {3}else{2};
                            r["style"]["samples"]=json!((n*55/100).max(min));
                        }
                    }
                }
                for l in self.doc["emitters"].as_array_mut().unwrap().iter_mut().filter(|l|l["source"]["kind"]=="surface"){
                    let mut s=sculpt::settings(l);
                    if s.keys.iter().all(|k|k.offsets.is_empty()){
                        if s.layout==Layout::Mixed{s.layout=Layout::Border;}
                        s.count=(s.count*55/100).max(1);
                        for layer in &mut s.paint {if layer.samples>0{layer.samples=(layer.samples*55/100).max(2);}}l["source"]["settings"]=json!(s);
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            if button(ui, "形变总谱") {
                self.arrange.sheet = true;
                self.show_animation(Track::Morph);
            }
            if button(ui, "从头播放") {
                self.seek(0);
                self.editor.observe = true;
                self.running = true;
            }
            if button(ui, "回到造型") {
                self.jump(62.min(duration - 1));
                self.editor.select_shape();
            }
        });
        Ok(())
    }
    pub(super) fn assembly_panel(&mut self, ui: &mut Ui, duration: u32) {
        ui.spacing_mut().item_spacing = egui::vec2(5., 6.);
        ui.spacing_mut().button_padding.x = 7.;
        if self.parent.is_none() && self.workspace.project.is_none() {
            ui.horizontal(|ui| {
                hit(
                    ui.add(
                        egui::TextEdit::singleline(&mut self.assembly.id)
                            .hint_text("作品 ID")
                            .desired_width(73.),
                    ),
                    "作品 ID",
                );
                hit(
                    ui.add(
                        egui::TextEdit::singleline(&mut self.assembly.name)
                            .hint_text("作品名称")
                            .desired_width(107.),
                    ),
                    "作品名称",
                );
                if button(ui, "命名") {
                    let id = self.assembly.id.trim().to_owned();
                    if !id.is_empty()
                        && id.len() <= 7
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                        && !self.assembly.name.trim().is_empty()
                    {
                        self.doc["id"] = json!(id);
                        self.doc["label"] = json!(self.assembly.name.trim());
                        self.finish_edit();
                        self.workspace.id = id.to_owned();
                        self.namespace = format!("fx{id}");
                    } else {
                        self.message = "请输入名称和 1–7 位英文小写、数字或下划线 ID".into();
                    }
                }
            });
        }
        if !empty(&self.doc) {
            let mut pick = self.selected;
            egui::ComboBox::from_id_salt("source")
                .width(ui.available_width() - 8.)
                .selected_text(format!(
                    "源面  {}  ·  {}",
                    pick + 1,
                    self.doc["emitters"][pick]["label"]
                        .as_str()
                        .unwrap_or("未命名")
                ))
                .show_ui(ui, |ui| {
                    for (i, l) in self.doc["emitters"].as_array().unwrap().iter().enumerate() {
                        ui.selectable_value(
                            &mut pick,
                            i,
                            format!(
                                "{}  ·  {}",
                                l["id"].as_str().unwrap(),
                                l["label"].as_str().unwrap_or("未命名")
                            ),
                        );
                    }
                });
            if self.selected != pick {
                self.focus_node(Node::Layer(pick));
                self.editor.select_shape();
                self.assembly.copy = 0;
            }
        }
        ui.horizontal(|ui| {
            for (i, label) in ["组合", "笔刷", "副本与共边", "拼接"]
                .into_iter()
                .enumerate()
            {
                if hit(
                    ui.selectable_label(self.assembly.page == i as u8, label),
                    label,
                ) {
                    self.assembly.page = i as u8;
                    self.editor.select_shape();
                }
            }
            if button(ui, "控制网") {
                self.assembly.open = false;
                self.editor.sculpt.paint = None;
            }
        });
        ui.separator();
        let result = match self.assembly.page {
            0 => self.compose_tools(ui, duration),
            3 => {
                self.folds_panel(ui, duration);
                Ok(())
            }
            _ if !self.sculpting() => Err(anyhow::anyhow!("请先在组合页添加曲面")),
            1 => {
                self.brush_panel(ui);
                Ok(())
            }
            _ => self.links(ui, duration),
        };
        if let Err(e) = result {
            self.message = e.to_string();
        }
        if self.parent.is_none() {
            ui.separator();
            ui.horizontal(|ui| {
                if button(ui, "保存副本") {
                    self.save_button(true);
                }
                if hit(
                    ui.add_enabled(
                        !empty(&self.doc) && self.exporting.is_none(),
                        egui::Button::new("导出数据包"),
                    ),
                    "导出数据包",
                ) {
                    self.export();
                }
                ui.colored_label(DIM, "F6 渲染");
            });
        }
    }
}
pub(super) fn pin(l: &mut Value) {
    let mut s = sculpt::settings(l);
    let mut w = s.weights.unwrap_or([1.; 16]);
    w[..4].fill(0.);
    s.weights = Some(w);
    l["source"]["settings"] = json!(s);
}
