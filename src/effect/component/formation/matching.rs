use super::*;

// Squared cost of carrying momentum through this transition. The angular
// penalty vanishes on a stationary member and scales with the segment.
fn turn(prev: Point, now: Point, to: Point) -> f64 {
    let h = sub(now, prev);
    let d = sub(to, now);
    let len = norm(d);
    if norm(h) < 1e-8 {
        return 0.;
    }
    (len - dot(h, d) / norm(h)).max(0.) * len
}
// Swept spacing at the same normalized time. An intersection in projection
// at different times should not be penalized as an actual collision.
fn crossing(a: Point, b: Point, c: Point, d: Point) -> f64 {
    let r = sub(a, c);
    let s = sub(b, d);
    let v = sub(s, r);
    let t = (-dot(r, v) / dot(v, v).max(1e-12)).clamp(0., 1.);
    let safe = norm(r).min(norm(s)).min(2.);
    (safe - norm(mix(r, s, t))).max(0.).powi(2)
}
pub(super) fn assign(g: &Clip, prior: &[Point], incoming: &[Point], goals: &[Point]) -> Vec<usize> {
    let n = prior.len();
    let mut map = vec![usize::MAX; n];
    let mut free = vec![];
    for (i, m) in g.members.iter().enumerate() {
        if let Some(&slot) = g.pins.get(m) {
            map[i] = slot
        } else {
            free.push(i)
        }
    }
    let mut open = (0..n).filter(|i| !map.contains(i)).collect::<Vec<_>>();
    let mode = g.matching.as_str();
    if mode == "fixed" || mode == "order" {
        if mode == "order" {
            let sort = |order: &mut Vec<usize>, points: &[Point]| {
                order.sort_by(|&a, &b| {
                    points[a][0]
                        .total_cmp(&points[b][0])
                        .then(points[a][2].total_cmp(&points[b][2]))
                        .then(points[a][1].total_cmp(&points[b][1]))
                });
            };
            sort(&mut free, prior);
            sort(&mut open, goals);
        }
        for (i, j) in free.into_iter().zip(open) {
            map[i] = j
        }
        return map;
    }
    let angle = match mode {
        "auto" => 0.35,
        "turn" => 2.,
        _ => 0.,
    };
    let cost = |i: usize, j: usize| {
        let d = sub(prior[i], goals[j]);
        dot(d, d) + angle * turn(incoming[i], prior[i], goals[j])
    };
    let p = motion::assignment(free.len(), |i, j| cost(free[i], open[j]));
    for (j, &slot) in open.iter().enumerate() {
        map[free[p[j + 1] - 1]] = slot
    }
    if matches!(mode, "cross" | "auto") {
        let weight = if mode == "cross" { 100. } else { 3. };
        // Bounded pairwise improvement including conflicts with pinned rows.
        for _ in 0..2 {
            let mut improved = false;
            for (r, &a) in free.iter().enumerate() {
                for &b in &free[r + 1..] {
                    let score = |i: usize, j: usize| {
                        let (x, y) = (goals[i], goals[j]);
                        let mut loss = crossing(prior[a], x, prior[b], y);
                        for (k, &s) in map.iter().enumerate() {
                            if k != a && k != b {
                                loss += crossing(prior[a], x, prior[k], goals[s])
                                    + crossing(prior[b], y, prior[k], goals[s]);
                            }
                        }
                        cost(a, i) + cost(b, j) + weight * loss
                    };
                    if score(map[b], map[a]) + 1e-9 < score(map[a], map[b]) {
                        map.swap(a, b);
                        improved = true;
                    }
                }
            }
            if !improved {
                break;
            }
        }
    }
    map
}
