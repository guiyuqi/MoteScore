//! Portable transport reports contain intervals and marker counts, never network payloads.
use super::{AMBER, DIM, MINT, Ui, egui, memory};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{fs::File, io::Read, path::PathBuf, sync::mpsc};

#[derive(Deserialize)]
struct Report {
    format: String,
    runs: Vec<Run>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    source: String,
    id: String,
    view: String,
    trial: usize,
    packets: u64,
    ticks: usize,
    probe: bool,
    power: String,
    stalls: usize,
    long_frames: usize,
    max_handle_ms: f64,
    max_callback_ms: Option<f64>,
    max_loop_ms: Option<f64>,
    max_pending_markers: Option<usize>,
    delivery: Option<Delivery>,
    incidents: Vec<Incident>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    bytes: Option<u64>,
    peak_bytes: Option<u64>,
    missing_ticks: usize,
    server_ms: Option<f64>,
    client_ms: Option<f64>,
    server_peak_ms: Option<f64>,
    client_peak_ms: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Incident {
    stage: String,
    tick: usize,
    evidence: Vec<String>,
    window: Vec<Sample>,
    client_gc_ms: Option<f64>,
    frame_ms: Option<f64>,
    host_ms: Option<f64>,
    watchdog_ms: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    tick: usize,
    packets: u64,
    server_ms: Option<f64>,
    enqueue_ms: Option<f64>,
    write_ms: Option<f64>,
    complete_ms: Option<f64>,
    callback_ms: Option<f64>,
    handle_ms: f64,
    queue_ms: Option<f64>,
    pending_markers: Option<usize>,
    ticks_in_frame: usize,
    loop_ms: Option<f64>,
    netty_tasks: Option<usize>,
}

fn valid(values: &[Option<f64>]) -> bool {
    values
        .iter()
        .flatten()
        .all(|n| n.is_finite() && (0.0..=86_400_000.).contains(n))
}

fn parse(bytes: &[u8]) -> Result<Report> {
    let data: Report = serde_json::from_slice(bytes)?;
    ensure!(
        data.format == "mcfx-transport-v1" && (1..=4096).contains(&data.runs.len()),
        "需要含 1至4096 轮记录的 transport.json"
    );
    for r in &data.runs {
        ensure!(
            r.ticks > 0
                && r.ticks <= 1_000_000
                && r.stalls <= r.ticks
                && [&r.source, &r.id, &r.view]
                    .iter()
                    .all(|s| !s.is_empty() && s.len() <= 256)
                && valid(&[Some(r.max_handle_ms), r.max_callback_ms, r.max_loop_ms]),
            "轮次数据无效"
        );
        if let Some(d) = &r.delivery {
            ensure!(
                valid(&[d.server_ms, d.client_ms, d.server_peak_ms, d.client_peak_ms])
                    && d.missing_ticks <= r.ticks
                    && (d.missing_ticks > 0 && d.bytes.is_none() && d.peak_bytes.is_none()
                        || d.missing_ticks == 0
                            && d.bytes.zip(d.peak_bytes).is_some_and(|(n, p)| p <= n)),
                "原版投递字段无效"
            );
        }
        for i in &r.incidents {
            ensure!(
                i.tick < r.ticks
                    && valid(&[i.frame_ms, i.client_gc_ms, i.host_ms, i.watchdog_ms])
                    && i.stage.len() <= 256
                    && i.evidence.len() <= 128
                    && i.evidence.iter().all(|s| s.len() <= 4096)
                    && i.window.len() <= 1024
                    && i.window.iter().any(|s| s.tick == i.tick)
                    && i.window
                        .windows(2)
                        .all(|w| w[0].tick.checked_add(1) == Some(w[1].tick))
                    && i.window.iter().all(|s| s.tick < r.ticks
                        && valid(&[
                            s.server_ms,
                            s.enqueue_ms,
                            s.write_ms,
                            s.complete_ms,
                            s.callback_ms,
                            Some(s.handle_ms),
                            s.queue_ms,
                            s.loop_ms
                        ])),
                "异常窗口缺刻或时间数据无效"
            );
        }
    }
    Ok(data)
}

fn read(path: String) -> Result<Report> {
    let path = if path.trim().is_empty() {
        memory::builtin("transport731")?.with_file_name("transport.json")
    } else {
        PathBuf::from(path.trim().trim_matches('"'))
    };
    const LIMIT: u64 = 16 * 1024 * 1024;
    let file = File::open(path)?;
    ensure!(file.metadata()?.is_file(), "请选择 transport.json");
    let mut raw = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut raw)?;
    ensure!(raw.len() <= LIMIT as usize, "记录超过 16 MiB");
    parse(&raw)
}

fn ms(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{v:.2}"))
}
fn count(value: Option<usize>) -> String {
    value.map_or_else(|| "—".into(), |v| v.to_string())
}

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    pending: Option<mpsc::Receiver<Result<Report>>>,
    data: Option<Report>,
    error: Option<String>,
    selected: usize,
    incident: usize,
    sample: Option<usize>,
    alerts: bool,
}

impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.small("读取 transport.json，留空查看随附实测。");
        if ui
            .add(egui::TextEdit::singleline(&mut self.path).hint_text("收包诊断报告路径"))
            .changed()
        {
            self.pending = None;
            self.data = None;
            self.error = None;
        }
        if ui
            .add_enabled(self.pending.is_none(), egui::Button::new("读取收包诊断"))
            .clicked()
        {
            let path = self.path.clone();
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            self.error = None;
            self.data = None;
            std::thread::spawn(move || {
                let _ = tx.send(read(path));
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(data)) => {
                    self.selected = data
                        .runs
                        .iter()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| a.max_handle_ms.total_cmp(&b.max_handle_ms))
                        .unwrap()
                        .0;
                    self.incident = 0;
                    self.sample = None;
                    self.alerts = false;
                    self.data = Some(data);
                    self.pending = None;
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
                    self.error = Some("读取中断".into());
                    self.pending = None;
                }
            }
        }
        if let Some(e) = &self.error {
            ui.colored_label(AMBER, e);
        }
        let Some(data) = self.data.as_ref() else {
            return;
        };
        let warnings = data
            .runs
            .iter()
            .filter(|r| r.stalls > 0 || r.long_frames > 0)
            .count();
        ui.checkbox(
            &mut self.alerts,
            format!("只看告警轮次  {warnings} / {}", data.runs.len()),
        );
        let visible = |r: &Run| !self.alerts || r.stalls > 0 || r.long_frames > 0;
        if !visible(&data.runs[self.selected]) {
            let Some(n) = data.runs.iter().position(visible) else {
                ui.small("没有越线记录");
                return;
            };
            self.selected = n;
            self.incident = 0;
            self.sample = None;
        }
        egui::ScrollArea::vertical()
            .id_salt("transport-runs")
            .max_height(128.)
            .show(ui, |ui| {
                for (n, r) in data.runs.iter().enumerate().filter(|(_, r)| visible(r)) {
                    let label = format!(
                        "{} · {} · {} #{}\n收包 {:.1} ms    停顿 {}   长帧 {}",
                        r.source, r.id, r.view, r.trial, r.max_handle_ms, r.stalls, r.long_frames
                    );
                    if ui.selectable_value(&mut self.selected, n, label).changed() {
                        self.incident = 0;
                        self.sample = None;
                    }
                }
            });
        let r = &data.runs[self.selected];
        ui.label(format!(
            "{} · {} · {}  #{}",
            r.source, r.id, r.view, r.trial
        ));
        let power = match r.power.as_str() {
            "ac" => "外接电源",
            "battery" => "电池",
            "mixed" => "供电切换",
            _ => "未记录供电",
        };
        ui.small(format!("{} 刻 · {} 包 · {power}", r.ticks, r.packets));
        if let Some(d) = &r.delivery {
            if let Some((n, peak)) = d.bytes.zip(d.peak_bytes) {
                ui.small(format!("粒子协议 {n} B  ·  单刻峰值 {peak} B"));
            } else {
                ui.colored_label(AMBER, format!("缺少 {} 刻字节计数", d.missing_ticks));
            }
            ui.small(format!(
                "发射 / 处理合计  {} / {} ms",
                ms(d.server_ms),
                ms(d.client_ms)
            ));
            ui.small(format!(
                "各自单刻峰值  {} / {} ms",
                ms(d.server_peak_ms),
                ms(d.client_peak_ms)
            ));
        }
        ui.small(format!(
            "最大间隔 ms   网络回调 {}   游戏线程 {:.2}",
            ms(r.max_callback_ms),
            r.max_handle_ms
        ));
        ui.small(format!(
            "事件循环 {} ms  ·  标记积压峰值 {}",
            ms(r.max_loop_ms),
            count(r.max_pending_markers)
        ));
        if !r.probe {
            ui.colored_label(DIM, "缺少客户端事件循环探针，无法区分传输与线程等待。");
        }
        if r.incidents.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (n, i) in r.incidents.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.incident, n, format!("{} t", i.tick))
                    .changed()
                {
                    self.sample = None;
                }
            }
        });
        let incident = &r.incidents[self.incident];
        ui.colored_label(AMBER, format!("{} t · {}", incident.tick, incident.stage));
        ui.small(format!(
            "重合最长帧 {} ms · 客户端 GC {} ms",
            ms(incident.frame_ms),
            ms(incident.client_gc_ms)
        ));
        ui.small(format!(
            "心跳延后 ms · Windows {} · JVM {}",
            ms(incident.host_ms),
            ms(incident.watchdog_ms)
        ));
        for e in &incident.evidence {
            ui.small(e);
        }
        self.sample = Some(chart(ui, incident, self.sample));
    }
}

fn chart(ui: &mut Ui, i: &Incident, selected: Option<usize>) -> usize {
    let w = &i.window;
    let mut index = selected
        .filter(|&n| n < w.len())
        .unwrap_or_else(|| w.iter().position(|s| s.tick == i.tick).unwrap());
    ui.small("点击定位 · 蓝色为网络回调，金色为游戏线程");
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(1.), 72.),
        egui::Sense::click_and_drag(),
    );
    let width = rect.width() / w.len() as f32;
    if let Some(p) = response.interact_pointer_pos() {
        index = (((p.x - rect.left()) / width) as usize).min(w.len() - 1);
    }
    let painter = ui.painter_at(rect);
    let max = w
        .iter()
        .map(|s| s.handle_ms.max(s.callback_ms.unwrap_or_default()))
        .fold(100., f64::max);
    let y = |ms: f64| rect.bottom() - rect.height() * (ms.ln_1p() / max.ln_1p()) as f32;
    for (n, s) in w.iter().enumerate() {
        let x = rect.left() + width * n as f32;
        if n == index {
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(x, rect.top()),
                    egui::vec2(width, rect.height()),
                ),
                1.,
                MINT.gamma_multiply(0.16),
            );
        }
        for (offset, v, color) in [
            (0.28, s.callback_ms, egui::Color32::LIGHT_BLUE),
            (0.72, Some(s.handle_ms), AMBER),
        ] {
            if let Some(ms) = v {
                painter.line_segment(
                    [
                        egui::pos2(x + width * offset, rect.bottom()),
                        egui::pos2(x + width * offset, y(ms)),
                    ],
                    egui::Stroke::new((width * 0.29).clamp(1., 8.), color),
                );
            }
        }
    }
    painter.hline(rect.x_range(), y(100.), egui::Stroke::new(1_f32, DIM));
    let s = &w[index];
    ui.small(format!(
        "对数刻度 · 横线 100 ms · {} t · {} 包",
        s.tick, s.packets
    ));
    ui.small(format!(
        "推进 {} 至 入队 {} 至 写包 {}",
        ms(s.server_ms),
        ms(s.enqueue_ms),
        ms(s.write_ms)
    ));
    ui.small(format!(
        "完成 {} 至 回调 {} 至 处理 {}",
        ms(s.complete_ms),
        ms(s.callback_ms),
        ms(Some(s.handle_ms))
    ));
    ui.small(format!(
        "本刻排队 {} ms · 同帧 {} 刻",
        ms(s.queue_ms),
        s.ticks_in_frame
    ));
    ui.small(format!(
        "标记积压 {} · 循环 {} ms · 待办 {}",
        count(s.pending_markers),
        ms(s.loop_ms),
        count(s.netty_tasks)
    ));
    ui.colored_label(
        DIM,
        "六个阶段各自比较相邻两刻，单位 ms。横线上的阶段不一定是根因。",
    );
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn transport_windows_require_the_event_and_adjacent_ticks() {
        let mut d = json!({"format":"mcfx-transport-v1","runs":[{
            "source":"practice","id":"thin73","view":"side","trial":1,"probe":false,
            "packets":948,"ticks":320,"stalls":1,"longFrames":0,"power":"unknown","maxHandleMs":6419.804,
            "incidents":[{"stage":"证据不足","frameMs":10.112,"tick":133,"evidence":[],"window":[
                {"tick":132,"packets":0,"ticksInFrame":1,"handleMs":50.0},
                {"tick":133,"packets":5,"ticksInFrame":128,"handleMs":6419.804,"callbackMs":6416.8}
            ]}]
        }]});
        let check = |d: &serde_json::Value| parse(&serde_json::to_vec(d).unwrap());
        let report = check(&d).unwrap();
        let event = &report.runs[0].incidents[0];
        assert!(event.window[1].loop_ms.is_none());
        assert_eq!(event.window[1].ticks_in_frame, 128);
        d["runs"][0]["incidents"][0]["window"][0]["tick"] = json!(130);
        assert!(check(&d).is_err());
        d["runs"][0]["incidents"][0]["window"][0]["tick"] = json!(132);
        d["runs"][0]["incidents"][0]["tick"] = json!(131);
        assert!(check(&d).is_err());
    }

    #[test]
    fn transport_real_archive_keeps_six_second_gap_and_matched_runs() -> Result<()> {
        let Some(file) = std::env::var_os("MCFX_TRANSPORT_REPORT") else {
            return Ok(());
        };
        let data = read(file.to_string_lossy().into_owned())?;
        assert!(data.runs.iter().any(|r| r.id == "thin73"
            && r.view == "side"
            && r.incidents.iter().any(|i| {
                i.tick == 133
                    && i.window
                        .iter()
                        .any(|s| s.ticks_in_frame == 128 && s.handle_ms > 6400.)
            })));
        for source in ["wsl", "windows"] {
            let runs: Vec<_> = data.runs.iter().filter(|r| r.source == source).collect();
            assert!(
                runs.len() >= 2
                    && runs
                        .iter()
                        .all(|r| r.probe && r.packets == 948 && r.ticks == 320)
            );
        }
        Ok(())
    }
}
