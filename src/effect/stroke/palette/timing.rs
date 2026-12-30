use super::{Track, Vec3, ease};
use crate::effect::{
    Effect,
    stroke::{cross, distance, dot, sub, unit},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Sequence,
    Branch,
    Radial,
    Ring,
    Wave,
    Arrival,
}
impl Mode {
    pub const ALL: [Self; 6] = [
        Self::Sequence,
        Self::Branch,
        Self::Radial,
        Self::Ring,
        Self::Wave,
        Self::Arrival,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Sequence => "逐笔",
            Self::Branch => "循枝",
            Self::Radial => "扩散",
            Self::Ring => "环绕",
            Self::Wave => "波前",
            Self::Arrival => "齐达",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Flow {
    pub mode: Mode,
    /// Front departure (arrival for Arrival), in ticks.
    pub start: u32,
    /// Delay between ranks and travel time for one stroke or one turn.
    pub step: f64,
    pub span: f64,
    /// Ticks per block in metric modes.
    pub pace: f64,
    pub center: Vec3,
    pub axis: Vec3,
    pub angle: f64,
    pub clockwise: bool,
    pub edge: f64,
    /// None keeps the new colour. Some(n) gives it a plateau then fades.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold: Option<u32>,
}
impl Default for Flow {
    fn default() -> Self {
        Self {
            mode: Mode::Sequence,
            start: 0,
            step: 8.,
            span: 36.,
            pace: 12.,
            center: [0.; 3],
            axis: [0., 0., 1.],
            angle: 0.,
            clockwise: false,
            edge: 10.,
            hold: None,
        }
    }
}
impl Flow {
    pub fn validate(&self, duration: u32) -> Result<()> {
        ensure!(
            self.start < duration
                && (0.0..=72000.).contains(&self.step)
                && (0.0..=72000.).contains(&self.span)
                && (0.001..=72000.).contains(&self.pace)
                && (0.0..=72000.).contains(&self.edge)
                && self.hold.is_none_or(|v| v <= 72000)
                && self.center.into_iter().all(|x| x.abs() <= 30_000_000.)
                && self.axis.into_iter().all(|x| x.abs() <= 10000.)
                && dot(self.axis, self.axis) > 1e-12
                && self.angle.abs() <= 360.,
            "请检查传播起点、速度、过渡宽度与非零方向轴"
        );
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Passage {
    pub begin: f64,
    pub full: f64,
    pub end: Option<f64>,
    pub weight: f64,
}

/// Freeze the ruler at the cue. Measuring a waving branch each frame would
/// let a crest run backwards. Radial, wave and ring are world-space fields.
#[derive(Clone, Copy)]
pub(in crate::effect::stroke) struct Clock {
    flow: Flow,
    base: f64,
    extent: f64,
    normal: Vec3,
    right: Vec3,
    up: Vec3,
}
impl Clock {
    pub(in crate::effect::stroke) fn new(
        effect: &Effect,
        id: &str,
        track: &Track,
        flow: Flow,
    ) -> Result<Self> {
        let normal = unit(flow.axis);
        let right = unit(cross(
            if normal[1].abs() > 0.99 {
                [0., 0., -1.]
            } else {
                [0., 1., 0.]
            },
            normal,
        ));
        let mut base = f64::from(flow.start) + f64::from(track.delay);
        let mut extent = flow.span;
        if matches!(flow.mode, Mode::Branch | Mode::Arrival) {
            let length = |key: &str| -> Result<f64> {
                let pen = effect
                    .emitters
                    .iter()
                    .find(|e| e.id == key)
                    .and_then(|e| e.geometry.stroke.as_ref())
                    .context("找不到循枝的父笔触")?;
                ensure!(
                    pen.frames.is_empty(),
                    "骨架笔触请使用逐笔、扩散、环绕或波前"
                );
                let map = effect
                    .layer_map(key, flow.start)
                    .context("找不到空间变换")?;
                let point = |i| map.point(pen.anchor(flow.start, i as f64 / 48.));
                let mut last = point(0);
                let mut sum = 0.;
                for i in 1..=48 {
                    let p = point(i);
                    sum += distance(last, p);
                    last = p;
                }
                Ok(sum * flow.pace)
            };
            extent = length(id)?;
            if flow.mode == Mode::Arrival {
                base -= extent;
            } else {
                // Bind validation already ensures that the parent graph is acyclic.
                let mut child = id;
                for _ in 0..effect.attachments.len() {
                    let Some((_, bind)) = effect.attachments.iter().find(|(key, _)| key == child)
                    else {
                        break;
                    };
                    base += length(&bind.parent)? * bind.arc;
                    child = &bind.parent;
                }
            }
        }
        if flow.mode == Mode::Sequence {
            base += flow.step * f64::from(track.rank);
        }
        Ok(Self {
            flow,
            base,
            extent,
            normal,
            right,
            up: cross(normal, right),
        })
    }
    pub(in crate::effect::stroke) fn passage(&self, t: u32, s: f64, world: Vec3) -> Passage {
        let f = self.flow;
        let d = sub(world, f.center);
        let begin = self.base
            + match f.mode {
                Mode::Sequence | Mode::Branch | Mode::Arrival => s * self.extent,
                Mode::Radial => distance(f.center, world) * f.pace,
                Mode::Ring => {
                    let theta =
                        libm::atan2(dot(d, self.up), dot(d, self.right)) - f.angle.to_radians();
                    let turn = if f.clockwise { -theta } else { theta };
                    (turn / TAU).rem_euclid(1.) * self.extent
                }
                Mode::Wave => dot(d, self.normal) * f.pace,
            };
        let full = begin + f.edge;
        let end = f.hold.map(|h| full + f64::from(h) + f.edge);
        let now = f64::from(t);
        let ramp = |v: f64| {
            if f.edge == 0. {
                f64::from(v >= 0.)
            } else {
                ease((v / f.edge).clamp(0., 1.))
            }
        };
        let weight = ramp(now - begin) * end.map_or(1., |last| ramp(last - now));
        Passage {
            begin,
            full,
            end,
            weight,
        }
    }
}

impl Effect {
    /// Editor probe at the geometric centre of a painted stroke. The pass
    /// uses the actual (including off-centre) material position for each dot.
    pub fn color_passage(&self, id: &str, tick: u32, arc: f64) -> Option<Passage> {
        let at = self.stroke_anchor(id, tick, arc)?;
        let r = self
            .emitters
            .iter()
            .find(|e| e.id == id)?
            .geometry
            .stroke
            .as_ref()?
            .refine
            .as_ref()?;
        let track = r.color.as_deref()?;
        let flow = self.color_score.asset(&track.style)?.flow?;
        let clock = Clock::new(self, id, track, flow).ok()?;
        let mut p = clock.passage(tick, if track.reverse { 1. - arc } else { arc }, at);
        p.weight *= track.weight(arc);
        Some(p)
    }
}
