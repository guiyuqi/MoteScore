//! Read only the small, portable Observer report. Never load the world, JFR
//! or profiler ZIP in the editor, and never attribute a past run to the canvas.
use super::{AMBER, DIM, Ui, egui};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{fs::File, io::Read, path::PathBuf};

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    rows: Vec<Group>,
    error: Option<String>,
    pending: Option<std::sync::mpsc::Receiver<Result<Vec<Group>>>>,
}
#[derive(Deserialize)]
struct Report {
    schema: u32,
    groups: Vec<Group>,
}
#[derive(Deserialize)]
struct Group {
    label: String,
    summary: Summary,
    packs: Vec<Pack>,
}
#[derive(Deserialize)]
struct Pack {
    id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    runs: usize,
    ticks: u64,
    gaps: usize,
    long_frames: usize,
    server_gc_intersections: usize,
    gc_pauses: usize,
    worst_gc_ms: Option<f64>,
    longest_ms: f64,
    worst_frame_ms: f64,
    host: Host,
    stability: Option<Stability>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stability {
    gaps_per_hour: f64,
    long_frames_per_hour: f64,
    max_catch_up: usize,
    full_gc: usize,
    startup_full_gc: Option<usize>,
    reloads: usize,
    reload_ms: f64,
    #[serde(rename = "rssDeltaMiB")]
    rss_delta: f64,
    #[serde(rename = "metaspaceDeltaMiB")]
    metaspace_delta: Option<f64>,
    class_unloading_ms: Option<f64>,
    cleaning_ms: Option<f64>,
    evacuation_ms: Option<f64>,
    object_copy_ms: Option<f64>,
}
impl Stability {
    fn valid(&self) -> bool {
        [
            self.gaps_per_hour,
            self.long_frames_per_hour,
            self.reload_ms,
        ]
        .iter()
        .all(|v| *v >= 0.)
            && [
                self.class_unloading_ms,
                self.cleaning_ms,
                self.evacuation_ms,
                self.object_copy_ms,
            ]
            .into_iter()
            .flatten()
            .all(|v| v >= 0.)
    }
    fn details(&self, ui: &mut Ui) {
        let time = |v: Option<f64>| v.map_or_else(|| "未记录".into(), |ms| format!("{ms:.2} ms"));
        let delta = self
            .metaspace_delta
            .map_or_else(|| "未记录".into(), |v| format!("{v:+.2} MiB"));
        ui.small(format!(
            "按每小时折算 · 间隔 {:.1} 次 · 长帧 {:.1} 次\n最多追赶 {} 刻 · 完整回收 {} 次",
            self.gaps_per_hour, self.long_frames_per_hour, self.max_catch_up, self.full_gc
        ));
        if let Some(n) = self.startup_full_gc {
            ui.small(format!("开播前完整回收 {n} 次（单独统计）"));
        }
        ui.small(format!(
            "常驻内存变化 {:+.1} MiB · 元空间 {delta}\n重载 {} 次 · 共 {:.1} ms",
            self.rss_delta, self.reloads, self.reload_ms
        ));
        ui.small(format!(
            "类卸载 {} · 清理 {}\n搬迁 {} · 对象复制 {}",
            time(self.class_unloading_ms),
            time(self.cleaning_ms),
            time(self.evacuation_ms),
            time(self.object_copy_ms)
        ));
        ui.colored_label(
            DIM,
            "各项取播放窗口内的最大值，阶段有包含关系。短测折算仅供比较。",
        );
    }
}
#[derive(Deserialize)]
struct Host {
    #[serde(rename = "peakRssMiB")]
    rss: f64,
}

pub(super) fn builtin(folder: &str) -> Result<PathBuf> {
    let name = format!("{folder}/summary.json");
    let packaged = std::env::current_exe()?
        .with_file_name("observation")
        .join(&name);
    if !cfg!(debug_assertions) || packaged.exists() {
        Ok(packaged)
    } else {
        Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../dist/studies")
            .join(name))
    }
}

fn load(path: &str) -> Result<Vec<Group>> {
    let path = if path.trim().is_empty() {
        builtin("memory")?
    } else {
        PathBuf::from(path.trim().trim_matches('"'))
    };
    let file = File::open(path)?;
    ensure!(file.metadata()?.is_file(), "请选择 summary.json 文件");
    let mut buf = vec![];
    let limit = 8 * 1024 * 1024;
    file.take(limit + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() <= limit as usize, "摘要超过 8 MiB");
    let report: Report = serde_json::from_slice(&buf)?;
    ensure!(
        report.schema == 1 && (1..=64).contains(&report.groups.len()),
        "需要 Observer 内存实验的汇总文件"
    );
    for g in &report.groups {
        let s = &g.summary;
        ensure!(
            s.runs > 0
                && s.ticks > 0
                && s.stability.as_ref().is_none_or(Stability::valid)
                && s.server_gc_intersections <= s.gaps
                && (1..=3).contains(&g.packs.len())
                && g.label.len() <= 256
                && g.packs.iter().all(|p| p.id.len() <= 64),
            "内存实验摘要不完整"
        );
    }
    Ok(report.groups)
}
impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.label("对照历史录制。当前作品和服务器配置不会改变。");
        if ui
            .add(
                egui::TextEdit::singleline(&mut self.path)
                    .hint_text("粘贴 summary.json 路径，留空读取内置对照"),
            )
            .changed()
        {
            self.rows.clear();
            self.error = None;
            self.pending = None;
        }
        let (open, long) = ui
            .horizontal_wrapped(|ui| {
                let ready = self.pending.is_none();
                (
                    ui.add_enabled(ready, egui::Button::new("读取内存实验"))
                        .clicked(),
                    ui.add_enabled(ready, egui::Button::new("内置长期对照"))
                        .clicked(),
                )
            })
            .inner;
        if open || long {
            self.rows.clear();
            self.error = None;
            let path = self.path.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            self.pending = Some(rx);
            std::thread::spawn(move || {
                let result = if long {
                    builtin("stability").and_then(|p| load(&p.to_string_lossy()))
                } else {
                    load(&path)
                };
                let _ = tx.send(result);
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(rows)) => {
                    self.rows = rows;
                    self.pending = None;
                }
                Ok(Err(e)) => {
                    self.error = Some(format!("读取失败 · {e}"));
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("读取已中断".into());
                    self.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(80));
                }
            }
        }
        if let Some(e) = &self.error {
            ui.colored_label(AMBER, e);
        }
        if self.rows.is_empty() {
            return;
        }
        ui.colored_label(
            DIM,
            "间隔超过 100 ms 或客户端单帧超过 50 ms 时标黄。时间重合只提供排查线索。",
        );
        for (index, g) in self.rows.iter().enumerate() {
            let s = &g.summary;
            ui.separator();
            ui.strong(&g.label);
            let names = g
                .packs
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            ui.small(format!(
                "{names} · {} 次 · {} 刻 · {:.1} 分钟",
                s.runs,
                s.ticks,
                s.ticks as f64 / 1200.
            ));
            let text = format!(
                "间隔超限 {} 次，其中 {} 次与服务端 GC 重合\n客户端长帧 {} 次",
                s.gaps, s.server_gc_intersections, s.long_frames
            );
            if s.gaps > 0 || s.long_frames > 0 {
                ui.colored_label(AMBER, text);
            } else {
                ui.label(text);
            }
            ui.small(format!(
                "最长间隔 {:.1} ms · 最长帧 {:.1} ms",
                s.longest_ms, s.worst_frame_ms
            ));
            let peak = s
                .worst_gc_ms
                .map_or("未记录".to_owned(), |ms| format!("{ms:.1} ms"));
            ui.small(format!(
                "GC 暂停 {} 次 · 最长 {peak}\n服务端常驻内存峰值 {:.0} MiB",
                s.gc_pauses, s.host.rss
            ));
            if let Some(metrics) = &s.stability {
                ui.push_id(index, |ui| {
                    ui.collapsing("追赶、内存与回收阶段", |ui| metrics.details(ui));
                });
            }
        }
    }
}

#[test]
fn memory_report_accepts_an_unobserved_gc_but_rejects_invalid_counts() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("mcfx-summary-{}.json", std::process::id()));
    let row = serde_json::json!({"label":"短测","packs":[{"id":"test"}],"summary":{
        "runs":1,"ticks":320,"gaps":0,"longFrames":1,"serverGcIntersections":0,
        "gcPauses":0,"worstGcMs":null,"longestMs":65.,"worstFrameMs":61.,"host":{"peakRssMiB":480.}}});
    let mut report = serde_json::json!({"schema":1,"groups":[row]});
    std::fs::write(&dir, serde_json::to_vec(&report)?)?;
    assert!(
        load(&dir.to_string_lossy())?[0]
            .summary
            .worst_gc_ms
            .is_none()
    );
    report["groups"][0]["summary"]["stability"] = serde_json::json!({
        "gapsPerHour":0., "longFramesPerHour":225., "maxCatchUp":0, "fullGc":0,
        "reloads":0,"reloadMs":0., "rssDeltaMiB":-12., "metaspaceDeltaMiB":null,
        "cleaningMs":0.1, "classUnloadingMs":null, "objectCopyMs":null, "evacuationMs":null
    });
    std::fs::write(&dir, serde_json::to_vec(&report)?)?;
    assert_eq!(
        load(&dir.to_string_lossy())?[0]
            .summary
            .stability
            .as_ref()
            .unwrap()
            .rss_delta,
        -12.
    );
    report["groups"][0]["summary"]["stability"]["cleaningMs"] = (-0.2).into();
    std::fs::write(&dir, serde_json::to_vec(&report)?)?;
    assert!(load(&dir.to_string_lossy()).is_err());
    report["groups"][0]["summary"]["stability"] = serde_json::Value::Null;
    report["groups"][0]["summary"]["serverGcIntersections"] = 1.into();
    std::fs::write(&dir, serde_json::to_vec(&report)?)?;
    let result = load(&dir.to_string_lossy());
    std::fs::remove_file(dir)?;
    assert!(result.is_err());
    Ok(())
}

#[test]
fn memory_report_reads_the_long_run_and_paired_reload_trials() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_STABILITY_STUDY") else {
        return Ok(());
    };
    let file = PathBuf::from(root).join("summary.json");
    let groups = load(&file.to_string_lossy())?;
    let actual = groups.iter().map(|g| &g.summary);
    assert!(actual.clone().any(|s| s.ticks >= 30 * 60 * 20));
    assert!(actual.clone().all(|s| s.stability.is_some()));
    assert_eq!(
        actual
            .filter(|s| s.stability.as_ref().unwrap().reloads == s.runs)
            .count(),
        2
    );
    Ok(())
}
