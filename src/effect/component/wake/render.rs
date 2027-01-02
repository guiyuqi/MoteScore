use super::*;
use crate::style::Role;
use std::f64::consts::TAU;

// Rotate sparse samples between ticks. The underlying radius, ballistic time
// and angular directions depend on instance age, not on how many points won.
fn sample(r: &Rule, h: &Hit, t: u32, j: usize, count: usize) -> Vec3 {
    let age = t - h.start;
    let p = (age + 1) as f64 / r.duration as f64;
    let phase = j as f64 / count as f64;
    let theta = TAU * (phase + age as f64 * 0.38196601125 + h.tick as f64 * 0.017);
    let (s, c) = libm::sincos(theta);
    let delta = match r.pattern.as_str() {
        "splash" => {
            let ray = j * r.points as usize / count;
            let angle = TAU * (h.tick as f64 * 0.037 + ray as f64 / r.points as f64);
            let (s, c) = libm::sincos(angle);
            let height = 0.5 + 0.5 * ((j * 13 + 3) % 7) as f64 / 6.;
            [p * c, 4. * p * (1. - p) * height, p * s]
        }
        "arc" => {
            let a = (phase + ((age % 4) as f64 / 4.) / count as f64 - 0.5) * 3.8;
            let k = libm::sqrt(p);
            [libm::sin(a) * k, libm::cos(a) * k, 0.12 * s]
        }
        "star" => {
            let a = TAU * (j + age as usize * count) as f64 / 8.;
            let k = (1. - (1. - p) * (1. - p))
                * if (age as usize + j).is_multiple_of(2) {
                    1.
                } else {
                    0.62
                };
            [libm::cos(a) * k, libm::sin(a) * k, 0.08 * s]
        }
        _ => {
            let radius = 0.1 + 0.9 * (1. - (1. - p) * (1. - p));
            [c * radius, 0., s * radius]
        }
    };
    add(
        add(h.position, mul(h.velocity, age as f64 * r.inherit)),
        mul(delta, r.size),
    )
}
fn eligible(site: &Site<'_>) -> bool {
    site.dust.kind == Kind::Dust
        && site.dust.count == 1
        && site.index & PROTECTED_INDEX == 0
        && !matches!(site.dust.role, Role::Edge | Role::Impact)
}
// Keep at least half of every visible member and two thirds of the group.
// Alternate the first donor and the first instance rather than sacrificing
// the same edge on every tick. Locked samples never enter the pool.
fn donors(
    sites: &[Site<'_>],
    owners: &BTreeMap<String, usize>,
    member_count: usize,
    t: u32,
) -> Vec<usize> {
    let mut counts = vec![0usize; member_count];
    let mut bins = vec![Vec::new(); member_count];
    let mut total = 0;
    for (j, x) in sites.iter().enumerate() {
        if let Some(&i) = owners.get(x.emitter) {
            total += 1;
            counts[i] += 1;
            if eligible(x) {
                bins[i].push(j);
            }
        }
    }
    let mut result = vec![];
    let mut round = 0;
    loop {
        let old = result.len();
        for k in 0..member_count {
            let i = (k + t as usize) % member_count;
            let row = &bins[i];
            if result.len() >= total / 3 {
                return result;
            }
            // Protected points already count toward the retained half.
            // Use a permutation even when the available pool is smaller.
            let cap = (counts[i] / 2).min(row.len());
            if round < cap {
                let j = (round * row.len() / cap + t as usize) % row.len();
                result.push(row[j]);
            }
        }
        if result.len() == old {
            break;
        }
        round += 1;
    }
    result
}
pub(super) fn allocate(
    d: &Value,
    c: &Definition,
    fx: &Effect,
    stats: &mut Stats,
    plan: &mut Plan,
) -> Result<()> {
    if stats.hits.is_empty() {
        return Ok(());
    }
    let mut owners = BTreeMap::new();
    let mut count = 0;
    for (_, name) in roster(c) {
        let (keys, locked) = trail::layers(d, c, name)?;
        if locked {
            continue;
        }
        for key in keys {
            owners.insert(key, count);
        }
        count += 1;
    }
    let mut active = vec![Vec::new(); fx.duration as usize];
    for (i, h) in stats.hits.iter().enumerate() {
        for t in h.start..=h.end {
            active[t as usize].push(i);
        }
    }
    for (t, mut ids) in active.into_iter().enumerate() {
        if ids.is_empty() {
            continue;
        }
        let len = ids.len();
        ids.rotate_left(t % len);
        let t = t as u32;
        // Request focus protection even on the full quality export. A
        // subject marked protected only for LOD must not become a donor.
        let sites = fx.raw_frame(t, true)?;
        let slots = donors(&sites, &owners, count, t);
        let mut available = slots.len();
        let mut shares = vec![0usize; len];
        while available > 0 {
            let old = available;
            for (k, &i) in ids.iter().enumerate() {
                let cap = c.wakes[stats.hits[i].index].points as usize;
                if shares[k] < cap && available > 0 {
                    shares[k] += 1;
                    available -= 1;
                }
            }
            if available == old {
                break;
            }
        }
        let mut cursor = 0;
        for (&i, num) in ids.iter().zip(shares) {
            let hit = &mut stats.hits[i];
            let r = &c.wakes[hit.index];
            for j in 0..num {
                let site = slots[cursor];
                cursor += 1;
                let src = &sites[site];
                let mut dust = src.dust;
                dust.color = r.color;
                dust.delta = [0.; 3];
                dust.speed = 0.;
                // Do not trade a small donor for a more expensive long-lived particle.
                dust.scale = dust.scale.min(r.scale);
                dust.role = Role::Impact;
                let at = sub(sample(r, hit, t, j, num), fx.offset(t));
                ensure!(valid_vec(at), "响应位置超出可用范围");
                plan.changes.entry(t).or_default().push(Swap {
                    site,
                    emitter: src.emitter.into(),
                    index: src.index,
                    at,
                    dust,
                });
            }
            hit.points += num as u32;
        }
        stats.emitted += cursor as u64;
        if cursor > 0 {
            stats
                .frames
                .push(json!({"tick":t,"indices":&slots[..cursor]}));
        }
    }
    Ok(())
}
