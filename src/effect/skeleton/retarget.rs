//! Authoring-only retargeting. Produce an ordinary editable Take, never a
//! runtime dependency on another effect or on a project directory.
use super::super::array::dot;
use super::*;
use animation::{Key, Kind, Motion, Part, sample};
use anyhow::Context;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bind {
    pub id: String,
    pub name: String,
    pub parent: Option<usize>,
    pub mirror: Option<usize>,
    pub pivot: Vec3,
    pub bias: Vec3,
}
impl Bind {
    pub fn capture(r: &Skeleton) -> Vec<Self> {
        r.joints
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let p = r
                    .animation
                    .as_ref()
                    .map(|a| a.parts[i].clone())
                    .unwrap_or_else(|| Part::numbered(i));
                Self {
                    id: p.id,
                    name: p.name,
                    parent: b.parent,
                    mirror: p.mirror,
                    pivot: b.pivot,
                    bias: b.bias,
                }
            })
            .collect()
    }
    pub fn validate(r: &[Self], n: usize) -> Result<()> {
        ensure!((1..=64).contains(&n) && r.len() == n, "参考骨架长度无效");
        for (i, b) in r.iter().enumerate() {
            ensure!(
                valid_vec(b.pivot)
                    && valid_angle(b.bias)
                    && b.parent.map_or(i == 0, |p| p < i)
                    && b.mirror
                        .is_none_or(|m| m < n && i != m && r[m].mirror == Some(i))
                    && (1..=48).contains(&b.id.len())
                    && b.id
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
                    && !b.name.trim().is_empty()
                    && b.name.chars().count() <= 48
                    && !r[..i].iter().any(|x| x.id == b.id),
                "参考骨架第 {} 个关节无效",
                i + 1
            );
        }
        Ok(())
    }
}
fn same(a: &[Bind], b: &[Bind]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.id == y.id
                && x.parent == y.parent
                && x.mirror == y.mirror
                && length(sub(x.pivot, y.pivot)) < 1e-7
                && length(sub(x.bias, y.bias)) < 1e-7
        })
}
impl Motion {
    pub fn attach_reference(&mut self, s: &Skeleton) -> Result<()> {
        s.validate(self.duration)?;
        let bones = Bind::capture(s);
        ensure!(
            self.ids.iter().eq(bones.iter().map(|j| &j.id))
                && self
                    .parents
                    .iter()
                    .copied()
                    .eq(bones.iter().map(|j| j.parent)),
            "参考骨架与旧动作不兼容"
        );
        self.reference = Some(bones);
        self.validate()
    }
    pub fn preview_rig(&self) -> Result<Skeleton> {
        self.validate()?;
        let r = self
            .reference
            .as_ref()
            .context("旧版动作缺少参考骨架，请先选择源骨架")?;
        let mut anim = Animation::empty(r.len());
        anim.take = self.take.clone();
        for (b, p) in r.iter().zip(&mut anim.parts) {
            p.id = b.id.clone();
            p.name = b.name.clone();
            p.mirror = b.mirror;
        }
        let s = Skeleton {
            joints: r
                .iter()
                .map(|b| Joint {
                    parent: b.parent,
                    pivot: b.pivot,
                    bias: b.bias,
                    gain: 1.,
                    poses: vec![],
                })
                .collect(),
            points: r
                .iter()
                .enumerate()
                .map(|(joint, b)| Point {
                    joint,
                    at: b.pivot,
                    color: [1.; 3],
                    weight: 1.,
                    weights: vec![],
                    grain: 1.,
                    pin: true,
                })
                .collect(),
            edges: vec![],
            gap: 0.1,
            views: [false; 3],
            actions: vec![],
            performance: None,
            plume: None,
            animation: Some(Box::new(anim)),
        };
        s.validate(self.duration)?;
        Ok(s)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Each weight is a fraction of a source rotation. Several fractions
    /// may accumulate in one target. They are not skin weights.
    pub drivers: Vec<Influence>,
    pub confidence: u8,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub source: Vec<Bind>,
    pub target: Vec<Bind>,
    pub rows: Vec<Row>,
    pub strength: f64,
    pub root_scale: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    Direct,
    Fit,
    #[default]
    Protect,
}
fn segment(r: &[Bind], i: usize) -> Vec3 {
    r[i].parent.map_or([0.; 3], |k| sub(r[i].pivot, r[k].pivot))
}
fn scale(r: &[Bind]) -> f64 {
    r.iter()
        .map(|b| length(sub(b.pivot, r[0].pivot)))
        .fold(0., f64::max)
        .max(1e-6)
}
fn chain(r: &[Bind], mut tip: usize, base: usize) -> Option<Vec<usize>> {
    let mut v = vec![];
    while tip != base {
        v.push(tip);
        tip = r.get(tip)?.parent?;
    }
    v.reverse();
    Some(v)
}
fn spans(r: &[Bind], indices: &[usize]) -> Vec<(f64, f64)> {
    let mut out = vec![];
    let mut d = 0.;
    for &j in indices {
        let start = d;
        d += length(segment(r, j)).max(1e-6);
        out.push((start, d));
    }
    out.into_iter().map(|(a, b)| (a / d, b / d)).collect()
}
fn explicit(b: &Bind, i: usize) -> bool {
    b.id != format!("j{i}")
        && !b
            .id
            .strip_prefix('j')
            .is_some_and(|s| s.parse::<usize>().is_ok())
}
fn useful(name: &str) -> bool {
    !name.starts_with("关节 ") && !name.starts_with("脊柱 ")
}
impl Mapping {
    pub fn validate(&self) -> Result<()> {
        Bind::validate(&self.source, self.source.len())?;
        Bind::validate(&self.target, self.rows.len())?;
        ensure!(
            (0.01..=100.).contains(&self.root_scale) && (0.0..=2.).contains(&self.strength),
            "动作强度或根位移比例越界"
        );
        for row in &self.rows {
            ensure!(
                row.confidence <= 100
                    && row.drivers.len() <= self.source.len()
                    && row
                        .drivers
                        .iter()
                        .enumerate()
                        .all(|(i, e)| e.joint < self.source.len()
                            && e.weight > 0.
                            && e.weight <= 1.
                            && !row.drivers[..i].iter().any(|x| x.joint == e.joint)),
                "关节映射重复或超出范围"
            );
        }
        Ok(())
    }
    pub fn matches(&self, m: &Motion, r: &Skeleton) -> bool {
        m.reference.as_ref().is_some_and(|b| same(b, &self.source))
            && same(&Bind::capture(r), &self.target)
    }
    pub fn pair(&mut self, src: usize, dst: usize, mirror: bool) -> Result<()> {
        ensure!(
            src < self.source.len() && dst < self.rows.len(),
            "请选择有效源和目标关节"
        );
        self.rows[dst] = Row {
            drivers: vec![Influence {
                joint: src,
                weight: 1.,
            }],
            confidence: 100,
        };
        if mirror && let (Some(s), Some(t)) = (self.source[src].mirror, self.target[dst].mirror) {
            self.pair(s, t, false)?
        }
        Ok(())
    }
    /// Split each source bend by the overlap of normalized rest-length
    /// intervals, preserving integrated bend even when the counts differ.
    pub fn distribute(&mut self, src: [usize; 2], dst: [usize; 2]) -> Result<()> {
        self.validate()?;
        let a = chain(&self.source, src[1], src[0]).context("源关节不在一条祖先链上")?;
        let b = chain(&self.target, dst[1], dst[0]).context("目标关节不在一条祖先链上")?;
        ensure!(!a.is_empty() && !b.is_empty(), "起点和末端不能相同");
        let arcs = spans(&self.source, &a);
        for (&j, (lo, hi)) in b.iter().zip(spans(&self.target, &b)) {
            let drivers = a
                .iter()
                .zip(&arcs)
                .filter_map(|(&joint, &(x, y))| {
                    let weight = ((hi.min(y) - lo.max(x)) / (y - x)).clamp(0., 1.);
                    (weight > 1e-9).then_some(Influence { joint, weight })
                })
                .collect();
            self.rows[j] = Row {
                drivers,
                confidence: 90,
            };
        }
        Ok(())
    }
    pub fn auto(m: &Motion, r: &Skeleton) -> Result<Self> {
        Self::auto_for_duration(m, r, m.duration)
    }
    pub fn auto_for_duration(m: &Motion, r: &Skeleton, d: u32) -> Result<Self> {
        m.validate()?;
        r.validate(d)?;
        let source = m.reference.clone().context("旧动作请先指定参考骨架")?;
        let target = Bind::capture(r);
        let mut map = Self {
            rows: vec![Row::default(); target.len()],
            root_scale: (scale(&target) / scale(&source)).clamp(0.01, 100.),
            source,
            target,
            strength: 1.,
        };
        let identical = same(&map.source, &map.target);
        let mut anchors = vec![None; map.rows.len()];
        anchors[0] = Some(0);
        for (i, b) in map.target.iter().enumerate().skip(1) {
            anchors[i] = if identical {
                Some(i)
            } else {
                map.source
                    .iter()
                    .enumerate()
                    .position(|(j, p)| j > 0 && explicit(b, i) && p.id == b.id)
                    .or_else(|| {
                        let mut names = map
                            .source
                            .iter()
                            .enumerate()
                            .skip(1)
                            .filter(|(_, x)| useful(&b.name) && x.name == b.name);
                        let (k, _) = names.next()?;
                        names.next().is_none().then_some(k)
                    })
            };
        }
        for (i, &src) in anchors.iter().enumerate() {
            if let Some(j) = src {
                map.pair(j, i, false)?;
            }
        }
        for (i, &src) in anchors.iter().enumerate().skip(1) {
            let Some(j) = src else { continue };
            let mut p = map.target[i].parent.unwrap();
            while anchors[p].is_none() {
                p = map.target[p].parent.unwrap()
            }
            let k = anchors[p].unwrap();
            let Some(a) = chain(&map.source, j, k) else {
                continue;
            };
            let b = chain(&map.target, i, p).unwrap();
            if !a.is_empty() && (a.len() > 1 || b.len() > 1) {
                map.distribute([k, j], [p, i])?;
            }
        }
        // Residual geometry proposals require a compatible parent or
        // direction. Keep uncertain rows visible instead of forcing a match.
        for i in 1..map.rows.len() {
            if !map.rows[i].drivers.is_empty() {
                continue;
            }
            let dest = segment(&map.target, i);
            let pos = normalized(&map.target, i);
            let parent = map.target[i].parent.unwrap();
            let best = map
                .source
                .iter()
                .enumerate()
                .skip(1)
                .filter_map(|(j, s)| {
                    let v = segment(&map.source, j);
                    let dir = dot(v, dest) / (length(v) * length(dest)).max(1e-9);
                    let offset = length(sub(normalized(&map.source, j), pos));
                    let linked = map.rows[parent]
                        .drivers
                        .iter()
                        .any(|w| Some(w.joint) == s.parent);
                    let score = dir * 0.38 + if linked { 0.38 } else { 0. } + (1. - offset) * 0.24;
                    (score > 0.42 && dir > 0.0).then_some((j, score))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((j, v)) = best {
                map.pair(j, i, false)?;
                map.rows[i].confidence = (v * 78.) as u8;
            }
        }
        // A grounded step scales with leg reach, independently of wingspan.
        let mut reach = Vec::new();
        for g in &m.take.targets {
            if g.kind != Kind::Lock {
                continue;
            }
            let Some((base, tip)) = map.endpoints(g) else {
                continue;
            };
            let distance = |b: &[Bind], start, end| {
                chain(b, end, start)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|j| length(segment(b, j)))
                    .sum::<f64>()
            };
            let old = distance(&map.source, g.base, g.tip);
            let new = distance(&map.target, base, tip);
            if old > 1e-6 && new > 1e-6 {
                reach.push(new / old);
            }
        }
        if !reach.is_empty() {
            reach.sort_by(f64::total_cmp);
            map.root_scale = reach[reach.len() / 2].clamp(0.01, 100.);
        }
        Ok(map)
    }
}
fn normalized(r: &[Bind], i: usize) -> Vec3 {
    sub(r[i].pivot, r[0].pivot).map(|x| x / scale(r))
}
fn inverse(m: LayerMap) -> LayerMap {
    LayerMap::basis(
        [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|v| m.local_vector(v).unwrap_or(v)),
    )
}
fn basis(a: Vec3, b: Vec3) -> LayerMap {
    let (da, db) = (length(a), length(b));
    if da.min(db) < 1e-8 {
        return LayerMap::identity();
    }
    performance::align(a.map(|v| v / da), b.map(|v| v / db))
}
fn parallel(a: Vec3, b: Vec3) -> bool {
    let n = length(a) * length(b);
    n < 1e-12 || dot(a, b) / n > 1. - 1e-12
}
fn axes_delta(r: &[Bind], i: usize) -> Vec3 {
    let mut children = r.iter().filter(|p| p.parent == Some(i));
    if let Some(b) = children.next()
        && children.next().is_none()
    {
        sub(b.pivot, r[i].pivot)
    } else {
        segment(r, i)
    }
}
// Keep each accumulated turn past a key boundary when a bend is split.
fn continuous(keys: &[Key]) -> Vec<Key> {
    let mut result = keys.to_vec();
    for i in 1..keys.len() {
        let (a, b) = (&keys[i - 1], &keys[i]);
        result[i].value = std::array::from_fn(|c| {
            result[i - 1].value[c]
                + animation::arc(b.value[c] - a.value[c])
                + 360. * f64::from(a.turns[c])
        });
    }
    result
}
// Simplify only converted rotations. The reconstruction error is bounded
// per axis at every integer tick, including jumps and the +/-180 seam.
fn reduce(mut keys: Vec<Key>) -> Vec<Key> {
    if keys.len() < 3 {
        return keys;
    }
    for k in &mut keys {
        k.ease = animation::Ease::Linear;
    }
    let last = keys.len() - 1;
    let mut keep = vec![false; keys.len()];
    keep[0] = true;
    keep[last] = true;
    let mut stack = vec![(0, last)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let ends = [keys[a].clone(), keys[b].clone()];
        let mut worst = 0.025;
        let mut split = None;
        for (i, k) in keys.iter().enumerate().take(b).skip(a + 1) {
            let at = sample(&ends, k.tick.into(), true);
            let e = sub(k.value, at)
                .into_iter()
                .map(|x| animation::arc(x).abs())
                .fold(0., f64::max);
            if e > worst {
                split = Some(i);
                worst = e;
            }
        }
        if let Some(i) = split {
            keep[i] = true;
            stack.extend([(a, i), (i, b)]);
        }
    }
    keys.into_iter()
        .zip(keep)
        .filter_map(|(k, keep)| keep.then_some(k))
        .collect()
}
fn remap_point(v: Vec3, source: Vec3, target: Vec3, k: f64) -> Vec3 {
    add(target, sub(v, source).map(|x| x * k))
}
impl Mapping {
    pub fn destination(&self, src: usize) -> Option<usize> {
        self.rows
            .iter()
            .enumerate()
            .flat_map(|(i, row)| {
                row.drivers
                    .iter()
                    .filter(move |v| v.joint == src)
                    .map(move |v| (i, v.weight))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }
    pub fn unmapped_goals(&self, m: &Motion) -> usize {
        m.take
            .targets
            .iter()
            .filter(|g| self.endpoints(g).is_none())
            .count()
    }
    fn endpoints(&self, g: &animation::Target) -> Option<(usize, usize)> {
        let base = self.destination(g.base)?;
        let tip = self.destination(g.tip)?;
        if g.kind != Kind::Look
            && (chain(&self.target, tip, base).is_none() || (base == tip && tip != 0))
        {
            return None;
        }
        Some((base, tip))
    }
    /// Unmapped rows preserve the target's existing local tracks.
    pub fn transfer(&self, m: &Motion, r: &Skeleton, d: u32, mode: Mode) -> Result<Skeleton> {
        self.validate()?;
        m.validate()?;
        r.validate(d)?;
        ensure!(
            m.duration <= d && self.matches(m, r),
            "参考姿势或时长不匹配，请重新选择映射"
        );
        ensure!(
            self.rows.iter().any(|row| !row.drivers.is_empty()),
            "没有选中可用映射"
        );
        ensure!(
            m.duration <= 2048
                && m.duration as usize
                    * self
                        .rows
                        .iter()
                        .filter(|row| !row.drivers.is_empty())
                        .count()
                    <= 32768,
            "适配超过 2048 刻或 32768 关节帧，请分段"
        );
        let tracks: Vec<_> = m.take.tracks.iter().map(|k| continuous(k)).collect();
        let mut result = r.clone();
        let take = &mut result.edit_animation().take;
        let scale = if mode == Mode::Direct {
            1.
        } else {
            self.root_scale
        };
        if !self.rows[0].drivers.is_empty() {
            take.offset = m
                .take
                .offset
                .iter()
                .cloned()
                .map(|mut k| {
                    k.value = k.value.map(|x| x * scale);
                    k
                })
                .collect();
            take.basis = m.take.basis.clone();
            take.scale = m.take.scale.clone();
        }
        for (i, row) in self.rows.iter().enumerate() {
            if row.drivers.is_empty() {
                continue;
            }
            let mut drivers = row.drivers.clone();
            if mode == Mode::Direct {
                let top = drivers
                    .iter()
                    .max_by(|a, b| a.weight.total_cmp(&b.weight))
                    .unwrap();
                drivers = vec![Influence {
                    joint: top.joint,
                    weight: 1.,
                }];
            }
            let rest = self.target[i].bias;
            let mut rotations = vec![];
            let mut displacements = vec![];
            for drive in &drivers {
                let j = drive.joint;
                let rot = if mode == Mode::Direct || i == 0 {
                    LayerMap::identity()
                } else {
                    basis(axes_delta(&self.source, j), axes_delta(&self.target, i))
                };
                if !m.take.tracks[j].is_empty() {
                    rotations.push((
                        j,
                        drive.weight * self.strength,
                        rot,
                        inverse(rot),
                        self.source[j].bias,
                    ));
                }
                if m.take.translation.get(j).is_some_and(|x| !x.is_empty()) {
                    displacements.push((j, drive.weight * scale, rot));
                }
            }
            if let [(j, 1., _, _, bias)] = rotations.as_slice()
                && *bias == rest
                && (mode == Mode::Direct
                    || i == 0
                    || parallel(axes_delta(&self.source, *j), axes_delta(&self.target, i)))
            {
                take.tracks[i] = m.take.tracks[*j].clone();
            } else if !rotations.is_empty() {
                let mut keys = Vec::with_capacity(m.duration as usize);
                for tick in 0..m.duration {
                    let mut delta = LayerMap::identity();
                    for &(j, w, q, inv, bias) in &rotations {
                        let angles = sample(&tracks[j], tick.into(), false);
                        // Preserve additional revolutions on fractional drivers.
                        let k = sub(angles, bias).map(|x| x * w);
                        let local = LayerMap::rotation(add(bias, k))
                            .compose(inverse(LayerMap::rotation(bias)));
                        delta = delta.compose(q.compose(local).compose(inv));
                    }
                    let out = animation::euler(delta.compose(LayerMap::rotation(rest)));
                    keys.push(Key::new(tick, out));
                }
                take.tracks[i] = reduce(keys);
            }
            if !displacements.is_empty() {
                if take.translation.is_empty() {
                    take.translation = vec![vec![]; self.target.len()]
                }
                take.translation[i] = (0..m.duration)
                    .map(|t| {
                        Key::new(
                            t,
                            displacements.iter().fold([0.; 3], |at, &(j, w, q)| {
                                let local = sample(&m.take.translation[j], t.into(), false);
                                add(at, q.vector(local).map(|v| v * w))
                            }),
                        )
                    })
                    .collect();
            }
        }
        if mode == Mode::Protect {
            ensure!(
                self.unmapped_goals(m) == 0,
                "接触关节或目标链未匹配，请检查映射或使用比例适配"
            );
            for from in &m.take.targets {
                let (base, tip) = self.endpoints(from).unwrap();
                let mut g = from.clone();
                g.base = base;
                g.tip = tip;
                let at = |v| remap_point(v, self.source[0].pivot, self.target[0].pivot, scale);
                for k in &mut g.keys {
                    k.value = at(k.value);
                }
                g.pole = g.pole.map(at);
                if g.kind == Kind::Look {
                    g.axis = basis(segment(&self.source, from.tip), segment(&self.target, tip))
                        .vector(g.axis)
                }
                take.targets.retain(|old| {
                    !(old.kind == g.kind
                        && old.tip == g.tip
                        && old.start < g.end
                        && old.end > g.start)
                });
                take.targets.push(g)
            }
        }
        result.validate(d)?;
        Ok(result)
    }
    pub fn coverage(&self) -> (usize, usize, usize) {
        let count = self.rows.iter().filter(|r| !r.drivers.is_empty()).count();
        let covered = (0..self.source.len())
            .filter(|i| self.destination(*i).is_some())
            .count();
        (
            count,
            covered,
            self.rows
                .iter()
                .filter(|r| r.confidence < 80 && !r.drivers.is_empty())
                .count(),
        )
    }
}
#[derive(Clone, Default, Debug)]
pub struct Review {
    pub stretch: (f64, u32, usize),
    pub end_error: (f64, u32, usize),
    pub travel: f64,
    pub limited: Option<(u32, usize)>,
    pub peak: (f64, u32, usize),
    pub ratio: (f64, usize),
    /// Full-weight source locks, evaluated even on A/B where no IK was copied.
    pub contact: Option<(f64, u32, usize)>,
    pub motion: animation::Metrics,
}
impl Mapping {
    /// Distances are in the layer's local frame. Path motion may intentionally
    /// move a mapped endpoint so deviation is a cue, not a solver failure.
    pub fn review(&self, m: &Motion, r: &Skeleton, d: u32) -> Result<Review> {
        self.review_against(m, &m.preview_rig()?, r, d)
    }
    pub fn review_against(
        &self,
        m: &Motion,
        source: &Skeleton,
        r: &Skeleton,
        d: u32,
    ) -> Result<Review> {
        source.validate(m.duration)?;
        ensure!(source.motion(m.duration)? == *m, "对照骨架与源动作不同");
        self.validate()?;
        r.validate(d)?;
        ensure!(
            self.matches(m, r) && m.duration <= d && d <= 2048,
            "请先应用对应的映射，最长 2048 刻"
        );

        let mut out = Review {
            motion: r.analyze_poses(d)?,
            ..Review::default()
        };
        let mut prev = None::<Frame>;
        for (i, row) in self.rows.iter().enumerate() {
            let target = length(segment(&self.target, i));
            let from = row
                .drivers
                .iter()
                .map(|w| w.weight * length(segment(&self.source, w.joint)))
                .sum::<f64>();
            if from > 1e-8 && (target / from - 1.).abs() > out.ratio.0 {
                out.ratio = ((target / from - 1.).abs(), i)
            }
        }
        let leaves: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.target.iter().any(|b| b.parent == Some(*i)))
            .filter_map(|(i, r)| Some((i, r.drivers.last()?.joint)))
            .collect();
        for t in 0..m.duration {
            let f = r.frame(t);
            let orig = source.frame(t);
            if let Some(a) = &source.animation {
                for (g, _, lock) in a.controls(t).pins {
                    if !lock || g.weight < 0.999 {
                        continue;
                    }
                    if let Some(i) = self.destination(g.tip) {
                        let target = remap_point(
                            g.at,
                            self.source[0].pivot,
                            self.target[0].pivot,
                            self.root_scale,
                        );
                        let err = length(sub(f.pivots[i], target));
                        if out.contact.is_none_or(|v| err > v.0) {
                            out.contact = Some((err, t, i));
                        }
                    }
                }
            }
            for &(i, j) in &leaves {
                let expected =
                    remap_point(orig.pivots[j], orig.pivots[0], f.pivots[0], self.root_scale);
                let e = length(sub(f.pivots[i], expected));
                if e > out.end_error.0 {
                    out.end_error = (e, t, i)
                }
            }
            if let Some(old) = &prev {
                for (i, (&a, &b)) in old.pivots.iter().zip(&f.pivots).enumerate() {
                    let e = length(sub(a, b));
                    out.travel += e * e;
                    if e > out.peak.0 {
                        out.peak = (e, t, i)
                    }
                }
            }
            for (i, e) in r.edges.iter().enumerate() {
                let [a, b] = e.ends;
                let rest = length(sub(r.points[a].at, r.points[b].at));
                if rest > 1e-6 {
                    let change = (length(sub(f.dots[a], f.dots[b])) / rest - 1.).abs();
                    if change > out.stretch.0 {
                        out.stretch = (change, t, i)
                    }
                }
            }
            if let Some(anim) = &r.animation
                && out.limited.is_none()
            {
                for (i, b) in anim.parts.iter().enumerate() {
                    if let Some([lo, hi]) = b.limits {
                        let v = anim.angles(i, t, r.joints[i].angles(t));
                        if (0..3).any(|k| v[k] < lo[k] || v[k] > hi[k]) {
                            out.limited = Some((t, i));
                            break;
                        }
                    }
                }
            }
            prev = Some(f);
        }
        out.travel = libm::sqrt(
            out.travel / (r.joints.len() * m.duration.saturating_sub(1).max(1) as usize) as f64,
        );
        Ok(out)
    }
}
