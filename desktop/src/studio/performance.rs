//! A per-effect deployment profile and a transient load scenario.
//! Neither the viewer distance nor instance spacing is saved into the source.
use super::{DIM, MINT, Policy, Studio, Tab, Ui, accent, ribbon::group};
use anyhow::Result;
use eframe::egui::{self, Color32, RichText};
use mcfx::{
    effect::{CAPACITY, LoadTick},
    quality::{Band, Mode, Quality, totals},
};
use serde_json::Value;
mod allocation;
mod anomaly;
mod audience;
mod client_jvm;
mod io;
mod isolation;
mod memory;
mod pacing;
mod pulse;
mod transport;
const ABYSS_PROFILE: &[u8] = include_bytes!("../../../examples/profiles/abyss.budget.json");
const AMBER: Color32 = Color32::from_rgb(255, 193, 109);
pub(super) struct Forecast {
    pub before: Vec<LoadTick>,
    pub after: Vec<LoadTick>,
    original: Value,
    actual: Value,
}
pub(super) struct Controls {
    pub policy: Policy,
    pub saved: Policy,
    pub dragging: bool,
    pub distance: u32,
    pub instances: u32,
    pub spacing: u32,
    pub forecast: Option<Forecast>,
    pub error: Option<String>,
    memory: memory::Viewer,
    client_jvm: client_jvm::Viewer,
    io: io::Viewer,
    anomaly: anomaly::Viewer,
    pacing: Box<pacing::Viewer>,
    isolation: isolation::Viewer,
    transport: transport::Viewer,
    pulse: pulse::Viewer,
    allocation: allocation::Viewer,
    audience: audience::Panel,
    load: Option<Value>,
    pending_load: Option<std::sync::mpsc::Receiver<Result<Value>>>,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            policy: Policy::default(),
            saved: Policy::default(),
            dragging: false,
            distance: 8,
            instances: 1,
            spacing: 0,
            forecast: None,
            error: None,
            memory: memory::Viewer::default(),
            client_jvm: client_jvm::Viewer::default(),
            io: io::Viewer::default(),
            anomaly: anomaly::Viewer::default(),
            pacing: Box::default(),
            isolation: isolation::Viewer::default(),
            transport: transport::Viewer::default(),
            pulse: pulse::Viewer::default(),
            allocation: allocation::Viewer::default(),
            audience: audience::Panel::default(),
            load: None,
            pending_load: None,
        }
    }
}
impl Controls {
    pub fn band(&self) -> Band {
        self.policy.band(Some(self.distance as f64))
    }
}
impl Studio {
    pub(super) fn load_configured(&mut self, bytes: &[u8], policy: Policy) -> Result<()> {
        policy.validate()?;
        self.load(bytes)?;
        self.perf.policy = policy.clone();
        self.perf.saved = policy;
        if self.perf.policy.active() {
            self.choose_tab(Tab::Budget);
            self.refresh_output();
            self.message = "已载入配套预算   ·   点「同帧对照」比较原始画面与当前档位".into();
        }
        Ok(())
    }
    pub(super) fn refresh_output(&mut self) {
        self.perf.forecast = None;
        self.perf.audience.reset();
        self.perf.load = None;
        self.perf.pending_load = None;
        let result = self.effect.set_output(&self.perf.policy, self.perf.band());
        self.perf.error = result.err().map(|e| e.to_string());
        if let Some(msg) = &self.perf.error {
            self.message = format!("预算预览不可用  ·  {msg}");
        }
    }
    pub(super) fn apply_policy(&mut self, p: Policy, drag: bool) {
        if p == self.perf.policy {
            return;
        }
        if let Err(e) = p.validate() {
            self.message = e.to_string();
            return;
        }
        if !drag || !self.perf.dragging {
            self.remember(self.snapshot.clone());
        }
        self.perf.dragging = drag;
        self.perf.policy = p;
        self.message = "已更新部署预算   ·   Ctrl+Z 撤销   ·   Ctrl+S 保存设置和效果".into();
        self.refresh_output();
    }
    pub(super) fn preset_abyss(&mut self) {
        self.perf.distance = 8;
        self.apply_policy(Policy::parse(ABYSS_PROFILE).unwrap(), false);
        self.refresh_output();
    }
    pub(super) fn preview_caption(&self) -> String {
        if self.perf.error.is_some() {
            return "原始画面 · 预算不可用".into();
        }
        if !self.perf.policy.active() {
            return "几何预览".into();
        }
        let mut s = format!("预算预览  ·  {}%", self.perf.policy.quality.percent());
        if self.perf.policy.distance_enabled() {
            s.push_str(&format!(
                "  ·  {}  {} 格",
                self.perf.band().name(),
                self.perf.distance
            ));
        }
        s
    }
    pub(super) fn budget_tools(&mut self, ui: &mut Ui, open: &mut Option<Vec<u8>>) {
        let mut p = self.perf.policy.clone();
        group(ui, "部署方式", |ui| {
            ui.selectable_value(&mut p.mode, Mode::ReportOnly, "仅分析");
            ui.selectable_value(&mut p.mode, Mode::Enforce, "自动抽稀");
        });
        group(ui, "近景质量  ·  仍受上限约束", |ui| {
            for (q, label) in [
                (Quality::High, "精细 100%"),
                (Quality::Balanced, "均衡 70%"),
                (Quality::Economy, "性能 40%"),
            ] {
                if ui
                    .selectable_label(p.active() && p.quality == q, label)
                    .clicked()
                {
                    p.quality = q;
                    p.mode = Mode::Enforce;
                }
            }
        });
        self.apply_policy(p, false);
        group(ui, "检查", |ui| {
            if self.doc["id"] == "abyss" || self.doc["id"] == "abyss_lod" {
                if ui
                    .button("归墟方案")
                    .on_hover_text("420 条命令，640 颗请求，优先保留内环、星环与白色引星")
                    .clicked()
                {
                    self.preset_abyss();
                }
            } else {
                Self::example_menu(ui, open);
            }
            if ui
                .add_enabled(
                    self.perf.policy.active() && self.perf.error.is_none() && self.can_render(),
                    egui::Button::new(RichText::new("同帧对照").color(MINT)),
                )
                .on_hover_text("暂停在当前时刻，共用镜头。空格播放，Esc 返回")
                .clicked()
            {
                self.start_comparison(ui.ctx());
            }
            if ui.button("逐层负载").clicked() {
                self.tools.load = true;
                self.tools.layers = true;
            }
        });
        group(ui, "输出", |ui| {
            if ui
                .add_enabled(self.exporting.is_none(), egui::Button::new("独立导出"))
                .on_hover_text("按当前部署设置导出，实例数和预览距离不写入数据包")
                .clicked()
            {
                self.export();
            }
        });
    }
    pub(super) fn forecast(&mut self) -> Result<()> {
        if self.perf.forecast.is_none() {
            let n = self.perf.instances;
            let gap = self.perf.spacing;
            let before = self.effect.predict_source(n, gap)?;
            let after = self.effect.predict(n, gap)?;
            self.perf.forecast = Some(Forecast {
                original: totals(&before),
                actual: totals(&after),
                before,
                after,
            });
        }
        Ok(())
    }
    fn load_comparison(&mut self, ui: &mut Ui) {
        if let Some(rx) = &self.perf.pending_load {
            match rx.try_recv() {
                Ok(result) => {
                    self.perf.pending_load = None;
                    match result {
                        Ok(value) => self.perf.load = Some(value),
                        Err(err) => self.message = format!("加载分析失败 · {err:#}"),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(_) => {
                    self.perf.pending_load = None;
                    self.message = "加载分析已中断".into();
                }
            }
        }
        if ui
            .add_enabled(
                self.perf.pending_load.is_none(),
                egui::Button::new("比较两种导出"),
            )
            .clicked()
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let doc = self.doc.clone();
            let ns = self.namespace.clone();
            let policy = self.perf.policy.clone();
            self.perf.pending_load = Some(rx);
            self.perf.load = None;
            std::thread::spawn(move || {
                let result = super::source_bytes(&doc).and_then(|bytes| {
                    let mut a = mcfx::pack::compile_compact(&bytes, &ns, &policy)?;
                    Ok(a.stats["compact"].take())
                });
                let _ = tx.send(result);
            });
        }
        if let Some(v) = &self.perf.load {
            let (a, b) = (&v["before"], &v["after"]);
            ui.label(format!(
                "解析命令  {} → {} 条",
                a["commands"], b["commands"]
            ));
            ui.label(format!(
                "额外堆占用估算  {} → {} MiB",
                a["additional_heap_mib"], b["additional_heap_mib"]
            ));
            ui.label(format!(
                "共享 {} 个片段，每帧最多多调用 {} 次",
                v["shared_functions"], v["peak_extra_calls_per_frame"]
            ));
            ui.colored_label(
                DIM,
                "空世界回收后参考值。加载瞬间与播放停顿请用 Observer 实测。",
            );
            if v["shared_functions"].as_u64().unwrap_or_default() > 0 {
                if ui.add_enabled(self.exporting.is_none(),egui::Button::new("导出轻量副本")).on_hover_text("保持发射顺序，写入 packs-compact。和常规包使用相同命名空间，请只安装一份。").clicked(){self.export_variant(true);}
            } else {
                ui.label("无可共享片段，使用常规导出即可。");
            }
        }
    }
    pub(super) fn budget_inspector(&mut self, ui: &mut Ui) {
        if let Some(data) = self.effect.particles() {
            super::palette::breakdown(ui, data);
        }
        ui.collapsing("多人投递与同步施放", |ui| self.audience_panel(ui));
        let mut p = self.perf.policy.clone();
        ui.collapsing("加载成本与轻量导出", |ui| self.load_comparison(ui));
        ui.collapsing("Observer · 播放异常时间窗", |ui| {
            if let Some((id, t)) = self.perf.anomaly.show(ui) {
                if self.doc["id"] == id && t >= 0 {
                    self.jump(t as u32)
                } else {
                    self.message = format!("请先打开对应的 {id}，告警标记为第 {t} 刻");
                }
            }
        });
        ui.collapsing("Observer · 客户端帧同步对照", |ui| {
            if let Some((id, t)) = self.perf.pacing.show(ui) {
                if self.doc["id"] == id && t >= 0 {
                    self.jump(t as u32)
                } else {
                    self.message = format!("请先打开对应的 {id}，标记为第 {t} 刻");
                }
            }
        });
        ui.collapsing("Observer · 播放环境对照", |ui| {
            self.perf.isolation.show(ui)
        });
        ui.collapsing("Observer · 停顿与重复测量", |ui| {
            self.perf.pulse.show(ui)
        });
        ui.collapsing("Observer · 网络传输与收包", |ui| {
            self.perf.transport.show(ui)
        });
        ui.collapsing("Observer · 系统 I/O 与客户端呈现", |ui| {
            self.perf.io.show(ui)
        });
        ui.collapsing("Observer · 服务端对象分配", |ui| {
            self.perf.allocation.show(ui)
        });
        ui.collapsing("Observer · 客户端长帧与收包", |ui| {
            self.perf.client_jvm.show(ui)
        });
        ui.collapsing("Observer · 服务端内存与播放告警", |ui| {
            self.perf.memory.show(ui)
        });
        let old = (self.perf.instances, self.perf.spacing, self.perf.band());
        ui.spacing_mut().item_spacing.y = 6.;
        ui.horizontal(|ui| {
            ui.label("命令");
            ui.add(
                egui::DragValue::new(&mut p.commands)
                    .range(1..=16384)
                    .speed(2.),
            );
            ui.label("请求");
            ui.add(
                egui::DragValue::new(&mut p.requested)
                    .range(1..=1_000_000)
                    .speed(4.),
            );
        });
        if !p.active() {
            if let Some(load) = self.effect.source_profile() {
                let count = load
                    .iter()
                    .filter(|v| {
                        v.commands > u64::from(p.commands) || v.requested > u64::from(p.requested)
                    })
                    .count();
                ui.colored_label(
                    if count == 0 { MINT } else { AMBER },
                    format!("单实例有 {count} 个时刻超过设定上限"),
                );
            }
            ui.label("仅分析保留原始输出。");
            if accent(ui, "启用自动抽稀") {
                p.mode = Mode::Enforce;
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.checkbox(&mut p.culling.enabled, "按距离分档");
            if p.distance_enabled() {
                let b = p.band(Some(self.perf.distance as f64));
                ui.colored_label(if b == Band::Culled { AMBER } else { MINT }, b.name());
            }
        });
        if p.culling.enabled {
            ui.checkbox(&mut p.per_viewer, "分别按每位观众的距离投递")
                .on_hover_text("启用自动抽稀时生效。近景保留细节，远景只接收轮廓。原版服务器需要额外计算玩家选择器。");
            let c = &mut p.culling;
            ui.horizontal(|ui| {
                ui.label("近");
                ui.add(egui::DragValue::new(&mut c.near).range(1..=c.middle - 1));
                ui.label("中");
                ui.add(egui::DragValue::new(&mut c.middle).range(c.near + 1..=c.max_distance - 1));
                ui.label("远");
                ui.add(egui::DragValue::new(&mut c.max_distance).range(c.middle + 1..=512));
            });
            ui.horizontal(|ui| {
                ui.label("预览距离");
                ui.spacing_mut().slider_width = 127.;
                let far = (c.max_distance + 8).max(self.perf.distance);
                ui.add(egui::Slider::new(&mut self.perf.distance, 0..=far).suffix(" 格"));
            })
            .response
            .on_hover_text(
                "按移动原点测距。逐人投递预览该玩家自身距离，共享分档预览最近的玩家。超出最远范围或无人时继续计时。",
            );
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.colored_label(MINT, "多实例预测");
            if ui.small_button("同步").clicked() {
                self.perf.spacing = 0;
            }
            if ui.small_button("均分周期").clicked() {
                self.perf.spacing = self.doc["timeline"]["duration_ticks"].as_u64().unwrap() as u32
                    / self.perf.instances;
            }
        });
        ui.horizontal(|ui| {
            ui.label("实例");
            ui.add(egui::DragValue::new(&mut self.perf.instances).range(1..=64));
            ui.label("启动间隔");
            ui.add(
                egui::DragValue::new(&mut self.perf.spacing)
                    .range(0..=72000)
                    .suffix(" t"),
            );
        });
        ui.horizontal(|ui|{
            let button=ui.add_enabled(self.perf.instances>1 && self.perf.error.is_none(),egui::Button::new("推荐错峰"));
            if button.on_hover_text("优先降低命令峰值，同峰时比较请求和预计队列。仅调整预测，不会改写动画。").clicked(){
                match self.effect.recommend_spacing(self.perf.instances){
                    Ok(t)=>{
                        self.perf.spacing=t;
                        self.message=format!("建议相隔 {t} tick 启动   ·   若要在游戏中使用，请在调用方错开 spawn 时刻");
                    }
                    Err(e)=>self.message=e.to_string()
                }
            }
            ui.colored_label(DIM,"同档位 · 同一观察者").on_hover_text("实例数和间隔仅用于分析，不写入数据包。");
        });
        self.apply_policy(p, ui.input(|i| i.pointer.primary_down()));
        if old != (self.perf.instances, self.perf.spacing, self.perf.band()) {
            self.refresh_output();
        }
        if let Some(err) = &self.perf.error {
            ui.colored_label(AMBER, err);
        } else if let Err(e) = self.forecast() {
            ui.colored_label(AMBER, e.to_string());
        } else if let Some(f) = &self.perf.forecast {
            let a = &f.original;
            let b = &f.actual;
            let v = |s: &Value, k: &str| s[k].as_u64().unwrap();
            let n = v(a, "particle_commands");
            let reduction = if n == 0 {
                0.
            } else {
                100. * (1. - v(b, "particle_commands") as f64 / n as f64)
            };
            ui.separator();
            ui.horizontal(|ui| {
                ui.colored_label(MINT, format!("总命令减少 {reduction:.1}%"));
                if !self.tools.load && ui.small_button("显示负载图").clicked() {
                    self.tools.load = true;
                }
            });
            egui::Grid::new("forecast")
                .min_col_width(68.)
                .spacing([11., 4.])
                .show(ui, |ui| {
                    ui.label(format!("{} 实例", self.perf.instances));
                    ui.colored_label(AMBER, "原始");
                    ui.colored_label(MINT, "当前");
                    ui.end_row();
                    for (label, key) in [
                        ("总命令", "particle_commands"),
                        ("峰值命令", "peak_sites"),
                        ("峰值请求", "peak_requested"),
                        ("预计存活峰", "peak_expected_demand"),
                        ("队列峰值", "peak_per_queue"),
                    ] {
                        ui.label(label);
                        ui.monospace(v(a, key).to_string());
                        ui.monospace(v(b, key).to_string());
                        ui.end_row();
                    }
                });
            let peak = v(b, "peak_per_queue");
            let (col, hint) = if peak > CAPACITY {
                (Color32::LIGHT_RED, "预计超限")
            } else if v(b, "queue_upper") > CAPACITY {
                (AMBER, "可能超限")
            } else {
                (MINT, "未超限")
            };
            let upper = v(b, "queue_upper");
            ui.colored_label(col,format!("队列上界  {upper} / {CAPACITY}   {hint}"))
             .on_hover_text("按 dust 和 end_rod 各自的队列估算。其他效果、客户端设置、距离与淘汰会改变实际情况。");
            if self.doc["timeline"]["loop"] == false {
                ui.label(format!(
                    "汇总含错时与尾迹。命令峰在 {} t。底图只显示第一段。",
                    v(b, "peak_tick")
                ));
            }
            if self.perf.instances > 1 {
                ui.label("图表叠加全部实例，画面和逐层分析保持单实例。");
            }
        }
        ui.separator();
        ui.collapsing("图层权重   ·   1 至 4", |ui| {
            ui.label("默认 2。提高权重可在抽稀时多保留该层。");
            let mut p = self.perf.policy.clone();
            for l in self.doc["emitters"].as_array().unwrap() {
                let id = l["id"].as_str().unwrap();
                let mut value = *p.weights.get(id).unwrap_or(&2);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::DragValue::new(&mut value).range(1..=4))
                        .changed()
                    {
                        if value == 2 {
                            p.weights.remove(id);
                        } else {
                            p.weights.insert(id.to_owned(), value);
                        }
                    }
                    ui.add(egui::Label::new(l["label"].as_str().unwrap_or(id)).truncate());
                });
            }
            if ui.button("恢复等权").clicked() {
                p.weights.clear();
            }
            self.apply_policy(p, ui.input(|i| i.pointer.primary_down()));
        });
        ui.label("逐层均匀取点。单条命令的请求数超过剩余额度时整条跳过。");
        ui.colored_label(DIM, "设置随效果另存为 .budget.json");
    }
}
