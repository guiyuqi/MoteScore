//! Frame pacing records refer to one client and one boot only. Positions
//! on the server clock are never subtracted from client timestamps.
use super::{AMBER, MINT, Ui, egui};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    sync::mpsc,
};

const SAMPLE: &[u8] = include_bytes!("../../../../docs/playback-0801.json");
const KEYS: [(&str, &str); 8] = [
    ("render", "渲染"),
    ("blit", "送显前复制"),
    ("pollBefore", "处理事件①"),
    ("swap", "交换调用"),
    ("pollAfter", "处理事件②"),
    ("limit", "限帧"),
    ("tasks", "主线程任务"),
    ("other", "其他"),
];

#[derive(Deserialize)]
struct Report {
    protocol: String,
    length: i32,
    view: String,
    sources: Vec<Source>,
    counts: Counts,
    warmup: Counts,
    groups: Vec<Group>,
    excluded: Vec<serde::de::IgnoredAny>,
}
#[derive(Deserialize)]
struct Source {
    id: String,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    runs: usize,
    gaps: usize,
    long_frames: usize,
}
#[derive(Deserialize)]
struct Group {
    profile: String,
    repetition: usize,
    settings: (u32, u32, u32, bool, String),
    warmup: Run,
    runs: Vec<Run>,
    warnings: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    mode: String,
    label: String,
    packets: u32,
    fps: f64,
    max_frame: f64,
    max_gap: f64,
    raw_sha256: String,
    count: usize,
    long_frames: usize,
    gaps: usize,
    pacing: Timing,
    watch: Option<Event>,
    warnings: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timing {
    frames: usize,
    missing: usize,
    focused: usize,
    refresh_hz: Option<i32>,
    stages: BTreeMap<String, Stats>,
    queue: Stats,
    worst: Event,
    alerts: Vec<Event>,
}
#[derive(Deserialize)]
struct Stats {
    median: f64,
    p95: f64,
    max: f64,
}
impl Stats {
    fn valid(&self) -> bool {
        self.median >= 0. && self.median <= self.p95 && self.p95 <= self.max
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    tick: i32,
    ms: Option<f64>,
    kind: Option<String>,
    queue_ms: Option<f64>,
    stage_ms: Option<BTreeMap<String, f64>>,
    missing_ms: Option<f64>,
    write_interval_ms: Option<f64>,
    network_interval_ms: Option<f64>,
    alive: Option<Vec<u32>>,
    window_ms: Option<f64>,
    intervals: Option<BTreeMap<String, f64>>,
    cpu_ms: Option<f64>,
    #[serde(default)]
    frames: Vec<usize>,
}

fn source(mode: &str) -> Option<usize> {
    match mode {
        "blank" => Some(0),
        "warmup" | "play" => Some(1),
        "full" => Some(2),
        _ => None,
    }
}
fn hash(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
fn parse(bytes: &[u8]) -> Result<Report> {
    let d: Report = serde_json::from_slice(bytes)?;
    ensure!(
        d.protocol == "mcfx-pacing-1"
            && (1..=48).contains(&d.groups.len())
            && d.sources.len() == 3
            && d.sources
                .iter()
                .all(|s| hash(&s.sha256) && s.id.len() <= 128)
            && (2..=2400).contains(&d.length),
        "请选择帧同步复测的 pacing.json"
    );
    let mut seen = BTreeSet::new();
    let mut trials = BTreeSet::new();
    let mut totals = [(0, 0, 0); 2];
    for g in &d.groups {
        ensure!(
            trials.insert((&g.profile, g.repetition))
                && g.repetition < 6
                && g.runs.len() == 3
                && g.settings.4 == "ALL",
            "启动配置或播放轮数错误"
        );
        let profile = g.profile.strip_prefix("shader-").unwrap_or(&g.profile);
        ensure!(
            matches!(profile, "window" | "fullscreen" | "cap60" | "vsync")
                && (profile == "fullscreen" || (g.settings.0, g.settings.1) == (1280, 720))
                && g.settings.2 == if profile == "cap60" { 60 } else { 120 }
                && g.settings.3 == (profile == "vsync"),
            "帧率、分辨率或垂直同步与配置不符"
        );
        let mut order = ["blank", "play", "full"];
        if g.repetition % 2 == 1 {
            order.reverse();
        }
        ensure!(
            g.warmup.mode == "warmup" && g.runs.iter().map(|r| r.mode.as_str()).eq(order),
            "预热或换序轮次不符"
        );
        for r in std::iter::once(&g.warmup).chain(&g.runs) {
            let p = &r.pacing;
            let omit_first =
                g.profile.starts_with("shader-") && !p.stages.contains_key("pollBefore");
            let required = |k: &str| k != "pollBefore" || !omit_first;
            ensure!(
                hash(&r.raw_sha256)
                    && seen.insert(&r.raw_sha256)
                    && p.frames == r.count
                    && p.missing < p.frames
                    && p.focused <= p.frames - p.missing
                    && p.queue.valid()
                    && p.worst
                        .queue_ms
                        .is_some_and(|v| (v - p.queue.max).abs() < 0.001)
                    && KEYS
                        .iter()
                        .all(|(k, _)| !required(k) || p.stages.get(*k).is_some_and(Stats::valid)),
                "收据重复或时间分段无效"
            );
            let gaps = p
                .alerts
                .iter()
                .filter(|a| a.kind.as_deref() == Some("gap"))
                .count();
            ensure!(
                gaps == r.gaps && p.alerts.len() - gaps == r.long_frames,
                "逐轮告警数不符"
            );
            let totals = &mut totals[usize::from(r.mode == "warmup")];
            totals.0 += 1;
            totals.1 += gaps;
            totals.2 += r.long_frames;
            for e in p.alerts.iter().chain([&p.worst]).chain(r.watch.iter()) {
                let frame = e.kind.as_deref() == Some("frame");
                ensure!(
                    (-1..d.length).contains(&e.tick)
                        && match e.kind.as_deref() {
                            Some("frame") => e.ms.is_some_and(|v| v >= 50.),
                            Some("gap") => e.ms.is_some_and(|v| v >= 100.),
                            None => true,
                            _ => false,
                        },
                    "告警类型或时刻不符"
                );
                let sum = if frame { e.ms } else { e.queue_ms };
                if let Some(values) = &e.stage_ms {
                    ensure!(
                        values.len() == KEYS.len() - usize::from(omit_first)
                            && KEYS
                                .iter()
                                .all(|(k, _)| !required(k)
                                    || values.get(*k).is_some_and(|v| *v >= 0.))
                            && e.missing_ms.unwrap_or_default() >= 0.
                            && sum.is_some_and(|v| (v
                                - values.values().sum::<f64>()
                                - e.missing_ms.unwrap_or_default())
                            .abs()
                                < 0.001),
                        "时窗内分段合计不符"
                    );
                } else {
                    ensure!(frame, "标记缺少排队信息");
                }
            }
        }
    }
    for (i, c) in [&d.counts, &d.warmup].into_iter().enumerate() {
        ensure!(
            totals[i] == (c.runs, c.gaps, c.long_frames),
            "预热或正式总数与逐轮数据不符"
        );
    }
    Ok(d)
}

fn read(path: String) -> Result<Report> {
    if path.trim().is_empty() {
        return parse(SAMPLE);
    }
    const LIMIT: u64 = 16 << 20;
    let f = File::open(path.trim().trim_matches('"'))?;
    ensure!(f.metadata()?.is_file(), "请选择报告文件");
    let mut bytes = Vec::new();
    f.take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= LIMIT as usize, "报告超过 16 MiB");
    parse(&bytes)
}

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    error: String,
    data: Option<Box<Report>>,
    loading: Option<mpsc::Receiver<Result<Report>>>,
    filter: usize,
    only_alerts: bool,
    selected: (usize, usize),
    event: usize,
}
fn ms(t: Option<f64>) -> String {
    t.map_or("—".into(), |x| format!("{x:.3}"))
}

impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) -> Option<(String, i32)> {
        ui.small("比较原版和光影的空场、初红、染秋。留空可读内置记录。");
        ui.add(egui::TextEdit::singleline(&mut self.path).hint_text("帧同步报告 pacing.json"));
        if ui
            .add_enabled(self.loading.is_none(), egui::Button::new("读取帧同步对照"))
            .clicked()
        {
            let path = self.path.clone();
            let ctx = ui.ctx().clone();
            let (tx, rx) = mpsc::channel();
            self.error.clear();
            self.data = None;
            match std::thread::Builder::new()
                .name("mcfx-pacing".into())
                .spawn(move || {
                    let _ = tx.send(read(path));
                    ctx.request_repaint();
                }) {
                Ok(_) => self.loading = Some(rx),
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(result) => {
                    self.loading = None;
                    match result {
                        Ok(d) => {
                            self.data = Some(Box::new(d));
                            self.selected = (0, 1);
                            self.event = 0;
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                }
                Err(_) => {
                    self.error = "未能读取报告".into();
                    self.loading = None;
                }
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(AMBER, &self.error);
        }
        let d = self.data.as_ref()?;
        for (k, c) in [("正式", &d.counts), ("预热", &d.warmup)] {
            ui.colored_label(
                if c.gaps + c.long_frames > 0 {
                    AMBER
                } else {
                    MINT
                },
                format!(
                    "{k} {} 轮 · 标记超限 {} · 长帧 {}",
                    c.runs, c.gaps, c.long_frames
                ),
            );
        }
        if !d.excluded.is_empty() {
            ui.colored_label(
                AMBER,
                format!("中断或未封存 {} 组，未合并", d.excluded.len()),
            );
        }
        ui.small("标记处理间隔 >100 ms，帧长 >50 ms。两项可能重合。");
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["正式", "空场", "简约", "完整", "预热"].iter().enumerate()
            {
                ui.selectable_value(&mut self.filter, i, *label);
            }
            ui.checkbox(&mut self.only_alerts, "只看告警");
        });
        let list:Vec<_>=d.groups.iter().enumerate().flat_map(|(i,g)|
            std::iter::once(&g.warmup).chain(&g.runs).enumerate().map(move |(j,r)|((i,j),g,r)))
            .filter(|((_,j),_,r)|match self.filter{
                0=>*j>0,4=>*j==0, k=>*j>0 && source(&r.mode)==Some(k-1),
            }&& (!self.only_alerts || !r.pacing.alerts.is_empty())).collect();
        if list.is_empty() {
            ui.label("筛选后没有匹配轮次");
            return None;
        }
        if !list.iter().any(|v| v.0 == self.selected) {
            self.selected = list[0].0;
            self.event = 0;
        }
        egui::ScrollArea::vertical()
            .id_salt("pacing-groups")
            .max_height(145.)
            .show(ui, |ui| {
                for &(key, g, r) in &list {
                    let name = format!(
                        "{} · {} · {}　{:.1} / {:.1} ms",
                        key.0 + 1,
                        g.profile,
                        r.label,
                        r.max_frame,
                        r.max_gap
                    );
                    let label = if r.long_frames + r.gaps > 0 {
                        egui::RichText::new(name).color(AMBER)
                    } else {
                        egui::RichText::new(name)
                    };
                    if ui
                        .selectable_label(key == self.selected, label)
                        .on_hover_text("最长帧 / 最大标记间隔")
                        .clicked()
                    {
                        self.selected = key;
                        self.event = 0;
                    }
                }
            });
        let (_, g, r) = *list.iter().find(|v| v.0 == self.selected)?;
        let p = &r.pacing;
        let id = &d.sources[source(&r.mode)?].id;
        ui.label(format!(
            "{} · {} · {}×{} · 上限 {} · {:.1} FPS",
            id, d.view, g.settings.0, g.settings.1, g.settings.2, r.fps
        ));
        ui.small(format!(
            "{} Hz · {} 条 · {} 帧 · 缺测 {} 帧 · 有焦点 {} 帧",
            p.refresh_hz.unwrap_or_default(),
            r.packets,
            p.frames,
            p.missing,
            p.focused
        ))
        .on_hover_text(&r.raw_sha256);
        for s in g.warnings.iter().chain(&r.warnings) {
            ui.colored_label(AMBER, s);
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.event, 0, "最长排队");
            if let Some(w) = &r.watch {
                ui.selectable_value(&mut self.event, 1, format!("第 {} 刻", w.tick));
            }
            for (i, e) in p.alerts.iter().enumerate() {
                let kind = if e.kind.as_deref() == Some("gap") {
                    "间隔"
                } else {
                    "长帧"
                };
                ui.selectable_value(&mut self.event, 2 + i, format!("{kind} t{}", e.tick));
            }
        });
        let e = match self.event {
            0 => &p.worst,
            1 => r.watch.as_ref()?,
            j => p.alerts.get(j - 2)?,
        };
        let frame = e.kind.as_deref() == Some("frame");
        if frame {
            ui.label(format!(
                "帧长 {} · 窗口合计 {} · 线程 CPU {} ms",
                ms(e.ms),
                ms(e.window_ms),
                ms(e.cpu_ms.filter(|v| *v >= 0.))
            ));
        } else {
            let interval = |k| e.intervals.as_ref().and_then(|m| m.get(k)).copied();
            ui.label(format!(
                "t{} · 处理间隔 {} · 排队 {} ms",
                e.tick,
                ms(e.ms),
                ms(e.queue_ms)
            ));
            ui.small(format!(
                "写出间隔 {} · 回调间隔 {} · 其中缺测 {} ms",
                ms(e.write_interval_ms.or_else(|| interval("writeMs"))),
                ms(e.network_interval_ms.or_else(|| interval("networkMs"))),
                ms(e.missing_ms)
            ));
            if !e.frames.is_empty() {
                ui.label(format!("排队与 {} 个长帧相交", e.frames.len()));
            }
            if let Some(ns) = &e.alive {
                ui.label(if ns.is_empty() {
                    "本刻缺少存活记录".into()
                } else {
                    format!("本刻在场记录 {ns:?}")
                });
            }
        }
        egui::Grid::new("pacing_detail")
            .num_columns(4)
            .show(ui, |ui| {
                for h in [
                    "阶段",
                    "中位",
                    "P95",
                    if frame { "本帧" } else { "与排队重合" },
                ] {
                    ui.strong(h);
                }
                ui.end_row();
                for (k, label) in KEYS {
                    let Some(stage) = p.stages.get(k) else {
                        ui.label(label);
                        ui.colored_label(AMBER, "缺测");
                        ui.label("—");
                        ui.label("—");
                        ui.end_row();
                        continue;
                    };
                    let focus = e.stage_ms.as_ref().map(|m| m[k]);
                    ui.label(label);
                    ui.monospace(ms(Some(stage.median)));
                    ui.monospace(ms(Some(stage.p95)))
                        .on_hover_text(format!("最高 {:.4} ms", stage.max));
                    ui.colored_label(
                        if focus.is_some_and(|v| v > 1. && v > stage.p95) {
                            AMBER
                        } else {
                            MINT
                        },
                        ms(focus),
                    );
                    ui.end_row();
                }
            });
        ui.small("单位 ms。中位与 P95 取本轮可用帧。交换调用包括等待，无法推算 GPU 耗时。");
        (e.tick >= 0 && r.mode != "blank" && ui.button("转到相应时刻").clicked())
            .then(|| (id.clone(), e.tick))
    }
}

#[test]
fn frame_receipts_and_guardrails() {
    let d = parse(SAMPLE).unwrap();
    assert!(!d.groups.is_empty());
    let mut v: serde_json::Value = serde_json::from_slice(SAMPLE).unwrap();
    let mut bad = v.clone();
    bad["groups"][0]["runs"][1]["rawSha256"] = bad["groups"][0]["runs"][0]["rawSha256"].clone();
    assert!(parse(&serde_json::to_vec(&bad).unwrap()).is_err());
    let mut bad = v.clone();
    bad["groups"][0]["warmup"]["pacing"]["worst"]["queueMs"] = serde_json::json!(99999.);
    assert!(parse(&serde_json::to_vec(&bad).unwrap()).is_err());
    v["counts"]["gaps"] = serde_json::json!(999999);
    assert!(parse(&serde_json::to_vec(&v).unwrap()).is_err());
}
