//! Only the bounded, portable summary is opened here. A JVM profile can
//! contain absolute paths and is never shipped with a particle effect.
use super::{AMBER, DIM, Ui, egui, memory};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{fs::File, io::Read, path::PathBuf, sync::mpsc};

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    groups: Vec<Group>,
    selected: usize,
    error: Option<String>,
    pending: Option<mpsc::Receiver<Result<Vec<Group>>>>,
}
#[derive(Deserialize)]
struct Report {
    schema: String,
    groups: Vec<Group>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    label: String,
    id: String,
    runs: u32,
    server_runs: u32,
    samples: u64,
    #[serde(rename = "weightMiB")]
    weight: f64,
    #[serde(rename = "rateMiBs")]
    rate: f64,
    commands: u64,
    measured_ticks: u64,
    #[serde(rename = "mainKiBTick")]
    main_per_tick: Option<f64>,
    #[serde(rename = "mainP95KiB")]
    main_p95: Option<f64>,
    #[serde(rename = "maxZStallMs")]
    max_stall: f64,
    gaps: usize,
    gc_matched: usize,
    max_gap_ms: f64,
    max_pause_ms: f64,
    sites: Vec<Site>,
    modes: Vec<Mode>,
    incidents: Vec<Incident>,
    pages: Option<Pages>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pages {
    zgc: bool,
    count: usize,
    main_events: usize,
    peak_main_ms: Option<f64>,
    all: TickStats,
    inside: Option<TickStats>,
    outside: Option<TickStats>,
    windows: Vec<TickWindow>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TickStats {
    ticks: u64,
    slow: u64,
    max_ms: Option<f64>,
}
impl TickStats {
    fn valid(&self) -> bool {
        self.slow <= self.ticks
            && match self.max_ms {
                Some(v) => self.ticks > 0 && v >= 0. && (v > 50.) == (self.slow > 0),
                None => self.ticks == 0,
            }
    }
    fn label(&self) -> String {
        match self.max_ms {
            Some(max) => format!("慢刻 {}/{} · 峰值 {max:.2} ms", self.slow, self.ticks),
            None => "无起刻样本".into(),
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TickWindow {
    run: u32,
    tick: u32,
    tick_ms: f64,
    main_page_ms: Option<f64>,
    gap_ms: Option<f64>,
    gc_ms: f64,
    safepoint_ms: Option<f64>,
}
impl Pages {
    fn valid(&self, group: &Group) -> bool {
        self.all.valid()
            && self.all.ticks > 0
            && self.main_events <= self.count
            && self.peak_main_ms.is_some() == (self.main_events > 0)
            && self.peak_main_ms.is_none_or(|v| v >= 0.)
            && match (&self.inside, &self.outside) {
                (Some(i), Some(o)) => {
                    i.valid()
                        && o.valid()
                        && i.ticks.checked_add(o.ticks) == Some(self.all.ticks)
                        && i.slow.checked_add(o.slow) == Some(self.all.slow)
                }
                (None, None) => true,
                _ => false,
            }
            && self.windows.iter().filter(|w| w.tick_ms > 50.).count() as u64 == self.all.slow
            && self.windows.iter().filter(|w| w.gap_ms.is_some()).count() == group.gaps
            && self.windows.iter().all(|w| {
                w.run > 0
                    && w.run <= group.runs
                    && w.tick_ms >= 0.
                    && w.gc_ms >= 0.
                    && w.gc_ms <= w.tick_ms + 0.000001
                    && w.main_page_ms
                        .is_none_or(|v| v >= 0. && v <= w.tick_ms + 0.000001)
                    && w.safepoint_ms
                        .is_none_or(|v| v >= 0. && v <= w.tick_ms + 0.000001)
                    && w.gap_ms.is_none_or(|v| v >= 100.)
            })
    }
    fn show(&self, ui: &mut Ui) {
        ui.label(format!("整刻超过 50 ms\n{}", self.all.label()));
        if self.zgc {
            let peak = self
                .peak_main_ms
                .map(|v| format!(" · 最长 {v:.3} ms"))
                .unwrap_or_default();
            ui.label(format!(
                "ZGC 页记录 {} 条\n主线程 {} 条{peak}",
                self.count, self.main_events
            ));
            if let (Some(i), Some(o)) = (&self.inside, &self.outside) {
                ui.label(format!(
                    "搬迁内起刻 · {}\n搬迁外起刻 · {}",
                    i.label(),
                    o.label()
                ));
            } else {
                ui.colored_label(DIM, "未观测到并发搬迁");
            }
        }
        if self.windows.is_empty() {
            return;
        }
        ui.collapsing("慢刻与告警 · 查看整刻重合", |ui| {
            for w in self.windows.iter().take(12) {
                ui.label(format!("#{} T{} · 整刻 {:.3} ms", w.run, w.tick, w.tick_ms));
                if let Some(v) = w.main_page_ms {
                    ui.colored_label(AMBER, format!("主线程页重合 {v:.3} ms"));
                }
                let safe = w
                    .safepoint_ms
                    .map(|v| format!("{v:.3}"))
                    .unwrap_or_else(|| "—".into());
                ui.label(format!("GC {:.3} · 安全点 {safe} ms", w.gc_ms));
            }
            ui.colored_label(
                DIM,
                "前 12 个窗口。只列单次最大重合，不能叠加为总暂停时间。",
            );
        });
    }
}
#[derive(Deserialize)]
struct Mode {
    mode: String,
    runs: u32,
    #[serde(rename = "rateMiBs")]
    rate: f64,
    samples: u64,
    #[serde(rename = "mainKiBTick")]
    main_per_tick: Option<f64>,
    gaps: usize,
}
#[derive(Deserialize)]
struct Site {
    category: String,
    site: String,
    #[serde(rename = "type")]
    kind: String,
    samples: u64,
    mib: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Incident {
    run: u32,
    tick: u32,
    stage: String,
    ms: f64,
    gc_overlap_ms: f64,
    samples: u64,
}
fn parse(bytes: &[u8]) -> Result<Vec<Group>> {
    let report: Report = serde_json::from_slice(bytes)?;
    ensure!(
        report.schema == "server-allocation-1" && (1..=128).contains(&report.groups.len()),
        "需要 Observer 服务端分配报告"
    );
    for g in &report.groups {
        ensure!(
            g.runs > 0
                && g.server_runs <= g.runs
                && g.gaps == g.incidents.len()
                && g.gc_matched <= g.gaps
                && [g.weight, g.rate, g.max_stall, g.max_gap_ms, g.max_pause_ms]
                    .iter()
                    .all(|x| *x >= 0.)
                && [g.main_per_tick, g.main_p95]
                    .iter()
                    .flatten()
                    .all(|x| *x >= 0.)
                && g.sites.iter().all(|x| x.mib >= 0.)
                && g.pages.as_ref().is_none_or(|p| p.valid(g))
                && g.modes.iter().all(|x| x.rate >= 0. && x.runs <= g.runs)
                && g.incidents
                    .iter()
                    .all(|x| x.run > 0 && x.run <= g.runs && x.ms >= 100. && x.gc_overlap_ms >= 0.),
            "服务端分配报告的轮数、时长或告警不一致"
        );
    }
    Ok(report.groups)
}
fn read(path: String) -> Result<Vec<Group>> {
    let file = if path.trim().is_empty() {
        memory::builtin("pages681")?
    } else {
        PathBuf::from(path.trim().trim_matches('"'))
    };
    let f = File::open(file)?;
    const LIMIT: u64 = 16 * 1024 * 1024;
    ensure!(f.metadata()?.is_file(), "请选择服务端分配 summary.json");
    let mut bytes = Vec::new();
    f.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "汇总文件超过 16 MiB");
    parse(&bytes)
}
impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.label("历史实测 · 留空查看随附的服务端分配对照");
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.path)
                    .hint_text("服务端分配 summary.json 路径"),
            )
            .changed()
        {
            self.pending = None;
            self.groups.clear();
            self.error = None;
        }
        if ui
            .add_enabled(self.pending.is_none(), egui::Button::new("读取分配对照"))
            .clicked()
        {
            self.groups.clear();
            self.error = None;
            self.selected = 0;
            let path = self.path.clone();
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(read(path));
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(groups)) => {
                    self.selected = groups.len() - 1;
                    self.groups = groups;
                    self.pending = None;
                }
                Ok(Err(err)) => {
                    self.error = Some(err.to_string());
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(50));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("读取已中断".into());
                    self.pending = None;
                }
            }
        }
        if let Some(err) = &self.error {
            ui.colored_label(AMBER, err);
        }
        if self.groups.is_empty() {
            return;
        }
        ui.colored_label(
            DIM,
            "点选进程查看明细。分配是加权抽样，未采到样本不能推断为零。",
        );
        egui::ScrollArea::vertical()
            .id_salt("allocation_groups")
            .max_height(138.)
            .show(ui, |ui| {
                for (i, g) in self.groups.iter().enumerate().rev() {
                    let rate = if g.samples == 0 {
                        "无样本".into()
                    } else {
                        format!("{:.1} MiB/s", g.rate)
                    };
                    if ui
                        .selectable_label(
                            i == self.selected,
                            format!("{} · {}\n{}　收包告警 {}", g.id, g.label, rate, g.gaps),
                        )
                        .clicked()
                    {
                        self.selected = i;
                    }
                }
            });
        let g = &self.groups[self.selected];
        ui.separator();
        ui.label(format!(
            "{} 轮 · 服务端采样 {} 轮 · {} 条命令",
            g.runs, g.server_runs, g.commands
        ));
        if let (Some(avg), Some(p95)) = (g.main_per_tick, g.main_p95) {
            ui.label(format!(
                "主线程平均 {:.2} KiB/刻 · P95 {:.2} KiB\n共 {} 刻，含世界更新与诊断",
                avg, p95, g.measured_ticks
            ));
        } else {
            ui.label("未测主线程逐刻分配");
        }
        if g.max_stall > 0. {
            ui.colored_label(AMBER, format!("分配等待最长 {:.2} ms", g.max_stall));
        }
        ui.label(format!(
            "全线程 {} 个样本 · 估计 {:.1} MiB",
            g.samples, g.weight
        ));
        ui.label(format!(
            "最大 GC 暂停 {:.2} ms\n最大收包间隔 {:.2} ms",
            g.max_pause_ms, g.max_gap_ms
        ));
        if let Some(p) = &g.pages {
            ui.push_id(("page_windows", self.selected), |ui| p.show(ui));
        } else {
            ui.colored_label(DIM, "旧报告未包含整刻与页分配证据");
        }
        if g.gaps > 0 {
            ui.colored_label(
                AMBER,
                format!("{} 次间隔超限，{} 次与 GC 明显重合", g.gaps, g.gc_matched),
            );
            for e in g.incidents.iter().take(12) {
                ui.label(format!(
                    "#{} T{} · {}\n{:.2} ms · GC 重合 {:.2} ms · {} 样本",
                    e.run, e.tick, e.stage, e.ms, e.gc_overlap_ms, e.samples
                ));
            }
        }
        ui.push_id(self.selected, |ui| {
            ui.collapsing("按播放方式比较", |ui| {
                for m in &g.modes {
                    let title = match m.mode.as_str() {
                        "blank" => "空场",
                        "play" => "正常播放",
                        "record" => "录制",
                        "local" => "本地重放",
                        "receive" => "只收包",
                        s => s,
                    };
                    if m.mode == "local" {
                        ui.label(format!("本地重放 {} 轮 · 不计服务端分配", m.runs));
                        continue;
                    }
                    let main = m
                        .main_per_tick
                        .map(|v| format!("{v:.1} KiB/刻"))
                        .unwrap_or_else(|| "未测".into());
                    ui.label(format!(
                        "{} {} 轮 · {:.2} MiB/s\n主线程 {} · {} 样本 · {} 告警",
                        title, m.runs, m.rate, main, m.samples, m.gaps
                    ));
                }
            });
            ui.collapsing("分配热点", |ui| {
                for s in g.sites.iter().take(10) {
                    ui.label(format!(
                        "{} · {:.2} MiB · {} 样本",
                        s.category, s.mib, s.samples
                    ));
                    ui.add(egui::Label::new(format!("{}\n{}", s.kind, s.site)).wrap());
                    ui.separator();
                }
            });
        });
        ui.colored_label(DIM,"仅列前 12 条告警和前 10 项热点。分配位置与暂停重合不等于因果，完整记录见同目录 index.html。");
    }
}
#[test]
fn allocation_summary_keeps_incidents_and_rejects_bad_counts() -> Result<()> {
    let mut doc = serde_json::json!({"schema":"server-allocation-1","groups":[{"id":"flow67","label":"测试","runs":1,"serverRuns":1,"samples":1,
        "measuredTicks":5,"mainKiBTick":12.0,"mainP95KiB":15,"maxZStallMs":0,"commands":22,"weightMiB":1,"rateMiBs":2,"gaps":1,"gcMatched":0,"maxGapMs":101,"maxPauseMs":3,
        "modes":[],"sites":[],"incidents":[{"run":1,"tick":50,"stage":"服务端","ms":101,"gcOverlapMs":0,"samples":0}]}]});
    assert_eq!(parse(&serde_json::to_vec(&doc)?)?[0].incidents[0].tick, 50);
    let pages = serde_json::json!({"zgc":true,"count":2,"mainEvents":1,"peakMainMs":60.979,
        "all":{"ticks":5,"slow":1,"maxMs":125.357},
        "inside":{"ticks":1,"slow":1,"maxMs":125.357},
        "outside":{"ticks":4,"slow":0,"maxMs":3.2},
        "windows":[{"run":1,"tick":50,"tickMs":125.357,"gapMs":101,"mainPageMs":60.979,"gcMs":0,"safepointMs":0}]});
    doc["groups"][0]["pages"] = pages.clone();
    assert_eq!(
        parse(&serde_json::to_vec(&doc)?)?[0]
            .pages
            .as_ref()
            .unwrap()
            .main_events,
        1
    );
    doc["groups"][0]["pages"]["outside"]["ticks"] = 3.into();
    assert!(parse(&serde_json::to_vec(&doc)?).is_err());
    doc["groups"][0]["pages"] = pages;
    doc["groups"][0]["pages"]["windows"][0]["mainPageMs"] = 150.into();
    assert!(parse(&serde_json::to_vec(&doc)?).is_err());
    doc["groups"][0]["pages"] = serde_json::Value::Null;
    doc["groups"][0]["gaps"] = 0.into();
    assert!(parse(&serde_json::to_vec(&doc)?).is_err());
    if let Ok(p) = std::env::var("MCFX_ALLOCATION_STUDY") {
        assert!(!read(p)?.is_empty());
    }
    Ok(())
}
