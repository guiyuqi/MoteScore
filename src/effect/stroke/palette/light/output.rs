//! Receive light after sampling, motion, contact and material edits. Every
//! driver reads the same unlit frame. Mutual links never feed back into geometry.
use super::*;
use crate::effect::{CHILD_INDEX, PROTECTED_INDEX, Params, RELEASE_INDEX, Site};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    #[default]
    Any,
    Material,
    Released,
    Body,
    Trail,
    Event,
    Surface,
}
impl Part {
    pub const ALL: [Self; 7] = [
        Self::Any,
        Self::Material,
        Self::Released,
        Self::Body,
        Self::Trail,
        Self::Event,
        Self::Surface,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Any => "全部",
            Self::Material => "原始造型",
            Self::Released => "脱离粒子",
            Self::Body => "独立粒子",
            Self::Trail => "物理拖尾",
            Self::Event => "事件图案",
            Self::Surface => "交互面",
        }
    }
    pub fn of(index: u32) -> Self {
        let k = index & !PROTECTED_INDEX;
        if k & CHILD_INDEX == CHILD_INDEX {
            if k & (1 << 27) != 0 {
                return Self::Event;
            }
            if k & (1 << 26) != 0 {
                return if k & 31 == 0 { Self::Body } else { Self::Trail };
            }
            if k & (1 << 25) == 0 && k & (1 << 24) != 0 {
                return Self::Surface;
            }
            return Self::Event;
        }
        if k & RELEASE_INDEX != 0 || crate::effect::focus::track(k).is_some() {
            Self::Released
        } else {
            Self::Material
        }
    }
    pub fn matches(self, index: u32) -> bool {
        self == Self::Any || self == Self::of(index)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Link {
    pub source: String,
    pub part: Part,
    pub receive: Part,
    pub delay: u32,
    pub tail: u32,
    pub mix: f64,
    pub gain: f64,
}
impl Default for Link {
    fn default() -> Self {
        Self {
            source: String::new(),
            part: Part::Any,
            receive: Part::Any,
            delay: 0,
            tail: 0,
            mix: 0.,
            gain: 1.,
        }
    }
}
impl Link {
    pub(super) fn valid(&self) -> bool {
        self.delay <= 160 && self.tail <= 160 && in_unit(self.mix) && in_unit(self.gain)
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Signal {
    pub center: Vec3,
    pub color: Option<Vec3>,
    pub strength: f64,
}
impl Signal {
    pub(crate) fn from_sites<'a, 'b: 'a>(
        sites: impl Iterator<Item = &'a Site<'b>>,
        part: Part,
    ) -> Option<Self> {
        let (mut p, mut c) = ([0.; 3], [0.; 3]);
        let (mut n, mut colors) = (0., 0.);
        for s in sites.filter(|s| part.matches(s.index)) {
            p = add(p, s.position);
            n += 1.;
            if s.dust.kind.tint() {
                c = add(c, s.dust.color);
                colors += 1.;
            }
        }
        if n == 0. {
            return None;
        }
        Some(Self {
            center: mul(p, 1. / n),
            color: (colors > 0.).then(|| mul(c, 1. / colors).map(|v| v.clamp(0., 1.))),
            strength: 1.,
        })
    }
    pub(crate) fn decay(mut self, age: u32, tail: u32) -> Option<Self> {
        if age > tail {
            return None;
        }
        self.strength = 1. - ease(age as f64 / (tail + 1) as f64);
        Some(self)
    }
}
#[derive(Default)]
pub(crate) struct Stage {
    sources: BTreeMap<String, Vec<Option<Signal>>>,
    layers: BTreeMap<String, usize>,
}

impl Light {
    pub fn driven(&self) -> bool {
        self.link.as_ref().is_some_and(|l| !l.source.is_empty())
    }
    pub(crate) fn signal_pose(&self, t: u32, signal: Signal) -> Pose {
        let mut pose = self.at(t);
        pose.center = add(pose.center, signal.center);
        pose.amount *= signal.strength;
        pose
    }
}

struct Zone<'a> {
    light: &'a Light,
    pose: Pose,
    color: Option<Vec3>,
}
pub(crate) struct Exposure<'a> {
    stack: &'a Lighting,
    zones: Vec<Zone<'a>>,
    t: u32,
}
impl Lighting {
    pub(crate) fn exposure<'a>(
        &'a self,
        t: u32,
        signal: impl Fn(&Light) -> Option<Signal>,
    ) -> Exposure<'a> {
        let solo = self.solo();
        let zones = self
            .layers
            .iter()
            .filter(|x| x.enabled && (!solo || x.solo))
            .filter_map(|light| {
                let s = signal(light)?;
                let pose = light.signal_pose(t, s);
                (pose.amount > 0.).then_some(Zone {
                    light,
                    pose,
                    color: s.color,
                })
            })
            .collect();
        Exposure {
            stack: self,
            zones,
            t,
        }
    }
}

impl Exposure<'_> {
    pub(crate) fn apply(
        &self,
        score: &Score,
        id: &str,
        arc: f64,
        cue: Option<(Role, bool, f64)>,
        s: &mut Site<'_>,
        pos: Vec3,
    ) {
        if !s.dust.kind.tint()
            || self.stack.protect.iter().any(|x| x == id)
            || self.stack.respect_roles
                && cue.is_some_and(|(r, exempt, _)| exempt || r == Role::Contour)
        {
            return;
        }
        let role = cue.map(|x| x.0);
        let paint = |mut rgb| {
            for z in &self.zones {
                let l = z.light;
                if !l.layers.is_empty() && !l.layers.iter().any(|x| x == id) {
                    continue;
                }
                let mut amount = match l.role {
                    None => 1.,
                    Some(k) if Some(k) == role => cue.map_or(0., |x| x.2),
                    _ => continue,
                };
                if let Some(link) = &l.link {
                    if !link.receive.matches(s.index) {
                        continue;
                    }
                    amount *= link.gain;
                }
                let w = amount * l.weight(z.pose, pos, arc);
                if w <= 0. {
                    continue;
                }
                if let (Some(link), Some(color)) = (&l.link, z.color) {
                    rgb = l.grade.blend(rgb, color, w * link.mix);
                }
                rgb = l.grade.paint(score, self.t, arc, rgb, w);
            }
            self.stack.attention.paint(self.t, id, role, rgb)
        };
        s.dust.color = paint(s.dust.color);
        if let Params::Transition(ref mut end) = s.dust.params {
            *end = paint(*end)
        }
    }
}
impl Effect {
    pub fn unified_light(&self) -> bool {
        self.color_score
            .lighting
            .as_deref()
            .is_some_and(|s| s.unified)
    }
    pub(in crate::effect) fn prepare_light_stage(&mut self) -> Result<()> {
        let Some(stack) = self.color_score.lighting.as_deref().filter(|s| s.unified) else {
            return Ok(());
        };
        for id in stack.watches.iter().map(|w| &w.layer).chain(
            stack
                .layers
                .iter()
                .filter_map(|l| l.follow.as_ref().map(|a| &a.layer)),
        ) {
            ensure!(
                self.emitters
                    .iter()
                    .any(|e| &e.id == id && e.geometry.stroke.is_some()),
                "弧长保护和笔触挂接需要书写笔触 {id}"
            );
        }
        ensure!(
            self.duration <= 72000
                && self.counts.total <= 1_000_000
                && self.counts.peak <= 65536
                && (stack.work() + 1).saturating_mul(self.counts.total as u64) <= 64_000_000,
            "统一光色超出计算预算，请减少光区或沿线采样"
        );
        let mut stage = Stage {
            layers: self
                .layer_ids()
                .enumerate()
                .map(|(i, s)| (s.to_owned(), i))
                .collect(),
            ..Default::default()
        };
        let drivers: Vec<_> = stack
            .layers
            .iter()
            .filter(|l| l.driven())
            .map(|l| (&l.id, l.link.as_ref().unwrap()))
            .collect();
        if !drivers.is_empty() {
            let mut last = vec![None; drivers.len()];
            for t in 0..self.duration {
                let row = self.raw_frame(t, true)?;
                for (i, (id, l)) in drivers.iter().enumerate() {
                    if let Some(mut s) =
                        Signal::from_sites(row.iter().filter(|x| x.emitter == l.source), l.part)
                    {
                        s.center = add(s.center, self.offset(t));
                        last[i] = Some((t, s))
                    }
                    let series = stage.sources.entry((*id).clone()).or_default();
                    series.push(last[i].and_then(|(at, s)| s.decay(t - at, l.tail)));
                }
            }
        }
        self.light_stage = Some(Box::new(stage));
        Ok(())
    }
    /// Untinted driver centroid, optional colour and remaining envelope.
    pub fn light_sample(&self, l: &Light, t: u32) -> Option<(Vec3, Option<Vec3>, f64)> {
        self.light_signal(l, t)
            .map(|s| (s.center, s.color, s.strength))
    }
    pub(crate) fn light_signal(&self, l: &Light, t: u32) -> Option<Signal> {
        let at = t.checked_sub(l.link.as_ref()?.delay)?;
        self.light_stage
            .as_ref()?
            .sources
            .get(&l.id)?
            .get(at as usize)
            .copied()
            .flatten()
    }
    pub(in crate::effect) fn apply_light_stage(&self, t: u32, sites: &mut [Site<'_>]) {
        let Some(stage) = &self.light_stage else {
            return;
        };
        let score = &self.color_score;
        let stack = score.lighting.as_ref().unwrap();
        let exposure = stack.exposure(t, |l| {
            if l.driven() {
                self.light_signal(l, t)
            } else {
                Some(Signal {
                    center: l.origin(self, t)?,
                    strength: 1.,
                    color: None,
                })
            }
        });
        for (i, s) in sites.iter_mut().enumerate() {
            let e = &self.emitters[stage.layers[s.emitter]];
            let cue = self
                .focus
                .as_ref()
                .and_then(|f| f.color_cue(t, s, e.geometry.skeleton.is_some()));
            let arc = if Part::Material.matches(s.index) {
                self.site_arc(t, i, e, s.index)
            } else {
                None
            }
            .unwrap_or_else(|| {
                let count = e.geometry.samples.len().max(1);
                ((s.index & !PROTECTED_INDEX) as usize % count) as f64
                    / count.saturating_sub(1).max(1) as f64
            });
            exposure.apply(
                score,
                s.emitter,
                arc,
                cue,
                s,
                add(s.position, self.offset(t)),
            );
        }
    }
}
