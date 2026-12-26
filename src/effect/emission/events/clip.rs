//! One non-recursive visual Pattern, sampled in source time and reused at
//! each anchor. Only positions and dust are copied. No per-instance entities.
use super::*;
use crate::effect::finish::{Look, Mark};
pub(super) mod motion;
use crate::effect::PROTECTED_INDEX;
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Copy, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Gather {
    #[default]
    Each,
    Batch,
    Center,
    Nearby,
    Count,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Clip {
    pub(super) look: Option<Look>,
    pub(super) motion: Option<motion::Motion>,
    source: Value,
    linked: bool,
    from: u32,
    to: u32,
    gather: Gather,
    distance: f64,
    every: usize,
    offset: Vec3,
    rotation: Vec3,
    scale: f64,
    tint: f64,
    jitter: f64,
    #[serde(skip)]
    frames: Arc<Vec<Frame>>,
}
impl Default for Clip {
    fn default() -> Self {
        Self {
            look: None,
            motion: None,
            source: Value::Null,
            linked: false,
            from: 0,
            to: 0,
            gather: Gather::Each,
            distance: 1.,
            every: 2,
            offset: [0.; 3],
            rotation: [0.; 3],
            scale: 1.,
            tint: 0.,
            jitter: 0.,
            frames: Default::default(),
        }
    }
}
#[derive(Clone, Copy)]
struct Dot {
    mark: Mark,
    at: Vec3,
    dust: ParticleIR,
    keep: bool,
}
struct Frame {
    points: Vec<Dot>,
    // Both levels retain protected samples. Index the source once, not for every instance.
    half: Vec<usize>,
    outline: Vec<usize>,
}
impl Frame {
    fn select(&self, level: Outcome) -> Option<&[usize]> {
        match level {
            Outcome::Reduced => Some(&self.half),
            Outcome::Outline => Some(&self.outline),
            _ => None,
        }
    }
    fn len(&self, level: Outcome) -> usize {
        self.select(level).map_or(self.points.len(), <[usize]>::len)
    }
}
// Protect authored accents first. In the outline tier also preserve the
// furthest projections in the two widest dimensions before filling gaps.
fn sample(points: &[Dot], factor: usize) -> Vec<usize> {
    let mut keep: Vec<_> = points.iter().map(|p| p.keep).collect();
    let mut marked = keep.iter().filter(|&&v| v).count();
    if factor == 4 && points.len() >= 8 {
        let mut axes = [0, 1, 2];
        let ranges = [0, 1, 2].map(|k| {
            let (lo, hi) = points
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                    (a.min(p.at[k]), b.max(p.at[k]))
                });
            hi - lo
        });
        axes.sort_by(|&a, &b| ranges[b].total_cmp(&ranges[a]));
        let width = points.len().div_ceil(factor).saturating_sub(marked).min(12);
        for i in 0..width {
            let (s, c) = libm::sincos(TAU * i as f64 / width as f64);
            let score = |p: &Dot| p.at[axes[0]] * c + p.at[axes[1]] * s;
            let (index, _) = points
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| score(a).total_cmp(&score(b)))
                .unwrap();
            if !keep[index] {
                keep[index] = true;
                marked += 1;
            }
        }
    }
    let wanted = points.len().div_ceil(factor).saturating_sub(marked);
    let mut running = 0;
    let free = points.len() - marked;
    points
        .iter()
        .enumerate()
        .filter_map(|(i, _)| {
            if keep[i] {
                return Some(i);
            }
            running += wanted;
            if running >= free {
                running -= free;
                Some(i)
            } else {
                None
            }
        })
        .collect()
}
type Key = ([u8; 32], u32, u32, u32);
pub(in crate::effect) fn prepare(doc: &mut crate::effect::Document) -> Result<()> {
    use sha2::{Digest, Sha256};
    let mut cache = BTreeMap::<Key, Arc<Vec<Frame>>>::new();
    let mut remaining = MAX_SAMPLES;
    for layer in &mut doc.emitters {
        let Some(book) = layer.emission.as_mut().and_then(|e| e.events.as_mut()) else {
            continue;
        };
        book.validate()?;
        for r in &mut book.rules {
            let Some(c) = r.pattern.as_mut() else {
                continue;
            };
            let id = c.source["id"].as_str().context("请选择子图案")?;
            ensure!(id != doc.id, "子图案不能引用自身 {id}");
            ensure!(
                c.source["minecraft_version"] == doc.minecraft_version,
                "子图案游戏版本不匹配"
            );
            ensure!(
                c.from <= c.to
                    && c.to < 72000
                    && valid_vec(c.rotation)
                    && valid_vec(c.offset)
                    && (0.001..=1000.).contains(&c.scale)
                    && (0.01..=10000.).contains(&c.distance)
                    && (1..=16384).contains(&c.every)
                    && (0.0..=1.).contains(&c.tint)
                    && (0.0..=1.).contains(&c.jitter),
                "子图案区间、空间变换或聚合参数无效"
            );
            // Inspect even disabled links before recursing into the ordinary Effect parser.
            ensure!(
                !crate::effect::contact::independent::has_events(&c.source),
                "子图案不能嵌套独立粒子事件"
            );
            for e in c.source["emitters"].as_array().context("子图案缺少图层")? {
                ensure!(
                    !e.pointer("/source/settings/plume/tracks")
                        .and_then(Value::as_array)
                        .is_some_and(|tracks| tracks
                            .iter()
                            .any(|a| a.pointer("/instance/pattern").is_some_and(|p| !p.is_null()))),
                    "子图案 {id} 已挂载图案，禁止嵌套或循环引用"
                );
                if let Some(rows) = e["emission"]["events"]["rules"].as_array() {
                    ensure!(
                        rows.iter().all(|v| v.get("pattern").is_none()),
                        "子图案 {id} 已有子图案，禁止嵌套或循环引用"
                    );
                }
            }
            let input = serde_json::to_vec(&c.source)?;
            ensure!(input.len() <= 4_000_000, "单份子图案超过 4 MB");
            let steps = if let Some(m) = &c.motion {
                m.validate()?;
                (1 + c.to - c.from).min(80)
            } else {
                r.ticks
            };
            ensure!(
                c.motion.is_some() || !c.look.as_ref().is_some_and(|l| l.smart),
                "智能余辉需要先启用实例运动"
            );
            let mut hash = Sha256::new();
            hash.update(&input);
            if let Some(look) = &c.look {
                hash.update(serde_json::to_vec(look)?);
            }
            let key = (hash.finalize().into(), c.from, c.to, steps);
            if !cache.contains_key(&key) {
                ensure!(cache.len() < 64, "每件作品最多使用 64 个不同子图案片段");
                let fx = Effect::parse(&input).with_context(|| format!("子图案 {id} 无法编译"))?;
                ensure!(
                    c.to < fx.duration,
                    "子图案 {id} 仅有 {} 刻，请缩短源区间",
                    fx.duration
                );
                let ids: BTreeMap<_, _> = c.source["emitters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .filter_map(|(i, e)| Some((e["id"].as_str()?, i)))
                    .collect();
                ensure!(
                    ids.len() == c.source["emitters"].as_array().unwrap().len(),
                    "子图案图层名无效"
                );
                let palette = c.look.as_ref().map(|l| l.bind(&ids)).transpose()?;
                let mut frames = Vec::new();
                for age in 0..steps {
                    let d = (steps - 1).max(1);
                    let t = c.from + ((c.to - c.from) * age + d / 2) / d;
                    let sites = fx.frame(t)?;
                    ensure!(
                        sites.len() <= 4096 && sites.len() <= remaining,
                        "子图案超过每刻 4096 点或共享采样上限"
                    );
                    remaining -= sites.len();
                    let mut points = Vec::with_capacity(sites.len());
                    for s in sites {
                        ensure!(
                            s.dust.kind == crate::particle::Kind::Dust && s.dust.count == 1,
                            "子图案 {id} 第 {t} 刻的 {} 不是单点彩尘",
                            s.emitter
                        );
                        let mut mark = Mark {
                            layer: *ids.get(s.emitter).context("找不到子图案源层")?,
                            index: s.index & !PROTECTED_INDEX,
                            weight: 0.5,
                        };
                        let mut dust = s.dust;
                        if let Some(palette) = &palette {
                            palette.paint(&mut mark, &mut dust);
                        }
                        points.push(Dot {
                            mark,
                            at: s.position,
                            dust,
                            keep: mark.weight >= 0.9 || s.index & PROTECTED_INDEX != 0,
                        });
                    }
                    if let Some(palette) = &palette {
                        // Re-evaluate the local silhouette on every source frame.
                        // Ignore flat axes and honour an explicit artist weight.
                        for k in 0..3 {
                            let cmp = |a: &usize, b: &usize| {
                                points[*a].at[k].total_cmp(&points[*b].at[k])
                            };
                            let Some(lo) = (0..points.len()).min_by(cmp) else {
                                continue;
                            };
                            let hi = (0..points.len()).max_by(cmp).unwrap();
                            if points[hi].at[k] - points[lo].at[k] > 1e-6 {
                                for i in [lo, hi] {
                                    if palette.automatic(points[i].mark.layer) {
                                        points[i].keep = true;
                                    }
                                }
                            }
                        }
                    }
                    frames.push(Frame {
                        half: sample(&points, 2),
                        outline: sample(&points, 4),
                        points,
                    });
                }
                ensure!(
                    frames.iter().any(|f| !f.points.is_empty()),
                    "子图案 {id} 所选区间没有发射点"
                );
                cache.insert(key, Arc::new(frames));
            }
            c.frames = Arc::clone(&cache[&key]);
        }
    }
    Ok(())
}

// The first member supplies the stable slot and seed. Average in source order.
fn mean(group: &[Origin]) -> Origin {
    let mut p = group[0];
    for (i, o) in group.iter().enumerate().skip(1) {
        let w = 1. / (i + 1) as f64;
        p.position = lerp(p.position, o.position, w);
        p.velocity = lerp(p.velocity, o.velocity, w);
        p.color = lerp(p.color, o.color, w);
        p.size += (o.size - p.size) * w;
    }
    p
}
// Each cluster is bounded by its first member, so a long chain cannot pull
// distant endpoints together. A grid cell can contain at most one seed.
fn nearby(input: &[Origin], radius: f64) -> Vec<Vec<Origin>> {
    let mut groups: Vec<Vec<Origin>> = vec![];
    let mut cells = BTreeMap::new();
    for &p in input {
        let [x, y, z] = p.position.map(|n| (n * 2. / radius).floor() as i64);
        let mut choice = None;
        for i in x - 2..=x + 2 {
            for j in y - 2..=y + 2 {
                for k in z - 2..=z + 2 {
                    if let Some(&idx) = cells.get(&[i, j, k]) {
                        let idx: usize = idx;
                        let diff = minus(p.position, groups[idx][0].position);
                        if dot(diff, diff) <= radius * radius
                            && choice.is_none_or(|prev| idx < prev)
                        {
                            choice = Some(idx)
                        }
                    }
                }
            }
        }
        if let Some(i) = choice {
            groups[i].push(p)
        } else {
            cells.insert([x, y, z], groups.len());
            groups.push(vec![p]);
        }
    }
    groups
}
impl Clip {
    pub(super) fn gather(&self, points: &[Origin]) -> Vec<Origin> {
        match self.gather {
            Gather::Each => points.to_vec(),
            Gather::Batch => vec![points[0]],
            Gather::Center => vec![mean(points)],
            Gather::Count => points.chunks_exact(self.every).map(mean).collect(),
            Gather::Nearby => nearby(points, self.distance)
                .iter()
                .map(|g| mean(g))
                .collect(),
        }
    }
    pub(super) fn rates(&self, level: Outcome) -> Vec<usize> {
        self.frames.iter().map(|f| f.len(level)).collect()
    }
    fn basis(&self, r: &Rule, o: &Origin, j: usize) -> [Vec3; 3] {
        let mut rand = pattern::random(seed(o, j, 0));
        let jitter = self.jitter;
        let s = self.scale * (1. + (rand() - 0.5) * jitter);
        let mut angles = self.rotation.map(f64::to_radians);
        angles[1] += (rand() - 0.5) * TAU * jitter;
        let y = [0., 1., 0.];
        let target = unit(o.velocity, unit(r.axis, y));
        let axis = unit(cross(y, target), [1., 0., 0.]);
        let angle = libm::acos(target[1].clamp(-1., 1.));
        let xyz = [[1., 0., 0.], y, [0., 0., 1.]];
        xyz.map(|mut v| {
            for i in 0..3 {
                v = rotate(v, xyz[i], angles[i]);
            }
            if r.align {
                v = rotate(v, axis, angle);
            }
            scale(v, s)
        })
    }
    pub(super) fn place(
        &self,
        r: &Rule,
        plan: &mut Plan,
        b: &Batch,
        origin: usize,
    ) -> Result<Origin> {
        let o = b.anchors[origin];
        let axes = self.basis(r, &o, b.rule);
        let mut end = Origin {
            seed: seed(&o, b.rule, 0),
            ..o
        };
        for (age, f) in self.frames.iter().enumerate() {
            let t = b.start + age as u32;
            let pivot = plus(
                plus(o.position, self.offset),
                scale(o.velocity, r.inherit * (age as f64)),
            );
            let indices = f.select(b.outcome);
            for ray in 0..f.len(b.outcome) {
                let ix = indices.map_or(ray, |indices| indices[ray]);
                let dot = f.points[ix];
                let mut p = pivot;
                for (axis, k) in axes.iter().zip(dot.at) {
                    p = plus(p, scale(*axis, k));
                }
                ensure!(valid_vec(p), "子图案超出坐标范围");
                let mut dust = dot.dust;
                dust.color = lerp(dust.color, o.color, self.tint);
                plan.frames.entry(t).or_default().push(Sample {
                    batch: plan.batches.len(),
                    origin,
                    ray: ix,
                    protected: dot.keep,
                    mark: Some(dot.mark),
                    position: p,
                    dust,
                });
            }
            // Exactly one continuation per actual instance, at its final pivot.
            end.position = pivot;
            end.velocity = scale(o.velocity, r.inherit);
        }
        Ok(end)
    }
}
