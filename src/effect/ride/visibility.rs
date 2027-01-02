//! Event-relative observation and bounded visual edits. The timeline belongs to
//! the contact. Moving the authored cue moves the observation and the A/B test.
use super::Plan;
use crate::effect::{Effect, LifetimeRange};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub mod fidelity;
pub mod layers;
pub mod phase;
mod projection;
pub mod rhythm;
pub mod risk;
pub use projection::{Frame, View};

const CAMERAS: [&str; 4] = ["front", "side", "detail", "top"];
const EDITS: [&str; 6] = ["spread", "tilt_up", "tilt_down", "grain", "relief", "delay"];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub event: String,
    pub occurrence: u32,
    pub offsets: Vec<i32>,
    pub primary: Option<String>,
    pub tolerance: f64,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            event: String::new(),
            occurrence: 1,
            offsets: vec![-6, 0, 3, 9, 18, 30],
            primary: None,
            tolerance: 0.02,
        }
    }
}
impl Request {
    fn primary(&self) -> Option<&str> {
        match self.primary.as_deref() {
            Some("close") => Some("detail"),
            other => other,
        }
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.occurrence > 0
                && (1..=12).contains(&self.offsets.len())
                && self.offsets.iter().all(|&t| (-71999..=71999).contains(&t))
                && self.offsets.windows(2).all(|p| p[0] < p[1]),
            "触发序号从 1 开始，观察偏移需为 1 至 12 个递增且不重复的刻数"
        );
        ensure!(
            self.primary().is_none_or(|c| CAMERAS.contains(&c)),
            "主机位不存在"
        );
        ensure!(
            (0.0..=0.1).contains(&self.tolerance),
            "容差应在 0 到 0.1 之间"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Windows {
    pub key: String,
    pub event: String,
    pub target: String,
    pub occurrence: u32,
    pub contact: u32,
    pub start: u32,
    pub ticks: Vec<u32>,
    pub offsets: Vec<i32>,
    pub omitted: Vec<i32>,
}
fn schedule(plan: &Plan, n: u32, req: &Request) -> Result<Windows> {
    let cue = plan
        .instances
        .iter()
        .find(|c| {
            c.active
                && (req.event.is_empty() || c.event == req.event)
                && c.occurrence == req.occurrence
        })
        .context("未找到该次有效触发")?;
    let contact = cue.contact.tick;
    let start = cue.start;
    let (offsets, omitted): (Vec<_>, _) = req
        .offsets
        .iter()
        .copied()
        .partition(|&o| contact.checked_add_signed(o).is_some_and(|t| t < n));
    ensure!(!offsets.is_empty(), "观察时刻均在作品范围以外");
    let ticks = offsets
        .iter()
        .map(|o| contact.checked_add_signed(*o).unwrap())
        .collect();
    Ok(Windows {
        event: cue.event.clone(),
        key: cue.key.clone(),
        target: cue.target.clone(),
        occurrence: req.occurrence,
        contact,
        start,
        ticks,
        offsets,
        omitted,
    })
}
/// Does not render or change any particle layers. Out-of-range offsets are
/// reported, never silently clamped to duplicate boundary frames.
pub fn windows_for_effect(fx: &Effect, req: &Request) -> Result<Windows> {
    req.validate()?;
    schedule(&fx.ride_plan, fx.duration, req)
}
pub fn windows(doc: &Value, req: &Request) -> Result<Windows> {
    req.validate()?;
    let plan = super::inspect(doc)?;
    let n = doc["timeline"]["duration_ticks"]
        .as_u64()
        .context("缺少作品时长")? as u32;
    schedule(&plan, n, req)
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Budget {
    pub peak: u64,
    pub total: u64,
    pub requested: u64,
    pub peak_requested: u64,
    pub expected: u64,
    pub upper: u64,
    pub stress: u64,
}
impl Budget {
    fn measure(fx: &Effect) -> Result<Self> {
        let tail;
        let rows = if fx.looping {
            fx.load_profile().context("负载超出分析上限")?
        } else {
            tail = fx.with_tail()?;
            tail.as_slice()
        };
        let life = LifetimeRange::estimate(rows, fx.looping);
        Ok(Self {
            peak: rows.iter().map(|x| x.commands).max().unwrap_or(0),
            total: rows.iter().map(|x| x.commands).sum(),
            requested: rows.iter().map(|x| x.requested).sum(),
            peak_requested: rows.iter().map(|x| x.requested).max().unwrap_or(0),
            expected: life.expected,
            upper: life.upper,
            stress: life.stress,
        })
    }
    fn compare(&self, base: &Self, blocked: &mut Vec<String>) {
        if self.peak > base.peak || self.peak_requested > base.peak_requested {
            blocked.push("peak".into());
        }
        if self.total != base.total || self.requested != base.requested {
            blocked.push("total".into());
        }
        if self.upper > base.upper || self.expected > base.expected || self.stress > base.stress {
            blocked.push("lifetime".into());
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    pub name: String,
    pub score: f64,
    pub worst: f64,
    pub eligible: bool,
    pub blocked: Vec<String>,
    pub views: Vec<View>,
    pub budget: Budget,
}
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub windows: Windows,
    pub candidates: Vec<Candidate>,
    pub selected: String,
    pub evidence: &'static str,
    #[serde(skip)]
    pub document: Value,
}
pub fn label(name: &str) -> &str {
    match name {
        "original" => "原稿",
        "spread" => "轮廓放宽 16%",
        "tilt_up" => "倾角加 6°",
        "tilt_down" => "倾角减 6°",
        "grain" => "颗粒增大 12%",
        "relief" => "轮廓放宽 12% · 颗粒减小 6%",
        "delay" => "响应延后一刻",
        "front" => "正面",
        "side" => "侧面",
        "detail" | "close" => "近景",
        "top" => "俯视",
        "peak" => "每刻峰值增加",
        "total" => "总发射量改变",
        "lifetime" => "在场负载增加",
        "missing" => "原有可见阶段消失",
        "regression" => "局部机位退步",
        "hidden" => "遮挡邻层增加",
        "unobserved" => "观察窗口没有可见目标",
        "incompatible" => "当前图层不支持此调整",
        "contact" => "触发记录变化",
        "redistributed" => "其他实例的逐刻发射量改变",
        _ => name,
    }
}

fn curve(
    v: &mut Value,
    initial: Value,
    mut change: impl FnMut(&mut Value) -> Result<()>,
) -> Result<()> {
    if v.is_null() {
        *v = json!({"const":initial});
    }
    if let Some(v) = v.get_mut("const") {
        return change(v);
    }
    for k in v["keyframes"].as_array_mut().context("需要常量或关键帧")? {
        change(&mut k["value"])?;
    }
    Ok(())
}
fn scalar(v: &mut Value, factor: f64, shift: f64) -> Result<()> {
    *v = json!(v.as_f64().context("曲线分量无效")? * factor + shift);
    Ok(())
}
fn adjusted(doc: &Value, w: &Windows, name: &str) -> Result<Value> {
    let mut d = doc.clone();
    if name == "original" {
        return Ok(d);
    }
    ensure!(EDITS.contains(&name), "不支持的视觉候选");
    if let Some(rule) = d["responses"].as_array_mut().and_then(|a| {
        a.iter_mut()
            .find(|r| r["id"] == w.event && r["repeat"].is_object())
    }) {
        let mut cfg: super::Repeat = serde_json::from_value(rule["repeat"].clone())?;
        let i = cfg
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
        let edit = &mut cfg.edits[i].transform;
        let look = cfg.looks.entry(w.key.clone()).or_default();
        match name {
            "spread" => edit.scale *= 1.16,
            "relief" => {
                edit.scale *= 1.12;
                look.grain *= 0.94;
            }
            "grain" => look.grain *= 1.12,
            "tilt_up" => look.tilt += 6.,
            "tilt_down" => look.tilt -= 6.,
            "delay" => edit.delay += 1,
            _ => unreachable!(),
        }
        rule["repeat"] = serde_json::to_value(cfg)?;
        return Ok(d);
    }
    if name == "delay" {
        let rule = d["responses"]
            .as_array_mut()
            .context("缺少响应")?
            .iter_mut()
            .find(|r| r["id"] == w.event)
            .context("找不到事件")?;
        rule["delay"] = json!(rule["delay"].as_u64().unwrap_or(0) + 1);
        return Ok(d);
    }
    let e = d["emitters"]
        .as_array_mut()
        .context("缺少图层")?
        .iter_mut()
        .find(|e| e["id"] == w.target)
        .context("响应层缺失")?;
    match name {
        "spread" | "relief" => {
            let f = if name == "spread" { 1.16 } else { 1.12 };
            curve(&mut e["transform"]["scale"], json!([1., 1., 1.]), |v| {
                for c in v.as_array_mut().context("需要三维尺寸")? {
                    scalar(c, f, 0.)?;
                }
                Ok(())
            })?;
        }
        "tilt_up" | "tilt_down" => {
            let a = if name == "tilt_up" { 6. } else { -6. };
            curve(
                &mut e["transform"]["rotation_deg"],
                json!([0., 0., 0.]),
                |v| scalar(&mut v[0], 1., a),
            )?;
        }
        _ => {}
    }
    if name == "grain" || name == "relief" {
        let f = if name == "grain" { 1.12 } else { 0.94 };
        let v = e
            .pointer_mut("/output/config/scale")
            .context("响应层无可调粒径")?;
        curve(v, json!(1.), |v| scalar(v, f, 0.))?;
    }
    Ok(d)
}

impl Candidate {
    fn measure(name: &str, fx: &Effect, w: &Windows, req: &Request) -> Result<Self> {
        ensure!(
            fx.duration <= 7200 && fx.counts.total <= 1_000_000,
            "请将观察作品限制在 7200 刻和 100 万点内"
        );
        let budget = Budget::measure(fx)?;
        Self::measure_cached(name, fx, w, req, budget)
    }
    fn measure_cached(
        name: &str,
        fx: &Effect,
        w: &Windows,
        req: &Request,
        budget: Budget,
    ) -> Result<Self> {
        let views = projection::views(fx, w, &w.target)?;
        let mut total = 0.;
        let mut weight = 0.;
        let mut worst: f64 = 1.;
        for view in &views {
            let m = if req.primary() == Some(&view.camera) {
                2.
            } else {
                1.
            };
            total += m * view.score;
            weight += m;
            worst = worst.min(view.score);
        }
        let score = 0.6 * total / weight + 0.4 * worst;
        Ok(Self {
            name: name.into(),
            score,
            worst,
            budget,
            views,
            eligible: true,
            blocked: Vec::new(),
        })
    }
    fn guard(&mut self, base: &Self, tolerance: f64) {
        self.budget.compare(&base.budget, &mut self.blocked);
        let mut missing = false;
        let mut loss = false;
        let mut hidden = false;
        let mut observed = false;
        for (a, b) in base.views.iter().zip(&self.views) {
            loss |= b.score + tolerance < a.score;
            for (x, y) in a.frames.iter().zip(&b.frames) {
                observed |= x.visible >= 0.5;
                missing |= x.visible >= 0.5 && y.visible < 0.5;
                loss |= y.score + tolerance < x.score;
                hidden |= y.overpaint > x.overpaint + tolerance;
            }
        }
        for (failed, key) in [
            (!observed, "unobserved"),
            (missing, "missing"),
            (loss, "regression"),
            (hidden, "hidden"),
        ] {
            if failed {
                self.blocked.push(key.into());
            }
        }
        self.eligible = self.blocked.is_empty();
    }
}

fn parse(doc: &Value) -> Result<Effect> {
    Effect::parse(&serde_json::to_vec(doc)?)
}
// The per-instance priority can change with scale and age, even when
// the aggregate stays constant. Compare all *other* pulses in frame order.
fn neighbours<'a>(plan: &'a Plan, w: &'a Windows) -> impl Iterator<Item = (&'a str, u32, u32)> {
    plan.owners.iter().flat_map(move |(event, rows)| {
        rows.iter().flat_map(move |(&t, owners)| {
            owners
                .iter()
                .copied()
                .filter(move |&i| *event != w.event || i != w.occurrence)
                .map(move |i| (event.as_str(), t, i))
        })
    })
}
fn test_variant(
    doc: &Value,
    req: &Request,
    w: &Windows,
    name: &str,
    base: &Candidate,
    original: &Plan,
) -> Result<(Candidate, Value)> {
    let d = adjusted(doc, w, name)?;
    let fx = parse(&d)?;
    let after = schedule(&fx.ride_plan, fx.duration, req)?;
    let mut c = Candidate::measure(name, &fx, &after, req)?;
    if after.key != w.key
        || after.contact != w.contact
        || after.event != w.event
        || after.target != w.target
    {
        c.blocked.push("contact".into());
    }
    if !neighbours(original, w).eq(neighbours(&fx.ride_plan, &after)) {
        c.blocked.push("redistributed".into());
    }
    c.guard(base, req.tolerance);
    Ok((c, d))
}
fn baseline(doc: &Value, req: &Request) -> Result<(Windows, Candidate, Plan)> {
    req.validate()?;
    let fx = parse(doc)?;
    let w = schedule(&fx.ride_plan, fx.duration, req)?;
    let c = Candidate::measure("original", &fx, &w, req)?;
    Ok((w, c, fx.ride_plan))
}
/// Explicit selection still requires the hard gates; a suggestion does not
/// grant permission to mutate the project.
pub fn variant(doc: &Value, req: &Request, name: &str) -> Result<Value> {
    let (w, base, original) = baseline(doc, req)?;
    if name == "original" {
        return Ok(doc.clone());
    }
    let (c, d) = test_variant(doc, req, &w, name, &base, &original)?;
    ensure!(c.eligible, "候选未通过保护检查 {:?}", c.blocked);
    Ok(d)
}
pub fn optimize(doc: &Value, req: &Request) -> Result<Report> {
    let (windows, base, original) = baseline(doc, req)?;
    let mut document = doc.clone();
    let mut selected = base.name.clone();
    let mut score = base.score;
    let mut candidates = Vec::new();
    for name in EDITS {
        let candidate = match test_variant(doc, req, &windows, name, &base, &original) {
            Ok((c, d)) => {
                if c.eligible && c.score > score + 1e-6 {
                    selected = c.name.clone();
                    document = d;
                    score = c.score;
                }
                c
            }
            Err(_) => Candidate {
                name: name.into(),
                score: 0.,
                worst: 0.,
                views: vec![],
                eligible: false,
                blocked: vec!["incompatible".into()],
                budget: Budget::default(),
            },
        };
        candidates.push(candidate);
    }
    candidates.push(base);
    candidates.sort_by(|a, b| {
        b.eligible
            .cmp(&a.eligible)
            .then_with(|| b.score.total_cmp(&a.score))
    });
    Ok(Report {
        windows,
        candidates,
        selected,
        document,
        evidence: "offline_projection",
    })
}
