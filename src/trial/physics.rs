//! Collision diagnostics, independent of visual allocation and frame rate.
use super::*;
use crate::flight::ccd::{LIMIT, Sweep};
use crate::skill::Kind;
#[derive(Default, Clone, Debug, Serialize)]
pub struct Load {
    pub arrows: u32,
    pub steps: u32,
    pub blocks: u32,
    pub pairs: u32,
    pub work: u32,
}
impl Load {
    pub fn of(s: &[Sweep]) -> Self {
        Self {
            arrows: s.len() as u32,
            steps: s.iter().map(|v| v.steps).sum(),
            blocks: s.iter().map(|v| v.blocks).sum(),
            pairs: s.iter().map(|v| v.pairs.len() as u32).sum(),
            work: s.iter().map(Sweep::work).sum(),
        }
    }
}
#[derive(Default, Clone, Debug, Serialize)]
pub struct Budget {
    pub limit: u32,
    pub peak: u32,
    pub peak_tick: u32,
    pub exceeded: Vec<u32>,
    pub ticks: Vec<Load>,
}
impl Plan {
    pub fn physics(&self, run: &crate::accord::Run) -> Budget {
        let limit = self
            .doc
            .field
            .as_ref()
            .map_or(LIMIT, |f| f.space.allowance());
        let mut b = Budget {
            limit,
            ..Budget::default()
        };
        for (t, row) in run.playback.rows.iter().enumerate() {
            let load = Load::of(&row.sweeps);
            if load.work > b.peak {
                b.peak = load.work;
                b.peak_tick = t as u32;
            }
            if load.work > limit {
                b.exceeded.push(t as u32)
            }
            b.ticks.push(load);
        }
        b
    }
    pub fn collisions(&self, run: &crate::accord::Run) -> Value {
        let sweeps = run
            .playback
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.sweeps.is_empty())
            .map(|(t, r)| json!({"tick":t,"shots":r.sweeps}))
            .collect::<Vec<_>>();
        json!({"subticks":crate::flight::ccd::Q,"budget":self.physics(run),"frames":sweeps})
    }
    /// Include the actual track order, victims, hit positions, refusal reasons
    /// and state changes. Costs, dependency hashes and paint are intentionally
    /// outside the comparison.
    fn gameplay(&self) -> Result<String> {
        let lanes=self.score.lanes.iter().map(|l|json!({"start":l.start,"skill":l.cue.skill,"events":l.run.events,
            "verdicts":l.run.codes(1),"sweeps":l.run.playback.rows.iter().map(|r|&r.sweeps).collect::<Vec<_>>() })).collect::<Vec<_>>();
        Ok(hash(&serde_json::to_vec(
            &json!({"battle":self.battle,"lanes":lanes}),
        )?))
    }
    pub fn visual_check(&self) -> Result<Value> {
        let base = self.gameplay()?;
        let mut results = vec![];
        for change in [
            "spacing_04",
            "spacing_05",
            "dense",
            "local",
            "off",
            "color",
            "independent",
            "ordered",
            "fair",
            "budget",
        ] {
            let mut d = self.frozen()?;
            let mut changed = 0;
            match change {
                "independent" => d.policy = Policy::Independent,
                "ordered" => d.policy = Policy::Ordered,
                "fair" => d.policy = Policy::Fair,
                "budget" => {
                    d.commands = (d.commands / 2).max(1);
                    d.requests = (d.requests / 2).max(1);
                }
                _ => {
                    for slot in d.slots.iter_mut().filter(|s| s.enabled) {
                        slot.mode = Mode::Copy;
                        slot.revision = None;
                        let sk = slot.snapshot.as_mut().context("缺少测试技能副本")?;
                        for a in sk.assets.values_mut().filter(|a| a.kind == Kind::Flight) {
                            a.mode = Mode::Copy;
                            a.revision = None;
                            let Some(src) = a.snapshot.as_mut() else {
                                continue;
                            };
                            for s in src.document["shots"]
                                .as_array_mut()
                                .context("没有飞行物轨道")?
                            {
                                match change {
                                    "spacing_04" => s["spacing"] = json!(0.4),
                                    "spacing_05" => s["spacing"] = json!(0.5),
                                    "dense" => s["spacing"] = json!(0.12),
                                    "color" => s["color"] = json!([1., 0.25, 0.7]),
                                    _ => s["trail"] = json!(change),
                                }
                                changed += 1;
                            }
                        }
                    }
                }
            }
            let p = d
                .resolve(None)
                .with_context(|| format!("视觉回归 {change} 无法运行"))?;
            let digest = p.gameplay()?;
            ensure!(
                digest == base,
                "视觉回归失败，{change} 改变了判定、轨道事件或状态"
            );
            let stats = p.score.simulate().playback.stats;
            results.push(json!({"variant":change,"shots":changed,"particle_commands":stats["particle_commands"],"digest":digest}));
        }
        Ok(
            json!({"id":self.doc.id,"revision":self.revision,"baseline":base,"variants":results,"differences":0}),
        )
    }
}
