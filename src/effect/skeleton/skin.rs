//! Sparse linear skinning. Explicit weights are unique and sum to one.
//! Mirror and blur read an immutable snapshot, independent of paint order.
use super::super::array::dot;
use super::*;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Influence {
    pub joint: usize,
    pub weight: f64,
}
impl Point {
    pub(super) fn valid_weights(&self, n: usize) -> bool {
        self.weights.is_empty()
            || (self.weights.len() <= 4
                && self.weights.iter().enumerate().all(|(i, w)| {
                    w.joint < n
                        && w.weight > 0.
                        && w.weight <= 1.
                        && !self.weights[..i].iter().any(|x| x.joint == w.joint)
                })
                && (self.weights.iter().map(|x| x.weight).sum::<f64>() - 1.).abs() < 1e-7)
    }
    pub fn assign(&mut self, entries: impl IntoIterator<Item = Influence>) {
        let mut merged = std::collections::BTreeMap::new();
        for e in entries {
            if e.weight.is_finite() && e.weight > 0. {
                *merged.entry(e.joint).or_insert(0.) += e.weight
            }
        }
        let mut list: Vec<_> = merged
            .into_iter()
            .map(|(joint, weight)| Influence { joint, weight })
            .collect();
        list.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        list.truncate(4);
        let total = list.iter().map(|e| e.weight).sum::<f64>();
        if total > 1e-12 && total.is_finite() {
            for e in &mut list {
                e.weight /= total;
            }
            self.joint = list[0].joint;
            self.weight = list[0].weight;
            self.weights = list;
        }
    }
}
impl Skeleton {
    pub fn influences(&self, i: usize) -> Vec<Influence> {
        let p = &self.points[i];
        if !p.weights.is_empty() {
            return p.weights.clone();
        }
        let mut result = vec![Influence {
            joint: p.joint,
            weight: p.weight,
        }];
        if let Some(joint) = self.joints[p.joint].parent
            && p.weight < 1.
        {
            result.push(Influence {
                joint,
                weight: 1. - p.weight,
            })
        }
        result
    }
    pub fn paint_weight(&mut self, i: usize, j: usize, value: f64) {
        if i >= self.points.len() || j >= self.joints.len() || !value.is_finite() {
            return;
        }
        let value = value.clamp(0., 1.);
        let mut entries = self.influences(i);
        entries.retain(|e| e.joint != j && e.weight > 0.);
        entries.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        if value > 0. {
            entries.truncate(3);
        }
        if entries.is_empty()
            && value < 1.
            && let Some(parent) = self.joints[j].parent
        {
            entries.push(Influence {
                joint: parent,
                weight: 1.,
            });
        }
        let sum = entries.iter().map(|e| e.weight).sum::<f64>();
        for e in &mut entries {
            e.weight = e.weight / sum * (1. - value)
        }
        entries.push(Influence {
            joint: j,
            weight: value,
        });
        self.points[i].assign(entries);
    }
    /// Distance to the rest segment, with a smooth parent to tip transition.
    pub fn bind_segments(&mut self, spread: f64) {
        for p in &mut self.points {
            let mut distances = Vec::new();
            for (joint, j) in self.joints.iter().enumerate() {
                let parent = j.parent.unwrap_or(joint);
                let a = self.joints[parent].pivot;
                let v = sub(j.pivot, a);
                let t = (dot(sub(p.at, a), v) / dot(v, v).max(1e-12)).clamp(0., 1.);
                let d = length(sub(p.at, mix(a, j.pivot, t)));
                distances.push((d, parent, joint, t));
            }
            distances.sort_by(|a, b| a.0.total_cmp(&b.0));
            let d0 = distances[0].0;
            let radius = spread.clamp(0.001, 32.);
            let mut weights = Vec::new();
            for (d, parent, joint, t) in distances.into_iter().take(4) {
                let w = smooth(1. - ((d - d0) / radius).min(1.));
                weights.push(Influence {
                    joint: parent,
                    weight: w * (1. - smooth(t)),
                });
                weights.push(Influence {
                    joint,
                    weight: w * smooth(t),
                });
            }
            p.assign(weights);
        }
    }
    pub fn blur_weights(&mut self, selected: &[usize], strength: f64) {
        let s = strength.clamp(0., 1.);
        let snapshot: Vec<_> = (0..self.points.len()).map(|i| self.influences(i)).collect();
        for &i in selected {
            if i >= snapshot.len() {
                continue;
            }
            let near: Vec<_> = self
                .edges
                .iter()
                .filter(|e| e.ends.contains(&i))
                .map(|e| e.ends[0] + e.ends[1] - i)
                .collect();
            if near.is_empty() {
                continue;
            }
            let mut v = snapshot[i].clone();
            for e in &mut v {
                e.weight *= 1. - s;
            }
            for &j in &near {
                v.extend(snapshot[j].iter().map(|e| Influence {
                    joint: e.joint,
                    weight: e.weight * s / near.len() as f64,
                }));
            }
            self.points[i].assign(v);
        }
    }
    /// Only write to existing counterparts, on the opposite side of local XY.
    pub fn mirror_weights(&mut self, positive: bool, tolerance: f64) -> usize {
        let Some(a) = self.animation.as_ref() else {
            return 0;
        };
        let center = self.joints[0].pivot[2];
        let mut writes = vec![];
        for (i, p) in self.points.iter().enumerate() {
            if (p.at[2] - center).abs() < 1e-6 || (p.at[2] > center) != positive {
                continue;
            }
            let mut at = p.at;
            at[2] = 2. * center - at[2];
            let Some((j, _)) = self
                .points
                .iter()
                .enumerate()
                .filter(|(_, q)| (q.at[2] - center) * (p.at[2] - center) < 0.)
                .map(|(j, q)| (j, length(sub(q.at, at))))
                .filter(|(_, d)| *d <= tolerance)
                .min_by(|a, b| a.1.total_cmp(&b.1))
            else {
                continue;
            };
            let mut v = self.influences(i);
            if v.iter().any(|e| {
                a.parts[e.joint].mirror.is_none()
                    && (self.joints[e.joint].pivot[2] - center).abs() > 1e-5
            }) {
                continue;
            }
            for e in &mut v {
                e.joint = a.parts[e.joint].mirror.unwrap_or(e.joint);
            }
            writes.push((j, v));
        }
        let n = writes.len();
        for (i, v) in writes {
            self.points[i].assign(v)
        }
        n
    }
}
