//! One coordinate convention for material samples. Apply IK / skin first,
//! then the copy, layer, group and effect path exactly once. No LOD input.
use super::{EmitterIR, LayerMap, Parents, Vec3, array::dot};

pub(super) fn world(
    e: &EmitterIR,
    parents: &Parents,
    offsets: &[Vec3],
    copy: u32,
    t: u32,
) -> (LayerMap, LayerMap) {
    WorldFrame::new(e, parents, offsets, t).copy(copy)
}
/// Build parent transforms once even for thousands of shots on this tick.
pub(super) struct WorldFrame<'a> {
    placement: super::array::AtTick<'a>,
    offset: Vec3,
}
impl<'a> WorldFrame<'a> {
    pub(super) fn new(e: &'a EmitterIR, parents: &Parents, offsets: &[Vec3], t: u32) -> Self {
        Self {
            placement: e.placement.at_world(
                e.clock.as_ref().and_then(|c| c.at(t)).unwrap_or(t),
                t,
                parents.at(e.group, t),
            ),
            offset: offsets.get(t as usize).copied().unwrap_or_default(),
        }
    }
    pub(super) fn copy(&self, copy: u32) -> (LayerMap, LayerMap) {
        let (map, orient) = self.placement.map(copy);
        (map.shift(self.offset), orient)
    }
}
pub(super) fn delta(now: Vec3, then: Vec3) -> Vec3 {
    std::array::from_fn(|i| now[i] - then[i])
}
pub(super) fn norm(a: Vec3) -> f64 {
    libm::sqrt(dot(a, a))
}
pub(super) fn angle(a: Vec3, b: Vec3) -> f64 {
    let d = norm(a) * norm(b);
    if d < 1e-12 {
        0.
    } else {
        libm::acos((dot(a, b) / d).clamp(-1., 1.)).to_degrees()
    }
}
/// Effect-world coordinates, blocks per tick and degrees per tick.
/// The basis includes the anchor origin, before the authored local offset.
#[derive(Clone, Copy, Debug)]
pub struct MotionSample {
    pub basis: LayerMap,
    pub position: Vec3,
    pub velocity: Vec3,
    pub acceleration: Vec3,
    pub spin: f64,
    pub turn: f64,
}
impl MotionSample {
    pub fn at(basis: LayerMap, offset: Vec3, prev: Option<&Self>) -> Self {
        let position = basis.point(offset);
        let mut s = Self {
            basis,
            position,
            velocity: [0.; 3],
            acceleration: [0.; 3],
            spin: 0.,
            turn: 0.,
        };
        if let Some(p) = prev {
            s.velocity = delta(position, p.position);
            s.acceleration = delta(s.velocity, p.velocity);
            s.turn = angle(s.velocity, p.velocity);
            for axis in [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
                s.spin = s.spin.max(angle(basis.vector(axis), p.basis.vector(axis)));
            }
        }
        s
    }
    pub fn speed(&self) -> f64 {
        norm(self.velocity)
    }
}
