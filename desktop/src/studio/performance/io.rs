//! Keep the portable, bounded report separate from raw recordings and effect files.
use super::{AMBER, DIM, Ui, egui, memory};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{fs::File, io::Read, path::PathBuf, sync::mpsc};

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    groups: Vec<Group>,
    selected: usize,
    frames: bool,
    error: Option<String>,
    pending: Option<mpsc::Receiver<Result<Vec<Group>>>>,
}

#[derive(Deserialize)]
struct Report {
    schema: String,
    version: String,
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    label: String,
    batch: String,
    runs: u32,
    commands: u64,
    slow_ticks: usize,
    gaps: usize,
    long_frames: usize,
    swap_frames: usize,
    max_tick_ms: f64,
    max_gap_ms: f64,
    max_frame_ms: f64,
    max_swap_ms: f64,
    has_process_io: bool,
    has_window: bool,
    windows: Vec<Window>,
    trend: Vec<Round>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Round {
    run: u32,
    max_frame_ms: f64,
    max_swap_ms: f64,
    storage: Option<Sample>,
    window: Option<Sample>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    #[serde(rename = "readMiB")]
    read: Option<f64>,
    #[serde(rename = "writeMiB")]
    write: Option<f64>,
    io_full_ms: Option<f64>,
    inside: Option<u32>,
    before: Option<String>,
    after: Option<String>,
}
impl Sample {
    fn state(k: Option<&str>) -> &'static str {
        match k {
            Some("foreground") => "前台",
            Some("background") => "后台",
            Some("minimized") => "最小化",
            Some("hidden") => "隐藏",
            _ => "未知",
        }
    }
    fn window(&self, ui: &mut Ui) {
        ui.small(format!(
            "窗口两端 {} → {} · 区间内 {} 个样本",
            Self::state(self.before.as_deref()),
            Self::state(self.after.as_deref()),
            self.inside.unwrap_or_default()
        ));
        ui.small(format!(
            "客户端读 {} · 写 {} MiB",
            num(self.read),
            num(self.write)
        ));
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    kind: String,
    run: u32,
    tick: i64,
    stage: Option<String>,
    #[serde(default)]
    slow: bool,
    tick_ms: Option<f64>,
    gap_ms: Option<f64>,
    main_page_ms: Option<f64>,
    io_full_ms: Option<f64>,
    #[serde(rename = "readMiB")]
    read: Option<f64>,
    #[serde(rename = "writeMiB")]
    write: Option<f64>,
    frame_ms: Option<f64>,
    swap_ms: Option<f64>,
    client_gc_ms: Option<f64>,
    window: Option<Sample>,
}

fn positive(n: Option<f64>) -> bool {
    n.is_none_or(|v| v >= 0. && v.is_finite())
}
impl Group {
    fn valid(&self) -> bool {
        let ticks = self.windows.iter().filter(|x| x.kind == "tick");
        let frames = self.windows.iter().filter(|x| x.kind == "frame");
        self.runs > 0
            && !self.label.is_empty()
            && self.trend.len() == self.runs as usize
            && self.trend.iter().enumerate().all(|(i, r)| {
                r.run as usize == i + 1 && r.max_frame_ms >= 0. && r.max_swap_ms >= 0.
            })
            && !self.batch.is_empty()
            && [
                self.max_tick_ms,
                self.max_gap_ms,
                self.max_frame_ms,
                self.max_swap_ms,
            ]
            .iter()
            .all(|v| *v >= 0. && v.is_finite())
            && self.long_frames == frames.count()
            && self.swap_frames <= self.long_frames
            && self.slow_ticks == ticks.clone().filter(|w| w.slow).count()
            && self.gaps == ticks.filter(|w| w.gap_ms.is_some_and(|v| v > 100.)).count()
            && self.windows.iter().all(|w| {
                w.run > 0
                    && w.run <= self.runs
                    && [
                        w.tick_ms,
                        w.gap_ms,
                        w.main_page_ms,
                        w.io_full_ms,
                        w.read,
                        w.write,
                        w.frame_ms,
                        w.swap_ms,
                        w.client_gc_ms,
                    ]
                    .into_iter()
                    .all(positive)
                    && match w.kind.as_str() {
                        "frame" => w.frame_ms.is_some_and(|v| v > 50.),
                        "tick" => {
                            w.tick_ms.is_some_and(|v| w.slow == (v > 50.))
                                && (w.slow || w.gap_ms.is_some_and(|v| v > 100.))
                        }
                        _ => false,
                    }
            })
    }
}

fn parse(bytes: &[u8]) -> Result<Vec<Group>> {
    let r: Report = serde_json::from_slice(bytes)?;
    ensure!(
        r.schema == "io-presentation-1"
            && r.version == "1.21.8"
            && (1..=128).contains(&r.groups.len()),
        "需要 1.21.8 的 I/O 与呈现报告"
    );
    for g in &r.groups {
        ensure!(g.valid(), "{} 的统计与事件明细不一致", g.batch);
    }
    Ok(r.groups)
}
fn read(path: String) -> Result<Vec<Group>> {
    let file = if path.trim().is_empty() {
        memory::builtin("io691")?
    } else {
        PathBuf::from(path.trim().trim_matches('"'))
    };
    const LIMIT: u64 = 16 * 1024 * 1024;
    let f = File::open(file)?;
    ensure!(f.metadata()?.is_file(), "请选择 summary.json");
    let mut bytes = Vec::new();
    f.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "报告超过 16 MiB");
    parse(&bytes)
}
fn num(x: Option<f64>) -> String {
    x.map_or("—".to_owned(), |v| format!("{v:.3}"))
}
impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.label("留空读取随附实测，也可指定 io-report 的 summary.json。");
        if ui
            .add(egui::TextEdit::singleline(&mut self.path).hint_text("I/O 与呈现报告路径"))
            .changed()
        {
            self.groups.clear();
            self.error = None;
            self.pending = None;
        }
        if ui
            .add_enabled(self.pending.is_none(), egui::Button::new("读取双端记录"))
            .clicked()
        {
            let path = self.path.clone();
            let (tx, rx) = mpsc::channel();
            self.error = None;
            self.pending = Some(rx);
            self.groups.clear();
            std::thread::spawn(move || {
                let _ = tx.send(read(path));
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(data)) => {
                    self.groups = data;
                    self.selected = 0;
                    self.pending = None;
                }
                Ok(Err(e)) => {
                    self.error = Some(format!("读取失败 · {e}"));
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("读取已中断".into());
                    self.pending = None;
                }
            }
        }
        if let Some(e) = &self.error {
            ui.colored_label(AMBER, e);
        }
        if self.groups.is_empty() {
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("io_groups")
            .max_height(120.)
            .show(ui, |ui| {
                for (i, g) in self.groups.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.selected,
                        i,
                        format!(
                            "{}\n慢刻 {} · 间隔 {} · 长帧 {}",
                            g.label, g.slow_ticks, g.gaps, g.long_frames
                        ),
                    )
                    .on_hover_text(&g.batch);
                }
            });
        let g = &self.groups[self.selected];
        ui.label(format!(
            "{} 轮 · {} 条命令\n最长刻 {:.2} ms · 间隔 {:.2} ms\n最长帧 {:.2} ms · 交换 {:.2} ms",
            g.runs, g.commands, g.max_tick_ms, g.max_gap_ms, g.max_frame_ms, g.max_swap_ms
        ));
        ui.label(format!(
            "交换占时过半的长帧 · {}/{}",
            g.swap_frames, g.long_frames
        ));
        if !g.has_process_io || !g.has_window {
            ui.colored_label(DIM, "部分探针未启用。缺失数据用 — 表示。");
        }
        ui.collapsing("逐轮采样 · 含正常轮次", |ui| {
            egui::ScrollArea::vertical()
                .id_salt("io_series")
                .max_height(180.)
                .show(ui, |ui| {
                    for r in &g.trend {
                        ui.label(format!(
                            "#{} 最长帧 {:.2} · 交换峰值 {:.2} ms",
                            r.run, r.max_frame_ms, r.max_swap_ms
                        ));
                        if let Some(io) = &r.storage {
                            ui.small(format!(
                                "服务端读 {} · 写 {} MiB\n主机 I/O 全阻塞 {} ms",
                                num(io.read),
                                num(io.write),
                                num(io.io_full_ms)
                            ));
                        }
                        if let Some(sample) = &r.window {
                            sample.window(ui);
                        }
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.frames, false, "慢刻与收包");
            ui.selectable_value(&mut self.frames, true, "客户端长帧");
        });
        ui.small("时间单位 ms。主机压力覆盖采样窗，各区间可能重叠。");
        egui::ScrollArea::vertical()
            .max_height(235.)
            .id_salt("io_windows")
            .show(ui, |ui| {
                let mut empty = true;
                for w in g
                    .windows
                    .iter()
                    .filter(|w| (w.kind == "frame") == self.frames)
                {
                    empty = false;
                    ui.colored_label(
                        AMBER,
                        format!(
                            "#{} T{} · {}",
                            w.run,
                            w.tick,
                            w.stage.as_deref().unwrap_or("整刻超时")
                        ),
                    );
                    if let Some(sample) = &w.window {
                        sample.window(ui);
                    }
                    if self.frames {
                        ui.label(format!(
                            "帧 {} · 交换 {}\n客户端 GC {}",
                            num(w.frame_ms),
                            num(w.swap_ms),
                            num(w.client_gc_ms)
                        ));
                    } else {
                        ui.label(format!(
                            "整刻 {} · 收包 {}\n主线程堆页 {} · I/O 全阻塞 {}\n读 {} · 写 {} MiB",
                            num(w.tick_ms),
                            num(w.gap_ms),
                            num(w.main_page_ms),
                            num(w.io_full_ms),
                            num(w.read),
                            num(w.write)
                        ));
                    }
                }
                if empty {
                    ui.label("这一类没有超限记录");
                }
            });
    }
}
#[test]
fn io_report_checks_each_alert_and_unavailable_data() -> Result<()> {
    let mut value = serde_json::json!({"schema":"io-presentation-1","version":"1.21.8","groups":[{
        "trend":[{"run":1,"maxFrameMs":86,"maxSwapMs":73}],"label":"预触页","batch":"a","runs":1,"commands":50,"slowTicks":0,"gaps":0,"longFrames":1,"swapFrames":1,
        "maxTickMs":2,"maxGapMs":54,"maxFrameMs":86,"maxSwapMs":73,"hasProcessIo":false,"hasWindow":false,
        "windows":[{"kind":"frame","run":1,"tick":1,"frameMs":86,"swapMs":73}]
    }]});
    assert_eq!(parse(&serde_json::to_vec(&value)?)?.len(), 1);
    value["groups"][0]["windows"][0]["frameMs"] = 50.into();
    assert!(parse(&serde_json::to_vec(&value)?).is_err());
    if let Ok(p) = std::env::var("MCFX_IO_STUDY") {
        assert!(!read(p)?.is_empty());
    }
    Ok(())
}
