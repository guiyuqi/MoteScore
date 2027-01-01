//! The same 720p cameras and age distribution as the main screen audit.
//! Only expand the history that could still be present at each contact phase.
use super::{CAMERAS, Effect, Windows};
use crate::{
    color::{Backdrop, difference, oklab},
    effect::cadence::screen::{Camera, standard_cameras, survival},
};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
pub struct Frame {
    pub tick: u32,
    pub offset: i32,
    pub score: f64,
    /// Expected projected particle area, not a measured pixel count.
    pub support: f64,
    pub visible: f64,
    pub overlap: f64,
    pub occlusion: f64,
    /// Fraction hidden by other contacts of this same response.
    pub interference: f64,
    pub overpaint: f64,
    pub contrast: f64,
    pub active: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub camera: String,
    pub score: f64,
    pub worst_tick: Option<u32>,
    pub worst: f64,
    pub frames: Vec<Frame>,
}

#[derive(Clone, Copy)]
struct Grain {
    p: [f64; 3],
    target: bool,
    sibling: bool,
    scale: f64,
    life: f64,
    contrast: f64,
}

#[derive(Default, Clone, Copy)]
struct Cell {
    target: f64,
    other: f64,
    sibling: f64,
}
const W: usize = 640;
const H: usize = 360;
const PX: f64 = 2.;

struct Projector {
    cells: Vec<Cell>,
    used: Vec<usize>,
    effort: u64,
}
impl Projector {
    fn project(
        &mut self,
        camera: &Camera,
        grains: &[Grain],
        tick: u32,
        offset: i32,
    ) -> Result<Frame> {
        let mut stamps = Vec::new();
        let f = 360. / (camera.fov.to_radians() * 0.5).tan();
        let mut active = false;
        for g in grains {
            active |= g.target;
            if let Some([x, y, z]) = camera.project(g.p, tick, 1) {
                let radius = g.scale * 0.05 * f / z;
                if x + radius > 0. && y + radius > 0. && x - radius < 1280. && y - radius < 720. {
                    stamps.push((z, x, y, radius, g));
                }
            }
        }
        stamps.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut support = 0.;
        let mut visible = 0.;
        let mut overlap = 0.;
        let mut occlusion = 0.;
        let mut interference = 0.;
        let mut overpaint = 0.;
        let mut contrast = 0.;
        for (_, x, y, r, g) in stamps {
            let left = (x - r) / PX;
            let right = (x + r) / PX;
            let top = (y - r) / PX;
            let bottom = (y + r) / PX;
            let xs = left.floor() as usize..W.min(right.ceil() as usize);
            let ys = top.floor() as usize..H.min(bottom.ceil() as usize);
            self.effort += (xs.len() * ys.len()) as u64;
            ensure!(
                self.effort <= 40_000_000,
                "事件投影工作量过大，请缩小颗粒或减少观察阶段"
            );
            for j in ys {
                let h = bottom.min(j as f64 + 1.) - top.max(j as f64);
                for i in xs.clone() {
                    let a = (h * (right.min(i as f64 + 1.) - left.max(i as f64)) * g.life)
                        .clamp(0., 1.);
                    if a <= 0. {
                        continue;
                    }
                    let k = j * W + i;
                    let cell = &mut self.cells[k];
                    if cell.target + cell.other == 0. {
                        self.used.push(k);
                    }
                    let through = 1. - cell.target - cell.other;
                    let seen = a * through.max(0.);
                    if g.target {
                        support += a;
                        overlap += a * cell.target;
                        occlusion += a * cell.other;
                        interference += a * cell.sibling;
                        visible += seen;
                        contrast += seen * g.contrast;
                        cell.target += seen;
                    } else {
                        overpaint += a * cell.target;
                        cell.other += seen;
                        if g.sibling {
                            cell.sibling += seen;
                        }
                    }
                }
            }
        }
        for i in self.used.drain(..) {
            self.cells[i] = Cell::default();
        }
        let contrast = contrast / visible.max(1e-9);
        let overpaint = (overpaint / visible.max(1e-9)).min(1.);
        let overlap = overlap / support.max(1e-9);
        let occlusion = occlusion / support.max(1e-9);
        let visibility = visible / support.max(1e-9);
        let visible = visible * PX * PX;
        let coverage = visible / (visible + 36.);
        // Saturating area, separation and foreground contrast. A change cannot
        // win by stacking all the dust at one spot, nor by blotting out a wing.
        let score = (0.4 * coverage + 0.6 * visibility) * contrast * (1. - 0.24 * overpaint);
        Ok(Frame {
            tick,
            offset,
            active,
            support: support * PX * PX,
            visible,
            contrast,
            occlusion,
            interference: interference / support.max(1e-9),
            overlap,
            overpaint,
            score,
        })
    }
}

pub(super) fn views(fx: &Effect, w: &Windows, emitter: &str) -> Result<Vec<View>> {
    let cams = standard_cameras();
    let mut views: Vec<_> = CAMERAS
        .iter()
        .map(|name| View {
            camera: name.to_string(),
            score: 0.,
            worst: 0.,
            worst_tick: None,
            frames: Vec::new(),
        })
        .collect();
    let mut projector = Projector {
        cells: vec![Cell::default(); W * H],
        used: vec![],
        effort: 0,
    };
    let mut births = BTreeMap::new();
    let bgs = [Backdrop::Ink, Backdrop::Paper].map(|b| oklab(b.rgb()));
    for (&tick, &offset) in w.ticks.iter().zip(&w.offsets) {
        let mut grains = Vec::new();
        for age in 0..=if fx.looping { 160 } else { tick.min(160) } {
            // The decay checkpoint may fall after the last scheduled birth.
            if !fx.looping && tick - age >= fx.duration {
                continue;
            }
            let t = (tick + fx.duration - age % fx.duration) % fx.duration;
            let row = match births.entry(t) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => e.insert(fx.frame(t)?),
            };
            projector.effort += row.len() as u64;
            ensure!(
                projector.effort <= 40_000_000,
                "观察负载过高，请减少观察阶段"
            );
            for s in row {
                if !s.dust.kind.dust() {
                    continue;
                }
                let scale = s.dust.scale;
                let life = survival(fx, scale, age);
                if life <= 0. {
                    continue;
                }
                let mut p = s.position;
                p[1] += 0.003 * age as f64;
                let target =
                    s.emitter == emitter && fx.ride_plan.owns(&w.event, w.occurrence, t, s.index);
                let contrast = if target {
                    let lab = oklab(s.dust.color);
                    bgs.map(|bg| {
                        let d = difference(lab, bg);
                        d / (d + 0.18)
                    })
                    .into_iter()
                    .sum::<f64>()
                        * 0.5
                } else {
                    0.
                };
                ensure!(grains.len() < 100_000, "单刻投影过大，请缩小观察范围");
                grains.push(Grain {
                    p,
                    target,
                    sibling: !target && s.emitter == emitter,
                    scale,
                    life,
                    contrast,
                });
            }
        }
        for (v, camera) in views.iter_mut().zip(&cams) {
            v.frames
                .push(projector.project(camera, &grains, tick, offset)?);
        }
    }
    for v in &mut views {
        let mut count = 0;
        for f in &v.frames {
            if f.active {
                count += 1;
                v.score += f.score;
                if v.worst_tick.is_none() || f.score < v.worst {
                    v.worst_tick = Some(f.tick);
                    v.worst = f.score;
                }
            }
        }
        v.score /= f64::from(count.max(1));
    }
    Ok(views)
}
