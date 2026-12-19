use super::{DIM, MINT, Studio, layers, new_project, source_bytes, svg::Drawing};
use anyhow::{Context, Result, bail, ensure};
use eframe::egui;
use serde_json::{Value, json};
use std::{sync::mpsc, time::Duration};

#[derive(Default)]
pub(super) struct Import {
    pending: Option<mpsc::Receiver<Result<Drawing>>>,
    drawing: Option<Drawing>,
}

impl Import {
    pub(super) fn active(&self) -> bool {
        self.pending.is_some() || self.drawing.is_some()
    }
}
impl Studio {
    pub(super) fn start_svg(&mut self, bytes: Vec<u8>, name: String) {
        let (tx, rx) = mpsc::channel();
        self.import = Import {
            pending: Some(rx),
            drawing: None,
        };
        self.message = "正在读取 SVG 轮廓".into();
        std::thread::spawn(move || {
            let _ = tx.send(Drawing::parse(&bytes, name));
        });
    }
    pub(super) fn import_dialog(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.import.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.import.pending = None;
                    match result {
                        Ok(d) => {
                            self.import.drawing = Some(d);
                            self.message = "设置轮廓尺寸和点距".into();
                        }
                        Err(e) => self.message = format!("无法导入 SVG  {e:#}"),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.import.pending = None;
                    self.message = "SVG 解析中断".into();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(40))
                }
            }
        }
        let Some(d) = self.import.drawing.as_mut() else {
            return;
        };
        let mut open = true;
        let mut choice = None;
        egui::Window::new("SVG 轮廓导入")
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(&d.name);
                ui.colored_label(DIM, "仅采样几何路径，忽略填充、描边样式和原色。");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut d.vertical, false, "水平 XZ");
                    ui.selectable_value(&mut d.vertical, true, "竖直 XY");
                    ui.add(
                        egui::DragValue::new(&mut d.width)
                            .range(0.1..=500.)
                            .speed(0.05)
                            .prefix("长边 "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut d.spacing)
                            .range(0.005..=10.)
                            .speed(0.005)
                            .prefix("点距 ")
                            .max_decimals(3),
                    );
                });
                let count = d.count();
                ui.colored_label(
                    if count <= 16384 {
                        MINT
                    } else {
                        egui::Color32::GOLD
                    },
                    format!("{count} 个发射点   /   上限 16384"),
                );
                ui.add_enabled_ui(count <= 16384, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("作为新效果打开").clicked() {
                            choice = Some(true);
                        }
                        if ui.button("追加到当前效果").clicked() {
                            choice = Some(false);
                        }
                    })
                });
            });
        if let Some(fresh) = choice {
            let result = (|| -> Result<()> {
                let d = self.import.drawing.as_ref().unwrap();
                let duration = if fresh {
                    60
                } else {
                    self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32
                };
                let mut layer = layers::layer("points", duration);
                layer["label"] = json!("SVG 轮廓");
                layer["source"] = d.source()?;
                if fresh {
                    let mut doc: Value = serde_json::from_slice(&new_project())?;
                    doc["emitters"][0] = layer;
                    doc["label"] = json!("矢量轮廓");
                    let bytes = source_bytes(&doc)?;
                    self.import.drawing = None;
                    self.request(super::guard::Pending::Svg(bytes));
                    return Ok(());
                } else if !self.add_art(layer) {
                    return Ok(());
                }
                self.editor.observe = true;
                self.sketch = None;
                self.import.drawing = None;
                self.message = "已导入 SVG 轮廓，保存效果后即可独立使用".into();
                Ok(())
            })();
            if let Err(e) = result {
                self.message = format!("无法导入  {e:#}");
            }
        } else if !open {
            self.import.drawing = None;
            self.message = "已取消导入".into();
        }
    }
    pub(super) fn load_source(&mut self, data: &[u8]) -> Result<()> {
        let doc: Value = serde_json::from_slice(data)?;
        if doc.get("format").is_some() || !doc["frames"].is_array() {
            return self.load(data);
        }
        let (effect, report) = legacy(&doc)?;
        self.load(&source_bytes(&effect)?)?;
        self.editor.observe = true;
        self.saved.clear();
        self.message = report;
        Ok(())
    }
}

fn color(raw: &str) -> Result<[f64; 4]> {
    let s = raw
        .strip_prefix('#')
        .context("旧格子颜色需要 #RGB 或 #RRGGBB")?;
    ensure!(
        matches!(s.len(), 3 | 6) && s.bytes().all(|c| c.is_ascii_hexdigit()),
        "旧格子颜色需要 #RGB 或 #RRGGBB"
    );
    let mut c = [1.; 4];
    for (i, v) in c.iter_mut().enumerate().take(3) {
        let part = if s.len() == 3 {
            s[i..i + 1].repeat(2)
        } else {
            s[2 * i..2 * i + 2].to_owned()
        };
        *v = f64::from(u8::from_str_radix(&part, 16)?) / 255.;
    }
    Ok(c)
}

// Import the editable emission frames only. No legacy runtime functions are copied.
fn legacy(src: &Value) -> Result<(Value, String)> {
    let frames = src["frames"].as_array().context("旧矩阵缺少 frames")?;
    let base = &src["default"];
    ensure!(
        base.is_null() || base.is_object(),
        "旧矩阵 default 格式不正确"
    );
    let dust = |id: &Value| id.is_null() || id == "minecraft:dust";
    ensure!(
        dust(&base["particle"]),
        "当前旧矩阵导入仅支持 minecraft:dust"
    );
    let field = |obj: &Value, k: &str, fallback: Value| obj.get(k).cloned().unwrap_or(fallback);
    let cell = field(src, "cell", json!(0.25))
        .as_f64()
        .context("cell 应为数字")?;
    let origin = field(src, "origin", json!([0., 0., 0.]));
    let motion: [f64; 3] = serde_json::from_value(field(base, "motion", json!([0, 0, 0])))?;
    let moving = motion != [0.; 3];
    let catalog: Value = serde_json::from_str(include_str!("../../../data/particles-1.21.8.json"))?;
    let defaults = &catalog["configs"]["dust"];
    let mut layers = vec![];
    let mut tick = 0u32;
    let mut total = 0;
    let mut nonempty = 0;
    for (f, frame) in frames.iter().enumerate() {
        let ticks = frame["ticks"].as_u64().context("旧矩阵帧时长无效")?;
        ensure!(
            ticks > 0 && ticks <= 72000 && u64::from(tick) + ticks <= 72000,
            "矩阵时间轴超限"
        );
        let cells = frame["cells"].as_array().context("缺少 cells")?;
        nonempty += usize::from(!cells.is_empty());
        total += cells.len();
        ensure!(cells.len() <= 16384, "第 {} 帧点数超过 16384", f + 1);
        let mut groups: [Vec<Value>; 2] = Default::default();
        for entry in cells {
            let c = entry.as_array().context("旧格子需要数组")?;
            ensure!(
                (3..=5).contains(&c.len()),
                "旧格子需要坐标、可选颜色和粒子 ID"
            );
            ensure!(
                c.len() < 5 || c[4] == "minecraft:dust",
                "第 {} 帧包含非 dust 粒子，未导入",
                f + 1
            );
            let mut coords = [0.; 3];
            for i in 0..3 {
                coords[i] = c[i].as_i64().context("旧格子坐标必须为整数")? as f64 * cell;
            }
            let mut p = json!({"position":coords});
            if c.len() >= 4 {
                p["color"] = json!(color(c[3].as_str().context("旧格子颜色需要字符串")?)?);
            }
            groups[usize::from(c.len() == 5)].push(p);
        }
        for (override_id, points) in groups.into_iter().enumerate() {
            if points.is_empty() {
                continue;
            }
            ensure!(layers.len() < 128, "拆分后超过 128 个图层");
            let cfg = if override_id == 0 {
                &base["config"]
            } else {
                defaults
            };
            let count = if moving {
                json!(0)
            } else {
                field(base, "count", json!(1))
            };
            let delta = if moving {
                json!(motion)
            } else {
                field(base, "spread", json!([0, 0, 0]))
            };
            let speed = if moving {
                json!(1.)
            } else {
                field(base, "speed", json!(0.))
            };
            let visibility = if base["force"] == true {
                "force"
            } else {
                "normal"
            };
            layers.push(json!({
                "id":format!("frame_{f}_{override_id}"),"label":format!("第 {} 帧 · {tick} t",f+1),
                "source":{"type":"points","points":points,"provenance":{"format":"legacy_matrix","settings":{"frame":f}}},
                "transform":{"translation":{"const":origin}},"schedule":{"type":"once","at_tick":tick},
                "output":{"particle":"minecraft:dust","config":{
                    "color":{"const":field(cfg,"color",defaults["color"].clone())},
                    "scale":{"const":field(cfg,"scale",defaults["scale"].clone())}},
                    "count":{"const":count},"delta":{"const":delta},"speed":{"const":speed},
                    "point_color":"replace","visibility":visibility}
            }));
        }
        tick += ticks as u32;
    }
    if layers.is_empty() {
        bail!("旧矩阵没有非空帧");
    }
    let report = format!(
        "已导入旧矩阵   {} 帧   {total} 点   {} 层   拆分 {} 层   ·   只迁移 dust 帧，未复制旧控制函数",
        frames.len(),
        layers.len(),
        layers.len() - nonempty
    );
    Ok((
        json!({"id":src["id"],"label":field(src,"label",src["id"].clone()),"schema_version":1,"format":"mc-particle-effect","minecraft_version":"1.21.8","timeline":{"loop":field(src,"loop",json!(false)),"duration_ticks":tick},"emitters":layers}),
        report,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_old_dust_frame_commands() -> Result<()> {
        let Some(path) = std::env::var_os("MCFX_LEGACY_TEST_DIR") else {
            return Ok(());
        };
        let mut app = Studio::start(&egui::Context::default())?;
        app.load_source(include_bytes!("../../../examples/boss_ring.json"))?;
        for i in 0..4 {
            let file = std::path::Path::new(&path).join(format!("boss_ring_{}.mcfunction", i + 1));
            let old = std::fs::read_to_string(file)?;
            let lines: Vec<_> = old.lines().filter(|l| l.starts_with("particle ")).collect();
            let sites = app.effect.frame(i * 3)?;
            assert_eq!(lines.len(), sites.len());
            for (cmd, site) in lines.iter().zip(sites) {
                let parts: Vec<_> = cmd.split_whitespace().collect();
                let (rgb, scale) = parts[1]
                    .strip_prefix("minecraft:dust{color:[")
                    .unwrap()
                    .strip_suffix('}')
                    .unwrap()
                    .split_once("],scale:")
                    .unwrap();
                let diff = |actual: f64, old: &str| {
                    let s = old.trim_start_matches('~');
                    let n = if s.is_empty() {
                        0.
                    } else {
                        s.parse::<f64>().unwrap()
                    };
                    assert!((actual - n).abs() <= 0.0005, "{actual} != {n}");
                };
                for (x, v) in site.dust.color.into_iter().zip(rgb.split(',')) {
                    diff(x, v);
                }
                diff(site.dust.scale, scale);
                for j in 0..3 {
                    diff(site.position[j], parts[j + 2]);
                    diff(site.dust.delta[j], parts[j + 5]);
                }
                diff(site.dust.speed, parts[8]);
                assert_eq!(site.dust.count, parts[9].parse::<u32>()?);
                assert_eq!(site.dust.force, parts.get(10) == Some(&"force"));
            }
        }
        Ok(())
    }
    #[test]
    fn matrix_sample_and_overrides() -> Result<()> {
        let mut app = Studio::start(&egui::Context::default())?;
        app.load_source(include_bytes!("../../../examples/boss_ring.json"))?;
        assert_eq!(
            app.doc["timeline"],
            json!({"loop":true,"duration_ticks":12})
        );
        for t in 0..12 {
            assert_eq!(app.effect.frame(t)?.len(), if t % 3 == 0 { 32 } else { 0 });
        }
        let matrix = json!({"id":"legacy","default":{"config":{"scale":1.7},"motion":[1,0,0],"force":true},"frames":[{"ticks":2,"cells":[]},{"ticks":3,"cells":[[1,2,3],[0,0,0,"#abc","minecraft:dust"]]}]});
        app.load_source(&serde_json::to_vec(&matrix)?)?;
        let frame = app.effect.frame(2)?;
        assert_eq!(frame[0].position, [0.25, 0.5, 0.75]);
        assert_eq!(frame[0].dust.scale, 1.7);
        assert_eq!(frame[1].dust.scale, 1.);
        assert_eq!(frame[1].dust.color[0], 170. / 255.);
        assert_eq!(
            (
                frame[1].dust.count,
                frame[1].dust.speed,
                frame[1].dust.force
            ),
            (0, 1., true)
        );
        let before = app.snapshot.clone();
        let mut bad = matrix.clone();
        bad["default"]["particle"] = json!("minecraft:flame");
        assert!(app.load_source(&serde_json::to_vec(&bad)?).is_err());
        assert_eq!(app.snapshot, before);
        Ok(())
    }
}
