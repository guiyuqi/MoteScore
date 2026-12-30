//! Per-viewer forecasts stay outside the document. Recalculating an existing
//! project never enables thinning until the author accepts a specific policy.
use super::{AMBER, DIM, MINT, Studio, Ui, egui};
use serde_json::Value;
use std::sync::mpsc;

pub(super) struct Panel {
    distances: Vec<f64>,
    result: Option<Value>,
    pending: Option<mpsc::Receiver<anyhow::Result<Value>>>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            distances: mcfx::audience::DISTANCES.to_vec(),
            result: None,
            pending: None,
        }
    }
}
impl Panel {
    pub(super) fn reset(&mut self) {
        self.result = None;
        self.pending = None;
    }
}

impl Studio {
    pub(super) fn audience_panel(&mut self, ui: &mut Ui) {
        let panel = &mut self.perf.audience;
        ui.label("观众距运动原点的距离（格）");
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for d in &mut panel.distances {
                changed |= ui
                    .add(egui::DragValue::new(d).speed(0.5).range(0.0..=4096.))
                    .changed();
            }
            if ui
                .add_enabled(panel.distances.len() < 16, egui::Button::new("＋"))
                .clicked()
            {
                panel.distances.push(8.);
                changed = true;
            }
            if ui
                .add_enabled(panel.distances.len() > 1, egui::Button::new("−"))
                .clicked()
            {
                panel.distances.pop();
                changed = true;
            }
        });
        if changed {
            panel.reset();
        }
        if ui
            .add_enabled(
                panel.pending.is_none(),
                egui::Button::new("比较同步施放  ·  1 / 4 / 8 / 16 实例"),
            )
            .clicked()
        {
            let doc = self.doc.clone();
            let policy = self.perf.policy.clone();
            let viewers = panel.distances.clone();
            let (tx, rx) = mpsc::channel();
            panel.result = None;
            panel.pending = Some(rx);
            std::thread::spawn(move || {
                let report = super::super::source_bytes(&doc)
                    .and_then(|bytes| mcfx::audience::analyze(&bytes, &policy, &viewers));
                let _ = tx.send(report);
            });
        }
        if let Some(rx) = &panel.pending {
            match rx.try_recv() {
                Ok(result) => {
                    panel.pending = None;
                    match result {
                        Ok(v) => panel.result = Some(v),
                        Err(err) => self.message = format!("多人分析失败 · {err:#}"),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(90));
                }
                Err(_) => {
                    panel.pending = None;
                    self.message = "多人分析线程已退出".into();
                }
            }
        }
        let Some(report) = &panel.result else { return };
        let d = &report["dispatch"];
        if let Some(rows) = report["reference"]["measurements"].as_array() {
            ui.colored_label(MINT, "同源实测  ·  0.78.1 四人回环");
            for r in rows.iter().filter(|r| r["instances"] == 16) {
                let label = match r["mode"].as_str() {
                    Some("linear") => "原始",
                    Some("routed") => "分段",
                    _ => "逐人",
                };
                ui.small(format!(
                    "16 实例 {label}  ·  服务端 P95 {} ms",
                    r["tick_ms"]["p95"]
                ));
            }
            ui.small("实测分界为 12 / 20 / 24 格。下方按当前工程重新估算。");
            if let Some(runs) = report["reference"]["front_single_client"].as_array()
                && !runs.is_empty()
            {
                ui.collapsing("单客户端正面实测  ·  全程合计", |ui| {
                    for r in runs {
                        let mode = match r["mode"].as_str() {
                            Some("linear") => "原始",
                            Some("routed") => "分段",
                            _ => "逐人",
                        };
                        let warn = r["gaps"] != 0 || r["longFrames"] != 0;
                        ui.colored_label(
                            if warn { AMBER } else { DIM },
                            format!(
                                "{mode} #{}　{} B　发射 {} ms　建粒 {} ms",
                                r["trial"], r["bytes"], r["serverMs"], r["clientMs"]
                            ),
                        );
                        if warn {
                            ui.small(format!(
                                "收包停顿 {} 次 · 长帧 {} 次",
                                r["gaps"], r["longFrames"]
                            ));
                        }
                    }
                    ui.small("只计粒子协议帧。建粒计时不含 GPU 绘制。");
                });
            }
        }
        ui.label(format!(
            "每轮时间判断  {} → {} 次",
            d["linear_checks_per_cycle"], d["checks_per_cycle"]
        ));
        ui.label("同刻峰值  ·  发射命令与消息条数");
        egui::Grid::new("viewer_peak")
            .striped(true)
            .spacing([9., 4.])
            .show(ui, |ui| {
                for s in ["实例", "当前命令", "当前包", "共享包", "逐人包"] {
                    ui.small(s);
                }
                ui.end_row();
                for (i, n) in mcfx::audience::INSTANCES.iter().enumerate() {
                    ui.label(n.to_string());
                    ui.label(report["current"]["matrix"][i]["peak_server_particles"].to_string());
                    for k in ["current", "shared", "per_viewer"] {
                        ui.label(report[k]["matrix"][i]["peak_packet_ceiling"].to_string());
                    }
                    ui.end_row();
                }
            });
        let row = &report["per_viewer"]["matrix"][0];
        ui.label("逐人候选  ·  单实例每位观众");
        for person in row["viewers"].as_array().into_iter().flatten() {
            let life = &person["lifetime"];
            ui.small(format!(
                "{} 格  ·  {} 包  ·  在场 {}  上界 {}",
                person["distance"], person["packets"], life["expected"], life["upper"]
            ));
        }
        let saved = report["packet_savings_per_instance"]
            .as_i64()
            .unwrap_or_default();
        ui.colored_label(
            if saved > 0 { MINT } else { AMBER },
            if saved > 0 {
                format!("相对共享分档，单实例预计少发 {saved} 包")
            } else {
                "此站位下共享分档即可".into()
            },
        );
        ui.colored_label(DIM,"同维度，按原点估算投递上限。原版还会对每个点检查距离。逐人分档增加选择器计算，远景可能减少细节。");
        let policy = serde_json::from_value(report["per_viewer"]["policy"].clone()).ok();
        if let Some(p) = policy
            && p != self.perf.policy
            && ui.button("预览逐人候选  ·  可撤销").clicked()
        {
            self.apply_policy(p, false);
        }
    }
}
