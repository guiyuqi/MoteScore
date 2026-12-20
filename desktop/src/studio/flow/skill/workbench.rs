//! The draft only contains authoring controls. Never copy resolved assets
//! back into the project when accepting the proposed settings.
use super::*;
use mcfx::skill::fidelity::{Contour, LEVELS, Mode as Rate, Quality as Policy};

#[derive(Clone, PartialEq)]
struct Draft {
    policy: Policy,
    cap: u32,
    tracks: Vec<Option<Contour>>,
}
impl Draft {
    fn from(s: &Skill) -> Self {
        Self {
            policy: s.quality.unwrap_or(Policy {
                adaptive: true,
                ..Policy::default()
            }),
            cap: s.budget,
            tracks: s.tracks.iter().map(|t| t.contour).collect(),
        }
    }
    fn apply(&self, d: &mut Skill) {
        d.quality = Some(self.policy);
        d.budget = self.cap;
        for (k, c) in d.tracks.iter_mut().zip(&self.tracks) {
            k.contour = *c;
        }
    }
}
#[derive(Default)]
pub(super) struct Bench {
    key: String,
    original: Option<Run>,
    draft: Option<Draft>,
    candidate: Option<Run>,
    failed: Option<String>,
    painters: [Simulation; 2],
    selection: Vec<String>,
    members: Option<Vec<(String, String)>>,
    minimum: Option<Result<(u32, u32), String>>,
    commands: u32,
    requests: u32,
    graph: usize,
}
fn panel() -> Frame {
    Frame::NONE.fill(BG).inner_margin(15.)
}
fn num(ui: &mut Ui, title: &str, v: &mut u32, max: u32) {
    ui.horizontal(|ui| {
        ui.label(title);
        ui.add(DragValue::new(v).range(1..=max));
    });
}
impl Bench {
    fn open(&mut self, p: &SkillPlan) -> Result<()> {
        if self.key == p.revision {
            return Ok(());
        }
        let mut s = p.doc.clone();
        self.draft = None;
        self.failed = None;
        self.candidate = None;
        self.painters = Default::default();
        s.quality = None;
        s.budget = 2048;
        self.original = Some(s.resolve(None)?.simulate()?);
        self.commands = p.doc.budget;
        self.requests = p.doc.quality.unwrap_or_default().requests;
        self.selection.clear();
        self.members = None;
        self.minimum = None;
        self.key = p.revision.clone();
        Ok(())
    }
    fn prepare(&mut self, p: &SkillPlan, d: &Draft) {
        if self.draft.as_ref() == Some(d) {
            return;
        }
        let mut doc = p.doc.clone();
        d.apply(&mut doc);
        self.draft = Some(d.clone());
        self.painters[1] = Default::default();
        self.candidate = None;
        self.failed = None;
        match doc.resolve(None).and_then(|p| p.simulate()) {
            Ok(run) => self.candidate = Some(run),
            Err(e) => self.failed = Some(format!("{e:#}")),
        }
    }
    fn settings(&self, ui: &mut Ui, d: &mut Draft, doc: &Skill) {
        ui.heading("画质优化工作台");
        ui.colored_label(DIM, "先试调，满意后应用到技能。");
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut d.policy.mode, Rate::Static, "静态分级");
            ui.selectable_value(&mut d.policy.mode, Rate::Dynamic, "动态调度");
        });
        ui.checkbox(&mut d.policy.adaptive, "开启轨迹自适应采样")
            .on_hover_text("只影响本次技能，沿用图案的误差和间距设置。关闭时使用源图案设置。");
        ui.label(if d.policy.mode == Rate::Static {
            "固定画质"
        } else {
            "画质上限"
        });
        ui.horizontal_wrapped(|ui| {
            for (j, label) in LEVELS.iter().enumerate() {
                ui.selectable_value(&mut d.policy.level, j as u8, *label);
            }
        });
        ui.separator();
        ui.strong("每刻预算");
        num(ui, "粒子命令", &mut d.cap, 2048);
        num(ui, "请求颗数", &mut d.policy.requests, 262144);
        ui.horizontal_wrapped(|ui| {
            let stats = &self.original.as_ref().unwrap().playback.stats;
            for pct in [50, 75, 100] {
                if ui.small_button(format!("峰值 {pct}%")).clicked() {
                    let scale =
                        |key: &str| (stats[key].as_u64().unwrap() as u32 * pct).div_ceil(100);
                    d.cap = scale("peak_sites").clamp(1, 2048);
                    d.policy.requests = scale("peak_requested").clamp(1, 262144);
                }
            }
        });
        ui.collapsing("关键轮廓保护", |ui| {
            ui.colored_label(DIM, "每层保留的主轮廓点数，以及同一档内的优先级。3 最高。");
            egui::Grid::new("quality-weights")
                .striped(true)
                .show(ui, |ui| {
                    ui.label("视觉轨");
                    ui.label("保底");
                    ui.label("优先级");
                    ui.end_row();
                    for (k, v) in doc.tracks.iter().zip(&mut d.tracks) {
                        if !matches!(k.action, Cue::Visual { .. }) {
                            continue;
                        }
                        ui.add(egui::Label::new(&k.label).truncate())
                            .on_hover_text(&k.label);
                        let mut c = v.unwrap_or_default();
                        let a = ui.add(DragValue::new(&mut c.points).range(0..=32));
                        let b = ui.add(DragValue::new(&mut c.priority).range(0..=3));
                        if a.changed() || b.changed() {
                            *v = Some(c);
                        }
                        ui.end_row();
                    }
                });
        });
    }
    fn shared(&mut self, ui: &mut Ui, p: Option<&Project>, doc: &Skill) -> bool {
        let mut export = false;
        ui.collapsing("多技能共享预算", |ui| {
            let Some(p) = p else {
                ui.label("从工程打开技能后，可勾选同一工程的其他动态技能。");
                return;
            };
            if !doc.quality.is_some_and(|q| q.mode == Rate::Dynamic) {
                ui.label("先应用动态调度再加入共享包。");
                return;
            }
            ui.label("选择同一工程的动态技能。先分配所有保底，再逐档增加细节。");
            num(ui, "合计命令", &mut self.commands, 16384);
            num(ui, "合计颗数", &mut self.requests, 2097152);
            if ui.small_button("刷新工程技能").clicked() {
                self.members = None;
                self.minimum = None;
                self.selection.clear();
            }
            let members = self.members.get_or_insert_with(|| {
                p.skills
                    .iter()
                    .filter(|s| **s != doc.id)
                    .filter_map(|id| {
                        let other = Skill::parse(&p.read_skill(id).ok()?).ok()?;
                        (other.quality?.mode == Rate::Dynamic).then(|| (id.clone(), other.label))
                    })
                    .collect()
            });
            if members.is_empty() {
                ui.label("工程中没有可加入的动态技能。");
            }
            for (id, label) in members {
                let mut yes = self.selection.contains(id);
                ui.add_enabled_ui(yes || self.selection.len() < 7, |ui| {
                    if ui
                        .checkbox(&mut yes, label.as_str())
                        .on_hover_text(id.as_str())
                        .changed()
                    {
                        self.minimum = None;
                        if yes {
                            self.selection.push(id.clone());
                        } else {
                            self.selection.retain(|s| s != id);
                        }
                    }
                });
            }
            if self.selection.is_empty() {
                return;
            }
            let floor = self.minimum.get_or_insert_with(|| {
                let mut sum = (0, 0);
                let mut check = || -> Result<_> {
                    for id in std::iter::once(&doc.id).chain(&self.selection) {
                        let run = if id == &doc.id {
                            doc.clone()
                        } else {
                            Skill::parse(&p.read_skill(id)?)?
                        }
                        .resolve(Some(p))?
                        .simulate()?;
                        ensure!(
                            !run.quality.is_empty() && run.quality.iter().all(|l| l.missing == 0),
                            "请检查技能 {id} 的画质与保底"
                        );
                        sum.0 += run
                            .quality
                            .iter()
                            .map(|l| l.minimum)
                            .max()
                            .unwrap_or_default();
                        sum.1 += run
                            .quality
                            .iter()
                            .map(|l| l.min_requests)
                            .max()
                            .unwrap_or_default();
                    }
                    Ok(sum)
                };
                check().map_err(|e| e.to_string())
            });
            let enough = match floor {
                Ok((a, b)) => {
                    let fits = self.commands >= *a && self.requests >= *b;
                    ui.colored_label(
                        if fits { MINT } else { AMBER },
                        format!("共享保底   {a} 条 / {b} 颗"),
                    );
                    if !fits && ui.button("补足保底").clicked() {
                        self.commands = self.commands.max(*a);
                        self.requests = self.requests.max(*b);
                    }
                    fits
                }
                Err(e) => {
                    ui.colored_label(Color32::LIGHT_RED, e.as_str());
                    false
                }
            };
            export = ui
                .add_enabled(enough, Button::new("导出共享包    /    fxteam"))
                .clicked();
        });
        export
    }
    fn group(&self, p: &Project, plan: &SkillPlan, doc: &Skill, root: &Path) -> Result<PathBuf> {
        let first = doc.resolve(Some(p))?;
        ensure!(first.revision == plan.revision, "素材已更新，请先刷新");
        let mut plans = vec![first];
        for id in &self.selection {
            plans.push(Skill::parse(&p.read_skill(id)?)?.resolve(Some(p))?);
        }
        let pack = pack::ensemble("fxteam", &plans, self.commands, self.requests)?;
        let dir = arena::folder(root, "fxteam")?;
        let zip = dir.join("fxteam-1.21.8.zip");
        pack.write_zip(&zip, false)?;
        pack.write_zip(&zip, true)?;
        fs::write(
            dir.join("members.json"),
            serde_json::to_vec_pretty(&pack.stats)?,
        )?;
        Ok(zip)
    }
    fn graph(&mut self, ui: &mut Ui, t: usize) -> Option<u32> {
        let [a, b] = [self.original.as_ref()?, self.candidate.as_ref()?];
        let d = self.draft.as_ref()?;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.graph, 0, "命令");
            ui.selectable_value(&mut self.graph, 1, "请求颗数");
            ui.colored_label(AMBER, "原图");
            ui.colored_label(MINT, "试调");
            ui.colored_label(DIM, "单轮负载   ·   拖动定位");
        });
        let cap = if self.graph == 0 {
            d.cap
        } else {
            d.policy.requests
        };
        let value = |r: &mcfx::flight::Frame| {
            if self.graph == 0 {
                r.commands
            } else {
                r.requested
            }
        };
        let max = [a, b]
            .into_iter()
            .flat_map(|r| &r.playback.rows)
            .map(value)
            .max()
            .unwrap_or(0)
            .max(1);
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 100.), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 5., DEEP);
        let plot = rect.shrink2(vec2(10., 12.));
        let last = (b.playback.rows.len() - 1).max(1) as f32;
        let x = |i: usize| plot.left() + plot.width() * i as f32 / last;
        let y = |v: u32| plot.bottom() - plot.height() * v as f32 / max as f32;
        for (run, col) in [(a, AMBER), (b, MINT)] {
            let curve = run
                .playback
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| pos2(x(i), y(value(r))))
                .collect();
            p.add(egui::Shape::line(curve, Stroke::new(1.8_f32, col)));
        }
        if cap <= max {
            p.hline(
                plot.x_range(),
                y(cap),
                Stroke::new(1_f32, Color32::LIGHT_RED),
            );
        }
        for (i, l) in b.quality.iter().enumerate() {
            if l.missing > 0 {
                p.circle_filled(pos2(x(i), plot.top()), 3., Color32::LIGHT_RED);
            }
        }
        p.vline(x(t), plot.y_range(), Stroke::new(1_f32, Color32::WHITE));
        p.text(
            plot.left_top(),
            Align2::LEFT_TOP,
            max,
            FontId::monospace(12.),
            DIM,
        );
        p.text(
            plot.right_top(),
            Align2::RIGHT_TOP,
            format!("上限 {cap}"),
            FontId::monospace(12.),
            DIM,
        );
        response
            .interact_pointer_pos()
            .filter(|_| response.clicked() || response.dragged())
            .map(|v| (((v.x - plot.left()) / plot.width()).clamp(0., 1.) * last).round() as u32)
    }
}

impl StudioSkill {
    #[cfg(test)]
    pub(crate) fn demo_bench(&mut self) {
        self.tab = 5;
    }
    pub(super) fn quality_ui(
        &mut self,
        ctx: &egui::Context,
        root: &Path,
        invert: bool,
        enabled: bool,
    ) {
        if let Err(e) = self.bench.open(&self.plan) {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.colored_label(Color32::LIGHT_RED, e.to_string());
            });
            return;
        }
        let mut draft = self
            .bench
            .draft
            .clone()
            .unwrap_or_else(|| Draft::from(&self.doc));
        let mut apply = false;
        let mut remove = false;
        let mut group = false;
        let mut publish = false;
        let mut seek = None;
        egui::SidePanel::right("quality-controls")
            .default_width(290.)
            .width_range(265. ..=390.)
            .frame(panel())
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        self.bench.settings(ui, &mut draft, &self.doc);
                        self.bench.prepare(&self.plan, &draft);
                        ui.separator();
                        let mut ok = false;
                        if let Some(r) = &self.bench.candidate {
                            let q = &r.playback.stats["quality"];
                            ui.label(format!(
                                "轮廓保底峰值   {} 条  /  {} 颗",
                                q["minimum_commands"], q["minimum_requests"]
                            ));
                            if let Some(t) = q["first_missing"].as_u64() {
                                ui.colored_label(
                                    Color32::LIGHT_RED,
                                    if draft.policy.mode == Rate::Static {
                                        "静态档位超支，请降档或加预算"
                                    } else {
                                        "关键轮廓超支，无法应用"
                                    },
                                );
                                if ui.button(format!("定位到第 {t} 刻")).clicked() {
                                    seek = Some(t as u32);
                                }
                            } else {
                                ok = true;
                                ui.colored_label(
                                    MINT,
                                    format!("保底 {} 批   ·   未漏发", q["protected"]),
                                );
                            }
                        }
                        if let Some(msg) = &self.bench.failed {
                            ui.colored_label(Color32::LIGHT_RED, msg);
                        }
                        let dirty = self.doc.quality.is_none() || Draft::from(&self.doc) != draft;
                        ui.horizontal_wrapped(|ui| {
                            apply = ui
                                .add_enabled(
                                    ok && dirty,
                                    Button::new(RichText::new("应用到技能").color(INK))
                                        .fill(MINT)
                                        .stroke(Stroke::NONE),
                                )
                                .clicked();
                            if ui.button("重置试调").clicked() {
                                self.bench.draft = None;
                            }
                            if self.doc.quality.is_some() {
                                remove = ui.button("关闭调度").clicked();
                            }
                        });
                        if dirty {
                            ui.colored_label(AMBER, "试调中，保存前请先应用。");
                        }
                        ui.add_enabled_ui(!dirty && ok, |ui| {
                            publish = ui.button("导出并用 Observer 测试").clicked();
                            group = self.bench.shared(ui, self.project.as_ref(), &self.doc);
                        });
                        if let Some(e) = &self.error {
                            ui.colored_label(Color32::LIGHT_RED, e);
                        }
                        if let Some(p) = &self.last {
                            ui.colored_label(MINT, p.display().to_string());
                        }
                        if self.job.is_some() {
                            ui.colored_label(AMBER, "正在生成作品或采样…");
                        }
                    });
                });
            });
        if let Some(t) = seek {
            self.seek(t);
        }
        egui::CentralPanel::default()
            .frame(panel())
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(if self.playing { "暂停" } else { "播放" })
                            .clicked()
                        {
                            self.playing = !self.playing;
                            self.clock = Instant::now();
                        }
                        ui.strong(&self.doc.label);
                        ui.label(format!("第 {} 刻", self.t));
                        if ui.button("适配视角").clicked() {
                            self.camera = lens(self.bench.original.as_ref().unwrap());
                        }
                    });
                    if self.bench.candidate.is_none() {
                        return;
                    }
                    let t = (self.t % self.plan.period) as usize;
                    let a = self.bench.original.as_ref().unwrap();
                    let b = self.bench.candidate.as_ref().unwrap();
                    let height = (ui.available_height() - 246.).max(90.);
                    let atlas = self.atlas.get_or_insert_with(|| Atlas::upload(ctx, None));
                    ui.columns(2, |col| {
                        for (i, (run, label, tint)) in [(a, "源图案", AMBER), (b, "试调效果", MINT)]
                            .into_iter()
                            .enumerate()
                        {
                            let u = &mut col[i];
                            let row = &run.playback.rows[t];
                            let stats = &run.playback.stats;
                            u.colored_label(
                                tint,
                                format!("{label}    {} 条  /  {} 颗", row.commands, row.requested),
                            );
                            let (r, resp) = u.allocate_exact_size(
                                vec2(u.available_width(), height),
                                Sense::click_and_drag(),
                            );
                            self.camera.navigate(&resp, invert);
                            if resp.double_clicked() {
                                self.camera = lens(a);
                            }
                            u.painter().rect_filled(r, 6., DEEP);
                            let sim = &mut self.bench.painters[i];
                            match sim.flight(&run.playback, self.t, self.doc.training.rounds) {
                                Ok(()) => sim.paint(u, r, self.camera, atlas),
                                Err(e) => {
                                    u.colored_label(Color32::LIGHT_RED, e.to_string());
                                }
                            }
                            u.label(format!(
                                "峰值 {} 条 / {} 颗    共 {} 条",
                                stats["peak_sites"],
                                stats["peak_requested"],
                                stats["particle_commands"]
                            ));
                        }
                    });
                    let total = |r: &Run| r.playback.stats["particle_commands"].as_f64().unwrap();
                    ui.horizontal_wrapped(|ui| {
                        if a.playback.stats["dropped_sites"] != 0 {
                            ui.colored_label(AMBER, "源图案超过 2048 条，基线不完整");
                        } else if total(a) > 0. {
                            ui.colored_label(
                                MINT,
                                format!("命令变化 {:+.1}%", (total(b) / total(a) - 1.) * 100.),
                            );
                        }
                        ui.label(format!(
                            "本刻各档增量   {}",
                            b.quality[t].levels.map(|v| v.to_string()).join("   /   ")
                        ));
                    });
                    if let Some(t) = self.bench.graph(ui, t) {
                        self.seek(
                            self.t / self.plan.period * self.plan.period
                                + t.min(self.plan.period - 1),
                        );
                    }
                    ui.colored_label(
                        DIM,
                        "左右视角同步   ·   拖动旋转，滚轮缩放，双击复位   ·   空格播放",
                    );
                });
            });
        if apply || remove {
            self.commit();
            let before = self.doc.clone();
            if remove {
                self.doc.quality = None;
            } else {
                draft.apply(&mut self.doc);
            }
            self.update(before);
            self.commit();
        }
        if publish {
            self.tab = 3;
            self.publish(root, true);
        }
        if group && let Some(p) = &self.project {
            self.error = None;
            self.last = None;
            match self.bench.group(p, &self.plan, &self.doc, root) {
                Ok(path) => self.last = Some(path),
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_preview_is_private_until_one_undoable_apply() -> Result<()> {
        let root = Path::new(".");
        let s = Skill::veil(1, 0);
        let mut e = StudioSkill::new(s.clone(), None, root)?;
        e.demo_bench();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            e.draw(ctx, root, false);
        });
        let mut d = e.bench.draft.clone().unwrap();
        d.cap = 1;
        e.bench.prepare(&e.plan, &d);
        assert!(
            e.bench
                .candidate
                .as_ref()
                .unwrap()
                .quality
                .iter()
                .any(|l| l.missing > 0)
        );
        assert_eq!(s, e.doc);
        d.cap = 24;
        d.policy.requests = 34;
        d.tracks[0] = Some(Contour {
            points: 4,
            priority: 3,
        });
        e.bench.prepare(&e.plan, &d);
        let preview = e.bench.candidate.as_ref().unwrap().playback.stats.clone();
        d.apply(&mut e.doc);
        e.update(s.clone());
        e.commit();
        assert_eq!(e.run.playback.stats, preview);
        assert_eq!(s.assets, e.doc.assets);
        e.history(true);
        assert_eq!(s, e.doc);
        Ok(())
    }
}
