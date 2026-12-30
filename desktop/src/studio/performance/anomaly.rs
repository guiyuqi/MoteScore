//! Active playback, startup and tail records must not be pooled. Missing
//! samples stay missing even when both neighbouring fences were empty.
use super::{AMBER, MINT, Ui, egui};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeMap, fs::File, io::Read, sync::mpsc};

const BUILTIN: &[u8] = include_bytes!("../../../../docs/playback-0791.json");
const AUTUMN: &[u8] = include_bytes!("../../../../docs/playback-0800.json");
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    format: String,
    receipts: usize,
    events: usize,
    stage_ticks: u64,
    runs: Vec<Run>,
}
#[derive(Deserialize)]
struct Run {
    id: String,
    view: String,
    trial: usize,
    archive: usize,
    raw: String,
    ticks: i32,
    #[serde(rename = "stageTicks")]
    stage_ticks: i32,
    incidents: Vec<Event>,
    #[serde(default, rename = "stageReference")]
    reference: BTreeMap<String, Reference>,
    #[serde(default, rename = "stagePeakMs")]
    peak: BTreeMap<String, f64>,
}
#[derive(Deserialize)]
struct Reference {
    count: u32,
    #[serde(default)]
    median: BTreeMap<String, f64>,
    #[serde(default)]
    p95: BTreeMap<String, f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    t: i32,
    kind: String,
    phase: String,
    ms: f64,
    tags: Vec<String>,
    #[serde(default)]
    related: Vec<Link>,
    ticks: Vec<Tick>,
    previous: Option<i32>,
    following: Option<i32>,
    alive: Option<u64>,
    pending: Option<u64>,
    server_gc_ms: Option<f64>,
    client_gc_ms: Option<f64>,
    host_gap_ms: Option<f64>,
    watchdog_ms: Option<f64>,
    frame: Option<Frame>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    index: usize,
    kind: String,
    t: i32,
    overlap_ms: f64,
    queue_in_frame_ms: Option<f64>,
    swap_min_ms: Option<f64>,
    swap_max_ms: Option<f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Frame {
    swap_ms: Option<f64>,
    render_ms: Option<f64>,
    spawn_ms: Option<f64>,
    update_ms: Option<f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tick {
    t: i32,
    #[serde(default)]
    phase: String,
    packets: u64,
    alive: Option<u64>,
    tick_cost_ms: Option<f64>,
    cpu_ms: Option<f64>,
    particle_ms: Option<f64>,
    intervals: BTreeMap<String, f64>,
    #[serde(default)]
    stages: BTreeMap<String, Part>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    ms: f64,
    cpu_ms: Option<f64>,
}

const STAGES: [(&str, &str); 8] = [
    ("setup", "准备"),
    ("functions", "数据包函数"),
    ("worlds", "世界更新"),
    ("connections", "连接"),
    ("players", "玩家"),
    ("gui", "服务端界面"),
    ("chunks", "区块发送"),
    ("finish", "收尾"),
];

fn parse(bytes: &[u8]) -> Result<Report> {
    // A published ledger or gallery report nests the same evidence as the
    // standalone incident report. Ignore unrelated film and capture fields.
    #[derive(Deserialize)]
    struct Envelope {
        anomaly: Option<Report>,
    }
    let d: Report = match serde_json::from_slice::<Envelope>(bytes)?.anomaly {
        Some(v) => v,
        None => serde_json::from_slice(bytes)?,
    };
    ensure!(
        d.format == "mcfx-anomaly-1"
            && (1..=512).contains(&d.runs.len())
            && d.receipts == d.runs.len()
            && d.events == d.runs.iter().map(|r| r.incidents.len()).sum::<usize>(),
        "异常报告格式或轮数不符"
    );
    let mut unique = std::collections::BTreeSet::new();
    let mut coverage = 0;
    for r in &d.runs {
        ensure!(
            (2..=2400).contains(&r.ticks)
                && (r.stage_ticks == 0 || r.stage_ticks == r.ticks)
                && !r.id.is_empty()
                && r.id.len() <= 48
                && r.view.len() <= 64
                && r.raw.len() == 64
                && r.raw.bytes().all(|c| c.is_ascii_hexdigit())
                && unique.insert(&r.raw),
            "异常轮次不完整或重复"
        );
        coverage += r.stage_ticks as u64;
        let stages_ok = |v: &BTreeMap<String, f64>| {
            v.len() == STAGES.len()
                && STAGES
                    .iter()
                    .all(|(k, _)| v.get(*k).is_some_and(|&t| t >= 0.))
        };
        ensure!(
            (r.stage_ticks == 0 && r.peak.is_empty() && r.reference.is_empty())
                || (r.stage_ticks > 0
                    && stages_ok(&r.peak)
                    && r.reference.len() <= 8
                    && r.reference
                        .values()
                        .map(|p| u64::from(p.count))
                        .sum::<u64>()
                        <= r.stage_ticks as u64
                    && r.reference.iter().all(|(name, p)| {
                        if p.count < 20 || name == "尾段缺测" {
                            p.p95.is_empty() && p.median.is_empty()
                        } else {
                            stages_ok(&p.p95)
                                && stages_ok(&p.median)
                                && STAGES.iter().all(|(k, _)| {
                                    p.median[*k] <= p.p95[*k] && p.p95[*k] <= r.peak[*k]
                                })
                        }
                    })),
            "分段参照数据或峰值不符"
        );
        for (index, e) in r.incidents.iter().enumerate() {
            for link in &e.related {
                let other = link.index.checked_sub(1).and_then(|n| r.incidents.get(n));
                ensure!(
                    other.is_some_and(|o| link.kind == o.kind
                        && link.t == o.t
                        && o.kind != e.kind
                        && link.overlap_ms > 0.
                        && link.overlap_ms <= o.ms.min(e.ms) + 0.001
                        && o.related.iter().any(|back| back.index == index + 1
                            && back.overlap_ms == link.overlap_ms
                            && back.swap_min_ms == link.swap_min_ms
                            && back.swap_max_ms == link.swap_max_ms
                            && back.queue_in_frame_ms == link.queue_in_frame_ms))
                        && link.queue_in_frame_ms.is_none_or(|v| v >= 0.)
                        && match (link.swap_min_ms, link.swap_max_ms) {
                            (None, None) => true,
                            (Some(lo), Some(hi)) =>
                                lo >= 0.
                                    && hi >= lo
                                    && link.queue_in_frame_ms.is_some_and(|v| hi <= v + 0.002),
                            _ => false,
                        },
                    "时间窗关联无效"
                );
            }
            ensure!(
                matches!(e.kind.as_str(), "receive" | "frame")
                    && e.phase.len() <= 64
                    && e.t >= -1
                    && e.t < r.ticks
                    && e.ms > if e.kind == "frame" { 50. } else { 100. }
                    && e.tags.len() <= 20
                    && e.tags.iter().all(|s| s.len() <= 128)
                    && (1..=9).contains(&e.ticks.len())
                    && e.ticks.iter().all(|p| p.t >= 0 && p.t < r.ticks)
                    && e.ticks.iter().any(|s| s.t == e.t.max(0))
                    && e.ticks.windows(2).all(|p| p[0].t + 1 == p[1].t),
                "告警标记不连续或越界"
            );
            for t in &e.ticks {
                ensure!(
                    r.reference.is_empty() || r.reference.contains_key(&t.phase),
                    "参照中缺少当前刻所在阶段"
                );
                ensure!(
                    (r.stage_ticks == 0 && t.stages.is_empty())
                        || r.stage_ticks > 0
                            && t.stages.len() == STAGES.len()
                            && STAGES.iter().all(|(k, _)| t.stages.contains_key(*k))
                            && match t.cpu_ms {
                                Some(cpu) => t
                                    .stages
                                    .values()
                                    .map(|v| v.cpu_ms)
                                    .sum::<Option<f64>>()
                                    .is_some_and(|sum| (sum - cpu).abs() <= 0.0001),
                                None => t.stages.values().all(|v| v.cpu_ms.is_none()),
                            }
                            && t.tick_cost_ms.is_some_and(|ms| (t
                                .stages
                                .values()
                                .map(|v| v.ms)
                                .sum::<f64>()
                                - ms)
                                .abs()
                                <= 0.0001)
                            && t.stages
                                .values()
                                .all(|p| p.ms >= 0. && p.cpu_ms.is_none_or(|v| v >= 0.)),
                    "分段时间未与整刻对齐"
                );
            }
        }
    }
    ensure!(coverage == d.stage_ticks, "报告中的分段总刻数不一致");
    Ok(d)
}
fn read(s: String) -> Result<Report> {
    if s.trim().is_empty() {
        return parse(BUILTIN);
    }
    let f = File::open(s.trim().trim_matches('"'))?;
    const N: u64 = 16 * 1024 * 1024;
    ensure!(f.metadata()?.is_file(), "请选择 JSON 报告文件");
    let mut data = Vec::new();
    f.take(N + 1).read_to_end(&mut data)?;
    ensure!(data.len() <= N as usize, "异常报告大于 16 MiB，请分批导入");
    parse(&data)
}
fn val(v: Option<f64>) -> String {
    v.map_or("—".into(), |v| format!("{v:.2}"))
}
fn count<T: ToString>(v: Option<T>) -> String {
    v.map_or("—".into(), |v| v.to_string())
}

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    source: &'static str,
    report: Option<Report>,
    pending: Option<mpsc::Receiver<Result<Report>>>,
    error: String,
    active: bool,
    index: usize,
    focus: Option<i32>,
}
impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) -> Option<(String, i32)> {
        let mut sample = None;
        ui.horizontal_wrapped(|ui| {
            for (label, bytes) in [("染秋 · 八段计时", AUTUMN), ("霜菊 · 旧档", BUILTIN)]
            {
                if ui.button(label).clicked() {
                    sample = Some((label, bytes));
                }
            }
        });
        ui.small("也可导入异常报告、播放清单或画廊 report.json。");
        if ui
            .add(egui::TextEdit::singleline(&mut self.path).hint_text("异常报告路径"))
            .changed()
        {
            self.report = None;
            self.error.clear();
            self.pending = None;
        }
        if ui
            .add_enabled(
                !self.path.trim().is_empty() && self.pending.is_none(),
                egui::Button::new("读取异常时间窗"),
            )
            .clicked()
            || sample.is_some()
        {
            self.source = sample.map_or("已导入报告", |(label, _)| label);
            let path = self.path.clone();
            self.report = None;
            self.error.clear();
            let (tx, rx) = mpsc::channel();
            let ctx = ui.ctx().clone();
            match std::thread::Builder::new()
                .name("mcfx-anomaly".into())
                .spawn(move || {
                    let result = match sample {
                        Some((_, bytes)) => parse(bytes),
                        None => read(path),
                    };
                    let _ = tx.send(result);
                    ctx.request_repaint();
                }) {
                Ok(_) => self.pending = Some(rx),
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(rx) = self.pending.as_ref() {
            match rx.try_recv() {
                Ok(Ok(r)) => {
                    self.report = Some(r);
                    self.index = 0;
                    self.active = false;
                    self.focus = None;
                }
                Ok(Err(e)) => self.error = e.to_string(),
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    return None;
                }
                Err(_) => self.error = "读取提前结束".into(),
            }
            self.pending = None;
        }
        if !self.error.is_empty() {
            ui.colored_label(AMBER, &self.error);
        }
        let d = self.report.as_ref()?;
        ui.colored_label(MINT, self.source);
        ui.label(format!(
            "{} 轮 · {} 项异常 · {} 刻有分段",
            d.receipts, d.events, d.stage_ticks
        ));
        if d.stage_ticks > 0 {
            ui.collapsing("全体轮次 · 分段最高耗时", |ui| {
                ui.small("逐段独立取峰值，可能来自不同轮次或不同刻。");
                for (key, title) in STAGES {
                    if let Some((r, ms)) = d
                        .runs
                        .iter()
                        .filter_map(|r| Some((r, r.peak.get(key)?)))
                        .max_by(|a, b| a.1.total_cmp(b.1))
                    {
                        ui.small(format!("{title}　{ms:.3} ms · {} / {}", r.id, r.view))
                            .on_hover_text(format!(
                                "批次 {} / 第 {} 轮\n{}",
                                r.archive, r.trial, r.raw
                            ));
                    }
                }
            });
        }
        if ui
            .checkbox(&mut self.active, "只看发射和余辉期间")
            .changed()
        {
            self.index = 0;
            self.focus = None;
        }
        let list: Vec<_> = d
            .runs
            .iter()
            .flat_map(|r| r.incidents.iter().map(move |e| (r, e)))
            .filter(|(_, e)| !self.active || matches!(e.phase.as_str(), "发射期" | "余辉或排队"))
            .collect();
        if list.is_empty() {
            ui.colored_label(MINT, "此筛选下没有超限事件");
            return None;
        }
        egui::ScrollArea::vertical()
            .id_salt("incident-select")
            .max_height(123.)
            .show(ui, |ui| {
                for (i, (r, e)) in list.iter().enumerate() {
                    let kind = if e.kind == "frame" {
                        "长帧"
                    } else {
                        "收包"
                    };
                    let label = format!("{} · {} 刻 · {} {:.1} ms", r.id, e.t, kind, e.ms);
                    if ui
                        .selectable_label(self.index == i, label)
                        .on_hover_text(&e.phase)
                        .clicked()
                    {
                        self.index = i;
                        self.focus = None;
                    }
                }
            });
        let (r, e) = list[self.index];
        ui.separator();
        ui.colored_label(
            AMBER,
            format!(
                "{} · {} · 批次 {} / 第 {} 轮",
                e.phase, r.view, r.archive, r.trial
            ),
        )
        .on_hover_text(&r.raw);
        ui.label(e.tags.join(" · "));
        for link in &e.related {
            let kind = if link.kind == "frame" {
                "长帧"
            } else {
                "收包"
            };
            let title = format!(
                "同窗 · 第 {} 刻{kind} · 重叠 {:.2} ms",
                link.t, link.overlap_ms
            );
            let other = &r.incidents[link.index - 1];
            if let Some(i) = list.iter().position(|(_, x)| std::ptr::eq(*x, other)) {
                if ui.link(&title).clicked() {
                    self.index = i;
                    self.focus = None;
                    return None;
                }
            } else {
                ui.small(title);
            }
            if let Some(v) = link.queue_in_frame_ms {
                ui.small(format!("该帧内排队 {v:.2} ms"));
            }
            if let (Some(lo), Some(hi)) = (link.swap_min_ms, link.swap_max_ms) {
                ui.small(format!("其中与窗口交换重叠约 {lo:.2}–{hi:.2} ms"))
                    .on_hover_text(
                        "由整帧耗时与窗口交换总时长推算范围。不能据此判定驱动或系统原因。",
                    );
            }
        }
        ui.small(format!(
            "相邻采样 {} / {}　当刻在场 {}　排队 {}",
            count(e.previous),
            count(e.following),
            count(e.alive),
            count(e.pending)
        ));
        ui.small(format!(
            "宿主 / 客户端心跳　{} / {} ms",
            val(e.host_gap_ms),
            val(e.watchdog_ms)
        ));
        ui.small(format!(
            "服务端 GC / 客户端暂停　{} / {} ms",
            val(e.server_gc_ms),
            val(e.client_gc_ms)
        ));
        if let Some(f) = &e.frame {
            ui.small(format!(
                "建粒 {}　更新 {} ms",
                val(f.spawn_ms),
                val(f.update_ms)
            ));
            ui.small(format!(
                "渲染 {}　交换 {} ms",
                val(f.render_ms),
                val(f.swap_ms)
            ));
        }
        ui.horizontal_wrapped(|ui| {
            for row in &e.ticks {
                if ui
                    .selectable_label(self.focus.unwrap_or(e.t.max(0)) == row.t, row.t.to_string())
                    .clicked()
                {
                    self.focus = Some(row.t);
                }
            }
        });
        let s = e
            .ticks
            .iter()
            .find(|s| s.t == self.focus.unwrap_or(e.t.max(0)))?;
        ui.label(format!(
            "{} 刻 · {} 包 · 在场 {}",
            s.t,
            s.packets,
            count(s.alive)
        ));
        ui.small(format!(
            "整刻 {}　CPU {}　粒子 {} ms",
            val(s.tick_cost_ms),
            val(s.cpu_ms),
            val(s.particle_ms)
        ));
        ui.small(format!(
            "写包 / 回调 / 处理间隔　{} / {} / {} ms",
            val(s.intervals.get("writeMs").copied()),
            val(s.intervals.get("networkMs").copied()),
            val(s.intervals.get("elapsedMs").copied())
        ));
        if !s.stages.is_empty() {
            let reference = r.reference.get(&s.phase);
            if let Some(b) = reference {
                ui.small(format!("同轮{} · 排除告警窗口后 {} 刻", s.phase, b.count));
                if b.p95.is_empty() {
                    ui.small("缺测或不足 20 刻，留空参照列。");
                }
            }
            ui.small("阶段 · 耗时 / 线程 CPU / 同期 P95（ms）");
            for (k, n) in STAGES {
                if let Some(p) = s.stages.get(k) {
                    let pct = reference.and_then(|b| b.p95.get(k)).copied();
                    let median = reference.and_then(|b| b.median.get(k)).copied();
                    ui.small(format!(
                        "{n}　{:.3} / {} / {}",
                        p.ms,
                        val(p.cpu_ms),
                        val(pct)
                    ))
                    .on_hover_text(format!(
                        "同轮同期中位数 {} ms。超过 P95 只提示复核。",
                        val(median)
                    ));
                }
            }
        }
        ui.small("— 表示缺测。同一时窗出现的现象仍需单独验证原因。");
        ui.button("在同名作品中定位")
            .clicked()
            .then(|| (r.id.clone(), s.t))
    }
}
#[test]
fn verified_and_incomplete_windows() {
    let current = parse(AUTUMN).unwrap();
    assert_eq!(
        (current.receipts, current.events, current.stage_ticks),
        (36, 3, 13_440)
    );
    assert!(current.runs.iter().all(|v| !v.reference.is_empty()));
    let r = parse(BUILTIN).unwrap();
    assert_eq!((r.receipts, r.events, r.stage_ticks), (56, 8, 0));
    let mut v: serde_json::Value = serde_json::from_slice(BUILTIN).unwrap();
    let mut wrapped = serde_json::json!({"anomaly":v, "films":{"vanilla":{}}});
    assert_eq!(
        parse(&serde_json::to_vec(&wrapped).unwrap())
            .unwrap()
            .events,
        8
    );
    wrapped["anomaly"]["stageTicks"] = serde_json::json!(1);
    assert!(parse(&serde_json::to_vec(&wrapped).unwrap()).is_err());
    if let Some(root) = std::env::var_os("MCFX_AUTUMN_STUDY") {
        let r = read(
            std::path::PathBuf::from(root)
                .join("gallery/report.json")
                .to_string_lossy()
                .into_owned(),
        )
        .unwrap();
        assert!(r.receipts >= 32 && r.stage_ticks > 0);
        assert!(r.runs.iter().all(|v| !v.reference.is_empty()));
    }
    let e = v["runs"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["incidents"][0]["t"] == 313)
        .unwrap();
    assert!(e["incidents"][0]["alive"].is_null());
    e["incidents"][0]["ticks"][0]["t"] = serde_json::json!(5);
    assert!(parse(&serde_json::to_vec(&v).unwrap()).is_err());
}
