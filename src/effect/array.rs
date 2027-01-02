//! Map one editable motif into local XZ copies before applying the layer transform.
use super::{Fixed, Transform, Vec3};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::f64::consts::TAU;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Modifier {
    Radial { settings: Radial },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Radial {
    copies: Fixed<u32>,
    distance: Fixed<f64>,
    phase_deg: Fixed<f64>,
    turns: Fixed<f64>,
}

#[derive(Clone, Copy, Debug)]
pub struct LayerMap {
    axes: [Vec3; 3],
    origin: Vec3,
}
pub(super) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}
pub(super) fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
impl LayerMap {
    pub(super) fn basis(axes: [Vec3; 3]) -> Self {
        Self {
            axes,
            origin: [0.; 3],
        }
    }
    pub(super) fn identity() -> Self {
        Self {
            origin: [0.; 3],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        }
    }
    pub fn vector(&self, [x, y, z]: Vec3) -> Vec3 {
        let [a, b, c] = self.axes;
        std::array::from_fn(|i| x * a[i] + y * b[i] + z * c[i])
    }
    pub fn point(&self, p: Vec3) -> Vec3 {
        let v = self.vector(p);
        std::array::from_fn(|i| self.origin[i] + v[i])
    }
    pub(super) fn compose(&self, inner: Self) -> Self {
        Self {
            origin: self.point(inner.origin),
            axes: inner.axes.map(|v| self.vector(v)),
        }
    }
    pub fn shift(mut self, delta: Vec3) -> Self {
        self.origin = std::array::from_fn(|i| self.origin[i] + delta[i]);
        self
    }
    pub fn local(&self, p: Vec3) -> Option<Vec3> {
        self.local_vector(std::array::from_fn(|i| p[i] - self.origin[i]))
    }
    pub fn local_vector(&self, q: Vec3) -> Option<Vec3> {
        let [a, b, c] = self.axes;
        let rows = [cross(b, c), cross(c, a), cross(a, b)];
        let d = dot(a, rows[0]);
        // Composed singular transforms can leave a tiny floating-point determinant.
        let norm = self
            .axes
            .map(|axis| axis.into_iter().map(f64::abs).fold(0., f64::max))
            .iter()
            .product::<f64>();
        if d.abs() <= 1e-12 * norm || !d.is_finite() {
            return None;
        }
        Some(rows.map(|row| dot(row, q) / d))
    }
}

pub(super) struct Placement {
    pub(super) ride: Option<super::ride::Binding>,
    pub(super) bound: Vec<(LayerMap, LayerMap)>,
    tf: Transform,
    radial: Option<Radial>,
    duration: u32,
}
impl Placement {
    pub fn new(tf: Transform, mut modifiers: Vec<Modifier>, duration: u32) -> Result<Self> {
        ensure!(modifiers.len() <= 1, "每层只支持一个环形阵列");
        let radial = modifiers
            .pop()
            .map(|Modifier::Radial { settings }| settings);
        if let Some(r) = &radial {
            ensure!((1..=256).contains(&r.copies.r#const), "阵列份数为 1–256");
            ensure!(
                r.distance.r#const.abs() <= 1e6
                    && r.phase_deg.r#const.abs() <= 1e6
                    && r.turns.r#const.abs() <= 16384.,
                "阵列参数超限"
            );
        }
        Ok(Self {
            bound: Vec::new(),
            ride: None,
            tf,
            radial,
            duration,
        })
    }
    pub fn copies(&self) -> u32 {
        self.radial.as_ref().map_or(1, |r| r.copies.r#const)
    }
    pub fn at(&self, tick: u32, (parent, orient): (LayerMap, LayerMap)) -> AtTick<'_> {
        self.at_world(tick, tick, (parent, orient))
    }
    pub fn at_world(
        &self,
        tick: u32,
        world: u32,
        (parent, orient): (LayerMap, LayerMap),
    ) -> AtTick<'_> {
        if let Some(&(base, directions)) = self.bound.get(tick as usize) {
            return AtTick {
                placement: self,
                tick,
                base,
                directions,
            };
        }
        let (base, directions) = self.tf.maps(tick, [0.; 3]);
        let (parent, orient) = if let Some(binding) = &self.ride {
            let (shift, axes) = binding.at(world);
            (parent.compose(axes.shift(shift)), orient.compose(axes))
        } else {
            (parent, orient)
        };
        AtTick {
            placement: self,
            tick,
            base: parent.compose(base),
            directions: orient.compose(directions),
        }
    }
}
impl LayerMap {
    pub(super) fn resized(mut self, k: f64) -> Self {
        self.axes = self.axes.map(|v| v.map(|x| x * k));
        self
    }
    pub fn rotation(angles: Vec3) -> Self {
        let [(sx, cx), (sy, cy), (sz, cz)] = angles.map(|a| libm::sincos(a.to_radians()));
        let rotate = |[x, y, z]: Vec3| {
            let (y, z) = (cx * y - sx * z, sx * y + cx * z);
            let (x, z) = (cy * x + sy * z, -sy * x + cy * z);
            [cz * x - sz * y, sz * x + cz * y, z]
        };
        let axes = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(rotate);
        Self {
            axes,
            origin: [0.; 3],
        }
    }
}
impl Transform {
    pub(super) fn maps(&self, tick: u32, pivot: Vec3) -> (LayerMap, LayerMap) {
        let orientation = LayerMap::rotation(self.rotation_deg.at(tick));
        let rotate = |v| orientation.vector(v);
        let [x, y, z] = self.scale.at(tick);
        let mut base = LayerMap {
            origin: [0.; 3],
            axes: [
                rotate([x, 0., 0.]),
                rotate([0., y, 0.]),
                rotate([0., 0., z]),
            ],
        };
        let rotated = base.vector(pivot);
        let position = self.translation.at(tick);
        base.origin = std::array::from_fn(|i| position[i] + (pivot[i] - rotated[i]));
        (base, orientation)
    }
}
pub(super) struct AtTick<'a> {
    placement: &'a Placement,
    tick: u32,
    base: LayerMap,
    directions: LayerMap,
}
impl AtTick<'_> {
    pub fn map(&self, copy: u32) -> (LayerMap, LayerMap) {
        let Some(r) = &self.placement.radial else {
            return (self.base, self.directions);
        };
        let phase = r.phase_deg.r#const.to_radians()
            + TAU
                * (f64::from(copy) / f64::from(self.placement.copies())
                    + r.turns.r#const * f64::from(self.tick) / f64::from(self.placement.duration));
        let (sin, cos) = libm::sincos(phase);
        let spin = |mut m: LayerMap| {
            let [x, _, z] = m.axes;
            m.axes[0] = std::array::from_fn(|i| x[i] * cos + z[i] * sin);
            m.axes[2] = std::array::from_fn(|i| z[i] * cos - x[i] * sin);
            m
        };
        let mut map = spin(self.base);
        map.origin = map.point([r.distance.r#const, 0., 0.]);
        (map, spin(self.directions))
    }
}
