//! Explicit one-shot comparison. The worker owns an immutable snapshot.
//! Seeking is free, edits to the work or a different active band invalidate it.
use super::*;
use anyhow::{Context, Result};
use mcfx::{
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
            before: before.refine_views(&ids, &cameras)?,
            after: after.refine_views(&ids, &cameras)?,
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
        if button(ui, "比较精修前后") {
            let input = Input {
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
        if input.index != app.selected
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
        ui.horizontal_wrapped(|ui| {
            for (label, when) in [
                ("首次排布变化", v.sampling.first_change),
                ("首次外观变化", v.sampling.first_appearance),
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
        }
        ui.small("几何投影考虑原版寿命、漂浮与遮罩。颜色对比、光影、网络和随机寿命请结合实机。");
    }
}
