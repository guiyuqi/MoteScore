//! The motion clock maps elapsed time to distance. Steering strength, lateral
//! spread and later operations can move the particle away from that reference.
use super::{behavior::Behavior, *};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Tempo {
    duration: Option<u32>,
    speed: Option<f64>,
    arrival: Option<u32>,
    #[serde(default)]
    period: u32,
    #[serde(default)]
    lead: u32,
    closing: Option<u32>,
    progress: Option<Curve>,
    spread: Option<Curve>,
}
impl Tempo {
    // Explicit final downbeat. Only advance the guide's start for the final
    // cohort, never the release itself or the rest of the behavior stack.
    pub(super) fn start(&self, released: u32, start: u32) -> u32 {
        self.closing.map_or(start, |last| {
            if released < last {
                start.min(last.saturating_sub(released + self.lead.max(1)))
            } else {
                start
            }
        })
    }
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            usize::from(self.duration.is_some())
                + usize::from(self.speed.is_some())
                + usize::from(self.arrival.is_some())
                <= 1
                && self.duration.is_none_or(|n| (1..=72000).contains(&n))
                && self
                    .speed
                    .is_none_or(|v| (0.0001..=1e6).contains(&v) && self.progress.is_none())
                && self.arrival.is_none_or(|t| t <= 72000)
                && self.closing.is_none_or(|t| self.period > 0
                    && t <= 72000
                    && self.arrival.is_some_and(|a| a <= t))
                && self.period <= 72000
                && self.lead <= 72000
                && (self.period == 0 || self.arrival.is_some())
                && (self.lead == 0 || self.period > 0),
            "运动节奏只能选一种时钟，定速时不能再叠加进度曲线，周期需指定到达刻"
        );
        if let Some(c) = &self.progress {
            c.validate_progress()?;
        }
        if let Some(c) = &self.spread {
            c.validate(101, "束宽倍率", |x| (0.0..=4.).contains(&x))?;
        }
        Ok(())
    }
}
pub(super) fn distance(a: Vec3, b: Vec3) -> f64 {
    let d = minus(a, b);
    libm::sqrt(dot(d, d))
}

/// Subdivide each quadratic individually. Midpoint error also detects a
/// collinear control point with non-uniform speed (a chord test misses it).
pub(super) struct Arc {
    table: Vec<(f64, f64)>, // cumulative length, original parameter
    pub(super) length: f64,
}
impl Arc {
    pub(super) fn new(b: &Behavior, a: Vec3) -> Self {
        let mut out = Self {
            table: vec![(0., 0.)],
            length: 0.,
        };
        let n = b.via.len() + 1;
        for i in 0..n {
            let u = |j: f64| (i as f64 + j) / n as f64;
            let p = b.guide(a, u(0.));
            let q = b.guide(a, u(1.));
            let error = distance(b.guide(a, u(0.5)), scale(plus(p, q), 0.5));
            // For a quadratic this error falls by a factor of four per split.
            let steps = (libm::ceil(libm::sqrt(error / 0.00015)) as usize).clamp(4, 128);
            let mut last = p;
            for j in 1..=steps {
                let t = u(j as f64 / steps as f64);
                let next = b.guide(a, t);
                out.length += distance(last, next);
                out.table.push((out.length, t));
                last = next;
            }
        }
        out
    }
    pub(super) fn parameter(&self, fraction: f64) -> f64 {
        if fraction >= 1. {
            return 1.;
        }
        if fraction <= 0. || self.length <= 1e-12 {
            return 0.;
        }
        let d = fraction * self.length;
        let i = self.table.partition_point(|&(len, _)| len < d);
        let (l, u) = self.table[i - 1];
        let (r, v) = self.table[i];
        u + (v - u) * ((d - l) / (r - l))
    }
}

pub(super) struct Clock {
    pub(super) arc: Arc,
    pub(super) steps: u32,
    pub(super) due: u32,
}
impl Clock {
    pub(super) fn new(b: &Behavior, anchor: Vec3, released: u32, life: u32) -> Self {
        let (start, end) = b.window_at(life, released);
        let now = released + start;
        let arc = Arc::new(b, anchor);
        let mut steps = (end + 1).min(life.saturating_sub(1)).saturating_sub(start);
        let mut due = now + steps;
        if let Some(c) = &b.tempo {
            if let Some(first) = c.arrival {
                due = first;
                if c.period > 0 {
                    let wait = (now + c.lead.max(1)).saturating_sub(first);
                    due += wait.div_ceil(c.period) * c.period;
                    if let Some(last) = c.closing {
                        due = due.min(last);
                    }
                }
                steps = due.saturating_sub(now);
            } else {
                if let Some(n) = c.duration {
                    steps = n
                }
                if let Some(speed) = c.speed {
                    steps = (libm::ceil(arc.length / speed) as u32).max(1);
                }
                due = now.saturating_add(steps);
            }
        }
        Self { arc, steps, due }
    }
    pub(super) fn fraction(&self, b: &Behavior, elapsed: u32) -> f64 {
        if elapsed == 0 {
            return 0.;
        }
        if elapsed >= self.steps {
            return 1.;
        }
        if let Some(v) = b.tempo.as_ref().and_then(|c| c.speed) {
            return (elapsed as f64 * v / self.arc.length).min(1.);
        }
        self.progress(b, elapsed as f64 / self.steps as f64)
    }
    pub(super) fn progress(&self, b: &Behavior, x: f64) -> f64 {
        b.tempo
            .as_ref()
            .and_then(|c| c.progress.as_ref())
            .map_or(x, |c| c.sample(100. * x))
    }
    pub(super) fn sample(&self, b: &Behavior, elapsed: u32) -> (f64, f64) {
        let f = self.fraction(b, elapsed);
        let spread = b
            .tempo
            .as_ref()
            .and_then(|c| c.spread.as_ref())
            .map_or(1., |c| {
                c.sample(100. * (elapsed as f64 / self.steps as f64).min(1.))
            });
        (self.arc.parameter(f), spread)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tempo42_nonuniform_3d_chain_matches_dense_independent_distance_integral() {
        let b:Behavior=serde_json::from_value(json!({"kind":"guide","shared":true,"start":0,"end":79,"strength":1.,
        "control":[-0.2,1.2,2.8],"via":[[5.,5.,-2.],[-1.,1.,2.],[0.,0.,1.],[0.,0.,1.]],"target":[-2.,-1.,0.]})).unwrap();
        for anchor in [[1., -1., 3.], [-1., 0.1, -3.]] {
            let arc = Arc::new(&b, anchor);
            // Sum fine chords along each separately inverted interval. At a bend
            // straight-line displacement would underestimate the distance.
            let mut last = anchor;
            let mut u = 0.;
            for i in 1..=70 {
                let next = arc.parameter(i as f64 / 70.);
                let mut length = 0.;
                for j in 1..=250 {
                    let p = b.guide(anchor, u + (next - u) * j as f64 / 250.);
                    length += distance(p, last);
                    last = p;
                }
                assert!(
                    (length - arc.length / 70.).abs() < 0.00055,
                    "{length} on step {i}"
                );
                u = next;
            }
            assert_eq!(last, b.guide(anchor, 1.));
        }
    }
}
