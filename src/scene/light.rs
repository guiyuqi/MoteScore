//! A master-clock grade after Clip placement and RGB automation. An emitting
//! Pattern drives a light by its Clip origin and tint. Distance tiers never
//! decide the position of another Clip's light.
use super::*;
use crate::effect::stroke::palette::light::{Light, Part, Signal};

impl Scene {
    pub fn retain_light_targets(&mut self) {
        let ids: Vec<_> = self.clips.iter().map(|c| c.effect.as_str()).collect();
        if let Some(stack) = self.color_score.as_mut().and_then(|s| s.lighting.as_mut()) {
            stack.retain_targets(&ids);
        }
    }
    pub(super) fn check_lights(&self) -> Result<()> {
        let Some(score) = &self.color_score else {
            return Ok(());
        };
        score.validate(self.duration_ticks)?;
        let stack = score.lighting.as_ref().context("场景光色需要 lighting")?;
        ensure!(
            stack.unified
                && stack.watches.is_empty()
                && score.master.idle()
                && score.assets.is_empty(),
            "场景光色只接收统一光区、焦点和色板"
        );
        stack.check_targets(self.clips.iter().map(|c| c.effect.as_str()))?;
        for l in &stack.layers {
            ensure!(
                l.role.is_none()
                    && l.follow.is_none()
                    && l.link.as_ref().is_none_or(|k| k.part == Part::Any),
                "场景光区跟随整个 Pattern，按图层挑选和笔触挂点请在源效果中设置"
            );
            if let Some(k) = &l.link
                && !k.source.is_empty()
            {
                ensure!(
                    self.clips
                        .iter()
                        .filter(|c| c.effect == k.source)
                        .all(|c| c.when.is_none()),
                    "光源片段不能有运行时条件，请使用独立光源轨道"
                );
            }
        }
        Ok(())
    }

    /// Current driver displacement, excluding animated light offsets.
    pub fn light_origin(&self, lib: &Library, t: u32, l: &Light) -> Option<V> {
        self.light_driver(lib, t, l).map(|s| s.center)
    }

    pub(crate) fn active_lighting(&self) -> bool {
        self.color_score
            .as_ref()
            .and_then(|s| s.lighting.as_ref())
            .is_some_and(|s| s.active())
    }

    fn light_driver(&self, lib: &Library, t: u32, l: &Light) -> Option<Signal> {
        let Some(k) = l.link.as_ref().filter(|k| !k.source.is_empty()) else {
            return Some(Signal {
                center: [0.; 3],
                color: None,
                strength: 1.,
            });
        };
        let at = t.checked_sub(k.delay)?;
        let s = lib.get(&k.source)?;
        let mut center = [0.; 3];
        let mut color = [0.; 3];
        let mut weight = 0.;
        let mut peak = 0_f64;
        for c in self
            .clips
            .iter()
            .filter(|c| c.enabled && c.effect == k.source && at >= c.start)
        {
            let sample = at.min(c.end() - 1);
            let Some(local) = c.local(sample) else {
                continue;
            };
            let Some(sig) = (Signal {
                center: c.origin(s, local),
                color: None,
                strength: 1.,
            })
            .decay(at - sample, k.tail) else {
                continue;
            };
            let w = sig.strength;
            for (i, p) in [P::Red, P::Green, P::Blue].into_iter().enumerate() {
                center[i] += sig.center[i] * w;
                color[i] +=
                    (c.tint[i] * c.parameter(&s.effect.parameters, p, local)).clamp(0., 1.) * w;
            }
            peak = peak.max(w);
            weight += w;
        }
        (weight > 0.).then(|| Signal {
            center: center.map(|x| x / weight),
            color: Some(color.map(|x| x / weight)),
            strength: peak,
        })
    }
    pub(crate) fn grade_clip(
        &self,
        lib: &Library,
        t: u32,
        c: &Clip,
        origin: V,
        points: &mut [Site<'_>],
    ) {
        let Some(score) = self.color_score.as_ref() else {
            return;
        };
        let Some(stack) = score.lighting.as_ref() else {
            return;
        };
        let frame = stack.exposure(t, |l| self.light_driver(lib, t, l));
        let arc = (t - c.start) as f64 / c.span().saturating_sub(1).max(1) as f64;
        for s in points {
            let p = std::array::from_fn(|j| s.position[j] + origin[j]);
            frame.apply(score, &c.effect, arc, None, s, p);
        }
    }
}
