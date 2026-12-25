//! Area decisions use the same ground plane, elevation and inclusive 1/64
//! boundary as anchor impacts. Feedback is optional and never gates gameplay.
use super::*;
use crate::{
    anchor::{GRID, Impact, Pose, Region},
    effect::ParticleIR,
    flight::add,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub region: Region,
    pub height: f64,
    pub offset_y: f64,
    pub duration: u32,
    pub interval: u32,
    /// Zero means once per occurrence. Otherwise minimum ticks between hits.
    pub cooldown: u32,
    #[serde(default)]
    pub callback: String,
    #[serde(default)]
    pub feedback: bool,
}
impl Default for Zone {
    fn default() -> Self {
        Self {
            region: Region::Sector {
                radius: 5.,
                angle: 100,
            },
            height: 1.5,
            offset_y: 0.,
            duration: 1,
            interval: 1,
            cooldown: 0,
            callback: String::new(),
            feedback: true,
        }
    }
}
impl Zone {
    pub fn valid(&self) -> bool {
        let dim = |r| (0.1..=24.).contains(&r);
        let ok = match self.region {
            Region::Circle { radius } => dim(radius),
            Region::Sector { radius, angle } => dim(radius) && (15..=300).contains(&angle),
            Region::Lane { length, width } => dim(length) && dim(width),
        };
        ok && (0.1..=8.).contains(&self.height)
            && self.offset_y.abs() <= 16.
            && (1..=160).contains(&self.duration)
            && (1..=160).contains(&self.interval)
            && self.cooldown <= 160
            && (self.callback.is_empty() || crate::scene::runtime::valid_function(&self.callback))
    }
    pub fn pivot(&self, ctx: &ContextFrame) -> Pose {
        Pose {
            pos: add(ctx.pos, [0., self.offset_y, 0.]),
            yaw: libm::atan2(-ctx.direction[0], ctx.direction[2]).to_degrees(),
        }
    }
    pub fn test(&self, pivot: Pose, feet: V, t: u32, last: Option<u32>) -> Verdict {
        let q = |y: f64| libm::floor(y * GRID as f64) as i64;
        if (q(feet[1]) - q(pivot.pos[1])).abs() > q(self.height) {
            return Verdict::Height;
        }
        let impact = Impact {
            tick: t,
            region: self.region,
            height: self.height,
            on_hit: String::new(),
        };
        if !impact.contains(pivot, feet, 1.) {
            Verdict::Outside
        } else if last
            .is_some_and(|prev| self.cooldown == 0 || t.saturating_sub(prev) < self.cooldown)
        {
            Verdict::Repeat
        } else {
            Verdict::Hit
        }
    }
    pub fn pulse(&self, age: u32) -> bool {
        age < self.duration && age.is_multiple_of(self.interval)
    }
    pub(crate) fn sweep(&self) -> Vec<Site<'static>> {
        if !self.feedback {
            return vec![];
        }
        let mut sites = vec![];
        for i in 0..32 {
            let mut p = self.region.edge(i as f64 / 32.);
            p[1] = 0.1;
            sites.push(dot(p, [0.17, 0.85, 0.93], 0.76));
        }
        if let Region::Sector { angle, radius } = self.region {
            for i in 0..21 {
                let a = (i as f64 / 20. - 0.5) * (angle as f64).to_radians();
                let (s, c) = libm::sincos(a);
                let d = radius * (0.72 + 0.24 * i as f64 / 20.);
                sites.push(dot(
                    [s * d, 0.45 + i as f64 / 31., c * d],
                    [0.86, 0.99, 1.],
                    0.9,
                ));
            }
        }
        sites
    }
    pub(crate) fn flash(&self) -> Vec<Site<'static>> {
        if !self.feedback {
            return vec![];
        }
        (0..9)
            .map(|i| {
                let (s, c) = libm::sincos(i as f64 * 2.4);
                dot(
                    [0.26 * s, 0.65 + i as f64 * 0.1, 0.26 * c],
                    [1., 0.68, 0.16],
                    1.05,
                )
            })
            .collect()
    }
}
pub(crate) fn dummy() -> Vec<Site<'static>> {
    [0.15, 0.63, 1.11, 1.59]
        .into_iter()
        .map(|y| dot([0., y, 0.], [0.77, 0.46, 0.97], 0.78))
        .collect()
}
pub(super) fn dot(position: V, color: V, scale: f64) -> Site<'static> {
    Site {
        emitter: "zone",
        index: 0,
        position,
        dust: ParticleIR {
            role: Default::default(),
            kind: crate::particle::Kind::Dust,
            params: Default::default(),
            color,
            scale,
            count: 1,
            delta: [0.; 3],
            speed: 0.,
            force: false,
        },
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum Verdict {
    Outside,
    Height,
    Repeat,
    Hit,
}
impl Verdict {
    pub fn title(self) -> &'static str {
        match self {
            Self::Hit => "命中",
            Self::Outside => "范围外",
            Self::Height => "高度差",
            Self::Repeat => "重复保护",
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Decision {
    pub tick: u32,
    pub slot: usize,
    pub track: usize,
    pub occurrence: usize,
    pub target: usize,
    pub feet: V,
    pub pivot: Pose,
    pub verdict: Verdict,
}
impl Decision {
    /// Base 48 / 16 / 16 / 4, shared with the scoreboard encoder.
    pub fn code(&self, base: u32) -> u32 {
        ((((base + self.tick) * 48 + self.track as u32) * 16 + self.slot as u32) * 16
            + self.target as u32)
            * 4
            + self.verdict as u32
    }
    pub fn describe(code: u32) -> String {
        let v = [
            Verdict::Outside,
            Verdict::Height,
            Verdict::Repeat,
            Verdict::Hit,
        ][(code % 4) as usize];
        format!(
            "{} t · 轨 {} · 第 {} 路 · T{} {}",
            code / 49152,
            code / 1024 % 48 + 1,
            code / 64 % 16 + 1,
            code / 4 % 16 + 1,
            v.title()
        )
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopOn {
    Contact(Signal),
    Decision(Option<Verdict>),
    Cut,
    Power,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Breakpoint {
    pub on: StopOn,
    pub slot: Option<usize>,
    pub track: Option<usize>,
    pub target: Option<usize>,
}
impl Default for Breakpoint {
    fn default() -> Self {
        Self {
            on: StopOn::Decision(Some(Verdict::Hit)),
            slot: None,
            track: None,
            target: None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Stop {
    pub tick: u32,
    pub slot: usize,
    pub track: Option<usize>,
    pub target: Option<usize>,
}
impl Run {
    pub fn codes(&self, rounds: u32) -> Vec<u32> {
        let mut codes: Vec<_> = (0..rounds)
            .flat_map(|r| {
                self.decisions
                    .iter()
                    .map(move |d| d.code(r * self.playback.rows.len() as u32))
            })
            .collect();
        codes.sort_unstable();
        codes
    }
    /// Includes both endpoints, so a slow UI frame cannot skip a breakpoint.
    pub fn breakpoint(&self, doc: &Skill, bp: Breakpoint, from: u32, to: u32) -> Option<Stop> {
        let period = self.playback.rows.len() as u32;
        let mut best: Option<Stop> = None;
        let mut consider = |mut stop: Stop| {
            if bp.slot.is_some_and(|n| n != stop.slot)
                || bp.track.is_some() && bp.track != stop.track
                || bp.target.is_some() && bp.target != stop.target
            {
                return;
            }
            let base = from / period * period;
            stop.tick += base;
            if stop.tick < from {
                stop.tick += period;
            }
            if stop.tick <= to
                && stop.tick < doc.training.rounds * period
                && best.is_none_or(|v| stop.tick < v.tick)
            {
                best = Some(stop);
            }
        };
        match bp.on {
            StopOn::Cut => {
                if let Some(tick) = doc.training.interrupt {
                    for slot in 0..doc.training.instances as usize {
                        consider(Stop {
                            tick,
                            slot,
                            track: None,
                            target: None,
                        });
                    }
                }
            }
            StopOn::Power => {
                for s in &self.gated {
                    consider(*s);
                }
            }
            StopOn::Decision(filter) => {
                for d in &self.decisions {
                    if filter.is_none_or(|v| v == d.verdict) {
                        consider(Stop {
                            tick: d.tick,
                            slot: d.slot,
                            track: Some(d.track),
                            target: Some(d.target),
                        });
                    }
                }
            }
            StopOn::Contact(signal) => {
                for e in &self.events {
                    if e.signal == signal {
                        consider(Stop {
                            tick: e.tick,
                            slot: e.slot,
                            track: Some(doc.index(&e.track)),
                            target: None,
                        });
                    }
                }
            }
        }
        best
    }
}
