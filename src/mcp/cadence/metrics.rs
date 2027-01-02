//! Return small diagnostics even for a long animation. Full per-tick traces
//! live only for one compilation. Frame samples use the saved near policy.
use super::{
    Source,
    optimize::{Search, Snapshot},
};
use anyhow::{Context, Result, ensure};
use mcfx::{
    effect::{Effect, cadence::Layer},
    project::Project,
    quality::{Band, totals},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value as V, json};

#[derive(Default, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Limits {
    peak: Option<u64>,
    total: Option<u64>,
    alive: Option<u64>,
    pub(super) upper: Option<u64>,
    stress: Option<u64>,
    #[serde(skip_deserializing)]
    peak_requested: Option<u64>,
    #[serde(skip_deserializing)]
    requested: Option<u64>,
    // A follow-up proposal may tighten these caps, never discard them.
    #[serde(skip)]
    near: [Option<u64>; 4],
}
const NEAR_KEYS: [&str; 4] = [
    "peak_sites",
    "peak_requested",
    "particle_commands",
    "requested_particles",
];
impl Limits {
    pub fn from_baseline(report: &V) -> Self {
        let source = &report["source"];
        Self {
            peak: source["peak_sites"].as_u64(),
            total: source["particle_commands"].as_u64(),
            peak_requested: source["peak_requested"].as_u64(),
            requested: source["requested_particles"].as_u64(),
            ..Self::default()
        }
    }

    pub fn components(b: &V) -> Result<Self> {
        let peak = b["peak"]
            .as_u64()
            .filter(|n| (1..=16384).contains(n))
            .context("组件峰值须为 1..16384")?;
        let total = b["total"]
            .as_u64()
            .filter(|n| (1..=1000000).contains(n))
            .context("组件总量须为 1..1000000")?;
        ensure!(b.as_object().is_some_and(|o| o.len() == 2), "未知组件预算");
        Ok(Self {
            peak: Some(peak),
            total: Some(total),
            peak_requested: Some(peak),
            requested: Some(total),
            near: [Some(peak), Some(peak), Some(total), Some(total)],
            ..Self::default()
        })
    }
    pub fn motion(report: &V) -> Self {
        Self {
            near: NEAR_KEYS.map(|key| report["near"][key].as_u64()),
            ..Self::from_baseline(report)
        }
    }

    pub fn tighten(self, other: Self) -> Self {
        let cap = |a: Option<u64>, b| a.into_iter().chain(b).min();
        Self {
            peak: cap(self.peak, other.peak),
            total: cap(self.total, other.total),
            alive: cap(self.alive, other.alive),
            upper: cap(self.upper, other.upper),
            stress: cap(self.stress, other.stress),
            peak_requested: cap(self.peak_requested, other.peak_requested),
            requested: cap(self.requested, other.requested),
            near: std::array::from_fn(|i| cap(self.near[i], other.near[i])),
        }
    }

    pub fn check(self, report: &V) -> Vec<&'static str> {
        let s = &report["source"];
        let fields = [
            ("peak", self.peak, &s["peak_sites"]),
            ("total", self.total, &s["particle_commands"]),
            ("peak_requested", self.peak_requested, &s["peak_requested"]),
            ("requested", self.requested, &s["requested_particles"]),
            ("alive", self.alive, &s["peak_expected_demand"]),
            ("upper", self.upper, &report["lifetime"]["upper"]),
            ("stress", self.stress, &report["lifetime"]["stress"]),
        ];
        let mut blocked = fields
            .into_iter()
            .filter_map(|(name, limit, v)| {
                let cap = limit?;
                v.as_u64().is_none_or(|n| n > cap).then_some(name)
            })
            .collect::<Vec<_>>();
        if NEAR_KEYS.into_iter().zip(self.near).any(|(key, limit)| {
            limit.is_some_and(|n| report["near"][key].as_u64().is_none_or(|v| v > n))
        }) {
            blocked.push("near_budget");
        }
        blocked
    }
}

fn layer_summary(layer: &Layer, tick: Option<usize>) -> V {
    let mut row = json!({
        "id":layer.id,"mode":layer.mode,"borrowed":layer.borrowed,"note":layer.note,
        "empty_before":layer.empty_before,"empty_after":layer.empty_after,
        "worst_lag_tick":layer.worst, "speed_peaks":layer.peaks
    });
    if let Some(t) = tick {
        row["frame"] = json!(layer.frames.get(t));
    }
    if let Some(screen) = &layer.screen {
        let active = screen.frames.iter().enumerate().filter(|(_, f)| f.active);
        let n = active.clone().count();
        let mut summary = json!({
            "active_ticks":n,
            "activity_sha256":super::revision(&screen.frames.iter().map(|f|u8::from(f.active)).collect::<Vec<_>>()),
            "interpolated":screen.interpolated,
            "received":screen.received,"donated":screen.donated,"warning":screen.warning,
            "transfers":screen.moves.len(),
        });
        if let Some((t, worst)) = active
            .clone()
            .max_by(|(_, a), (_, b)| a.longest_px.total_cmp(&b.longest_px))
        {
            let mut change = 0.0;
            let mut transitions = 0;
            let mut before = 0.0;
            let mut after = 0.0;
            for (i, frame) in active {
                before += frame.before;
                after += frame.after;
                if i > 0 && screen.frames[i - 1].active {
                    change += (frame.after - screen.frames[i - 1].after).abs();
                    transitions += 1;
                }
            }
            summary["gap_before"] = json!(before / n as f64);
            summary["gap"] = json!(after / n as f64);
            summary["variation"] =
                json!((transitions > 0).then(|| change / f64::from(transitions)));
            summary["longest_px"] = json!(worst.longest_px);
            summary["original_px"] = json!(worst.original_px);
            summary["vanished_frames"] = json!(
                screen
                    .frames
                    .iter()
                    .filter(|f| f.active && f.vanished)
                    .count()
            );
            summary["missing_ticks"] = json!(
                screen
                    .frames
                    .iter()
                    .filter(|f| f.active)
                    .map(|f| f.missing_ticks)
                    .max()
            );
            summary["worst_tick"] = json!(t);
            summary["arc"] = json!(worst.arc);
            summary["camera"] = json!(worst.camera);
        }
        if let Some(t) = tick {
            let at = screen.moves.iter().filter(|m| {
                (m.source as usize == t && m.from == layer.id)
                    || (m.target as usize == t && m.to == layer.id)
            });
            summary["frame"] = json!(screen.frames.get(t));
            summary["moves"] = json!(at.clone().take(16).collect::<Vec<_>>());
            summary["truncated"] = json!(at.count() > 16);
        }
        row["screen"] = summary;
    }
    let Some(c) = &layer.contour else {
        return row;
    };
    let mut summary = json!({"guarded":c.guarded,"transfers":c.transfers.len()});
    for (i, view) in ["world", "front", "side", "top"].into_iter().enumerate() {
        let mut n = 0;
        let mut sums = [0.0; 2];
        let mut changes = 0;
        let mut variation = 0.0;
        let mut worst = None;
        let mut longest = 0.0;
        for (t, (f, frame)) in c.frames.iter().zip(&layer.frames).enumerate() {
            if !frame.active {
                continue;
            }
            n += 1;
            sums[0] += f.before.gap[i];
            sums[1] += f.after.gap[i];
            if longest < f.after.longest[i] {
                worst = Some(t);
                longest = f.after.longest[i];
            }
            if t > 0 && layer.frames[t - 1].active {
                variation += (f.after.gap[i] - c.frames[t - 1].after.gap[i]).abs();
                changes += 1;
            }
        }
        if n > 0 {
            summary[view] = json!({"active_ticks":n,"gap_before":sums[0]/f64::from(n),
                "gap":sums[1]/f64::from(n), "variation":variation/f64::from(changes.max(1)),
                "longest":longest,"worst_tick":worst});
        }
    }
    if let Some(t) = tick {
        let at = c
            .transfers
            .iter()
            .filter(|r| r.from as usize == t || r.to as usize == t);
        summary["frame"] = json!(c.frames.get(t));
        summary["moves"] = json!(at.clone().take(16).collect::<Vec<_>>());
        summary["truncated"] = json!(at.count() > 16);
    }
    row["contour"] = summary;
    row
}

pub(super) fn measure(p: &Project, src: &Source, ids: &[String], tick: Option<usize>) -> Result<V> {
    inspect(p, src, ids, tick, None).map(|(v, _)| v)
}

pub(super) fn inspect(
    p: &Project,
    src: &Source,
    ids: &[String],
    tick: Option<usize>,
    search: Option<&mut Search>,
) -> Result<(V, Option<Snapshot>)> {
    let mut fx = Effect::parse(&src.resolve(p)?)?;
    report(&mut fx, src, ids, tick, search)
}

pub(super) fn report(
    fx: &mut Effect,
    src: &Source,
    ids: &[String],
    tick: Option<usize>,
    search: Option<&mut Search>,
) -> Result<(V, Option<Snapshot>)> {
    let report = fx.cadence_report();
    let layers: Vec<_> = ids
        .iter()
        .map(|id| {
            report
                .and_then(|r| r.layer(id))
                .map(|l| layer_summary(l, tick))
                .unwrap_or_else(|| json!({"id":id,"mode":"fixed"}))
        })
        .collect();
    let mut result = json!({"evidence":"offline_estimate","input_sha256":src.stamp.resolved,
        "source":totals(&fx.predict_source(1,0)?),
        "lifetime":fx.lifetime_range(), "layers":layers,
        "warning":report.map(|r|r.warning.as_str()).unwrap_or_default()});
    let quality = search
        .map(|s| s.score(report.context("no cadence report for this source")?, ids))
        .transpose()?;
    if let Some(stats) = fx.finish_stats() {
        result["appearance"] = json!(stats);
    }
    fx.set_output(&src.policy, Band::Near)?;
    result["near"] = if src.policy.active() {
        totals(&fx.predict(1, 0)?)
    } else {
        result["source"].clone()
    };
    if let Some(t) = tick {
        ensure!(
            t < fx.load_profile().context("profile unavailable")?.len(),
            "tick out of range"
        );
        let sites = fx.frame(u32::try_from(t)?)?;
        result["frame"] = json!({"tick":t,"commands":sites.len(),"truncated":sites.len()>128,
            "sites":&sites[..sites.len().min(128)]});
    }
    Ok((result, quality))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chained_motion_edits_cannot_raise_a_near_budget_by_using_an_over_budget_parent() {
        let base = json!({"near":{"peak_sites":9,"peak_requested":9,"particle_commands":40,"requested_particles":40}});
        let mut more = base.clone();
        more["near"]["particle_commands"] = json!(41);
        let limits = Limits::motion(&base)
            .tighten(Limits::motion(&more))
            .tighten(Limits::default());
        assert_eq!(limits.check(&more), ["near_budget"]);
        assert!(limits.check(&base).is_empty());
    }
}
