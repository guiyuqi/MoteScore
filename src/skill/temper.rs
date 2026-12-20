//! One blade path; a style remaps the blade, edge flecks and secondary wisps.
//! Instances share the pattern and collision tracks.
use super::*;
use crate::{
    anchor::Region,
    flight::Target,
    particle::{Kind as K, Params},
};
pub const IDS: [&str; 5] = ["txsteel", "txember", "txfrost", "txstorm", "txfour"];
pub const NAMES: [&str; 5] = ["素刃", "炎刃", "霜刃", "雷刃", "四相交锋"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Steel,
    Ember,
    Frost,
    Storm,
}

impl Style {
    pub const ALL: [Self; 4] = [Self::Steel, Self::Ember, Self::Frost, Self::Storm];
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }
    pub fn palette(self) -> (V, V, K, K) {
        match self {
            Self::Steel => ([1., 1., 0.98], [0.62, 0.80, 1.], K::Crit, K::Enchanted),
            Self::Ember => ([1., 0.84, 0.23], [0.96, 0.12, 0.025], K::Flame, K::Smoke),
            Self::Frost => ([0.76, 1., 1.], [0.08, 0.52, 1.], K::Snow, K::WhiteSmoke),
            Self::Storm => ([0.98, 0.9, 1.], [0.55, 0.13, 1.], K::Spark, K::Enchanted),
        }
    }
    pub fn apply(self, p: &mut crate::effect::ParticleIR) {
        let (a, b, spark, wisp) = self.palette();
        if p.kind.dust() {
            p.kind = K::Transition;
            p.color = a;
            p.params = Params::Transition(b);
        } else if p.kind.resources().is_empty() && !p.kind.tint() {
            p.kind = if matches!(
                p.kind,
                K::Smoke | K::WhiteSmoke | K::Cloud | K::LargeSmoke | K::Poof
            ) {
                wisp
            } else {
                spark
            };
            p.color = p.kind.rgb();
            if matches!(self, Self::Storm) {
                p.speed *= 1.6;
            }
        }
    }
}
impl Track {
    pub(crate) fn style_count(&self) -> usize {
        self.styles.len().max(self.looks.len())
    }
    pub(crate) fn styled<'a>(
        &self,
        slot: usize,
        sites: &'a [Site<'static>],
    ) -> std::borrow::Cow<'a, [Site<'static>]> {
        if !self.looks.is_empty() {
            let crate::style::Look::Copy(style) = &self.looks[slot % self.looks.len()] else {
                unreachable!("resolved style")
            };
            let mut out = sites.to_vec();
            for p in &mut out {
                style.apply(&mut p.dust);
            }
            return out.into();
        }
        if self.styles.is_empty() {
            return sites.into();
        }
        let style = self.styles[slot % self.styles.len()];
        let mut out = sites.to_vec();
        for s in &mut out {
            style.apply(&mut s.dust);
        }
        out.into()
    }
}

pub fn blade() -> Value {
    let mut layers = vec![];
    for i in 0..6 {
        let mut points = vec![];
        for j in 0..9 {
            let u = (i * 9 + j) as f64 / 53.;
            let theta = (u - 0.5) * 1.5;
            let (s, c) = libm::sincos(theta);
            let r = 2.55 + 0.24 * libm::sin(u * std::f64::consts::PI);
            points.push(json!({"position":[s*r,0.52+u*1.04,c*r]}));
            if j % 2 == 0 && (1..5).contains(&i) {
                points.push(json!({"position":[s*(r-0.13),0.50+u*1.04,c*(r-0.13)]}));
            }
        }
        layers.push(json!({"id":format!("edge{i}"),"label":format!("刃光 {}",i+1),"source":{"type":"points","points":points},
            "schedule":{"type":"once","at_tick":i},
            "output":{"particle":"minecraft:dust_color_transition","config":{"color":{"const":[1.,1.,0.98]},"to_color":{"const":[0.62,0.80,1.]},"scale":{"const":if i==0||i==5{0.56}else{0.84}}}}}));
    }
    for (i, (k, n, spread, v)) in [(K::Crit, 14, 0.23, 0.16), (K::Smoke, 3, 0.15, 0.02)]
        .into_iter()
        .enumerate()
    {
        layers.push(json!({"id":format!("fleck{i}"),"label":(["受击火花","余烟"][i]),
            "source":{"type":"points","points":[{"position":[0.,1.05,2.8]}]},
            "schedule":{"type":"once","at_tick":3+i},"output":{"particle":k.id(),"count":{"const":n},
            "delta":{"const":[spread,spread,spread]},"speed":{"const":v}}}));
    }
    json!({"format":"mc-particle-effect","schema_version":1,"minecraft_version":"1.21.8",
        "id":"txarc","label":"淬锋 · 共用剑弧","seed":25,"timeline":{"duration_ticks":12,"loop":false},"emitters":layers})
}
impl Skill {
    pub fn temper(k: usize) -> Self {
        let mut d = Self::empty();
        d.id = IDS[k].into();
        d.label = format!("淬锋 · {}", NAMES[k]);
        d.training.interval = 44;
        d.training.instances = if k == 4 { 4 } else { 1 };
        d.training.rounds = if k == 4 { 6 } else { 1 };
        d.training.spacing = 4.0;
        for j in 0..d.training.instances {
            let from = [
                (j as f64 - (d.training.instances - 1) as f64 * 0.5) * 4.,
                0.,
                2.75,
            ];
            d.training.targets.push(Target {
                from,
                to: from,
                travel: 1,
            });
        }
        d.assets.insert(
            "blade".into(),
            Binding::copy(Kind::Pattern, "txarc", Payload::single(blade())),
        );
        let mut visual = Track::new(
            "cut",
            "挥剑",
            12,
            Action::Visual {
                asset: "blade".into(),
                scale: 1.,
                offset: [0.; 3],
            },
        );
        visual.styles = if k == 4 {
            Style::ALL.to_vec()
        } else {
            vec![Style::ALL[k]]
        };
        d.tracks.push(visual);
        d.tracks.push(
            Track::new(
                "edge",
                "剑刃判定",
                3,
                Action::Zone(Zone {
                    region: Region::Sector {
                        radius: 3.,
                        angle: 86,
                    },
                    feedback: false,
                    ..Default::default()
                }),
            )
            .relative("cut", Signal::Start),
        );
        d
    }
}
