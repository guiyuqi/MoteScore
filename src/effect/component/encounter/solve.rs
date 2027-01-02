//! Rules bind to the authored poses. Fit a small number of deterministic
//! alternatives, then recompile the winner and verify the actual particle stream.
use super::measure::{Evaluation, primary};
use super::*;

fn unit(d: Vec3, fallback: Vec3) -> Vec3 {
    let len = length(d);
    if len < 1e-8 {
        fallback
    } else {
        mul(d, 1. / len)
    }
}
fn constrain(d: Vec3, limit: f64) -> Vec3 {
    let n = length(d);
    if n > limit { mul(d, limit / n) } else { d }
}
fn shade(t: usize, start: usize, end: usize, kind: &str) -> f64 {
    let half = (end - start) / 2;
    if half == 0 {
        return 1.;
    }
    let ramp = if kind == "meet" { half } else { half.min(12) };
    smooth((t - start).min(end - t) as f64 / ramp as f64)
}

// At a head-on crossing normalizing the relative vector naïvely produces
// a 180° jump in a single tick. Blend entry and exit on the sphere inside
// the contact radius. For antipodal bearings the preferred half-plane is
// chosen by the artist's offset, then by a stable perpendicular.
fn directions(a: &[Vec3], b: &[Vec3], r: &Rule) -> Vec<Vec3> {
    let lo = r.start as usize;
    let hi = r.end as usize;
    let relative: Vec<_> = (lo..=hi).map(|t| sub(a[t], b[t])).collect();
    let mut dir: Vec<_> = relative.iter().map(|d| unit(*d, [1., 0., 0.])).collect();
    if r.radius == 0. {
        return dir;
    }
    let dot = |p: Vec3, q: Vec3| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let mut i = 0;
    while i < dir.len() {
        if length(relative[i]) >= r.radius {
            i += 1;
            continue;
        }
        let first = i;
        while i < dir.len() && length(relative[i]) < r.radius {
            i += 1;
        }
        let mut start = first.saturating_sub(1);
        let mut end = i.min(dir.len() - 1);
        while start < end && length(relative[start]) < 1e-8 {
            start += 1;
        }
        while start < end && length(relative[end]) < 1e-8 {
            end -= 1;
        }
        let (u, v) = (dir[start], dir[end]);
        if start > first {
            dir[first..start].fill(u)
        }
        if end + 1 < i {
            dir[end + 1..i].fill(v)
        }
        if start == end {
            continue;
        }
        let cosine = dot(u, v).clamp(-1., 1.);
        if cosine > -0.45 && relative[start..=end].iter().all(|q| length(*q) > 1e-8) {
            continue;
        }
        let perp = |p: Vec3| sub(p, mul(u, dot(u, p)));
        let up = if u[1].abs() < 0.9 {
            [0., 1., 0.]
        } else {
            [1., 0., 0.]
        };
        let w = unit(perp(v), unit(perp(r.offset), unit(perp(up), up)));
        for (index, q) in dir[start + 1..end].iter_mut().enumerate() {
            let angle = libm::acos(cosine) * (index + 1) as f64 / (end - start) as f64;
            *q = add(mul(u, libm::cos(angle)), mul(w, libm::sin(angle)));
        }
    }
    dir
}

impl Study {
    fn member(&self, id: &str) -> Result<usize> {
        self.ids
            .iter()
            .position(|q| q == id)
            .with_context(|| format!("交会成员 {id} 已停用"))
    }
    fn constraints(&self, s: &Settings) -> Result<Vec<Vec<Option<Vec3>>>> {
        let mut wanted = vec![vec![None; self.n]; self.ids.len()];
        for r in &s.rules {
            let i = self.member(&r.member)?;
            let j = self.member(&r.target)?;
            if r.kind == "allow" {
                continue;
            }
            ensure!(!self.locked[i], "成员 {} 已固定，无法应用约束", r.member);
            let (a, b) = (r.start as usize, r.end as usize);
            let bearings = if matches!(r.kind.as_str(), "distance" | "separate") {
                directions(&self.centers[i], &self.centers[j], r)
            } else {
                vec![]
            };
            for t in a..=b {
                ensure!(wanted[i][t].is_none(), "同一成员的运动约束在第 {t} 刻重叠");
                let base = self.centers[i][t];
                let target = self.centers[j][t];
                let d = sub(base, target);
                let dest = match r.kind.as_str() {
                    "meet" => {
                        // Translate both sides of the crossing by the same midpoint
                        // error. Chasing a moving target here reverses relative velocity.
                        let mid = (a + b) / 2;
                        add(
                            base,
                            sub(add(self.centers[j][mid], r.offset), self.centers[i][mid]),
                        )
                    }
                    "follow" => add(target, r.offset),
                    "orbit" => {
                        let start = unit([r.offset[0], 0., r.offset[2]], [1., 0., 0.]);
                        let angle = std::f64::consts::TAU * r.turns * (t - a) as f64
                            / (b - a).max(1) as f64;
                        let (c, b) = (libm::cos(angle), libm::sin(angle));
                        add(
                            target,
                            [
                                r.radius * (c * start[0] + b * start[2]),
                                r.offset[1],
                                r.radius * (c * start[2] - b * start[0]),
                            ],
                        )
                    }
                    "separate" if length(d) >= r.radius => base,
                    _ => add(target, mul(bearings[t - a], r.radius)),
                };
                wanted[i][t] = Some(mul(sub(dest, base), shade(t, a, b, &r.kind)));
            }
        }
        Ok(wanted)
    }

    // Slow anticipation before a conflict and a soft release afterwards.
    fn make(
        &self,
        s: &Settings,
        base: &Evaluation,
        wanted: &[Vec<Option<Vec3>>],
        mode: &str,
        sign: f64,
    ) -> Tracks {
        let mut tracks = Tracks::new();
        let v = primary(s);
        let mut force = vec![vec![0_f64; self.n]; self.ids.len()];
        // A deliberate overlap excludes only this pair. Both members
        // still need to avoid the rest of the group.
        let mut exceptions = BTreeMap::<(usize, usize), Vec<(usize, usize)>>::new();
        for r in s.rules.iter().filter(|r| r.kind == "allow") {
            if let (Ok(i), Ok(j)) = (self.member(&r.member), self.member(&r.target)) {
                exceptions
                    .entry((i.min(j), i.max(j)))
                    .or_default()
                    .push((r.start as usize, r.end as usize));
            }
        }
        if mode != "rules" {
            for (t, ps) in base.pairs.iter().enumerate() {
                for &p in ps {
                    if p.allowed {
                        continue;
                    }
                    let risk = if s.mode == "space" {
                        p.space
                    } else if s.preference != "legacy" {
                        let other = (0..4).map(|k| p.visual(k)).fold(0., f64::max);
                        p.risk(v).max(other * 0.5)
                    } else {
                        p.risk(v)
                    };
                    if risk <= 0. {
                        continue;
                    }
                    let windows = exceptions.get(&(p.i, p.j));
                    for i in [p.i, p.j] {
                        if self.locked[i] || wanted[i][t].is_some() {
                            continue;
                        }
                        let amplitude = libm::sqrt(risk).min(1.);
                        for (k, strength) in force[i]
                            .iter_mut()
                            .enumerate()
                            .take(t + 19)
                            .skip(t.saturating_sub(18))
                        {
                            let d = k.abs_diff(t) as f64;
                            let taper = windows.map_or(1., |ws| {
                                let dt = ws
                                    .iter()
                                    .map(|&(a, b)| k.abs_diff(k.clamp(a, b)))
                                    .min()
                                    .unwrap_or(6);
                                smooth(dt as f64 / 6.)
                            });
                            *strength = strength.max(amplitude * smooth(1. - d / 18.) * taper);
                        }
                    }
                }
            }
        }
        if s.preference != "legacy" && mode != "rules" && s.mode != "space" {
            for (row, pressure) in force.iter_mut().zip(&base.edge_pressure) {
                for (t, &p) in pressure.iter().enumerate().filter(|(_, p)| **p > 0.) {
                    for (k, cell) in row
                        .iter_mut()
                        .enumerate()
                        .take(t + 19)
                        .skip(t.saturating_sub(18))
                    {
                        *cell = cell.max(p * smooth(1. - t.abs_diff(k) as f64 / 18.));
                    }
                }
            }
        }
        for i in 1..self.ids.len() {
            if self.locked[i] {
                continue;
            }
            let side = if i % 2 == 1 { sign } else { -sign };
            let path = &self.centers[i];
            let mut keys = Vec::with_capacity(self.n);
            for t in 0..self.n {
                let mut key = Key {
                    tick: t as u32,
                    ..Default::default()
                };
                if let Some(goal) = wanted[i][t] {
                    key.offset = constrain(goal, s.limit);
                } else if s.limit > 0. {
                    // Taper to authored poses at the boundary of a locked interval.
                    // Smooth the threat envelope, not the artist's path. Holding a
                    // single pose across a three-tick redraw avoids per-wing chatter.
                    let mut weight = 0.;
                    for h in -7i32..=7 {
                        let k = (t as i32 + h).clamp(0, self.n as i32 - 1) as usize;
                        weight += force[i][k] * f64::from(8 - h.abs()) / 64.;
                    }
                    for (u, goal) in wanted[i]
                        .iter()
                        .enumerate()
                        .take(t + 7)
                        .skip(t.saturating_sub(6))
                    {
                        if goal.is_some() {
                            weight = weight.min(smooth(t.abs_diff(u) as f64 / 6.));
                        }
                    }
                    if !exceptions.is_empty() {
                        weight = weight.min(force[i][t]);
                    }
                    let amount = weight * side;
                    let shifted = (t as f64 + 6. * amount).clamp(0., (self.n - 1) as f64);
                    let paced = mix(
                        path[shifted.floor() as usize],
                        path[shifted.ceil() as usize],
                        shifted.fract(),
                    );
                    let direction = match mode {
                        "bank" => {
                            key.bank = amount * 45.;
                            ZERO
                        }
                        "pace" => ZERO,
                        "diagonal" if v == 1 => [0., 0.8, 0.6],
                        "diagonal" => [0.6, 0.8, 0.],
                        "side" if v == 1 => [0., 0., 1.],
                        "side" => [1., 0., 0.],
                        "lift" => [0., 1., 0.],
                        _ => ZERO,
                    };
                    key.offset = if mode == "pace" {
                        constrain(sub(paced, path[t]), s.limit)
                    } else {
                        mul(direction, amount * s.limit.min(1.8))
                    };
                }
                keys.push(key);
            }
            if keys.iter().any(|q| q.offset != ZERO || q.bank != 0.) {
                let anchors = s
                    .rules
                    .iter()
                    .filter(|r| r.member == self.ids[i])
                    .flat_map(|r| [r.start, (r.start + r.end) / 2, r.end])
                    .collect::<BTreeSet<_>>();
                tracks.insert(self.ids[i].clone(), simplify(&keys, &anchors));
            }
        }
        tracks
    }
}

// Adaptive piecewise linear bake; preserve explicit zeroes at both sides
// of every correction so editing one interval cannot move another.
fn simplify(src: &[Key], anchors: &BTreeSet<u32>) -> Vec<Key> {
    let mut out = vec![false; src.len()];
    let mut stack = Vec::new();
    let mut begin = 0;
    for end in anchors.iter().map(|q| *q as usize).chain([src.len() - 1]) {
        stack.push((begin, end));
        begin = end;
    }
    while let Some((a, b)) = stack.pop() {
        out[a] = true;
        out[b] = true;
        let mut split = 0;
        let mut error = 1.;
        for i in a + 1..b {
            let u = (i - a) as f64 / (b - a) as f64;
            let d = length(sub(src[i].offset, mix(src[a].offset, src[b].offset, u)));
            let r = (src[i].bank - src[a].bank - (src[b].bank - src[a].bank) * u).abs();
            let zero = src[i].offset == ZERO && src[i].bank == 0.;
            let e = if zero && (r > 1e-9 || d > 1e-9) {
                1e6 + (i - a).min(b - i) as f64
            } else {
                (r / 0.35).max(d / if anchors.is_empty() { 0.015 } else { 0.002 })
            };
            if e > error {
                error = e;
                split = i;
            }
        }
        if split > 0 {
            stack.push((a, split));
            stack.push((split, b));
        }
    }
    src.iter()
        .zip(out)
        .filter(|(_, yes)| *yes)
        .map(|(q, _)| q.clone())
        .collect()
}

pub(crate) fn protect(a: &Effect, b: &Effect) -> Result<()> {
    let life = |f: &Effect| f.lifetime_range().map(|l| (l.upper, l.stress));
    ensure!(
        a.duration == b.duration
            && a.counts.total == b.counts.total
            && a.counts.peak == b.counts.peak
            && life(a) == life(b)
            && budget::signature(a) == budget::signature(b),
        "发射或存活预算、事件时间发生变化"
    );
    for tick in 0..a.duration {
        let x = a.frame(tick)?;
        let y = b.frame(tick)?;
        ensure!(
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|(u, v)| u.emitter == v.emitter && u.index == v.index && u.dust == v.dust),
            "第 {tick} 刻的发射排程、数量或外观改变，未采用"
        );
    }
    Ok(())
}
pub fn plan(d: &Value, id: &str, s: &Settings) -> Result<(Value, Value)> {
    let index = index(d, id)?;
    let prior = &definitions(d)?[index];
    if let Some(old) = &prior.encounter {
        for q in &prior.instances {
            ensure!(
                !(q.locked || s.locked.contains(&q.id)) || !old.tracks.contains_key(&q.id),
                "固定成员 {} 已有修正，请先解除固定或明确清除旧修正",
                q.id
            );
        }
    }
    let mut raw = d.clone();
    clear(&mut raw, id)?;
    let fx = Effect::parse(&serde_json::to_vec(&raw)?)?;
    let study = Study::new(&raw, id, s, &fx)?;
    ensure!(study.locked.contains(&false), "请先启用可编辑的副本");
    let wanted = study.constraints(s)?;
    let base = study.evaluate(s, &Tracks::new())?;
    let before = if prior.encounter.is_some() {
        diagnose(d, id, s)?
    } else {
        base.report(&study, s)
    };
    let previous_score = before["score"].as_f64().context("缺少原作分数")?;
    let previous_space = before["space_mean"].as_f64().unwrap_or(0.);
    let previous_clipped = before["outside"].as_u64().unwrap_or(0);
    let constrained_ticks = wanted
        .iter()
        .flatten()
        .flatten()
        .filter(|goal| length(**goal) > s.limit + 1e-7)
        .count();
    let auto = matches!(s.mode.as_str(), "auto" | "space");
    let has_goals = s.rules.iter().any(|r| r.kind != "allow");
    let mut trials = Vec::new();
    let mut chosen = Tracks::new();
    let mut best = f64::INFINITY;
    let mut method = "none";
    let modes = match s.mode.as_str() {
        "auto" => vec!["lift", "side", "diagonal", "pace", "bank"],
        "space" => vec!["lift", "side", "pace"],
        m => vec![m],
    };
    for m in modes {
        for &sign in if m == "rules" {
            &[1.][..]
        } else if s.preference != "legacy" && s.mode == "auto" {
            &[1., -1., 0.55, -0.55][..]
        } else {
            &[1., -1.][..]
        } {
            let tracks = study.make(s, &base, &wanted, m, sign);
            if tracks.is_empty() {
                continue;
            }
            let estimate = study.evaluate(s, &tracks)?;
            let score = estimate.score;
            let eligible = !auto
                || has_goals
                || (estimate.space <= previous_space + 0.005
                    && estimate.clipped as u64 <= previous_clipped
                    && estimate.stays_in_frame(&before));
            trials.push(
                json!({"mode":m,"sign":sign,"score":score,"eligible":eligible,
                "space_mean":estimate.space,"outside":estimate.clipped}),
            );
            if eligible && score + 1e-8 < best {
                best = score;
                method = m;
                chosen = tracks;
            }
        }
    }
    let mut next = raw.clone();
    let count: usize = chosen.values().map(Vec::len).sum();
    if s.rules.is_empty() && (count == 0 || (auto && best >= previous_score)) {
        return Ok((
            json!({"before":before,"after":before,"changed":false,"method":"none","trials":trials,"keys":0,"requires_visual_retest":true}),
            d.clone(),
        ));
    }
    next["components"][index]["encounter"] = serde_json::to_value(Bake {
        settings: s.clone(),
        tracks: chosen,
    })?;
    let checked = Effect::parse(&serde_json::to_vec(&next)?)?;
    protect(&fx, &checked)?;
    if prior.encounter.is_some() {
        protect(&Effect::parse(&serde_json::to_vec(d)?)?, &checked)?;
    }
    let final_study = Study::new(&next, id, s, &checked)?;
    let result = final_study.evaluate(s, &Tracks::new())?;
    let changed = &next != d;
    let accepted = !auto
        || has_goals
        || (count == 0 && !s.rules.is_empty() && prior.encounter.is_none())
        || (result.score + 1e-8 < previous_score
            && result.space <= previous_space + 0.005
            && result.clipped as u64 <= previous_clipped
            && result.stays_in_frame(&before));
    if !accepted {
        return Ok((
            json!({"before":before,"after":before,"changed":false,"method":"none","trials":trials,"keys":0,"blocked":"实际输出没有改善或产生裁切","requires_visual_retest":true}),
            d.clone(),
        ));
    }
    let after = result.report(&final_study, s);
    let review = VIEWS
        .iter()
        .enumerate()
        .filter_map(|(v, name)| {
            let old = &before["views"][v];
            let new = &after["views"][v];
            let worse = |key: &str| {
                new[key].as_f64().unwrap_or(0.) > old[key].as_f64().unwrap_or(0.) + 1e-6
            };
            (worse("mean")
                || worse("peak")
                || worse("cut_births")
                || worse("tail")
                || worse("margin_loss"))
            .then_some(*name)
        })
        .collect::<Vec<_>>();
    Ok((
        json!({"before":before,"after":after,"review_views":review,"changed":changed,"method":method,"trials":trials,"keys":count,"constrained_ticks":constrained_ticks,"requires_visual_retest":true}),
        next,
    ))
}
