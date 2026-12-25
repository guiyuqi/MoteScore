//! Rig-local animation. Path frames are transported from the first knot, so
//! random access and sequential playback solve the same pose.
use super::super::array::{cross, dot};
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Knot {
    pub tick: u32,
    pub at: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Travel {
    Rigid,
    Spine,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    /// The base holds its current position. The tip tries to reach at.
    pub base: usize,
    pub tip: usize,
    pub at: Vec3,
    pub weight: f64,
    pub start: u32,
    pub end: u32,
    pub fade: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub label: String,
    pub action: Action,
    pub start: u32,
    pub end: u32,
    pub offset: f64,
    pub speed: f64,
    pub reverse: bool,
    pub repeat: bool,
    pub fade_in: u32,
    pub fade_out: u32,
    pub weight: f64,
    pub replace: bool,
    /// An empty mask includes every joint.
    pub mask: Vec<usize>,
}
impl Clip {
    pub fn new(label: &str, mut a: Action, start: u32, end: u32) -> Self {
        a.start = 0;
        a.end = None;
        Self {
            label: label.to_owned(),
            action: a,
            start,
            end,
            offset: 0.,
            speed: 1.,
            reverse: false,
            repeat: true,
            fade_in: 0,
            fade_out: 0,
            weight: 1.,
            replace: false,
            mask: vec![],
        }
    }
    pub fn weight_at(&self, t: u32) -> f64 {
        blend(t, self.start, self.end, self.fade_in, self.fade_out) * self.weight
    }
    pub(super) fn apply(
        &self,
        t: u32,
        (i, depth, side, gain): (usize, usize, f64, f64),
        angles: &mut Vec3,
        scale: &mut f64,
    ) {
        let w = self.weight_at(t);
        if w == 0. || !(self.mask.is_empty() || self.mask.contains(&i)) {
            return;
        }
        let a = &self.action;
        let length = f64::from(a.period);
        let elapsed = self.offset + f64::from(t - self.start) * self.speed;
        let mut sample = if self.repeat {
            elapsed.rem_euclid(length)
        } else {
            elapsed.min(length)
        };
        if self.reverse {
            sample = length - sample
        }
        let delta = a
            .phase_value(sample / length + a.phase, depth, side)
            .map(|x| x * gain);
        if a.mode == Mode::Breath {
            if depth == 0 {
                *scale = (*scale
                    + (delta[0] * 0.01 + if self.replace { 1. - *scale } else { 0. }) * w)
                    .clamp(0.05, 4.);
            }
        } else {
            *angles = mix(
                *angles,
                if self.replace {
                    delta
                } else {
                    add(*angles, delta)
                },
                w,
            );
        }
    }
}
fn blend(t: u32, start: u32, end: u32, a: u32, b: u32) -> f64 {
    if !(start..end).contains(&t) {
        return 0.;
    }
    let ramp = |x, n| {
        if n == 0 {
            1.
        } else {
            smooth((f64::from(x) / f64::from(n)).min(1.))
        }
    };
    ramp(t - start, a) * ramp(end - 1 - t, b)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aim {
    pub joint: usize,
    pub at: Vec3,
    pub axis: Vec3,
    pub max_deg: f64,
    pub weight: f64,
    pub start: u32,
    pub end: u32,
    pub fade: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Performance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<Aim>,
    pub path: Vec<Knot>,
    pub mode: Travel,
    pub spine: Vec<usize>,
    pub closed: bool,
    pub uniform: bool,
    pub bend_deg: f64,
    pub goals: Vec<Goal>,
    pub clips: Vec<Clip>,
}
impl Default for Performance {
    fn default() -> Self {
        Self {
            aim: None,
            path: vec![],
            mode: Travel::Spine,
            spine: vec![],
            closed: false,
            uniform: false,
            bend_deg: 65.,
            goals: vec![],
            clips: vec![],
        }
    }
}
impl Performance {
    pub fn chain(r: &Skeleton, tip: usize) -> Vec<usize> {
        let mut i = Some(tip);
        let mut chain = Vec::new();
        while let Some(id) = i {
            chain.push(id);
            i = r.joints[id].parent;
        }
        chain.reverse();
        chain
    }
    pub fn validate(&self, r: &Skeleton, duration: u32) -> Result<()> {
        let n = r.joints.len();
        ensure!(
            self.clips.len() <= 32
                && self.goals.len() <= 8
                && (0.1..=180.).contains(&self.bend_deg),
            "编排片段、目标数或转角限制越界"
        );
        let ok = |k: &Knot| valid_vec(k.at) && k.tick < duration;
        let segment = |a: usize, b: usize| length(sub(r.joints[a].pivot, r.joints[b].pivot)) > 1e-6;
        if !self.path.is_empty() {
            ensure!(
                (2..=128).contains(&self.path.len())
                    && self.path.iter().all(ok)
                    && self
                        .path
                        .windows(2)
                        .all(|w| w[0].tick < w[1].tick && length(sub(w[0].at, w[1].at)) > 1e-6),
                "路径需 2 至 128 个按时间递增、相邻位置不同的控制点"
            );
            ensure!(
                !self.closed
                    || (self.path.len() >= 4 && self.path[0].at == self.path.last().unwrap().at),
                "闭合路径需要至少三个不同的点，末点回到起点"
            );
            ensure!(
                self.spine.len() >= 2
                    && self.spine.len() <= n
                    && self.spine[0] == 0
                    && self.spine.windows(2).all(|w| w[1] < n
                        && r.joints[w[1]].parent == Some(w[0])
                        && segment(w[0], w[1])),
                "脊柱必须从根部开始沿非零长度父子链连续连接"
            );
        } else {
            ensure!(
                self.spine.is_empty() && !self.closed,
                "无路径时请清空路径绑定"
            );
        }
        if let Some(a) = &self.aim {
            ensure!(
                a.joint < n
                    && valid_vec(a.at)
                    && valid_vec(a.axis)
                    && length(a.axis) > 1e-6
                    && (0.0..=180.).contains(&a.max_deg)
                    && (0.0..=1.).contains(&a.weight)
                    && a.start < a.end
                    && a.end <= duration
                    && a.fade <= duration,
                "朝向目标、最大偏角或局部前向轴无效"
            );
        }
        for g in &self.goals {
            ensure!(
                g.tip < n
                    && g.base < n
                    && valid_vec(g.at)
                    && (0.0..=1.).contains(&g.weight)
                    && g.start < g.end
                    && g.end <= duration
                    && g.fade <= duration,
                "IK 目标、时段或权重无效"
            );
            let chain = Self::chain(r, g.tip);
            ensure!(
                chain.contains(&g.base)
                    && (g.base != g.tip || g.tip == 0)
                    && chain
                        .windows(2)
                        .filter(|w| w[0] >= g.base)
                        .all(|w| segment(w[0], w[1])),
                "IK 需要非零长度祖先链，根目标可固定位置"
            );
        }
        for c in &self.clips {
            c.action.validate()?;
            ensure!(
                c.start < c.end
                    && c.end <= duration
                    && c.fade_in <= duration
                    && c.fade_out <= duration
                    && (0.01..=16.).contains(&c.speed)
                    && (0.0..=72000.).contains(&c.offset)
                    && (0.0..=1.).contains(&c.weight)
                    && c.mask.len() <= n
                    && c.mask.iter().all(|&i| i < n)
                    && c.action.start == 0
                    && c.action.end.is_none()
                    && c.label.chars().count() <= 64,
                "动作片段区间、时间倍率、权重或遮罩无效"
            );
        }
        Ok(())
    }
    pub fn cost(&self, n: usize) -> usize {
        n * (4 + self.clips.iter().map(|c| 1 + c.mask.len()).sum::<usize>() + self.goals.len() * 24)
    }
    pub fn curve(&self) -> Vec<Vec3> {
        Path::build(self)
            .samples
            .into_iter()
            .map(|s| s.at)
            .collect()
    }
}

fn mul(a: Vec3, x: f64) -> Vec3 {
    a.map(|v| v * x)
}
fn unit(v: Vec3, fallback: Vec3) -> Vec3 {
    let d = length(v);
    if d < 1e-10 { fallback } else { mul(v, 1. / d) }
}
fn perpendicular(v: Vec3) -> Vec3 {
    let guide = if v[1].abs() > 0.95 {
        [0., 0., 1.]
    } else {
        [0., 1., 0.]
    };
    unit(sub(guide, mul(v, dot(guide, v))), [1., 0., 0.])
}
fn turn(v: Vec3, axis: Vec3, r: f64) -> Vec3 {
    let (s, c) = libm::sincos(r);
    add(
        add(mul(v, c), mul(cross(axis, v), s)),
        mul(axis, dot(axis, v) * (1. - c)),
    )
}
fn transport(v: Vec3, from: Vec3, to: Vec3) -> Vec3 {
    let axis = cross(from, to);
    let d = dot(from, to).clamp(-1., 1.);
    if d < -0.999999 {
        return turn(v, perpendicular(from), std::f64::consts::PI);
    }
    add(
        add(v, cross(axis, v)),
        mul(cross(axis, cross(axis, v)), 1. / (1. + d)),
    )
}
fn limit(dir: Vec3, prev: Vec3, rad: f64) -> Vec3 {
    if dot(dir, prev) >= libm::cos(rad) {
        return dir;
    }
    turn(prev, unit(cross(prev, dir), perpendicular(prev)), rad)
}
#[derive(Clone, Copy)]
struct Sample {
    at: Vec3,
    forward: Vec3,
    up: Vec3,
    s: f64,
}
pub(super) struct Path {
    samples: Vec<Sample>,
    knots: Vec<f64>,
}
impl Path {
    pub(super) fn build(p: &Performance) -> Self {
        let mut samples: Vec<Sample> = vec![];
        let mut knots = vec![0.];
        let points = &p.path;
        if points.len() < 2 {
            return Self { samples, knots };
        }
        let last = points.len() - 1;
        for i in 0..last {
            let a = points[i].at;
            let b = points[i + 1].at;
            let prev = if i > 0 {
                points[i - 1].at
            } else if p.closed {
                points[last - 1].at
            } else {
                sub(mul(a, 2.), b)
            };
            let next = if i + 1 < last {
                points[i + 2].at
            } else if p.closed {
                points[1].at
            } else {
                sub(mul(b, 2.), a)
            };
            let d = length(sub(a, b));
            let tangent = |v, w| mul(unit(sub(w, v), unit(sub(b, a), [1., 0., 0.])), d / 3.);
            let c = add(a, tangent(prev, b));
            let e = sub(b, tangent(a, next));
            for j in usize::from(i > 0)..=32 {
                let t = j as f64 / 32.;
                let u = mix(a, c, t);
                let v = mix(c, e, t);
                let w = mix(e, b, t);
                let left = mix(u, v, t);
                let right = mix(v, w, t);
                let at = mix(left, right, t);
                let forward = unit(sub(right, left), [1., 0., 0.]);
                let (s, up) = samples.last().map_or_else(
                    || (0., perpendicular(forward)),
                    |l| {
                        let q = transport(l.up, l.forward, forward);
                        (
                            l.s + length(sub(at, l.at)),
                            unit(
                                sub(q, mul(forward, dot(q, forward))),
                                perpendicular(forward),
                            ),
                        )
                    },
                );
                samples.push(Sample { at, forward, up, s });
            }
            knots.push(samples.last().unwrap().s);
        }
        if p.closed {
            // Distribute residual twist along arc length to close the seam.
            let end = *samples.last().unwrap();
            let first = samples[0];
            let twist = libm::atan2(
                dot(cross(end.up, first.up), first.forward),
                dot(end.up, first.up),
            );
            for a in &mut samples {
                a.up = turn(a.up, a.forward, twist * a.s / end.s)
            }
        }
        Self { samples, knots }
    }
    fn distance(&self, p: &Performance, t: u32) -> f64 {
        let k = &p.path;
        let last = k.len() - 1;
        let t = t.clamp(k[0].tick, k[last].tick);
        let (i, j) = if p.uniform {
            (0, last)
        } else {
            let j = k.partition_point(|a| a.tick < t).max(1);
            (j - 1, j)
        };
        self.knots[i]
            + (self.knots[j] - self.knots[i]) * f64::from(t - k[i].tick)
                / f64::from(k[j].tick - k[i].tick)
    }
    fn sample(&self, mut d: f64, closed: bool) -> Sample {
        let end = *self.samples.last().unwrap();
        if closed {
            d = d.rem_euclid(end.s)
        }
        if d <= 0. || d >= end.s {
            let a = if d <= 0. { self.samples[0] } else { end };
            return Sample {
                at: add(a.at, mul(a.forward, d - a.s)),
                ..a
            };
        }
        let i = self.samples.partition_point(|s| s.s < d);
        let a = self.samples[i - 1];
        let b = self.samples[i];
        let t = (d - a.s) / (b.s - a.s);
        let forward = unit(mix(a.forward, b.forward, t), a.forward);
        let up = unit(cross(cross(forward, mix(a.up, b.up, t)), forward), a.up);
        Sample {
            at: mix(a.at, b.at, t),
            s: d,
            forward,
            up,
        }
    }
}

pub(super) fn align(from: Vec3, to: Vec3) -> LayerMap {
    LayerMap::basis([[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|v| transport(v, from, to)))
}
fn orient(axis: Vec3, s: Sample) -> LayerMap {
    let up = perpendicular(axis);
    let side = cross(axis, up);
    let basis = [axis, up, side];
    let target = LayerMap::basis([s.forward, s.up, cross(s.forward, s.up)]);
    LayerMap::basis(std::array::from_fn(|i| target.vector(basis.map(|v| v[i]))))
}

fn fabrik(points: &mut [Vec3], target: Vec3, rad: f64, prior: Option<Vec3>) {
    let root = points[0];
    let lens: Vec<_> = points.windows(2).map(|w| length(sub(w[1], w[0]))).collect();
    let n = lens.len();
    let reach = lens.iter().sum::<f64>();
    let direct = unit(sub(target, root), [1., 0., 0.]);
    if length(sub(target, root)) >= reach {
        for i in 0..n {
            points[i + 1] = add(points[i], mul(direct, lens[i]));
        }
    } else if n > 1
        && points[1..]
            .iter()
            .all(|&p| length(cross(sub(p, root), direct)) < 1e-7)
    {
        // An exactly straight initial pose cannot choose an elbow side on its own.
        points[n / 2] = add(points[n / 2], mul(perpendicular(direct), 0.15 * reach));
    }
    for _ in 0..12 {
        points[n] = target;
        for i in (0..n).rev() {
            points[i] = add(
                points[i + 1],
                mul(
                    unit(sub(points[i], points[i + 1]), mul(direct, -1.)),
                    lens[i],
                ),
            );
        }
        points[0] = root;
        let mut prev = prior;
        for i in 0..n {
            let mut dir = unit(sub(points[i + 1], points[i]), direct);
            if let Some(p) = prev {
                dir = limit(dir, p, rad)
            }
            points[i + 1] = add(points[i], mul(dir, lens[i]));
            prev = Some(dir);
        }
        if length(sub(points[n], target)) < 1e-5 {
            break;
        }
    }
}

impl Performance {
    pub(super) fn solve(
        &self,
        r: &Skeleton,
        t: u32,
        path: &Path,
        tf: &mut [(LayerMap, usize)],
        pivots: &mut [Vec3],
    ) -> LayerMap {
        let dynamic = r
            .animation
            .as_deref()
            .map(|a| a.controls(t))
            .unwrap_or_default();
        if self.path.is_empty()
            && self.goals.is_empty()
            && self.aim.is_none()
            && dynamic.pins.is_empty()
            && dynamic.looks.is_empty()
        {
            return LayerMap::identity();
        }
        let original = pivots.to_owned();
        let rest = |i: usize| r.joints[i].pivot;
        let n = r.joints.len();
        let rad = self.bend_deg.to_radians();
        let bend = |i: usize| {
            r.animation
                .as_deref()
                .and_then(|a| a.parts[i].bend)
                .map_or(rad, |v| v.to_radians().min(rad))
        };
        let mut basis = vec![LayerMap::identity(); n];
        let mut pinned = vec![false; n];
        if !self.path.is_empty() {
            let mut d = path.distance(self, t);
            let head = path.sample(d, self.closed);
            let axis = unit(
                sub(rest(0), rest(*self.spine.last().unwrap())),
                unit(sub(rest(0), rest(self.spine[1])), [1., 0., 0.]),
            );
            let facing = orient(axis, head);
            basis.fill(facing);
            pivots[0] = head.at;
            pinned[0] = true;
            if self.mode == Travel::Spine {
                let mut prev = None;
                let mut guide = head.at;
                for pair in self.spine.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let bind = sub(rest(b), rest(a));
                    let current = sub(original[b], original[a]);
                    let len = length(bind);
                    d -= len;
                    let s = path.sample(d, self.closed);
                    let rot = orient(axis, s);
                    // Keep procedural articulation as a displacement relative
                    // to bind pose, then project it back onto the joint sphere.
                    let delta = rot.vector(sub(current, bind));
                    let correction = mix(guide, pivots[a], 0.22);
                    let mut dir = unit(
                        add(sub(s.at, correction), mul(delta, 0.55)),
                        mul(s.forward, -1.),
                    );
                    guide = s.at;
                    if let Some(p) = prev {
                        dir = limit(dir, p, bend(a))
                    }
                    pivots[b] = add(pivots[a], mul(dir, len));
                    pinned[b] = true;
                    basis[b] = rot;
                    prev = Some(dir);
                }
            }
        }
        // Transport unbound branches with their closest driven ancestor.
        let update = |pivots: &mut [Vec3], basis: &mut [LayerMap], pinned: &[bool]| {
            for (i, b) in r.joints.iter().enumerate().skip(1) {
                if !pinned[i] {
                    let a = b.parent.unwrap();
                    basis[i] = basis[a];
                    pivots[i] = add(pivots[a], basis[i].vector(sub(original[i], original[a])));
                }
            }
        };
        update(pivots, &mut basis, &pinned);
        for (g, pole) in self
            .goals
            .iter()
            .map(|g| (g, None))
            .chain(dynamic.pins.iter().map(|(g, p, _)| (g, *p)))
        {
            let w = g.weight * blend(t, g.start, g.end, g.fade, g.fade);
            if w == 0. {
                continue;
            }
            let target = mix(pivots[g.tip], g.at, w);
            if g.tip == 0 {
                let shift = sub(target, pivots[0]);
                for p in pivots.iter_mut() {
                    *p = add(*p, shift)
                }
                continue;
            }
            let ids = Self::chain(r, g.tip);
            let ids = &ids[ids.iter().position(|&i| i == g.base).unwrap()..];
            let mut points: Vec<_> = ids.iter().map(|&i| pivots[i]).collect();
            let prior = r.joints[g.base]
                .parent
                .map(|i| unit(sub(pivots[g.base], pivots[i]), [1., 0., 0.]));
            let unconstrained = points.clone();
            let direct = unit(sub(g.at, points[0]), [1., 0., 0.]);
            let hinge = pole.filter(|_| points.len() == 3);
            if let Some(p) = hinge {
                let root = points[0];
                let a = length(sub(points[1], root));
                let b = length(sub(points[2], points[1]));
                let d = length(sub(g.at, root)).clamp((a - b).abs().max(1e-9), a + b);
                let u = ((a * a - b * b + d * d) / (2. * d)).clamp(-a, a);
                let v = libm::sqrt((a * a - u * u).max(0.));
                let perp = unit(
                    cross(cross(direct, sub(p, root)), direct),
                    perpendicular(direct),
                );
                points[1] = add(root, add(mul(direct, u), mul(perp, v)));
                points[2] = add(root, mul(direct, d));
            } else {
                fabrik(&mut points, g.at, rad, prior);
            }
            if r.animation.is_some() {
                // Clamp relative directions and preserve lengths after pole placement.
                let mut prev = prior;
                let mut old = points[0];
                for j in 1..points.len() {
                    let raw = sub(points[j], old);
                    old = points[j];
                    let v = unit(raw, direct);
                    let dir = prev.map_or(v, |q| limit(v, q, bend(ids[j - 1])));
                    points[j] = add(points[j - 1], mul(dir, length(raw)));
                    prev = Some(dir);
                }
            }
            // Interpolate segment directions, not the target. Re-solving a
            // nearly released IK goal may otherwise snap to another elbow.
            if w < 1. {
                let mut previous = prior;
                let mut solved = points[0];
                for i in 1..ids.len() {
                    let old = sub(pivots[ids[i]], pivots[ids[i - 1]]);
                    let goal = sub(points[i], solved);
                    solved = points[i];
                    let u = unit(old, [1., 0., 0.]);
                    let v = unit(goal, u);
                    let a = unit(cross(u, v), perpendicular(u));
                    let mut dir = turn(u, a, w * libm::acos(dot(u, v).clamp(-1., 1.)));
                    if let Some(prev) = previous {
                        dir = limit(dir, prev, bend(ids[i - 1]))
                    }
                    points[i] = add(points[i - 1], mul(dir, length(old)));
                    previous = Some(dir);
                }
            }
            // Preserve all off-chain child lengths, including downstream spine.
            for (k, &i) in ids.iter().enumerate() {
                let a = if k + 1 < ids.len() { k } else { k - 1 };
                let dir = unit(sub(points[a + 1], points[a]), [1., 0., 0.]);
                let was = unit(sub(unconstrained[a + 1], unconstrained[a]), dir);
                basis[i] = align(was, dir).compose(basis[i]);
                pivots[i] = points[k];
                pinned[i] = true;
            }
            for j in g.base + 1..n {
                if !ids.contains(&j)
                    && r.joints[j]
                        .parent
                        .is_some_and(|p| ids.contains(&p) && p != g.base)
                {
                    pinned[j] = false;
                }
                if !pinned[r.joints[j].parent.unwrap()] && r.joints[j].parent.unwrap() > g.base {
                    pinned[j] = false;
                }
            }
            update(pivots, &mut basis, &pinned);
        }
        // Apply a look constraint to the selected joint and its free branches.
        // Do not move pivots already driven by a path or a positional target.
        for a in self.aim.iter().chain(&dynamic.looks) {
            let i = a.joint;
            let axis = unit(basis[i].vector(tf[i].0.vector(a.axis)), [1., 0., 0.]);
            let to = unit(sub(a.at, pivots[i]), axis);
            let turn_by = libm::acos(dot(axis, to).clamp(-1., 1.)).min(a.max_deg.to_radians())
                * a.weight
                * blend(t, a.start, a.end, a.fade, a.fade);
            if turn_by > 0. {
                let normal = unit(cross(axis, to), perpendicular(axis));
                let rot = LayerMap::basis(
                    [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|v| turn(v, normal, turn_by)),
                );
                basis[i] = rot.compose(basis[i]);
                let mut moved = vec![false; n];
                moved[i] = true;
                for j in i + 1..n {
                    let parent = r.joints[j].parent.unwrap();
                    if !pinned[j] && moved[parent] {
                        moved[j] = true;
                        pivots[j] = add(pivots[i], rot.vector(sub(pivots[j], pivots[i])));
                        basis[j] = rot.compose(basis[j]);
                    }
                }
            }
        }
        let mut root = LayerMap::identity();
        for i in 0..n {
            let map = basis[i].shift(sub(pivots[i], basis[i].vector(original[i])));
            tf[i].0 = map.compose(tf[i].0);
            if i == 0 {
                root = map
            }
        }
        root
    }
}

#[derive(Clone, Debug, Default)]
pub struct Analysis {
    pub dot_step: f64,
    pub fastest_dot: u32,
    pub speed: f64,
    pub bend: f64,
    pub stretch: f64,
    pub miss: f64,
    pub contacts: usize,
    pub near: usize,
    pub fastest: u32,
    pub tightest: u32,
    pub worst_target: u32,
    pub crowded: u32,
}
impl Skeleton {
    pub fn analyze_motion(&self, duration: u32) -> Result<Analysis> {
        self.validate(duration)?;
        let mut a = Analysis::default();
        let fallback = Performance::default();
        let p = self.performance.as_ref().unwrap_or(&fallback);
        ensure!(
            duration as usize * (self.count().pow(2) + p.cost(self.joints.len())) <= 80_000_000,
            "运动分析超出计算预算"
        );
        let table = Path::build(p);
        let mut last: Option<Frame> = None;
        for t in 0..duration {
            let f = self.pose(t, Some(&table));
            if let Some(prev) = last {
                for (&u, &v) in prev.dots.iter().zip(&f.dots) {
                    let step = length(sub(v, u));
                    if step > a.dot_step {
                        a.dot_step = step;
                        a.fastest_dot = t
                    }
                }
                for (&u, &v) in prev.pivots.iter().zip(&f.pivots) {
                    let speed = length(sub(v, u));
                    if speed > a.speed {
                        a.speed = speed;
                        a.fastest = t
                    }
                }
            }
            for (i, b) in self.joints.iter().enumerate().skip(1) {
                let parent = b.parent.unwrap();
                let now = length(sub(f.pivots[i], f.pivots[parent]));
                let base = length(sub(b.pivot, self.joints[parent].pivot));
                a.stretch = a.stretch.max((now - base).abs());
            }
            for w in p.spine.windows(3) {
                let d = |i, j| unit(sub(f.pivots[i], f.pivots[j]), [1., 0., 0.]);
                let angle =
                    libm::acos(dot(d(w[1], w[0]), d(w[2], w[1])).clamp(-1., 1.)).to_degrees();
                if angle > a.bend {
                    a.bend = angle;
                    a.tightest = t
                }
            }
            let dynamic = self
                .animation
                .as_deref()
                .map(|a| a.controls(t))
                .unwrap_or_default();
            for g in p.goals.iter().chain(dynamic.pins.iter().map(|v| &v.0)) {
                if g.weight * blend(t, g.start, g.end, g.fade, g.fade) > 0.999 {
                    let miss = length(sub(g.at, f.pivots[g.tip]));
                    if miss > a.miss {
                        a.miss = miss;
                        a.worst_target = t
                    }
                }
            }
            let count = f.remaining(self.gap).iter().sum();
            if count > a.near {
                a.near = count;
                a.crowded = t
            }
            for (i, &u) in p.spine.iter().enumerate() {
                for &v in p.spine.iter().skip(i + 2) {
                    if length(sub(f.pivots[u], f.pivots[v])) < self.gap {
                        a.contacts += 1
                    }
                }
            }
            last = Some(f);
        }
        Ok(a)
    }
}
