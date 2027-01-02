//! Compare correction trials against the same authored motion, including
//! non-emitting ticks. Visual scores use only particles that have been born.
use super::*;
#[derive(Clone, Copy, Default)]
pub(super) struct Windows {
    pub mean: [f64; 3],
    pub high: [f64; 3],
    pub tick: [usize; 3],
}
impl Windows {
    pub fn record(&mut self, t: usize, values: [f64; 3]) {
        for (k, x) in values.into_iter().enumerate() {
            self.mean[k] += x;
            if x > self.high[k] {
                self.high[k] = x;
                self.tick[k] = t;
            }
        }
    }
    pub fn normalize(&mut self, n: usize) {
        self.mean = self.mean.map(|v| v / n as f64);
    }
    pub fn cost(self) -> f64 {
        let risk = |k: usize| self.mean[k] * 0.7 + self.high[k] * 0.3;
        risk(0) * 0.15 + risk(1) * 0.40 + risk(2) * 0.45
    }
}
#[derive(Default)]
pub(super) struct Movement {
    pub deviation: f64,
    pub compactness: f64,
    pub speed: f64,
    pub acceleration: f64,
    pub expansion: f64,
    pub bend: f64,
}
impl Movement {
    pub fn track(
        paths: &[motion::Placement],
        trial: &[Option<motion::Placement>],
        n: usize,
        reference_paths: Option<&[motion::Placement]>,
    ) -> Self {
        let mut result = Self::default();
        let count = paths.len();
        let mut before = vec![ZERO; count];
        let mut velocity = before.clone();
        let prior = before.clone();
        let mut actual = prior.clone();
        let mut reference = prior.clone();
        let orig = reference_paths
            .unwrap_or(paths)
            .iter()
            .map(|p| p.authored())
            .collect::<Vec<_>>();
        for t in 0..n {
            let (mut g, mut h) = (ZERO, ZERO);
            for (i, path) in paths.iter().enumerate() {
                actual[i] = trial[i].as_ref().unwrap_or(path).position(t as u32);
                reference[i] = orig[i].position(t as u32);
                g = add(g, actual[i]);
                h = add(h, reference[i]);
                result.deviation += length(sub(actual[i], reference[i]));
                if t > 0 {
                    let v = sub(actual[i], before[i]);
                    result.speed = result.speed.max(length(v));
                    if t > 1 {
                        result.acceleration = result.acceleration.max(length(sub(v, velocity[i])));
                        let unit = |p: Vec3| mul(p, 1. / length(p).max(1e-10));
                        if length(v) > 1e-5 && length(velocity[i]) > 1e-5 {
                            result.bend += 0.5 * length(sub(unit(v), unit(velocity[i])));
                        }
                    }
                    velocity[i] = v;
                }
                before[i] = actual[i];
            }
            let radius = |p: &[Vec3], sum: Vec3| {
                let center = mul(sum, 1. / count as f64);
                p.iter().map(|v| length(sub(*v, center))).sum::<f64>() / count as f64
            };
            let (w, r) = (radius(&actual, g), radius(&reference, h));
            result.compactness += w;
            result.expansion += ((w - r).abs() / (r + 0.5)).min(1.);
        }
        result.deviation /= (n * count) as f64;
        result.bend /= (n * count) as f64;
        result.compactness /= n as f64;
        result.expansion /= n as f64;
        result
    }
    pub fn cost(&self, s: &Settings, space: f64, visual: f64, frame: f64) -> f64 {
        let movement = 0.45 * self.speed / (self.speed + 0.35)
            + 0.4 * self.acceleration / (self.acceleration + 0.1)
            + 0.15 * self.bend;
        let original = (self.deviation / s.limit.max(0.1)).min(1.);
        let weights = match s.preference.as_str() {
            "outline" => [0.24, 0.54, 0.10, 0.04, 0.04, 0.04],
            "frame" => [0.18, 0.23, 0.38, 0.10, 0.06, 0.05],
            "motion" => [0.18, 0.20, 0.10, 0.05, 0.42, 0.05],
            "original" => [0.18, 0.20, 0.12, 0.12, 0.08, 0.30],
            _ => [0.22, 0.36, 0.18, 0.07, 0.11, 0.06],
        };
        weights
            .into_iter()
            .zip([space, visual, frame, self.expansion, movement, original])
            .map(|(w, x)| w * x)
            .sum()
    }
}
