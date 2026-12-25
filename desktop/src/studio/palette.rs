//! Catalog and reusable output settings. Never store geometry or resource files in a swatch.
use super::*;
use mcfx::particle::{Kind, QUEUES, catalog};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Saved {
    stars: BTreeSet<String>,
    styles: BTreeMap<String, Value>,
}
#[derive(Default)]
pub(super) struct Library {
    pub open: bool,
    query: String,
    family: String,
    saved: Saved,
    title: String,
    notice: String,
    failed: bool,
}
const FILE: &str = "particle-styles.json";
fn kind(out: &Value) -> Option<Kind> {
    Kind::find(out["particle"].as_str()?)
}
fn style(out: &Value) -> Value {
    json!({"particle":out["particle"],"config":out["config"]})
}
fn change(layer: &mut Value, k: Kind, preset: Option<&Value>) {
    let out = &mut layer["output"];
    let mut config = k.config();
    if let Some(p) = preset {
        config = p["config"].clone();
    } else {
        for key in ["color", "scale", "alpha", "to_color", "block_state", "item"] {
            if config.get(key).is_some()
                && let Some(old) = out["config"].get(key)
            {
                config[key] = old.clone();
            }
        }
    }
    out["particle"] = json!(k.id());
    if !k.tint() {
        out.as_object_mut().unwrap().remove("point_color");
    }
    if config.is_null() {
        out.as_object_mut().unwrap().remove("config");
    } else {
        out["config"] = config;
    }
    if layer["source"]["kind"] == "burst" {
        layer["output"]["count"] = json!({"const":u32::from(k.dust())});
        if !k.dust() {
            layer["source"]["settings"]["gravity"] = json!({"const":0.});
        }
    }
}
impl Library {
    pub fn load(root: &Path) -> Self {
        let mut lib = Self::default();
        let path = root.join(FILE);
        if path.exists() {
            let read = || -> Result<Saved> {
                let meta = path.symlink_metadata()?;
                ensure!(
                    meta.is_file() && meta.len() <= 1 << 20,
                    "样式文件过大或不是常规文件"
                );
                let saved: Saved = serde_json::from_slice(&fs::read(path)?)?;
                ensure!(
                    saved.styles.len() <= 64 && saved.styles.values().all(|s| kind(s).is_some()),
                    "存在不支持的样式"
                );
                Ok(saved)
            };
            match read() {
                Ok(saved) => lib.saved = saved,
                Err(e) => {
                    lib.failed = true;
                    lib.notice = format!("样式库只读，文件未修改  {e}");
                }
            }
        }
        lib
    }
    fn persist(&mut self, root: &Path) {
        let write = || -> Result<()> {
            let data = serde_json::to_vec(&self.saved)?;
            ensure!(data.len() <= 1 << 20, "样式库超过 1 MB");
            fs::create_dir_all(root)?;
            let tmp = root.join(format!("styles-{}.tmp", std::process::id()));
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            let result = file.write_all(&data).and_then(|_| file.sync_all());
            drop(file);
            if let Err(e) = result.and_then(|_| fs::rename(&tmp, root.join(FILE))) {
                let _ = fs::remove_file(tmp);
                return Err(e.into());
            }
            Ok(())
        };
        self.notice = match write() {
            Ok(()) => "已保存到本机样式库".into(),
            Err(e) => format!("本次修改仅在当前会话生效  {e}"),
        };
    }
    fn matches(&self, id: &str, k: Option<Kind>, q: &str) -> bool {
        (match self.family.as_str() {
            "全部" => true,
            "收藏" => self.saved.stars.contains(id),
            "" | "可输出" => k.is_some(),
            filter => k.is_some_and(|k| k.group() == filter),
        }) && (id.contains(q) || k.is_some_and(|k| k.name().contains(q) || k.group().contains(q)))
    }
}
fn chip(ui: &mut Ui, k: Kind) {
    let rgb = k.rgb().map(|v| (v * 255.) as u8);
    let (r, _) = ui.allocate_exact_size(egui::vec2(32., 32.), egui::Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 5., INK);
    let t = ui.input(|i| i.time) as f32;
    for n in 0..9 {
        let a = (t * 0.64 + n as f32 / 9.).fract();
        let d = Vec2::angled(n as f32 * 2.4 + t * 0.35) * a * 15.;
        let center = r.center() + d;
        let mut color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        color = color.gamma_multiply(1. - a * 0.76);
        let size = 2. + (1. - a) * 4.;
        p.rect_filled(
            egui::Rect::from_center_size(center, Vec2::splat(size)),
            0.,
            color,
        );
    }
}
impl Studio {
    pub(super) fn library_dialog(&mut self, ctx: &egui::Context) {
        if !self.library.open {
            return;
        }
        let w = ctx.content_rect().width().min(770.) - 48.;
        let h = ctx.content_rect().height();
        let layer = &self.doc["emitters"][self.selected];
        let target = layer["label"]
            .as_str()
            .or_else(|| layer["id"].as_str())
            .unwrap_or("当前图层");
        let current = &layer["output"];
        let lib = &mut self.library;
        let mut choice = None;
        let mut save = false;
        let mut close = false;
        let modal=egui::Modal::new("particle_lib".into()).frame(egui::Frame::new().fill(Color32::from_rgb(15,21,31)).inner_margin(15.).corner_radius(8.).stroke(Stroke::new(1_f32,EDGE))).show(ctx,|ui|{
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y=7.;
            ui.horizontal_wrapped(|ui|{
                ui.heading("粒子库");
                ui.colored_label(MINT,format!("1.21.8    ·    {} 种已校准  /  {} 种原版",Kind::ALL.len(),catalog().len()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    close=ui.button("关闭  Esc").clicked();
                });
            });
            ui.horizontal_wrapped(|ui|{
                ui.add(egui::TextEdit::singleline(&mut lib.query).desired_width(195.).hint_text("搜索名称或粒子 ID"));
                for tag in ["可输出","全部","收藏","我的样式"]{
                    if ui.selectable_label(lib.family==tag || (tag=="可输出" && lib.family.is_empty()),tag).clicked(){lib.family=tag.into();}
                }
            });
            let query=lib.query.trim().to_lowercase();
            if lib.family=="我的样式"{
                ui.horizontal_wrapped(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut lib.title).hint_text("样式名称").char_limit(30));
                    let name=lib.title.trim();
                    if ui.add_enabled(!lib.failed && !name.is_empty() && lib.saved.styles.len()<64 && !lib.saved.styles.contains_key(name),Button::new("保存当前图层样式")).clicked(){
                        lib.saved.styles.insert(name.into(),style(current));
                        lib.title.clear();save=true;
                    }
                });
                ui.colored_label(DIM,"仅保存粒子类型、参数和颜色尺寸曲线。新样式请使用不同名称。");
            }else{
                ui.horizontal_wrapped(|ui|{
                    for tag in ["基础","战斗","火焰","烟雾","魔法","自然","碎片"]{
                        if ui.selectable_label(lib.family==tag,tag).clicked(){lib.family=tag.into();}
                    }
                });
            }
            ui.separator();
            let height=(h-304.).clamp(100.,368.);
            let cols=if w>610.{3}else if w>412.{2}else{1};
            egui::ScrollArea::vertical().id_salt(&lib.family).max_height(height).min_scrolled_height(height).auto_shrink([false,false]).show(ui,|ui|{
                if lib.family=="我的样式"{
                    let mut remove=None;
                    for (name,s) in &lib.saved.styles {
                        let Some(k)=kind(s) else{continue};
                        if !name.to_lowercase().contains(&query)&&!k.id().contains(&query)&&!k.name().contains(&query){continue;}
                        ui.horizontal_wrapped(|ui|{
                            chip(ui,k);
                            if ui.button(name).clicked(){choice=Some((k,Some(s.clone())));}
                            ui.colored_label(DIM,k.name());
                            ui.menu_button("管理",|ui|{
                                if ui.button("确认移除样式").clicked(){remove=Some(name.clone());ui.close();}
                            });
                        });
                    }
                    if let Some(name)=remove{lib.saved.styles.remove(&name);save=true;}
                    if lib.saved.styles.is_empty(){ui.label("还没有保存的样式。先选好粒子，再为它取一个名字。");}
                    return;
                }
                let list:Vec<_>=catalog().iter().filter_map(|v|{
                    let id=v["id"].as_str()?;
                    let k=Kind::find(id);
                    lib.matches(id,k,&query).then_some((id,k,v))
                }).collect();
                if list.is_empty(){ui.colored_label(DIM,"没有匹配的粒子。试试「全部」，或清空搜索词。");}
                for row in list.chunks(cols){
                    ui.columns(cols,|columns|{
                        for (col,&(id,k,v)) in columns.iter_mut().zip(row){
                            col.push_id(id,|ui|{
                                let active=current["particle"]==id;
                                let fill=if active{Color32::from_rgb(28,69,73)}else{BG};
                                egui::Frame::new().fill(fill).corner_radius(5.).inner_margin(7.).show(ui,|ui|{
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui|{
                                        if let Some(k)=k{
                                            chip(ui,k);
                                            if ui.button(k.name()).on_hover_text(format!("{}队列 · 点击用于当前图层",QUEUES[k.queue()])).clicked(){
                                                choice=Some((k,None));
                                            }
                                        }else{ui.colored_label(DIM,"仅查阅").on_hover_text(format!("尚未适配输出和渲染。参数 {}，纹理 {} 帧",v["config"],v["textures"].as_array().map_or(0,Vec::len)));}
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                                            let star=lib.saved.stars.contains(id);
                                            if ui.add_enabled(!lib.failed,Button::new(if star{"★"}else{"☆"})).on_hover_text("收藏 / 取消收藏").clicked(){
                                                if !lib.saved.stars.remove(id){lib.saved.stars.insert(id.to_owned());}
                                                save=true;
                                            }
                                        });
                                    });
                                    ui.add(egui::Label::new(RichText::new(id.trim_start_matches("minecraft:")).size(13.).color(if active{MINT}else{DIM})).truncate()).on_hover_text(id);
                                });
                            });
                        }
                    });
                }
            });
            ui.separator();
            ui.add(egui::Label::new(format!("应用到「{target}」  ·  保留兼容曲线，Ctrl+Z 可撤销")).truncate());
            if !lib.notice.is_empty(){ui.colored_label(Color32::GOLD,&lib.notice);}
        });
        ctx.request_repaint_after(Duration::from_millis(60));
        if save {
            lib.persist(&self.root);
        }
        if close || modal.should_close() {
            lib.open = false;
        }
        if let Some((k, preset)) = choice {
            let r = &mut self.doc["emitters"][self.selected];
            change(r, k, preset.as_ref());
            match self.validate_edit() {
                Ok(diff) => {
                    if let Some(previous) = diff {
                        self.remember(previous);
                    }
                    self.library.open = false;
                    self.message = format!("已应用 {}   ·   F6 查看渲染", k.name());
                }
                Err(()) => self.library.notice = self.message.clone(),
            }
        }
    }
}

pub(super) fn params(ui: &mut Ui, layer: &mut Value, open: &mut bool) {
    let Some(k) = kind(&layer["output"]) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        if ui.button(RichText::new("粒子库…").color(MINT)).clicked() {
            *open = true;
        }
        ui.strong(k.name()).on_hover_text(k.id());
        ui.colored_label(DIM, QUEUES[k.queue()]);
    });
    let out = &mut layer["output"];
    match k {
        Kind::Transition => {
            let value = &mut out["config"]["to_color"]["const"];
            let mut rgb = std::array::from_fn(|i| value[i].as_f64().unwrap_or(0.) as f32);
            ui.horizontal(|ui| {
                ui.label("渐变终色");
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    *value = json!(rgb);
                }
            });
        }
        Kind::Block | Kind::Item => {
            let key = if k == Kind::Block {
                "block_state"
            } else {
                "item"
            };
            let v = &mut out["config"][key]["const"];
            egui::ComboBox::from_id_salt("resource")
                .selected_text(v.as_str().unwrap_or_default())
                .show_ui(ui, |ui| {
                    for id in k.resources() {
                        ui.selectable_value(v, json!(id), *id);
                    }
                });
        }
        Kind::Entity | Kind::Flash => {
            let mut alpha = out["config"]["alpha"]["const"].as_f64().unwrap_or(1.);
            if ui
                .add(egui::Slider::new(&mut alpha, 0.0..=1.).text("不透明度"))
                .changed()
            {
                out["config"]["alpha"] = json!({"const":alpha});
            }
        }
        _ => {}
    }
    if layer["emission"]["enabled"] == true {
        ui.colored_label(
            DIM,
            if layer["source"]["kind"] == "surface_stream" && !k.dust() {
                "烘焙轨迹也使用此类型，颜色和大小依粒子类型而定。"
            } else if k.dust() {
                "尾迹使用此粉尘，原生发射使用末地烛。"
            } else {
                "原生发射使用此类型，烘焙尾迹使用粉尘。"
            },
        );
    } else if !matches!(layer["source"]["kind"].as_str(), Some("burst" | "spray")) {
        let out = &mut layer["output"];
        ui.collapsing("数量与速度", |ui| {
            let mut count = out["count"]["const"].as_u64().unwrap_or(1);
            let mut speed = out["speed"]["const"].as_f64().unwrap_or(0.);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::DragValue::new(&mut count)
                            .range(0..=i32::MAX as u64)
                            .prefix("数量 "),
                    )
                    .changed()
                {
                    out["count"] = json!({"const":count});
                }
                if ui
                    .add(
                        egui::DragValue::new(&mut speed)
                            .range(0.0..=1e6)
                            .speed(0.01)
                            .prefix("速度 "),
                    )
                    .changed()
                {
                    out["speed"] = json!({"const":speed});
                }
            });
            let mut v = out["delta"]
                .get("const")
                .cloned()
                .unwrap_or(json!([0, 0, 0]));
            let old = v.clone();
            layers::vector(
                ui,
                if count == 0 {
                    "方向  ·  仅发射一粒"
                } else {
                    "位置标准差"
                },
                &mut v,
                0.01,
            );
            if v != old {
                out["delta"] = json!({"const":v});
            }
            if count > 16384 {
                ui.colored_label(Color32::GOLD, "一次请求超过单队列容量。");
            }
        });
    }
}

pub(super) fn breakdown(ui: &mut Ui, data: &Value) {
    let Some(types) = data["types"].as_array() else {
        return;
    };
    egui::CollapsingHeader::new(format!("粒子预算   ·   {} 种", types.len()))
        .default_open(types.len() > 1)
        .show(ui, |ui| {
            ui.colored_label(DIM, "共享队列    ·    预计峰值 / 上界");
            for q in data["queues"].as_array().into_iter().flatten() {
                let high = q["upper"].as_u64().unwrap_or(0);
                if high == 0 {
                    continue;
                }
                let cap = q["capacity"].as_u64().unwrap_or(16384);
                let text = format!(
                    "{}    {} / {high}    限 {cap}",
                    q["name"].as_str().unwrap_or(""),
                    q["expected"]
                );
                ui.colored_label(if high > cap { Color32::GOLD } else { MINT }, text);
            }
            egui::Grid::new("type-cost")
                .spacing([12., 4.])
                .show(ui, |ui| {
                    for label in ["类型", "命令", "请求"] {
                        ui.colored_label(DIM, label);
                    }
                    ui.end_row();
                    for row in types {
                        let id = row["id"].as_str().unwrap_or("");
                        ui.label(Kind::find(id).map_or(id, |k| k.name()))
                            .on_hover_text(id);
                        ui.label(row["commands"].to_string());
                        ui.label(row["requested"].to_string());
                        ui.end_row();
                    }
                });
            ui.small("统计当前效果或排练全程。同队列粒子共享容量。");
        });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switch_output_and_save_style() -> Result<()> {
        let mut doc: Value = serde_json::from_slice(&new_project())?;
        for shape in ["ring", "burst", "points", "spray"] {
            doc["emitters"][0] = layers::layer(shape, 60);
            for &k in Kind::ALL {
                change(&mut doc["emitters"][0], k, None);
                Effect::parse(&serde_json::to_vec(&doc)?)?;
                assert_eq!(kind(&doc["emitters"][0]["output"]), Some(k));
            }
        }
        let p = super::super::test_directory("style")?;
        let mut lib = Library::default();
        lib.saved.stars.insert(Kind::Flame.id().into());
        lib.saved
            .styles
            .insert("碎屑".into(), style(&doc["emitters"][0]["output"]));
        lib.persist(&p);
        let other = Library::load(&p);
        assert_eq!(kind(&other.saved.styles["碎屑"]), Some(Kind::Item));
        assert!(other.saved.stars.contains("minecraft:flame"));
        fs::remove_dir_all(p)?;
        Ok(())
    }
}
