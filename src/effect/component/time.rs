//! Component clocks have two directions. Motion is sampled on the output
//! clock; sparse emissions are projected forward so a fast clock cannot step
//! over an isolated birth. Only the component owns this time transform.
use super::*;
use crate::effect::Schedule;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Timing {
    pub start: u32,
    pub from: u32,
    pub to: Option<u32>,
    pub speed: f64,
    pub repeat: u32,
    pub phase: u32,
    pub hold_in: u32,
    pub hold_out: u32,
}
impl Default for Timing {
    fn default() -> Self {
        Self {
            start: 0,
            from: 0,
            to: None,
            speed: 1.,
            repeat: 1,
            phase: 0,
            hold_in: 0,
            hold_out: 0,
        }
    }
}
pub(in crate::effect) type Clocks = BTreeMap<String, Timing>;
impl Timing {
    pub fn length(self, n: u32) -> u32 {
        ((self.to.unwrap_or(n).saturating_sub(self.from) as f64 / self.speed).ceil() as u32).max(1)
    }
    pub fn end(self, n: u32) -> u32 {
        self.start
            .saturating_add(self.hold_in)
            .saturating_add(self.length(n).saturating_mul(self.repeat))
            .saturating_add(self.hold_out)
    }
    pub fn check(self, n: u32) -> Result<()> {
        let end = self.to.unwrap_or(n);
        ensure!(
            (1..=72000).contains(&n)
                && self.start < n
                && self.from < end
                && end <= n
                && self.phase < end - self.from
                && (0.125..=8.).contains(&self.speed)
                && (1..=32).contains(&self.repeat)
                && self.hold_in < n
                && self.hold_out < n,
            "组件时间无效，检查出场、源区间、相位、速度和循环次数"
        );
        // An implicit trailing rest can extend beyond the work. Every actual
        // emission is still checked below. An explicit clip must fit in full.
        ensure!(
            self.end(n) <= n || self.to.is_none() && self.repeat == 1 && self.hold_out == 0,
            "组件片段结束于 {}，超出作品 {} 刻，请缩短区间或延长时间轴",
            self.end(n),
            n
        );
        Ok(())
    }
    fn shifted(self, k: u32, n: u32) -> u32 {
        let len = self.to.unwrap_or(n) - self.from;
        self.from + (k.min(len - 1) + self.phase) % len
    }
    pub fn local(self, t: u32, n: u32) -> u32 {
        let len = self.length(n);
        let elapsed = t.saturating_sub(self.start + self.hold_in);
        let k = if elapsed >= len * self.repeat {
            len - 1
        } else {
            elapsed % len
        };
        self.shifted((k as f64 * self.speed).floor() as u32, n)
    }
    pub(in crate::effect) fn crossing(self, t: u32, n: u32) -> bool {
        t > self.start + self.hold_in
            && t < self.end(n) - self.hold_out
            && (self.local(t, n) < self.local(t - 1, n)
                || (t - self.start - self.hold_in).is_multiple_of(self.length(n)))
    }
    pub(in crate::effect) fn active(self, t: u32, n: u32) -> bool {
        t >= self.start && t < self.end(n)
    }
    fn project(self, t: u32, n: u32) -> u32 {
        let len = self.to.unwrap_or(n) - self.from;
        (((t - self.from + len - self.phase) % len) as f64 / self.speed).floor() as u32
    }
    pub(in crate::effect) fn at_key(self, t: u32, key: u32, n: u32) -> bool {
        (self.from..self.to.unwrap_or(n)).contains(&key)
            && t >= self.start + self.hold_in
            && t < self.end(n) - self.hold_out
            && (t - self.start - self.hold_in) % self.length(n) == self.project(key, n)
    }
}
pub(in crate::effect) struct Clock {
    pub timing: Timing,
    pub ticks: Vec<u32>,
}
impl Clock {
    pub(in crate::effect) fn new(timing: Timing, schedule: &Schedule, n: u32) -> Result<Self> {
        timing.check(n)?;
        let mut ticks = vec![u32::MAX; n as usize];
        let end = timing.to.unwrap_or(n);
        let step = match schedule {
            Schedule::Once { .. } => None,
            Schedule::Repeating { interval_ticks, .. } => Some(*interval_ticks),
        };
        let len = timing.length(n);
        let start = timing.start + timing.hold_in;
        for t in schedule.ticks().filter(|t| (timing.from..end).contains(t)) {
            let k = timing.project(t, n);
            for cycle in 0..timing.repeat {
                let world = start + cycle * len + k;
                ensure!(
                    world < n,
                    "组件发射将落在第 {world} 刻，超出作品 {n} 刻，请调整源区间"
                );
                // A dense sequence can collapse to one display tick. Sample
                // the first pose in that interval instead of emitting twice.
                let row = &mut ticks[world as usize];
                if *row == u32::MAX || t == timing.local(world, n) {
                    *row = t;
                }
            }
        }
        // Holds sustain only a visible boundary, using the original density.
        // A one-shot never turns into a continuous emitter.
        if let Some(step) = step {
            if let Some(&first) = ticks.get(start as usize).filter(|&&v| v != u32::MAX) {
                for t in (timing.start..start)
                    .rev()
                    .skip(step as usize - 1)
                    .step_by(step as usize)
                {
                    ticks[t as usize] = first;
                }
            }
            let after = start + len * timing.repeat;
            if timing.hold_out > 0
                && let Some(&last) = ticks.get(after as usize - 1).filter(|&&v| v != u32::MAX)
            {
                for t in (after..after + timing.hold_out)
                    .skip(step as usize - 1)
                    .step_by(step as usize)
                {
                    ticks[t as usize] = last;
                }
            }
        }
        Ok(Self { timing, ticks })
    }
    pub fn at(&self, t: u32) -> Option<u32> {
        self.ticks
            .get(t as usize)
            .copied()
            .filter(|&v| v != u32::MAX)
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Sequence {
    kind: String,
    start: u32,
    step: f64,
    origin: Vec3,
    direction: Vec3,
    snap: u32,
    seed: u32,
    reverse: bool,
    extend: bool,
}
impl Default for Sequence {
    fn default() -> Self {
        Self {
            kind: "order".into(),
            start: 0,
            step: 6.,
            origin: [0.; 3],
            direction: [1., 0., 0.],
            snap: 1,
            seed: 1,
            reverse: false,
            extend: false,
        }
    }
}
pub fn set_timing(d: &mut Value, id: &str, copy: Option<&str>, timing: Timing) -> Result<()> {
    let i = index(d, id)?;
    let n = duration(d)?;
    timing.check(n)?;
    let row = &mut d["components"][i];
    ensure!(row["sequence"].is_null(), "请先固定联动起点，再手动改时间");
    let dest = if let Some(who) = copy {
        let entry = array(row, "instances")?
            .iter_mut()
            .find(|v| v["id"] == who)
            .context("找不到副本")?;
        ensure!(entry["locked"] != true, "请先解锁实例");
        entry
    } else {
        row
    };
    if timing == Timing::default() {
        dest.as_object_mut()
            .context("组件缺少对象")?
            .remove("timing");
    } else {
        dest["timing"] = json!(timing);
    }
    Ok(())
}
fn duration(d: &Value) -> Result<u32> {
    serde_json::from_value(d["timeline"]["duration_ticks"].clone()).context("缺少作品时长")
}
fn norm(a: Vec3) -> f64 {
    libm::sqrt(a.into_iter().map(|x| x * x).sum())
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|k| a[k] - b[k])
}

/// Resolve once into ordinary editable start times. Moving a copy later
/// cannot unexpectedly change the rhythm of a finished composition.
pub fn sequence(d: &mut Value, id: &str, plan: &Value) -> Result<()> {
    let p: Sequence = serde_json::from_value(plan.clone())?;
    let n = duration(d)?;
    ensure!(
        (1..=72000).contains(&n)
            && valid_vec(p.origin)
            && valid_vec(p.direction)
            && (0.0..=72000.).contains(&p.step)
            && (1..=72000).contains(&p.snap)
            && p.start < n,
        "群体节奏参数越界"
    );
    ensure!(
        p.kind != "converge" || !p.reverse && p.snap == 1,
        "齐收使用单刻精度，不能反向或吸附"
    );
    let c = &definitions(d)?[index(d, id)?];
    let initial = motion::positions(c, n, &[0])?.remove(0);
    let mut items = vec![(None, initial[0], c.timing.unwrap_or_default())];
    for (idx, inst) in c.instances.iter().enumerate() {
        if !inst.enabled {
            continue;
        }
        items.push((
            Some(inst),
            initial[idx + 1],
            inst.timing.unwrap_or_default(),
        ));
    }
    let mut times = Vec::new();
    let mut dist = 0.;
    for (i, (inst, pos, timing)) in items.iter().enumerate() {
        timing.check(n)?;
        if i > 0 {
            dist += norm(sub(*pos, items[i - 1].1));
        }
        let r = sub(*pos, p.origin);
        let unit = match p.kind.as_str() {
            "sync" => 0.,
            "order" => i as f64,
            "wave" => {
                let len = norm(p.direction);
                ensure!(len > 1e-7, "传播方向不能为空");
                (0..3).map(|k| r[k] * p.direction[k]).sum::<f64>() / len
            }
            "radial" => norm(r),
            "path" => dist,
            "scatter" => {
                let mut seed = p.seed ^ 0x9e3779b9;
                for b in inst.map_or(id, |x| &x.id).bytes() {
                    seed = (seed ^ u32::from(b)).wrapping_mul(16777619);
                }
                seed ^= seed >> 16;
                seed = seed.wrapping_mul(0x7feb352d);
                seed ^= seed >> 15;
                seed as f64 / u32::MAX as f64 * (items.len() - 1) as f64
            }
            "converge" => -((timing.end(n) - timing.start) as f64),
            _ => anyhow::bail!("未知群体节奏 {}", p.kind),
        };
        let dt = if p.kind == "converge" {
            unit
        } else {
            unit * p.step
        };
        times.push(if p.reverse { -dt } else { dt });
    }
    let first = times.iter().copied().fold(f64::INFINITY, f64::min);
    let mut candidate = d.clone();
    // Opt-in for an editor shortcut on a full-length hand drawn stroke.
    // Freeze the original implicit source interval before extending the work.
    let mut extended = n;
    if p.extend {
        for ((inst, _, timing), t) in items.iter().zip(&times) {
            if inst.is_some_and(|v| v.locked) {
                continue;
            }
            let dt = ((t - first) / f64::from(p.snap)).round() * f64::from(p.snap);
            ensure!(dt <= 72000., "群体动画跨度超出时间轴");
            extended =
                extended.max((timing.end(n) - timing.start).saturating_add(p.start + dt as u32));
        }
        ensure!(extended <= 72000, "延长后的时间轴超过上限");
        candidate["timeline"]["duration_ticks"] = json!(extended);
    }
    for ((inst, _, mut timing), t) in items.into_iter().zip(times) {
        if inst.is_some_and(|x| x.locked) {
            continue;
        }
        let dt = ((t - first) / f64::from(p.snap)).round() * f64::from(p.snap);
        ensure!(dt <= 72000., "群体动画跨度超出时间轴");
        timing.start = p.start + dt as u32;
        if extended > n && timing.to.is_none() {
            timing.to = Some(n)
        }
        set_timing(&mut candidate, id, inst.map(|x| x.id.as_str()), timing)?;
    }
    *d = candidate;
    Ok(())
}
