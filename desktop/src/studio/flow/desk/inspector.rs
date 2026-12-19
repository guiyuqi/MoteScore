use super::*;
impl Desk {
    fn coach(&mut self, ui: &mut Ui) {
        let Some(step) = self.guide else { return };
        let (description, ready) = match step {
            0 => (
                "拖动半径，观察闪光如何贴合边界。",
                (self.doc.radius - 2.5).abs() > 0.001,
            ),
            1 => ("把预警时长调到 40 t，检查命中时刻。", self.doc.span == 40),
            2 => ("同时启动 16 个实例，查看闪光缺口。", self.doc.copies == 16),
            3 => (
                "启用轮廓保障，确认停发数归零。",
                self.doc.minimum > 0 && self.test_run.summary["missed_frames"] == 0,
            ),
            _ => ("导出单个效果，战斗测试副本单独保留。", true),
        };
        Frame::NONE
            .fill(TINT)
            .corner_radius(7.)
            .inner_margin(12.)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(MINT, format!("跟做   {} / 5", step + 1));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("退出").clicked() {
                            self.guide = None;
                        }
                    });
                });
                ui.label(description);
                ui.horizontal(|ui| {
                    if ui
                        .button(if step == 4 {
                            "完成"
                        } else if ready {
                            "下一步"
                        } else {
                            "跳过此步"
                        })
                        .clicked()
                    {
                        self.guide = (step < 4).then_some(step + 1);
                        match step {
                            0 => self.change(1, 2),
                            1 | 2 => self.change(2, 1),
                            3 => self.change(3, 0),
                            _ => {}
                        }
                    }
                    if ready && step < 4 {
                        ui.colored_label(MINT, "已完成");
                    }
                    if step > 0 && ui.button("上一步").clicked() {
                        self.guide = Some(step - 1);
                        let (task, group) = [(0, 0), (1, 2), (2, 1), (2, 1)][step - 1];
                        self.change(task, group);
                    }
                });
            });
        ui.add_space(9.);
    }
    pub(super) fn inspector(&mut self, ui: &mut Ui, root: &Path, leave: &mut Option<Leave>) {
        self.coach(ui);
        let group = self.tools[self.task];
        let label = match (self.task, group) {
            (0, 0) if self.doc.warning() => "预警范围",
            (0, 0) => self.doc.title(),
            (0, 1) => "粒子外观",
            (0, 2) => "发射节奏",
            (0, 3) => "方向与位移",
            (0, 4) => "动画时长",
            (1, 0) => "场景片段",
            (1, 1) => "摆放位置",
            (1, 3) => "空间锚定",
            (1, _) => "事件回调",
            (2, 0) => "单次效果",
            (2, 1) => "同时启动",
            (2, _) => "Observer",
            (3, 0) => "数据包   ·   1.21.8",
            _ => "发布清单",
        };
        ui.label(RichText::new(label).strong().size(18.));
        ui.add_space(7.);
        let r = &mut self.doc;
        let warn = r.warning();
        match (self.task, group) {
            (1, 3) => self.anchors(ui),
            (0, 0) if r.kind == 7 => {
                ui.label("两端随实体移动，按距离等分。");
                slider(ui, "采样点", &mut r.points, 6, 128, " 颗");
                slider(ui, "连线高度", &mut r.offset[1], -16., 16., " 格");
                if panels::large(ui, "调整两端路线", false) {
                    self.change(1, 3);
                }
            }
            (0, 0) => {
                if warn {
                    ui.colored_label(DIM, "形状");
                    choice(ui, &mut r.kind, &[(0, "圆环"), (1, "扇形"), (2, "直线")]);
                }
                slider(
                    ui,
                    if matches!(r.kind, 2 | 5) {
                        "长度"
                    } else {
                        "半径"
                    },
                    &mut r.radius,
                    0.25,
                    12.,
                    " 格",
                );
                if r.kind == 1 {
                    slider(ui, "张角", &mut r.angle, 15, 300, "°");
                }
                if r.kind == 2 {
                    slider(ui, "宽度", &mut r.width, 0.4, 6., " 格");
                }
                ui.add_space(6.);
                if warn {
                    ui.colored_label(MINT, "预警与命中共用尺寸");
                } else {
                    ui.colored_label(
                        DIM,
                        [
                            "",
                            "",
                            "",
                            "星点向外散开",
                            "十字向上浮动",
                            "箭头沿局部 Z 轴移动",
                            "圆环从中心向外扩散",
                            "两端连线",
                            "移动时保持圆环大小",
                        ][r.kind],
                    );
                }
                ui.add_space(10.);
                let title = format!("调整疏密   ·   {} 颗   ›", r.points);
                if panels::large(ui, &title, false) {
                    self.change(0, 2);
                }
            }
            (0, 1) => {
                ui.horizontal(|ui| {
                    ui.label(if warn { "预警颜色" } else { "粒子颜色" });
                    let mut rgb = r.color.map(|x| (x * 255.).round() as u8);
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        r.color = rgb.map(|x| f64::from(x) / 255.);
                    }
                });
                ui.horizontal(|ui| {
                    for c in [
                        [1., 0.48, 0.09],
                        [1., 0.23, 0.2],
                        [0.25, 0.8, 1.],
                        [0.23, 1., 0.57],
                        [0.82, 0.55, 1.],
                    ] {
                        let [a, b, d] = c.map(|x| (x * 255.) as u8);
                        if ui
                            .add_sized([30., 24.], Button::new("").fill(Color32::from_rgb(a, b, d)))
                            .clicked()
                        {
                            r.color = c;
                        }
                    }
                });
                slider(ui, "粒子大小", &mut r.scale, 0.2, 3., " 倍");
                if warn {
                    ui.colored_label(DIM, "命中时闪白，大小随预警联动。");
                }
            }
            (0, 2) => {
                slider(ui, "间隔", &mut r.every, 1, 12, " t");
                slider(ui, "每次发射", &mut r.points, 6, 128, " 颗");
                if warn {
                    slider(ui, "命中闪光", &mut r.flash, 6, 128, " 颗");
                }
                pair(ui, "重复次数", r.span.div_ceil(r.every), MINT);
                if !warn && r.every >= r.span {
                    ui.colored_label(AMBER, "间隔大于等于时长，只会发射一次。");
                }
            }
            (0, 3) | (1, 1) if r.binding.is_some() => {
                slider(ui, "粒子高度", &mut r.offset[1], -16., 16., " 格");
                ui.colored_label(DIM, "水平位置和方向来自绑定。判定以脚下为基准。");
                if panels::large(ui, "调整锚定与路线", false) {
                    self.change(1, 3);
                }
            }
            (0, 3) | (1, 1) => {
                slider(ui, "水平旋转", &mut r.yaw, -180, 180, "°");
                for (x, name) in r
                    .offset
                    .iter_mut()
                    .zip(["左右   X", "高度   Y", "前后   Z"])
                {
                    slider(ui, name, x, -16., 16., " 格");
                }
                if ui.button("重置位置").clicked() {
                    r.offset = [0., 0.15, 0.];
                    r.yaw = 0;
                }
            }
            (0, 4) | (1, 2) => {
                if warn {
                    pair(ui, "预警  ·  warn", format!("{} t", r.delay), DIM);
                }
                pair(
                    ui,
                    if warn {
                        "命中  ·  hit"
                    } else {
                        "触发  ·  trigger"
                    },
                    format!("{} t", r.event()),
                    MINT,
                );
                slider(
                    ui,
                    if warn { "预警时长" } else { "发射时长" },
                    &mut r.span,
                    4,
                    120,
                    " t",
                );
                if warn {
                    if let Some(b) = &mut r.binding
                        && let Some(lock) = &mut b.lock
                    {
                        *lock = (*lock).min(r.delay + r.span);
                    }
                    ui.colored_label(DIM, "闪光与命中回调同步移动。");
                    let event = r.event();
                    if ui.button("跳到命中").clicked() {
                        self.seek(event);
                    }
                } else {
                    ui.colored_label(DIM, "特效在触发时开始，结束后保留 4 t。");
                }
                ui.add_space(8.);
                ui.colored_label(DIM, "回调只提供触发时刻，伤害与治疗逻辑由游戏工程接入。");
            }
            (1, 0) => {
                pair(ui, "片段", r.title(), PAPER);
                slider(ui, "出场时间", &mut r.delay, 0, 100, " t");
                if let Some(b) = &mut r.binding
                    && let Some(lock) = &mut b.lock
                {
                    *lock = (*lock).min(r.delay + r.span);
                }
                pair(ui, "结束", format!("{} t", r.end()), MINT);
                if r.binding.is_some() {
                    ui.colored_label(
                        AMBER,
                        "多轨副本仅包含局部图案。锚定与命中请从本作品或战斗模拟器导出。",
                    );
                }
                ui.add_space(14.);
                if panels::large(ui, "转到多轨编排", false) {
                    *leave = Some(Leave::Scene);
                }
                ui.colored_label(
                    DIM,
                    "保存此作品，在独立场景副本中继续。双击片段可编辑源效果。",
                );
            }
            (2, 0) => {
                pair(
                    ui,
                    "总发射点",
                    &self.run.summary["particle_commands"],
                    PAPER,
                );
                pair(ui, "单刻峰值", &self.run.summary["peak_sites"], MINT);
                pair(ui, "队列上界", &self.run.summary["queue_upper"], PAPER);
                ui.colored_label(DIM, "估算包含余辉，实际可见数量取决于客户端。");
                ui.add_space(12.);
                if panels::large(ui, "模拟同时启动", false) {
                    self.change(2, 1);
                }
            }
            (2, 1) => {
                ui.colored_label(DIM, "实例数");
                choice(
                    ui,
                    &mut r.copies,
                    &[(1, "1"), (2, "2"), (4, "4"), (8, "8"), (16, "16")],
                );
                ui.add_space(7.);
                let total = self.test.casts.len();
                let counts = |miss: usize| format!("{miss} / {total}");
                let color = |n: usize| if n == 0 { MINT } else { AMBER };
                pair(
                    ui,
                    "峰值 / 单刻上限",
                    format!(
                        "{} / {}",
                        self.test_run.summary["peak_sites"], self.test.commands
                    ),
                    PAPER,
                );
                let cut = r.event() as usize;
                if warn {
                    let pre = &self.test_run.rows[..cut.min(self.test_run.rows.len())];
                    let missing = (1..=total)
                        .filter(|i| {
                            !pre.iter()
                                .any(|row| row.tiers[i - 1].is_some_and(|q| q > 0))
                        })
                        .count();
                    let hit = self
                        .test_run
                        .rows
                        .get(cut)
                        .map_or(0, |row| row.missed.len());
                    pair(ui, "全程无预警", counts(missing), color(missing));
                    pair(ui, "未发出命中闪光", counts(hit), color(hit));
                }
                let missed = self.test_run.summary["missed_frames"].as_u64().unwrap_or(0) as usize;
                pair(ui, "整次停发", format!("{missed} 次"), color(missed));
                if let Some((t, slot)) = self
                    .test_run
                    .rows
                    .iter()
                    .enumerate()
                    .find_map(|(t, row)| row.missed.first().map(|i| (t, i)))
                    && ui
                        .button(format!("定位首处   {t} t  ·  第 {slot} 区"))
                        .clicked()
                {
                    self.playing = false;
                    self.t = t as u32;
                }
                ui.add_space(6.);
                if r.minimum == 0 {
                    let n = (r.limit / r.copies as u32).clamp(1, 6) as u8;
                    if panels::large(ui, &format!("启用轮廓保障   ·   {n} 点"), true) {
                        r.minimum = n;
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.label("每层保底");
                        ui.add(DragValue::new(&mut r.minimum).range(1..=64).suffix(" 点"));
                        if ui.button("关闭").clicked() {
                            r.minimum = 0;
                        }
                    });
                    if self.test_run.first_failure.is_some() {
                        ui.colored_label(AMBER, "保障不足。请提高预算、错峰或减少实例。");
                    } else {
                        ui.colored_label(MINT, "已保留发射点，请复核实机辨识度。");
                    }
                }
                ui.collapsing("预算与间隔", |ui| {
                    slider(ui, "单刻上限", &mut r.limit, 1, 4096, "");
                    r.refill = r.refill.min(r.limit);
                    slider(ui, "每刻恢复", &mut r.refill, 1, r.limit, "");
                    pair(ui, "中心间距", format!("{:.1} 格", r.spacing()), DIM);
                    if ui.button("恢复默认预算").clicked() {
                        r.limit = 100;
                        r.refill = 40;
                    }
                });
                ui.colored_label(DIM, "近景估算，只影响测试副本。");
                if ui.link("转到战斗模拟器，单独调节每个实例").clicked() {
                    *leave = Some(Leave::Arena);
                }
            }
            (2, _) => {
                ui.label("可信 WSL 工作区");
                ui.text_edit_singleline(&mut self.workspace);
                ui.colored_label(
                    DIM,
                    "专用服采集俯视与广角各一轮。保持客户端可见，或拖入 profile.zip。",
                );
                let title = format!("采集   ·   {} 个实例", r.copies);
                ui.add_enabled_ui(
                    self.job.is_none() && self.test_run.first_failure.is_none(),
                    |ui| {
                        if panels::large(ui, &title, true) {
                            self.publish(root, true, true);
                        }
                    },
                );
                if self.test_run.first_failure.is_some() {
                    ui.colored_label(AMBER, "请先解决轮廓保障不足。");
                }
                ui.label(&self.report);
            }
            (3, 0) => {
                pair(ui, "作品", r.title(), PAPER);
                pair(ui, "发布范围", "单次效果", MINT);
                let cmd = format!("/function fx{}:spawn", r.id());
                if let Some(b) = &r.binding {
                    let ns = format!("fx{}", r.id());
                    ui.colored_label(MINT, "实战 · 以施法者身份调用");
                    if b.needs_target() {
                        ui.label(format!("首次选取最近的 {ns}.target，之后保持绑定。"));
                    }
                    if r.warning() {
                        ui.label(format!("只判定 {ns}.hurt，排除施法者。"));
                    }
                    let entry = format!("/execute as @s at @s run function {ns}:live/1");
                    if ui.button("复制实战命令").on_hover_text(&entry).clicked() {
                        ui.ctx().copy_text(entry);
                    }
                    ui.separator();
                    ui.label("排练 · 只判定模拟目标");
                }
                ui.add_space(9.);
                if panels::large(ui, "导出单个效果 ZIP", true) {
                    self.publish(root, false, false);
                }
                ui.monospace(&cmd);
                if ui.button("复制播放命令").clicked() {
                    ui.ctx().copy_text(cmd);
                }
                ui.add_space(14.);
                ui.separator();
                let n = self.test.casts.len();
                if let Some((t, slot)) = self.test_run.first_failure {
                    ui.colored_label(
                        AMBER,
                        format!("第 {slot} 区 {t} t 保障不足，已阻止测试包导出。"),
                    );
                    if ui.button("返回并发模拟").clicked() {
                        self.change(2, 1);
                        self.seek(t as u32);
                    }
                } else {
                    if self.test_run.summary["missed_frames"] != 0 {
                        ui.colored_label(AMBER, "测试存在停发，可在并发模拟中启用保障。");
                    }
                    if panels::large(ui, &format!("另存测试包   ·   {n} 个实例"), false) {
                        self.publish(root, true, false);
                    }
                }
                ui.colored_label(DIM, "单次包与测试包共用命名空间，只启用其中一个。");
            }
            _ => {
                let id = r.id();
                for ext in ["practice.json", "mcfx.json", "scene.json", "battle.json"] {
                    ui.monospace(format!("{id}.{ext}"));
                }
                ui.monospace(format!("{id}-1.21.8.zip"));
                ui.monospace("report.json");
                ui.add_space(6.);
                ui.colored_label(
                    DIM,
                    "ZIP 放进存档 datapacks 目录。源文件留在本地，拖入 .practice.json 继续修改。",
                );
            }
        }
    }
}
