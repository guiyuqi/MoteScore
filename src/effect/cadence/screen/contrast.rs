//! One common picture for all visible dust layers. Geometrical coverage uses
//! per-curve probes independently. This pass estimates what remains legible
//! against a specified background in the presence of *other* strokes.
use super::{Camera, survival};
use crate::{
    color::{Backdrop, Rgb, difference, oklab},
    effect::Effect,
};
use anyhow::{Result, ensure};
use serde::Serialize;
const PX: f64 = 4.;
const W: usize = 320;
const H: usize = 180;
const MAX_AGE: usize = 160;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Readability {
    pub background: Backdrop,
    pub frames: u32,
    pub lightness: f64,
    pub contrast: f64,
    pub weak_fraction: f64,
    pub occlusion: f64,
    pub separation: Option<f64>,
    pub glare: f64,
    pub flicker: f64,
    pub weak_tick: Option<u32>,
    pub available: f64,
    pub effective_coverage: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Grain {
    pub pos: Rgb,
    pub scale: f64,
    pub layer: usize,
    pub lab: Rgb,
    pub target: bool,
}

#[derive(Default, Clone, Copy)]
struct Cell {
    epoch: u32,
    opacity: f64,
    front: usize,
    lab: Rgb,
    peak: f64,
}
#[derive(Default)]
struct Sum {
    weight: f64,
    light: f64,
    contrast: f64,
    weak: f64,
    hidden: f64,
    pairs: f64,
    separation: f64,
    glare: f64,
    legible: f64,
}
#[derive(Clone, Copy)]
struct Stamp {
    center: [f64; 3],
    radius: f64,
    life: f64,
    grain: Grain,
}

impl Sum {
    // Track the nearest different layer and its expected opacity on a
    // four-pixel grid. Subpixel footprints retain their fractional area.
    fn stamp(
        &mut self,
        s: Stamp,
        cells: &mut [Cell],
        t: u32,
        bg: Rgb,
        effort: &mut u64,
    ) -> Result<()> {
        let [x, y, _] = s.center;
        let r = s.radius;
        let [left, top, right, bottom] = [(x - r) / PX, (y - r) / PX, (x + r) / PX, (y + r) / PX];
        let xmax = (right.ceil() as usize).min(W);
        let ymax = (bottom.ceil() as usize).min(H);
        let (xmin, ymin) = (left.max(0.) as usize, top.max(0.) as usize);
        *effort += (xmax.saturating_sub(xmin) * ymax.saturating_sub(ymin)) as u64;
        ensure!(
            *effort <= 90_000_000,
            "合成分析超出上限，请减少机位或离主体远些"
        );
        let g = s.grain;
        let contrast = difference(g.lab, bg).min(1.);
        for j in ymin..ymax {
            let h = bottom.min((j + 1) as f64) - top.max(j as f64);
            for i in xmin..xmax {
                let a = (right.min((i + 1) as f64) - left.max(i as f64)) * h * s.life;
                if a <= 0. {
                    continue;
                }
                let cell = &mut cells[j * W + i];
                if cell.epoch != t + 1 {
                    *cell = Cell {
                        epoch: t + 1,
                        front: g.layer,
                        lab: g.lab,
                        ..Cell::default()
                    };
                }
                let other = cell.front != g.layer;
                if g.target {
                    let occlusion = if other { cell.opacity } else { 0. };
                    let overlap = a * occlusion;
                    self.weight += a;
                    self.light += a * g.lab[0];
                    self.contrast += a * contrast;
                    if contrast < 0.18 {
                        self.weak += a;
                    }
                    self.hidden += overlap;
                    self.pairs += overlap;
                    if other {
                        self.separation += overlap * difference(cell.lab, g.lab);
                    }
                    if g.lab[0] > 0.85 {
                        self.glare += a * cell.peak;
                    }
                    // Contrast saturates gradually. A bright dot against a
                    // bright sky should not be rewarded for its absolute RGB.
                    self.legible += (a - overlap) * contrast / (contrast + 0.18);
                }
                if g.lab[0] > 0.85 {
                    cell.peak += a * (1. - cell.peak);
                }
                if cell.opacity < 0.08 && a > cell.opacity {
                    cell.front = g.layer;
                    cell.lab = g.lab;
                }
                cell.opacity += a * (1. - cell.opacity);
            }
        }
        Ok(())
    }
}
mod lighting;
pub use lighting::{LightAudit, LightFrame, LightView, LightWindow};

fn project(
    fx: &Effect,
    births: &[Vec<Grain>],
    camera: &Camera,
    t: usize,
    stamps: &mut Vec<Stamp>,
    effort: &mut u64,
) -> Result<()> {
    let view = camera.at(t as u32, fx.duration);
    stamps.clear();
    let max_age = if fx.looping { MAX_AGE } else { MAX_AGE.min(t) };
    for age in 0..=max_age {
        let idx = (t + births.len() - age % births.len()) % births.len();
        for &g in &births[idx] {
            *effort += 1;
            ensure!(
                *effort <= 90_000_000,
                "合成分析超出上限，请减少机位或粒子数"
            );
            if age as f64 > 40. * g.scale {
                continue;
            }
            let life = survival(fx, g.scale, age as u32).clamp(0., 1.);
            if life <= 0. {
                continue;
            }
            let mut p = g.pos;
            p[1] += 0.003 * age as f64;
            let Some(center @ [x, y, z]) = view.project(p) else {
                continue;
            };
            let radius = g.scale * 0.05 * view.focal / z;
            if x + radius <= 0. || x - radius >= 1280. || y + radius <= 0. || y - radius >= 720. {
                continue;
            }
            ensure!(stamps.len() < 100_000, "单刻合成点过多，请减少参与层");
            stamps.push(Stamp {
                center,
                radius,
                life,
                grain: g,
            });
        }
    }
    stamps.sort_by(|a, b| a.center[2].total_cmp(&b.center[2]));

    Ok(())
}
pub(super) fn study(
    fx: &Effect,
    births: &[Vec<Grain>],
    camera: &Camera,
    background: Backdrop,
    gap: f64,
    effort: &mut u64,
) -> Result<Readability> {
    let bg = oklab(background.rgb());
    let mut cells = vec![Cell::default(); W * H];
    let mut stamps = Vec::new();
    let mut out = Readability {
        background,
        ..Readability::default()
    };
    let mut total = Sum::default();
    let mut weakest = f64::INFINITY;
    let mut prev: Option<f64> = None;
    let mut jumps = 0;
    for t in 0..births.len() {
        project(fx, births, camera, t, &mut stamps, effort)?;
        let w = total.weight;
        let light = total.light;
        let legible = total.legible;
        for &s in &stamps {
            total.stamp(s, &mut cells, t as u32, bg, effort)?;
        }
        let delta = total.weight - w;
        if delta <= 1e-8 {
            prev = None;
            continue;
        }
        let value = (total.light - light) / delta;
        if let Some(old) = prev {
            out.flicker += (old - value).abs();
            jumps += 1;
        }
        prev = Some(value);
        let score = (total.legible - legible) / delta;
        if score < weakest {
            weakest = score;
            out.weak_tick = Some(t as u32);
        }
        out.frames += 1;
    }
    let w = total.weight.max(1e-9);
    out.lightness = total.light / w;
    out.contrast = total.contrast / w;
    out.weak_fraction = total.weak / w;
    out.occlusion = total.hidden / w;
    out.glare = total.glare / w;
    out.flicker /= jumps.max(1) as f64;
    out.separation = (total.pairs > 1e-8).then(|| total.separation / total.pairs);
    out.available = total.legible / w;
    out.effective_coverage = out.available * (1. - gap);
    Ok(out)
}
