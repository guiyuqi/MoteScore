//! Compare fresh JVMs, with local-only tapes kept out of the network denominator.
use super::{AMBER, DIM, MINT, Ui, egui, memory};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::HashSet, fs::File, io::Read, path::PathBuf, sync::mpsc};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Alert {
    tick: i64,
    kind: String,
    ms: f64,
    stage: String,
    #[serde(rename = "match")]
    client_match: String,
    #[serde(default)]
    evidence: Vec<String>,
    server_pause_ms: Option<f64>,
    client_pause_ms: Option<f64>,
    intervals: Option<Intervals>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Intervals {
    server_ms: f64,
    enqueue_ms: f64,
    write_ms: f64,
    network_ms: f64,
    elapsed_ms: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    label: String,
    mode: String,
    raw_sha256: String,
    network: bool,
    max_frame: f64,
    p99: f64,
    packets: u64,
    alive: u64,
    max_gap: Option<f64>,
    gaps: Option<usize>,
    long_frames: usize,
    alerts: Vec<Alert>,
    warnings: Vec<String>,
}

#[derive(Deserialize)]
struct Preflight {
    #[serde(rename = "availableMiB")]
    available: u64,
    #[serde(rename = "guestAvailableMiB")]
    guest: u64,
}

#[derive(Deserialize)]
struct Excluded {
    index: usize,
    #[serde(rename = "verifiedRuns")]
    verified: Vec<PartialRun>,
    incomplete: Vec<usize>,
}

#[derive(Deserialize)]
struct PartialRun {
    alerts: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Group {
    profile: String,
    repetition: usize,
    preflight: Preflight,
    server: String,
    client: String,
    warnings: Vec<String>,
    runs: Vec<Run>,
    warmup: Run,
}

#[derive(Deserialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Counts {
    runs: usize,
    network: usize,
    gaps: usize,
    long_frames: usize,
    affected: usize,
}

#[derive(Deserialize)]
struct Report {
    schema: String,
    minecraft: String,
    counts: Counts,
    warmup: Counts,
    groups: Vec<Group>,
    #[serde(default)]
    excluded: Vec<Excluded>,
}

fn order(repetition: usize) -> [&'static str; 10] {
    if repetition.is_multiple_of(2) {
        [
            "idle-record",
            "idle",
            "blank",
            "receive",
            "play",
            "record",
            "local",
            "play",
            "receive",
            "blank",
        ]
    } else {
        [
            "blank",
            "receive",
            "play",
            "record",
            "local",
            "play",
            "receive",
            "blank",
            "idle-record",
            "idle",
        ]
    }
}

fn parse(bytes: &[u8]) -> Result<Report> {
    let report: Report = serde_json::from_slice(bytes)?;
    ensure!(
        report.schema == "isolation-1"
            && report.minecraft == "1.21.8"
            && (1..=36).contains(&report.groups.len()),
        "需要 1.21.8 的隔离测试报告"
    );
    let mut seen = HashSet::new();
    let mut formal = Counts::default();
    let mut warmup = Counts::default();
    let mut profiles = HashSet::new();
    let mut expected = None;
    for group in &report.groups {
        ensure!(
            group.repetition < 6
                && profiles.insert((&group.profile, group.repetition))
                && group.warmup.mode == "warmup"
                && group
                    .runs
                    .iter()
                    .map(|r| r.mode.as_str())
                    .eq(order(group.repetition)),
            "隔离测试组不完整，或录制与回放顺序不符"
        );
        for run in std::iter::once(&group.warmup).chain(&group.runs) {
            let remote = !matches!(run.mode.as_str(), "local" | "idle");
            ensure!(
                seen.insert(&run.raw_sha256)
                    && run.raw_sha256.len() == 64
                    && run.raw_sha256.bytes().all(|b| b.is_ascii_hexdigit())
                    && run.network == remote
                    && run.gaps.is_some() == remote
                    && run.max_gap.is_some() == remote
                    && run.max_frame > 0.
                    && run.max_gap.is_none_or(|v| v >= 0.),
                "复测轮次重复，或本地回放的时钟来源不符"
            );
            let empty = matches!(run.mode.as_str(), "idle" | "idle-record" | "blank");
            ensure!(
                run.p99 > 0.
                    && run.p99 <= run.max_frame
                    && (!empty || run.packets == 0)
                    && (!(empty || run.mode == "receive") || run.alive == 0),
                "空场或只收包阶段有在场粒子，或帧统计不一致"
            );
            if !empty {
                ensure!(
                    *expected.get_or_insert(run.packets) == run.packets,
                    "作品收包和本地回放的粒子包数不符"
                );
            }
            let frames = run.alerts.iter().filter(|a| a.kind == "frame").count();
            let gaps = run.alerts.iter().filter(|a| a.kind == "gap").count();
            ensure!(
                frames + gaps == run.alerts.len()
                    && run.long_frames == frames
                    && run.gaps.unwrap_or_default() == gaps
                    && run
                        .alerts
                        .iter()
                        .all(|a| a.ms >= if a.kind == "gap" { 100. } else { 50. }),
                "超限记录与逐轮计数不符"
            );
            let counts = if run.mode == "warmup" {
                &mut warmup
            } else {
                &mut formal
            };
            counts.runs += 1;
            counts.affected += usize::from(!run.alerts.is_empty());
            counts.network += usize::from(remote);
            counts.long_frames += frames;
            counts.gaps += gaps;
        }
    }
    ensure!(
        formal == report.counts && warmup == report.warmup,
        "预热与正式样本计数不符"
    );
    Ok(report)
}

fn read(path: String) -> Result<Report> {
    let path = if path.trim().is_empty() {
        memory::builtin("isolation771")?.with_file_name("isolation.json")
    } else {
        PathBuf::from(path.trim().trim_matches('"'))
    };
    let f = File::open(path)?;
    ensure!(f.metadata()?.is_file(), "请选择 isolation.json 文件");
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut buf = vec![];
    f.take(LIMIT + 1).read_to_end(&mut buf)?;
    ensure!(buf.len() <= LIMIT as usize, "隔离报告超过 16 MiB");
    parse(&buf)
}

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    data: Option<Report>,
    pending: Option<mpsc::Receiver<Result<Report>>>,
    error: Option<String>,
    group: usize,
    only_alerts: bool,
}

impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.small("留空查看风柳复测，也可粘贴 isolation.json 路径。");
        ui.text_edit_singleline(&mut self.path);
        if ui
            .add_enabled(self.pending.is_none(), egui::Button::new("读取隔离对照"))
            .clicked()
        {
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            let path = self.path.clone();
            let ctx = ui.ctx().clone();
            self.error = None;
            self.data = None;
            std::thread::spawn(move || {
                let _ = tx.send(read(path));
                ctx.request_repaint();
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    match result {
                        Ok(data) => {
                            self.group = 0;
                            self.data = Some(data);
                        }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                }
                Err(_) => {
                    self.pending = None;
                    self.error = Some("读取隔离报告时中断".into());
                }
            }
        }
        if let Some(error) = &self.error {
            ui.colored_label(AMBER, error);
        }
        let Some(r) = &self.data else { return };
        let c = &r.counts;
        ui.colored_label(MINT, format!("{} 轮中 {} 轮有告警", c.runs, c.affected));
        ui.small(format!(
            "联网 {} 轮 · 收包间隔超限 {} 次 · 全部正式轮次长帧 {} 个",
            c.network, c.gaps, c.long_frames
        ));
        ui.small("本地回放不计网络延迟。预热单列，时间重合仅作定位参考。");
        if !r.excluded.is_empty() {
            ui.collapsing(
                format!("另存 {} 次未封存记录", r.excluded.len()),
                |ui| {
                    for x in &r.excluded {
                        let alerts: usize = x.verified.iter().map(|trial| trial.alerts.len()).sum();
                        ui.small(format!(
                            "第 {} 组 · 已核验 {} 轮 · 告警 {} 条 · 不完整 {} 轮，均未计入",
                            x.index.saturating_add(1),
                            x.verified.len(),
                            alerts,
                            x.incomplete.len()
                        ));
                    }
                },
            );
        }
        ui.horizontal_wrapped(|ui| {
            for (i, group) in r.groups.iter().enumerate() {
                let name = match group.profile.as_str() {
                    "base" => "基线",
                    "shader" => "光影",
                    "client" => "延后卸载",
                    "server" => "服务端分代",
                    "warm" => "增大初始堆",
                    "zclient" => "客户端分代",
                    _ => &group.profile,
                };
                ui.selectable_value(&mut self.group, i, format!("{} {name}", i + 1));
            }
        });
        let g = &r.groups[self.group];
        ui.colored_label(DIM, format!("服务端 {} · 客户端 {}", g.server, g.client));
        ui.small(format!(
            "第 {} 轮启动前可用内存 · Windows {} / WSL {} MiB",
            g.repetition + 1,
            g.preflight.available,
            g.preflight.guest
        ));
        for warning in &g.warnings {
            ui.colored_label(AMBER, warning);
        }
        ui.checkbox(&mut self.only_alerts, "只看告警轮次");
        let mut shown = 0;
        for (n, run) in std::iter::once(&g.warmup).chain(&g.runs).enumerate() {
            if self.only_alerts && run.alerts.is_empty() && run.warnings.is_empty() {
                continue;
            }
            shown += 1;
            let gap = run
                .max_gap
                .map_or("本地".into(), |v| format!("间隔 {v:.1} ms"));
            ui.label(format!(
                "{}  {} · 最长帧 {:.1} ms · {}",
                n, run.label, run.max_frame, gap
            ));
            let counter = if run.network { "收包" } else { "重放" };
            ui.small(format!(
                "P99 {:.2} ms · {counter} {} · 在场峰值 {}",
                run.p99, run.packets, run.alive
            ));
            for warning in &run.warnings {
                ui.colored_label(AMBER, warning);
            }
            for a in &run.alerts {
                let kind = if a.kind == "gap" { "收包" } else { "长帧" };
                ui.colored_label(
                    AMBER,
                    format!("t{} {kind} {:.1} ms · {}", a.tick, a.ms, a.stage),
                );
                if let Some(row) = &a.intervals {
                    ui.small(format!(
                        "相邻刻间隔（ms） · 推进 {:.1} / 入队 {:.1} / 写出 {:.1} / 回调 {:.1} / 处理 {:.1}",
                        row.server_ms, row.enqueue_ms, row.write_ms, row.network_ms, row.elapsed_ms
                    ));
                }
                if let Some(ms) = a.server_pause_ms {
                    ui.small(format!("服务端安全点重合 {ms:.1} ms"));
                }
                if let Some(ms) = a.client_pause_ms {
                    ui.small(format!("客户端安全点重合 {ms:.1} ms"));
                }
                ui.small(format!("客户端 · {}", a.client_match));
                for clue in &a.evidence {
                    ui.small(clue);
                }
            }
        }
        if shown == 0 {
            ui.small("本组未见超限。");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_incomplete_or_mislabeled_trials() -> Result<()> {
        let Ok(dir) = std::env::var("MCFX_ISOLATION_STUDY") else {
            return Ok(());
        };
        let bytes = std::fs::read(PathBuf::from(dir).join("isolation.json"))?;
        let data = parse(&bytes)?;
        assert_eq!(data.groups.len(), 8);
        assert_eq!(data.counts.runs, 80);
        let mut source: serde_json::Value = serde_json::from_slice(&bytes)?;
        source["groups"][0]["runs"]
            .as_array_mut()
            .unwrap()
            .swap(2, 3);
        assert!(parse(&serde_json::to_vec(&source)?).is_err());
        source["groups"][0]["runs"]
            .as_array_mut()
            .unwrap()
            .swap(2, 3);
        for (mode, field) in [
            ("receive", "alive"),
            ("local", "packets"),
            ("blank", "packets"),
        ] {
            let mut bad = source.clone();
            let row = bad["groups"][0]["runs"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["mode"] == mode)
                .unwrap();
            row[field] = serde_json::json!(1);
            assert!(parse(&serde_json::to_vec(&bad)?).is_err());
        }
        let runs = source["groups"][0]["runs"].as_array_mut().unwrap();
        let r = runs.iter_mut().find(|r| r["mode"] == "idle").unwrap();
        r["gaps"] = serde_json::json!(0);
        assert!(parse(&serde_json::to_vec(&source)?).is_err());
        Ok(())
    }
}
