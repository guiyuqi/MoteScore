//! Use the same front-to-back compositing as the finish inspector. Preserve
//! unobserved windows instead of scoring an invisible stroke as perfect.
use super::{
    Backdrop, Camera, Cell, Effect, Grain, H, Result, Serialize, Sum, W, ensure, oklab, project,
};
use crate::effect::stroke::palette::light::Watch;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize)]
pub struct LightAudit {
    pub background: Backdrop,
    pub span: u32,
    pub targets: Vec<String>,
    pub views: Vec<LightView>,
}
#[derive(Clone, Debug, Serialize)]
pub struct LightView {
    pub camera: String,
    pub summary: Option<LightWindow>,
    pub windows: Vec<LightWindow>,
    #[serde(skip)]
    pub frames: Vec<LightFrame>,
}
#[derive(Clone, Debug, Serialize)]
pub struct LightFrame {
    /// Expected optical mass on the 4-pixel projection grid. Not a pixel count.
    pub support: f64,
    pub tick: u32,
    pub contrast: f64,
    pub weak: f64,
    pub hidden: f64,
    pub glare: f64,
    pub jump: f64,
    pub legibility: f64,
    pub risk: f64,
    pub layer: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct LightWindow {
    pub start: u32,
    pub end: u32,
    pub frames: usize,
    pub mean: f64,
    pub contrast: f64,
    pub weak: f64,
    pub hidden: f64,
    pub glare: f64,
    pub flicker: f64,
    pub worst: LightFrame,
}
impl LightFrame {
    pub fn measured(&self) -> bool {
        self.support >= 0.04
    }
    /// Compare one material interval, not the whole image. A single bad
    /// channel is a loss. Insufficient support must never count as a gain.
    pub fn loss(&self, after: &Self) -> Option<f64> {
        if self.tick != after.tick || !self.measured() || !after.measured() {
            return None;
        }
        Some(
            (self.contrast - after.contrast)
                .max(self.legibility - after.legibility)
                .max((after.weak - self.weak) * 0.5)
                .max((after.glare - self.glare) * 0.5)
                .max((after.jump - self.jump) / 3.0),
        )
    }
}
fn window(frames: &[LightFrame], start: u32, end: u32) -> Option<LightWindow> {
    let mut worst = frames.first()?;
    for f in &frames[1..] {
        if f.risk > worst.risk {
            worst = f;
        }
    }
    let avg =
        |field: fn(&LightFrame) -> f64| frames.iter().map(field).sum::<f64>() / frames.len() as f64;
    Some(LightWindow {
        start,
        end,
        frames: frames.len(),
        mean: avg(|f| f.risk),
        contrast: avg(|f| f.contrast),
        weak: avg(|f| f.weak),
        hidden: avg(|f| f.hidden),
        glare: avg(|f| f.glare),
        flicker: avg(|f| f.jump),
        worst: worst.clone(),
    })
}

impl Effect {
    pub fn light_audit(
        &self,
        layers: &[String],
        cameras: &[Camera],
        background: Backdrop,
        span: u32,
    ) -> Result<LightAudit> {
        self.local_light_audit(layers, cameras, background, span, None)
    }
    pub fn light_watches(&self) -> &[Watch] {
        self.color_score
            .lighting
            .as_ref()
            .map(|l| l.watches.as_slice())
            .unwrap_or_default()
    }
    pub fn local_light_audit(
        &self,
        layers: &[String],
        cameras: &[Camera],
        background: Backdrop,
        span: u32,
        watch: Option<&Watch>,
    ) -> Result<LightAudit> {
        if let Some(w) = watch {
            w.validate(self.duration)?;
            ensure!(
                layers == std::slice::from_ref(&w.layer),
                "保护区与笔触不一致"
            );
        }
        ensure!(
            (1..=6).contains(&cameras.len()) && (1..=72000).contains(&span),
            "光色检查需要 1–6 个机位和非零时段"
        );
        ensure!(
            self.counts.total <= 1_000_000 && self.duration <= 7200,
            "光色分析上限为 100 万点和 7200 刻"
        );
        for camera in cameras {
            camera.validate()?;
        }
        let selected: BTreeSet<_> = self
            .emitters
            .iter()
            .filter(|e| {
                ((e.geometry.stroke.is_some() && e.show_source())
                    || (watch.is_none() && (self.unified_light() || layers.contains(&e.id))))
                    && (layers.is_empty() || layers.contains(&e.id))
            })
            .map(|e| e.id.as_str())
            .collect();
        ensure!(
            !selected.is_empty() && (layers.is_empty() || selected.len() == layers.len()),
            "请指定不重复的可见笔触"
        );
        let ids: Vec<_> = self.layer_ids().collect();
        let index: std::collections::BTreeMap<_, _> =
            ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let mut births = Vec::with_capacity(self.duration as usize);
        for t in 0..self.duration {
            let whole = self.unified_light()
                || self
                    .emitters
                    .iter()
                    .any(|e| selected.contains(e.id.as_str()) && e.geometry.stroke.is_none());
            let (mut sites, slots) = if whole {
                (self.raw_frame(t, true)?, vec![])
            } else {
                self.material_frame(t)?
            };
            if !whole && self.contacts.is_none() {
                self.temporal.apply(t, &mut sites, false);
                if let Some(pass) = &self.finish_pass {
                    pass.apply(t, &mut sites);
                }
            }
            let offset = self.offset(t);
            let mut row = Vec::new();
            for (i, s) in sites.iter().enumerate() {
                if !(s.dust.kind == crate::particle::Kind::Dust || whole && s.dust.kind.tint())
                    || self
                        .output
                        .as_ref()
                        .is_some_and(|out| out.kept[t as usize].binary_search(&(i as u32)).is_err())
                {
                    continue;
                }
                let target = selected.contains(s.emitter)
                    && (if whole {
                        watch.is_none()
                            || crate::effect::stroke::palette::light::Part::Material
                                .matches(s.index)
                    } else {
                        slots
                            .binary_search_by_key(&self.focus_origin(t, i), |m| m.ordinal)
                            .is_ok()
                    })
                    && watch.is_none_or(|w| {
                        self.site_arc(t, i, &self.emitters[index[s.emitter]], s.index)
                            .is_some_and(|arc| w.contains(arc))
                    });
                row.push(Grain {
                    pos: std::array::from_fn(|j| s.position[j] + offset[j]),
                    scale: s.dust.scale,
                    layer: index[s.emitter],
                    lab: oklab(s.dust.color),
                    target,
                });
            }
            births.push(row);
        }
        let bg = oklab(background.rgb());
        let mut views = Vec::new();
        let mut effort = 0u64;
        for cam in cameras {
            let mut cells = vec![Cell::default(); W * H];
            let mut stamps = vec![];
            let mut frames = vec![];
            let mut prev: Option<f64> = None;
            for tick in 0..self.duration {
                if watch.is_some_and(|w| !(w.start..w.end).contains(&tick)) {
                    continue;
                }
                project(self, &births, cam, tick as usize, &mut stamps, &mut effort)?;
                let mut layers: Vec<Sum> = (0..ids.len()).map(|_| Sum::default()).collect();
                for &s in &stamps {
                    layers[s.grain.layer].stamp(s, &mut cells, tick, bg, &mut effort)?;
                }
                let total = |f: fn(&Sum) -> f64| layers.iter().map(f).sum::<f64>();
                let w = total(|s| s.weight);
                if w <= 1e-8 {
                    prev = None;
                    continue;
                }
                let light = total(|s| s.light) / w;
                let jump = prev.map_or(0., |v| (light - v).abs());
                prev = Some(light);
                let weak = total(|s| s.weak) / w;
                let glare = total(|s| s.glare) / w;
                let legibility = total(|s| s.legible) / w;
                let hidden = total(|s| s.hidden) / w;
                // Rank by actual projected contribution to the loss, not
                // by the single dimmest grain at the edge of the viewport.
                let loss = |s: &Sum| s.weight - s.legible + 0.35 * s.weak + 0.25 * s.glare;
                let layer = layers
                    .iter()
                    .enumerate()
                    .max_by(|a, b| loss(a.1).total_cmp(&loss(b.1)))
                    .unwrap()
                    .0;
                let risk = 1. - legibility + 0.35 * weak + 0.25 * glare + 0.35 * jump;
                frames.push(LightFrame {
                    support: w,
                    tick,
                    layer: ids[layer].to_owned(),
                    risk,
                    weak,
                    hidden,
                    glare,
                    jump,
                    legibility,
                    contrast: total(|s| s.contrast) / w,
                });
            }
            let mut windows = Vec::new();
            let mut current = 0;
            for start in (0..self.duration).step_by(span as usize) {
                let end = (start + span).min(self.duration);
                let first = current;
                while current < frames.len() && frames[current].tick < end {
                    current += 1;
                }
                if let Some(w) = window(&frames[first..current], start, end) {
                    windows.push(w);
                }
            }
            views.push(LightView {
                camera: cam.name.clone(),
                summary: window(&frames, 0, self.duration),
                windows,
                frames,
            });
        }
        Ok(LightAudit {
            background,
            span,
            targets: selected.into_iter().map(str::to_owned).collect(),
            views,
        })
    }
}
