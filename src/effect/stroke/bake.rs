//! One stable material sample table. A tick changes the selected subset, never
//! the arc coordinate of an existing mark. The pen tip is a separate identity.
use super::{
    Path, Stroke, Style, TAU, Vec3, Wind, Write, add, between, bound, lerp, mul, path::Anchor,
    scalar, sub,
};
use crate::effect::{ParticleIR, Sampling, Selection, geometry::Sample, pattern, skeleton};
use anyhow::{Result, ensure};

pub(in crate::effect) const STRIDE: u32 = 16_384;

pub(super) struct Material {
    pub(super) s: f64,
    rank: usize,
    pub(super) pin: bool,
    pub(super) enabled: bool,
    grain: f64,
    offset: Vec3,
}

pub(in crate::effect) struct Baked {
    pub(in crate::effect) refine: Option<Box<super::Refine>>,
    pub(super) samples: Vec<Material>,
    pub ids: Vec<u32>,
    pub(super) path: Path,
    pub(super) flex: Option<super::flex::Field>,
    pub(super) frames: Vec<skeleton::Frame>,
    phases: Vec<f64>,
    pub(super) style: Style,
    pub(super) write: Write,
    pub(super) wind: Wind,
    pub(super) closed: bool,
    pub(super) temporal: super::Temporal,
}

impl Stroke {
    pub(in crate::effect) fn bake(self, seed: u64, duration: u32) -> Result<(Baked, Vec<Sample>)> {
        self.validate(duration)?;
        let tip = if self.write.duration == 0 {
            0
        } else {
            self.write.tip
        };
        let path = Path::new(&self);
        ensure!(path.length > 1e-8, "笔触长度为零");
        let anchors = path.samples(&self, self.count - tip)?;
        let mut base = Vec::new();
        let mut samples = Vec::new();
        let mut ids = Vec::new();
        // Quantized arc addresses separate the contour, fill and moving nib.
        // Avoid colliding point addresses for coincident protected positions.
        let mut occupied = vec![false; STRIDE as usize];
        for Anchor {
            arc: s,
            position,
            rank,
            pin,
            fill,
        } in anchors
        {
            let (start, len) = if fill { (8192, 8176) } else { (0, 8192) };
            let slot = (s * ((len - 1) as f64)).round() as usize;
            let id = (0..len)
                .flat_map(|j| [slot + j, slot.wrapping_sub(j)])
                .find(|i| *i < len && !occupied[start + *i])
                .unwrap()
                + start;
            occupied[id] = true;
            let mut random = pattern::random(seed ^ (id as u64).wrapping_mul(0x9e3779b97f4a7c15));
            let density = scalar(&self.style.density, s, 1.);
            let enabled = density > 0. && (pin || random() < density);
            let mut offset = [0.; 3];
            let mut edge = 0.;
            if !fill && !pin {
                let (u, v) = path.frame(s, self.normal, self.closed);
                let (sin, cos) = libm::sincos(self.style.twist.to_radians() * s);
                let lateral = add(mul(u, cos), mul(v, sin));
                let width = scalar(&self.style.width, s, 0.);
                // Alternate edges and centerline, reserving silhouette sites.
                let across = match rank % 5 {
                    0 => 0.,
                    1 => 1.,
                    2 => -1.,
                    _ => 2. * random() - 1.,
                };
                edge = across.abs();
                offset = mul(lateral, 0.5 * width * across);
            }
            if !pin {
                offset = add(
                    offset,
                    std::array::from_fn(|_| (random() * 2. - 1.) * self.style.scatter),
                );
            }
            let grain = scalar(&self.style.grain, s, 1.) * (1. - 0.86 * self.style.feather * edge);
            samples.push(Material {
                s,
                rank,
                pin,
                enabled,
                grain,
                offset: [0.; 3],
            });
            base.push(Sample {
                base: add(position, offset),
                radial: [0.; 3],
                color: between(&self.style.colors, s, lerp),
            });
            ids.push(id as u32);
        }
        let mut phases: Vec<_> = samples
            .iter()
            .filter(|m| m.enabled)
            .map(|m| self.write.direction.phase(m.s))
            .collect();
        phases.sort_unstable_by(f64::total_cmp);
        for i in 0..tip {
            let s = self.write.direction.arc(0., i);
            // The first nib follows the exact arc. Other tips loosen around it.
            let angle = i as f64 * TAU * 0.38196601125;
            let (sin, cos) = libm::sincos(angle);
            let spread = if i == 0 {
                0.
            } else {
                0.045 + self.style.scatter
            };
            let offset = mul([cos, sin, 0.], spread);
            samples.push(Material {
                s,
                rank: i,
                pin: true,
                enabled: true,
                grain: 1.,
                offset,
            });
            base.push(Sample {
                base: path.at(s),
                radial: [0.; 3],
                color: between(&self.style.colors, s, lerp),
            });
            ids.push(STRIDE - 1 - i as u32);
        }
        let frames = if let Some(rig) = &self.rig {
            let points: Vec<_> = base.iter().map(|p| p.base).collect();
            bound(rig, &points).bake(duration)
        } else {
            vec![]
        };
        Ok((
            Baked {
                refine: None,
                samples,
                ids,
                flex: self
                    .flex
                    .as_ref()
                    .map(|f| super::flex::Field::new(f, &path, 0..duration))
                    .transpose()?,
                path,
                frames,
                phases,
                style: self.style,
                write: Write { tip, ..self.write },
                wind: self.wind,
                closed: self.closed,
                temporal: self.temporal,
            },
            base,
        ))
    }
}

impl Baked {
    fn body(&self) -> usize {
        self.samples.len() - self.write.tip
    }
    pub(super) fn arc(&self, t: u32, index: usize) -> f64 {
        if index >= self.body() {
            self.write
                .direction
                .arc(self.write.progress(t), index - self.body())
        } else {
            self.samples[index].s
        }
    }
    // Pin the moving nib, authored anchors and the material closest to
    // each sharp tangent change. Filled interiors are never corner anchors.
    pub(in crate::effect) fn cadence_marks(&self) -> Vec<(f64, bool, usize)> {
        let mut marks: Vec<_> = self.samples.iter().map(|p| (p.s, p.pin, p.rank)).collect();
        for s in self.path.corners() {
            if let Some((i, _)) = self
                .samples
                .iter()
                .enumerate()
                .filter(|(i, p)| self.ids[*i] < 8192 && p.enabled)
                .min_by_key(|(_, p)| ((s - p.s).abs() * 1e9).round() as u64)
            {
                marks[i].1 = true;
            }
        }
        marks
    }
    // Closed strokes store the seam once at arc 0. A partial reveal or a dry
    // end of the stroke must not gain a chord back to that first sample.
    pub(in crate::effect) fn cadence_closed(
        &self,
        t: u32,
        reveal: f64,
        first: f64,
        last: f64,
    ) -> bool {
        self.closed
            && first == 0.
            && reveal >= 1.
            && self.write.progress(t) >= 1.
            && self.write.alpha(t) > 0.
            && !self.temporal.blank(0.)
            && !self.temporal.gaps.iter().any(|&[_, end]| end >= last)
            && !self
                .style
                .density
                .iter()
                .any(|&(s, d)| s >= last && d == 0.)
            && !(self.temporal.preserve_gaps
                && self.samples[..self.body()]
                    .iter()
                    .zip(&self.ids)
                    .any(|(m, &id)| id < 8192 && m.s > last && !m.enabled))
    }
    pub fn selection(&self, t: u32, sampling: &Sampling, copies: usize, visual: bool) -> Selection {
        // A gap masks visible material. It cannot retime a detached stream
        // launched from this stroke, even when the two share a point number.
        let blank = |s| {
            visual && (self.temporal.blank(s) || self.closed && s == 0. && self.temporal.blank(1.))
        };
        if self.write.alpha(t) == 0. {
            return sampling.select(t, 0, copies);
        }
        let f = self.write.progress(t);
        let mut order: Vec<_> = self.samples[..self.body()]
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.enabled && !blank(p.s) && self.write.direction.phase(p.s) <= f + 1e-9
            })
            .map(|(j, _)| j)
            .collect();
        let tips = if f < 1. { self.write.tip } else { 0 };
        order.extend((self.body()..self.body() + tips).filter(|&j| !blank(self.arc(t, j))));
        let mut selection = sampling.select(t, order.len(), copies);
        if selection.available < order.len() {
            // Keep the newest endpoint, then the adaptive subdivision hierarchy.
            let head = order
                .iter()
                .copied()
                .filter(|&j| j < self.body())
                .max_by(|&a, &b| {
                    self.write
                        .direction
                        .phase(self.samples[a].s)
                        .total_cmp(&self.write.direction.phase(self.samples[b].s))
                });
            order.sort_by_key(|&i| {
                let m = &self.samples[i];
                if i >= self.body() {
                    (1, m.rank)
                } else if Some(i) == head {
                    (0, 0)
                } else if m.pin {
                    (2, m.rank)
                } else {
                    (3, m.rank)
                }
            });
            order.truncate(selection.available);
        }
        // The generic reveal track is stacked on top of the pen clock.
        if sampling.reveal.at(t) < 1. {
            order.sort_by(|&a, &b| {
                self.write
                    .direction
                    .phase(self.arc(t, a))
                    .total_cmp(&self.write.direction.phase(self.arc(t, b)))
            });
        }
        selection.material = order;
        selection
    }
    pub fn point(&self, t: u32, index: usize, base: &[Sample]) -> Vec3 {
        self.evaluate(t, index, base, self.arc(t, index), index < self.body())
    }
    pub(in crate::effect) fn point_at(
        &self,
        t: u32,
        index: usize,
        base: &[Sample],
        s: f64,
    ) -> Vec3 {
        self.evaluate(t, index, base, s, false)
    }
    // Exclude authored gaps even when an entire hole falls between sampled dots.
    pub(in crate::effect) fn connects(&self, a: f64, b: f64) -> bool {
        !self.temporal.gaps.iter().any(|&[lo, hi]| a < hi && b > lo)
            && !self
                .style
                .density
                .iter()
                .any(|&(s, d)| s > a && s < b && d == 0.)
            && !(self.temporal.preserve_gaps
                && self.samples[..self.body()]
                    .iter()
                    .zip(&self.ids)
                    .any(|(m, &id)| id < 8192 && m.s > a && m.s < b && !m.enabled))
    }
    fn evaluate(&self, t: u32, index: usize, base: &[Sample], s: f64, material: bool) -> Vec3 {
        let frame = self.frames.get(t as usize);
        let at = if material {
            frame.map_or(base[index].base, |r| r.dots[index])
        } else {
            let mut p = add(self.path.at(s), self.samples[index].offset);
            if let Some(row) = frame {
                // Skinning offsets from the two bracketing bind samples also
                // drive a moving nib without baking another rig for every tick.
                let delta = |j: usize| sub(row.dots[j], base[j].base);
                let mut left = None;
                let mut right = None;
                for (j, m) in self.samples[..self.body()].iter().enumerate() {
                    if m.s <= s && left.is_none_or(|k: usize| m.s > self.samples[k].s) {
                        left = Some(j)
                    }
                    if m.s > s && right.is_none_or(|k: usize| m.s < self.samples[k].s) {
                        right = Some(j)
                    }
                }
                let shift = match (left, right) {
                    (Some(a), Some(b)) => lerp(
                        delta(a),
                        delta(b),
                        (s - self.samples[a].s) / (self.samples[b].s - self.samples[a].s),
                    ),
                    (Some(a), None) | (None, Some(a)) => delta(a),
                    _ => [0.; 3],
                };
                p = add(p, shift);
            }
            p
        };
        self.pose(at, s, t)
    }
    pub fn appearance(&self, t: u32, index: usize, dust: &mut ParticleIR) -> bool {
        self.appearance_at(t, index, dust, None)
    }
    pub(in crate::effect) fn appearance_at(
        &self,
        t: u32,
        index: usize,
        dust: &mut ParticleIR,
        arc: Option<f64>,
    ) -> bool {
        let m = &self.samples[index];
        let s = arc.unwrap_or_else(|| self.arc(t, index));
        if let Some(r) = self.refine.as_ref().and_then(|r| r.sample()) {
            dust.scale *= r.factor(t, s, self.closed);
        }
        self.paint(t, index, s, dust);
        m.pin
    }
    pub(super) fn paint(&self, t: u32, index: usize, s: f64, dust: &mut ParticleIR) {
        let m = &self.samples[index];
        let tip = index >= self.body();
        if let Some(color) = between(&self.style.colors, s, lerp) {
            dust.color = color
        }
        let mut grain = if tip {
            scalar(&self.style.grain, s, 1.)
        } else {
            m.grain
        };
        if self.write.glow > 0.
            && self.write.duration != 0
            && t < self.write.start + self.write.duration
        {
            let mut head = self.write.progress(t);
            if self.write.tip == 0 {
                let n = self.phases.partition_point(|v| *v <= head + 1e-9);
                if n != 0 {
                    head = self.phases[n - 1];
                }
            }
            let age = head - self.write.direction.phase(s);
            let k = self.write.glow * (1. - age / 0.1).clamp(0., 1.);
            dust.color = lerp(dust.color, [1., 0.96, 0.78], k);
            grain *= 1. + k;
        }
        dust.scale = (dust.scale * grain * self.write.alpha(t)).clamp(0.01, 4.);
    }
}
