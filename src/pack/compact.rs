//! Optional factoring after frame deduplication. Only hoist identical runs of
//! consecutive particle commands. Preserve ordering, call context, and counters.
use super::*;
use crate::publish::DEFAULT_HEAP;
use std::collections::HashMap;

const BLOCK: usize = 12;
const MAX_CALLS: usize = 16;
const MAX_BLOCKS: usize = 2048;

fn chunks(body: &str) -> impl Iterator<Item = &str> {
    // Keep command boundaries, including the final newline. Frames only
    // contain a fixed preamble followed by particle commands.
    let mut tail = body
        .split_at(body.find("\nparticle ").map_or(body.len(), |n| n + 1))
        .1;
    std::iter::from_fn(move || {
        if tail.is_empty() {
            return None;
        }
        let n = tail
            .match_indices('\n')
            .nth(BLOCK - 1)
            .map_or(tail.len(), |(n, _)| n + 1);
        let (chunk, rest) = tail.split_at(n);
        tail = rest;
        Some(chunk)
    })
}

fn factor(files: &mut Files, ns: &str) -> (usize, usize, usize) {
    let prefix = format!("data/{ns}/function/frames/");
    let mut counts = HashMap::<&str, usize>::new();
    for body in files
        .iter()
        .filter_map(|(p, b)| p.starts_with(&prefix).then_some(b))
    {
        for run in chunks(body).filter(|s| s.lines().count() >= 8) {
            *counts.entry(run).or_default() += 1;
        }
    }
    // Pick by savings, break ties by the command bytes, never hash iteration.
    let mut repeats = counts
        .into_iter()
        .filter(|(_, n)| *n >= 2)
        .collect::<Vec<_>>();
    repeats.sort_unstable_by_key(|(run, n)| (std::cmp::Reverse((n - 1) * run.len()), *run));
    let selected: HashMap<_, _> = repeats
        .into_iter()
        .take(MAX_BLOCKS)
        .enumerate()
        .map(|(id, (s, _))| (s.to_owned(), (id, 0usize)))
        .collect();
    let mut used = selected;
    // Count eligible calls again with a per-frame ceiling. A once-used run
    // cannot save space even when it occurred in many already capped frames.
    for (name, body) in files.iter() {
        if !name.starts_with(&prefix) {
            continue;
        }
        let mut n = 0;
        for run in chunks(body) {
            if let Some((_, refs)) = used.get_mut(run) {
                *refs += 1;
                n += 1;
                if n == MAX_CALLS {
                    break;
                }
            }
        }
    }
    let (mut peak, mut saved, mut helpers) = (0, 0, 0);
    for (name, body) in files.iter_mut() {
        if !name.starts_with(&prefix) {
            continue;
        }
        let Some(first) = body.find("\nparticle ") else {
            continue;
        };
        let mut out = body[..=first].to_owned();
        let mut calls = 0;
        let mut eligible = 0;
        for run in chunks(body) {
            if eligible < MAX_CALLS
                && let Some((id, refs)) = used.get(run)
            {
                eligible += 1;
                if *refs >= 2 {
                    writeln!(out, "function {ns}:static/{id}").unwrap();
                    calls += 1;
                    continue;
                }
            }
            out.push_str(run);
        }
        peak = peak.max(calls);
        if calls > 0 {
            *body = out
        }
    }
    for (run, (id, refs)) in used {
        if refs >= 2 {
            function(files, ns, &format!("static/{id}"), &run);
            helpers += 1;
            saved += (refs - 1) * run.lines().count();
        }
    }
    (helpers, saved, peak)
}

/// Opt-in for standalone packs. The project publisher already has a distinct
/// frame pool and namespace rewriting pass. Never rewrite arbitrary commands.
pub fn compile_compact(input: &[u8], ns: &str, policy: &Policy) -> Result<Artifact> {
    let mut a = compile_with(input, ns, policy)?;
    let before = a.load_cost(DEFAULT_HEAP)?;
    let (helpers, saved, peak) = factor(&mut a.files, ns);
    let after = a.load_cost(DEFAULT_HEAP)?;
    let mut manifest: Value = serde_json::from_str(&a.files.remove(MANIFEST).unwrap())?;
    a.stats["stored_particle_commands"] = after["particle_commands"].clone();
    a.stats["compact"] = json!({"before":before,"after":after,"shared_functions":helpers,
       "saved_particle_commands":saved,"peak_extra_calls_per_frame":peak});
    manifest["stats"] = a.stats.clone();
    let outputs: BTreeMap<_, _> = a
        .files
        .iter()
        .map(|(k, v)| (k, hash(v.as_bytes())))
        .collect();
    manifest["outputs"] = json!(outputs);
    a.files.insert(MANIFEST.into(), pretty(manifest));
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn static_blocks_round_trip_with_capped_calls() {
        let mut f = Files::new();
        let common = (0..240)
            .map(|j| format!("particle minecraft:flame ~{j} ~ ~\n"))
            .collect::<String>();
        for i in 0..3 {
            function(
                &mut f,
                "fx",
                &format!("frames/{i}"),
                &format!(
                    "scoreboard players add @s fx.frames 1\n{common}particle minecraft:flame ~ ~ ~{i}\n"
                ),
            );
        }
        let before = f.clone();
        assert_eq!(factor(&mut f, "fx"), (16, 384, 16));
        for (k, old) in before {
            let mut flat = String::new();
            for line in f[&k].split_inclusive('\n') {
                if let Some(id) = line.trim_end().strip_prefix("function fx:") {
                    flat.push_str(
                        f[&format!("data/fx/function/{id}.mcfunction")]
                            .split_once('\n')
                            .unwrap()
                            .1,
                    );
                } else {
                    flat.push_str(line)
                }
            }
            assert_eq!(flat, old);
        }
    }
    #[test]
    fn compact_keeps_static_order_and_rehashes_manifest() -> Result<()> {
        let data = include_bytes!("../../examples/hua64.mcfx.json");
        for mode in [
            crate::quality::Mode::ReportOnly,
            crate::quality::Mode::Enforce,
        ] {
            let p = Policy {
                mode,
                ..Default::default()
            };
            let a = compile_with(data, "fx", &p)?;
            let b = compile_compact(data, "fx", &p)?;
            let m: Value = serde_json::from_str(&b.files[MANIFEST])?;
            for (name, contents) in &b.files {
                if name != MANIFEST {
                    assert_eq!(m["outputs"][name], hash(contents.as_bytes()))
                }
            }
            assert_eq!(a.stats["particle_commands"], b.stats["particle_commands"]);
            assert_eq!(b.stats["compact"]["after"], b.load_cost(DEFAULT_HEAP)?);
            for (k, old) in a.files {
                if k == MANIFEST {
                    continue;
                }
                let mut flat = String::new();
                for line in b.files[&k].split_inclusive('\n') {
                    if let Some(id) = line.trim_end().strip_prefix("function fx:static/") {
                        flat.push_str(
                            b.files[&format!("data/fx/function/static/{id}.mcfunction")]
                                .split_once('\n')
                                .unwrap()
                                .1,
                        );
                    } else {
                        flat.push_str(line)
                    }
                }
                assert_eq!(old, flat);
            }
        }
        Ok(())
    }
}
