//! Route the selected stroke through the regular emitter, life and field tools.
use super::{
    DIM, MINT, Node, Studio, Tab, Track,
    assembly::button,
    emission_ui::{defaults, pick},
    number,
};
use eframe::egui::{self, Color32, Ui};
use serde_json::{Value, json};

fn preset(p: &mut Value, style: usize) {
    let (rate, speed, cone, gravity, inherit, dir) = match style {
        0 => (2, 0.112, 38, 0.006, 0.82, "outward"),
        1 => (1, 0.085, 26, 0.004, 0.55, "outward"),
        _ => (1, 0.062, 47, 0.003, 0.7, "edge"),
    };
    p["mode"] = json!("trail");
    p["direction"] = json!(dir);
    p["rate"] = json!({"const":rate});
    p["speed"] = json!({"const":speed});
    p["cone_deg"] = json!({"const":cone});
    p["trail_ticks"] = json!(14);
    p["variation"] = json!(0.46);
    p["drag"] = json!(0.042);
    p["gravity"] = json!(gravity);
    p["surface"]["inherit"] = json!(inherit);
    p["surface"]["hold"] = json!(2);
}

impl Studio {
    pub(super) fn bind_surface(&mut self, route: Option<usize>, paint: Option<usize>) {
        let mut target = self.selected;
        let mut src = json!({"source":"face","trigger":"steady","threshold":0.48,"inherit":0.7,"hold":2,"budget":0,"flip":false,"density":[]});
        if let Some(i) = route {
            let Some(r) = self.routes().get(i).cloned() else {
                self.message = "请先绘制跨面纹路".into();
                return;
            };
            let layers = self.doc["emitters"].as_array().unwrap();
            let Some(first) = layers.iter().position(|l| l["id"] == r.parts[0].surface) else {
                return;
            };
            target = layers
                .iter()
                .position(|l| l["emission"]["surface"]["route"] == r.id)
                .unwrap_or(first);
            src["source"] = json!("route");
            src["route"] = json!(r.id);
            if r.style.flow.is_some() {
                src["trigger"] = json!("pass");
            }
        } else if let Some(i) = paint {
            let paint = &self.doc["emitters"][target]["source"]["settings"]["paint"][i];
            if !paint.is_null() {
                src["source"] = json!("paint");
                src["slot"] = json!(i);
                if paint["flow"].is_object() {
                    src["trigger"] = json!("pass");
                }
            }
        }
        if self.doc["emitters"][target]["source"]["kind"] != "surface" {
            self.message = "请选择一个曲面图层".into();
            return;
        }
        let p = &mut self.doc["emitters"][target]["emission"];
        if !p.is_object() {
            *p = defaults();
            p["surface"] = src;
            preset(p, 0);
        } else {
            p["enabled"] = json!(true);
            if p["surface"]["source"] != src["source"]
                || p["surface"]["route"] != src["route"]
                || p["surface"]["slot"] != src["slot"]
            {
                for k in ["inherit", "hold", "budget", "threshold", "flip", "density"] {
                    if !p["surface"][k].is_null() {
                        src[k] = p["surface"][k].clone();
                    }
                }
                p["surface"] = src;
            }
        }
        self.finish_edit();
        self.open_source(target);
    }
    pub(super) fn open_source(&mut self, target: usize) {
        self.focus_node(Node::Layer(target));
        self.choose_tab(Tab::Emit);
        self.anim.track = Track::LaunchSpeed;
        self.locate_emission();
    }

    fn make_room(&mut self) {
        // Compare against the unmodified source-only peak, including all other layers.
        let mut baseline = self.doc.clone();
        let p = &mut baseline["emitters"][self.selected]["emission"];
        p["enabled"] = json!(false);
        let Ok(base) = mcfx::effect::Effect::parse(&serde_json::to_vec(&baseline).unwrap()) else {
            return;
        };
        let layer = &self.doc["emitters"][self.selected];
        let p = &layer["emission"];
        let Some(rate) = p["rate"]["const"].as_f64() else {
            self.message = "动画发射率请手动配置峰值与余量".into();
            return;
        };
        let length = if p["mode"] == "native" {
            1
        } else {
            p["trail_ticks"].as_u64().unwrap()
                + p["surface"]["hold"].as_u64().unwrap_or(0)
                + u64::from(p["mode"] == "hybrid")
        };
        let mut ids = vec![layer["id"].clone()];
        if p["surface"]["source"] == "route"
            && let Some(r) = self.routes().iter().find(|r| p["surface"]["route"] == r.id)
        {
            ids = r.parts.iter().map(|part| json!(part.surface)).collect();
            ids.sort_by_key(|id| id.to_string());
            ids.dedup();
        }
        let reserve = (rate.round() as usize * length as usize).div_ceil(ids.len());
        let mut next = self.doc.clone();
        for l in next["emitters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter(|l| ids.contains(&l["id"]))
        {
            let s = &mut l["source"]["settings"];
            let count = s["count"].as_u64().unwrap() as usize;
            let Some(left) = count.checked_sub(reserve) else {
                self.message = "底面点数不足，请降低发射率或缩短寿命".into();
                return;
            };
            s["count"] = json!(left);
        }
        next["emitters"][self.selected]["emission"]["surface"]["budget"] =
            json!(base.counts.peak.min(16384));
        if let Err(e) = mcfx::effect::Effect::parse(&serde_json::to_vec(&next).unwrap()) {
            self.message = format!("无法腾出点数，描线和控制网已保留  ·  {e:#}");
            return;
        }
        self.doc = next;
        self.finish_edit();
        self.message = format!(
            "每面预留 {reserve} 点，维持全图峰值 {} 点 / 刻。Ctrl+Z 恢复",
            base.counts.peak
        );
    }
    pub(super) fn surface_inspector(&mut self, ui: &mut Ui) {
        let i = self.selected;
        let Some(parent) = self.material_index(i) else {
            return;
        };
        let painted = self.doc["emitters"][parent]["source"]["settings"]["paint"].clone();
        if !self.doc["emitters"][i]["emission"]["surface"].is_object() {
            if button(ui, "启用曲面局部发射") {
                self.bind_surface(None, None);
            }
            return;
        }
        let cap = self.doc["emitters"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["emission"]["enabled"] != false)
            .filter_map(|l| l["emission"]["surface"]["budget"].as_u64())
            .filter(|&n| n > 0)
            .min()
            .unwrap_or(0);
        let routes = self.routes();
        let l = &mut self.doc["emitters"][i];
        let id = l["id"].as_str().unwrap();
        ui.separator();
        ui.colored_label(MINT, "曲面脱离   /   触发与预算");
        if let Some((want, got, held)) = self.effect.surface_load(id, self.tick) {
            ui.label(format!(
                "附着 {held}    脱离 {got} / {want}    全图峰值 {}",
                self.effect.counts.peak
            ));
            if want > got {
                ui.colored_label(Color32::GOLD, "本刻余量不足，已减少散粒子。");
            }
        }

        let paint = painted.as_array();
        let p = &mut l["emission"];
        let mut reserve = false;
        let mut brush = false;
        ui.horizontal_wrapped(|ui| {
            for (k, name) in ["飞散", "疏落", "浮尘"].iter().enumerate() {
                if button(ui, name) {
                    preset(p, k);
                }
            }
            let assigned = p["surface"]["budget"].as_u64().unwrap_or(0) > 0;
            ui.add_enabled_ui(!assigned && i == parent, |ui| {
                reserve = button(ui, "预留轨迹")
            })
            .response
            .on_disabled_hover_text(
                "已设上限。重新预留前请先撤销原分配或恢复底面点数并将上限清零。",
            );
        });
        ui.horizontal_wrapped(|ui| {
            if i == parent {
                brush = button(ui, "发射密度笔");
            }
            if cap > 0 {
                ui.label(format!("共享上限 {cap} 点 / 刻"));
            }
        });
        if cap > 0 && self.effect.counts.peak > cap as usize {
            ui.colored_label(
                Color32::GOLD,
                "主体超过上限。请降低底面点数，主体不会自动删减。",
            );
        }
        let mut direction = p["direction"].clone();
        let src = &mut p["surface"];
        let mut choices = vec![
            ("face", 0, "整面".to_owned()),
            ("base", 0, "根部".into()),
            ("tip", 0, "尖端".into()),
            ("left", 0, "左边".into()),
            ("right", 0, "右边".into()),
        ];

        for (k, coat) in paint.into_iter().flatten().enumerate() {
            choices.push((
                "paint",
                k,
                format!("色层 {} · {}", k + 1, coat["name"].as_str().unwrap_or("")),
            ));
        }
        for (k, r) in routes.iter().enumerate() {
            choices.push(("route", k, format!("跨面 {} · {}", k + 1, r.style.name)));
        }
        let slot = src["slot"].as_u64().unwrap_or(0) as usize;
        let mut choice = choices
            .iter()
            .position(|(key, k, _)| {
                src["source"] == *key
                    && match *key {
                        "route" => src["route"] == routes[*k].id,
                        "paint" => *k == slot,
                        _ => true,
                    }
            })
            .unwrap_or(0);
        let prev = choice;
        egui::ComboBox::from_id_salt("release-source")
            .width(250.)
            .selected_text(&choices[choice].2)
            .show_ui(ui, |ui| {
                for (i, (_, _, name)) in choices.iter().enumerate() {
                    ui.selectable_value(&mut choice, i, name);
                }
            });
        let (key, k, _) = choices[choice];
        if choice != prev {
            src["source"] = json!(key);
            for name in ["route", "slot", "partner"] {
                src.as_object_mut().unwrap().remove(name);
            }
            if key == "paint" {
                src["slot"] = json!(k);
            }
            if key == "route" {
                src["route"] = json!(routes[k].id);
            }
            src["trigger"] = json!("steady");
        }
        let animated = match key {
            "paint" => paint.unwrap()[k]["flow"].is_object(),
            "route" => routes[k].style.flow.is_some(),
            _ => false,
        };
        if animated {
            let mut trigger = src.get("trigger").cloned().unwrap_or(json!("steady"));
            let prev = trigger.clone();
            ui.horizontal_wrapped(|ui| {
                pick(
                    ui,
                    &mut trigger,
                    &[
                        ("steady", "持续"),
                        ("light", "亮区"),
                        ("pass", "流光经过"),
                        ("end", "抵达末端"),
                        ("fade", "消退"),
                    ],
                );
            });
            if trigger != prev {
                src["trigger"] = trigger;
                src.as_object_mut().unwrap().remove("partner");
            }
            if key == "route" {
                ui.menu_button("汇合时发射", |ui| {
                    for (j, r) in routes
                        .iter()
                        .enumerate()
                        .filter(|(j, r)| *j != k && r.style.flow.is_some())
                    {
                        if ui.button(format!("{} · {}", j + 1, r.style.name)).clicked() {
                            src["trigger"] = json!("meet");
                            src["partner"] = json!(r.id);
                            ui.close();
                        }
                    }
                });
                if src["trigger"] == "meet" {
                    ui.label(format!("汇合对象 {}", src["partner"]));
                }
            }
            if !src["trigger"].is_null() && src["trigger"] != "steady" {
                optional_number(ui, src, "threshold", "亮度阈值", 0.0..=1.);
            }
        } else {
            ui.colored_label(DIM, "持续发射。选择带流光的笔迹可按光带触发。");
        }
        ui.horizontal_wrapped(|ui| {
            pick(
                ui,
                &mut direction,
                &[("normal", "法线"), ("stroke", "沿线"), ("edge", "向外缘")],
            );
            let mut flip = src["flip"] == true;
            if ui.checkbox(&mut flip, "反向").changed() {
                src["flip"] = json!(flip);
            }
        });
        optional_number(ui, src, "inherit", "速度继承", -4.0..=4.);
        for (name, label, max) in [("hold", "附着刻数", 80), ("budget", "全图上限", 16384)]
        {
            let mut v = src[name].as_u64().unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(label);
                if ui
                    .add(egui::DragValue::new(&mut v).range(0..=max))
                    .changed()
                {
                    src[name] = json!(v);
                }
            });
        }
        p["direction"] = direction;
        if p["mode"] == "native" {
            ui.label("原版仅在脱离时发射，附着期间不补绘。");
        }
        ui.colored_label(
            DIM,
            "上限 0 为不限。各层共享最小正上限，保留主体与已脱离轨迹。",
        );
        if reserve {
            self.make_room();
        }
        if brush {
            self.density_brush();
        }
        ui.horizontal_wrapped(|ui| {
            if button(ui, "返回绘色") {
                self.focus_node(Node::Layer(parent));
                self.choose_tab(Tab::Ink);
            }
            if button(ui, "返回组合") {
                self.focus_node(Node::Layer(parent));
                self.assemble();
                self.assembly.page = 0;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if i == parent && button(ui, "解除局部发射") {
                let p = &mut self.doc["emitters"][i]["emission"];
                p.as_object_mut().unwrap().remove("surface");
                p["direction"] = json!("axis");
            }
        });
    }
}

fn optional_number(
    ui: &mut Ui,
    src: &mut Value,
    key: &str,
    label: &str,
    range: std::ops::RangeInclusive<f64>,
) {
    let mut n = src.get(key).cloned().unwrap_or(json!(0.0));
    let prev = n.clone();
    number(ui, label, &mut n, range, 0.01);
    if prev != n {
        src[key] = n;
    }
}
