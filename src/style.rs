//! Visual roles are explicit on the source, independent of the texture ID.
//! References are frozen into the skill revision before playback and export.
use crate::{
    effect::ParticleIR,
    particle::{Kind, Params},
    project::{Project, safe_id},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Auto,
    Main,
    Edge,
    Spark,
    After,
    Impact,
}
impl Role {
    pub const ALL: [Self; 5] = [
        Self::Main,
        Self::Edge,
        Self::Spark,
        Self::After,
        Self::Impact,
    ];
    pub fn title(self) -> &'static str {
        ["自动", "主体", "边缘", "碎星", "余辉", "命中"][self as usize]
    }
    pub fn auto(&self) -> bool {
        *self == Self::Auto
    }
    fn infer(self, k: Kind) -> Self {
        if self != Self::Auto {
            return self;
        }
        if k.dust() {
            return Self::Main;
        }
        match k {
            Kind::Smoke | Kind::WhiteSmoke | Kind::LargeSmoke | Kind::Cloud | Kind::Poof => {
                Self::After
            }
            Kind::Flash | Kind::Sweep | Kind::Block | Kind::Item => Self::Impact,
            _ => Self::Spark,
        }
    }
}
type V = [f64; 3];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ink {
    pub active: bool,
    pub particle: String,
    pub color: V,
    pub end: V,
    pub scale: f64,
    pub speed: f64,
    pub alpha: f64,
    pub resource: String,
}
impl Ink {
    pub fn make(k: Kind, color: V, end: V) -> Self {
        Self {
            active: true,
            particle: k.id().into(),
            color,
            end,
            scale: 1.,
            speed: 1.,
            alpha: 1.,
            resource: k.resources().first().copied().unwrap_or("").into(),
        }
    }
    pub(crate) fn valid(&self) -> bool {
        let Some(k) = Kind::find(&self.particle) else {
            return false;
        };
        (0.01..=4.).contains(&self.scale)
            && (0.0..=8.).contains(&self.speed)
            && (0.0..=1.).contains(&self.alpha)
            && self
                .color
                .iter()
                .chain(&self.end)
                .all(|v| (0.0..=1.).contains(v))
            && if k.resources().is_empty() {
                self.resource.is_empty()
            } else {
                k.resources().contains(&self.resource.as_str())
            }
    }
    pub(crate) fn apply(&self, p: &mut ParticleIR) {
        if !self.active {
            return;
        }
        let k = Kind::find(&self.particle).expect("validated style");
        let shade = |c: V| std::array::from_fn(|i| c[i] * p.color[i]);
        p.params = match k {
            Kind::Transition => Params::Transition(shade(self.end)),
            Kind::Flash | Kind::Entity => Params::Alpha(self.alpha),
            Kind::Block | Kind::Item => Params::Resource(
                k.resources()
                    .iter()
                    .find(|&&id| id == self.resource)
                    .expect("validated resource"),
            ),
            _ => Params::Plain,
        };
        p.color = if k.tint() { shade(self.color) } else { k.rgb() };
        p.kind = k;
        p.scale = if k.dust() {
            (p.scale * self.scale).clamp(0.01, 4.)
        } else {
            1.
        };
        p.speed = (p.speed * self.speed).min(1e6);
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    pub format: String,
    pub schema_version: u32,
    pub minecraft_version: String,
    pub id: String,
    pub label: String,
    pub inks: [Ink; 5],
}
impl Style {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == "mc-particle-style"
                && self.schema_version == 1
                && self.minecraft_version == "1.21.8"
                && safe_id(&self.id)
                && !self.label.trim().is_empty()
                && self.label.chars().count() <= 48
                && self.inks.iter().all(Ink::valid),
            "样式 ID、名称、颜色、倍率或资源无效"
        );
        Ok(())
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 65536, "样式文件超过 64 KiB");
        let doc: Self = serde_json::from_slice(bytes)?;
        doc.validate()?;
        Ok(doc)
    }
    pub(crate) fn apply(&self, p: &mut ParticleIR) {
        self.inks[p.role.infer(p.kind) as usize - 1].apply(p)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Look {
    Reference(String),
    Copy(Box<Style>),
}
impl Look {
    pub fn resolve(&self, p: Option<&Project>) -> Result<Style> {
        match self {
            Self::Reference(id) => p.context("工程样式需要关联工程")?.read_style(id),
            Self::Copy(s) => {
                s.validate()?;
                Ok(*s.clone())
            }
        }
    }
}
