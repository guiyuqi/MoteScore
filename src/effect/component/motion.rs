//! The component's spatial clock is the project clock. Its independent
//! emitter clocks may repeat or pause without rewinding the flight path.
use super::*;
use crate::effect::LayerMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    pub keys: Vec<Key>,
    pub orient: String,
    pub target: Vec3,
    pub curve: String,
    pub seed: u32,
    pub nearest: bool,
    pub size_variation: f64,
    pub turn_variation: f64,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            keys: vec![],
            orient: "fixed".into(),
            target: [0.; 3],
            curve: "smooth".into(),
            seed: 7,
            nearest: false,
            size_variation: 0.,
            turn_variation: 0.,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    #[serde(default)]
    pub offset: Vec3,
    #[serde(default)]
    pub rotation: Vec3,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default = "rest")]
    pub form: String,
    #[serde(default = "two")]
    pub spacing: f64,
    #[serde(default = "sixty")]
    pub angle: f64,
    #[serde(default)]
    pub points: Vec<Vec3>,
}
fn rest() -> String {
    "rest".into()
}
fn two() -> f64 {
    2.
}
fn sixty() -> f64 {
    60.
}
impl Default for Key {
    fn default() -> Self {
        Self {
            tick: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
            scale: 1.,
            form: rest(),
            spacing: two(),
            angle: sixty(),
            points: vec![],
        }
    }
}
pub const FORMS: [(&str, &str); 10] = [
    ("rest", "原布局"),
    ("line", "横队"),
    ("column", "纵队"),
    ("vee", "雁阵"),
    ("fan", "扇形"),
    ("ring", "圆环"),
    ("spiral", "螺旋"),
    ("path", "折线"),
    ("scatter", "散布"),
    ("custom", "自定"),
];

fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: Vec3, k: f64) -> Vec3 {
    a.map(|x| x * k)
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn norm(a: Vec3) -> f64 {
    libm::sqrt(dot(a, a))
}
fn lerp(a: Vec3, b: Vec3, u: f64) -> Vec3 {
    add(a, mul(sub(b, a), u))
}
fn smooth(u: f64) -> f64 {
    u * u * (3. - 2. * u)
}
fn random(seed: u32, id: &str, k: u32) -> f64 {
    let mut h = id.bytes().fold(seed ^ 2166136261, |h, c| {
        (h ^ u32::from(c)).wrapping_mul(16777619)
    }) ^ k;
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    f64::from(h ^ (h >> 16)) / f64::from(u32::MAX) * 2. - 1.
}
fn rotate([x, y, z]: Vec3, [pitch, yaw, roll]: Vec3) -> Vec3 {
    let trig = |d: f64| (libm::cos(d.to_radians()), libm::sin(d.to_radians()));
    let (c, s) = trig(roll);
    let (x, y) = (x * c - y * s, x * s + y * c);
    let (c, s) = trig(pitch);
    let (y, z) = (y * c + z * s, z * c - y * s);
    let (c, s) = trig(yaw);
    [x * c + z * s, y, z * c - x * s]
}
const AXES: [Vec3; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
impl Key {
    fn slots(&self, rest: &[Vec3], ids: &[&str], seed: u32) -> Result<Vec<Vec3>> {
        let count = rest.len();
        ensure!(
            valid_vec(self.offset)
                && self.rotation.iter().all(|x| x.abs() <= 3600.)
                && (0.01..=64.).contains(&self.scale)
                && (0.0..=10000.).contains(&self.spacing)
                && (0.0..=360.).contains(&self.angle)
                && self.points.len() <= 256
                && self.points.iter().copied().all(valid_vec),
            "第 {} 刻的编队坐标、间距、张角或尺寸越界",
            self.tick
        );
        if matches!(self.form.as_str(), "path" | "custom") {
            ensure!(
                self.points.first() == Some(&[0.; 3]),
                "编队坐标首点必须为 [0,0,0]"
            );
            if self.form == "custom" {
                ensure!(
                    self.points.len() == count,
                    "自定编队需要 {} 个点（含源与停用副本）",
                    count
                );
                return Ok(self.points.clone());
            }
            let mut out = vec![[0.; 3]];
            out.extend(layout::sample(&self.points, count)?);
            return Ok(out);
        }
        ensure!(
            FORMS.iter().any(|(s, _)| *s == self.form),
            "未知编队 {}",
            self.form
        );
        let mut out = vec![[0.; 3]];
        for i in 1..count {
            let j = i.div_ceil(2) as f64;
            let side = if i % 2 == 1 { -1. } else { 1. };
            let step = j * self.spacing;
            let theta = self.angle.to_radians() * 0.5;
            let a = std::f64::consts::TAU * i as f64 / count as f64;
            let pos = match self.form.as_str() {
                "line" => [side * step, 0., 0.],
                "column" => [0., 0., -(i as f64) * self.spacing],
                "vee" | "fan" => {
                    let forward = if self.form == "vee" { -1. } else { 1. };
                    [
                        side * step * libm::sin(theta),
                        0.,
                        forward * step * libm::cos(theta),
                    ]
                }
                "ring" => mul([libm::sin(a), 0., libm::cos(a) - 1.], self.spacing),
                "spiral" => {
                    let a = i as f64 * 2.399963229728653;
                    let r = libm::sqrt(i as f64);
                    mul(
                        [r * libm::sin(a), i as f64 * 0.22, r * libm::cos(a)],
                        self.spacing,
                    )
                }
                "scatter" => std::array::from_fn(|k| {
                    random(seed, ids[i], k as u32) * self.spacing * if k == 1 { 0.4 } else { 1. }
                }),
                _ => rest[i],
            };
            out.push(pos);
        }
        Ok(out)
    }
}

// Minimum sum of squared displacements. The source remains slot zero. Ties
// keep document order. Author-defined slots and restored poses keep their ids.
fn match_slots(prev: &[Vec3], next: &mut [Vec3]) {
    let raw = next.to_vec();
    let p = assignment(prev.len() - 1, |a, k| {
        let d = sub(prev[a + 1], raw[k + 1]);
        dot(d, d)
    });
    for j in 1..prev.len() {
        next[p[j]] = raw[j]
    }
}
// Returns 1-indexed row per column, with a sentinel in slot zero.
pub(super) fn assignment(size: usize, score: impl Fn(usize, usize) -> f64) -> Vec<usize> {
    let n = size + 1;
    let (mut u, mut v) = (vec![0.; n], vec![0.; n]);
    let (mut p, mut way) = (vec![0; n], vec![0; n]);
    for i in 1..n {
        p[0] = i;
        let mut j = 0;
        let mut minv = vec![f64::INFINITY; n];
        let mut used = vec![false; n];
        loop {
            used[j] = true;
            let a = p[j];
            let (mut delta, mut best) = (f64::INFINITY, 0);
            for k in 1..n {
                if used[k] {
                    continue;
                }
                let cost = score(a - 1, k - 1) - u[a] - v[k];
                if cost < minv[k] {
                    minv[k] = cost;
                    way[k] = j;
                }
                if minv[k] < delta {
                    delta = minv[k];
                    best = k;
                }
            }
            for k in 0..n {
                if used[k] {
                    u[p[k]] += delta;
                    v[k] -= delta;
                } else {
                    minv[k] -= delta;
                }
            }
            j = best;
            if p[j] == 0 {
                break;
            }
        }
        while j != 0 {
            let k = way[j];
            p[j] = p[k];
            j = k;
        }
    }
    p
}

#[derive(Debug, PartialEq)]
struct Route {
    motion: Motion,
    slots: Vec<Vec<Vec3>>,
}
#[derive(Clone, Copy)]
struct Sample {
    offset: Vec3,
    rotation: Vec3,
    scale: f64,
    slot: Vec3,
}
impl Route {
    fn new(m: &Motion, rest: &[Vec3], ids: &[&str], n: u32) -> Result<Self> {
        ensure!(
            (1..=256).contains(&m.keys.len())
                && m.keys.last().unwrap().tick < n
                && m.keys.windows(2).all(|w| w[0].tick < w[1].tick),
            "运动需要 1–256 个按时间递增且在作品内的关键帧"
        );
        ensure!(
            matches!(m.orient.as_str(), "fixed" | "path" | "target")
                && valid_vec(m.target)
                && matches!(m.curve.as_str(), "linear" | "smooth")
                && (0.0..=0.95).contains(&m.size_variation)
                && (0.0..=180.).contains(&m.turn_variation),
            "航线插值、朝向或随机幅度不正确"
        );
        let mut slots = Vec::<Vec<Vec3>>::new();
        for k in &m.keys {
            let mut pts = k.slots(rest, ids, m.seed)?;
            if m.nearest
                && !matches!(k.form.as_str(), "rest" | "custom")
                && let Some(prev) = slots.last()
            {
                match_slots(prev, &mut pts);
            }
            slots.push(pts);
        }
        Ok(Self {
            motion: m.clone(),
            slots,
        })
    }
    fn at(&self, i: usize, t: f64) -> Sample {
        let keys = &self.motion.keys;
        let b = keys
            .partition_point(|k| f64::from(k.tick) < t)
            .min(keys.len() - 1);
        let a = b.saturating_sub(1);
        let (p, q) = (&keys[a], &keys[b]);
        let u = ((t - f64::from(p.tick)) / f64::from((q.tick - p.tick).max(1))).clamp(0., 1.);
        let mut offset = lerp(p.offset, q.offset, u);
        let v = if self.motion.curve == "linear" {
            u
        } else {
            let l = &keys[a.saturating_sub(1)];
            let r = &keys[(b + 1).min(keys.len() - 1)];
            let dt = (q.tick - p.tick) as f64;
            let m0 = mul(
                sub(q.offset, l.offset),
                dt / f64::from((q.tick - l.tick).max(1)),
            );
            let m1 = mul(
                sub(r.offset, p.offset),
                dt / f64::from((r.tick - p.tick).max(1)),
            );
            let w = smooth(u);
            offset = add(
                lerp(p.offset, q.offset, w),
                add(mul(m0, u * (1. - u) * (1. - u)), mul(m1, -u * u * (1. - u))),
            );
            w
        };
        Sample {
            offset,
            rotation: lerp(p.rotation, q.rotation, v),
            scale: p.scale + (q.scale - p.scale) * v,
            slot: lerp(self.slots[a][i], self.slots[b][i], v),
        }
    }
    fn turn(&self, t: f64, center: Vec3, mut r: Vec3, parent: Vec3) -> Vec3 {
        let dir = match self.motion.orient.as_str() {
            "path" => {
                let keys = &self.motion.keys;
                let at = t.clamp(keys[0].tick as f64, keys.last().unwrap().tick as f64);
                sub(self.at(0, at + 1.).offset, self.at(0, at - 1.).offset)
            }
            "target" => {
                let dir = sub(self.motion.target, center);
                if parent == [0.; 3] {
                    dir
                } else {
                    // Solve the parent's projected XZ basis for the local yaw. Subtracting
                    // just its yaw would still miss the world bearing when the group banks.
                    let [dx, _, dz] = dir;
                    let [xx, _, xz] = rotate([1., 0., 0.], parent);
                    let [zx, _, zz] = rotate([0., 0., 1.], parent);
                    let det = xx * zz - xz * zx;
                    if det.abs() < 1e-9 {
                        // Edge-on: only one horizontal direction is reachable.
                        [xx * dx + xz * dz, 0., zx * dx + zz * dz]
                    } else {
                        [(zz * dx - zx * dz) / det, 0., (xx * dz - xz * dx) / det]
                    }
                }
            }
            _ => return r,
        };
        if dir[0] * dir[0] + dir[2] * dir[2] > 1e-16 {
            r[1] += libm::atan2(dir[0], dir[2]).to_degrees();
        }
        r
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::effect) struct Placement {
    base: Pose,
    center: Vec3,
    slot: usize,
    shared: Option<Arc<Route>>,
    local: Option<Arc<Route>>,
    pub(super) formation: Option<Arc<Vec<formation::Window>>>,
    correction: Option<Arc<Vec<encounter::Key>>>,
    adjustments: Option<Arc<trail::Offsets>>,
    size: f64,
    turn: f64,
}
impl Placement {
    /// A temporal brush moved in the authored array's coordinates. Convert
    /// only that vector into the new basis, without translating it twice.
    pub(in crate::effect) fn carry(&self, t: u32, [x, y, z]: Vec3) -> Vec3 {
        let [c, s] = self.base.trig;
        let local = [x * c - z * s, y, x * s + z * c].map(|v| v / self.base.scale);
        self.at(t).vector(local)
    }
    pub(in crate::effect) fn rest(&self) -> Option<Self> {
        (self.slot != 0).then(|| Self {
            shared: None,
            local: None,
            formation: None,
            correction: None,
            adjustments: None,
            ..self.clone()
        })
    }
    pub(in crate::effect) fn dynamic(&self) -> bool {
        self.local.is_some()
            || self.shared.is_some()
            || self.formation.is_some()
            || self.correction.is_some()
            || self.adjustments.is_some()
    }
    pub(in crate::effect) fn at(&self, t: u32) -> Pose {
        if !self.dynamic() {
            return self.base;
        }
        let Some(track) = &self.adjustments else {
            return self.raw(t);
        };
        let (delta, shift) = track.sample(t);
        let mut p = self.raw(t);
        if shift != 0. {
            let u = (t as f64 + shift).clamp(0., (track.duration - 1) as f64);
            let from = self.raw(u.floor() as u32).offset;
            let to = self.raw(u.ceil() as u32).offset;
            p.offset = add(from, mul(sub(to, from), u.fract()));
        }
        p.offset = add(p.offset, delta);
        p
    }
    fn raw(&self, t: u32) -> Pose {
        let mut p = self.base;
        let t = t as f64;
        let (slot, rot, scale) = if let Some(r) = &self.shared {
            let a = r.at(self.slot, t);
            let origin = add(self.center, a.offset);
            let rot = r.turn(t, origin, a.rotation, [0.; 3]);
            (add(origin, rotate(mul(a.slot, a.scale), rot)), rot, a.scale)
        } else {
            (p.point(p.pivot), [0.; 3], 1.)
        };
        let mut local_turn = [0., self.turn, 0.];
        let mut center = slot;
        if let Some(track) = &self.formation {
            center = add(center, formation::at(track, t as u32));
        }
        if let Some(track) = &self.correction {
            let (delta, bank) = encounter::sample(track, t as u32);
            center = add(center, delta);
            local_turn[2] += bank;
        }
        if let Some(r) = &self.local {
            let a = r.at(0, t);
            center = add(center, rotate(mul(a.offset, scale), rot));
            local_turn = add(local_turn, r.turn(t, center, a.rotation, rot));
            p.scale *= a.scale;
        }
        let [co, si] = p.trig;
        let basis = [[co, 0., -si], [0., 1., 0.], [si, 0., co]];
        p.axes = Some(basis.map(|v| rotate(rotate(v, local_turn), rot)));
        p.offset = sub(center, p.pivot);
        p.scale *= scale * self.size;
        p
    }
    pub(in crate::effect) fn map(&self, t: u32) -> LayerMap {
        let p = self.at(t);
        LayerMap::basis(AXES.map(|v| p.vector(v))).shift(p.point([0.; 3]))
    }
    // Keep the author's formation and local motion, remove avoidance only.
    pub(super) fn authored(&self) -> Self {
        Self {
            correction: None,
            ..self.clone()
        }
    }
    pub(super) fn trial(&self, keys: &[encounter::Key]) -> Self {
        Self {
            correction: Some(Arc::new(keys.to_vec())),
            ..self.clone()
        }
    }
    /// Reorient an emitted point around the same pivot as playback.
    pub(super) fn remap(&self, trial: &Self, t: u32) -> impl Fn(Vec3) -> Vec3 + use<> {
        let a = self.at(t);
        let b = trial.at(t);
        let from = a.point(a.pivot);
        let to = b.point(b.pivot);
        let axes = AXES.map(|v| mul(a.vector(v), 1. / (a.scale * a.scale)));
        move |at| {
            let v = sub(at, from);
            let local = axes.map(|u| u[0] * v[0] + u[1] * v[1] + u[2] * v[2]);
            add(to, b.vector(local))
        }
    }
    pub(super) fn position(&self, t: u32) -> Vec3 {
        self.at(t).point(self.base.pivot)
    }
}
pub(super) fn prepare(c: &Definition, n: u32) -> Result<Vec<Placement>> {
    ensure!(
        c.instances.len() < 32 && valid_vec(c.pivot),
        "组内最多 32 份，检查支点"
    );
    if let Some(bake) = &c.encounter {
        bake.validate(c, n)?;
    }
    let mut rest = vec![[0.; 3]];
    let mut ids = vec![c.id.as_str()];
    let mut bases = vec![Pose::new(
        c,
        &Instance {
            id: c.id.clone(),
            ..Default::default()
        },
    )?];
    for q in &c.instances {
        let p = Pose::new(c, q)?;
        rest.push(sub(p.point(p.pivot), c.pivot));
        bases.push(p);
        ids.push(&q.id);
    }
    let shared = c
        .motion
        .as_ref()
        .map(|m| Route::new(m, &rest, &ids, n).map(Arc::new))
        .transpose()?;
    let mut paths = bases
        .into_iter()
        .enumerate()
        .map(|(slot, base)| {
            let mut size = 1.;
            let mut turn = 0.;
            let mut local = None;
            if slot > 0 {
                let copy = &c.instances[slot - 1];
                if let Some(m) = &c.motion {
                    size += random(m.seed, &copy.id, 5) * m.size_variation;
                    turn = random(m.seed, &copy.id, 6) * m.turn_variation;
                }
                if let Some(m) = &copy.motion {
                    ensure!(
                        m.keys.iter().all(|k| k.form == "rest")
                            && !m.nearest
                            && m.size_variation == 0.
                            && m.turn_variation == 0.,
                        "单份修正仅可设置路径、旋转和缩放"
                    );
                    local = Some(Arc::new(Route::new(m, &[[0.; 3]], &[&copy.id], n)?));
                }
            }
            Ok(Placement {
                base,
                center: c.pivot,
                slot,
                shared: shared.clone(),
                formation: None,
                adjustments: None,
                correction: slot
                    .checked_sub(1)
                    .and_then(|i| c.encounter.as_ref()?.tracks.get(&c.instances[i].id))
                    .map(|track| Arc::new(track.clone())),
                local,
                size,
                turn,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    formation::compile(c, n, &mut paths)?;
    if !c.nudges.is_empty() {
        for (p, track) in paths.iter_mut().zip(trail::tracks(c, n)?) {
            p.adjustments = track.map(Arc::new);
        }
    }
    Ok(paths)
}

pub fn positions(c: &Definition, n: u32, ticks: &[u32]) -> Result<Vec<Vec<Vec3>>> {
    ensure!(
        ticks.len() <= 1024 && ticks.iter().all(|t| *t < n),
        "采样刻超出范围"
    );
    let group = prepare(c, n)?;
    Ok(ticks
        .iter()
        .map(|&t| group.iter().map(|p| p.position(t)).collect())
        .collect())
}

pub fn report(c: &Definition, n: u32, ticks: &[u32]) -> Result<Value> {
    ensure!(
        ticks.len() <= 64 && ticks.iter().all(|t| *t < n) && (1..=72000).contains(&n),
        "超出运动采样范围"
    );
    let group = prepare(c, n)?;
    let mut rows = vec![];
    let mut speeds = vec![];
    let mut closest = f64::INFINITY;
    let mut encounter = Value::Null;
    let mut prev: Vec<Vec3> = Vec::new();
    let stride = n.div_ceil(4096);
    let enabled = |i: usize| i == 0 || c.instances[i - 1].enabled;
    let name = |i: usize| {
        if i == 0 {
            None
        } else {
            Some(c.instances[i - 1].id.as_str())
        }
    };
    for (i, p) in group.iter().enumerate() {
        rows.push(json!({"copy":name(i),"enabled":enabled(i),"samples":ticks.iter().map(|&t|json!({"tick":t,"position":p.position(t),"forward":p.at(t).vector([0.,0.,1.]),"scale":p.at(t).scale})).collect::<Vec<_>>()}));
        speeds.push(0_f64);
    }
    let mut last = 0;
    for t in (0..n - 1).step_by(stride as usize).chain([n - 1]) {
        let pts: Vec<_> = group.iter().map(|p| p.position(t)).collect();
        // A one-tick effect still has a static footprint to check.
        if prev.is_empty() {
            prev.clone_from(&pts);
        }
        for i in (0..pts.len()).filter(|i| enabled(*i)) {
            let distance = sub(pts[i], prev[i]);
            speeds[i] = speeds[i].max(norm(distance) / (t - last).max(1) as f64);
            for j in (0..i).filter(|j| enabled(*j)) {
                let delta = sub(distance, sub(pts[j], prev[j]));
                let r = sub(prev[i], prev[j]);
                let u = (-dot(r, delta) / dot(delta, delta).max(1e-25)).clamp(0., 1.);
                let d = norm(add(r, mul(delta, u)));
                if d < closest {
                    closest = d;
                    encounter = json!({"distance":d,"tick":last as f64+u*(t-last) as f64,"a":name(j),"b":name(i)});
                }
            }
        }
        prev = pts;
        last = t;
    }
    Ok(
        json!({"id":c.id,"positions":rows,"max_speed":speeds,"stride":stride,"closest":encounter,
        "method":"swept_pivots","overlap_risk":closest<0.25}),
    )
}

/// Linking recomputes starts when positions change. Unlinking materializes
/// the visible timings in a single edit so the current playback is retained.
pub fn link(d: &mut Value, id: &str, plan: Value) -> Result<()> {
    let row = index(d, id)?;
    let mut next = d.clone();
    if plan.is_null() {
        let c = &definitions(d)?[row];
        ensure!(c.sequence.is_some(), "这组还没有联动节奏");
        next["components"][row]
            .as_object_mut()
            .unwrap()
            .remove("sequence");
        set_timing(&mut next, id, None, c.timing.unwrap_or_default())?;
        for q in c.instances.iter().filter(|q| q.enabled && !q.locked) {
            set_timing(&mut next, id, Some(&q.id), q.timing.unwrap_or_default())?;
        }
    } else {
        ensure!(plan.is_object(), "联动节奏需要计划对象");
        next["components"][row]["sequence"] = plan;
        definitions(&next)?;
    }
    *d = next;
    Ok(())
}
fn entry<'a>(d: &'a mut Value, id: &str, copy: Option<&str>) -> Result<&'a mut Value> {
    let row = index(d, id)?;
    let c = &mut d["components"][row];
    if let Some(name) = copy {
        let item = c
            .get_mut("instances")
            .and_then(Value::as_array_mut)
            .context("没有这份副本")?
            .iter_mut()
            .find(|q| q["id"] == name)
            .context("找不到这份副本")?;
        ensure!(item["locked"] != true, "请先解锁实例");
        Ok(item)
    } else {
        Ok(c)
    }
}
pub fn set(d: &mut Value, id: &str, copy: Option<&str>, m: Value) -> Result<()> {
    let mut next = d.clone();
    let n = serde_json::from_value(d["timeline"]["duration_ticks"].clone())?;
    let dest = entry(&mut next, id, copy)?;
    if m.is_null() {
        dest.as_object_mut().context("需要组件")?.remove("motion");
    } else {
        dest["motion"] = m;
    }
    prepare(&definitions(&next)?[index(&next, id)?], n)?;
    *d = next;
    Ok(())
}
pub fn edit_key(
    d: &mut Value,
    id: &str,
    copy: Option<&str>,
    tick: u32,
    key: Option<Key>,
) -> Result<()> {
    let mut m = entry(d, id, copy)?
        .get("motion")
        .filter(|v| !v.is_null())
        .cloned()
        .map(serde_json::from_value::<Motion>)
        .transpose()?
        .unwrap_or_default();
    let found = m.keys.binary_search_by_key(&tick, |k| k.tick);
    match key {
        Some(k) => {
            ensure!(k.tick == tick, "关键帧时间不符");
            match found {
                Ok(i) => m.keys[i] = k,
                Err(i) => m.keys.insert(i, k),
            }
        }
        None => {
            m.keys.remove(found.ok().context("本刻没有空间关键帧")?);
        }
    }
    set(
        d,
        id,
        copy,
        if m.keys.is_empty() {
            Value::Null
        } else {
            json!(m)
        },
    )
}

/// A newly inserted spatial key begins at the evaluated pose. Intermediate
/// formations are explicit slots until the user selects a procedural layout.
pub fn sample_key(c: &Definition, n: u32, copy: usize, tick: u32) -> Result<Key> {
    ensure!(tick < n, "空间帧超出时间轴");
    let group = prepare(c, n)?;
    let p = group.get(copy).context("找不到副本")?;
    let route = if copy == 0 { &p.shared } else { &p.local };
    if let Some(r) = route {
        if let Some(k) = r.motion.keys.iter().find(|k| k.tick == tick) {
            return Ok(k.clone());
        }
        let sample = r.at(0, tick as f64);
        let mut key = Key {
            tick,
            offset: sample.offset,
            rotation: sample.rotation,
            scale: sample.scale,
            ..Default::default()
        };
        if copy == 0 && group.len() > 1 && r.motion.keys.iter().any(|k| k.form != "rest") {
            key.form = "custom".into();
            key.points = (0..group.len())
                .map(|i| r.at(i, tick as f64).slot)
                .collect();
        }
        return Ok(key);
    }
    Ok(Key {
        tick,
        ..Default::default()
    })
}
pub fn slot_points(c: &Definition, n: u32, tick: u32) -> Result<Vec<Vec3>> {
    ensure!(tick < n, "编队采样超出时间轴");
    let group = prepare(c, n)?;
    Ok(group
        .iter()
        .map(|p| match &p.shared {
            Some(r) => r.at(p.slot, tick as f64).slot,
            None => sub(p.base.point(p.base.pivot), c.pivot),
        })
        .collect())
}
/// Move one pivot in world space without editing the shared layout. Convert
/// the gesture back through the moving (rotated and scaled) parent first.
pub fn move_member(d: &mut Value, id: &str, index: usize, tick: u32, delta: Vec3) -> Result<()> {
    let n = serde_json::from_value(d["timeline"]["duration_ticks"].clone())?;
    let c = &definitions(d)?[super::index(d, id)?];
    let mut key = sample_key(c, n, index, tick)?;
    let name = if index == 0 {
        None
    } else {
        Some(c.instances[index - 1].id.as_str())
    };
    let delta = if index == 0 {
        delta
    } else {
        prepare(c, n)?[0]
            .map(tick)
            .local_vector(delta)
            .context("组变换不可逆")?
    };
    key.offset = add(key.offset, delta);
    edit_key(d, id, name, tick, Some(key))
}
