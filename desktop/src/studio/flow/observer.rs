//! Studio keeps editable data separate from immutable local Observer captures.
use super::*;
use mcfx::observer::{Profile, Request, VIEWS};
use std::io::Cursor;
const MODES: [&str; 4] = [
    "当前场景",
    "当前 / 智能方案",
    "无分段 / 当前",
    "当前 / 智能分段",
];
const COLORS: [Color32; 3] = [MINT, AMBER, Color32::from_rgb(161, 172, 255)];
struct Snapshot {
    source: Scene,
    dependencies: Value,
    candidate: Option<Scene>,
    caption: String,
}
impl Snapshot {
    fn current(&self, doc: &Scene, lib: &Library) -> bool {
        self.source == *doc && self.dependencies == doc.dependencies(lib)
    }
}
struct Capture {
    path: PathBuf,
    profile: Profile,
    snapshot: Option<Snapshot>,
    textures: Vec<(usize, usize, egui::TextureHandle)>,
}
impl Capture {
    fn read(path: PathBuf) -> Result<Self> {
        Ok(Self {
            profile: Profile::open(&path)?,
            path,
            snapshot: None,
            textures: vec![],
        })
    }
    fn run(
        doc: Scene,
        lib: Library,
        mode: usize,
        root: PathBuf,
        req: Request,
        timing: bool,
        reload: bool,
    ) -> Result<Self> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis();
        let allowance = req.shots.len() as u64
            * req.views.len() as u64
            * u64::from(req.runs)
            * if mode == 0 { 1 } else { 2 };
        recovery::reserve(&root, 128 + allowance)?;
        let dir = root.join("observer").join(stamp.to_string());
        fs::create_dir_all(dir.parent().unwrap())?;
        fs::create_dir(&dir)?;
        let mut a = doc.clone();
        let mut candidate = None;
        let b = match mode {
            1 | 3 => {
                let result = if mode == 3 {
                    Plan::segmented(&doc, &lib)?
                } else {
                    Plan::compute(&doc, &lib)?
                }
                .result;
                ensure!(result != doc, "智能排布与当前场景一致，请改为采集单个场景");
                candidate = Some(result.clone());
                Some(result)
            }
            2 => {
                for c in &mut a.clips {
                    c.quality_keys.clear();
                }
                ensure!(a != doc, "此场景没有分段画质节点");
                Some(doc.clone())
            }
            _ => None,
        };
        let inputs = [Some(&a), b.as_ref()]
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, d)| {
                let path = dir.join(if i == 0 { "A.zip" } else { "B.zip" });
                let ns = if d.id == "resonance" {
                    "fxres"
                } else {
                    "fxwatch"
                };
                d.compile(&lib, ns)?.write_zip(&path, false)?;
                Ok(path)
            })
            .collect::<Result<Vec<_>>>()?;
        let path = dir.join("profile.zip");
        let profile = req.capture_configured(&inputs, &path, timing, reload)?;
        let snapshot = Snapshot {
            dependencies: doc.dependencies(&lib),
            source: doc,
            candidate,
            caption: MODES[mode].into(),
        };
        Ok(Self {
            path,
            profile,
            snapshot: Some(snapshot),
            textures: vec![],
        })
    }
    fn texture(
        &mut self,
        ctx: &egui::Context,
        row: usize,
        t: usize,
    ) -> Result<egui::TextureHandle> {
        if let Some((_, _, tex)) = self.textures.iter().find(|(i, k, _)| *i == row && *k == t) {
            return Ok(tex.clone());
        }
        let mut decoder = png::Decoder::new(Cursor::new(self.profile.frame(row, t)?));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        decoder.set_limits(png::Limits { bytes: 48 << 20 });
        let mut reader = decoder.read_info()?;
        let info = reader.info();
        ensure!(info.width <= 4096 && info.height <= 4096, "截图尺寸过大");
        let mut buf = vec![0; reader.output_buffer_size().context("无效的 PNG 尺寸")?];
        let frame = reader.next_frame(&mut buf)?;
        let pixels = &buf[..frame.buffer_size()];
        let size = [frame.width as usize, frame.height as usize];
        let image = match frame.color_type {
            png::ColorType::Rgb => egui::ColorImage::from_rgb(size, pixels),
            png::ColorType::Rgba => egui::ColorImage::from_rgba_unmultiplied(size, pixels),
            _ => anyhow::bail!("需要 RGB 或 RGBA 实机截图"),
        };
        let tex = ctx.load_texture(
            format!("observer-{row}-{t}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        // Keep all columns for the current view resident when comparing three packs.
        if self.textures.len() >= self.profile.report.plan.packs.len() {
            drop(self.textures.remove(0));
        }
        self.textures.push((row, t, tex.clone()));
        Ok(tex)
    }
}
pub(super) struct Observer {
    pub open: bool,
    expanded: Option<(egui::TextureHandle, usize)>,
    workspace: String,
    path: String,
    mode: usize,
    pub aim: f64,
    selected: [bool; 7],
    runs: u32,
    timing: bool,
    reload: bool,
    pending: Option<mpsc::Receiver<Result<Capture>>>,
    last: Option<Capture>,
    started: Instant,
    view: usize,
    tick: usize,
}
pub(super) fn workspace(root: &Path) -> String {
    std::env::var("MCFX_WORKSPACE")
        .ok()
        .or_else(|| fs::read_to_string(root.join("observer-workspace.txt")).ok())
        .or_else(|| {
            std::env::current_dir()
                .ok()?
                .ancestors()
                .find(|p| p.join("mc-tools/mc.py").is_file())
                .map(|p| p.display().to_string())
        })
        .unwrap_or_default()
        .trim()
        .to_owned()
}
fn shots(doc: &Scene, tick: u32) -> Vec<u32> {
    if !doc.runtime.empty()
        && let Ok(trace) = doc.runtime.trace(doc, doc.runtime.selected())
    {
        let end = trace.len() as u32 - 1;
        let mut times = std::collections::BTreeSet::from([
            0,
            end / 4,
            end / 2,
            end * 3 / 4,
            end,
            end + 50,
            end + 100,
        ]);
        for c in &trace {
            if times.len() >= 32 {
                break;
            }
            if c.pos == tick
                || doc.runtime.stages.iter().any(|s| s.start == c.pos)
                || doc.runtime.hooks.iter().any(|h| h.at(doc) == Some(c.pos))
            {
                times.insert(c.elapsed);
            }
        }
        return times.into_iter().collect();
    }
    let end = doc.duration_ticks - 1;
    let mut times = std::collections::BTreeSet::from([
        0,
        end / 4,
        end / 2,
        end * 3 / 4,
        end,
        end + 50,
        end + 100,
        tick.min(end),
    ]);
    if doc.id == "resonance" {
        times.extend(
            [
                20, 30, 35, 50, 80, 85, 86, 93, 110, 147, 155, 165, 170, 174, 182, 192,
            ]
            .into_iter()
            .filter(|&t| t <= end),
        );
    }
    for t in doc.cues.iter().map(|q| q.tick).chain(
        doc.clips
            .iter()
            .flat_map(|c| c.quality_keys.iter().map(move |k| c.start + k.tick)),
    ) {
        if times.len() >= 32 {
            break;
        }
        times.insert(t);
    }
    times.into_iter().collect()
}
impl Observer {
    pub(super) fn new(root: &Path) -> Self {
        Self {
            open: false,
            expanded: None,
            workspace: workspace(root),
            path: String::new(),
            mode: 0,
            aim: 2.,
            selected: [true, false, false, false, false, false, false],
            runs: 0,
            timing: false,
            reload: false,
            pending: None,
            last: None,
            started: Instant::now(),
            view: 0,
            tick: 0,
        }
    }
    pub(super) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn start(&mut self, task: impl FnOnce() -> Result<Capture> + Send + 'static) -> Result<()> {
        ensure!(!self.busy(), "已有采样任务");
        let (tx, rx) = mpsc::channel();
        self.started = Instant::now();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(task());
        });
        Ok(())
    }
    pub(super) fn import(&mut self, path: PathBuf) -> Result<()> {
        self.start(move || Capture::read(path))
    }
    #[cfg(test)]
    pub(super) fn preview(&mut self, path: PathBuf, t: u32) -> Result<()> {
        self.last = Some(Capture::read(path)?);
        self.open = true;
        self.tick = t as usize;
        Ok(())
    }
}
impl Flow {
    fn capture(&mut self) -> Result<()> {
        let o = &mut self.observer;
        let views = VIEWS
            .iter()
            .zip(o.selected)
            .filter_map(|((id, _), on)| on.then_some((*id).to_owned()))
            .collect::<Vec<_>>();
        ensure!(!views.is_empty(), "请至少选择一个机位");
        ensure!(
            o.workspace.trim().starts_with('/'),
            "填写含 mc-tools 的可信 Linux 工作区绝对路径"
        );
        ensure!(
            !self.doc.looping
                && if self.doc.runtime.empty() {
                    self.doc.duration_ticks <= 2300
                } else {
                    self.doc
                        .runtime
                        .trace(&self.doc, self.doc.runtime.selected())
                        .is_ok_and(|t| t.len() <= 2300)
                },
            "实测需要非循环场景，时长不超过 2300 t，另留 100 t 观察余辉"
        );
        let req = Request {
            workspace: o.workspace.trim().to_owned(),
            views,
            runs: o.runs,
            aim: o.aim,
            shots: shots(&self.doc, self.tick),
        };
        let (doc, lib, mode, root) = (
            self.doc.clone(),
            self.lib.clone(),
            o.mode,
            self.root.clone(),
        );
        let timing = o.timing && o.runs > 0;
        let reload = o.reload;
        o.start(move || Capture::run(doc, lib, mode, root, req, timing, reload))?;
        self.note =
            "正在采集当前快照。可以继续编辑，采样结束前请保持 Studio 和观察客户端运行。".into();
        Ok(())
    }
    pub(super) fn poll_observer(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.observer.pending else {
            return;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(200));
                return;
            }
            Err(_) => Err(anyhow::anyhow!("采样线程中断")),
        };
        self.observer.pending = None;
        if let Some(c) = self.message(r) {
            self.observer.path = c.path.display().to_string();
            self.observer.tick = c.profile.report.rows[0].exact.peak_tick;
            self.observer.view = 0;
            self.note = format!("实机报告已就绪    ·    {}", self.observer.path);
            self.observer.last = Some(c);
        }
    }
    pub(super) fn observer_page(&mut self, ctx: &egui::Context) {
        let mut start = false;
        let mut import = None;
        let mut apply = None;
        let mut seek = None;
        let o = &mut self.observer;
        egui::SidePanel::left("observer-controls")
            .resizable(false)
            .exact_width(258.)
            .frame(egui::Frame::NONE.fill(BG).inner_margin(15.))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.heading("实机反馈");
                        if ui.link("返回看负载").clicked() {
                            o.open = false;
                        }
                    });
                    if let Some(base) = self.root.parent() {
                        ui.horizontal_wrapped(|ui| {
                            for (name, text) in [
                                ("resonance-profile", "共鸣实测"),
                                ("smart-vs-resonance", "新旧对照"),
                                ("segmented-vs-flat", "分段对照"),
                            ] {
                                let file = base.join(format!("observation/{name}.zip"));
                                if file.is_file()
                                    && ui.add_enabled(!o.busy(), Button::new(text)).clicked()
                                {
                                    import = Some(file);
                                }
                            }
                        });
                    }
                    section(ui, "01    选择对照");
                    egui::ComboBox::from_id_salt("capture-mode")
                        .width(ui.available_width())
                        .selected_text(MODES[o.mode])
                        .show_ui(ui, |ui| {
                            for (i, name) in MODES.iter().enumerate() {
                                ui.selectable_value(&mut o.mode, i, *name);
                            }
                        });
                    section(ui, "02    机位与轮次");
                    ui.horizontal_wrapped(|ui| {
                        for ((_, name), v) in VIEWS.iter().zip(&mut o.selected) {
                            ui.checkbox(v, *name);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("目标高度");
                        ui.add(
                            egui::DragValue::new(&mut o.aim)
                                .range(-10.0..=50.)
                                .speed(0.1)
                                .suffix(" 格"),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("实时播放");
                        ui.add(
                            egui::DragValue::new(&mut o.runs)
                                .range(0..=10)
                                .suffix(" 轮"),
                        );
                    });
                    ui.checkbox(&mut o.reload,"强制重载对照").on_hover_text("仅用于对照。关闭时复用已部署的同一 ZIP。");
                    ui.add_enabled(
                        o.runs > 0,
                        egui::Checkbox::new(&mut o.timing, "双端计时 · 服务端诊断"),
                    )
                    .on_hover_text(
                        "需实验服已开启 --timing 和新版 Observer。自动避开存档和工作区构建。",
                    );
                    ui.colored_label(DIM, "0 轮只做逐刻截图和计数。测帧时建议另跑 2 轮。");
                    section(ui, "03    本机 Observer");
                    ui.label("可信工作区  ·  Linux / WSL");
                    ui.add(
                        egui::TextEdit::singleline(&mut o.workspace)
                            .desired_width(ui.available_width())
                            .hint_text("/home/…/Minecraft"),
                    );
                    ui.colored_label(
                        DIM,
                        "运行该目录的 mc-tools/mc.py。仅用于专用测试服，临时切包并恢复。",
                    );
                    if o.busy() {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("处理中    {} 秒", o.started.elapsed().as_secs()));
                        });
                    } else {
                        start = panels::large(ui, "采集当前快照", true);
                    }
                    section(ui, "离线查看");
                    ui.small("单件作品可返回编辑器，打开同 ID、同时长的作品后拖入 profile.zip，用实测节奏播放。");
                    ui.add(
                        egui::TextEdit::singleline(&mut o.path)
                            .desired_width(ui.available_width())
                            .hint_text("拖入 profile.zip 或粘贴路径"),
                    );
                    if ui.add_enabled(!o.busy(), Button::new("读取报告")).clicked() {
                        import = Some(PathBuf::from(o.path.trim().trim_matches('"')));
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(DEEP).inner_margin(16.))
            .show(ctx, |ui| {
                let Some(c) = &mut o.last else {
                    ui.add_space(ui.available_height() * 0.22);
                    ui.vertical_centered(|ui| {
                        ui.colored_label(MINT, RichText::new("OBSERVER    /    1.21.8").strong());
                        ui.heading("从时间轴到游戏画面");
                        ui.add_space(8.);
                        ui.label("先选机位，再采集单场景或 A/B 对照。");
                        ui.label("将记录播放头、事件和画质节点，并额外跟踪 100 t 余辉。");
                        ui.add_space(18.);
                        ui.colored_label(
                            DIM,
                            "没有本地观察客户端时，可以直接拖入 profile.zip 查看。",
                        );
                    });
                    return;
                };
                let mut mode = if c.snapshot.is_some() {
                    "历史快照  ·  当前场景已修改"
                } else {
                    "导入报告  ·  仅供参考"
                };
                let mut linked = false;
                if let Some(s) = &c.snapshot
                    && s.current(&self.doc, &self.lib)
                {
                    mode = &s.caption;
                    linked = true;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Observer").color(MINT).strong().size(18.));
                    ui.colored_label(if linked { PAPER } else { AMBER }, mode);
                    ui.separator();
                    for (i, v) in c.profile.report.plan.views.iter().enumerate() {
                        let name = VIEWS.iter().find(|x| x.0 == v).unwrap().1;
                        ui.selectable_value(&mut o.view, i, name);
                    }
                    if linked
                        && let Some(d) = c.snapshot.as_ref().and_then(|s| s.candidate.as_ref())
                        && ui.button("采用 B 方案").clicked()
                    {
                        apply = Some(d.clone());
                    }
                });
                let p = &c.profile.report.plan;
                let len = p.length;
                let count = p.packs.len();
                let indices = (0..count)
                    .map(|j| {
                        c.profile
                            .report
                            .rows
                            .iter()
                            .position(|r| r.view == p.views[o.view] && r.key == ["A", "B", "C"][j])
                            .unwrap()
                    })
                    .collect::<Vec<_>>();
                o.tick = o.tick.min(len - 1);
                let t = &mut o.tick;
                let shots = &p.shots;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("上一帧").clicked() {
                        *t = shots.iter().copied().rfind(|x| *x < *t).unwrap_or(shots[0]);
                    }
                    if ui.button("下一帧").clicked() {
                        *t = shots
                            .iter()
                            .copied()
                            .find(|x| *x > *t)
                            .unwrap_or(*shots.last().unwrap());
                    }
                    for (j, &i) in indices.iter().enumerate() {
                        let peak = c.profile.report.rows[i].exact.peak_tick;
                        if ui
                            .button(format!("{} 峰值 {peak} t", ["A", "B", "C"][j]))
                            .clicked()
                        {
                            *t = peak;
                        }
                    }
                    if ui
                        .button("回到时间轴")
                        .on_hover_text("跳转到对应时刻，超出部分定位到最后一刻")
                        .clicked()
                    {
                        seek = Some((*t as u32, p.packs[0].id.clone(), p.packs[0].duration));
                    }
                    ui.label(format!("{len} t  ·  实时 {} 轮", p.runs));
                });
                let duration = p.packs.iter().map(|p| p.duration).max().unwrap();
                let height = (ui.available_height() - 240.).clamp(145., 510.);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        graph(ui, &c.profile, &indices, t, duration);
                        let shot = *c
                            .profile
                            .report
                            .plan
                            .shots
                            .iter()
                            .min_by_key(|&&x| x.abs_diff(*t))
                            .unwrap();
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(PAPER, format!("计数  {} t", *t));
                            ui.colored_label(
                                if *t == shot { DIM } else { AMBER },
                                format!("最近截图  {shot} t"),
                            );
                            ui.colored_label(DIM, "点击曲线定位  ·  阴影为余辉  ·  点击截图放大");
                        });
                        ui.columns(count, |cols| {
                            for (j, (&i, ui)) in indices.iter().zip(cols).enumerate() {
                                let r = &c.profile.report.rows[i];

                                let s = &r.ticks.samples[*t];
                                let f = &r.ticks.fences[*t];
                                ui.colored_label(
                                    COLORS[j],
                                    RichText::new(format!(
                                        "{}   {}   存活 {}   包 {}   请求 {}",
                                        r.key, r.id, s.alive, f.packets, f.requested
                                    ))
                                    .strong(),
                                );
                                let size = vec2(ui.available_width(), height);
                                let (area, response) = ui.allocate_exact_size(size, Sense::click());
                                match c.texture(ui.ctx(), i, shot) {
                                    Ok(tex) => {
                                        if response
                                            .on_hover_cursor(egui::CursorIcon::ZoomIn)
                                            .clicked()
                                        {
                                            o.expanded = Some((tex.clone(), shot));
                                        }
                                        let image = tex.size_vec2();
                                        let rect = Rect::from_center_size(
                                            area.center(),
                                            image * (size.x / image.x).min(size.y / image.y),
                                        );
                                        ui.painter().image(
                                            tex.id(),
                                            rect,
                                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                            Color32::WHITE,
                                        );
                                    }
                                    Err(e) => {
                                        ui.colored_label(AMBER, e.to_string());
                                    }
                                }
                                let r = &c.profile.report.rows[i];
                                let e = &r.exact;
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!(
                                        "逐刻存活峰值 {}    收包 {}    淘汰 {}",
                                        e.peak, e.packets, e.evictions
                                    ));
                                    ui.colored_label(
                                        if e.remaining > 0 { AMBER } else { DIM },
                                        format!(
                                            "末次存活 {} t    残留 {}",
                                            e.last_alive, e.remaining
                                        ),
                                    );
                                });
                                if let Some(perf) = &r.perf {
                                    if let Some(peak) = perf.live_peak {
                                        ui.label(format!("实时存活峰值 {peak}")).on_hover_text("与逐刻采集分开播放，原版粒子的随机寿命和帧间隔均能影响峰值。");
                                    }
                                    ui.label(format!(
                                        "平均 {:.1} FPS    帧间隔 P95  {:.2} ms",
                                        perf.fps, perf.frames.p95
                                    ));
                                } else {
                                    ui.colored_label(DIM, "仅逐刻采集，未测实时帧率");
                                }
                                for (n, clock) in r.clocks.iter().enumerate() {
                                    let ms = |k:&str| clock.longest.get(k).map_or_else(|| "—".into(),|v| format!("{v:.1}"));
                                    ui.small(format!("#{} 最长间隔 ms · 写包 {} / 网络 {} / 主线程 {}",n+1,ms("writeMs"),ms("networkMs"),ms("elapsedMs")));
                                    if let Some(d)=&clock.deployment {
                                        let label=match d.policy.as_str() {"resident"=>"多包常驻","reload"=>"强制重载",_=>"自动"};
                                        let times=|t:Option<f64>| t.map_or_else(||"—".into(),|n|format!("{n:.1}"));
                                        ui.small(format!("{label} · {} · 重载耗时 {} ms · 距上次重载 {} ms",if d.reloaded {"已重载"}else{"复用"},times(d.reload_ms),times(d.since_reload_ms)));
                                    }
                                    if !(clock.server && clock.network) {
                                        ui.colored_label(DIM, "缺少双端计时，无法归因");
                                    }
                                    if let Some(p) = &clock.server_probe {
                                        ui.small(format!("服务端峰值 ms · 写入完成 {:.2} / 事件循环 {:.2} / 心跳间隔 {:.2}",p.max_write_ms,p.max_loop_ms,p.max_heartbeat_ms))
                                        .on_hover_text("写入完成指本机 Netty 回调，不能证明客户端已收到。记录线程心跳周期约 20 ms。");
                                        ui.small(format!("安全点 {:.2} ms · GC {:.2} ms",p.max_safepoint_ms,p.max_gc_ms))
                                            .on_hover_text("同一暂停可同时计入安全点和 GC，时长不能相加。");
                                        if let Some(m)=&p.main {
                                            let value=|v:Option<f64>| v.map_or_else(|| "—".into(), |x|format!("{x:.2}"));
                                            if let Some(wait)=m.run_queue_ms{
                                                ui.small(format!("主线程就绪排队 {wait:.2} ms · 采样峰值 {} ms",value(m.max_run_queue_ms)))
                                                .on_hover_text("来自 Linux 调度器的区间采样，边界可能跨刻。");
                                            }
                                            ui.small(format!("主线程峰值 ms · CPU {} / 阻塞 {} / 等待 {}",value(m.max_cpu_ms),value(m.max_blocked_ms),value(m.max_waited_ms)));
                                            ui.small(format!("函数至标记 {} / 标记 {} / 粒子 {} ms",value(m.max_before_marker_ms),value(m.max_marker_ms),value(m.max_particle_ms)))
                                               .on_hover_text("各列是单独的峰值，可能来自不同时刻，粒子执行包含在函数区间内。");
                                            ui.small(format!("单刻分配峰值 {} KiB · 单帧最多收 {} 刻",value(m.max_allocated_bytes.map(|a|a as f64/1024.)),m.max_ticks_per_frame.map_or_else(|| "—".into(), |x|x.to_string())));
                                        }
                                        if p.dropped>0 { ui.colored_label(AMBER,format!("记录丢失 {} 条，归因证据不完整",p.dropped)); }
                                    } else if clock.server {
                                        ui.small("本轮没有服务端完成回调及安全点探针");
                                    }
                                    if let Some(save) = clock.max_save_ms && save > 0. {
                                        ui.small(format!("本轮自动存档最长 {save:.2} ms"));
                                    }
                                    if let Some(ref window) = clock.window {
                                        match window.status.as_str() {
                                            "waited"=>{ui.small(format!("采样前等待自动存档 {:.2} 秒",window.seconds.unwrap_or_default()));},
                                            "unavailable"|"timeout"=>{ui.small("未能预判存档窗口，按原计划播放");},
                                            _=>{}
                                        }
                                    }
                                    if let Some(s) = &clock.client_frames {
                                        ui.small(format!("含尾段 · P95 / 99 / 99.9  {:.1} / {:.1} / {:.1} ms · 1% 低帧 {:.1}",s.p95,s.p99,s.p999,s.low));
                                        ui.small(format!("最长 {:.1} ms · 超 50 / 100 / 200 ms  {} / {} / {} 帧",s.worst,s.over[0],s.over[1],s.over[2]));
                                        for f in &s.incidents {
                                            let details=f.parts.iter().map(|(k,v)|format!("{k} {v:.2}")).collect::<Vec<_>>().join(" · ");
                                            let host=f.host_ms.map_or_else(||"缺测".into(),|v|format!("{v:.0}"));
                                            if ui.link(format!("{} t · 长帧 {:.1} ms · {}",f.tick,f.ms,f.stage)).on_hover_text(format!("{details} ms\n主线程 CPU {:.1} · JVM 心跳 {:.1} · Windows 延迟 {host} ms。同期信号只作定位参考。",f.cpu_ms,f.watchdog_ms)).clicked(){
                                                *t=f.tick;
                                            }
                                        }
                                    }
                                    for gap in &clock.stalls {
                                        if let (Some(span),Some(pause),Some(lines))=(gap.completion_gap_ms,gap.server_pause_ms,&gap.evidence) {
                                            ui.small(format!("{} t · 完成间隔 {span:.2} ms / 安全点重叠 {pause:.2} ms",gap.tick));
                                            if lines.is_empty() {ui.small("无显著同期信号，原因待查");}
                                            for line in lines {ui.colored_label(AMBER,line).on_hover_text("同期信号不能单独确定根因");}
                                        }
                                        if let Some(m)=&gap.main {
                                            let opt=|v:Option<f64>|v.map_or_else(||"—".into(), |x|format!("{x:.2}"));
                                            ui.small(format!("该刻 {:.2} ms · CPU {} / 阻塞 {} / 等待 {} ms",m.tick_ms,opt(m.cpu_ms),opt(m.blocked_ms),opt(m.waited_ms)))
                                                .on_hover_text("经过时间减 CPU 时间不能直接作为锁等待或系统调度的证据。");
                                            ui.small(format!("标记前 {} / 标记 {} ms · {} 条粒子 {:.3} ms · 分配 {} KiB",opt(m.before_marker_ms),opt(m.marker_ms),m.commands,m.particle_ms,opt(m.allocated_bytes.map(|x|x as f64/1024.))));
                                        }
                                        if let Some(n)=gap.ticks_in_frame { ui.small(format!("恢复帧内约 {n} 刻 · 20 ms 内继续追赶 {} 刻",gap.catch_up)); }
                                        let label = format!("{} t · {} {:.1} ms · {}",gap.tick,gap.phase,gap.intervals["elapsedMs"],gap.stage);
                                        if ui.link(label).on_hover_text(format!("渲染 {} 帧 · 后续 20 ms 追赶 {} 刻。跳到这次停顿。",gap.frames,gap.catch_up)).clicked() {
                                            *t = gap.tick;
                                        }
                                    }
                                }
                                if let Some(first) =
                                    r.ticks.samples.iter().position(|s| s.evicted > 0)
                                    && ui
                                        .link(format!("首次淘汰 {first} t，检查此前片段的发射量"))
                                        .clicked()
                                {
                                    *t = first;
                                }
                                if let Some((name, n)) = e.layers.iter().max_by_key(|x| x.1) {
                                    ui.colored_label(
                                        if *n > 15564 { AMBER } else { DIM },
                                        format!(
                                            "最大队列 {} / 16384    {}",
                                            n,
                                            name.trim_start_matches("PARTICLE_SHEET_")
                                        ),
                                    );
                                }
                            }
                        });
                        for line in &c.profile.report.warnings {
                            ui.colored_label(AMBER, line);
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(c.path.display().to_string()).color(DIM),
                            )
                            .truncate(),
                        )
                        .on_hover_text(c.path.display().to_string());
                    });
            });
        if let Some((tex, t)) = &o.expanded {
            let mut close = false;
            let modal = egui::Modal::new("shot-large".into()).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Observer    ·    {t} t"));
                    close = ui.button("关闭").clicked();
                });
                let room = (ctx.content_rect().size() - vec2(76., 110.)).max(vec2(1., 1.));
                let size = tex.size_vec2();
                ui.image((tex.id(), size * (room.x / size.x).min(room.y / size.y)));
            });
            if modal.should_close() || close {
                o.expanded = None;
            }
        }
        if start {
            let r = self.capture();
            self.message(r);
        }
        if let Some(path) = import {
            let r = self.observer.import(path);
            self.message(r);
        }
        if let Some(doc) = apply {
            self.doc = doc;
            self.move_to(Step::Review);
            self.note = "已采用实测 B 方案，Ctrl+Z 可整体撤销。".into();
        }
        if let Some((t, id, duration)) = seek {
            self.move_to(Step::Time);
            let rt = &self.doc.runtime;
            let selected = rt
                .selected()
                .filter(|d| {
                    rt.trace(&self.doc, Some(d))
                        .is_ok_and(|v| v.len() == duration)
                })
                .or_else(|| {
                    rt.demos.iter().find(|d| {
                        rt.trace(&self.doc, Some(d))
                            .is_ok_and(|v| v.len() == duration)
                    })
                });
            if !rt.empty()
                && self.doc.id == id
                && let Ok(trace) = rt.trace(&self.doc, selected)
                && trace.len() == duration
            {
                self.launch(selected.map(|d| d.id.clone()), 0);
                self.advance_trial(t.min(trace.len() as u32 - 1));
                self.running = false;
                self.lab.panel = 4;
            } else {
                self.stop(t);
            }
        }
    }
}
fn graph(ui: &mut Ui, p: &Profile, rows: &[usize], tick: &mut usize, duration: usize) {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::click_and_drag());
    let last = (p.report.plan.length - 1).max(1) as f32;
    let x = |k: usize| r.left() + r.width() * k as f32 / last;
    let painter = ui.painter_at(r);
    painter.rect_filled(r, 4, BG);
    if duration < p.report.plan.length {
        painter.rect_filled(
            Rect::from_min_max(pos2(x(duration), r.top()), r.max),
            3,
            Color32::from_rgb(45, 43, 50),
        );
    }
    let max = rows
        .iter()
        .map(|&i| p.report.rows[i].exact.peak)
        .max()
        .unwrap()
        .max(1) as f32;
    for &shot in &p.report.plan.shots {
        painter.vline(x(shot), r.top()..=r.top() + 5., (1., DIM));
    }
    for (j, &i) in rows.iter().enumerate() {
        let points = p.report.rows[i]
            .ticks
            .samples
            .iter()
            .enumerate()
            .map(|(t, s)| {
                pos2(
                    x(t),
                    r.bottom() - 2. - s.alive as f32 / max * (r.height() - 10.),
                )
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(1.8_f32, COLORS[j])));
    }
    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        *tick = (((pos.x - r.left()) / r.width()).clamp(0., 1.) * last).round() as usize;
    }
    painter.vline(x(*tick), r.y_range(), (1.4, PAPER));
}

#[test]
fn snapshot_tracks_the_document_and_sampling_includes_cues_and_tail() -> Result<()> {
    let mut doc = Scene::parse(RESONANCE)?;
    let lib = doc.load(builtin)?;
    let source = Snapshot {
        source: doc.clone(),
        dependencies: doc.dependencies(&lib),
        candidate: None,
        caption: String::new(),
    };
    assert!(source.current(&doc, &lib));
    let frames = shots(&doc, 111);
    assert!(frames.contains(&35) && frames.contains(&111) && frames.contains(&319));
    assert!(doc.cues.iter().all(|q| frames.contains(&q.tick)));
    doc.move_cue("wings", 14)?;
    assert!(!source.current(&doc, &lib));
    let mut lib2 = lib.clone();
    let mut bloom = builtin("bloom")?;
    bloom.policy.commands += 1;
    lib2.insert("bloom".into(), Arc::new(bloom));
    assert!(!source.current(&source.source, &lib2));
    Ok(())
}

#[test]
fn live_capture_when_requested() -> Result<()> {
    // Opt-in integration check. A normal test run never starts a client or server.
    let (Ok(workspace), Some(dir)) = (
        std::env::var("MCFX_LIVE_WORKSPACE"),
        std::env::var_os("MCFX_LIVE_OUTPUT"),
    ) else {
        return Ok(());
    };
    let doc = Scene::parse(RESONANCE)?;
    let lib = doc.load(builtin)?;
    let req = Request {
        workspace,
        views: vec!["wide".into()],
        runs: 0,
        aim: 5.5,
        shots: shots(&doc, 85),
    };
    let mut c = Capture::run(doc.clone(), lib.clone(), 2, dir.into(), req, false, false)?;
    assert!(c.snapshot.as_ref().unwrap().current(&doc, &lib));
    assert!(c.profile.report.rows[0].exact.packets > c.profile.report.rows[1].exact.packets);
    assert!(c.profile.frame(1, 85)?.starts_with(b"\x89PNG"));
    println!("A/B {}", c.path.display());
    Ok(())
}

#[test]
fn fin_observer_three_columns_are_cached_across_repaints() -> Result<()> {
    let Some(path) = std::env::var_os("MCFX_FIN_STUDY") else {
        return Ok(());
    };
    let ctx = egui::Context::default();
    let mut c = Capture::read(PathBuf::from(path).join("full/profile.zip"))?;
    let rows: Vec<_> = c
        .profile
        .report
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.view == "detail")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(rows.len(), 3);
    for tick in [105, 107] {
        let mut ids = vec![];
        for &i in &rows {
            let texture = c.texture(&ctx, i, tick)?;
            assert_eq!(texture.size(), [1280, 720]);
            ids.push(texture.id());
        }
        for (i, &row) in rows.iter().enumerate() {
            assert_eq!(c.texture(&ctx, row, tick)?.id(), ids[i]);
        }
        assert_eq!(c.textures.len(), 3);
    }
    Ok(())
}
