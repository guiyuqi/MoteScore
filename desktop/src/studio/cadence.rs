//! Preview the measured client clock with current geometry, without retiming the document.
use super::*;
use mcfx::observer::{Cadence, Profile};
pub(super) struct Playback {
    id: String,
    duration: u32,
    pub active: bool,
    index: usize,
    choices: Vec<(String, Cadence)>,
}
impl Playback {
    pub fn read(path: &Path, doc: &Value) -> Result<Self> {
        let mut p = Profile::open(path)?;
        let id = doc["id"].as_str().context("请先打开对应作品")?.to_owned();
        let duration = doc["timeline"]["duration_ticks"]
            .as_u64()
            .context("缺少时长")? as u32;
        ensure!(
            p.report
                .plan
                .packs
                .iter()
                .any(|v| v.id == id && v.duration == duration as usize)
                && p.report.plan.length >= duration as usize,
            "请先打开同名、同时长的作品，再拖入实测报告"
        );
        let mut choices = Vec::new();
        for i in 0..p.report.rows.len() {
            let r = &p.report.rows[i];
            if r.id != id {
                continue;
            }
            let label = mcfx::observer::VIEWS
                .iter()
                .find(|(v, _)| *v == r.view)
                .context("未知机位")?
                .1;
            for trial in 1..=p.report.plan.runs {
                let clock = p.cadence(i, trial)?;
                let worst = (1..duration)
                    .max_by_key(|&t| {
                        (clock.interval_ms(t as usize).unwrap_or_default() * 1000.) as u64
                    })
                    .unwrap_or(0);
                choices.push((
                    format!(
                        "{label} #{trial} · 峰值 {worst} t / {:.1} ms",
                        clock.interval_ms(worst as usize).unwrap_or_default()
                    ),
                    clock,
                ));
            }
        }
        ensure!(!choices.is_empty(), "此报告没有实时轮次");
        Ok(Self {
            id,
            duration,
            active: true,
            index: 0,
            choices,
        })
    }
    pub fn matches(&self, doc: &Value) -> bool {
        doc["id"] == self.id && doc["timeline"]["duration_ticks"] == self.duration
    }
    pub fn clock(&self) -> &Cadence {
        &self.choices[self.index].1
    }
}
impl Studio {
    pub(super) fn cadence_menu(&mut self, ui: &mut Ui) {
        let Some(play) = &mut self.cadence else {
            return;
        };
        if !play.matches(&self.doc) {
            self.cadence = None;
            return;
        }
        let mut close = false;
        let was = (play.index, play.active);
        ui.menu_button(
            if play.active {
                "实测节奏"
            } else {
                "匀速 20 TPS"
            },
            |ui| {
                ui.small("使用当前作品几何与实测时钟，不改变导出。");
                ui.small("局部循环或独奏轨迹优先使用原时钟。");
                ui.selectable_value(&mut play.active, false, "匀速 20 TPS");
                for (i, (name, _)) in play.choices.iter().enumerate() {
                    if ui
                        .selectable_label(play.active && i == play.index, name)
                        .clicked()
                    {
                        play.index = i;
                        play.active = true;
                        ui.close();
                    }
                }
                if ui.button("卸载实测时钟").clicked() {
                    close = true;
                    ui.close()
                }
            },
        );
        if was != (play.index, play.active) || close {
            self.time = Instant::now();
        }
        if close {
            self.cadence = None;
        }
    }
    pub(super) fn step_recorded(&mut self, duration: u32, looping: bool) -> bool {
        let Some(play) = &self.cadence else {
            return false;
        };
        if !play.active
            || !play.matches(&self.doc)
            || self.glyph_loop().is_some()
            || self.isolated_batch().is_some()
        {
            return false;
        }
        if self.tick + 1 >= duration {
            if !looping {
                self.running = false
            } else if self.time.elapsed() >= Duration::from_millis(50) {
                self.seek(0)
            }
            return true;
        }
        let (n, us) = play.clock().advance(
            self.tick,
            self.time.elapsed().as_micros() as u64,
            duration - 1,
        );
        if n > 0 {
            self.time += Duration::from_micros(us);
            self.advance(n, duration, looping);
        }
        true
    }
}
#[cfg(test)]
#[test]
fn studio_uses_recorded_intervals_without_editing_source() -> Result<()> {
    let Some(root) = std::env::var_os("MCFX_LOTUS_STUDY") else {
        return Ok(());
    };
    let doc: Value = serde_json::from_slice(include_bytes!("../../../examples/yiban.mcfx.json"))?;
    let path = Path::new(&root).join("bloom/profile.zip");
    let p = Playback::read(&path, &doc)?;
    assert_eq!(p.choices.len(), 4);
    let c = &p
        .choices
        .iter()
        .find(|(name, _)| name.starts_with("侧面"))
        .unwrap()
        .1;
    assert_eq!(c.advance(60, 500_000, 239), (0, 0));
    assert_eq!(c.advance(60, 555_000, 239).0, 11);
    assert!(!p.matches(&json!({"id":"other"})));
    Ok(())
}
