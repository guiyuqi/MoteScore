use super::*;
use std::path::PathBuf;
#[derive(Default)]
pub(super) struct Desk {
    open: bool,
    path: String,
    mode: usize,
    report: Option<(Vec<u8>, Value)>,
    file: Option<Value>,
}
impl Desk {
    fn read(&mut self, app: &Studio, mode: &str, load: bool) -> Result<()> {
        self.report = None;
        if load {
            self.file = None;
            let file = PathBuf::from(self.path.trim().trim_matches('"'));
            let meta = file.metadata()?;
            anyhow::ensure!(
                meta.is_file() && meta.len() <= 8_000_000,
                "请选择不超过 8 MB 的实测记录"
            );
            self.file = Some(serde_json::from_slice(&std::fs::read(file)?)?);
        }
        let mut q = json!({"priority":mode});
        if let Some(f) = &self.file {
            q["ledger"] = f.clone()
        }
        let hash = mcfx::pack::hash(&super::super::super::source_bytes(&app.doc)?);
        let r = visibility::fidelity::review(&app.effect, &hash, &q)?;
        self.report = Some((app.snapshot.clone(), r));
        Ok(())
    }
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui) -> bool {
        ui.toggle_value(&mut self.open, "双环境复测");
        if !self.open {
            return false;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ["原版优先", "平衡", "光影优先"].iter().enumerate() {
                if ui.selectable_value(&mut self.mode, i, *n).changed() {
                    self.report = None
                }
            }
        });
        if self.path.is_empty()
            && let Ok(p) = std::env::current_exe()
            && let Some(root) = p.parent()
        {
            self.path = root.join("docs/grading-0871.json").display().to_string();
        }
        ui.label("双环境记录 · 仅接收匹配当前修订的 JSON");
        if ui.text_edit_singleline(&mut self.path).changed() {
            self.file = None;
            self.report = None
        }
        let load = button(ui, "读取实测");
        if button(ui, "安排补拍") || load {
            if !load
                && self
                    .report
                    .as_ref()
                    .is_some_and(|(s, _)| s != &app.snapshot)
            {
                self.file = None;
            }
            if let Err(e) = self.read(app, ["vanilla", "balanced", "shader"][self.mode], load) {
                app.message = e.to_string();
                self.file = None
            }
        }
        if let Some((stamp, r)) = &self.report {
            if stamp != &app.snapshot {
                ui.label("作品已修改，需重新规划。");
                return true;
            }
            if r["policy"].is_null() {
                ui.label("仅生成观察计划，尚无实测。");
            } else {
                ui.label(format!(
                    "实测结论 · {}",
                    r["policy"]["status"].as_str().unwrap_or_default()
                ));
                for b in r["policy"]["blockers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .take(6)
                {
                    ui.label(b);
                }
                ui.label(format!(
                    "优先复核 {} / {} 窗，旧档待核 {} 窗",
                    r["policy"]["primary"],
                    r["policy"]["attention"],
                    r["history"].as_array().map_or(0, Vec::len)
                ));
                for a in r["attention"].as_array().into_iter().flatten() {
                    let t = a["tick"].as_u64().unwrap_or_default() as u32;
                    if button(
                        ui,
                        &format!(
                            "{} · {t} 刻 · {}",
                            a["view"].as_str().unwrap_or_default(),
                            match a["reason"].as_str() {
                                Some("opposed") => "双端趋势相反",
                                Some("loss") => "局部回落",
                                _ => "样本不足",
                            }
                        ),
                    ) {
                        app.jump(t);
                        app.running = false;
                    }
                }
            }
            ui.label(format!(
                "双端四机位 · 原稿/候选/原稿 · {} 个时刻",
                r["ticks"]
            ));
            for (i, b) in r["batches"].as_array().into_iter().flatten().enumerate() {
                ui.label(format!("第 {} 批  {b}", i + 1));
            }
        }
        true
    }
}
