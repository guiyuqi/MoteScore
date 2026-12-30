//! Explicit one-shot comparison. The worker owns an immutable snapshot.
//! Seeking is free, edits to the work or a different active band invalidate it.
use super::*;
use anyhow::{Context, Result};
use mcfx::{
    color::Backdrop,
    effect::{
        Effect,
        cadence::screen::{Fidelity, refine_cameras},
        stroke::refine::SamplingDelta,
    },
    quality::{Band, Policy},
};
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(PartialEq)]
struct Input {
    background: Backdrop,
    bytes: Vec<u8>,
    index: usize,
    band: Band,
    policy: Policy,
}
struct ResultSet {
    before: Vec<Fidelity>,
    after: Vec<Fidelity>,
    sampling: SamplingDelta,
    life: [u64; 2],
}
impl Input {
    fn analyze(&self) -> Result<ResultSet> {
        let mut doc: Value = serde_json::from_slice(&self.bytes)?;
        let l = &mut doc["emitters"][self.index];
        let ids = [l["id"].as_str().context("请选择笔触")?.to_owned()];
        let r = Refine::read(l)?;
        // Compare with the chosen layout, even after freezing a resample.
        if let Some(reference) = r.reference {
            l["refine"] = json!(reference);
        } else {
            l.as_object_mut().context("图层格式错误")?.remove("refine");
        }
        let mut before = Effect::parse(&serde_json::to_vec(&doc)?)?;
        let mut after = Effect::parse(&self.bytes)?;
        before.set_output(&self.policy, self.band)?;
        after.set_output(&self.policy, self.band)?;
        let cameras = refine_cameras();
        Ok(ResultSet {
            before: before.appearance_views(&ids, &cameras, self.background)?,
            after: after.appearance_views(&ids, &cameras, self.background)?,
            sampling: before.sampling_delta(&after)?,
            life: [
                before.lifetime_range().context("原稿负载超限")?.upper,
                after.lifetime_range().context("候选负载超限")?.upper,
            ],
        })
    }
}

#[derive(Default)]
pub(super) struct Check {
    background: Backdrop,
    job: Option<Receiver<(Input, Result<ResultSet>)>>,
    latest: Option<(Input, Result<ResultSet>)>,
}
impl Check {
    pub(super) fn show(&mut self, app: &mut Studio, ui: &mut Ui) {
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(result) => {
                    self.latest = Some(result);
                    self.job = None;
                }
                Err(TryRecvError::Disconnected) => {
                    app.message = "投影分析提前结束，请重试".into();
                    self.job = None;
                }
                Err(TryRecvError::Empty) => {
                    ui.label("正在比较五个机位…");
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(180));
                    return;
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.small("参照背景");
            for bg in Backdrop::ALL {
                ui.selectable_value(&mut self.background, bg, bg.label());
            }
        });
        if button(ui, "比较精修前后") {
            let input = Input {
                background: self.background,
                bytes: app.snapshot.clone(),
                index: app.selected,
                policy: app.perf.policy.clone(),
                band: app.perf.band(),
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            match std::thread::Builder::new()
                .name("mcfx-stroke-views".into())
                .spawn(move || {
                    let result = input.analyze();
                    let _ = tx.send((input, result));
                    ctx.request_repaint();
                }) {
                Ok(_) => {
                    self.job = Some(rx);
                    self.latest = None;
                    ui.ctx().request_repaint();
                }
                Err(e) => app.message = format!("无法启动投影分析 · {e}"),
            }
        }
        ui.small("当前画质，1280×720 预测。点击机位跳至该层最长断口。");
        let Some((input, result)) = &self.latest else {
            return;
        };
        if input.background != self.background
            || input.index != app.selected
            || input.bytes != app.snapshot
            || input.band != app.perf.band()
            || input.policy != app.perf.policy
        {
            ui.colored_label(GOLD, "画面条件已变，请重新比较");
            return;
        }
        let v = match result {
            Ok(v) => v,
            Err(e) => {
                ui.colored_label(GOLD, e.to_string());
                return;
            }
        };
        if v.sampling.identical {
            ui.colored_label(MINT, format!("全作 {} 个点位逐刻一致", v.sampling.compared));
        } else {
            ui.colored_label(
                GOLD,
                format!(
                    "{} 处位置变化　{} 个点未配对",
                    v.sampling.moved, v.sampling.unpaired
                ),
            );
        }
        ui.small(format!(
            "导出变色 {} 处　改粒径 {} 处",
            v.sampling.output_recolored, v.sampling.output_resized
        ))
        .on_hover_text(format!(
            "命令保留六位小数。取整前的颜色差异 {} 处，粒径差异 {} 处。",
            v.sampling.recolored, v.sampling.resized
        ));
        ui.horizontal_wrapped(|ui| {
            for (label, when) in [
                ("首次排布变化", v.sampling.first_change),
                ("首次导出变化", v.sampling.first_output_appearance),
            ] {
                if let Some(t) = when
                    && ui.small_button(format!("{label} · {t} 刻")).clicked()
                {
                    app.jump(t);
                }
            }
        });
        ui.label(format!("全作在场上界　{} → {}", v.life[0], v.life[1]));
        ui.small("直径 px　·　缺口率　·　最长断口 px");
        for (a, b) in v.before.iter().zip(&v.after) {
            ui.separator();
            if b.exposures == 0 {
                ui.small(format!("{}　无可见参考线", b.camera));
                continue;
            }
            let danger = b.mean_gap > a.mean_gap + 0.0001 || b.longest_px > a.longest_px + 0.01;
            ui.horizontal(|ui| {
                let label = format!("{}  ·  {} 刻", b.camera, b.tick);
                if ui.selectable_label(false, label).clicked() {
                    app.jump(b.tick);
                }
                ui.colored_label(
                    if danger { GOLD } else { MINT },
                    format!("{:.1} → {:.1} px", a.mean_diameter_px, b.mean_diameter_px),
                );
            });
            ui.small(format!(
                "{:.1}% → {:.1}%　　{:.1} → {:.1} px",
                a.mean_gap * 100.,
                b.mean_gap * 100.,
                a.longest_px,
                b.longest_px
            ))
            .on_hover_text(format!(
                "最长断口位于弧长 {:.0}% 至 {:.0}%，副本 {}，最长缺失 {} 刻。",
                b.arc[0] * 100.,
                b.arc[1] * 100.,
                b.copy + 1,
                b.missing_ticks
            ));
            let (x, y) = (&a.readability, &b.readability);
            ui.small(format!(
                "估计有效覆盖 {:.1}% → {:.1}%　弱对比 {:.1}%",
                100. * x.effective_coverage,
                100. * y.effective_coverage,
                100. * y.weak_fraction
            ))
            .on_hover_text("按投影面积、寿命、背景色差和前景遮挡加权。点击最弱刻复核背景和余辉。");
            ui.horizontal_wrapped(|ui| {
                if let Some(t) = y.weak_tick
                    && ui.small_button(format!("最弱 · {t} 刻")).clicked()
                {
                    app.jump(t);
                }
                ui.small(format!(
                    "色差 {:.2} → {:.2}　遮挡 {:.1}%",
                    x.contrast,
                    y.contrast,
                    100. * y.occlusion
                ));
            });
            ui.small(format!(
                "亮点重叠 {:.1}%　明度变化 {:.3}　层间色差 {}",
                y.glare * 100.,
                y.flicker,
                y.separation.map_or("—".to_owned(), |v| format!("{v:.2}"))
            ));
        }
        ui.small("按彩尘投影和寿命估计，不含地形、光照和光影。亮度变化也可能来自刻意的动画。");
    }
}
