//! Paired preview. Both simulations use the same birth seeds. Compare
//! perceived contrast in screen cells, keep the source of the largest
//! individual change and never promote a missing or mixed cell to a gain.
use super::*;
use egui::{Align2, FontId, Pos2, vec2};
use std::collections::BTreeMap;

#[derive(Default)]
struct Cell {
    sum: f64,
    magnitude: f64,
    peak: f64,
    n: usize,
    missing: bool,
    source: Option<(u64, usize)>,
}
impl Cell {
    fn add(&mut self, layer: u64, age: usize, delta: Option<f64>) {
        let Some(v) = delta else {
            self.missing = true;
            self.source = Some((layer, age));
            return;
        };
        if v.abs() < 1e-5 {
            return;
        }
        self.sum += v;
        self.magnitude += v.abs();
        self.n += 1;
        if v.abs() > self.peak {
            self.peak = v.abs();
            self.source = Some((layer, age));
        }
    }
    fn color(&self) -> Color32 {
        if self.missing || self.n == 0 {
            Color32::from_gray(150)
        } else if self.n < 2 || self.sum.abs() < 0.55 * self.magnitude {
            Color32::from_rgb(255, 203, 74)
        } else if self.sum < 0. {
            Color32::from_rgb(255, 87, 93)
        } else {
            Color32::from_rgb(60, 227, 159)
        }
    }
}
pub(in crate::studio) fn key(layer: &str) -> u64 {
    super::layer_key(layer)
}
impl Simulation {
    pub(in crate::studio) fn difference(
        &self,
        other: &Self,
        p: &egui::Painter,
        rect: Rect,
        camera: Camera,
        filter: Filter,
        mouse: Option<Pos2>,
    ) -> Option<(u64, usize)> {
        const GRID: f32 = 16.;
        let mut cells = BTreeMap::<(u32, u32), Cell>::new();
        let aligned = self.visible.len() == other.visible.len() && !self.limited && !other.limited;
        let sources = if self.visible.len() >= other.visible.len() {
            &self.visible
        } else {
            &other.visible
        };
        for (i, v) in sources.iter().enumerate() {
            if !filter.accepts(v) || camera.depth(v.point) >= 24.9 {
                continue;
            }
            let pt = camera.project(rect, v.point).0;
            if !rect.contains(pt) {
                continue;
            }
            let a = (pt - rect.min) / GRID;
            let delta = if aligned {
                let b = &other.visible[i];
                (v.tag == b.tag && v.point == b.point && v.age == b.age && v.size == b.size)
                    .then(|| filter.contrast(b.tint) - filter.contrast(v.tint))
            } else {
                None
            };
            if delta.is_some_and(|d| d.abs() < 1e-5) {
                continue;
            }
            cells
                .entry((a.x as u32, a.y as u32))
                .or_default()
                .add(v.tag.layer, v.age, delta);
        }
        let mut picked = None;
        let paint = p.with_clip_rect(rect);
        for ((x, y), cell) in &cells {
            let block = Rect::from_min_size(
                rect.min + vec2(*x as f32, *y as f32) * GRID,
                Vec2::splat(GRID),
            );
            let highlight = mouse.is_some_and(|m| block.contains(m));
            let color = cell.color();
            paint.rect_filled(
                block.shrink(0.5),
                2.,
                color.gamma_multiply(if highlight { 0.85 } else { 0.49 }),
            );
            if highlight {
                paint.rect_stroke(block, 2., (1., Color32::WHITE), egui::StrokeKind::Inside);
                picked = cell.source;
            }
        }
        paint.text(
            rect.left_bottom() + vec2(14., -48.),
            Align2::LEFT_BOTTOM,
            if cells.is_empty() {
                "当前可见颗粒未检出色差变化"
            } else {
                "预测 · 绿改善  红退步  黄稀疏或分歧  灰不可比  ·  点区块定位发射刻"
            },
            FontId::proportional(13.),
            if filter.background == Some(mcfx::color::Backdrop::Paper) {
                Color32::BLACK
            } else {
                Color32::WHITE
            },
        );
        picked
    }
}

#[test]
fn heat_never_marks_unknown_as_gain_and_tracks_largest_contributor() {
    let mut cell = Cell::default();
    cell.add(8, 2, Some(-0.1));
    cell.add(7, 5, Some(-0.3));
    assert_eq!(cell.source, Some((7, 5)));
    assert!(cell.color().r() > cell.color().g());
    cell.add(7, 0, Some(0.41));
    assert_eq!(cell.color(), Color32::from_rgb(255, 203, 74));
    cell.add(7, 0, None);
    assert_eq!(cell.color(), Color32::from_gray(150));
}
