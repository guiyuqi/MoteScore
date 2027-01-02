//! Non-destructive project-time subgroups. Slots are assigned once per
//! transition. Each placement stores only its active correction intervals.
use super::*;
use std::sync::Arc;
mod matching;
mod optimize;
pub use optimize::optimize;
type Point = Vec3;
const O: Point = [0.; 3];
fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: Point, k: f64) -> Point {
    a.map(|v| v * k)
}
fn mix(a: Point, b: Point, t: f64) -> Point {
    add(a, mul(sub(b, a), t))
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: Point) -> f64 {
    libm::sqrt(dot(a, a))
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub clips: Vec<Clip>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub id: String,
    pub members: Vec<String>,
    pub start: u32,
    pub end: u32,
    #[serde(default)]
    pub blend: u32,
    #[serde(default = "auto")]
    pub matching: String,
    #[serde(default)]
    pub pins: BTreeMap<String, usize>,
    pub keys: Vec<Key>,
}
fn auto() -> String {
    "auto".into()
}
impl Default for Clip {
    fn default() -> Self {
        Self {
            id: "group".into(),
            members: vec![],
            start: 0,
            end: 0,
            blend: 0,
            matching: auto(),
            pins: BTreeMap::new(),
            keys: vec![Key::default()],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub tick: u32,
    #[serde(default = "line")]
    pub form: String,
    #[serde(default)]
    pub points: Vec<Point>,
    #[serde(default)]
    pub offset: Point,
    #[serde(default)]
    pub yaw: f64,
    #[serde(default = "spacing")]
    pub spacing: f64,
    #[serde(default)]
    pub phase: f64,
    #[serde(default = "one")]
    pub density: f64,
}
fn line() -> String {
    "line".into()
}
fn spacing() -> f64 {
    1.5
}
impl Default for Key {
    fn default() -> Self {
        Self {
            tick: 0,
            form: line(),
            points: vec![],
            offset: O,
            yaw: 0.,
            spacing: spacing(),
            phase: 0.,
            density: 1.,
        }
    }
}

fn transform(k: &Key, [x, y, z]: Point) -> Point {
    let a = k.yaw.to_radians();
    let (c, s) = (libm::cos(a), libm::sin(a));
    add([x * c + z * s, y, z * c - x * s], k.offset)
}

/// A clamped Catmull-Rom spline tabulated by distance. A coincident pair of
/// handles never divides by zero. End tangents allow a row to enter/leave.
struct ArcTable(Vec<(f64, Point)>);
impl ArcTable {
    fn new(key: &Key) -> Self {
        let p = &key.points;
        if p.is_empty() {
            return Self(vec![(0., key.offset)]);
        }
        let mut samples = vec![(0., transform(key, p[0]))];
        for i in 0..p.len() - 1 {
            let (b, c) = (p[i], p[i + 1]);
            if b == c {
                continue;
            }
            let m = mul(sub(c, p[i.saturating_sub(1)]), 0.5);
            let n = mul(sub(p[(i + 2).min(p.len() - 1)], b), 0.5);
            for j in 1..=20 {
                let t = j as f64 / 20.;
                let v = add(
                    mix(b, c, smooth(t)),
                    mul(sub(mul(m, 1. - t), mul(n, t)), t * (1. - t)),
                );
                let q = transform(key, v);
                let (len, prev) = *samples.last().unwrap();
                let dist = norm(sub(q, prev));
                if dist > 1e-10 {
                    samples.push((len + dist, q));
                }
            }
        }
        Self(samples)
    }
    fn at(&self, u: f64) -> Point {
        if self.0.len() == 1 {
            return self.0[0].1;
        }
        let d = u * self.0.last().unwrap().0;
        let i = self
            .0
            .partition_point(|(s, _)| *s < d)
            .clamp(1, self.0.len() - 1);
        let ((x, a), (y, b)) = (self.0[i - 1], self.0[i]);
        mix(a, b, (d - x) / (y - x))
    }
}
pub fn guide(k: &Key, u: f64) -> Point {
    ArcTable::new(k).at(u.clamp(0., 1.))
}
pub fn slots(k: &Key, n: usize) -> Vec<Point> {
    if k.form == "offset" || n == 0 || n > 32 {
        return vec![];
    }
    let arc = (k.form == "guide").then(|| ArcTable::new(k));
    (0..n)
        .map(|i| {
            let u = if n == 1 {
                0.5
            } else {
                i as f64 / (n - 1) as f64
            };
            let pos = libm::pow(u, k.density);
            let x = (pos - 0.5) * (n - 1) as f64 * k.spacing;
            let a = std::f64::consts::TAU * (libm::pow(i as f64 / n as f64, k.density) + k.phase);
            let p = match k.form.as_str() {
                "guide" => return arc.as_ref().unwrap().at(pos + k.phase),
                "custom" => k.points.get(i).copied().unwrap_or(O),
                "vee" => [x, 0., -x.abs()],
                "ring" => [libm::cos(a) * k.spacing, 0., -libm::sin(a) * k.spacing],
                _ => [x, 0., 0.],
            };
            transform(k, p)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Window {
    start: u32,
    delta: Vec<Point>,
}
pub(super) fn at(w: &[Window], t: u32) -> Point {
    let i = w.partition_point(|part| part.start <= t);
    if i == 0 {
        return O;
    }
    let row = &w[i - 1];
    row.delta
        .get((t - row.start) as usize)
        .copied()
        .unwrap_or(O)
}
impl Score {
    fn check(&self, c: &Definition, n: u32) -> Result<()> {
        ensure!(
            !self.clips.is_empty() && self.clips.len() <= 64,
            "请保留 1 至 64 个群体片段，清空时移除编排"
        );
        let mut ids = Set::from([c.id.clone()]);
        for m in &c.instances {
            ensure!(ids.insert(m.id.clone()), "编排成员重名")
        }
        let mut seen = Set::new();
        let mut windows: BTreeMap<&str, Vec<(u32, u32)>> = BTreeMap::new();
        let mut ticks = 0u64;
        let mut segments = 0u64;
        for g in &self.clips {
            ensure!(
                valid_id(&g.id) && seen.insert(g.id.clone()),
                "片段名称重复或无效 {}",
                g.id
            );
            let count = g.members.len();
            ensure!(
                (1..=32).contains(&count)
                    && g.start <= g.end
                    && g.end < n
                    && g.blend <= (g.end - g.start) / 2,
                "片段 {} 的成员数、时间或淡入淡出无效",
                g.id
            );
            ensure!(
                matches!(
                    g.matching.as_str(),
                    "fixed" | "order" | "short" | "turn" | "cross" | "auto"
                ),
                "未知转场匹配策略"
            );
            let mut pinned = BTreeSet::new();
            for (id, slot) in &g.pins {
                ensure!(
                    g.members.contains(id) && *slot < count && pinned.insert(*slot),
                    "固定槽位不属于此组或重复"
                )
            }
            for id in &g.members {
                ensure!(ids.contains(id), "未找到编排成员 {id}");
                let log = windows.entry(id).or_default();
                ensure!(
                    !log.iter().any(|&(a, b)| a <= g.end && b >= g.start),
                    "成员 {id} 同刻只能参加一个片段"
                );
                log.push((g.start, g.end));
            }
            let keys = &g.keys;
            ensure!(
                (1..=128).contains(&keys.len())
                    && keys[0].tick == 0
                    && keys.windows(2).all(|p| p[0].tick < p[1].tick)
                    && keys.last().unwrap().tick <= g.end - g.start,
                "片段 {} 从相对第 0 刻开始，后续帧需按序且在片段内",
                g.id
            );
            let mut largest = 0;
            for k in keys {
                ensure!(
                    valid_vec(k.offset)
                        && k.yaw.abs() <= 3600.
                        && (0.01..=64.).contains(&k.spacing)
                        && k.phase.abs() <= 8.
                        && (0.25..=4.).contains(&k.density)
                        && k.points.len() <= 64
                        && k.points.iter().all(|p| valid_vec(*p)),
                    "编排坐标或队形参数超限"
                );
                match k.form.as_str() {
                    "guide" => {
                        ensure!(
                            k.points.len() >= 2 && k.points.windows(2).any(|q| q[0] != q[1]),
                            "引导线至少需要两个不同的控制点"
                        );
                        largest = largest.max(k.points.len());
                    }
                    "custom" => ensure!(k.points.len() == count, "自定队形每位成员需要一个目标"),
                    "line" | "vee" | "ring" | "offset" => {}
                    _ => anyhow::bail!("未知群体造型 {}", k.form),
                }
            }
            let span = u64::from(g.end - g.start) + 1;
            ticks += span * count as u64;
            segments += span * largest as u64;
        }
        ensure!(
            ticks <= 262144 && segments <= 1000000,
            "分合片段过长，请减少成员、控制点或缩短区间"
        );
        Ok(())
    }
}
fn interpolated(a: &Key, b: &Key, t: f64) -> Key {
    let lerp = |a: f64, b: f64| a + (b - a) * t;
    Key {
        tick: 0,
        form: a.form.clone(),
        points: a
            .points
            .iter()
            .zip(&b.points)
            .map(|(a, b)| mix(*a, *b, t))
            .collect(),
        offset: mix(a.offset, b.offset, t),
        yaw: lerp(a.yaw, b.yaw),
        spacing: lerp(a.spacing, b.spacing),
        phase: lerp(a.phase, b.phase),
        density: lerp(a.density, b.density),
    }
}
fn compatible(a: &Key, b: &Key) -> bool {
    a.form == b.form && (a.form != "guide" || a.points.len() == b.points.len())
}
fn arrange(
    g: &Clip,
    paths: &[motion::Placement],
    history: &[Vec<Window>],
    indices: &[usize],
) -> (Vec<Window>, Vec<Vec<usize>>) {
    let n = indices.len();
    let pos = |t: u32| {
        indices
            .iter()
            .map(|i| paths[*i].position(t))
            .collect::<Vec<_>>()
    };
    let mut prior = pos(g.start);
    let mut incoming = if g.start > 0 {
        pos(g.start - 1)
    } else {
        let after = pos((g.start + 1).min(g.end));
        prior
            .iter()
            .zip(after)
            .map(|(a, b)| sub(mul(*a, 2.), b))
            .collect()
    };
    // Adjacent clips inherit the last *assigned* pose and heading, also
    // when several independent groups rejoin in a different document order.
    for (k, &i) in indices.iter().enumerate() {
        if g.start > 0
            && history[i]
                .last()
                .is_some_and(|w| w.start + w.delta.len() as u32 == g.start)
        {
            let last = g.start - 1;
            prior[k] = add(paths[i].position(last), at(&history[i], last));
            let prev = last.saturating_sub(1);
            incoming[k] = add(paths[i].position(prev), at(&history[i], prev));
        }
    }
    let mut maps: Vec<Vec<usize>> = vec![];
    let mut poses = vec![];
    for (i, k) in g.keys.iter().enumerate() {
        let raw = pos(g.start + k.tick);
        let goals = if k.form == "offset" {
            raw.iter().map(|p| add(*p, k.offset)).collect()
        } else {
            slots(k, n)
        };
        let map = if k.form == "offset" {
            (0..n).collect()
        } else if i > 0 && compatible(&g.keys[i - 1], k) {
            maps[i - 1].clone()
        } else {
            matching::assign(g, &prior, &incoming, &goals)
        };
        let next = map.iter().map(|&j| goals[j]).collect::<Vec<_>>();
        incoming = prior;
        prior = next;
        maps.push(map);
        poses.push(prior.clone());
    }
    let mut windows = vec![
        Window {
            start: g.start,
            delta: Vec::with_capacity((g.end - g.start + 1) as usize)
        };
        n
    ];
    for tick in g.start..=g.end {
        let t = tick - g.start;
        let i = g.keys.partition_point(|q| q.tick <= t) - 1;
        let j = (i + 1).min(g.keys.len() - 1);
        let (a, b) = (&g.keys[i], &g.keys[j]);
        let w = smooth(f64::from(t - a.tick) / f64::from((b.tick - a.tick).max(1)));
        let blend = if g.blend == 0 {
            1.
        } else {
            smooth(f64::from(t.min(g.end - tick)) / f64::from(g.blend))
        };
        let same = compatible(a, b) && i != j && a.form != "custom" && a.form != "offset";
        let moving = if same {
            slots(&interpolated(a, b, w), n)
        } else {
            vec![]
        };
        for (l, window) in windows.iter_mut().enumerate() {
            let old = paths[indices[l]].position(tick);
            let target = |key: &Key, idx: usize| {
                if key.form == "offset" {
                    add(old, key.offset)
                } else {
                    poses[idx][l]
                }
            };
            let new = if same {
                moving[maps[i][l]]
            } else {
                mix(target(a, i), target(b, j), w)
            };
            window.delta.push(mul(sub(new, old), blend));
        }
    }
    (windows, maps)
}
pub(super) fn compile(
    c: &Definition,
    n: u32,
    paths: &mut [motion::Placement],
) -> Result<Vec<Value>> {
    let Some(s) = &c.formation else {
        return Ok(vec![]);
    };
    s.check(c, n)?;
    let base = paths.iter().map(|p| p.authored()).collect::<Vec<_>>();
    let mut all = vec![vec![]; base.len()];
    let mut order = s.clips.iter().enumerate().collect::<Vec<_>>();
    order.sort_by_key(|(_, g)| g.start);
    let mut report = vec![Value::Null; s.clips.len()];
    for (ordinal, g) in order {
        let indices = g
            .members
            .iter()
            .map(|id| {
                if id == &c.id {
                    0
                } else {
                    c.instances.iter().position(|m| &m.id == id).unwrap() + 1
                }
            })
            .collect::<Vec<_>>();
        let (rows, maps) = arrange(g, &base, &all, &indices);
        for (slot, row) in indices.into_iter().zip(rows) {
            ensure!(
                row.delta.iter().all(|p| valid_vec(*p)),
                "片段 {} 超出坐标边界",
                g.id
            );
            all[slot].push(row);
        }
        report[ordinal] = json!({"id":g.id,"members":g.members,"start":g.start,"end":g.end,
          "matching":g.matching,"assignments":g.keys.iter().zip(maps).map(|(k,m)|json!({"tick":k.tick+g.start,"slots":m})).collect::<Vec<_>>()});
    }
    for (p, v) in paths.iter_mut().zip(all) {
        if !v.is_empty() {
            p.formation = Some(Arc::new(v))
        }
    }
    Ok(report)
}
pub fn report(c: &Definition, n: u32, ticks: &[u32]) -> Result<Value> {
    let mut base = c.clone();
    base.formation = None;
    let mut paths = motion::prepare(&base, n)?;
    let clips = compile(c, n, &mut paths)?;
    ensure!(
        ticks.len() <= 1024 && ticks.iter().all(|t| *t < n),
        "编排采样越界"
    );
    let samples=ticks.iter().map(|&t|json!({"tick":t,"positions":paths.iter().map(|p|p.position(t)).collect::<Vec<_>>(),
        "active":clips.iter().filter(|v|v["start"].as_u64().unwrap()<=t as u64 && v["end"].as_u64().unwrap()>=t as u64).map(|v|&v["id"]).collect::<Vec<_>>()})).collect::<Vec<_>>();
    Ok(json!({"id":c.id,"score":c.formation,"clips":clips,"samples":samples}))
}
pub fn set(d: &mut Value, id: &str, score: Option<Score>) -> Result<()> {
    let i = index(d, id)?;
    let prev = &definitions(d)?[i];
    for q in &prev.instances {
        if q.locked || !q.enabled {
            let affected = |s: &Option<Score>| {
                s.iter()
                    .flat_map(|s| &s.clips)
                    .filter(|clip| clip.members.contains(&q.id))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            ensure!(
                affected(&prev.formation) == affected(&score),
                "请先解锁并显示片段成员 {}",
                q.id
            );
        }
    }
    let mut next = d.clone();
    let c = next["components"][i].as_object_mut().context("组件无效")?;
    if let Some(score) = score {
        c.insert("formation".into(), serde_json::to_value(score)?);
    } else {
        c.remove("formation");
    }
    let n = next["timeline"]["duration_ticks"]
        .as_u64()
        .context("缺少时长")?;
    ensure!((1..=72000).contains(&n), "时长无效");
    motion::prepare(&definitions(&next)?[i], n as u32)?;
    *d = next;
    Ok(())
}

pub fn get(d: &Value, id: &str) -> Result<Score> {
    Ok(definitions(d)?[index(d, id)?]
        .formation
        .take()
        .unwrap_or_default())
}
pub fn edit_key(d: &mut Value, id: &str, clip: &str, tick: u32, key: Option<Key>) -> Result<()> {
    let mut s = get(d, id)?;
    let keys = &mut s
        .clips
        .iter_mut()
        .find(|c| c.id == clip)
        .context("未找到分组片段")?
        .keys;
    let i = keys.binary_search_by_key(&tick, |k| k.tick);
    if let Some(k) = key {
        ensure!(k.tick == tick, "相对时间不一致");
        match i {
            Ok(i) => keys[i] = k,
            Err(i) => keys.insert(i, k),
        }
    } else {
        keys.remove(i.map_err(|_| anyhow::anyhow!("此处没有造型帧"))?);
    }
    set(d, id, Some(s))
}
