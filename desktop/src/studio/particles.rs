//! Isolated visual approximation for one viewer. Birth values are cached only
//! while rendering. Directional sites and Gaussian commands follow different rules.
use super::material::Atlas;
use crate::view::{Camera, V};
use anyhow::Result;
use eframe::egui::{self, Color32, Mesh, Rect, Vec2};
use mcfx::effect::{CAPACITY, Effect, Site};
use std::collections::VecDeque;

const MAX_BIRTHS: usize = 65_536;
const HISTORY: usize = 160;
#[derive(Default)]
pub(super) struct Simulation {
    previous: Option<u32>,
    batches: VecDeque<Batch>,
    visible: Vec<Live>,
    pub limited: bool,
}
#[derive(Default)]
struct Batch {
    ready: bool,
    particles: Vec<Birth>,
    clipped: bool,
}
#[derive(Debug, PartialEq)]
struct Birth {
    max_age: u8,
    position: V,
    velocity: V,
    rgb: V,
    size: f32,
    life: usize,
    rod: bool,
}
#[derive(PartialEq, Debug)]
struct Live {
    point: V,
    rod: bool,
    age: usize,
    life: usize,
    tint: Color32,
    size: f32,
}
struct Random(u64);
impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 + 0.5) / 16777216.
    }
    fn normal(&mut self) -> f32 {
        (-2. * self.next().ln()).sqrt() * (self.next() * std::f32::consts::TAU).cos()
    }
}
impl Birth {
    fn new(site: &Site<'_>, rng: &mut Random) -> Self {
        let d = site.dust;
        let mut position = site.position.map(|x| x as f32);
        let mut velocity = d.delta.map(|x| (x * d.speed) as f32);
        if d.count != 0 {
            for (p, s) in position.iter_mut().zip(d.delta) {
                if s != 0. {
                    *p += rng.normal() * s as f32;
                }
            }
            if d.speed != 0. {
                velocity = std::array::from_fn(|_| rng.normal() * d.speed as f32);
            }
        }
        let size = 0.1 + 0.1 * rng.next();
        if d.end_rod {
            return Self {
                max_age: d.max_age(),
                position,
                velocity,
                rgb: [1.; 3],
                size: size * 0.75,
                life: 60 + ((rng.next() * 12.) as usize).min(11),
                rod: true,
            };
        }
        let v = velocity.map(|c| c + rng.next() * 0.8 - 0.4);
        let mag = (rng.next() + rng.next() + 1.) * 0.006
            / v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        velocity = v.map(|c| c * mag);
        velocity[1] += 0.01;
        let lifetime = (8. / (0.2 + 0.8 * rng.next())).floor();
        let brightness = 0.7 + 0.3 * rng.next();
        let scale = d.scale as f32;
        Self {
            max_age: d.max_age(),
            position,
            velocity,
            rgb: d
                .color
                .map(|c| c as f32 * brightness * (0.86 + rng.next() * 0.14)),
            size: size * 0.75 * scale,
            life: ((lifetime * scale) as usize).max(1),
            rod: false,
        }
    }
    fn sample(&self, age: usize) -> Live {
        // v[n+1] = (v[n] - g) * friction, p[n+1] = p[n] + v[n] - g.
        let friction: f32 = if self.rod { 0.91 } else { 0.96 };
        let distance = (1. - friction.powi(age as i32)) / (1. - friction);
        let mut point: V = std::array::from_fn(|i| self.position[i] + self.velocity[i] * distance);
        let mut rgb = self.rgb;
        let t = age as f32 / self.life as f32;
        let fade = (2. * t - 1.).max(0.);
        if self.rod {
            point[1] -= 0.0005 * (age as f32 - distance * friction) / (1. - friction);
            for (c, target) in rgb.iter_mut().zip([0.95, 0.87, 0.79]) {
                *c += (target - *c) * fade;
            }
        }
        let [r, g, b] = rgb.map(|x| (x * 255.) as u8);
        let tint = Color32::from_rgba_unmultiplied(r, g, b, ((1. - fade) * 255.) as u8);
        Live {
            point,
            age,
            rod: self.rod,
            life: self.life,
            tint,
            size: self.size * (1. - t * 0.46),
        }
    }
}
impl Batch {
    fn generate(effect: &Effect, tick: u32, limit: usize, age: usize) -> Result<Self> {
        Ok(Self::from_sites(
            &effect.frame(tick)?,
            tick,
            limit,
            age,
            |i| effect.original_index(tick, i) as u64,
        ))
    }
    fn from_sites(
        sites: &[Site<'_>],
        tick: u32,
        limit: usize,
        age: usize,
        index: impl Fn(usize) -> u64,
    ) -> Self {
        let mut result = Self {
            ready: true,
            ..Default::default()
        };
        for (i, site) in sites.iter().enumerate() {
            if age > site.dust.max_age() as usize {
                continue;
            }
            // Retained sites have the same brightness, lifetime and jitter on both sides.
            let id = (u64::from(tick) << 32) + index(i) + 1;
            let mut rng = Random(id.wrapping_mul(0x9e3779b97f4a7c15));
            let n = site.dust.count.max(1) as usize;
            let take = n.min(limit - result.particles.len());
            result
                .particles
                .extend((0..take).map(|_| Birth::new(site, &mut rng)));
            if take < n {
                result.clipped = true;
                break;
            }
        }
        result
    }
}
impl Simulation {
    pub fn count(&self) -> usize {
        self.visible.len()
    }
    pub fn seek(&mut self, effect: &Effect, tick: u32, duration: u32, looping: bool) -> Result<()> {
        self.reconstruct(
            tick,
            duration,
            looping,
            |s| effect.lifetimes()[s as usize] as usize,
            |s, n, age| Batch::generate(effect, s, n, age),
        )
    }
    #[cfg(test)]
    pub fn scene(
        &mut self,
        doc: &mcfx::scene::Scene,
        lib: &mcfx::scene::Library,
        tick: u32,
        distance: f64,
    ) -> Result<()> {
        self.scene_at(
            doc,
            lib,
            tick,
            mcfx::planning::View::Uniform(Some(distance)),
            1,
        )
    }
    pub fn scene_at(
        &mut self,
        doc: &mcfx::scene::Scene,
        lib: &mcfx::scene::Library,
        tick: u32,
        view: mcfx::planning::View,
        copies: u32,
    ) -> Result<()> {
        self.playback(doc, lib, (tick, &VecDeque::new()), view, copies)
    }
    pub fn playback(
        &mut self,
        doc: &mcfx::scene::Scene,
        lib: &mcfx::scene::Library,
        playback: (u32, &VecDeque<mcfx::scene::runtime::Cursor>),
        view: mcfx::planning::View,
        copies: u32,
    ) -> Result<()> {
        let (tick, history) = playback;
        let now = history.front().map_or(tick, |c| c.elapsed);
        let instance = |s: u32| history.get(now.saturating_sub(s) as usize);
        self.reconstruct(
            now,
            if history.is_empty() {
                doc.duration_ticks
            } else {
                now + 1
            },
            history.is_empty() && doc.looping,
            |s| {
                let s = instance(s).map_or(s, |c| c.pos);
                doc.clips
                    .iter()
                    .filter_map(|c| {
                        let local = c.local(s)?;
                        let e = &lib.get(&c.effect)?.effect;
                        let age = e.lifetimes()[local as usize] as usize;
                        let size =
                            c.parameter(&e.parameters, mcfx::automation::Control::Size, local);
                        Some(if size > 1. && age > 0 {
                            ((age as f64 * size).ceil() as usize).min(160)
                        } else {
                            age
                        })
                    })
                    .max()
                    .unwrap_or(0)
            },
            |s, n, age| {
                let mut ids = Vec::new();
                let sites = if let Some(c) = instance(s) {
                    doc.instance_frame(lib, c, view, Some(&mut ids))?
                } else {
                    doc.indexed_frame(lib, s, view, Some(&mut ids))?
                };
                let mut all = Batch {
                    ready: true,
                    ..Default::default()
                };
                for copy in 0..copies {
                    let mut b = Batch::from_sites(&sites, s, n - all.particles.len(), age, |i| {
                        ids[i] + (u64::from(copy) << 24)
                    });
                    all.particles.append(&mut b.particles);
                    if b.clipped {
                        all.clipped = true;
                        break;
                    }
                }
                Ok(all)
            },
        )
    }
    pub fn flight(&mut self, run: &mcfx::flight::Playback, t: u32, rounds: u32) -> Result<()> {
        let period = run.rows.len();
        self.reconstruct(
            t,
            period as u32 * rounds,
            false,
            |_| HISTORY,
            |s, n, age| {
                Ok(Batch::from_sites(
                    &run.rows[s as usize % period].sites,
                    s,
                    n,
                    age,
                    |i| i as u64,
                ))
            },
        )
    }
    pub fn battle(
        &mut self,
        battle: &mcfx::battle::Battle,
        roster: &mcfx::battle::Roster,
        run: &mcfx::battle::Run,
        t: u32,
    ) -> Result<()> {
        self.reconstruct(
            t,
            run.rows.len() as u32,
            false,
            |s| {
                if run.rows[s as usize].commands > 0 {
                    HISTORY
                } else {
                    0
                }
            },
            |s, n, age| {
                let sites = run.frame(battle, roster, s)?;
                Ok(Batch::from_sites(&sites, s, n, age, |i| i as u64))
            },
        )
    }
    fn reconstruct(
        &mut self,
        tick: u32,
        duration: u32,
        looping: bool,
        life_at: impl Fn(u32) -> usize,
        generate: impl Fn(u32, usize, usize) -> Result<Batch>,
    ) -> Result<()> {
        if self.previous == Some(tick) {
            return Ok(());
        }
        let incremental = self
            .previous
            .is_some_and(|prev| tick == prev + 1 || (looping && tick == 0 && prev + 1 == duration));
        if !incremental {
            self.batches.clear();
        }
        self.previous = None;
        self.limited = false;
        self.visible.clear();
        let mut remaining = MAX_BIRTHS;
        let mut live = [0; 2];
        let back = if looping {
            HISTORY
        } else {
            HISTORY.min(tick as usize)
        };
        for age in 0..=back {
            let start = (i64::from(tick) - age as i64).rem_euclid(i64::from(duration)) as u32;
            let life = life_at(start);
            let expired = life == 0 || age > life || (!looping && tick - age as u32 >= duration);
            if age == 0 {
                self.batches.push_front(Batch::default());
            } else if self.batches.len() == age {
                self.batches.push_back(Batch::default());
            }
            if expired {
                self.batches[age] = Batch::default();
                continue;
            }
            // A long-lived rod must not reserve the entire batch of short-lived
            // dust. Use the same bound on sequential playback and direct seeks.
            let batch = &mut self.batches[age];
            batch.particles.retain(|b| age <= b.max_age as usize);
            if !batch.ready || (batch.clipped && batch.particles.len() < remaining) {
                *batch = generate(start, remaining, age)?;
            }
            let take = remaining.min(batch.particles.len());
            for b in batch.particles.iter().take(take) {
                if age > b.life {
                    continue;
                }
                let n = &mut live[usize::from(b.rod)];
                if *n >= CAPACITY {
                    self.limited = true;
                    continue;
                }
                *n += 1;
                self.visible.push(b.sample(age));
            }
            remaining -= take;
            if remaining == 0 || batch.clipped {
                self.limited = true;
                self.batches.truncate(age + 1);
                break;
            }
        }
        self.batches.truncate(back + 1);
        self.previous = Some(tick);
        Ok(())
    }
    pub fn paint(&self, ui: &egui::Ui, rect: Rect, camera: Camera, atlas: &Atlas) {
        let mut mesh = Mesh::with_texture(atlas.texture.id());
        let mut order: Vec<_> = self
            .visible
            .iter()
            .map(|v| (camera.depth(v.point), v))
            .collect();
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (depth, v) in order {
            if depth >= 24.9 {
                continue;
            }
            let (p, k) = camera.project(rect, v.point);
            let diameter = (k * v.size * if atlas.local { 1.25 } else { 1.82 }).clamp(1., 360.);
            let dest = Rect::from_center_size(p, Vec2::splat(diameter));
            if !rect.intersects(dest) {
                continue;
            }
            let uv = atlas.uv(v.rod, v.age, v.life);
            mesh.add_rect_with_uv(dest, uv, v.tint);
        }
        ui.painter_at(rect).add(egui::Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{BURST, ORRERY};
    #[test]
    fn seeking_reconstructs_history_across_wrap_and_decay() -> Result<()> {
        for src in [BURST, ORRERY] {
            let e = Effect::parse(src)?;
            let mut run = Simulation::default();
            for t in [98, 99, 0, 1, 2, 9, 10, 11, 12, 35, 32, 0] {
                run.seek(&e, t, 100, true)?;
                let mut direct = Simulation::default();
                direct.seek(&e, t, 100, true)?;
                assert!(direct.visible == run.visible, "different at {t}");
                assert!(!run.limited);
            }
        }
        let e = Effect::parse(BURST)?;
        let mut sim = Simulation::default();
        sim.seek(&e, 0, 100, false)?;
        assert_eq!(sim.count(), 444);
        sim.seek(&e, 5, 100, false)?;
        assert!(
            sim.visible.iter().filter(|p| p.rod).all(|p| p
                .point
                .iter()
                .map(|v| v * v)
                .sum::<f32>()
                > 0.2)
        );
        sim.seek(&e, 90, 100, false)?;
        assert_eq!(sim.count(), 0);
        Ok(())
    }
    #[test]
    fn huge_gaussian_counts_and_single_tick_loops_are_bounded() -> Result<()> {
        let mut d: serde_json::Value = serde_json::from_slice(BURST)?;
        d["emitters"][3]["output"]["count"]["const"] = serde_json::json!(i32::MAX);
        let e = Effect::parse(&serde_json::to_vec(&d)?)?;
        let mut sim = Simulation::default();
        sim.seek(&e, 18, 100, true)?;
        assert!(sim.limited && sim.count() <= CAPACITY as usize * 2);
        assert_eq!(sim.batches[0].particles.len(), MAX_BIRTHS);
        Ok(())
    }
}
