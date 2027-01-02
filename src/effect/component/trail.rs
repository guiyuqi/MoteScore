//! Local movement envelopes and the Observer-compatible 3/12 tick projection.
//! The projected disks are a geometric risk estimate, never a claim about
//! which particle survived in a particular client frame.
use super::*;
use crate::effect::Effect;
mod raster;
use raster::Scan;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Nudge {
    pub member: String,
    pub start: u32,
    pub end: u32,
    pub offset: Vec3,
    pub pace: f64,
    pub enabled: bool,
}
impl Default for Nudge {
    fn default() -> Self {
        Self {
            member: String::new(),
            start: 0,
            end: 20,
            offset: [0.; 3],
            pace: 0.,
            enabled: true,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Offsets {
    pub duration: u32,
    edits: Vec<Nudge>,
}
impl Offsets {
    pub fn sample(&self, t: u32) -> (Vec3, f64) {
        let mut delta = [0.; 3];
        let mut advance = 0.;
        for e in &self.edits {
            if t <= e.start || t >= e.end {
                continue;
            }
            let x = (t - e.start) as f64 / (e.end - e.start) as f64;
            let s = libm::sin(std::f64::consts::PI * x);
            let weight = s * s;
            for (a, b) in delta.iter_mut().zip(e.offset) {
                *a += b * weight;
            }
            advance += e.pace * weight;
        }
        (delta, advance)
    }
}
pub(super) fn tracks(c: &Definition, n: u32) -> Result<Vec<Option<Offsets>>> {
    ensure!(
        (1..=72000).contains(&n) && c.nudges.len() <= 32,
        "最多 32 段局部修正"
    );
    let names: Vec<_> = std::iter::once(&c.id)
        .chain(c.instances.iter().map(|i| &i.id))
        .collect();
    ensure!(
        names.iter().collect::<BTreeSet<_>>().len() == names.len(),
        "局部修正需要唯一成员名"
    );
    let mut tracks = vec![None; names.len()];
    for e in &c.nudges {
        let i = names
            .iter()
            .position(|s| **s == e.member)
            .context("局部修正的成员不存在")?;
        ensure!(
            e.end < n
                && (2..=120).contains(&e.end.saturating_sub(e.start))
                && e.offset.iter().all(|v| v.abs() <= 4.)
                && e.pace.abs() <= 6.,
            "局部修正时段或幅度越界"
        );
        if e.enabled {
            let track = tracks[i].get_or_insert_with(|| Offsets {
                duration: n,
                edits: Vec::new(),
            });
            track.edits.push(e.clone());
            if track.edits.len() > 1 {
                for t in e.start..=e.end {
                    let (off, s) = track.sample(t);
                    ensure!(
                        off.iter().all(|v| v.abs() <= 4. + 1e-9) && s.abs() <= 6. + 1e-9,
                        "局部修正叠加超限"
                    );
                }
            }
        }
    }
    Ok(tracks)
}
/// Names in the expanded effect, before sampling or quality filtering.
pub(super) fn layers(d: &Value, c: &Definition, member: &str) -> Result<(Vec<String>, bool)> {
    let mut locked = false;
    let keys = if member == c.id {
        c.layers.clone()
    } else {
        let copy = c
            .instances
            .iter()
            .find(|v| v.id == member)
            .context("成员不存在")?;
        ensure!(copy.enabled, "成员未启用");
        locked = copy.locked;
        let names = Graph::closed(d, &c.layers)?.names(c, copy)?;
        c.layers.iter().map(|k| names[k].clone()).collect()
    };
    locked |= keys.iter().any(|k| d["sampling"]["locks"].get(k).is_some());
    locked |= c
        .encounter
        .as_ref()
        .is_some_and(|b| b.settings.locked.iter().any(|v| v == member));
    Ok((keys, locked))
}
/// Replacing, moving or deleting a locked envelope is a change too. Existing
/// locked edits may coexist with new adjustments on other members.
pub fn validate_change(old: &Value, new: &Value, id: &str) -> Result<()> {
    let a = &definitions(old)?[index(old, id)?];
    let b = &definitions(new)?[index(new, id)?];
    tracks(
        b,
        serde_json::from_value(new["timeline"]["duration_ticks"].clone())?,
    )?;
    let names = a
        .nudges
        .iter()
        .chain(&b.nudges)
        .map(|e| &e.member)
        .collect::<BTreeSet<_>>();
    for name in names {
        let before = a.nudges.iter().filter(|e| &e.member == name);
        let after = b.nudges.iter().filter(|e| &e.member == name);
        if before.ne(after) {
            ensure!(
                !layers(old, a, name)?.1 && !layers(new, b, name)?.1,
                "锁定成员不能调整或移除局部修正"
            );
        }
    }
    Ok(())
}
pub fn validate(d: &Value, id: &str) -> Result<()> {
    let c = &definitions(d)?[index(d, id)?];
    tracks(
        c,
        serde_json::from_value(d["timeline"]["duration_ticks"].clone())?,
    )?;
    for e in c.nudges.iter().filter(|e| e.enabled) {
        ensure!(!layers(d, c, &e.member)?.1, "锁定成员不接受局部修正");
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub member: String,
    pub other: String,
    pub view: String,
    pub tick: u32,
    pub start: u32,
    pub end: u32,
    pub limit: f64,
    pub retime: bool,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            member: String::new(),
            other: String::new(),
            view: "side".into(),
            tick: 16,
            start: 0,
            end: 20,
            limit: 0.5,
            retime: false,
        }
    }
}
impl Request {
    fn check(&self, n: u32) -> Result<()> {
        ensure!(
            self.member != self.other
                && self.end < n
                && (2..=120).contains(&self.end.saturating_sub(self.start))
                && self.tick < n
                && (self.start..=self.end + 11).contains(&self.tick)
                && (0.0..=2.).contains(&self.limit)
                && raster::VIEWS.contains(&self.view.as_str()),
            "需两名不同成员、四个参考机位之一、2–120 刻修正范围，焦点可延后 11 刻，位移上限 0–2 格"
        );
        Ok(())
    }
}
pub fn inspect(d: &Value, id: &str, q: &Request) -> Result<Value> {
    let fx = Effect::parse(&serde_json::to_vec(d)?)?;
    q.check(fx.duration)?;
    Ok(Scan::read(d, id, q, &fx)?.report)
}
pub fn optimize(d: &Value, id: &str, q: &Request) -> Result<(Value, Option<Value>)> {
    let base = Effect::parse(&serde_json::to_vec(d)?)?;
    q.check(base.duration)?;
    ensure!(
        base.duration <= 4096 && base.counts.total <= 100_000,
        "局部试算最多 4096 刻、10 万发射点"
    );
    let i = index(d, id)?;
    let c = &definitions(d)?[i];
    ensure!(
        c.nudges.len() < 32 && !layers(d, c, &q.member)?.1,
        "成员已锁定或修正段已满"
    );
    let before = Scan::read(d, id, q, &base)?;
    if before.cost <= 1e-9 {
        return Ok((
            json!({"before":before.report,"after":before.report,"proposal":null,"changed":false,"choices":[]}),
            None,
        ));
    }
    let mut best = before.cost;
    let mut selected = None;
    let mut proposal = None;
    let mut after = before.report.clone();
    let mut choices = vec![];
    let mut trials = vec![];
    if q.limit > 0. {
        for axis in 0..3 {
            for w in [1., -1., 0.5, -0.5] {
                let mut delta = [0.; 3];
                delta[axis] = w * q.limit;
                trials.push((delta, 0.));
            }
        }
    }
    if q.retime {
        for w in [1., -1., 2., -2.] {
            trials.push(([0.; 3], w));
        }
    }
    for (offset, pace) in trials {
        let edit = Nudge {
            member: q.member.clone(),
            start: q.start,
            end: q.end,
            offset,
            pace,
            enabled: true,
        };
        let mut trial = d.clone();
        let doc = &mut trial["components"][i];
        doc.as_object_mut()
            .context("组件格式错误")?
            .entry("nudges")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .context("局部修正需为数组")?
            .push(json!(edit));
        let judge = || -> Result<Scan> {
            let fx = Effect::parse(&serde_json::to_vec(&trial)?)?;
            let scan = Scan::read(&trial, id, q, &fx)?;
            if scan.cost + 1e-9 < best && scan.safe(&before) {
                encounter::protect(&base, &fx)?;
            }
            Ok(scan)
        };
        match judge() {
            Ok(r) => {
                let safe = r.safe(&before);
                choices.push(json!({"edit":edit,"score":r.cost,"safe":safe}));
                if safe && r.cost + 1e-9 < best {
                    best = r.cost;
                    proposal = Some(edit);
                    after = r.report;
                    selected = Some(trial);
                }
            }
            Err(e) => choices.push(json!({"edit":edit,"safe":false,"blocked":e.to_string()})),
        }
    }
    Ok((
        json!({"before":before.report,"after":after,"proposal":proposal,"changed":selected.is_some(),"choices":choices}),
        selected,
    ))
}
