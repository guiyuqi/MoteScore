//! Optional, explicitly invoked adapter to the local 1.21.8 Observer workspace.
//! A profile is data. Never run code, follow paths or extract HTML from it.
mod cadence;
use anyhow::{Context, Result, ensure};
pub use cadence::{Cadence, MainPeaks, MainSample};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

pub const VIEWS: [(&str, &str); 7] = [
    ("wide", "广角"),
    ("top", "俯视"),
    ("far", "远景"),
    ("front", "正面"),
    ("side", "侧面"),
    ("detail", "近景"),
    ("outside", "范围外"),
];
#[derive(Deserialize)]
pub struct Pack {
    #[serde(default)]
    pub score: String,
    pub id: String,
    pub duration: usize,
    pub sha256: String,
}
#[derive(Deserialize)]
pub struct Settings {
    version: String,
    pub length: usize,
    pub shots: Vec<usize>,
    pub packs: Vec<Pack>,
    pub views: Vec<String>,
    pub runs: usize,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exact {
    pub peak: u32,
    pub peak_tick: usize,
    pub packets: u64,
    pub evictions: u64,
    pub last_alive: i32,
    pub remaining: u32,
    pub layers: BTreeMap<String, u32>,
}
#[derive(Deserialize)]
pub struct Timing {
    pub p95: f64,
}
#[derive(Deserialize)]
pub struct Perf {
    pub fps: f64,
    #[serde(rename = "frameMs")]
    pub frames: Timing,
    #[serde(rename = "livePeak")]
    pub live_peak: Option<u32>,
}
#[derive(Deserialize)]
pub struct BattleStats {
    #[serde(default)]
    pub flight: bool,
    #[serde(default)]
    pub chain: bool,
    #[serde(default)]
    pub skill: bool,
    pub shots: Option<u32>,
    pub arrived: Option<u32>,
    pub canceled: Option<u32>,
    pub zones: Option<u32>,
    pub ztests: Option<u32>,
    pub zhit: Option<u32>,
    pub zout: Option<u32>,
    pub zheight: Option<u32>,
    pub zrepeat: Option<u32>,
    pub ztrim: Option<u32>,
    pub zcall: Option<u32>,
    pub decisions: Option<Vec<u32>>,
    pub hooks: Option<u32>,
    pub cut: Option<u32>,
    pub signals: Option<u32>,
    pub children: Option<u32>,
    pub ended: Option<u32>,
    pub blocked: Option<u32>,
    pub skipped: Option<u32>,
    pub chpeak: Option<u32>,
    pub born: Option<u32>,
    pub impacts: Option<u32>,
    pub chlost: Option<u32>,
    pub starts: Option<u32>,
    pub instances: Option<u32>,
    pub rounds: Option<u32>,
    pub walls: Option<u32>,
    pub expired: Option<u32>,
    pub probes: Option<u32>,
    pub blocktest: Option<u32>,
    pub candidates: Option<u32>,
    pub dropped: Option<u32>,
    pub work: Option<u32>,
    pub peakops: Option<u32>,
    pub scans: Option<u32>,
    pub objects: Option<u32>,
    pub mode: String,
    pub max: u32,
    pub done: u32,
    pub events: u32,
    pub peak: u32,
    pub q0: u32,
    pub need: Option<u32>,
    pub shown: Option<u32>,
    pub miss: Option<u32>,
    pub culled: Option<u32>,
    pub contacts: Option<u32>,
    pub combos: Option<u32>,
    pub locked: Option<u32>,
    pub hits: Option<u32>,
    pub checks: Option<u32>,
    pub dodged: Option<u32>,
    pub lost: Option<u32>,
    pub tracking: Option<u32>,
    #[serde(default)]
    pub mspt: Vec<TickSample>,
}
#[derive(Deserialize)]
pub struct TickSample {
    #[serde(rename = "meanMs")]
    pub mean_ms: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerProbe {
    pub main: Option<MainPeaks>,
    pub max_write_ms: f64,
    pub max_heartbeat_ms: f64,
    pub max_loop_ms: f64,
    pub max_safepoint_ms: f64,
    pub max_gc_ms: f64,
    pub dropped: usize,
}
#[derive(Deserialize)]
pub struct Gap {
    pub main: Option<MainSample>,
    #[serde(rename = "ticksInFrame")]
    pub ticks_in_frame: Option<usize>,
    #[serde(rename = "completionGapMs")]
    pub completion_gap_ms: Option<f64>,
    #[serde(rename = "serverPauseMs")]
    pub server_pause_ms: Option<f64>,
    pub evidence: Option<Vec<String>>,
    pub tick: usize,
    pub stage: String,
    pub phase: String,
    pub intervals: BTreeMap<String, f64>,
    #[serde(rename = "catchUp")]
    pub catch_up: usize,
    pub frames: usize,
}
#[derive(Deserialize)]
pub struct SaveWindow {
    pub status: String,
    pub seconds: Option<f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LongFrame {
    pub tick: usize,
    pub ms: f64,
    pub parts: BTreeMap<String, f64>,
    pub stage: String,
    pub cpu_ms: f64,
    pub watchdog_ms: f64,
    pub host_ms: Option<f64>,
}
#[derive(Deserialize)]
pub struct FrameStats {
    pub p95: f64,
    pub p99: f64,
    pub p999: f64,
    pub low: f64,
    pub worst: f64,
    pub over: [usize; 3],
    pub incidents: Vec<LongFrame>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deployment {
    pub reloaded: bool,
    pub policy: String,
    pub reload_ms: Option<f64>,
    pub since_reload_ms: Option<f64>,
}
#[derive(Deserialize)]
pub struct ClockRound {
    pub deployment: Option<Deployment>,
    #[serde(rename = "serverProbe")]
    pub server_probe: Option<ServerProbe>,
    #[serde(rename = "clientFrames")]
    pub client_frames: Option<FrameStats>,
    pub window: Option<SaveWindow>,
    #[serde(rename = "maxSaveMs")]
    pub max_save_ms: Option<f64>,
    pub longest: BTreeMap<String, f64>,
    pub stalls: Vec<Gap>,
    pub server: bool,
    pub network: bool,
}
impl ClockRound {
    fn check_server(&self) -> Result<()> {
        if let Some(d) = &self.deployment {
            ensure!(
                matches!(d.policy.as_str(), "auto" | "reload" | "resident")
                    && [d.reload_ms, d.since_reload_ms]
                        .into_iter()
                        .flatten()
                        .all(|v| v.is_finite() && v >= 0.),
                "重载证据异常"
            );
        }
        if let Some(p) = &self.server_probe {
            ensure!(
                self.server
                    && p.main.as_ref().is_none_or(MainPeaks::valid)
                    && [
                        p.max_write_ms,
                        p.max_heartbeat_ms,
                        p.max_loop_ms,
                        p.max_safepoint_ms,
                        p.max_gc_ms
                    ]
                    .iter()
                    .all(|m| m.is_finite() && *m >= 0.),
                "服务端探针时间无效"
            );
        }
        for gap in &self.stalls {
            ensure!(
                gap.main.as_ref().is_none_or(MainSample::valid),
                "主线程耗时无效"
            );
            match (
                &self.server_probe,
                gap.completion_gap_ms,
                gap.server_pause_ms,
                &gap.evidence,
            ) {
                (None, None, None, None) => {}
                (Some(_), Some(span), Some(pause), Some(lines))
                    if span.is_finite()
                        && span >= 0.
                        && pause.is_finite()
                        && (0.0..=span + 0.002).contains(&pause)
                        && lines.len() <= 256
                        && lines
                            .iter()
                            .all(|line| line.len() <= 1024 && !line.contains(char::is_control)) => {
                }
                _ => anyhow::bail!("写入完成、暂停区间或证据记录不完整"),
            }
        }
        Ok(())
    }
}
#[derive(Deserialize)]
pub struct Row {
    #[serde(default)]
    pub clocks: Vec<ClockRound>,
    pub view: String,
    pub key: String,
    pub id: String,
    pub exact: Exact,
    pub perf: Option<Perf>,
    #[serde(default)]
    pub battle: Option<BattleStats>,
    #[serde(default, rename = "battleLive")]
    pub battle_live: Vec<BattleStats>,
    #[serde(skip)]
    pub ticks: Ticks,
}
#[derive(Deserialize)]
pub struct Sample {
    tick: usize,
    pub alive: u32,
    pub evicted: u32,
}
#[derive(Deserialize)]
pub struct Fence {
    tick: usize,
    pub packets: u32,
    pub requested: u32,
}
#[derive(Deserialize, Default)]
pub struct Ticks {
    pub samples: Vec<Sample>,
    pub fences: Vec<Fence>,
}
#[derive(Deserialize)]
pub struct Report {
    pub plan: Settings,
    pub rows: Vec<Row>,
    pub warnings: Vec<String>,
}
pub struct Profile {
    pub report: Report,
    archive: zip::ZipArchive<File>,
}
fn read(archive: &mut zip::ZipArchive<File>, path: &str, limit: u64) -> Result<Vec<u8>> {
    let item = archive
        .by_name(path)
        .with_context(|| format!("Observer 记录缺少 {path}"))?;
    let size = item.size();
    ensure!(size <= limit, "报告条目太大");
    let mut v = Vec::new();
    item.take(limit + 1).read_to_end(&mut v)?;
    ensure!(v.len() as u64 == size, "报告条目长度异常");
    Ok(v)
}
impl Profile {
    pub fn open(path: &Path) -> Result<Self> {
        let f = File::open(path)?;
        ensure!(f.metadata()?.len() <= 512 << 20, "实测报告超过 512 MiB");
        let mut archive = zip::ZipArchive::new(f).context("需要 Observer 的 profile.zip")?;
        let mut report: Report =
            serde_json::from_slice(&read(&mut archive, "summary.json", 1 << 20)?)?;
        let p = &report.plan;
        ensure!(
            p.version == "1.21.8"
                && (1..=2400).contains(&p.length)
                && p.runs <= 10
                && (1..=32).contains(&p.shots.len())
                && p.shots.iter().all(|&t| t < p.length)
                && p.shots.windows(2).all(|w| w[0] < w[1])
                && (1..=3).contains(&p.packs.len())
                && (1..=VIEWS.len()).contains(&p.views.len())
                && report.rows.len() == p.views.len() * p.packs.len(),
            "Observer 版本、时长或批次数量不符"
        );
        for (j, v) in p.views.iter().enumerate() {
            ensure!(
                VIEWS.iter().any(|(name, _)| name == v) && !p.views[..j].contains(v),
                "机位无效"
            );
            for (pack, key) in p.packs.iter().zip(["A", "B", "C"]) {
                let row = report
                    .rows
                    .iter_mut()
                    .find(|r| r.key == key && r.view == *v && r.id == pack.id)
                    .context("缺少对应机位或场景")?;
                ensure!(
                    (1..=p.length).contains(&pack.duration)
                        && pack.sha256.len() == 64
                        && pack.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                        && (p.runs > 0) == row.perf.is_some(),
                    "场景摘要或轮次不符"
                );
                ensure!(
                    row.clocks.is_empty() || row.clocks.len() == p.runs as usize,
                    "时钟轮次不符"
                );
                for round in &row.clocks {
                    round.check_server()?;
                    ensure!(
                        round
                            .client_frames
                            .as_ref()
                            .is_none_or(|stats| stats.over[0] == stats.incidents.len()
                                && stats
                                    .incidents
                                    .iter()
                                    .all(|s| s.tick < p.length && s.ms > 50.))
                            && round.longest.contains_key("elapsedMs")
                            && round.stalls.iter().all(|g| g.tick > 0
                                && g.tick < p.length
                                && g.intervals.get("elapsedMs").is_some_and(|v| *v > 0.)),
                        "时钟样本缺失或越界"
                    );
                }
                for b in row.battle.iter().chain(&row.battle_live) {
                    ensure!(
                        if let Some(hits) = b.contacts {
                            !b.flight
                                && b.starts == Some(b.done)
                                && b.max <= 12
                                && b.combos.is_some_and(|n| n <= hits)
                                && b.lost.is_some()
                                && b.hits.is_none()
                                && b.checks.is_none()
                                && b.walls.is_some()
                                && b.peakops.is_some()
                        } else if b.flight {
                            (!b.skill
                                || ([
                                    b.shots, b.arrived, b.canceled, b.zones, b.hooks, b.cut,
                                    b.signals,
                                ]
                                .iter()
                                .all(Option::is_some)
                                    && b.arrived
                                        .zip(b.canceled)
                                        .and_then(|(a, c)| a.checked_add(c))
                                        == b.shots
                                    && b.cut <= b.starts))
                                && (!b.chain
                                    || ([
                                        b.children, b.ended, b.blocked, b.skipped, b.chpeak,
                                        b.born, b.impacts, b.chlost,
                                    ]
                                    .iter()
                                    .all(Option::is_some)
                                        && b.children == b.ended
                                        && b.impacts.unwrap().saturating_add(b.chlost.unwrap())
                                            <= b.ended.unwrap()))
                                && [
                                    b.probes,
                                    b.blocktest,
                                    b.candidates,
                                    b.dropped,
                                    b.work,
                                    b.peakops,
                                    b.scans,
                                    b.objects,
                                ]
                                .iter()
                                .all(Option::is_some)
                                && [b.hits, b.walls, b.expired, b.lost]
                                    .into_iter()
                                    .try_fold(0u32, |v, x| v.checked_add(x?))
                                    == Some(b.events)
                                && b.starts == Some(b.done)
                                && b.done > 0
                                && b.instances
                                    .zip(b.rounds)
                                    .and_then(|(a, c)| a.checked_mul(c))
                                    == Some(b.done)
                        } else {
                            match (b.checks, b.hits, b.dodged, b.lost, b.tracking, b.locked) {
                                (None, None, None, None, None, None) => true,
                                (Some(c), Some(h), Some(d), Some(_), Some(_), Some(_)) => {
                                    h.checked_add(d) == Some(c)
                                }
                                _ => false,
                            }
                        },
                        "Observer 战斗、飞行或锚定计数缺失或不一致"
                    );
                    let counts = (b.need, b.shown, b.miss, b.culled);
                    ensure!(
                        match counts {
                            (None, None, None, None) => true,
                            (Some(need), Some(shown), Some(miss), Some(_)) =>
                                shown.checked_add(miss) == Some(need),
                            _ => false,
                        },
                        "Observer 预警计数缺失或不一致"
                    );
                }
                let base = format!("{key}/{v}/exact");
                for t in &p.shots {
                    let name = format!("{base}/{t:04}.png");
                    let size = archive.by_name(&name)?.size();
                    ensure!((1..=16 << 20).contains(&size), "实测截图大小异常");
                }
                let raw: Ticks = serde_json::from_slice(&read(
                    &mut archive,
                    &format!("{base}/raw.json"),
                    8 << 20,
                )?)?;
                let e = &row.exact;
                ensure!(
                    raw.samples.len() == p.length
                        && raw.fences.len() == p.length
                        && raw
                            .samples
                            .iter()
                            .zip(&raw.fences)
                            .enumerate()
                            .all(|(i, (s, f))| s.tick == i && f.tick == i)
                        && raw.samples.iter().map(|s| s.alive).max() == Some(e.peak)
                        && raw
                            .samples
                            .get(e.peak_tick)
                            .is_some_and(|s| s.alive == e.peak)
                        && raw
                            .samples
                            .iter()
                            .rposition(|s| s.alive != 0)
                            .map_or(-1, |i| i as i32)
                            == e.last_alive
                        && raw.samples.last().unwrap().alive == e.remaining
                        && raw
                            .samples
                            .iter()
                            .map(|s| u64::from(s.evicted))
                            .sum::<u64>()
                            == e.evictions
                        && raw.fences.iter().map(|f| u64::from(f.packets)).sum::<u64>()
                            == e.packets,
                    "实测逐刻数据与摘要不符"
                );
                row.ticks = raw;
            }
        }
        Ok(Self { report, archive })
    }
    pub fn frame(&mut self, index: usize, t: usize) -> Result<Vec<u8>> {
        let r = self.report.rows.get(index).context("没有此机位")?;
        ensure!(self.report.plan.shots.contains(&t), "没有此时刻的截图");
        read(
            &mut self.archive,
            &format!("{}/{}/exact/{t:04}.png", r.key, r.view),
            16 << 20,
        )
    }
    pub fn compare_skill(&mut self, plan: &crate::skill::Plan) -> Result<SkillAudit> {
        self.audit_skill(plan, None)
    }
    fn audit_skill(
        &mut self,
        plan: &crate::skill::Plan,
        trial: Option<(&crate::trial::Plan, crate::trial::Output)>,
    ) -> Result<SkillAudit> {
        let id = trial.map_or_else(|| plan.doc.id.clone(), |(t, m)| t.output_id(m));
        let pack = self
            .report
            .plan
            .packs
            .iter()
            .find(|p| p.id == id)
            .context("报告中没有当前技能")?;
        let duration = plan.period * plan.doc.training.rounds;
        ensure!(
            pack.duration == duration as usize
                && pack.sha256
                    == if let Some((trial, mode)) = trial {
                        trial.compile(&pack.score, mode)?.zip_sha256()?
                    } else {
                        plan.compile(&pack.score)?.zip_sha256()?
                    },
            "实测包与当前技能、素材或编译器不一致，请重新采集"
        );
        let sim = plan.simulate()?;
        let expected = sim.codes(plan.doc.training.rounds);
        let areas = plan
            .doc
            .tracks
            .iter()
            .any(|k| matches!(k.action, crate::skill::Action::Zone(_)));
        let mut audit = SkillAudit::default();
        for row in self.report.rows.iter().filter(|r| {
            r.id == id
                && r.key
                    == if self.report.plan.packs[0].sha256 == pack.sha256 {
                        "A"
                    } else {
                        "B"
                    }
        }) {
            for n in 0..=self.report.plan.runs {
                let phase = if n == 0 {
                    "exact".into()
                } else {
                    format!("live-{n}")
                };
                let path = format!("{}/{}/{phase}/raw.json", row.key, row.view);
                // Real-time frame samples can predate fence zero or skip ticks.
                // Only fences carry server ticks in both capture modes.
                #[derive(Deserialize)]
                struct Capture {
                    battle: Option<BattleStats>,
                    fences: Vec<Fence>,
                }
                let record: Capture =
                    serde_json::from_slice(&read(&mut self.archive, &path, 8 << 20)?)?;
                let rec = record.battle.context("缺少技能实测明细")?;
                ensure!(
                    rec.skill && record.fences.len() == self.report.plan.length,
                    "实测记录不完整"
                );
                let mode = format!(
                    "{} · {}",
                    row.view,
                    if n == 0 {
                        "精确".into()
                    } else {
                        format!("实时 {n}")
                    }
                );
                audit.runs += 1;
                for (name, value) in [
                    ("casts", rec.starts),
                    ("shots", rec.shots),
                    ("hits", rec.hits),
                    ("walls", rec.walls),
                    ("lost", rec.lost),
                    ("zones", rec.zones),
                    ("hooks", rec.hooks),
                    ("cut", rec.cut),
                    ("dropped_sites", rec.dropped),
                ] {
                    if sim.playback.stats[name].as_u64() != value.map(u64::from) {
                        audit.diff(None, format!("{mode} · {name} 计数不符"));
                    }
                }
                if areas {
                    let codes = rec
                        .decisions
                        .context("Observer 缺少受击明细，请升级工作区后重新采集")?;
                    ensure!(
                        rec.ztrim == Some(0)
                            && rec.zcall == Some(0)
                            && codes.len() <= 4096
                            && rec.ztests == Some(codes.len() as u32),
                        "实测区域明细截断、回调异常或条数不符"
                    );
                    for (v, count) in [rec.zout, rec.zheight, rec.zrepeat, rec.zhit]
                        .into_iter()
                        .enumerate()
                    {
                        ensure!(
                            count
                                == Some(codes.iter().filter(|c| **c % 4 == v as u32).count() as u32),
                            "区域计分板与逐项记录不符"
                        );
                    }
                    audit.decisions += codes.len();
                    audit.compare_codes(&mode, &expected, &codes);
                }
                for (t, f) in record.fences.iter().enumerate() {
                    let r = &sim.playback.rows[t % plan.period as usize];
                    let pair = if t < duration as usize {
                        (r.commands, r.requested)
                    } else {
                        (0, 0)
                    };
                    audit.ticks += 1;
                    if f.tick != t || (f.packets, f.requested) != pair {
                        audit.diff(
                            Some(t as u32),
                            format!(
                                "{mode} · {t} t 发包/请求量应为 {}/{}，实测 {}/{}",
                                pair.0, pair.1, f.packets, f.requested
                            ),
                        );
                    }
                }
            }
        }
        ensure!(audit.runs > 0, "报告缺少匹配的记录");
        Ok(audit)
    }
    pub fn matches(&self, hashes: &[String]) -> bool {
        self.report
            .plan
            .packs
            .iter()
            .map(|p| &p.sha256)
            .eq(hashes.iter())
    }
}

#[cfg(windows)]
fn wsl() -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new("wsl.exe");
    c.creation_flags(0x08000000);
    c
}
#[cfg(windows)]
fn convert(path: &str, flag: &str) -> Result<String> {
    let res = wsl().args(["--exec", "wslpath", flag, path]).output()?;
    ensure!(res.status.success(), "无法通过 WSL 映射路径 {path}");
    Ok(String::from_utf8(res.stdout)?.trim_end().to_owned())
}
#[cfg(windows)]
fn workspace_command(root: &str) -> Command {
    let mut cmd = wsl();
    cmd.args(["--cd", root, "--exec", "python3"]);
    cmd
}
#[cfg(not(windows))]
fn workspace_command(root: &str) -> Command {
    let mut cmd = Command::new("python3");
    cmd.current_dir(root);
    cmd
}
pub struct Request {
    pub workspace: String,
    pub views: Vec<String>,
    pub runs: u32,
    pub aim: f64,
    pub shots: Vec<u32>,
}
impl Request {
    pub fn capture(&self, inputs: &[PathBuf], out: &Path) -> Result<Profile> {
        self.capture_with_timing(inputs, out, false)
    }
    pub fn capture_with_timing(
        &self,
        inputs: &[PathBuf],
        out: &Path,
        timing: bool,
    ) -> Result<Profile> {
        self.capture_configured(inputs, out, timing, false)
    }
    pub fn capture_configured(
        &self,
        inputs: &[PathBuf],
        out: &Path,
        timing: bool,
        reload: bool,
    ) -> Result<Profile> {
        ensure!(
            self.workspace.starts_with('/')
                && (1..=3).contains(&inputs.len())
                && !self.views.is_empty()
                && self.views.iter().all(|v| VIEWS.iter().any(|(k, _)| k == v))
                && self.aim.is_finite()
                && self.runs <= 10,
            "请指定可信的 Linux 工作区绝对路径和有效机位"
        );
        ensure!(!out.try_exists()?, "报告文件已存在，请选择新路径");
        let mut cmd = workspace_command(&self.workspace);
        cmd.args(["mc-tools/mc.py", "server", "lab", "profile"]);
        let mut hashes = Vec::new();
        let mut middle = None;
        for (i, path) in inputs.iter().enumerate() {
            ensure!(fs::metadata(path)?.len() <= 256 << 20, "采样包过大");
            hashes.push(crate::pack::hash(&fs::read(path)?));
            let path = std::path::absolute(path)?;
            #[cfg(windows)]
            let path = convert(path.to_str().context("ZIP 路径无效")?, "-u")?;
            if inputs.len() == 3 && i == 1 {
                middle = Some(path);
            } else {
                cmd.arg(path);
            }
        }
        if let Some(path) = middle {
            cmd.arg("--middle").arg(path);
        }
        cmd.args([
            "--quiet-builds",
            "--avoid-save",
            "--views",
            &self.views.join(","),
            "--aim",
            &self.aim.to_string(),
            "--runs",
            &self.runs.to_string(),
        ]);
        if reload {
            cmd.args(["--deployment", "reload"]);
        }
        if timing {
            ensure!(self.runs > 0, "双端计时需要至少一轮实时播放");
            cmd.arg("--timing");
        }
        if !self.shots.is_empty() {
            cmd.args([
                "--ticks",
                &self
                    .shots
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
            ]);
        }
        let result = cmd
            .output()
            .context("无法启动本地 Observer，请检查工作区与 Python 3，Windows 需已配置 WSL")?;
        if !result.status.success() {
            let msg = String::from_utf8_lossy(&result.stderr);
            anyhow::bail!(
                "Observer 采集失败  {}",
                msg.lines()
                    .rev()
                    .find(|s| !s.trim().is_empty())
                    .unwrap_or("请确认客户端与专用服已就绪")
            );
        }
        let info: serde_json::Value =
            serde_json::from_slice(&result.stdout).context("Observer 返回格式不正确")?;
        let src = info["archive"].as_str().context("未生成 profile.zip")?;
        ensure!(
            src.starts_with('/') && src.ends_with("/profile.zip"),
            "报告路径无效"
        );
        #[cfg(windows)]
        let src = convert(src, "-w")?;
        let mut file = File::open(src).context("无法读取 Observer 报告")?;
        ensure!(file.metadata()?.len() <= 512 << 20, "报告文件超过 512 MiB");
        let mut dest = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out)?;
        std::io::copy(&mut file, &mut dest)?;
        drop(dest);
        let profile = Profile::open(out)?;
        ensure!(
            profile.matches(&hashes)
                && profile.report.plan.views == self.views
                && profile.report.plan.runs == self.runs as usize,
            "报告与本次采样包、机位或轮次不符"
        );
        Ok(profile)
    }
}

#[derive(Default, Debug, serde::Serialize)]
pub struct SkillAudit {
    pub runs: usize,
    pub ticks: usize,
    pub decisions: usize,
    pub notifications: usize,
    pub differences: usize,
    pub first: Option<(Option<u32>, String)>,
}
impl SkillAudit {
    fn diff(&mut self, t: Option<u32>, message: String) {
        self.differences += 1;
        if self
            .first
            .as_ref()
            .is_none_or(|(prior, _)| t.is_some() && (prior.is_none() || t < *prior))
        {
            self.first = Some((t, message));
        }
    }
    pub fn compare_codes(&mut self, mode: &str, expected: &[u32], actual: &[u32]) {
        let mut delta = BTreeMap::new();
        for &c in expected {
            *delta.entry(c).or_insert(0i32) += 1;
        }
        for &c in actual {
            *delta.entry(c).or_insert(0i32) -= 1;
        }
        for (c, n) in delta {
            if n != 0 {
                let what = if n > 0 {
                    "实测缺少"
                } else {
                    "实测多出"
                };
                self.diff(
                    Some(c / 49152),
                    format!(
                        "{mode} · {what} {} ×{}",
                        crate::skill::Decision::describe(c),
                        n.unsigned_abs()
                    ),
                );
            }
        }
    }
    pub fn summary(&self) -> String {
        let result = if let Some((_, msg)) = &self.first {
            format!("{} 处差异 · 首项 {msg}", self.differences)
        } else {
            "全部一致".into()
        };
        format!(
            "{} 次回放 · {} 刻 · {} 条判定\n{result}",
            self.runs, self.ticks, self.decisions
        )
    }
}

impl Profile {
    pub fn compare_accord(&mut self, plan: &crate::accord::Plan) -> Result<SkillAudit> {
        self.audit_accord(plan, None)
    }
    fn audit_accord(
        &mut self,
        plan: &crate::accord::Plan,
        trial: Option<(&crate::trial::Plan, crate::trial::Output)>,
    ) -> Result<SkillAudit> {
        let id = trial.map_or_else(|| plan.doc.id.clone(), |(t, m)| t.output_id(m));
        #[derive(Deserialize)]
        struct Member {
            id: String,
            ticks: Vec<u32>,
            decisions: Vec<u32>,
            #[serde(flatten)]
            fields: BTreeMap<String, serde_json::Value>,
        }
        #[derive(Deserialize)]
        struct Battle {
            members: Vec<Member>,
        }
        #[derive(Deserialize)]
        struct Capture {
            fences: Vec<Fence>,
            battle: Battle,
        }
        let p = &self.report.plan;
        let (index, pack) = p
            .packs
            .iter()
            .enumerate()
            .find(|(_, k)| k.id == id)
            .context("没有当前联合工程的记录")?;
        ensure!(
            pack.duration == plan.duration as usize
                && pack.sha256
                    == if let Some((trial, mode)) = trial {
                        trial.compile(&pack.score, mode)?.zip_sha256()?
                    } else {
                        plan.compile(&pack.score)?.zip_sha256()?
                    },
            "联合包与预演不一致，请重新采集"
        );
        let sim = plan.simulate();
        let mut audit = SkillAudit::default();
        for row in self
            .report
            .rows
            .iter()
            .filter(|r| r.id == pack.id && r.key == ["A", "B", "C"][index])
        {
            for n in 0..=p.runs {
                let phase = if n == 0 {
                    "exact".into()
                } else {
                    format!("live-{n}")
                };
                let mode = format!("{} · {phase}", row.view);
                let path = format!("{}/{}/{phase}/raw.json", row.key, row.view);
                let record: Capture =
                    serde_json::from_slice(&read(&mut self.archive, &path, 8 << 20)?)?;
                ensure!(
                    record.fences.len() == p.length
                        && record.battle.members.len() == plan.lanes.len(),
                    "联合采集不完整"
                );
                audit.runs += 1;
                for (t, f) in record.fences.iter().enumerate() {
                    audit.ticks += 1;
                    let pair = sim
                        .playback
                        .rows
                        .get(t)
                        .map_or((0, 0), |r| (r.commands, r.requested));
                    if f.tick != t || (f.packets, f.requested) != pair {
                        audit.diff(
                            Some(t as u32),
                            format!(
                                "{mode} · {t} t 发包/请求应为 {}/{}，实测 {}/{}",
                                pair.0, pair.1, f.packets, f.requested
                            ),
                        );
                    }
                }
                for (i, (r, l)) in record
                    .battle
                    .members
                    .into_iter()
                    .zip(&plan.lanes)
                    .enumerate()
                {
                    ensure!(
                        r.id == l.cue.id && r.ticks.len() == pack.duration,
                        "片段身份或逐刻明细不符"
                    );
                    let name = format!("{mode} · {}", r.id);
                    let field = |k: &str| r.fields.get(k).and_then(|v| v.as_u64());
                    if field("begin") != Some(l.start as u64) {
                        audit.diff(Some(l.start), format!("{name} · 起始刻不符"));
                    }
                    for (key, local) in [
                        ("starts", "casts"),
                        ("done", "casts"),
                        ("hits", "hits"),
                        ("shots", "shots"),
                        ("walls", "walls"),
                        ("lost", "lost"),
                        ("cut", "cut"),
                        ("zones", "zones"),
                        ("hooks", "hooks"),
                        ("dropped", "dropped_sites"),
                    ] {
                        if field(key) != l.run.playback.stats[local].as_u64() {
                            audit.diff(None, format!("{name} · {key} 计数不符"));
                        }
                    }
                    for (t, value) in r.ticks.into_iter().enumerate() {
                        let c = &sim.ticks[t].lanes[i];
                        if (c.commands, c.requests) != (value / 262145, value % 262145) {
                            audit.diff(
                                Some(t as u32),
                                format!(
                                    "{name} · {t} t 分配应为 {}/{}，实测 {}/{}",
                                    c.commands,
                                    c.requests,
                                    value / 262145,
                                    value % 262145
                                ),
                            );
                        }
                    }
                    ensure!(
                        field("short") == Some(0)
                            && field("ztrim") == Some(0)
                            && field("zcall") == Some(0)
                            && r.decisions.len() <= 4096
                            && field("ztests") == Some(r.decisions.len() as u64)
                            && r.decisions.iter().all(|&v| v / 49152 < l.end - l.start),
                        "判定明细异常或发生保底丢失"
                    );
                    for (v, k) in ["zout", "zheight", "zrepeat", "zhit"].iter().enumerate() {
                        ensure!(
                            field(k)
                                == Some(r.decisions.iter().filter(|c| **c % 4 == v as u32).count()
                                    as u64),
                            "判定计数不符"
                        );
                    }
                    audit.decisions += r.decisions.len();
                    let global = |codes: Vec<u32>| {
                        codes
                            .into_iter()
                            .map(|c| c + l.start * 49152)
                            .collect::<Vec<_>>()
                    };
                    audit.compare_codes(
                        &name,
                        &global(l.run.codes(l.plan.doc.training.rounds)),
                        &global(r.decisions),
                    );
                }
            }
        }
        ensure!(audit.runs > 0, "没有匹配的联合记录");
        Ok(audit)
    }
}

impl Profile {
    pub fn compare_melee(&mut self, p: &crate::melee::Plan) -> Result<SkillAudit> {
        #[derive(Deserialize)]
        struct Capture {
            fences: Vec<Fence>,
            battle: serde_json::Value,
        }
        let spec = &self.report.plan;
        let (idx, pack) = spec
            .packs
            .iter()
            .enumerate()
            .find(|(_, m)| m.id == p.doc.id)
            .context("当前录像未在此报告采集")?;
        let r = p.simulate()?;
        ensure!(
            pack.duration == r.ticks.len()
                && pack.sha256 == p.compile(&pack.score)?.zip_sha256()?,
            "战斗包与当前录制、编译器不一致"
        );
        let (events, costs) = r.codes();
        let mut audit = SkillAudit::default();
        for row in self
            .report
            .rows
            .iter()
            .filter(|v| v.key == ["A", "B", "C"][idx] && v.id == p.doc.id)
        {
            for n in 0..=spec.runs {
                let phase = if n == 0 {
                    "exact".to_owned()
                } else {
                    format!("live-{n}")
                };
                let name = format!("{} {phase}", row.view);
                let path = format!("{}/{}/{phase}/raw.json", row.key, row.view);
                let rec: Capture =
                    serde_json::from_slice(&read(&mut self.archive, &path, 8 << 20)?)?;
                ensure!(rec.fences.len() == spec.length, "逐刻实测记录不完整");
                audit.runs += 1;
                for (t, f) in rec.fences.iter().enumerate() {
                    let pair = r
                        .playback
                        .rows
                        .get(t)
                        .map_or((0, 0), |v| (v.commands, v.requested));
                    audit.ticks += 1;
                    if f.tick != t || (f.packets, f.requested) != pair {
                        audit.diff(
                            Some(t as u32),
                            format!(
                                "{name} · {t} t 客户端应收 {}/{}，实收 {}/{}",
                                pair.0, pair.1, f.packets, f.requested
                            ),
                        );
                    }
                }
                let b = rec.battle;
                for (what, key, expected) in [
                    ("事件", "eventTrace", &events),
                    ("实例分配", "slotTrace", &costs),
                ] {
                    let data: Vec<u32> = serde_json::from_value(b[key].clone())?;
                    ensure!(
                        data.len() <= 20000
                            && data.iter().all(|v| (*v / 1_000_000) < pack.duration as u32),
                        "战斗记录越界"
                    );
                    if key == "eventTrace" {
                        audit.decisions += data.len();
                    }
                    let mut delta = BTreeMap::<u32, i32>::new();
                    for v in expected {
                        *delta.entry(*v).or_default() += 1;
                    }
                    for v in data {
                        *delta.entry(v).or_default() -= 1;
                    }
                    for (v, count) in delta {
                        if count != 0 {
                            let t = v / 1_000_000;
                            let code = v % 1_000_000;
                            let info = if key == "eventTrace" {
                                format!(
                                    "施法 #{} 目标 {} {}",
                                    code / 2048,
                                    code % 2048 / 32,
                                    crate::melee::EVENTS
                                        .get((code % 32) as usize)
                                        .unwrap_or(&"未知")
                                )
                            } else {
                                format!(
                                    "槽 {} 命令 {} 请求 {}",
                                    code / 65536,
                                    code % 65536 / 256,
                                    code % 256
                                )
                            };
                            audit.diff(
                                Some(t),
                                format!(
                                    "{name} · {t} t {what} {info} {} {} 项",
                                    if count > 0 { "缺少" } else { "多出" },
                                    count.unsigned_abs()
                                ),
                            );
                        }
                    }
                }
                for (key, metric) in [
                    ("starts", "casts"),
                    ("done", "done"),
                    ("events", "events"),
                    ("total", "particle_commands"),
                    ("max", "instances"),
                    ("missing", "missing"),
                    ("peak", "peak_sites"),
                    ("maxreq", "peak_requested"),
                    ("combos", "combos"),
                    ("contacts", "hits"),
                    ("walls", "walls"),
                    ("rejected", "rejected"),
                ] {
                    if b[key] != r.playback.stats[metric] {
                        audit.diff(None, format!("{name} · {metric} 计数不符"));
                    }
                }
            }
        }
        ensure!(audit.runs > 0, "没有匹配的采集轮次");
        Ok(audit)
    }
    fn compare_field(&mut self, p: &crate::trial::Plan) -> Result<SkillAudit> {
        #[derive(Deserialize)]
        struct Capture {
            fences: Vec<Fence>,
            battle: serde_json::Value,
        }
        let spec = &self.report.plan;
        let (idx, pack) = spec
            .packs
            .iter()
            .enumerate()
            .find(|(_, m)| m.id == p.doc.id)
            .context("当前录像未在此报告采集")?;
        let r = p.score.simulate();
        let log = p.battle.as_ref().context("没有战场记录")?;
        ensure!(
            pack.duration == r.ticks.len()
                && pack.sha256
                    == p.compile(&pack.score, crate::trial::Output::Practice)?
                        .zip_sha256()?,
            "战斗包与当前录制、编译器不一致"
        );

        let mut audit = SkillAudit::default();
        for row in self
            .report
            .rows
            .iter()
            .filter(|v| v.key == ["A", "B", "C"][idx] && v.id == p.doc.id)
        {
            for n in 0..=spec.runs {
                let phase = if n == 0 {
                    "exact".to_owned()
                } else {
                    format!("live-{n}")
                };
                let name = format!("{} {phase}", row.view);
                let path = format!("{}/{}/{phase}/raw.json", row.key, row.view);
                let rec: Capture =
                    serde_json::from_slice(&read(&mut self.archive, &path, 8 << 20)?)?;
                ensure!(rec.fences.len() == spec.length, "逐刻实测记录不完整");
                audit.runs += 1;
                for (t, f) in rec.fences.iter().enumerate() {
                    let pair = r
                        .playback
                        .rows
                        .get(t)
                        .map_or((0, 0), |v| (v.commands, v.requested));
                    audit.ticks += 1;
                    if f.tick != t || (f.packets, f.requested) != pair {
                        audit.diff(
                            Some(t as u32),
                            format!(
                                "{name} · {t} t 客户端应收 {}/{}，实收 {}/{}",
                                pair.0, pair.1, f.packets, f.requested
                            ),
                        );
                    }
                }
                let b = rec.battle;
                for (what, key, expected) in [
                    ("施法 / 状态", "eventTrace", &log.events),
                    ("轨道 / 判定", "slotTrace", &log.trace),
                ] {
                    let data: Vec<u32> = serde_json::from_value(b[key].clone())?;
                    ensure!(
                        data.len() <= 20000
                            && data.iter().all(|v| (*v / 1_000_000) < pack.duration as u32),
                        "战斗记录越界"
                    );
                    if key == "slotTrace" {
                        let decisions = data.iter().filter(|v| **v % 10000 >= 500).count();
                        audit.decisions += decisions;
                        audit.notifications += data.len() - decisions;
                    } else {
                        audit.notifications += data.len();
                    }
                    let mut delta = BTreeMap::<u32, i32>::new();
                    for v in expected {
                        *delta.entry(*v).or_default() += 1;
                    }
                    for v in data {
                        *delta.entry(v).or_default() -= 1;
                    }
                    for (v, count) in delta {
                        if count != 0 {
                            let t = v / 1_000_000;
                            let code = v % 1_000_000;
                            let info =
                                format!("输入 #{} · 编码 {}", code / 10000 + 1, code % 10000);
                            audit.diff(
                                Some(t),
                                format!(
                                    "{name} · {t} t {what} {info} {} {} 项",
                                    if count > 0 { "缺少" } else { "多出" },
                                    count.unsigned_abs()
                                ),
                            );
                        }
                    }
                }
                if let Some(w) = r.playback.stats.get("warnings") {
                    for (key, property) in [
                        ("wedge", "visible"),
                        ("wsent", "sent"),
                        ("wclip", "clipped"),
                        ("wspill", "missed"),
                    ] {
                        if b[key] != w[property] {
                            audit.diff(
                                None,
                                format!("{name} · 预警 {key} 应为 {} 实测 {}", w[property], b[key]),
                            );
                        }
                    }
                }
                for (key, expected) in [
                    ("starts", log.accepted.len()),
                    ("done", log.accepted.len()),
                    ("max", log.peak),
                    (
                        "total",
                        r.playback.stats["particle_commands"].as_u64().unwrap() as usize,
                    ),
                    (
                        "peak",
                        r.playback.stats["peak_sites"].as_u64().unwrap() as usize,
                    ),
                    (
                        "maxreq",
                        r.playback.stats["peak_requested"].as_u64().unwrap() as usize,
                    ),
                ] {
                    if b[key].as_u64() != Some(expected as u64) {
                        audit.diff(
                            None,
                            format!("{name} · {key} 应为 {expected} 实测 {}", b[key]),
                        );
                    }
                }
            }
        }
        ensure!(audit.runs > 0, "没有匹配的采集轮次");
        Ok(audit)
    }
}

impl Profile {
    pub fn compare_trial(
        &mut self,
        trial: &crate::trial::Plan,
        mode: crate::trial::Output,
    ) -> Result<SkillAudit> {
        use crate::trial::{Output, events};
        ensure!(
            mode != Output::Game,
            "正式技能包无排练时钟，请用实战排练包采集"
        );
        if trial.battle.is_some() {
            ensure!(mode == Output::Practice, "战场请使用实战排练");
            return self.compare_field(trial);
        }
        let mut audit = if mode == Output::Solo {
            self.audit_skill(&trial.score.lanes[0].plan, Some((trial, mode)))?
        } else {
            self.audit_accord(&trial.score, Some((trial, mode)))?
        };
        #[derive(Deserialize)]
        struct Capture {
            battle: Log,
        }
        #[derive(Deserialize)]
        struct Log {
            #[serde(rename = "signalsByLane")]
            signals: Vec<Vec<u32>>,
        }
        let id = trial.output_id(mode);
        let index = self
            .report
            .plan
            .packs
            .iter()
            .position(|v| v.id == id)
            .unwrap();
        for row in self
            .report
            .rows
            .iter()
            .filter(|r| r.id == id && r.key == ["A", "B", "C"][index])
        {
            for n in 0..=self.report.plan.runs {
                let phase = if n == 0 {
                    "exact".into()
                } else {
                    format!("live-{n}")
                };
                let path = format!("{}/{}/{phase}/raw.json", row.key, row.view);
                let rec: Capture =
                    serde_json::from_slice(&read(&mut self.archive, &path, 8 << 20)?)?;
                ensure!(
                    rec.battle.signals.len() == trial.score.lanes.len(),
                    "施法明细数量不符"
                );
                for (l, mut got) in trial.score.lanes.iter().zip(rec.battle.signals) {
                    ensure!(
                        got.len() <= 4096 && got.iter().all(|v| v / 512 < l.end - l.start),
                        "事件明细越界"
                    );
                    got.sort_unstable();
                    let expected = events(l);
                    audit.notifications += got.len();
                    let mut counts = BTreeMap::new();
                    for c in expected {
                        *counts.entry(c).or_insert(0i32) += 1;
                    }
                    for c in got {
                        *counts.entry(c).or_default() -= 1;
                    }
                    for (c, d) in counts.into_iter().filter(|(_, n)| *n != 0) {
                        audit.diff(
                            Some(l.start + c / 512),
                            format!(
                                "{} {phase} · {} 轨道 {} 事件 {} 次数差 {d}",
                                row.view,
                                l.cue.id,
                                c % 512 / 8,
                                c % 8
                            ),
                        );
                    }
                }
            }
        }
        Ok(audit)
    }
}

#[derive(Deserialize, Debug)]
pub struct Terrain {
    pub format: String,
    pub minecraft_version: String,
    pub world: String,
    pub count: usize,
    pub boxes: Vec<crate::trial::space::Obstacle>,
    pub region: BTreeMap<String, i32>,
}
impl Terrain {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 128 * 1024, "场地文件超过 128 KiB");
        let d: Self = serde_json::from_slice(bytes)?;
        ensure!(
            d.format == "mcfx-terrain"
                && d.minecraft_version == "1.21.8"
                && d.boxes.len() <= 128
                && d.boxes.iter().all(|b| b.valid() && b.solid),
            "需要 1.21.8 的有效场地快照"
        );
        let mut volume = 0;
        for (i, b) in d.boxes.iter().enumerate() {
            ensure!(
                d.boxes[..i]
                    .iter()
                    .all(|a| (0..3).any(|j| a.min[j] >= b.max[j] || b.min[j] >= a.max[j])),
                "场地快照含重叠方块"
            );
            volume += (0..3)
                .map(|j| (b.max[j] - b.min[j]) as usize)
                .product::<usize>();
        }
        ensure!(volume == d.count && volume <= 131072, "场地方块数不一致");
        Ok(d)
    }
    pub fn capture(workspace: &str, coords: [i32; 6]) -> Result<Self> {
        Self::scan(workspace, coords, false)
    }
    pub fn scan(workspace: &str, coords: [i32; 6], local_world: bool) -> Result<Self> {
        ensure!(
            workspace.starts_with('/'),
            "请在本机工作区填写 Linux 绝对路径"
        );
        let mut cmd = workspace_command(workspace);
        cmd.args(["mc-tools/mc.py", "server", "lab", "terrain", "--region"])
            .args(coords.map(|v| v.to_string()));
        if local_world {
            cmd.arg("--local-world");
        }
        let res = cmd.output()?;
        ensure!(
            res.status.success(),
            "采集失败   {}",
            String::from_utf8_lossy(&res.stderr)
                .lines()
                .next_back()
                .unwrap_or("请检查 Observer 模组和机位附近的区块")
        );
        let map = Self::parse(&res.stdout)?;
        for (key, n) in ["x", "y", "z", "radius", "below", "above"]
            .into_iter()
            .zip(coords)
        {
            ensure!(map.region.get(key) == Some(&n), "采集范围与请求不符");
        }
        Ok(map)
    }
}

#[cfg(test)]
mod server_probe_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn evidence_is_optional_but_consistent() {
        let mut round = json!({"longest":{"elapsedMs":102.},"stalls":[{
            "tick":10,"stage":"播放","phase":"服务端","intervals":{"elapsedMs":102.},
            "catchUp":2,"frames":1
        }],"server":true,"network":true});
        let check = |v: &serde_json::Value| {
            serde_json::from_value::<ClockRound>(v.clone())
                .unwrap()
                .check_server()
        };
        check(&round).unwrap();
        round["serverProbe"] = json!({"maxWriteMs":0.4,"maxHeartbeatMs":61.,"maxLoopMs":0.8,
            "maxSafepointMs":55.,"maxGcMs":51.,"dropped":0});
        assert!(check(&round).is_err());
        round["stalls"][0]["serverPauseMs"] = json!(55.);
        round["stalls"][0]["completionGapMs"] = json!(101.);
        round["stalls"][0]["evidence"] = json!(["安全点重叠"]);
        check(&round).unwrap();
        round["deployment"] = json!({"reloaded":false,"policy":"resident","sinceReloadMs":20750.});
        round["serverProbe"]["main"] = json!({"maxCpuMs":1.,"maxTicksPerFrame":4,"runQueueMs":18.});
        round["stalls"][0]["main"] = json!({"tickMs":56.,"cpuMs":1.,"particleMs":0.,"commands":0});
        check(&round).unwrap();
        round["stalls"][0]["main"]["cpuMs"] = json!(-5.);
        assert!(check(&round).is_err());
        round["stalls"][0]["main"]["cpuMs"] = json!(1.);
        round["deployment"]["sinceReloadMs"] = json!(-3.);
        assert!(check(&round).is_err());
        round["deployment"]["sinceReloadMs"] = json!(0.);
        round["stalls"][0]["serverPauseMs"] = json!(120.);
        assert!(check(&round).is_err());
        round["stalls"][0]["serverPauseMs"] = json!(0.);
        round["serverProbe"]["maxGcMs"] = json!(-0.1);
        assert!(check(&round).is_err());
    }
    #[test]
    fn server_probe_archives() -> Result<()> {
        if let Some(list) = std::env::var_os("MCFX_SERVER_PROFILES") {
            for path in std::env::split_paths(&list) {
                let profile = Profile::open(&path)?;
                for r in &profile.report.rows {
                    ensure!(
                        !r.clocks.is_empty()
                            && r.clocks.iter().all(|v| v
                                .server_probe
                                .as_ref()
                                .is_some_and(|p| p.dropped == 0 && p.max_heartbeat_ms > 0.)),
                        "缺少服务端探针或丢失记录 {}",
                        path.display()
                    );
                }
            }
        }
        Ok(())
    }
}
