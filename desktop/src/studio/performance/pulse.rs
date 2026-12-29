//! Correlated Observer windows. Keep raw alerts and observations separate.
use super::{AMBER, DIM, MINT, Ui, egui, memory};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{fs::File, io::Read, path::PathBuf, sync::mpsc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    runs: usize,
    alerts: usize,
    receives: usize,
    frames: usize,
    windows: usize,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    id: String,
    group: String,
    test: String,
    view: String,
    trial: usize,
    label: String,
    ticks: Vec<i64>,
    start_ms: f64,
    end_ms: f64,
    receive_ms: Option<f64>,
    frame_ms: Option<f64>,
    swap_ms: Option<f64>,
    server_pause_ms: Option<f64>,
    queue_ms: Option<f64>,
    overlap_ms: Option<f64>,
}
#[derive(Deserialize)]
struct Baseline {
    id: String,
    view: String,
    segment: String,
    rounds: usize,
    mean: f64,
    min: f64,
    max: f64,
    spread: f64,
}
#[derive(Deserialize)]
struct Report {
    schema: usize,
    study: String,
    counts: Counts,
    windows: Vec<Window>,
    baseline: Vec<Baseline>,
}
fn parse(bytes: &[u8]) -> Result<Report> {
    let r: Report = serde_json::from_slice(bytes)?;
    let c = &r.counts;
    ensure!(
        r.schema == 1
            && !r.study.is_empty()
            && c.runs > 0
            && c.receives.checked_add(c.frames) == Some(c.alerts)
            && c.windows == r.windows.len()
            && c.windows <= c.alerts
            && (c.windows == 0) == (c.alerts == 0),
        "异常窗口与原始告警数不符"
    );
    for w in &r.windows {
        ensure!(
            !w.ticks.is_empty()
                && w.start_ms <= w.end_ms
                && [
                    w.receive_ms,
                    w.frame_ms,
                    w.swap_ms,
                    w.server_pause_ms,
                    w.queue_ms,
                    w.overlap_ms
                ]
                .into_iter()
                .flatten()
                .all(|n| n >= 0.),
            "异常时间范围无效"
        );
    }
    for b in &r.baseline {
        ensure!(
            b.rounds >= 2
                && b.min >= 0.
                && b.max <= 1.
                && b.mean + 1e-6 >= b.min
                && b.mean <= b.max + 1e-6
                && (b.max - b.min - b.spread).abs() <= 0.00001,
            "重复测量缺少可比较的范围"
        );
    }
    Ok(r)
}
fn read(path: String, current: bool) -> Result<Report> {
    let path = if path.trim().is_empty() {
        memory::builtin(if current { "willow76" } else { "pulse751" })?.with_file_name("pulse.json")
    } else {
        PathBuf::from(path.trim().trim_matches('"'))
    };
    let f = File::open(path)?;
    ensure!(f.metadata()?.is_file(), "请选择 pulse.json 文件");
    let mut buf = vec![];
    const LIMIT: u64 = 16 * 1024 * 1024;
    f.take(LIMIT + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() <= LIMIT as usize, "诊断文件超过 16 MiB");
    parse(&buf)
}

#[derive(Default)]
pub(super) struct Viewer {
    data: Option<Report>,
    path: String,
    current: bool,
    error: Option<String>,
    pending: Option<mpsc::Receiver<Result<Report>>>,
    index: usize,
    view: String,
    segment: String,
}
impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.small("留空查看实测案例，也可粘贴 pulse.json 路径。");
        ui.text_edit_singleline(&mut self.path);
        ui.horizontal_wrapped(|ui| {
            if self.path.trim().is_empty() {
                ui.selectable_value(&mut self.current, false, "纸鸢");
                ui.selectable_value(&mut self.current, true, "风柳");
            }
            if ui
                .add_enabled(self.pending.is_none(), egui::Button::new("读取诊断"))
                .clicked()
            {
                let (tx, rx) = mpsc::channel();
                let path = self.path.clone();
                let mode = self.current;
                self.pending = Some(rx);
                self.error = None;
                self.data = None;
                std::thread::spawn(move || {
                    let _ = tx.send(read(path, mode));
                });
            }
        });
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(data)) => {
                    self.pending = None;
                    self.index = data
                        .windows
                        .iter()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| {
                            (a.end_ms - a.start_ms).total_cmp(&(b.end_ms - b.start_ms))
                        })
                        .map_or(0, |(i, _)| i);
                    self.view = "all".into();
                    self.segment = "slow".into();
                    self.data = Some(data);
                }
                Ok(Err(e)) => {
                    self.error = Some(e.to_string());
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(_) => {
                    self.pending = None;
                    self.error = Some("读取任务中断".into());
                }
            }
        }
        if let Some(msg) = &self.error {
            ui.colored_label(AMBER, msg);
        }
        let Some(d) = &self.data else {
            return;
        };
        let c = &d.counts;
        ui.label(format!("{} · {} 轮 · {} 条告警", d.study, c.runs, c.alerts));
        ui.colored_label(
            if c.windows > 0 { AMBER } else { MINT },
            format!(
                "收包 {} · 长帧 {} · 合并为 {} 个窗口",
                c.receives, c.frames, c.windows
            ),
        );
        if let Some(w) = d.windows.get(self.index) {
            ui.horizontal(|ui| {
                if ui.button("上一处").clicked() {
                    self.index = (self.index + c.windows - 1) % c.windows;
                }
                ui.label(format!("{} / {}", self.index + 1, c.windows));
                if ui.button("下一处").clicked() {
                    self.index = (self.index + 1) % c.windows;
                }
            });
            ui.label(format!(
                "{} · {} · {} / {} 第 {} 轮",
                w.id, w.view, w.group, w.test, w.trial
            ));
            ui.colored_label(MINT, &w.label);
            ui.small(format!(
                "第 {:?} 刻 · {:.1}–{:.1} ms",
                w.ticks, w.start_ms, w.end_ms
            ));
            let width = ui.available_width().max(120.);
            let chart = [
                ("处理间隔", w.receive_ms),
                ("游戏长帧", w.frame_ms),
                ("两者重叠", w.overlap_ms),
                ("窗口交换", w.swap_ms),
                ("服务器暂停", w.server_pause_ms),
                ("客户端队列", w.queue_ms),
            ];
            let max = chart.iter().filter_map(|(_, v)| *v).fold(50., f64::max);
            for (label, v) in chart {
                ui.horizontal(|ui| {
                    ui.add_sized([82., 18.], egui::Label::new(label));
                    if let Some(ms) = v {
                        ui.add(
                            egui::ProgressBar::new((ms / max) as f32)
                                .desired_width((width - 98.).max(32.))
                                .text(format!("{ms:.2} ms")),
                        );
                    } else {
                        ui.colored_label(DIM, "无记录");
                    }
                });
            }
            ui.small("时间重合仅提供排查线索。不同进程的时钟分开计算。");
        }
        ui.separator();
        ui.strong("同包重复测量 · 缺口率");
        for (key, selected) in [("机位", &mut self.view), ("区间", &mut self.segment)] {
            let choices = d
                .baseline
                .iter()
                .map(|b| {
                    if key == "机位" {
                        b.view.as_str()
                    } else {
                        b.segment.as_str()
                    }
                })
                .collect::<std::collections::BTreeSet<_>>();
            if let Some(first) = choices.first()
                && !choices.contains(selected.as_str())
            {
                *selected = (*first).into();
            }
            let label = |x: &str| {
                match x {
                    "all" => "全部",
                    "slow" => "慢刻",
                    "fast" => "快刻",
                    "detail" => "近景",
                    "top" => "俯视",
                    "side" => "侧面",
                    "front" => "正面",
                    _ => x,
                }
                .to_string()
            };
            egui::ComboBox::from_id_salt(("pulse", key))
                .selected_text(label(selected))
                .show_ui(ui, |ui| {
                    for c in choices {
                        ui.selectable_value(selected, c.to_string(), label(c));
                    }
                });
        }
        let mut n = 0;
        for b in d
            .baseline
            .iter()
            .filter(|b| b.view == self.view && b.segment == self.segment)
        {
            n += 1;
            ui.label(format!(
                "{} · {} 轮 · 均值 {:.2}%",
                b.id,
                b.rounds,
                100. * b.mean
            ));
            ui.colored_label(
                DIM,
                format!(
                    "{:.2}–{:.2}% · 波动 {:.2} 个百分点",
                    b.min * 100.,
                    b.max * 100.,
                    b.spread * 100.
                ),
            );
        }
        if n == 0 {
            ui.label("本组没有同条件复测");
        }
        ui.small("范围仅来自已采集轮次。改善小于自然波动时，建议复拍。");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pulse_reports_do_not_count_one_frame_as_two_incidents() -> Result<()> {
        for (var, n) in [("MCFX_PULSE_STUDY", Some(7)), ("MCFX_WILLOW_STUDY", None)] {
            if let Some(dir) = std::env::var_os(var) {
                let raw = std::fs::read(PathBuf::from(dir).join("pulse.json"))?;
                let report = parse(&raw)?;
                if let Some(n) = n {
                    assert_eq!(report.counts.windows, n);
                    assert_eq!(report.counts.alerts, 11);
                }
                assert!(report.baseline.iter().any(|s| s.rounds >= 3));
                let mut changed: serde_json::Value = serde_json::from_slice(&raw)?;
                changed["counts"]["windows"] = serde_json::json!(999999);
                assert!(parse(&serde_json::to_vec(&changed)?).is_err());
            }
        }
        Ok(())
    }
}
