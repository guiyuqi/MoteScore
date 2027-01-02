use super::*;

fn entry(a: Vec3, b: Vec3, r: f64) -> Option<f64> {
    let d = sub(b, a);
    let c = dot(a, a) - r * r;
    let v = dot(d, d);
    let u = dot(a, d);
    let discriminant = u * u - v * c;
    if c <= 0. || v < 1e-14 || u >= 0. || discriminant < 0. {
        return None;
    }
    let t = c / (-u + libm::sqrt(discriminant));
    (t <= 1.).then_some(t)
}
fn average(p: &[Vec3], ids: &[usize]) -> Vec3 {
    mul(
        ids.iter().fold([0.; 3], |a, &i| add(a, p[i])),
        1. / ids.len() as f64,
    )
}
// Group membership is decided by active clips. An idle member is neither a
// new subgroup nor an arrival, so gaps cannot synthesize split/merge hits.
fn transitions(c: &Definition, names: &[(usize, &String)], t: u32, merge: bool) -> Vec<Vec<usize>> {
    let Some(score) = &c.formation else {
        return vec![];
    };
    if t == 0 {
        return vec![];
    }
    let (a, b) = if merge { (t, t - 1) } else { (t - 1, t) };
    let active = |t| {
        score
            .clips
            .iter()
            .filter(move |clip| clip.start <= t && t <= clip.end)
    };
    let mut changes = vec![];
    for g in active(a) {
        let mut ids = vec![];
        let mut count = 0;
        for h in active(b) {
            let prev = ids.len();
            ids.extend(names.iter().enumerate().filter_map(|(i, (_, k))| {
                (g.members.contains(k) && h.members.contains(k)).then_some(i)
            }));
            count += usize::from(ids.len() != prev);
        }
        if count >= 2 {
            ids.sort_unstable();
            changes.push(ids);
        }
    }
    changes
}
fn crossings(r: &Rule, a: &[Vec3], b: &[Vec3], old: &[Vec3], t: u32) -> Vec<(Vec<usize>, f64)> {
    let mut out = vec![];
    if r.kind == "arrive" {
        let all = |p: &[Vec3]| {
            p.iter().all(|x| {
                let d = sub(*x, r.center);
                dot(d, d) <= r.radius * r.radius
            })
        };
        if all(b) && (t == r.start || !all(a)) {
            out.push(((0..a.len()).collect(), 1.));
        }
        return out;
    }
    if t == 0 {
        return out;
    }
    for i in 0..a.len() {
        match r.kind.as_str() {
            "plane" if a[i][1] > r.center[1] && b[i][1] <= r.center[1] => {
                out.push((vec![i], (a[i][1] - r.center[1]) / (a[i][1] - b[i][1])));
            }
            "near" => {
                for j in i + 1..a.len() {
                    if let Some(u) = entry(sub(a[i], a[j]), sub(b[i], b[j]), r.radius) {
                        out.push((vec![i, j], u));
                    }
                }
            }
            "enter" => {
                if let Some(u) = entry(sub(a[i], r.center), sub(b[i], r.center), r.radius) {
                    out.push((vec![i], u));
                }
            }
            "turn" if t >= 2 => {
                let (u, v) = (sub(a[i], old[i]), sub(b[i], a[i]));
                let norm = libm::sqrt(dot(u, u) * dot(v, v));
                if norm > 1e-10 && dot(u, v) <= norm * libm::cos(r.angle.to_radians()) {
                    out.push((vec![i], 1.));
                }
            }
            _ => {}
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}
pub(super) fn detect(c: &Definition, fx: &Effect, work: &mut usize) -> Result<Stats> {
    let n = fx.duration;
    ensure!(
        c.wakes.len() <= 16
            && roster(c).map(|(_, s)| s).collect::<BTreeSet<_>>().len() == roster(c).count(),
        "每组件最多 16 条规则，成员名称需唯一"
    );
    let mut keys = Set::new();
    let mut result = Stats::default();
    let paths = motion::prepare(c, n)?;
    for (index, r) in c.wakes.iter().enumerate() {
        r.check(n)?;
        ensure!(keys.insert(r.id.clone()), "运动事件名称重复");
        if !r.enabled {
            continue;
        }
        let names = r.select(c)?;
        let end = r.end.unwrap_or(n - 1);
        let split = matches!(r.kind.as_str(), "split" | "merge");
        let weight = if r.kind == "near" {
            names.len()
        } else if split {
            c.formation.as_ref().map_or(1, |f| f.clips.len())
        } else {
            1
        };
        *work += names.len() * weight * ((end - r.start + 1) as usize);
        ensure!(
            *work <= 2_000_000,
            "运动事件超过 200 万次判定，请减少成员或缩短时间范围"
        );
        let mut last = BTreeMap::<Vec<usize>, u32>::new();
        let mut accepted = 0;
        let sample = |t| {
            names
                .iter()
                .map(|&(i, _)| point(&paths[i], t, r.socket))
                .collect::<Vec<_>>()
        };
        let mut old = sample(r.start.saturating_sub(2));
        let mut prev = sample(r.start.saturating_sub(1));
        for t in r.start..=end {
            let now = sample(t);
            let hits = if split {
                transitions(c, &names, t, r.kind == "merge")
                    .into_iter()
                    .map(|ids| (ids, 1.))
                    .collect()
            } else {
                crossings(r, &prev, &now, &old, t)
            };
            for (slots, fraction) in hits {
                let start = t + r.delay;
                if start >= n
                    || accepted >= r.limit
                    || (r.first && accepted > 0)
                    || last.get(&slots).is_some_and(|&s| t - s < r.cooldown)
                {
                    result.suppressed += 1;
                    continue;
                }
                let from = average(&prev, &slots);
                let v = sub(average(&now, &slots), from);
                let position = add(add(from, mul(v, fraction)), fx.offset(t));
                let velocity = add(v, sub(fx.offset(t), fx.offset(t.saturating_sub(1))));
                let members = slots
                    .iter()
                    .map(|&i| names[i].1.clone())
                    .collect::<Vec<_>>();
                last.insert(slots, t);
                if r.merge > 0.
                    && let Some(hit) = result.hits.iter_mut().rev().find(|h| {
                        let d = sub(position, h.position);
                        h.index == index
                            && t - h.tick <= r.cooldown
                            && dot(d, d) <= r.merge * r.merge
                    })
                {
                    for name in members {
                        if !hit.members.contains(&name) {
                            hit.members.push(name);
                        }
                    }
                    result.merged += 1;
                    continue;
                }
                let end = (start + r.duration - 1).min(n - 1);
                accepted += 1;
                result.requested += u64::from(r.points * (end - start + 1));
                ensure!(
                    result.requested <= 1_000_000 && result.hits.len() < 512,
                    "单组事件超过 512 个实例或 100 万请求点"
                );
                result.hits.push(Hit {
                    index,
                    tick: t,
                    fraction,
                    rule: r.id.clone(),
                    start,
                    end,
                    position,
                    velocity,
                    members,
                    points: 0,
                });
            }
            old = prev;
            prev = now;
        }
    }
    result.hits.sort_by_key(|h| h.tick);
    Ok(result)
}
