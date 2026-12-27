//! Read the portable report without booting Minecraft or parsing a JVM recording in Studio.
use super::{AMBER, DIM, MINT, Ui, egui, memory};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{fs::File, io::Read, path::PathBuf, sync::mpsc};

#[derive(Default)]
pub(super) struct Viewer {
    path: String,
    groups: Vec<Group>,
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
    stats: Stats,
    #[serde(rename = "peakHeapMiB")]
    heap: f64,
    gc_count: usize,
    gc_max: Option<f64>,
    gc_overlap: usize,
    max_gap: f64,
    max_queue: f64,
    incidents: Vec<Incident>,
    gaps: Vec<Gap>,
    modes: std::collections::BTreeMap<String, Stats>,
}
#[derive(Deserialize)]
struct Stats {
    seconds: f64,
    count: usize,
    p99: f64,
    worst: f64,
    over: [usize; 3],
}
#[derive(Deserialize)]
struct Incident {
    run: usize,
    tick: u32,
    ms: f64,
    mode: String,
    stage: String,
    #[serde(rename = "match")]
    evidence: String,
}
#[derive(Deserialize)]
struct Gap {
    run: usize,
    tick: u32,
    stage: String,
    intervals: Intervals,
}
#[derive(Deserialize)]
struct Intervals {
    #[serde(rename = "elapsedMs")]
    ms: f64,
}
fn mode(s: &str) -> &str {
    match s {
        "play" => "播放",
        "blank" => "空场",
        "local" => "本地重放",
        "receive" => "只收包",
        "record" => "录制",
        _ => "未知",
    }
}
impl Stats {
    fn valid(&self) -> bool {
        self.seconds > 0.
            && self.p99 > 0.
            && self.worst >= self.p99
            && self.count >= self.over[0]
            && self.over.windows(2).all(|w| w[0] >= w[1])
    }
}
fn parse(bytes: &[u8]) -> Result<Vec<Group>> {
    let r: Report = serde_json::from_slice(bytes)?;
    ensure!(
        r.schema == "client-jvm-1" && (1..=64).contains(&r.groups.len()),
        "请选择客户端 JVM 对照的 summary.json"
    );
    for g in &r.groups {
        ensure!(
            g.stats.valid()
                && g.label.len() <= 128
                && g.id.len() <= 64
                && g.heap >= 0.
                && g.gc_overlap <= g.incidents.len()
                && g.stats.over[0] == g.incidents.len()
                && g.max_gap >= 0.
                && g.max_queue >= 0.
                && g.gc_max.is_none_or(|v| v >= 0.)
                && !g.modes.is_empty()
                && g.modes.iter().all(|(k, s)| mode(k) != "未知" && s.valid())
                && g.modes
                    .values()
                    .try_fold(0usize, |t, s| t.checked_add(s.count))
                    == Some(g.stats.count)
                && g.incidents
                    .iter()
                    .all(|e| e.run > 0 && e.ms >= 50. && mode(&e.mode) != "未知")
                && g.gaps.iter().all(|e| e.run > 0 && e.intervals.ms >= 100.),
            "客户端诊断汇总与明细不一致"
        );
    }
    Ok(r.groups)
}
fn read(path: String) -> Result<Vec<Group>> {
    let path = if path.trim().is_empty() {
        memory::builtin("client67")?
    } else {
        PathBuf::from(path.trim().trim_matches('"'))
    };
    let f = File::open(path)?;
    ensure!(f.metadata()?.is_file(), "需要一份 summary.json");
    let mut b = Vec::new();
    const LIMIT: usize = 8 * 1024 * 1024;
    f.take((LIMIT + 1) as u64).read_to_end(&mut b)?;
    ensure!(b.len() <= LIMIT, "报告超过 8 MiB");
    parse(&b)
}
impl Viewer {
    pub(super) fn show(&mut self, ui: &mut Ui) {
        ui.label("历史实测 · 留空读取随附报告。不会改变当前作品或启动游戏。");
        if ui
            .add(egui::TextEdit::singleline(&mut self.path).hint_text("客户端 summary.json 路径"))
            .changed()
        {
            self.groups.clear();
            self.error = None;
            self.pending = None;
        }
        if ui
            .add_enabled(self.pending.is_none(), egui::Button::new("读取客户端对照"))
            .clicked()
        {
            self.error = None;
            self.groups.clear();
            let path = self.path.clone();
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(read(path));
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    match result {
                        Ok(groups) => self.groups = groups,
                        Err(e) => self.error = Some(e.to_string()),
                    }
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("读取中断".into());
                    self.pending = None;
                }
            }
        }
        if let Some(err) = &self.error {
            ui.colored_label(AMBER, err);
        }
        if !self.groups.is_empty() {
            ui.small("长帧 >50 ms，收包间隔 >100 ms。GC 覆盖至少半个长帧计为重合。");
        }
        for (i, g) in self.groups.iter().enumerate() {
            ui.push_id(i,|ui|{
                let s=&g.stats;
                let count=g.incidents.len();
                let gaps=g.gaps.len();
                let color=if count+gaps>0{AMBER}else{MINT};
                ui.colored_label(color,format!("{}  ·  长帧 {count}  ·  收包 {gaps}",g.label));
                ui.collapsing(format!("{} · 最长 {:.2} ms · P99 {:.2}",g.id,s.worst,s.p99),|ui|{
                    ui.small(format!("实测 {:.1} 秒，{} 帧\n超过 50 / 100 / 200 ms　{:?}",s.seconds,s.count,s.over));
                    ui.label(format!("GC 暂停 {} 次，最长 {}\n重合长帧 {} 次，堆峰值 {:.0} MiB",g.gc_count,g.gc_max.map_or_else(||"未观察到".to_string(),|v|format!("{v:.2} ms")),g.gc_overlap,g.heap));
                    ui.small(format!("收包最大 {:.2} ms · 队列最大 {:.2} ms",g.max_gap,g.max_queue));
                    for (key,x) in &g.modes{ui.small(format!("{}　{:.1} 秒，最长 {:.2} ms",mode(key),x.seconds,x.worst));}
                    for e in g.incidents.iter().take(12){
                        ui.colored_label(AMBER,format!("#{} {} T{} {:.2} ms\n{} · {}",e.run,mode(&e.mode),e.tick,e.ms,e.stage,e.evidence));
                    }
                    for e in g.gaps.iter().take(12){
                        ui.colored_label(AMBER,format!("#{} T{} 收包 {:.2} ms · {}",e.run,e.tick,e.intervals.ms,e.stage));
                    }
                    ui.colored_label(DIM,"每类最多列前 12 条。完整分段、预热和分配采样见报告同目录的 index.html。");
                });
            });
        }
    }
}

#[test]
fn client_summary_checks_incidents_and_mode_counts() -> Result<()> {
    let s = serde_json::json!({"seconds":16,"count":1800,"worst":53.1,"over":[1,0,0],"p99":10});
    let mut r = serde_json::json!({"schema":"client-jvm-1","groups":[{"label":"G1","id":"deng66","stats":s,"modes":{"play":s},
    "gcCount":0,"gcMax":null,"gcOverlap":0,"maxGap":63,"maxQueue":8,"peakHeapMiB":800,"gaps":[],
    "incidents":[{"mode":"play","tick":34,"ms":53.1,"stage":"其他","match":"无","run":1}]}]});
    parse(&serde_json::to_vec(&r)?)?;
    r["groups"][0]["stats"]["over"][0] = 0.into();
    assert!(parse(&serde_json::to_vec(&r)?).is_err());
    if let Ok(p) = std::env::var("MCFX_CLIENT_STUDY") {
        read(p)?;
    }
    Ok(())
}
