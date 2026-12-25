//! A bicubic patch with persistent material coordinates. Only a deliberate
//! change of the reference net, layout or point count changes the UV table.
pub use super::animation::Easing;
use super::{
    Effect, Vec3,
    array::{cross, dot},
    geometry::{check_pos, distance, lerp},
    pattern,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::array::from_fn;

pub type Net = [Vec3; 16];
pub const MAX_SITES: usize = 4096;
pub const MAX_KEYS: usize = 128;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Area,
    Grid,
    Border,
    Mixed,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    /// Four rows from base to tip, each running left to right.
    pub net: Net,
    #[serde(default)]
    pub easing: Easing,
    #[serde(default)]
    pub spread: Vec3,
    #[serde(default)]
    pub wind: Vec3,
    /// Local residuals only for explicitly captured point clouds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<Vec3>,
}
impl Key {
    pub fn new(tick: u32, net: Net) -> Self {
        Self {
            tick,
            net,
            easing: Easing::Smooth,
            spread: [0.; 3],
            wind: [0.; 3],
            offsets: vec![],
        }
    }
    fn residual(&self, index: usize) -> Vec3 {
        self.offsets.get(index).copied().unwrap_or_default()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paint: Vec<super::ink::Layer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weights: Option<[f64; 16]>,
    pub count: usize,
    pub layout: Layout,
    pub reference: Net,
    pub keys: Vec<Key>,
    #[serde(default)]
    pub seed: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<Vec3>,
}

fn basis(t: f64) -> [f64; 4] {
    let s = 1. - t;
    [s * s * s, 3. * t * s * s, 3. * s * t * t, t * t * t]
}
fn weights([u, v]: [f64; 2]) -> [f64; 16] {
    let (a, b) = (basis(u), basis(v));
    from_fn(|i| a[i % 4] * b[i / 4])
}
fn evaluate(net: &Net, w: &[f64; 16]) -> Vec3 {
    let mut p = [0.; 3];
    for (q, k) in net.iter().zip(w) {
        for j in 0..3 {
            p[j] += q[j] * k;
        }
    }
    p
}
pub fn patch(net: &Net, uv: [f64; 2]) -> Vec3 {
    evaluate(net, &weights(uv))
}
fn diff(a: Vec3, b: Vec3) -> Vec3 {
    from_fn(|j| a[j] - b[j])
}
fn triangle(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let n = cross(diff(b, a), diff(c, a));
    dot(n, n).sqrt() * 0.5
}

/// Invert an unnormalised cumulative table, interpolating inside its cell.
fn quantile(cdf: &[f64], t: f64) -> (usize, f64) {
    let goal = t * cdf[cdf.len() - 1];
    let i = cdf.partition_point(|&v| v <= goal).min(cdf.len() - 1);
    let start = if i == 0 { 0. } else { cdf[i - 1] };
    let fraction = if cdf[i] > start {
        (goal - start) / (cdf[i] - start)
    } else {
        0.
    };
    (i, fraction.clamp(0., 1.))
}
fn boundary(t: f64) -> [f64; 2] {
    match t.floor() as usize {
        0 => [t, 0.],
        1 => [1., t - 1.],
        2 => [3. - t, 1.],
        _ => [0., 4. - t],
    }
}
pub(super) fn coordinates(net: &Net, count: usize, layout: Layout) -> Result<Vec<[f64; 2]>> {
    let mut uv = Vec::with_capacity(count);
    if layout == Layout::Grid {
        let rows = (count as f64).sqrt().round() as usize;
        for row in 0..rows {
            let cols = count / rows + usize::from(row < count % rows);
            for col in 0..cols {
                uv.push([
                    (col as f64 + 0.5) / cols as f64,
                    (row as f64 + 0.5) / rows as f64,
                ]);
            }
        }
        return Ok(uv);
    }
    let edges = match layout {
        Layout::Border => count,
        Layout::Mixed => count * 7 / 10,
        _ => 0,
    };
    let area = count - edges;
    if area > 0 {
        // Integrate two triangles per cell. Invert first the marginal V
        // distribution, then conditional U. No tick-dependent random draws.
        const N: usize = 24;
        let n = N as f64;
        let lattice: Vec<_> = (0..(N + 1) * (N + 1))
            .map(|i| patch(net, [(i % (N + 1)) as f64 / n, (i / (N + 1)) as f64 / n]))
            .collect();
        let mut rows = [0.; N];
        let mut cells = [[0.; N]; N];
        let mut total = 0.;
        for j in 0..N {
            let mut row = 0.;
            for (i, cell) in cells[j].iter_mut().enumerate() {
                let k = j * (N + 1) + i;
                let (a, b, c, d) = (
                    lattice[k],
                    lattice[k + 1],
                    lattice[k + N + 1],
                    lattice[k + N + 2],
                );
                row += triangle(a, b, c) + triangle(c, b, d);
                *cell = row;
            }
            total += row;
            rows[j] = total;
        }
        ensure!(
            total > 1e-12,
            "采样参考面面积为零，请恢复到展开帧再重采样，或改用网格"
        );
        for i in 0..area {
            let (y, v) = quantile(&rows, (i as f64 + 0.5) / area as f64);
            let (x, u) = quantile(&cells[y], ((i as f64 + 0.5) * 0.6180339887498949).fract());
            uv.push([(x as f64 + u) / n, (y as f64 + v) / n]);
        }
    }
    if edges > 0 {
        let mut sum = 0.;
        let mut prev = net[0];
        let distances: Vec<_> = (1..=256)
            .map(|i| {
                let p = patch(net, boundary(i as f64 / 64.));
                sum += distance(p, prev);
                prev = p;
                sum
            })
            .collect();
        ensure!(sum > 1e-9, "采样参考面边界已退化");
        for i in 0..edges {
            let (j, f) = quantile(&distances, (i as f64 + 0.5) / edges as f64);
            uv.push(boundary((j as f64 + f) / 64.));
        }
    }
    if layout == Layout::Mixed {
        uv.sort_by(|a, b| a[1].total_cmp(&b[1]));
    }
    Ok(uv)
}
struct Site {
    uv: [f64; 2],
    weights: [f64; 16],
    noise: Vec3,
}
pub struct Surface {
    pub(super) joint: Option<super::rig::Chain>,
    pub settings: Settings,
    ink: super::ink::Stack,
    sites: Vec<Site>,
}
impl Settings {
    pub fn weighted(&self, net: &Net) -> Net {
        match self.weights {
            None => *net,
            Some(w) => from_fn(|i| lerp(self.reference[i], net[i], w[i])),
        }
    }
    pub fn controls(&self, t: u32) -> Net {
        let (a, b, f) = self.segment(t);
        self.weighted(&from_fn(|i| lerp(a.net[i], b.net[i], f)))
    }
    pub fn lower(self, duration: u32) -> Result<Surface> {
        ensure!(
            (1..=MAX_SITES).contains(&self.count),
            "每张曲面需要 1–4096 个点"
        );
        ensure!(
            (1..=MAX_KEYS).contains(&self.keys.len()),
            "形变帧需要 1–128 帧"
        );
        ensure!(
            self.tip
                .is_none_or(|c| c.into_iter().all(|x| (0.0..=1.0).contains(&x))),
            "尖端颜色越界"
        );
        ensure!(
            self.weights
                .is_none_or(|w| w.into_iter().all(|v| (0.0..=1.).contains(&v))),
            "形变权重须为 0–1"
        );
        for p in self.reference {
            check_pos(p)?;
        }
        for (i, k) in self.keys.iter().enumerate() {
            ensure!(
                k.tick < duration && (i == 0 || k.tick > self.keys[i - 1].tick),
                "形变帧须递增、唯一且在时间轴内"
            );
            ensure!(
                k.offsets.is_empty() || k.offsets.len() == self.count,
                "点云目标已绑定采样点数，请先解除对应"
            );
            ensure!(
                k.spread.iter().all(|&x| (0.0..=1e6).contains(&x)),
                "散开半径超出范围"
            );
            check_pos(k.wind)?;
            for &p in k.net.iter().chain(&k.offsets) {
                check_pos(p)?;
            }
        }
        let base = super::ink::base_count(&self.paint, self.count, duration)?;
        ensure!(
            base == self.count || self.keys.iter().all(|k| k.offsets.is_empty()),
            "描线会重新布点，请先解除点云对应"
        );
        let mut uv = coordinates(&self.reference, base, self.layout)?;
        let ink = super::ink::Stack::build(&self.reference, &self.paint, &mut uv)?;
        let sites = uv
            .into_iter()
            .zip(pattern::cloud(self.count as u32, self.seed.into()))
            .map(|(uv, noise)| Site {
                uv,
                noise,
                weights: weights(uv),
            })
            .collect();
        Ok(Surface {
            ink,
            joint: None,
            settings: self,
            sites,
        })
    }
    fn segment(&self, t: u32) -> (&Key, &Key, f64) {
        let n = self.keys.partition_point(|k| k.tick <= t);
        let a = &self.keys[n.saturating_sub(1)];
        let b = self.keys.get(n).unwrap_or(a);
        let f = if a.tick == b.tick {
            0.
        } else {
            a.easing
                .factor(f64::from(t - a.tick) / f64::from(b.tick - a.tick))
        };
        (a, b, f)
    }
    /// Insert exactly the pose visible at the playhead, including captured residuals.
    pub fn pose(&self, t: u32) -> Key {
        let (a, b, f) = self.segment(t);
        if f == 0. {
            return Key {
                tick: t,
                ..a.clone()
            };
        }
        let offsets = if a.offsets.is_empty() && b.offsets.is_empty() {
            vec![]
        } else {
            (0..self.count)
                .map(|i| lerp(a.residual(i), b.residual(i), f))
                .collect()
        };
        Key {
            tick: t,
            net: from_fn(|i| lerp(a.net[i], b.net[i], f)),
            easing: a.easing,
            wind: lerp(a.wind, b.wind, f),
            spread: lerp(a.spread, b.spread, f),
            offsets,
        }
    }
    pub fn set(&mut self, key: Key) {
        match self.keys.binary_search_by_key(&key.tick, |k| k.tick) {
            Ok(i) => self.keys[i] = key,
            Err(i) => self.keys.insert(i, key),
        }
    }
}
impl Surface {
    pub fn controls(&self, t: u32) -> Net {
        let mut net = self.settings.controls(t);
        if let Some(chain) = &self.joint {
            let mut parent = chain.last().unwrap().1.controls(t);
            for i in (1..chain.len()).rev() {
                let mut child = chain[i - 1].1.controls(t);
                chain[i].0.bind(&mut child, &parent);
                parent = child;
            }
            chain[0].0.bind(&mut net, &parent);
        }
        net
    }
    pub fn influence(&self, index: usize) -> f64 {
        self.settings.weights.map_or(1., |w| {
            self.sites[index]
                .weights
                .iter()
                .zip(w)
                .map(|(b, x)| b * x)
                .sum::<f64>()
                .clamp(0., 1.)
        })
    }
    pub fn uv(&self, index: usize) -> [f64; 2] {
        self.sites[index].uv
    }
    pub fn color(&self, index: usize, base: Vec3) -> Vec3 {
        self.settings
            .tip
            .map_or(base, |tip| lerp(base, tip, self.uv(index)[1]))
    }
    pub fn uv_at(&self, t: u32, index: usize) -> [f64; 2] {
        self.ink
            .moving(&self.settings.paint, t, index)
            .map_or(self.uv(index), |q| q.0)
    }
    pub(super) fn contrast(&self, t: u32, index: usize, base: Vec3, slot: usize) -> f64 {
        self.ink.contrast(
            &self.settings.paint,
            t,
            index,
            self.tint_at(t, index, base),
            slot,
        )
    }
    fn tint_at(&self, t: u32, index: usize, base: Vec3) -> Vec3 {
        self.settings
            .tip
            .map_or(base, |tip| lerp(base, tip, self.uv_at(t, index)[1]))
    }
    pub fn color_at(&self, t: u32, index: usize, base: Vec3) -> Vec3 {
        self.ink
            .color(&self.settings.paint, t, index, self.tint_at(t, index, base))
    }
    pub fn coverage(&self, slot: usize) -> Option<super::ink::Coverage> {
        Some(self.ink.coverage(slot, self.settings.paint.get(slot)?))
    }
    fn position(site: &Site, p: Vec3, spread: Vec3, wind: Vec3, offset: Vec3) -> Vec3 {
        // A coherent push with individual speeds and a bounded transverse flutter.
        // The phase depends only on the keyed wind distance, so reverse scrubbing
        // and inserting a pose preserve all sample positions.
        let speed = 1. + 0.28 * site.noise[0];
        let length = dot(wind, wind).sqrt();
        let flutter = if length == 0. {
            0.
        } else {
            0.24 * length.min(1.) * libm::sin(length * 2.5 + site.noise[2] * 4.)
        };
        from_fn(|j| {
            p[j] + site.noise[j] * spread[j]
                + wind[j] * speed
                + flutter * site.noise[(j + 1) % 3]
                + offset[j]
        })
    }
    /// A material sample has a persistent noise seed independent of display density.
    pub(super) fn material(&self, t: u32, uv: [f64; 2], seed: u64) -> Vec3 {
        let mut rng = pattern::random(seed);
        let site = Site {
            uv,
            weights: weights(uv),
            noise: from_fn(|_| rng() * 2. - 1.),
        };
        let (a, b, f) = self.settings.segment(t);
        let w = self.settings.weights.map_or(1., |w| {
            site.weights
                .iter()
                .zip(w)
                .map(|(b, x)| b * x)
                .sum::<f64>()
                .clamp(0., 1.)
        });
        // Captured point clouds only have discrete residuals. Keep the nearest
        // material neighbour, never follow a moving highlight.
        let offset = if a.offsets.is_empty() && b.offsets.is_empty() {
            [0.; 3]
        } else {
            let i = self
                .sites
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let gap = |s: &Site| (s.uv[0] - uv[0]).powi(2) + (s.uv[1] - uv[1]).powi(2);
                    gap(a).total_cmp(&gap(b))
                })
                .unwrap()
                .0;
            lerp(a.residual(i), b.residual(i), f).map(|x| x * w)
        };
        Self::position(
            &site,
            patch(&self.controls(t), uv),
            lerp(a.spread, b.spread, f).map(|x| x * w),
            lerp(a.wind, b.wind, f).map(|x| x * w),
            offset,
        )
    }
    pub fn point(&self, t: u32, index: usize) -> Vec3 {
        let fixed = &self.sites[index];
        let moving = self
            .ink
            .moving(&self.settings.paint, t, index)
            .map(|(uv, _, _)| Site {
                uv,
                weights: weights(uv),
                noise: fixed.noise,
            });
        let site = moving.as_ref().unwrap_or(fixed);
        let (a, b, f) = self.settings.segment(t);
        let p = if self.joint.is_some() || self.settings.weights.is_some() {
            evaluate(&self.controls(t), &site.weights)
        } else if f == 0. {
            evaluate(&a.net, &site.weights)
        } else {
            lerp(
                evaluate(&a.net, &site.weights),
                evaluate(&b.net, &site.weights),
                f,
            )
        };
        let w = self.settings.weights.map_or(1., |w| {
            site.weights
                .iter()
                .zip(w)
                .map(|(b, x)| b * x)
                .sum::<f64>()
                .clamp(0., 1.)
        });
        Self::position(
            site,
            p,
            lerp(a.spread, b.spread, f).map(|x| x * w),
            lerp(a.wind, b.wind, f).map(|x| x * w),
            lerp(a.residual(index), b.residual(index), f).map(|x| x * w),
        )
    }
    /// Bake an independent target in layer-local coordinates. Stable bisection
    /// pairs equal-size sets one-to-one in O(n log n), without a dense cost matrix.
    pub fn capture(&self, t: u32, target: &[Vec3], spatial: bool) -> Result<Key> {
        ensure!(
            target.len() == self.settings.count,
            "目标图层当前帧须恰好有 {} 个发射点",
            self.settings.count
        );
        for &p in target {
            check_pos(p)?;
        }
        ensure!(
            self.joint.is_none()
                && self.settings.weights.is_none()
                && self.settings.paint.iter().all(|l| l.samples == 0),
            "捕获点云前请先解除权重、接缝和描线"
        );
        let mut pose = self.settings.pose(t);
        let here: Vec<_> = (0..target.len()).map(|i| self.point(t, i)).collect();
        let mut index: Vec<_> = (0..target.len()).collect();
        let mut order = index.clone();
        if spatial {
            pair(&here, target, &mut index, &mut order);
        }
        let mut offsets = vec![[0.; 3]; target.len()];
        for (i, j) in index.into_iter().zip(order) {
            let base = Self::position(
                &self.sites[i],
                evaluate(&pose.net, &self.sites[i].weights),
                pose.spread,
                pose.wind,
                [0.; 3],
            );
            offsets[i] = diff(target[j], base);
            check_pos(offsets[i])?;
        }
        pose.offsets = offsets;
        Ok(pose)
    }
}
fn pair(a: &[Vec3], b: &[Vec3], ia: &mut [usize], ib: &mut [usize]) {
    if ia.len() < 2 {
        return;
    }
    let span = |p: &[Vec3], idx: &[usize], axis: usize| {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for &i in idx {
            lo = lo.min(p[i][axis]);
            hi = hi.max(p[i][axis]);
        }
        hi - lo
    };
    let width = |j| span(a, ia, j) + span(b, ib, j);
    let axis = (0..3)
        .max_by(|&j, &k| width(j).total_cmp(&width(k)))
        .unwrap();
    let mid = ia.len() / 2;
    for (p, idx) in [(a, &mut *ia), (b, &mut *ib)] {
        idx.select_nth_unstable_by(mid, |&j, &k| {
            p[j][axis].total_cmp(&p[k][axis]).then(j.cmp(&k))
        });
    }
    let (al, ar) = ia.split_at_mut(mid);
    let (bl, br) = ib.split_at_mut(mid);
    pair(a, b, al, bl);
    pair(a, b, ar, br);
}
impl Effect {
    pub fn surface(&self, id: &str) -> Option<&Surface> {
        self.emitters
            .iter()
            .find(|e| e.id == id)?
            .geometry
            .surface
            .as_deref()
    }
}

/// Starting nets for the sculpt tool and the flower study.
#[derive(Clone, Copy)]
pub enum Form {
    Plane,
    Petal,
    Bud,
    Wave,
}
impl Form {
    pub const ALL: [Form; 4] = [Self::Plane, Self::Petal, Self::Bud, Self::Wave];
    pub fn title(self) -> &'static str {
        match self {
            Self::Plane => "平面",
            Self::Petal => "花瓣",
            Self::Bud => "含苞",
            Self::Wave => "波面",
        }
    }
    pub fn net(self) -> Net {
        from_fn(|i| {
            let row = i / 4;
            let x = (i % 4) as f64 / 1.5 - 1.;
            let z = row as f64 / 1.5 - 1.;
            let edge = if x.abs() > 0.9 { 1. } else { -0.3 };
            match self {
                Self::Plane => [x * 1.6, 0., z * 1.6],
                Self::Wave => [x * 1.6, [0., 1.6, -1.6, 0.][row] + 0.6 * x * z, z * 1.6],
                Self::Petal => [
                    x * [0.07, 1.06, 1.52, 0.035][row],
                    [0., -0.27, 0.18, 0.92][row] + edge * [0., 0.26, 0.51, 0.][row],
                    [0.16, 1., 2.56, 3.42][row],
                ],
                Self::Bud => [
                    x * [0.07, 0.47, 0.64, 0.035][row],
                    [0., 0.58, 1.7, 2.12][row],
                    [0.16, 0.88, 0.99, 0.13][row] - edge * [0., 0.12, 0.17, 0.][row],
                ],
            }
        })
    }
}
