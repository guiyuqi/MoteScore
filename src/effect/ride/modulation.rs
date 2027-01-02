//! Shared, feed-forward control signals, evaluated on integer output ticks.
//! Route offsets precede contact detection. Visual outputs never re-enter it.
use super::super::ParticleIR;
use super::*;

pub const CLOCKS: [(&str, &str); 3] = [
    ("global", "作品时间"),
    ("local", "逐次重启"),
    ("trigger", "触发时锁存"),
];
pub const SHAPES: [(&str, &str); 7] = [
    ("curve", "关键帧"),
    ("envelope", "包络"),
    ("sine", "正弦"),
    ("triangle", "三角"),
    ("pulse", "脉冲"),
    ("saw", "锯齿"),
    ("noise", "平滑噪声"),
];
pub const CHANNELS: [(&str, &str); 12] = [
    ("light", "亮度"),
    ("scale", "尺寸"),
    ("width", "宽度"),
    ("height", "高度"),
    ("grain", "颗粒"),
    ("red", "红"),
    ("green", "绿"),
    ("blue", "蓝"),
    ("turn", "转角"),
    ("x", "位移 X"),
    ("y", "位移 Y"),
    ("z", "位移 Z"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ride: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Vec3>,
    #[serde(skip)]
    pub(in crate::effect) placement: Option<crate::effect::component::motion::Placement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<Vec3>,
    #[serde(default)]
    pub delay: i32,
    pub channel: String,
    pub curve: Vec<[f64; 2]>,
}
pub fn bounds(channel: &str) -> (f64, f64) {
    match channel {
        "x" | "y" | "z" => (-256., 256.),
        _ => param::bounds(channel),
    }
}
pub fn displacement(channel: &str) -> bool {
    matches!(channel, "x" | "y" | "z")
}
fn global() -> String {
    "global".into()
}
fn curve() -> String {
    "curve".into()
}
fn axis() -> Vec3 {
    [1., 0., 0.]
}
fn period() -> f64 {
    40.
}
fn attack() -> u32 {
    4
}
fn hold() -> u32 {
    3
}
fn release() -> u32 {
    22
}
fn seed() -> u32 {
    1
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modulator {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "global")]
    pub clock: String,
    #[serde(default = "curve")]
    pub shape: String,
    #[serde(default)]
    pub curve: Vec<[f64; 2]>,
    #[serde(default = "attack")]
    pub attack: u32,
    #[serde(default = "hold")]
    pub hold: u32,
    #[serde(default = "release")]
    pub release: u32,
    #[serde(default = "period")]
    pub period: f64,
    #[serde(default)]
    pub phase: f64,
    #[serde(default = "seed")]
    pub seed: u32,
    #[serde(default)]
    pub delay: i32,
    #[serde(default)]
    pub smooth: u32,
    #[serde(default = "one")]
    pub gain: f64,
    #[serde(default)]
    pub bias: f64,
    #[serde(default)]
    pub invert: bool,
    #[serde(default)]
    pub origin: Vec3,
    #[serde(default = "axis")]
    pub direction: Vec3,
    #[serde(default)]
    pub speed: f64,
    #[serde(default)]
    pub range: f64,
    pub bindings: Vec<Binding>,
}

fn hash(seed: u32, index: i64) -> f64 {
    let mut x = (index as u32).wrapping_add(seed.wrapping_mul(0x9e3779b9));
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    (x ^ (x >> 16)) as f64 / u32::MAX as f64
}
fn keys(k: &[[f64; 2]], max: f64, (a, b): (f64, f64)) -> bool {
    (2..=128).contains(&k.len())
        && k.windows(2).all(|w| w[0][0] < w[1][0])
        && k.iter()
            .all(|[x, y]| (0.0..=max).contains(x) && (a..=b).contains(y))
}
impl Modulator {
    fn raw(&self, t: f64) -> f64 {
        let a = self.attack as f64;
        let h = a + self.hold as f64;
        let phase = t / self.period + self.phase;
        let i = libm::floor(phase);
        let f = phase - i;
        match self.shape.as_str() {
            "curve" => param::sample(&self.curve, t),
            "envelope" => {
                if t < 0. {
                    0.
                } else if t < a {
                    t / a
                } else if t <= h {
                    1.
                } else {
                    (1. - (t - h) / self.release.max(1) as f64).max(0.)
                }
            }
            "sine" => 0.5 - 0.5 * libm::cos(std::f64::consts::TAU * f),
            "triangle" => 1. - (2. * f - 1.).abs(),
            "pulse" => {
                if f < 0.5 {
                    1.
                } else {
                    0.
                }
            }
            "saw" => f,
            "noise" => {
                let v = hash(self.seed, i as i64);
                v + (hash(self.seed, i as i64 + 1) - v) * f * f * (3. - 2. * f)
            }
            _ => 0.,
        }
    }
    /// Sample without state so that scrubbing, exporting and seeking agree.
    pub fn sample(&self, tick: u32, hit: u32, position: Vec3, delay: i32) -> f64 {
        let mut t = match self.clock.as_str() {
            "local" => tick as f64 - hit as f64,
            "trigger" => hit as f64,
            _ => tick as f64,
        } - self.delay as f64
            - delay as f64;
        let p = sub(position, self.origin);
        if self.speed > 0.
            && let Some(axis) = unit(self.direction)
        {
            t -= dot(p, axis).max(0.) / self.speed;
        }
        let span = self.smooth.min(32);
        let mut x = (0..=span).map(|k| self.raw(t - k as f64)).sum::<f64>() / (span + 1) as f64;
        if self.invert {
            x = 1. - x
        }
        let attenuation = if self.range > 0. {
            (1. - length(p) / self.range).max(0.)
        } else {
            1.
        };
        ((x * self.gain + self.bias).clamp(0., 1.)) * attenuation
    }
    pub fn value(&self, b: &Binding, tick: u32, hit: u32, pos: Vec3) -> f64 {
        param::sample(
            &b.curve,
            self.sample(
                tick,
                hit,
                b.position
                    .unwrap_or_else(|| b.placement.as_ref().map_or(pos, |p| p.at(tick).point(pos))),
                b.delay,
            ),
        )
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            valid_id(&self.id)
                && self.label.chars().count() <= 128
                && CLOCKS.iter().any(|x| x.0 == self.clock)
                && SHAPES.iter().any(|x| x.0 == self.shape),
            "调制轨名称、时钟或波形无效"
        );
        ensure!(
            (self.curve.is_empty() && self.shape != "curve") || keys(&self.curve, 72000., (0., 1.)),
            "调制关键帧需按时间严格递增，强度为 0 到 1"
        );
        ensure!(
            (1.0..=72000.).contains(&self.period)
                && self.phase.abs() <= 1024.
                && self.smooth <= 32
                && self.attack <= 72000
                && self.hold <= 72000
                && self.release <= 72000
                && self.delay.unsigned_abs() <= 72000
                && (0.0..=8.).contains(&self.gain)
                && self.bias.abs() <= 8.,
            "波形参数越界"
        );
        ensure!(
            valid_vec(self.origin)
                && valid_vec(self.direction)
                && (0.0..=30000000.).contains(&self.range)
                && (self.speed == 0.
                    || ((1e-6..=30000000.).contains(&self.speed)
                        && unit(self.direction).is_some())),
            "传播方向、速度或半径无效"
        );
        ensure!(
            (1..=32).contains(&self.bindings.len()),
            "每轨需要 1 到 32 个绑定"
        );
        for b in &self.bindings {
            ensure!(
                CHANNELS.iter().any(|x| x.0 == b.channel)
                    && keys(&b.curve, 1., bounds(&b.channel))
                    && b.delay.unsigned_abs() <= 72000,
                "调制通道或映射曲线无效"
            );
            ensure!(
                b.position.is_none_or(valid_vec)
                    && b.pivot.is_none_or(valid_vec)
                    && [&b.ride, &b.clip, &b.layer].into_iter().flatten().count() == 1
                    && b.key
                        .as_ref()
                        .is_none_or(|k| !k.is_empty() && k.len() <= 128),
                "绑定须指定唯一目标且采样点有效"
            );
            if b.ride.is_some() {
                ensure!(
                    self.clock == "global"
                        && displacement(&b.channel)
                        && b.key.is_none()
                        && b.pivot.is_none(),
                    "轨迹仅可由作品时钟驱动位移，以避免触发反馈"
                );
            }
        }
        Ok(())
    }
}

pub(super) fn check(
    mods: &[Modulator],
    tracks: &[Track],
    rules: &[Response],
    layers: &[Emitter],
    clips: &[clip::Clip],
    n: u32,
) -> Result<()> {
    ensure!(mods.len() <= 32, "共享参数轨道超过 32 条");
    let mut ids = HashSet::new();
    let mut cost = 0u64;
    for m in mods {
        m.validate()?;
        ensure!(ids.insert(&m.id), "重复的调制轨 {}", m.id);
        for b in &m.bindings {
            cost += n as u64 * (1 + m.smooth as u64);
            if let Some(id) = &b.ride {
                ensure!(tracks.iter().any(|r| r.id == *id), "找不到调制轨迹 {id}");
            }
            if let Some(id) = &b.clip {
                ensure!(
                    clips.iter().any(|r| r.id == *id) && b.pivot.is_none(),
                    "片段不存在或指定了额外的中心 {id}"
                );
            }
            if let Some(id) = &b.layer {
                ensure!(layers.iter().any(|r| r.id == *id), "找不到调制图层 {id}");
                let repeat = rules.iter().any(|r| r.target == *id && r.repeat.is_some());
                ensure!(
                    if repeat {
                        b.pivot.is_none()
                    } else {
                        b.key.is_none()
                    },
                    "事件层使用触点作中心，普通层不能指定触点"
                );
            }
        }
    }
    ensure!(
        cost <= 4_000_000,
        "调制采样超过四百万次，请缩短作品或减小平滑窗口"
    );
    Ok(())
}

pub(super) type Links<'a> = Vec<(&'a Modulator, &'a Binding)>;
pub(super) fn links<'a>(
    mods: &'a [Modulator],
    layer: Option<&str>,
    clip: Option<&str>,
    ride: Option<&str>,
) -> Links<'a> {
    let mut out = vec![];
    for m in mods.iter().filter(|m| m.enabled) {
        for b in &m.bindings {
            if layer.is_some() && b.layer.as_deref() == layer
                || clip.is_some() && b.clip.as_deref() == clip
                || ride.is_some() && b.ride.as_deref() == ride
            {
                out.push((m, b))
            }
        }
    }
    out
}
#[derive(Clone, Copy)]
pub(in crate::effect) struct Frame {
    pub offset: Vec3,
    pub width: f64,
    pub height: f64,
    pub turn: f64,
    color: Vec3,
    grain: f64,
    pivot: Vec3,
}
impl Frame {
    pub(super) fn at(links: &Links<'_>, tick: u32, hit: u32, pos: Vec3, key: Option<&str>) -> Self {
        Self::timed(links, tick, hit, pos, key, None)
    }
    fn timed(
        links: &Links<'_>,
        tick: u32,
        hit: u32,
        pos: Vec3,
        key: Option<&str>,
        local: Option<(u32, u32)>,
    ) -> Self {
        let mut f = Self {
            offset: [0.; 3],
            width: 1.,
            height: 1.,
            turn: 0.,
            color: [1.; 3],
            grain: 1.,
            pivot: [0.; 3],
        };
        for &(m, b) in links {
            if b.key.is_some() && b.key.as_deref() != key {
                continue;
            }
            let v = if let Some((t, local_hit)) = local
                && m.clock == "local"
            {
                m.value(b, t, local_hit, pos)
            } else {
                m.value(b, tick, hit, pos)
            };
            if let Some(p) = b.pivot {
                f.pivot = p;
            }
            match b.channel.as_str() {
                "x" => f.offset[0] += v,
                "y" => f.offset[1] += v,
                "z" => f.offset[2] += v,
                "scale" => {
                    f.width *= v;
                    f.height *= v
                }
                "width" => f.width *= v,
                "height" => f.height *= v,
                "turn" => f.turn += v,
                "light" => f.color = mul(f.color, v),
                "red" => f.color[0] *= v,
                "green" => f.color[1] *= v,
                "blue" => f.color[2] *= v,
                "grain" => f.grain *= v,
                _ => unreachable!(),
            }
        }
        f.width = f.width.clamp(0.001, 64.);
        f.height = f.height.clamp(0.001, 64.);
        f
    }
    pub(in crate::effect) fn point(self, p: Vec3) -> Vec3 {
        if self.width == 1. && self.height == 1. && self.turn == 0. {
            return add(p, self.offset);
        }
        let q = self.vector(sub(p, self.pivot));
        add(add(q, self.pivot), self.offset)
    }
    pub(in crate::effect) fn vector(self, [x, y, z]: Vec3) -> Vec3 {
        LayerMap::rotation([0., self.turn, 0.]).vector([
            x * self.width,
            y * self.height,
            z * self.width,
        ])
    }
    pub(in crate::effect) fn paint(self, mut d: ParticleIR) -> ParticleIR {
        if d.kind.tint() {
            d.color = std::array::from_fn(|k| (d.color[k] * self.color[k]).clamp(0., 1.));
        }
        if d.kind.dust() {
            d.scale = (d.scale * self.grain).clamp(0.01, 4.)
        }
        d
    }
}
impl Plan {
    pub(in crate::effect) fn ordinary(&self, layers: &mut [super::super::EmitterIR], n: u32) {
        if self.modulators.is_empty() {
            return;
        }
        for e in layers.iter_mut().filter(|e| e.instances.is_none()) {
            let l = links(&self.modulators, Some(&e.id), None, None);
            if l.is_empty() {
                continue;
            }
            let contact = self
                .cues
                .iter()
                .find(|c| c.target == e.id && c.active)
                .and_then(|c| c.contact);
            let start = contact.map_or_else(|| e.schedule.ticks().next().unwrap_or(0), |h| h.tick);
            let pos = contact.map_or([0.; 3], |h| h.position);
            let local_start = start;
            let start = e
                .clock
                .as_ref()
                .and_then(|clock| (0..n).find(|&t| clock.at(t).is_some()))
                .unwrap_or(start);
            e.modulation = (0..n)
                .map(|t| {
                    Frame::timed(
                        &l,
                        t,
                        start,
                        pos,
                        None,
                        e.clock.as_ref().map(|c| {
                            (c.at(t).unwrap_or_else(|| c.timing.local(t, n)), local_start)
                        }),
                    )
                })
                .collect()
        }
    }
}
