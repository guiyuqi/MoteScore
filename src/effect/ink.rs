//! Material-space paths. Compile brush coverage once on the reference net,
//! then evaluate just the animation and compositing when visiting a site.
use super::{
    Vec3,
    geometry::{distance, lerp},
    morph::{Easing, Net, patch},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::array::from_fn;

pub type Uv = [f64; 2];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Travel {
    #[default]
    Pass,
    Loop,
    Bounce,
}
impl Travel {
    fn pass(&self) -> bool {
        *self == Self::Pass
    }
}
const fn single() -> u32 {
    1
}
fn is_single(n: &u32) -> bool {
    *n == 1
}
fn no(v: &bool) -> bool {
    !*v
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub route: String,
    pub start: f64,
    pub end: f64,
    pub omit_end: bool,
}

pub const MAX_LAYERS: usize = 32;
pub const MAX_PATH: usize = 256;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Fill,
    Gradient,
    Brush,
    Line,
    Erase,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Sweep,
    Across,
    Along,
    Radial,
    Ripple,
    Breathe,
    Reveal,
    Fade,
    Spark,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    pub phase: f64,
    #[serde(default = "one")]
    pub strength: f64,
    #[serde(default)]
    pub easing: Easing,
}
const fn one() -> f64 {
    1.
}
impl Key {
    pub fn at(tick: u32, phase: f64) -> Self {
        Self {
            tick,
            phase,
            strength: 1.,
            easing: Easing::Linear,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Flow {
    #[serde(skip_serializing_if = "Travel::pass")]
    pub travel: Travel,
    #[serde(default = "single", skip_serializing_if = "is_single")]
    pub bands: u32,
    pub motion: Motion,
    pub color: Vec3,
    pub width: f64,
    pub cycles: u32,
    pub reverse: bool,
    pub center: Uv,
    pub keys: Vec<Key>,
    pub local: bool,
    pub draw: Option<[u32; 2]>,
    /// Map playback tick back into source time when detaching a linked instance.
    pub clock: [f64; 2],
}
impl Default for Flow {
    fn default() -> Self {
        Self {
            travel: Travel::Pass,
            bands: 1,
            motion: Motion::Sweep,
            color: [1., 0.86, 0.35],
            width: 0.28,
            cycles: 1,
            reverse: false,
            center: [0.5, 0.],
            keys: vec![Key::at(0, 0.), Key::at(20, 1.)],
            local: true,
            draw: None,
            clock: [1., 0.],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    pub path: Vec<Uv>,
    pub radius: f64,
    pub hardness: f64,
    pub strength: f64,
    pub restore: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub kind: Kind,
    pub visible: bool,
    pub opacity: f64,
    pub color: Vec3,
    pub end: Vec3,
    pub path: Vec<Uv>,
    pub radius: f64,
    pub hardness: f64,
    /// Number reserved from the existing surface count, only for lines.
    pub samples: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    /// Original material region retained after subdivision. Line geometry
    /// stays patch-local, while masks, fills and sweeps keep their old UVs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<Domain>,
    #[serde(skip_serializing_if = "no")]
    pub tracking: bool,
    pub masks: Vec<Mask>,
    pub flow: Option<Flow>,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            name: "底色".into(),
            kind: Kind::Fill,
            visible: true,
            opacity: 1.,
            color: [0.12, 0.06, 0.64],
            end: [0.1, 1., 0.86],
            path: vec![],
            radius: 0.1,
            hardness: 0.55,
            samples: 0,
            span: None,
            domain: None,
            tracking: false,
            masks: vec![],
            flow: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Domain(pub [Uv; 2]);

impl Default for Domain {
    fn default() -> Self {
        Self([[0.; 2], [1.; 2]])
    }
}
impl Domain {
    pub fn map(&self, q: Uv) -> Uv {
        std::array::from_fn(|i| self.0[0][i] + q[i] * (self.0[1][i] - self.0[0][i]))
    }
    pub fn local(&self, q: Uv) -> Uv {
        std::array::from_fn(|i| (q[i] - self.0[0][i]) / (self.0[1][i] - self.0[0][i]))
    }
    pub fn half(mut self, axis: usize, side: usize) -> Self {
        self.0[1 - side][axis] = (self.0[0][axis] + self.0[1][axis]) * 0.5;
        self
    }
}
fn unit(x: f64) -> bool {
    (0.0..=1.).contains(&x)
}
pub(super) fn valid_path(p: &[Uv]) -> bool {
    p.len() <= MAX_PATH && p.iter().flatten().copied().all(unit)
}
fn radius(x: f64) -> bool {
    (0.001..=2.).contains(&x)
}
fn gap(a: Uv, b: Uv) -> f64 {
    libm::hypot(a[0] - b[0], a[1] - b[1])
}
fn sub(a: Uv, b: Uv) -> Uv {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Uv, b: Uv) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn mix(a: Uv, b: Uv, f: f64) -> Uv {
    from_fn(|i| a[i] + (b[i] - a[i]) * f)
}
fn projection(q: Uv, a: Uv, b: Uv) -> f64 {
    let d = sub(b, a);
    (dot(sub(q, a), d) / dot(d, d).max(1e-20)).clamp(0., 1.)
}
fn falloff(distance: f64, r: f64, hardness: f64) -> f64 {
    if distance >= r {
        return 0.;
    }
    let x = ((1. - distance / r) / (1. - hardness).max(1e-9)).min(1.);
    x * x * (3. - 2. * x)
}
/// Closest point on the polyline, including progress at self-intersections.
pub(super) fn nearest(q: Uv, path: &[Uv]) -> (f64, f64) {
    let mut best = (gap(q, path[0]), 0.);
    let mut total = 0.;
    for p in path.windows(2) {
        let f = projection(q, p[0], p[1]);
        let d = gap(q, mix(p[0], p[1], f));
        let l = gap(p[0], p[1]);
        if d < best.0 {
            best = (d, total + l * f);
        }
        total += l;
    }
    (best.0, best.1 / total.max(1e-12))
}
impl Flow {
    pub(super) fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            self.draw.is_none_or(|[a, b]| a < b && b < duration)
                && self.color.into_iter().all(unit)
                && self.center.into_iter().all(unit)
                && (0.01..=2.).contains(&self.width)
                && (1..=64).contains(&self.cycles)
                && (1..=12).contains(&self.bands)
                && (1e-6..=1e6).contains(&self.clock[0].abs())
                && self.clock[1].abs() <= 1e10,
            "流光参数超出范围"
        );
        ensure!(
            (2..=128).contains(&self.keys.len())
                && self.keys.iter().enumerate().all(|(i, k)| k.tick < duration
                    && (i == 0 || self.keys[i - 1].tick < k.tick)
                    && unit(k.phase)
                    && unit(k.strength)),
            "流光至少需要两个时间轴内的递增关键帧，进度和强度须在 0–1 内"
        );
        Ok(())
    }
    pub fn sample(&self, t: f64) -> Key {
        let n = self.keys.partition_point(|k| f64::from(k.tick) <= t);
        let a = self.keys[n.saturating_sub(1)];
        if n == 0 || n == self.keys.len() {
            return a;
        }
        let b = self.keys[n];
        let f = a
            .easing
            .factor((t - f64::from(a.tick)) / f64::from(b.tick - a.tick));
        Key {
            tick: t as u32,
            phase: a.phase + (b.phase - a.phase) * f,
            strength: a.strength + (b.strength - a.strength) * f,
            easing: a.easing,
        }
    }
    pub fn time(&self, t: u32) -> f64 {
        f64::from(t) * self.clock[0] + self.clock[1]
    }
    pub fn active(&self, t: u32) -> bool {
        let time = self.time(t);
        time >= f64::from(self.keys[0].tick) && time <= f64::from(self.keys.last().unwrap().tick)
    }
    pub fn phase(&self, t: u32) -> f64 {
        self.phase_at(self.time(t))
    }
    fn phase_at(&self, time: f64) -> f64 {
        let k = self.sample(time);
        let x = k.phase * f64::from(self.cycles);
        let phase = match self.travel {
            Travel::Pass if k.phase >= 1. => 1.,
            Travel::Pass | Travel::Loop => x.fract(),
            Travel::Bounce => 1. - (2. * x.rem_euclid(1.) - 1.).abs(),
        };
        if self.reverse { 1. - phase } else { phase }
    }
    pub fn center_at(&self, t: u32, band: u32) -> f64 {
        self.center_time(self.time(t), band)
    }
    fn center_time(&self, time: f64, band: u32) -> f64 {
        let phase = self.phase_at(time);
        let f = if self.bands == 1 {
            phase
        } else {
            (phase + f64::from(band) / f64::from(self.bands)).fract()
        };
        if self.travel == Travel::Pass {
            f * (1. + self.width) - self.width * 0.5
        } else {
            f
        }
    }
    pub fn intensity(&self, t: u32, position: f64) -> f64 {
        self.intensity_time(self.time(t), position)
    }
    pub(super) fn intensity_time(&self, time: f64, position: f64) -> f64 {
        if !matches!(self.motion, Motion::Reveal | Motion::Fade)
            && (time < f64::from(self.keys[0].tick)
                || time > f64::from(self.keys.last().unwrap().tick))
        {
            return 0.;
        }
        let k = self.sample(time);
        let f = self.phase_at(time);
        let r = self.width * 0.5;
        let x = f * (1. + 2. * r) - r;
        let a = match self.motion {
            Motion::Breathe => 4. * f * (1. - f),
            Motion::Reveal => ((x - position + r) / self.width).clamp(0., 1.),
            Motion::Fade => f,
            Motion::Ripple => {
                (0.5 + 0.5 * libm::cos((position - f) * std::f64::consts::TAU * 3.)).powi(3)
            }
            _ => {
                let mut d = 1.;
                for band in 0..self.bands {
                    let gap = (position - self.center_time(time, band)).abs();
                    let delta = if self.travel == Travel::Loop {
                        gap.min(1. - gap)
                    } else {
                        gap
                    };
                    d = f64::min(d, delta);
                }
                falloff(d, r, 0.24)
            }
        };
        a * k.strength
    }
}
impl Layer {
    pub fn reserved(&self) -> usize {
        if self.visible { self.samples } else { 0 }
    }
    pub fn instance(&mut self, tint: Vec3, factor: f64, origin: f64) {
        let wash = |c: &mut Vec3| {
            for i in 0..3 {
                c[i] *= tint[i]
            }
        };
        wash(&mut self.color);
        wash(&mut self.end);
        if let Some(f) = &mut self.flow {
            wash(&mut f.color);
            if f.local {
                f.clock = [f.clock[0] * factor, f.clock[1] + origin * f.clock[0]];
            }
        }
    }
    pub fn mask_at(&self, q: Uv) -> f64 {
        let q = self.domain.unwrap_or_default().map(q);
        self.masks.iter().fold(1., |a, m| {
            let f = m.strength * falloff(nearest(q, &m.path).0, m.radius, m.hardness);
            a + ((if m.restore { 1. } else { 0. }) - a) * f
        })
    }
    fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            self.name.len() <= 128
                && unit(self.opacity)
                && unit(self.hardness)
                && radius(self.radius)
                && self.color.into_iter().chain(self.end).all(unit)
                && valid_path(&self.path),
            "绘色图层名称、颜色、笔径或坐标无效"
        );
        ensure!(
            match self.kind {
                Kind::Line =>
                    (2..=4095).contains(&self.samples)
                        && self.path.windows(2).any(|w| gap(w[0], w[1]) > 1e-6),
                Kind::Gradient =>
                    self.samples == 0
                        && self.path.len() == 2
                        && gap(self.path[0], self.path[1]) > 1e-6,
                Kind::Brush | Kind::Erase => self.samples == 0 && !self.path.is_empty(),
                Kind::Fill => self.samples == 0,
            },
            "渐变和描线需要不同的首尾位置，只有描线占用点数"
        );
        ensure!(
            self.masks.len() <= 64
                && self.masks.iter().all(|m| !m.path.is_empty()
                    && valid_path(&m.path)
                    && radius(m.radius)
                    && unit(m.strength)
                    && unit(m.hardness)),
            "局部遮罩参数无效"
        );
        if let Some(Domain([lo, hi])) = self.domain {
            ensure!(
                (0..2).all(|i| unit(lo[i]) && unit(hi[i]) && hi[i] - lo[i] >= 1e-6),
                "细分绘色范围无效"
            );
        }
        if let Some(span) = &self.span {
            ensure!(
                unit(span.start)
                    && unit(span.end)
                    && span.start < span.end
                    && !span.route.is_empty(),
                "纹路范围无效"
            );
        }
        ensure!(
            !self.tracking
                || (self.kind == Kind::Line
                    && self.samples >= 3
                    && self
                        .flow
                        .as_ref()
                        .is_some_and(|f| f.motion == Motion::Along)),
            "跟光采样需要沿线动画和至少三个点"
        );
        if let Some(flow) = &self.flow {
            flow.validate(duration)?;
        }
        Ok(())
    }
}
/// Draw at equal reference-space arc lengths, retaining UV and stroke order.
pub(super) struct ArcTable {
    pub length: f64,
    points: Vec<(f64, Uv)>,
}
impl ArcTable {
    pub fn at(&self, f: f64) -> Uv {
        let table = &self.points;
        let target = self.length * f.clamp(0., 1.);
        let k = table
            .partition_point(|(d, _)| *d < target)
            .clamp(1, table.len() - 1);
        let (a, p) = table[k - 1];
        let (b, q) = table[k];
        mix(p, q, ((target - a) / (b - a)).clamp(0., 1.))
    }
}
pub(super) fn arc(net: &Net, path: &[Uv]) -> Result<ArcTable> {
    let mut table = vec![(0., path[0])];
    let mut prev = patch(net, path[0]);
    let mut sum = 0.;
    for pair in path.windows(2) {
        let n = (gap(pair[0], pair[1]) * 64.).ceil().max(1.) as usize;
        for i in 1..=n {
            let q = mix(pair[0], pair[1], i as f64 / n as f64);
            let p = patch(net, q);
            let d = distance(p, prev);
            prev = p;
            if d > 1e-14 {
                sum += d;
                table.push((sum, q));
            }
        }
    }
    ensure!(sum > 1e-8, "描线长度为零，请在展开的面上绘制");
    Ok(ArcTable {
        length: sum,
        points: table,
    })
}
pub(super) fn base_count(layers: &[Layer], count: usize, duration: u32) -> Result<usize> {
    ensure!(layers.len() <= MAX_LAYERS, "每面至多 32 个颜色图层");
    let mut cost = 0;
    let mut reserved = 0;
    for layer in layers {
        layer.validate(duration)?;
        cost += layer.path.len() + layer.masks.iter().map(|m| m.path.len()).sum::<usize>();
        reserved += layer.reserved();
    }
    ensure!(
        cost <= 4096 && cost * count <= 4_194_304,
        "笔触过密，请简化路径或减少采样数"
    );
    ensure!(
        reserved < count,
        "描线需要 {reserved} 点，请为底面至少保留一点或增加面点数"
    );
    Ok(count - reserved)
}
#[derive(Clone, Copy)]
struct Coat {
    slot: u8,
    alpha: f64,
    position: f64,
    color: Vec3,
}
#[derive(Default)]
pub(super) struct Stack {
    samples: Vec<Vec<Coat>>,
    followers: std::collections::BTreeMap<usize, (usize, ArcTable)>,
}
#[derive(Debug, Default, Clone, Copy)]
pub struct Coverage {
    pub touched: usize,
    pub gaps: usize,
    pub minimum: usize,
    pub suggested: f64,
}
impl Stack {
    pub(super) fn build(net: &Net, layers: &[Layer], uv: &mut Vec<Uv>) -> Result<Self> {
        if layers.is_empty() {
            return Ok(Self::default());
        }
        let mut paths = vec![None; uv.len()];
        let mut followers = std::collections::BTreeMap::new();
        for (i, l) in layers.iter().enumerate().filter(|(_, l)| l.reserved() > 0) {
            let table = arc(net, &l.path)?;
            let closed = l.span.as_ref().map_or_else(
                || gap(l.path[0], *l.path.last().unwrap()) < 1e-5,
                |s| s.omit_end,
            );
            let count = l.samples - usize::from(l.tracking);
            for j in 0..count {
                let f = j as f64 / (count - usize::from(!closed)) as f64;
                uv.push(table.at(f));
                paths.push(Some((i, f)));
            }
            if l.tracking {
                followers.insert(uv.len(), (i, table));
                uv.push(followers[&uv.len()].1.at(0.5));
                paths.push(Some((i, 0.5)));
            }
        }
        let samples = uv
            .iter()
            .zip(paths)
            .enumerate()
            .map(|(index, (&q, owned))| Self::coats(layers, index, q, owned))
            .collect();
        Ok(Self { samples, followers })
    }
    fn coats(layers: &[Layer], index: usize, q: Uv, owned: Option<(usize, f64)>) -> Vec<Coat> {
        let mut row = Vec::new();
        for (i, l) in layers.iter().enumerate().filter(|(_, l)| l.visible) {
            let uv = q;
            let q = l.domain.map_or(q, |d| d.map(q));
            let (a, d) = match l.kind {
                Kind::Line => match owned {
                    Some((id, f)) if id == i => (1., f),
                    _ => continue,
                },
                Kind::Fill => (1., q[1]),
                Kind::Gradient => (1., projection(q, l.path[0], l.path[1])),
                Kind::Brush | Kind::Erase => {
                    let (d, f) = nearest(q, &l.path);
                    (falloff(d, l.radius, l.hardness), f)
                }
            };
            let d = l
                .span
                .as_ref()
                .map_or(d, |s| s.start + (s.end - s.start) * d);
            let alpha = a * l.opacity * l.mask_at(uv);
            if alpha <= 0. {
                continue;
            }
            let color = lerp(l.color, l.end, d);
            let position = l.flow.as_ref().map_or(d, |flow| match flow.motion {
                Motion::Sweep => q[1],
                Motion::Across => q[0],
                Motion::Radial | Motion::Ripple => {
                    gap(q, flow.center)
                        / libm::hypot(
                            flow.center[0].max(1. - flow.center[0]),
                            flow.center[1].max(1. - flow.center[1]),
                        )
                }
                Motion::Spark => ((index + 1) as f64 * 0.6180339887498949).fract(),
                _ => d,
            });
            row.push(Coat {
                slot: i as u8,
                alpha,
                position,
                color,
            });
        }
        row
    }
    /// Use exactly the painter's domain, mask and progress rules for emitters.
    pub(super) fn signal(l: &Layer, index: usize, q: Uv, f: f64) -> (f64, f64) {
        Self::coats(std::slice::from_ref(l), index, q, Some((0, f)))
            .first()
            .map_or((0., 0.), |c| (c.alpha, c.position))
    }
    pub(super) fn sample_at(
        layers: &[Layer],
        index: usize,
        q: Uv,
        owned: Option<(usize, f64)>,
        t: u32,
        base: Vec3,
    ) -> Vec3 {
        Self::composite(layers, t, &Self::coats(layers, index, q, owned), base, None)
    }
    pub(super) fn moving(
        &self,
        layers: &[Layer],
        t: u32,
        index: usize,
    ) -> Option<(Uv, usize, f64)> {
        let (slot, table) = self.followers.get(&index)?;
        let l = &layers[*slot];
        let f = l.flow.as_ref()?;
        let (a, b) = l.span.as_ref().map_or((0., 1.), |s| (s.start, s.end));
        let p = if f.active(t) {
            (0..f.bands)
                .map(|i| f.center_at(t, i))
                .find(|&x| x >= a && x <= b)
        } else {
            None
        }?;
        let local = (p - a) / (b - a);
        Some((table.at(local), *slot, local))
    }
    fn visit<R>(
        &self,
        layers: &[Layer],
        t: u32,
        index: usize,
        eval: impl FnOnce(&[Coat]) -> R,
    ) -> R {
        if let Some((q, slot, f)) = self.moving(layers, t, index) {
            eval(&Self::coats(layers, index, q, Some((slot, f))))
        } else {
            eval(self.samples.get(index).map_or(&[], Vec::as_slice))
        }
    }
    pub(super) fn color(&self, layers: &[Layer], t: u32, index: usize, base: Vec3) -> Vec3 {
        self.visit(layers, t, index, |row| {
            Self::composite(layers, t, row, base, None)
        })
    }
    pub(super) fn contrast(
        &self,
        layers: &[Layer],
        t: u32,
        index: usize,
        base: Vec3,
        slot: usize,
    ) -> f64 {
        self.visit(layers, t, index, |row| {
            if !row.iter().any(|c| c.slot as usize == slot) {
                return 0.;
            }
            let a = Self::composite(layers, t, row, base, None);
            let b = Self::composite(layers, t, row, base, Some(slot));
            (0..3).map(|i| (a[i] - b[i]).abs()).fold(0., f64::max)
        })
    }
    fn composite(layers: &[Layer], t: u32, row: &[Coat], base: Vec3, skip: Option<usize>) -> Vec3 {
        row.iter().fold(base, |prev, c| {
            let l = &layers[c.slot as usize];
            let mut rgb = if l.kind == Kind::Erase { base } else { c.color };
            let mut a = c.alpha;
            if let Some(f) = &l.flow {
                if let Some([start, end]) = f.draw {
                    let elapsed = f64::from(t) * f.clock[0] + f.clock[1] - f64::from(start);
                    let front = elapsed / f64::from(end - start);
                    a *= ((front * 1.1 - c.position) * 10.).clamp(0., 1.);
                }
                let power = if skip == Some(c.slot as usize) {
                    0.
                } else {
                    f.intensity(t, c.position)
                };
                if matches!(f.motion, Motion::Reveal | Motion::Fade) {
                    a *= power
                } else {
                    rgb = lerp(rgb, f.color, power);
                }
            }
            lerp(prev, rgb, a).map(|x| x.clamp(0., 1.))
        })
    }
    pub(super) fn coverage(&self, slot: usize, layer: &Layer) -> Coverage {
        let d: Vec<_> = self
            .samples
            .iter()
            .flatten()
            .filter(|c| c.slot as usize == slot)
            .map(|c| c.position)
            .collect();
        let mut out = Coverage {
            touched: d.len(),
            ..Default::default()
        };
        let Some(f) = &layer.flow else { return out };
        if !matches!(
            f.motion,
            Motion::Sweep | Motion::Across | Motion::Along | Motion::Radial | Motion::Spark
        ) {
            return out;
        }
        out.minimum = d.len();
        for j in 0..=32 {
            let x = j as f64 / 32.;
            let mut closest = 1.;
            let mut n = 0;
            for &v in &d {
                let r = (v - x).abs();
                let r = if f.travel == Travel::Loop {
                    r.min(1. - r)
                } else {
                    r
                };
                if r < f.width * 0.5 {
                    n += 1;
                }
                if r < closest {
                    closest = r;
                }
            }
            if n == 0 {
                out.gaps += 1
            }
            out.suggested = out.suggested.max(closest * 2. + 0.025);
            out.minimum = out.minimum.min(n);
        }
        out
    }
}
