//! Bake an ordered timeline once. The clock is owned by the caller so walking
//! a tree can never skip cleanup or advance the clock twice.
use super::*;

struct Entry {
    first: u32,
    last: u32,
    command: String,
}

#[derive(Default)]
struct Cost {
    peak: usize,
    period: u64,
    files: usize,
    depth: usize,
}

fn emit(
    files: &mut Files,
    ns: &str,
    prefix: &str,
    clock: &str,
    rows: &[Entry],
    visits: u64,
) -> (String, Cost) {
    if rows.len() <= 8 {
        return (
            rows.iter().map(|r| r.command.as_str()).collect(),
            Cost {
                peak: rows.len(),
                period: visits * rows.len() as u64,
                ..Cost::default()
            },
        );
    }
    let mut cost = Cost::default();
    let mut body = String::new();
    let size = rows.len().div_ceil(4);
    let branches = rows.len().div_ceil(size);
    for block in rows.chunks(size) {
        let a = block[0].first;
        let b = block.last().unwrap().last;
        let width = u64::from(b) + 1 - u64::from(a);
        let (child, sub) = emit(files, ns, prefix, clock, block, width);
        let name = format!("routes/{a}_{b}");
        function(files, ns, &name, &child);
        body.push_str(&format!(
            "execute if score @s {ns}.{clock} matches {a}..{b} run function {prefix}{name}\n"
        ));
        cost.peak = cost.peak.max(sub.peak);
        cost.depth = cost.depth.max(sub.depth + 1);
        cost.period += sub.period;
        cost.files += 1 + sub.files;
    }
    cost.peak += branches;
    cost.period += visits * branches as u64;
    (body, cost)
}

pub(super) fn route_clock(
    files: &mut Files,
    ns: &str,
    prefix: &str,
    entries: &[(u32, String)],
    clock: &str,
) -> (String, usize) {
    let rows: Vec<_> = entries
        .iter()
        .map(|(t, command)| Entry {
            first: *t,
            last: *t,
            command: command.clone(),
        })
        .collect();
    let (text, cost) = emit(files, ns, prefix, clock, &rows, 0);
    (text, cost.peak)
}

/// Only fuse *consecutive* ticks with the exact same call including origin.
/// Gaps, phase changes and callbacks must remain observable.
pub(super) fn bake(
    files: &mut Files,
    ns: &str,
    prefix: &str,
    entries: Vec<(u32, String)>,
    duration: u32,
    stats: &mut Value,
) -> String {
    let linear = entries.len() as u64;
    let mut rows = Vec::<Entry>::new();
    for (t, call) in entries {
        if let Some(prev) = rows.last_mut()
            && prev.last + 1 == t
            && prev.command == call
        {
            prev.last = t;
        } else {
            rows.push(Entry {
                first: t,
                last: t,
                command: call,
            });
        }
    }
    for row in &mut rows {
        let mut at = row.first.to_string();
        if row.last != row.first {
            at.push_str(&format!("..{}", row.last));
        }
        row.command = format!("execute if score @s {ns}.t matches {at}{}\n", row.command);
    }
    let (text, cost) = emit(files, ns, prefix, "t", &rows, u64::from(duration));
    stats["dispatch_checks_per_instance_tick"] = json!(cost.peak);
    stats["dispatch"] = json!({
        "strategy": if cost.depth > 0 {"ranges"} else {"inline"},
        "ranges": rows.len(), "route_functions": cost.files, "max_depth": cost.depth,
        "checks_per_cycle": cost.period, "linear_checks_per_cycle": linear * u64::from(duration),
        "linear_peak": linear, "peak": cost.peak,
    });
    text
}
