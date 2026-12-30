//! Colour decisions must survive windows and views. These are conservative
//! estimates on matte backdrops; a second matte is never labelled a shader.
use super::*;
use mcfx::effect::cadence::screen::{LightAudit, LightFrame, LightWindow};

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
enum Goal {
    Vanilla,
    Balanced,
    Subject,
    Soft,
}

pub(super) struct Guard {
    goal: Goal,
    span: u32,
    tolerance: f64,
    reference: Vec<LightAudit>,
}
pub(super) struct Review {
    pub cost: f64,
    pub safe: bool,
    pub details: V,
}
fn value(g: Goal, w: &LightWindow) -> f64 {
    let extra = match g {
        Goal::Vanilla => 0.2 * w.weak,
        Goal::Balanced => 0.22 * w.glare + 0.18 * w.flicker,
        Goal::Subject => 0.32 * w.weak + 0.12 * (1. - w.contrast).max(0.),
        Goal::Soft => 0.60 * w.glare + 0.55 * w.flicker,
    };
    w.mean + 0.22 * w.worst.risk + extra
}
fn lens(s: &str) -> &str {
    match s {
        "正面" => "front",
        "侧面" => "side",
        "近景" => "detail",
        "俯视" => "top",
        _ => "far",
    }
}
struct Hit<'a> {
    key: &'a str,
    prior: &'a LightWindow,
    now: &'a LightWindow,
    frame: &'a LightFrame,
    increase: f64,
    change: f64,
    bg: Backdrop,
    blocked: bool,
}
impl Hit<'_> {
    fn json(&self) -> V {
        json!({"background":self.bg,"view":self.key,"start":self.now.start,"end_exclusive":self.now.end,
            "tick":self.frame.tick,"layer":self.frame.layer,"risk_change":self.change,"peak_change":self.increase,
            "contrast_change":self.now.contrast-self.prior.contrast,"glare_change":self.now.glare-self.prior.glare,
            "weak_change":self.now.weak-self.prior.weak,"jump_change":self.now.flicker-self.prior.flicker,
            "veto":self.blocked})
    }
}
impl Guard {
    pub fn new(args: &V, fx: &Effect, ids: &[String], bg: Backdrop) -> Result<Option<Self>> {
        let Some(name) = args.get("guard") else {
            ensure!(
                args.get("span").is_none() && args.get("tolerance").is_none(),
                "span and tolerance need a guard"
            );
            return Ok(None);
        };
        ensure!(args["mode"] == "color", "guard requires mode=color");
        let goal = serde_json::from_value::<Goal>(name.clone())?;
        let span = args
            .get("span")
            .map(|v| v.as_u64().context("integer span required"))
            .transpose()?
            .unwrap_or(40);
        let tolerance = args
            .get("tolerance")
            .map(|v| v.as_f64().context("numeric tolerance required"))
            .transpose()?
            .unwrap_or(0.01);
        ensure!(
            (5..=160).contains(&span) && (0.0..=0.04).contains(&tolerance),
            "span 5–160 ticks, tolerance 0–0.04"
        );
        let mut backgrounds = vec![bg];
        if matches!(goal, Goal::Balanced) {
            backgrounds.push(if bg == Backdrop::Paper {
                Backdrop::Ink
            } else {
                Backdrop::Paper
            });
        }
        let cameras = refine_cameras();
        let reference = backgrounds
            .into_iter()
            .map(|b| fx.light_audit(ids, &cameras, b, span as u32))
            .collect::<Result<_>>()?;
        Ok(Some(Self {
            goal,
            span: span as u32,
            tolerance,
            reference,
        }))
    }
    pub fn settings(&self) -> V {
        json!({"span":self.span,"tolerance":self.tolerance,"backgrounds":self.reference.iter().map(|r|r.background).collect::<Vec<_>>(),
         "source_cost":self.cost(&self.reference),"source_is_candidate":true,
         "basis":"Mean and maximum window loss with a per-frame backstop on all visible ticks. Matte backgrounds, no shader prediction. Time windows are half open."})
    }
    fn cost(&self, audits: &[LightAudit]) -> f64 {
        let mut max = 0.0_f64;
        let mut sum = 0.;
        let mut count = 0;
        for report in audits {
            for v in &report.views {
                for w in &v.windows {
                    let score = value(self.goal, w);
                    max = max.max(score);
                    sum += score;
                    count += 1;
                }
            }
        }
        if count == 0 {
            return 100.;
        }
        sum / f64::from(count) + 0.24 * max
    }
    pub fn baseline(&self) -> f64 {
        self.cost(&self.reference)
    }
    pub fn review(&self, fx: &Effect, ids: &[String]) -> Result<Review> {
        let cameras = refine_cameras();
        let current = self
            .reference
            .iter()
            .map(|r| fx.light_audit(ids, &cameras, r.background, self.span))
            .collect::<Result<Vec<_>>>()?;
        self.compare(&current)
    }
    fn compare(&self, current: &[LightAudit]) -> Result<Review> {
        ensure!(
            current.len() == self.reference.len() && !current.is_empty(),
            "comparison backgrounds changed"
        );
        let mut hits = vec![];
        let mut missing = vec![];
        let mut total = 0;
        let mut worst = 0.0_f64;
        for (old, new) in self.reference.iter().zip(current) {
            ensure!(
                old.background == new.background
                    && old.span == new.span
                    && old.targets == new.targets
                    && old.views.len() == new.views.len(),
                "comparison scope changed"
            );
            for (a, b) in old.views.iter().zip(&new.views) {
                let key = lens(&a.camera);
                ensure!(
                    a.camera == b.camera
                        && a.windows.len() == b.windows.len()
                        && a.frames
                            .iter()
                            .map(|f| f.tick)
                            .eq(b.frames.iter().map(|f| f.tick)),
                    "projection coverage changed"
                );
                if a.frames.is_empty() {
                    missing.push(key);
                    continue;
                }
                let mut start = 0;
                for (x, y) in a.windows.iter().zip(&b.windows) {
                    ensure!(
                        (x.start, x.end, x.frames) == (y.start, y.end, y.frames) && y.frames > 0,
                        "window alignment changed"
                    );
                    ensure!(y.frames <= b.frames.len() - start, "truncated light window");
                    let end = start + y.frames;
                    ensure!(
                        b.frames[start..end]
                            .iter()
                            .all(|f| (y.start..y.end).contains(&f.tick)),
                        "light frame outside its time window"
                    );
                    let (increase, frame) = a.frames[start..end]
                        .iter()
                        .zip(&b.frames[start..end])
                        .map(|(a, b)| (b.risk - a.risk, b))
                        .max_by(|a, b| a.0.total_cmp(&b.0))
                        .context("empty window")?;
                    let change = value(self.goal, y) - value(self.goal, x);
                    worst = worst.max(change);
                    total += 1;
                    let tol = self.tolerance + 1e-8;
                    let blocked = change > tol
                        || increase > tol * 3.
                        || x.contrast - y.contrast > tol
                        || y.weak - x.weak > tol * 2.
                        || y.glare - x.glare > tol * 2.;
                    start = end;
                    hits.push(Hit {
                        key,
                        prior: x,
                        now: y,
                        frame,
                        increase,
                        change,
                        bg: old.background,
                        blocked,
                    });
                }
                ensure!(start == a.frames.len(), "incomplete light windows");
            }
        }
        hits.sort_by(|a, b| {
            b.blocked
                .cmp(&a.blocked)
                .then_with(|| b.increase.total_cmp(&a.increase))
                .then_with(|| b.change.total_cmp(&a.change))
        });
        let veto = hits.iter().filter(|h| h.blocked).count();
        let mut chosen = BTreeSet::new();
        let checks: Vec<_> = hits
            .iter()
            .filter(|h| h.key != "far" && chosen.insert(h.key))
            .map(Hit::json)
            .collect();
        let safe = missing.is_empty() && veto == 0 && total > 0;
        let details = json!({"windows":total,"vetoes":veto,"safe":safe,"missing":missing,"worst_window_increase":worst,
            "risk_windows":hits.iter().take(6).map(Hit::json).collect::<Vec<_>>(),"retest":checks,
            "rule":"Reject any window above tolerance in cost or contrast loss, twice tolerance in weak/glare or three times tolerance in single-frame risk. Reject unmeasured views."});
        Ok(Review {
            safe,
            details,
            cost: self.cost(current),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcfx::effect::cadence::screen::LightView;

    fn audit(risks: [f64; 2]) -> LightAudit {
        let frames: Vec<_> = risks
            .into_iter()
            .enumerate()
            .map(|(n, risk)| LightFrame {
                tick: n as u32 + 8,
                risk,
                layer: "wood".into(),
                contrast: 0.4,
                weak: 0.,
                hidden: 0.,
                glare: 0.,
                jump: 0.,
                legibility: 1.,
            })
            .collect();
        let window = LightWindow {
            start: 5,
            end: 10,
            frames: 2,
            mean: (risks[0] + risks[1]) * 0.5,
            contrast: 0.4,
            weak: 0.,
            hidden: 0.,
            glare: 0.,
            flicker: 0.,
            worst: frames[usize::from(risks[1] > risks[0])].clone(),
        };
        LightAudit {
            background: Backdrop::Ink,
            span: 5,
            targets: vec!["wood".into()],
            views: vec![LightView {
                camera: "近景".into(),
                summary: Some(window.clone()),
                windows: vec![window],
                frames,
            }],
        }
    }

    #[test]
    fn a_single_flash_can_veto_an_improved_average() -> Result<()> {
        let guard = Guard {
            goal: Goal::Vanilla,
            span: 5,
            tolerance: 0.01,
            reference: vec![audit([0.6, 0.1])],
        };
        let veto = guard.compare(&[audit([0.1, 0.2])])?;
        assert!(veto.cost < guard.baseline());
        assert!(!veto.safe);
        assert_eq!(veto.details["vetoes"], 1);
        assert_eq!(veto.details["retest"][0]["view"], "detail");
        assert_eq!(veto.details["retest"][0]["tick"], 9);
        assert!(guard.compare(&[audit([0.1, 0.13])])?.safe);
        assert!(!guard.compare(&[audit([0.1, 0.131])])?.safe);
        Ok(())
    }

    #[test]
    fn missing_views_and_misaligned_time_never_count_as_gains() -> Result<()> {
        let mut a = audit([0.4, 0.4]);
        a.views.push(LightView {
            camera: "俯视".into(),
            summary: None,
            windows: vec![],
            frames: vec![],
        });
        let guard = Guard {
            goal: Goal::Balanced,
            span: 5,
            tolerance: 0.01,
            reference: vec![a.clone()],
        };
        let result = guard.compare(&[a.clone()])?;
        assert!(!result.safe);
        assert_eq!(result.details["missing"], json!(["top"]));
        assert!(guard.compare(&[]).is_err());
        let mut other = a.clone();
        other.background = Backdrop::Paper;
        assert!(guard.compare(&[other]).is_err());
        a.views[0].frames[1].tick = 10;
        assert!(guard.compare(&[a]).is_err());
        Ok(())
    }
}
