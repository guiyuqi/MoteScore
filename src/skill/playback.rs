use super::*;
use crate::flight::{Event, Frame, Playback, add};

#[derive(Clone, Debug, Serialize)]
pub struct ContextFrame {
    pub slot: usize,
    pub track: String,
    pub signal: Signal,
    pub tick: u32,
    pub caster: usize,
    pub target: usize,
    pub victim: usize,
    pub pos: V,
    pub direction: V,
    pub normal: V,
    pub velocity: V,
    pub instance_id: usize,
    pub parent_id: usize,
    pub hit_index: u32,
    pub power: u32,
    pub seed: u32,
}
#[derive(Clone, Debug, Serialize)]
pub struct Occurrence {
    pub track: usize,
    pub slot: usize,
    pub start: u32,
    pub end: u32,
    pub context: ContextFrame,
}
pub struct Run {
    pub playback: Playback,
    pub occurrences: Vec<Occurrence>,
    pub events: Vec<ContextFrame>,
    pub decisions: Vec<Decision>,
    pub quality: Vec<fidelity::Load>,
    pub gated: Vec<Stop>,
}
impl Run {
    pub fn timeline(self, stats: Option<Value>) -> Value {
        let mut result = stats.unwrap_or(self.playback.stats);
        result["ticks"] = json!(self.playback.rows);
        if !self.quality.is_empty() {
            result["quality_ticks"] = json!(self.quality);
        }
        result["occurrences"] = json!(self.occurrences);
        result["area_decisions"] = json!(self.decisions);
        result["power_skips"] = json!(self.gated);
        result["events_detail"] = json!(self.events);
        result
    }
}
fn paint(frame: &mut Frame, points: &[Site<'static>], origin: V, doc: &Skill, unserved: &mut u32) {
    let ask = points.iter().map(|p| p.dust.count.max(1)).sum::<u32>();
    if frame.commands + points.len() as u32 > doc.budget
        || doc
            .quality
            .is_some_and(|q| frame.requested + ask > q.requests)
    {
        frame.dropped += points.len() as u32;
        *unserved += ask;
        return;
    }
    for site in points {
        let mut p = site.clone();
        p.position = add(p.position, origin);
        frame.requested += p.dust.count.max(1);
        frame.commands += 1;
        frame.sites.push(p);
    }
}
fn length(v: V) -> f64 {
    libm::sqrt(v.iter().map(|x| x * x).sum())
}
impl Plan {
    pub fn simulate(&self) -> Result<Run> {
        self.rehearse(None)
    }
    pub(crate) fn rehearse(&self, frames: Option<&mut Vec<Vec<fidelity::Job>>>) -> Result<Run> {
        self.rehearse_field(frames, None)
    }
    pub(crate) fn rehearse_field(
        &self,
        mut frames: Option<&mut Vec<Vec<fidelity::Job>>>,
        exits: Option<&[u32]>,
    ) -> Result<Run> {
        let tr = &self.doc.training;
        let rounds = tr.rounds;
        let until = tr.interrupt.unwrap_or(self.period);
        let mut rows = vec![Frame::default(); self.period as usize];
        let mut queue = vec![Vec::new(); self.order.len()];
        let mut paths = vec![];
        let mut events = vec![];
        let mut decisions = vec![];
        let mut gated = vec![];
        let mut last_hits = BTreeMap::new();
        let mut occurrences = Vec::<Occurrence>::new();
        let mut power = vec![self.doc.power; tr.instances as usize];
        let mut shots = BTreeMap::new();
        if exits.is_none() {
            for (&i, &n) in &self.lanes {
                let mut f = self.flight.clone();
                f.shots = vec![f.shots[n].clone()];
                shots.insert(i, f.simulate()?);
            }
        }
        for slot in 0..tr.instances as usize {
            let pos = [
                (slot as f64 - (tr.instances - 1) as f64 * 0.5) * tr.spacing,
                0.,
                -6.,
            ];
            let (s, c) = libm::sincos(tr.yaw(slot).to_radians());
            let ctx = ContextFrame {
                slot,
                track: String::new(),
                signal: Signal::Start,
                tick: 0,
                caster: slot + 1,
                target: 0,
                victim: 0,
                pos,
                direction: [-s, 0., c],
                normal: [0.; 3],
                velocity: [0.; 3],
                instance_id: slot + 1,
                parent_id: 0,
                hit_index: 0,
                power: self.doc.power,
                seed: self.doc.seed + slot as u32,
            };
            for i in self.children(None, Signal::Start) {
                queue[i].push(ctx.clone());
            }
        }
        let mut active = vec![Vec::<usize>::new(); self.order.len()];
        let (mut launches, mut zones, mut hooks, mut hits, mut walls, mut lost) =
            (0, 0, 0, 0, 0, 0);
        let mut quality = Vec::new();
        for t in 0..until {
            let mut jobs = vec![];
            let mut unserved = 0;
            let row = &mut rows[t as usize];
            if exits.is_none() && t.is_multiple_of(4) {
                for j in 0..tr.targets.len() {
                    paint(row, &zone::dummy(), tr.feet(j, t), &self.doc, &mut unserved);
                }
            }
            for &i in &self.order {
                let k = &self.doc.tracks[i];
                let mut fired = Vec::new();
                for c in queue[i].iter().filter(|c| c.tick + k.delay == t) {
                    let slot = c.slot;
                    if power[slot] < k.min_power {
                        gated.push(Stop {
                            tick: t,
                            slot,
                            track: Some(i),
                            target: None,
                        });
                        continue;
                    }
                    let mut ctx = c.clone();
                    ctx.tick = t;
                    ctx.signal = Signal::Start;
                    ctx.track = k.id.clone();
                    ctx.power = power[slot];
                    if let Action::Power { value } = k.action {
                        power[slot] = value;
                        ctx.power = value;
                    }
                    let mut end = (t + self.duration[i] - 1).min(until - 1);
                    match k.action {
                        Action::Area { .. } | Action::Zone(_) => zones += rounds,
                        Action::Callback { .. } => hooks += rounds,
                        Action::Projectile { .. } => {
                            launches += rounds;
                            // Event-relative projectiles start at the real contact
                            // time and position, including repeat and delayed hits.
                            let key = if let Some(exits) = exits {
                                let mut f = self.flight.clone();
                                let mut shot = f.shots[self.lanes[&i]].clone();
                                for (target, path) in shot.targets.iter_mut().zip(&tr.targets) {
                                    let relative = |time: u32| {
                                        let v = path.at(time);
                                        [
                                            v[0] - ctx.pos[0],
                                            v[1] + 1. - ctx.pos[1],
                                            v[2] - 6. - ctx.pos[2],
                                        ]
                                    };
                                    target.from = relative(t);
                                    target.to = relative(t.max(path.travel));
                                    target.travel = path.travel.saturating_sub(t).max(1);
                                }
                                f.shots = vec![shot];
                                let times = exits
                                    .iter()
                                    .map(|age| age.saturating_sub(t))
                                    .collect::<Vec<_>>();
                                let key = occurrences.len();
                                shots.insert(key, f.with_exits(&times)?);
                                key
                            } else {
                                i
                            };
                            let play = &shots[&key];
                            let last = play.rows.iter().rposition(|r| r.active > 0).unwrap_or(0);
                            end = end.min(t + last as u32);
                            let s = &self.flight.shots[self.lanes[&i]];
                            ctx.target = if s.targets.is_empty() {
                                0
                            } else {
                                slot * 8 + 1
                            };
                            ctx.hit_index = 0;
                            ctx.victim = 0;
                            let path = play.paths[0].iter().map(|&p| add(ctx.pos, p)).collect();
                            paths.push(path);
                        }
                        _ => {}
                    }
                    active[i].push(occurrences.len());
                    occurrences.push(Occurrence {
                        track: i,
                        slot,
                        start: t,
                        end,
                        context: ctx.clone(),
                    });
                    ctx.parent_id = tr.instances as usize + occurrences.len();
                    fired.push(ctx);
                }
                for &index in &active[i] {
                    let occ = &mut occurrences[index];
                    let age = (t - occ.start) as usize;
                    let mut ctx = occ.context.clone();
                    ctx.parent_id = tr.instances as usize + index + 1;
                    ctx.tick = t;
                    ctx.power = power[ctx.slot];
                    if let Some(play) = shots.get(if exits.is_some() { &index } else { &i }) {
                        let Some(source) = play.rows.get(age) else {
                            continue;
                        };
                        row.active += source.active;
                        row.probes += source.probes;
                        row.block_tests += source.block_tests;
                        row.candidates += source.candidates;
                        row.dropped += source.dropped;
                        for &(_, p) in &source.heads {
                            row.heads.push((ctx.slot, add(ctx.pos, p)));
                        }
                        let origin = ctx.pos;
                        for points in source
                            .sites
                            .chunk_by(|a, b| a.emitter == b.emitter && a.index < b.index)
                        {
                            paint(row, points, origin, &self.doc, &mut unserved);
                        }
                        for contact in &source.contacts {
                            ctx.signal = match contact.event {
                                Event::Hit => {
                                    hits += rounds;
                                    occ.context.hit_index += 1;
                                    Signal::Hit
                                }
                                Event::Block => {
                                    walls += rounds;
                                    Signal::Block
                                }
                                Event::End => Signal::End,
                                Event::Lost => {
                                    lost += rounds;
                                    Signal::Lost
                                }
                                _ => continue,
                            };
                            ctx.hit_index = occ.context.hit_index;
                            ctx.victim = contact.victim.map_or(0, |j| ctx.slot * 8 + j);
                            ctx.pos = add(origin, contact.pos);
                            let speed = length(self.flight.shots[self.lanes[&i]].delta(age as u32));
                            let norm = length(contact.heading).max(1e-9);
                            ctx.direction = contact.heading.map(|v| v / norm);
                            ctx.velocity = ctx.direction.map(|v| v * speed);
                            ctx.normal = if ctx.signal == Signal::Block {
                                if ctx.pos[1] < origin[1] {
                                    [0., 1., 0.]
                                } else {
                                    [0., 0., -1.]
                                }
                            } else {
                                [0.; 3]
                            };
                            let mut c = contact.clone();
                            c.slot = ctx.slot + 1;
                            c.pos = ctx.pos;
                            row.contacts.push(c);
                            fired.push(ctx.clone());
                        }
                    } else if t <= occ.end {
                        if let Action::Zone(z) = &k.action
                            && z.pulse(age as u32)
                        {
                            let pivot = z.pivot(&ctx);
                            let mut sweep = z.sweep();
                            for p in &mut sweep {
                                p.position = pivot.world(p.position);
                            }
                            paint(row, &sweep, [0.; 3], &self.doc, &mut unserved);
                            for target in 0..tr.targets.len() {
                                if exits.is_some_and(|e| t >= e[target]) {
                                    continue;
                                }
                                let feet = tr.feet(target, t);
                                if exits.is_some()
                                    && length(std::array::from_fn(|i| feet[i] - pivot.pos[i])) > 40.
                                {
                                    continue;
                                }
                                let verdict = z.test(
                                    pivot,
                                    feet,
                                    t,
                                    last_hits.get(&(index, target)).copied(),
                                );
                                if verdict == Verdict::Hit {
                                    last_hits.insert((index, target), t);
                                    paint(row, &z.flash(), feet, &self.doc, &mut unserved);
                                }
                                decisions.push(Decision {
                                    tick: t,
                                    slot: ctx.slot,
                                    track: i,
                                    occurrence: index,
                                    target,
                                    feet,
                                    pivot,
                                    verdict,
                                });
                            }
                        }
                        if let Some(frames) = self.visuals.get(&i)
                            && k.paint_slot.is_none_or(|s| s as usize == ctx.slot + 1)
                        {
                            if self.doc.quality.is_some() {
                                jobs.push(fidelity::Job {
                                    track: i,
                                    slot: ctx.slot,
                                    age,
                                    pos: ctx.pos,
                                });
                            } else {
                                paint(
                                    row,
                                    &k.styled(ctx.slot, &frames[age]),
                                    ctx.pos,
                                    &self.doc,
                                    &mut unserved,
                                );
                            }
                        }
                        if age + 1 == self.duration[i] as usize {
                            ctx.signal = Signal::End;
                            fired.push(ctx);
                        }
                    }
                }
                for e in fired {
                    for j in self.children(Some(&k.id), e.signal) {
                        queue[j].push(e.clone());
                    }
                    events.push(e);
                }
            }
            if let Some(q) = self.doc.quality {
                let mut load = fidelity::schedule(self, q, row, &jobs);
                load.min_requests += unserved;
                quality.push(load);
                if let Some(ref mut out) = frames {
                    out.push(jobs);
                }
            }
        }
        let total = |f: fn(&Frame) -> u32| rows.iter().map(f).sum::<u32>() * rounds;
        let peak = |f: fn(&Frame) -> u32| rows.iter().map(f).max().unwrap_or(0);
        let count = |v| decisions.iter().filter(|d| d.verdict == v).count() as u32 * rounds;
        let mut demand = crate::budget::Budget::new(self.period * rounds + 160, false);
        for n in 0..rounds {
            for (t, frame) in rows.iter().enumerate() {
                demand.observe(n * self.period + t as u32, &frame.sites);
            }
        }
        let mut stats = json!({"id":self.doc.id,"label":self.doc.label,"revision":self.revision,"dependencies":self.dependencies,
        "instances":tr.instances,"rounds":rounds,"period":self.period,"duration_ticks":self.period*rounds,"budget":self.doc.budget,
        "particles":demand.breakdown(),"area_tests":decisions.len() as u32*rounds,"area_hits":count(Verdict::Hit),"area_outside":count(Verdict::Outside),
        "area_height":count(Verdict::Height),"area_repeat":count(Verdict::Repeat),"power_skips":gated.len() as u32*rounds,
        "casts":tr.instances*rounds,"shots":launches,"hits":hits,"walls":walls,"lost":lost,"zones":zones,"hooks":hooks,
        "cut":if tr.interrupt.is_some(){tr.instances*rounds}else{0},"particle_commands":total(|r|r.commands),
        "requested_particles":total(|r|r.requested),"peak_sites":peak(|r|r.commands),"peak_requested":peak(|r|r.requested),
        "probes":total(|r|r.probes),"peak_probes":peak(|r|r.probes),"dropped_sites":total(|r|r.dropped)});
        if let Some(q) = self.doc.quality {
            quality.resize_with(self.period as usize, Default::default);
            let sum = |f: fn(&fidelity::Load) -> u32| {
                quality.iter().map(|l| u64::from(f(l))).sum::<u64>() * u64::from(rounds)
            };
            stats["quality"] = json!({"policy":q,"source_sites":sum(|l|l.source),"reduced_sites":sum(|l|l.reduced),
              "protected":sum(|l|l.protected),"missing":sum(|l|l.missing),
              "first_missing":quality.iter().position(|l|l.missing>0),
              "minimum_commands":quality.iter().map(|l|l.minimum).max().unwrap_or(0),
              "minimum_requests":quality.iter().map(|l|l.min_requests).max().unwrap_or(0)});
        }
        Ok(Run {
            quality,
            playback: Playback { rows, stats, paths },
            occurrences,
            events,
            decisions,
            gated,
        })
    }
}
