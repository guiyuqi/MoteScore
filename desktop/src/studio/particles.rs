//! Isolated visual approximation for one viewer. Birth values are cached only
//! while rendering. Directional sites and Gaussian commands follow different rules.
use super::material::Atlas;
use crate::view::{Camera, V};
use anyhow::Result;
use eframe::egui::{self, Color32, Mesh, Rect, Vec2};
use mcfx::effect::{CAPACITY, Effect, PROTECTED_INDEX, RELEASE_INDEX, Site, focus};
use mcfx::particle::{Kind, Params};
use std::collections::{HashSet, VecDeque};

pub(super) mod delta;
mod readability;
pub(super) use readability::Filter;
use readability::Tag;
const MAX_BIRTHS: usize = 65_536;
const HISTORY: usize = 160;
#[derive(Default)]
pub(super) struct Simulation {
    previous: Option<u32>,
    cadence_compare: bool,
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
    tag: Tag,
    max_age: u8,
    position: V,
    velocity: V,
    params: Params,
    rgb: V,
    size: f32,
    life: usize,
    kind: Kind,
}
#[derive(PartialEq, Debug)]
struct Live {
    tag: Tag,
    params: Params,
    point: V,
    kind: Kind,
    age: usize,
    life: usize,
    tint: Color32,
    texture_tint: Color32,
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
        if !d.kind.dust() && d.kind != Kind::EndRod {
            let u = rng.next();
            let life = d
                .kind
                .profile()
                .ages
                .iter()
                .take_while(|a| a[0] > u)
                .count()
                .saturating_sub(1);
            let noise = match d.kind {
                Kind::Block | Kind::Item => 0.07,
                Kind::Snow | Kind::Poof | Kind::Crit | Kind::Enchanted => 0.025,
                Kind::Sweep | Kind::Flash => 0.,
                _ => 0.002,
            };
            for v in &mut velocity {
                *v += rng.normal() * noise;
            }
            return Self {
                tag: Tag::read(site),
                max_age: d.max_age(),
                position,
                velocity,
                life,
                kind: d.kind,
                params: d.params,
                rgb: d.color.map(|x| x as f32),
                size: size / 0.15,
            };
        }
        if d.kind == Kind::EndRod {
            return Self {
                tag: Tag::read(site),
                max_age: d.max_age(),
                position,
                velocity,
                rgb: [1.; 3],
                size: size * 0.75,
                life: 60 + ((rng.next() * 12.) as usize).min(11),
                kind: d.kind,
                params: d.params,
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
            tag: Tag::read(site),
            max_age: d.max_age(),
            position,
            velocity,
            rgb: d
                .color
                .map(|c| c as f32 * brightness * (0.86 + rng.next() * 0.14)),
            size: size * 0.75 * scale,
            life: ((lifetime * scale) as usize).max(1),
            kind: d.kind,
            params: d.params,
        }
    }
    fn sample(&self, age: usize) -> Live {
        if !self.kind.dust() && self.kind != Kind::EndRod {
            let [_, dy, travel, base, a, r, g, b] = self.kind.profile().ages[age];
            let mut point: V =
                std::array::from_fn(|i| self.position[i] + self.velocity[i] * travel);
            point[1] += dy;
            let alpha = if let Params::Alpha(v) = self.params {
                a * v as f32
            } else {
                a
            };
            let rgba = |color: V| {
                let [r, g, b] = color.map(|x| (x * 255.) as u8);
                Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.) as u8)
            };
            let texture_tint = rgba(if self.kind.tint() {
                self.rgb
            } else {
                [r, g, b]
            });
            let tint = match self.kind {
                Kind::Smoke
                | Kind::LargeSmoke
                | Kind::WhiteSmoke
                | Kind::Cloud
                | Kind::Crit
                | Kind::Enchanted
                | Kind::Poof => texture_tint,
                _ => rgba(self.rgb),
            };
            return Live {
                tag: self.tag,
                params: self.params,
                point,
                kind: self.kind,
                age,
                life: self.life,
                tint,
                texture_tint,
                size: base * self.size,
            };
        }
        // v[n+1] = (v[n] - g) * friction, p[n+1] = p[n] + v[n] - g.
        let friction: f32 = if self.kind == Kind::EndRod {
            0.91
        } else {
            0.96
        };
        let distance = (1. - friction.powi(age as i32)) / (1. - friction);
        let mut point: V = std::array::from_fn(|i| self.position[i] + self.velocity[i] * distance);
        let mut rgb = self.rgb;
        let t = age as f32 / self.life as f32;
        let fade = (2. * t - 1.).max(0.);
        if self.kind == Kind::EndRod {
            point[1] -= 0.0005 * (age as f32 - distance * friction) / (1. - friction);
            for (c, target) in rgb.iter_mut().zip([0.95, 0.87, 0.79]) {
                *c += (target - *c) * fade;
            }
        }
        if let Params::Transition(target) = self.params {
            for (channel, end) in rgb.iter_mut().zip(target) {
                *channel += (end as f32 - *channel) * t;
            }
        }
        let [r, g, b] = rgb.map(|x| (x * 255.) as u8);
        let tint = Color32::from_rgba_unmultiplied(r, g, b, ((1. - fade) * 255.) as u8);
        Live {
            tag: self.tag,
            params: self.params,
            point,
            age,
            kind: self.kind,
            life: self.life,
            tint,
            texture_tint: tint,
            size: self.size * (1. - t * 0.46),
        }
    }
}
impl Batch {
    fn generate(
        effect: &Effect,
        tick: u32,
        limit: usize,
        age: usize,
        cadence_compare: bool,
    ) -> Result<Self> {
        let sites = effect.frame(tick)?;
        let mut body = cadence_compare.then(HashSet::new);
        Ok(Self::from_sites(&sites, tick, limit, age, |i| {
            let site = &sites[i];
            // Cadence can shift every subsequent layer's frame offset. A
            // protected contour point is still the same material point.
            // Released samples, mounts and repeated trail indices retain
            // their individual command seeds.
            let point = site.index & !PROTECTED_INDEX;
            if let Some(body) = &mut body
                && point & RELEASE_INDEX == 0
                && focus::track(point).is_none()
                && body.insert((site.emitter, point))
            {
                return (layer_key(site.emitter) >> 1) ^ u64::from(point);
            }
            effect.original_index(tick, i) as u64
        }))
    }
    fn from_sites(
        sites: &[Site<'_>],
        tick: u32,
        limit: usize,
        age: usize,
        mut index: impl FnMut(usize) -> u64,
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
fn layer_key(id: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}
impl Simulation {
    pub(super) fn stroke_dots(
        &self,
        layer: &str,
    ) -> impl Iterator<Item = (V, f32, usize, f32)> + '_ {
        let key = layer_key(layer);
        self.visible
            .iter()
            .filter(move |v| v.tag.layer == key)
            .map(|v| {
                let [r, g, b, _] = v.tint.to_array();
                let light = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.;
                (v.point, v.size, v.age, light)
            })
    }
    pub fn count(&self) -> usize {
        self.visible.len()
    }
    pub fn seek(&mut self, effect: &Effect, tick: u32, duration: u32, looping: bool) -> Result<()> {
        self.seek_stroke(effect, tick, duration, looping, false)
    }
    pub(super) fn seek_stroke(
        &mut self,
        effect: &Effect,
        tick: u32,
        duration: u32,
        looping: bool,
        cadence_compare: bool,
    ) -> Result<()> {
        if self.cadence_compare != cadence_compare {
            // F6 can switch modes while paused. Rebuild all surviving births
            // even if the playhead did not move.
            self.previous = None;
            self.cadence_compare = cadence_compare;
        }
        self.reconstruct(
            tick,
            duration,
            looping,
            |s| effect.lifetimes()[s as usize] as usize,
            |s, n, age| Batch::generate(effect, s, n, age, cadence_compare),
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
        let mut live = [0; 3];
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
                let n = &mut live[b.kind.queue()];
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
        self.filtered(ui, rect, camera, atlas, Filter::default());
    }
    pub fn filtered(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        camera: Camera,
        atlas: &Atlas,
        filter: Filter,
    ) {
        self.projected(ui, rect, atlas, filter, |point| {
            let depth = camera.depth(point);
            if depth >= 24.9 {
                return None;
            }
            let (p, k) = camera.project(rect, point);
            Some((p, k, depth))
        });
    }
    /// Keep the same local textures, depth order and sprites for locked
    /// composition views as for Studio's free camera.
    pub(super) fn projected(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        atlas: &Atlas,
        filter: Filter,
        project: impl Fn(V) -> Option<(egui::Pos2, f32, f32)>,
    ) {
        let mut mesh = Mesh::with_texture(atlas.texture.id());
        let mut order: Vec<_> = self
            .visible
            .iter()
            .filter(|v| filter.accepts(v))
            .filter_map(|v| project(v.point).map(|(p, k, z)| (z, p, k, v)))
            .collect();
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, p, k, v) in order {
            let (tile, local) = atlas.tile(v.kind, v.params);
            let diameter = (k * v.size * if local { 1.25 } else { 1.82 }).clamp(1., 360.);
            let dest = Rect::from_center_size(p, Vec2::splat(diameter));
            if !rect.intersects(dest) {
                continue;
            }
            let uv = atlas.uv(tile, v.age, v.life);
            mesh.add_rect_with_uv(
                dest,
                uv,
                filter.tint(if local && filter.grade == 0 {
                    v.texture_tint
                } else {
                    v.tint
                }),
            );
        }
        ui.painter_at(rect).add(egui::Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{BURST, ORRERY};
    use serde_json::json;
    #[test]
    fn cadence_comparison_keeps_later_stroke_births_and_resets_on_toggle() -> Result<()> {
        let stroke = json!({
            "id":"ink",
            "schedule":{"type":"repeating","start_tick":1,"end_tick":40,"interval_ticks":3},
            "output":{"particle":"minecraft:dust","config":{"color":{"const":[1,1,1]},"scale":{"const":0.8}}},
            "source":{"type":"generator","kind":"ink_stroke","settings":{"points":[[0,0,0],[8,0,0]],"count":9}}
        });
        let mut doc = json!({
            "format":"mc-particle-effect","id":"pair","schema_version":1,"minecraft_version":"1.21.8",
            "timeline":{"duration_ticks":40,"loop":false},"emitters":[stroke,stroke]
        });
        doc["emitters"][1]["id"] = json!("fixed");
        let raw = Effect::parse(&serde_json::to_vec(&doc)?)?;
        doc["emitters"][0]["cadence"] = json!({"mode":"uniform","window":39,"alive_limit":1024});
        let adjusted = Effect::parse(&serde_json::to_vec(&doc)?)?;
        assert!(adjusted.frame(1)?.len() < raw.frame(1)?.len());
        let mut left = Simulation::default();
        let mut right = Simulation::default();
        let mut ordinary = Simulation::default();
        ordinary.seek(&adjusted, 2, 40, false)?;
        right.seek(&adjusted, 2, 40, false)?;
        left.seek_stroke(&raw, 2, 40, false, true)?;
        right.seek_stroke(&adjusted, 2, 40, false, true)?;
        let fixed = |p: &&Live| p.tag.layer == layer_key("fixed");
        let before: Vec<_> = left.visible.iter().filter(fixed).collect();
        let after: Vec<_> = right.visible.iter().filter(fixed).collect();
        assert_eq!(before.len(), 9);
        assert_eq!(before, after);
        assert_ne!(
            after,
            ordinary.visible.iter().filter(fixed).collect::<Vec<_>>()
        );
        right.seek(&adjusted, 2, 40, false)?;
        assert_eq!(right.visible, ordinary.visible);
        Ok(())
    }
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
            sim.visible
                .iter()
                .filter(|p| p.kind == Kind::EndRod)
                .all(|p| p.point.iter().map(|v| v * v).sum::<f32>() > 0.2)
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
