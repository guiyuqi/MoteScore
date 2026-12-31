//! Read the final, possibly distance-thinned material exposures. Reuse the
//! contour probes, but evaluate the *actual* grain instead of the generous
//! radius used by the scheduling optimizer.
use super::{
    Camera, Settings,
    contrast::{self, Grain, Readability},
    measure::{Dot, Row, footprint},
    standard_cameras,
};
use crate::color::{Backdrop, oklab};
use crate::effect::{Effect, PROTECTED_INDEX, cadence::motion::Sample};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::collections::BTreeMap;

pub fn refine_cameras() -> Vec<Camera> {
    let mut cameras = standard_cameras();
    cameras.insert(
        1,
        Camera {
            name: "远景".into(),
            eye: [0., 3.22, 20.],
            ..Camera::default()
        },
    );
    cameras
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Fidelity {
    pub readability: Readability,
    pub camera: String,
    pub exposures: u64,
    pub visible_births: u64,
    pub mean_diameter_px: f64,
    pub mean_gap: f64,
    pub longest_px: f64,
    pub missing_ticks: u32,
    pub tick: u32,
    pub layer: String,
    pub copy: u32,
    pub arc: [f64; 2],
}

impl Effect {
    /// An empty target list means all visible stroke layers. Each exposed
    /// stroke/copy has equal weight, regardless of how many grains it emitted.
    /// Reference targets that are outside the frustum never reduce the score.
    pub fn refine_views(&self, layers: &[String], cameras: &[Camera]) -> Result<Vec<Fidelity>> {
        self.appearance_views(layers, cameras, Backdrop::default())
    }
    pub fn appearance_views(
        &self,
        layers: &[String],
        cameras: &[Camera],
        background: Backdrop,
    ) -> Result<Vec<Fidelity>> {
        ensure!((1..=6).contains(&cameras.len()), "外观对照需要一至六个机位");
        for c in cameras {
            c.validate()?
        }
        let mut lookup = BTreeMap::new();
        let mut selected = Vec::new();
        let mut effort = 0u64;
        for e in &self.emitters {
            if let Some(pen) = &e.geometry.stroke
                && e.show_source()
                && (layers.is_empty() || layers.contains(&e.id))
            {
                effort += u64::from(self.duration)
                    * pen.ids.len().max(4) as u64
                    * u64::from(e.placement.copies());
                lookup.insert(e.id.as_str(), selected.len());
                selected.push((e, pen));
            }
        }
        let whole = self.unified_light()
            || self
                .emitters
                .iter()
                .any(|e| layers.contains(&e.id) && e.geometry.stroke.is_none());
        ensure!(
            if whole {
                layers
                    .iter()
                    .all(|s| self.emitters.iter().any(|e| e.id == *s))
            } else {
                !selected.is_empty() && layers.iter().all(|s| lookup.contains_key(s.as_str()))
            },
            "请选择可见的笔触图层"
        );
        ensure!(
            effort * cameras.len() as u64 <= 2_000_000 && self.counts.total <= 1_000_000,
            "外观投影超出分析上限，请减少分析图层、点数或机位"
        );
        let mut births = selected
            .iter()
            .map(|(e, _)| {
                vec![vec![Vec::<Dot>::new(); self.duration as usize]; e.placement.copies() as usize]
            })
            .collect::<Vec<_>>();
        let mut picture = vec![Vec::new(); self.duration as usize];
        let mut layer_ids = BTreeMap::new();
        for t in 0..self.duration {
            let (mut sites, slots) = if whole {
                (self.raw_frame(t, true)?, vec![])
            } else {
                self.material_frame(t)?
            };
            if !whole && self.contacts.is_none() {
                self.temporal.apply(t, &mut sites, false);
                if let Some(p) = &self.finish_pass {
                    p.apply(t, &mut sites)
                }
            }
            let offset = self.offset(t);
            for (i, s) in sites.iter().enumerate() {
                if self
                    .output
                    .as_ref()
                    .is_some_and(|o| o.kept[t as usize].binary_search(&(i as u32)).is_err())
                {
                    continue;
                }
                let matching = lookup.get(s.emitter).copied();
                let main = if whole {
                    crate::effect::stroke::palette::light::Part::Material.matches(s.index)
                } else {
                    slots
                        .binary_search_by_key(&self.focus_origin(t, i), |m| m.ordinal)
                        .is_ok()
                };
                let pos = std::array::from_fn(|j| s.position[j] + offset[j]);
                if s.dust.kind == crate::particle::Kind::Dust || whole && s.dust.kind.tint() {
                    let index = layer_ids.len();
                    let layer = *layer_ids.entry(s.emitter).or_insert(index);
                    picture[t as usize].push(Grain {
                        pos,
                        scale: s.dust.scale,
                        layer,
                        lab: oklab(s.dust.color),
                        target: if whole {
                            layers.is_empty() || layers.iter().any(|l| l == s.emitter)
                        } else {
                            matching.is_some() && main
                        },
                    });
                }
                let Some(k) = matching.filter(|_| main) else {
                    continue;
                };
                let copy = (s.index & !PROTECTED_INDEX) as usize / selected[k].1.ids.len();
                if let Some(rows) = births[k].get_mut(copy) {
                    rows[t as usize].push(Dot {
                        position: pos,
                        scale: s.dust.scale,
                    });
                }
            }
        }
        let mut summaries = cameras
            .iter()
            .map(|c| Fidelity {
                camera: c.name.clone(),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        let mut work = 0usize;
        for ((e, pen), copies) in selected.into_iter().zip(births) {
            let marks = pen.cadence_marks();
            let start = e.schedule.ticks().next().unwrap_or(0);
            let end = e.schedule.ticks().last().unwrap_or(start);
            let rules = e
                .cadence
                .as_ref()
                .and_then(|c| c.screen.as_ref())
                .map(|s| s.rules.clone())
                .unwrap_or_default();
            for (copy, by_tick) in copies.into_iter().enumerate() {
                let samples = (0..self.duration)
                    .map(|t| {
                        let mut sample = Sample::default();
                        if (start..=end).contains(&t) || e.paints(t) {
                            sample.order = e.select_material(t, true).indices(copy).collect();
                        }
                        sample
                    })
                    .collect::<Vec<_>>();
                for (summary, cam) in summaries.iter_mut().zip(cameras) {
                    let cfg = Settings {
                        cameras: vec![Camera {
                            weight: 1.,
                            ..cam.clone()
                        }],
                        min_px: 0.1,
                        radius_px: 0.,
                        spacing_px: 2.,
                        rules: rules.clone(),
                        ..Settings::default()
                    };
                    let mut rows = samples
                        .iter()
                        .enumerate()
                        .map(|(t, s)| {
                            Row::build_copy(self, e, s, &marks, t as u32, &cfg, copy as u32)
                        })
                        .collect::<Vec<_>>();
                    for (t, row) in by_tick.iter().enumerate() {
                        if row.is_empty() {
                            continue;
                        }
                        let proj = cam.at(t as u32, self.duration);
                        for &dot in row {
                            if let Some([x, y, z]) = proj.project(dot.position)
                                && (0.0..1280.).contains(&x)
                                && (0.0..720.).contains(&y)
                            {
                                summary.visible_births += 1;
                                summary.mean_diameter_px += dot.scale * 0.1 * proj.focal / z;
                            }
                            let forecast = (40. * dot.scale).ceil() as u32;
                            work += forecast as usize + 1;
                            ensure!(
                                work <= 12_000_000,
                                "外观余辉投影超出上限，请减少选中的笔触或机位"
                            );
                            footprint(self, &mut rows, &cfg, forecast, t, dot, 1);
                        }
                    }
                    for (t, m) in Row::timeline(&rows, self.looping).into_iter().enumerate() {
                        if !m.active {
                            continue;
                        }
                        summary.exposures += 1;
                        summary.mean_gap += m.after;
                        summary.missing_ticks = summary.missing_ticks.max(m.missing_ticks);
                        if m.longest_px > summary.longest_px {
                            summary.longest_px = m.longest_px;
                            summary.tick = t as u32;
                            summary.layer = e.id.clone();
                            summary.copy = copy as u32;
                            summary.arc = m.arc;
                        }
                    }
                }
            }
        }
        let mut effort = 0;
        for (s, camera) in summaries.iter_mut().zip(cameras) {
            s.mean_diameter_px /= s.visible_births.max(1) as f64;
            s.mean_gap /= s.exposures.max(1) as f64;
            s.readability =
                contrast::study(self, &picture, camera, background, s.mean_gap, &mut effort)?;
            // Non-stroke emitters have no reference curve or contour gaps.
            if whole && s.exposures == 0 {
                s.exposures = u64::from(s.readability.frames);
            }
        }
        Ok(summaries)
    }
}
