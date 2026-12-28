use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
type V = [f64; 3];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Camera {
    pub name: String,
    pub eye: V,
    pub target: V,
    pub fov: f64,
    pub weight: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_eye: Option<V>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_target: Option<V>,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            name: "正面".into(),
            eye: [0., 3.22, 8.],
            target: [0., 3.15, 0.],
            fov: 77.,
            weight: 1.,
            end_eye: None,
            end_target: None,
        }
    }
}
pub fn standard_cameras() -> Vec<Camera> {
    [
        ("正面", [0., 3.22, 8.]),
        ("侧面", [-14., 3.22, 0.]),
        ("近景", [0., 3.62, 6.]),
        ("俯视", [0., 19.62, 0.]),
    ]
    .into_iter()
    .map(|(name, eye)| Camera {
        name: name.into(),
        eye,
        ..Camera::default()
    })
    .collect()
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mix(a: V, b: V, x: f64) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * x)
}
fn cross([a, b, c]: V, [x, y, z]: V) -> V {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(v: V) -> V {
    let n = dot(v, v).sqrt();
    v.map(|x| x / n)
}
#[derive(Clone, Copy)]
pub(super) struct Projection {
    eye: V,
    f: V,
    r: V,
    u: V,
    pub focal: f64,
}
impl Projection {
    pub fn project(&self, p: V) -> Option<V> {
        let v = sub(p, self.eye);
        let depth = dot(v, self.f);
        if !depth.is_finite() || depth < 0.05 {
            return None;
        }
        let k = self.focal / depth;
        Some([
            639.5 + dot(v, self.r) * k,
            359.5 - dot(v, self.u) * k,
            depth,
        ])
    }
}
impl Camera {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 48
                && (20.0..=120.).contains(&self.fov)
                && (0.0..=10.).contains(&self.weight),
            "机位需有名称，垂直视角 20–120°，权重 0–10"
        );
        let eye = self.end_eye.unwrap_or(self.eye);
        let target = self.end_target.unwrap_or(self.target);
        ensure!(
            [self.eye, eye, self.target, target]
                .into_iter()
                .flatten()
                .all(|x| x.abs() <= 30_000_000.),
            "参考机位超出世界范围"
        );
        let a = sub(self.target, self.eye);
        let b = sub(target, eye);
        let v = sub(b, a);
        let closest = mix(a, b, (-dot(a, v) / dot(v, v).max(1e-14)).clamp(0., 1.));
        ensure!(dot(closest, closest) > 1e-8, "机位在运动中与观察点重合");
        Ok(())
    }
    pub(super) fn at(&self, tick: u32, duration: u32) -> Projection {
        let x = (tick as f64 / duration.saturating_sub(1).max(1) as f64).min(1.);
        let eye = mix(self.eye, self.end_eye.unwrap_or(self.eye), x);
        let f = unit(sub(
            mix(self.target, self.end_target.unwrap_or(self.target), x),
            eye,
        ));
        let r = unit(cross(
            f,
            if f[1].abs() > 0.999999 {
                [0., 0., -1.]
            } else {
                [0., 1., 0.]
            },
        ));
        Projection {
            eye,
            f,
            r,
            u: cross(r, f),
            focal: 360. / (self.fov.to_radians() / 2.).tan(),
        }
    }
    /// Pixel centre and optical depth. Off-frame points retain their coordinates.
    pub fn project(&self, point: V, tick: u32, duration: u32) -> Option<V> {
        self.at(tick, duration).project(point)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centres_and_near_plane() {
        for c in standard_cameras() {
            let [x, y, _] = c.project(c.target, 0, 1).unwrap();
            assert!((x - 639.5).abs() + (y - 359.5).abs() < 1e-6);
            assert!(c.project(c.eye, 0, 1).is_none());
        }
        let mut c = Camera {
            target: [0.; 3],
            eye: [0., 0., 4.],
            end_eye: Some([0., 0., 8.]),
            ..Default::default()
        };
        assert!(
            (c.project([1., 0., 0.], 0, 5).unwrap()[0]
                - 639.5
                - 2. * (c.project([1., 0., 0.], 4, 5).unwrap()[0] - 639.5))
                .abs()
                < 1e-6
        );
        c.end_eye = Some([0., 0., -8.]);
        assert!(c.validate().is_err());
    }
}
