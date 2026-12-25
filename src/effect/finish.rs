//! Non-destructive appearance overrides. The source Pattern is shared by
//! reference and a material never edits its geometry or its particle count.
use super::*;
use crate::style::Role;
use serde::Serialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Layer {
    grain: f64,
    tint: Vec3,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            grain: 1.,
            tint: [1.; 3],
        }
    }
}
impl Layer {
    pub(super) fn validate(self) -> Result<()> {
        ensure!(
            valid_grain(self.grain) && self.tint.into_iter().all(ratio),
            "外观颗粒或着色超出范围"
        );
        Ok(())
    }
    pub(super) fn paint(self, mut p: ParticleIR) -> ParticleIR {
        for (v, k) in p.color.iter_mut().zip(self.tint) {
            *v *= k;
        }
        if let Params::Transition(ref mut end) = p.params {
            for (v, k) in end.iter_mut().zip(self.tint) {
                *v *= k;
            }
        }
        if p.kind.dust() {
            p.scale = (p.scale * self.grain).clamp(0.01, 4.);
        }
        p
    }
}
fn ratio(v: f64) -> bool {
    (0.0..=1.).contains(&v)
}
fn valid_grain(v: f64) -> bool {
    (0.05..=8.).contains(&v)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Look {
    grain: f64,
    pub smart: bool,
    pub travel: f64,
    pub max_gap: u32,
    inks: Vec<Ink>,
    layers: Vec<Assignment>,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            grain: 1.,
            smart: false,
            travel: 0.32,
            max_gap: 3,
            inks: vec![],
            layers: vec![],
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ink {
    role: Role,
    color: Vec3,
    mix: f64,
    grain: f64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    source: String,
    role: Role,
    weight: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub layer: usize,
    pub index: u32,
    pub weight: f64,
}
pub(super) struct Palette<'a> {
    look: &'a Look,
    slots: Vec<Option<&'a Assignment>>,
}
impl Look {
    pub(super) fn bind<'a>(
        &'a self,
        ids: &std::collections::BTreeMap<&str, usize>,
    ) -> Result<Palette<'a>> {
        ensure!(
            valid_grain(self.grain)
                && (0.005..=16.).contains(&self.travel)
                && (1..=20).contains(&self.max_gap),
            "外观颗粒、采样间距或补绘间隔无效"
        );

        let mut seen = [false; 6];
        for ink in &self.inks {
            ensure!(
                !ink.role.auto()
                    && !seen[ink.role as usize]
                    && ink.color.into_iter().all(ratio)
                    && ratio(ink.mix)
                    && valid_grain(ink.grain),
                "外观色层重复或颜色、颗粒参数无效"
            );
            seen[ink.role as usize] = true;
        }
        let mut slots = vec![None; ids.len()];
        for a in &self.layers {
            let Some(&i) = ids.get(a.source.as_str()) else {
                anyhow::bail!("外观引用了不存在的源层 {}", a.source)
            };
            ensure!(
                ratio(a.weight) && slots[i].replace(a).is_none(),
                "源层 {} 的保护权重无效或分层重复",
                a.source
            );
        }
        Ok(Palette { look: self, slots })
    }
}
impl Palette<'_> {
    pub(super) fn automatic(&self, index: usize) -> bool {
        self.look.smart && self.slots[index].is_none()
    }
    pub(super) fn paint(&self, mark: &mut Mark, p: &mut ParticleIR) {
        let mut grain = self.look.grain;
        if let Some(a) = self.slots[mark.layer] {
            if !a.role.auto() {
                p.role = a.role;
            }
            mark.weight = a.weight;
        }
        if let Some(ink) = self
            .look
            .inks
            .iter()
            .find(|i| i.role == p.role || (p.role.auto() && i.role == Role::Main))
        {
            grain *= ink.grain;
            p.color = geometry::lerp(p.color, ink.color, ink.mix);
        }
        p.scale = (p.scale * grain).clamp(0.01, 4.);
    }
}
