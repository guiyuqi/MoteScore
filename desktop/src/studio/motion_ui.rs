use super::{layers::components, number, section};
use eframe::egui::{self, Ui};
use serde_json::{Value, json};

pub(super) fn edit(ui: &mut Ui, doc: &mut Value, selected: &mut usize) {
    let duration = doc["timeline"]["duration_ticks"].as_u64().unwrap() as i32;
    let mut kind = doc["motion"]["kind"].as_str().unwrap_or("fixed").to_owned();
    let old = kind.clone();
    section(ui, "整组运动   /   以实例为原点");
    ui.horizontal_wrapped(|ui| {
        for (key, name) in [
            ("fixed", "固定"),
            ("orbit", "环绕"),
            ("bezier", "贝塞尔"),
            ("polyline", "折线"),
        ] {
            ui.selectable_value(&mut kind, key.to_owned(), name);
        }
    });
    if kind != old {
        *selected = 0;
        let back = duration >= 3;
        match kind.as_str() {
            "orbit" => {
                doc["motion"] =
                    json!({"kind":"orbit","radius":2.0,"height":1.0,"phase_deg":0,"turns":1})
            }
            "bezier" => {
                doc["motion"] = json!({"kind":"bezier","start":[-2.4,0,0],"control1":[-1,3,1],"control2":[1,-1,-2],"end":[2.4,1,0],"ping_pong":back})
            }
            "polyline" => {
                doc["motion"] =
                    json!({"kind":"polyline","points":[[-2,0,0],[0,2,0],[2,0,0]],"ping_pong":back})
            }
            _ => {
                doc.as_object_mut().unwrap().remove("motion");
            }
        }
    }
    ui.separator();
    if kind == "fixed" {
        ui.label("相对锚点保持不动。绑定实体后仍会随它平移。");
    } else {
        let m = &mut doc["motion"];
        if kind == "orbit" {
            number(ui, "环绕半径", &mut m["radius"], 0.01..=1000., 0.02);
            number(ui, "相对高度", &mut m["height"], -1000.0..=1000., 0.02);
            number(ui, "起始角 / 度", &mut m["phase_deg"], -3600.0..=3600., 0.5);
            let mut turns = m["turns"].as_i64().unwrap() as i32;
            let mut count = turns.abs();
            let mut reverse = turns < 0;
            ui.horizontal(|ui| {
                ui.label("每周期圈数");
                ui.add(egui::DragValue::new(&mut count).range(1..=(duration - 1).max(1)));
                ui.checkbox(&mut reverse, "反向");
            });
            turns = if reverse { -count } else { count };
            m["turns"] = json!(turns);
        } else {
            let mut back = m["ping_pong"].as_bool().unwrap();
            if ui.checkbox(&mut back, "往返播放").changed() {
                m["ping_pong"] = json!(back);
            }
            if kind == "bezier" {
                for (i, (key, title)) in [
                    ("start", "起点"),
                    ("control1", "控制点 1"),
                    ("control2", "控制点 2"),
                    ("end", "终点"),
                ]
                .into_iter()
                .enumerate()
                {
                    ui.selectable_value(selected, i, title);
                    components(ui, &mut m[key], 0.02);
                }
            } else {
                let points = m["points"].as_array_mut().unwrap();
                let mut delete = None;
                for (i, p) in points.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.selectable_value(selected, i, format!("路径点 {}", i + 1));
                        components(ui, p, 0.02);
                        if ui.small_button("移除此点").clicked() {
                            delete = Some(i);
                        }
                    });
                }
                if let Some(i) = delete
                    && points.len() > 2
                {
                    points.remove(i);
                    *selected = if i < *selected {
                        *selected - 1
                    } else {
                        (*selected).min(points.len() - 1)
                    };
                }
                if points.len() < 4096 && ui.button("+ 路径点").clicked() {
                    let mut p = points.last().unwrap().clone();
                    p[0] = json!(p[0].as_f64().unwrap() + 1.);
                    *selected = points.len();
                    points.push(p);
                }
            }
        }
        section(
            ui,
            &format!(
                "{duration} tick   ·   {:.2} 秒 / 周期",
                duration as f32 / 20.
            ),
        );
        ui.label("路径只移动整组发射位置，已发出的粒子自然消散。");
    }
    ui.separator();
    ui.label("spawn 在固定位置播放。attach 绑定命令的执行实体。");
}
