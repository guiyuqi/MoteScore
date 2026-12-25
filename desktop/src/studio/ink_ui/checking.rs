use super::*;
use mcfx::effect::weave::Continuity;

pub(super) struct Scan {
    doc: Vec<u8>,
    source: usize,
    ink: usize,
    cross: bool,
    policy: mcfx::quality::Policy,
    band: mcfx::quality::Band,
    tail: u32,
    contrast: f64,
    report: Continuity,
}
impl Studio {
    fn scan_current(&self) -> bool {
        self.ink.checks.as_ref().is_some_and(|s| {
            s.cross == self.ink.cross
                && s.source == self.selected
                && s.ink
                    == if s.cross {
                        self.ink.route
                    } else {
                        self.ink.slot
                    }
                && s.policy == self.perf.policy
                && s.band == self.perf.band()
                && s.tail == self.ink.tail
                && s.contrast == self.ink.contrast
                && s.doc == self.snapshot
        })
    }
    pub(super) fn checking_panel(&mut self, ui: &mut Ui, l: &mut Layer, route: Option<&str>) {
        let Some(f) = l.flow.as_mut() else {
            ui.label("先添加沿线、扫光或扩散动画。");
            return;
        };
        ui.colored_label(MINT, "逐刻覆盖　·　最终发射颜色");
        let budget = self.perf.policy.commands;
        if self.perf.policy.active() && self.perf.error.is_none() {
            ui.label(format!(
                "计入抽稀　{} 格　上限 {budget} 条/刻",
                self.perf.distance
            ));
        } else if self.effect.counts.peak > budget as usize {
            ui.colored_label(
                Color32::GOLD,
                format!("原图超过预算 {budget} 条/刻，当前未抽稀"),
            );
        }
        ui.horizontal(|ui| {
            ui.add(
                DragValue::new(&mut self.ink.contrast)
                    .range(0.0..=1.0)
                    .speed(0.005)
                    .prefix("色差 "),
            );
            ui.add(
                DragValue::new(&mut self.ink.tail)
                    .range(0..=60)
                    .prefix("估计余辉 ")
                    .suffix(" 刻"),
            );
        });
        if button(ui, "检查连续性") {
            let id = self.doc["emitters"][self.selected]["id"]
                .as_str()
                .unwrap_or("");
            match self
                .effect
                .continuity(id, self.ink.slot, route, self.ink.contrast, self.ink.tail)
            {
                Ok(report) => {
                    self.ink.checks = Some(Scan {
                        doc: self.snapshot.clone(),
                        source: self.selected,
                        ink: if self.ink.cross {
                            self.ink.route
                        } else {
                            self.ink.slot
                        },
                        cross: self.ink.cross,
                        policy: self.perf.policy.clone(),
                        band: self.perf.band(),
                        tail: self.ink.tail,
                        contrast: self.ink.contrast,
                        report,
                    })
                }
                Err(err) => {
                    self.ink.checks = None;
                    self.message = err.to_string();
                }
            }
        }
        if self.scan_current() {
            let r = &self.ink.checks.as_ref().unwrap().report;
            ui.label(format!(
                "高亮 {}–{} 点　空档 {} 刻",
                r.minimum,
                r.peak,
                r.gaps.len()
            ));
            let current = r.counts.get(self.tick as usize).copied().flatten();
            ui.label(format!(
                "此刻 {}　计入余辉后估计空档 {} 刻",
                current.map_or("—".into(), |n| n.to_string()),
                r.cloud_gaps.len()
            ));
            let next = r
                .gaps
                .iter()
                .copied()
                .find(|t| *t > self.tick)
                .or_else(|| r.gaps.first().copied());
            if let Some(t) = next {
                ui.colored_label(Color32::GOLD, "时间轴橙线标出空档，单程起落也会标记。");
                if button(ui, "定位下一处") {
                    self.jump(t);
                }
            } else {
                ui.colored_label(MINT, "所有有效刻都有高亮");
            }
        } else {
            ui.colored_label(DIM, "修改后重新检查，时间轴显示空档");
        }
        ui.horizontal_wrapped(|ui| {
            if button(ui, "加宽光带") {
                f.width = (f.width * 1.25).min(2.);
            }
            if button(ui, "减慢一档") {
                f.cycles = f.cycles.saturating_sub(1).max(1);
            }
            if button(ui, "连续环行") {
                f.travel = Travel::Loop;
            }
            if l.kind == Kind::Line && f.motion == Motion::Along && l.samples >= 3 {
                hit(ui.checkbox(&mut l.tracking, "跟光采样"), "跟光采样");
            }
        });
        ui.colored_label(DIM,"核对当前源面或整条纹路。统计混色、遮罩及发射选点。余辉按最近有光的时刻估算，未模拟视角遮挡。");
    }
    pub(super) fn check_ticks(
        &self,
        p: &egui::Painter,
        rect: egui::Rect,
        y: f32,
        x: impl Fn(u32) -> f32,
    ) {
        if self.ink.editor == 3 && self.scan_current() {
            let r = &self.ink.checks.as_ref().unwrap().report;
            for &t in &r.gaps {
                let px = x(t);
                if (rect.left()..=rect.right()).contains(&px) {
                    p.vline(
                        px,
                        y - 8.0..=y + 9.,
                        (
                            2.,
                            if r.cloud_gaps.binary_search(&t).is_ok() {
                                Color32::LIGHT_RED
                            } else {
                                Color32::GOLD
                            },
                        ),
                    );
                }
            }
        }
    }
}
