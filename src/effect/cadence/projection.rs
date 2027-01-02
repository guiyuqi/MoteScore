//! A reference point follows the same local clock, modulation, component
//! transform and final world offset as its corresponding emitted particle.
use super::{Effect, EmitterIR};
use crate::effect::{LayerMap, Vec3, component::Pose, ride::modulation::Frame};

#[derive(Clone, Copy)]
pub(in crate::effect) struct Guide {
    map: LayerMap,
    modulation: Option<Frame>,
    pose: Option<Pose>,
    offset: Vec3,
}

pub(super) fn local(e: &EmitterIR, t: u32, duration: u32) -> u32 {
    e.clock.as_ref().map_or(t, |clock| {
        clock
            .at(t)
            .unwrap_or_else(|| clock.timing.local(t, duration))
    })
}

pub(super) fn shown(e: &EmitterIR, t: u32, duration: u32, first: u32, last: u32) -> bool {
    if let Some(clock) = &e.clock {
        return clock.at(t).is_some()
            || (clock.timing.active(t, duration)
                && (first..=last).contains(&clock.timing.local(t, duration)));
    }
    (first..=last).contains(&t) || e.paints(t)
}

impl Guide {
    pub(in crate::effect) fn new(
        fx: &Effect,
        e: &EmitterIR,
        copy: u32,
        t: u32,
        inspect: bool,
    ) -> Self {
        let placement = fx.placements.get(&e.id);
        let project = inspect
            || placement.is_some_and(|p| p.dynamic())
            || e.clock.is_some()
            || e.cadence.as_ref().is_some_and(|c| c.component_projection);
        let pose = placement.filter(|_| project).map(|p| p.at(t));
        let modulation = (project
            && (pose.is_some()
                || e.clock.is_some()
                || e.cadence.as_ref().is_some_and(|c| c.component_projection)))
        .then(|| e.modulation.get(t as usize).copied())
        .flatten();
        let mut map = e
            .placement
            .at_world(local(e, t, fx.duration), t, fx.parents.at(e.group, t))
            .map(copy)
            .0;
        let mut offset = fx.offset(t);
        // Keep the original order of floating-point operations for old
        // bake plans. Diagnostic readback always projects the placed copy.
        if pose.is_none() && modulation.is_none() {
            map = map.shift(offset);
            offset = [0.; 3];
        }
        Self {
            map,
            modulation,
            pose,
            offset,
        }
    }
    pub(in crate::effect) fn vector(&self, v: Vec3) -> Vec3 {
        let mut q = self.map.vector(v);
        if let Some(m) = self.modulation {
            q = m.vector(q);
        }
        if let Some(pose) = self.pose {
            q = pose.vector(q);
        }
        q
    }
    pub(super) fn point(&self, p: Vec3) -> Vec3 {
        let mut q = self.map.point(p);
        if let Some(m) = self.modulation {
            q = m.point(q);
        }
        if let Some(pose) = self.pose {
            q = pose.point(q);
        }
        std::array::from_fn(|i| q[i] + self.offset[i])
    }
}
