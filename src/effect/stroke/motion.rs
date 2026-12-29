//! A shared gesture has a local clock. A zone additionally samples its vector in
//! world space. Both act on the same pre-cadence rest-arc grid as local flex.
use super::*;
use crate::effect::{EmitterIR, LayerMap, Parents, kinematics, valid_id};
use anyhow::Context;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindKind {
    #[default]
    Directional,
    Front,
    Radial,
    Vortex,
    Turbulence,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct WindZone {
    pub kind: WindKind,
    pub center: Vec3,
    pub axis: Vec3,
    pub radius: f64,
    pub falloff: f64,
    pub speed: f64,
    pub seed: u32,
    /// Offsets from the center on the effect clock, before retiming instances.
    pub path: Vec<Bend>,
}
impl Default for WindZone {
    fn default() -> Self {
        Self {
            kind: WindKind::Directional,
            center: [0., 3., 0.],
            axis: [1., 0., 0.],
            radius: 6.,
            falloff: 0.4,
            speed: 0.16,
            seed: 0,
            path: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct StrokeMotion {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub solo: bool,
    pub keys: Vec<Bend>,
    pub markers: BTreeMap<String, u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<WindZone>,
}
impl Default for StrokeMotion {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            enabled: true,
            solo: false,
            keys: vec![],
            markers: BTreeMap::new(),
            field: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Drive {
    pub motion: String,
    pub enabled: bool,
    pub gain: f64,
    pub rate: f64,
    pub reverse: bool,
    pub repeat: bool,
    pub delay: i32,
    pub fade_in: u32,
    pub fade_out: u32,
    /// Piecewise linear mask on the entire rest arc (including the pinned part).
    pub mask: Vec<(f64, f64)>,
}
impl Default for Drive {
    fn default() -> Self {
        Self {
            motion: String::new(),
            enabled: true,
            gain: 1.,
            rate: 1.,
            delay: 0,
            reverse: false,
            repeat: false,
            fade_in: 0,
            fade_out: 0,
            mask: vec![],
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ReleaseCue {
    pub motion: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
    pub offset: i32,
    /// Convert world-space wind displacement to acceleration while detached.
    pub drift: f64,
}

fn valid_keys(keys: &[Bend], bound: f64) -> bool {
    keys.len() <= 512
        && keys.windows(2).all(|w| w[0].tick < w[1].tick)
        && keys
            .iter()
            .all(|k| k.tick < 72000 && k.delta.iter().all(|v| v.abs() <= bound))
}
fn smooth(u: f64) -> f64 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn norm(v: Vec3) -> f64 {
    libm::sqrt(dot(v, v))
}

impl StrokeMotion {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            valid_id(&self.id)
                && self.label.chars().count() <= 80
                && !self.label.chars().any(char::is_control),
            "共享动作 ID 或名称无效"
        );
        ensure!(
            !self.keys.is_empty() && valid_keys(&self.keys, 128.),
            "共享动作需要 1 至 512 个有序关键帧，位移不超过 128 格"
        );
        ensure!(
            self.markers.len() <= 64
                && self
                    .markers
                    .iter()
                    .all(|(id, t)| valid_id(id)
                        && self.keys.binary_search_by_key(t, |k| k.tick).is_ok()),
            "事件标记需要唯一的有效 ID 且必须吸附到动作关键帧"
        );
        if let Some(z) = &self.field {
            ensure!(
                (0.01..=2048.).contains(&z.radius)
                    && (0.0..=1.).contains(&z.falloff)
                    && (0.001..=128.).contains(&z.speed)
                    && norm(z.axis) > 1e-6
                    && z.axis.iter().chain(&z.center).all(|v| v.abs() <= 4096.)
                    && valid_keys(&z.path, 4096.),
                "请检查风场范围、非零方向、传播速度与移动路径"
            );
        }
        Ok(())
    }

    /// Retiming a key moves its named release events as one edit.
    pub fn key(&mut self, from: Option<u32>, tick: u32, delta: Vec3) -> Result<()> {
        let mut edited = self.clone();
        if let Some(old) = from {
            let at = edited
                .keys
                .iter()
                .position(|k| k.tick == old)
                .context("动作原关键帧不存在")?;
            ensure!(
                old == tick || !edited.keys.iter().any(|k| k.tick == tick),
                "目标刻已有动作关键帧"
            );
            edited.keys.remove(at);
            for t in edited.markers.values_mut().filter(|t| **t == old) {
                *t = tick;
            }
        }
        set_key(&mut edited.keys, tick, delta);
        edited.validate()?;
        *self = edited;
        Ok(())
    }
    pub fn delete_key(&mut self, tick: u32) -> Result<()> {
        ensure!(self.keys.len() > 1, "至少保留一个动作关键帧");
        ensure!(
            !self.markers.values().any(|&t| t == tick),
            "请先移走这帧上的事件标记"
        );
        let i = self
            .keys
            .iter()
            .position(|k| k.tick == tick)
            .context("动作关键帧不存在")?;
        self.keys.remove(i);
        Ok(())
    }
    pub fn locked(&self, any_solo: bool) -> bool {
        !self.enabled || (any_solo && !self.solo)
    }
    pub fn value(&self, t: f64) -> Vec3 {
        flex::curve(&self.keys, t, 0., 1.)
    }
    pub fn end(&self) -> u32 {
        self.keys.last().map_or(0, |k| k.tick)
    }
}

pub(super) fn set_key(keys: &mut Vec<Bend>, tick: u32, delta: Vec3) {
    let i = keys.partition_point(|k| k.tick < tick);
    if keys.get(i).is_some_and(|k| k.tick == tick) {
        keys[i].delta = delta;
    } else {
        keys.insert(i, Bend { tick, delta })
    }
}

impl WindZone {
    pub fn origin(&self, t: f64) -> Vec3 {
        add(self.center, flex::curve(&self.path, t, 0., 1.))
    }
    pub fn move_origin(&mut self, tick: u32, point: Vec3) {
        set_key(&mut self.path, tick, sub(point, self.center));
    }
    pub fn coverage(&self, t: f64, world: Vec3) -> f64 {
        let r = distance(self.origin(t), world) / self.radius;
        if r >= 1. {
            0.
        } else if self.falloff == 0. {
            1.
        } else {
            smooth((1. - r) / self.falloff)
        }
    }
    pub fn lag(&self, t: f64, world: Vec3) -> f64 {
        if self.kind == WindKind::Front {
            dot(sub(world, self.origin(t)), unit(self.axis)) / self.speed
        } else {
            0.
        }
    }
    fn vector(&self, t: f64, world: Vec3, v: Vec3) -> Vec3 {
        let q = sub(world, self.origin(t));
        let result = match self.kind {
            WindKind::Directional | WindKind::Front => v,
            WindKind::Radial => mul(unit(q), v[0]),
            WindKind::Vortex => mul(unit(cross(unit(self.axis), q)), v[0]),
            WindKind::Turbulence => {
                // A continuous deterministic vector field. Adjacent points move
                // together even if their particle identities or sampling change.
                let phase = t * self.speed + (self.seed % 65521) as f64 * 0.137;
                let noise = std::array::from_fn(|i| {
                    let j = (i + 1) % 3;
                    libm::sin(phase * (0.64 + i as f64 * 0.13) + q[j] * 1.29)
                        * libm::cos(phase * 0.38 + q[(i + 2) % 3] * 0.94)
                });
                add(mul(v, 0.6), mul(noise, 0.48 * norm(v)))
            }
        };
        mul(result, self.coverage(t, world))
    }
}

/// Values at the resting tip. The vector is one contribution before local
/// correction, flex weighting and the optional length constraint.
#[derive(Debug, Clone, Serialize)]
pub struct TipSample {
    pub motion: String,
    pub muted: bool,
    pub source_tick: Option<f64>,
    pub envelope: f64,
    pub lag_ticks: f64,
    pub coverage: f64,
    pub tip_mask: f64,
    pub space: &'static str,
    pub displacement: Vec3,
}
impl Drive {
    pub fn probe(
        &self,
        m: &StrokeMotion,
        t: u32,
        rest: Vec3,
        solo: bool,
        rebound: f64,
    ) -> TipSample {
        let t = f64::from(t);
        let muted = !self.enabled || m.locked(solo);
        let clock = if muted { None } else { self.clock(m, t, rest) };
        TipSample {
            motion: m.id.clone(),
            muted,
            source_tick: clock.map(|(key, _)| key),
            envelope: clock.map_or(0., |(_, weight)| weight),
            lag_ticks: m.field.as_ref().map_or(0., |z| z.lag(t, rest)),
            coverage: m.field.as_ref().map_or(1., |z| z.coverage(t, rest)),
            tip_mask: self.weight(1.),
            space: if m.field.is_some() { "world" } else { "local" },
            displacement: if muted {
                [0.; 3]
            } else {
                self.sample(m, t, rest, 1., rebound)
            },
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            valid_id(&self.motion)
                && self.gain.abs() <= 8.
                && (0.05..=16.).contains(&self.rate)
                && self.delay.unsigned_abs() <= 72000
                && self.fade_in <= 72000
                && self.fade_out <= 72000,
            "动作增益、延迟、速率或淡入淡出时间无效"
        );
        ensure!(
            self.mask.len() <= 64
                && self.mask.windows(2).all(|w| w[0].0 < w[1].0)
                && self
                    .mask
                    .iter()
                    .all(|(s, w)| (0.0..=1.).contains(s) && (0.0..=1.).contains(w)),
            "动作遮罩需要沿笔触递增，位置和权重范围均为 0 到 1"
        );
        Ok(())
    }
    pub fn weight(&self, arc: f64) -> f64 {
        scalar(&self.mask, arc, 1.)
    }
    pub fn paint(&mut self, arc: f64, radius: f64, target: f64) {
        let radius = radius.clamp(0.02, 1.);
        self.mask = (0..=32)
            .map(|i| {
                let s = i as f64 / 32.;
                let u = smooth(1. - (s - arc).abs() / radius);
                (s, self.weight(s) * (1. - u) + u * target.clamp(0., 1.))
            })
            .collect();
    }
    fn elapsed(&self, m: &StrokeMotion, t: f64, p: Vec3) -> f64 {
        let lag = m.field.as_ref().map_or(0., |z| z.lag(t, p));
        (t - f64::from(self.delay) - lag) * self.rate
    }
    pub fn clock(&self, m: &StrokeMotion, t: f64, p: Vec3) -> Option<(f64, f64)> {
        self.phase(m, self.elapsed(m, t, p))
    }
    fn phase(&self, m: &StrokeMotion, mut age: f64) -> Option<(f64, f64)> {
        if age < 0. || !self.enabled || !m.enabled {
            return None;
        }
        let end = f64::from(m.end());
        if self.repeat {
            age = age.rem_euclid(end + 1.);
        }
        let mut weight = 1.;
        if self.fade_in > 0 {
            weight *= smooth(age / f64::from(self.fade_in));
        }
        if self.fade_out > 0 {
            weight *= smooth((end - age) / f64::from(self.fade_out));
        }
        let local = if self.reverse {
            end - age.min(end)
        } else {
            age.min(end)
        };
        Some((local, weight))
    }
    /// Local vector without a field, world vector with one. Prescale keys so a
    /// linked factorization of a 0.77 curve is bit-stable before interpolation.
    pub fn sample(&self, m: &StrokeMotion, t: f64, p: Vec3, arc: f64, rebound: f64) -> Vec3 {
        self.at(m, t, p, arc, rebound, 0.)
    }
    fn at(&self, m: &StrokeMotion, t: f64, p: Vec3, arc: f64, rebound: f64, lead: f64) -> Vec3 {
        // Local bend delay offsets the action, never the moving wind volume.
        let age = self.elapsed(m, t, p) + lead * self.rate;
        let Some((local, opacity)) = self.phase(m, age) else {
            return [0.; 3];
        };
        let v = flex::curve(&m.keys, local, rebound, self.gain);
        let v = m.field.as_ref().map_or(v, |z| z.vector(t, p, v));
        mul(v, opacity * self.weight(arc))
    }
}

struct Stack<'a> {
    flex: Flex,
    drives: Vec<(Drive, &'a StrokeMotion)>,
}
pub(in crate::effect) struct Bank<'a> {
    assets: BTreeMap<&'a str, &'a StrokeMotion>,
    solo: bool,
    stacks: BTreeMap<String, Stack<'a>>,
    work: usize,
}

impl<'a> Bank<'a> {
    pub(in crate::effect) fn new(motions: &'a [StrokeMotion]) -> Result<Self> {
        ensure!(motions.len() <= 64, "共享动作最多 64 条");
        let mut assets = BTreeMap::new();
        for m in motions {
            m.validate()?;
            ensure!(
                assets.insert(m.id.as_str(), m).is_none(),
                "共享动作 ID 重复 {}",
                m.id
            );
        }
        Ok(Self {
            assets,
            solo: motions.iter().any(|m| m.enabled && m.solo),
            stacks: BTreeMap::new(),
            work: 0,
        })
    }
    pub(super) fn register(&mut self, id: &str, pen: &Stroke, d: u32) -> Result<()> {
        let cue = pen.bind.as_ref().and_then(|b| b.cue.as_ref());
        ensure!(pen.drives.len() <= 8, "{id} 最多叠加 8 条共享动作");
        if pen.drives.is_empty() {
            ensure!(cue.is_none(), "{id} 的事件没有关联动作");
            return Ok(());
        }
        ensure!(
            !pen.closed && pen.rig.is_none(),
            "{id} 共享动作需要开放的非骨架笔触"
        );
        self.work += pen.drives.len() * d as usize * 32;
        ensure!(
            self.work <= 16_000_000,
            "共享动作计算量过大，请减少时长或动作层数"
        );
        let mut names = BTreeSet::new();
        let mut stack = Stack {
            flex: pen.flex.clone().unwrap_or_default(),
            drives: vec![],
        };
        for drive in &pen.drives {
            drive.validate()?;
            ensure!(names.insert(&drive.motion), "{id} 重复绑定同一动作");
            let &m = self
                .assets
                .get(drive.motion.as_str())
                .with_context(|| format!("{id} 引用了不存在的共享动作 {}", drive.motion))?;
            if drive.enabled && !m.locked(self.solo) {
                stack.drives.push((drive.clone(), m));
            }
        }
        if let Some(c) = cue {
            ensure!(
                names.contains(&c.motion)
                    && c.offset.unsigned_abs() <= 72000
                    && (0.0..=0.05).contains(&c.drift),
                "{id} 事件请关联本笔触的动作，检查偏移和脱离后的受风强度"
            );
            let m = self.assets[c.motion.as_str()];
            ensure!(
                c.drift == 0. || m.field.is_some(),
                "{id} 离枝后继续受风需要空间风场"
            );
            ensure!(
                match (&c.marker, c.threshold) {
                    (Some(key), None) => m.markers.contains_key(key),
                    (None, Some(v)) => v > 0. && v <= 1024.,
                    _ => false,
                },
                "{id} 请选择一个动作标记或有效的风力阈值"
            );
        }
        self.stacks.insert(id.to_owned(), stack);
        Ok(())
    }
    pub(super) fn bake(
        &self,
        e: &mut EmitterIR,
        parents: &Parents,
        offsets: &[Vec3],
        duration: u32,
    ) -> Result<()> {
        let Some(stack) = self.stacks.get(&e.id) else {
            return Ok(());
        };
        if stack.drives.is_empty() {
            return Ok(());
        }
        let field = stack.solve(e, parents, offsets, 0..duration)?;
        e.geometry.stroke.as_mut().unwrap().flex = Some(field);
        Ok(())
    }
    fn channel(&self, id: &str, c: &ReleaseCue) -> Option<&(Drive, &'a StrokeMotion)> {
        self.stacks
            .get(id)?
            .drives
            .iter()
            .find(|(d, _)| d.motion == c.motion)
    }
    pub(super) fn release(
        &self,
        id: &str,
        c: &ReleaseCue,
        frames: &[(LayerMap, LayerMap)],
        offsets: &[Vec3],
    ) -> Option<u32> {
        let (drive, m) = self.channel(id, c)?;
        let mut previous = f64::NEG_INFINITY;
        let at = frames.iter().enumerate().position(|(i, (frame, _))| {
            let p = add(
                frame.point([0.; 3]),
                offsets.get(i).copied().unwrap_or_default(),
            );
            let t = i as f64;
            if let Some(key) = &c.marker {
                let tick = m.markers[key];
                let target = if drive.reverse { m.end() - tick } else { tick };
                let age = drive.elapsed(m, t, p);
                let since = age - f64::from(target);
                // Fire once at a crossing. A marker missed outside the field
                // must not fire retroactively when the volume catches up.
                let latest = if drive.repeat {
                    let period = f64::from(m.end()) + 1.;
                    f64::from(target) + (since / period).floor() * period
                } else {
                    f64::from(target)
                };
                let crossed = since >= 0. && previous < latest;
                previous = age;
                crossed && m.field.as_ref().is_none_or(|z| z.coverage(t, p) > 0.)
            } else {
                norm(drive.sample(m, t, p, 1., self.stacks[id].flex.rebound))
                    >= c.threshold.unwrap()
            }
        })?;
        let tick = (at as u32).saturating_add_signed(c.offset);
        (tick < frames.len() as u32).then_some(tick)
    }
    pub(super) fn acceleration(&self, id: &str, c: &ReleaseCue, t: u32, p: Vec3) -> Vec3 {
        if c.drift == 0. {
            return [0.; 3];
        }
        self.channel(id, c).map_or([0.; 3], |(drive, m)| {
            mul(
                drive.sample(m, f64::from(t), p, 1., self.stacks[id].flex.rebound),
                c.drift,
            )
        })
    }
}

impl Stack<'_> {
    fn solve(
        &self,
        e: &EmitterIR,
        parents: &Parents,
        offsets: &[Vec3],
        range: std::ops::Range<u32>,
    ) -> Result<flex::Field> {
        let spatial = self.drives.iter().any(|(_, m)| m.field.is_some());
        ensure!(
            !spatial || e.placement.copies() == 1,
            "空间风场需要独立笔触，请先展开环形阵列"
        );
        let pen = e.geometry.stroke.as_ref().context("共享动作需要笔触图层")?;
        let mut cached = None;
        flex::Field::solve(&self.flex, &pen.path, range, |tick, arc, t, p| {
            if spatial && !matches!(cached,Some((i,_)) if i==tick) {
                cached = Some((tick, kinematics::world(e, parents, offsets, 0, tick).0));
            }
            let mut v = [0.; 3];
            for (drive, motion) in &self.drives {
                let local = if motion.field.is_some() {
                    let world = cached.unwrap().1;
                    let now = f64::from(tick);
                    let delta =
                        drive.at(motion, now, world.point(p), arc, self.flex.rebound, t - now);
                    world
                        .local_vector(delta)
                        .context("空间风场不能作用于零缩放笔触")?
                } else {
                    drive.sample(motion, t, p, arc, self.flex.rebound)
                };
                v = add(v, local);
            }
            Ok(v)
        })
    }
}

impl crate::effect::Effect {
    /// Evaluate one draft bend on the committed geometry and attachment map.
    /// The caller can preview changes to shared keys, masks and local flex
    /// without rescheduling emissions or replaying a detached particle.
    pub fn preview_stroke_motion(
        &self,
        id: &str,
        tick: u32,
        pen: &Stroke,
        motions: &[StrokeMotion],
    ) -> Result<Vec<Vec3>> {
        ensure!(tick < self.duration, "预览时刻超出作品");
        let e = self
            .emitters
            .iter()
            .find(|e| e.id == id)
            .context("预览笔触不存在")?;
        let baked = e.geometry.stroke.as_ref().context("需要笔触图层")?;
        ensure!(
            baked.frames.is_empty() && !baked.closed,
            "请选择开放的非骨架笔触"
        );
        pen.validate_flex(self.duration)?;
        let mut bank = Bank::new(motions)?;
        bank.register(id, pen, 1)?;
        let stack = bank.stacks.get(id).context("尚未绑定动作")?;
        let world = kinematics::world(e, &self.parents, &self.offsets, 0, tick).0;
        let field = stack.solve(e, &self.parents, &self.offsets, tick..tick + 1)?;
        Ok((0..=64)
            .map(|i| {
                let u = f64::from(i) / 64.;
                let p = baked.wind.apply(baked.path.at(u), u, tick, false);
                world.point(add(p, field.at(0, u)))
            })
            .collect())
    }
}
