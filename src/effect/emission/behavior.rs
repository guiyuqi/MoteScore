//! Ordered per-particle operations. Age zero is detachment, never the effect clock.
use super::*;
use crate::effect::geometry::lerp;

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Op {
    Glide,
    Accelerate,
    Drag,
    Gravity,
    Spin,
    Spiral,
    Float,
    Attract,
    Orbit,
    Guide,
    Wait,
    Color,
    Size,
    Fade,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Behavior {
    kind: Op,
    uid: Option<String>,
    pub(super) tempo: Option<tempo::Tempo>,
    pub(super) formation: Option<formation::Formation>,
    #[serde(default = "on")]
    pub(super) enabled: bool,
    start: u32,
    end: u32,
    #[serde(default)]
    strength: f64,
    #[serde(default)]
    target: Vec3,
    #[serde(default)]
    control: Vec3,
    #[serde(default)]
    color: Vec3,
    #[serde(default)]
    pub(super) percent: bool,
    #[serde(default)]
    shared: bool,
    #[serde(default)]
    width: f64,
    #[serde(default)]
    variation: f64,
    #[serde(default)]
    pub(super) via: Vec<Vec3>,
    curve: Option<Curve>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Link {
    pub(super) id: String,
    pub(super) base: Vec<Behavior>,
}
pub(super) fn check_asset(items: &serde_json::Value) -> Result<()> {
    let ops: Vec<Behavior> = serde_json::from_value(items.clone())?;
    ensure!(!ops.is_empty(), "行为资产不能为空");
    validate(&ops)
}
fn on() -> bool {
    true
}
impl Behavior {
    pub(super) fn is_guide(&self) -> bool {
        self.kind == Op::Guide
    }
    pub(super) fn window_at(&self, life: u32, released: u32) -> (u32, u32) {
        let (start, end) = self.window(life);
        (
            self.tempo
                .as_ref()
                .map_or(start, |c| c.start(released, start)),
            end,
        )
    }
    fn window(&self, life: u32) -> (u32, u32) {
        if !self.percent {
            return (self.start, self.end);
        }
        let last = life.saturating_sub(1);
        let tick = |v| (v * last + 50) / 100;
        (tick(self.start), tick(self.end))
    }
    fn weight(&self, x: f64, traits: dynamics::Traits, i: usize) -> f64 {
        let v = self.curve.as_ref().map_or(1., |c| c.sample(x * 100.));
        if self.variation == 0. {
            return v;
        }
        v * (1. - self.variation * pattern::random(traits.seed ^ ((i as u64 + 1) << 32))())
    }
    fn appearance(&self, age: u32, traits: dynamics::Traits, i: usize) -> Option<f64> {
        let (a, b) = self.window(traits.ticks);
        if age < a || !self.enabled {
            return None;
        }
        let x = if b == a {
            1.
        } else {
            ((age - a) as f64 / (b - a) as f64).min(1.)
        };
        Some(if self.curve.is_some() {
            self.weight(x, traits, i)
        } else {
            x * self.weight(x, traits, i)
        })
    }
    pub(super) fn guide(&self, anchor: Vec3, u: f64) -> Vec3 {
        let origin = if self.shared { [0.; 3] } else { anchor };
        if self.via.is_empty() && !self.shared {
            return plus(
                anchor,
                plus(
                    scale(self.control, 2. * u * (1. - u)),
                    scale(self.target, u * u),
                ),
            );
        }
        // Adjacent quadratic segments share the midpoint and tangent of each
        // control edge. After the first joint a shared path is independent of origin.
        let n = self.via.len();
        let point = |i: usize| {
            plus(
                origin,
                if i == 0 {
                    self.control
                } else {
                    self.via[i - 1]
                },
            )
        };
        let s = u * (n + 1) as f64;
        let j = (s as usize).min(n);
        let c = point(j);
        let a = if j == 0 {
            anchor
        } else {
            lerp(point(j - 1), c, 0.5)
        };
        let b = if j == n {
            plus(origin, self.target)
        } else {
            lerp(c, point(j + 1), 0.5)
        };
        let f = s - j as f64;
        lerp(lerp(a, c, f), lerp(c, b, f), f)
    }
}
pub(super) fn validate(ops: &[Behavior]) -> Result<()> {
    ensure!(ops.len() <= 32, "每组发射最多 32 个行为");
    let mut ids = std::collections::HashSet::new();
    ensure!(
        ops.iter()
            .filter(|b| b.enabled && b.formation.is_some())
            .count()
            <= 1,
        "每个发射器只能有一条启用编队的引导"
    );
    for b in ops {
        if let Some(f) = &b.formation {
            ensure!(b.is_guide(), "编队需要跟随路径");
            f.validate()?;
        }
        if let Some(id) = &b.uid {
            ensure!(
                crate::effect::valid_id(id) && ids.insert(id),
                "行为标识无效或重复"
            );
        }
        if let Some(c) = &b.tempo {
            ensure!(b.is_guide(), "只有路径引导可使用运动节奏");
            c.validate()?;
        }
        let domain = match b.kind {
            Op::Drag | Op::Guide | Op::Fade => 0.0..=1.,
            Op::Size => 0.01..=4.,
            Op::Spin | Op::Spiral | Op::Orbit => -360.0..=360.,
            _ => -10.0..=10.,
        };
        if let Some(c) = &b.curve {
            c.validate(101, "行为曲线", |x| (0.0..=1.).contains(&x))?;
        }
        ensure!(
            b.via.len() <= 16
                && b.via.iter().flatten().all(|x| x.abs() <= 1e6)
                && (0.0..=1.).contains(&b.variation)
                && (0.0..=1000.).contains(&b.width),
            "路径控制点、宽度或随机量越界"
        );
        ensure!(
            b.start <= b.end
                && b.end <= if b.percent { 100 } else { 79 }
                && domain.contains(&b.strength)
                && b.control
                    .into_iter()
                    .chain(b.target)
                    .all(|x| x.abs() <= 1e6)
                && b.color.iter().all(|x| (0.0..=1.).contains(x)),
            "粒子行为年龄或参数无效"
        );
    }
    Ok(())
}
pub(super) fn size(ops: &[Behavior], age: u32, traits: dynamics::Traits, mut size: f64) -> f64 {
    for (i, b) in ops.iter().enumerate() {
        if !matches!(b.kind, Op::Size | Op::Fade) {
            continue;
        }
        let Some(x) = b.appearance(age, traits, i) else {
            continue;
        };
        match b.kind {
            Op::Size => size += (b.strength - size) * x,
            Op::Fade => size *= 1. - x * b.strength,
            _ => (),
        }
    }
    size.clamp(0.01, 4.)
}
pub(super) fn color(ops: &[Behavior], age: u32, traits: dynamics::Traits, mut value: Vec3) -> Vec3 {
    for (i, b) in ops.iter().enumerate() {
        if !matches!(b.kind, Op::Color | Op::Fade) {
            continue;
        }
        let Some(x) = b.appearance(age, traits, i) else {
            continue;
        };
        match b.kind {
            Op::Color => value = lerp(value, b.color, x),
            Op::Fade => value = scale(value, 1. - x * b.strength),
            _ => (),
        }
    }
    value
}
/// Carry only changes to velocity. The base displacement still comes from
/// the original analytic trajectory or the lifetime / force-field solver.
#[derive(Default)]
pub(super) struct Motion {
    correction: Vec3,
    anchor: Vec<Option<Vec3>>,
    clocks: Vec<Option<tempo::Clock>>,
    released: u32,
}
impl Motion {
    pub(super) fn new(released: u32) -> Self {
        Self {
            released,
            ..Default::default()
        }
    }
    pub(super) fn step(
        &mut self,
        ops: &[Behavior],
        shot: &Shot,
        age: u32,
        pos: Vec3,
        base: Vec3,
    ) -> Vec3 {
        let mut v = plus(base, self.correction);
        let mut orbit = [0.; 3];
        for (i, b) in ops.iter().enumerate() {
            let (start, end) = b.window_at(shot.traits.ticks, self.released);
            if !b.enabled || !(start..=end).contains(&age) {
                continue;
            }
            let end = if b.percent {
                end.min(shot.traits.ticks.saturating_sub(2))
            } else {
                end
            };
            let x = if end <= start {
                1.
            } else {
                (age - start) as f64 / (end - start) as f64
            };
            let weight = b.weight(x, shot.traits, i);
            let k = b.strength * weight;
            match b.kind {
                Op::Glide => {
                    v = if weight == 1. {
                        shot.velocity
                    } else {
                        lerp(v, shot.velocity, weight)
                    }
                }
                Op::Accelerate => v = plus(v, scale(unit(v, shot.axis), k)),
                Op::Drag => v = scale(v, 1. - k),
                Op::Gravity => v[1] -= k,
                Op::Spin => v = rotate(v, shot.axis, k.to_radians()),
                Op::Spiral => {
                    let r = minus(pos, shot.origin);
                    // Rotating the radius is a positional displacement, not
                    // extra momentum to be integrated again at the next step.
                    orbit = plus(orbit, minus(rotate(r, shot.axis, k.to_radians()), r));
                    v = rotate(v, shot.axis, k.to_radians());
                }
                Op::Float => {
                    let p = f64::from(age) * 0.49 + f64::from(shot.index % 997) * 1.81;
                    v = plus(
                        v,
                        scale([libm::cos(p), libm::sin(p * 0.7), libm::sin(p)], k),
                    );
                }
                Op::Orbit => {
                    let r = minus(pos, b.target);
                    orbit = plus(orbit, minus(rotate(r, shot.axis, k.to_radians()), r));
                    v = rotate(v, shot.axis, k.to_radians());
                }
                Op::Attract => v = plus(v, scale(unit(minus(b.target, pos), [0.; 3]), k)),
                Op::Guide => {
                    self.anchor.resize(ops.len(), None);
                    let a = *self.anchor[i].get_or_insert(pos);
                    let elapsed = age + 1 - start;
                    let (u, spread, k) = if b.tempo.is_some() {
                        self.clocks.resize_with(ops.len(), || None);
                        let c = self.clocks[i].get_or_insert_with(|| {
                            tempo::Clock::new(b, a, self.released, shot.traits.ticks)
                        });
                        // The assigned beat has passed. Never teleport or extend lifetime.
                        if c.steps == 0 {
                            continue;
                        }
                        let (u, spread) = c.sample(b, elapsed);
                        let x = if c.steps == 1 {
                            1.
                        } else {
                            ((elapsed - 1) as f64 / (c.steps - 1) as f64).min(1.)
                        };
                        (u, spread, b.strength * b.weight(x, shot.traits, i))
                    } else {
                        (elapsed as f64 / (end + 1 - start) as f64, 1., k)
                    };
                    let mut goal = b.guide(a, u);
                    if b.width > 0. && u < 1. {
                        let mut random = pattern::random(shot.traits.seed ^ 0x4933ea28);
                        let offset = azimuth(shot.axis, TAU * random());
                        goal = plus(
                            goal,
                            scale(
                                offset,
                                b.width * spread * libm::sqrt(random()) * libm::sin(u * TAU * 0.5),
                            ),
                        );
                    }
                    v = lerp(v, minus(goal, pos), k);
                }
                Op::Wait if weight == 1. => return pos,
                Op::Wait => {
                    v = scale(v, 1. - weight);
                    orbit = scale(orbit, 1. - weight);
                }
                Op::Color | Op::Size | Op::Fade => (),
            }
        }
        self.correction = minus(v, base);
        plus(plus(pos, v), orbit)
    }
}
