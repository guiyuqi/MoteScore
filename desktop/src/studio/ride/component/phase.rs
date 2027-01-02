use super::*;
use mcfx::effect::ride::visibility::phase;

#[derive(Default)]
pub(super) struct Review {
    path: String,
    reference: u32,
    selected: usize,
    report: Option<(Vec<u8>, Value)>,
}
impl Review {
    pub(super) fn panel(&mut self, ui: &mut Ui, app: &mut Studio) -> Result<()> {
        let n = app.doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少时长")? as u32;
        let events: Vec<_> = app
            .effect
            .ride_plan
            .instances
            .iter()
            .filter(|i| i.active)
            .collect();
        if n > 2 && !events.is_empty() {
            self.selected = self.selected.min(events.len() - 1);
            ComboBox::from_id_salt("phase_event")
                .width(201.)
                .show_index(ui, &mut self.selected, events.len(), |j| {
                    let e = events[j];
                    format!(
                        "{} · 第 {} 次 · {} 刻",
                        e.event, e.occurrence, e.contact.tick
                    )
                });
            let selected = events[self.selected];
            if self.reference == 0 {
                self.reference = selected.contact.tick;
            }
            ui.add(
                DragValue::new(&mut self.reference)
                    .range(2..=n - 1)
                    .prefix("原稿触点 "),
            );
            let opts = json!({"event":selected.event,"occurrence":selected.occurrence,"reference":self.reference});
            if let Ok(r) = phase::plan(&app.effect, &opts) {
                ui.small(format!("计划采集 {} 刻 · 四机位双环境", r["ticks"]));
                ui.horizontal_wrapped(|ui| {
                    for row in r["phase"].as_array().into_iter().flatten() {
                        if ui
                            .small_button(format!("{} → {}", row["reference"], row["candidate"]))
                            .clicked()
                        {
                            app.jump(row["candidate"].as_u64().unwrap() as u32);
                            app.running = false;
                        }
                    }
                });
                if r["omitted"] != json!([]) {
                    ui.colored_label(GOLD, format!("超出时长，已略过 {}", r["omitted"]));
                }
            }
        }
        if self.path.is_empty()
            && let Ok(exe) = std::env::current_exe()
            && let Some(root) = exe.parent()
        {
            self.path = root.join("docs/grading-0881.json").display().to_string();
        }
        ui.small("选择与原作修订一致的实测记录");
        if ui.text_edit_singleline(&mut self.path).changed() {
            self.report = None;
        }
        if button(ui, "核对同阶段与轮廓") {
            self.report = None;
            let path = PathBuf::from(self.path.trim().trim_matches('"'));
            let meta = path.metadata()?;
            ensure!(
                meta.is_file() && meta.len() <= 8_000_000,
                "实测记录应小于 8 MB"
            );
            let ledger: Value = serde_json::from_slice(&std::fs::read(path)?)?;
            let hash = mcfx::pack::hash(&super::super::super::source_bytes(&app.doc)?);
            let r = phase::review(&app.effect, &hash, &ledger)?;
            self.report = Some((app.snapshot.clone(), r));
        }
        if let Some((revision, r)) = &self.report {
            if &app.snapshot != revision {
                ui.small("工程已变化，请重新核对。");
                return Ok(());
            }
            let s = &r["summary"];
            if r["type"] == "contour" {
                for (k, label) in [("vanilla", "原版"), ("shader", "光影")] {
                    let x = &s["stems"][k];
                    ui.label(format!(
                        "{}  缺口 {:.2}%   最长 {:.1} px",
                        label,
                        x["gapRate"].as_f64().unwrap_or_default() * 100.,
                        x["longestPx"].as_f64().unwrap_or_default()
                    ));
                }
                if r["proposal"].is_null() && r["local"].is_null() {
                    ui.small("没有通过全部保护条件的补笔提案，保留原稿。");
                } else if let Some(copies) = r["local"]["pins"].as_object() {
                    ui.small("副本补笔仅通过离线试算。可在局部锁点试画，需另拍复核。");
                    for (name, pins) in copies {
                        ui.label(format!("{name} · {}  {pins}", r["local"]["layer"]));
                    }
                }
            } else {
                for (key, label) in [("clock", "同刻"), ("phase", "同阶段")] {
                    ui.label(format!(
                        "{label}  有效 {} / {}  分歧 {}  待核 {}",
                        s[key]["measured"], s[key]["windows"], s[key]["opposed"], s[key]["limited"]
                    ));
                }
            }
            for row in r["attention"].as_array().into_iter().flatten().take(16) {
                let t = row["tick"].as_u64().unwrap_or_default() as u32;
                let view = match row["view"].as_str() {
                    Some("front") => "正面",
                    Some("side") => "侧面",
                    Some("detail") => "近景",
                    _ => "俯视",
                };
                let mode = match row["mode"].as_str() {
                    Some("phase") => "同阶段",
                    Some("clock") => "同刻",
                    Some("vanilla") => "原版",
                    _ => "光影",
                };
                let cause = match row["reason"].as_str() {
                    Some("gap") => "最长断口",
                    Some("missing") => "缺测",
                    _ => "分歧",
                };
                if ui
                    .small_button(format!("{mode} · {view} · {t} 刻 · {cause}"))
                    .clicked()
                {
                    app.jump(t);
                    app.running = false;
                }
            }
        }
        Ok(())
    }
}
