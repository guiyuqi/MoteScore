//! Joint visual allocation. Physical hits, admission guards and old, unscored
//! layers keep their original budgets. Smart clips compete only for free dots.
use super::*;
use std::cmp::Reverse;
use std::collections::HashSet;

struct Choice {
    instance: usize,
    dot: Dot,
    // One site per instance, one per layer, then corners and decoration.
    rank: (u8, bool, bool, Reverse<u32>, u8, usize),
    near: bool,
}
impl Choice {
    fn layer(&self) -> usize {
        ((self.dot.index >> 5) & 7) as usize
    }
}
pub(super) struct Joint {
    frames: Vec<Vec<Choice>>,
    // Passive diagnostics never influence the order in legacy frames.
    ordinary: Vec<Vec<(usize, usize)>>,
}
pub(super) struct Destination<'a> {
    id: usize,
    joint: &'a mut Joint,
    pending: &'a mut [Vec<paint::Candidate>],
    smart: bool,
    inspect: bool,
    locked: bool,
}
impl Destination<'_> {
    pub fn push(&mut self, t: usize, item: paint::Candidate, l: &ClipLayer, key: bool, n: usize) {
        if !self.smart {
            if self.inspect {
                self.joint.ordinary[t].push((self.id, self.pending[t].len()));
            }
            self.pending[t].push(item);
            return;
        }
        let j = (item.dot.index & 31) as usize;
        // The sampler places tips first in each petal sector. Distribute
        // remaining dots across the outline rather than clipping one side.
        let mut order = (j as u8).reverse_bits();
        let mut band = 3;
        if j == 0 {
            band = 1
        } else if matches!(l.shape, Glyph::Lotus | Glyph::Star) {
            let petals = l.petals as usize;
            let sector = (j * petals).div_ceil(n);
            if sector * n / petals == j || n < petals {
                band = 2;
                order = (sector as u8).reverse_bits();
            }
        } else if matches!(l.shape, Glyph::Thread | Glyph::Draw) && j == n - 1 {
            band = 2
        }
        let frame = &mut self.joint.frames[t];
        if frame.last().is_none_or(|c| c.instance != self.id) {
            band = 0
        }
        frame.push(Choice {
            instance: self.id,
            dot: item.dot,
            rank: (
                band,
                !self.locked,
                !key,
                Reverse(l.priority),
                order,
                self.id,
            ),
            near: false,
        });
    }
}

fn binding<'a>(sim: &'a Simulation, r: &Report, id: usize) -> &'a Binding {
    let inst = &r.instances[id];
    &sim.emitters[r.tracks[inst.track].emitter].events[inst.binding]
}

// Bounded spatial search. If a cell is saturated with unrelated marks we may
// keep a redundant dot, but never drop one on a hash or proximity guess.
#[derive(Default)]
struct Grid {
    cells: HashMap<[i32; 3], Vec<(usize, Dot)>>,
}
impl Grid {
    fn duplicate(&mut self, id: usize, dot: Dot, radius: f64, cell: f64, keep: bool) -> bool {
        if radius <= 0. {
            return false;
        }
        let at = dot.position.map(|v| (v / cell).floor() as i32);
        let mut found = false;
        'search: for i in -1..=1 {
            for j in -1..=1 {
                for k in -1..=1 {
                    let key = [
                        at[0].saturating_add(i),
                        at[1].saturating_add(j),
                        at[2].saturating_add(k),
                    ];
                    if let Some(xs) = self.cells.get(&key)
                        && xs.iter().any(|(other, a)| {
                            *other != id
                                && a.dust == dot.dust
                                && norm(delta(a.position, dot.position)) <= radius
                        })
                    {
                        found = true;
                        break 'search;
                    }
                }
            }
        }
        if !found || keep {
            let bucket = self.cells.entry(at).or_default();
            if bucket.len() < 32 {
                bucket.push((id, dot))
            }
        }
        found
    }
}

// One small projection grid per camera. A cell is a prior emission hint,
// not a depth buffer. It only breaks ties when an authored cap is binding.
#[derive(Default)]
struct Continuity {
    cells: HashMap<(usize, i32, i32), (usize, usize)>,
    sites: HashMap<u32, usize>,
    served: HashMap<usize, usize>,
}
impl Continuity {
    fn cells<'a>(
        views: &'a [crate::effect::focus::View],
        c: &Choice,
    ) -> impl Iterator<Item = (usize, i32, i32)> + 'a {
        // The solver and event poses are in world coordinates. Only the
        // final paint pass subtracts the path offset for local frame storage.
        let pos = c.dot.position;
        views.iter().enumerate().filter_map(move |(i, v)| {
            let ([x, y], _) = v.project(pos)?;
            (x.abs() <= 1. && y.abs() <= 1.).then(|| {
                (
                    i,
                    (x * v.aspect * 180.).round() as i32,
                    (y * 180.).round() as i32,
                )
            })
        })
    }
    fn order(
        &self,
        views: &[crate::effect::focus::View],
        t: usize,
        frame: &mut [Choice],
        stable: &[bool],
    ) {
        // No random tie breaking. Within a priority tier, rotate a scarce
        // first sample between members, then prefer less occluded outlines
        // and keep their point identities from one sample to the next.
        frame.sort_by_cached_key(|c| {
            let (band, unlocked, ordinary, priority, point, id) = c.rank;
            let turn = if band == 0 {
                self.served.get(&id).copied().unwrap_or(0)
            } else {
                0
            };
            let covered = if stable[id] && band > 0 {
                Self::cells(views, c)
                    .filter(|cell| {
                        self.cells
                            .get(cell)
                            .is_some_and(|&(time, other)| other != id && time + 4 >= t)
                    })
                    .count()
            } else {
                0
            };
            let fresh = stable[id]
                && band > 0
                && self
                    .sites
                    .get(&c.dot.index)
                    .is_none_or(|&time| time + 4 < t);
            (
                band, unlocked, ordinary, priority, turn, covered, fresh, point, id,
            )
        });
    }
    fn expire(&mut self, t: usize) {
        // Bound the history even for unusually dense or long scenes.
        if t.is_multiple_of(4) || self.cells.len() > 131072 {
            self.cells.retain(|_, (time, _)| *time + 4 >= t);
            self.sites.retain(|_, time| *time + 4 >= t);
        }
    }
    fn record(&mut self, views: &[crate::effect::focus::View], t: usize, c: &Choice) {
        self.served.insert(c.instance, t + 1);
        self.sites.insert(c.dot.index, t);
        for cell in Self::cells(views, c) {
            self.cells.insert(cell, (t, c.instance));
        }
    }
}

impl Joint {
    pub fn new(duration: u32) -> Self {
        Self {
            frames: (0..duration).map(|_| Vec::new()).collect(),
            ordinary: vec![vec![]; duration as usize],
        }
    }
    pub fn destination<'a>(
        &'a mut self,
        b: &Binding,
        id: usize,
        inst: &Instance,
        pending: &'a mut [Vec<paint::Candidate>],
    ) -> Destination<'a> {
        Destination {
            id,
            joint: self,
            pending,
            smart: b.score.smart,
            inspect: b.score.avoid > 0.,
            locked: inst.layout.locked,
        }
    }
    pub fn finish(
        mut self,
        e: &Effect,
        sim: &Simulation,
        r: &mut Report,
        pending: &mut [Vec<paint::Candidate>],
        budget: &mut Capacity,
    ) -> Result<()> {
        let smart = (0..r.instances.len())
            .map(|id| !r.instances[id].layers.is_empty() && binding(sim, r, id).score.smart)
            .collect::<Vec<_>>();
        let stable = r
            .instances
            .iter()
            .enumerate()
            .map(|(id, x)| {
                smart[id]
                    && x.group
                        .is_some_and(|g| binding(sim, r, id).score.groups[g].stable)
            })
            .collect::<Vec<_>>();
        let views = if stable.contains(&true) {
            e.spatial_views()
        } else {
            vec![]
        };
        let mut continuity = Continuity::default();
        for (i, inst) in r.instances.iter_mut().enumerate() {
            if smart[i] {
                inst.emitted = 0;
                for layer in &mut inst.layers {
                    layer.emitted = 0;
                    layer.ticks.clear();
                }
            }
        }
        for (t, frame) in self.frames.iter_mut().enumerate() {
            let plain = &self.ordinary[t];
            if frame.is_empty() && plain.first().map(|v| v.0) == plain.last().map(|v| v.0) {
                continue;
            }
            let mut free = budget.free[t];
            let mut size = 0.0001f64;
            for c in frame.iter() {
                let s = &binding(sim, r, c.instance).score;
                if s.cap > 0 {
                    free = free.min(s.cap as usize)
                }
                size = size.max(s.avoid);
            }
            for &(id, _) in plain {
                size = size.max(binding(sim, r, id).score.avoid)
            }
            let mut grid = Grid::default();
            for &(id, j) in plain {
                let radius = binding(sim, r, id).score.avoid;
                if grid.duplicate(id, pending[t][j].dot, radius, size, true) {
                    r.instances[id].contested += 1;
                }
            }
            if !views.is_empty() {
                continuity.expire(t);
            }
            if free < frame.len() && frame.iter().any(|c| stable[c.instance]) {
                continuity.order(&views, t, frame, &stable);
            } else {
                frame.sort_by_key(|x| x.rank);
            }
            let mut seen = HashSet::new();
            for c in frame.iter_mut() {
                if free == 0 {
                    break;
                }
                let id = c.instance;
                let radius = binding(sim, r, id).score.avoid;
                let feedback = c.rank.0 == 0 && (stable[id] || t == r.instances[id].start as usize);
                c.near = grid.duplicate(id, c.dot, radius, size, feedback);
                let inst = &mut r.instances[id];
                if c.near {
                    inst.contested += 1;
                    if !feedback {
                        inst.saved += 1;
                        continue;
                    }
                }
                if !views.is_empty() {
                    continuity.record(&views, t, c);
                }
                free -= 1;
                let layer = &mut inst.layers[c.layer()];
                let age = t as u32 - inst.start;
                if seen.insert((id, c.layer())) {
                    layer.ticks.push(age)
                }
                inst.emitted += 1;
                layer.emitted += 1;
                pending[t].push(paint::Candidate {
                    priority: 4,
                    body: None,
                    surface: None,
                    dot: c.dot,
                });
            }
        }
        for (i, &on) in smart.iter().enumerate() {
            if !on {
                continue;
            }
            let b = binding(sim, r, i);
            let inst = &mut r.instances[i];
            let mut requested = 0;
            for (j, (stats, l)) in inst
                .layers
                .iter_mut()
                .zip(&b.clip.as_ref().unwrap().layers)
                .enumerate()
            {
                requested += stats.requested;
                if !l.enabled
                    || inst.layout.hidden(j)
                    || (l.attach.unwrap_or(b.attach) == Attach::Surface
                        && r.tracks[inst.track].events[inst.event].surface.is_none())
                {
                    continue;
                }
                stats.check_keys(l, b, &inst.layout, inst.start, j);
            }
            let dropped = requested.saturating_sub(inst.emitted);
            r.budget_dropped += dropped;
            if dropped > 0 {
                inst.tier = if inst.emitted > 0 {
                    Tier::Outline
                } else {
                    Tier::Skipped
                }
            }
        }
        Ok(())
    }
}
