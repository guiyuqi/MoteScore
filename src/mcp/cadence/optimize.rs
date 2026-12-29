//! Bounded profile search. Inspect each full bake exactly once. The same
//! cameras, coverage parameters, strokes, time spans and checkpoints are used
//! for every trial. No writes, game launches or implicit approvals.
use super::{V, VARIANTS, workflow::Selection};
use anyhow::{Context, Result, ensure};
use mcfx::effect::cadence::{
    Report,
    screen::{Action, Continuity, Metrics, Profile, Rule, Settings},
};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Search {
    ticks: Vec<usize>,
    px: f64,
    missing: u32,
    tolerance: f64,
    actions: Vec<Option<Action>>,
    ranked: Vec<(Rank, usize)>,
}

#[derive(Default, Serialize)]
struct Risk {
    active: usize,
    vanished: usize,
    longest_px: f64,
    missing_ticks: u32,
    over_px: usize,
    over_time: usize,
    gap: f64,
}

impl Risk {
    fn update(&mut self, f: &Metrics, goal: &Search) {
        self.active += 1;
        self.vanished += usize::from(f.vanished);
        self.longest_px = self.longest_px.max(f.longest_px);
        self.missing_ticks = self.missing_ticks.max(f.missing_ticks);
        self.over_px += usize::from(f.longest_px > goal.px);
        self.over_time += usize::from(f.missing_ticks > goal.missing);
        self.gap += (f.after - self.gap) / self.active as f64;
    }

    fn met(&self) -> bool {
        self.active > 0 && self.vanished == 0 && self.over_px == 0 && self.over_time == 0
    }

    fn regresses(&self, before: &Self, goal: &Search) -> bool {
        self.vanished > before.vanished
            || self.longest_px > before.longest_px.max(goal.px) + 1e-6
            || self.missing_ticks > before.missing_ticks.max(goal.missing)
    }
}

#[derive(Serialize)]
struct Layer {
    #[serde(flatten)]
    risk: Risk,
    activity: String,
    selected: bool,
}

#[derive(Serialize)]
struct Checkpoint {
    id: String,
    tick: usize,
    #[serde(flatten)]
    frame: Metrics,
}

#[derive(Default, Serialize)]
pub(super) struct Snapshot {
    #[serde(flatten)]
    total: Risk,
    layers: BTreeMap<String, Layer>,
    checkpoints: Vec<Checkpoint>,
    warnings: Vec<V>,
    watched: Risk,
    targets_met: bool,
    checkpoints_met: bool,
}

// Integer ranks keep equality stable across platforms. Resolve equal scores
// by trial order and prefer the untouched baseline when no trial improves.
type Rank = [u64; 10];

impl Search {
    pub fn prepare(selection: &Selection<'_>, args: &V) -> Result<(Self, V)> {
        let n = args["max_trials"].as_u64().unwrap_or(5);
        ensure!(
            (1..=VARIANTS as u64).contains(&n),
            "expected 1–{VARIANTS} trials"
        );
        let ticks = args
            .get("ticks")
            .map(|v| serde_json::from_value::<Vec<usize>>(v.clone()))
            .transpose()?;
        if let Some(t) = &ticks {
            ensure!(
                (1..=8).contains(&t.len())
                    && t.iter().collect::<BTreeSet<_>>().len() == t.len()
                    && t.iter().all(|&i| i < selection.duration as usize),
                "expected 1–8 distinct in-range ticks"
            );
        }
        let mut px = 2048.0_f64;
        let mut missing = 32_u32;
        for row in &selection.layers {
            ensure!(
                row["cadence"]["screen"].is_object(),
                "{} needs active cadence.screen settings; try stroke_repair first",
                row["id"]
            );
            let c = Selection::settings(row)?;
            px = px.min(c.max_break_px);
            missing = missing.min(c.max_missing_ticks);
        }
        px = args["target_px"].as_f64().unwrap_or(px);
        if let Some(v) = args.get("max_missing_ticks") {
            missing = serde_json::from_value(v.clone())?;
        }
        ensure!(
            (4.0..=2048.).contains(&px) && (1..=32).contains(&missing),
            "target_px must be 4–2048 and max_missing_ticks 1–32"
        );

        let tolerance = args["gap_tolerance"].as_f64().unwrap_or(0.);
        ensure!(
            (0.0..=0.02).contains(&tolerance),
            "gap_tolerance must be 0–0.02"
        );
        let mut variants = vec![];
        let mut actions = vec![];
        for (name, mode, profile, action) in [
            ("守形补笔", Continuity::Contour, Profile::Repair, None),
            ("均衡补笔", Continuity::Balanced, Profile::Repair, None),
            (
                "断口加密",
                Continuity::Contour,
                Profile::Repair,
                Some(Action::Density),
            ),
            (
                "断口调时",
                Continuity::Balanced,
                Profile::Repair,
                Some(Action::Retime),
            ),
            ("意境补笔", Continuity::Expressive, Profile::Repair, None),
            ("守形采样", Continuity::Contour, Profile::Screen, None),
        ] {
            let mut patch = json!({"continuity":mode,"profile":profile});
            if args.get("target_px").is_some() {
                patch["max_break_px"] = json!(px);
            }
            if args.get("max_missing_ticks").is_some() {
                patch["max_missing_ticks"] = json!(missing);
            }
            if action.is_none()
                && selection.layers.iter().all(|r| {
                    patch
                        .as_object()
                        .unwrap()
                        .iter()
                        .all(|(k, v)| r["cadence"]["screen"][k] == *v)
                })
            {
                continue;
            }
            actions.push(action);
            variants.push(json!({"name":name,"settings":{"screen":patch}}));
            if variants.len() == n as usize {
                break;
            }
        }
        let mut request = json!({"emitters":selection.ids,"variants":variants});
        if let Some(key) = args.get("proposal") {
            request["proposal"] = key.clone();
        }
        Ok((
            Self {
                ticks: ticks.unwrap_or_default(),
                px,
                missing,
                tolerance,
                actions,
                ranked: Vec::new(),
            },
            request,
        ))
    }

    /// Add a one-tick hint only where the source actually lost a contour.
    /// Preserve prior annotations and the coverage mask, including blank ink.
    pub fn focus(&self, index: usize, id: &str, screen: &mut V, base: &Snapshot) -> Result<()> {
        let Some(action) = self.actions[index] else {
            return Ok(());
        };
        let cfg: Settings = serde_json::from_value(screen.clone())?;
        let mut rules = cfg.rules;
        let count = rules.len();
        for item in &base.checkpoints {
            let f = &item.frame;
            if item.id != id
                || (!f.vanished && f.longest_px <= self.px && f.missing_ticks <= self.missing)
                || f.arc[0] >= f.arc[1]
                || rules.len() >= 32
            {
                continue;
            }
            let t = item.tick as u32;
            if rules.iter().any(|r| {
                r.start <= t
                    && (r.end == 0 || t < r.end)
                    && r.arc[0] <= f.arc[1]
                    && r.arc[1] >= f.arc[0]
            }) {
                continue;
            }
            rules.push(Rule {
                start: t,
                end: t + 1,
                arc: f.arc,
                action,
                strength: 1.,
            });
        }
        if rules.len() > count {
            let out = &mut screen["rules"];
            if out.is_null() {
                *out = json!([]);
            }
            out.as_array_mut()
                .context("expected rule array")?
                .extend(rules[count..].iter().map(|r| json!(r)));
        }
        Ok(())
    }

    pub fn score(&mut self, report: &Report, ids: &[String]) -> Result<Snapshot> {
        if self.ticks.is_empty() {
            // Decide the watch list on the unedited source, never on each
            // variant's own easiest frames.
            let mut risks = vec![];
            for id in ids {
                let s = report
                    .layer(id)
                    .and_then(|l| l.screen.as_ref())
                    .context("missing screen report")?;
                risks.extend(s.frames.iter().enumerate().filter(|(_, f)| f.active));
            }
            risks.sort_by(|(i, a), (j, b)| {
                b.vanished
                    .cmp(&a.vanished)
                    .then_with(|| b.longest_px.total_cmp(&a.longest_px))
                    .then_with(|| b.missing_ticks.cmp(&a.missing_ticks))
                    .then(i.cmp(j))
            });
            for (t, _) in risks {
                if !self.ticks.contains(&t) {
                    self.ticks.push(t);
                }
                if self.ticks.len() == 4 {
                    break;
                }
            }
        }

        let mut result = Snapshot::default();
        for layer in &report.layers {
            let Some(screen) = &layer.screen else {
                continue;
            };
            let selected = ids.contains(&layer.id);
            let mut risk = Risk::default();
            let mut active = Vec::with_capacity(screen.frames.len());
            for (t, f) in screen.frames.iter().enumerate() {
                active.push(u8::from(f.active));
                if !f.active {
                    continue;
                }
                risk.update(f, self);
                if selected {
                    result.total.update(f, self);
                    if self.ticks.contains(&t) {
                        result.watched.update(f, self);
                        result.checkpoints.push(Checkpoint {
                            id: layer.id.clone(),
                            tick: t,
                            frame: *f,
                        });
                    }
                }
            }
            result.layers.insert(
                layer.id.clone(),
                Layer {
                    risk,
                    activity: super::revision(&active),
                    selected,
                },
            );
            if !screen.warning.is_empty() {
                result
                    .warnings
                    .push(json!({"id":layer.id,"warning":screen.warning}));
            }
        }
        for id in ids {
            ensure!(
                result.layers.get(id).is_some_and(|row| row.risk.active > 0),
                "{id} has no active screen analysis"
            );
        }
        ensure!(
            self.ticks
                .iter()
                .all(|&t| result.checkpoints.iter().any(|spot| spot.tick == t)),
            "each checkpoint must include an active selected layer"
        );
        result.targets_met = result.total.met();
        result.checkpoints_met = result.watched.met();
        Ok(result)
    }

    fn rank(&self, value: &Snapshot) -> Rank {
        let (all, watch) = (&value.total, &value.watched);
        let excess = |n: f64| ((n - self.px).max(0.) * 1000.).round() as u64;
        [
            watch.vanished as u64,
            all.vanished as u64,
            excess(watch.longest_px),
            excess(all.longest_px),
            all.over_px as u64,
            watch.missing_ticks.saturating_sub(self.missing) as u64,
            all.missing_ticks.saturating_sub(self.missing) as u64,
            all.over_time as u64,
            (all.gap * 1e9).round() as u64,
            (all.longest_px * 1000.).round() as u64,
        ]
    }

    pub fn check(&self, base: &Snapshot, trial: &Snapshot, blocked: &mut Vec<&'static str>) {
        if trial.layers.len() != base.layers.len()
            || base.layers.iter().any(|(id, l)| {
                trial
                    .layers
                    .get(id)
                    .is_none_or(|x| x.activity != l.activity)
            })
        {
            blocked.push("scope_changed");
            return;
        }
        if !trial.warnings.is_empty() {
            blocked.push("compiler_warning");
        }
        if base
            .layers
            .iter()
            .any(|(id, l)| trial.layers[id].risk.regresses(&l.risk, self))
        {
            blocked.push("layer_regression");
        }
        if base.checkpoints.iter().any(|old| {
            !trial.checkpoints.iter().any(|new| {
                new.id == old.id
                    && new.tick == old.tick
                    && (!new.frame.vanished || old.frame.vanished)
                    && new.frame.longest_px <= old.frame.longest_px.max(self.px) + 1e-6
                    && new.frame.missing_ticks <= old.frame.missing_ticks.max(self.missing)
            })
        }) {
            blocked.push("checkpoint_regression");
        }
        if trial.total.gap > base.total.gap + self.tolerance + 1e-9 {
            blocked.push("gap_increase");
        }
        if self.rank(trial) >= self.rank(base) {
            blocked.push("no_improvement");
        }
    }

    pub fn retain(&mut self, index: usize, trial: &Snapshot) {
        self.ranked.push((self.rank(trial), index));
    }

    pub fn finish(mut self, out: &mut V, variants: &[V]) {
        out["evidence"] = json!("offline_estimate");
        out["ticks"] = json!(self.ticks);
        out["target_px"] = json!(self.px);
        out["max_missing_ticks"] = json!(self.missing);
        out["gap_tolerance"] = json!(self.tolerance);
        let mut seen = BTreeSet::new();
        let initial_gap = out["baseline"]["continuity"]["gap"].as_f64();
        for (i, row) in out["variants"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            row["settings"] = variants[i]["settings"].clone();
            row["local_action"] = json!(self.actions[i]);
            if let (Some(x), Some(y)) = (row["summary"]["continuity"]["gap"].as_f64(), initial_gap)
            {
                row["gap_delta"] = json!(x - y);
            }
            row.as_object_mut().unwrap().remove("metrics");
        }
        self.ranked.sort_unstable();
        let keys: Vec<_> = self
            .ranked
            .into_iter()
            .filter_map(|(_, index)| {
                let row = &out["variants"][index];
                let key = row["proposal"].as_str()?;
                seen.insert(row["summary"]["continuity"].to_string())
                    .then_some(key.to_owned())
            })
            .collect();
        out["observer_shortlist"] = json!(keys.iter().take(2).collect::<Vec<_>>());
        out["recommended"] = json!(keys.first());
        out["ranked"] = json!(keys);
    }
}
