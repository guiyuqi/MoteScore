//! An accent describes visual intent, not a count multiplier. Compare the
//! sequence on the actual sampled frames, including earlier contacts' dust.
use super::*;
use std::collections::BTreeSet;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub event: String,
    pub occurrences: Vec<u32>,
    pub offsets: Vec<i32>,
    pub primary: Option<String>,
    pub tolerance: f64,
    pub preset: String,
    pub weights: Vec<f64>,
    pub joint: bool,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            event: String::new(),
            occurrences: vec![],
            offsets: vec![-6, 0, 9, 30],
            primary: None,
            tolerance: 0.02,
            preset: "balanced".into(),
            weights: vec![],
            joint: false,
        }
    }
}
impl Request {
    fn focus(&self, occurrence: u32) -> super::Request {
        super::Request {
            event: self.event.clone(),
            occurrence,
            offsets: self.offsets.clone(),
            primary: self.primary.clone(),
            tolerance: self.tolerance,
        }
    }
    pub fn collect(&self, fx: &Effect) -> Result<Vec<Windows>> {
        self.focus(1).validate()?;
        ensure!(
            fx.duration <= 7200 && fx.counts.total <= 1_000_000 && !fx.looping,
            "序列评估支持非循环作品，最多 7200 刻和 100 万点"
        );
        ensure!(
            fx.ride_plan.owners.contains_key(&self.event),
            "需要已启用的重复响应"
        );
        let ids = if self.occurrences.is_empty() {
            fx.ride_plan
                .instances
                .iter()
                .filter(|i| i.event == self.event && i.active)
                .map(|i| i.occurrence)
                .collect()
        } else {
            self.occurrences.clone()
        };
        ensure!(
            (2..=12).contains(&ids.len()) && ids.windows(2).all(|w| w[0] < w[1]),
            "请选择 2 至 12 次按先后排列的触发"
        );
        self.targets(ids.len())?;
        ids.into_iter()
            .map(|i| schedule(&fx.ride_plan, fx.duration, &self.focus(i)))
            .collect()
    }
    fn targets(&self, n: usize) -> Result<Vec<f64>> {
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f64 / (n - 1) as f64;
            out.push(match self.preset.as_str() {
                "balanced" => 1.,
                "fade" => 1. - 0.5 * t,
                "rise" => 0.5 + 0.5 * t,
                "middle" => {
                    if t <= 0.5 {
                        0.7 + 0.6 * t
                    } else {
                        1. - 0.7 * (t - 0.5)
                    }
                }
                "final" => {
                    if t <= 0.5 {
                        0.6 + 0.3 * t
                    } else {
                        0.75 + 0.5 * (t - 0.5)
                    }
                }
                "custom" => {
                    ensure!(self.weights.len() == n, "请为每次触发指定强度");
                    self.weights[i]
                }
                _ => anyhow::bail!("未知节奏"),
            });
        }
        ensure!(
            out.iter().all(|x| (0.1..=1.).contains(x)),
            "相对强度范围 0.1 到 1"
        );
        Ok(out)
    }
}
pub fn windows(doc: &Value, req: &Request) -> Result<Vec<Windows>> {
    req.collect(&parse(doc)?)
}
#[derive(Clone, Debug, Serialize)]
pub struct Trial {
    pub name: String,
    pub score: f64,
    pub worst: f64,
    pub eligible: bool,
    pub blocked: Vec<String>,
    pub budget: Budget,
    pub events: Vec<Candidate>,
    pub strengths: Vec<f64>,
    pub overlap: f64,
    pub transfers: u32,
    pub error: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub windows: Vec<Windows>,
    pub weights: Vec<f64>,
    pub candidates: Vec<Trial>,
    pub selected: String,
    #[serde(skip)]
    pub document: Value,
    pub evidence: &'static str,
}
pub fn label(name: &str) -> &str {
    match name {
        "balance" => "补足弱拍",
        "accent" => "按节奏调整",
        "clear" => "轮廓分离",
        "share" => "同刻让位",
        "exchange" => "让位与补强",
        "interference" => "前后触发相互遮挡",
        "rhythm" => "节奏偏差扩大",
        "locked" => "受保护实例改变",
        "fade" => "渐弱",
        "rise" => "渐强",
        "middle" => "中间强调",
        "final" => "重音收尾",
        "custom" => "自定义",
        "balanced" => "均衡",
        _ => super::label(name),
    }
}
fn normalize(values: &[f64]) -> Vec<f64> {
    let high = values.iter().copied().fold(1e-9, f64::max);
    values.iter().map(|v| v / high).collect()
}
impl Trial {
    fn measure(
        name: &str,
        fx: &Effect,
        ws: &[Windows],
        req: &Request,
        weights: &[f64],
    ) -> Result<Self> {
        let budget = Budget::measure(fx)?;
        let mut strengths = vec![];
        let mut events = vec![];
        let mut worst: f64 = 1.;
        let mut overlap: f64 = 0.;
        let mut total = 0.;
        for (w, &weight) in ws.iter().zip(weights) {
            let sample =
                Candidate::measure_cached(name, fx, w, &req.focus(w.occurrence), budget.clone())?;
            let mut power = 0.;
            let mut count = 0.;
            for view in &sample.views {
                let priority = if req.focus(1).primary() == Some(&view.camera) {
                    2.
                } else {
                    1.
                };
                let mut value = 0.;
                let mut phases = 0.;
                for f in view.frames.iter().filter(|f| f.active && f.offset >= 0) {
                    let k = if f.tick <= w.start + 3 { 2. } else { 1. };
                    value += k * libm::sqrt(f.visible) * f.contrast;
                    phases += k;
                    overlap = overlap.max(f.interference);
                }
                power += priority * value / f64::max(1., phases);
                count += priority;
            }
            strengths.push(power / count);
            worst = worst.min(sample.worst);
            total += weight * sample.score;
            events.push(sample);
        }
        let strengths = normalize(&strengths);
        let error = strengths
            .iter()
            .zip(normalize(weights))
            .map(|(x, y)| (x - y).abs())
            .sum::<f64>()
            / weights.len() as f64;
        let score = 0.45 * total / weights.iter().sum::<f64>() + 0.25 * worst + 0.3 * (1. - error)
            - 0.2 * overlap;
        let eligible = strengths.iter().all(|x| *x > 0.);
        Ok(Self {
            name: name.into(),
            score,
            worst,
            eligible,
            blocked: if eligible {
                vec![]
            } else {
                vec!["unobserved".into()]
            },
            budget,
            events,
            strengths,
            overlap,
            transfers: 0,
            error,
        })
    }
    fn guard(&mut self, base: &Self, req: &Request) {
        for (x, y) in self.events.iter_mut().zip(&base.events) {
            x.guard(y, req.tolerance);
            self.blocked.extend(x.blocked.iter().cloned());
            if x.views.iter().zip(&y.views).any(|(a, b)| {
                a.frames
                    .iter()
                    .zip(&b.frames)
                    .any(|(u, v)| u.interference > v.interference + req.tolerance)
            }) {
                self.blocked.push("interference".into());
            }
        }
        if self.error > base.error + req.tolerance {
            self.blocked.push("rhythm".into())
        }
        self.blocked.sort();
        self.blocked.dedup();
        self.eligible = self.blocked.is_empty();
    }
}
fn tune(
    doc: &Value,
    req: &Request,
    ws: &[Windows],
    weights: &[f64],
    base: &Trial,
    name: &str,
    movable: &BTreeSet<u32>,
) -> Result<Value> {
    let mut out = doc.clone();
    let r = out["responses"]
        .as_array_mut()
        .context("缺少响应")?
        .iter_mut()
        .find(|r| r["id"] == req.event)
        .context("响应已删除")?;
    let mut cfg: super::super::Repeat = serde_json::from_value(r["repeat"].clone())?;
    let targets = normalize(weights);
    for (i, w) in ws.iter().enumerate() {
        if !movable.contains(&w.occurrence) {
            continue;
        }
        if matches!(name, "share" | "exchange") {
            cfg.shares.insert(w.key.clone(), weights[i]);
            if name == "share" {
                continue;
            }
        }
        let delta = targets[i] - base.strengths[i];
        let scale = match name {
            "balance" | "exchange" => 1. + (delta * 0.6).clamp(0., 0.22),
            "accent" => 1. + (delta * 0.35).clamp(-0.06, 0.15),
            "clear" => 1. + 0.08 * targets[i],
            _ => anyhow::bail!("未知节奏候选"),
        };
        if (scale - 1.).abs() < 1e-8 {
            continue;
        }
        let ix = cfg
            .edits
            .iter()
            .position(|e| e.key == w.key)
            .unwrap_or_else(|| {
                cfg.edits
                    .push(crate::effect::contact::independent::InstanceEdit {
                        key: w.key.clone(),
                        ..Default::default()
                    });
                cfg.edits.len() - 1
            });
        cfg.edits[ix].transform.scale *= scale;
    }
    r["repeat"] = serde_json::to_value(cfg)?;
    Ok(out)
}
fn accounting(
    before: &Plan,
    after: &Plan,
    event: &str,
    movable: &BTreeSet<u32>,
    joint: bool,
    trial: &mut Trial,
) {
    for (id, old) in &before.owners {
        let Some(new) = after.owners.get(id) else {
            trial.blocked.push("contact".into());
            continue;
        };
        if id != event {
            if old != new {
                trial.blocked.push("redistributed".into())
            }
            continue;
        }
        if !old.keys().eq(new.keys()) {
            trial.blocked.push("redistributed".into());
            continue;
        }
        for (t, a) in old {
            let b = &new[t];
            if a == b {
                continue;
            }
            if !joint || a.len() != b.len() {
                trial.blocked.push("redistributed".into());
                break;
            }
            let mut delta = std::collections::BTreeMap::<u32, i32>::new();
            for &i in a {
                *delta.entry(i).or_default() -= 1
            }
            for &i in b {
                *delta.entry(i).or_default() += 1
            }
            for (i, d) in delta {
                if d != 0 && !movable.contains(&i) {
                    trial.blocked.push("locked".into());
                }
                if d > 0 {
                    trial.transfers += d as u32;
                }
            }
        }
    }
}
pub fn optimize(doc: &Value, req: &Request) -> Result<Report> {
    let original = parse(doc)?;
    let windows = req.collect(&original)?;
    let weights = req.targets(windows.len())?;
    let movable = original
        .ride_plan
        .instances
        .iter()
        .filter(|i| {
            i.event == req.event
                && !i.locked
                && windows.iter().any(|w| w.occurrence == i.occurrence)
        })
        .map(|i| i.occurrence)
        .collect();
    let base = Trial::measure("original", &original, &windows, req, &weights)?;
    let mut selected = base.name.clone();
    let mut document = doc.clone();
    let mut score = base.score;
    let mut candidates = vec![];
    for name in ["balance", "accent", "clear", "share", "exchange"] {
        if !req.joint && matches!(name, "share" | "exchange") {
            continue;
        }
        let test = || -> Result<(Trial, Value)> {
            let d = tune(doc, req, &windows, &weights, &base, name, &movable)?;
            let fx = parse(&d)?;
            let after = req.collect(&fx)?;
            ensure!(
                after.len() == windows.len()
                    && after.iter().zip(&windows).all(|(a, b)| a.event == b.event
                        && a.key == b.key
                        && a.contact == b.contact
                        && a.target == b.target
                        && a.start == b.start),
                "接触发生变化"
            );
            let mut trial = Trial::measure(name, &fx, &after, req, &weights)?;
            accounting(
                &original.ride_plan,
                &fx.ride_plan,
                &req.event,
                &movable,
                req.joint,
                &mut trial,
            );
            trial.guard(&base, req);
            Ok((trial, d))
        };
        match test() {
            Ok((c, d)) => {
                if c.eligible && c.score > score + 1e-6 {
                    score = c.score;
                    selected = c.name.clone();
                    document = d;
                }
                candidates.push(c);
            }
            Err(_) => candidates.push(Trial {
                name: name.into(),
                score: 0.,
                worst: 0.,
                eligible: false,
                blocked: vec!["incompatible".into()],
                events: vec![],
                strengths: vec![],
                budget: Budget::default(),
                overlap: 0.,
                transfers: 0,
                error: 1.,
            }),
        }
    }
    candidates.push(base);
    candidates.sort_by(|a, b| {
        b.eligible
            .cmp(&a.eligible)
            .then_with(|| b.score.total_cmp(&a.score))
    });
    Ok(Report {
        windows,
        weights,
        candidates,
        selected,
        document,
        evidence: "offline_projection",
    })
}

/// Evaluate a user-supplied parameter variant with the same cameras, visibility
/// and hard limits as the rhythm optimizer. No admission transfers are implicit.
pub fn compare(doc: &Value, candidate: &Value, req: &Request) -> Result<Report> {
    let a = parse(doc)?;
    let b = parse(candidate)?;
    let windows = req.collect(&a)?;
    let after = req.collect(&b)?;
    let weights = req.targets(windows.len())?;
    ensure!(
        after.len() == windows.len()
            && after.iter().zip(&windows).all(|(x, y)| x.key == y.key
                && x.target == y.target
                && x.contact == y.contact
                && x.start == y.start),
        "参数改变了观察触点"
    );
    let base = Trial::measure("original", &a, &windows, req, &weights)?;
    let mut trial = Trial::measure("parameter", &b, &after, req, &weights)?;
    let selected: BTreeSet<_> = windows.iter().map(|w| w.occurrence).collect();
    let plan = &a.ride_plan;
    let siblings = plan.clips.iter().find(|c| c.events.contains(&req.event));
    let mut related = Vec::new();
    ensure!(
        plan.instances.len() == b.ride_plan.instances.len(),
        "响应实例数改变"
    );
    for (x, y) in plan.instances.iter().zip(&b.ride_plan.instances) {
        ensure!(
            x.event == y.event
                && x.key == y.key
                && x.contact.tick == y.contact.tick
                && x.target == y.target
                && x.occurrence == y.occurrence,
            "实例身份变化"
        );
        let focus = selected.contains(&x.occurrence)
            && (x.event == req.event || siblings.is_some_and(|c| c.events.contains(&x.event)));
        let mut ma = x.motion.clone();
        ma.values.clear();
        let mut mb = y.motion.clone();
        mb.values.clear();
        if (!focus || x.locked)
            && (x.start != y.start
                || x.scale != y.scale
                || x.tint != y.tint
                || x.offset != y.offset
                || x.angle != y.angle
                || ma != mb
                || x.locked != y.locked)
        {
            trial
                .blocked
                .push(if x.locked { "locked" } else { "contact" }.into());
        }
        if x.clipped != y.clipped
            || x.active != y.active
            || x.assigned != y.assigned
            || x.limit != y.limit
        {
            trial.blocked.push("redistributed".into());
        }
        if focus && x.active && x.event != req.event && ma != mb {
            related.push(x);
        }
    }
    for x in related {
        let mut sub = req.focus(x.occurrence);
        sub.event.clone_from(&x.event);
        let old = windows_for_effect(&a, &sub)?;
        let new = windows_for_effect(&b, &sub)?;
        let first = Candidate::measure_cached("original", &a, &old, &sub, base.budget.clone())?;
        let mut next =
            Candidate::measure_cached("parameter", &b, &new, &sub, trial.budget.clone())?;
        next.guard(&first, req.tolerance);
        trial.blocked.extend(next.blocked);
    }
    trial.guard(&base, req);
    let improve = trial.eligible && trial.score > base.score + 1e-6;
    Ok(Report {
        windows,
        weights,
        selected: if improve { "parameter" } else { "original" }.into(),
        candidates: vec![trial, base],
        document: if improve { candidate } else { doc }.clone(),
        evidence: "offline_projection",
    })
}
