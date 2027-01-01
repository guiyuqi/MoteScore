//! A contact samples its drivers once. Every layer of the clip reads the same
//! keyed values. Only the resulting geometry and integer emit ticks ship to MC.
use super::*;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    pub channel: String,
    pub curve: Vec<[f64; 2]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Parameter {
    pub id: String,
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub value: f64,
    pub source: String,
    pub curve: Vec<[f64; 2]>,
    pub origin: Vec3,
    pub seed: u32,
    pub exposed: bool,
    pub handle: bool,
    pub overrides: BTreeMap<String, f64>,
    pub bindings: Vec<Binding>,
}
impl Default for Parameter {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            min: 0.,
            max: 2.,
            value: 1.,
            source: "manual".into(),
            curve: vec![],
            origin: [0.; 3],
            seed: 0,
            exposed: true,
            handle: false,
            overrides: BTreeMap::new(),
            bindings: vec![],
        }
    }
}

pub const INPUTS: [(&str, &str); 11] = [
    ("manual", "手动"),
    ("speed", "速度"),
    ("vertical", "竖直速度"),
    ("horizontal", "水平速度"),
    ("angle", "入射角"),
    ("order", "触发次序"),
    ("progress", "动画进度"),
    ("random", "固定随机"),
    ("acceleration", "加速度"),
    ("distance", "距目标"),
    ("timeline", "自动化轨道"),
];
pub const OUTPUTS: [(&str, &str); 11] = [
    ("scale", "整体尺寸"),
    ("height", "高度"),
    ("width", "横向半径"),
    ("grain", "颗粒尺寸"),
    ("light", "亮度"),
    ("red", "红"),
    ("green", "绿"),
    ("blue", "蓝"),
    ("duration", "持续倍率"),
    ("turn", "转角"),
    ("delay", "延迟"),
];
pub fn bounds(channel: &str) -> (f64, f64) {
    match channel {
        "turn" => (-1080., 1080.),
        "delay" => (-256., 256.),
        "duration" => (0.25, 4.),
        "light" | "red" | "green" | "blue" => (0., 8.),
        _ => (0.01, 16.),
    }
}
fn in_range(n: f64, b: (f64, f64)) -> bool {
    (b.0..=b.1).contains(&n)
}
fn valid_map(keys: &[[f64; 2]], bounds: (f64, f64)) -> bool {
    (1..=64).contains(&keys.len())
        && keys
            .iter()
            .all(|[x, y]| x.abs() <= 1e8 && in_range(*y, bounds))
        && keys.windows(2).all(|p| p[0][0] < p[1][0])
}
/// Piecewise linear with constant tails. An empty input is the identity.
pub fn sample(keys: &[[f64; 2]], x: f64) -> f64 {
    let i = keys.partition_point(|p| p[0] <= x);
    if keys.is_empty() {
        return x;
    }
    if i == 0 {
        return keys[0][1];
    }
    let [a, b] = keys[i - 1];
    if i == keys.len() {
        return b;
    }
    let [c, d] = keys[i];
    b + (d - b) * ((x - a) / (c - a))
}

pub fn valid_time(duration: f64, warp: &[[f64; 2]]) -> bool {
    in_range(duration, bounds("duration"))
        && (warp.is_empty()
            || ((2..=32).contains(&warp.len())
                && warp.first() == Some(&[0., 0.])
                && warp.last() == Some(&[1., 1.])
                && warp
                    .windows(2)
                    .all(|p| p[0][0] < p[1][0] && p[0][1] <= p[1][1])))
}

pub(super) fn check(c: &clip::Clip) -> Result<()> {
    ensure!(
        valid_time(c.duration.unwrap_or(1.), &c.warp),
        "时间映射需要固定首尾、横坐标递增，不能倒退"
    );
    let mut names = HashSet::new();
    ensure!(
        c.params.len() <= 16
            && c.time_overrides.len() <= 1024
            && c.time_overrides.iter().all(|(k, v)| valid_id(k)
                && in_range(*v, bounds("duration"))
                && !c.detached.contains(k)),
        "参数过多或单次时长无效"
    );
    for p in &c.params {
        ensure!(
            valid_id(&p.id)
                && names.insert(&p.id)
                && p.label.chars().count() <= 48
                && !p.label.chars().any(char::is_control),
            "参数标识重复或名称无效"
        );
        let range = (p.min, p.max);
        ensure!(
            p.min >= -1e6
                && p.max <= 1e6
                && p.max - p.min >= 1e-6
                && in_range(p.value, range)
                && p.origin.iter().all(|a| a.abs() <= 30_000_000.),
            "参数范围或默认值无效"
        );
        ensure!(
            INPUTS.iter().any(|(id, _)| *id == p.source)
                && (p.curve.is_empty() || valid_map(&p.curve, range))
                && (p.source != "timeline" || !p.curve.is_empty()),
            "输入源或参数曲线无效"
        );
        ensure!(
            p.overrides.len() <= 1024
                && p.overrides
                    .iter()
                    .all(|(k, v)| valid_id(k) && in_range(*v, range) && !c.detached.contains(k)),
            "参数的触点覆盖无效"
        );
        ensure!(p.bindings.len() <= 32, "一个参数至多驱动 32 个目标");
        let mut outputs = HashSet::new();
        for b in &p.bindings {
            ensure!(
                b.event.as_ref().is_none_or(|k| c.events.contains(k))
                    && OUTPUTS.iter().any(|(id, _)| *id == b.channel)
                    && outputs.insert((&b.event, &b.channel)),
                "输出目标已失效或重复"
            );
            ensure!(
                valid_map(&b.curve, bounds(&b.channel)),
                "输出曲线需要递增输入和有效的输出范围"
            );
        }
    }
    Ok(())
}
/// Values are indexed by a stable segment key. A re-timed hit must not
/// consume the next hit's random sample or apply an override by position.
pub(super) struct Contact<'a> {
    pub key: &'a str,
    pub hit: Hit,
    pub occurrence: u32,
    pub acceleration: f64,
    pub duration: u32,
}
impl Parameter {
    fn read(&self, input: &Contact<'_>) -> f64 {
        if let Some(v) = self.overrides.get(input.key) {
            return *v;
        }
        let h = input.hit;
        let [x, y, z] = h.velocity;
        let horizontal = libm::hypot(x, z);
        let v = match self.source.as_str() {
            "manual" => return self.value,
            "speed" => length(h.velocity),
            "vertical" => y.abs(),
            "horizontal" => horizontal,
            "angle" => libm::atan2(y.abs(), horizontal).to_degrees(),
            "order" => input.occurrence as f64,
            "progress" => h.tick as f64 / input.duration.saturating_sub(1).max(1) as f64,
            "random" => {
                let mut state = self.seed ^ 2166136261;
                for byte in self.id.bytes().chain([0]).chain(input.key.bytes()) {
                    state = (state ^ u32::from(byte)).wrapping_mul(16777619);
                }
                state ^= state >> 16;
                state = state.wrapping_mul(0x7feb352d);
                state ^= state >> 15;
                f64::from(state) / f64::from(u32::MAX)
            }
            "acceleration" => input.acceleration,
            "distance" => length(sub(h.position, self.origin)),
            "timeline" => h.tick as f64,
            _ => unreachable!(),
        };
        sample(&self.curve, v).clamp(self.min, self.max)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    pub values: BTreeMap<String, f64>,
    pub scale: f64,
    pub height: f64,
    pub width: f64,
    pub grain: f64,
    pub color: Vec3,
    pub turn: f64,
    pub delay: f64,
    pub duration: f64,
    pub warp: Vec<[f64; 2]>,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            values: BTreeMap::new(),
            scale: 1.,
            height: 1.,
            width: 1.,
            grain: 1.,
            color: [1.; 3],
            turn: 0.,
            delay: 0.,
            duration: 1.,
            warp: vec![],
        }
    }
}
impl Motion {
    pub(super) fn neutral(&self) -> bool {
        self == &Self::default()
    }
    pub(super) fn valid(&self) -> bool {
        valid_time(self.duration, &self.warp)
            && self.values.len() <= 16
            && self
                .values
                .iter()
                .all(|(name, v)| valid_id(name) && v.abs() <= 1e6)
            && [self.scale, self.height, self.width, self.grain]
                .into_iter()
                .all(|v| in_range(v, bounds("scale")))
            && self.color.iter().all(|v| in_range(*v, bounds("light")))
            && in_range(self.turn, bounds("turn"))
            && in_range(self.delay, bounds("delay"))
    }
    pub(super) fn resolve(
        c: &clip::Clip,
        event: &str,
        input: Contact<'_>,
        mut out: Self,
    ) -> Result<Self> {
        if c.detached.iter().any(|k| k == input.key) {
            return Ok(out);
        }
        out.duration *= c
            .time_overrides
            .get(input.key)
            .copied()
            .or(c.duration)
            .unwrap_or(1.);
        if !c.warp.is_empty() {
            ensure!(
                out.warp.is_empty(),
                "该层已有固化时间曲线，请先解除时间映射"
            );
            out.warp.clone_from(&c.warp);
        }
        for p in &c.params {
            let v = p.read(&input);
            out.values.insert(p.id.clone(), v);
            for b in p
                .bindings
                .iter()
                .filter(|b| b.event.as_deref().is_none_or(|e| e == event))
            {
                let y = sample(&b.curve, v);
                match b.channel.as_str() {
                    "scale" => out.scale *= y,
                    "height" => out.height *= y,
                    "width" => out.width *= y,
                    "grain" => out.grain *= y,
                    "light" => out.color = mul(out.color, y),
                    "red" => out.color[0] *= y,
                    "green" => out.color[1] *= y,
                    "blue" => out.color[2] *= y,
                    "turn" => out.turn += y,
                    "delay" => out.delay += y,
                    "duration" => out.duration *= y,
                    _ => unreachable!(),
                }
            }
        }
        ensure!(
            out.valid(),
            "{} · {} 各参数叠加超出可用范围",
            event,
            input.key
        );
        Ok(out)
    }
    /// Keep pre-roll and contact fixed. Round once, after the entire warp.
    /// Each scheduled emission still runs only once, even during a hold.
    pub fn offset(&self, offset: i32, span: u32) -> i32 {
        if offset <= 0 || span == 0 || (self.warp.is_empty() && self.duration == 1.) {
            return offset;
        }
        (sample(&self.warp, offset as f64 / span as f64) * span as f64 * self.duration).round()
            as i32
    }
}

pub(super) fn change(
    d: &mut Value,
    id: &str,
    f: impl FnOnce(&mut clip::Clip) -> Result<()>,
) -> Result<()> {
    let row = d["response_clips"]
        .as_array_mut()
        .and_then(|a| a.iter_mut().find(|r| r["id"] == id))
        .context("片段不存在")?;
    let mut c: clip::Clip = serde_json::from_value(row.clone())?;
    f(&mut c)?;
    check(&c)?;
    *row = serde_json::to_value(c)?;
    Ok(())
}
