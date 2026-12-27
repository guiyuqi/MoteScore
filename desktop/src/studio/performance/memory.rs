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
}
#[derive(Deserialize)]
struct Host {
    #[serde(rename = "peakRssMiB")]
    rss: f64,
}

fn load(path: &str) -> Result<Vec<Group>> {
    let path = if path.trim().is_empty() {
        let packaged = std::env::current_exe()?
            .with_file_name("observation")
            .join("memory/summary.json");
        if !cfg!(debug_assertions) || packaged.exists() {
            packaged
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist/studies/memory/summary.json")
        }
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
        if ui
            .add_enabled(self.pending.is_none(), egui::Button::new("读取内存实验"))
            .clicked()
        {
            self.rows.clear();
            self.error = None;
            let path = self.path.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            self.pending = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(load(&path));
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
        for g in &self.rows {
            let s = &g.summary;
            ui.separator();
            ui.strong(&g.label);
            let names = g
                .packs
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            ui.small(format!("{names} · {} 次 · {} 刻", s.runs, s.ticks));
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
    report["groups"][0]["summary"]["serverGcIntersections"] = 1.into();
    std::fs::write(&dir, serde_json::to_vec(&report)?)?;
    let result = load(&dir.to_string_lossy());
    std::fs::remove_file(dir)?;
    assert!(result.is_err());
    Ok(())
}
