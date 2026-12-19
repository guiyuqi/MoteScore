use super::*;

#[derive(Clone, Copy)]
struct Origin {
    pos: V,
    heading: V,
    victim: Option<usize>,
    previous: Option<usize>,
}
struct Child {
    origin: Origin,
    start: u32,
    goal: Option<usize>,
}
struct Queue<'a> {
    doc: &'a Flight,
    tree: &'a Tree,
    buckets: Vec<Vec<Child>>,
    made: [u32; 16],
    attempts: [u32; 16],
    outstanding: u32,
    peak: u32,
    t: u32,
}
fn angles([x, y, z]: V) -> (f64, f64) {
    (
        -libm::atan2(x, z).to_degrees(),
        -libm::atan2(y, libm::sqrt(x * x + z * z)).to_degrees(),
    )
}
impl Queue<'_> {
    fn enqueue(
        &mut self,
        slot: usize,
        parent: Option<usize>,
        e: Event,
        src: Origin,
        r: &mut Activity,
    ) {
        let shot = &self.doc.shots[slot];
        let c = &self.doc.chain;
        for (i, n) in self.tree.edges(slot, parent, e) {
            let l = &n.edge;
            for rep in 0..l.repeat {
                self.attempts[slot] += 1;
                if (self.attempts[slot] * 37 + Tree::salt(i, rep, c.seed)) % 100 >= l.chance {
                    r.skipped += 1;
                    continue;
                }
                if n.depth > c.depth
                    || r.spawned >= c.per_tick
                    || self.made[slot] >= c.per_cast
                    || self.outstanding >= c.pending
                {
                    r.blocked += 1;
                    continue;
                }
                let (yaw, pitch) = match l.facing {
                    Facing::World => (0., 0.),
                    Facing::Incoming => angles(src.heading),
                    Facing::Normal if src.pos[1] < shot.offset[1] - 1e-6 => (0., -90.),
                    Facing::Normal => (180., 0.),
                };
                let heading = rotate(
                    [0., 0., 1.],
                    yaw + l.yaw,
                    (pitch + l.pitch).clamp(-90., 90.),
                );
                self.buckets[i].push(Child {
                    origin: Origin { heading, ..src },
                    start: self.t + l.delay + rep * l.gap,
                    goal: None,
                });
                self.made[slot] += 1;
                self.outstanding += 1;
                self.peak = self.peak.max(self.outstanding);
                r.spawned += 1;
                r.starts.push(l.asset.clone());
            }
        }
    }
    fn advance(&mut self, i: usize, c: &mut Child, row: &mut Frame) -> bool {
        let n = &self.tree.nodes[i];
        row.chain.active += 1;
        if self.t < c.start {
            return true;
        }
        let t = self.t - c.start;
        let shot = &self.doc.shots[n.slot];
        let target = |k: usize| {
            if k == 0 {
                add(shot.offset, [0., 1., 0.])
            } else {
                add(shot.offset, shot.targets[k - 1].at(self.t))
            }
        };
        let src = &mut c.origin;
        let mut finish = None;
        // A bolt borrows the anchor only at take-off. A visual follows it
        // for its whole lifetime, even if the parent has already stopped.
        if n.seek.is_none() || t == 0 {
            match n.edge.anchor {
                Anchor::Contact => {}
                Anchor::Target => {
                    if let Some(k) = src.victim {
                        src.pos = target(k);
                    } else {
                        finish = Some(Event::Lost)
                    }
                }
                Anchor::Caster => src.pos = target(0),
            }
        }
        let from = src.pos;
        if let Some(mode) = n.seek
            && finish.is_none()
        {
            let nearest = |pos: V, range: f64, skip: Option<usize>, prev: Option<usize>| {
                (1..=shot.targets.len())
                    .filter(|k| Some(*k) != skip && Some(*k) != prev)
                    .map(|k| (k, norm(sub(target(k), pos))))
                    .filter(|(_, d)| *d <= range)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|p| p.0)
            };
            if t == 0 {
                c.goal = match mode {
                    Seek::Forward => None,
                    Seek::Caster => Some(0),
                    Seek::Target => src.victim,
                    Seek::Next => nearest(src.pos, 12., src.victim, src.previous),
                };
            }
            let mut hit = None;
            if let Some(k) = c.goal {
                let dv = sub(target(k), src.pos);
                let distance = norm(dv);
                if distance > 64. {
                    finish = Some(Event::Lost);
                } else {
                    if distance > 1e-8 {
                        src.heading = mul(dv, 1. / distance);
                    }
                    if distance <= n.speed + 1e-6 {
                        src.pos = target(k);
                        hit = Some(k);
                    } else {
                        src.pos = add(src.pos, mul(src.heading, n.speed));
                    }
                }
            } else if mode == Seek::Forward {
                src.pos = add(src.pos, mul(src.heading, n.speed));
                hit = nearest(src.pos, 0.5, src.victim, src.previous);
            } else {
                finish = Some(Event::Lost);
            }
            if finish.is_none() {
                if shot.blocks && (src.pos[1] < shot.offset[1] - 1e-6 || shot.wall_at(src.pos)) {
                    finish = Some(Event::Block);
                } else if let Some(k) = hit {
                    finish = Some(Event::Hit);
                    src.previous = src.victim;
                    src.victim = Some(k);
                }
            }
        }
        if finish != Some(Event::Lost) {
            let sites = n.draw(t);
            if row.commands + sites.len() as u32 <= self.doc.budget {
                let (yaw, pitch) = angles(src.heading);
                for p in sites {
                    let mut site = p.clone();
                    site.position = add(src.pos, rotate(site.position, yaw, pitch));
                    row.sites.push(site);
                    row.requested += p.dust.count.max(1);
                    row.commands += 1;
                }
            } else {
                row.dropped += sites.len() as u32;
            }
        }
        if finish.is_none() && t + 1 == n.duration {
            finish = Some(Event::End);
        }
        row.chain.traces.push(Trace {
            slot: n.slot + 1,
            asset: n.edge.asset.clone(),
            age: t,
            from,
            pos: src.pos,
            bolt: n.seek.is_some(),
            outcome: finish,
        });
        if let Some(e) = finish {
            row.chain.finished += 1;
            row.chain.impacts += u32::from(matches!(e, Event::Hit | Event::Block));
            row.chain.lost += u32::from(e == Event::Lost);
            self.enqueue(n.slot, Some(i), e, *src, &mut row.chain);
            self.outstanding -= 1;
            false
        } else {
            true
        }
    }
}
impl Tree {
    pub fn play(&self, doc: &Flight, rows: &mut [Frame]) -> Result<Value> {
        if self.nodes.is_empty() {
            return Ok(Value::Null);
        }
        let mut q = Queue {
            tree: self,
            doc,
            buckets: (0..self.nodes.len()).map(|_| vec![]).collect(),
            made: [0; 16],
            attempts: [0; 16],
            outstanding: 0,
            peak: 0,
            t: 0,
        };
        for (t, r) in rows.iter_mut().enumerate() {
            q.t = t as u32;
            for a in &r.contacts {
                let victim = a.victim.or_else(|| {
                    (doc.shots[a.slot - 1].motion == Motion::Homing
                        && !doc.shots[a.slot - 1].targets.is_empty())
                    .then_some(1)
                });
                q.enqueue(
                    a.slot - 1,
                    None,
                    a.event,
                    Origin {
                        pos: a.pos,
                        heading: a.heading,
                        victim,
                        previous: None,
                    },
                    &mut r.chain,
                );
            }
            for i in 0..self.nodes.len() {
                if q.buckets[i].is_empty() {
                    continue;
                }
                let mut batch = std::mem::take(&mut q.buckets[i]);
                batch.retain_mut(|child| q.advance(i, child, r));
                q.buckets[i] = batch;
            }
        }
        ensure!(q.outstanding == 0, "子效果超出轮次尾部");
        let sum = |get: fn(&Activity) -> u32| {
            rows.iter().map(|r| get(&r.chain)).sum::<u32>() * doc.rounds
        };
        Ok(
            json!({"spawned":sum(|x|x.spawned),"finished":sum(|x|x.finished),"blocked":sum(|x|x.blocked),
            "skipped":sum(|x|x.skipped),"impacts":sum(|x|x.impacts),"lost":sum(|x|x.lost),
            "peak_pending":q.peak,"peak_spawned":rows.iter().map(|r|r.chain.spawned).max().unwrap_or(0),
            "max_depth":self.nodes.iter().map(|n|n.depth).max().unwrap_or(0),
            "worst_attempts_per_wave":self.worst,"templates":self.nodes.len(),"baked_sites":self.sites}),
        )
    }
}
