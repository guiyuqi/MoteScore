//! A trajectory is identified by its detachment tick and ordinal, not by
//! its source vertex (which can be reused by several copies and cohorts).
use super::*;
#[derive(Clone, Debug)]
pub struct ParticleTrace {
    pub birth: u32,
    pub origin: Vec3,
    pub released: u32,
    pub ordinal: usize,
    pub life: u32,
    pub path: Vec<Vec3>,
    pub forces: Vec<Vec3>,
    pub windows: Vec<(u32, u32)>,
    pub active: Vec<Vec<usize>>,
}
impl Effect {
    pub fn particle_trace(&self, id: &str, t: u32, ordinal: usize) -> Option<ParticleTrace> {
        let e = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?;
        let s = e.stream.as_ref()?;
        if s.settings.mode == Mode::Native || ordinal >= s.amount(t) {
            return None;
        }
        let (life, released_at, path) = if let Some(batch) = self.cached_traces(e, s, t) {
            let tr = batch.get(ordinal)?;
            (tr.shot.traits.ticks, tr.shot.origin, tr.path.clone())
        } else {
            let mut i = 0;
            let mut shot = None;
            self.shots(e, s, t, usize::MAX, |p| {
                if i == ordinal {
                    shot = Some(p);
                }
                i += 1;
            });
            let p = shot?;
            (p.traits.ticks, p.origin, self.trace(s, &p, t))
        };
        let windows = s
            .settings
            .behaviors
            .iter()
            .map(|op| op.window_at(life, t))
            .collect::<Vec<_>>();
        let active = (0..path.len() as u32)
            .map(|age| {
                windows
                    .iter()
                    .enumerate()
                    .filter(|(j, (start, end))| {
                        s.settings.behaviors[*j].enabled && (*start..=*end).contains(&age)
                    })
                    .map(|(j, _)| j)
                    .collect()
            })
            .collect();
        let forces = path
            .iter()
            .enumerate()
            .map(|(age, &pos)| {
                self.fields
                    .iter()
                    .filter(|f| f.enabled && s.settings.fields.contains(&f.id))
                    .fold([0.; 3], |a, f| plus(a, f.acceleration(pos, t + age as u32)))
            })
            .collect();
        let birth = t.saturating_sub(s.settings.surface.as_ref().map_or(0, |src| src.hold));
        let origin = self
            .held_origin(s, t, ordinal, birth)
            .unwrap_or(released_at);
        Some(ParticleTrace {
            birth,
            origin,
            released: t,
            ordinal,
            life,
            path,
            forces,
            windows,
            active,
        })
    }
    fn visit_positions(
        &self,
        e: &EmitterIR,
        s: &Stream,
        birth: u32,
        age: u32,
        mut visit: impl FnMut(usize, Vec3),
    ) {
        if let Some(batch) = self.cached_traces(e, s, birth) {
            for (i, tr) in batch.iter().enumerate() {
                if let Some(&p) = tr.path.get(age as usize) {
                    visit(i, p);
                }
            }
        } else {
            let mut i = 0;
            self.shots(e, s, birth, usize::MAX, |shot| {
                if age < shot.traits.ticks {
                    visit(i, shot.trail(&s.settings, age));
                }
                i += 1;
            });
        }
    }
    /// Visit the same ordered cohorts as the baked frame. No projected path
    /// approximation is used to select a particle.
    pub fn pick_trace(
        &self,
        id: &str,
        t: u32,
        mut distance: impl FnMut(Vec3) -> f32,
    ) -> Option<(u32, usize, f32)> {
        let e = self
            .emitters
            .iter()
            .find(|e| e.id == id && t < self.duration)?;
        let s = e.stream.as_ref()?;
        if s.settings.mode == Mode::Native {
            return None;
        }
        let mut result = None;
        let mut min = f32::INFINITY;
        for b in s.first(t)..=t {
            self.visit_positions(e, s, b, t - b, |i, p| {
                let d = distance(p);
                if d < min {
                    min = d;
                    result = Some((b, i, d));
                }
            });
        }
        result
    }
    pub fn batch_positions(&self, id: &str, b: u32, t: u32) -> Vec<Vec3> {
        let mut out = vec![];
        if b <= t
            && t < self.duration
            && let Some(e) = self.emitters.iter().find(|e| e.id == id)
            && let Some(s) = &e.stream
            && s.settings.mode != Mode::Native
        {
            self.visit_positions(e, s, b, t - b, |_, p| out.push(p));
        }
        out
    }
    pub fn guide_points(&self, id: &str, op: usize, anchor: Vec3) -> Vec<Vec3> {
        let Some(b) = self
            .emitters
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.stream.as_ref())
            .and_then(|s| s.settings.behaviors.get(op))
        else {
            return vec![];
        };
        (0..=128)
            .map(|i| b.guide(anchor, i as f64 / 128.))
            .collect()
    }
}
