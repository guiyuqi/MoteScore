//! Diagnose emitted contours and bake bounded corrections on the project clock.
//! The solver never runs in Minecraft. Authored paths and emitter clocks are immutable.
use super::*;
use crate::effect::Effect;
mod framing;
mod measure;
mod solve;
use measure::Study;

// Rank all slot assignments against the same authored trajectory.
pub(super) struct Comparison(Study);
impl Comparison {
    pub fn from_source(d: &Value, id: &str, s: &Settings, fx: &Effect) -> Result<Self> {
        Ok(Self(Study::new(d, id, s, fx)?))
    }
    pub fn report(&self, s: &Settings) -> Result<Value> {
        Ok(self.0.evaluate(s, &Tracks::new())?.report(&self.0, s))
    }
    pub fn compare(&self, d: &Value, id: &str, s: &Settings, fx: &Effect) -> Result<Value> {
        let study = Study::new(d, id, s, fx)?;
        Ok(study
            .evaluate_from(s, &Tracks::new(), Some(&self.0))?
            .report(&study, s))
    }
}
pub use solve::plan;
pub(super) use solve::protect;
const VIEWS: [&str; 4] = ["front", "side", "top", "detail"];
const ZERO: Vec3 = [0.; 3];
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: Vec3, x: f64) -> Vec3 {
    a.map(|v| v * x)
}
fn length(a: Vec3) -> f64 {
    libm::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])
}
fn mix(a: Vec3, b: Vec3, u: f64) -> Vec3 {
    add(a, mul(sub(b, a), u))
}
fn smooth(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[serde(skip_serializing_if = "legacy")]
    pub preference: String,
    #[serde(skip_serializing_if = "standard_margin")]
    pub margin: f64,
    pub mode: String,
    pub view: String,
    pub gap: f64,
    pub limit: f64,
    pub locked: Vec<String>,
    pub rules: Vec<Rule>,
}
fn legacy(s: &str) -> bool {
    s == "legacy"
}
fn standard_margin(v: &f64) -> bool {
    *v == 24.
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            preference: "legacy".into(),
            margin: 24.,
            mode: "auto".into(),
            view: "front".into(),
            gap: 0.25,
            limit: 1.2,
            locked: vec![],
            rules: vec![],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub kind: String,
    pub member: String,
    pub target: String,
    pub start: u32,
    pub end: u32,
    #[serde(default)]
    pub offset: Vec3,
    #[serde(default = "default_radius")]
    pub radius: f64,
    #[serde(default = "default_turns")]
    pub turns: f64,
}
fn default_radius() -> f64 {
    1.8
}
fn default_turns() -> f64 {
    1.
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            kind: "allow".into(),
            member: String::new(),
            target: String::new(),
            start: 0,
            end: 0,
            offset: ZERO,
            radius: default_radius(),
            turns: default_turns(),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    #[serde(default)]
    pub offset: Vec3,
    #[serde(default)]
    pub bank: f64,
}
type Tracks = BTreeMap<String, Vec<Key>>;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bake {
    pub settings: Settings,
    pub tracks: Tracks,
}

impl Settings {
    fn validate(&self, c: &Definition, n: u32) -> Result<()> {
        ensure!(
            (0.0..=180.).contains(&self.margin)
                && matches!(
                    self.preference.as_str(),
                    "legacy" | "balanced" | "outline" | "frame" | "motion" | "original"
                )
                && (0.0..=8.).contains(&self.gap)
                && (0.0..=32.).contains(&self.limit)
                && self.rules.len() <= 32
                && self.locked.len() <= 31
                && VIEWS.contains(&self.view.as_str())
                && matches!(
                    self.mode.as_str(),
                    "auto" | "space" | "side" | "lift" | "pace" | "bank" | "rules"
                ),
            "交会参数越界或模式/机位未知"
        );
        let mut ids = Set::from([c.id.clone()]);
        for i in &c.instances {
            ensure!(ids.insert(i.id.clone()), "交会时成员与源需使用不同名称");
        }
        let mut seen = Set::new();
        for x in &self.locked {
            ensure!(
                x != &c.id && ids.contains(x) && seen.insert(x.clone()),
                "固定成员重复或不存在 {x}"
            );
        }
        for (i, r) in self.rules.iter().enumerate() {
            ensure!(
                r.member != c.id
                    && ids.contains(&r.member)
                    && r.target != r.member
                    && ids.contains(&r.target)
                    && r.start <= r.end
                    && r.end < n
                    && r.offset.iter().all(|x| x.abs() <= 64.)
                    && (0.0..=64.).contains(&r.radius)
                    && r.turns.abs() <= 8.
                    && matches!(
                        r.kind.as_str(),
                        "allow" | "meet" | "follow" | "distance" | "orbit" | "separate"
                    ),
                "第 {} 条交会的成员、时间或约束值无效",
                i + 1
            );
        }
        Ok(())
    }
    fn allowed(&self, t: u32, a: &str, b: &str) -> bool {
        self.rules.iter().any(|r| {
            r.kind == "allow"
                && (r.start..=r.end).contains(&t)
                && ((r.member == a && r.target == b) || (r.member == b && r.target == a))
        })
    }
}
impl Bake {
    pub(super) fn validate(&self, c: &Definition, n: u32) -> Result<()> {
        self.settings.validate(c, n)?;
        for (id, k) in &self.tracks {
            ensure!(
                c.instances.iter().any(|q| &q.id == id) && !self.settings.locked.contains(id),
                "修正轨道指向不存在或固定的成员 {id}"
            );
            ensure!(
                (1..=4096).contains(&k.len())
                    && k.windows(2).all(|w| w[0].tick < w[1].tick)
                    && k.iter().all(|q| q.tick < n
                        && q.bank.abs() <= 60.
                        && length(q.offset) <= self.settings.limit + 1e-7),
                "成员 {id} 的修正帧超限或乱序"
            );
        }
        Ok(())
    }
}
pub fn sample(keys: &[Key], t: u32) -> (Vec3, f64) {
    if keys.is_empty() {
        return (ZERO, 0.);
    }
    let i = keys.partition_point(|q| q.tick < t).min(keys.len() - 1);
    let a = &keys[i.saturating_sub(1)];
    let b = &keys[i];
    let w =
        t.saturating_sub(a.tick).min(b.tick - a.tick) as f64 / f64::from((b.tick - a.tick).max(1));
    (mix(a.offset, b.offset, w), a.bank + (b.bank - a.bank) * w)
}
pub fn settings(d: &Value, id: &str) -> Result<Settings> {
    Ok(definitions(d)?[index(d, id)?]
        .encounter
        .as_ref()
        .map(|b| b.settings.clone())
        .unwrap_or_default())
}
pub fn clear(d: &mut Value, id: &str) -> Result<()> {
    let i = index(d, id)?;
    d["components"][i]
        .as_object_mut()
        .context("无效组件")?
        .remove("encounter");
    Ok(())
}
pub fn diagnose(d: &Value, id: &str, s: &Settings) -> Result<Value> {
    let fx = Effect::parse(&serde_json::to_vec(d)?)?;
    let study = Study::new(d, id, s, &fx)?;
    Ok(study.evaluate(s, &Tracks::new())?.report(&study, s))
}
