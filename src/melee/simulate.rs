use super::*;
pub const EVENTS: [&str; 13] = [
    "施法",
    "命中",
    "附印",
    "碎印",
    "撞墙",
    "丢失",
    "结束",
    "打断",
    "暂停",
    "继续",
    "满载拒绝",
    "未中",
    "外部印记",
];
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Event {
    pub id: u32,
    pub kind: usize,
    pub target: usize,
}
impl Event {
    pub fn code(&self, t: u32) -> u32 {
        t * 1_000_000 + self.id * 2048 + self.target as u32 * 32 + self.kind as u32
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Cast {
    pub id: u32,
    pub skill: usize,
    pub from: usize,
    pub to: usize,
    pub age: u32,
    pub paused: bool,
    pub slot: usize,
    pub pos: Xz,
    pub face: Xz,
    pub frame: usize,
    pub urgent: bool,
    pub commands: u32,
    pub requests: u32,
    pub demand: u32,
    pub wanted: u32,
    pub level: u32,
    #[serde(skip)]
    blocked: bool,
    #[serde(skip)]
    ending: bool,
}
impl Cast {
    pub fn code(&self, t: u32) -> u32 {
        t * 1_000_000 + self.slot as u32 * 65536 + self.commands * 256 + self.requests
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Tick {
    pub actors: Vec<Option<Xz>>,
    pub marks: Vec<[u32; 4]>,
    pub casts: Vec<Cast>,
    pub events: Vec<Event>,
    pub demand: u32,
    pub wanted: u32,
    pub missing: u32,
    pub order: Vec<u32>,
}
pub struct Run {
    pub playback: Playback,
    pub ticks: Vec<Tick>,
    pub digest: String,
}
impl Run {
    pub fn timeline(&self) -> Value {
        json!({"summary":self.playback.stats,"ticks":self.ticks,"digest":self.digest})
    }
    pub fn codes(&self) -> (Vec<u32>, Vec<u32>) {
        let mut e = vec![];
        let mut s = vec![];
        for (t, row) in self.ticks.iter().enumerate() {
            e.extend(row.events.iter().map(|v| v.code(t as u32)));
            s.extend(row.casts.iter().map(|v| v.code(t as u32)));
        }
        (e, s)
    }
}
pub fn distance(a: Xz, b: Xz) -> f64 {
    libm::hypot(a[0] - b[0], a[1] - b[1])
}
fn forward(a: Xz, b: Xz) -> Xz {
    let d = distance(a, b);
    if d < 1e-8 {
        [0., 1.]
    } else {
        [(b[0] - a[0]) / d, (b[1] - a[1]) / d]
    }
}
fn event(events: &mut Vec<Event>, id: u32, kind: usize, target: usize) {
    events.push(Event { id, kind, target });
}
fn update(d: &Melee, t: u32, c: &mut Cast, row: &mut Tick) {
    c.blocked = false;
    c.ending = false;
    c.commands = 0;
    c.requests = 0;
    c.demand = 0;
    c.wanted = 0;
    c.level = 0;
    if c.paused {
        return;
    }
    let k = &d.skills[c.skill];
    c.frame = FIRST + c.age as usize;
    c.urgent = k.urgent;
    let Some(dst) = row.actors[c.to].filter(|_| row.actors[c.from].is_some()) else {
        event(&mut row.events, c.id, 5, 0);
        c.ending = true;
        c.frame = WALL;
        return;
    };
    let last = c.age + 1 == k.windup + k.life;
    c.ending = last;
    if c.age < k.windup {
        return;
    }
    let mut targets = vec![];
    if k.kind.moving() {
        for _ in 0..4 {
            c.face = forward(c.pos, dst);
            for j in 0..2 {
                c.pos[j] += c.face[j] * k.speed / 4.;
            }
            if d.obstacles.iter().any(|p| distance(c.pos, *p) <= 0.55) {
                event(&mut row.events, c.id, 4, 0);
                c.frame = WALL;
                c.ending = true;
                return;
            }
            if distance(c.pos, dst) <= k.radius {
                targets.push(c.to);
                c.ending = true;
                c.frame = HIT;
                break;
            }
        }
        if targets.is_empty() && last {
            event(&mut row.events, c.id, 11, 0);
        }
    } else if c.age == k.windup {
        for (j, p) in row.actors.iter().enumerate() {
            if j != c.from
                && (k.kind == Kind::Nova || j == c.to)
                && p.is_some_and(|p| distance(c.pos, p) <= k.radius)
            {
                targets.push(j);
            }
        }
        if targets.is_empty() {
            event(&mut row.events, c.id, 11, 0);
        }
    }
    for j in targets {
        event(&mut row.events, c.id, 1, j + 1);
        let marks = &mut row.marks[j];
        if k.consume > 0 && marks[k.consume as usize - 1] > t {
            marks[k.consume as usize - 1] = 0;
            event(&mut row.events, c.id, 3, j + 1);
            c.frame = BURST;
            c.urgent = true;
            if k.kind != Kind::Nova {
                c.pos = row.actors[j].unwrap();
            }
        }
        if k.give > 0 {
            marks[k.give as usize - 1] = t + k.ttl;
            event(&mut row.events, c.id, 2, j + 1);
        }
    }
}
impl Plan {
    fn draw(&self, t: u32, row: &mut Tick) -> Frame {
        let d = &self.doc;
        let mut f = Frame {
            active: row.casts.len() as u32,
            ..Default::default()
        };
        let mut order = vec![];
        for band in [true, false] {
            let mut group: Vec<_> = row
                .casts
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.paused && (c.urgent && d.policy == Policy::Fair) == band)
                .map(|(i, _)| i)
                .collect();
            if !group.is_empty() && d.policy == Policy::Fair {
                let n = ((t / d.hold + d.seed) as usize) % group.len();
                group.rotate_left(n);
            }
            order.extend(group);
        }
        row.order = order.iter().map(|&j| row.casts[j].id).collect();
        for level in [0, 1, 2] {
            for &i in &order {
                let c = &mut row.casts[i];
                let points = &self.frames[c.skill][c.frame][level];
                let n = points.len() as u32;
                let ask = points.iter().map(|p| p.dust.count.max(1)).sum::<u32>();
                c.demand += n;
                c.wanted += ask;
                row.demand += n;
                row.wanted += ask;
                if n == 0 {
                    continue;
                }
                if c.blocked
                    || d.policy != Policy::Independent
                        && (f.commands + n > d.commands || f.requested + ask > d.requests)
                {
                    c.blocked = true;
                    if level == 0 {
                        row.missing += 1;
                    }
                    f.dropped += n;
                    continue;
                }
                c.commands += n;
                c.requests += ask;
                c.level = level as u32 + 1;
                f.commands += n;
                f.requested += ask;
                let [u, v] = c.face;
                for site in points {
                    let mut p = site.clone();
                    let [x, y, z] = p.position;
                    p.position = [c.pos[0] + x * v + z * u, y, c.pos[1] - x * u + z * v];
                    f.sites.push(p);
                }
            }
        }
        f
    }
    pub fn simulate(&self) -> Result<Run> {
        let d = &self.doc;
        let mut row = Tick {
            actors: d.actors.iter().map(|a| Some(a.pos)).collect(),
            marks: vec![[0; 4]; d.actors.len()],
            casts: vec![],
            events: vec![],
            demand: 0,
            wanted: 0,
            missing: 0,
            order: vec![],
        };
        let mut ticks = vec![];
        let mut rows = vec![];
        let mut counters = [0u32; 13];
        let mut index = 0;
        let mut total = 0u64;
        let mut observations = 0;
        for t in 0..d.length + 125 {
            if t >= d.length && row.casts.is_empty() {
                break;
            }
            row.events.clear();
            row.demand = 0;
            row.wanted = 0;
            row.missing = 0;
            for m in row.marks.iter_mut().flatten() {
                if *m <= t {
                    *m = 0;
                }
            }
            while index < d.actions.len() && d.actions[index].tick == t {
                let input = d.actions[index].input;
                index += 1;
                match input {
                    Input::Move { who, pos } => row.actors[who] = Some(pos),
                    Input::Leave { who } => {
                        row.actors[who] = None;
                        row.marks[who] = [0; 4];
                    }
                    Input::Mark { who, channel, ttl } => {
                        row.marks[who][channel as usize - 1] = t + ttl;
                        event(&mut row.events, 0, 12, who + 1);
                    }
                    Input::Cast {
                        id,
                        skill,
                        from,
                        to,
                    } => {
                        let Some(slot) =
                            (0..SLOTS).find(|s| row.casts.iter().all(|c| c.slot != *s))
                        else {
                            event(&mut row.events, id, 10, 0);
                            continue;
                        };
                        let pos = row.actors[from].unwrap();
                        row.casts.push(Cast {
                            id,
                            skill,
                            from,
                            to,
                            age: 0,
                            paused: false,
                            slot,
                            pos,
                            face: forward(pos, row.actors[to].unwrap()),
                            frame: 0,
                            urgent: false,
                            commands: 0,
                            requests: 0,
                            demand: 0,
                            wanted: 0,
                            level: 0,
                            blocked: false,
                            ending: false,
                        });
                        event(&mut row.events, id, 0, to + 1);
                    }
                    Input::Pause { id } | Input::Resume { id } | Input::Cancel { id } => {
                        if let Some(c) = row.casts.iter_mut().find(|c| c.id == id) {
                            if matches!(input, Input::Cancel { .. }) {
                                event(&mut row.events, id, 7, 0);
                                event(&mut row.events, id, 6, 0);
                                row.casts.retain(|v| v.id != id);
                            } else {
                                c.paused = matches!(input, Input::Pause { .. });
                                event(&mut row.events, id, if c.paused { 8 } else { 9 }, 0);
                            }
                        }
                    }
                }
            }
            if t == d.length {
                row.casts.retain(|c| {
                    if c.paused {
                        event(&mut row.events, c.id, 7, 0);
                        event(&mut row.events, c.id, 6, 0);
                    }
                    !c.paused
                });
            }
            let mut active = std::mem::take(&mut row.casts);
            active.sort_by_key(|v| v.slot);
            for c in &mut active {
                update(d, t, c, &mut row);
            }
            row.casts = active;
            let f = self.draw(t, &mut row);
            for c in &row.casts {
                if c.ending {
                    event(&mut row.events, c.id, 6, 0);
                }
            }
            for e in &row.events {
                counters[e.kind] += 1;
            }
            total += u64::from(f.commands);
            observations += row.casts.len() + row.events.len();
            ensure!(
                total <= 360000 && observations <= 20000,
                "排练超过 36 万点或 2 万条逐刻记录，请缩短"
            );
            rows.push(f);
            ticks.push(row.clone());
            row.casts.retain_mut(|c| {
                if !c.paused {
                    c.age += 1;
                }
                !c.ending
            });
        }
        ensure!(row.casts.is_empty(), "回放有未结束实例");
        let digest = hash(&serde_json::to_vec(&(&self.revision, &ticks))?);
        let peak = |f: fn(&Frame) -> u32| rows.iter().map(f).max().unwrap_or_default();
        let high = |f: fn(&Tick) -> u32| ticks.iter().map(f).max().unwrap_or_default();
        let stats = json!({"id":d.id,"label":d.label,"revision":self.revision,"digest":digest,"policy":d.policy,"duration_ticks":rows.len(),
            "casts":counters[0],"hits":counters[1],"marks":counters[2],"combos":counters[3],"walls":counters[4],"lost":counters[5],"done":counters[6],"cut":counters[7],"rejected":counters[10],"events":counters.iter().sum::<u32>(),
            "instances":peak(|f|f.active),"particle_commands":total,"requested_particles":rows.iter().map(|f|u64::from(f.requested)).sum::<u64>(),
            "peak_sites":peak(|f|f.commands),"peak_requested":peak(|f|f.requested),"peak_demand":high(|r|r.demand),"peak_wanted":high(|r|r.wanted),
            "first_missing":ticks.iter().position(|r|r.missing>0),"missing":ticks.iter().map(|r|r.missing).sum::<u32>(),"conflicts":ticks.iter().filter(|r|r.demand>d.commands||r.wanted>d.requests).count()});
        Ok(Run {
            playback: Playback {
                rows,
                stats,
                paths: vec![],
            },
            digest,
            ticks,
        })
    }
}
