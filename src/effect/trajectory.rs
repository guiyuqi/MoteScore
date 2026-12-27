//! A stroke lives in source space. Integrate distance after applying the animated
//! parent and the motion path, then stamp history at its birth coordinates.
use super::{
    EmitterIR, LayerMap, ParticleIR, Vec3 as V,
    composition::Parents,
    geometry::{check_pos, distance, lerp},
};
use crate::{particle::Params, style::Role};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Arc,
    Ribbon,
    Beam,
    Helix,
    Wave,
    Spline,
}
impl Form {
    pub const ALL: [Self; 6] = [
        Self::Arc,
        Self::Ribbon,
        Self::Beam,
        Self::Helix,
        Self::Wave,
        Self::Spline,
    ];
    pub fn title(self) -> &'static str {
        ["圆弧", "飘带", "光束", "螺旋带", "波形", "多段样条"][self as usize]
    }
    pub fn controls(self) -> bool {
        matches!(self, Self::Ribbon | Self::Spline)
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    pub points: Vec<V>,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub form: Form,
    pub radius: f64,
    pub angle: f64,
    pub start: f64,
    pub tilt: f64,
    pub rise: f64,
    pub bulge: f64,
    pub length: f64,
    pub turns: f64,
    pub points: Vec<V>,
    pub keys: Vec<Key>,
    pub width: V,
    pub sizes: V,
    pub density: V,
    pub colors: [V; 3],
    pub edge: V,
    pub edge_size: f64,
    pub edge_density: f64,
    pub rows: u32,
    pub spacing: f64,
    pub cap: u32,
    pub sweep: u32,
    pub tail: u32,
    pub reverse: bool,
    pub follow: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adaptive: bool,
    #[serde(skip_serializing_if = "gap_default")]
    pub gap_factor: f64,
    #[serde(skip_serializing_if = "error_default")]
    pub tolerance: f64,
}
fn gap_default(n: &f64) -> bool {
    *n == 2.2
}
fn error_default(n: &f64) -> bool {
    *n == 0.02
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            form: Form::Arc,
            radius: 2.55,
            angle: 86.,
            start: -43.,
            tilt: 0.,
            rise: 1.04,
            bulge: 0.24,
            length: 5.,
            turns: 1.5,
            points: vec![
                [-2.4, 0., 0.],
                [-0.75, 0.8, 1.1],
                [0.7, -0.35, 1.6],
                [2.3, 0.35, 2.],
            ],
            keys: vec![],
            width: [0.02, 0.26, 0.02],
            sizes: [0.65, 1., 0.65],
            density: [1.; 3],
            colors: [[0.53, 0.85, 1.], [1.; 3], [0.95, 1., 1.]],
            edge: [0.56, 0.8, 1.],
            edge_density: 0.72,
            edge_size: 0.65,
            rows: 3,
            spacing: 0.115,
            cap: 80,
            sweep: 6,
            tail: 0,
            reverse: false,
            follow: false,
            adaptive: false,
            gap_factor: 2.2,
            tolerance: 0.02,
        }
    }
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, f: f64) -> V {
    a.map(|v| v * f)
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(v: V, fallback: V) -> V {
    let len = libm::sqrt(dot(v, v));
    if len < 1e-9 {
        fallback
    } else {
        mul(v, len.recip())
    }
}
fn perp(tangent: V, hint: V) -> V {
    let projected = |v: V| sub(v, mul(tangent, dot(tangent, v)));
    let alt = if tangent[1].abs() < 0.95 {
        [0., 1., 0.]
    } else {
        [1., 0., 0.]
    };
    unit(projected(hint), unit(projected(alt), [0., 0., 1.]))
}
fn ramp(c: V, t: f64) -> f64 {
    if t < 0.5 {
        c[0] + (c[1] - c[0]) * t * 2.
    } else {
        c[1] + (c[2] - c[1]) * (t * 2. - 1.)
    }
}
pub(super) fn spline(p: &[V], t: f64) -> V {
    let x = t * (p.len() - 1) as f64;
    let i = (x as usize).min(p.len() - 2);
    let (a, b, c, d) = (
        p[i.saturating_sub(1)],
        p[i],
        p[i + 1],
        p[(i + 2).min(p.len() - 1)],
    );
    let u = x - i as f64;
    std::array::from_fn(|j| {
        b[j] + 0.5
            * u
            * ((c[j] - a[j])
                + u * ((2. * a[j] - 5. * b[j] + 4. * c[j] - d[j])
                    + u * (3. * (b[j] - c[j]) + d[j] - a[j])))
    })
}
#[derive(Debug, Clone, Copy)]
pub struct Section {
    pub center: V,
    pub side: V,
    pub width: f64,
    pub u: f64,
}
impl Section {
    pub fn at(self, v: f64) -> V {
        add(self.center, mul(self.side, self.width * v * 0.5))
    }
    fn blend(self, b: Self, f: f64) -> Self {
        Self {
            center: lerp(self.center, b.center, f),
            side: lerp(self.side, b.side, f),
            width: self.width + (b.width - self.width) * f,
            u: self.u + (b.u - self.u) * f,
        }
    }
}
impl Settings {
    pub fn preset(form: Form) -> Self {
        let mut s = Self {
            form,
            ..Self::default()
        };
        match form {
            Form::Beam => {
                s.sweep = 0;
                s.width = [0.1; 3];
                s.rows = 1;
                s.rise = 0.;
            }
            Form::Helix => {
                s.radius = 0.65;
                s.sweep = 18;
                s.rise = 0.;
                s.turns = 2.;
                s.rows = 2;
            }
            Form::Wave => {
                s.radius = 0.6;
                s.turns = 2.;
                s.rise = 0.;
                s.sweep = 14;
                s.rows = 1;
            }
            Form::Ribbon => {
                s.sweep = 12;
                s.tail = 3;
                s.width = [0.03, 0.55, 0.1];
            }
            Form::Spline => {
                s.sweep = 0;
                s.rows = 1;
            }
            Form::Arc => {}
        }
        s
    }
    pub fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            (2..=32).contains(&self.points.len()) && self.keys.len() <= 128,
            "轨迹需要 2 至 32 个控制点，最多 128 组关键帧"
        );
        ensure!(
            self.keys.windows(2).all(|w| w[0].tick < w[1].tick)
                && self
                    .keys
                    .iter()
                    .all(|k| k.tick < duration && k.points.len() == self.points.len()),
            "造型帧须按时间递增、与控制点一一对应且在时间轴内"
        );
        for p in self
            .points
            .iter()
            .chain(self.keys.iter().flat_map(|k| &k.points))
        {
            check_pos(*p)?;
        }
        ensure!(
            (0.01..=256.).contains(&self.radius)
                && (1.0..=720.).contains(&self.angle)
                && self.start.abs() <= 1080.
                && self.tilt.abs() <= 360.
                && self.rise.abs() <= 512.
                && self.bulge.abs() <= 256.
                && (0.01..=512.).contains(&self.length)
                && (0.01..=16.).contains(&self.turns),
            "轨迹尺寸或角度越界"
        );
        ensure!(
            (1..=9).contains(&self.rows)
                && (1..=1024).contains(&self.cap)
                && self.sweep <= 4096
                && self.tail <= 32
                && (1.0..=4.).contains(&self.gap_factor)
                && (0.0001..=0.5).contains(&self.tolerance)
                && (0.01..=8.).contains(&self.spacing),
            "轨迹采样参数越界"
        );
        ensure!(
            self.width.iter().all(|v| (0.0..=64.).contains(v))
                && self.sizes.iter().all(|v| (0.01..=4.).contains(v))
                && (0.01..=4.).contains(&self.edge_size),
            "宽度或尺寸越界"
        );
        ensure!(
            self.density
                .iter()
                .chain(self.colors.iter().flatten())
                .chain(&self.edge)
                .chain([&self.edge_density])
                .all(|v| (0.0..=1.).contains(v)),
            "颜色和密度须在 0 到 1 之间"
        );
        Ok(())
    }
    pub fn controls_at(&self, t: u32) -> Vec<V> {
        let i = self.keys.partition_point(|k| k.tick <= t);
        let (a, start) = if i == 0 {
            (&self.points, 0)
        } else {
            (&self.keys[i - 1].points, self.keys[i - 1].tick)
        };
        if let Some(b) = self.keys.get(i) {
            let f = (t - start) as f64 / (b.tick - start) as f64;
            a.iter()
                .zip(&b.points)
                .map(|(&p, &q)| lerp(p, q, f))
                .collect()
        } else {
            a.clone()
        }
    }
    pub fn pose(&mut self, tick: u32, points: Vec<V>) {
        let key = Key { tick, points };
        match self.keys.binary_search_by_key(&tick, |k| k.tick) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }
    pub fn insert(&mut self, at: usize) {
        let i = at.min(self.points.len() - 2);
        for p in
            std::iter::once(&mut self.points).chain(self.keys.iter_mut().map(|k| &mut k.points))
        {
            let mid = spline(p, (i as f64 + 0.5) / (p.len() - 1) as f64);
            p.insert(i + 1, mid);
        }
    }
    pub fn rotation(&self) -> LayerMap {
        LayerMap::rotation([0., 0., self.tilt])
    }
    /// The same sections drive the handles, the silhouette and the export.
    pub fn sections(&self, t: u32) -> Vec<Section> {
        let n = match self.form {
            Form::Arc => (self.angle * 0.75).ceil().max(64.) as usize,
            Form::Beam => 2,
            Form::Ribbon | Form::Spline => 32 * (self.points.len() - 1),
            _ => (self.turns * 48.).ceil().max(64.) as usize,
        };
        let points = self.controls_at(t);
        let rotation = self.rotation();
        let eval = |u: f64| {
            let y = self.rise * (u - 0.5);
            let (s, c) = libm::sincos(u * std::f64::consts::TAU * self.turns);
            match self.form {
                Form::Arc => {
                    let (s, c) = libm::sincos((self.start + u * self.angle).to_radians());
                    let r = self.radius + self.bulge * libm::sin(u * std::f64::consts::PI);
                    [s * r, y, c * r]
                }
                Form::Beam => [0., y, u * self.length],
                Form::Helix => [s * self.radius, y + c * self.radius, u * self.length],
                Form::Wave => [(u - 0.5) * self.length, s * self.radius + y, 0.],
                Form::Ribbon | Form::Spline => spline(&points, u),
            }
        };
        let centers: Vec<_> = (0..=n).map(|i| eval(i as f64 / n as f64)).collect();
        let mut side = [0., 1., 0.];
        let mut out = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let u = i as f64 / n as f64;
            let tangent = unit(
                sub(centers[(i + 1).min(n)], centers[i.saturating_sub(1)]),
                [0., 0., 1.],
            );
            let hint = match self.form {
                Form::Arc => {
                    let (s, c) = libm::sincos((self.start + u * self.angle).to_radians());
                    [s, 0., c]
                }
                Form::Helix => {
                    let (s, c) = libm::sincos(u * std::f64::consts::TAU * self.turns);
                    [s, c, 0.]
                }
                _ => side,
            };
            side = perp(tangent, hint);
            out.push(Section {
                center: rotation.point(centers[i]),
                side: rotation.vector(side),
                u,
                width: ramp(self.width, u),
            });
        }
        if self.reverse {
            out.reverse();
        }
        out
    }
    pub fn tint(&self, u: f64, v: f64) -> V {
        std::array::from_fn(|i| {
            let base = ramp(self.colors.map(|c| c[i]), u);
            base * (1. - v.abs() + v.abs() * self.edge[i])
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub position: V,
    pub dust: ParticleIR,
}
pub(super) struct Path {
    pub settings: Settings,
    pub frames: BTreeMap<u32, Vec<Mark>>,
    pub limited: u32,
}
pub(super) fn extract(
    source: super::Source,
    duration: u32,
) -> Result<(super::Source, Option<Path>)> {
    match source {
        super::Source::Generator { kind, settings } if kind == "trajectory" => {
            let s: Settings = serde_json::from_value(settings)?;
            s.validate(duration)?;
            // The optional general emitter uses the first centreline as its source.
            let points: Vec<_> = s
                .sections(0)
                .iter()
                .map(|p| serde_json::json!({"position":p.center}))
                .collect();
            Ok((
                serde_json::from_value(serde_json::json!({"type":"points","points":points}))?,
                Some(Path {
                    settings: s,
                    frames: Default::default(),
                    limited: 0,
                }),
            ))
        }
        x => Ok((x, None)),
    }
}
struct PathTable {
    data: Vec<(f64, Section)>,
    length: f64,
}
impl PathTable {
    fn new(sections: &[Section], map: LayerMap) -> Self {
        let mut data = Vec::<(f64, Section)>::with_capacity(sections.len());
        let mut length = 0.;
        for &s in sections {
            let center = map.point(s.center);
            if let Some(last) = data.last() {
                length += distance(last.1.center, center);
            }
            data.push((
                length,
                Section {
                    center,
                    side: map.vector(s.side),
                    ..s
                },
            ));
        }
        Self { data, length }
    }
    fn sample(&self, d: f64) -> Section {
        let i = self
            .data
            .partition_point(|p| p.0 < d)
            .clamp(1, self.data.len() - 1);
        let (a, x) = self.data[i - 1];
        let (b, y) = self.data[i];
        x.blend(y, ((d - a) / (b - a).max(1e-10)).clamp(0., 1.))
    }
}
// Quasi-uniform thinning keeps the decision independent of camera and playback order.
fn retained(index: u64, density: f64) -> bool {
    ((index.wrapping_mul(0x9e3779b97f4a7c15) >> 11) as f64) * (1. / 9007199254740992.) < density
}
#[derive(Default)]
struct Cursor {
    last: Option<Section>,
    residual: f64,
    serial: u64,
}
impl Cursor {
    fn stroke(
        &mut self,
        s: &Settings,
        table: &PathTable,
        step: usize,
        total: usize,
        max: usize,
    ) -> (Vec<Section>, bool) {
        let steps = s.sweep as usize;
        let mut draw = vec![];
        if s.follow {
            let u = step as f64 / (total - 1).max(1) as f64;
            let p = Section {
                u,
                width: ramp(s.width, u),
                ..table.data[0].1
            };
            let Some(mut before) = self.last.replace(p) else {
                return (vec![p], false);
            };
            let dist = distance(before.center, p.center);
            if dist <= 1e-8 {
                return (draw, false);
            }
            let tangent = unit(sub(p.center, before.center), [0., 0., 1.]);
            let mut p = p;
            p.side = perp(tangent, before.side);
            before.side = p.side;
            self.last = Some(p);
            let n = ((dist + self.residual) / s.spacing).floor() as usize;
            let start = s.spacing - self.residual;
            self.residual = (dist + self.residual).rem_euclid(s.spacing);
            for j in 0..n.min(max) {
                let f = if n > max {
                    (j + 1) as f64 / max as f64
                } else {
                    (start + j as f64 * s.spacing) / dist
                };
                draw.push(before.blend(p, f.min(1.)));
            }
            return (draw, n > max);
        }
        if steps > 0 && step >= steps {
            return (draw, false);
        }
        let length = table.length;
        if length <= 1e-8 {
            return (draw, false);
        }
        let (a, b) = if steps == 0 {
            (0., length)
        } else {
            (
                length * step as f64 / steps as f64,
                length * (step + 1) as f64 / steps as f64,
            )
        };
        let first = table.sample(a);
        let last = table.sample(b);
        let gap = if let Some(prev) = self.last
            && steps != 0
        {
            distance(prev.center, first.center)
        } else {
            0.
        };
        let lead = self.last.unwrap_or(first);
        self.last = Some(last);
        let span = b - a + gap;
        let n = (span / s.spacing).ceil().max(1.) as usize;
        let include_start = steps == 0 || step == 0;
        let k = n + usize::from(include_start);
        for j in 0..k.min(max) {
            let u = if include_start && k.min(max) > 1 {
                j as f64 / (k.min(max) - 1) as f64
            } else {
                (j + 1) as f64 / k.min(max) as f64
            };
            let d = span * u;
            draw.push(if d < gap {
                lead.blend(first, d / gap)
            } else {
                table.sample(a + d - gap)
            });
        }
        (draw, k > max)
    }
}
impl Settings {
    // Bounds are evaluated in transformed world space. Keep the source ranks of
    // accepted sections so that edge thinning does not shimmer when switching.
    fn retain_sections(&self, line: &[Section]) -> Vec<bool> {
        let mut keep = vec![true; line.len()];
        if !self.adaptive || line.len() < 3 {
            return keep;
        }
        let mut a = 0;
        let mut arc = 0.;
        for i in 1..line.len() - 1 {
            arc += distance(line[i - 1].center, line[i].center);
            let next = distance(line[i].center, line[i + 1].center);
            let span = arc + next;
            let p = line[a];
            let q = line[i + 1];
            if span <= self.spacing * self.gap_factor + 1e-8 && i - a < 16 {
                let mut along = 0.;
                let fits = (a + 1..=i).all(|j| {
                    let k = line[j];
                    along += distance(line[j - 1].center, k.center);
                    let f = along / span.max(1e-10);
                    let pred = p.blend(q, f);
                    let color = lerp(self.tint(p.u, 0.), self.tint(q.u, 0.), f);
                    let diff =
                        |v| (ramp(v, k.u) - ramp(v, p.u) * (1. - f) - ramp(v, q.u) * f).abs();
                    [-1., 0., 1.]
                        .iter()
                        .all(|&v| distance(k.at(v), pred.at(v)) <= self.tolerance)
                        && distance(color, self.tint(k.u, 0.)) <= 0.055
                        && diff(self.sizes) <= 0.08
                        && diff(self.density) <= 0.05
                });
                if fits {
                    keep[i] = false;
                    continue;
                }
            }
            a = i;
            arc = 0.;
        }
        keep
    }
    fn brush(&self, base: ParticleIR, c: Section, v: f64) -> Mark {
        let mut dust = base;
        let tint = self.tint(c.u, v);
        let shade = |color: V| std::array::from_fn(|i| color[i] * tint[i]);
        if base.kind.tint() {
            dust.color = shade(base.color);
            if let Params::Transition(rgb) = base.params {
                dust.params = Params::Transition(shade(rgb));
            }
        }
        if base.kind.dust() {
            dust.scale =
                (base.scale * ramp(self.sizes, c.u) * (1. + (self.edge_size - 1.) * v.abs()))
                    .clamp(0.01, 4.);
        }
        if v.abs() > 0.49 {
            dust.role = Role::Edge;
        }
        Mark {
            position: c.at(v),
            dust,
        }
    }
}
impl EmitterIR {
    pub(super) fn trace(
        &mut self,
        parents: &Parents,
        offsets: &[V],
        duration: u32,
        remaining: &mut usize,
    ) -> Result<()> {
        let Some(mut path) = self.path.take() else {
            return Ok(());
        };
        let s = &path.settings;
        let ticks = self.schedule.ticks();
        let count = ticks.len();
        let copies = self.placement.copies() as usize;
        let rows = s.rows as usize;
        let cap = s.cap as usize;
        let limit = cap.div_ceil(rows);
        let n = if s.follow || s.sweep == 0 {
            count
        } else {
            count.min(s.sweep as usize)
        };
        let steps = s.sections(0).len();
        ensure!(
            n * copies * steps <= 4_000_000 && n * copies * cap <= 4_000_000,
            "轨迹计算规模过大，请缩短时间或减少阵列"
        );
        let mut cursors: Vec<_> = (0..copies).map(|_| Cursor::default()).collect();
        let offset = |t: u32| offsets.get(t as usize).copied().unwrap_or_default();
        let static_path = s.keys.is_empty().then(|| s.sections(0));
        for (step, t) in ticks.take(n).enumerate() {
            let at = super::kinematics::WorldFrame::new(self, parents, offsets, t);
            let animated;
            let line = if let Some(ref line) = static_path {
                line
            } else {
                animated = s.sections(t);
                &animated
            };
            let mut limited = false;
            let mut all = Vec::new();
            for (copy, cursor) in cursors.iter_mut().enumerate() {
                let (map, rotation) = at.copy(copy as u32);
                let table = PathTable::new(line, map);
                let (sections, cut) = cursor.stroke(s, &table, step, count, limit);
                limited |= cut;
                let mut base = ParticleIR {
                    scale: self.appearance.scale.at(t),
                    color: self.appearance.color.at(t),
                    ..self.dust
                };
                if base.count == 0 {
                    base.delta = rotation.point(base.delta);
                }
                let mut points = vec![];
                let mask = s.retain_sections(&sections);
                for (at, c) in sections.into_iter().enumerate() {
                    let width = distance(c.at(-1.), c.at(1.));
                    let samples = if width < s.spacing * 0.5 { 1 } else { rows };
                    if !mask[at] {
                        cursor.serial += samples as u64;
                        continue;
                    }
                    for j in 0..samples {
                        let v = if samples == 1 {
                            0.
                        } else {
                            2. * j as f64 / (samples - 1) as f64 - 1.
                        };
                        let density = ramp(s.density, c.u) * (1. + (s.edge_density - 1.) * v.abs());
                        let id = cursor.serial;
                        cursor.serial += 1;
                        if retained(id, density) {
                            points.push(s.brush(base, c, v));
                        }
                    }
                }
                let selection = self.sampling.select(t, points.len(), copies);
                all.extend(selection.indices(copy).map(|i| points[i]));
            }
            if limited || all.len() > cap {
                path.limited += 1;
            }
            // Prioritize fresh samples, using the remaining budget for a fading echo.
            for age in 0..=s.tail.min(duration - 1 - t) {
                let now = t + age;
                let target = path.frames.entry(now).or_default();
                let fade = 1. - age as f64 / (s.tail + 1) as f64;
                let take = if age == 0 {
                    all.len()
                } else {
                    (all.len() as f64 * fade * 0.42).round() as usize
                }
                .min(cap);
                if take == 0 {
                    continue;
                }
                let room = cap - take;
                if target.len() > room {
                    path.limited += 1;
                    let len = target.len();
                    for i in 0..room {
                        target[i] = target[i * len / room];
                    }
                    target.truncate(room);
                }
                ensure!(*remaining >= take, "轨迹与生命周期总采样超过 100 万点");
                *remaining -= take;
                for i in 0..take {
                    let mut p = all[if take == 1 {
                        all.len() / 2
                    } else {
                        i * (all.len() - 1) / (take - 1)
                    }];
                    if age > 0 {
                        p.dust.role = Role::After;
                        if p.dust.kind.dust() {
                            p.dust.scale = (p.dust.scale * fade * 0.8).max(0.01);
                        }
                    }
                    let local = sub(p.position, offset(now));
                    ensure!(
                        local
                            .iter()
                            .chain(&p.position)
                            .all(|v| v.abs() <= 30_000_000.),
                        "轨迹超出世界范围"
                    );
                    p.position = local;
                    target.push(p);
                }
            }
        }
        self.path = Some(path);
        Ok(())
    }
}
impl super::Effect {
    pub fn path_limits(&self, id: &str) -> Option<u32> {
        Some(
            self.emitters
                .iter()
                .find(|e| e.id == id)?
                .path
                .as_ref()?
                .limited,
        )
    }
}

#[cfg(test)]
mod adaptive_tests {
    use super::*;
    #[test]
    fn straight_lines_thin_but_corners_edges_and_tint_transitions_survive() {
        let mut s = Settings {
            adaptive: true,
            spacing: 0.1,
            gap_factor: 3.,
            tolerance: 0.015,
            density: [1.; 3],
            sizes: [1.; 3],
            colors: [[0.5; 3]; 3],
            ..Default::default()
        };
        let mut line: Vec<_> = (0..=12)
            .map(|i| Section {
                center: [i as f64 * 0.1, 0., 0.],
                width: 0.1,
                side: [0., 1., 0.],
                u: i as f64 / 12.,
            })
            .collect();
        let kept: Vec<_> = s
            .retain_sections(&line)
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.then_some(i))
            .collect();
        assert_eq!(kept, [0, 3, 6, 9, 12]);
        line[4].center[1] = 0.05;
        assert!(s.retain_sections(&line)[4]);
        line[4].center[1] = 0.;
        line[4].width = 0.3;
        assert!(s.retain_sections(&line)[4]);
        line[4].width = 0.1;
        s.gap_factor = 4.;
        assert!(!s.retain_sections(&line)[6]);
        s.colors[1] = [1.; 3];
        assert!(s.retain_sections(&line)[6]);
        s.adaptive = false;
        assert!(s.retain_sections(&line).into_iter().all(|v| v));
    }
}
