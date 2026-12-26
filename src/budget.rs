//! Per-viewer demand at 20 TPS before client settings, distance or eviction.
use crate::effect::{ParticleIR, Site};
use crate::particle::{Kind, QUEUES};
use serde_json::{Value, json};

pub const CAPACITY: u64 = 16_384;

#[derive(Clone, Copy, Default, Debug)]
pub struct LoadTick {
    pub commands: u64,
    pub requested: u64,
    // Requests from different particle IDs may compete for the same render queue.
    requested_by_type: [u64; 3],
    expected: [f64; 3],
    upper: [u64; 3],
}
impl LoadTick {
    pub fn copies(self, n: u32) -> Self {
        let n = u64::from(n);
        Self {
            commands: self.commands * n,
            requested: self.requested * n,
            requested_by_type: self.requested_by_type.map(|x| x * n),
            expected: self.expected.map(|x| x * n as f64),
            upper: self.upper.map(|x| x * n),
        }
    }
    pub(crate) fn add(&mut self, other: Self) {
        self.commands += other.commands;
        self.requested += other.requested;
        for i in 0..3 {
            self.requested_by_type[i] += other.requested_by_type[i];
            self.expected[i] += other.expected[i];
            self.upper[i] += other.upper[i];
        }
    }
    pub fn alive(&self) -> u64 {
        self.expected.iter().sum::<f64>().round() as u64
    }
    pub fn upper(&self) -> u64 {
        self.upper.iter().sum()
    }
    pub fn worst_queue(&self) -> u64 {
        self.expected.into_iter().fold(0., f64::max).round() as u64
    }
    pub fn queue_upper(&self) -> u64 {
        *self.upper.iter().max().unwrap()
    }
}

pub(crate) struct Budget {
    looping: bool,
    pub ticks: Vec<LoadTick>,
    force_sites: u64,
    force_requested: u64,
    kinds: std::collections::BTreeMap<Kind, (u64, u64)>,
}
/// Data needed to charge one contiguous run, independent of geometry and color.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Demand {
    pub kind: Kind,
    pub scale: f64,
    pub count: u32,
    pub force: bool,
}
impl From<ParticleIR> for Demand {
    fn from(d: ParticleIR) -> Self {
        Self {
            kind: d.kind,
            scale: d.scale,
            count: d.count,
            force: d.force,
        }
    }
}
impl Demand {
    pub fn max_age(self) -> u8 {
        if !self.kind.dust() {
            self.kind.max_age()
        } else {
            ((40. * self.scale).ceil() as u8).max(1)
        }
    }
}
impl Budget {
    pub fn new(duration: u32, looping: bool) -> Self {
        Self {
            looping,
            ticks: vec![LoadTick::default(); duration as usize],
            force_sites: 0,
            force_requested: 0,
            kinds: Default::default(),
        }
    }
    pub fn observe(&mut self, tick: u32, sites: &[Site<'_>]) {
        for group in sites.chunk_by(|a, b| {
            a.dust.kind == b.dust.kind
                && a.dust.scale == b.dust.scale
                && a.dust.count == b.dust.count
                && a.dust.force == b.dust.force
        }) {
            self.emit(tick, group.len(), group[0].dust);
        }
    }
    pub fn emit(&mut self, tick: u32, sites: usize, d: ParticleIR) {
        self.charge(tick, sites, d.into());
    }
    pub(crate) fn charge(&mut self, tick: u32, sites: usize, d: Demand) {
        if sites == 0 {
            return;
        }
        let layer = d.kind.queue();
        let count = sites as u64 * u64::from(d.count.max(1));
        let total = self.kinds.entry(d.kind).or_default();
        total.0 += sites as u64;
        total.1 += count;
        let tick = tick as usize;
        let t = &mut self.ticks[tick];
        t.commands += sites as u64;
        t.requested += count;
        t.requested_by_type[layer] += count;
        if d.force {
            self.force_sites += sites as u64;
            self.force_requested += count;
        }
        let duration = self.ticks.len();
        let mut age = 0;
        let mut through = |max_age: usize, survival: f64| {
            while age <= max_age {
                if !self.looping && tick + age >= duration {
                    return false;
                }
                let t = &mut self.ticks[(tick + age) % duration];
                t.expected[layer] += survival * count as f64;
                t.upper[layer] += count;
                age += 1;
            }
            true
        };
        if !d.kind.dust() && d.kind != Kind::EndRod {
            let life = d.kind.max_age() as usize;
            for n in 0..=life {
                if !through(n, d.kind.survival(n)) {
                    break;
                }
            }
        } else if d.kind == Kind::EndRod {
            for life in 60..=71 {
                if !through(life, (72 - life) as f64 / 12.) {
                    break;
                }
            }
        } else {
            // k=floor(8/(0.2+0.8 U)). Use exported six-decimal scale, then Java float arithmetic.
            let scale = ((d.scale * 1e6).round() / 1e6) as f32;
            for k in 8..=40 {
                let life = ((k as f32 * scale) as usize).max(1);
                if !through(life, ((8.0 / f64::from(k) - 0.2) / 0.8).clamp(0., 1.)) {
                    break;
                }
            }
        }
    }
    pub fn breakdown(&self) -> Value {
        let types:Vec<_>=self.kinds.iter().map(|(&k,&(commands,requested))|{
            json!({"id":k.id(),"queue":QUEUES[k.queue()],"commands":commands,"requested":requested})
        }).collect();
        let queues: Vec<_> = QUEUES
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let peak = self
                    .ticks
                    .iter()
                    .map(|t| t.expected[i].round() as u64)
                    .max()
                    .unwrap_or(0);
                let upper = self.ticks.iter().map(|t| t.upper[i]).max().unwrap_or(0);
                json!({"name":name,"expected":peak,"upper":upper,"capacity":CAPACITY})
            })
            .collect();
        json!({"types":types,"queues":queues})
    }
    pub fn summary(&self, sites: usize) -> Value {
        let peak = self.ticks.iter().map(LoadTick::alive).max().unwrap();
        let upper = self.ticks.iter().map(LoadTick::upper).max().unwrap();
        let mean = self
            .ticks
            .iter()
            .map(|t| t.expected.iter().sum::<f64>())
            .sum::<f64>()
            / self.ticks.len() as f64;
        let mixed = self.kinds.keys().any(|&k| k != Kind::Dust);
        let mut stats = json!({
            "requested_particles":self.ticks.iter().map(|t|t.requested).sum::<u64>(),
            "peak_requested":self.ticks.iter().map(|t|t.requested).max().unwrap(),
            "force_sites":self.force_sites,
            "force_requested_particles":self.force_requested,
            "budget_mode":"report_only",
            "viewer_estimate":{
                "model":match (mixed,self.looping) {
                    (true,true)=>"per_queue_steady_loop",(true,false)=>"per_queue_active_timeline",
                    (false,true)=>"dust_steady_loop",(false,false)=>"dust_active_timeline"
                },
                "messages_per_second_at_20tps":sites as f64*20.0/self.ticks.len() as f64,
                "mean_demand":mean.round() as u64,
                "peak_expected_demand":peak,
                "peak_upper_bound":upper,
                "layer_capacity":CAPACITY,
                "warning":if self.ticks.iter().any(|t|t.requested_by_type.iter().any(|&n|n>CAPACITY)){"single_tick_overflow"}
                    else if self.ticks.iter().any(|t|t.worst_queue()>CAPACITY){"expected_overlap_overflow"}
                    else if self.ticks.iter().any(|t|t.queue_upper()>CAPACITY){"possible_overlap_overflow"}
                    else{"none_under_model"}
            }
        });
        stats["particles"] = self.breakdown();
        if mixed {
            stats["viewer_estimate"]["peak_per_queue"] =
                json!(self.ticks.iter().map(LoadTick::worst_queue).max().unwrap());
        }
        stats
    }
}
