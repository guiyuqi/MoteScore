//! Build a new score in memory. The caller submits all affected lanes as one edit.
use super::*;

pub(super) fn names(c: &Definition) -> impl Iterator<Item = &str> {
    std::iter::once(c.id.as_str()).chain(c.instances.iter().map(|q| q.id.as_str()))
}
pub(super) fn enabled(c: &Definition) -> BTreeSet<String> {
    std::iter::once(c.id.clone())
        .chain(
            c.instances
                .iter()
                .filter(|q| q.enabled && !q.locked)
                .map(|q| q.id.clone()),
        )
        .collect()
}
pub(super) fn protected(c: &Definition, a: &Clip) -> bool {
    c.instances
        .iter()
        .any(|q| (q.locked || !q.enabled) && a.members.contains(&q.id))
}
fn next_id(score: &Score) -> String {
    (1..)
        .map(|i| format!("team{i}"))
        .find(|id| score.clips.iter().all(|a| a.id != *id))
        .unwrap()
}
pub(super) fn move_clip(a: &mut Clip, start: u32) {
    a.end = start + (a.end - a.start);
    a.start = start;
}
pub(super) fn stretch(a: &mut Clip, start: u32, end: u32) {
    // Preserve first key and strict ordering even for a densely compressed run.
    let old = (a.end - a.start).max(1);
    let new = end - start;
    let scale =
        |t: u32| ((u64::from(t) * u64::from(new) + u64::from(old / 2)) / u64::from(old)) as u32;
    let mut lo = 0;
    let count = a.keys.len() as u32;
    for (i, key) in a.keys.iter_mut().enumerate() {
        key.tick = scale(key.tick).clamp(lo, new - (count - 1 - i as u32));
        lo = key.tick + 1;
    }
    a.start = start;
    a.end = end;
    a.blend = scale(a.blend).min(new / 2);
}
pub(super) fn bounds(a: &Clip, i: usize) -> (u32, u32) {
    if i == 0 {
        return (0, 0);
    }
    (
        a.keys[i - 1].tick + 1,
        a.keys.get(i + 1).map_or(a.end - a.start, |k| k.tick - 1),
    )
}
pub(super) fn duplicate(score: &mut Score, i: usize, n: u32) -> Result<usize> {
    let mut a = score.clips[i].clone();
    let span = a.end - a.start;
    let mut next = a.end + 1;
    for _ in 0..=score.clips.len() {
        ensure!(next + span < n, "后续空间不足，请缩短片段或延长作品");
        if let Some(other) = score.clips.iter().find(|q| {
            q.start <= next + span
                && q.end >= next
                && q.members.iter().any(|id| a.members.contains(id))
        }) {
            next = other.end + 1;
        } else {
            break;
        }
    }
    move_clip(&mut a, next);
    a.id = next_id(score);
    score.clips.push(a);
    Ok(score.clips.len() - 1)
}
pub(super) fn plus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] + b[i])
}
pub(super) fn minus(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}
pub(super) fn rotate([x, y, z]: Point, yaw: f64) -> Point {
    let (s, c) = yaw.to_radians().sin_cos();
    [x * c + z * s, y, z * c - x * s]
}
pub(super) fn center(points: &[Point]) -> Point {
    points
        .iter()
        .copied()
        .fold([0.; 3], plus)
        .map(|v| v / points.len() as f64)
}
fn pose(frame: &[Point], c: &Definition, members: &[String], tick: u32) -> Key {
    let points: Vec<_> = members
        .iter()
        .map(|id| frame[names(c).position(|q| q == id).unwrap()])
        .collect();
    let offset = center(&points);
    Key {
        tick,
        form: "custom".into(),
        points: points.into_iter().map(|p| minus(p, offset)).collect(),
        offset,
        ..Default::default()
    }
}
pub(super) fn new_form(key: &mut Key, new: &str, count: usize) {
    let slots = fx::formation::slots(key, count);
    if new == "offset" {
        key.offset = [0.; 3];
    } else if matches!(&*key.form, "guide" | "custom") && !slots.is_empty() {
        key.offset = center(&slots);
    }
    key.points = match new {
        "guide" => vec![[-2., 0., 0.], [0., 0.65, -0.5], [2., 0., 0.]],
        "custom" if !slots.is_empty() => slots
            .into_iter()
            .map(|p| rotate(minus(p, key.offset), -key.yaw))
            .collect(),
        "custom" => (0..count)
            .map(|i| [(i as f64 - (count - 1) as f64 * 0.5) * key.spacing, 0., 0.])
            .collect(),
        _ => vec![],
    };
    key.form = new.into();
    key.phase = 0.;
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Create,
    Split,
    Merge,
}

// Preserve the evaluated, uncorrected pose at the splice so a pre-existing
// encounter correction is not accidentally applied twice.
pub(super) fn splice(
    c: &Definition,
    n: u32,
    t: u32,
    sel: &BTreeSet<String>,
    active: usize,
    op: Action,
) -> Result<Score> {
    let mut score = c.formation.clone().unwrap_or_default();
    let mut members = names(c)
        .filter(|id| sel.contains(*id))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut other = vec![];
    ensure!(!members.is_empty(), "请先选择成员");
    let mut end = (t + 60).min(n - 1);
    if op == Action::Split {
        let a = score.clips.get(active).context("请先选择要拆分的片段")?;
        ensure!(
            (a.start..=a.end).contains(&t),
            "请将播放头移到要拆分的片段内"
        );
        (members, other) = a.members.iter().cloned().partition(|id| sel.contains(id));
        ensure!(
            !members.is_empty() && !other.is_empty(),
            "请只选择本队的一部分成员"
        );
        end = a.end;
    }
    let movable = enabled(c);
    ensure!(
        members.iter().chain(&other).all(|id| movable.contains(id)),
        "请先开启或解锁涉及的副本"
    );
    let involved = |id: &String| members.contains(id) || other.contains(id);
    let mut source = c.clone();
    source.encounter = None;
    let frames = fx::motion::positions(&source, n, &[t, t.saturating_sub(1)])?;
    for i in (0..score.clips.len()).rev() {
        let a = &mut score.clips[i];
        if !a.members.iter().any(&involved) || a.end < t {
            continue;
        }
        if a.start > t {
            end = end.min(a.start - 1);
            continue;
        }
        ensure!(
            op != Action::Create,
            "{} 正在使用这些成员，请移到片段外或使用分合",
            a.id
        );
        ensure!(
            a.members.iter().all(&involved),
            "请选中 {} 的全部成员再合队",
            a.id
        );
        if t == a.start {
            score.clips.remove(i);
        } else {
            ensure!(t >= a.start + 2, "{} 需至少保留两刻，请往后移一刻", a.id);
            a.end = t - 1;
            let span = a.end - a.start;
            a.blend = a.blend.min(span / 2);
            a.keys.retain(|k| k.tick <= span);
            if a.keys.last().is_some_and(|k| k.tick < span) {
                // An explicit terminal shape makes the previous lane reach
                // the hand-off instead of freezing at its previous key.
                let mut k = pose(&frames[1], c, &a.members, span);
                if a.matching == "fixed" {
                    let mut rest =
                        (0..a.members.len()).filter(|slot| !a.pins.values().any(|it| it == slot));
                    for id in &a.members {
                        let slot = a
                            .pins
                            .get(id)
                            .copied()
                            .unwrap_or_else(|| rest.next().unwrap());
                        k.points[slot] =
                            minus(frames[1][names(c).position(|s| s == id).unwrap()], k.offset);
                    }
                }
                a.keys.push(k);
            }
        }
    }
    ensure!(end > t, "请为新片段留出至少两刻");
    for (j, team) in [members, other].into_iter().enumerate() {
        if team.is_empty() {
            continue;
        }
        let first = pose(&frames[0], c, &team, 0);
        let mut last = first.clone();
        last.tick = end - t;
        match op {
            Action::Split => last.offset[0] += if j == 0 { -1.5 } else { 1.5 },
            Action::Merge => new_form(&mut last, "vee", team.len()),
            Action::Create => new_form(&mut last, "line", team.len()),
        }
        score.clips.push(Clip {
            id: next_id(&score),
            members: team,
            start: t,
            end,
            keys: vec![first, last],
            matching: "fixed".into(),
            ..Clip::default()
        });
    }
    Ok(score)
}
